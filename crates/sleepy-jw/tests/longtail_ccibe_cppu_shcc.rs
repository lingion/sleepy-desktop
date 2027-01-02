//! jw-5 长尾小校 CcibeCppuShcc 组: JwCcibeParser.kt(48 行)/JwCppuParser.kt(35 行)/
//! JwShccParser.kt(34 行)(b356e2349)直译回归。
//! 基线 JwCcibeCppuShccOccurrenceTest.kt 12 例中 11 例逐字搬入
//! (例 7 source calendar normalized 已由 tests/shared_calendar.rs 同名覆盖, 报告记档);
//! JwOld19ExplicitBoundsTest.kt 的 CPPU 块 16 一例 + SHCC 显式首节/时长两例随组落地。
//! parseHtmlStatic/scriptFor/assertDeclaredHtmlFrame 属宿主层不在本批接缝,
//! parser_for/select_best/draft codec 三锁替代, 报告归属表记档。
//! allCandidates 断言对位 candidate_types()(三键均不在 TYPE_PRIORITY)。

use serde_json::{json, Value};

use sleepy_jw::calendar::{date_of_week, resolve_start_date, resolve_week_count};
use sleepy_jw::catalog::{parse_schools_json, School};
use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::parsers::ccibe;
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for week in r.start_week..=r.end_week {
            if r.course_type != 0 && week % 2 != r.course_type % 2 {
                continue;
            }
            for node in r.start_node..=r.end_node {
                // Kotlin "${r.credit}" = Float.toString; Rust f32 Debug 同形(0.0/2.5/1.0)。
                out.push(format!(
                    "{}|{}|{}|{}|{node}|{week}|{:?}",
                    r.name, r.teacher, r.room, r.day, r.credit
                ));
            }
        }
    }
    out.sort();
    out
}

fn verify(ty: &str, source: &str, expected: &[String]) {
    let mut want = expected.to_vec();
    want.sort();
    assert_eq!(
        want,
        occurrences(&parser_for(ty, source).unwrap().courses),
        "parserFor {ty}"
    );
    assert_eq!(
        want,
        occurrences(&select_best(source, Some(ty)).0),
        "selectBest {ty}"
    );
    assert!(!candidate_types().contains(&ty), "allCandidates 不含 {ty}");
}

/// Old19 routes(): parserFor/selectBest/draft 三锁(parseHtmlStatic 与
/// assertDeclaredHtmlFrame 宿主层记档)。
fn routes(ty: &str, source: &str) -> Vec<Course> {
    let courses = parser_for(ty, source).unwrap().courses;
    assert_eq!(courses, select_best(source, Some(ty)).0, "selectBest {ty}");
    let snapshot = JwImportDraftSnapshot {
        school: School {
            sort_key: "T".into(),
            name: "显式课次回归".into(),
            ty: Some(ty.into()),
            ..Default::default()
        },
        courses: courses.clone(),
        ..Default::default()
    };
    assert_eq!(
        courses,
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot))
            .unwrap()
            .courses
    );
    courses
}

fn ccibe(rows: Vec<Value>) -> String {
    json!({"calendar": {"startTime": "2026-9-2", "allWeek": 20}, "wdkb": rows}).to_string()
}

fn ccibe_row(name: &str, day: &str, nodes: &str, from: Value, to: Value) -> Value {
    json!({"kcmc": name, "xqj": day, "jc": nodes, "qsz": from, "jsz": to,
           "jxdd": "A楼", "jsxm": "张老师"})
}

// 基线: CCIBE explicit week bounds and Chinese weekday survive the full parser route。
#[test]
fn ccibe_explicit_week_bounds_and_chinese_weekday_survive_the_full_parser_route() {
    let source = ccibe(vec![
        ccibe_row("课程甲", "一", "1-2", json!(1), json!(3)),
        ccibe_row("课程乙", "日", "11", json!(9), json!(9)),
    ]);
    let mut expected: Vec<String> = Vec::new();
    for w in 1..=3 {
        for n in [1, 2] {
            expected.push(format!("课程甲|张老师|A楼|1|{n}|{w}|0.0"));
        }
    }
    expected.push("课程乙|张老师|A楼|7|11|9|0.0".into());
    verify("ccibe", &source, &expected);
}

