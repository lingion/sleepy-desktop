//! south_soft 族: JwWakeUpCompatParserTest south soft 1 +
//! JwNativeHtmlProtocolTest south soft native kb 1。基线 b356e2349;
//! JwSouthSoftParser(JwWakeUpCompatParsers.kt L1384)的 sleepy-jw 接缝,
//! 解析本体 = core compat::south_soft(单点), 本文件锁 parser/registry 接缝。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::south_soft::{confidence, generate, matched_features};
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
fn south_soft_parses_xq_key_and_odd_even_week_tokens() {
    let source = r#"[{"KCWZSM":"线性代数","KEY":"xq3_jc2","SKSJ":"[数学][周1-16单][张老师][A-101][第2-3节]"}]"#;
    let courses = generate(source);
    assert!(!courses.is_empty());
    assert_eq!(1, courses.len());
    let c = &courses[0];
    assert_eq!("线性代数", c.name);
    assert_eq!(3, c.day);
    assert_eq!(2, c.start_node);
    assert_eq!(3, c.end_node);
    assert_eq!(1, c.course_type);
    assert_eq!(16, c.end_week);
}

// ─── JwNativeHtmlProtocolTest ────────────────────────────

#[test]
fn south_soft_native_kb_table_skips_unnumbered_rows_and_keeps_teacher_room_separate() {
    let html = r#"<table id="kb"><tbody>
      <tr><td>无节次</td><td></td><td></td></tr>
      <tr><td>第1节</td><td></td><td><div>
        <span>课程名称:数据库||班级：计科</span><span>3-12周</span>
        <span>钱老师(连续周)</span><span>信息楼201</span>
      </div></td></tr></tbody></table>"#;
    assert_eq!(
        vec![course("数据库", "信息楼201", "钱老师", 2, 1, 1, 3, 12, 0)],
        generate(html)
    );
}

// ─── registry 路由与守卫 ─────────────────────────────────

#[test]
fn south_soft_routes_through_registry_and_declared_select_best() {
    let source = r#"[{"KCWZSM":"线性代数","KEY":"xq3_jc2","SKSJ":"[数学][周1-16单][张老师][A-101][第2-3节]"}]"#;
    let expected = generate(source);
    assert_eq!(expected, parser_for("south_soft", source).unwrap().courses);
    assert_eq!(expected, select_best(source, Some("south_soft")).0);
}

// ─── confidence/features 静态锚(WakeUpMarkerParser 继承) ─

#[test]
fn south_soft_confidence_and_features_follow_marker_semantics() {
    assert_eq!(0, confidence("<html>plain</html>"));
    assert_eq!(70, confidence("{}"));
    assert_eq!(70, confidence("[]"));
    assert_eq!(90, confidence("{\"studentTableVm\":{}}"));
    assert!(matched_features("{}").is_empty());
    assert_eq!(
        vec![
            "marker=studentTableVm".to_string(),
            "marker=activities".to_string()
        ],
        matched_features("{\"studentTableVm\":{\"activities\":[]}}")
    );
}
