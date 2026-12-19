//! PeriodTableValidationTest.kt(10 用例, issue #29, b356e2349)逐条移植 +
//! parsePeriodClock trim 口径红证(Kotlin trim = JDK 空白集, U+001C 剥/U+0085 留)。
//! 控制字符在 JSON 夹具里一律 \u 转义。

use sleepy_core::time_table::{
    find_conflict_for_slot, is_period_table_valid, is_time_slot_order_valid, parse_time_slot_rows,
    sanitize_time_json_for_display, validate_period_rows, validate_time_json, EdgeClass,
    PeriodValidationResult, TimeSlotRow, DEFAULT_TIME_JSON,
};

fn row(node: i32, start: &str, end: &str) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: None,
    }
}

#[test]
fn default_time_json_is_valid() {
    let rows = parse_time_slot_rows(DEFAULT_TIME_JSON);
    assert_eq!(
        PeriodValidationResult::Valid,
        validate_period_rows(&rows),
        "默认作息表必须合法"
    );
    assert!(
        is_period_table_valid(DEFAULT_TIME_JSON),
        "isPeriodTableValid 必须返回 true"
    );
}

#[test]
fn overlap_between_adjacent_nodes_is_rejected() {
    // 第 1 节 08:00–09:40, 第 2 节 09:30–10:15 (重叠 10 分钟)
    let rows = vec![
        row(1, "08:00", "09:40"),
        row(2, "09:30", "10:15"),
        row(3, "10:30", "11:15"),
    ];
    let result = validate_period_rows(&rows);
    assert_eq!(
        PeriodValidationResult::Overlap {
            prev_node: 1,
            prev_end: "09:40".into(),
            next_node: 2,
            next_start: "09:30".into(),
        },
        result,
        "相邻节次重叠必须被拒绝"
    );
    let msg = result.error_message();
    assert!(
        msg.contains("第 1 节")
            && msg.contains("第 2 节")
            && msg.contains("09:40")
            && msg.contains("09:30")
    );
}

#[test]
fn ordered_early_morning_periods_are_not_guessed_to_be_afternoon() {
    let rows = vec![row(1, "01:00", "01:45"), row(2, "08:00", "08:45")];
    assert_eq!(PeriodValidationResult::Valid, validate_period_rows(&rows));
    assert!(is_time_slot_order_valid(&rows));
    assert_eq!(None, find_conflict_for_slot(&rows, 1));
}

#[test]
fn middle_node_clock_regression_is_rejected_as_overlap() {
    // 第 4 节上午 11:40 结束, 第 5 节误改成了 01:00–01:45:
    // 拒的是真实时序回绕, 不是凌晨钟面本身。
    let rows = vec![row(4, "10:55", "11:40"), row(5, "01:00", "01:45")];
    assert_ne!(
        PeriodValidationResult::Valid,
        validate_period_rows(&rows),
        "中间节次小时回绕必须被拒绝"
    );
}

#[test]
fn end_before_start_is_rejected() {
    let rows = vec![row(1, "09:40", "08:50")];
    let result = validate_period_rows(&rows);
    assert!(matches!(
        result,
        PeriodValidationResult::EndBeforeStart { node: 1, .. }
    ));
    assert!(result.error_message().contains("需晚于开始时间"));
}

#[test]
fn empty_rows_is_rejected() {
    assert_eq!(PeriodValidationResult::Empty, validate_period_rows(&[]));
}

#[test]
fn invalid_format_is_rejected() {
    let rows = vec![row(1, "invalid", "08:45")];
    assert!(matches!(
        validate_period_rows(&rows),
        PeriodValidationResult::InvalidFormat { .. }
    ));
}

#[test]
fn find_conflict_for_slot_identifies_realtime_error() {
    let rows = vec![
        row(1, "08:00", "08:45"),
        row(2, "08:40", "09:25"),
        row(3, "10:00", "10:45"),
    ];
    assert!(matches!(
        find_conflict_for_slot(&rows, 1),
        Some(PeriodValidationResult::Overlap { .. })
    ));
    assert!(matches!(
        find_conflict_for_slot(&rows, 2),
        Some(PeriodValidationResult::Overlap { .. })
    ));
    assert_eq!(None, find_conflict_for_slot(&rows, 3), "第 3 节无冲突");
}

#[test]
fn is_time_slot_order_valid_prevents_overlapping_drag() {
    let overlapping = vec![row(1, "08:00", "09:00"), row(2, "08:30", "09:30")];
    assert!(
        !is_time_slot_order_valid(&overlapping),
        "重叠行不允许通过 isTimeSlotOrderValid"
    );
    let wrap_around = vec![row(1, "08:00", "08:45"), row(2, "01:00", "01:45")];
    assert!(
        !is_time_slot_order_valid(&wrap_around),
        "小时回绕不允许通过 isTimeSlotOrderValid"
    );
}