// 基线: CCIBE missing week bounds and invalid day never fall back to week one。
#[test]
fn ccibe_missing_week_bounds_and_invalid_day_never_fall_back_to_week_one() {
    let source = ccibe(vec![
        ccibe_row("缺周", "一", "1-2", Value::Null, Value::Null),
        ccibe_row("半周", "一", "1-2", json!(1), Value::Null),
        ccibe_row("坏日", "九", "1-2", json!(1), json!(2)),
        ccibe_row("小数周", "一", "1-2", json!(1.5), json!(2)),
    ]);
    verify("ccibe", &source, &[]);
}

fn cppu(start: Value, rows: Vec<Value>) -> String {
    json!({"startDate": start, "rows": rows}).to_string()
}

fn cppu_row(name: &str, date: Value, node: Value) -> Value {
    json!({"KCMC": name, "JS": "李老师", "DDMC": "实验楼", "XF": 2.5, "SKRQ": date, "JC": node})
}

// 基线: CPPU absolute dates round trip across Monday after a Wednesday term start。
#[test]
fn cppu_absolute_dates_round_trip_across_monday_after_a_wednesday_term_start() {
    let source = cppu(
        json!("2026-09-02"),
        vec![
            cppu_row("第一周", json!("2026-09-02"), json!("2@上午")),
            cppu_row("周日", json!("2026-09-06"), json!("3@下午")),
            cppu_row("第二周", json!("2026-09-07"), json!("4@晚上")),
        ],
    );
    let mut expected: Vec<String> = Vec::new();
    for n in [3, 4] {
        expected.push(format!("第一周|李老师|实验楼|3|{n}|1|2.5"));
    }
    for n in [5, 6] {
        expected.push(format!("周日|李老师|实验楼|7|{n}|1|2.5"));
    }
    for n in [7, 8] {
        expected.push(format!("第二周|李老师|实验楼|1|{n}|2|2.5"));
    }
    verify("cppu", &source, &expected);
    let courses = parser_for("cppu", &source).unwrap().courses;
    let date = resolve_start_date(&source, Some("cppu"), "");
    let dates: Vec<String> = courses
        .iter()
        .map(|c| {
            date_of_week(&date, c.start_week, c.day)
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(vec!["2026-09-02", "2026-09-06", "2026-09-07"], dates);
    let snapshot = JwImportDraftSnapshot {
        school: School {
            sort_key: "T".into(),
            name: "日期测试".into(),
            ..Default::default()
        },
        courses,
        term_start_date: date,
        ..Default::default()
    };
    assert_eq!(
        snapshot,
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap()
    );
}

// 基线: CPPU missing dates fail and unknown periods cannot default to the first pair。
#[test]
fn cppu_missing_dates_fail_and_unknown_periods_cannot_default_to_the_first_pair() {
    for source in [
        cppu(
            Value::Null,
            vec![cppu_row("课程", json!("2026-09-02"), json!("1"))],
        ),
        cppu(
            json!("2026-09-02"),
            vec![cppu_row("课程", Value::Null, json!("1"))],
        ),
    ] {
        assert!(select_best(&source, Some("cppu")).0.is_empty());
    }
    let source = cppu(
        json!("2026-09-02"),
        vec![
            cppu_row("缺节", json!("2026-09-02"), Value::Null),
            cppu_row("学期前", json!("2026-08-23"), json!("1")),
            cppu_row("坏节", json!("2026-09-02"), json!("-1@上午")),
        ],
    );
    verify("cppu", &source, &[]);
}

fn shcc_row(name: &str, teacher_weeks: Value, first: &str, length: &str) -> Value {
    json!({"kcS": name, "js": teacher_weeks, "jsmc": "A101", "xqj": "3", "djj": first, "skcd": length})
}

// 基线: SHCC reads JSON array without cutting semicolons inside course names。
#[test]
fn shcc_reads_json_array_without_cutting_semicolons_inside_course_names() {
    let rows = Value::Array(vec![
        shcc_row("课程;甲", json!("张老师(1-5(单),8-10(双))"), "3", "2"),
        shcc_row("课程乙", json!("李老师(12)"), "9", "1"),
    ]);
    let html = format!("<script>var ypData = {rows}; $(document).ready(function() {{}});</script>");
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3, 5, 8, 10] {
        for n in [3, 4] {
            expected.push(format!("课程;甲|张老师|A101|3|{n}|{w}|0.0"));
        }
    }
    expected.push("课程乙|李老师|A101|3|9|12|0.0".into());
    verify("shcc", &html, &expected);
}

// 基线: SHCC no teacher week suffix or invalid length cannot manufacture weeks。
#[test]
fn shcc_no_teacher_week_suffix_or_invalid_length_cannot_manufacture_weeks() {
    let rows = Value::Array(vec![
        shcc_row("缺周", json!("张老师"), "1", "2"),
        shcc_row("坏周", json!("张老师(-1-4)"), "1", "2"),
        shcc_row("坏长度", json!("张老师(1-4)"), "1", "2.5"),
    ]);
    let html = format!("<script>var ypData={rows};</script>");
    verify("shcc", &html, &[]);
}

fn weekly_ccibe() -> Value {
    let calendar = json!({"id": "term-a", "allWeek": 3, "startTime": "2026-09-02"});
    let weeks: Vec<Value> = (1..=3)
        .map(|week| {
            json!({"week": week, "data": {"calendar": calendar, "wdkb":
            if week == 2 { json!([]) } else {
                json!([ccibe_row("逐周课程", "三", "1,3", json!(1), json!(20))])
            }}})
        })
        .collect();
    json!({"calendar": calendar, "weeks": weeks})
}

// 基线: CCIBE request week owns occurrence even when row bounds span semester。
#[test]
fn ccibe_request_week_owns_occurrence_even_when_row_bounds_span_semester() {
    let source = weekly_ccibe().to_string();
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3] {
        for n in [1, 3] {
            expected.push(format!("逐周课程|张老师|A楼|3|{n}|{w}|0.0"));
        }
    }
    verify("ccibe", &source, &expected);
}

