//! JwOldZfParserTest / JwZfRoundTwoOldTest / JwJouAdaptationTest 解析器用例 /
//! JwZfRoundTwoVariantTest 老正方三例 / JwParserRegistryTest zf_old 两例。
//! 基线 b356e2349, 逐字段与顺序断言; host 帧/URL/目录用例归他批, 报告记档。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::old_zf::{confidence, generate, generate_result, matched_features};
use sleepy_jw::registry::{run_factory, select_best, select_best_with, ParserOutput};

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

#[test]
fn g2_general_required_property_uses_five_field_branch() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td><a>大学英语<br>通识必修<br>周一第1,2节{第1-16周}<br>张三<br>A101</a></td></tr></table>"#;
    assert_eq!(
        vec![jc("大学英语", "A101", "张三", 1, 1, 2, 1, 16)],
        generate(html, 0)
    );
}

#[test]
fn g2_sports_required_property_four_fields_has_no_teacher() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td><a>体育<br>体育必<br>周一第1节{第1-16周}<br>操场</a></td></tr></table>"#;
    assert_eq!(
        vec![jc("体育", "操场", "", 1, 1, 1, 1, 16)],
        generate(html, 0)
    );
}

#[test]
fn g2_four_previously_missing_properties_parse_together() {
    let html = r#"<table id="Table1"><tr><td>时间</td><td>星期一</td><td>星期二</td><td>星期三</td><td>星期四</td><td>星期五</td></tr><tr><td>第1节</td><td>&nbsp;</td><td><a>大学英语<br>通识必修<br>周二第1,2节{第1-16周}<br>张老师<br>B203</a></td><td><a>程序设计<br>专业必修<br>周三第1,2节{第2-18周}<br>赵老师<br>D202</a></td><td><a>高等数学<br>学科必修<br>周四第1,2节{第3-15周|单周}<br>王老师<br>A101</a></td><td><a>体育<br>体育必<br>周五第1节{第1-16周}<br>陈老师<br>体育馆</a></td></tr></table>"#;
    let courses = generate(html, 0);
    assert_eq!(4, courses.len());
    assert_eq!(
        vec!["张老师", "赵老师", "王老师", "陈老师"],
        courses
            .iter()
            .map(|c| c.teacher.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(1, courses[2].course_type);
    assert_eq!("体育馆", courses[3].room);
}

#[test]
fn g1_parenthesized_node_range_overrides_header_start() {
    let html = r#"<table id="Table1"><tr><td>第3节</td><td><a>高等数学<br>通识必修<br>周一第5节(01-02节){第1-16周}<br>张老师<br>A101</a></td></tr></table>"#;
    assert_eq!(
        vec![jc("高等数学", "A101", "张老师", 1, 1, 2, 1, 16)],
        generate(html, 0)
    );
}

#[test]
fn g3_type1_property_flag_resets_after_each_course() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td>高等数学 通识必修 {第1-16周} 张老师 A101 大学英语 {第2-16周|单周} 李老师 B202</td></tr></table>"#;
    assert_eq!(
        vec![
            jc("高等数学", "A101", "张老师", 1, 1, 1, 1, 16),
            typed(jc("大学英语", "B202", "李老师", 1, 1, 1, 2, 16), 1)
        ],
        generate(html, 1)
    );
}

#[test]
fn g4_type1_terminal_time_token_keeps_teacher_and_room_empty() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td>高等数学 {第1-16周}</td></tr></table>"#;
    assert_eq!(
        vec![jc("高等数学", "", "", 1, 1, 1, 1, 16)],
        generate(html, 1)
    );
}

#[test]
fn g4_type1_merged_header_and_terminal_time_token_do_not_crash() {
    let html = r#"<table id="Table1"><tr><td>第1,2节</td><td>高等数学 {第1-16周}</td><td>&nbsp;</td><td>&nbsp;</td></tr><tr><td>第三节</td><td>&nbsp;</td><td>大学英语 {第2-16周} 张老师 B-205</td><td>&nbsp;</td></tr></table>"#;
    assert_eq!(
        vec![
            jc("高等数学", "", "", 1, 1, 1, 1, 16),
            jc("大学英语", "B-205", "张老师", 2, 3, 3, 2, 16)
        ],
        generate(html, 1)
    );
}

