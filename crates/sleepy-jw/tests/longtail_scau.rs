//! jw-5 长尾 SCAU 组: JwScauParser.kt(395 行, b356e2349)直译回归。
//! 基线 JwScauParserTest 18 例 + JwScauIndexedFallbackTest 5 例 +
//! JwScauRemainingNodeBoundsTest 3 例逐字搬入。
//! 宿主层记档: JwImportViewModel.parseHtmlStatic / detectProtocolFromUrlForTest
//! (sleepy-app jw_login/protocol_detect.rs); pinned Element UI 例以
//! registry parser_for + select_best 双路对位声明 type 与 URL 检测 type。
//! scau 在 TYPE_PRIORITY(200)。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::scau;
use sleepy_jw::registry::{parser_for, select_best};

fn sample() -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw/scau_sample.html",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn old_table(rows: &str, border: &str) -> String {
    format!(
        "<table border='1' bordercolor='{border}'><tr><th>课程表</th></tr><tr><th>星期一</th><th>星期二</th></tr>{rows}</table>"
    )
}

fn assert_routes(html: &str, expected: &[Course]) {
    assert_eq!(expected, scau::generate(html), "direct");
    assert_eq!(
        expected,
        parser_for("scau", html).unwrap().courses,
        "registry"
    );
    assert_eq!(expected, select_best(html, Some("scau")).0, "selectBest");
}

// 基线: pinned greyovo Element UI shape parses sparse schedule。
#[test]
fn scau_pinned_element_ui_sparse_schedule() {
    let course = "<div style='position: relative'><div></div><div></div><div style='display:none'>课程</div><div>* 编译原理(理论)</div><div>方凤美</div><div>班级</div><div>(2-3,5-14周)</div><div>3212</div></div>";
    let html = format!(
        "<div class='el-table__body-wrapper'><table class='el-table__body'><tbody><tr><td>1-2节</td><td>{course}</td>{}</tr></tbody></table></div>",
        "<td></td>".repeat(6)
    );
    let schools =
        sleepy_jw::catalog::parse_schools_json(include_str!("../assets/schools.json")).unwrap();
    let school = schools
        .iter()
        .filter(|s| s.name == "华南农业大学")
        .collect::<Vec<_>>();
    assert_eq!(1, school.len(), "single 华南农业大学");
    let declared = school[0].ty.as_deref().expect("type");
    // 基线 parseHtmlStatic:247-253 SCAU override 谓词(声明 qz/zf/zf_1 +
    // el-table 双锚 + parseElementUiStrategy 非空 → 改走 scau)。
    assert!(["qz", "zf", "zf_1"].contains(&declared));
    assert!(html.contains("el-table__body-wrapper") && html.contains("el-table__body"));
    assert!(
        !scau::parse_element_ui_strategy(&html).is_empty(),
        "override 谓词"
    );
    let courses = parser_for("scau", &html).unwrap().courses;
    // detectProtocolFromUrlForTest(school.url) 宿主层记档; override 后双路一致。
    assert_eq!(courses, select_best(&html, Some("scau")).0);
    assert_eq!(2, courses.len());
    assert_eq!(2, courses[0].start_week);
    assert_eq!(3, courses[0].end_week);
    assert_eq!(5, courses[1].start_week);
    assert_eq!(14, courses[1].end_week);
    assert_eq!(1, courses[0].day);
    assert_eq!(1, courses[0].start_node);
    assert_eq!(2, courses[0].end_node);
}

// 基线: sparse weeks preserve gaps and invalid weeks create no course。
#[test]
fn scau_sparse_weeks_gaps_invalid() {
    assert_eq!(
        vec![(1, 4, 0), (6, 8, 0)],
        scau::parse_week_runs("1-4,6-8周", 0, false)
    );
    assert!(scau::parse_week_runs("待定", 0, false).is_empty());
    assert_eq!((0, 0), scau::parse_week_range(&["", "", "待定"], 2));
    assert_eq!(
        vec![(1, 7, 1), (10, 16, 2)],
        scau::parse_week_runs("1-8单周,10-16双周", 0, false)
    );
}

// 基线: explicit malformed Element UI sections do not invent row defaults。
#[test]
fn scau_malformed_element_ui_no_row_defaults() {
    let base = "<div style='position:relative'><div></div><div></div><div></div><div>课</div><div></div><div>班</div><div>366-367节(1-8周)</div><div>室</div></div>";
    let html = format!(
        "<div class='el-table__body-wrapper'><table class='el-table__body'><tbody><tr><td>1-2节</td><td>{base}</td>{}</tr></tbody></table></div>",
        "<td></td>".repeat(6)
    );
    assert!(scau::generate(&html).is_empty());
}

