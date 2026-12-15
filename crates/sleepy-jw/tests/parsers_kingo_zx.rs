//! JwKingoZxParser.kt(154 行, b356e2349)直译: Kingosoft 正选报告(五/七列表)
//! + 旧星期网格(#xkinfo/#reportArea), mytable 走 core parseKingoSuperHtml。
//!   测试: JwKingoZxParserTest(8, 帧遍历断言归宿主记录) / JwKingoZxReportMetadataTest 8 /
//!   ExplicitPeriod zx 3 / KingoFallbackAuditTest zx 10(另 6 例 scau 非本族)。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::parsers::kingo_zx;
use sleepy_jw::registry::{parser_for, select_best};

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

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

fn credit(mut course: Course, value: f32) -> Course {
    course.credit = value;
    course
}

/// 正选报告行: 11 列 pageRpt / 13 列 reportArea。
fn report(id: &str, timing: &str, credit_text: &str, name: &str, teacher: &str) -> String {
    let mut cells = vec!["<td></td>".to_string(); if id == "reportArea" { 13 } else { 11 }];
    cells[1] = format!("<td>[EX01]{name}</td>");
    cells[2] = format!("<td>{credit_text}</td>");
    cells[4] = format!("<td>{teacher}</td>");
    let last = cells.len() - 1;
    cells[last] = format!("<td><font>{timing}</font></td>");
    format!(
        "<div id='{id}'><table><tr style='height:20px'>{}</tr></table><span>选定</span></div>",
        cells.concat()
    )
}

fn weeks_of(courses: &[Course]) -> Vec<i32> {
    let mut weeks: Vec<i32> = courses
        .iter()
        .flat_map(|c| {
            (c.start_week..=c.end_week).filter(|w| c.course_type == 0 || w % 2 == c.course_type % 2)
        })
        .collect();
    weeks.sort_unstable();
    weeks.dedup();
    weeks
}

