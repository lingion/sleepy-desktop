//! UndoManagerTest.kt 逐条直译 (基线 b356e2349)。
//! 双栈/深度/禁用/无限/批首拍锚定/restoring 抑制/新写清 redo/快照边界。
//! 安卓 Compose mutableStateOf 单例 → 桌面实例化 struct, 语义逐条保留。

use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::undo::{UndoManager, UndoSnapshot, DEFAULT_MAX_DEPTH};

fn table(id: i64) -> TimeTable {
    TimeTable {
        id,
        name: format!("T{id}"),
        start_date: String::new(),
        ..Default::default()
    }
}

fn empty_snap(default_table_id: Option<i64>) -> UndoSnapshot {
    UndoSnapshot {
        tables: vec![],
        courses: vec![],
        period_tables: vec![],
        default_table_id,
    }
}

#[test]
fn capture_stores_latest_step_and_poll_drains_it() {
    let mut m = UndoManager::new();
    let t = TimeTable {
        id: 1,
        name: "T".into(),
        start_date: "2026-09-01".into(),
        ..Default::default()
    };
    m.capture_tables(vec![t], vec![], Some(1));
    assert!(m.has_snapshot());
    let snap = m.poll().unwrap();
    assert_eq!(snap.default_table_id, Some(1));
    assert!(!m.has_snapshot()); // poll 即弹栈顶(栈空后无步可退)
    assert!(m.poll().is_none()); // 二次 poll 为空
}

#[test]
fn latest_capture_becomes_newest_step_on_stack() {
    let mut m = UndoManager::new();
    m.capture_tables(vec![], vec![], None);
    m.capture_tables(vec![table(9)], vec![], Some(9));
    let snap = m.poll().unwrap();
    assert_eq!(snap.tables.len(), 1);
    assert_eq!(snap.tables[0].id, 9);
}

#[test]
fn restoring_flag_suppresses_capture() {
    let mut m = UndoManager::new();
    m.set_restoring(true);
    m.capture_tables(vec![], vec![], None);
    assert!(!m.has_snapshot()); // 恢复期间不生成快照
}

#[test]
fn begin_batch_recaptures_only_once_per_batch() {
    let mut m = UndoManager::new();
    m.begin_batch();
    m.capture_tables(vec![table(1)], vec![], Some(1));
    m.capture_tables(vec![table(2)], vec![], Some(2));
    // 批内多次 capture 只保留第一次 — 复合动作整批回退到动作前
    assert_eq!(m.poll().unwrap().tables[0].id, 1);
    assert!(!m.has_snapshot());
    m.end_batch();
}

#[test]
fn stale_snapshot_from_previous_action_is_not_reused_by_new_batch() {
    // 动作A留旧快照 → 动作B开批 → 首拍必须锚定动作B开始前, 旧快照不得复用。
    let mut m = UndoManager::new();
    m.capture_tables(vec![table(1)], vec![], Some(1));
    m.begin_batch();
    m.capture_tables(vec![table(1), table(2)], vec![], Some(1));
    let snap = m.poll().unwrap();
    assert!(snap.tables.iter().any(|t| t.id == 2)); // 撤回只回退动作B, 副本保留
    m.end_batch();
}

#[test]
fn single_write_after_another_action_recaptures_fresh() {
    let mut m = UndoManager::new();
    m.capture_tables(vec![table(1)], vec![], Some(1));
    m.capture_tables(vec![table(1), table(3)], vec![], Some(1));
    assert!(m.poll().unwrap().tables.iter().any(|t| t.id == 3));
}

#[test]
fn snapshot_carries_period_tables_for_issue40_undo() {
    let mut m = UndoManager::new();
    let p = PeriodTable {
        id: 5,
        name: "春季作息".into(),
        ..Default::default()
    };
    m.capture(vec![], vec![], None, vec![p]);
    let snap = m.poll().unwrap();
    assert_eq!(snap.period_tables.len(), 1);
    assert_eq!(snap.period_tables[0].id, 5);
    assert_eq!(snap.period_tables[0].name, "春季作息");
}

