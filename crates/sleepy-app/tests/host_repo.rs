//! host-runtime 义务 11 (数据管线之 repo): ScheduleRepository 宿主装配面。
//! 冻结基线 b356e2349:
//! - ScheduleRepository.kt:38-45 captureForUndo(tables/courses/defaultId/periodTables);
//!   :253-261 insertTable(requirePositiveWeekCount → capture → insert →
//!   isDefault||count==1 setDefault); :507-514 setDefault 不捕获快照;
//!   :491-505 deleteTable(capture → 孤儿课程 id 先取 → deleteById CASCADE →
//!   clearHolidayTransfers); TimeTableDao.kt:50 setDefault SQL 整列表达式。
//! - TableSelection.kt resolveSelectedTableId 全文逐行(默认表变更优先 →
//!   preserveSelection → default ?: first)。
//! - NewTableImport.kt importNewTableAtomically(绑定存在闸 → capture →
//!   isFirst → 私有作息插入 → isDefault=isFirst → keepGroups 分叉 → hue →
//!   isFirst setDefault)。
//!   DAO 生产面消费 core SqliteDaos 单点; jw 管线单点经 ScheduleImportStore
//!   接入(duplicate/append/update 三入口); 撤回快照消费 core UndoManager。

use std::cell::Cell;
use std::rc::Rc;

use sleepy_app::host::repo::{resolve_selected_table_id, Repo};
use sleepy_core::db::open_memory;
use sleepy_core::migration::database::{CourseDao, SqliteDaos};
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
use sleepy_jw::pipeline::preview::ScheduleImportStore;

fn clock() -> (Rc<Cell<i64>>, impl Fn() -> i64 + Clone) {
    let cell = Rc::new(Cell::new(1_700_000_000_000_i64));
    let c = cell.clone();
    (cell, move || c.get())
}

fn repo() -> Repo<JsonFilePrefs, impl Fn() -> i64 + Clone> {
    let (_t, now) = clock();
    Repo::new(
        open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        now,
    )
}

fn table(name: &str, created_at: i64, is_default: bool) -> TimeTable {
    TimeTable {
        name: name.to_owned(),
        created_at,
        is_default,
        ..TimeTable::default()
    }
}

fn course(
    table_id: i64,
    name: &str,
    group_id: &str,
    day: i32,
    start_node: i32,
    start_week: i32,
) -> Course {
    Course {
        table_id,
        course_name: name.to_owned(),
        group_id: group_id.to_owned(),
        day,
        start_node,
        start_week,
        ..Course::default()
    }
}

#[test]
fn insert_table_zero_weeks_panics_before_any_write() {
    let mut r = repo();
    let bad = TimeTable {
        max_week: 0,
        ..table("坏表", 1, false)
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.insert_table(bad)));
    assert!(result.is_err(), "require(maxWeek > 0) 对位 require 异常");
    assert!(r.get_all_tables().is_empty());
    assert!(!r.undo().has_snapshot(), "守卫先行, 不得留快照");
}

#[test]
fn first_table_becomes_default_even_without_flag() {
    let mut r = repo();
    let id = r.insert_table(table("首表", 100, false)).unwrap();
    assert!(id > 0);
    let stored = r.get_table(id).unwrap();
    assert!(stored.is_default, "tableDao.count()==1 → setDefault");
    assert_eq!(r.get_default_table().map(|t| t.id), Some(id));
    assert!(r.undo().has_snapshot(), "insertTable 先 captureForUndo");
}

#[test]
fn second_table_keeps_default_untouched() {
    let mut r = repo();
    let first = r.insert_table(table("甲", 100, false)).unwrap();
    let second = r.insert_table(table("乙", 200, false)).unwrap();
    assert!(!r.get_table(second).unwrap().is_default);
    assert_eq!(r.get_default_table().map(|t| t.id), Some(first));
}