#[test]
fn g5_blacktab_table_fallback_parses() {
    let html = r#"<table class="blacktab"><tr><td>第1节</td><td><a>高等数学<br>通识必修<br>周一第1,2节{第1-16周}<br>张老师<br>A101</a></td></tr></table>"#;
    assert_eq!(
        vec![jc("高等数学", "A101", "张老师", 1, 1, 2, 1, 16)],
        generate(html, 0)
    );
}

#[test]
fn g5_unidentified_table_uses_first_monday_text_match() {
    let html = r#"<table><tr><td>导航: 首页 选课 成绩</td></tr></table><table><tr><td>第1节</td><td><a>高数<br>周一第1,2节{第1-16周}<br>张老师<br>A101</a></td><td>星期一</td><td>星期二</td></tr></table>"#;
    assert_eq!(
        vec![jc("高数", "A101", "张老师", 1, 1, 2, 1, 16)],
        generate(html, 0)
    );
}

#[test]
fn g6_numeric_merged_node_header_uses_first_segment() {
    let html = r#"<table id="Table1"><tr><td colspan="2">时间</td><td>星期一</td><td>星期二</td><td>星期三</td><td>星期四</td><td>星期五</td></tr><tr><td colspan="2">第一节</td><td><a>高等数学<br>周一第1,2节{第1-16周}<br>张老师<br>A101</a></td><td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td></tr><tr><td colspan="2">第3-4节</td><td>&nbsp;</td><td>&nbsp;</td><td><a>大学英语<br>周三第3,4节{第2-16周|双周}<br>王老师<br>B202</a></td><td>&nbsp;</td><td>&nbsp;</td></tr><tr><td colspan="2">第五节</td><td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td><td><a>大学物理<br>第1-16周<br>李老师<br>C303</a></td><td>&nbsp;</td></tr></table>"#;
    assert_eq!(
        vec![
            jc("高等数学", "A101", "张老师", 1, 1, 2, 1, 16),
            typed(jc("大学英语", "B202", "王老师", 3, 3, 4, 2, 16), 2),
            jc("大学物理", "C303", "李老师", 4, 5, 5, 1, 20)
        ],
        generate(html, 0)
    );
}

#[test]
fn g6_chinese_merged_node_header_uses_first_segment() {
    let html = r#"<table id="Table1"><tr><td colspan="2">时间</td><td>星期一</td><td>星期二</td></tr><tr><td colspan="2">上午</td><td>&nbsp;</td><td>&nbsp;</td></tr><tr><td colspan="2">第一节-第二节</td><td><a>高等数学<br>周一第1,2节{第1-16周}<br>张老师<br>A101</a></td><td>&nbsp;</td></tr><tr><td colspan="2">下午</td><td>&nbsp;</td><td>&nbsp;</td></tr><tr><td colspan="2">第三节-第四节</td><td>&nbsp;</td><td><a>大学物理<br>周二第3,4节{第1-16周|单周}<br>李老师<br>C303</a></td></tr></table>"#;
    assert_eq!(
        vec![
            jc("高等数学", "A101", "张老师", 1, 1, 2, 1, 16),
            typed(jc("大学物理", "C303", "李老师", 2, 3, 4, 1, 16), 1)
        ],
        generate(html, 0)
    );
}

#[test]
fn g7_sunday_tian_alias_maps_to_day_seven() {
    let html = r#"<table id="Table1"><tr><td>第10节</td><td><a>文化地理<br>周天第10节{第17-17周}<br>李老师<br>E110</a></td></tr></table>"#;
    assert_eq!(
        vec![jc("文化地理", "E110", "李老师", 7, 10, 10, 17, 17)],
        generate(html, 0)
    );
}

#[test]
fn g12_comma_step_is_written_to_end_node() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td><a>数据结构<br>周一第1,2节{第1-16周}<br>孙老师<br>D401</a></td></tr></table>"#;
    assert_eq!(
        vec![jc("数据结构", "D401", "孙老师", 1, 1, 2, 1, 16)],
        generate(html, 0)
    );
}

#[test]
fn g12_default_step_is_one() {
    let html = r#"<table id="Table1"><tr><td>第5节</td><td><a>形势与政策<br>{第1-16周}<br>周老师<br>F208</a></td></tr></table>"#;
    assert_eq!(
        vec![jc("形势与政策", "F208", "周老师", 1, 5, 5, 1, 16)],
        generate(html, 0)
    );
}

