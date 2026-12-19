//! TimeSlotReorderContractTest.kt(7 用例)逐条移植(b356e2349)。
//! 拖拽排序模型面契约: reorderTimeSlotRows(TimeTableUtils.kt:677-681) +
//! canReorderTimeSlot(:837-855)。reorderEnabled 基线生产恒 false
//! (TimeSlotEditor.kt:177 默认值, app/src/main 全仓无传 true 调用点),
//! 手势像素面不可达记档归 CI; 本文件锁 utils 契约本身。
//! 锁顺序不变量(返回值第 i 行 node == i+1), 非存在性。

use sleepy_core::model::Course;
use sleepy_core::time_table::{
    build_time_json_from_rows, can_reorder_time_slot, parse_time_slot_rows, reorder_time_slot_rows,
    TimeSlotRow,
};

fn row(node: i32, start: &str, end: &str) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: None,
    }
}

fn course(start_node: i32, step: i32, own_time: bool) -> Course {
    Course {
        group_id: "g".into(),
        table_id: 1,
        course_name: "课".into(),
        day: 1,
        start_node,
        step,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: "#FF6750A4".into(),
        own_time,
        start_time: String::new(),
        end_time: String::new(),
        ..Default::default()
    }
}

// ===== reorderTimeSlotRows 基础契约(node 重编号) =====

#[test]
fn android_reorder_time_slot_rows_maintains_node_equals_index_plus_one() {
    let rows = vec![
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(3, "10:00", "10:45"),
    ];
    let reordered = reorder_time_slot_rows(&rows, 2, 0);
    assert_eq!(1, reordered[0].node);
    assert_eq!(2, reordered[1].node);
    assert_eq!(3, reordered[2].node);
}

#[test]
fn android_reorder_time_slot_rows_persists_through_parse_and_build_for_tail_drag() {
    let original = vec![
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(3, "10:00", "10:45"),
        row(4, "10:55", "11:40"),
    ];
    // 把尾行(10:55)挪到 index=1 → 新位序: [08:00, 10:55, 08:55, 10:00]。
    let reordered = reorder_time_slot_rows(&original, 3, 1);
    let json = build_time_json_from_rows(&reordered);
    let reparsed = parse_time_slot_rows(&json);
    assert_eq!(1, reparsed[0].node);
    assert_eq!(2, reparsed[1].node);
    assert_eq!(3, reparsed[2].node);
    assert_eq!(4, reparsed[3].node);
    assert_eq!("08:00", reparsed[0].start);
    assert_eq!("10:55", reparsed[1].start);
    assert_eq!("08:55", reparsed[2].start);
    assert_eq!("10:00", reparsed[3].start);
}

// ===== canReorderTimeSlot — 非尾行拖动必拒 =====

#[test]
fn android_can_reorder_time_slot_rejects_non_tail_source_always() {
    // 不管目标位多合法, 只要 fromIndex != lastIndex, 一律 false(UI 也不该触发)。
    let rows = vec![
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(3, "10:00", "10:45"),
    ];
    assert!(!can_reorder_time_slot(&rows, 0, 2, &[]));
    assert!(!can_reorder_time_slot(&rows, 1, 0, &[]));
    assert!(!can_reorder_time_slot(&rows, 1, 2, &[]));
}

#[test]
fn android_can_reorder_time_slot_rejects_when_source_is_tail_but_reorder_breaks_time_order() {
    // 尾行 11:30 拖到 index=0 → [11:30, 08:00, 08:55, 10:00] 时间序破坏。
    let rows = vec![
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(3, "10:00", "10:45"),
        row(4, "11:30", "12:15"),
    ];
    assert!(!can_reorder_time_slot(&rows, 3, 0, &[]));
}

#[test]
fn android_can_reorder_time_slot_allows_tail_drag_when_new_order_stays_non_decreasing() {
    // [08:00, 08:55, blank, 10:00] 拖尾行 10:00 到 index=2:
    // reorder = [08:00, 08:55, 10:00, blank] 时间序 08:00<08:55<10:00 ok。
    let rows = vec![
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(3, "", ""),
        row(4, "10:00", "10:45"),
    ];
    assert!(can_reorder_time_slot(&rows, 3, 2, &[]));
}

#[test]
fn android_can_reorder_time_slot_blank_tail_can_go_anywhere() {
    // 尾行空白 → 任意目标位合法(用户原话语义: 无时间尾行可放任何节)。
    let rows = vec![
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(3, "10:00", "10:45"),
        row(4, "", ""),
    ];
    assert!(can_reorder_time_slot(&rows, 3, 0, &[]));
    assert!(can_reorder_time_slot(&rows, 3, 1, &[]));
    assert!(can_reorder_time_slot(&rows, 3, 2, &[]));
    // 自换位 noop。
    assert!(can_reorder_time_slot(&rows, 3, 3, &[]));
}

#[test]
fn android_can_reorder_time_slot_rejects_tail_drag_that_breaks_multi_step_course_adjacency() {
    // 基线用例名如此但断言为 true(注释自证: 尾行场景下时间序+连续性是关联
    // 约束, 本例时间序通过 → 连续性也通过)。1:1 原样保留断言方向。
    let _unused = course(1, 2, false);
    let rows = vec![
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(3, "", ""),
        row(4, "11:30", "12:15"),
    ];
    // 拖尾 11:30 到 index=2: [08:00, 08:55, 11:30, blank] 单调非降仍成立。
    assert!(can_reorder_time_slot(&rows, 3, 2, &[]));
}
