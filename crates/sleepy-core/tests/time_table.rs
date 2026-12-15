//! timeJson 共享纯逻辑契约(core-1 最小切片)。
//! 契约锚: TimeTableUtils.kt:53-66(DEFAULT_TIME_JSON)、parseNodes、timeToNode
//! (2026-09-09 用户裁决: 禁跨节次空隙吸附)。

use sleepy_core::time_table::{parse_local_time, parse_nodes, time_to_node, DEFAULT_TIME_JSON};

#[test]
fn default_time_json_parses_to_12_nodes_with_frozen_clocks() {
    let nodes = parse_nodes(DEFAULT_TIME_JSON);
    assert_eq!(nodes.len(), 12);
    assert_eq!(nodes[0].node, 1);
    assert_eq!(nodes[0].start.format("%H:%M").to_string(), "08:00");
    assert_eq!(nodes[0].end.format("%H:%M").to_string(), "08:45");
    assert_eq!(nodes[11].node, 12);
    assert_eq!(nodes[11].start.format("%H:%M").to_string(), "21:45");
    assert_eq!(nodes[11].end.format("%H:%M").to_string(), "22:30");
}

#[test]
fn legacy_rows_without_node_key_get_index_based_numbers() {
    // TimeTableUtils.parseNodes: 兼容 [{start,end},...] 旧格式按序号补(1 起)
    let json = r#"[{"start":"08:00","end":"08:45"},{"start":"08:55","end":"09:40"}]"#;
    let nodes = parse_nodes(json);
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0].node, 1);
    assert_eq!(nodes[1].node, 2);
}

#[test]
fn duplicate_node_numbers_reject_whole_schedule() {
    let json =
        r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":1,"start":"09:00","end":"09:45"}]"#;
    assert!(parse_nodes(json).is_empty());
}