#[test]
fn composite_property_node_override_and_two_courses_in_one_cell() {
    let html = r#"<table id="Table1"><tr><td colspan="2">时间</td><td>星期一</td><td>星期二</td></tr><tr><td colspan="2">第一节</td><td><a>高等数学<br>通识必修<br>周一第2节(01-02节){第1-16周}<br>张老师<br>A101</a><br><br><a>体育<br>体育必<br>周一第2节{第1-16周}<br>操场</a></td><td>&nbsp;</td></tr><tr><td colspan="2">第二节</td><td>&nbsp;</td><td>&nbsp;</td></tr><tr><td colspan="2">第三节</td><td>&nbsp;</td><td><a>大学英语<br>周一第5,6节{第2-16周|单周}<br>李老师<br>B202</a></td></tr></table>"#;
    assert_eq!(
        vec![
            jc("高等数学", "A101", "张老师", 1, 1, 2, 1, 16),
            jc("体育", "操场", "", 1, 1, 1, 1, 16),
            typed(jc("大学英语", "B202", "李老师", 1, 3, 4, 2, 16), 1)
        ],
        generate(html, 0)
    );
}

const OLD_ZF: &str = r#"<html><head><title>学生个人课表</title></head><body><form name="Form1"><table id="Table1" border="1"><tr><td class="tdtitle">时间</td><td>星期一</td><td>星期二</td><td>星期三</td><td>星期四</td><td>星期五</td></tr><tr><td>第1节</td><td><a href="xxdm.aspx">高等数学<br>{第1-16周}<br>张三<br>A-101</a></td><td></td><td><a href="xxdm.aspx">大学英语<br>{第2-16周}<br>李四<br>B-205</a></td><td></td><td></td></tr><tr><td>第3节</td><td></td><td><a href="xxdm.aspx">数据结构<br>{第1-16周}<br>王五<br>C-102</a></td><td></td><td><a href="xxdm.aspx">大学物理<br>{第1-8周}<br>赵六<br>D-201</a><br><br><a href="xxdm.aspx">选修课<br>{第9-16周}<br>钱七<br>E-305</a></td><td></td></tr></table></form></body></html>"#;

#[test]
fn issue5_table1_extracts_names_rooms_weeks_and_grid_days() {
    let courses = generate(OLD_ZF, 0);
    assert_eq!(5, courses.len());
    assert_eq!("A-101", courses[0].room);
    assert_eq!("张三", courses[0].teacher);
    assert_eq!((1, 16), (courses[0].start_week, courses[0].end_week));
    assert_eq!((1, 8), (courses[3].start_week, courses[3].end_week));
    assert_eq!(1, courses[0].day);
    assert_eq!(3, courses[1].day);
}

#[test]
fn issue5_single_odd_marker_sets_type() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td><a>毛概<br>{第1-15周|单周}<br>甲<br>Z-1</a></td></tr></table>"#;
    assert_eq!(
        vec![typed(jc("毛概", "Z-1", "甲", 1, 1, 1, 1, 15), 1)],
        generate(html, 0)
    );
}

#[test]
fn issue5_chinese_numeral_headers_advance_node_pointer() {
    let html = r#"<table id="Table1"><tr><td>第一节</td><td><a>课程甲<br>{第1-16周}<br>老师甲<br>J-1</a></td><td></td></tr><tr><td>第三节</td><td></td><td><a>课程乙<br>{第1-16周}<br>老师乙<br>J-2</a></td></tr></table>"#;
    assert_eq!(
        vec![
            jc("课程甲", "J-1", "老师甲", 1, 1, 1, 1, 16),
            jc("课程乙", "J-2", "老师乙", 2, 3, 3, 1, 16)
        ],
        generate(html, 0)
    );
}

#[test]
fn issue5_empty_html_returns_empty() {
    assert!(generate("<html><body>空</body></html>", 0).is_empty());
}

#[test]
fn issue5_try_all_parsers_covers_old_zf() {
    assert_eq!(5, select_best(OLD_ZF, None).0.len());
}

#[test]
fn old_grid_retains_rowspan_when_time_does_not_specify_periods() {
    let html = r##"<table id="Table1"><tr><td>第1节</td><td rowspan="3"><a href="#">离散数学<br>{第1-4周}<br>陈老师<br>理科楼305</a></td></tr></table>"##;
    assert_eq!(
        vec![jc("离散数学", "理科楼305", "陈老师", 1, 1, 3, 1, 4)],
        generate(html, 0)
    );
}

