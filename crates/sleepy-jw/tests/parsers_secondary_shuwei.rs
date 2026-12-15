//! shuwei 族: UndergradRoundThreeShuweiMatrixAliasTest 4 /
//! UndergradRoundThreeShuweiStudentAliasTest 5(直译 parsers::eams5 三形态首支,
//! jw-3 已译不重复搬运的仅比对) / JwWakeUpCompatParserTest shuwei 1 /
//! JwProtocolOccurrenceParityTest shuwei 2 / JwClassicEamsParserTest
//! nbcc-shuwei-mixed 裁决 1。基线 b356e2349; 解析本体 = core compat::shuwei
//! (core-4 单点), 本文件锁 parser/registry 接缝。
//! JwImportDraftCodec 往返属草稿编解码批, 记档。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::shuwei::{confidence, generate, matched_features};
use sleepy_jw::registry::{parser_for, select_best};

fn jc(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    from: i32,
    to: i32,
) -> Course {
    Course::new(name, room, teacher, day, sn, en, from, to)
}

fn course(name: &str, teacher: &str, room: &str, weeks: &str) -> serde_json::Value {
    serde_json::json!({"courseName": name, "teacherName": teacher, "roomName": room, "vaildWeeks": weeks})
}

fn matrix(units: i32, entries: &[(usize, serde_json::Value)]) -> String {
    let max = entries.iter().map(|(i, _)| *i).max().unwrap_or(0);
    let mut slots: Vec<serde_json::Value> = (0..=max).map(|_| serde_json::json!([])).collect();
    for (index, item) in entries {
        slots[*index].as_array_mut().unwrap().push(item.clone());
    }
    serde_json::json!({"unitCount": units, "activities": slots}).to_string()
}

fn routes_shuwei(type_: &str, source: &str) -> Vec<Course> {
    let courses = parser_for(type_, source).unwrap().courses;
    assert_eq!(
        courses,
        select_best(source, Some(type_)).0,
        "selectBest {type_}"
    );
    assert_eq!(generate(source), courses, "direct {type_}");
    courses
}

// ─── UndergradRoundThreeShuweiMatrixAliasTest ────────────

#[test]
fn matrix_position_uses_declared_unit_count_and_keeps_every_teacher_room() {
    let source = matrix(
        32,
        &[
            (31, course("物理(理论)", "王老师", "A", "010001001")),
            (31, course("英语", "李老师", "B", "0010001")),
            (32, course("数学", "陈老师", "C", "0111")),
        ],
    );
    assert_eq!(
        vec![
            jc("物理(理论)", "A", "王老师", 1, 32, 32, 1, 1),
            jc("物理(理论)", "A", "王老师", 1, 32, 32, 5, 5),
            jc("物理(理论)", "A", "王老师", 1, 32, 32, 8, 8),
            jc("英语", "B", "李老师", 1, 32, 32, 2, 2),
            jc("英语", "B", "李老师", 1, 32, 32, 6, 6),
            jc("数学", "C", "陈老师", 2, 1, 1, 1, 1),
            jc("数学", "C", "陈老师", 2, 1, 1, 2, 2),
            jc("数学", "C", "陈老师", 2, 1, 1, 3, 3),
        ],
        generate(&source)
    );
}

#[test]
fn matrix_uses_course_units_length_then_source_default_twelve() {
    let base = serde_json::from_str::<serde_json::Value>(&matrix(
        12,
        &[(12, course("物理", "王老师", "A", "010"))],
    ))
    .unwrap();
    let mut base = base.as_object().unwrap().clone();
    base.remove("unitCount");
    assert_eq!(
        vec![jc("物理", "A", "王老师", 2, 1, 1, 1, 1)],
        generate(&serde_json::Value::Object(base.clone()).to_string())
    );
    base.insert(
        "courseUnits".to_string(),
        serde_json::json!([{}, {}, {}, {}]),
    );
    assert_eq!(
        vec![jc("物理", "A", "王老师", 4, 1, 1, 1, 1)],
        generate(&format!("index.js');{}", serde_json::Value::Object(base)))
    );
}