#[test]
fn explicit_default_flag_switches_default() {
    let mut r = repo();
    let first = r.insert_table(table("甲", 100, false)).unwrap();
    let second = r.insert_table(table("乙", 200, true)).unwrap();
    assert_eq!(r.get_default_table().map(|t| t.id), Some(second));
    assert!(
        !r.get_table(first).unwrap().is_default,
        "setDefault 是整列表达式, 旧默认清零"
    );
}

#[test]
fn set_default_is_navigation_no_undo_capture() {
    let mut r = repo();
    let a = r.insert_table(table("甲", 100, false)).unwrap();
    let b = r.insert_table(table("乙", 200, false)).unwrap();
    let depth = r.undo_mut().poll().is_some();
    assert!(depth);
    // 重建深度基线: 连续 poll 直到空。
    while r.undo_mut().poll().is_some() {}
    r.set_default(b).unwrap();
    assert!(!r.undo().has_snapshot(), "v7.10.16i 切表是导航动作不捕获");
    assert_eq!(r.get_default_table().map(|t| t.id), Some(b));
    assert!(!r.get_table(a).unwrap().is_default);
}

#[test]
fn capture_for_undo_snapshots_four_faces() {
    let mut r = repo();
    let a = r.insert_table(table("甲", 100, false)).unwrap();
    let mut p = PeriodTable {
        name: "作息".to_owned(),
        created_at: 5,
        updated_at: 5,
        ..PeriodTable::default()
    };
    p.id = {
        let mut daos = SqliteDaos::new(r.connection());
        sleepy_core::migration::database::PeriodTableDao::insert(&mut daos, p.clone())
    };
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert(&mut daos, course(a, "数学", "g1", 1, 1, 1));
    }
    while r.undo_mut().poll().is_some() {}
    r.capture_for_undo();
    let snap = r.undo_mut().poll().expect("capture 应落栈");
    assert_eq!(snap.tables.len(), 1);
    assert_eq!(snap.courses.len(), 1);
    assert_eq!(snap.period_tables.len(), 1);
    assert_eq!(snap.default_table_id, Some(a));
}

#[test]
fn delete_table_cascades_courses_and_clears_transfers() {
    let mut r = repo();
    let a = r.insert_table(table("甲", 100, false)).unwrap();
    let b = r.insert_table(table("乙", 200, false)).unwrap();
    let cid = {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert(&mut daos, course(a, "数学", "g1", 1, 1, 1))
    };
    let d = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    r.prefs_mut().set_holiday_transfers(
        a,
        vec![HolidayTransferEntry {
            source_date: d("2026-10-01"),
            target_date: d("2026-09-28"),
            segment_id: "seg".to_owned(),
        }],
    );
    let orphans = r.delete_table(a);
    assert_eq!(orphans, vec![cid], "删除前先取孤儿课程 id(闹钟取消消费)");
    assert!(r.get_table(a).is_none());
    assert!(r.get_courses(a).is_empty(), "外键 CASCADE 级联删课程");
    assert_eq!(r.get_all_courses().len(), 0);
    assert!(
        r.prefs_mut().get_holiday_transfers(a).is_empty(),
        "issue#44 调休映射同步清"
    );
    assert!(r.get_table(b).is_some());
}

#[test]
fn selection_default_change_wins_over_everything() {
    let mut ts = vec![table("甲", 100, false), table("乙", 200, true)];
    ts[0].id = 1;
    ts[1].id = 2;
    // 默认表 2 与上次默认 1 不同 → 直接选 2, 即使 preserveSelection 且旧选中健在。
    assert_eq!(
        resolve_selected_table_id(&ts, Some(1), Some(1), true),
        Some(2)
    );
}

#[test]
fn selection_preserve_keeps_manual_choice_when_default_unchanged() {
    let mut ts = vec![table("甲", 100, true), table("乙", 200, false)];
    ts[0].id = 1;
    ts[1].id = 2;
    assert_eq!(
        resolve_selected_table_id(&ts, Some(2), Some(1), true),
        Some(2)
    );
    // preserve=false 且默认未变 → 回到默认。
    assert_eq!(
        resolve_selected_table_id(&ts, Some(2), Some(1), false),
        Some(1)
    );
    // preserve=true 但选中已不在表列 → 默认兜底。
    assert_eq!(
        resolve_selected_table_id(&ts, Some(99), Some(1), true),
        Some(1)
    );
}

