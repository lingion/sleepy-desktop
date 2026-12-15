//! TimeTableUtils 编辑行层(TimeSlotRow/parseTimeSlotRows/buildTimeJsonFromRows/
//! validatePeriodRows/validateTimeJson/mergeMostComplete)对位测试。
//! 基线 b356e2349 TimeTableUtils.kt:362-370/441-473/511-577/683-753/1166-1182。
//! org.json 宽松语义: optInt 字符串可转(小数截断), optString 非串强转, 解析异常 → 12 行 smart 默认。

use sleepy_core::time_table::{
    build_time_json_from_rows, merge_most_complete, parse_time_slot_rows, validate_period_rows,
    validate_time_json, EdgeClass, PeriodValidationResult, TimeSlotRow, DEFAULT_TIME_JSON,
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
fn parse_rows_keeps_array_order_and_values() {
    let json =
        r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":12,"start":"21:45","end":"22:30"}]"#;
    let rows = parse_time_slot_rows(json);
    assert_eq!(
        vec![row(1, "08:00", "08:45"), row(12, "21:45", "22:30")],
        rows
    );
}

#[test]
fn parse_rows_missing_node_uses_index_plus_one() {
    let rows = parse_time_slot_rows(
        r#"[{"start":"08:00","end":"08:45"},{"start":"08:55","end":"09:40"}]"#,
    );
    assert_eq!(vec![1, 2], rows.iter().map(|r| r.node).collect::<Vec<_>>());
}

#[test]
fn parse_rows_org_json_opt_int_coerces_strings_with_truncation() {
    let rows = parse_time_slot_rows(
        r#"[{"node":"3","start":"08:00","end":"08:45"},{"node":"1.5","start":"08:55","end":"09:40"},{"node":"abc","start":"10:00","end":"10:45"}]"#,
    );
    assert_eq!(
        vec![3, 1, 3],
        rows.iter().map(|r| r.node).collect::<Vec<_>>()
    );
}

#[test]
fn parse_rows_missing_clocks_use_smart_defaults() {
    let rows = parse_time_slot_rows(r#"[{},{}]"#);
    assert_eq!("08:00", rows[0].start);
    assert_eq!("09:40", rows[0].end);
    assert_eq!("08:00", rows[1].start, "node<=2 → 08:00");
    assert_eq!("09:40", rows[1].end);
}

#[test]
fn parse_rows_invalid_json_falls_back_to_12_smart_default_rows() {
    let rows = parse_time_slot_rows("不是JSON");
    assert_eq!(12, rows.len());
    assert_eq!(
        (1..=12).collect::<Vec<i32>>(),
        rows.iter().map(|r| r.node).collect::<Vec<_>>()
    );
    assert_eq!(
        ("08:00", "09:40"),
        (rows[0].start.as_str(), rows[0].end.as_str())
    );
    assert_eq!(
        ("10:00", "11:40"),
        (rows[2].start.as_str(), rows[2].end.as_str())
    );
    assert_eq!(
        ("14:00", "15:40"),
        (rows[4].start.as_str(), rows[4].end.as_str())
    );
    assert_eq!(
        ("16:00", "17:40"),
        (rows[6].start.as_str(), rows[6].end.as_str())
    );
    assert_eq!(
        ("19:00", "20:40"),
        (rows[8].start.as_str(), rows[8].end.as_str())
    );
    assert_eq!(
        ("20:50", "22:30"),
        (rows[10].start.as_str(), rows[10].end.as_str())
    );
    assert_eq!(
        ("20:50", "22:30"),
        (rows[11].start.as_str(), rows[11].end.as_str())
    );
}

#[test]
fn parse_rows_edge_class_parsed_lowercase() {
    let rows = parse_time_slot_rows(
        r#"[{"node":0,"start":"07:00","end":"07:45","edge":"BEFORE"},{"node":13,"start":"22:40","end":"23:25","edge":"after"}]"#,
    );
    assert_eq!(Some(EdgeClass::Before), rows[0].edge_class);
    assert_eq!(Some(EdgeClass::After), rows[1].edge_class);
}

#[test]
fn build_time_json_from_rows_round_trips_with_edge_and_trim() {
    let rows = vec![
        TimeSlotRow {
            node: 0,
            start: " 07:00 ".into(),
            end: "07:45".into(),
            edge_class: Some(EdgeClass::Before),
        },
        row(1, "08:00", "08:45"),
    ];
    let json = build_time_json_from_rows(&rows);
    assert_eq!(
        r#"[{"node":0,"start":"07:00","end":"07:45","edge":"before"},{"node":1,"start":"08:00","end":"08:45"}]"#,
        json
    );
    assert_eq!(rows[0].node, parse_time_slot_rows(&json)[0].node);
    assert_eq!(
        Some(EdgeClass::Before),
        parse_time_slot_rows(&json)[0].edge_class
    );
}

/// TimeTableUtils.kt:460-473 的 row.start.trim() 是 Kotlin stdlib trim
/// (Char.isWhitespace, JDK 集), 不是 Java String.trim(<=U+0020)。
/// 分叉码点 = U+00A0/U+2007/U+3000(>U+0020): Kotlin trim 剥, Java trim 留。
/// core-4 用 Java trim 是偏差, 此处红证修正。
#[test]
fn build_time_json_from_rows_trim_is_kotlin_not_java() {
    let rows = vec![TimeSlotRow {
        node: 1,
        start: "\u{3000}07:00\u{00A0}".into(),
        end: "\u{2007}07:45\u{1C}".into(),
        edge_class: None,
    }];
    let json = build_time_json_from_rows(&rows);
    assert_eq!(r#"[{"node":1,"start":"07:00","end":"07:45"}]"#, json);
}

#[test]
fn validate_period_rows_valid() {
    assert_eq!(
        PeriodValidationResult::Valid,
        validate_period_rows(&[row(1, "08:00", "08:45"), row(2, "08:55", "09:40")])
    );
}

#[test]
fn validate_period_rows_empty_message_verbatim() {
    let r = validate_period_rows(&[]);
    assert_eq!(PeriodValidationResult::Empty, r);
    assert_eq!("节次列表不能为空", r.error_message());
}

#[test]
fn validate_period_rows_duplicate_node_message_verbatim() {
    let r = validate_period_rows(&[row(1, "08:00", "08:45"), row(1, "08:55", "09:40")]);
    assert_eq!(PeriodValidationResult::DuplicateNode { node: 1 }, r);
    assert_eq!("节次编号 1 重复，请先修正作息表", r.error_message());
}

#[test]
fn validate_period_rows_invalid_format_message_verbatim() {
    let r = validate_period_rows(&[row(3, "8:0", "09:40")]);
    assert_eq!(
        PeriodValidationResult::InvalidFormat {
            node: 3,
            raw_start: "8:0".into(),
            raw_end: "09:40".into()
        },
        r
    );
    assert_eq!("第 3 节时间格式不正确，需为 HH:mm", r.error_message());
}

#[test]
fn validate_period_rows_end_before_start_message_verbatim() {
    let r = validate_period_rows(&[row(2, "09:40", "08:55")]);
    assert_eq!(
        PeriodValidationResult::EndBeforeStart {
            node: 2,
            start: "09:40".into(),
            end: "08:55".into()
        },
        r
    );
    assert_eq!(
        "第 2 节结束时间需晚于开始时间（当前为 09:40–08:55）",
        r.error_message()
    );
}

#[test]
fn validate_period_rows_overlap_message_verbatim() {
    let r = validate_period_rows(&[row(13, "21:35", "22:20"), row(14, "21:45", "22:30")]);
    assert_eq!(
        PeriodValidationResult::Overlap {
            prev_node: 13,
            prev_end: "22:20".into(),
            next_node: 14,
            next_start: "21:45".into(),
        },
        r
    );
    assert_eq!(
        "第 13 节与第 14 节时间冲突：第 13 节于 22:20 结束，晚于第 14 节开始时间 21:45",
        r.error_message()
    );
}

#[test]
fn validate_period_rows_sorts_by_node_before_adjacency_check() {
    // 输入乱序但按 node 排序后无冲突 → Valid
    assert_eq!(
        PeriodValidationResult::Valid,
        validate_period_rows(&[row(2, "08:55", "09:40"), row(1, "08:00", "08:45")])
    );
}

#[test]
fn validate_time_json_blank_is_empty_and_malformed_is_invalid_data() {
    assert_eq!(PeriodValidationResult::Empty, validate_time_json("  "));
    assert_eq!(
        PeriodValidationResult::InvalidData,
        validate_time_json("{不是数组}")
    );
    assert_eq!(
        PeriodValidationResult::InvalidData,
        validate_time_json(r#"[{"node":null,"start":"08:00","end":"08:45"}]"#)
    );
    assert_eq!(
        PeriodValidationResult::InvalidData,
        validate_time_json(r#"[{"start":8,"end":"08:45"}]"#)
    );
}

#[test]
fn validate_time_json_missing_node_uses_index_plus_one() {
    assert_eq!(
        PeriodValidationResult::Valid,
        validate_time_json(r#"[{"start":"08:00","end":"08:45"},{"start":"08:55","end":"09:40"}]"#)
    );
}

#[test]
fn merge_most_complete_empty_current_preserves_including_invalid_source_clocks() {
    // 显式源钟点(含错误)原样保留给确认页校验器 — 不生成、不修正。
    // 对位 WakeUpShareImportRegressionTest: 全节次带真实钟点, 13/14 节冲突原样透传。
    let mut parts = Vec::new();
    for node in 1..=12 {
        let (s, e) = match node {
            1 => ("08:00", "08:45"),
            2 => ("08:55", "09:40"),
            3 => ("10:00", "10:45"),
            4 => ("10:55", "11:40"),
            5 => ("14:00", "14:45"),
            6 => ("14:55", "15:40"),
            7 => ("16:00", "16:45"),
            8 => ("16:55", "17:40"),
            9 => ("18:00", "18:45"),
            10 => ("19:00", "19:45"),
            11 => ("20:00", "20:45"),
            _ => ("20:50", "21:35"),
        };
        parts.push(format!(r#"{{"node":{node},"start":"{s}","end":"{e}"}}"#));
    }
    parts.push(r#"{"node":13,"start":"21:35","end":"22:20"}"#.to_string());
    parts.push(r#"{"node":14,"start":"21:45","end":"22:30"}"#.to_string());
    let incoming = format!("[{}]", parts.join(","));
    let confirmed = merge_most_complete("", &incoming, 14);
    let rows = parse_time_slot_rows(&confirmed);
    assert_eq!(14, rows.len());
    assert_eq!(
        rows,
        parse_time_slot_rows(&incoming),
        "全显式源 → 合并结果逐行恒等"
    );
    assert_eq!("21:35", rows[12].start);
    assert_eq!("22:20", rows[12].end);
    assert_eq!("21:45", rows[13].start);
    assert_eq!(
        PeriodValidationResult::Overlap {
            prev_node: 13,
            prev_end: "22:20".into(),
            next_node: 14,
            next_start: "21:45".into(),
        },
        validate_period_rows(&rows)
    );
}

#[test]
fn merge_most_complete_both_blank_returns_default_table() {
    assert_eq!(DEFAULT_TIME_JSON, merge_most_complete("", "", 0));
}

#[test]
fn merge_most_complete_never_shrinks_either_side() {
    let current =
        r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":2,"start":"08:55","end":"09:40"}]"#;
    let incoming = r#"[{"node":12,"start":"21:45","end":"22:30"}]"#;
    let merged = parse_time_slot_rows(&merge_most_complete(current, incoming, 0));
    assert_eq!(12, merged.len());
    assert_eq!("08:00", merged[0].start);
    assert_eq!("21:45", merged[11].start);
    // 同一节次导入源非空时间优先
    let incoming2 = r#"[{"node":1,"start":"07:30","end":"08:15"}]"#;
    let merged2 = parse_time_slot_rows(&merge_most_complete(current, incoming2, 0));
    assert_eq!("07:30", merged2[0].start);
    assert_eq!("08:15", merged2[0].end);
}

#[test]
fn merge_most_complete_generated_defaults_do_not_overlap_source() {
    // 源只有 node1 与 node5(09:30 起) — 标准 node2(08:55-09:40) 撞 node5 源开始,
    // 顺延生成也撞 → 基线语义"当天排不下时留空, 不回绕或重叠"(TimeTableUtils.kt:508)。
    let incoming =
        r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":5,"start":"09:30","end":"10:15"}]"#;
    let merged = parse_time_slot_rows(&merge_most_complete("", incoming, 5));
    assert_eq!(5, merged.len());
    assert_eq!("08:00", merged[0].start);
    assert_eq!("", merged[1].start, "node2 排不下留空");
    assert_eq!("", merged[1].end);
    assert_eq!("", merged[2].start, "前节空 → 后续生成也留空");
    assert_eq!("", merged[3].start);
    assert_eq!("09:30", merged[4].start, "显式源不受影响");
    assert_eq!("10:15", merged[4].end);
}

#[test]
fn merge_most_complete_fills_gaps_with_standard_defaults_when_they_fit() {
    // 稀疏源 node1 + node12: 中间节次标准默认全部排得下 → 补齐且校验通过
    let incoming =
        r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":12,"start":"21:45","end":"22:30"}]"#;
    let merged = parse_time_slot_rows(&merge_most_complete("", incoming, 12));
    assert_eq!(12, merged.len());
    assert_eq!(PeriodValidationResult::Valid, validate_period_rows(&merged));
    assert_eq!("08:55", merged[1].start);
    assert_eq!("20:50", merged[10].start);
}
