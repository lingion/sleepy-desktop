//! jz 族: JwWakeUpCompatParserTest jz 9 例(json schema / CourseFormTable br /
//! super 7 例) + JwCompatJzNodeBoundsTest 6 例。基线 b356e2349;
//! JwJzParser(JwWakeUpCompatParsers.kt L1369)的 sleepy-jw 接缝,
//! 解析本体 = core compat::jz(单点): generate = WakeUpCompat.parse(markers),
//! nativeFeatures 只影响 confidence/features(95 静态锚)。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::jz::{confidence, generate, matched_features};
use sleepy_jw::registry::{parser_for, select_best};

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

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
fn jz_json_array_uses_jz_hand_course_info_item_schema() {
    let source = r#"[{"kcmc":"数据结构","xqj":3,"jsxm":"钱老师","skdd":"教2-301","djj":5,"dsz":6,"qmz":"1-8;10-16","bjmc":"计科21","xkkh":"(2025-2026-1)-","lx":1,"mz":2,"qz":0,"rwlx":1}]"#;
    let courses = generate(source);
    assert_eq!(2, courses.len());
    assert_eq!("数据结构", courses[0].name);
    assert_eq!(3, courses[0].day);
    assert_eq!(5, courses[0].start_node);
    assert_eq!("教2-301", courses[0].room);
    assert_eq!("钱老师", courses[0].teacher);
    assert_eq!(1, courses[0].start_week);
    assert_eq!(8, courses[0].end_week);
    assert_eq!(10, courses[1].start_week);
    assert_eq!(16, courses[1].end_week);
}

#[test]
fn jz_html_course_form_table_br_split_cells() {
    let source = r#"<html><body><table id="CourseFormTable">
      <tr><td class="firstHiddenTd">&nbsp;</td><td style="text-align:center">星期一</td></tr>
      <tr><td style="text-align:center">第5节</td>
      <td>数据结构<br>1-16单,18<br>钱老师<br>第5-6节<br>教2-301</td></tr>
      </table></body></html>"#;
    let courses = generate(source);
    assert!(!courses.is_empty());
    assert_eq!("数据结构", courses[0].name);
    assert_eq!(1, courses[0].day);
    assert_eq!(1, courses[0].course_type);
    assert_eq!("教2-301", courses[0].room);
    assert_eq!("钱老师", courses[0].teacher);
}

#[test]
fn jz_super_parses_el_table_body_wrapper_fixture_without_error() {
    let source = fixture("jw/fixtures/jz_super/jz_njw2017_sample.html");
    let courses = parser_for("jz", &source).unwrap().courses;
    assert!(
        !courses.is_empty(),
        "应从 sample2021-2 真实 SPA HTML 解析到至少 1 门课程, 实际 0"
    );
}

#[test]
fn jz_super_fixture_yields_expected_course_count_matching_greyovo_schedule_x_parser_scau() {
    let source = fixture("jw/fixtures/jz_super/jz_njw2017_sample.html");
    let courses = parser_for("jz", &source).unwrap().courses;
    assert!(
        courses.len() >= 5,
        "应至少解析 5 门课 (sample2021-2 真实 HTML), 实际 {}",
        courses.len()
    );
}

#[test]
fn jz_super_strips_leading_asterisk_prefix_from_course_names() {
    // INV-NAME-STRIP-ASTERISK: 课程名前导 `*` 表考试/特殊, QZParser.getClassName skip 前 2 字符。
    let source = r#"<html><body><div class="el-table__body-wrapper"><table><colgroup><col><col><col><col><col><col><col><col></colgroup><tbody>
      <tr><td><div class="cell"><span>1-2节</span></div></td>
          <td><div class="cell el-tooltip"><div class="cell"><div style="position: relative;"><div></div><div></div><div style="display:none;">* 数 学(1-8周) 1-2节</div><div>* 数学分析</div><div>李老师</div><div>计科21</div><div>1-2节(1-8周)</div><div>A-101</div></div></div></td>
          <td></td><td></td><td></td><td></td><td></td><td></td></tr>
      </tbody></table></div></body></html>"#;
    let courses = parser_for("jz", source).unwrap().courses;
    assert_eq!(1, courses.len());
    assert_eq!("数学分析", courses[0].name);
    assert_eq!("李老师", courses[0].teacher);
    assert_eq!("A-101", courses[0].room);
    assert_eq!(1, courses[0].day);
    assert_eq!(1, courses[0].start_node);
    assert_eq!(2, courses[0].end_node);
}