#[test]
fn old_zf_one_letter_property_does_not_become_course_name() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td>离散数学 A {第1-4周}(1-2节) 陈老师 理科楼305</td></tr></table>"#;
    assert_eq!(
        vec![jc("离散数学", "理科楼305", "陈老师", 1, 1, 2, 1, 4)],
        generate(html, 1)
    );
}

#[test]
fn lowercase_table_and_kbgrid_selectors_do_not_require_weekday_text() {
    for id in ["table1", "kbgrid_table"] {
        let html = format!(
            r##"<table id="{id}"><tr><td>第1节</td><td><a href="#">离散数学<br>{{第1-4周}}(1-2节)<br>陈老师<br>理科楼305</a></td></tr></table>"##
        );
        assert_eq!(
            vec![jc("离散数学", "理科楼305", "陈老师", 1, 1, 2, 1, 4)],
            generate(&html, 0),
            "{id}"
        );
    }
}

#[test]
fn braced_singleton_creates_actual_single_week() {
    let html = r##"<table id="Table1"><tr><td>第1节</td><td><a href="#">离散数学<br>{第1周}(1-2节)<br>陈老师<br>理科楼305</a></td></tr></table>"##;
    assert_eq!(
        vec![jc("离散数学", "理科楼305", "陈老师", 1, 1, 2, 1, 1)],
        generate(html, 0)
    );
}

#[test]
fn rowspans_reserve_weekdays_across_following_rows_and_expire() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td rowspan="2"><a>数学<br>{第1-4周}<br>甲<br>A</a></td><td><a>物理<br>{第1-4周}<br>乙<br>B</a></td></tr><tr><td>第2节</td><td><a>英语<br>{第5周}<br>丙<br>C</a></td></tr><tr><td>第3节</td><td><a>历史<br>{第6周}<br>丁<br>D</a></td></tr></table>"#;
    assert_eq!(
        vec![
            jc("数学", "A", "甲", 1, 1, 2, 1, 4),
            jc("物理", "B", "乙", 2, 1, 1, 1, 4),
            jc("英语", "C", "丙", 2, 2, 2, 5, 5),
            jc("历史", "D", "丁", 1, 3, 3, 6, 6)
        ],
        generate(html, 0)
    );
}

#[test]
fn class_table_six_teacher_is_distinct_from_room() {
    let html = r##"<table id="Table6"><tr><td>第1节</td><td rowspan="2"><a href="#">离散数学<br>1-5单(1-2节)<br>陈老师<br>理科楼305</a></td></tr></table>"##;
    assert_eq!(
        vec![typed(
            jc("离散数学", "理科楼305", "陈老师", 1, 1, 2, 1, 5),
            1
        )],
        generate(html, 0)
    );
}

#[test]
fn class_table_six_slash_layout_uses_festival_and_source_span() {
    let html = r##"<table id="Table6"><tr><td><span class="festival">3</span></td><td rowspan="2"><a href="#">离散数学<br>2节/单周(1-5)<br>陈老师<br>理科楼305</a></td></tr></table>"##;
    assert_eq!(
        vec![typed(
            jc("离散数学", "理科楼305", "陈老师", 1, 3, 4, 1, 5),
            1
        )],
        generate(html, 0)
    );
}

#[test]
fn generic_zf_falls_back_to_second_old_layout() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td>离散数学 A {第1-4周}(1-2节) 陈老师 理科楼305</td></tr></table>"#;
    assert_eq!(
        vec![jc("离散数学", "理科楼305", "陈老师", 1, 1, 2, 1, 4)],
        generate(html, 0)
    );
}

#[test]
fn jou_synthetic_table1_parses_all_six_course_fields() {
    let courses = generate(&fixture("jw/fixtures/jou/jou_zf_kbcx_table.html"), 0);
    assert_eq!(6, courses.len());
    let find = |name: &str| courses.iter().find(|c| c.name == name).unwrap();
    assert_eq!(
        &jc("高等数学(下)", "定海楼A201", "张三丰", 1, 1, 1, 1, 16),
        find("高等数学(下)")
    );
    assert_eq!(
        &typed(jc("体育(三)", "田径场", "王五", 2, 2, 2, 1, 16), 1),
        find("体育(三)")
    );
    assert_eq!(
        &typed(jc("大学英语(四)", "文通楼305", "李四", 3, 3, 4, 1, 16), 2),
        find("大学英语(四)")
    );
    assert_eq!(
        &jc("海洋科学导论", "海洋楼110", "", 4, 5, 5, 1, 16),
        find("海洋科学导论")
    );
    assert_eq!(
        &jc("形势与政策", "报告厅", "陈甲", 5, 9, 10, 1, 8),
        find("形势与政策")
    );
    assert_eq!(
        &typed(jc("就业指导", "教学楼B204", "周乙", 5, 9, 10, 9, 16), 1),
        find("就业指导")
    );
}