#[test]
fn matrix_does_not_shift_reserved_week_zero_or_accept_malformed_bits_and_counts() {
    let source = matrix(12, &[(0, course("物理", "王老师", "A", "110"))]);
    assert_eq!(
        vec![jc("物理", "A", "王老师", 1, 1, 1, 1, 1)],
        generate(&source)
    );
    for mask in ["100", "", "01x1", "0000"] {
        assert!(
            generate(&matrix(12, &[(0, course("物理", "王老师", "A", mask))])).is_empty(),
            "{mask}"
        );
    }
    for count in [0, -1] {
        assert!(
            generate(&matrix(count, &[(0, course("物理", "王老师", "A", "01"))])).is_empty(),
            "{count}"
        );
    }
    assert!(generate(&matrix(12, &[(84, course("物理", "王老师", "A", "01"))])).is_empty());
}

#[test]
fn all_eight_source_aliases_reach_the_matrix_contract() {
    let source = matrix(12, &[(0, course("物理", "王老师", "A", "010001"))]);
    let expected = vec![
        jc("物理", "A", "王老师", 1, 1, 1, 1, 1),
        jc("物理", "A", "王老师", 1, 1, 1, 5, 5),
    ];
    for type_ in [
        "shuwei_m",
        "shuwei_json",
        "xatu_shuwei",
        "sias_shuwei",
        "snut_shuwei",
        "uestc_shuwei",
        "hunnu_shuwei",
        "xsyu_shuwei",
    ] {
        assert_eq!(expected, routes_shuwei(type_, &source), "{type_}");
    }
}

// ─── UndergradRoundThreeShuweiStudentAliasTest(消费 jw-3 eams5 接缝) ──

fn activity(
    name: &str,
    day: i32,
    first: i32,
    last: i32,
    weeks: serde_json::Value,
    room: &str,
    teacher: &str,
) -> serde_json::Value {
    serde_json::json!({
        "courseName": name, "weekday": day, "startUnit": first, "endUnit": last,
        "weekIndexes": weeks, "room": room, "teachers": [teacher], "credits": 2.5,
        "lessonCode": "CODE", "lessonRemark": "备注",
    })
}

fn student_source(weeks: serde_json::Value) -> String {
    serde_json::json!({"studentTableVm": {"activities": [activity("物理", 1, 3, 4, weeks, "A", "王老师")]}}).to_string()
}

fn student_course(week: i32) -> Course {
    let mut c = jc("物理", "A", "王老师", 1, 3, 4, week, week);
    c.credit = 2.5;
    c.note = "CODE备注".to_string();
    c
}

#[test]
fn student_tables_and_all_aliases_preserve_complete_field_associations() {
    let source = serde_json::json!({
        "studentTableVms": [{"activities": [activity("物理", 1, 31, 32, serde_json::json!([1, 5, 9]), "A", "王老师")]}],
        "studentTableVm": {"activities": [activity("英语", 7, 3, 4, serde_json::json!([2, 6]), "B", "李老师")]}
    }).to_string();
    let mut expected: Vec<Course> = [1, 5, 9]
        .iter()
        .map(|w| {
            let mut c = jc("物理", "A", "王老师", 1, 31, 32, *w, *w);
            c.credit = 2.5;
            c.note = "CODE备注".to_string();
            c
        })
        .collect();
    for w in [2, 6] {
        let mut c = jc("英语", "B", "李老师", 7, 3, 4, w, w);
        c.credit = 2.5;
        c.note = "CODE备注".to_string();
        expected.push(c);
    }
    assert_eq!(expected, sleepy_jw::parsers::eams5::generate(&source));
    for type_ in ["nwpu", "jmu", "shuwei_new"] {
        let courses = parser_for(type_, &source).unwrap().courses;
        assert_eq!(expected, courses, "{type_}");
        assert_eq!(
            expected,
            select_best(&source, Some(type_)).0,
            "selectBest {type_}"
        );
    }
}

