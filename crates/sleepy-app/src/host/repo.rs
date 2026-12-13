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
//! TableSelection.kt resolveSelectedTableId 全文逐行。
//! ScheduleImportStore 适配语义对位 jw-1 闭批 MemStore 参考实现
//! (pipeline_preview.rs:121): 裸 DAO 写 + 显式 capture_undo;
//! 事务 atomic 以 BEGIN/SAVEPOINT 对位 db.withTransaction(可嵌套)。
//! hue 落库消费 theme::course_color::WriteGlue 单点 + SqlCourseColorDao。

use rusqlite::Connection;
use sleepy_core::conflict::prune_conflict_default_top;
use sleepy_core::migration::database::{
    CourseDao, ImportDraftDao, PeriodTableDao, SqliteDaos, TimeTableDao,
};
use sleepy_core::model::{Course, CourseColor, PeriodTable, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};
use sleepy_core::undo::{UndoManager, UndoSnapshot};
use sleepy_jw::pipeline::preview::ScheduleImportStore;

use crate::theme::course_color::{CourseColorDao, WriteGlue};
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
        let mut stmt = self
            .conn
            .prepare("SELECT groupId, hue FROM course_colors WHERE tableKey = ?1")
            .expect("course_colors getHueMap prepare failed");
        let rows = stmt
            .query_map([table_key], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f32>(1)?)))
            .expect("course_colors getHueMap failed");
        rows.map(|r| r.expect("course_colors row failed")).collect()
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
            .expect("course_colors getHue failed")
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
}

impl<S: PrefsStore, F: Fn() -> i64 + Clone> Repo<S, F> {
    pub fn new(conn: Connection, prefs: AppPrefs<S>, now: F) -> Self {
        let mut undo = UndoManager::new();
        undo.apply_max_depth(prefs.get_undo_depth());
        Self { conn, prefs, now, undo, os_dark: false, tx_depth: 0 }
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
        self.get_all_period_tables().into_iter().find(|p| p.id == id)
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

    /// setDefault(:507-514): 导航动作不捕获快照。
    pub fn set_default(&mut self, id: i64) -> Result<(), String> {
        self.set_default_sql(id);
        Ok(())
    }

    /// deleteTable(:491-505)。返回孤儿课程 id(宿主取消课前闹钟, 平台面 CI)。
    pub fn delete_table(&mut self, id: i64) -> Vec<i64> {
        self.capture_for_undo();
        let orphan_ids: Vec<i64> = self.get_courses(id).iter().map(|c| c.id).collect();
        self.conn
            .execute("DELETE FROM time_tables WHERE id = ?1", rusqlite::params![id])
            .expect("time_tables deleteById failed");
        self.prefs.clear_holiday_transfers(id);
        orphan_ids
    }

    /// applySnapshot(:54-68): 事务内三表清空 → period→table→course 重插 → default。
    fn apply_snapshot(&mut self, snap: &UndoSnapshot) {
        let tx = self.conn.unchecked_transaction().expect("undo transaction begin failed");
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

    /// restoreLastSnapshot(:71-85)。
    pub fn restore_last_snapshot(&mut self) -> bool {
        let Some(undo_snap) = self.undo.poll() else { return false };
        let redo_snap = self.snapshot_current();
        self.undo.set_restoring(true);
        self.apply_snapshot(&undo_snap);
        self.undo.set_restoring(false);
        self.undo.record_redo(redo_snap);
        self.prune_default_top_prefs();
        true
    }

    /// redoLastUndo(:88-104)。
    pub fn redo_last_undo(&mut self) -> bool {
        let Some(redo_snap) = self.undo.poll_redo() else { return false };
        let undo_snap = self.snapshot_current();
        self.undo.set_restoring(true);
        self.apply_snapshot(&redo_snap);
        self.undo.set_restoring(false);
        self.undo.reinsert_for_redo_symmetry(undo_snap);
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
        let pruned = prune_conflict_default_top(&stored_map, &all_courses, default_time_json.as_deref());
        if pruned.len() != stored.len() {
            let next: indexmap::IndexMap<String, i64> = pruned.into_iter().collect();
            self.prefs.set_conflict_default_top(next);
        }
    }

    /// persistNewGroupHues 装配: prefs 模式 + 主题 anchor → WriteGlue 单点。
    fn persist_hues(&mut self, courses: &[Course]) {
        let mode = self.prefs.get_course_color_mode();
        let anchor = resolve_anchor_from_prefs(&self.prefs, &FixedOs(self.os_dark));
        let mut dao = SqlCourseColorDao::new(&self.conn);
        WriteGlue::persist_new_group_hues(mode, anchor, &mut dao, courses);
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
                    t.name, t.start_date, t.max_week, t.nodes_per_day, t.time_json, t.color,
                    t.is_default, t.smart_config_json, t.created_at, t.period_table_id,
                    t.pre_bind_snapshot_json, t.reminder_enabled, t.reminder_override,
                    t.import_source_json, t.jw_school_source_json, t.jw_school_source_verified,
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
                    p.name, p.nodes_per_day, p.time_json, p.smart_config_json,
                    p.combo_schedule_json, p.created_at, p.updated_at, p.id,
                ],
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
                    c.group_id, c.table_id, c.course_name, c.teacher, c.room, c.note, c.alias,
                    c.day, c.start_node, c.step, c.start_week, c.end_week, c.week_type, c.color,
                    c.color_mode, c.own_time, c.is_irregular_node,
                    c.start_time, c.end_time, c.credit, c.level, c.fixed_date, c.selected_weeks,
                    c.id,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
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
        self.tx_depth += 1;
        let depth = self.tx_depth;
        let begin = if depth == 1 {
            "BEGIN IMMEDIATE".to_string()
        } else {
            format!("SAVEPOINT repo_sp_{depth}")
        };
        self.conn.execute_batch(&begin).map_err(|e| e.to_string())?;
        let result = block(self);
        let finish = match &result {
            Ok(_) if depth == 1 => "COMMIT".to_string(),
            Ok(_) => format!("RELEASE SAVEPOINT repo_sp_{depth}"),
            Err(_) if depth == 1 => "ROLLBACK".to_string(),
            Err(_) => format!("ROLLBACK TO SAVEPOINT repo_sp_{depth}; RELEASE SAVEPOINT repo_sp_{depth}"),
        };
        self.tx_depth -= 1;
        self.conn.execute_batch(&finish).map_err(|e| e.to_string())?;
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
        Ok(TimeTableDao::insert(&mut SqliteDaos::new(&self.conn), table))
    }

    fn insert_courses(&mut self, courses: &[Course]) -> Result<(), String> {
        let mut daos = SqliteDaos::new(&self.conn);
        for c in courses {
            CourseDao::insert(&mut daos, c.clone());
        }
        Ok(())
    }

    fn insert_period_table(&mut self, period: PeriodTable) -> Result<i64, String> {
        Ok(PeriodTableDao::insert(&mut SqliteDaos::new(&self.conn), period))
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