//! JwOldQzParserTest(5) + JwOldQzOccurrenceTest(5) + JwOldQzSuperParserTest(12)
//! 直译 + 九字段 oracle qz-old 四对。基线 b356e2349。
//! confidence 基线违约(调 generateCourseList)保留并记档。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::old_qz_super::{self, Form};
use sleepy_jw::registry::{parser_for, run_factory, select_best};

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn old_fixture(name: &str) -> String {
    fixture(&format!("jw/fixtures/qz_old/{name}.html"))
}

fn super_fixture(name: &str) -> String {
    fixture(&format!("jw/fixtures/old_qz_super/{name}.html"))
}

fn parse(html: &str) -> Vec<Course> {
    old_qz_super::generate(html, None)
}

fn grid(block: &str, prefix: &str) -> String {
    format!(
        "<table id='kbtable'>{prefix}<tr><td>节次</td><td>{block}</td>{}</tr></table>",
        "<td></td>".repeat(6)
    )
}

fn course(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    start: i32,
    end: i32,
    from: i32,
    to: i32,
    ty: i32,
) -> Course {
    let mut c = Course::new(name, room, teacher, day, start, end, from, to);
    c.course_type = ty;
    c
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

// ══ JwOldQzParserTest ══

#[test]
fn parses_qz_old_normal_fixture_5_courses_including_sunday() {
    let courses = parse(&old_fixture("timetable_kbtable_normal"));
    assert_eq!(5, courses.len());
    let sunday = courses.iter().find(|c| c.day == 7).expect("周日课");
    assert_eq!("大学物理实验", sunday.name);
    assert_eq!("孙老师", sunday.teacher);
    assert_eq!("物理实验楼201", sunday.room);
    assert_eq!(9, sunday.start_node);
    assert_eq!(10, sunday.end_node);
    assert_eq!(10, sunday.start_week);
    assert_eq!(17, sunday.end_week);
    assert_eq!(0, sunday.course_type);
}

#[test]
fn filters_display_none_divs_and_empty_cells() {
    let courses = parse(&old_fixture("timetable_kbtable_hidden"));
    assert_eq!(1, courses.len());
    assert_eq!("高等数学", courses[0].name);
    assert_eq!("张老师", courses[0].teacher);
}

#[test]
fn parses_empty_kbtable_without_exception() {
    assert_eq!(0, parse(&old_fixture("timetable_kbtable_empty")).len());
}

#[test]
fn returns_empty_for_login_page_without_exception() {
    assert_eq!(0, parse(&old_fixture("login_page")).len());
}

#[test]
fn mock_qz_html_is_empty_for_qz_old() {
    let mock = r#"<html><body>
<table id="kbtable">
  <tr><td>第一节</td><td>
    <div><div class="kbcontent">高数<br><span title="老师">张三</span></div></div>
  </td></tr>
</table></body></html>"#;
    assert!(
        parse(mock).is_empty(),
        "qz_old 与基础 QzParser 走完全不同的代码路径"
    );
}

// ══ 九字段 oracle qz-old 四对 ══

#[test]
fn qz_old_oracle_subset() {
    for name in [
        "timetable_kbtable_normal",
        "timetable_kbtable_hidden",
        "timetable_kbtable_empty",
        "login_page",
    ] {
        let html = fixture(&format!("jw_fixtures/qz-old/{name}.html"));
        let courses = parse(&html);
        assert_expected(
            &format!("jw_fixtures/qz-old/{name}.expected.json"),
            &courses,
        );
    }
}

// ══ JwOldQzOccurrenceTest ══

#[test]
fn super_parser_selects_first_populated_form_instead_of_concatenating() {
    let names = ["jlict", "ccut", "ccsu", "base"];
    for index in 0..=2 {
        let source: String = names[index..].iter().map(|n| super_fixture(n)).collect();
        assert_eq!(
            parse(&super_fixture(names[index])),
            parser_for("qz_old", &source).unwrap().courses,
            "{}",
            names[index]
        );
    }
}

#[test]
fn declared_old_qz_variants_use_their_own_form() {
    let source: String = ["jlict", "ccut", "ccsu", "base"]
        .iter()
        .map(|n| super_fixture(n))
        .collect();
    for (ty, form) in [
        ("jlict_qz_old", "jlict"),
        ("ccut_qz_old", "ccut"),
        ("ccsu_qz_old", "ccsu"),
    ] {
        let expected = parser_for("qz_old", &super_fixture(form)).unwrap().courses;
        assert_eq!(expected, parser_for(ty, &source).unwrap().courses, "{ty}");
        assert_eq!(
            expected,
            select_best(&source, Some(ty)).0,
            "{ty} select_best"
        );
        assert!(
            select_best(&super_fixture("base"), Some(ty)).0.is_empty(),
            "{ty} base 页禁产出"
        );
    }
}

#[test]
fn jlict_trailing_parity_applies_to_full_week_list() {
    let source = super_fixture("jlict").replace("1-8单", "1-7,11-15单");
    assert_eq!(
        vec![
            course("标题课", "示例教室", "示例教师", 1, 1, 2, 1, 7, 1),
            course("标题课", "示例教室", "示例教师", 1, 1, 2, 11, 15, 1),
        ],
        parse(&source)
    );
}

#[test]
fn empty_higher_priority_form_permits_fallback() {
    let source = format!(
        "<div id=\"kb\"><table><tr><th>节次</th></tr></table></div>{}",
        super_fixture("base")
    );
    assert_eq!(parse(&super_fixture("base")), parse(&source));
}

#[test]
fn jlict_school_catalog_declares_verified_form() {
    let schools =
        sleepy_jw::catalog::parse_schools_json(include_str!("../assets/schools.json")).unwrap();
    let school = schools
        .iter()
        .find(|s| s.name == "吉林化工大学")
        .expect("吉林化工大学");
    assert_eq!(Some("jlict_qz_old".to_string()), school.ty);
}

// ══ JwOldQzSuperParserTest ══

#[test]
fn source_shapes_all_route_through_production_qz_old() {
    for name in ["base", "jlict", "ccut", "ccsu"] {
        let html = super_fixture(name);
        let courses = parser_for("qz_old", &html).unwrap().courses;
        assert!(!courses.is_empty(), "{name}");
        assert_eq!(courses, select_best(&html, Some("qz_old")).0, "{name}");
    }
}

#[test]
fn parity_belongs_to_each_explicit_week_fragment() {
    let c = parse(&grid("<div>课<br>T<br>1-4,9-12双周[1节]<br>R</div>", ""));
    assert_eq!(
        vec![0, 2],
        c.iter().map(|c| c.course_type).collect::<Vec<_>>()
    );
    let mixed = parse(&grid("<div>课<br>T<br>1-4单,9-12周[1节]<br>R</div>", ""));
    assert_eq!(
        vec![1, 0],
        mixed.iter().map(|c| c.course_type).collect::<Vec<_>>()
    );
}

#[test]
fn existing_fixed_id_is_sufficient_and_conflicting_group_weekday_rejected() {
    assert_eq!(
        vec![course("A", "R", "T", 3, 1, 2, 1, 4, 0)],
        parse("<div id='1-3-2'>A<br>B<br>T<br>1-4周<br>R</div>")
    );
    assert!(parse(&grid("<div id='2-3'>A<br>B<br>T<br>1-4周<br>R</div>", "")).is_empty());
}

#[test]
fn distinct_source_forms_preserve_values() {
    let jlict = parse(&super_fixture("jlict"));
    assert_eq!(1, jlict.len());
    let j = &jlict[0];
    assert_eq!("标题课", j.name);
    assert_eq!(1, j.day);
    assert_eq!((1, 2), (j.start_node, j.end_node));
    assert_eq!(1, j.course_type);
    let ccut = parse(&super_fixture("ccut"));
    assert_eq!(
        vec![1, 9],
        ccut.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );
    assert!(ccut
        .iter()
        .all(|c| c.name == "分组课" && c.start_node == 3 && c.end_node == 4));
    let ccsu = parse(&super_fixture("ccsu"));
    assert_eq!(1, ccsu.len());
    assert_eq!("固定格课", ccsu[0].name);
    assert_eq!(3, ccsu[0].day);
    assert_eq!(3, ccsu[0].start_node);
    assert_eq!(1, ccsu[0].course_type);
}

#[test]
fn compact_nodes_and_sparse_weeks_preserved() {
    let c = parse(&grid(
        "<div>课<br>教师<br>1-4,9-12周[0304节]<br>室</div>",
        "",
    ));
    assert_eq!(
        vec![1, 9],
        c.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );
    assert_eq!(
        vec![4, 12],
        c.iter().map(|c| c.end_week).collect::<Vec<_>>()
    );
    assert!(c.iter().all(|c| c.start_node == 3 && c.end_node == 4));
}

#[test]
fn single_section_and_blank_optional_fields_retained() {
    let c = parse(&grid("<div>课<br><br>3周[3节]<br></div>", ""));
    assert_eq!(1, c.len());
    assert_eq!((3, 3), (c[0].start_node, c[0].end_node));
    assert_eq!("", c[0].teacher);
    assert_eq!("", c[0].room);
}

#[test]
fn nested_wrappers_do_not_duplicate_and_independent_courses_retain_names() {
    let c = parse(&grid(
        "<div><div>A<br>T<br>1周[1节]<br>R<br>B<br>T<br>2周[2节]<br>R</div></div>",
        "",
    ));
    assert_eq!(
        vec!["A", "B"],
        c.iter().map(|c| c.name.as_str()).collect::<Vec<_>>()
    );
}

#[test]
fn same_course_multiple_arrangements_keeps_its_name() {
    let c = parse(&grid(
        "<div>A<br>T1<br>1周[1节]<br>R1<br>T2<br>2周[3节]<br>R2</div>",
        "",
    ));
    assert_eq!(
        vec!["A", "A"],
        c.iter().map(|c| c.name.as_str()).collect::<Vec<_>>()
    );
    assert_eq!(
        vec!["T1", "T2"],
        c.iter().map(|c| c.teacher.as_str()).collect::<Vec<_>>()
    );
}

#[test]
fn malformed_or_overflowing_record_does_not_abort_following_course() {
    let c = parse(&grid(
        "<div>坏<br>T<br>99999999999周[1-2节]<br>R</div><div>好<br>T<br>2周[3节]<br>R</div>",
        "",
    ));
    assert_eq!(
        vec!["好"],
        c.iter().map(|c| c.name.as_str()).collect::<Vec<_>>()
    );
}

#[test]
fn reject_reversed_ranges_missing_weeks_and_ambiguous_columns() {
    for time in ["4-2周[1节]", "1周[4-2节]", "周[1节]", "367周[1节]"] {
        assert!(
            parse(&grid(&format!("<div>课<br>T<br>{time}<br>R</div>"), "")).is_empty(),
            "{time}"
        );
    }
    assert!(parse(
        "<table id='kbtable'><tr><td><div>课<br>T<br>1周[1节]<br>R</div></td></tr></table>"
    )
    .is_empty());
}

#[test]
fn header_order_determines_weekday_and_partial_rows_never_shift() {
    let header = "<tr><th>节</th><th>星期日</th><th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th><th>星期五</th><th>星期六</th></tr>";
    let c = parse(&grid("<div>课<br>T<br>1周[1节]<br>R</div>", header));
    assert_eq!(1, c.len());
    assert_eq!(7, c[0].day);
}

#[test]
fn hidden_ancestor_and_login_page_rejected() {
    assert!(parse(&grid(
        "<div style='display: none !important'><div>课<br>T<br>1周[1节]<br>R</div></div>",
        ""
    ))
    .is_empty());
    assert!(parse("<form><input type='password'></form>").is_empty());
}

// ══ confidence 基线违约保留 + features + registry ══

#[test]
fn confidence_matches_baseline_generate_coupling() {
    // 基线违约: confidence() 调 generateCourseList(); 本移植保留该行为并记档。
    let normal = old_fixture("timetable_kbtable_normal");
    assert_eq!(100, old_qz_super::confidence(&normal, None));
    let empty = old_fixture("timetable_kbtable_empty");
    assert_eq!(50, old_qz_super::confidence(&empty, None));
    let login = old_fixture("login_page");
    assert_eq!(0, old_qz_super::confidence(&login, None));
}

#[test]
fn matched_features_three_anchors() {
    let feats = old_qz_super::matched_features(&old_fixture("timetable_kbtable_normal"));
    assert!(feats.contains(&"id=kbtable".to_string()));
    let jlict = old_qz_super::matched_features(&super_fixture("jlict"));
    assert!(jlict.contains(&"old-qz:title-table".to_string()));
    let ccsu = old_qz_super::matched_features(&super_fixture("ccsu"));
    assert!(ccsu.contains(&"old-qz:fixed-cell-id".to_string()));
}

#[test]
fn registry_old_qz_keys_wired_with_diag_names() {
    for ty in ["qz_old", "jlict_qz_old", "ccut_qz_old", "ccsu_qz_old"] {
        let form = match ty {
            "qz_old" => "base",
            "jlict_qz_old" => "jlict",
            "ccut_qz_old" => "ccut",
            _ => "ccsu",
        };
        let html = super_fixture(form);
        let out = run_factory(ty, &html);
        assert!(!out.courses.is_empty(), "{ty}");
        assert!(out.confidence > 0, "{ty}");
    }
    let (_, attempts) = select_best(&super_fixture("base"), Some("qz_old"));
    let a = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("qz_old"))
        .expect("attempt");
    assert_eq!("JwOldQzParser", a.parser_name);
}

#[test]
fn declared_form_isolation_direct_api() {
    let source: String = ["jlict", "ccut", "ccsu", "base"]
        .iter()
        .map(|n| super_fixture(n))
        .collect();
    for (form, name) in [
        (Form::Jlict, "jlict"),
        (Form::Ccut, "ccut"),
        (Form::Ccsu, "ccsu"),
    ] {
        let expected = parse(&super_fixture(name));
        assert_eq!(expected, old_qz_super::generate(&source, Some(form)));
    }
    assert!(old_qz_super::generate(&super_fixture("base"), Some(Form::Jlict)).is_empty());
}
