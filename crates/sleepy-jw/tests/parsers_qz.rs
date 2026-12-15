//! qz 系 HTML 引擎契约: JwQzParserTest / NoTableTest / BrParserTest /
//! WithNodeParserTest / TimetableParserTest / ExplicitEndpointTest /
//! ExplicitResourceBoundaryTest / OccurrenceParityTest / RoundTwoModernTest /
//! RoundTwoSchoolTest / SchoolRowMappingTest / JwNnnuImportTest +
//! JwParserFixtureTest 九字段 oracle qz 子集(qz-base-crazy/qz-br-withnode)。
//! 基线 b356e2349; 基线缺陷保留(如 qz 不滤 display:none)。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::qz::{self, Variant};
use sleepy_jw::registry::{parser_for, run_factory, select_best};

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

/// 九字段 oracle(与 parsers_zf_new.rs 同契约, 顺序敏感)。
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

/// JwCourse(name, room, teacher, day, start, end, from, to[, type])。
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

fn gen(v: Variant, html: &str) -> Vec<Course> {
    qz::generate(v, html).expect("kbtable/timetable 存在时不应缺表")
}

// ══ JwQzParserTest ══

const MOCK_QZ_HTML: &str = r#"<html><body>
<table id="kbtable">
  <tr>
    <td>第一节</td>
    <td>
      <div>
        <div class="kbcontent">
          高等数学<br>
          <font title="老师">张三</font><br>
          <font title="教室">A101</font><br>
          <font title="周次(节次)">1-16(周)</font>
        </div>
      </div>
    </td>
  </tr>
</table>
</body></html>"#;

#[test]
fn qz_parses_teacher_attribute_fallback_case() {
    let html = r#"<html><head><meta charset="UTF-8"><title>个人课表</title></head>
<body>
<table id="kbtable" border="1">
  <tr>
    <td>第一节</td>
    <td>
      <div class="kbcontent">
        普通课老师<br>
        <font title="老师">张老师</font><br>
        <font title="教室">A101</font><br>
        <font title="周次(节次)">1-16(周)</font>
      </div>
    </td>
    <td>
      <div class="kbcontent">
        教师属性课<br>
        <font title="教师">李老师</font><br>
        <font title="教室">B202</font><br>
        <font title="周次(节次)">1-8(单)</font>
      </div>
    </td>
  </tr>
</table>
</body></html>"#;
    let courses = gen(Variant::Base, html);
    assert_eq!(2, courses.len());
    assert_eq!("普通课老师", courses[0].name);
    assert_eq!("张老师", courses[0].teacher);
    assert_eq!("教师属性课", courses[1].name);
    assert_eq!("李老师", courses[1].teacher);
    assert_eq!(1, courses[1].course_type);
}

#[test]
fn qz_basic_mock_still_parses() {
    let courses = gen(Variant::Base, MOCK_QZ_HTML);
    assert!(courses.len() >= 1);
    assert_eq!("张三", courses[0].teacher);
}

#[test]
fn qz_missing_kbtable_reports_marker() {
    let err = qz::generate(Variant::Base, "<html><body>无 kbtable</body></html>").unwrap_err();
    assert_eq!(Some("NO_TABLE_CONTAINER_MARKER"), err.exception.as_deref());
    assert_eq!(0, err.course_count);
    assert_eq!("JwQzParser", err.parser_name);
    assert_eq!(Some("qz"), err.ty.as_deref());
}

// ══ JwQzParserNoTableTest ══

#[test]
fn missing_timetable_reports_common_qz_error_for_every_variant() {
    let html = "<html><body>no timetable</body></html>";
    for v in [
        Variant::Base,
        Variant::Br,
        Variant::WithNode,
        Variant::Crazy,
    ] {
        let err = qz::generate(v, html).expect_err("缺表必须报 marker");
        assert_eq!(0, err.course_count, "{v:?}");
        assert_eq!(
            Some("NO_TABLE_CONTAINER_MARKER"),
            err.exception.as_deref(),
            "{v:?}"
        );
        assert_eq!("JwQzParser", err.parser_name, "{v:?}");
    }
}

#[test]
fn mock_kbtable_span_variant_still_parses() {
    let html = r#"<html><body>
<table id="kbtable">
  <tr><td></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
  <tr>
    <td>1</td>
    <td>
      <div>
        <div class="kbcontent">
          高数<br>
          <span title="老师">张三</span><br>
          <span title="教室">A101</span><br>
          <span title="周次(节次)">1-16周</span>
        </div>
      </div>
    </td>
    <td></td><td></td><td></td><td></td><td></td><td></td>
  </tr>
</table>
</body></html>"#;
    assert!(!gen(Variant::Base, html).is_empty());
}

// ══ JwQzBrParserTest ══

#[test]
fn br_normal_fixture_8_courses_multi_segment() {
    let html = fixture("jw/fixtures/qz_br/timetable_qzbr_normal.html");
    let courses = gen(Variant::Br, &html);
    assert_eq!(8, courses.len());
    let high = &courses[0];
    assert_eq!(
        ("高等数学", "张老师", "教一101"),
        (
            high.name.as_str(),
            high.teacher.as_str(),
            high.room.as_str()
        )
    );
    assert_eq!(
        (1, 1, 2, 1, 16, 0),
        (
            high.day,
            high.start_node,
            high.end_node,
            high.start_week,
            high.end_week,
            high.course_type
        )
    );
    let networking: Vec<&Course> = courses.iter().filter(|c| c.name == "计算机网络").collect();
    assert_eq!(2, networking.len());
    assert_eq!((5, 15), (networking[0].start_week, networking[0].end_week));
    assert_eq!((17, 17), (networking[1].start_week, networking[1].end_week));
}

#[test]
fn br_empty_kbtable_no_exception() {
    let html = fixture("jw/fixtures/qz_br/timetable_kbtable_empty.html");
    assert_eq!(0, gen(Variant::Br, &html).len());
}

#[test]
fn br_login_page_reports_marker() {
    let html = fixture("jw/fixtures/qz_br/login_page.html");
    let err = qz::generate(Variant::Br, &html).unwrap_err();
    assert_eq!(Some("NO_TABLE_CONTAINER_MARKER"), err.exception.as_deref());
}

