//! xju_post 族: JwWakeUpCompatParserTest xju 2 / JwLegacyUrpXjuOccurrenceTest
//! XJU 4(jw-4 记档悬空归属, 本批落地) / XjuPostgraduateAdmissionTest 解析面 5
//! (收录闸/URL 判型/帧选择属登录壳与 oracle 批, 不在本文件)。基线 b356e2349;
//! JwXjuParser(JwWakeUpCompatParsers.kt L1399)的 sleepy-jw 接缝,
//! 解析本体 = core compat::xju(单点), contentParent_dgData 命中不回退。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::xju::{confidence, generate, matched_features};
use sleepy_jw::registry::{parser_for, select_best};

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

fn occurrences(courses: &[Course]) -> Vec<String> {
    let mut out = Vec::new();
    for c in courses {
        for week in c.start_week..=c.end_week {
            if c.course_type == 0 || week % 2 == c.course_type % 2 {
                for node in c.start_node..=c.end_node {
                    out.push(format!(
                        "{}|{}|{}|{}|{node}|{week}",
                        c.name, c.teacher, c.room, c.day
                    ));
                }
            }
        }
    }
    out.sort();
    out
}

// ─── JwWakeUpCompatParserTest ────────────────────────────

#[test]
fn xju_dg_data_brace_blocks_with_week_parity() {
    let source = r#"<html><body><table id="ctl00_contentParent_dgData">
      <tr><th>节次</th><th>星期一</th><th>星期二</th></tr>
      <tr><td align="center">第1-2节</td>
      <td>{大学物理(1-16周单)[教师:李老师,地点:物理楼-1]}</td><td>&nbsp;</td></tr>
      <tr><td align="center">第3-4节</td><td>&nbsp;</td>
      <td>{有机化学(2-15周双)[教师:周老师,地点:化学楼-2]}</td></tr>
      </table></body></html>"#;
    let courses = generate(source);
    assert!(!courses.is_empty());
    assert_eq!("大学物理", courses[0].name);
    assert_eq!(1, courses[0].day);
    assert_eq!(1, courses[0].start_node);
    assert_eq!("李老师", courses[0].teacher);
    assert_eq!(1, courses[0].course_type);
    assert_eq!("化学楼-2", courses[1].room);
    assert_eq!(2, courses[1].day);
    assert_eq!(2, courses[1].course_type);
}

#[test]
fn xju_dg_data_html_routes_through_registry_fallback_to_xju_parser() {
    // 自定义 URL 场景: type=null → selectBest 全候选裁决必须落到 JwXjuParser。
    let source = r#"<html><head><title>学生课表查询</title></head><body>
      <table id="ctl00_contentParent_dgData" border="1">
      <tr><th>节次</th><th>星期日</th><th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th><th>星期五</th><th>星期六</th></tr>
      <tr><td align="center">1</td><td></td><td>｛高等数学(1-16周)[教师：张三,地点：X101]｝</td><td></td><td></td><td></td><td></td><td></td></tr>
      </table></body></html>"#;
    let (courses, attempts) = select_best(source, None);
    assert!(
        !courses.is_empty(),
        "应解析出课程, 实际 attempts={:?}",
        attempts
            .iter()
            .map(|a| (&a.parser_name, a.course_count))
            .collect::<Vec<_>>()
    );
    let best = attempts
        .iter()
        .filter(|a| a.course_count == courses.len())
        .max_by_key(|a| a.confidence);
    assert_eq!(Some("xju_post"), best.and_then(|a| a.ty.as_deref()));
    assert_eq!("高等数学", courses[0].name);
    assert_eq!(1, courses[0].day);
}

// ─── JwLegacyUrpXjuOccurrenceTest XJU 4 ─────────────────

fn xju_source(raw: &str, span: &str) -> String {
    format!("<table id='ctl00_contentParent_dgData'><tr><th>节次</th><th>星期日</th><th>星期一</th></tr><tr><td align='center'>1</td><td rowspan='{span}'>{raw}</td><td></td></tr></table>")
}