// 基线: seventh Element UI row accepts explicit section。
#[test]
fn scau_seventh_row_explicit_section() {
    let course = "<div style='position: relative'><div></div><div></div><div></div><div>夜课</div><div></div><div>班</div><div>16-17节(1-8周)</div><div>室</div></div>";
    let blank = format!("<tr><td>1-2节</td>{}</tr>", "<td></td>".repeat(7));
    let html = format!(
        "<div class='el-table__body-wrapper'><table class='el-table__body'><tbody>{}<tr><td>16-17节</td><td>{course}</td>{}</tr></tbody></table></div>",
        blank.repeat(6),
        "<td></td>".repeat(6)
    );
    let parsed = scau::generate(&html);
    assert_eq!(1, parsed.len());
    assert_eq!(16, parsed[0].start_node);
    assert_eq!(17, parsed[0].end_node);
}

// 基线: headers and empty cells preserve weekday and node。
#[test]
fn scau_headers_empty_cells_preserve_positions() {
    let html = "<table border=1><tr><th>节次</th><th>周一</th></tr><tr><td></td><td valign=top>单片机<br>老师<br>1-4,6-8周<br>实验室<br>1节)</td><td></td><td valign=top>物理<br>老师<br>2-4周<br>实验室<br>1节)</td></tr></table>";
    let courses = scau::generate(html);
    assert_eq!(3, courses.len());
    assert_eq!(0, courses[0].course_type);
    assert_eq!(1, courses[0].start_node);
    assert_eq!(1, courses[0].day);
    assert_eq!(3, courses.last().unwrap().day);
}

// 基线: old bordercolor table uses fallback field order。
#[test]
fn scau_old_bordercolor_fallback_field_order() {
    let html = "<table border=1 bordercolor=\"#000000\"><tr><td valign=top>1节)</td></tr><tr><td valign=top>数学：李老师<br>1-3,5周<br>A101</td></tr></table>";
    let courses = scau::generate(html);
    assert_eq!(2, courses.len());
    assert_eq!("数学", courses[0].name);
    assert_eq!("李老师", courses[0].teacher);
    assert_eq!(5, courses.last().unwrap().start_week);
}

// 基线: INV-1 节次regex matches 节次 markers in primary path。
#[test]
fn scau_inv1_section_regex_markers() {
    assert!(scau::re_section().is_match(&sample()).unwrap());
    let hit = sleepy_jw::parsers::common::regex_find(
        r"(\d+)节\)",
        "高等数学\n张三\n1-8周\n六教6A201\n1节)",
    )
    .expect("match");
    assert_eq!("1", hit.1[1]);
}

// 基线: INV-1 节次regex matches multiple sections。
#[test]
fn scau_inv1_multiple_sections() {
    let courses = scau::generate(&sample());
    assert_eq!(12, courses.len());
    let node_set: Vec<i32> = courses.iter().map(|c| c.start_node).collect();
    assert!(node_set.contains(&1), "startNode 1 must be present");
    assert!(node_set.contains(&3), "startNode 3 must be present");
    assert!(node_set.contains(&5), "startNode 5 must be present");
}

// 基线: INV-2 周次片段过滤 handles comma and dash segments。
#[test]
fn scau_inv2_comma_dash_segments() {
    assert_eq!((1, 8), scau::parse_week_range(&["", "", "1-8周"], 2));
    assert_eq!((3, 15), scau::parse_week_range(&["", "", "3-15周"], 2));
}

// 基线: INV-2 周次片段过滤 multi-segment boundaries。
#[test]
fn scau_inv2_multi_segment_boundaries() {
    assert_eq!((1, 8), scau::parse_week_range(&["", "", "1-4,6-8周"], 2));
}

// 基线: diagnostics identify both supported table layouts and their markers。
#[test]
fn scau_diagnostics_both_layouts() {
    let features = scau::matched_features(&sample());
    for marker in [
        "border-primary",
        "bordercolor-fallback",
        "valign-top-td",
        "head-slice",
        "fullwidth-colon",
    ] {
        assert!(
            features.contains(&format!("scau:{marker}")),
            "missing {marker} in {features:?}"
        );
    }
}

// 基线: INV-7 br split parses 4-line primary cell。
#[test]
fn scau_inv7_br_split_four_lines() {
    let courses = scau::generate(&sample());
    let math = courses
        .iter()
        .filter(|c| c.name == "高等数学")
        .collect::<Vec<_>>();
    assert_eq!(1, math.len());
    assert_eq!("张三", math[0].teacher);
    assert_eq!("六教6A201", math[0].room);
    assert_eq!(1, math[0].day);
}