#[test]
fn jz_super_extracts_teacher_room_sections_and_weeks_from_8_div_offsets() {
    let source = r#"<html><body><div class="el-table__body-wrapper"><table><colgroup><col><col><col><col><col><col><col><col></colgroup><tbody>
      <tr><td><div class="cell"><span>3-5节</span></div></td>
          <td></td>
          <td><div class="cell el-tooltip"><div class="cell"><div style="position: relative;"><div></div><div></div><div style="display:none;">线性代数(2-16周)</div><div>线性代数</div><div>王老师</div><div>软工22</div><div>03-04节(2-16周)</div><div>B-202</div></div></div></td>
          <td></td><td></td><td></td><td></td><td></td><td></td></tr>
      </tbody></table></div></body></html>"#;
    let courses = parser_for("jz", source).unwrap().courses;
    assert_eq!(1, courses.len());
    let c = &courses[0];
    assert_eq!("线性代数", c.name);
    assert_eq!("王老师", c.teacher);
    assert_eq!("B-202", c.room);
    assert_eq!(2, c.day);
    assert_eq!(3, c.start_node);
    assert_eq!(4, c.end_node);
    assert_eq!(2, c.start_week);
    assert_eq!(16, c.end_week);
    assert_eq!(0, c.course_type);
}

#[test]
fn jz_super_row_fallback_sets_default_sections_when_section_keyword_missing() {
    // INV-SECTIONS-FALLBACK: div[6] 仅有周次无"节"字, 按行号降级
    // row=0 → 1-2, row=1 → 3-5, row=2 → 6-7, row=3 → 8-9, row=4 → 10-12, row=5 → 13-15。
    let source = r#"<html><body><div class="el-table__body-wrapper"><table><colgroup><col><col><col><col><col><col><col><col></colgroup><tbody>
      <tr><td><div class="cell"><span>1-2节</span></div></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
      <tr><td><div class="cell"><span>3-5节</span></div></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
      <tr><td><div class="cell"><span>6-7节</span></div></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
      <tr><td><div class="cell"><span>8-9节</span></div></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
      <tr><td><div class="cell"><span>10-12节</span></div></td>
          <td><div class="cell el-tooltip"><div class="cell"><div style="position: relative;"><div></div><div></div><div style="display:none;">编译原理(1-15周)</div><div>编译原理</div><div>陈老师</div><div>计科21</div><div>(1-15周)</div><div>C-301</div></div></div></td>
          <td></td><td></td><td></td><td></td><td></td><td></td></tr>
      <tr><td><div class="cell"><span>13-15节</span></div></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
      </tbody></table></div></body></html>"#;
    let courses = parser_for("jz", source).unwrap().courses;
    assert_eq!(1, courses.len());
    assert_eq!(10, courses[0].start_node);
    assert_eq!(12, courses[0].end_node);
}

#[test]
fn jz_super_handles_single_week_parity_keyword() {
    // INV-WEEKS-PARITY: 周次含 "单" → type=1, "双" → type=2。
    let source = r#"<html><body><div class="el-table__body-wrapper"><table><colgroup><col><col><col><col><col><col><col><col></colgroup><tbody>
      <tr><td><div class="cell"><span>1-2节</span></div></td>
          <td></td>
          <td><div class="cell el-tooltip"><div class="cell"><div style="position: relative;"><div></div><div></div><div style="display:none;">英语(1-15单周)</div><div>大学英语</div><div>赵老师</div><div>软工22</div><div>1-2节(1-15单周)</div><div>D-405</div></div></div></td>
          <td></td><td></td><td></td><td></td><td></td><td></td></tr>
      </tbody></table></div></body></html>"#;
    let courses = parser_for("jz", source).unwrap().courses;
    assert_eq!(1, courses.len());
    assert_eq!(1, courses[0].course_type);
    assert_eq!(15, courses[0].end_week);
}

#[test]
fn jz_super_returns_empty_list_when_el_table_body_wrapper_marker_absent() {
    let source =
        "<html><body><table id='CourseFormTable'><tr><td>fallback</td></tr></table></body></html>";
    assert!(parser_for("jz", source).unwrap().courses.is_empty());
}

// ─── JwCompatJzNodeBoundsTest ────────────────────────────