#[test]
fn display_formatting_preserves_real_clocks_and_reports_overlap() {
    let early = r#"[{"node":1,"start":"01:00","end":"01:45"}]"#;
    assert_eq!(early, sanitize_time_json_for_display(early));
    let overlapping =
        r#"[{"node":1,"start":"08:00","end":"09:40"},{"node":2,"start":"09:30","end":"10:15"}]"#;
    assert_eq!(overlapping, sanitize_time_json_for_display(overlapping));
    assert!(matches!(
        validate_time_json(overlapping),
        PeriodValidationResult::Overlap { .. }
    ));
}

// ===== 增量: findConflictForSlot 分支 / sanitize 改写路径 / trim 口径 =====

#[test]
fn find_conflict_blank_duplicate_and_format_branches() {
    // 双空白行豁免; 重复 node → DuplicateNode; 坏钟面 → InvalidFormat;
    // end<=start → EndBeforeStart; 未知 node → None。
    let rows = vec![row(1, "", ""), row(2, "08:00", "08:45")];
    assert_eq!(None, find_conflict_for_slot(&rows, 1));
    assert_eq!(None, find_conflict_for_slot(&rows, 99));
    let dup = vec![row(1, "08:00", "08:45"), row(1, "09:00", "09:45")];
    assert_eq!(
        Some(PeriodValidationResult::DuplicateNode { node: 1 }),
        find_conflict_for_slot(&dup, 1)
    );
    let bad = vec![row(1, "x", "08:45")];
    assert!(matches!(
        find_conflict_for_slot(&bad, 1),
        Some(PeriodValidationResult::InvalidFormat { .. })
    ));
    let reversed = vec![row(1, "09:40", "08:50")];
    assert!(matches!(
        find_conflict_for_slot(&reversed, 1),
        Some(PeriodValidationResult::EndBeforeStart { .. })
    ));
    // 空白(other)行不参与邻接判定。
    let with_blank = vec![
        row(1, "08:00", "08:45"),
        row(2, "", ""),
        row(3, "08:30", "09:15"),
    ];
    assert!(matches!(
        find_conflict_for_slot(&with_blank, 3),
        Some(PeriodValidationResult::Overlap { prev_node: 1, .. })
    ));
}

#[test]
fn is_time_slot_order_valid_skips_blank_rows_and_rejects_duplicates() {
    let with_blank = vec![
        row(1, "08:00", "08:45"),
        row(2, "", ""),
        row(3, "09:00", "09:45"),
    ];
    assert!(is_time_slot_order_valid(&with_blank));
    let dup = vec![row(1, "08:00", "08:45"), row(1, "09:00", "09:45")];
    assert!(!is_time_slot_order_valid(&dup));
    let half_blank = vec![row(1, "08:00", "")];
    assert!(!is_time_slot_order_valid(&half_blank));
}

#[test]
fn sanitize_trims_valid_clocks_only_and_keeps_key_order() {
    // 有效钟面 + 首尾空白 → 剥; 无效值原样可诊断; 键序保持插入序。
    let input = "[{\"node\":1,\"start\":\"\\u001c08:00 \",\"end\":\"08:45\",\"edge\":\"before\"}]";
    let expected = r#"[{"node":1,"start":"08:00","end":"08:45","edge":"before"}]"#;
    assert_eq!(expected, sanitize_time_json_for_display(input));
    let invalid = r#"[{"node":1,"start":" 99:99 ","end":"08:45"}]"#;
    assert_eq!(
        invalid,
        sanitize_time_json_for_display(invalid),
        "无效钟面不得改写"
    );
    // 解析失败原样返回。
    assert_eq!("{not json", sanitize_time_json_for_display("{not json"));
    // 非字符串 start 不动。
    let numeric = r#"[{"node":1,"start":800,"end":"08:45"}]"#;
    assert_eq!(numeric, sanitize_time_json_for_display(numeric));
}

#[test]
fn period_clock_trim_is_kotlin_not_rust() {
    // U+001C: Kotlin trim 剥(JDK isWhitespace) → 钟面有效; Rust trim 不剥 → 误拒。
    let rows = vec![row(1, "\u{1c}08:00", "08:45")];
    assert_eq!(PeriodValidationResult::Valid, validate_period_rows(&rows));
    // U+0085 NEL: Kotlin 不剥 → 无效; Rust trim 剥 → 误收。
    let rows = vec![row(1, "\u{85}08:00", "08:45")];
    assert!(matches!(
        validate_period_rows(&rows),
        PeriodValidationResult::InvalidFormat { .. }
    ));
}

#[test]
fn edge_rows_participate_in_validation_by_node_order() {
    // 边缘行同样进校验: Before node0 早于标准节 → Valid。
    let rows = vec![
        TimeSlotRow {
            node: 0,
            start: "06:00".into(),
            end: "06:30".into(),
            edge_class: Some(EdgeClass::Before),
        },
        row(1, "08:00", "08:45"),
    ];
    assert_eq!(PeriodValidationResult::Valid, validate_period_rows(&rows));
}
