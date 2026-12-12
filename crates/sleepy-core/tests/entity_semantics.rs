//! 六实体语义契约(core-1 交付 3/4)。
//! 契约锚: CourseEntityTest.kt / CourseEntityFlagsTest.kt / SelectedWeeksRoundTripTest.kt
//! (data/parser)/ CourseEntity.kt:131-204 / TimeTableUtils.timeToNode。

use sleepy_core::model::{
    decode_selected_weeks, encode_selected_weeks, Course, CourseColor, CalendarImportRecord,
    ImportDraft, PeriodTable, TimeTable, DEFAULT_TYPE,
};
use sleepy_core::time_table::DEFAULT_TIME_JSON;

fn course(start_week: i32, end_week: i32, ty: i32) -> Course {
    Course {
        id: 0,
        group_id: String::new(),
        table_id: 0,
        course_name: "test".into(),
        day: 1,
        start_node: 1,
        step: 1,
        start_week,
        end_week,
        week_type: ty,
        color: "#FF6750A4".into(),
        ..Course::default()
    }
}

// ---- step 恒跨度 ----

#[test]
fn step_is_span_end_node_is_start_plus_step_minus_one() {
    let mut c = course(1, 16, 0);
    c.start_node = 3;
    c.step = 2;
    assert_eq!(c.end_node(), 4, "3-4 节: step=2 是跨度不是终点");
    c.step = 1;
    assert_eq!(c.end_node(), 3);
}

// ---- ownTime / isIrregularTime 单字段派生 ----

#[test]
fn own_time_and_is_irregular_time_never_drift() {
    let mut c = course(1, 16, 0);
    assert!(!c.own_time);
    assert!(!c.is_irregular_time());
    c.own_time = true;
    assert!(c.is_irregular_time(), "永远同值(CourseEntity.kt:96-98)");
    c.own_time = false;
    assert!(!c.is_irregular_time());
}

#[test]
fn default_flags_are_false_and_alias_empty() {
    // CourseEntityFlagsTest.默认构造_flags_为_false
    let c = Course::default();
    assert!(!c.is_irregular_node);
    assert!(!c.is_irregular_time());
    assert!(!c.own_time);
    assert_eq!(c.alias, "");
}

// ---- type 缺省 3 ----

#[test]
fn missing_type_deserializes_to_explicit_3_not_weekly_0() {
    // CourseEntity.kt:70-74: 解析器缺类型默认 3, 防"周次=6 单次实验"误标每周
    let json = r##"{"groupId":"g","tableId":1,"courseName":"实验","day":1,"startNode":1,"step":1,"startWeek":6,"endWeek":6,"color":"#FF6750A4"}"##;
    let c: Course = serde_json::from_str(json).unwrap();
    assert_eq!(c.week_type, 3);
    assert_eq!(DEFAULT_TYPE, 3);
    assert!(c.in_week(6));
    assert!(!c.in_week(5));
}

// ---- selectedWeeks 编码/解码 ----

#[test]
fn encode_dedups_sorts_and_filters_non_positive() {
    // CourseEntity.kt:195-197
    assert_eq!(encode_selected_weeks(&[7, 3, 5, 3, 0, -2, 9]), "3,5,7,9");
    assert_eq!(encode_selected_weeks(&[]), "");
    assert_eq!(encode_selected_weeks(&[0, -1]), "", "全部非法 → 空串");
}

#[test]
fn decode_trims_and_drops_invalid_entries() {
    // CourseEntity.kt:199-204
    let set = decode_selected_weeks(" 3, 5 ,x,7,-1,0,5").unwrap();
    assert_eq!(set.into_iter().collect::<Vec<_>>(), vec![3, 5, 7]);
    assert_eq!(decode_selected_weeks(""), None);
    assert_eq!(decode_selected_weeks("   "), None);
    assert_eq!(decode_selected_weeks("abc,-3,0"), None, "无有效项 → null");
}

// ---- inWeek: 钳制 + 显式周集优先 ----

#[test]
fn in_week_clamps_to_range_before_type_logic() {
    let c = course(6, 10, 0);
    assert!(!c.in_week(5));
    assert!(!c.in_week(0));
    assert!(!c.in_week(11));
    assert!(c.in_week(6));
    assert!(c.in_week(10));
}

#[test]
fn in_week_type0_weekly_type1_odd_type2_even() {
    // CourseEntityTest.type0/1/2
    for w in 1..=16 {
        assert!(course(1, 16, 0).in_week(w));
        assert_eq!(course(1, 16, 1).in_week(w), w % 2 == 1);
        assert_eq!(course(1, 16, 2).in_week(w), w % 2 == 0);
    }
}

#[test]
fn in_week_type3_single_week_only_that_week() {
    let c = course(6, 6, 3);
    assert!(c.in_week(6));
    assert!(!c.in_week(5));
    assert!(!c.in_week(7));
}

