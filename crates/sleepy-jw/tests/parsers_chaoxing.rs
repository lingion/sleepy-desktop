//! JwChaoxingParserTest(12) + FzmjtcParserTest(7) + OccurrenceTest(4) +
//! LegacySourceTest(6) 直译(b356e2349)。主 JSON 188 行语义: rows 单节粒度,
//! nodesByWeek 键控防笛卡尔积, weekRuns 专属合段(非共享 splitWeekRuns)。
//! parseHtmlStatic 宿主层不在本批接缝; registry parser_for/select_best 双锁。

use std::collections::BTreeSet;

use serde_json::Value;
use sleepy_jw::course::Course;
use sleepy_jw::parsers::chaoxing;
use sleepy_jw::registry::{parser_for, select_best};

fn fixture(school: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/jw/fixtures/chaoxing/{school}-grdb.json",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn gen(source: &str) -> Vec<Course> {
    chaoxing::generate(source)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Slot {
    name: String,
    teacher: String,
    room: String,
    day: i32,
    week: i32,
    node: i32,
}

fn expand(courses: &[Course]) -> Vec<Slot> {
    let mut out = Vec::new();
    for c in courses {
        for week in c.start_week..=c.end_week {
            if c.course_type != 0 && week % 2 != c.course_type % 2 {
                continue;
            }
            for node in c.start_node..=c.end_node {
                out.push(Slot {
                    name: c.name.clone(),
                    teacher: c.teacher.clone(),
                    room: c.room.clone(),
                    day: c.day,
                    week,
                    node,
                });
            }
        }
    }
    out
}

fn assert_routes(source: &str, expected: &BTreeSet<Slot>) {
    for courses in [
        gen(source),
        parser_for("chaoxing", source).expect("parserFor").courses,
        select_best(source, Some("chaoxing")).0,
        select_best(source, None).0,
    ] {
        let actual = expand(&courses);
        let set: BTreeSet<Slot> = actual.iter().cloned().collect();
        assert_eq!(expected, &set, "missing or invented lesson");
        assert_eq!(set.len(), actual.len(), "duplicate lesson");
    }
}

/// 独立 oracle: 测试侧标签剥离(正则去标签 + 实体一次解码)。
fn oracle_text(v: &Value) -> String {
    let raw = match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let mut out = String::new();
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .trim()
        .to_string()
}

// ══ JwChaoxingParserTest ══

#[test]
fn parses_22_single_period_rows_into_11_merged_continuous_block_courses() {
    assert_eq!(11, gen(&fixture("jlbtc")).len());
}

#[test]
fn monday_algorithm_course_merges_periods_1_2_with_weeks_1_12() {
    let courses = gen(&fixture("jlbtc"));
    let c = courses
        .iter()
        .find(|c| c.name == "算法设计与分析" && c.day == 1 && c.start_node == 1)
        .expect("算法");
    assert_eq!(
        (2, 1, 12, 0),
        (c.end_node, c.start_week, c.end_week, c.course_type)
    );
    assert_eq!(("王锐", "三教337"), (c.teacher.as_str(), c.room.as_str()));
}

#[test]
fn strips_anchor_tags_from_course_teacher_and_room() {
    for school in ["jlbtc", "fzmjtc"] {
        for c in gen(&fixture(school)) {
            assert!(
                !c.name.contains('<') && !c.name.contains("javascript:"),
                "{} 含HTML",
                c.name
            );
            assert!(!c.teacher.contains('<'), "{} 含HTML", c.teacher);
            assert!(!c.room.contains('<'), "{} 含HTML", c.room);
        }
    }
}

#[test]
fn pe_course_with_empty_room_keeps_blank_room() {
    let courses = gen(&fixture("jlbtc"));
    let pe = courses.iter().find(|c| c.name == "体育3").expect("体育3");
    assert_eq!(
        ("", "徐义山", 2, 16),
        (pe.room.as_str(), pe.teacher.as_str(), pe.day, pe.end_week)
    );
}

#[test]
fn thursday_linux_course_spans_periods_9_10() {
    let courses = gen(&fixture("jlbtc"));
    let c = courses
        .iter()
        .find(|c| c.name == "Linux操作系统" && c.day == 4)
        .expect("Linux");
    assert_eq!((9, 10, 14), (c.start_node, c.end_node, c.end_week));
}

#[test]
fn odd_week_only_course_yields_type_1_single_week() {
    let src = r#"{"xnxq":"2026-2027-1","rows":[
        {"kcmc":"测试单周课","xjc":"3","xingqi":3,"zcstr":"1,3,5,7,9","tmc":"师","croommc":"室"}
    ]}"#;
    let cs = gen(src);
    assert_eq!(1, cs.len());
    assert_eq!(
        (1, 1, 9),
        (cs[0].course_type, cs[0].start_week, cs[0].end_week)
    );
}

