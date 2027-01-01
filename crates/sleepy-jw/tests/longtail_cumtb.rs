//! cumtb 族: UndergradRoundThreeHfuAliasTest 5 + JwWakeUpCompatParserTest cumtb 2 +
//! JwActualTimeImportTest HFU 全链 1。基线 b356e2349;
//! JwCumtbParser(JwWakeUpCompatParsers.kt L1396)的 sleepy-jw 接缝, 解析本体 =
//! core compat::cumtb(单点), 本文件锁 parser/registry 接缝与三键路由。
//! HFU ActualTime 用例: 全链 generate→codec→to_course_entities。

use serde_json::{json, Value};
use sleepy_jw::course::Course;
use sleepy_jw::draft::{to_course_entities, JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::parsers::cumtb::{confidence, generate, matched_features};
use sleepy_jw::registry::{parser_for, select_best};

fn course(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    from: i32,
    to: i32,
    st: &str,
    et: &str,
) -> Course {
    let mut c = Course::new(name, room, teacher, day, sn, en, from, to);
    c.start_time = st.to_string();
    c.end_time = et.to_string();
    c
}

fn row(id: i64, day: i64, week: i64, first: i64, last: i64, teacher: &str, room: &str) -> Value {
    json!({"lessonId": id, "weekday": day, "weekIndex": week, "startTime": first, "endTime": last,
        "personName": teacher, "room": {"nameZh": room}})
}

fn wrap(rows: &[Value]) -> String {
    json!({"result": {"lessonList": [{"id": 1, "courseName": "物理"}, {"id": 2, "courseName": "英语"}],
        "scheduleList": rows}}).to_string()
}

fn routes(type_: &str, source: &str) -> Vec<Course> {
    let courses = parser_for(type_, source).unwrap().courses;
    assert_eq!(
        courses,
        select_best(source, Some(type_)).0,
        "selectBest {type_}"
    );
    assert_eq!(generate(source), courses, "direct {type_}");
    courses
}

// ─── UndergradRoundThreeHfuAliasTest ─────────────────────

#[test]
fn hfu_shape_and_three_aliases_retain_complete_course_associations() {
    let source = wrap(&[
        row(1, 1, 1, 800, 940, "王老师", "A"),
        row(2, 7, 8, 1400, 1650, "李老师", "B"),
        row(1, 2, 5, 1900, 1950, "赵老师", "C"),
    ]);
    let expected = vec![
        course("物理", "A", "王老师", 1, 1, 2, 1, 1, "08:00", "09:40"),
        course("英语", "B", "李老师", 7, 5, 7, 8, 8, "14:00", "16:50"),
        course("物理", "C", "赵老师", 2, 9, 9, 5, 5, "19:00", "19:50"),
    ];
    assert_eq!(expected, generate(&source));
    for type_ in ["cumtb", "ahnu", "hfu"] {
        assert_eq!(expected, routes(type_, &source), "{type_}");
    }
}

#[test]
fn absent_lesson_and_nullable_teacher_room_keep_known_occurrence_and_clock() {
    let mut item = row(99, 2, 5, 1000, 1050, "", "");
    item.as_object_mut()
        .unwrap()
        .insert("personName".to_string(), Value::Null);
    item.as_object_mut()
        .unwrap()
        .insert("room".to_string(), Value::Null);
    assert_eq!(
        vec![course("未知", "", "", 2, 3, 3, 5, 5, "10:00", "10:50")],
        generate(&wrap(&[item]))
    );
}

#[test]
fn equal_node_inference_never_merges_different_actual_clock_pairs_or_teachers() {
    let source = wrap(&[
        row(1, 1, 1, 800, 850, "甲", "A"),
        row(1, 1, 3, 805, 855, "甲", "A"),
        row(1, 1, 5, 800, 850, "乙", "B"),
    ]);
    assert_eq!(
        vec![
            course("物理", "A", "甲", 1, 1, 1, 1, 1, "08:00", "08:50"),
            course("物理", "A", "甲", 1, 1, 1, 3, 3, "08:05", "08:55"),
            course("物理", "B", "乙", 1, 1, 1, 5, 5, "08:00", "08:50"),
        ],
        generate(&source)
    );
}

#[test]
fn source_short_duration_branch_is_two_nodes_and_actual_time_stays_exact() {
    assert_eq!(
        vec![course(
            "物理",
            "A",
            "王老师",
            1,
            1,
            2,
            1,
            1,
            "08:00",
            "08:40"
        )],
        generate(&wrap(&[row(1, 1, 1, 800, 840, "王老师", "A")]))
    );
}

#[test]
fn invalid_day_week_clock_and_non_integral_fields_never_manufacture_occurrences() {
    let invalid: [(&str, Value); 11] = [
        ("weekday", json!(8)),
        ("weekIndex", json!(0)),
        ("startTime", json!(860)),
        ("endTime", json!(2400)),
        ("endTime", json!(800)),
        ("weekday", json!(1.5)),
        ("weekIndex", json!(2.5)),
        ("startTime", json!(800.5)),
        ("endTime", json!(940.5)),
        ("lessonId", json!(1.5)),
        ("weekIndex", json!("bad")),
    ];
    for (key, value) in invalid {
        let mut item = row(1, 1, 1, 800, 940, "王老师", "A");
        item.as_object_mut()
            .unwrap()
            .insert(key.to_string(), value.clone());
        assert!(generate(&wrap(&[item])).is_empty(), "{key}={value}");
    }
    let mut item = row(1, 1, 1, 800, 940, "王老师", "A");
    item.as_object_mut()
        .unwrap()
        .insert("startTime".to_string(), Value::Null);
    assert!(generate(&wrap(&[item])).is_empty(), "startTime=NULL");
}

// ─── JwWakeUpCompatParserTest cumtb 2 ────────────────────

#[test]
fn cumtb_joins_lesson_names_to_schedule_rows_and_converts_time() {
    let source = r#"{"result":{"lessonList":[{"id":7,"courseName":"数据库"}],"scheduleList":[{"lessonId":7,"personName":"李老师","weekday":4,"weekIndex":6,"startTime":800,"endTime":945,"room":{"nameZh":"信科-201"}}]}}"#;
    let courses = generate(source);
    assert_eq!(1, courses.len());
    let c = &courses[0];
    assert_eq!("数据库", c.name);
    assert_eq!(4, c.day);
    assert_eq!(1, c.start_node);
    assert_eq!(2, c.end_node);
    assert_eq!("信科-201", c.room);
    assert_eq!(6, c.start_week);
}

#[test]
fn cumtb_unknown_lesson_falls_back_to_placeholder_not_dropped() {
    // WakeUp oo000o.java:45 — lessonList 缺失的 lessonId → "未知", 行不丢。
    let source = r#"{"result":{"lessonList":[],"scheduleList":[{"lessonId":99,"personName":"王老师","weekday":2,"weekIndex":3,"startTime":1400,"endTime":1535,"room":{"nameZh":"教1-102"}}]}}"#;
    let courses = generate(source);
    assert_eq!(1, courses.len());
    assert_eq!("未知", courses[0].name);
    assert_eq!(2, courses[0].day);
    assert_eq!(5, courses[0].start_node);
    assert_eq!("教1-102", courses[0].room);
}

// ─── JwActualTimeImportTest HFU 全链 ─────────────────────

#[test]
fn hfu_schedule_keeps_actual_clock_times_through_draft_and_entity_mapping() {
    let courses = generate(
        r#"{"result":{
      "lessonList":[{"id":7,"courseName":"实验"}],
      "scheduleList":[{"lessonId":7,"weekday":3,"weekIndex":5,
        "startTime":815,"endTime":950,"personName":"王老师","room":{"nameZh":"A101"}}]
    }}"#,
    );
    let snapshot = JwImportDraftSnapshot {
        school: sleepy_jw::catalog::School {
            sort_key: "T".to_string(),
            name: "时间回归".to_string(),
            ..Default::default()
        },
        courses,
        ..Default::default()
    };
    let json = JwImportDraftCodec::to_json(&snapshot);
    let restored = JwImportDraftCodec::from_json(&json).unwrap();
    let entities = to_course_entities(&restored.courses, 9, "#FF6750A4").unwrap();
    let entity = entities.first().unwrap();
    assert_eq!(1, entities.len());
    assert_eq!("实验", entity.course_name);
    assert_eq!("王老师", entity.teacher);
    assert_eq!("A101", entity.room);
    assert_eq!(3, entity.day);
    assert_eq!(5, entity.start_week);
    assert_eq!(5, entity.end_week);
    assert_eq!("08:15", entity.start_time);
    assert_eq!("09:50", entity.end_time);
    assert!(entity.own_time);
    // Android JwActualTimeImportTest.kt:31-32 检查的是非常规时间, 不是边缘节次。
    assert!(entity.is_irregular_time());
    assert!(!entity.is_irregular_node);
}