#[test]
fn selection_falls_back_to_first_then_none() {
    let mut ts = vec![table("甲", 100, false), table("乙", 200, false)];
    ts[0].id = 7;
    ts[1].id = 8;
    assert_eq!(resolve_selected_table_id(&ts, None, None, false), Some(7));
    assert_eq!(resolve_selected_table_id(&[], None, None, false), None);
    // previousDefault 为 None 且现有默认 → defaultId != null && != previous → 选默认。
    ts[1].is_default = true;
    assert_eq!(resolve_selected_table_id(&ts, Some(7), None, true), Some(8));
}

#[test]
fn duplicate_table_copies_with_new_groups_and_no_source() {
    let mut r = repo();
    let a = r.insert_table(table("甲", 100, false)).unwrap();
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert(&mut daos, course(a, "数学", "g1", 1, 1, 1));
        CourseDao::insert(&mut daos, course(a, "数学", "g1", 3, 3, 1));
        CourseDao::insert(&mut daos, course(a, "物理", "g2", 2, 1, 1));
    }
    let new_id = sleepy_app::screens::manage::tables::confirm_table_copy(&mut r, a, " 副本 ")
        .unwrap()
        .expect("复制应成功");
    let copied = r.get_table(new_id).unwrap();
    assert_eq!(copied.name, "副本");
    assert!(!copied.is_default);
    assert!(copied.jw_school_source_json.is_empty());
    let rows = r.get_courses(new_id);
    assert_eq!(rows.len(), 3);
    let g_math: Vec<&str> = rows
        .iter()
        .filter(|c| c.course_name == "数学")
        .map(|c| c.group_id.as_str())
        .collect();
    assert_eq!(g_math[0], g_math[1], "同组课程共享新组 id");
    assert_ne!(g_math[0], "g1", "组 id 重映射");
    assert!(rows.iter().all(|c| c.table_id == new_id && c.id > 0));
    // 撞名 → Ok(None) 对位 -2。
    assert_eq!(
        sleepy_app::screens::manage::tables::confirm_table_copy(&mut r, a, "副本").unwrap(),
        None
    );
    // 空白名 → Ok(None)。
    assert_eq!(
        sleepy_app::screens::manage::tables::confirm_table_copy(&mut r, a, "  ").unwrap(),
        None
    );
}

#[test]
fn import_new_table_first_is_default_with_private_period() {
    let mut r = repo();
    let t = table("导入表", 0, false);
    let p = PeriodTable {
        name: "私有作息".to_owned(),
        ..PeriodTable::default()
    };
    let courses = vec![course(0, "数学", "", 1, 1, 1)];
    let id =
        sleepy_jw::pipeline::preview::import_new_table(&mut r, t, courses, Some(p), None, false)
            .unwrap();
    let stored = r.get_table(id).unwrap();
    assert!(stored.is_default, "isFirst → isDefault=true + setDefault");
    let bound = stored.period_table_id.expect("私有作息应插入并绑定");
    assert_eq!(r.get_period(bound).unwrap().name, "私有作息");
    let rows = r.get_courses(id);
    assert_eq!(rows.len(), 1);
    assert!(
        !rows[0].group_id.is_empty(),
        "非 keepGroups → 组 id 规范化生成"
    );
    assert!(r.undo().has_snapshot());
}

#[test]
fn import_new_table_binding_missing_fails_atomically() {
    let mut r = repo();
    let t = table("导入表", 0, false);
    let err = sleepy_jw::pipeline::preview::import_new_table(
        &mut r,
        t,
        vec![course(0, "数学", "", 1, 1, 1)],
        None,
        Some(999),
        false,
    )
    .unwrap_err();
    assert_eq!(err, "Selected period table no longer exists");
    assert!(r.get_all_tables().is_empty(), "atomic 整体回滚");
    assert!(
        !r.undo().has_snapshot(),
        "绑定存在闸先于 captureUndo, 失败路径零快照"
    );
}