#[test]
fn br_course_name_clean_with_span_structure() {
    let html = r#"<html><body>
<table id="kbtable">
  <tr>
    <td>第一节</td>
    <td>
      <div class="kbcontent">测试课程<br>
        <span title="老师">王老师</span><br>
        <span title="教室">C301</span><br>
        <span title="周次(节次)">1-16(周)</span>
      </div>
    </td>
  </tr>
</table>
</body></html>"#;
    let courses = gen(Variant::Br, html);
    assert_eq!(1, courses.len());
    assert_eq!("测试课程", courses[0].name);
    assert_eq!("王老师", courses[0].teacher);
    assert_eq!("C301", courses[0].room);
}

// ══ JwQzWithNodeParserTest ══

#[test]
fn with_node_space_branch_section_from_title() {
    let html = fixture("jw/fixtures/qz_with_node/timetable_qzbr_withnode_space.html");
    let courses = gen(Variant::WithNode, &html);
    assert_eq!(6, courses.len());
    let high = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("高等数学");
    assert_eq!(
        (3, 1, 2, 3, 15, 1),
        (
            high.day,
            high.start_node,
            high.end_node,
            high.start_week,
            high.end_week,
            high.course_type
        )
    );
}

#[test]
fn with_node_split_title_branch() {
    let html = fixture("jw/fixtures/qz_with_node/timetable_qzbr_withnode_split_title.html");
    let courses = gen(Variant::WithNode, &html);
    assert_eq!(5, courses.len());
    let high = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("高等数学");
    assert_eq!(3, high.day);
    assert_eq!(1, high.start_node);
    assert_eq!(1, high.course_type);
    let physics: Vec<&Course> = courses.iter().filter(|c| c.name == "大学物理").collect();
    assert_eq!(2, physics.len());
    assert_eq!(
        (5, 6, 5, 15),
        (
            physics[0].start_node,
            physics[0].end_node,
            physics[0].start_week,
            physics[0].end_week
        )
    );
    assert_eq!((17, 17), (physics[1].start_week, physics[1].end_week));
}

#[test]
fn with_node_empty_kbtable_no_exception() {
    let html = fixture("jw/fixtures/qz_with_node/timetable_kbtable_empty.html");
    assert_eq!(0, gen(Variant::WithNode, &html).len());
}

// ══ JwQzTimetableParserTest(经 JwQzParser 分派) ══

fn tt_block(name: &str, time: &str) -> String {
    format!(
        r#"<div class="kbcontent" style="display:none">
  <div class="item-box" style="display:none">提示内容</div><font>{name}</font><br>
  <font title="教师">示例教师</font><br>
  <font title="周次(节次)">{time}</font><br>
  <font title="教室">示例教室</font>
</div>"#
    )
}

fn tt_table(rows: &str) -> String {
    format!(
        r#"<table id="timetable"><tr><th></th>
<th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th>
<th>星期五</th><th>星期六</th><th>星期日</th></tr>{rows}</table>"#
    )
}

#[test]
fn timetable_explicit_sections_discrete_weeks_survive_duplicate_rows() {
    let row = format!(
        "<tr><th>第1大节</th><td>{}</td>",
        tt_block("示例课程", "2-4,6(周)[01-02-03-04节]")
    ) + &"<td></td>".repeat(6)
        + "</tr>";
    let html = tt_table(&format!("{row}{row}"));
    let courses = gen(Variant::Base, &html);
    assert_eq!(
        vec![
            course("示例课程", "示例教室", "示例教师", 1, 1, 4, 2, 4, 0),
            course("示例课程", "示例教室", "示例教师", 1, 1, 4, 6, 6, 0),
        ],
        courses
    );
}

#[test]
fn timetable_td_row_labels_and_weekend_column() {
    let row = "<tr><td>第2大节</td>".to_string()
        + &"<td></td>".repeat(6)
        + &format!(
            "<td>{}</td></tr>",
            tt_block("示例课程", "1-15(单周)[03-04-05节]")
        );
    let courses = gen(Variant::Base, &tt_table(&row));
    assert_eq!(1, courses.len());
    let c = &courses[0];
    assert_eq!(
        (7, 3, 5, 1),
        (c.day, c.start_node, c.end_node, c.course_type)
    );
}

#[test]
fn timetable_same_cell_courses_without_compact_alternate_view() {
    let combined = tt_block("示例课程", "2-16(双周)[06-07节]");
    let row = "<tr><th>第3大节</th><td><div class='kbcontent1'><font>替代视图</font></div>"
        .to_string()
        + &combined
        + &tt_block("另一门课", "3,6-7(周)[08-09节]")
        + "</td>"
        + &"<td></td>".repeat(6)
        + "</tr>";
    let courses = gen(Variant::Base, &tt_table(&row));
    assert_eq!(3, courses.len());
    assert_eq!(2, courses[0].course_type);
    assert_eq!(
        vec![3, 6],
        courses[1..]
            .iter()
            .map(|c| c.start_week)
            .collect::<Vec<_>>()
    );
}

#[test]
fn timetable_missing_names_or_explicit_scheduling_never_fabricate() {
    let row = "<tr><th>备注</th><td>".to_string()
        + &tt_block("", "2-4,6(周)[01-02-03-04节]")
        + &tt_block("示例课程", "1-19(周)")
        + &tt_block("示例课程", "bad[01-02节]")
        + "</td>"
        + &"<td></td>".repeat(6)
        + "</tr>";
    assert!(gen(Variant::Base, &tt_table(&row)).is_empty());
}

#[test]
fn timetable_separator_within_one_block_retains_both() {
    let inner1 = "<font>课程甲</font><font title='周次(节次)'>1-4(周)[01-02节]</font>";
    let inner2 = "<font>课程乙</font><font title='周次(节次)'>5-8(周)[03-04节]</font>";
    let row = format!("<tr><th>第1大节</th><td><div class='kbcontent'>{inner1}<br>----------------<br>{inner2}</div></td>")
        + &"<td></td>".repeat(6) + "</tr>";
    let names: Vec<String> = gen(Variant::Base, &tt_table(&row))
        .iter()
        .map(|c| c.name.clone())
        .collect();
    assert_eq!(vec!["课程甲", "课程乙"], names);
}

#[test]
fn timetable_impossible_parity_range_no_later_week() {
    let row = format!(
        "<tr><th>第1大节</th><td>{}</td>",
        tt_block("示例课程", "6(单周)[01-02节]")
    ) + &"<td></td>".repeat(6)
        + "</tr>";
    assert!(gen(Variant::Base, &tt_table(&row)).is_empty());
}

