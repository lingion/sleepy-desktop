//! suda 族: JwWakeUpCompatParserTest suda 2 / JwSudaOccurrenceTest 2 /
//! JwCompatSudaNodeBoundsTest 7。基线 b356e2349;
//! JwSudaParser(JwWakeUpCompatParsers.kt L1393)的 sleepy-jw 接缝,
//! 解析本体 = core compat::suda(单点), generate 空则回退父类 markers 链。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::suda::{confidence, generate, matched_features};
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
    ty: i32,
) -> Course {
    let mut c = Course::new(name, room, teacher, day, sn, en, from, to);
    c.course_type = ty;
    c
}

// ─── JwWakeUpCompatParserTest ────────────────────────────

#[test]
fn suda_grid_rows_use_course_teacher_labels() {
    let source = r#"<html><body><table id="MainWork_DataGrid1">
      <tr align="center"><td>星期一</td><td>星期二</td></tr>
      <tr><td>高等数学<br>课程:高等数学<br>(博远楼-101)<br>第1-16周<br>主讲教师:张老师</td><td>&nbsp;</td></tr>
      <tr><td>&nbsp;</td><td>大学英语<br>课程:大学英语<br>(博远楼-202)<br>第1-16周双<br>主讲教师:刘老师</td></tr>
      </table></body></html>"#;
    let courses = generate(source);
    assert!(!courses.is_empty());
    assert_eq!("高等数学", courses[0].name);
    assert_eq!(1, courses[0].day);
    assert_eq!(1, courses[0].start_week);
    assert_eq!(16, courses[0].end_week);
    assert_eq!("张老师", courses[0].teacher);
    assert_eq!("博远楼-101", courses[0].room);
    assert_eq!(2, courses[1].day);
    assert_eq!(2, courses[1].course_type);
}

#[test]
fn suda_rowspan_cell_extends_end_node() {
    // WakeUp dex L00e9 rowspan 折叠: 连堂课单元格占 2 节。
    let source = r#"<html><body><table id="MainWork_DataGrid1">
      <tr align="center"><td>星期一</td><td>星期二</td></tr>
      <tr><td>高等数学<br>课程:高等数学<br>(博远楼-101)<br>第1-16周<br>主讲教师:张老师</td><td rowspan="2">数据结构<br>课程:数据结构<br>(教2-301)<br>第1-16周<br>主讲教师:钱老师</td></tr>
      <tr><td>&nbsp;</td></tr>
      </table></body></html>"#;
    let courses = generate(source);
    assert!(!courses.is_empty());
    let ds = courses.iter().find(|c| c.name == "数据结构").unwrap();
    assert_eq!(2, ds.day);
    assert_eq!(1, ds.start_node);
    assert_eq!(2, ds.end_node);
}

// ─── JwSudaOccurrenceTest ────────────────────────────────

#[test]
fn suda_row_spans_and_centered_gutter_do_not_move_later_weekday_columns() {
    let source = r#"<table id="MainWork_DataGrid1">
      <tr align="center"><td>节次</td><td>星期一</td><td>星期二</td></tr>
      <tr><td align="center">第1节</td>
        <td rowspan="2">课程:数学<br>(A101)<br>第1-8周<br>主讲教师:张老师</td><td></td></tr>
      <tr><td align="center">第2节</td>
        <td>课程:物理<br>(B202)<br>第2-10周双<br>主讲教师:李老师</td></tr>
    </table>"#;
    let expected = vec![
        course("数学", "A101", "张老师", 1, 1, 2, 1, 8, 0),
        course("物理", "B202", "李老师", 2, 2, 2, 2, 10, 2),
    ];
    assert_eq!(expected, generate(source));
    assert_eq!(expected, parser_for("suda_post", source).unwrap().courses);
    assert_eq!(expected, select_best(source, Some("suda_post")).0);
}

#[test]
fn suda_separates_multiple_courses_in_same_cell_and_never_invents_weeks() {
    let source = r#"<table id="DataGrid1"><tr align="center"><td>星期一</td></tr><tr><td>
      课程:课程甲<br>(A101)<br>第1-7周单<br>主讲教师:甲老师<br><br>
      课程:课程乙<br>(B202)<br>第2-8周双<br>主讲教师:乙老师<br><br>
      课程:无周次课程<br>(C303)<br>主讲教师:丙老师
    </td></tr></table>"#;
    assert_eq!(
        vec![
            course("课程甲", "A101", "甲老师", 1, 1, 1, 1, 7, 1),
            course("课程乙", "B202", "乙老师", 1, 1, 1, 2, 8, 2),
        ],
        generate(source)
    );
}