#[test]
fn import_new_table_second_table_not_default() {
    let mut r = repo();
    r.insert_table(table("已有", 100, false)).unwrap();
    let id = sleepy_jw::pipeline::preview::import_new_table(
        &mut r,
        table("二表", 0, false),
        vec![course(0, "英语", "", 2, 1, 1)],
        None,
        None,
        false,
    )
    .unwrap();
    assert!(!r.get_table(id).unwrap().is_default);
}

#[test]
fn failed_begin_keeps_retries_at_root_depth() {
    let mut r = repo();
    r.connection().execute_batch("BEGIN").unwrap();
    for _ in 0..2 {
        // A leaked depth would allow a SAVEPOINT inside this unrelated transaction.
        assert!(r.atomic(|_| Ok(())).is_err());
    }
    r.connection().execute_batch("ROLLBACK").unwrap();
    r.atomic(|outer| {
        assert!(!outer.connection().is_autocommit());
        outer.atomic(|_| Ok(()))
    })
    .unwrap();
    assert!(r.connection().is_autocommit());
}

#[test]
fn atomic_rollback_restores_db_rows() {
    let mut r = repo();
    let a = r.insert_table(table("甲", 100, false)).unwrap();
    let before_tables = r.get_all_tables();
    let result: Result<(), String> = ScheduleImportStore::atomic(&mut r, |s| {
        s.insert_table(table("乙", 200, false))?;
        Err("boom".to_owned())
    });
    assert!(result.is_err());
    assert_eq!(r.get_all_tables(), before_tables, "失败整体回滚");
    assert!(r.get_table(a).is_some());
}

#[test]
fn store_get_courses_orders_by_day_node_week() {
    let mut r = repo();
    let a = r.insert_table(table("甲", 100, false)).unwrap();
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert(&mut daos, course(a, "晚", "g", 2, 1, 1));
        CourseDao::insert(&mut daos, course(a, "早", "g", 1, 3, 1));
        CourseDao::insert(&mut daos, course(a, "更早", "g", 1, 1, 5));
        CourseDao::insert(&mut daos, course(a, "最早", "g", 1, 1, 1));
    }
    let names: Vec<String> = ScheduleImportStore::get_courses(&mut r, a)
        .iter()
        .map(|c| c.course_name.clone())
        .collect();
    assert_eq!(
        names,
        vec!["最早", "更早", "早", "晚"],
        "CourseDao.getByTable ORDER BY day,startNode,startWeek"
    );
}

#[test]
fn store_get_all_tables_orders_created_at_desc() {
    let mut r = repo();
    r.insert_table(table("旧", 100, false)).unwrap();
    r.insert_table(table("新", 300, false)).unwrap();
    r.insert_table(table("中", 200, false)).unwrap();
    let names: Vec<String> = ScheduleImportStore::get_all_tables(&mut r)
        .iter()
        .map(|t| t.name.clone())
        .collect();
    assert_eq!(names, vec!["新", "中", "旧"]);
}

#[test]
fn restore_last_snapshot_recovers_rows_default_and_redo() {
    // 基线 :71-85 restoreLastSnapshot: poll → snapshotCurrent 入 redo →
    // restoring=true 包 applySnapshot(course/table/period deleteAll →
    // period→table→course 顺序重插 → setDefault) → recordRedo。
    let mut r = repo();
    let a = r.insert_table(table("甲", 100, false)).unwrap();
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert(&mut daos, course(a, "数学", "g1", 1, 1, 1));
    }
    // delete_table 自带 captureForUndo — 栈顶快照 = 删除前(甲表+课程)。
    r.delete_table(a);
    assert!(r.get_all_tables().is_empty());
    assert!(r.restore_last_snapshot(), "有快照可撤回");
    assert_eq!(r.get_all_tables().len(), 1);
    assert_eq!(r.get_all_courses().len(), 1);
    assert_eq!(r.get_default_table().map(|t| t.id), Some(a));
    assert!(r.undo().has_redo_snapshot(), "撤回前库态入 redo 槽");
    assert!(r.redo_last_undo(), "redo 恢复回空库");
    assert!(r.get_all_tables().is_empty());
    assert!(r.undo().has_snapshot(), "redo 对称回填 undo");
    assert!(r.restore_last_snapshot());
    assert_eq!(r.get_all_tables().len(), 1);
}