#[test]
fn source_numeric_weeks_keep_every_sparse_occurrence_and_duplicate_handling() {
    let source = student_source(serde_json::json!([8, 2, 8, 5]));
    let expected: Vec<Course> = [2, 5, 8].iter().map(|w| student_course(*w)).collect();
    assert_eq!(expected, sleepy_jw::parsers::eams5::generate(&source));
}

#[test]
fn existing_text_week_extension_rejects_malformed_and_empty_parity_ranges() {
    for weeks in [
        "1-bad",
        "8-1",
        "1,garbage5",
        "6-6单",
        "0-8",
        "1-8(单双)",
        "1-8单(双)",
        "1-8,",
    ] {
        assert!(
            sleepy_jw::parsers::eams5::generate(&student_source(serde_json::json!(weeks)))
                .is_empty(),
            "{weeks}"
        );
    }
    let expected = vec![
        {
            let mut c = jc("物理", "A", "王老师", 1, 3, 4, 2, 8);
            c.course_type = 2;
            c.credit = 2.5;
            c.note = "CODE备注".to_string();
            c
        },
        {
            let mut c = jc("物理", "A", "王老师", 1, 3, 4, 11, 15);
            c.course_type = 1;
            c.credit = 2.5;
            c.note = "CODE备注".to_string();
            c
        },
    ];
    assert_eq!(
        expected,
        sleepy_jw::parsers::eams5::generate(&student_source(serde_json::json!(
            "1-8周(双),11-15 odd"
        )))
    );
}

#[test]
fn numeric_week_array_rejects_invalid_members_instead_of_keeping_a_partial_course() {
    for weeks in [
        serde_json::json!([1, "bad", 5]),
        serde_json::json!([0, 2]),
        serde_json::json!([1.5, 5]),
    ] {
        assert!(sleepy_jw::parsers::eams5::generate(&student_source(weeks)).is_empty());
    }
}

#[test]
fn student_invalid_bounds_reject_and_invalid_credit_becomes_zero() {
    let cases: [(&str, serde_json::Value); 4] = [
        ("weekday", serde_json::json!(8)),
        ("startUnit", serde_json::json!(0)),
        ("endUnit", serde_json::json!(2)),
        ("courseName", serde_json::json!("")),
    ];
    for (key, value) in cases {
        let mut item = activity("物理", 1, 3, 4, serde_json::json!([2]), "A", "王老师");
        item.as_object_mut().unwrap().insert(key.to_string(), value);
        let source = serde_json::json!({"studentTableVm": {"activities": [item]}}).to_string();
        assert!(
            sleepy_jw::parsers::eams5::generate(&source).is_empty(),
            "{key}"
        );
    }
    for credit in ["NaN", "Infinity", "-2"] {
        let mut item = activity("物理", 1, 3, 4, serde_json::json!([2]), "A", "王老师");
        item.as_object_mut()
            .unwrap()
            .insert("credits".to_string(), serde_json::json!(credit));
        let source = serde_json::json!({"studentTableVm": {"activities": [item]}}).to_string();
        let expected = vec![{
            let mut c = jc("物理", "A", "王老师", 1, 3, 4, 2, 2);
            c.note = "CODE备注".to_string();
            c
        }];
        assert_eq!(
            expected,
            sleepy_jw::parsers::eams5::generate(&source),
            "{credit}"
        );
    }
}

// ─── JwWakeUpCompatParserTest shuwei 1 ───────────────────

#[test]
fn shuwei_activities_preserve_odd_even_week_ranges() {
    let source = r#"{"activities":[{"courseName":"编译原理","weekday":5,"startSection":7,"endSection":8,"weeksStr":"1-15单,2-16双","room":"C-201","teacher":"王老师"}]}"#;
    let courses = generate(source);
    assert_eq!(2, courses.len());
    assert_eq!(1, courses[0].course_type);
    assert_eq!(15, courses[0].end_week);
    assert_eq!(2, courses[1].course_type);
    assert_eq!(16, courses[1].end_week);
}

// ─── JwProtocolOccurrenceParityTest shuwei 2 ─────────────