#[test]
fn xju_independent_bracket_segments_preserve_teacher_room_and_parity() {
    let html = xju_source(
        "数学｛1-5周单[教师:甲,地点:A]、6-8周双[教师:乙,地点:B]｝",
        "1",
    );
    let mut expected: Vec<String> = [1, 3, 5]
        .iter()
        .map(|w| format!("数学|甲|A|7|1|{w}"))
        .collect();
    expected.extend([6, 8].iter().map(|w| format!("数学|乙|B|7|1|{w}")));
    expected.sort();
    assert_eq!(expected, occurrences(&generate(&html)));
}

#[test]
fn xju_invalid_rowspan_rejects_instead_of_indexing_beyond_schedule_rows() {
    for span in ["0", "-1", "1.5", "5", "999999"] {
        let html = xju_source("数学｛3周[教师:甲,地点:A]｝", span);
        assert!(generate(&html).is_empty(), "{span}");
    }
}

#[test]
fn xju_unidentified_plain_text_is_not_a_default_twenty_week_course() {
    assert!(generate(&xju_source("数学 待定", "1")).is_empty());
}

#[test]
fn xju_malformed_week_segment_never_borrows_fields_or_extracts_embedded_digits() {
    assert!(generate(&xju_source("数学｛1.5-3周[教师:甲,地点:A]｝", "1")).is_empty());
}

// ─── XjuPostgraduateAdmissionTest 解析面 ─────────────────

#[test]
fn fixture_parses_and_honors_sunday_first_header_order() {
    let courses = generate(&fixture("jw_fixtures/xju-postgraduate-dgdata.html"));
    assert!(courses.iter().any(|c| c.name == "数值分析"));
    let sz = courses.iter().find(|c| c.name == "数值分析").unwrap();
    assert_eq!(1, sz.day);
    assert_eq!("张教授", sz.teacher);
    assert_eq!("理科楼-301", sz.room);
    assert_eq!(1, sz.course_type);
    assert_eq!(1, sz.start_node);
    assert_eq!(2, sz.end_node);
}

#[test]
fn fixture_parses_weekly_and_even_week_parity_and_semicolon_multi_course_cell() {
    let courses = generate(&fixture("jw_fixtures/xju-postgraduate-dgdata.html"));
    let jzl = courses.iter().find(|c| c.name == "矩阵论").unwrap();
    assert_eq!(2, jzl.day);
    assert_eq!(0, jzl.course_type);
    assert_eq!((1, 16), (jzl.start_week, jzl.end_week));
    let sjgc = courses.iter().find(|c| c.name == "随机过程").unwrap();
    assert_eq!(2, sjgc.day);
    assert_eq!(2, sjgc.course_type);
    assert_eq!((2, 15), (sjgc.start_week, sjgc.end_week));
    let zyhf = courses.iter().find(|c| c.name == "最优化方法").unwrap();
    assert_eq!(2, zyhf.day);
    assert_eq!(0, zyhf.course_type);
    assert_eq!((1, 8), (zyhf.start_week, zyhf.end_week));
    let xsyy = courses.iter().find(|c| c.name == "学术英语").unwrap();
    assert_eq!(4, xsyy.day);
    assert_eq!("Smith", xsyy.teacher);
}

#[test]
fn registry_selects_xju_parser_for_fixture_without_declared_type() {
    let source = fixture("jw_fixtures/xju-postgraduate-dgdata.html");
    let (courses, attempts) = select_best(&source, None);
    assert!(!courses.is_empty());
    let best = attempts
        .iter()
        .filter(|a| a.course_count == courses.len())
        .max_by_key(|a| a.confidence);
    assert_eq!(Some("xju_post"), best.and_then(|a| a.ty.as_deref()));
}