#[test]
fn restore_on_empty_stack_returns_false() {
    let mut r = repo();
    assert!(!r.restore_last_snapshot());
    assert!(!r.redo_last_undo());
}
// ==================== u11p 编辑课表保存落库面 ====================
// 基线 ScheduleRepository.kt:453-489 updateTableRemappingCourses /
// :605-625 bindPeriodTable / :627-651 updatePeriodTable(边缘保身份) /
// :347-364 updateTableMetadata / :373-391 updateTableMetadataWithPeriodTable /
// :402-442 updateTableMetadataAndBind / :559-565 insertPeriodTable。

fn tj(rows: &[(i32, &str, &str)]) -> String {
    rows.iter()
        .map(|(n, s, e)| format!("{{\"node\":{n},\"start\":\"{s}\",\"end\":\"{e}\"}}"))
        .collect::<Vec<_>>()
        .join(",")
        .trim()
        .to_string()
        .pipe_array()
}

trait PipeArray {
    fn pipe_array(self) -> String;
}
impl PipeArray for String {
    fn pipe_array(self) -> String {
        format!("[{self}]")
    }
}

#[test]
fn remapping_save_moves_regular_courses_by_absolute_time() {
    // 基线 :453-489: 16→12 节后课程不能停在旧节次 — remapCourseNodes
    // 按旧表钟点在新表找重叠区间; ownTime 课 timeToNode 直接定位。
    let mut r = repo();
    let old_json = tj(&[
        (1, "08:00", "08:45"),
        (2, "08:55", "09:40"),
        (3, "10:00", "10:45"),
    ]);
    let id = r
        .insert_table(TimeTable {
            name: "甲".into(),
            time_json: old_json.clone(),
            nodes_per_day: 3,
            ..table("甲", 100, false)
        })
        .unwrap();
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert(
            &mut daos,
            Course {
                step: 2,
                ..course(id, "连堂", "g1", 1, 2, 1)
            },
        );
        CourseDao::insert(
            &mut daos,
            Course {
                own_time: true,
                start_time: "08:00".into(),
                end_time: "08:45".into(),
                ..course(id, "自带钟点", "g2", 2, 3, 1)
            },
        );
    }
    // 新表首节挪到原第二节钟点 → 连堂 2..3 → 1..2; ownTime 08:00-08:45 → 1。
    let new_json = tj(&[(1, "08:55", "09:40"), (2, "10:00", "10:45")]);
    let updated = TimeTable {
        time_json: new_json,
        nodes_per_day: 2,
        ..r.get_table(id).unwrap()
    };
    r.update_table_remapping_courses(&updated, None);
    let courses = r.get_courses(id);
    let regular = courses.iter().find(|c| c.course_name == "连堂").unwrap();
    assert_eq!((regular.start_node, regular.step), (1, 2));
    let own = courses
        .iter()
        .find(|c| c.course_name == "自带钟点")
        .unwrap();
    assert_eq!(
        (own.start_node, own.step),
        (1, 1),
        "ownTime 用 timeToNode 定位"
    );
    assert_eq!(
        r.get_table(id).unwrap().time_json,
        tj(&[(1, "08:55", "09:40"), (2, "10:00", "10:45")])
    );
}

