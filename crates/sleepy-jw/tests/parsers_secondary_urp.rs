//! URP 族(U1): JwNewUrpSuperParserTest 16 / JwNewUrpOccurrenceTest 7 /
//! JwNewUrpSourceAliasTest 4 / JwLegacyUrpContinuationTest 5 /
//! JwLegacyUrpXjuOccurrenceTest urp 半 4 / JwJsonBindingResilienceTest URP 2 /
//! JwParserFixtureTest urp 5 oracle / 老 URP confidence-features 静态锚。
//! 基线 b356e2349; XJU 四例归 jw-2, host/URL 归他批, 报告记档。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::new_urp::{
    confidence_super, features_super, generate as new_urp_generate, super_generate,
};
use sleepy_jw::parsers::urp::{confidence, generate, matched_features};
use sleepy_jw::registry::select_best;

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

fn typed(mut course: Course, ty: i32, credit: f32) -> Course {
    course.course_type = ty;
    course.credit = credit;
    course
}

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn assert_expected(name: &str, actual: &[Course]) {
    let raw = fixture(name);
    let root: serde_json::Value = serde_json::from_str(&raw).expect("expected.json");
    let list = if let Some(c) = root.get("courses") {
        c
    } else {
        &root
    };
    let expected = list.as_array().expect("courses array");
    assert_eq!(expected.len(), actual.len(), "{name} 课程数");
    for (i, e) in expected.iter().enumerate() {
        let a = &actual[i];
        let s = |k: &str| e.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let n = |k: &str| e.get(k).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        assert_eq!(s("name"), a.name, "{name}[{i}].name");
        assert_eq!(n("day"), a.day, "{name}[{i}].day");
        assert_eq!(n("startNode"), a.start_node, "{name}[{i}].startNode");
        assert_eq!(n("endNode"), a.end_node, "{name}[{i}].endNode");
        assert_eq!(n("startWeek"), a.start_week, "{name}[{i}].startWeek");
        assert_eq!(n("endWeek"), a.end_week, "{name}[{i}].endWeek");
        assert_eq!(n("type"), a.course_type, "{name}[{i}].type");
        assert_eq!(s("teacher"), a.teacher, "{name}[{i}].teacher");
        assert_eq!(s("room"), a.room, "{name}[{i}].room");
    }
}

// ─── JwNewUrpSuperParserTest ─────────────────────────────

#[test]
fn super_flat_array_bitmap_variant_parses_five_courses() {
    let courses = super_generate(&fixture("jw/new-urp-super/sample-flat-array.json"));
    assert_eq!(5, courses.len());
    assert_eq!(
        jc("高等数学", "主教学楼A301", "张教授", 1, 1, 2, 1, 20),
        courses[0]
    );
    assert_eq!(
        typed(
            jc("线性代数", "主教学楼A302", "李老师", 2, 3, 4, 1, 19),
            1,
            0.0
        ),
        courses[1]
    );
    assert_eq!(
        jc("数据结构", "信息楼B205", "王教授", 3, 5, 7, 1, 15),
        courses[2]
    );
    assert_eq!(
        jc("英语", "文科楼C101", "外教", 4, 11, 11, 1, 14),
        courses[3]
    );
    assert_eq!(jc("体育", "体育馆操场", "教练", 5, 9, 9, 1, 10), courses[4]);
}

#[test]
fn super_confidence_and_features_anchor_set() {
    let src = fixture("jw/new-urp-super/sample-flat-array.json");
    assert!(confidence_super(&src) > 0);
    let f = features_super(&src);
    for k in ["skzc", "id", "kcm"] {
        assert!(f.contains(&k.to_string()), "{k}");
    }
}

#[test]
fn super_empty_and_garbage_inputs_return_empty() {
    assert!(super_generate("").is_empty());
    assert!(super_generate("<html><body>not json</body></html>").is_empty());
}

#[test]
fn super_embedded_array_with_bracket_name_and_nested_array() {
    let html = r#"<html><script>window.kb=[{"kcm":"数学[实验]","jsm":"老师","cxjc":2,"extra":[1,2],"id":{"skxq":1,"skjc":3,"skzc":"101"}}];</script></html>"#;
    let courses = super_generate(html);
    assert_eq!(1, courses.len());
    assert_eq!("数学[实验]", courses[0].name);
    assert_eq!(3, courses[0].end_week);
    assert_eq!(1, courses[0].course_type);
}

#[test]
fn super_many_unmatched_brackets_before_valid_array() {
    let payload = r#"[{"kcm":"Math [lab]","cxjc":1,"id":{"skxq":2,"skjc":2,"skzc":"101"}}]"#;
    let html = format!(
        "<div>{}</div><script>window.table={payload};</script>",
        "[".repeat(15000)
    );
    assert_eq!("Math [lab]", super_generate(&html)[0].name);
}

#[test]
fn super_html_attribute_quotes_and_irrelevant_arrays() {
    let html = r#"<div data-note="odd [ quote" data-other='x'>[1,2]</div><script>const unrelated=[{"x":1}];window.table=[{"kcm":"Math [lab]","cxjc":1,"id":{"skxq":2,"skjc":2,"skzc":"101"}}];</script>"#;
    assert_eq!("Math [lab]", super_generate(html)[0].name);
}