#[test]
fn timetable_local_odd_weeks_do_not_leak() {
    let row = format!(
        "<tr><th>大节</th><td>{}</td>",
        tt_block("示例课程", "1-4(单),6(周)[01-02节]")
    ) + &"<td></td>".repeat(6)
        + "</tr>";
    let courses = gen(Variant::Base, &tt_table(&row));
    assert_eq!(
        vec![1, 6],
        courses.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );
    assert_eq!(
        vec![1, 0],
        courses.iter().map(|c| c.course_type).collect::<Vec<_>>()
    );
}

#[test]
fn timetable_parser_direct_no_table_empty() {
    assert!(
        sleepy_jw::parsers::qz_timetable::generate("<html><body>none</body></html>").is_empty()
    );
}

// ══ JwQzExplicitEndpointTest ══

fn endpoint_parse(route: &str, entries: &[(&str, &str)]) -> Vec<Course> {
    let html = if route == "modern" {
        let records: String = entries
            .iter()
            .map(|(name, time)| {
                format!(
            "<li class='qz-toolitiplists'><div class='qz-tooltipContent-title'>{name}</div>\
             <div class='qz-tooltipContent-detailitem'>老师：王老师</div>\
             <div class='qz-tooltipContent-detailitem'>地点：A</div>\
             <div class='qz-tooltipContent-detailitem'>时间：{time}</div></li>"
        )
            })
            .collect();
        format!("<table><tr><td>节次</td><td name='kbDataTd'><ul>{records}</ul></td></tr></table>")
    } else {
        let blocks = entries
            .iter()
            .map(|(name, time)| {
                format!(
                    "<font>{name}</font><br><font title='老师'>王老师</font><br>\
             <font title='教室'>A</font><br><font title='周次(节次)'>{time}</font>"
                )
            })
            .collect::<Vec<_>>()
            .join("<br>-----<br>");
        let id = if route == "timetable" {
            "timetable"
        } else {
            "kbtable"
        };
        let headers = ["一", "二", "三", "四", "五", "六", "日"]
            .iter()
            .map(|d| format!("<th>星期{d}</th>"))
            .collect::<String>();
        format!(
            "<table id='{id}'><tr><th>节次</th>{headers}</tr><tr><td>第1大节</td>\
                 <td><div class='kbcontent'>{blocks}</div></td>{}</tr></table>",
            "<td></td>".repeat(6)
        )
    };
    match route {
        "withNode" => gen(Variant::WithNode, &html),
        "timetable" => sleepy_jw::parsers::qz_timetable::generate(&html),
        _ => gen(Variant::Base, &html),
    }
}

const ENDPOINT_ROUTES: [&str; 4] = ["base", "withNode", "modern", "timetable"];

#[test]
fn explicit_endpoints_reject_overflowing_week_end() {
    for route in ENDPOINT_ROUTES {
        for end in ["2147483648", "9223372036854775808"] {
            let got = endpoint_parse(
                route,
                &[
                    ("坏周次课程", &format!("2-{end}周[1-2节]")),
                    ("独立好课", "3-4周[5-6节]"),
                ],
            );
            assert_eq!(
                vec![course("独立好课", "A", "王老师", 1, 5, 6, 3, 4, 0)],
                got,
                "{route} end={end}"
            );
        }
    }
}

#[test]
fn explicit_endpoints_reject_overflowing_node_end() {
    for route in ENDPOINT_ROUTES {
        for end in ["2147483648", "9223372036854775808"] {
            let got = endpoint_parse(
                route,
                &[
                    ("坏节次课程", &format!("2-4周[1-{end}节]")),
                    ("独立好课", "3-4周[5-6节]"),
                ],
            );
            assert_eq!(
                vec![course("独立好课", "A", "王老师", 1, 5, 6, 3, 4, 0)],
                got,
                "{route} end={end}"
            );
        }
    }
}

#[test]
fn missing_endpoints_still_mean_single_week_and_single_node() {
    for route in ENDPOINT_ROUTES {
        assert_eq!(
            vec![course("单值课程", "A", "王老师", 1, 2, 2, 7, 7, 0)],
            endpoint_parse(route, &[("单值课程", "7周[2节]")]),
            "{route}"
        );
    }
}

#[test]
fn compact_four_digits_keep_packed_semantics_above_ninety_nine() {
    for route in ENDPOINT_ROUTES.iter().filter(|r| **r != "timetable") {
        assert_eq!(
            vec![course("紧凑课程", "A", "王老师", 1, 98, 99, 3, 4, 0)],
            endpoint_parse(route, &[("紧凑课程", "3-4周[9899节]")]),
            "{route}"
        );
        assert_eq!(
            vec![course("末节课程", "A", "王老师", 1, 99, 99, 3, 4, 0)],
            endpoint_parse(route, &[("末节课程", "3-4周[9999节]")]),
            "{route}"
        );
        assert_eq!(
            vec![course("高节次课程", "A", "王老师", 1, 100, 101, 3, 4, 0)],
            endpoint_parse(route, &[("高节次课程", "3-4周[100-101节]")]),
            "{route}"
        );
    }
}

#[test]
fn invalid_week_segment_does_not_remove_another_valid_segment() {
    for route in ENDPOINT_ROUTES {
        assert_eq!(
            vec![course("分段课程", "A", "王老师", 1, 1, 2, 5, 6, 0)],
            endpoint_parse(route, &[("分段课程", "2-2147483648周,5-6周[1-2节]")]),
            "{route}"
        );
    }
}

// ══ JwQzExplicitResourceBoundaryTest ══

fn boundary_combined(nodes: &str) -> String {
    format!(
        "高节次课<br><font title='老师'>王老师</font><br><font title='教室'>A101</font><br>\
             <font title='周次(节次)'>3-4周[{nodes} 节]</font>"
    )
}

fn boundary_assert_both(expected: &[Course], block: &str) {
    let html = format!("<table id='kbtable'><tr><td>第1大节</td><td><div class='kbcontent'>{block}</div></td>{}</tr></table>",
        "<td></td>".repeat(6));
    assert_eq!(expected, gen(Variant::Base, &html), "base");
    assert_eq!(expected, gen(Variant::WithNode, &html), "withNode");
}