#[test]
fn in_week_type3_without_set_uses_range() {
    // SelectedWeeksRoundTripTest.inWeek_emptySet_fallsBackToRange
    let mut c = course(3, 9, 3);
    c.selected_weeks = "".into();
    let hits: Vec<i32> = (1..=16).filter(|w| c.in_week(*w)).collect();
    assert_eq!(hits, (3..=9).collect::<Vec<_>>());
}

#[test]
fn in_week_explicit_set_overrides_range() {
    // SelectedWeeksRoundTripTest.inWeek_honorsExplicitSet
    let mut c = course(3, 9, 3);
    c.selected_weeks = "3,5,7,8,9".into();
    let hits: Vec<i32> = (3..=9).filter(|w| c.in_week(*w)).collect();
    assert_eq!(hits, vec![3, 5, 7, 8, 9]);
}

#[test]
fn in_week_explicit_set_outside_range_falls_back_to_range() {
    // SelectedWeeksRoundTripTest.inWeek_emptyEffectiveSet_fallsBackToRange
    // explicitWeeks 先滤 [startWeek,endWeek], 全滤空 → 回退区间
    let mut c = course(3, 9, 3);
    c.selected_weeks = "1,2".into();
    let hits: Vec<i32> = (3..=9).filter(|w| c.in_week(*w)).collect();
    assert_eq!(hits, (3..=9).collect::<Vec<_>>());
}

#[test]
fn in_week_explicit_set_partially_outside_range_keeps_intersection() {
    let mut c = course(3, 9, 3);
    c.selected_weeks = "1,2,5,8,12".into();
    let hits: Vec<i32> = (1..=16).filter(|w| c.in_week(*w)).collect();
    assert_eq!(hits, vec![5, 8]);
}

#[test]
fn in_week_explicit_set_ignored_for_non_type3() {
    // CourseEntity.kt:141 — 仅 type=3 生效
    let mut c = course(1, 16, 0);
    c.selected_weeks = "3,5".into();
    assert!(c.in_week(4), "type=0 每周, 显式集不参与");
}

#[test]
fn in_week_illegal_type_falls_back_to_every_week_in_range() {
    // CourseEntityTest.type4_fallsBackToEveryWeekInsideRange_legacySafety
    assert!(course(6, 6, 4).in_week(6));
    assert!(course(6, 6, -1).in_week(6));
    assert!(!course(6, 6, 4).in_week(7), "钳制仍先行");
}

// ---- normalizeNode ----

#[test]
fn normalize_node_edge_slot_forbids_time_remap() {
    // CourseEntityFlagsTest.非常规节次卡_normalizeNode_禁止时间重映射
    let mut c = course(1, 16, 0);
    c.own_time = true;
    c.is_irregular_node = true;
    c.start_node = 0;
    c.step = 1;
    c.start_time = "08:00".into();
    c.end_time = "08:45".into();
    let n = c.normalize_node(DEFAULT_TIME_JSON);
    assert_eq!(n.start_node, 0, "边缘槽位编号即网格位置");
    assert_eq!(n.step, 1);
}

#[test]
fn normalize_node_own_time_maps_to_equivalent_nodes() {
    let mut c = course(1, 16, 0);
    c.own_time = true;
    c.start_node = 5;
    c.step = 1;
    c.start_time = "08:00".into();
    c.end_time = "09:40".into();
    let n = c.normalize_node(DEFAULT_TIME_JSON);
    assert_eq!(n.start_node, 1);
    assert_eq!(n.step, 2);
    // 原值不被就地修改
    assert_eq!(c.start_node, 5);
}

#[test]
fn normalize_node_does_not_bridge_lunch_gap() {
    // TimeTableUtils.timeToNode 2026-09-09 裁决: 12:30 结束不得吸进 14:00 节
    let mut c = course(1, 16, 0);
    c.own_time = true;
    c.start_time = "10:00".into();
    c.end_time = "12:30".into();
    let n = c.normalize_node(DEFAULT_TIME_JSON);
    assert_eq!(n.start_node, 3);
    assert_eq!(n.step, 2, "停在空隙前第4节, 不跨到14:00");
}

#[test]
fn normalize_node_non_own_time_returns_self() {
    let mut c = course(1, 16, 0);
    c.start_node = 7;
    c.step = 3;
    let n = c.normalize_node(DEFAULT_TIME_JSON);
    assert_eq!(n.start_node, 7);
    assert_eq!(n.step, 3);
}

#[test]
fn normalize_node_blank_or_unmappable_time_returns_self() {
    let mut c = course(1, 16, 0);
    c.own_time = true;
    c.start_node = 7;
    c.step = 3;
    c.start_time = "".into();
    c.end_time = "10:00".into();
    let n = c.normalize_node(DEFAULT_TIME_JSON);
    assert_eq!((n.start_node, n.step), (7, 3));
    c.start_time = "bad".into();
    c.end_time = "bad".into();
    let n = c.normalize_node(DEFAULT_TIME_JSON);
    assert_eq!((n.start_node, n.step), (7, 3));
    c.start_time = "08:00".into();
    c.end_time = "08:45".into();
    let n = c.normalize_node("not json");
    assert_eq!((n.start_node, n.step), (7, 3));
}