#[test]
fn super_deep_irrelevant_arrays_do_not_require_parsing() {
    let payload = r#"[{"kcm":"A","cxjc":1,"id":{"skxq":1,"skjc":1,"skzc":"1"}}]"#;
    let html = format!(
        "<script>const other={}0{};window.table={payload};</script>",
        "[".repeat(2000),
        "]".repeat(2000)
    );
    assert_eq!(1, super_generate(&html).len());
}

#[test]
fn super_deep_keyword_arrays_lacking_id_are_skipped() {
    let noise = format!(
        "{}{}{}",
        "[".repeat(10000),
        r#"{"kcm":"x","skzc":"1"}"#,
        "]".repeat(10000)
    );
    let valid = r#"[{"kcm":"Real","cxjc":1,"id":{"skxq":1,"skjc":1,"skzc":"1"}}]"#;
    assert_eq!("Real", super_generate(&format!("{noise}{valid}"))[0].name);
}

#[test]
fn super_deep_keyword_arrays_with_unrelated_id_leave_later_array_reachable() {
    let noise = format!(
        "{}{}{}",
        "[".repeat(4000),
        r#"{"kcm":"x","skzc":"1","id":0}"#,
        "]".repeat(4000)
    );
    let valid = r#"[{"kcm":"Real","cxjc":1,"id":{"skxq":1,"skjc":1,"skzc":"1"}}]"#;
    assert_eq!("Real", super_generate(&format!("{noise}{valid}"))[0].name);
}

#[test]
fn super_large_valid_array_remains_parseable() {
    let item = r#"{"kcm":"Big","cxjc":1,"id":{"skxq":1,"skjc":1,"skzc":"1"}}"#;
    let payload = format!(
        "[{}]",
        std::iter::repeat(item)
            .take(300)
            .collect::<Vec<_>>()
            .join(",")
    );
    assert_eq!(300, super_generate(&payload).len());
}