fn boundary_course(first: i32, last: i32) -> Course {
    course("高节次课", "A101", "王老师", 1, first, last, 3, 4, 0)
}

#[test]
fn boundary_retains_explicit_100_to_101_instead_of_physical_row() {
    boundary_assert_both(&[boundary_course(100, 101)], &boundary_combined("100-101"));
}

#[test]
fn boundary_retains_explicit_single_100() {
    boundary_assert_both(&[boundary_course(100, 100)], &boundary_combined("100"));
}

#[test]
fn boundary_keeps_discrete_99_and_101_without_filling_gap() {
    boundary_assert_both(
        &[boundary_course(99, 99), boundary_course(101, 101)],
        &boundary_combined("99,101"),
    );
}

#[test]
fn boundary_retains_space_and_split_title_forms_above_99() {
    let metadata =
        "高节次课<br><font title='老师'>王老师</font><br><font title='教室'>A101</font><br>";
    let space = format!("{metadata}<font title='周次(节次)'>3-4周 100-101节</font>");
    let split =
        format!("{metadata}<font title='周次'>3-4周</font><font title='节次'>100-101节</font>");
    boundary_assert_both(&[boundary_course(100, 101)], &space);
    boundary_assert_both(&[boundary_course(100, 101)], &split);
}

#[test]
fn boundary_retains_single_and_ranged_nodes_at_366() {
    boundary_assert_both(&[boundary_course(366, 366)], &boundary_combined("366"));
    boundary_assert_both(&[boundary_course(365, 366)], &boundary_combined("365-366"));
    boundary_assert_both(&[boundary_course(1, 366)], &boundary_combined("1-366"));
}

#[test]
fn boundary_rejects_invalid_nodes_without_falling_back_to_grid() {
    for nodes in [
        "367",
        "366-367",
        "0-1",
        "101-100",
        "1-2147483648",
        "2147483648",
    ] {
        let invalid_and_good =
            boundary_combined(nodes) + "<br>-----<br>" + &boundary_combined("5-6");
        boundary_assert_both(&[boundary_course(5, 6)], &invalid_and_good);
    }
}

#[test]
fn boundary_keeps_four_digit_packed_section_semantics() {
    boundary_assert_both(&[boundary_course(98, 99)], &boundary_combined("9899"));
    boundary_assert_both(&[boundary_course(99, 99)], &boundary_combined("9999"));
}

// ══ JwQzOccurrenceParityTest ══

fn occ_block(time: &str, name: &str) -> String {
    format!("{name}<br><font title=\"教师\">陈老师</font><br>\n<font title=\"上课地点\">理科楼305</font><br>{time}")
}

fn occ_table(content: &str, sunday_first: bool, nested: bool) -> String {
    let days = if sunday_first {
        ["日", "一", "二", "三", "四", "五", "六"]
    } else {
        ["一", "二", "三", "四", "五", "六", "日"]
    };
    let headers: String = days.iter().map(|d| format!("<th>星期{d}</th>")).collect();
    let course = format!("<div class='kbcontent'>{content}</div>");
    let cell = if nested {
        format!("<div><div>{course}</div></div>")
    } else {
        course
    };
    format!("<table id='kbtable'><tr><th>节次</th>{headers}</tr><tr><td>上午</td><td>{cell}</td>{}</tr></table>",
        "<td></td>".repeat(6))
}

fn occ_expected(day: i32, start: i32, end: i32, from: i32, to: i32, ty: i32, name: &str) -> Course {
    course(name, "理科楼305", "陈老师", day, start, end, from, to, ty)
}

fn occ_assert_routes(html: &str, expected: &[Course]) {
    assert_eq!(expected, gen(Variant::Base, html), "base");
    assert_eq!(expected, gen(Variant::WithNode, html), "with node");
    for ty in ["qz", "qz_with_node"] {
        assert_eq!(expected, select_best(html, Some(ty)).0, "declared {ty}");
    }
    assert_eq!(expected, select_best(html, None).0, "automatic");
}

#[test]
fn occ_sunday_first_grid_excludes_td_rail() {
    let html = occ_table(
        &occ_block("<font title='周次(节次)'>2-8(周)[5-6节]</font>", "离散数学"),
        true,
        false,
    );
    occ_assert_routes(&html, &[occ_expected(7, 5, 6, 2, 8, 0, "离散数学")]);
}

#[test]
fn occ_independent_fields_decode_packed_sections() {
    let html = occ_table(
        &occ_block(
            "<span title='周次'>2-8周</span><br><span title='节次'>0102节</span>",
            "离散数学",
        ),
        false,
        false,
    );
    occ_assert_routes(&html, &[occ_expected(1, 1, 2, 2, 8, 0, "离散数学")]);
}

#[test]
fn occ_local_parity_does_not_leak_into_later_individual_week() {
    let html = occ_table(
        &occ_block(
            "<font title='周次(节次)'>1-5(单),8(周)[5-6节]</font>",
            "离散数学",
        ),
        false,
        false,
    );
    occ_assert_routes(
        &html,
        &[
            occ_expected(1, 5, 6, 1, 5, 1, "离散数学"),
            occ_expected(1, 5, 6, 8, 8, 0, "离散数学"),
        ],
    );
}

#[test]
fn occ_all_documented_week_separators_preserve_holes() {
    let html = occ_table(
        &occ_block(
            "<font title='周次(节次)'>2、4，6\\8(周) [5-6节]</font>",
            "离散数学",
        ),
        false,
        false,
    );
    let expected: Vec<Course> = [2, 4, 6, 8]
        .iter()
        .map(|w| occ_expected(1, 5, 6, *w, *w, 0, "离散数学"))
        .collect();
    occ_assert_routes(&html, &expected);
}

#[test]
fn occ_wrapper_divs_no_duplicate_and_separator_retains_next_name() {
    let first = occ_block("<font title='周次(节次)'>2-8(周)[5-6节]</font>", "离散数学");
    let second = occ_block(
        "<font title='周次(节次)'>10-12(周)[9-10节]</font>",
        "实验课",
    );
    let html = occ_table(&format!("{first}<br>-----{second}"), false, true);
    occ_assert_routes(
        &html,
        &[
            occ_expected(1, 5, 6, 2, 8, 0, "离散数学"),
            occ_expected(1, 9, 10, 10, 12, 0, "实验课"),
        ],
    );
}