#[test]
fn legacy_three_arg_capture_keeps_empty_period_tables() {
    let mut m = UndoManager::new();
    m.capture_tables(vec![table(1)], vec![], Some(1));
    let snap = m.poll().unwrap();
    assert!(snap.period_tables.is_empty());
    assert_eq!(snap.default_table_id, Some(1));
}

#[test]
fn record_redo_and_poll_redo_are_mutually_exclusive_with_undo() {
    let mut m = UndoManager::new();
    let t = TimeTable {
        id: 1,
        name: "T".into(),
        start_date: "2026-09-01".into(),
        ..Default::default()
    };
    m.capture_tables(vec![t.clone()], vec![], Some(1));
    m.record_redo(UndoSnapshot {
        tables: vec![TimeTable {
            name: "modified".into(),
            ..t
        }],
        courses: vec![],
        period_tables: vec![],
        default_table_id: Some(1),
    });
    assert!(m.has_snapshot());
    assert!(m.has_redo_snapshot());
    let undo = m.poll().unwrap();
    assert_eq!(undo.tables[0].name, "T");
    assert!(!m.has_snapshot());
    assert!(m.has_redo_snapshot()); // redo 仍在(互不抢)
    let redo = m.poll_redo().unwrap();
    assert_eq!(redo.tables[0].name, "modified");
    assert!(!m.has_redo_snapshot());
}

#[test]
fn reinsert_for_redo_symmetry_restores_undo_slot_without_capture() {
    let mut m = UndoManager::new();
    let before = empty_snap(None);
    m.reinsert_for_redo_symmetry(before.clone());
    assert!(m.has_snapshot());
    assert_eq!(m.poll().unwrap(), before);
}

#[test]
fn clear_empties_both_undo_and_redo_slots() {
    let mut m = UndoManager::new();
    m.capture_tables(vec![], vec![], None);
    m.record_redo(empty_snap(None));
    m.clear();
    assert!(!m.has_snapshot());
    assert!(!m.has_redo_snapshot());
}

#[test]
fn multi_capture_builds_stack_and_poll_pops_newest_first() {
    let mut m = UndoManager::new();
    for i in 1..=3 {
        m.capture_tables(vec![table(i)], vec![], Some(i));
    }
    assert_eq!(m.poll().unwrap().default_table_id, Some(3)); // 栈顶 = 最近一步
    assert_eq!(m.poll().unwrap().default_table_id, Some(2));
    assert_eq!(m.poll().unwrap().default_table_id, Some(1));
    assert!(m.poll().is_none());
    assert!(!m.has_snapshot());
}

#[test]
fn positive_depth_cap_trims_oldest_on_capture() {
    let mut m = UndoManager::new();
    m.apply_max_depth(2);
    for i in 1..=4 {
        m.capture_tables(vec![table(i)], vec![], Some(i));
    }
    assert_eq!(m.poll().unwrap().default_table_id, Some(4)); // 1、2 被裁剪
    assert_eq!(m.poll().unwrap().default_table_id, Some(3));
    assert!(!m.has_snapshot());
}

#[test]
fn max_depth_zero_disables_capture_and_clears_existing_stacks() {
    let mut m = UndoManager::new();
    m.capture_tables(vec![table(1)], vec![], Some(1));
    m.apply_max_depth(0);
    assert!(!m.has_snapshot()); // 置 0 立即清空两条栈
    m.capture_tables(vec![table(2)], vec![], Some(2));
    assert!(!m.has_snapshot()); // 0 深度下 capture 禁用
    assert!(m.poll().is_none());
}

#[test]
fn unlimited_depth_keeps_every_capture() {
    let mut m = UndoManager::new();
    m.apply_max_depth(-1);
    for i in 1..=30 {
        m.capture_tables(vec![table(i)], vec![], Some(i));
    }
    for k in 1..=30 {
        assert_eq!(m.poll().unwrap().default_table_id, Some(30 - k + 1)); // 新→旧全数在栈
    }
    assert!(!m.has_snapshot());
}