#[test]
fn even_week_only_course_yields_type_2_double_week() {
    let src = r#"{"xnxq":"2026-2027-1","rows":[
        {"kcmc":"测试双周课","xjc":"5","xingqi":5,"zcstr":"2,4,6,8,10,12","tmc":"","croommc":""}
    ]}"#;
    let cs = gen(src);
    assert_eq!(1, cs.len());
    assert_eq!(
        (2, 2, 12),
        (cs[0].course_type, cs[0].start_week, cs[0].end_week)
    );
}

#[test]
fn gapped_week_list_splits_into_segments_with_same_type() {
    let src = r#"{"xnxq":"2026-2027-1","rows":[
        {"kcmc":"分段课","xjc":"1","xingqi":1,"zcstr":"1,2,3,8,9","tmc":"","croommc":""}
    ]}"#;
    let cs = gen(src);
    assert_eq!(2, cs.len());
    assert_eq!((1, 3), (cs[0].start_week, cs[0].end_week));
    assert_eq!((8, 9), (cs[1].start_week, cs[1].end_week));
}

#[test]
fn missing_xjc_falls_back_to_rqxl_remainder() {
    let src = r#"{"xnxq":"2026-2027-1","rows":[
        {"kcmc":"节次回退课","rqxl":"403","zcstr":"1-16","tmc":"","croommc":""}
    ]}"#;
    let cs = gen(src);
    assert_eq!(1, cs.len());
    assert_eq!((4, 3, 3), (cs[0].day, cs[0].start_node, cs[0].end_node));
}

#[test]
fn zcstr_dash_range_form_expands_like_comma_form() {
    let src = r#"{"xnxq":"2026-2027-1","rows":[
        {"kcmc":"区间周次课","xjc":"2","xingqi":2,"zcstr":"1-16","tmc":"","croommc":""}
    ]}"#;
    let cs = gen(src);
    assert_eq!(1, cs.len());
    assert_eq!((1, 16), (cs[0].start_week, cs[0].end_week));
}

#[test]
fn rows_without_weekday_are_skipped_without_crashing() {
    let src = r#"{"xnxq":"2026-2027-1","rows":[
        {"kcmc":"无星期课","zcstr":"1,2"},
        {"kcmc":"正常课","xjc":"1","xingqi":1,"zcstr":"1,2","tmc":"","croommc":""}
    ]}"#;
    let cs = gen(src);
    assert_eq!(1, cs.len());
    assert_eq!("正常课", cs[0].name);
}

#[test]
fn non_json_garbage_yields_empty_list_not_crash() {
    assert!(gen("<html>404</html>").is_empty());
    assert!(gen("").is_empty());
}

// ══ JwChaoxingFzmjtcParserTest ══

#[test]
fn parses_rows_without_duplicate_overlapping_cards() {
    let courses = gen(&fixture("fzmjtc"));
    assert_eq!(41, courses.len());
    let keys: Vec<_> = courses
        .iter()
        .map(|c| {
            (
                c.name.clone(),
                c.day,
                c.start_node,
                c.end_node,
                c.start_week,
                c.end_week,
            )
        })
        .collect();
    let distinct: BTreeSet<_> = keys.iter().collect();
    assert_eq!(keys.len(), distinct.len(), "存在重叠课程卡");
}