#[test]
fn registry_zf_old_login_attempts_are_zero() {
    let (best, attempts) = select_best(
        &fixture("jw_fixtures/detection-pages/zf-old-login.html"),
        None,
    );
    assert!(best.is_empty());
    assert!(attempts
        .iter()
        .any(|a| a.parser_name == "JwOldZfParser(type=0)" && a.course_count == 0));
}

#[test]
fn registry_zf_old_xskbcx_has_old_zf_winner() {
    let (best, attempts) = select_best(
        &fixture("jw_fixtures/detection-pages/zf-old-xskbcx-courses.html"),
        None,
    );
    assert!(best.len() >= 5);
    let winner = attempts
        .iter()
        .filter(|a| a.course_count > 0)
        .max_by_key(|a| a.confidence)
        .unwrap();
    assert!(winner.parser_name.contains("JwOldZfParser"));
}

const SINGLE_ZHOU_TIME_HTML: &str = r#"<table id="Table1"><tr><td>第1节</td><td><a>高等数学<br>{第1-16周}<br>张老师<br>A101</a></td><td><a>离散数学<br>周<br>陈老师<br>B202</a></td></tr></table>"#;

#[test]
fn single_zhou_time_aborts_candidate_and_discards_prior_courses() {
    // Android JwOldZfParser.kt:233-234 的 substring(0, 2) 在单字周上抛错,
    // JwParserRegistry.kt:286-300 记录该候选零课程和异常, 不返回前序好课。
    let exception = "StringIndexOutOfBoundsException: begin 0, end 2, length 1";
    assert_eq!(
        generate_result(SINGLE_ZHOU_TIME_HTML, 0),
        Err(exception.to_string())
    );
    let output = run_factory("zf", SINGLE_ZHOU_TIME_HTML);
    assert_eq!(output.courses.len(), 0);
    assert_eq!(output.exception.as_deref(), Some(exception));
    assert_eq!(generate(SINGLE_ZHOU_TIME_HTML, 0), Vec::<Course>::new());

    let repaired = SINGLE_ZHOU_TIME_HTML.replace("<br>周<br>", "<br>周二<br>");
    assert_eq!(
        generate_result(&repaired, 0),
        Ok(vec![
            jc("高等数学", "A101", "张老师", 1, 1, 1, 1, 16),
            jc("离散数学", "B202", "陈老师", 2, 1, 1, 1, 20),
        ])
    );
}

#[test]
fn single_zhou_time_failure_propagates_through_class_table_rewrite() {
    // JwZfVariantHtml.kt:36-51 不捕获老正方解析异常。
    for table_id in ["Table6", "table6"] {
        let html = SINGLE_ZHOU_TIME_HTML.replace("Table1", table_id);
        for ty in ["zf", "zf_cls"] {
            let output = run_factory(ty, &html);
            assert_eq!(output.courses.len(), 0, "{table_id}/{ty}");
            assert_eq!(
                output.exception.as_deref(),
                Some("StringIndexOutOfBoundsException: begin 0, end 2, length 1"),
                "{table_id}/{ty}"
            );
        }
    }
}

#[test]
fn single_zhou_time_does_not_fail_another_parser_candidate() {
    let html = format!(
        r#"{SINGLE_ZHOU_TIME_HTML}<table id="kbtable"><tr><td>第一节</td><td>
        <div class="kbcontent">备选课程<br><font title="教师">王老师</font><br>
        <font title="教室">C303</font><br><font title="周次(节次)">1-8(周)[1-2节]</font>
        </div></td></tr></table>"#
    );
    let (best, attempts) = select_best_with(&html, Some("zf"), |ty, source| match ty {
        "zf" | "qz" => run_factory(ty, source),
        _ => ParserOutput::default(),
    });
    assert_eq!(best, vec![jc("备选课程", "C303", "王老师", 1, 1, 2, 1, 8)]);
    let failed = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("zf"))
        .unwrap();
    assert_eq!(failed.course_count, 0);
    assert_eq!(
        failed.exception.as_deref(),
        Some("StringIndexOutOfBoundsException: begin 0, end 2, length 1")
    );
    let other = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("qz"))
        .unwrap();
    assert_eq!(other.course_count, 1);
    assert_eq!(other.exception, None);
}