#[test]
fn new_capture_clears_redo_stack_but_not_undo_stack() {
    let mut m = UndoManager::new();
    m.capture_tables(vec![table(1)], vec![], Some(1));
    m.poll();
    m.record_redo(empty_snap(None));
    assert!(m.has_redo_snapshot());
    m.capture_tables(vec![table(2)], vec![], Some(2));
    assert!(!m.has_redo_snapshot()); // 新写动作 = redo 作废
    assert!(m.has_snapshot()); // undo 栈不受影响
}

#[test]
fn redo_stack_pops_newest_first_and_reinsert_lands_on_undo_top() {
    let mut m = UndoManager::new();
    m.record_redo(empty_snap(Some(11)));
    m.record_redo(empty_snap(Some(22)));
    assert_eq!(m.poll_redo().unwrap().default_table_id, Some(22));
    assert_eq!(m.poll_redo().unwrap().default_table_id, Some(11));
    m.reinsert_for_redo_symmetry(empty_snap(Some(33)));
    assert_eq!(m.poll().unwrap().default_table_id, Some(33));
}

#[test]
fn apply_max_depth_shrink_trims_both_stacks_to_newest_n() {
    let mut m = UndoManager::new();
    for i in 1..=4 {
        m.capture_tables(vec![table(i)], vec![], Some(i));
    }
    m.poll(); // 弹走 C4
    m.record_redo(empty_snap(Some(4)));
    m.poll(); // 弹走 C3
    m.record_redo(empty_snap(Some(3)));
    m.apply_max_depth(2); // 两条栈各剩最近 2 条
    assert_eq!(m.poll().unwrap().default_table_id, Some(2)); // 剩 C1、C2
    assert_eq!(m.poll().unwrap().default_table_id, Some(1));
    assert!(!m.has_snapshot());
    assert_eq!(m.poll_redo().unwrap().default_table_id, Some(3)); // R2 后压入 = 先弹
    assert_eq!(m.poll_redo().unwrap().default_table_id, Some(4));
    assert!(!m.has_redo_snapshot());
}

#[test]
fn batch_pushes_one_entry_and_stacks_after_previous_action() {
    let mut m = UndoManager::new();
    m.capture_tables(vec![table(1)], vec![], Some(1)); // 上一动作留栈
    m.begin_batch();
    m.capture_tables(vec![table(2)], vec![], Some(2)); // 批内首拍生效
    m.capture_tables(vec![table(3)], vec![], Some(3)); // 批内后续拍丢弃
    m.end_batch();
    assert_eq!(m.poll().unwrap().default_table_id, Some(2));
    assert_eq!(m.poll().unwrap().default_table_id, Some(1)); // 上一步仍在栈里
    assert!(m.poll().is_none());
}

#[test]
fn default_depth_matches_core2_undo_default() {
    // DEFAULT_MAX_DEPTH=5 与 core-2 prefs UNDO_DEFAULT_MAX_DEPTH 同一真源值。
    assert_eq!(DEFAULT_MAX_DEPTH, 5);
    assert_eq!(
        DEFAULT_MAX_DEPTH,
        sleepy_core::prefs::keys::UNDO_DEFAULT_MAX_DEPTH
    );
    let m = UndoManager::new();
    assert_eq!(m.max_depth(), DEFAULT_MAX_DEPTH);
}

#[test]
fn end_batch_never_goes_negative() {
    let mut m = UndoManager::new();
    m.end_batch();
    m.end_batch();
    // batchDepth 钳 0: 之后 capture 按单写语义正常压栈
    m.capture_tables(vec![table(7)], vec![], Some(7));
    assert_eq!(m.poll().unwrap().default_table_id, Some(7));
}

#[test]
fn snapshot_scope_covers_courses_too() {
    // 快照范围 = periodTables + tables + courses + defaultTableId, 不扩不缩。
    let mut m = UndoManager::new();
    let c = Course {
        id: 42,
        group_id: "g".into(),
        table_id: 1,
        course_name: "高数".into(),
        ..Default::default()
    };
    m.capture_tables(vec![table(1)], vec![c], Some(1));
    let snap = m.poll().unwrap();
    assert_eq!(snap.courses.len(), 1);
    assert_eq!(snap.courses[0].id, 42);
}