#[test]
fn invalid_clock_or_shape_yields_empty_list() {
    assert!(parse_nodes("not json").is_empty());
    assert!(parse_nodes("{}").is_empty());
    // 严格 HH:mm: 24:00 / 8:00(非补零) / 08:60 都非法
    assert!(parse_nodes(r#"[{"node":1,"start":"24:00","end":"25:00"}]"#).is_empty());
    assert!(parse_nodes(r#"[{"node":1,"start":"8:00","end":"08:45"}]"#).is_empty());
    assert!(parse_nodes(r#"[{"node":1,"start":"08:00","end":"08:60"}]"#).is_empty());
    // node 非法身份 → 整体失败
    assert!(parse_nodes(r#"[{"node":"x","start":"08:00","end":"08:45"}]"#).is_empty());
}

#[test]
fn nodes_are_sorted_by_node_number() {
    let json = r#"[{"node":3,"start":"10:00","end":"10:45"},{"node":1,"start":"08:00","end":"08:45"},{"node":2,"start":"08:55","end":"09:40"}]"#;
    let nodes = parse_nodes(json);
    assert_eq!(
        nodes.iter().map(|n| n.node).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
}

#[test]
fn time_to_node_maps_exact_window_to_span() {
    let (start, step) = time_to_node("08:00", "09:40", DEFAULT_TIME_JSON).unwrap();
    assert_eq!((start, step), (1, 2));
    let (start, step) = time_to_node("19:00", "20:40", DEFAULT_TIME_JSON).unwrap();
    assert_eq!((start, step), (9, 2));
}

#[test]
fn time_to_node_never_bridges_gap_between_nodes() {
    // 12:30 结束落在午间空隙: 停在第 4 节, 不吸进 14:00 的第 5 节
    let (start, step) = time_to_node("10:00", "12:30", DEFAULT_TIME_JSON).unwrap();
    assert_eq!((start, step), (3, 2));
}

#[test]
fn time_to_node_clamps_before_first_and_after_last() {
    let (start, step) = time_to_node("06:00", "07:00", DEFAULT_TIME_JSON).unwrap();
    assert_eq!((start, step), (1, 1));
    let (start, step) = time_to_node("21:45", "23:50", DEFAULT_TIME_JSON).unwrap();
    assert_eq!((start, step), (12, 1));
}

#[test]
fn time_to_node_returns_none_on_bad_time_or_empty_schedule() {
    assert_eq!(time_to_node("bad", "09:40", DEFAULT_TIME_JSON), None);
    assert_eq!(time_to_node("08:00", "bad", DEFAULT_TIME_JSON), None);
    assert_eq!(time_to_node("08:00", "09:40", "[]"), None);
    assert_eq!(time_to_node("08:00", "09:40", "broken"), None);
}

// ---- G1 钟面小数秒(修复批 B2 单元 1): java.time.LocalTime.parse 单点对位 ----

#[test]
fn time_to_node_accepts_fractional_seconds_clocks() {
    // 基线 TimeTableUtils.kt:166-167 LocalTime.parse: "08:00:00.5" 合法,
    // 反算结果与整秒一致(小数秒不改变节点吸附)。
    assert_eq!(
        time_to_node("08:00:00.5", "09:40:00.25", DEFAULT_TIME_JSON),
        Some((1, 2))
    );
    // 坏尾拒绝: 小数秒段后的非数字残留整体失败, 不静默截断。
    assert_eq!(
        time_to_node("08:00:00.5x", "09:40", DEFAULT_TIME_JSON),
        None
    );
    assert_eq!(
        time_to_node("08:00", "09:40:00.5x", DEFAULT_TIME_JSON),
        None
    );
}

#[test]
fn parse_local_time_matches_java_iso_local_time_fraction_contract() {
    // JDK 17.0.18 探针逐条(修复批 B2): 秒段可带 0..=9 位小数, 十位拒绝。
    let t = parse_local_time("08:00:00.5").unwrap();
    assert_eq!(t.format("%H:%M:%S%.9f").to_string(), "08:00:00.500000000");
    let t = parse_local_time("08:00:00.123456789").unwrap();
    assert_eq!(t.format("%H:%M:%S%.9f").to_string(), "08:00:00.123456789");
    // "08:00:00." 零位小数 Java 合法, 等效整秒。
    assert_eq!(
        parse_local_time("08:00:00.").map(|t| t.format("%H:%M:%S").to_string()),
        Some("08:00:00".to_string())
    );
    // 十位及以上小数拒绝(chrono %.f 会吞多余位, Java 拒绝)。
    assert_eq!(parse_local_time("08:00:00.1234567890"), None);
    assert_eq!(parse_local_time("08:00:00.123456789012345"), None);
    // 分钟段带小数 Java 拒绝(小数只许跟在秒后)。
    assert_eq!(parse_local_time("08:00.5"), None);
    // 逗号小数点/坏尾/秒溢出/24 时全拒。
    assert_eq!(parse_local_time("08:00:00,5"), None);
    assert_eq!(parse_local_time("08:00:00.5x"), None);
    assert_eq!(parse_local_time("08:00:60"), None);
    assert_eq!(parse_local_time("24:00"), None);
}

#[test]
fn parse_local_time_stays_strict_two_digit_padded() {
    // ISO_LOCAL_TIME 恒两位补零: chrono %H:%M 接受单数字时分是移植分叉, 必须拒。
    assert_eq!(parse_local_time("8:00"), None);
    assert_eq!(parse_local_time("08:0"), None);
    assert_eq!(parse_local_time("8:00:00"), None);
    assert_eq!(parse_local_time("08:00:0"), None);
    assert_eq!(parse_local_time("08"), None);
    assert_eq!(parse_local_time(""), None);
    assert_eq!(parse_local_time(" 08:00"), None);
    assert_eq!(parse_local_time("08:00 "), None);
    // 既有合法形态保持。
    assert!(parse_local_time("08:00").is_some());
    assert!(parse_local_time("08:00:30").is_some());
    assert!(parse_local_time("23:59:59").is_some());
}