// fix1 F6: 基线 JwOldZfParser.kt:114 属性分支 split.size==3 时读 split[4]
// 抛 IndexOutOfBoundsException, 整次 generateCourseList 异常终止, 已积累的
// 前序课程一并丢弃; 经 registry exception 字段输出(cf_new 先例), 禁部分课表。
#[test]
fn f6_three_field_property_block_aborts_whole_page_with_exception() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td><a>高等数学<br>通识必修<br>周一第1,2节{第1-16周}<br>张老师<br>A101</a></td><td><a>大学英语<br>必修<br>周二第1,2节{第1-16周}</a></td></tr><tr><td>第3节</td><td><a>大学物理<br>{第1-8周}<br>李老师<br>C303</a></td><td></td></tr></table>"#;
    let output = run_factory("zf", html);
    let exception = output.exception.expect("zf attempt exception");
    assert!(
        exception.starts_with("IndexOutOfBoundsException:"),
        "{exception}"
    );
    assert!(output.courses.is_empty(), "异常终止须丢弃已积累课程");
    assert!(generate_result(html, 0).is_err());
    // type=1 走 parseImportBean1, 不经该异常点。
    let retry = run_factory("zf_1", html);
    assert!(retry.exception.is_none());
}

// fix1 F6: 基线 JwOldZfParser.kt:255-257 "节/" 位于时间串串首时
// substring(numLocate-1, numLocate) 即 substring(-1,0) 抛
// StringIndexOutOfBoundsException; 前序课程一并丢弃, 异常先于 ifEmpty 重试。
#[test]
fn f6_leading_period_slash_aborts_whole_page_with_exception() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td><a>高等数学<br>{第1-16周}<br>张老师<br>A101</a></td><td><a>离散数学<br>节/周(1-5)<br>陈老师<br>B202</a></td></tr></table>"#;
    let output = run_factory("zf", html);
    let exception = output.exception.expect("zf attempt exception");
    assert!(
        exception.starts_with("StringIndexOutOfBoundsException:"),
        "{exception}"
    );
    assert!(output.courses.is_empty(), "异常终止须丢弃已积累课程");
}

// fix2 F6: Table6/table6 重写通路同样直调老正方 generateCourseList,
// 基线 JwZfVariantHtml.kt:36-51 异常一路上抛。zf 与 zf_cls 两个注册键
// 都必须透出 exception 且零课程, 不得把异常收敛成正常空表。
#[test]
fn f6_table6_three_field_property_aborts_both_registry_routes() {
    let html = r#"<table id="Table6"><tr><td>第1节</td><td><a>高等数学<br>通识必修<br>周一第1,2节{第1-16周}<br>张老师<br>A101</a></td><td><a>大学英语<br>必修<br>周二第1,2节{第1-16周}</a></td></tr><tr><td>第3节</td><td><a>大学物理<br>{第1-8周}<br>李老师<br>C303</a></td><td></td></tr></table>"#;
    for ty in ["zf", "zf_cls"] {
        let output = run_factory(ty, html);
        let exception = output
            .exception
            .unwrap_or_else(|| panic!("{ty} Table6 exception"));
        assert_eq!(
            exception, "IndexOutOfBoundsException: Index 4 out of bounds for length 3",
            "{ty}"
        );
        assert!(output.courses.is_empty(), "{ty} 异常终止须丢弃已积累课程");
    }
}

#[test]
fn f6_table6_leading_period_slash_aborts_both_registry_routes() {
    let html = r#"<table id="table6"><tr><td>第1节</td><td><a>高等数学<br>{第1-16周}<br>张老师<br>A101</a></td><td><a>离散数学<br>节/周(1-5)<br>陈老师<br>B202</a></td></tr></table>"#;
    for ty in ["zf", "zf_cls"] {
        let output = run_factory(ty, html);
        let exception = output
            .exception
            .unwrap_or_else(|| panic!("{ty} Table6 exception"));
        assert!(
            exception.starts_with("StringIndexOutOfBoundsException:"),
            "{ty}: {exception}"
        );
        assert!(output.courses.is_empty(), "{ty} 异常终止须零课程");
    }
}