#[test]
fn super_two_adjacent_weeks_and_invalid_bitmaps() {
    let payload = |bits: &str| {
        format!(r#"[{{"kcm":"A","cxjc":1,"id":{{"skxq":1,"skjc":1,"skzc":"{bits}"}}}}]"#)
    };
    assert_eq!(2, super_generate(&payload("110"))[0].end_week);
    assert_eq!(3, super_generate(&payload("101"))[0].end_week);
    assert!(super_generate(&payload("10X")).is_empty());
    assert_eq!(61, super_generate(&payload(&"1".repeat(61)))[0].end_week);
    assert!(super_generate(&payload(&"1".repeat(367))).is_empty());
}

#[test]
fn super_registry_declared_urp_new_accepts_flat_array() {
    let src = fixture("jw/new-urp-super/sample-flat-array.json");
    assert_eq!(5, select_best(&src, Some("urp_new")).0.len());
}

#[test]
fn super_flat_array_reaches_generic_registry() {
    let src = fixture("jw/new-urp-super/sample-flat-array.json");
    assert_eq!(5, select_best(&src, None).0.len());
    assert_eq!(5, select_best(&src, Some("new_urp_super")).0.len());
}

#[test]
fn super_nested_urp_bitmap_second_week_and_invalid() {
    let payload = |bits: &str| {
        format!(
            r#"{{"dateList":[{{"selectCourseList":[{{"courseName":"A","timeAndPlaceList":[{{"classDay":1,"classSessions":1,"continuingSession":1,"classWeek":"{bits}"}}]}}]}}]}}"#
        )
    };
    assert_eq!(2, new_urp_generate(&payload("110"))[0].end_week);
    assert_eq!(3, new_urp_generate(&payload("101"))[0].end_week);
    assert!(new_urp_generate(&payload("10X")).is_empty());
}

#[test]
fn super_all_eight_week_bitmaps_lossless_in_both_variants() {
    for mask in 0..256u32 {
        let bits: String = (0..8)
            .map(|i| if mask & (1 << i) != 0 { '1' } else { '0' })
            .collect();
        let expected: Vec<i32> = (1..=8)
            .filter(|w| bits.as_bytes()[(w - 1) as usize] == b'1')
            .collect();
        let flat =
            format!(r#"[{{"kcm":"A","cxjc":1,"id":{{"skxq":1,"skjc":1,"skzc":"{bits}"}}}}]"#);
        let nested = format!(
            r#"{{"dateList":[{{"selectCourseList":[{{"courseName":"A","timeAndPlaceList":[{{"classDay":1,"classSessions":1,"continuingSession":1,"classWeek":"{bits}"}}]}}]}}]}}"#
        );
        for courses in [super_generate(&flat), new_urp_generate(&nested)] {
            let actual: Vec<i32> = courses
                .iter()
                .flat_map(|c| {
                    (c.start_week..=c.end_week).filter(move |w| {
                        c.course_type == 0
                            || (c.course_type == 1 && w % 2 == 1)
                            || (c.course_type == 2 && w % 2 == 0)
                    })
                })
                .collect();
            assert_eq!(expected, actual, "bitmap={bits}");
        }
    }
}

// ─── JwNewUrpOccurrenceTest ──────────────────────────────

fn nested(name: &str, day: i32, node: i32, length: i32, bits: &str) -> String {
    format!(
        r#"{{"courseName":"{name}","attendClassTeacher":"张/李","timeAndPlaceList":[{{"classDay":{day},"classSessions":{node},"continuingSession":{length},"classWeek":"{bits}","campusName":"东校区","teachingBuildingName":"A楼","classroomName":"301"}}]}}"#
    )
}
fn flat(name: &str, day: i32, node: i32, bits: &str) -> String {
    format!(
        r#"{{"kcm":"{name}","jsm":"张/李","jxlm":"A楼","jasm":"301","cxjc":2,"id":{{"skxq":{day},"skjc":{node},"skzc":"{bits}"}}}}"#
    )
}
fn root(groups: &[String]) -> String {
    format!(
        r#"{{"dateList":[{}]}}"#,
        groups
            .iter()
            .map(|g| format!(r#"{{"selectCourseList":[{g}]}}"#))
            .collect::<Vec<_>>()
            .join(",")
    )
}
fn assert_routes(source: &str, expected: &[Course]) {
    assert_eq!(expected, new_urp_generate(source).as_slice(), "direct");
    assert_eq!(
        expected,
        select_best(source, Some("urp_new")).0.as_slice(),
        "declared"
    );
    assert_eq!(
        expected,
        select_best(source, None).0.as_slice(),
        "automatic"
    );
}

#[test]
fn occurrence_all_datetime_groups_preserve_coordinates() {
    let source = root(&[
        nested("实验", 2, 3, 2, "10101"),
        nested("周日讨论", 7, 7, 3, "01010"),
    ]);
    assert_routes(
        &source,
        &[
            typed(jc("实验", "东校区A楼301", "张/李", 2, 3, 4, 1, 5), 1, 0.0),
            typed(
                jc("周日讨论", "东校区A楼301", "张/李", 7, 7, 9, 2, 4),
                2,
                0.0,
            ),
        ],
    );
}

#[test]
fn occurrence_empty_and_malformed_groups_cannot_hide_later_valid() {
    let valid = root(&[nested("实验", 2, 3, 2, "10101")]);
    let inner = valid.split_once("\"dateList\":[").unwrap().1;
    let inner = inner[..inner.len() - 2].to_string();
    let source = format!(r#"{{"dateList":[null,{{}},"",{{"selectCourseList":[null]}},{inner}]}}"#);
    assert_routes(
        &source,
        &[typed(
            jc("实验", "东校区A楼301", "张/李", 2, 3, 4, 1, 5),
            1,
            0.0,
        )],
    );
}

#[test]
fn occurrence_invalid_coordinates_never_default() {
    for field in ["classDay", "classSessions", "continuingSession"] {
        for value in [
            None,
            Some("bad"),
            Some("0"),
            Some("-1"),
            Some("2147483647"),
            Some("1.5"),
        ] {
            let base = format!(
                r#"{{"courseName":"实验","attendClassTeacher":"张/李","timeAndPlaceList":[{{"classDay":2,"classSessions":3,"continuingSession":2,"classWeek":"10101"}}]}}"#
            );
            let mut v: serde_json::Value = serde_json::from_str(&base).unwrap();
            let time = &mut v["timeAndPlaceList"][0];
            match value {
                None => {
                    time.as_object_mut().unwrap().remove(field);
                }
                Some(vv) => {
                    time[field] = serde_json::json!(vv);
                }
            }
            let source = root(&[v.to_string()]);
            assert!(new_urp_generate(&source).is_empty(), "{field}={value:?}");
        }
    }
    assert_routes(&root(&[nested("", 2, 3, 2, "10101")]), &[]);
}

#[test]
fn occurrence_two_dimensional_array_retains_inner_groups() {
    let source = format!(
        "[[],[{}],[],[{}]]",
        flat("实验", 2, 3, "10101"),
        flat("周日讨论", 7, 7, "01010")
    );
    let expected = vec![
        typed(jc("实验", "A楼301", "张/李", 2, 3, 4, 1, 5), 1, 0.0),
        typed(jc("周日讨论", "A楼301", "张/李", 7, 7, 8, 2, 4), 2, 0.0),
    ];
    assert_routes(&source, &expected);
    assert_eq!(expected, super_generate(&source));
    assert_eq!(
        expected,
        super_generate(&format!("<script>window.table={source};</script>"))
    );
}

#[test]
fn occurrence_json_marker_in_page_text_cannot_hide_script_data() {
    let source = format!(
        "<p>dateList 是课表字段</p><script>window.table={};</script>",
        root(&[nested("实验", 2, 3, 2, "10101")])
    );
    assert_routes(
        &source,
        &[typed(
            jc("实验", "东校区A楼301", "张/李", 2, 3, 4, 1, 5),
            1,
            0.0,
        )],
    );
}

#[test]
fn occurrence_array_variant_requires_integer_coordinates_and_length() {
    for field in ["skxq", "skjc", "cxjc"] {
        for value in [None, Some("bad"), Some("0"), Some("-1"), Some("1.5")] {
            let base = flat("实验", 2, 3, "10101");
            let mut v: serde_json::Value = serde_json::from_str(&base).unwrap();
            if field == "cxjc" {
                match value {
                    None => {
                        v.as_object_mut().unwrap().remove(field);
                    }
                    Some(vv) => v[field] = serde_json::json!(vv),
                }
            } else {
                match value {
                    None => {
                        v["id"].as_object_mut().unwrap().remove(field);
                    }
                    Some(vv) => v["id"][field] = serde_json::json!(vv),
                }
            }
            assert!(
                super_generate(&format!("[[{}]]", v)).is_empty(),
                "{field}={value:?}"
            );
        }
    }
}

#[test]
fn occurrence_urp_new_ajax_alias_reaches_both_variants() {
    for source in [
        root(&[nested("实验", 2, 3, 2, "10101")]),
        format!("[[{}]]", flat("实验", 2, 3, "10101")),
    ] {
        let expected = new_urp_generate(&source);
        assert_eq!(expected, select_best(&source, Some("urp_new_ajax")).0);
    }
}

// ─── JwNewUrpSourceAliasTest ─────────────────────────────

fn parse_alias(courses: &str) -> Vec<Course> {
    new_urp_generate(&format!(
        r#"{{"dateList":[{{"selectCourseList":[{courses}]}}]}}"#
    ))
}

#[test]
fn alias_nested_names_keep_each_arrangement_and_sparse_weeks() {
    let source = r#"{"attendClassTeacher":" 张／李 ","timeAndPlaceList":[
        {"coureName":" 海洋实验 ","classDay":"2","classSessions":"7","continuingSession":"2","classWeek":"10101","campusName":"临港","teachingBuildingName":"实验楼","classroomName":"301"},
        {"coureName":" 海洋讨论 ","classDay":7,"classSessions":3,"continuingSession":1,"classWeek":"0100101","campusName":"军工路","teachingBuildingName":"A楼","classroomName":"201"}]}"#;
    assert_eq!(
        vec![
            typed(
                jc("海洋实验", "临港实验楼301", "张／李", 2, 7, 8, 1, 5),
                1,
                0.0
            ),
            jc("海洋讨论", "军工路A楼201", "张／李", 7, 3, 3, 2, 2),
            typed(
                jc("海洋讨论", "军工路A楼201", "张／李", 7, 3, 3, 5, 7),
                1,
                0.0
            ),
        ],
        parse_alias(source)
    );
}

#[test]
fn alias_top_level_name_wins_over_nested() {
    let source = r#"{"courseName":" 顶层名称 ","attendClassTeacher":"教师甲","timeAndPlaceList":[
        {"coureName":"另一名称","classDay":3,"classSessions":11,"continuingSession":3,"classWeek":"010101","campusName":"东","teachingBuildingName":"B","classroomName":"502"}]}"#;
    assert_eq!(
        vec![typed(
            jc("顶层名称", "东B502", "教师甲", 3, 11, 13, 2, 6),
            2,
            0.0
        )],
        parse_alias(source)
    );
}

#[test]
fn alias_blank_top_level_name_falls_back_without_leaking() {
    let source = r#"{"courseName":" ","attendClassTeacher":"教师乙","timeAndPlaceList":[
        {"coureName":"实验","classDay":1,"classSessions":1,"continuingSession":1,"classWeek":"1","classroomName":"A"},
        {"classDay":2,"classSessions":3,"continuingSession":1,"classWeek":"1","classroomName":"B"},
        {"coureName":" ","classDay":3,"classSessions":5,"continuingSession":1,"classWeek":"1","classroomName":"C"},
        {"coureName":"实验","classDay":4,"classSessions":7,"continuingSession":1,"classWeek":"01","classroomName":"D"}]}"#;
    assert_eq!(
        vec![
            jc("实验", "A", "教师乙", 1, 1, 1, 1, 1),
            jc("实验", "D", "教师乙", 4, 7, 7, 2, 2),
        ],
        parse_alias(source)
    );
}

