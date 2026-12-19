//! WakeUpShareImportRegressionTest(b356e2349, 107 行)端到端对位:
//! 真实五段分享数据 → buildScheduleJson → ScheduleParser.parse 全链。
//! 另锁 looksLikeShareCode 窄窗(WakeUpShareClient.kt:45-50)。

use serde_json::{json, Value};
use sleepy_core::format::schedule_parser;
use sleepy_core::time_table::{
    merge_most_complete, parse_time_slot_rows, validate_period_rows, PeriodValidationResult,
};
use sleepy_core::wakeup::protocol::{self, ShareParts};

fn parts() -> ShareParts {
    let text = include_str!("fixtures/android/wakeup/share-five-segments-sanitized.txt");
    protocol::parse_raw_schedule_data(text).unwrap()
}

fn parse_parts(p: &ShareParts) -> sleepy_core::format::native_parser::ParseResult {
    let body = protocol::build_schedule_json(p);
    schedule_parser::parse(&body, 42, "#FF6750A4").unwrap()
}

#[test]
fn all_thirty_five_arrangements_keep_their_original_fields() {
    let source = parts();
    let parsed = parse_parts(&source);
    assert_eq!(35, parsed.courses.len());
    for (course, raw) in parsed.courses.iter().zip(source.course_detail_raw.iter()) {
        let detail = raw.as_object().unwrap();
        let id = detail["id"].as_i64().unwrap();
        assert_eq!(format!("Course {id}"), course.course_name, "Course {id}");
        assert_eq!(format!("Teacher {id}"), course.teacher, "Course {id}");
        assert_eq!(format!("Room {id}"), course.room, "Course {id}");
        assert_eq!(detail["day"].as_i64().unwrap() as i32, course.day);
        assert_eq!(
            detail["startNode"].as_i64().unwrap() as i32,
            course.start_node
        );
        assert_eq!(detail["step"].as_i64().unwrap() as i32, course.step);
        assert_eq!(
            detail["startWeek"].as_i64().unwrap() as i32,
            course.start_week
        );
        assert_eq!(detail["endWeek"].as_i64().unwrap() as i32, course.end_week);
        assert_eq!(detail["type"].as_i64().unwrap() as i32, course.week_type);
    }
    let experiments: Vec<_> = parsed
        .courses
        .iter()
        .filter(|c| c.start_node + c.step - 1 == 13)
        .collect();
    assert_eq!(1, experiments.len());
    assert_eq!(10, experiments[0].start_node);
    assert_eq!(4, experiments[0].step);
    assert_eq!(13, experiments[0].start_week);
    assert_eq!(16, experiments[0].end_week);
}