#[test]
fn occ_adjacent_courses_without_dashes_keep_separate_metadata() {
    let first = occ_block("<font title='周次(节次)'>2-8(周)[5-6节]</font>", "离散数学");
    let second = occ_block(
        "<font title='周次(节次)'>10-12(周)[9-10节]</font>",
        "实验课",
    );
    let html = occ_table(&format!("{first}<br>{second}"), false, false);
    occ_assert_routes(
        &html,
        &[
            occ_expected(1, 5, 6, 2, 8, 0, "离散数学"),
            occ_expected(1, 9, 10, 10, 12, 0, "实验课"),
        ],
    );
}

#[test]
fn occ_enrollment_field_second_line_carries_schedule() {
    let html = occ_table(
        &occ_block(
            "<font title='选课人数'>40<br>2-8(周)[5-6节]</font>",
            "离散数学",
        ),
        false,
        false,
    );
    occ_assert_routes(&html, &[occ_expected(1, 5, 6, 2, 8, 0, "离散数学")]);
}

#[test]
fn occ_missing_or_malformed_weeks_never_manufacture_week_one() {
    for time in [
        "",
        "<font title='周次(节次)'>待定[5-6节]</font>",
        "<font title='周次(节次)'>8-2(周)[5-6节]</font>",
    ] {
        let html = occ_table(&occ_block(time, "离散数学"), false, false);
        assert!(gen(Variant::Base, &html).is_empty(), "{time}");
        assert!(gen(Variant::WithNode, &html).is_empty(), "{time}");
        assert!(
            select_best(&html, None).0.is_empty(),
            "{time} 自动不得落入其它族"
        );
    }
}

#[test]
fn occ_invalid_explicit_sections_do_not_become_grid_row() {
    for node in ["0-2", "6-5", "待定"] {
        let html = occ_table(
            &occ_block(
                &format!("<font title='周次(节次)'>2-8(周)[{node} 节]</font>"),
                "离散数学",
            ),
            false,
            false,
        );
        assert!(gen(Variant::Base, &html).is_empty(), "{node}");
        assert!(gen(Variant::WithNode, &html).is_empty(), "{node}");
        assert!(
            select_best(&html, None).0.is_empty(),
            "{node} 自动不得落入其它族"
        );
    }
}

#[test]
fn occ_br_names_html_decoded_and_empty_rows_keep_positions() {
    let html = occ_table(
        &occ_block(
            "<font title='周次(节次)'>2-8(周)</font>",
            "<b>信号 &amp; 系统</b>",
        ),
        false,
        false,
    )
    .replace(
        "<tr><td>上午",
        &format!("<tr>{}</tr><tr><td>上午", "<td></td>".repeat(7)),
    );
    let result = vec![occ_expected(1, 3, 4, 2, 8, 0, "信号 & 系统")];
    assert_eq!(result, gen(Variant::Br, &html));
    assert_eq!(result, gen(Variant::Base, &html));
}

// ══ JwQzRoundTwoModernTest ══

fn tooltip(time: &str, name: &str) -> String {
    format!(
        "<li class='qz-toolitiplists'><div class='qz-tooltipContent-title'>{name}</div>\
             <div class='qz-tooltipContent-detailitem'>老师：陈老师</div>\
             <div class='qz-tooltipContent-detailitem'>地点：理科楼305</div>\
             <div class='qz-tooltipContent-detailitem'>时间：{time}</div></li>"
    )
}

fn modern2024(content: &str) -> String {
    format!("<table><tr><td>上午</td><td name='kbDataTd'></td><td name='kbDataTd'><ul>{content}</ul></td>{}</tr></table>",
        "<td name='kbDataTd'></td>".repeat(5))
}

fn modern_course(
    day: i32,
    start: i32,
    end: i32,
    from: i32,
    to: i32,
    ty: i32,
    name: &str,
) -> Course {
    course(name, "理科楼305", "陈老师", day, start, end, from, to, ty)
}

#[test]
fn modern_2024_tooltip_retains_local_parity_and_isolated_week() {
    let html = modern2024(&tooltip("1-5单周,8周[3-4节]", "离散数学"));
    assert_eq!(
        vec![
            modern_course(2, 3, 4, 1, 5, 1, "离散数学"),
            modern_course(2, 3, 4, 8, 8, 0, "离散数学"),
        ],
        gen(Variant::Base, &html)
    );
}

#[test]
fn modern_2024_declared_route_matches_generic_family() {
    let html = modern2024(&tooltip("1-5单周,8周[3-4节]", "离散数学"));
    assert_eq!(
        vec![
            modern_course(2, 3, 4, 1, 5, 1, "离散数学"),
            modern_course(2, 3, 4, 8, 8, 0, "离散数学"),
        ],
        select_best(&html, Some("qz_2024")).0
    );
}

#[test]
fn modern_2024_multiple_tooltips_retain_distinct_metadata() {
    let html =
        modern2024(&(tooltip("1-5单周[3-4节]", "离散数学") + &tooltip("2-6双周[7-8节]", "实验课")));
    assert_eq!(
        vec![
            modern_course(2, 3, 4, 1, 5, 1, "离散数学"),
            modern_course(2, 7, 8, 2, 6, 2, "实验课"),
        ],
        gen(Variant::Base, &html)
    );
}

fn modern2017(sunday_first: bool) -> String {
    let days = if sunday_first {
        ["日", "一", "二", "三", "四", "五", "六"]
    } else {
        ["一", "二", "三", "四", "五", "六", "日"]
    };
    let headers: String = days
        .iter()
        .map(|d| format!("<th><div>星期{d}</div></th>"))
        .collect();
    let content = "<div><div>离散数学</div><div>陈老师</div><div>课程属性</div><div>1-5周(单)</div><div>理科楼305</div></div>";
    let empty_row = format!(
        "<tr>{}</tr>",
        "<td><div class='cell' style='text-align: center;'></div></td>".repeat(7)
    );
    let course_row = format!(
        "<tr><td><div class='cell' style='text-align: center;'>{content}</div></td>{}</tr>",
        "<td><div class='cell' style='text-align: center;'></div></td>".repeat(6)
    );
    format!("<table class='el-table__header'><tr><th>节次</th>{headers}</tr></table>\
             <table class='el-table__body'><tbody>{empty_row}{empty_row}{course_row}</tbody></table>")
}

