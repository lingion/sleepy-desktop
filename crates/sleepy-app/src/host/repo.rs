//! host-runtime 义务 11 (数据管线之 repo): ScheduleRepository 宿主装配。
//! 冻结基线 b356e2349 ScheduleRepository.kt:
//! - :38-45 captureForUndo(tables=getAll, courses=getAll,
//!   defaultTableId=getDefault?.id, periodTables=getAll)。
//! - :107-109 requirePositiveWeekCount(require 异常语义 → panic)。
//! - :253-261 insertTable: 守卫 → capture → insert →
//!   isDefault||count==1 → setDefault。
//! - :507-514 setDefault 不捕获快照(导航动作, v7.10.16i);
//!   TimeTableDao.kt:50 SQL `UPDATE time_tables SET isDefault = (id = :id)`。
//! - :491-505 deleteTable: capture → 孤儿课程 id 先取 → deleteById(CASCADE) →
//!   clearHolidayTransfers(issue#44); 闹钟取消把 id 交宿主(平台面 CI)。
//! - :54-104 applySnapshot/restoreLastSnapshot/redoLastUndo:
//!   三表 deleteAll → period→table→course 顺序重插 → setDefault;
//!   restoring 抑制捕获; redo 槽/对称回填消费 core UndoManager 单点。
//! - :884-893 pruneDefaultTopPrefs 消费 core conflict 单点。
//!   TableSelection.kt resolveSelectedTableId 全文逐行。
//!   ScheduleImportStore 适配语义对位 jw-1 闭批 MemStore 参考实现
//!   (pipeline_preview.rs:121): 裸 DAO 写 + 显式 capture_undo;
//!   事务 atomic 以 BEGIN/SAVEPOINT 对位 db.withTransaction(可嵌套)。
//!   hue 落库消费 theme::course_color::WriteGlue 单点 + SqlCourseColorDao。

use rusqlite::Connection;
use sleepy_core::conflict::prune_conflict_default_top;
use sleepy_core::migration::database::{CourseDao, PeriodTableDao, SqliteDaos, TimeTableDao};
use sleepy_core::model::{Course, CourseColor, PeriodTable, TimeTable};
use sleepy_core::period_deletion::{delete_period_table_atomically, PeriodTableDeletionStore};
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};
use sleepy_core::undo::{UndoManager, UndoSnapshot};
use sleepy_jw::pipeline::preview::ScheduleImportStore;

use crate::theme::course_color::{hue_map_or_empty, CourseColorDao, WriteGlue};
use crate::theme::mode::{resolve_anchor_from_prefs, OsTheme};

/// TableSelection.kt 全文: 新默认优先 → preserveSelection → default ?: first。
pub fn resolve_selected_table_id(
    tables: &[TimeTable],
    selected_table_id: Option<i64>,
    previous_default_table_id: Option<i64>,
    preserve_selection: bool,
) -> Option<i64> {
    let default_id = tables.iter().find(|t| t.is_default).map(|t| t.id);
    if let Some(id) = default_id {
        if Some(id) != previous_default_table_id {
            return Some(id);
        }
    }
    if preserve_selection {
        if let Some(sel) = selected_table_id {
            if tables.iter().any(|t| t.id == sel) {
                return Some(sel);
            }
        }
    }
    default_id.or_else(|| tables.first().map(|t| t.id))
}

/// OsTheme 固定注入 (宿主启动读系统深浅色; 真系统监听归壳层/CI)。
struct FixedOs(bool);

impl OsTheme for FixedOs {
    fn is_dark(&self) -> bool {
        self.0
    }
}

/// course_colors 表的 CourseColorDao 实现 (CourseColorDao.kt REPLACE/查询/清理)。
pub struct SqlCourseColorDao<'a> {
    conn: &'a Connection,
}

impl<'a> SqlCourseColorDao<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl CourseColorDao for SqlCourseColorDao<'_> {
    fn upsert_all(&mut self, rows: &[CourseColor]) {
        for r in rows {
            self.upsert(r.clone());
        }
    }

    fn upsert(&mut self, row: CourseColor) {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO course_colors (tableKey, groupId, hue) VALUES (?1, ?2, ?3)",
                rusqlite::params![row.table_key, row.group_id, row.hue],
            )
            .expect("course_colors upsert failed");
    }

    fn get_hue_map(&mut self, table_key: &str) -> Vec<(String, f32)> {
        hue_map_or_empty(self.try_get_hue_map(table_key))
    }

    fn try_get_hue_map(&mut self, table_key: &str) -> Result<Vec<(String, f32)>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT groupId, hue FROM course_colors WHERE tableKey = ?1")
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map([table_key], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, f32>(1)?))
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())
    }

    fn get_hue(&mut self, table_key: &str, group_id: &str) -> Option<f32> {
        use rusqlite::OptionalExtension;
        self.conn
            .query_row(
                "SELECT hue FROM course_colors WHERE tableKey = ?1 AND groupId = ?2",
                rusqlite::params![table_key, group_id],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or_else(|error| {
                eprintln!("[course-color] hue read failed; using default color: {error}");
                None
            })
    }

    fn clear(&mut self, table_key: &str) {
        self.conn
            .execute("DELETE FROM course_colors WHERE tableKey = ?1", [table_key])
            .expect("course_colors clear failed");
    }
}

/// 课表仓库宿主装配: SQLite 连接 + prefs + 撤回栈 + 注入时钟。
pub struct Repo<S: PrefsStore, F: Fn() -> i64 + Clone> {
    conn: Connection,
    prefs: AppPrefs<S>,
    now: F,
    undo: UndoManager,
    os_dark: bool,
    tx_depth: i32,
    /// 修复轮 1 F5: onDataChanged(:901-903) 小组件刷新请求计数,
    /// 形态沿用 backup_chain.refresh_widgets_requests 先例, 平台批消费。
    refresh_widgets_requests: usize,
}