// 基线: CCIBE incomplete repeated and mixed term weekly envelopes fail as a whole。
#[test]
fn ccibe_incomplete_repeated_and_mixed_term_weekly_envelopes_fail_as_a_whole() {
    let mut incomplete = weekly_ccibe();
    incomplete["weeks"].as_array_mut().unwrap().remove(1);
    let mut repeated = weekly_ccibe();
    repeated["weeks"][2]["week"] = json!(1);
    let mut missing_rows = weekly_ccibe();
    missing_rows["weeks"][2]["data"]
        .as_object_mut()
        .unwrap()
        .remove("wdkb");
    let mut mixed_term = weekly_ccibe();
    mixed_term["weeks"][2]["data"]["calendar"] = json!({"id": "term-b"});
    for bad in [incomplete, repeated, missing_rows, mixed_term] {
        let source = bad.to_string();
        assert!(ccibe::generate_result(&source).is_err(), "{source}");
        assert!(select_best(&source, Some("ccibe")).0.is_empty());
    }
}

// 基线: three declared schools use their protocol and stay unverified。
#[test]
fn three_declared_schools_use_their_protocol_and_stay_unverified() {
    let schools = parse_schools_json(include_str!("../assets/schools.json")).unwrap();
    for (name, ty) in [
        ("重庆对外经贸学院", "ccibe"),
        ("中国人民警察大学", "cppu"),
        ("上海海关学院", "shcc"),
    ] {
        let matches: Vec<&School> = schools.iter().filter(|s| s.name == name).collect();
        assert_eq!(1, matches.len(), "{name}");
        assert_eq!(Some(ty), matches[0].ty.as_deref(), "{name}");
        assert!(matches[0].is_unverified(), "{name}");
    }
}