#[test]
fn modern_2017_sunday_first_final_row_retains_three_periods() {
    assert_eq!(
        vec![modern_course(7, 5, 7, 1, 5, 1, "离散数学")],
        gen(Variant::Base, &modern2017(true))
    );
}

#[test]
fn modern_2017_monday_first_final_row_keeps_monday() {
    assert_eq!(
        vec![modern_course(1, 5, 7, 1, 5, 1, "离散数学")],
        gen(Variant::Base, &modern2017(false))
    );
}

#[test]
fn modern_2017_slash_layout_keeps_room_explicit_periods_and_weeks() {
    let html = modern2017(true).replace("1-5周(单)", "理科楼305/3-4节/1-5周(单)");
    assert_eq!(
        vec![modern_course(7, 3, 4, 1, 5, 1, "离散数学")],
        gen(Variant::Base, &html)
    );
}

#[test]
fn modern_families_claim_strong_confidence_and_marker() {
    for (html, marker) in [
        (
            modern2024(&tooltip("1-5单周[3-4节]", "离散数学")),
            "qz-2024-tooltip",
        ),
        (modern2017(true), "qz-2017-element-table"),
    ] {
        assert_eq!(100, qz::confidence(Variant::Base, &html));
        assert!(
            qz::matched_features(Variant::Base, &html).contains(&marker.to_string()),
            "{marker}"
        );
    }
}

#[test]
fn modern_2024_missing_explicit_periods_cannot_manufacture_row_schedule() {
    let html = modern2024(&tooltip("1-5周", "离散数学"));
    assert!(select_best(&html, Some("qz")).0.is_empty());
}

// ══ JwQzRoundTwoSchoolTest(USTB/FSPT) ══

fn school_table(content: &str) -> String {
    format!(
        "<table id='kbtable'><tr><th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th>\
             <th>星期五</th><th>星期六</th><th>星期日</th></tr>\
             <tr><td><div><div class='kbcontent'>{content}</div></div></td>{}</tr></table>",
        "<td></td>".repeat(6)
    )
}

#[test]
fn ustb_room_field_separates_weeks_and_preserves_adjacent_records() {
    let html = school_table("离散数学<br><font title='老师'>陈老师</font><br>\
        <font title='教室'>理科楼305&nbsp;&nbsp;1-5单周</font><br><font title='节次'>1-2节</font><br>\
        实验课<br><font title='老师'>李老师</font><br>\
        <font title='教室'>实验楼201&nbsp;&nbsp;8周</font><br><font title='节次'>1-2节</font>");
    assert_eq!(
        vec![
            course("离散数学", "理科楼305", "陈老师", 1, 1, 2, 1, 5, 1),
            course("实验课", "实验楼201", "李老师", 1, 1, 2, 8, 8, 0),
        ],
        select_best(&html, Some("qz_ustb")).0
    );
}

#[test]
fn fspt_provides_all_twelve_source_periods() {
    let expected: Vec<(i32, String, String)> = [
        "08:40-09:20",
        "09:25-10:05",
        "10:25-11:05",
        "11:10-11:50",
        "14:00-14:40",
        "14:45-15:25",
        "15:45-16:25",
        "16:30-17:10",
        "19:00-19:40",
        "19:45-20:25",
        "20:35-21:15",
        "21:20-22:00",
    ]
    .iter()
    .enumerate()
    .map(|(i, v)| {
        let (a, b) = v.split_once('-').unwrap();
        (i as i32 + 1, a.to_string(), b.to_string())
    })
    .collect();
    assert_eq!(
        expected,
        sleepy_jw::periods::resolve("", Some("qz_fspt"), "佛山职业技术学院", &[])
    );
}

#[test]
fn ustb_room_name_spaces_are_not_week_delimiter() {
    let html = school_table("离散数学<br><font title='老师'>陈老师</font><br>\
        <font title='上课地点'>[教学区]</font><br>\
        <font title='教室'>理科楼 305&nbsp;&nbsp;1-5单周</font><br><font title='节次'>9-10节</font>");
    assert_eq!(
        vec![course(
            "离散数学",
            "教学区理科楼 305",
            "陈老师",
            1,
            1,
            2,
            1,
            5,
            1
        )],
        select_best(&html, Some("qz_ustb")).0
    );
}

#[test]
fn fspt_uses_source_row_map_even_when_section_label_disagrees() {
    let html = school_table(
        "离散数学<br><font title='老师'>陈老师</font><br><font title='教室'>理科楼305</font><br>\
        <font title='周次(节次)'>1-5(单),8(周)[9-10节]</font>",
    );
    assert_eq!(
        vec![
            course("离散数学", "理科楼305", "陈老师", 1, 1, 2, 1, 5, 1),
            course("离散数学", "理科楼305", "陈老师", 1, 1, 2, 8, 8, 0),
        ],
        select_best(&html, Some("qz_fspt")).0
    );
}

#[test]
fn fspt_retains_captured_source_period_override() {
    let captured = vec![(1, "09:00".to_string(), "09:45".to_string())];
    assert_eq!(
        captured,
        sleepy_jw::periods::resolve("", Some("qz_fspt"), "佛山职业技术学院", &captured)
    );
}

// ══ JwQzSchoolRowMappingTest ══

fn school_maps() -> Vec<(&'static str, Vec<(i32, i32)>)> {
    vec![
        (
            "qz_single_node",
            vec![
                (1, 1),
                (2, 2),
                (3, 3),
                (4, 4),
                (5, 5),
                (6, 6),
                (7, 7),
                (8, 8),
            ],
        ),
        (
            "qz_njust",
            vec![(1, 3), (4, 5), (6, 7), (8, 10), (11, 13), (11, 12)],
        ),
        (
            "qz_wit",
            vec![(1, 2), (3, 4), (6, 7), (8, 9), (10, 12), (11, 12)],
        ),
        (
            "qz_ecust",
            vec![
                (1, 2),
                (3, 4),
                (4, 4),
                (5, 6),
                (7, 8),
                (8, 8),
                (9, 10),
                (11, 12),
                (17, 18),
            ],
        ),
        (
            "qz_ahut",
            vec![(1, 2), (3, 4), (5, 6), (7, 8), (9, 11), (12, 12), (13, 14)],
        ),
        (
            "qz_bjfu",
            vec![
                (1, 2),
                (3, 4),
                (5, 5),
                (6, 7),
                (8, 9),
                (10, 11),
                (12, 12),
                (15, 16),
            ],
        ),
    ]
}

