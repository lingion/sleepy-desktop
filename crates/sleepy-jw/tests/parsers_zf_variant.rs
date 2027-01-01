//! JwZfRoundTwoVariantTest(6 例, b356e2349)直译: table_tb 嵌套五段 p →
//! qz convert 接缝; table1 纯位置 p 补 title → zf_new 接缝; Table6/table6
//! 重写产物归 jw-4 老正方消费(本批接缝空出口记档)。
//! 基线前两例走 JwOldZfParser 主链经 zf_variant 重写; 桌面端老正方未接线,
//! 锁 zf_variant::parse 的等价出口, Table6 例按接缝记档。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::old_zf;
use sleepy_jw::parsers::zf_variant;
use sleepy_jw::registry::{run_factory, select_best_with, ParserOutput};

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

fn typed(mut course: Course, ty: i32) -> Course {
    course.course_type = ty;
    course
}

#[test]
fn generic_zf_replays_the_table_tb_branch_without_weekday_header() {
    let html = r#"
        <table id='table_tb'><tr><td id='td_4-5' rowspan='3'><table><tr><td>
        <p>离散数学</p><p>课程属性</p><p>理科楼305</p><p>陈老师</p><p>1-5周(单),8周</p>
        </td></tr></table></td></tr></table>
    "#;
    assert_eq!(
        vec![
            typed(jc("离散数学", "理科楼305", "陈老师", 4, 5, 7, 1, 5), 1),
            jc("离散数学", "理科楼305", "陈老师", 4, 5, 7, 8, 8)
        ],
        zf_variant::parse(html).expect("table_tb")
    );
}

fn nested_cell(coordinates: &str, span: &str) -> String {
    format!(
        r#"<td id='{coordinates}' rowspan='{span}'><table><tr><td>
        <p>离散数学</p><p>课程属性</p><p>理科楼305</p><p>陈老师</p><p>1-5周</p>
        </td></tr></table></td>"#
    )
}

#[test]
fn nested_coordinate_overflow_aborts_candidate_without_partial_courses_or_fallback() {
    // Android JwZfVariantHtml.kt:73-76 的坐标节次用 toInt, rowspan 用 toIntOrNull。
    // 前者溢出必须终止当前候选, JwOldZfParser.kt:35 不捕获也不回退 Table1。
    let good = nested_cell("td_4-5", "3");
    let fallback = r#"<table id='Table1'><tr><td>第1节</td><td><a>备用课<br>周一第1节{第1-8周}<br>李老师<br>A101</a></td></tr></table>"#;
    for coordinate in ["2147483648", "999999999999999999999999"] {
        let bad = nested_cell(&format!("td_2-{coordinate}"), "1");
        for cells in [format!("{good}{bad}"), format!("{bad}{good}"), bad] {
            let html = format!("<table id='table_tb'><tr>{cells}</tr></table>{fallback}");
            let exception = format!("NumberFormatException: For input string: \"{coordinate}\"");
            assert_eq!(zf_variant::parse_result(&html), Err(exception.clone()));
            assert_eq!(old_zf::generate_result(&html, 0), Err(exception.clone()));
            let output = run_factory("zf", &html);
            assert_eq!(output.courses.len(), 0, "{coordinate}");
            assert_eq!(output.exception, Some(exception));
        }
    }
}

#[test]
fn nested_coordinate_failure_keeps_another_candidate_eligible() {
    let html = format!(
        "<table id='table_tb'><tr>{}{}</tr></table>\
        <table id='Table1'><tr><td>第3节</td><td>备选课程 {{第2-8周}} 王老师 C303</td></tr></table>",
        nested_cell("td_4-5", "3"),
        nested_cell("td_2-2147483648", "1"),
    );
    let (best, attempts) = select_best_with(&html, Some("zf"), |ty, source| match ty {
        "zf" | "zf_1" => run_factory(ty, source),
        _ => ParserOutput::default(),
    });
    assert_eq!(best, vec![jc("备选课程", "C303", "王老师", 1, 3, 3, 2, 8)]);
    let failed = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("zf"))
        .unwrap();
    assert_eq!(failed.course_count, 0);
    assert_eq!(
        failed.exception.as_deref(),
        Some("NumberFormatException: For input string: \"2147483648\"")
    );
    let other = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("zf_1"))
        .unwrap();
    assert_eq!(other.course_count, 1);
    assert_eq!(other.exception, None);
}

#[test]
fn nested_nonthrowing_invalid_fields_keep_the_valid_course() {
    let good = nested_cell("td_4-5", "3");
    for (coordinates, span) in [
        ("td_8-1", "1"),
        ("td_2-invalid", "1"),
        ("td_2-0", "1"),
        ("td_2-1", "invalid"),
        ("td_2-1", "2147483648"),
        ("td_2-1", "0"),
        ("td_2-2147483647", "1"),
        ("td_2-2147483647", "3"),
    ] {
        let html = format!(
            "<table id='table_tb'><tr>{good}{}</tr></table>",
            nested_cell(coordinates, span),
        );
        let output = run_factory("zf", &html);
        assert_eq!(
            output.courses,
            vec![jc("离散数学", "理科楼305", "陈老师", 4, 5, 7, 1, 5)],
            "{coordinates}/{span}"
        );
        assert_eq!(output.exception, None, "{coordinates}/{span}");
    }
}

#[test]
fn generic_zf_replays_positional_p_fields() {
    let html = r#"
        <table id='table1'><tr><td id='3-1' rowspan='2'><div><span class='title'>离散数学</span>
        <p>(1-2,5-6节)1-5周(单)</p><p>理科楼305</p><p>陈老师</p>
        </div></td></tr></table>
    "#;
    assert_eq!(
        vec![
            typed(jc("离散数学", "理科楼305", "陈老师", 3, 1, 2, 1, 5), 1),
            typed(jc("离散数学", "理科楼305", "陈老师", 3, 5, 6, 1, 5), 1)
        ],
        zf_variant::parse(html).expect("table1")
    );
}

// jw-4 接缝已消费: Table6 重写后交 JwOldZfParser 正式链, 锁全字段输出
// (JwZfRoundTwoVariantTest: class table six teacher distinct from room)。
#[test]
fn class_table_six_routes_to_old_zf_seam() {
    let html = r#"
        <table id='Table6'><tr><td>第1节</td><td rowspan='2'>
        <a href='#'>离散数学<br>1-5单(1-2节)<br>陈老师<br>理科楼305</a>
        </td></tr></table>
    "#;
    let expected = vec![typed(
        jc("离散数学", "理科楼305", "陈老师", 1, 1, 2, 1, 5),
        1,
    )];
    assert_eq!(expected, zf_variant::parse_class(html));
    assert_eq!(Some(expected), zf_variant::parse(html));
}