#[test]
fn xju_fullwidth_semicolon_splits_multiple_courses_in_one_cell() {
    let html = r#"<html><body><table id="ctl00_contentParent_dgData">
      <tr><th>节次</th><th>星期一</th></tr>
      <tr><td align="center">3</td>
      <td>{泛函分析(1-8周)[教师：赵教授,地点：理科楼-402]}；{数值代数(9-16周)[教师：钱教授,地点：理科楼-403]}</td></tr>
      </table></body></html>"#;
    let courses = generate(html);
    assert!(!courses.is_empty());
    for c in &courses {
        assert_eq!(1, c.day);
    }
}

#[test]
fn real_gwork_page_parses_courses_with_time_band_header_and_chinese_node_labels() {
    let html = fixture("jw_fixtures/xju-postgraduate-real-gwork.html");
    let courses = generate(&html);
    assert!(
        courses.len() >= 3,
        "真实 Gwork 课表页应至少解析出 3 门课, 实得 {}",
        courses.len()
    );
    let gao = courses
        .iter()
        .find(|c| c.name == "高级算法设计与分析1班")
        .unwrap();
    assert_eq!(3, gao.day);
    assert_eq!(3, gao.start_node);
    assert_eq!(4, gao.end_node);
    assert_eq!("孙冬璞", gao.teacher);
    assert_eq!(12, gao.start_week);
    assert_eq!(19, gao.end_week);
    let gao2 = courses
        .iter()
        .find(|c| c.name == "高级算法设计与分析1班" && c.day == 1 && c.start_node == 5)
        .unwrap();
    assert_eq!(6, gao2.end_node);
    assert_eq!("孙冬璞", gao2.teacher);
    let ml = courses.iter().find(|c| c.name == "机器学习1班").unwrap();
    assert_eq!(2, ml.day);
    assert_eq!(5, ml.start_node);
    assert_eq!(6, ml.end_node);
    assert_eq!("陈晨", ml.teacher);
    assert_eq!(3, ml.start_week);
    assert_eq!(10, ml.end_week);
    let ml2 = courses
        .iter()
        .find(|c| c.name == "机器学习1班" && c.day == 4 && c.start_node == 7)
        .unwrap();
    assert_eq!(8, ml2.end_node);
    let cms = courses.iter().find(|c| c.name == "组合数学1班").unwrap();
    assert_eq!(2, cms.day);
    assert_eq!(7, cms.start_node);
    assert_eq!(8, cms.end_node);
    assert_eq!("高峻", cms.teacher);
    assert_eq!(4, cms.start_week);
    assert_eq!(11, cms.end_week);
    let cms2 = courses
        .iter()
        .find(|c| c.name == "组合数学1班" && c.day == 4 && c.start_node == 9)
        .unwrap();
    assert_eq!(10, cms2.end_node);
    assert_eq!(4, cms2.start_week);
    assert_eq!(11, cms2.end_week);
    assert!(courses.len() >= 6, "解析数应包含 6 条 (3 课 × 2 时段)");
}

// ─── registry 路由与 markers 静态锚 ──────────────────────

#[test]
fn xju_routes_and_confidence_follow_marker_semantics() {
    let html = r#"<table id="ctl00_contentParent_dgData">
      <tr><th>节次</th><th>星期一</th></tr>
      <tr><td align="center">1</td><td>{数学(1-8周)[教师:甲,地点:A]}</td></tr></table>"#;
    let expected = generate(html);
    assert_eq!(expected, parser_for("xju_post", html).unwrap().courses);
    assert_eq!(expected, select_best(html, Some("xju_post")).0);
    assert_eq!(0, confidence("<html>plain</html>"));
    assert_eq!(70, confidence("{}"));
    assert_eq!(90, confidence("<div>xju</div>"));
    assert_eq!(
        vec!["marker=xju".to_string()],
        matched_features("<div>xju</div>")
    );
}