// 基线: INV-9 半角 parenthesis parity detected as type 1 or 2。
#[test]
fn scau_inv9_halfwidth_parity() {
    let src = sample();
    assert!(src.contains("(单)") || src.contains("(双)"));
    let courses = scau::generate(&src);
    let ds = courses
        .iter()
        .find(|c| c.name == "数据结构")
        .expect("数据结构 course should exist");
    assert_eq!(1, ds.course_type);
    let eng = courses
        .iter()
        .find(|c| c.name == "英语")
        .expect("英语 course should exist");
    assert_eq!(2, eng.course_type);
}

// 基线: INV-10 全角 parenthesis parity detected as type 1 or 2。
#[test]
fn scau_inv10_fullwidth_parity() {
    let src = sample();
    assert!(src.contains("（单）") || src.contains("（双）"));
    let courses = scau::generate(&src);
    let se = courses
        .iter()
        .find(|c| c.name == "软件工程")
        .expect("软件工程 course should exist");
    assert_eq!(2, se.course_type);
}

// 基线: end-to-end primary path yields 12 courses with correct day and node mapping。
#[test]
fn scau_end_to_end_primary_day_node() {
    let courses = parser_for("scau", &sample()).unwrap().courses;
    assert_eq!(12, courses.len());
    let math = courses
        .iter()
        .filter(|c| c.name == "高等数学" && c.day == 1)
        .collect::<Vec<_>>();
    assert_eq!(1, math.len());
    assert_eq!(1, math[0].start_node);
    assert_eq!(2, math[0].end_node);
    let pe = courses
        .iter()
        .filter(|c| c.name == "体育" && c.day == 1)
        .collect::<Vec<_>>();
    assert_eq!(1, pe.len());
    assert_eq!(3, pe[0].start_node);
    assert_eq!(4, pe[0].end_node);
    let cn = courses
        .iter()
        .filter(|c| c.name == "计算机网络")
        .collect::<Vec<_>>();
    assert_eq!(1, cn.len());
    assert_eq!(3, cn[0].day);
    assert_eq!(5, cn[0].start_node);
    assert_eq!(6, cn[0].end_node);
}

// 基线: confidence scores high when all anchors present。
#[test]
fn scau_confidence_high_all_anchors() {
    let conf = scau::confidence(&sample());
    assert!(conf >= 80, "expected high confidence (>=80), got={conf}");
}

// 基线: unrelated HTML yields low confidence。
#[test]
fn scau_unrelated_html_low_confidence() {
    let unrelated =
        "<html><body><table border=\"0\"><tr><td>no courses</td></tr></table></body></html>";
    assert!(scau::confidence(unrelated) < 50);
    assert!(scau::generate(unrelated).is_empty());
}

// 基线: no collision with JwQzParser selector strategy。
#[test]
fn scau_no_qz_collision() {
    let qz_html = "<html><body><div id='kbtable'><table><tr><td><font title='老师'>test</font></td></tr></table></div></body></html>";
    assert!(scau::confidence(qz_html) < 80);
    assert!(scau::generate(qz_html).is_empty());
}

// 基线 JwScauIndexedFallbackTest: indexed old table reads room before weeks and retains empty rows。
#[test]
fn scau_indexed_room_before_weeks_empty_rows() {
    let html = old_table(
        "<tr><td valign='top'></td><td valign='top'></td></tr><tr><td>下午</td><td valign='top'></td><td valign='top'>数学：李老师<br>A101<br>1-3,5周</td></tr>",
        "#000000",
    );
    assert_routes(
        &html,
        &[
            Course::new("数学", "A101", "李老师", 2, 3, 4, 1, 3),
            Course::new("数学", "A101", "李老师", 2, 3, 4, 5, 5),
        ],
    );
}

// 基线: indexed old table name suffix overrides weeks while third line supplies parity。
#[test]
fn scau_indexed_name_suffix_overrides_weeks() {
    let html = old_table(
        "<tr><td valign='top'>机器学习 1-5,9-11：王老师<br>B202<br>1-20周单</td></tr>",
        "#000000",
    );
    let mut a = Course::new("机器学习", "B202", "王老师", 1, 1, 2, 1, 5);
    a.course_type = 1;
    let mut b = Course::new("机器学习", "B202", "王老师", 1, 1, 2, 9, 11);
    b.course_type = 1;
    assert_routes(&html, &[a, b]);
}

// 基线: indexed old table reads parity after the week suffix without a name override。
#[test]
fn scau_indexed_parity_after_week_suffix() {
    let html = old_table(
        "<tr><td valign=top>数学：李老师<br>A101<br>1-5,9-11周单</td><td valign=top>物理：王老师<br>B202<br>1-6周双</td></tr>",
        "#000000",
    );
    let mut a = Course::new("数学", "A101", "李老师", 1, 1, 2, 1, 5);
    a.course_type = 1;
    let mut b = Course::new("数学", "A101", "李老师", 1, 1, 2, 9, 11);
    b.course_type = 1;
    let mut c = Course::new("物理", "B202", "王老师", 2, 1, 2, 2, 6);
    c.course_type = 2;
    assert_routes(&html, &[a, b, c]);
}