impl<S: PrefsStore, F: Fn() -> i64 + Clone> Repo<S, F> {
    pub fn new(conn: Connection, prefs: AppPrefs<S>, now: F) -> Self {
        let mut undo = UndoManager::new();
        undo.apply_max_depth(prefs.get_undo_depth());
        Self {
            conn,
            prefs,
            now,
            undo,
            os_dark: false,
            tx_depth: 0,
            refresh_widgets_requests: 0,
        }
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    /// 宿主重启对位消费: 移出 prefs(壳层单所有权, 测试重启链复用)。
    pub fn into_prefs(self) -> AppPrefs<S> {
        self.prefs
    }

    pub fn prefs(&self) -> &AppPrefs<S> {
        &self.prefs
    }

    pub fn prefs_mut(&mut self) -> &mut AppPrefs<S> {
        &mut self.prefs
    }

    pub fn undo(&self) -> &UndoManager {
        &self.undo
    }

    pub fn undo_mut(&mut self) -> &mut UndoManager {
        &mut self.undo
    }

    /// 修复轮 1 F5: 小组件刷新请求累计数(平台批取走消费, 形态同 backup_chain)。
    pub fn refresh_widgets_requests(&self) -> usize {
        self.refresh_widgets_requests
    }

    /// onDataChanged(:901-903) 对位: 数据变更通知面计数 +1。
    /// 基线同点还有 ReminderRescheduler.request(闹钟重排平台面归 CI)。
    fn on_data_changed(&mut self) {
        self.refresh_widgets_requests += 1;
    }

    /// 宿主消费点通知入口: 基线编排层 onDataChanged(:193 added>0 /
    /// :306 importNewTable)落在仓库编排方法内, 桌面编排在 sleepy-jw
    /// 单点(禁触碰), 故由 app 消费点在成功分支经此产出请求。
    pub fn notify_data_changed(&mut self) {
        self.on_data_changed();
    }

    /// 系统深浅色注入 (主题 anchor 决议消费)。
    pub fn set_os_dark(&mut self, dark: bool) {
        self.os_dark = dark;
    }

    pub fn get_all_tables(&self) -> Vec<TimeTable> {
        TimeTableDao::get_all(&SqliteDaos::new(&self.conn))
    }

    pub fn get_table(&self, id: i64) -> Option<TimeTable> {
        self.get_all_tables().into_iter().find(|t| t.id == id)
    }

    /// 与通知消费方共用有效提醒范围，未手选时只包含当前课表。
    pub fn get_reminder_tables(&self) -> Vec<TimeTable> {
        crate::desktop::reminder::resolve_reminder_table_scope(
            &self.get_all_tables(),
            self.prefs.get_current_table_id(),
        )
    }

    /// ScheduleRepository.kt:310-325：首次手选冻结全部可见开关，事务只更新提醒列。
    pub fn set_table_reminder_enabled(&mut self, id: i64, enabled: bool) -> Result<bool, String> {
        let changed = ScheduleImportStore::atomic(self, |repo| {
            let tables = repo.get_all_tables();
            let effective = crate::desktop::reminder::resolve_reminder_table_scope(
                &tables,
                repo.prefs.get_current_table_id(),
            );
            let Some(current) = effective.iter().find(|table| table.id == id) else {
                return Ok(false);
            };
            if current.reminder_enabled == enabled {
                return Ok(false);
            }
            repo.capture_for_undo();
            let write = |table_id, value: bool| {
                repo.conn
                    .execute(
                        "UPDATE time_tables SET reminderEnabled=?1, reminderOverride=?1 WHERE id=?2",
                        rusqlite::params![value, table_id],
                    )
                    .map_err(|error| error.to_string())
            };
            if tables.iter().all(|table| table.reminder_override.is_none()) {
                for table in &effective {
                    write(table.id, table.reminder_enabled)?;
                }
            }
            Ok(write(id, enabled)? > 0)
        })?;
        if changed {
            self.on_data_changed();
        }
        Ok(changed)
    }

    pub fn get_default_table(&self) -> Option<TimeTable> {
        SqliteDaos::new(&self.conn).get_default()
    }

    pub fn get_all_courses(&self) -> Vec<Course> {
        CourseDao::get_all(&SqliteDaos::new(&self.conn))
    }

    /// CourseDao.getByTable: WHERE tableId ORDER BY day, startNode, startWeek。
    /// getAll 按 rowid 喂入 + 稳定排序 = SQL 等键并列时的实际序。
    pub fn get_courses(&self, table_id: i64) -> Vec<Course> {
        let mut rows: Vec<Course> = self
            .get_all_courses()
            .into_iter()
            .filter(|c| c.table_id == table_id)
            .collect();
        rows.sort_by_key(|c| (c.day, c.start_node, c.start_week));
        rows
    }

    pub fn get_all_period_tables(&self) -> Vec<PeriodTable> {
        PeriodTableDao::get_all(&SqliteDaos::new(&self.conn))
    }

    pub fn get_period(&self, id: i64) -> Option<PeriodTable> {
        self.get_all_period_tables()
            .into_iter()
            .find(|p| p.id == id)
    }

    /// captureForUndo(:38-45) 四快照面。
    pub fn capture_for_undo(&mut self) {
        let tables = self.get_all_tables();
        let courses = self.get_all_courses();
        let default_id = self.get_default_table().map(|t| t.id);
        let periods = self.get_all_period_tables();
        self.undo.capture(tables, courses, default_id, periods);
    }

    fn snapshot_current(&self) -> UndoSnapshot {
        UndoSnapshot {
            period_tables: self.get_all_period_tables(),
            tables: self.get_all_tables(),
            courses: self.get_all_courses(),
            default_table_id: self.get_default_table().map(|t| t.id),
        }
    }

    /// insertTable(:253-261)。require 异常 → panic(守卫先行零副作用)。
    pub fn insert_table(&mut self, table: TimeTable) -> Result<i64, String> {
        assert!(
            table.max_week > 0,
            "Timetable duration must be a positive number of weeks"
        );
        self.capture_for_undo();
        let want_default = table.is_default;
        let id = TimeTableDao::insert(&mut SqliteDaos::new(&self.conn), table);
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM time_tables", [], |r| r.get(0))
            .expect("time_tables count failed");
        if want_default || count == 1 {
            self.set_default_sql(id);
        }
        Ok(id)
    }

    /// TimeTableDao.setDefault SQL 整列表达式, 旧默认清零。
    fn set_default_sql(&self, id: i64) {
        self.conn
            .execute(
                "UPDATE time_tables SET isDefault = (id = ?1)",
                rusqlite::params![id],
            )
            .expect("time_tables setDefault failed");
    }

    /// setDefault(:507-514): 导航动作不捕获快照; :512 onDataChanged。
    pub fn set_default(&mut self, id: i64) -> Result<(), String> {
        self.set_default_sql(id);
        self.on_data_changed();
        Ok(())
    }

    /// deleteTable(:491-505)。返回孤儿课程 id(宿主取消课前闹钟, 平台面 CI)。
    pub fn delete_table(&mut self, id: i64) -> Vec<i64> {
        self.capture_for_undo();
        let orphan_ids: Vec<i64> = self.get_courses(id).iter().map(|c| c.id).collect();
        self.conn
            .execute(
                "DELETE FROM time_tables WHERE id = ?1",
                rusqlite::params![id],
            )
            .expect("time_tables deleteById failed");
        self.prefs.clear_holiday_transfers(id);
        self.on_data_changed();
        orphan_ids
    }

    /// applySnapshot(:54-68): 事务内三表清空 → period→table→course 重插 → default。
    fn apply_snapshot(&mut self, snap: &UndoSnapshot) {
        let tx = self
            .conn
            .unchecked_transaction()
            .expect("undo transaction begin failed");
        {
            let mut daos = SqliteDaos::new(&tx);
            CourseDao::delete_all(&mut daos);
            TimeTableDao::delete_all(&mut daos);
            PeriodTableDao::delete_all(&mut daos);
            PeriodTableDao::insert_all(&mut daos, snap.period_tables.clone());
            TimeTableDao::insert_all(&mut daos, snap.tables.clone());
            for c in &snap.courses {
                CourseDao::insert_keep_id(&mut daos, c.clone());
            }
        }
        if let Some(id) = snap.default_table_id {
            tx.execute(
                "UPDATE time_tables SET isDefault = (id = ?1)",
                rusqlite::params![id],
            )
            .expect("undo setDefault failed");
        }
        tx.commit().expect("undo transaction commit failed");
    }

    /// G14C-187/G14C-188: `restoring` 复位必须对位 Kotlin `try { apply } finally { restoring = false }`
    /// (:76-80、:92-96) — 无论 apply 是否异常都要复位, 否则一次失败的撤回会把标志卡在
    /// true, 永久抑制后续 capture。`catch_unwind` 内执行 apply, 随后无条件复位, 再把捕获的
    /// panic 继续向上抛(对位 Kotlin finally 之后异常原样传播, recordRedo 等后续步骤不执行)。
    fn apply_snapshot_restoring(&mut self, snap: &UndoSnapshot) {
        self.undo.set_restoring(true);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.apply_snapshot(snap);
        }));
        self.undo.set_restoring(false);
        if let Err(payload) = result {
            std::panic::resume_unwind(payload);
        }
    }

    /// restoreLastSnapshot(:71-85)。
    pub fn restore_last_snapshot(&mut self) -> bool {
        let Some(undo_snap) = self.undo.poll() else {
            return false;
        };
        let redo_snap = self.snapshot_current();
        self.apply_snapshot_restoring(&undo_snap);
        self.undo.record_redo(redo_snap);
        // :82-83 顺序为 onDataChanged() 先于 pruneDefaultTopPrefs() — 通知先于偏好清理。
        self.on_data_changed();
        self.prune_default_top_prefs();
        true
    }

    /// redoLastUndo(:88-104)。
    pub fn redo_last_undo(&mut self) -> bool {
        let Some(redo_snap) = self.undo.poll_redo() else {
            return false;
        };
        let undo_snap = self.snapshot_current();
        self.apply_snapshot_restoring(&redo_snap);
        self.undo.reinsert_for_redo_symmetry(undo_snap);
        // :100-101 同序: onDataChanged() 先于 pruneDefaultTopPrefs()。
        self.on_data_changed();
        self.prune_default_top_prefs();
        true
    }

    /// pruneDefaultTopPrefs(:884-893): 现存课全量校验, 时间域取默认表原始 timeJson。
    pub fn prune_default_top_prefs(&mut self) {
        let stored = self.prefs.get_conflict_default_top().clone();
        if stored.is_empty() {
            return;
        }
        let all_courses = self.get_all_courses();
        let default_time_json = self.get_default_table().map(|t| t.time_json);
        let stored_map: std::collections::HashMap<String, i64> =
            stored.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let pruned =
            prune_conflict_default_top(&stored_map, &all_courses, default_time_json.as_deref());
        if pruned.len() != stored.len() {
            let next: indexmap::IndexMap<String, i64> = pruned.into_iter().collect();
            self.prefs.set_conflict_default_top(next);
        }
    }

    // ==================== 编辑课表保存落库面(u11p) ====================

    /// 注入时钟毫秒 → 本地日期(hydratedWith 默认参 LocalDate.now(AppClock) 对位)。
    fn now_date(&self) -> chrono::NaiveDate {
        chrono::DateTime::from_timestamp_millis((self.now)())
            .map(|d| d.with_timezone(&chrono::Local).date_naive())
            .unwrap_or_default()
    }

    fn require_positive_week_count(&self, table: &TimeTable) {
        assert!(
            table.max_week > 0,
            "Timetable duration must be a positive number of weeks"
        );
    }

    /// updateTable(:328-333): 守卫 → capture → 整行覆盖; :332 onDataChanged。
    pub fn update_table_checked(&mut self, table: &TimeTable) {
        self.require_positive_week_count(table);
        self.capture_for_undo();
        self.update_table_row(table)
            .expect("tableDao.update failed");
        self.on_data_changed();
    }

    /// updateTableRemappingCourses(:453-489, issue#28 P3): timeJson 变更时
    /// 课程按绝对时间自适应新节次。边缘课保身份(remapRenumberedEdgeCourses),
    /// ownTime 课 timeToNode 直接定位, 普通课 remapCourseNodes; 无法映射保持原值。
    /// previous_time_json = 换绑/解绑前真实生效作息(复合保存显式传入)。
    pub fn update_table_remapping_courses(
        &mut self,
        table: &TimeTable,
        previous_time_json: Option<&str>,
    ) {
        self.require_positive_week_count(table);
        self.capture_for_undo();
        let date = self.now_date();
        ScheduleImportStore::atomic(self, |r| {
            let current = r.get_table(table.id);
            let bound = current
                .as_ref()
                .and_then(|t| t.period_table_id)
                .and_then(|id| r.get_period(id));
            let old_json = match previous_time_json {
                Some(prev) => prev.to_string(),
                None => current
                    .as_ref()
                    .map(|t| t.hydrated_with(bound.as_ref(), date).time_json)
                    .unwrap_or_default(),
            };
            r.update_table_row(table)?;
            if table.time_json != old_json {
                let courses = r.get_courses(table.id);
                let edges = sleepy_core::time_table::remap_renumbered_edge_courses(
                    &courses,
                    &old_json,
                    &table.time_json,
                );
                for (index, c) in courses.iter().enumerate() {
                    let remapped = if c.is_irregular_node {
                        edges[index].clone()
                    } else if c.own_time {
                        match sleepy_core::time_table::time_to_node(
                            &c.start_time,
                            &c.end_time,
                            &table.time_json,
                        ) {
                            Some((node, step)) => Course {
                                start_node: node,
                                step,
                                ..c.clone()
                            },
                            None => c.clone(),
                        }
                    } else {
                        let (node, step) = sleepy_core::time_table::remap_course_nodes(
                            c.start_node,
                            c.step,
                            &old_json,
                            &table.time_json,
                        );
                        Course {
                            start_node: node,
                            step,
                            ..c.clone()
                        }
                    };
                    if remapped != *c {
                        r.update_course_row(&remapped)?;
                    }
                }
            }
            Ok(())
        })
        .expect("updateTableRemappingCourses transaction failed");
        self.on_data_changed();
    }

    /// bindPeriodTable(:605-625): 首绑存快照/解绑恢复/换绑只改指针;
    /// 悬空目标拒绝, 无效动作不拍撤回快照。
    pub fn bind_period_table(&mut self, table_id: i64, period_id: Option<i64>) {
        let Some(table) = self.get_table(table_id) else {
            return;
        };
        if let Some(pid) = period_id {
            if self.get_period(pid).is_none() {
                return;
            }
        }
        if table.period_table_id == period_id {
            return;
        }
        self.capture_for_undo();
        ScheduleImportStore::atomic(self, |r| {
            let next = match (table.period_table_id, period_id) {
                (None, Some(pid)) => table.snapshot_for_bind(pid),
                (Some(_), None) => table.restored_for_unbind(),
                _ => TimeTable {
                    period_table_id: period_id,
                    ..table.clone()
                },
            };
            r.update_table_row(&next)
        })
        .expect("bindPeriodTable transaction failed");
        self.on_data_changed();
    }

    /// updateSharedPeriodPreservingEdgeCourses(:634-651, 事务内调用):
    /// 共享表时间域变更 → 全部绑定课表边缘课保身份迁移 → 行写入 updatedAt 盖章。
    fn update_shared_period_preserving_edge_courses(
        &mut self,
        period: &PeriodTable,
    ) -> Result<(), String> {
        if let Some(previous) = self.get_period(period.id) {
            if previous.time_json != period.time_json {
                let bound_ids: Vec<i64> = self
                    .get_all_tables()
                    .into_iter()
                    .filter(|t| t.period_table_id == Some(period.id))
                    .map(|t| t.id)
                    .collect();
                for table_id in bound_ids {
                    let courses = self.get_courses(table_id);
                    let remapped = sleepy_core::time_table::remap_renumbered_edge_courses(
                        &courses,
                        &previous.time_json,
                        &period.time_json,
                    );
                    for (index, c) in remapped.iter().enumerate() {
                        if *c != courses[index] {
                            self.update_course_row(c)?;
                        }
                    }
                }
            }
        }
        let stamped = PeriodTable {
            updated_at: (self.now)(),
            ..period.clone()
        };
        self.update_period_row(&stamped)
    }

    /// updatePeriodTable(:627-632): capture → 单事务边缘保身份写入;
    /// :630 onDataChanged。
    pub fn update_period_table_content(&mut self, period: &PeriodTable) {
        self.capture_for_undo();
        ScheduleImportStore::atomic(self, |r| {
            r.update_shared_period_preserving_edge_courses(period)
        })
        .expect("updatePeriodTable transaction failed");
        self.on_data_changed();
    }

    /// updateTableMetadata(:347-364): 只写 name/startDate/maxWeek;
    /// write_time_domain=true 同步写时间域三列(仅解绑场景)。
    pub fn update_table_metadata(&mut self, table: &TimeTable, write_time_domain: bool) {
        self.require_positive_week_count(table);
        let Some(current) = self.get_table(table.id) else {
            return;
        };
        self.capture_for_undo();
        let merged = TimeTable {
            name: table.name.clone(),
            start_date: table.start_date.clone(),
            max_week: table.max_week,
            time_json: if write_time_domain {
                table.time_json.clone()
            } else {
                current.time_json.clone()
            },
            smart_config_json: if write_time_domain {
                table.smart_config_json.clone()
            } else {
                current.smart_config_json.clone()
            },
            nodes_per_day: if write_time_domain {
                table.nodes_per_day
            } else {
                current.nodes_per_day
            },
            ..current.clone()
        };
        if merged != current {
            self.update_table_row(&merged)
                .expect("updateTableMetadata failed");
        }
        // :363 onDataChanged 无条件(merged==current 也通知), 对位基线。
        self.on_data_changed();
    }

    /// updateTableMetadataWithPeriodTable(:373-391, 2026-09-23 症状3):
    /// 元数据 + 共享表内容单快照单事务双写; 兼容列/绑定关系零触碰。
    pub fn update_table_metadata_with_period_table(
        &mut self,
        table: &TimeTable,
        period: &PeriodTable,
    ) {
        self.require_positive_week_count(table);
        let Some(current) = self.get_table(table.id) else {
            return;
        };
        if self.get_period(period.id).is_none() {
            return;
        }
        self.capture_for_undo();
        ScheduleImportStore::atomic(self, |r| {
            let merged = TimeTable {
                name: table.name.clone(),
                start_date: table.start_date.clone(),
                max_week: table.max_week,
                ..current.clone()
            };
            r.update_table_row(&merged)?;
            r.update_shared_period_preserving_edge_courses(period)
        })
        .expect("updateTableMetadataWithPeriodTable transaction failed");
        self.on_data_changed();
    }

    /// updateTableMetadataAndBind(:402-442, 2026-09-23 症状3): 元数据 +
    /// 换绑/解绑(+目标作息内容)单事务。解绑先恢复快照再叠用户编辑时间域;
    /// 绑定与内容都没变 → 退化纯元数据写(解绑态写时间域)。
    pub fn update_table_metadata_and_bind(
        &mut self,
        table: &TimeTable,
        period_id: Option<i64>,
        period_content: Option<&PeriodTable>,
    ) {
        self.require_positive_week_count(table);
        let Some(current) = self.get_table(table.id) else {
            return;
        };
        if let Some(pid) = period_id {
            if self.get_period(pid).is_none() {
                return;
            }
        }
        if let Some(content) = period_content {
            if self.get_period(content.id).is_none() {
                return;
            }
        }
        if current.period_table_id == period_id && period_content.is_none() {
            self.update_table_metadata(table, period_id.is_none());
            return;
        }
        self.capture_for_undo();
        ScheduleImportStore::atomic(self, |r| {
            let next = match (current.period_table_id, period_id) {
                (None, Some(pid)) => current.snapshot_for_bind(pid),
                (Some(_), None) => {
                    let restored = current.restored_for_unbind();
                    TimeTable {
                        time_json: table.time_json.clone(),
                        smart_config_json: table.smart_config_json.clone(),
                        nodes_per_day: table.nodes_per_day,
                        ..restored
                    }
                }
                _ => TimeTable {
                    period_table_id: period_id,
                    ..current.clone()
                },
            };
            if let Some(content) = period_content {
                r.update_shared_period_preserving_edge_courses(content)?;
            }
            let merged = TimeTable {
                name: table.name.clone(),
                start_date: table.start_date.clone(),
                max_week: table.max_week,
                ..next
            };
            r.update_table_row(&merged)
        })
        .expect("updateTableMetadataAndBind transaction failed");
        self.on_data_changed();
    }

    /// insertPeriodTable(:559-565): createdAt==0 → now 盖章 createdAt+updatedAt。
    pub fn insert_period_table_stamped(&mut self, period: PeriodTable) -> i64 {
        self.capture_for_undo();
        let now = (self.now)();
        let stamped = if period.created_at == 0 {
            PeriodTable {
                created_at: now,
                updated_at: now,
                ..period
            }
        } else {
            period
        };
        PeriodTableDao::insert(&mut SqliteDaos::new(&self.conn), stamped)
    }

    /// ScheduleViewModel.insertPeriodTableWithUniqueName(:647-659):
    /// 课表名∪作息表名全局唯一顺延, 空 name 走 default 参与顺延。
    pub fn insert_period_table_with_unique_name(
        &mut self,
        name: &str,
        default_name: &str,
        time_json: &str,
        nodes_per_day: i32,
        smart_config_json: &str,
    ) -> i64 {
        let course_names: Vec<String> = self
            .get_all_tables()
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let period_names: Vec<String> = self
            .get_all_period_tables()
            .iter()
            .map(|p| p.name.clone())
            .collect();
        let unique = sleepy_jw::pipeline::import_policy::suggest_unique_name(
            name,
            &course_names,
            &period_names,
            default_name,
        );
        self.insert_period_table_stamped(PeriodTable {
            name: unique,
            nodes_per_day,
            time_json: time_json.to_string(),
            smart_config_json: smart_config_json.to_string(),
            ..PeriodTable::default()
        })
    }

    /// persistNewGroupHues 装配: prefs 模式 + 主题 anchor → WriteGlue 单点。
    fn persist_hues(&mut self, courses: &[Course]) {
        let mode = self.prefs.get_course_color_mode();
        let anchor = resolve_anchor_from_prefs(&self.prefs, &FixedOs(self.os_dark));
        let mut dao = SqlCourseColorDao::new(&self.conn);
        WriteGlue::persist_new_group_hues(mode, anchor, &mut dao, courses);
    }

    /// recalcAllCourses (AppearanceScreen.kt:150): 全部课程按 id 排序后整体重排色相, 返回重排的组数。
    pub fn recalc_all_course_hues(&mut self) -> usize {
        let mut courses = self.get_all_courses();
        courses.sort_by_key(|course| course.id);
        let gids: Vec<String> = courses
            .iter()
            .map(|course| course.group_id.clone())
            .collect();
        let mode = self.prefs.get_course_color_mode();
        let anchor = resolve_anchor_from_prefs(&self.prefs, &FixedOs(self.os_dark));
        let mut dao = SqlCourseColorDao::new(&self.conn);
        WriteGlue::recalc_all(mode, anchor, &mut dao, &gids)
    }

    /// 契约测试直改表行(jw 源字段播种), 绕开捕获与守卫 — 仅测试用。
    pub fn update_table_row_for_test(&self, t: &TimeTable) {
        self.update_table_row(t).expect("test table row update");
    }

    fn update_table_row(&self, t: &TimeTable) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE time_tables SET name=?1, startDate=?2, maxWeek=?3, nodesPerDay=?4, \
                 timeJson=?5, color=?6, isDefault=?7, smartConfigJson=?8, createdAt=?9, \
                 periodTableId=?10, preBindSnapshotJson=?11, reminderEnabled=?12, \
                 reminderOverride=?13, importSourceJson=?14, jwSchoolSourceJson=?15, \
                 jwSchoolSourceVerified=?16 WHERE id=?17",
                rusqlite::params![
                    t.name,
                    t.start_date,
                    t.max_week,
                    t.nodes_per_day,
                    t.time_json,
                    t.color,
                    t.is_default,
                    t.smart_config_json,
                    t.created_at,
                    t.period_table_id,
                    t.pre_bind_snapshot_json,
                    t.reminder_enabled,
                    t.reminder_override,
                    t.import_source_json,
                    t.jw_school_source_json,
                    t.jw_school_source_verified,
                    t.id,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn update_period_row(&self, p: &PeriodTable) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE period_tables SET name=?1, nodesPerDay=?2, timeJson=?3, \
                 smartConfigJson=?4, comboScheduleJson=?5, createdAt=?6, updatedAt=?7 \
                 WHERE id=?8",
                rusqlite::params![
                    p.name,
                    p.nodes_per_day,
                    p.time_json,
                    p.smart_config_json,
                    p.combo_schedule_json,
                    p.created_at,
                    p.updated_at,
                    p.id,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// PeriodTableDao.deleteById 对位: 单行删除, 由调用方先冻结绑定课表。
    fn delete_period_row(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute(
                "DELETE FROM period_tables WHERE id = ?1",
                rusqlite::params![id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// CourseDao.update(@Update): UPDATE 非 REPLACE — REPLACE 会触发外键级联误删。
    fn update_course_row(&self, c: &Course) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE courses SET groupId=?1, tableId=?2, courseName=?3, teacher=?4, \
                 room=?5, note=?6, alias=?7, day=?8, startNode=?9, step=?10, startWeek=?11, \
                 endWeek=?12, type=?13, color=?14, colorMode=?15, ownTime=?16, \
                 isIrregularNode=?17, isIrregularTime=?16, startTime=?18, endTime=?19, \
                 credit=?20, level=?21, fixedDate=?22, selectedWeeks=?23 WHERE id=?24",
                rusqlite::params![
                    c.group_id,
                    c.table_id,
                    c.course_name,
                    c.teacher,
                    c.room,
                    c.note,
                    c.alias,
                    c.day,
                    c.start_node,
                    c.step,
                    c.start_week,
                    c.end_week,
                    c.week_type,
                    c.color,
                    c.color_mode,
                    c.own_time,
                    c.is_irregular_node,
                    c.start_time,
                    c.end_time,
                    c.credit,
                    c.level,
                    c.fixed_date,
                    c.selected_weeks,
                    c.id,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ==================== 课程编辑批(义务 3/5) ====================

    /// CourseDao.getByGroupId(:66-69) 同表同组行(rowid 保序)。
    pub fn get_group_courses(&self, table_id: i64, group_id: &str) -> Vec<Course> {
        self.get_all_courses()
            .into_iter()
            .filter(|c| c.table_id == table_id && c.group_id == group_id)
            .collect()
    }

    fn get_course_by_id(&self, id: i64) -> Option<Course> {
        self.get_all_courses().into_iter().find(|c| c.id == id)
    }

    fn insert_course_row(&self, c: &Course) -> Result<(), String> {
        CourseDao::insert(&mut SqliteDaos::new(&self.conn), c.clone());
        Ok(())
    }

    fn delete_course_rows(&self, ids: &[i64]) -> Result<(), String> {
        for id in ids {
            self.conn
                .execute("DELETE FROM courses WHERE id = ?1", rusqlite::params![id])
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// mergeMatchingCourseRows(:820-829): 事务内共享同一撤回快照与通知。
    fn merge_matching_course_rows(&self, table_id: i64, group_id: &str) -> Result<(), String> {
        if sleepy_core::format::kotlin_is_blank(group_id) {
            return Ok(());
        }
        let original = self.get_group_courses(table_id, group_id);
        let merged = crate::screens::edit::course_occurrence::merge_matching_rows(&original);
        let retained: std::collections::HashSet<i64> = merged.iter().map(|c| c.id).collect();
        let removed: Vec<i64> = original
            .iter()
            .filter(|c| !retained.contains(&c.id))
            .map(|c| c.id)
            .collect();
        let updates: Vec<Course> = merged
            .into_iter()
            .filter(|row| original.iter().find(|o| o.id == row.id) != Some(row))
            .collect();
        if !removed.is_empty() {
            self.delete_course_rows(&removed)?;
        }
        for c in &updates {
            self.update_course_row(c)?;
        }
        Ok(())
    }

    /// reclaimUnusedEdgeNodes(:847-875): 删课/删组后回收无人引用边缘节点。
    /// 直接走 tableDao.update 绕过 captureForUndo — 上层已捕获删前完整快照。
    fn reclaim_unused_edge_nodes(&self, table_id: i64) -> Result<(), String> {
        let Some(table) = self.get_table(table_id) else {
            return Ok(());
        };
        let period = table.period_table_id.and_then(|id| self.get_period(id));
        let time_json = period
            .as_ref()
            .map(|p| p.time_json.clone())
            .unwrap_or_else(|| table.time_json.clone());
        // 共享槽位可能被他表引用: 绑定期全部课表参与 used 计算。
        let owners: Vec<i64> = match &period {
            None => vec![table.id],
            Some(p) => self
                .get_all_tables()
                .into_iter()
                .filter(|t| t.period_table_id == Some(p.id))
                .map(|t| t.id)
                .collect(),
        };
        let mut used: std::collections::HashSet<i32> = std::collections::HashSet::new();
        for owner in owners {
            for c in self.get_courses(owner) {
                let eff_start = if c.own_time {
                    sleepy_core::time_table::time_to_node(&c.start_time, &c.end_time, &time_json)
                        .map(|(n, _)| n)
                        .unwrap_or(c.start_node)
                } else {
                    c.start_node
                };
                let end = (eff_start + c.step - 1).max(eff_start);
                for n in eff_start..=end {
                    used.insert(n);
                }
                // 防御: 存储的 startNode 也算用户意图, normalize 位置不同仍保留。
                let stored_end = c.start_node + c.step - 1;
                for n in c.start_node..=stored_end {
                    used.insert(n);
                }
            }
        }
        let reclaimed = sleepy_core::time_table::reclaim_unused_edge_nodes(&time_json, &used);
        if reclaimed != time_json {
            match period {
                Some(p) => {
                    let next = PeriodTable {
                        time_json: reclaimed,
                        ..p
                    };
                    self.update_period_row(&next)?;
                }
                None => {
                    let next = TimeTable {
                        time_json: reclaimed,
                        ..table
                    };
                    self.update_table_row(&next)?;
                }
            }
        }
        Ok(())
    }

    /// saveOccurrence(:786-817): 事务内对快照做乐观并发比较, 绝不覆盖已变更课表。
    pub fn save_occurrence(
        &mut self,
        occurrence: &crate::screens::edit::course_occurrence::CourseOccurrence,
        replacement: Option<Course>,
        expected_courses: &[Course],
        expected_table: &TimeTable,
        expected_transfers: &[sleepy_core::prefs::holiday::HolidayTransferEntry],
    ) -> bool {
        let occurrence = occurrence.clone();
        let expected_courses = expected_courses.to_vec();
        let expected_table = expected_table.clone();
        let expected_transfers = expected_transfers.to_vec();
        let result = ScheduleImportStore::atomic(self, |r| {
            let Some(table) = r.get_table(expected_table.id) else {
                return Ok(false);
            };
            let period = table.period_table_id.and_then(|id| r.get_period(id));
            let effective = table.hydrated_with(period.as_ref(), r.now_date());
            let transfers = r.prefs_mut().get_holiday_transfers(table.id);
            if effective != expected_table
                || r.get_courses(table.id) != expected_courses
                || transfers != expected_transfers
                || r.get_course_by_id(occurrence.course.id) != Some(occurrence.course.clone())
            {
                return Ok(false);
            }
            let remaining = crate::screens::edit::course_occurrence::without(
                &occurrence.course,
                occurrence.source_date,
                &table.start_date,
            );
            r.capture_for_undo();
            r.delete_course_rows(&[occurrence.course.id])?;
            for row in &remaining {
                r.insert_course_row(row)?;
            }
            let has_replacement = replacement.is_some();
            if let Some(rep) = replacement {
                let row = Course {
                    id: if remaining.is_empty() {
                        occurrence.course.id
                    } else {
                        0
                    },
                    table_id: table.id,
                    group_id: occurrence.course.group_id.clone(),
                    ..rep
                };
                r.insert_course_row(&row)?;
            }
            if has_replacement {
                r.merge_matching_course_rows(table.id, &occurrence.course.group_id)?;
            }
            r.reclaim_unused_edge_nodes(table.id)?;
            Ok(true)
        });
        // 修复轮 1 P2: 基线 withTransaction 异常沿 suspend 抛出, 消费方
        // catch → STALE/错误文案(FloatOccurrenceHandler:121/OccurrenceEditor:126),
        // 禁升级为进程崩溃。库行已由 atomic 回滚; UndoManager 内存栈不回滚
        // (基线同口径, 文件头注释)。
        let result = result.unwrap_or(false);
        if result {
            self.prune_default_top_prefs();
            self.on_data_changed();
        }
        result
    }

    /// saveCourseDraft(:752-783): 编辑器保存整组/新建课程的乐观并发落库。
    pub fn save_course_draft(
        &mut self,
        drafts: &[Course],
        editing_group: Option<&str>,
        expected_courses: &[Course],
        expected_table: &TimeTable,
        time_json: &str,
        expected_transfers: &[sleepy_core::prefs::holiday::HolidayTransferEntry],
    ) -> bool {
        let drafts = drafts.to_vec();
        let editing_group = editing_group.map(|s| s.to_string());
        let expected_courses = expected_courses.to_vec();
        let expected_table = expected_table.clone();
        let time_json = time_json.to_string();
        let expected_transfers = expected_transfers.to_vec();
        let result = ScheduleImportStore::atomic(self, |r| {
            let Some(table) = r.get_table(expected_table.id) else {
                return Ok(false);
            };
            let period = table.period_table_id.and_then(|id| r.get_period(id));
            let transfers = r.prefs_mut().get_holiday_transfers(table.id);
            let hydrated = table.hydrated_with(period.as_ref(), r.now_date());
            let actual_courses = r.get_courses(table.id);
            if hydrated != expected_table
                || actual_courses != expected_courses
                || transfers != expected_transfers
            {
                return Ok(false);
            }
            r.capture_for_undo();
            if time_json != expected_table.time_json {
                match &period {
                    Some(p) => {
                        let next = PeriodTable {
                            time_json: time_json.clone(),
                            ..p.clone()
                        };
                        r.update_period_row(&next)?;
                    }
                    None => {
                        let next = TimeTable {
                            time_json: time_json.clone(),
                            ..table.clone()
                        };
                        r.update_table_row(&next)?;
                    }
                }
            }
            if let Some(gid) = &editing_group {
                let server: Vec<Course> = expected_courses
                    .iter()
                    .filter(|c| &c.group_id == gid)
                    .cloned()
                    .collect();
                let d = crate::screens::edit::row_key_differ::diff(&drafts, &server);
                if !d.to_delete.is_empty() {
                    r.delete_course_rows(&d.to_delete)?;
                }
                for c in &d.to_update {
                    r.update_course_row(c)?;
                }
                for c in &d.to_insert {
                    r.insert_course_row(c)?;
                }
                r.merge_matching_course_rows(table.id, gid)?;
            } else {
                let roster = crate::screens::edit::course_occurrence::known_name_to_group_id(
                    &r.get_all_courses(),
                );
                let rows = crate::screens::edit::course_occurrence::normalized_import_groups(
                    &drafts, &roster,
                );
                for c in &rows {
                    r.insert_course_row(c)?;
                }
                r.persist_hues(&rows);
            }
            r.reclaim_unused_edge_nodes(table.id)?;
            Ok(true)
        });
        // 修复轮 1 P2: 基线 performSave catch → saveError 文案, 事务失败返 false。
        let result = result.unwrap_or(false);
        if result {
            self.prune_default_top_prefs();
            self.on_data_changed();
        }
        result
    }

    /// deleteCourseGroup(:832-839): 删除同组全部记录。
    /// 基线 captureForUndo 在空组守卫之前 — 空组拒删仍留快照(缺陷原样保留)。
    pub fn delete_course_group(&mut self, table_id: i64, group_id: &str) {
        self.capture_for_undo();
        if sleepy_core::format::kotlin_is_blank(group_id) {
            return;
        }
        ScheduleImportStore::atomic(self, |r| {
            r.conn
                .execute(
                    "DELETE FROM courses WHERE tableId = ?1 AND groupId = ?2",
                    rusqlite::params![table_id, group_id],
                )
                .map_err(|e| e.to_string())?;
            r.reclaim_unused_edge_nodes(table_id)
        })
        .expect("deleteCourseGroup transaction failed");
        self.on_data_changed();
        self.prune_default_top_prefs();
    }

    /// deletePeriodTableAtomically(core/period_deletion.rs) 宿主接线:
    /// 绑定课表先冻结生效作息, 再删源; 仅返回 true 才通知小组件刷新。
    pub fn delete_period_table(
        &mut self,
        id: i64,
        only_if_unbound: bool,
        date: chrono::NaiveDate,
    ) -> Result<bool, String> {
        let result = delete_period_table_atomically(self, id, only_if_unbound, date)?;
        if result {
            self.on_data_changed();
        }
        Ok(result)
    }
}

/// jw-1 闭批 ScheduleImportStore 适配 (MemStore 参考语义):
/// 裸 DAO 写; capture_undo 显式; atomic = BEGIN/SAVEPOINT 可嵌套事务。
/// 基线 withTransaction 回滚只还原库行, UndoManager 内存栈不回滚 — 同口径。
impl<S: PrefsStore, F: Fn() -> i64 + Clone> ScheduleImportStore for Repo<S, F> {
    fn atomic<T>(&mut self, block: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String>
    where
        Self: Sized,
    {
        let depth = self.tx_depth + 1;
        let begin = if depth == 1 {
            "BEGIN IMMEDIATE".to_string()
        } else {
            format!("SAVEPOINT repo_sp_{depth}")
        };
        self.conn.execute_batch(&begin).map_err(|e| e.to_string())?;
        self.tx_depth = depth;
        let result = block(self);
        let finish = match &result {
            Ok(_) if depth == 1 => "COMMIT".to_string(),
            Ok(_) => format!("RELEASE SAVEPOINT repo_sp_{depth}"),
            Err(_) if depth == 1 => "ROLLBACK".to_string(),
            Err(_) => {
                format!("ROLLBACK TO SAVEPOINT repo_sp_{depth}; RELEASE SAVEPOINT repo_sp_{depth}")
            }
        };
        self.tx_depth -= 1;
        self.conn
            .execute_batch(&finish)
            .map_err(|e| e.to_string())?;
        result
    }

    fn capture_undo(&mut self) {
        self.capture_for_undo();
    }

    fn begin_undo_batch(&mut self) {
        self.undo.begin_batch();
    }

    fn end_undo_batch(&mut self) {
        self.undo.end_batch();
    }

    fn get_table(&mut self, id: i64) -> Option<TimeTable> {
        Repo::get_table(self, id)
    }

    fn get_courses(&mut self, table_id: i64) -> Vec<Course> {
        Repo::get_courses(self, table_id)
    }

    fn get_all_courses(&mut self) -> Vec<Course> {
        Repo::get_all_courses(self)
    }

    fn get_all_tables(&mut self) -> Vec<TimeTable> {
        Repo::get_all_tables(self)
    }

    fn get_all_period_tables(&mut self) -> Vec<PeriodTable> {
        Repo::get_all_period_tables(self)
    }

    fn get_period(&mut self, id: i64) -> Option<PeriodTable> {
        Repo::get_period(self, id)
    }

    fn insert_table(&mut self, table: TimeTable) -> Result<i64, String> {
        Ok(TimeTableDao::insert(
            &mut SqliteDaos::new(&self.conn),
            table,
        ))
    }

    fn insert_courses(&mut self, courses: &[Course]) -> Result<(), String> {
        let mut daos = SqliteDaos::new(&self.conn);
        for c in courses {
            CourseDao::insert(&mut daos, c.clone());
        }
        Ok(())
    }

    fn insert_period_table(&mut self, period: PeriodTable) -> Result<i64, String> {
        Ok(PeriodTableDao::insert(
            &mut SqliteDaos::new(&self.conn),
            period,
        ))
    }

    fn update_table(&mut self, table: TimeTable) -> Result<(), String> {
        self.update_table_row(&table)
    }

    fn update_period(&mut self, period: PeriodTable) -> Result<(), String> {
        self.update_period_row(&period)
    }

    fn delete_courses(&mut self, ids: &[i64]) -> Result<(), String> {
        for id in ids {
            self.conn
                .execute("DELETE FROM courses WHERE id = ?1", rusqlite::params![id])
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn update_courses(&mut self, courses: &[Course]) -> Result<(), String> {
        for c in courses {
            self.update_course_row(c)?;
        }
        Ok(())
    }

    fn set_default(&mut self, id: i64) -> Result<(), String> {
        self.set_default_sql(id);
        Ok(())
    }

    fn persist_new_group_hues(&mut self, courses: &[Course]) {
        self.persist_hues(courses);
    }

    fn now_millis(&mut self) -> i64 {
        (self.now)()
    }
}

/// PeriodTableDeletionStore 适配: atomic = BEGIN/SAVEPOINT, 与
/// ScheduleImportStore::atomic 同一事务实现, 仅签名(闭包取 &mut dyn Trait)不同。
impl<S: PrefsStore, F: Fn() -> i64 + Clone> PeriodTableDeletionStore for Repo<S, F> {
    fn atomic(
        &mut self,
        block: &mut dyn FnMut(
            &mut dyn sleepy_core::period_deletion::PeriodTableDeletionOps,
        ) -> Result<bool, String>,
    ) -> Result<bool, String> {
        let depth = self.tx_depth + 1;
        let begin = if depth == 1 {
            "BEGIN IMMEDIATE".to_string()
        } else {
            format!("SAVEPOINT repo_sp_{depth}")
        };
        self.conn.execute_batch(&begin).map_err(|e| e.to_string())?;
        self.tx_depth = depth;
        let result = block(self);
        let finish = match &result {
            Ok(_) if depth == 1 => "COMMIT".to_string(),
            Ok(_) => format!("RELEASE SAVEPOINT repo_sp_{depth}"),
            Err(_) if depth == 1 => "ROLLBACK".to_string(),
            Err(_) => {
                format!("ROLLBACK TO SAVEPOINT repo_sp_{depth}; RELEASE SAVEPOINT repo_sp_{depth}")
            }
        };
        self.tx_depth -= 1;
        self.conn
            .execute_batch(&finish)
            .map_err(|e| e.to_string())?;
        result
    }
}

/// PeriodTableDeletionOps 适配: 绑定课表查询复用 getAll+filter(同口径
/// get_bound_tables), capture_undo 转调 capture_for_undo(事务内可调, 纯读写)。
impl<S: PrefsStore, F: Fn() -> i64 + Clone> sleepy_core::period_deletion::PeriodTableDeletionOps
    for Repo<S, F>
{
    fn get_period(&mut self, id: i64) -> Result<Option<PeriodTable>, String> {
        Ok(Repo::get_period(self, id))
    }

    fn get_bound_tables(&mut self, id: i64) -> Result<Vec<TimeTable>, String> {
        Ok(self
            .get_all_tables()
            .into_iter()
            .filter(|t| t.period_table_id == Some(id))
            .collect())
    }

    fn capture_undo(&mut self) -> Result<(), String> {
        self.capture_for_undo();
        Ok(())
    }

    fn update_table(&mut self, table: &TimeTable) -> Result<(), String> {
        self.update_table_row(table)
    }

    fn delete_period(&mut self, id: i64) -> Result<(), String> {
        self.delete_period_row(id)
    }
}
/// PolicySaveSink 落库适配(u11q): executePolicyAndSave 编排的持久层
/// (screens/manage/edit_table.rs 接缝)。全部转调本文件已直译的仓库方法,
/// 小组件刷新请求由各仓库方法内部 on_data_changed 产出(基线同口径,
/// VM executePolicyAndSave 的 onFinish 本身不通知); on_finish 留空防双计,
/// 壳层 reload_data 由调用方触发。
impl<S: PrefsStore, F: Fn() -> i64 + Clone> crate::screens::manage::edit_table::PolicySaveSink
    for Repo<S, F>
{
    fn begin_undo_batch(&mut self) {
        self.undo.begin_batch();
    }

    fn end_undo_batch(&mut self) {
        self.undo.end_batch();
    }

    fn get_table(&mut self, id: i64) -> Option<TimeTable> {
        Repo::get_table(self, id)
    }

    fn effective_period(&mut self, table_id: i64) -> Option<PeriodTable> {
        let bound = Repo::get_table(self, table_id)?.period_table_id?;
        self.get_period(bound)
    }

    fn bind_period_table(&mut self, table_id: i64, period_id: Option<i64>) {
        Repo::bind_period_table(self, table_id, period_id);
    }

    fn update_table_remapping_courses(&mut self, table: &TimeTable, previous_time_json: &str) {
        Repo::update_table_remapping_courses(self, table, Some(previous_time_json));
    }

    fn insert_period_table_with_unique_name(
        &mut self,
        name: &str,
        default_name: &str,
        time_json: &str,
        nodes_per_day: i32,
        smart_config_json: &str,
    ) -> i64 {
        Repo::insert_period_table_with_unique_name(
            self,
            name,
            default_name,
            time_json,
            nodes_per_day,
            smart_config_json,
        )
    }

    fn update_period_table(&mut self, period: &PeriodTable) {
        Repo::update_period_table_content(self, period);
    }

    fn update_table(&mut self, table: &TimeTable) {
        Repo::update_table_checked(self, table);
    }

    fn on_finish(&mut self) {}
}

#[cfg(test)]
mod g14c_187_188_undo_redo_failure_tests {
    //! G14C-187/G14C-188 验收: 撤销及重做失败(apply_snapshot 内部 panic)后,
    //! restoring 标志必须复位(对位 finally), 下一次写动作仍能正常捕获快照,
    //! 不会被卡死的 restoring=true 永久抑制。
    use super::*;
    use sleepy_core::prefs::store::JsonFilePrefs;

    fn test_repo() -> Repo<JsonFilePrefs, fn() -> i64> {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        Repo::new(conn, prefs, (|| 1_700_000_000_000) as fn() -> i64)
    }

    fn base_table() -> TimeTable {
        TimeTable {
            name: "甲".to_owned(),
            start_date: "2026-09-07".to_owned(),
            max_week: 20,
            nodes_per_day: 12,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..TimeTable::default()
        }
    }

    /// 构造一条引用不存在表 id 的孤儿课, 插回时触犯 FOREIGN KEY 约束,
    /// insert_keep_id 的 `.expect` panic, 对位"异常恢复"场景。
    fn orphan_course(table_id: i64) -> Course {
        Course {
            table_id,
            group_id: "g-orphan".to_owned(),
            course_name: "坏课".to_owned(),
            day: 1,
            start_node: 1,
            step: 1,
            start_week: 1,
            end_week: 1,
            ..Course::default()
        }
    }

    #[test]
    fn restore_failure_resets_restoring_flag_and_capture_still_works_afterwards() {
        let mut repo = test_repo();
        repo.insert_table(base_table()).unwrap();
        // 人工压入一条会在 applySnapshot 阶段触发外键违例的损坏快照,
        // 绕开 insert_table 这条正常路径, 直接命中 restore_last_snapshot。
        repo.undo
            .capture_tables(Vec::new(), vec![orphan_course(99_999)], None);
        assert!(repo.undo.has_snapshot());

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            repo.restore_last_snapshot();
        }));
        assert!(
            result.is_err(),
            "损坏快照应当令 restore_last_snapshot panic"
        );
        assert!(
            !repo.undo.restoring(),
            "finally 语义: panic 后 restoring 必须复位为 false"
        );

        // 复位后下一次写动作仍能正常捕获 — 不被卡死的 restoring 永久抑制。
        repo.insert_table(TimeTable {
            name: "乙".to_owned(),
            created_at: 200,
            ..base_table()
        })
        .unwrap();
        assert!(
            repo.undo.has_snapshot(),
            "撤销失败后下一次修改仍应被捕获进撤销栈"
        );
    }

    #[test]
    fn redo_failure_resets_restoring_flag_and_capture_still_works_afterwards() {
        let mut repo = test_repo();
        repo.insert_table(base_table()).unwrap();
        // 人工压入一条损坏快照到 redo 栈, 复现 redoLastUndo 失败路径。
        repo.undo.record_redo(UndoSnapshot {
            period_tables: Vec::new(),
            tables: Vec::new(),
            courses: vec![orphan_course(99_999)],
            default_table_id: None,
        });
        assert!(repo.undo.has_redo_snapshot());

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            repo.redo_last_undo();
        }));
        assert!(result.is_err(), "损坏快照应当令 redo_last_undo panic");
        assert!(
            !repo.undo.restoring(),
            "finally 语义: panic 后 restoring 必须复位为 false"
        );

        repo.insert_table(TimeTable {
            name: "丙".to_owned(),
            created_at: 300,
            ..base_table()
        })
        .unwrap();
        assert!(
            repo.undo.has_snapshot(),
            "重做失败后下一次修改仍应被捕获进撤销栈"
        );
    }
}

#[cfg(test)]
mod period_table_deletion_tests {
    //! PeriodTableDeletion.kt(34 行, b356e2349)接线验收: 仓库层
    //! delete_period_table 对 only_if_unbound / 绑定冻结 / 撤销的覆盖。
    use super::*;
    use sleepy_core::prefs::store::JsonFilePrefs;

    fn test_repo() -> Repo<JsonFilePrefs, fn() -> i64> {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        Repo::new(conn, prefs, (|| 1_700_000_000_000) as fn() -> i64)
    }

    fn base_period() -> PeriodTable {
        PeriodTable {
            name: "共享作息".to_owned(),
            nodes_per_day: 8,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        }
    }

    fn base_table() -> TimeTable {
        TimeTable {
            name: "甲".to_owned(),
            start_date: "2026-09-07".to_owned(),
            max_week: 20,
            nodes_per_day: 12,
            time_json: "stale".to_owned(),
            ..TimeTable::default()
        }
    }

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 9, 10).unwrap()
    }

    #[test]
    fn deletes_bound_table_and_freezes_effective_content() {
        let mut repo = test_repo();
        let period_id = repo.insert_period_table_stamped(base_period());
        let period = repo.get_period(period_id).unwrap();
        let table_id = repo
            .insert_table(TimeTable {
                period_table_id: Some(period_id),
                ..base_table()
            })
            .unwrap();

        let deleted = repo.delete_period_table(period_id, false, today()).unwrap();
        assert!(deleted);
        assert!(repo.get_period(period_id).is_none());

        let table = repo.get_table(table_id).unwrap();
        assert_eq!(table.period_table_id, None);
        let expected = base_table().hydrated_with(Some(&period), today());
        assert_eq!(table.time_json, expected.time_json);
        assert_eq!(table.nodes_per_day, expected.nodes_per_day);
    }

    #[test]
    fn only_if_unbound_refuses_when_still_bound() {
        let mut repo = test_repo();
        let period_id = repo.insert_period_table_stamped(base_period());
        repo.insert_table(TimeTable {
            period_table_id: Some(period_id),
            ..base_table()
        })
        .unwrap();
        let snapshot_count_before = repo.undo.has_snapshot();

        let deleted = repo.delete_period_table(period_id, true, today()).unwrap();
        assert!(!deleted);
        assert!(repo.get_period(period_id).is_some());
        assert_eq!(repo.undo.has_snapshot(), snapshot_count_before);
    }

    #[test]
    fn missing_id_returns_false() {
        let mut repo = test_repo();
        let deleted = repo.delete_period_table(99_999, false, today()).unwrap();
        assert!(!deleted);
    }

    #[test]
    fn undo_restores_deleted_period_table() {
        let mut repo = test_repo();
        let period_id = repo.insert_period_table_stamped(base_period());
        let table_id = repo
            .insert_table(TimeTable {
                period_table_id: Some(period_id),
                ..base_table()
            })
            .unwrap();

        let deleted = repo.delete_period_table(period_id, false, today()).unwrap();
        assert!(deleted);

        assert!(repo.restore_last_snapshot());
        assert!(repo.get_period(period_id).is_some());
        let table = repo.get_table(table_id).unwrap();
        assert_eq!(table.period_table_id, Some(period_id));
    }
}