#[test]
fn alias_nested_name_never_rescues_invalid_coordinates() {
    for bad in [
        r#""classDay":0,"classSessions":3,"continuingSession":2,"classWeek":"101""#,
        r#""classDay":1,"classSessions":0,"continuingSession":2,"classWeek":"101""#,
        r#""classDay":1,"classSessions":3,"continuingSession":0,"classWeek":"101""#,
        r#""classDay":1,"classSessions":3,"continuingSession":"bad","classWeek":"101""#,
        r#""classDay":1,"classSessions":3,"continuingSession":2,"classWeek":"10x""#,
    ] {
        assert!(
            parse_alias(&format!(
                r#"{{"timeAndPlaceList":[{{"coureName":"坏安排",{bad}}}]}}"#
            ))
            .is_empty(),
            "{bad}"
        );
    }
}

// ─── JwLegacyUrpContinuationTest ─────────────────────────

fn cont_urp(first: &str, length: &str, credit: &str, continuation: &str) -> String {
    let heads = [
        "课程名称",
        "教师",
        "学分",
        "周次",
        "星期",
        "节次",
        "节数",
        "教学楼",
        "教室",
    ];
    let head: String = heads.iter().map(|h| format!("<th>{h}</th>")).collect();
    let cells = [
        "课程甲",
        "甲老师",
        credit,
        "1-2周",
        "星期一",
        first,
        length,
        "A1",
        "01",
    ];
    let body: String = cells.iter().map(|c| format!("<td>{c}</td>")).collect();
    format!("<table class='displayTag'><thead><tr>{head}</tr></thead><tbody><tr>{body}</tr>{continuation}</tbody></table>")
}