#[test]
fn normalize_node_before_first_and_after_last_clamp() {
    let mut c = course(1, 16, 0);
    c.own_time = true;
    c.start_time = "06:00".into();
    c.end_time = "07:00".into();
    let n = c.normalize_node(DEFAULT_TIME_JSON);
    assert_eq!(n.start_node, 1, "早于首节用第1节");
    c.start_time = "21:45".into();
    c.end_time = "23:50".into();
    let n = c.normalize_node(DEFAULT_TIME_JSON);
    assert_eq!(n.start_node, 12);
    assert_eq!(n.step, 1, "晚于末节停在最后一节");
}

// ---- 六实体序列化 ----

#[test]
fn course_serializes_with_android_wire_names() {
    let mut c = course(3, 9, 3);
    c.selected_weeks = "3,5,7,8,9".into();
    let v: serde_json::Value = serde_json::to_value(&c).unwrap();
    assert_eq!(v["groupId"], "");
    assert_eq!(v["tableId"], 0);
    assert_eq!(v["courseName"], "test");
    assert_eq!(v["type"], 3);
    assert_eq!(v["startNode"], 1);
    assert_eq!(v["selectedWeeks"], "3,5,7,8,9");
    assert_eq!(v["ownTime"], false);
    let back: Course = serde_json::from_value(v).unwrap();
    assert_eq!(back.selected_weeks, c.selected_weeks);
    assert_eq!(back.week_type, 3);
}

#[test]
fn time_table_defaults_match_entity_defaults() {
    // TimeTableEntity.kt:14-79 默认值
    let t = TimeTable {
        id: 0,
        name: "T".into(),
        start_date: "2026-09-07".into(),
        created_at: 0,
        ..TimeTable::default()
    };
    assert_eq!(t.max_week, 20);
    assert_eq!(t.nodes_per_day, 12);
    assert_eq!(t.time_json, DEFAULT_TIME_JSON);
    assert_eq!(t.color, "#FF6750A4");
    assert!(!t.is_default);
    assert_eq!(t.smart_config_json, "");
    assert_eq!(t.period_table_id, None);
    assert_eq!(t.pre_bind_snapshot_json, "");
    assert!(t.reminder_enabled);
    assert_eq!(t.reminder_override, None);
    assert_eq!(t.import_source_json, "");
    assert_eq!(t.jw_school_source_json, "");
    assert!(!t.jw_school_source_verified);
}

#[test]
fn period_table_defaults_match_entity_defaults() {
    let p = PeriodTable::default();
    assert_eq!(p.nodes_per_day, 12);
    assert_eq!(p.time_json, DEFAULT_TIME_JSON);
    assert_eq!(p.smart_config_json, "");
    assert_eq!(p.combo_schedule_json, "");
}

#[test]
fn import_draft_round_trips_with_string_pk() {
    let d = ImportDraft {
        id: "draft-1".into(),
        source_type: "".into(),
        source_url: "".into(),
        payload_json: "{\"courses\":[]}".into(),
        created_at: 10,
        updated_at: 20,
    };
    let v = serde_json::to_value(&d).unwrap();
    assert_eq!(v["id"], "draft-1");
    assert_eq!(v["payloadJson"], "{\"courses\":[]}");
    let back: ImportDraft = serde_json::from_value(v).unwrap();
    assert_eq!(back, d);
}

#[test]
fn calendar_record_round_trips() {
    let r = CalendarImportRecord {
        id: 1,
        table_id: 2,
        course_id: 3,
        event_date: "2026-09-23".into(),
        calendar_id: 4,
        event_id: 5,
        batch_id: "b".into(),
        fingerprint: "f".into(),
        alarm_requested: true,
        created_at: 100,
    };
    let v = serde_json::to_value(&r).unwrap();
    assert_eq!(v["eventDate"], "2026-09-23");
    assert_eq!(v["alarmRequested"], true);
    let back: CalendarImportRecord = serde_json::from_value(v).unwrap();
    assert_eq!(back, r);
}

#[test]
fn course_color_defaults_to_global_table_key() {
    // CourseColorEntity.kt:19-25
    let c = CourseColor {
        group_id: "g1".into(),
        hue: 123.5,
        ..CourseColor::default()
    };
    assert_eq!(c.table_key, "__global__");
    let v = serde_json::to_value(&c).unwrap();
    assert_eq!(v["tableKey"], "__global__");
    assert_eq!(v["groupId"], "g1");
    let back: CourseColor = serde_json::from_value(v).unwrap();
    assert_eq!(back, c);
}