#[test]
fn remapping_save_previous_time_json_overrides_current_hydration() {
    // 复合保存(策略执行): 换绑/解绑后库内水合已不是课程参照的旧时间域,
    // previousTimeJson 显式传入必须赢(:466 previousTimeJson ?: hydrated)。
    let mut r = repo();
    let old_json = tj(&[(1, "08:00", "08:45"), (2, "08:55", "09:40")]);
    let id = r
        .insert_table(TimeTable {
            time_json: old_json.clone(),
            ..table("甲", 100, false)
        })
        .unwrap();
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert(
            &mut daos,
            Course {
                step: 1,
                ..course(id, "课", "g", 1, 2, 1)
            },
        );
    }
    // 库内现值已被策略改成新表 — 若不传 previous 会拿新表当旧域, 重映射失真。
    let new_json = tj(&[(1, "09:00", "09:45")]);
    let updated = TimeTable {
        time_json: new_json.clone(),
        ..r.get_table(id).unwrap()
    };
    r.update_table_row_for_test(&updated);
    r.update_table_remapping_courses(&updated, Some(&old_json));
    let c = &r.get_courses(id)[0];
    assert_eq!(
        c.start_node, 1,
        "08:55-09:40 与 09:00-09:45 重叠 → 新表 1 节"
    );
}

#[test]
fn remapping_save_keeps_edge_course_identity() {
    // :471-476 isIrregularNode 分支: 边缘身份用 remapRenumberedEdgeCourses
    // 迁移, 禁挂到标准节。旧表 before 边缘 1 + 标准 2; 新表插入标准节使
    // before 仍是 1、标准变 2/3 — 边缘课保持节 1。
    let mut r = repo();
    let old_json = "[{\"node\":1,\"start\":\"07:00\",\"end\":\"07:45\",\"edge\":\"before\"},{\"node\":2,\"start\":\"08:00\",\"end\":\"08:45\"}]".to_string();
    let id = r
        .insert_table(TimeTable {
            time_json: old_json.clone(),
            ..table("甲", 100, false)
        })
        .unwrap();
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert(
            &mut daos,
            Course {
                is_irregular_node: true,
                step: 1,
                ..course(id, "早课", "g", 1, 1, 1)
            },
        );
    }
    let new_json = "[{\"node\":1,\"start\":\"07:10\",\"end\":\"07:55\",\"edge\":\"before\"},{\"node\":2,\"start\":\"08:00\",\"end\":\"08:45\"}]".to_string();
    let updated = TimeTable {
        time_json: new_json,
        ..r.get_table(id).unwrap()
    };
    r.update_table_remapping_courses(&updated, None);
    let c = &r.get_courses(id)[0];
    assert_eq!(c.start_node, 1, "同稿改钟按组内序迁移, 不挂标准节");
}

#[test]
fn bind_period_first_bind_snapshots_and_unbind_restores() {
    // :605-625: 首绑存 {t,n,s} 快照; 解绑恢复兼容列并清快照; 悬空拒绝;
    // 无效动作不拍撤回快照。
    let mut r = repo();
    let compat = tj(&[(1, "08:00", "08:45")]);
    let id = r
        .insert_table(TimeTable {
            time_json: compat.clone(),
            nodes_per_day: 1,
            ..table("甲", 100, false)
        })
        .unwrap();
    let pid = sleepy_core::migration::database::PeriodTableDao::insert(
        &mut SqliteDaos::new(r.connection()),
        PeriodTable {
            name: "共享".into(),
            time_json: tj(&[(1, "09:00", "09:45")]),
            ..PeriodTable::default()
        },
    );
    let undo_before = r.undo().has_snapshot();
    r.bind_period_table(id, Some(999));
    assert_eq!(
        r.get_table(id).unwrap().period_table_id,
        None,
        "悬空目标拒绝"
    );
    r.bind_period_table(id, Some(pid));
    let bound = r.get_table(id).unwrap();
    assert_eq!(bound.period_table_id, Some(pid));
    assert!(
        bound.pre_bind_snapshot_json.contains("08:00"),
        "首绑存兼容列快照"
    );
    assert_eq!(bound.time_json, compat, "绑定不动兼容列");
    assert!(r.undo().has_snapshot(), "有效绑定拍撤回快照");
    let _ = undo_before;
    r.bind_period_table(id, None);
    let unbound = r.get_table(id).unwrap();
    assert_eq!(unbound.period_table_id, None);
    assert_eq!(unbound.time_json, compat, "解绑恢复绑定前兼容列");
    assert!(unbound.pre_bind_snapshot_json.is_empty());
}