#[test]
fn english_course_merges_periods_1_2_and_splits_week_gap_on_wednesday() {
    let courses = gen(&fixture("fzmjtc"));
    let cs: Vec<_> = courses
        .iter()
        .filter(|c| c.name == "大学英语(一)" && c.day == 3)
        .collect();
    assert_eq!(2, cs.len());
    for c in &cs {
        assert_eq!((1, 2), (c.start_node, c.end_node));
        assert_eq!(
            ("叶月英", "仓-3-501"),
            (c.teacher.as_str(), c.room.as_str())
        );
    }
    assert!(cs.iter().any(|c| c.start_week == 3 && c.end_week == 5));
    assert!(cs.iter().any(|c| c.start_week == 7 && c.end_week == 19));
}

#[test]
fn room_swap_keeps_the_classroom_attached_to_its_original_weeks() {
    let courses = gen(&fixture("fzmjtc"));
    let cs: Vec<_> = courses
        .iter()
        .filter(|c| c.name == "安全与急救处理" && c.day == 1 && c.start_node == 3)
        .collect();
    assert_eq!(2, cs.len());
    let early = cs.iter().find(|c| c.room == "仓-3-703").expect("early");
    let late = cs
        .iter()
        .find(|c| c.room == "仓-1-703-急危重症实训室")
        .expect("late");
    assert_eq!((5, 15), (early.start_week, early.end_week));
    assert_eq!((17, 19), (late.start_week, late.end_week));
    for c in &cs {
        assert_eq!((4, 1), (c.end_node, c.course_type));
        assert_eq!("叶珊", c.teacher);
    }
}

#[test]
fn three_period_course_spans_periods_5_7_on_day_4() {
    let courses = gen(&fixture("fzmjtc"));
    let cs: Vec<_> = courses
        .iter()
        .filter(|c| c.name == "思想道德与法治" && c.day == 4)
        .collect();
    assert_eq!(2, cs.len());
    for c in &cs {
        assert_eq!((5, 7), (c.start_node, c.end_node));
        assert_eq!("刘姝辰", c.teacher);
    }
}

#[test]
fn fzmjtc_odd_week_only_course_yields_type_1() {
    let courses = gen(&fixture("fzmjtc"));
    let c = courses
        .iter()
        .find(|c| c.name == "书写训练与工程素养" && c.day == 2)
        .expect("书写训练");
    assert_eq!((1, 3, 17), (c.course_type, c.start_week, c.end_week));
}

#[test]
fn fzmjtc_even_week_only_course_yields_type_2() {
    let courses = gen(&fixture("fzmjtc"));
    let c = courses
        .iter()
        .find(|c| c.name.starts_with("大学生心理健康") && c.day == 5)
        .expect("心理健康");
    assert_eq!((2, 10, 14), (c.course_type, c.start_week, c.end_week));
}

// ══ JwChaoxingOccurrenceTest ══

#[test]
fn both_captured_row_fixtures_preserve_every_field_for_every_week_and_period() {
    for school in ["fzmjtc", "jlbtc"] {
        let source = fixture(school);
        let root: Value = serde_json::from_str(&source).expect("json");
        let mut expected = BTreeSet::new();
        for row in root["rows"].as_array().expect("rows") {
            let weeks = row["zcstr"].as_str().expect("zcstr");
            for week in weeks.split(',') {
                expected.insert(Slot {
                    name: oracle_text(&row["kcmc"]),
                    teacher: oracle_text(&row["tmc"]),
                    room: oracle_text(&row["croommc"]),
                    day: row["xingqi"].as_i64().expect("xingqi") as i32,
                    week: week.parse().expect("week"),
                    node: match &row["xjc"] {
                        Value::String(s) => s.parse().expect("xjc"),
                        Value::Number(n) => n.as_i64().expect("xjc") as i32,
                        other => panic!("xjc {other}"),
                    },
                });
            }
        }
        assert_routes(&source, &expected);
    }
}

