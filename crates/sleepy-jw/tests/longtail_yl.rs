//! yl 族: JwNativeHtmlProtocolTest yl 1。基线 b356e2349;
//! JwYlParser(JwWakeUpCompatParsers.kt L1417)的 sleepy-jw 接缝,
//! 解析本体 = core compat::yl(单点), generate 空则回退父类 markers 链。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::yl::{confidence, generate, matched_features};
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

#[test]
fn yl_reads_course_boxes_fields_and_comma_separated_period_endpoints() {
    let html = r#"<div class="app-components-CourseTimeTable-styles-timeTable-hash"><table><tbody>
      <tr><td>上午</td><td></td><td>
        <div class="app-components-CourseTimeTable-styles-courseBox-hash">
          <div>线性代数</div>
          <div><span>时间</span><span>2-8双周;11周</span><span>第3,4节</span></div>
          <div>数学学院</div><div>A301(主楼)</div><div>王老师</div>
        </div>
        <div class="app-components-CourseTimeTable-styles-courseBox-hash">
          <div>线性代数</div>
          <div><span>时间</span><span>1-7单周</span><span>第3,4节</span></div>
          <div>数学学院</div><div>B202(分楼)</div><div>李老师</div>
        </div>
      </td></tr></tbody></table></div>"#;
    let expected = vec![
        course("线性代数", "A301", "王老师", 2, 3, 4, 2, 8, 2),
        course("线性代数", "A301", "王老师", 2, 3, 4, 11, 11, 0),
        course("线性代数", "B202", "李老师", 2, 3, 4, 1, 7, 1),
    ];
    assert_eq!(expected, generate(html));
    assert_eq!(expected, parser_for("yl", html).unwrap().courses);
    assert_eq!(expected, select_best(html, Some("yl")).0);
}

#[test]
fn yl_confidence_and_features_follow_marker_semantics() {
    assert_eq!(0, confidence("<html>plain</html>"));
    assert_eq!(70, confidence("{}"));
    assert_eq!(
        90,
        confidence("<div class='app-components-CourseTimeTable-styles-timeTable-hash'></div>")
    );
    assert_eq!(
        vec!["marker=CourseTimeTable-styles-timeTable".to_string()],
        matched_features(
            "<div class='app-components-CourseTimeTable-styles-timeTable-hash'></div>"
        )
    );
}