fn school_page(ty: &str, rows: usize, explicit: bool) -> String {
    let css = if ty == "qz_wit" || ty == "qz_ahut" {
        "kbcontent1"
    } else {
        "kbcontent"
    };
    let body: String = (1..=rows)
        .map(|row| {
            format!(
                "<tr><th>第{row}大节</th><td><div class='{css}'>课程{row}<br>\
         <font title='老师'>教师{row}</font><br><font title='教室'>教室{row}</font><br>\
         <font title='周次(节次)'>2-10(双周){}</font></div></td>{}</tr>",
                if explicit { "[13-14节]" } else { "" },
                "<td></td>".repeat(6)
            )
        })
        .collect();
    format!("<table id='kbtable'>{body}</table>")
}

#[test]
fn school_maps_preserve_every_documented_row_and_fallback() {
    for (ty, nodes) in school_maps() {
        let html = school_page(ty, nodes.len(), false);
        let expected: Vec<Course> = nodes
            .iter()
            .enumerate()
            .map(|(i, &(a, b))| {
                let n = i as i32 + 1;
                course(
                    &format!("课程{n}"),
                    &format!("教室{n}"),
                    &format!("教师{n}"),
                    1,
                    a,
                    b,
                    2,
                    10,
                    2,
                )
            })
            .collect();
        assert_eq!(expected, parser_for(ty, &html).unwrap().courses, "{ty}");
        assert_eq!(expected, select_best(&html, Some(ty)).0, "declared {ty}");
    }
}

#[test]
fn explicit_sections_override_each_school_row_map() {
    for (ty, _) in school_maps() {
        let html = school_page(ty, 1, true);
        assert_eq!(
            vec![course("课程1", "教室1", "教师1", 1, 13, 14, 2, 10, 2)],
            select_best(&html, Some(ty)).0,
            "{ty}"
        );
    }
}

#[test]
fn school_row_maps_never_participate_in_automatic_guessing() {
    let html = school_page("qz_njust", 1, false);
    let types = sleepy_jw::registry::candidate_types();
    for (ty, _) in school_maps() {
        assert!(!types.contains(&ty), "{ty} 禁入自动候选");
    }
    let _ = html;
}

#[test]
fn school_catalog_selects_declared_row_convention() {
    let schools =
        sleepy_jw::catalog::parse_schools_json(include_str!("../assets/schools.json")).unwrap();
    for (name, ty) in [
        ("安徽工业大学", "qz_ahut"),
        ("北京林业大学", "qz_bjfu"),
        ("华东理工大学", "qz_ecust"),
        ("南京农业大学", "qz_single_node"),
        ("南京理工大学", "qz_njust"),
        ("青岛农业大学", "qz_bjfu"),
        ("西南医科大学", "qz_single_node"),
    ] {
        let school = schools
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("{name}"));
        assert_eq!(Some(ty.to_string()), school.ty, "{name}");
        assert!(school.can_import(), "{name}");
    }
}

#[test]
fn timetable_container_with_row_layout_retains_school_convention() {
    for (ty, nodes) in school_maps() {
        let html = school_page(ty, nodes.len(), false).replace("id='kbtable'", "id='timetable'");
        let expected: Vec<Course> = nodes
            .iter()
            .enumerate()
            .map(|(i, &(a, b))| {
                let n = i as i32 + 1;
                course(
                    &format!("课程{n}"),
                    &format!("教室{n}"),
                    &format!("教师{n}"),
                    1,
                    a,
                    b,
                    2,
                    10,
                    2,
                )
            })
            .collect();
        assert_eq!(expected, select_best(&html, Some(ty)).0, "{ty}");
    }
}

// ══ JwNnnuImportTest ══