#[test]
fn update_period_table_remaps_bound_edge_courses_and_stamps() {
    // :627-651: 共享表写入前, 全部绑定课表的边缘课按顺延迁移; updatedAt 盖章。
    let (t, now) = clock();
    let mut r = Repo::new(
        open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        now,
    );
    let old_shared = "[{\"node\":1,\"start\":\"07:00\",\"end\":\"07:45\",\"edge\":\"before\"},{\"node\":2,\"start\":\"08:00\",\"end\":\"08:45\"}]".to_string();
    let pid = sleepy_core::migration::database::PeriodTableDao::insert(
        &mut SqliteDaos::new(r.connection()),
        PeriodTable {
            name: "共享".into(),
            time_json: old_shared.clone(),
            nodes_per_day: 2,
            ..PeriodTable::default()
        },
    );
    let id = r.insert_table(table("甲", 100, false)).unwrap();
    r.bind_period_table(id, Some(pid));
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert(
            &mut daos,
            Course {
                is_irregular_node: true,
                step: 1,
                ..course(id, "早课", "g", 1, 1, 1)
            },
        );
    }
    t.set(1_800_000_000_000);
    // 新增一个 before 边缘 → 旧 before 1 顺延为 2; 边缘课身份跟着走。
    let new_shared = "[{\"node\":1,\"start\":\"06:30\",\"end\":\"06:50\",\"edge\":\"before\"},{\"node\":2,\"start\":\"07:00\",\"end\":\"07:45\",\"edge\":\"before\"},{\"node\":3,\"start\":\"08:00\",\"end\":\"08:45\"}]".to_string();
    r.update_period_table_content(&PeriodTable {
        id: pid,
        time_json: new_shared,
        nodes_per_day: 3,
        ..r.get_period(pid).unwrap()
    });
    assert_eq!(
        r.get_courses(id)[0].start_node,
        2,
        "边缘课随标准上界顺延保身份"
    );
    assert_eq!(r.get_period(pid).unwrap().updated_at, 1_800_000_000_000);
}

#[test]
fn metadata_and_period_double_write_keeps_binding_columns() {
    // :373-391: 元数据只写 name/startDate/maxWeek; 绑定关系/兼容列零触碰;
    // 共享表内容走边缘保身份路径; 一次快照。
    let mut r = repo();
    let pid = sleepy_core::migration::database::PeriodTableDao::insert(
        &mut SqliteDaos::new(r.connection()),
        PeriodTable {
            name: "共享".into(),
            time_json: tj(&[(1, "09:00", "09:45")]),
            ..PeriodTable::default()
        },
    );
    let id = r.insert_table(table("甲", 100, false)).unwrap();
    r.bind_period_table(id, Some(pid));
    let before = r.get_table(id).unwrap();
    let edited = TimeTable {
        name: "改名".into(),
        start_date: "2026-09-07".into(),
        max_week: 18,
        time_json: "垃圾时间域也不许写进兼容列".into(),
        ..before.clone()
    };
    let new_shared = tj(&[(1, "10:00", "10:45")]);
    r.update_table_metadata_with_period_table(
        &edited,
        &PeriodTable {
            id: pid,
            time_json: new_shared.clone(),
            ..r.get_period(pid).unwrap()
        },
    );
    let after = r.get_table(id).unwrap();
    assert_eq!(after.name, "改名");
    assert_eq!(after.max_week, 18);
    assert_eq!(after.time_json, before.time_json, "兼容列零触碰");
    assert_eq!(after.period_table_id, Some(pid));
    assert_eq!(r.get_period(pid).unwrap().time_json, new_shared);
}