#[test]
fn shuwei_table0_array_positions_determine_day_and_period_and_bitmap_preserves_holes() {
    let slots: Vec<serde_json::Value> = (0..21).map(|_| serde_json::json!([])).collect();
    let course_at = |room: &str| {
        serde_json::json!({
            "courseName": "线性代数(课程编码)", "teacherName": "教师甲", "roomName": room, "vaildWeeks": "0100010001"
        })
    };
    let mut slots = slots;
    slots[0].as_array_mut().unwrap().push(course_at("A101"));
    slots[12].as_array_mut().unwrap().push(course_at("A202"));
    slots[12].as_array_mut().unwrap().push(course_at("A203"));
    let source = serde_json::json!({"unitCount": 10, "activities": slots}).to_string();
    let actual = generate(&source);
    let weeks: Vec<i32> = actual.iter().map(|c| c.start_week).collect();
    assert_eq!(vec![1, 5, 9, 1, 5, 9, 1, 5, 9], weeks);
    let mut positions: Vec<(i32, i32, &str)> = actual
        .iter()
        .map(|c| (c.day, c.start_node, c.room.as_str()))
        .collect();
    positions.sort_unstable();
    positions.dedup();
    assert_eq!(
        vec![(1, 1, "A101"), (2, 3, "A202"), (2, 3, "A203")],
        positions
    );
    assert!(actual.iter().all(|c| c.name == "线性代数(课程编码)"));
}

#[test]
fn same_schedule_with_different_teacher_or_room_stays_distinct() {
    let source = r#"{"activities":[
        {"courseName":"实验","weekday":2,"startSection":3,"endSection":4,"weeksStr":"1-8","teacherName":"甲","room":"A"},
        {"courseName":"实验","weekday":2,"startSection":3,"endSection":6,"weeksStr":"1-8","teacherName":"乙","room":"B"}
    ]}"#;
    assert_eq!(2, generate(source).len());
}

// ─── JwClassicEamsParserTest nbcc-shuwei-mixed 裁决 ──────

#[test]
fn nbcc_shuwei_mixed_json_classic_zero_anchor_shuwei_hits_and_adjudicates_cleanly() {
    let json = {
        let full = format!(
            "{}/../../tests/fixtures/android/jw/fixtures/classic_eams/nbcc-shuwei-mixed.json",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(&full).unwrap()
    };
    let classic = sleepy_jw::parsers::classic_eams::confidence(&json);
    assert_eq!(0, classic, "树维 JSON 不得给 classic 任何置信度");
    assert!(sleepy_jw::parsers::classic_eams::generate(&json).is_empty());
    assert_eq!(90, confidence(&json), "activities marker 必须命中 90");
    assert!(matched_features(&json).contains(&"marker=activities".to_string()));
    assert_eq!(2, generate(&json).len());
    let (best, attempts) = select_best(&json, None);
    let classic_row = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("classic_eams"))
        .unwrap();
    assert_eq!(0, classic_row.course_count);
    assert_eq!(0, classic_row.confidence);
    assert_eq!(2, best.len(), "裁决赢家必须是树维 2 课, 不许串型");
    assert!(best.iter().any(|c| c.name.starts_with("毛泽东思想")
        && c.course_type == 0
        && c.start_week == 1
        && c.end_week == 8));
    assert!(best.iter().any(|c| c.name == "体育健康-1"
        && c.course_type == 2
        && c.start_week == 2
        && c.end_week == 8));
}

// ─── confidence/features 静态锚 ──────────────────────────

#[test]
fn shuwei_confidence_and_features_follow_marker_semantics() {
    assert_eq!(0, confidence("<html>plain</html>"));
    assert_eq!(70, confidence("{}"));
    assert_eq!(70, confidence("[]"));
    assert_eq!(90, confidence("{\"courseUnits\":[]}"));
    assert_eq!(90, confidence("WUT_TABLE"));
    assert!(matched_features("{}").is_empty());
    assert_eq!(
        vec![
            "marker=courseUnits".to_string(),
            "marker=unitCount".to_string()
        ],
        matched_features("{\"unitCount\":12,\"courseUnits\":[]}")
    );
}