// 基线: production collector envelopes preserve occurrences through Kotlin and draft persistence。
// scriptFor(JwSchoolApiCapture) 属宿主层采集脚本接缝, 报告归属表记档。
#[test]
fn production_collector_envelopes_preserve_occurrences_and_draft_persistence() {
    let cases: [(&str, Vec<String>); 2] = [
        (
            "ccibe",
            [1, 3]
                .iter()
                .flat_map(|w| {
                    [1, 3]
                        .iter()
                        .map(move |n| format!("逐周课程|张老师|A楼|3|{n}|{w}|0.0"))
                })
                .collect(),
        ),
        (
            "cppu",
            vec![
                "课程甲|李老师|实验楼|3|3|1|2.5".into(),
                "课程甲|李老师|实验楼|3|4|1|2.5".into(),
                "课程乙|王老师|主楼|1|7|2|1.0".into(),
                "课程乙|王老师|主楼|1|8|2|1.0".into(),
            ],
        ),
    ];
    for (ty, expected) in cases {
        let path = format!(
            "{}/../../tests/fixtures/android/jw/fixtures/school-api/{ty}-offline-envelope.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let source = std::fs::read_to_string(&path).unwrap();
        verify(ty, &source, &expected);
        let courses = parser_for(ty, &source).unwrap().courses;
        let snapshot = JwImportDraftSnapshot {
            school: School {
                sort_key: "T".into(),
                name: "离线采集测试".into(),
                ..Default::default()
            },
            courses,
            term_start_date: resolve_start_date(&source, Some(ty), ""),
            ..Default::default()
        };
        let restored =
            JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
        assert_eq!(snapshot, restored);
        assert_eq!("2026-08-31", restored.term_start_date);
    }
}

// 基线: explicit semester length survives draft even when its last weeks are empty。
// resolveWeekCount 断言与 shared_calendar.rs 同源单点消费; draft 腿在此锁。
#[test]
fn explicit_semester_length_survives_draft_even_when_its_last_weeks_are_empty() {
    assert_eq!(20, resolve_week_count(&ccibe(vec![]), Some("ccibe"), ""));
    for invalid in ["0", "-1", "2.5", "999999999999", "null"] {
        let source = format!(r#"{{"calendar":{{"allWeek":{invalid}}}}}"#);
        assert_eq!(
            0,
            resolve_week_count(&source, Some("ccibe"), ""),
            "{invalid}"
        );
    }
    assert_eq!(0, resolve_week_count(&ccibe(vec![]), Some("unknown"), ""));
    let snapshot = JwImportDraftSnapshot {
        school: School {
            sort_key: "T".into(),
            name: "日历测试".into(),
            ..Default::default()
        },
        term_week_count: 20,
        ..Default::default()
    };
    assert_eq!(
        snapshot,
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap()
    );
    let mut old: Value = serde_json::from_str(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
    old.as_object_mut().unwrap().remove("termWeekCount");
    assert_eq!(
        0,
        JwImportDraftCodec::from_json(&old.to_string())
            .unwrap()
            .term_week_count
    );
    let mut invalid: Value = serde_json::from_str(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
    invalid["termWeekCount"] = json!(1.5);
    assert!(JwImportDraftCodec::from_json(&invalid.to_string()).is_none());
}

// 基线 Old19: CPPU explicit block sixteen preserves date fields credit and two periods。
#[test]
fn cppu_explicit_block_sixteen_preserves_date_fields_credit_and_two_periods() {
    let source = r#"{"startDate":"2026-08-31","rows":[{"KCMC":"课程甲","JS":"甲老师","DDMC":"A101","XF":2.5,"SKRQ":"2026-08-31","JC":"16@上午"}]}"#;
    let expected = vec![Course {
        credit: 2.5,
        ..Course::new("课程甲", "A101", "甲老师", 1, 31, 32, 1, 1)
    }];
    assert_eq!(expected, routes("cppu", source));
}

fn old19_shcc(first: i32, length: i32) -> String {
    let rows = Value::Array(vec![
        json!({"kcS": "课程甲", "js": "甲老师(1-2)", "jsmc": "A101",
        "xqj": 1, "djj": first, "skcd": length}),
    ]);
    format!("<script>var ypData={rows};</script>")
}

// 基线 Old19: SHCC explicit start above thirty is retained。
#[test]
fn shcc_explicit_start_above_thirty_is_retained() {
    assert_eq!(
        vec![Course::new("课程甲", "A101", "甲老师", 1, 31, 32, 1, 2)],
        routes("shcc", &old19_shcc(31, 2))
    );
}

// 基线 Old19: SHCC explicit duration above thirty is retained。
#[test]
fn shcc_explicit_duration_above_thirty_is_retained() {
    assert_eq!(
        vec![Course::new("课程甲", "A101", "甲老师", 1, 1, 31, 1, 2)],
        routes("shcc", &old19_shcc(1, 31))
    );
}
