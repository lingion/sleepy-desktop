//! jw-5 长尾 UstcScu 组: JwUstcParser.kt(74 行)/JwScuParser.kt(151 行)
//! (b356e2349)直译回归。
//! 基线 JwUstcParserTest.kt 12 例 + JwUstcCrossRepositoryTest.kt USTC 5 例
//! (EAMS print/calendar 2 例随组落 parsers_eams5.rs; toCourseEntities/ownTime
//! 宿主层记档, draft codec 锁替代) + JwScuParserTest.kt 10 例 +
//! JwJsonDataResilienceTest.kt SCU 3 例逐字搬入。
//! ustc/scu 均在 TYPE_PRIORITY, allCandidates 断言方向为正;
//! 均不在 DECLARED_ONLY_TYPES。

use serde_json::json;

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

fn fixture(path: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw/fixtures/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn ustc(source: &str) -> Vec<Course> {
    let courses = parser_for("ustc", source).unwrap().courses;
    assert_eq!(
        courses,
        select_best(source, Some("ustc")).0,
        "selectBest ustc"
    );
    assert!(candidate_types().contains(&"ustc"));
    courses
}

// ══ USTC: JwUstcParserTest 12 例 ══

fn ustc_sample() -> String {
    fixture("ustc/courses.sample.json")
}

// 基线: parses USTC courses - total count is correct。
#[test]
fn ustc_total_count_is_correct() {
    // 4 activities: 1-16 全周 1 + 2-15单 1 + 离散 8 + 1-16双 1 = 11。
    assert_eq!(11, ustc(&ustc_sample()).len());
}

// 基线: parses USTC courses - 高等数学A maps to correct fields。
#[test]
fn ustc_math_maps_to_correct_fields() {
    let courses = ustc(&ustc_sample());
    let math = courses.iter().find(|c| c.name == "高等数学A").unwrap();
    assert_eq!("王教授", math.teacher);
    assert_eq!("教二楼301", math.room, "customPlace=null, 取 room");
    assert_eq!(
        (1, 1, 2, 1, 16, 0),
        (
            math.day,
            math.start_node,
            math.end_node,
            math.start_week,
            math.end_week,
            math.course_type
        )
    );
}

// 基线: parses USTC courses - 大学物理B weekday 3 nodes 5-6 单周。
#[test]
fn ustc_physics_odd_week_start_adjusted() {
    let courses = ustc(&ustc_sample());
    let phys = courses.iter().find(|c| c.name == "大学物理B").unwrap();
    // 2-15单: 单周=奇数, 2 偶 → 校正 3, 终点 15。
    assert_eq!(
        (3, 5, 6, 3, 15, 1),
        (
            phys.day,
            phys.start_node,
            phys.end_node,
            phys.start_week,
            phys.end_week,
            phys.course_type
        )
    );
}

// 基线: parses USTC courses - 离散周 expands to eight entries。
#[test]
fn ustc_discrete_weeks_expand_to_eight_entries() {
    let courses = ustc(&ustc_sample());
    let lab: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "数据结构实验")
        .collect();
    assert_eq!(8, lab.len());
    assert_eq!((5, 7, 8), (lab[0].day, lab[0].start_node, lab[0].end_node));
    let mut weeks: Vec<i32> = lab.iter().map(|c| c.start_week).collect();
    weeks.sort();
    assert_eq!(vec![2, 4, 6, 8, 10, 12, 14, 16], weeks);
}

// 基线: parses USTC courses - 双周课 type 2。
#[test]
fn ustc_even_week_course_type_2() {
    let courses = ustc(&ustc_sample());
    let eng = courses.iter().find(|c| c.name == "英语口语").unwrap();
    // 1-16双: 双周=偶数, 1 奇 → 校正 2, 终点 16。
    assert_eq!(
        (2, 9, 10, 2, 16, 2),
        (
            eng.day,
            eng.start_node,
            eng.end_node,
            eng.start_week,
            eng.end_week,
            eng.course_type
        )
    );
}