// ─── JwCompatSudaNodeBoundsTest ──────────────────────────

fn bounds_course(name: &str) -> String {
    format!("课程:{name}<br>(C303)<br>第1-7周单<br>主讲教师:赵老师")
}

fn bounds_table(rows: &str) -> String {
    format!("<table id='DataGrid1'><tr align='center'><td>星期一</td></tr>{rows}</table>")
}

fn bounds_expected(first: i32, last: i32, day: i32, name: &str) -> Vec<Course> {
    vec![course(name, "C303", "赵老师", day, first, last, 1, 7, 1)]
}

#[test]
fn rowspan_retains_thirty_first_section() {
    let source = bounds_table(&format!(
        "<tr><td rowspan='31'>{}</td></tr>",
        bounds_course("高节次实验")
    ));
    assert_eq!(bounds_expected(1, 31, 1, "高节次实验"), generate(&source));
}

#[test]
fn high_start_and_span_retain_resource_boundary() {
    let source = bounds_table(&format!(
        "{}<tr><td rowspan='2'>{}</td></tr>",
        "<tr><td></td></tr>".repeat(364),
        bounds_course("高节次实验")
    ));
    assert_eq!(
        bounds_expected(365, 366, 1, "高节次实验"),
        generate(&source)
    );
}

#[test]
fn invalid_spans_never_become_invented_single_or_thirty_section_courses() {
    for span in ["0", "-1", "bad", "2147483648", "2147483647", "367"] {
        let source = bounds_table(&format!(
            "<tr><td rowspan='{span}'>{}</td><td>{}</td></tr>",
            bounds_course("坏课"),
            bounds_course("高节次实验")
        ));
        assert_eq!(
            bounds_expected(1, 1, 2, "高节次实验"),
            generate(&source),
            "{span}"
        );
    }
}

#[test]
fn span_past_boundary_is_rejected_and_does_not_release_weekday_column() {
    let source = bounds_table(&format!(
        "{}<tr><td rowspan='3'>{}</td><td></td></tr><tr><td>{}</td></tr>",
        "<tr><td></td></tr>".repeat(364),
        bounds_course("越界课"),
        bounds_course("高节次实验")
    ));
    assert_eq!(
        bounds_expected(366, 366, 2, "高节次实验"),
        generate(&source)
    );
}

#[test]
fn oversized_span_reserves_weekday_without_integer_overflow() {
    let source = bounds_table(&format!(
        "<tr><td rowspan='2147483647'>{}</td><td></td></tr><tr><td>{}</td></tr>",
        bounds_course("坏课"),
        bounds_course("高节次实验")
    ));
    assert_eq!(bounds_expected(2, 2, 2, "高节次实验"), generate(&source));
}

#[test]
fn missing_span_retains_source_single_section_default() {
    let source = bounds_table(&format!(
        "<tr><td>{}</td></tr>",
        bounds_course("高节次实验")
    ));
    assert_eq!(bounds_expected(1, 1, 1, "高节次实验"), generate(&source));
}

#[test]
fn physical_rows_past_resource_boundary_do_not_emit_courses() {
    let source = bounds_table(&format!(
        "{}<tr><td>{}</td></tr>",
        "<tr><td></td></tr>".repeat(366),
        bounds_course("高节次实验")
    ));
    assert!(generate(&source).is_empty());
}

// ─── confidence/features 静态锚(WakeUpMarkerParser 继承) ─

#[test]
fn suda_confidence_and_features_follow_marker_semantics() {
    assert_eq!(0, confidence("<html>plain</html>"));
    assert_eq!(70, confidence("{}"));
    assert_eq!(
        90,
        confidence("<table class='print-schedule-table'></table>")
    );
    assert_eq!(
        vec!["marker=print-schedule-table".to_string()],
        matched_features("<table class='print-schedule-table'></table>")
    );
}