fn bounds_block(name: &str, timing: &str) -> String {
    format!("<div style=\"position:relative\"><div></div><div></div><div></div><div>{name}</div><div>王老师</div><div>班级</div><div>{timing}</div><div>A101</div></div>")
}

fn bounds_row(label: &str, content: &str, day: i32) -> String {
    let mut row = format!("<tr><td>{label}</td>");
    for it in 1..=7 {
        if it == day {
            row.push_str(&format!("<td>{content}</td>"));
        } else {
            row.push_str("<td></td>");
        }
    }
    row.push_str("</tr>");
    row
}

fn bounds_page(rows: &str) -> String {
    format!("<div class='el-table__body-wrapper'><table><tbody>{rows}</tbody></table></div>")
}

fn bounds_expected(first: i32, last: i32) -> Vec<Course> {
    vec![course(
        "高节次实验",
        "A101",
        "王老师",
        3,
        first,
        last,
        1,
        7,
        1,
    )]
}

#[test]
fn explicit_cell_retains_thirty_first_section() {
    let source = bounds_page(&bounds_row(
        "1-2节",
        &bounds_block("高节次实验", "31节(1-7单周)"),
        3,
    ));
    assert_eq!(
        bounds_expected(31, 31),
        parser_for("jz", &source).unwrap().courses
    );
}

#[test]
fn explicit_cell_retains_three_digit_section_range() {
    let source = bounds_page(&bounds_row(
        "1-2节",
        &bounds_block("高节次实验", "100-101节(1-7单周)"),
        3,
    ));
    assert_eq!(
        bounds_expected(100, 101),
        parser_for("jz", &source).unwrap().courses
    );
}

#[test]
fn explicit_cell_retains_resource_boundary() {
    let source = bounds_page(&bounds_row(
        "1-2节",
        &bounds_block("高节次实验", "365-366节(1-7单周)"),
        3,
    ));
    assert_eq!(
        bounds_expected(365, 366),
        parser_for("jz", &source).unwrap().courses
    );
}

#[test]
fn declared_row_retains_high_range_when_course_omits_sections() {
    let source = bounds_page(&bounds_row(
        "100-101节",
        &bounds_block("高节次实验", "(1-7单周)"),
        3,
    ));
    assert_eq!(
        bounds_expected(100, 101),
        parser_for("jz", &source).unwrap().courses
    );
}

#[test]
fn explicit_invalid_cell_never_becomes_row_default_and_following_course_survives() {
    let mut content = String::new();
    for invalid in ["0节", "5-3节", "367节", "2147483648节", "31-2147483648节"] {
        content.push_str(&bounds_block("坏课", &format!("{invalid}(1-7单周)")));
    }
    content.push_str(&bounds_block("高节次实验", "3节(1-7单周)"));
    let source = bounds_page(&bounds_row("1-2节", &content, 3));
    assert_eq!(
        bounds_expected(3, 3),
        parser_for("jz", &source).unwrap().courses
    );
}

#[test]
fn invalid_declared_row_never_becomes_physical_row_default() {
    for label in ["0节", "5-3节", "367节", "2147483648节", "31-2147483648节"] {
        let source = bounds_page(&bounds_row(label, &bounds_block("坏课", "(1-7单周)"), 3));
        assert!(
            parser_for("jz", &source).unwrap().courses.is_empty(),
            "{label}"
        );
    }
}

// ─── registry 路由与 confidence/features 静态锚 ──────────

#[test]
fn jz_routes_and_native_features_anchor_confidence() {
    let source = r#"[{"kcmc":"数据结构","xqj":3,"jsxm":"钱老师","skdd":"教2-301","djj":5,"dsz":6,"qmz":"1-8;10-16","bjmc":"计科21","xkkh":"(2025-2026-1)-","lx":1,"mz":2,"qz":0,"rwlx":1}]"#;
    let expected = generate(source);
    assert_eq!(expected, parser_for("jz", source).unwrap().courses);
    assert_eq!(expected, select_best(source, Some("jz")).0);
    // nativeFeatures 空(JSON 无表锚), markers 未命中, JSON 前导 → 70。
    assert_eq!(70, confidence(source));
    // CourseFormTable 锚 → 95 + jz=table#CourseFormTable 特征在首位。
    let html = "<table id='CourseFormTable'><tr><td>x</td></tr></table>";
    assert_eq!(95, confidence(html));
    assert_eq!("jz=table#CourseFormTable", matched_features(html)[0]);
}