fn credited(mut course: Course, credit: f32) -> Course {
    course.credit = credit;
    course
}

fn routes_urp(type_: &str, source: &str) -> Vec<Course> {
    let (best, _) = select_best(source, Some(type_));
    assert_eq!(generate(source), best);
    best
}

#[test]
fn continuation_explicit_start_above_thirty_retains_fields() {
    assert_eq!(
        vec![credited(
            jc("课程甲", "A101", "甲老师", 1, 31, 32, 1, 2),
            2.5
        )],
        routes_urp("urp", &cont_urp("31", "2", "2.5", ""))
    );
}

#[test]
fn continuation_explicit_duration_above_thirty_retains_fields() {
    assert_eq!(
        vec![credited(
            jc("课程甲", "A101", "甲老师", 1, 1, 31, 1, 2),
            2.5
        )],
        routes_urp("urp", &cont_urp("1", "31", "2.5", ""))
    );
}

#[test]
fn continuation_full_row_preserves_credit() {
    let courses = routes_urp("urp", &cont_urp("1", "2", "2.5", ""));
    assert_eq!(2.5, courses[0].credit);
    assert_eq!(
        vec![credited(jc("课程甲", "A101", "甲老师", 1, 1, 2, 1, 2), 2.5)],
        courses
    );
}

#[test]
fn continuation_compressed_row_inherits_only_declared_metadata() {
    let cont = "<tr><td>5周</td><td>星期四</td><td>7</td><td>2</td><td>B2</td><td>02</td></tr>";
    let courses = routes_urp("urp", &cont_urp("1", "2", "2.5", cont));
    assert_eq!(2, courses.len());
    assert_eq!(
        credited(jc("课程甲", "A101", "甲老师", 1, 1, 2, 1, 2), 2.5),
        courses[0]
    );
    assert_eq!(
        credited(jc("课程甲", "B202", "甲老师", 4, 7, 8, 5, 5), 2.5),
        courses[1]
    );
}

#[test]
fn continuation_without_preceding_full_row_is_empty() {
    let mut html = cont_urp("1", "2", "2.5", "");
    let body = "<tbody><tr><td>5周</td><td>星期四</td><td>7</td><td>2</td><td>B2</td><td>02</td></tr></tbody>";
    html = format!("{}{body}", html.split("<tbody>").next().unwrap());
    assert!(routes_urp("urp", &html).is_empty());
}

// ─── JwLegacyUrpXjuOccurrenceTest 的 urp 四例 ───────────

fn xju_urp(weeks: &str, day: &str, nodes: &str, step: &str) -> String {
    let heads = [
        "课程名称",
        "代课教师",
        "周次",
        "星期",
        "节次",
        "节数",
        "教学楼",
        "教室",
    ];
    let head: String = heads.iter().map(|h| format!("<th>{h}</th>")).collect();
    let cells = ["数值分析", "张", weeks, day, nodes, step, "主楼", "301"];
    let body: String = cells.iter().map(|c| format!("<td>{c}</td>")).collect();
    format!("<table id='tb'><thead><tr>{head}</tr></thead><tbody><tr>{body}</tr></tbody></table>")
}