#[test]
fn different_weeks_periods_rooms_and_teachers_never_form_a_cross_product() {
    let source = r#"{"rows":[
        {"kcmc":"实验","xingqi":2,"xjc":1,"zcstr":"1,3","tmc":"张","croommc":"A"},
        {"kcmc":"实验","xingqi":2,"xjc":2,"zcstr":"3,5","tmc":"张","croommc":"A"},
        {"kcmc":"实验","xingqi":2,"xjc":4,"zcstr":"2","tmc":"张","croommc":"B"},
        {"kcmc":"实验","xingqi":2,"xjc":4,"zcstr":"2","tmc":"李","croommc":"C"},
        {"kcmc":"实验","xingqi":2,"xjc":1,"zcstr":"1,3","tmc":"张","croommc":"A"}
    ]}"#;
    let expected: BTreeSet<Slot> = [
        ("张", "A", 1, 1),
        ("张", "A", 3, 1),
        ("张", "A", 3, 2),
        ("张", "A", 5, 2),
        ("张", "B", 2, 4),
        ("李", "C", 2, 4),
    ]
    .into_iter()
    .map(|(teacher, room, week, node)| Slot {
        name: "实验".into(),
        teacher: teacher.into(),
        room: room.into(),
        day: 2,
        week,
        node,
    })
    .collect();
    assert_routes(source, &expected);
}

#[test]
fn nonpositive_periods_and_invalid_week_strings_never_become_courses() {
    for (node, weeks) in [
        (0, "1"),
        (-1, "1"),
        (1, "0"),
        (1, "-2"),
        (1, "0-3"),
        (1, "3-1"),
        (1, "1,garbage"),
    ] {
        let source = format!(
            r#"{{"rows":[{{"kcmc":"错误课","xingqi":1,"xjc":{node},"zcstr":"{weeks}"}}]}}"#
        );
        assert!(gen(&source).is_empty(), "node={node} weeks={weeks}");
    }
}

#[test]
fn html_entities_are_decoded_once_for_all_display_fields() {
    let source = r#"{"rows":[{"kcmc":"<a>A &amp; B</a>","xingqi":7,"xjc":3,"zcstr":"1","tmc":"张&nbsp;李","croommc":"A &lt; B"}]}"#;
    let expected: BTreeSet<Slot> = [Slot {
        name: "A & B".into(),
        teacher: "张 李".into(),
        room: "A < B".into(),
        day: 7,
        week: 1,
        node: 3,
    }]
    .into_iter()
    .collect();
    assert_routes(source, &expected);
}

// ══ JwChaoxingLegacySourceTest ══

fn assert_slots(source: &str, expected: &BTreeSet<Slot>) {
    let actual = expand(&gen(source));
    let set: BTreeSet<Slot> = actual.iter().cloned().collect();
    assert_eq!(expected, &set);
    assert_eq!(set.len(), actual.len(), "duplicate lesson");
}

#[test]
fn top_level_legacy_array_preserves_separate_week_period_teacher_and_campus_arrangements() {
    let source = r#"[
        {"kcmc":"<a>实验</a>","djc":"3","zc":"1-1,3-3周","xingqi":"2","tmc":"<a>张</a>","croommc":"<a>A101</a>","xqmc":"东校区"},
        {"kcmc":"实验","djc":5,"zc":[2,4],"xingqi":2,"tmc":"李","croommc":"A101","xqmc":"西校区"},
        {"kcmc":"实验","djc":6,"zc":"4周","xingqi":2,"tmc":"李","croommc":"A101","xqmc":"西校区"}
    ]"#;
    let expected: BTreeSet<Slot> = [
        ("张", "A101（东校区）", 1, 3),
        ("张", "A101（东校区）", 3, 3),
        ("李", "A101（西校区）", 2, 5),
        ("李", "A101（西校区）", 4, 5),
        ("李", "A101（西校区）", 4, 6),
    ]
    .into_iter()
    .map(|(teacher, room, week, node)| Slot {
        name: "实验".into(),
        teacher: teacher.into(),
        room: room.into(),
        day: 2,
        week,
        node,
    })
    .collect();
    assert_slots(source, &expected);
}