#[test]
fn f6_table6_empty_result_is_success_distinct_from_exception() {
    let html = r#"<table id="Table6"><tr><td>第1节</td><td></td></tr></table>"#;
    for ty in ["zf", "zf_cls"] {
        let output = run_factory(ty, html);
        assert!(output.exception.is_none(), "{ty} 正常空表不得冒充异常");
        assert!(output.courses.is_empty());
    }
}

// fix1 F7: 基线 courseSource.length 是 UTF-16 单元数(JwOldZfParser.kt:71/80)。
// 无节次行头页面里, 单 emoji 单元格 length=2 过首守卫并消费一个星期列位,
// 后续课程落 day 2; chars 标量口径 length=1 跳过该格, 课程错落在 day 1。
#[test]
fn f7_supplementary_cell_consumes_weekday_column() {
    let html = r#"<table id="Table1"><tr><td>🍎</td><td>离散数学 A {第1-4周}(1-2节) 陈老师 理科楼305</td></tr></table>"#;
    assert_eq!(
        vec![jc("离散数学", "理科楼305", "陈老师", 2, 1, 2, 1, 4)],
        generate(html, 1),
        "单 emoji UTF-16 length=2 应过守卫消费列位"
    );
}

// fix1 F7: 合同锁(修前即绿, 如实记档): 有节次行头时首守卫放行,
// 列位消费发生在第二守卫之前, emoji 格两口径都消费 day 1, 课程落 day 2;
// is_course_property(:339) 的 all-ASCII-letter 约束与 countStr needle 恒
// "Center"(6 单元, findIndex==length-1 仅空 haystack 成立)使这两处长度
// 口径无可观测行为分叉。本锁 emoji 混入行标记片段与课程名时全字段不回退。
#[test]
fn f7_supplementary_text_keeps_center_day_count_and_fields() {
    let html = r#"<table id="Table1"><tr><td>第1节</td><td>🍎</td><td align="Center"><a>🍎数学<br>{第1-16周}<br>张老师<br>A101</a></td></tr></table>"#;
    assert_eq!(
        vec![jc("🍎数学", "A101", "张老师", 2, 1, 1, 1, 16)],
        generate(html, 0)
    );
}

// fix1 F7: 合同锁: 单 emoji 单元格过守卫后进 parseImportBean1, 无时间 token
// 不产课(基线同样空), 但列位已被消费; type=1 无重试。
#[test]
fn f7_bare_supplementary_cell_yields_no_course_but_occupies_column() {
    let html = r#"<table id="Table1"><tr><td>🍎</td></tr></table>"#;
    assert!(generate(html, 1).is_empty());
}

#[test]
fn old_zf_static_confidence_and_features_match_baseline() {
    assert_eq!(100, confidence(OLD_ZF));
    assert_eq!(
        vec!["id=Table1", "<a>课程链接", "{第N-M周}"],
        matched_features(OLD_ZF)
    );
    assert_eq!(0, confidence("<html></html>"));
    assert!(matched_features("<html></html>").is_empty());
}

#[test]
fn zf_old_oracle_ten_cases() {
    for (path, ty) in [
        ("jw_fixtures/zf-old-table1/standard_single_course.html", 0),
        ("jw_fixtures/zf-old-table1/standard_multi_course.html", 0),
        ("jw_fixtures/zf-old-table1/property_row_extended.html", 0),
        ("jw_fixtures/zf-old-table1/abnormal_br3.html", 0),
        ("jw_fixtures/zf-old-table1/digit_headers.html", 0),
        (
            "jw_fixtures/zf-old-variants/course_property_with_node_override.html",
            0,
        ),
        (
            "jw_fixtures/zf-old-variants/blacktab_merged_node_header.html",
            0,
        ),
        ("jw_fixtures/zf-old-variants/zf_1_space_separated.html", 1),
        ("jw_fixtures/zf-old-table1/empty_table.html", 0),
        ("jw_fixtures/zf-old-table1/login_page.html", 0),
    ] {
        assert_expected(
            &path.replace(".html", ".expected.json"),
            &generate(&fixture(path), ty),
        );
    }
}