// 基线 JwActualTimeImportTest: invalid actual clock values are rejected
// instead of converted into period courses。jw-5 归属核验补落: 基线 3 例中
// HFU 全链(cbcb3c7)与自定义时间桥接(parsers_secondary_sg_asset)已落,
// 本例坏时钟 codec 拒绝此前无对位, from_json 校验实现已在(既有实现回归锁)。
#[test]
fn hfu_invalid_actual_clock_values_rejected_not_converted_to_period_courses() {
    for (start, end) in [
        ("25:00", "26:00"),
        ("09:70", "10:30"),
        ("10:30", "09:30"),
        ("09:30", ""),
    ] {
        let snapshot = JwImportDraftSnapshot {
            school: sleepy_jw::catalog::School {
                sort_key: "T".to_string(),
                name: "时间回归".to_string(),
                ..Default::default()
            },
            courses: vec![Course::new("课", "", "", 1, 1, 2, 1, 2)],
            ..Default::default()
        };
        let mut value: Value =
            serde_json::from_str(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
        value["courses"][0]["startTime"] = json!(start);
        value["courses"][0]["endTime"] = json!(end);
        assert_eq!(
            None,
            JwImportDraftCodec::from_json(&value.to_string()),
            "{start}-{end}"
        );
    }
}

// ─── confidence/features 静态锚(WakeUpMarkerParser 继承) ─

#[test]
fn cumtb_confidence_and_features_follow_marker_semantics() {
    assert_eq!(0, confidence("<html>plain</html>"));
    assert_eq!(70, confidence("{}"));
    assert_eq!(90, confidence("{\"result\":{\"schedule-table\":1}}"));
    assert!(matched_features("{}").is_empty());
    assert_eq!(
        vec!["marker=course-table".to_string()],
        matched_features("{\"course-table\":1}")
    );
}