#[test]
fn nnnu_complete_captured_timetable_preserves_every_course() {
    let html = fixture("jw/qz/nnnu_timetable.html");
    let courses = parser_for("qz", &html).unwrap().courses;
    let expected: std::collections::BTreeSet<String> = [
        "课程1|1|1|2|10|16",
        "课程1|4|3|4|2|9",
        "课程10|4|6|7|12|17",
        "课程10|4|6|7|2|11",
        "课程11|5|6|7|12|13",
        "课程11|5|6|7|5|11",
        "课程12|3|8|9|2|3",
        "课程13|4|8|9|2|16",
        "课程14|5|8|9|2|16",
        "课程15|1|10|11|13|13",
        "课程15|2|10|11|13|13",
        "课程2|1|1|4|17|17",
        "课程2|1|6|9|17|17",
        "课程3|2|1|2|17|17",
        "课程3|2|1|2|2|5",
        "课程3|2|1|2|7|16",
        "课程4|3|1|2|3|17",
        "课程4|6|1|2|17|17",
        "课程5|3|3|4|10|16",
        "课程5|4|1|2|2|9",
        "课程6|4|1|4|10|17",
        "课程7|2|3|5|2|17",
        "课程7|5|1|2|2|17",
        "课程8|1|3|3|16|16",
        "课程8|1|3|5|3|8",
        "课程8|1|3|5|11|15",
        "课程8|3|6|8|7|7",
        "课程8|4|10|12|11|11",
        "课程9|1|6|7|3|3",
        "课程9|1|6|7|6|7",
        "课程9|2|6|7|8|8",
        "课程9|3|6|7|2|4",
        "课程9|3|6|7|6|6",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let actual: std::collections::BTreeSet<String> = courses
        .iter()
        .map(|c| {
            format!(
                "{}|{}|{}|{}|{}|{}",
                c.name, c.day, c.start_node, c.end_node, c.start_week, c.end_week
            )
        })
        .collect();
    assert_eq!(expected, actual);
    assert_eq!(33, courses.len());
    let mut names: Vec<&str> = courses.iter().map(|c| c.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(15, names.len());
    assert!(courses
        .iter()
        .all(|c| c.teacher.starts_with("教师") && c.room.starts_with("教室")));
    assert!(courses.iter().all(|c| c.course_type == 0));
}

#[test]
fn nnnu_automatic_detection_agrees_with_declared_qz() {
    let html = fixture("jw/qz/nnnu_timetable.html");
    let expected = qz::generate(Variant::Base, &html).unwrap();
    assert!(qz::confidence(Variant::Base, &html) >= 80);
    assert!(qz::matched_features(Variant::Base, &html).contains(&"id=timetable".to_string()));
    let auto: std::collections::BTreeSet<String> = select_best(&html, None)
        .0
        .iter()
        .map(|c| {
            format!(
                "{}|{}|{}|{}|{}|{}",
                c.name, c.day, c.start_node, c.end_node, c.start_week, c.end_week
            )
        })
        .collect();
    let exp: std::collections::BTreeSet<String> = expected
        .iter()
        .map(|c| {
            format!(
                "{}|{}|{}|{}|{}|{}",
                c.name, c.day, c.start_node, c.end_node, c.start_week, c.end_week
            )
        })
        .collect();
    assert_eq!(exp, auto);
}

// ══ 九字段 oracle 夹具子集: qz-base-crazy(JwQzCrazyParser) ══

#[test]
fn crazy_normal_grid_oracle() {
    let html = fixture("jw_fixtures/qz-base-crazy/normal_grid.html");
    let courses = gen(Variant::Crazy, &html);
    assert_expected(
        "jw_fixtures/qz-base-crazy/normal_grid.expected.json",
        &courses,
    );
}

#[test]
fn crazy_normal_grid_no_header_oracle() {
    let html = fixture("jw_fixtures/qz-base-crazy/normal_grid_no_header.html");
    let courses = gen(Variant::Crazy, &html);
    assert_expected(
        "jw_fixtures/qz-base-crazy/normal_grid_no_header.expected.json",
        &courses,
    );
}

#[test]
fn crazy_edge_teacher_attr_oracle() {
    let html = fixture("jw_fixtures/qz-base-crazy/edge_teacher_attr.html");
    let courses = gen(Variant::Crazy, &html);
    assert_expected(
        "jw_fixtures/qz-base-crazy/edge_teacher_attr.expected.json",
        &courses,
    );
}

#[test]
fn crazy_edge_comma_weeks_oracle() {
    let html = fixture("jw_fixtures/qz-base-crazy/edge_comma_weeks.html");
    let courses = gen(Variant::Crazy, &html);
    assert_expected(
        "jw_fixtures/qz-base-crazy/edge_comma_weeks.expected.json",
        &courses,
    );
}

#[test]
fn crazy_display_none_not_filtered_baseline_defect_preserved() {
    // 基线 JwQzParser 不滤 display:none(与 old_qz/hnust 不同) — oracle 3 门含隐藏课。
    let html = fixture("jw_fixtures/qz-base-crazy/edge_display_none.html");
    let courses = gen(Variant::Crazy, &html);
    assert_expected(
        "jw_fixtures/qz-base-crazy/edge_display_none.expected.json",
        &courses,
    );
    assert!(courses.iter().any(|c| c.name == "隐藏的旧课程"));
}

#[test]
fn crazy_empty_kbtable_oracle() {
    let html = fixture("jw_fixtures/qz-base-crazy/empty_kbtable.html");
    assert_eq!(0, gen(Variant::Crazy, &html).len());
}

#[test]
fn crazy_missing_kbtable_marker() {
    for name in ["missing_kbtable", "no_kbtable_login"] {
        let html = fixture(&format!("jw_fixtures/qz-base-crazy/{name}.html"));
        let err = qz::generate(Variant::Crazy, &html).unwrap_err();
        assert_eq!(
            Some("NO_TABLE_CONTAINER_MARKER"),
            err.exception.as_deref(),
            "{name}"
        );
    }
}

// ══ 九字段 oracle 夹具子集: qz-br-withnode ══

#[test]
fn br_withnode_fixture_oracle_normal() {
    let html = fixture("jw_fixtures/qz-br-withnode/timetable_qzbr_normal.html");
    let courses = gen(Variant::Br, &html);
    assert_expected(
        "jw_fixtures/qz-br-withnode/timetable_qzbr_normal.expected.json",
        &courses,
    );
}

#[test]
fn br_withnode_fixture_oracle_space() {
    let html = fixture("jw_fixtures/qz-br-withnode/timetable_qzbr_withnode_space.html");
    let courses = gen(Variant::WithNode, &html);
    assert_expected(
        "jw_fixtures/qz-br-withnode/timetable_qzbr_withnode_space.expected.json",
        &courses,
    );
}

#[test]
fn br_withnode_fixture_oracle_split_title() {
    let html = fixture("jw_fixtures/qz-br-withnode/timetable_qzbr_withnode_split_title.html");
    let courses = gen(Variant::WithNode, &html);
    assert_expected(
        "jw_fixtures/qz-br-withnode/timetable_qzbr_withnode_split_title.expected.json",
        &courses,
    );
}

// ══ registry 接线守卫 ══

#[test]
fn registry_qz_keys_wired_with_diag_names() {
    let html = MOCK_QZ_HTML;
    for ty in ["qz", "qz_2017", "qz_2024", "qz_br", "qz_with_node"] {
        let out = run_factory(ty, html);
        assert!(!out.courses.is_empty(), "{ty} 应接线真解析");
        assert!(out.confidence > 0, "{ty}");
    }
    let err_html = "<html><body>none</body></html>";
    let out = run_factory("qz", err_html);
    assert!(out.courses.is_empty());
    assert_eq!(Some("NO_TABLE_CONTAINER_MARKER"), out.exception.as_deref());
}

#[test]
fn registry_school_variant_features_declared_row_map() {
    let html = school_page("qz_njust", 1, false);
    let out = run_factory("qz_njust", &html);
    assert!(out
        .matched_features
        .contains(&"declared-row-map=qz_njust".to_string()));
    let br = run_factory("qz_br", MOCK_QZ_HTML);
    assert!(br.matched_features.contains(&"br-not-font".to_string()));
}

#[test]
fn registry_with_node_features_space_and_split() {
    let space = occ_table(
        &occ_block("<font title='周次(节次)'>3-4周 100-101节</font>", "课"),
        false,
        false,
    );
    let feats = run_factory("qz_with_node", &space).matched_features;
    assert!(feats.contains(&"title=周次(节次)空格".to_string()));
    let split = occ_table(
        &occ_block(
            "<font title='周次'>3-4周</font><font title='节次'>100-101节</font>",
            "课",
        ),
        false,
        false,
    );
    let feats = run_factory("qz_with_node", &split).matched_features;
    assert!(feats.contains(&"title=周次独立".to_string()));
    assert!(feats.contains(&"title=节次独立".to_string()));
}