// 基线: parses USTC courses - room falls back to customPlace when room null。
#[test]
fn ustc_room_falls_back_to_custom_place() {
    let courses = ustc(&ustc_sample());
    let eng = courses.iter().find(|c| c.name == "英语口语").unwrap();
    assert_eq!("在线", eng.room);
}

// 基线: parses USTC courses - teachers array joins with space。
#[test]
fn ustc_teachers_array_joins_with_space() {
    let source = r#"
    {
      "studentTableVm": {
        "activities": [
          {
            "courseName": "组合数学",
            "campus": null,
            "customPlace": null,
            "room": "A101",
            "teachers": ["张老师", "王老师"],
            "weeksStr": "1-8",
            "weekday": 4,
            "lessonCode": "0304",
            "startUnit": 3, "endUnit": 4
          }
        ]
      }
    }"#;
    let courses = ustc(source);
    assert_eq!(1, courses.len());
    assert_eq!("张老师 王老师", courses[0].teacher);
}

// 基线: clock-only course retains source times with malformed course code。
#[test]
fn ustc_clock_only_retains_source_times_with_malformed_course_code() {
    let source = r#"
    {
      "studentTableVm": {
        "activities": [
          {
            "courseName": "机器学习",
            "campus": "高新园区",
            "customPlace": null,
            "room": "电三楼201",
            "teachers": ["周老师"],
            "weeksStr": "1-16",
            "weekday": 2,
            "startDate": "08:00",
            "endDate": "09:40",
            "lessonCode": "X-77"
          }
        ]
      }
    }"#;
    let courses = ustc(source);
    assert_eq!(1, courses.len());
    assert_eq!(1, courses[0].start_node);
    assert_eq!(
        ("08:00", "09:40"),
        (courses[0].start_time.as_str(), courses[0].end_time.as_str())
    );
}

// 基线: clock-only course retains source times without course code。
#[test]
fn ustc_clock_only_retains_source_times_without_course_code() {
    let source = r#"
    {
      "studentTableVm": {
        "activities": [
          {
            "courseName": "学术道德",
            "campus": null,
            "customPlace": "线上",
            "room": null,
            "teachers": ["吴老师"],
            "weeksStr": "6-9",
            "weekday": 5,
            "startDate": "19:00",
            "endDate": "20:50"
          }
        ]
      }
    }"#;
    let courses = ustc(source);
    assert_eq!(1, courses.len());
    assert_eq!(
        ("19:00", "20:50"),
        (courses[0].start_time.as_str(), courses[0].end_time.as_str())
    );
}

// 基线: confidence is high when studentTableVm anchor present。
#[test]
fn ustc_confidence_high_with_anchor() {
    let out = parser_for("ustc", &ustc_sample()).unwrap();
    assert!(out.confidence >= 80, "confidence was {}", out.confidence);
}