// 基线: indexed fallback does not take over paired section layout。
#[test]
fn scau_indexed_not_take_over_paired() {
    let html = "<table border=1 bordercolor='#000000'><tr><td valign=top>2节)</td></tr><tr><td valign=top>数学：李老师<br>1-3,5周<br>A101</td></tr></table>";
    assert_routes(
        html,
        &[
            Course::new("数学", "A101", "李老师", 1, 3, 4, 1, 3),
            Course::new("数学", "A101", "李老师", 1, 3, 4, 5, 5),
        ],
    );
}

// 基线: indexed fallback rejects malformed weeks and other border tables。
#[test]
fn scau_indexed_rejects_malformed_and_other_border() {
    for html in [
        old_table(
            "<tr><td valign=top>错误课：教师<br>A101<br>3-1周</td></tr>",
            "#000000",
        ),
        old_table(
            "<tr><td valign=top>错误课：教师<br>A101<br>1-5周</td></tr>",
            "#ffffff",
        ),
    ] {
        assert!(scau::generate(&html).is_empty(), "html={html}");
    }
}

// 基线 JwScauRemainingNodeBoundsTest: elementRowsAndCourseFieldsKeepExplicitHighNodes。
#[test]
fn scau_bounds_element_high_nodes() {
    let element = |label: &str, timing: &str| -> Vec<Course> {
        let block = format!(
            "<div style='position:relative'><div></div><div></div><div></div><div>数学</div><div>李老师</div><div>班级</div><div>{timing}(1-3周)</div><div>A101</div></div>"
        );
        let html = format!(
            "<div class='el-table__body-wrapper'><table class='el-table__body'><tbody><tr><td>{label}</td><td>{block}</td>{}</tr></tbody></table></div>",
            "<td></td>".repeat(6)
        );
        scau::generate(&html)
    };
    for (first, last) in [(31, 32), (100, 101), (365, 366)] {
        let expected = vec![Course::new("数学", "A101", "李老师", 1, first, last, 1, 3)];
        assert_eq!(
            expected,
            element(&format!("{first}-{last}节"), ""),
            "row label {first}-{last}"
        );
        assert_eq!(
            expected,
            element("1-2节", &format!("{first}-{last}节")),
            "timing {first}-{last}"
        );
    }
}

// 基线: pairedOldTableUsesItsExplicitGroupBeyondThirty。
#[test]
fn scau_bounds_paired_beyond_thirty() {
    let paired = |group: &str| -> Vec<Course> {
        let html = format!(
            "<table border=1 bordercolor='#000000'><tr><td valign=top>{group}节)</td></tr><tr><td valign=top>数学：李老师<br>1-3周<br>A101</td></tr></table>"
        );
        scau::generate(&html)
    };
    assert_eq!(
        vec![Course::new("数学", "A101", "李老师", 1, 61, 62, 1, 3)],
        paired("31")
    );
    assert_eq!(
        vec![Course::new("数学", "A101", "李老师", 1, 365, 366, 1, 3)],
        paired("183")
    );
}

// 基线: invalidExplicitNodesCannotBecomeRowDefaultsOrOverflow。
#[test]
fn scau_bounds_invalid_no_defaults_no_overflow() {
    let element = |label: &str, timing: &str| -> Vec<Course> {
        let block = format!(
            "<div style='position:relative'><div></div><div></div><div></div><div>数学</div><div>李老师</div><div>班级</div><div>{timing}(1-3周)</div><div>A101</div></div>"
        );
        let html = format!(
            "<div class='el-table__body-wrapper'><table class='el-table__body'><tbody><tr><td>{label}</td><td>{block}</td>{}</tr></tbody></table></div>",
            "<td></td>".repeat(6)
        );
        scau::generate(&html)
    };
    for nodes in ["0-1", "2-1", "366-367", "1-2147483648"] {
        assert!(
            element("1-2节", &format!("{nodes}节")).is_empty(),
            "timing {nodes}"
        );
        assert!(
            element(&format!("{nodes}节"), "").is_empty(),
            "label {nodes}"
        );
    }
    for group in ["0", "184", "2147483648"] {
        let html = format!(
            "<table border=1 bordercolor='#000000'><tr><td valign=top>{group}节)</td></tr><tr><td valign=top>数学：李老师<br>1-3周<br>A101</td></tr></table>"
        );
        assert!(scau::generate(&html).is_empty(), "group {group}");
    }
}