#[test]
fn metadata_and_bind_unbind_writes_edited_time_domain() {
    // :402-442 解绑分支: restoredForUnbind 恢复快照后, 用户本次编辑的
    // 时间域必须叠上去(编辑区展示的就是兼容列, 改动是解绑后的真值)。
    let mut r = repo();
    let compat = tj(&[(1, "08:00", "08:45")]);
    let pid = sleepy_core::migration::database::PeriodTableDao::insert(
        &mut SqliteDaos::new(r.connection()),
        PeriodTable {
            name: "共享".into(),
            time_json: tj(&[(1, "09:00", "09:45")]),
            ..PeriodTable::default()
        },
    );
    let id = r
        .insert_table(TimeTable {
            time_json: compat.clone(),
            nodes_per_day: 1,
            ..table("甲", 100, false)
        })
        .unwrap();
    r.bind_period_table(id, Some(pid));
    let edited_json = tj(&[(1, "08:10", "08:55"), (2, "09:05", "09:50")]);
    let edited = TimeTable {
        name: "解绑后".into(),
        time_json: edited_json.clone(),
        nodes_per_day: 2,
        ..r.get_table(id).unwrap()
    };
    r.update_table_metadata_and_bind(&edited, None, None);
    let after = r.get_table(id).unwrap();
    assert_eq!(after.period_table_id, None);
    assert_eq!(
        after.time_json, edited_json,
        "解绑叠用户编辑时间域, 不回旧快照值"
    );
    assert_eq!(after.nodes_per_day, 2);
    assert!(after.pre_bind_snapshot_json.is_empty());
    assert_eq!(after.name, "解绑后");
}

#[test]
fn metadata_and_bind_same_binding_no_content_degrades_to_metadata() {
    // :411-415: 绑定与内容都没变 → 退化纯元数据写; 解绑态写时间域。
    let mut r = repo();
    let id = r.insert_table(table("甲", 100, false)).unwrap();
    let edited = TimeTable {
        name: "新名".into(),
        time_json: tj(&[(1, "10:00", "10:45")]),
        ..r.get_table(id).unwrap()
    };
    r.update_table_metadata_and_bind(&edited, None, None);
    let after = r.get_table(id).unwrap();
    assert_eq!(after.name, "新名");
    assert_eq!(after.time_json, edited.time_json, "未绑定 → 时间域即真值");
}

#[test]
fn insert_period_table_stamps_zero_created_at() {
    // :559-565: createdAt==0 → now 盖章 createdAt+updatedAt; 非零原样。
    let (t, now) = clock();
    let mut r = Repo::new(
        open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        now,
    );
    let id = r.insert_period_table_stamped(PeriodTable {
        name: "新作息".into(),
        created_at: 0,
        ..PeriodTable::default()
    });
    let stored = r.get_period(id).unwrap();
    assert_eq!(stored.created_at, 1_700_000_000_000);
    assert_eq!(stored.updated_at, 1_700_000_000_000);
    t.set(1_900_000_000_000);
    let id2 = r.insert_period_table_stamped(PeriodTable {
        name: "带戳".into(),
        created_at: 42,
        updated_at: 0,
        ..PeriodTable::default()
    });
    let stored2 = r.get_period(id2).unwrap();
    assert_eq!(stored2.created_at, 42, "非零 createdAt 原样保留");
    assert_eq!(stored2.updated_at, 0, "已有戳不覆盖 updatedAt");
}

#[test]
fn insert_period_with_unique_name_extends_globally() {
    // ScheduleViewModel:647-659: 课表名∪作息表名全局顺延。
    let mut r = repo();
    r.insert_table(table("作息A", 100, false)).unwrap();
    sleepy_core::migration::database::PeriodTableDao::insert(
        &mut SqliteDaos::new(r.connection()),
        PeriodTable {
            name: "作息A2".into(),
            ..PeriodTable::default()
        },
    );
    let id = r.insert_period_table_with_unique_name(
        "作息A",
        "作息A",
        &tj(&[(1, "08:00", "08:45")]),
        1,
        "",
    );
    assert_eq!(r.get_period(id).unwrap().name, "作息A3");
}