// 基线: confidence is zero when studentTableVm missing。
#[test]
fn ustc_confidence_zero_without_anchor() {
    assert_eq!(0, parser_for("ustc", r#"{"other":{}}"#).unwrap().confidence);
}

// 基线: matchedFeatures lists studentTableVm anchor。
#[test]
fn ustc_matched_features_lists_anchor() {
    let out = parser_for("ustc", &ustc_sample()).unwrap();
    assert!(out
        .matched_features
        .iter()
        .any(|f| f.to_lowercase().contains("studenttablevm")));
}

// ══ USTC: JwUstcCrossRepositoryTest 5 例 ══

fn ustc_cross_source(fields: &str) -> String {
    format!(
        "{{\"studentTableVm\":{{\"activities\":[{{\
        \"courseName\":\"拓扑学\",\"weekday\":3,\"weeksStr\":\"1-5,9-13(单)周\",\
        \"lessonCode\":\"0708\",\"startUnit\":3,\"endUnit\":4,\
        \"startDate\":\"09:45\",\"endDate\":\"11:20\",\"room\":null,\"customPlace\":\"线上教室\",\
        \"teacherDeepVms\":[{{\"person\":{{\"nameZh\":\"王老师\"}}}},{{\"person\":{{\"nameZh\":\"李老师\"}}}}],\
        \"credits\":2.5,\"lessonRemark\":\"研讨课\"{fields}\
    }}]}}}}"
    )
}

// 基线: explicit units win over numeric lesson code and retain clock metadata。
#[test]
fn ustc_explicit_units_win_and_retain_clock_metadata() {
    let courses = ustc(&ustc_cross_source(""));
    let triples: Vec<(i32, i32, i32)> = courses
        .iter()
        .map(|c| (c.start_week, c.end_week, c.course_type))
        .collect();
    assert_eq!(vec![(1, 5, 0), (9, 13, 1)], triples);
    for c in &courses {
        assert_eq!("拓扑学", c.name);
        assert_eq!("王老师 李老师", c.teacher);
        assert_eq!("线上教室", c.room);
        assert_eq!((3, 3, 4), (c.day, c.start_node, c.end_node));
        assert_eq!(
            ("09:45", "11:20"),
            (c.start_time.as_str(), c.end_time.as_str())
        );
        assert_eq!(2.5f32, c.credit);
        assert!(c.note.contains("0708"));
    }
}

// 基线: lesson code alone never supplies period numbers.
#[test]
fn ustc_lesson_code_alone_never_supplies_period_numbers() {
    let text = ustc_cross_source("").replace("\"startUnit\":3,\"endUnit\":4,", "");
    let courses = ustc(&text);
    assert!(!courses.is_empty());
    assert!(courses.iter().all(|c| c.has_actual_time()));
    let swapped: Vec<Course> = ustc(&text.replace("0708", "9999"))
        .into_iter()
        .map(|mut c| {
            c.note = c.note.replace("9999", "0708");
            c
        })
        .collect();
    assert_eq!(courses, swapped);
    assert!(ustc(&text.replace("\"startDate\":\"09:45\",\"endDate\":\"11:20\",", "")).is_empty());
}

// 基线: malformed explicit units are not repaired using course code or clock。
#[test]
fn ustc_malformed_explicit_units_are_not_repaired() {
    for (start, end) in [("0", "4"), ("5", "4"), ("3", "\"invalid\""), ("3", "367")] {
        let text = ustc_cross_source("").replace(
            "\"startUnit\":3,\"endUnit\":4",
            &format!("\"startUnit\":{start},\"endUnit\":{end}"),
        );
        assert!(ustc(&text).is_empty(), "{start}-{end}");
    }
}

// 基线: each week segment retains its own parity and rejects malformed suffix。
#[test]
fn ustc_each_week_segment_retains_own_parity_and_rejects_malformed_suffix() {
    let text = ustc_cross_source("").replace("1-5,9-13(单)周", "1-4(双)周,7-11(单)周,14周");
    let triples: Vec<(i32, i32, i32)> = ustc(&text)
        .iter()
        .map(|c| (c.start_week, c.end_week, c.course_type))
        .collect();
    assert_eq!(vec![(2, 4, 2), (7, 11, 1), (14, 14, 0)], triples);
    for bad in ["8-2周", "3-invalid", "0-4周", "1-3周,garbage", ""] {
        assert!(
            ustc(&text.replace("1-4(双)周,7-11(单)周,14周", bad)).is_empty(),
            "{bad}"
        );
    }
}

// 基线: all explicit high periods survive without interpreting lesson code。
#[test]
fn ustc_all_explicit_high_periods_survive() {
    let text = ustc_cross_source("").replace(
        "\"startUnit\":3,\"endUnit\":4",
        "\"startUnit\":31,\"endUnit\":32",
    );
    let courses = ustc(&text);
    assert_eq!(2, courses.len());
    assert!(courses
        .iter()
        .all(|c| c.start_node == 31 && c.end_node == 32));
}

// 基线: actual USTC clock survives draft and entity conversion。
// toCourseEntities/ownTime/isIrregularTime 宿主层记档, draft codec 锁钟点往返。
#[test]
fn ustc_actual_clock_survives_draft_round_trip() {
    let courses = ustc(&ustc_cross_source(""));
    // 基线 JwSchoolInfo("Z","中国科学技术大学",type=TYPE_USTC) 对位。
    let school = sleepy_jw::catalog::School::new("Z", "中国科学技术大学", "", Some("ustc"));
    let snapshot = JwImportDraftSnapshot {
        school,
        courses: courses.clone(),
        ..Default::default()
    };
    let restored = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
    assert_eq!(courses, restored.courses);
    assert_eq!(
        ("09:45", "11:20"),
        (
            restored.courses[0].start_time.as_str(),
            restored.courses[0].end_time.as_str()
        )
    );
}

// ══ SCU: JwScuParserTest 10 例 ══

fn scu(source: &str) -> Vec<Course> {
    let courses = parser_for("scu", source).unwrap().courses;
    assert_eq!(
        courses,
        select_best(source, Some("scu")).0,
        "selectBest scu"
    );
    assert!(candidate_types().contains(&"scu"));
    courses
}

fn scu_sample() -> String {
    fixture("scu/courses.sample.json")
}

// 基线: parses SCU courses - total count is correct。
#[test]
fn scu_total_count_is_correct() {
    assert_eq!(11, scu(&scu_sample()).len());
}

// 基线: parses SCU courses - 高等数学 maps to correct fields。
#[test]
fn scu_math_maps_to_correct_fields() {
    let courses = scu(&scu_sample());
    let math = courses.iter().find(|c| c.name == "高等数学").unwrap();
    assert_eq!(1, math.day, "raw classDay=0 → day=1");
    assert_eq!((1, 2), (math.start_node, math.end_node));
    assert_eq!("王教授", math.teacher);
    assert_eq!("江安校区一教A楼301", math.room);
    assert_eq!(
        (1, 16, 0),
        (math.start_week, math.end_week, math.course_type)
    );
}

// 基线: parses SCU courses - 大学物理 day mapping (raw 2 to 3)。
#[test]
fn scu_physics_day_mapping() {
    let courses = scu(&scu_sample());
    let phys = courses.iter().find(|c| c.name == "大学物理").unwrap();
    assert_eq!(
        (3, 5, 6, 2, 15),
        (
            phys.day,
            phys.start_node,
            phys.end_node,
            phys.start_week,
            phys.end_week
        )
    );
}

// 基线: parses SCU courses - 离散周 expands to eight entries。
#[test]
fn scu_discrete_weeks_expand_to_eight_single_week_entries() {
    let courses = scu(&scu_sample());
    let lab: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "数据结构实验")
        .collect();
    assert_eq!(8, lab.len());
    assert_eq!((5, 7), (lab[0].day, lab[0].start_node));
    let mut weeks: Vec<i32> = lab.iter().map(|c| c.start_week).collect();
    weeks.sort();
    assert_eq!(vec![2, 4, 6, 8, 10, 12, 14, 16], weeks);
    assert!(lab.iter().all(|c| c.start_week == c.end_week));
}

// 基线: parses SCU courses - 英语口语 weekday 2 nodes 9-10。
#[test]
fn scu_english_weekday_and_nodes() {
    let courses = scu(&scu_sample());
    let eng = courses.iter().find(|c| c.name == "英语口语").unwrap();
    assert_eq!((2, 9, 10), (eng.day, eng.start_node, eng.end_node));
    assert_eq!("望江校区外语楼501", eng.room);
}

fn scu_marked_source(
    name: &str,
    room: &str,
    building: &str,
    week_desc: &str,
    class_day: i32,
) -> String {
    json!({
        "dateList": [{"selectCourseList": [{
            "attendClassTeacher": "X",
            "courseName": name,
            "examTypeName": "",
            "coursePropertiesName": "",
            "courseCategoryName": "",
            "restrictedCondition": "",
            "programPlanName": "",
            "studyModeName": "",
            "unit": 0,
            "timeAndPlaceList": [{
                "classroomName": room,
                "teachingBuildingName": building,
                "weekDescription": week_desc,
                "classSessions": 1,
                "continuingSession": 2,
                "classDay": class_day,
                "campusName": "望江",
                "coureNumber": "X001",
                "coureSequenceNumber": "01",
                "executiveEducationPlanNumber": "E"
            }]
        }]}]
    })
    .to_string()
}

// 基线: weekDescription single week marker kept as type 1。
#[test]
fn scu_single_week_marker_kept_as_type_1() {
    let courses = scu(&scu_marked_source(
        "单周测试",
        "A101",
        "一教",
        "2-15周单",
        0,
    ));
    assert_eq!(1, courses.len());
    // 单周=奇数, 起点 2 偶 → 校正 3。
    assert_eq!(
        (3, 15, 1),
        (
            courses[0].start_week,
            courses[0].end_week,
            courses[0].course_type
        )
    );
}

// 基线: weekDescription double week paren form kept as type 2。
#[test]
fn scu_double_week_paren_form_kept_as_type_2() {
    let courses = scu(&scu_marked_source(
        "双周测试",
        "B202",
        "二教",
        "1-16周（双）",
        1,
    ));
    assert_eq!(1, courses.len());
    // 双周=偶数, 起点 1 奇 → 校正 2。
    assert_eq!(
        (2, 16, 2),
        (
            courses[0].start_week,
            courses[0].end_week,
            courses[0].course_type
        )
    );
}

// 基线: confidence is high when dateList anchor present。
#[test]
fn scu_confidence_high_with_anchor() {
    let out = parser_for("scu", &scu_sample()).unwrap();
    assert!(out.confidence >= 80, "confidence was {}", out.confidence);
}

// 基线: confidence is zero when dateList missing。
#[test]
fn scu_confidence_zero_without_anchor() {
    assert_eq!(0, parser_for("scu", r#"{"other":[]}"#).unwrap().confidence);
}

// 基线: matchedFeatures lists selectCourseList anchor。
#[test]
fn scu_matched_features_lists_anchor() {
    let out = parser_for("scu", &scu_sample()).unwrap();
    assert!(out
        .matched_features
        .iter()
        .any(|f| f.to_lowercase().contains("selectcourselist")));
}

// ══ SCU: JwJsonDataResilienceTest 3 例 ══

fn scu_resilience_course(name: &str) -> serde_json::Value {
    json!({
        "courseName": name,
        "attendClassTeacher": "甲",
        "timeAndPlaceList": [{
            "teachingBuildingName": "楼",
            "classroomName": "A",
            "weekDescription": "1,3周",
            "classSessions": 1,
            "continuingSession": 2,
            "classDay": 2
        }]
    })
}

// 基线: SCU retains every explicit date group after unrelated or empty groups。
#[test]
fn scu_retains_every_explicit_date_group_after_empty_groups() {
    let source = json!({"dateList": [
        {"selectCourseList": []},
        {"selectCourseList": [scu_resilience_course("专题")]}
    ]})
    .to_string();
    let want: Vec<Course> = [1, 3]
        .iter()
        .map(|w| Course::new("专题", "楼A", "甲", 3, 1, 2, *w, *w))
        .collect();
    assert_eq!(want, parser_for("scu", &source).unwrap().courses);
}

// 基线: SCU explicit malformed duration never becomes a single period。
#[test]
fn scu_explicit_malformed_duration_never_becomes_a_single_period() {
    let mut bad = scu_resilience_course("坏课");
    bad["timeAndPlaceList"][0]["continuingSession"] = json!("broken");
    let source = json!({"dateList": [
        {"selectCourseList": [bad, scu_resilience_course("专题")]}
    ]})
    .to_string();
    let want: Vec<Course> = [1, 3]
        .iter()
        .map(|w| Course::new("专题", "楼A", "甲", 3, 1, 2, *w, *w))
        .collect();
    assert_eq!(want, parser_for("scu", &source).unwrap().courses);
}

// 基线: SCU structural confidence includes actual later date groups。
#[test]
fn scu_structural_confidence_includes_actual_later_date_groups() {
    let source = json!({"dateList": [
        "unrelated",
        {"selectCourseList": [scu_resilience_course("专题")]}
    ]})
    .to_string();
    let out = parser_for("scu", &source).unwrap();
    let want: Vec<Course> = [1, 3]
        .iter()
        .map(|w| Course::new("专题", "楼A", "甲", 3, 1, 2, *w, *w))
        .collect();
    assert_eq!(want, out.courses);
    assert!(out.confidence > 0);
    assert!(out
        .matched_features
        .contains(&"selectCourseList".to_string()));
}