#[test]
fn wrapped_legacy_rows_retain_range_parity_separately_for_each_segment() {
    let source = r#"{"rows":[{"kcmc":"讨论","djc":7,"zc":"1-6(单),8-12(双)周","xingqi":7,"tmc":"师","croommc":"室"}]}"#;
    let expected: BTreeSet<Slot> = [1, 3, 5, 8, 10, 12]
        .into_iter()
        .map(|week| Slot {
            name: "讨论".into(),
            teacher: "师".into(),
            room: "室".into(),
            day: 7,
            week,
            node: 7,
        })
        .collect();
    assert_slots(source, &expected);
}

#[test]
fn djc_remains_one_period_and_never_becomes_a_count_or_end_node() {
    let source = r#"[{"kcmc":"单节","djc":13,"zc":"2","xingqi":1,"tmc":"师","croommc":"室","continuingSession":2}]"#;
    assert_eq!(
        vec![Course::new("单节", "室", "师", 1, 13, 13, 2, 2)],
        gen(source)
    );
}

#[test]
fn modern_fields_win_when_both_documented_row_shapes_are_present() {
    let source = r#"{"rows":[{"kcmc":"优先级","xjc":"4","djc":9,"rqxl":609,"zcstr":"2,4","zc":"1-16周","xingqi":3,"tmc":"师","croommc":"室"}]}"#;
    let mut expected = Course::new("优先级", "室", "师", 3, 4, 4, 2, 4);
    expected.course_type = 2;
    assert_eq!(vec![expected], gen(source));
}

#[test]
fn invalid_explicit_legacy_arrangements_do_not_invent_coordinates_or_partial_weeks() {
    for (node, weeks, day) in [
        ("0", "\"1周\"", "1"),
        ("-1", "\"1周\"", "1"),
        ("367", "\"1周\"", "1"),
        ("\"3-4\"", "\"1周\"", "1"),
        ("3", "\"1周\"", "0"),
        ("3", "\"1周\"", "8"),
        ("3", "\"1,garbage\"", "1"),
        ("3", "\"3-1周\"", "1"),
        ("3", "\"0-3周\"", "1"),
        ("3", "\"1-367周\"", "1"),
        ("3", "[1,0]", "1"),
        ("3", "[1,\"bad\"]", "1"),
        ("3", "[]", "1"),
        ("3", "null", "1"),
    ] {
        let source = format!(r#"[{{"kcmc":"坏安排","djc":{node},"zc":{weeks},"xingqi":{day}}}]"#);
        assert!(gen(&source).is_empty(), "{source}");
    }
}

#[test]
fn malformed_explicit_primary_coordinates_cannot_be_rescued_by_fallback_fields() {
    for fields in [
        "\"xingqi\":\"bad\",\"rqxl\":103,\"xjc\":3,\"zcstr\":\"1\"",
        "\"xingqi\":1,\"xjc\":\"bad\",\"djc\":3,\"rqxl\":103,\"zcstr\":\"1\"",
        "\"xingqi\":1,\"djc\":\"bad\",\"rqxl\":103,\"zc\":\"1\"",
        "\"xingqi\":1,\"xjc\":3,\"zcstr\":\"bad\",\"zc\":\"1\"",
    ] {
        let source = format!(r#"{{"rows":[{{"kcmc":"坏安排",{fields}}}]}}"#);
        assert!(gen(&source).is_empty(), "{fields}");
    }
}

// ══ JwChaoxingLegacyParser(CompatParsers L1387)core 接缝 ══

#[test]
fn legacy_kckb_data_rows_parse_via_core_then_marker_fallback() {
    let source = r#"{"data":{"kckbData":[{"kcmc":"编译原理","xq":"3","djc":"5","zc":"1-8周,10周","tmc":"刘","croommc":"B201","zctype":"0"}]}}"#;
    let direct = chaoxing::legacy_generate(source);
    assert!(!direct.is_empty());
    assert_eq!(
        direct,
        parser_for("login_chaoxing", source)
            .expect("parserFor")
            .courses
    );
    // markers 命中但无可解析结构 → 父类 markers 链也空(总化不 panic)。
    let fallback = chaoxing::legacy_generate("<html><body>kckbData LessonArray</body></html>");
    assert!(fallback.is_empty());
    assert!(chaoxing::legacy_confidence(source) > 0);
}