#[test]
fn all_selected_source_clocks_are_preserved_including_unused_tail_for_review() {
    let source = parts();
    let parsed = parse_parts(&source);
    let rows = parse_time_slot_rows(&parsed.time_json);
    assert_eq!(20, parsed.nodes_per_day);
    assert_eq!(
        (1..=20).collect::<Vec<i32>>(),
        rows.iter().map(|r| r.node).collect::<Vec<_>>()
    );
    for (row, raw) in rows.iter().zip(source.time_slots_raw.iter()) {
        let o = raw.as_object().unwrap();
        assert_eq!(o["startTime"].as_str().unwrap(), row.start);
        assert_eq!(o["endTime"].as_str().unwrap(), row.end);
    }
    let confirmed = merge_most_complete("", &parsed.time_json, parsed.nodes_per_day);
    assert_eq!(rows, parse_time_slot_rows(&confirmed));
    assert_eq!("21:35", rows[12].start);
    assert_eq!("22:20", rows[12].end);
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
fn declared_name_and_semester_length_survive_the_online_and_json_parser_chain() {
    let mut source = parts();
    source.ui_config.insert("maxWeek".into(), json!(19));
    let parsed = parse_parts(&source);
    assert_eq!("WakeUp source term", parsed.table_name);
    assert_eq!(19, parsed.max_week);
}

#[test]
fn own_clock_and_course_note_survive_the_online_parser_chain() {
    let mut source = parts();
    let mut first = source.course_detail_raw[0].as_object().unwrap().clone();
    first.insert("ownTime".into(), json!(true));
    first.insert("startTime".into(), json!("18:40"));
    first.insert("endTime".into(), json!("20:15"));
    first.insert("courseNote".into(), json!("bring equipment"));
    source.course_detail_raw = vec![Value::Object(first)];
    let parsed = parse_parts(&source);
    assert_eq!(1, parsed.courses.len());
    let c = &parsed.courses[0];
    assert!(c.own_time);
    assert_eq!("18:40", c.start_time);
    assert_eq!("20:15", c.end_time);
    assert_eq!("bring equipment", c.note);
}

#[test]
fn both_wakeup_json_and_encoded_share_text_keep_declared_semester_length() {
    let body = r#"{"name":"term","tableInfo":{"maxWeek":19},"courses":[{"name":"lab","day":2,"startNode":10,"step":4,"startWeek":13,"endWeek":16,"type":0}]}"#;
    assert_eq!(
        19,
        schedule_parser::parse(body, 42, "#FF6750A4")
            .unwrap()
            .max_week
    );
    let root: Value = serde_json::from_str(body).unwrap();
    let course_json = root["courses"].to_string();
    let encoded = sleepy_core::wakeup::crypto::android_quote(&course_json);
    let shared = json!({
        "name": "term",
        "tableInfo": {"maxWeek": 19},
        "courseDetailJson": encoded,
    })
    .to_string();
    assert_eq!(
        19,
        schedule_parser::parse(&shared, 42, "#FF6750A4")
            .unwrap()
            .max_week
    );
}

#[test]
fn inactive_own_clock_fields_do_not_change_period_based_courses() {
    let mut source = parts();
    let mut detail = source.course_detail_raw[0].as_object().unwrap().clone();
    detail.insert("ownTime".into(), json!(false));
    detail.insert("startTime".into(), json!("18:40"));
    detail.insert("endTime".into(), json!("20:15"));
    source.course_detail_raw = vec![Value::Object(detail)];
    let parsed = parse_parts(&source);
    let c = &parsed.courses[0];
    assert!(!c.own_time);
    assert_eq!("", c.start_time);
    assert_eq!("", c.end_time);
}

// ---- buildScheduleJson 形态锁(WakeUpShareClient.kt:127-194) ----

#[test]
fn build_schedule_json_root_key_order_and_conditional_fields() {
    let source = parts();
    let body = protocol::build_schedule_json(&source);
    // 键序: name, startDate, courses, tableInfo; tableInfo: timeList, nodesPerDay, maxWeek
    let name_at = body.find("\"name\"").unwrap();
    let start_at = body.find("\"startDate\"").unwrap();
    let courses_at = body.find("\"courses\"").unwrap();
    let table_at = body.find("\"tableInfo\"").unwrap();
    assert!(name_at < start_at && start_at < courses_at && courses_at < table_at);
    let time_list_at = body.find("\"timeList\"").unwrap();
    let nodes_at = body.find("\"nodesPerDay\"").unwrap();
    let max_week_at = body.find("\"maxWeek\"").unwrap();
    assert!(time_list_at < nodes_at && nodes_at < max_week_at);
    // 课程键序: name,teacher,position,note,day,startNode,step,startWeek,endWeek,type
    let first_course = &body[courses_at..table_at];
    let keys = [
        "\"name\"",
        "\"teacher\"",
        "\"position\"",
        "\"note\"",
        "\"day\"",
        "\"startNode\"",
        "\"step\"",
        "\"startWeek\"",
        "\"endWeek\"",
        "\"type\"",
    ];
    let positions: Vec<usize> = keys.iter().map(|k| first_course.find(k).unwrap()).collect();
    assert!(positions.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn build_schedule_json_omits_start_date_when_null_and_defaults_name() {
    let mut source = parts();
    source.ui_config.remove("startDate");
    source.ui_config.remove("tableName");
    source.ui_config.remove("maxWeek");
    let body = protocol::build_schedule_json(&source);
    assert!(
        !body.contains("\"startDate\""),
        "null 学期起点省略字段, 不伪造 1970"
    );
    assert!(!body.contains("\"maxWeek\""));
    let root: Value = serde_json::from_str(&body).unwrap();
    assert_eq!("WakeUP 分享课表", root["name"].as_str().unwrap());
}

#[test]
fn build_schedule_json_own_time_literal_true_string_only() {
    // ownTime 判定是 content == "true" 字面比较: 布尔 true 的 content 是 "true" 命中,
    // 字符串 "True"/"1" 不命中(基线 :157)
    let mut source = parts();
    let mut detail = source.course_detail_raw[0].as_object().unwrap().clone();
    detail.insert("ownTime".into(), json!("True"));
    detail.insert("startTime".into(), json!("18:40"));
    detail.insert("endTime".into(), json!("20:15"));
    source.course_detail_raw = vec![Value::Object(detail)];
    let body = protocol::build_schedule_json(&source);
    // timeList 自带 startTime 键 — 只查 courses 段
    let courses_seg = &body[body.find("\"courses\"").unwrap()..body.find("\"tableInfo\"").unwrap()];
    assert!(
        !courses_seg.contains("\"startTime\""),
        "ownTime 非字面 true 不写课程时间: {courses_seg}"
    );
}

#[test]
fn build_schedule_json_drops_rows_missing_required_fields() {
    let mut source = parts();
    let good = source.course_detail_raw[0].clone();
    let mut no_day = source.course_detail_raw[1].as_object().unwrap().clone();
    no_day.remove("day");
    let mut no_id = source.course_detail_raw[2].as_object().unwrap().clone();
    no_id.remove("id");
    source.course_detail_raw = vec![good, Value::Object(no_day), Value::Object(no_id)];
    let parsed = parse_parts(&source);
    assert_eq!(1, parsed.courses.len());
    assert_eq!("Course 0", parsed.courses[0].course_name);
}

// ---- looksLikeShareCode 窄窗(WakeUpShareClient.kt:45-50) ----

#[test]
fn looks_like_share_code_narrow_window() {
    assert!(protocol::looks_like_share_code("abcdEFGH1234"));
    assert!(protocol::looks_like_share_code("  abcdEFGH1234  "));
    assert!(protocol::looks_like_share_code(
        "分享口令为「abcdEFGH1234」"
    ));
    assert!(!protocol::looks_like_share_code(""));
    assert!(!protocol::looks_like_share_code("   "));
    assert!(!protocol::looks_like_share_code(
        "{\"name\":\"x\",\"courses\":[]}"
    ));
    assert!(!protocol::looks_like_share_code(
        "BEGIN:VCALENDAR\nEND:VCALENDAR"
    ));
    assert!(!protocol::looks_like_share_code("分享口令"));
    assert!(!protocol::looks_like_share_code(
        "高数 张三 A101 1 1-2 1-16 0"
    ));
}