/// KingoFallbackAuditTest 口径: 全字段 occurrence 集合。
fn actual(courses: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = courses
        .iter()
        .flat_map(|c| {
            (c.start_week..=c.end_week)
                .filter(|w| c.course_type == 0 || w % 2 == c.course_type % 2)
                .flat_map(|w| {
                    (c.start_node..=c.end_node).map(move |n| {
                        format!(
                            "{}|{}|{}|{w}|{}|{n}|{}",
                            c.name, c.room, c.teacher, c.day, c.credit
                        )
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect();
    out.sort();
    out
}

fn want(
    name: &str,
    teacher: &str,
    room: &str,
    day: i32,
    nodes: &[i32],
    weeks: &[i32],
    credit_value: f32,
) -> Vec<String> {
    let mut out: Vec<String> = weeks
        .iter()
        .flat_map(|w| {
            nodes
                .iter()
                .map(move |n| format!("{name}|{room}|{teacher}|{w}|{day}|{n}|{credit_value}"))
        })
        .collect();
    out.sort();
    out
}

fn zx_routes(html: &str) -> Vec<Course> {
    let courses = parser_for("kg_zx", html).expect("kg_zx registered").courses;
    assert_eq!(courses, select_best(html, Some("kg_zx")).0);
    let draft = JwImportDraftSnapshot {
        school: sleepy_jw::catalog::School::new("t", "教务依赖回归", "", Some("kg_zx")),
        courses: courses.clone(),
        ..Default::default()
    };
    assert_eq!(
        courses,
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&draft))
            .expect("草稿往返")
            .courses
    );
    courses
}

// ══ JwKingoZxParserTest ══

#[test]
fn report_rows_follow_upstream_fields() {
    let html = fixture("jw/kingo-zx/kingo_zx_sample.html");
    let courses = kingo_zx::generate(&html);
    assert_eq!(2, courses.len());
    let first = &courses[0];
    assert_eq!(
        ("线性代数", "赵老师", "XB309"),
        (
            first.name.as_str(),
            first.teacher.as_str(),
            first.room.as_str()
        )
    );
    assert_eq!(
        (1, 5, 6, 1, 16),
        (
            first.day,
            first.start_node,
            first.end_node,
            first.start_week,
            first.end_week
        )
    );
    assert_eq!(3, courses[1].day);
    assert_eq!(90, kingo_zx::confidence(&html));
}

#[test]
fn grid_keeps_sparse_weeks_and_section_range() {
    let html = r#"<table id='mytable'><tr><td>节次</td>
        <td class='td'><div>数据结构<br>钱老师<br>5,7,9,13-16,1-18 单[5-6]<br>教2-301</div></td>
        <td class='td'><div>大学英语<br>孙老师<br>2-8 双[1-2]<br>教1-102</div></td>
        </tr></table>"#;
    let courses = kingo_zx::generate(html);
    assert!(courses.iter().any(|c| c.name == "数据结构"
        && c.room == "教2-301"
        && c.day == 1
        && c.start_node == 5
        && c.end_node == 6));
    assert!(courses.iter().any(|c| c.name == "大学英语"
        && c.day == 2
        && c.course_type == 2
        && c.start_week == 2
        && c.end_week == 8));
    assert!(!courses.iter().any(|c| c.name == "数据结构"
        && c.start_week <= 10
        && c.end_week >= 10
        && c.course_type == 0));
}

#[test]
fn report_accepts_every_weekday_spelling() {
    for (index, label) in ["周一", "周二", "周三", "周四", "周五", "周六", "周日"]
        .iter()
        .enumerate()
    {
        let mut cells = vec!["<td></td>".to_string(); 11];
        cells[1] = "<td>[A01]数学</td>".to_string();
        cells[10] = format!("<td>1-16周 {label} 5-6节/教室</td>");
        let html = format!("<table id='pageRpt'><tr><td><table></table><table><tr>{}</tr></table></td></tr></table>", cells.concat());
        let courses = kingo_zx::generate(&html);
        assert_eq!(1, courses.len(), "{label}");
        assert_eq!(index as i32 + 1, courses[0].day, "{label}");
    }
}

#[test]
fn report_accepts_day_section_weeks_order_from_upstream_code() {
    let mut cells = vec!["<td></td>".to_string(); 11];
    cells[1] = "<td>[A02]物理</td>".to_string();
    cells[10] = "<td>星期四 3-4节 1-16周/教室A<br>周日 5-6节 2-14周 双/教室B</td>".to_string();
    let html = format!(
        "<table id='pageRpt'><tr><td><table></table><table><tr>{}</tr></table></td></tr></table>",
        cells.concat()
    );
    let courses = kingo_zx::generate(&html);
    assert_eq!(2, courses.len());
    assert_eq!(
        (4, 1, 16),
        (courses[0].day, courses[0].start_week, courses[0].end_week)
    );
    assert_eq!(
        (7, 2, 14, 2),
        (
            courses[1].day,
            courses[1].start_week,
            courses[1].end_week,
            courses[1].course_type
        )
    );
}

#[test]
fn empty_weekday_column_does_not_shift_later_grid_courses() {
    let html = r#"<table id='mytable'><tr><td>节次</td><td>空星期一</td>
        <td class='td'><div>体育<br>李老师<br>1-8[傍晚]<br>操场</div></td></tr></table>"#;
    let course = kingo_zx::generate(html);
    assert_eq!(1, course.len());
    assert_eq!(
        (2, 9, 9, "操场"),
        (
            course[0].day,
            course[0].start_node,
            course[0].end_node,
            course[0].room.as_str()
        )
    );
}

#[test]
fn no_header_grid_keeps_monday_and_blank_tuesday_positions() {
    let html = r#"<table id='mytable'><tr>
        <td class='td'><div>周一课<br>甲老师<br>1-8[1-2]<br>A101</div></td>
        <td></td><td class='td'><div>周三课<br>乙老师<br>1-8[3-4]<br>C303</div></td>
        <td></td><td></td><td></td><td></td></tr></table>"#;
    let courses = kingo_zx::generate(html);
    assert!(courses
        .iter()
        .any(|c| c.name == "周一课" && c.day == 1 && c.start_node == 1));
    assert!(courses
        .iter()
        .any(|c| c.name == "周三课" && c.day == 3 && c.start_node == 3));
}

#[test]
fn unsupported_fixture_and_expired_login_yield_no_courses() {
    let unsupported = "<div id='pageRpt'><table><tr><td>高等数学</td><td>张三</td><td>1-8周</td><td>六教</td></tr></table></div>";
    assert!(kingo_zx::generate(unsupported).is_empty());
    let expired = "<html><form action='/login'><input type='password'/></form></html>";
    assert!(kingo_zx::generate(expired).is_empty());
    assert_eq!(0, kingo_zx::confidence(expired));
}

#[test]
fn generic_selection_routes_captured_kingo_report() {
    let html = fixture("jw/kingo-zx/kingo_zx_sample.html");
    let (courses, attempts) = select_best(&html, None);
    assert_eq!(2, courses.len());
    assert_eq!("线性代数", courses[0].name);
    assert!(attempts
        .iter()
        .any(|a| a.ty.as_deref() == Some("kingo_zx") && a.course_count == 2));
}

// ══ JwKingoZxReportMetadataTest ══

#[test]
fn page_rpt_keeps_plain_teacher_and_credit_rather_than_only_anchor_names() {
    let html = report(
        "pageRpt",
        "[1-8周]星期三[3-4节]/A101",
        "2.5",
        "实验",
        "张老师[T01]",
    );
    assert_eq!(
        vec![credit(
            typed(jc("实验", "A101", "张老师", 3, 3, 4, 1, 8), 0),
            2.5
        )],
        kingo_zx::generate(&html)
    );
}

#[test]
fn report_area_uses_thirteenth_column_and_en_space_room_delimiter() {
    let html = report(
        "reportArea",
        "[1-7周单]周日[5-6节]\u{2002}A101<br>[10-12周双]周二[7节]\u{2002}B202",
        "2.5",
        "实验",
        "张老师[T01]",
    );
    assert_eq!(
        vec![
            credit(typed(jc("实验", "A101", "张老师", 7, 5, 6, 1, 7), 1), 2.5),
            credit(typed(jc("实验", "B202", "张老师", 2, 7, 7, 10, 12), 2), 2.5),
        ],
        kingo_zx::generate(&html)
    );
}

#[test]
fn positive_selection_report_accepts_day_section_parity_weeks_token_order() {
    let html = report(
        "pageRpt",
        "六 1-2节 双 [2-8周]/C303",
        "2.5",
        "实验",
        "张老师[T01]",
    );
    assert_eq!(
        vec![credit(
            typed(jc("实验", "C303", "张老师", 6, 1, 2, 2, 8), 2),
            2.5
        )],
        kingo_zx::generate(&html)
    );
}

#[test]
fn online_name_suffix_preserves_online_location_when_source_omits_room() {
    let html = report(
        "pageRpt",
        "[1-8周]星期一[1-2节]",
        "2.5",
        "在线课m",
        "张老师[T01]",
    );
    assert_eq!(
        vec![credit(jc("在线课m", "在线", "张老师", 1, 1, 2, 1, 8), 2.5)],
        kingo_zx::generate(&html)
    );
}

#[test]
fn report_credits_are_always_finite_and_nonnegative() {
    for credit_text in ["invalid", "NaN", "Infinity", "-1"] {
        let html = report(
            "pageRpt",
            "[1-8周]星期三[3-4节]/A101",
            credit_text,
            "实验",
            "张老师[T01]",
        );
        assert_eq!(
            vec![jc("实验", "A101", "张老师", 3, 3, 4, 1, 8)],
            kingo_zx::generate(&html),
            "{credit_text}"
        );
    }
}

#[test]
fn single_parity_marker_inside_report_week_list_filters_every_fragment() {
    for id in ["pageRpt", "reportArea"] {
        let html = report(
            id,
            "[1-5单周,8-12周]星期三[3-4节]/A101",
            "2.5",
            "实验",
            "张老师[T01]",
        );
        let courses = kingo_zx::generate(&html);
        assert_eq!(vec![1, 3, 5, 9, 11], weeks_of(&courses), "{id}");
        assert!(courses
            .iter()
            .all(|c| c.name == "实验" && c.teacher == "张老师" && c.room == "A101"));
        assert_eq!(
            weeks_of(&courses),
            weeks_of(&select_best(&html, Some("kingo_zx")).0),
            "{id}"
        );
    }
}

#[test]
fn mixed_report_parity_markers_keep_local_week_semantics() {
    let html = report(
        "pageRpt",
        "[1-5单周,8-12双周]星期三[3-4节]/A101",
        "2.5",
        "实验",
        "张老师[T01]",
    );
    assert_eq!(
        vec![1, 3, 5, 8, 10, 12],
        weeks_of(&kingo_zx::generate(&html))
    );
}

#[test]
fn middle_grid_marker_remains_local_to_its_week_fragment() {
    let html = r#"<div id="xkinfo"><table><tr><td class="td"><div>
        实验<br>张老师<br>1-5单周,8-12周[3-4节]<br>A101</div></td><td></td></tr></table></div>"#;
    assert_eq!(
        vec![1, 3, 5, 8, 9, 10, 11, 12],
        weeks_of(&kingo_zx::generate(html))
    );
}

// ══ JwKingoExplicitPeriodTest(zx 三例) ══

#[test]
fn positive_selection_report_retains_explicit_high_periods() {
    let cells = vec!["<td></td>"; 11];
    let mut cells = cells.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    cells[1] = "<td>[C01]实验课</td>".to_string();
    cells[2] = "<td>2.5</td>".to_string();
    cells[4] = "<td>王老师[T01]</td>".to_string();
    cells[10] = "<td>[1-3周]星期五[31-32节]/C303</td>".to_string();
    let html = format!(
        "<div id='pageRpt'><table><tr>{}</tr></table></div>",
        cells.concat()
    );
    assert_eq!(
        vec![credit(jc("实验课", "C303", "王老师", 5, 31, 32, 1, 3), 2.5)],
        kingo_zx::generate(&html)
    );
}

#[test]
fn legacy_grid_retains_explicit_high_periods() {
    let html = r#"<div id="xkinfo"><table><tr><td class="td"><div>
        夜校课<br>赵老师<br>2-4[31-32]<br>D404</div></td><td></td></tr></table></div>"#;
    assert_eq!(
        vec![jc("夜校课", "D404", "赵老师", 1, 31, 32, 2, 4)],
        kingo_zx::generate(html)
    );
}

#[test]
fn legacy_grid_does_not_replace_an_overflowing_end_period_with_the_start() {
    let html = r#"<div id="xkinfo"><table><tr><td class="td"><div>
        无效课<br>教师<br>1-2[1-2147483648]<br>A101</div></td><td></td></tr></table></div>"#;
    assert!(kingo_zx::generate(html).is_empty());
}

// ══ KingoFallbackAuditTest(zx 分片) ══

fn audit_report(
    name: &str,
    timing: &str,
    column: usize,
    credit_text: &str,
    teacher: &str,
) -> String {
    let mut cells = vec!["<td></td>".to_string(); column + 1];
    cells[0] = "<td>选定</td>".to_string();
    cells[1] = format!("<td>[C01]{name}</td>");
    cells[2] = format!("<td>{credit_text}</td>");
    cells[4] = format!("<td>{teacher}</td>");
    cells[column] = format!("<td>{timing}</td>");
    format!(
        "<table><tbody><tr style='height:20px'>{}</tr></tbody></table>",
        cells.concat()
    )
}

fn audit(name: &str, timing: &str) -> String {
    audit_report(name, timing, 10, "3.5", "陈师[T1]")
}

#[test]
fn page_rpt_original_branch_retains_full_fields_and_sparse_weeks() {
    let html = format!(
        "<div id='pageRpt'>{}</div>",
        audit("线性代数", "[1-3,7-9周]星期一[1-2节]/A101")
    );
    assert_eq!(
        want(
            "线性代数",
            "陈师",
            "A101",
            1,
            &[1, 2],
            &[1, 2, 3, 7, 8, 9],
            3.5
        ),
        actual(&zx_routes(&html))
    );
}

#[test]
fn page_rpt_global_parity_applies_to_every_sparse_fragment() {
    let html = format!(
        "<div id='pageRpt'>{}</div>",
        audit("数学m", "[1-5,8-12单周]星期三[3-4节]/")
    );
    assert_eq!(
        want("数学m", "陈师", "在线", 3, &[3, 4], &[1, 3, 5, 9, 11], 3.5),
        actual(&zx_routes(&html))
    );
}

#[test]
fn alternate_page_rpt_applies_global_parity_but_keeps_explicit_singleton_weeks() {
    let html = format!(
        "<div id='pageRpt'>{}</div>",
        audit("离散数学", "二 3-4节 单 [2,4-8周]/B201")
    );
    assert_eq!(
        want("离散数学", "陈师", "B201", 2, &[3, 4], &[2, 5, 7], 3.5),
        actual(&zx_routes(&html))
    );
}

#[test]
fn report_area_font_branch_retains_en_space_room_and_sunday() {
    let html = format!(
        "<div id='reportArea'>{}</div>",
        audit_report(
            "物理",
            "<font>[2-8双周]周日[5-6节]\u{2002}实验室</font>",
            12,
            "2",
            "陈师[T1]"
        )
    );
    assert_eq!(
        want("物理", "陈师", "实验室", 7, &[5, 6], &[2, 4, 6, 8], 2.0),
        actual(&zx_routes(&html))
    );
}

#[test]
fn one_report_container_retains_every_valid_sibling_table() {
    let html = format!(
        "<div id='pageRpt'>{}{}</div>",
        audit("数学", "[1-1周]星期一[1-2节]/A"),
        audit_report("英语", "[2-2周]星期五[3-4节]/B", 10, "1", "李师[T2]")
    );
    let mut expected = want("数学", "陈师", "A", 1, &[1, 2], &[1], 3.5);
    expected.extend(want("英语", "李师", "B", 5, &[3, 4], &[2], 1.0));
    expected.sort();
    assert_eq!(expected, actual(&zx_routes(&html)));
}

#[test]
fn report_area_comma_separated_nodes_keep_their_gap() {
    let html = format!(
        "<div id='reportArea'>{}</div>",
        audit_report(
            "实验",
            "<font>[1,3-4周]周五[1,3节]\u{2002}A</font>",
            12,
            "3.5",
            "陈师[T1]"
        )
    );
    assert_eq!(
        want("实验", "陈师", "A", 5, &[1, 3], &[1, 3, 4], 3.5),
        actual(&zx_routes(&html))
    );
}

#[test]
fn malformed_report_week_fragments_invalidate_their_whole_arrangement() {
    for weeks in ["1-2,bad", "1-2,0", "1-2,9-3", "1-2,2147483648"] {
        let html = format!(
            "<div id='pageRpt'>{}</div>",
            audit("数学", &format!("[{weeks} 周]星期一[1-2节]/A"))
        );
        assert!(zx_routes(&html).is_empty(), "{weeks}");
    }
}

#[test]
fn mytable_compact_marker_does_not_leak_to_the_next_weekday_cell() {
    let html = r#"<table id='mytable'><tr><td class='td'>
        <div class='div1'><span class='xkinfo'>&nbsp;</span></div>
        <div>数据结构&nbsp;王师 1-3周[1-2]&nbsp;A101</div></td>
        <td class='td'><div>英语<br>李师<br>2-6双周[3-4]<br>B202</div></td></tr></table>"#;
    let mut expected = want("数据结构", "王师", "A101", 1, &[1, 2], &[1, 2, 3], 0.0);
    expected.extend(want("英语", "李师", "B202", 2, &[3, 4], &[2, 4, 6], 0.0));
    expected.sort();
    assert_eq!(expected, actual(&zx_routes(html)));
}

#[test]
fn malformed_mytable_week_fragments_invalidate_their_whole_arrangement() {
    let html = "<table id='mytable'><tr><td class='td'><div>数学<br>王师<br>1-2,bad周[1-2]<br>A</div></td></tr></table>";
    assert!(zx_routes(html).is_empty());
}

#[test]
fn bad_report_cannot_prevent_independent_grid_fallback() {
    let html = format!(
        "<div id='pageRpt'>{}</div>{}",
        audit("坏课", "[bad周]星期一[1-2节]/A"),
        "<table id='mytable'><tr><td class='td'><div>保留课<br>王师<br>1-2周[1-2]<br>B</div></td></tr></table>"
    );
    assert_eq!(
        want("保留课", "王师", "B", 1, &[1, 2], &[1, 2], 0.0),
        actual(&zx_routes(&html))
    );
}

#[test]
fn long_explicit_week_lists_are_not_truncated_at_an_assumed_semester_length() {
    let html = format!(
        "<div id='pageRpt'>{}</div>",
        audit("数学", "[31,61周]星期一[1-2节]/A")
    );
    assert_eq!(
        want("数学", "陈师", "A", 1, &[1, 2], &[31, 61], 3.5),
        actual(&zx_routes(&html))
    );
    let grid = "<table id='mytable'><tr><td class='td'><div>英语<br>李师<br>61周[3-4]<br>B</div></td></tr></table>";
    assert_eq!(
        want("英语", "李师", "B", 1, &[3, 4], &[61], 0.0),
        actual(&zx_routes(grid))
    );
}

#[test]
fn unsupported_pages_and_unknown_weeks_do_not_invent_default_courses() {
    assert!(zx_routes("<form><input type='password'></form>").is_empty());
}

// 静态锚与 features 锚。
#[test]
fn zx_confidence_and_features_match_baseline_anchors() {
    assert_eq!(
        90,
        kingo_zx::confidence("<div id='pageRpt'><table></table></div>")
    );
    assert_eq!(
        85,
        kingo_zx::confidence("<table id='mytable'><tr><td class='td'></td></tr></table>")
    );
    assert_eq!(
        85,
        kingo_zx::confidence("<div id='xkinfo'><table><tr><td class='td'></td></tr></table></div>")
    );
    assert_eq!(0, kingo_zx::confidence("<html></html>"));
    let html = fixture("jw/kingo-zx/kingo_zx_sample.html");
    let features = kingo_zx::matched_features(&html);
    assert_eq!(vec!["pageRpt-report".to_string()], features);
}