fn occurrences(courses: &[Course]) -> Vec<String> {
    let mut out = Vec::new();
    for c in courses {
        for w in c.start_week..=c.end_week {
            if c.course_type != 0 && w % 2 != c.course_type % 2 {
                continue;
            }
            for n in c.start_node..=c.end_node {
                out.push(format!(
                    "{}|{}|{}|{}|{}|{}",
                    c.name, c.teacher, c.room, c.day, n, w
                ));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn xju_urp_tb_long_headers_chinese_nodes_and_sparse_parity() {
    let mut expected: Vec<String> = [1, 3, 7, 9]
        .iter()
        .flat_map(|w| {
            [12, 13]
                .iter()
                .map(move |n| format!("数值分析|张|主楼301|3|{n}|{w}"))
        })
        .collect();
    expected.sort();
    assert_eq!(
        expected,
        occurrences(&generate(&xju_urp(
            "1,3,7-9周(单)",
            "星期三",
            "第十二小节",
            "二"
        )))
    );
}

#[test]
fn xju_urp_big_periods_convert_only_explicit_node_unit() {
    assert_eq!(
        vec![jc("数值分析", "主楼301", "张", 1, 5, 6, 4, 4)],
        generate(&xju_urp("4周", "星期一", "第三大节", "2"))
    );
}

#[test]
fn xju_urp_unknown_values_never_fall_back() {
    for html in [
        xju_urp("", "星期三", "第十二小节", "二"),
        xju_urp("待定", "星期三", "第十二小节", "二"),
        xju_urp("1.5-3周", "星期三", "第十二小节", "二"),
        xju_urp("1,3周", "待定", "第十二小节", "二"),
        xju_urp("1,3周", "星期三", "待定", "二"),
        xju_urp("1,3周", "星期三", "第十二小节", "待定"),
    ] {
        assert!(generate(&html).is_empty(), "{html}");
    }
}

#[test]
fn xju_urp_physical_rowspans_retain_course_and_teacher() {
    let html = xju_urp("3周", "星期四", "1-2节", "2")
        .replace("<td>数值分析</td><td>张</td>", "<td rowspan='2'>数值分析</td><td rowspan='2'>张</td>")
        .replace("</tbody>", "<tr><td>8周</td><td>星期日</td><td>5-6节</td><td>2</td><td>实验楼</td><td>201</td></tr></tbody>");
    assert_eq!(
        vec![
            jc("数值分析", "主楼301", "张", 4, 1, 2, 3, 3),
            jc("数值分析", "实验楼201", "张", 7, 5, 6, 8, 8)
        ],
        generate(&html)
    );
}

// ─── JwJsonBindingResilienceTest URP 两例 ────────────────

#[test]
fn binding_nested_urp_ignores_quoted_commented_and_unrelated_markers() {
    let nested = r#"{"dateList":[{"selectCourseList":[{"courseName":"专题","attendClassTeacher":"张/李","timeAndPlaceList":[{"classDay":7,"classSessions":13,"continuingSession":2,"classWeek":"10101","classroomName":"A101"}]}]}]}"#;
    let expected = new_urp_generate(nested);
    let quoted = serde_json::to_string(nested).unwrap();
    let source = format!("<pre>{nested}</pre><script>/*{nested}*/const example={quoted};const other={{\"dateList\":\"help\"}};let payload={{data:{nested}}};</script>");
    assert_eq!(expected, new_urp_generate(&source));
    for noise in [format!("/*{nested}*/"), format!("const example={quoted};")] {
        assert!(new_urp_generate(&format!("<script>{noise}</script>")).is_empty());
    }
}

#[test]
fn binding_flat_urp_ignores_examples_retaining_groups() {
    let flat = r#"[[{"kcm":"专题","jsm":"张/李","jasm":"A101","cxjc":2,"id":{"skxq":7,"skjc":13,"skzc":"10101"}}],[],[{"kcm":"实验","cxjc":1,"id":{"skxq":2,"skjc":4,"skzc":"010"}}]]"#;
    let expected = super_generate(flat);
    assert_eq!(2, expected.len());
    let fake = flat.replace("专题", "假数据");
    let quoted = serde_json::to_string(flat).unwrap();
    let source =
        format!("<script>/*{fake}*/const text={quoted};const payload={{rows:{flat}}};</script>");
    assert_eq!(expected, super_generate(&source));
    assert!(super_generate(&format!("<script>/*{flat}*/</script>")).is_empty());
}

// ─── 老 URP 静态锚 与 oracle 五例 ────────────────────────

#[test]
fn urp_static_confidence_and_features() {
    assert_eq!(100, confidence("<table class='displayTag'>"));
    assert_eq!(
        90,
        confidence("<table class='table table-striped table-bordered'>")
    );
    assert_eq!(0, confidence("<html></html>"));
    assert_eq!(
        vec!["class=displayTag"],
        matched_features("<table class='displayTag'>")
    );
    assert_eq!(
        vec!["class=table table-striped table-bordered"],
        matched_features("<table class='table-striped'>")
    );
    assert!(matched_features("<html></html>").is_empty());
}

#[test]
fn urp_oracle_five_cases() {
    assert_expected(
        "jw_fixtures/hnust-urp/urp_displayTag_table.expected.json",
        &generate(&fixture("jw_fixtures/hnust-urp/urp_displayTag_table.html")),
    );
    assert_expected(
        "jw_fixtures/hnust-urp/urp_striped_table_trimmed_cols.expected.json",
        &generate(&fixture(
            "jw_fixtures/hnust-urp/urp_striped_table_trimmed_cols.html",
        )),
    );
    assert_expected(
        "jw_fixtures/hnust-urp/urp_grid_day_node_td_id.expected.json",
        &generate(&fixture(
            "jw_fixtures/hnust-urp/urp_grid_day_node_td_id.html",
        )),
    );
    assert_expected(
        "jw_fixtures/hnust-urp/urp_grid_empty.expected.json",
        &generate(&fixture("jw_fixtures/hnust-urp/urp_grid_empty.html")),
    );
    assert_expected(
        "jw_fixtures/detection-pages/urp-new-schedule-courses.expected.json",
        &new_urp_generate(&fixture(
            "jw_fixtures/detection-pages/urp-new-schedule-courses.html",
        )),
    );
}
// ─── fix1 F1: 最近表格归属过滤(基线 JwUrpParser.kt:38) ──

/// 外层课表单元格内嵌布局小表: 内层 tr 的最近 table 不是外层表,
/// 禁被外层列位消费, carried rowspan 与 previousMetadata 继承链不被污染。
#[test]
fn nested_layout_table_rows_are_not_consumed_as_outer_course_rows() {
    let inner = "<table><tbody><tr><td>嵌套课</td><td>3-4周</td><td>星期二</td><td>5</td><td>1</td><td>内楼</td><td>内室</td></tr></tbody></table>";
    let outer = format!(
        "<table class='displayTag'><thead><tr><th>课程名</th><th>周次</th><th>星期</th><th>节次</th><th>节数</th><th>教学楼</th><th>教室</th></tr></thead><tbody><tr><td>真课</td><td>1-2周</td><td>星期一</td><td>1</td><td>2</td><td>A</td><td>{inner}</td></tr></tbody></table>"
    );
    let courses = generate(&outer);
    // Jsoup text() 含后代文本: 教室格文本带内嵌小表内容, 基线同样如此;
    // 分叉点只在行收集: 内层 tr 不得成为外层课程行。
    assert_eq!(
        vec![jc(
            "真课",
            "A嵌套课 3-4周 星期二 5 1 内楼 内室",
            "",
            1,
            1,
            2,
            1,
            2
        )],
        courses,
        "内层布局小表行不得产出课程"
    );
}

/// 内层行若混入外层行序, rowspan 进位会按错误 rowIndex 提前到期:
/// 外层首行教师 rowspan=2, 次行靠进位继承; 中间夹一张内嵌小表。
#[test]
fn nested_table_does_not_pollute_rowspan_carry_or_metadata_inheritance() {
    // 内嵌小表放在课程名格: Jsoup text() 含后代文本(基线同), 只锁行序与进位。
    let inner = "<table><tbody><tr><td>5周</td><td>星期四</td><td>7</td><td>2</td><td>B2</td><td>02</td></tr></tbody></table>";
    let row2 = "<tr><td>课程甲</td><td>3.0</td><td>5周</td><td>星期四</td><td>7</td><td>2</td><td>B2</td><td>02</td></tr>";
    let outer = format!(
        "<table class='displayTag'><thead><tr><th>课程名称</th><th>教师</th><th>学分</th><th>周次</th><th>星期</th><th>节次</th><th>节数</th><th>教学楼</th><th>教室</th></tr></thead><tbody><tr><td>课程甲{inner}</td><td rowspan='2'>甲老师</td><td>2.5</td><td>1-2周</td><td>星期一</td><td>1</td><td>2</td><td>A1</td><td>01</td></tr>{row2}</tbody></table>"
    );
    let courses = generate(&outer);
    assert_eq!(2, courses.len(), "内嵌小表行不得插入外层行序");
    let name = "课程甲 5周 星期四 7 2 B2 02";
    assert_eq!(
        credited(jc(name, "A101", "甲老师", 1, 1, 2, 1, 2), 2.5),
        courses[0]
    );
    // 次行靠 rowspan 进位拿教师; 内层行一旦计入 rowIndex, 进位提前到期教师丢失。
    assert_eq!(
        credited(jc("课程甲", "B202", "甲老师", 4, 7, 8, 5, 5), 3.0),
        courses[1]
    );
}

// ─── JwParserTest 本族四方法(fix1 F4 搬入) ──────────────
// 基线 JwParserTest.kt:79/123/129/135; 夹具逐字(mockHeuHtml trimIndent 后),
// 第 5 方法 QZ 归 jw-3 报告记档。基线断言 c1 全字段与 c2 name/day/type,
// 本批按 brief 扩为三课全字段锁(期望值由基线算法对夹具推导, 非发明行为)。

const MOCK_HEU_HTML: &str = r#"<!DOCTYPE html><html><head><title>个人课表</title>
<script>
var kbxx_json = {
  "dateList": [
    {
      "selectCourseList": [
        {
          "courseName": "高等数学",
          "attendClassTeacher": "张三",
          "timeAndPlaceList": [
            {
              "classDay": 1,
              "classSessions": 1,
              "continuingSession": 2,
              "classWeek": "11111111111111111111",
              "campusName": "",
              "teachingBuildingName": "主楼",
              "classroomName": "A101"
            }
          ]
        },
        {
          "courseName": "大学物理",
          "attendClassTeacher": "李四",
          "timeAndPlaceList": [
            {
              "classDay": 3,
              "classSessions": 3,
              "continuingSession": 1,
              "classWeek": "10101010101010101010",
              "campusName": "",
              "teachingBuildingName": "实验楼",
              "classroomName": "B202"
            }
          ]
        },
        {
          "courseName": "英语",
          "attendClassTeacher": "王五",
          "timeAndPlaceList": [
            {
              "classDay": 5,
              "classSessions": 5,
              "continuingSession": 2,
              "classWeek": "11111111111111110000",
              "campusName": "",
              "teachingBuildingName": "文科楼",
              "classroomName": "C303"
            }
          ]
        }
      ]
    }
  ]
};
</script>
</head><body><h1>个人课表</h1></body></html>"#;

#[test]
fn parser_test_new_urp_parses_heu_mock_html() {
    let courses = new_urp_generate(MOCK_HEU_HTML);
    assert_eq!(3, courses.len(), "3 门课");
    // 基线原断言: c1 全字段(endWeek>=16), c2 name/day/type=1。
    assert_eq!("高等数学", courses[0].name);
    assert_eq!("张三", courses[0].teacher);
    assert_eq!(1, courses[0].day);
    assert_eq!(1, courses[0].start_node);
    assert_eq!(2, courses[0].end_node);
    assert!(
        courses[0].start_week == 1 && courses[0].end_week >= 16,
        "周次应包含 1-20"
    );
    assert_eq!(0, courses[0].course_type);
    assert_eq!("大学物理", courses[1].name);
    assert_eq!(3, courses[1].day);
    assert_eq!(1, courses[1].course_type);
    // brief 三课全字段锁: 位图 20 个 1 → 1-20; 1010… → 奇周 1-19 type1;
    // 16 个 1 后 4 个 0 → 1-16 type0。room = campus+building+classroom。
    assert_eq!(
        jc("高等数学", "主楼A101", "张三", 1, 1, 2, 1, 20),
        courses[0]
    );
    assert_eq!(
        typed(jc("大学物理", "实验楼B202", "李四", 3, 3, 3, 1, 19), 1, 0.0),
        courses[1]
    );
    assert_eq!(jc("英语", "文科楼C303", "王五", 5, 5, 6, 1, 16), courses[2]);
}

#[test]
fn parser_test_old_urp_handles_empty_html_gracefully() {
    assert!(generate("<html><body>空</body></html>").is_empty());
}

#[test]
fn parser_test_new_urp_handles_empty_html_gracefully() {
    assert!(new_urp_generate("<html><body>空</body></html>").is_empty());
}

#[test]
fn parser_test_new_urp_handles_malformed_json_gracefully() {
    assert!(new_urp_generate("not json").is_empty());
}

// ─── JwOld19ExplicitBoundsTest:115-137 本族七方法(fix1 F4 搬入) ───
// 基线 routes(type, source) = parserFor + selectBest 声明路由一致;
// 桌面侧 urp_new 与 urp_new_ajax 同工厂, 每例双路由断言。
// bit61 与 367 位图既有覆盖: parsers_secondary_urp.rs super_two_adjacent_
// weeks_and_invalid_bitmaps(:135-136), 此处不重复。

fn old19_nested(first: i64, length: i64, bits: &str) -> String {
    format!(
        r#"{{"dateList":[{{"selectCourseList":[{{"courseName":"课程甲","attendClassTeacher":"甲老师","timeAndPlaceList":[{{"classDay":1,"classSessions":{first},"continuingSession":{length},"classWeek":"{bits}","campusName":"A","teachingBuildingName":"1","classroomName":"01"}}]}}]}}]}}"#
    )
}

fn old19_flat(first: i64, length: i64, bits: &str) -> String {
    format!(
        r#"[[{{"kcm":"课程甲","jsm":"甲老师","jxlm":"A1","jasm":"01","cxjc":{length},"id":{{"skxq":1,"skjc":{first},"skzc":"{bits}"}}}}]]"#
    )
}

fn old19_flat_expected(first: i32, last: i32, from: i32, to: i32) -> Vec<Course> {
    vec![jc("课程甲", "A101", "甲老师", 1, first, last, from, to)]
}

fn old19_routes(source: &str) -> Vec<Course> {
    let direct = select_best(source, Some("urp_new")).0;
    assert_eq!(
        direct,
        select_best(source, Some("urp_new_ajax")).0,
        "同工厂双键"
    );
    direct
}

fn old19_expected(first: i32, last: i32, from: i32, to: i32) -> Vec<Course> {
    vec![jc("课程甲", "A101", "甲老师", 1, first, last, from, to)]
}

#[test]
fn old19_primary_retains_explicit_start_above_thirty() {
    assert_eq!(
        old19_expected(31, 32, 1, 2),
        old19_routes(&old19_nested(31, 2, "11"))
    );
}

#[test]
fn old19_primary_retains_explicit_duration_above_thirty() {
    assert_eq!(
        old19_expected(1, 31, 1, 2),
        old19_routes(&old19_nested(1, 31, "11"))
    );
}

#[test]
fn old19_primary_retains_bit_sixty_one() {
    let bits = format!("{}1", "0".repeat(60));
    assert_eq!(
        old19_expected(1, 2, 61, 61),
        old19_routes(&old19_nested(1, 2, &bits))
    );
}

#[test]
fn old19_fallback_retains_explicit_start_above_thirty() {
    assert_eq!(
        old19_flat_expected(31, 32, 1, 2),
        old19_routes(&old19_flat(31, 2, "11"))
    );
}

#[test]
fn old19_fallback_retains_explicit_duration_above_thirty() {
    assert_eq!(
        old19_flat_expected(1, 31, 1, 2),
        old19_routes(&old19_flat(1, 31, "11"))
    );
}

#[test]
fn old19_fallback_retains_bit_one_hundred() {
    let bits = format!("{}1", "0".repeat(99));
    assert_eq!(
        old19_flat_expected(1, 2, 100, 100),
        old19_routes(&old19_flat(1, 2, &bits))
    );
}

#[test]
fn old19_resource_guard_rejects_overflow_before_adding_duration() {
    let max = i32::MAX as i64;
    let ones367 = "1".repeat(367);
    for source in [
        old19_nested(max, 2, "11"),
        old19_nested(366, 2, "11"),
        old19_nested(1, 0, "11"),
        old19_nested(1, 2, &ones367),
        old19_flat(max, 2, "11"),
        old19_flat(366, 2, "11"),
        old19_flat(1, 0, "11"),
        old19_flat(1, 2, &ones367),
    ] {
        assert!(old19_routes(&source).is_empty(), "{source}");
    }
}
