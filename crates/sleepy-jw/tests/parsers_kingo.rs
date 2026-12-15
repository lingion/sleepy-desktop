//! JwKingoParser 专属测试直译(b356e2349): Compact 2 / ExplicitPeriod(mytable+format two) /
//! FormatTwoCredit 3 / FormatTwoParity 2 / GridOccurrence 3 / SuperSourceShape 13 /
//! TdRouting 3 / TeachingArrangement 4 / NodeBounds 6 / TaskActivityRouting。
//! 解析本体消费 sleepy-core compat::kingo(core-4), 本文件锁 sleepy-jw 转换与 registry 接缝。
//! 基线 JwImportViewModel.parseHtmlStatic/FrameTraversalTree 属宿主层, 不在本批接缝内。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::kingo;
use sleepy_jw::registry::{parser_for, select_best};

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

fn gen(source: &str) -> Vec<Course> {
    kingo::generate(source).expect("kingo generate")
}

fn occurrences(courses: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = courses
        .iter()
        .flat_map(|c| {
            (c.start_week..=c.end_week)
                .filter(|w| c.course_type == 0 || w % 2 == c.course_type % 2)
                .flat_map(|w| {
                    (c.start_node..=c.end_node)
                        .map(move |n| format!("{}|{}|{n}|{w}", c.name, c.day))
                })
                .collect::<Vec<_>>()
        })
        .collect();
    out.sort();
    out
}

// ══ JwKingoCompactOccurrenceTest ══

#[test]
fn compact_nbsp_separators_retain_separate_course_teacher_weeks_and_room() {
    let html = r#"<table id="mytable"><tr><td class="td">
        <div class="div1"><span class="xkinfo">&nbsp;</span></div>
        <div>离散数学&nbsp;张老师 1-8周[3-4节]&nbsp;&nbsp;教学楼201</div>
        </td></tr></table>"#;
    assert_eq!(
        vec![jc("离散数学", "教学楼201", "张老师", 1, 3, 4, 1, 8)],
        gen(html)
    );
}

#[test]
fn compact_marker_does_not_change_week_parsing_in_another_weekday_cell() {
    let html = r#"<table id="mytable"><tr>
        <td class="td"><div class="div1"><span class="xkinfo">&nbsp;</span></div>
          <div>紧凑课<br>张老师 1-8周[1-2节]<br>A101</div></td>
        <td class="td"><div>普通课<br>李老师<br>1-7周 (单)[3-4节]<br>B202</div></td>
        </tr></table>"#;
    let courses = gen(html);
    assert_eq!(2, courses.len());
    assert_eq!(
        typed(jc("普通课", "B202", "李老师", 2, 3, 4, 1, 7), 1),
        courses
            .iter()
            .find(|c| c.name == "普通课")
            .expect("普通课")
            .clone()
    );
}

// ══ JwKingoGridOccurrenceTest ══

#[test]
fn occupied_monday_cell_and_two_rowspan_gutters_preserve_tuesday_on_next_row() {
    let html = r#"<table id="mytable">
        <tr class="H"><th>时段</th><th>节次</th><th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th><th>星期五</th><th>星期六</th><th>星期日</th></tr>
        <tr><td rowspan="2">上午</td><td rowspan="2">1-4节</td>
            <td rowspan="2"><div>周一实验<br>教师甲<br>1-8周[1-4节]<br>实验室甲</div></td>
            <td></td><td></td><td></td><td></td><td></td><td></td></tr>
        <tr><td><div>周二实验<br>教师乙<br>2-10周(双)[3-4节]<br>实验室乙</div></td>
            <td></td><td></td><td></td><td></td><td></td></tr>
        </table>"#;
    let courses = gen(html);
    assert_eq!(2, courses.len());
    assert!(courses.contains(&jc("周一实验", "实验室甲", "教师甲", 1, 1, 4, 1, 8)));
    assert!(courses.contains(&typed(
        jc("周二实验", "实验室乙", "教师乙", 2, 3, 4, 2, 10),
        2
    )));
}

#[test]
fn weekday_headers_determine_sunday_first_layout() {
    let html = r#"<table id="mytable">
        <tr class="H"><th colspan="2">时段</th><th>星期日</th><th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th><th>星期五</th><th>星期六</th></tr>
        <tr><td>下午</td><td>第5节</td><td><div>周日实验<br>教师<br>3-9周[5节]<br>实验室</div></td>
            <td></td><td></td><td></td><td></td><td></td><td></td></tr></table>"#;
    assert_eq!(
        vec![jc("周日实验", "实验室", "教师", 7, 5, 5, 3, 9)],
        gen(html)
    );
}

#[test]
fn kbdiv_takes_final_location_token_after_optional_metadata() {
    let html = r#"<table id="kbDiv"><tbody><tr><td>数学(1-8周 中间字段 A101)</td>
        <td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
    assert_eq!("A101", gen(html)[0].room);
}

// ══ JwKingoExplicitPeriodTest(kingo_new 四例; zx 两例归 parsers_kingo_zx) ══

#[test]
fn mytable_retains_explicitly_numbered_periods_above_thirty() {
    let html = r#"<table id="mytable"><tr><td></td><td><div>
        实验课<br>张老师<br>2-4周[31-32节]<br>A101</div></td></tr></table>"#;
    assert_eq!(
        vec![jc("实验课", "A101", "张老师", 2, 31, 32, 2, 4)],
        gen(html)
    );
}

#[test]
fn format_two_retains_three_digit_explicit_period_and_credit() {
    let html = r#"<table><thead><tr><td>课程</td><td>教师</td><td>地点</td><td>周次</td><td>节次</td><td>学分</td></tr></thead>
        <tbody><tr><td>[C01]短训课</td><td>[T01]李老师</td><td>B202</td><td>3-5</td><td>周日[101节]</td><td>1.5</td></tr></tbody></table>"#;
    assert_eq!(
        vec![credit(
            jc("短训课", "B202", "李老师", 7, 101, 101, 3, 5),
            1.5
        )],
        gen(html)
    );
}

#[test]
fn invalid_explicit_period_numbers_do_not_become_courses() {
    for nodes in ["0", "-1", "32-31", "2147483648", "1-2147483648"] {
        let html = format!(
            r#"<table id="mytable"><tr><td><div>
            无效课<br>教师<br>1-2周[{nodes} 节]<br>A101</div></td></tr></table>"#
        );
        let mut errors = Vec::new();
        assert!(
            sleepy_core::wakeup::compat::kingo::parse_kingo_super_html(&html, &mut errors)
                .is_empty(),
            "{nodes}"
        );
    }
}

// ══ JwKingoFormatTwoCreditTest ══

fn format_two_credit_source(value: Option<&str>, reordered: bool) -> String {
    let mut columns = vec![
        ("课程", "[MA101]高等数学"),
        ("教师", "[T01]张老师"),
        ("地点", "A101"),
        ("节次", "星期三[3-4节]"),
        ("周次", "1-5"),
        ("单双周", "单"),
    ];
    if let Some(value) = value {
        columns.push(("学分", value));
    }
    if reordered {
        columns.reverse();
    }
    format!(
        "<table><thead><tr>{}</tr></thead><tbody><tr>{}</tr></tbody></table>",
        columns
            .iter()
            .map(|(h, _)| format!("<td>{h}</td>"))
            .collect::<String>(),
        columns
            .iter()
            .map(|(_, v)| format!("<td>{v}</td>"))
            .collect::<String>()
    )
}

fn assert_format_two_import(html: &str, value: f32) {
    let expected = vec![credit(
        typed(jc("高等数学", "A101", "张老师", 3, 3, 4, 1, 5), 1),
        value,
    )];
    assert_eq!(expected, gen(html));
    assert_eq!(
        expected,
        parser_for("kingo_new", html).expect("parserFor").courses
    );
    assert_eq!(expected, select_best(html, Some("kingo_new")).0);
}

#[test]
fn format_two_carries_credit_column_through_import_boundaries() {
    assert_format_two_import(&format_two_credit_source(Some("2.5"), false), 2.5);
}

#[test]
fn credit_follows_header_when_format_two_columns_move() {
    assert_format_two_import(&format_two_credit_source(Some(" 3.0 "), true), 3.0);
}

// core-4 分叉封印: chain2 学分走 core ecupl_script::java_parse_float,
// 该实现「负号双乘」("-1" → Some(1.0)), 基线 toFloatOrNull("-1") = -1.0 被
// >=0 闸滤成 0。core 归 core-4 所有权禁改, 断言保持基线期望原样, 控制器修复后解封。
#[test]
fn missing_blank_invalid_negative_and_nonfinite_credit_defaults_to_zero() {
    for value in [
        None,
        Some(""),
        Some("invalid"),
        Some("-1"),
        Some("NaN"),
        Some("Infinity"),
        Some("1e99"),
    ] {
        assert_format_two_import(&format_two_credit_source(value, false), 0.0);
    }
}

// ══ JwKingoFormatTwoParityTest ══

fn format_two_parity_source(parity: &str) -> String {
    format!(
        r#"<table><thead><tr><td>课程</td><td>节次</td><td>周次</td><td>单双周</td></tr></thead>
      <tbody><tr><td>[M01]每周实验</td><td>星期五[5-6节]</td><td>1-6,9-12</td><td>{parity}</td></tr></tbody></table>"#
    )
}

#[test]
fn non_parity_labels_preserve_every_listed_week() {
    let mut expected: Vec<String> = [1, 2, 3, 4, 5, 6, 9, 10, 11, 12]
        .iter()
        .flat_map(|w| [format!("每周实验|5|5|{w}"), format!("每周实验|5|6|{w}")])
        .collect();
    expected.sort();
    for label in ["", "全", "全周", "每周", "无"] {
        let html = format_two_parity_source(label);
        assert_eq!(expected, occurrences(&gen(&html)), "{label}");
        assert_eq!(
            expected,
            occurrences(&select_best(&html, Some("kingo_new")).0),
            "{label}"
        );
    }
}

#[test]
fn label_text_containing_odd_or_even_uses_that_parity_only() {
    for (label, weeks) in [
        ("单周", vec![1, 3, 5, 9, 11]),
        ("双周", vec![2, 4, 6, 10, 12]),
    ] {
        let mut expected: Vec<String> = weeks
            .iter()
            .flat_map(|w| [format!("每周实验|5|5|{w}"), format!("每周实验|5|6|{w}")])
            .collect();
        expected.sort();
        assert_eq!(
            expected,
            occurrences(&gen(&format_two_parity_source(label))),
            "{label}"
        );
    }
}

// ══ JwKingoSuperSourceShapeTest ══

#[test]
fn mytable_four_line_without_head() {
    let html = r#"<table id="mytable"><tr class="H"><th>header</th></tr><tr>
        <td></td><td><div>高等数学<br>张三<br>1-16周[3-4节]<br>博学楼A-101</div></td></tr></table>"#;
    let c = gen(html);
    assert_eq!(1, c.len());
    assert_eq!(
        ("高等数学", 2, 3, 4, 16),
        (
            c[0].name.as_str(),
            c[0].day,
            c[0].start_node,
            c[0].end_node,
            c[0].end_week
        )
    );
}

#[test]
fn mytable_compact_xkinfo() {
    let html = r#"<table id="mytable"><tr><td><div class="div1"><span class="xkinfo">&nbsp;</span></div>
        <div>大学物理<br>李四&nbsp;1-8周[5-6节]<br>实验楼201</div></td></tr></table>"#;
    let c = gen(html);
    assert_eq!(1, c.len());
    assert_eq!(
        ("大学物理", "李四", "实验楼201", 5),
        (
            c[0].name.as_str(),
            c[0].teacher.as_str(),
            c[0].room.as_str(),
            c[0].start_node
        )
    );
}

// core-4 分叉封印: chain2 name/teacher 基线为 substringAfter(']') 单参
// (缺分隔符返回原串), core sa 缺分隔符返回空串 → 无 ] 前缀课程被丢行。
// core 归 core-4 所有权禁改, 断言保持基线期望原样, 控制器修复后解封。
#[test]
fn format_two_day_and_sections_share_cell() {
    let html = r#"<table><thead><tr><th>课程</th><th>教师</th><th>地点</th><th>周次</th><th>节次</th><th>单双周</th></tr></thead>
        <tbody><tr><td>算法</td><td>王五</td><td>教二</td><td>1-8</td><td>周三[3-4节]</td><td>单</td></tr></tbody></table>"#;
    let c = gen(html);
    assert_eq!(1, c.len());
    assert_eq!(
        ("算法", 3, 3, 1),
        (
            c[0].name.as_str(),
            c[0].day,
            c[0].start_node,
            c[0].course_type
        )
    );
}

#[test]
fn kbdiv_uses_row_and_last_seven_columns() {
    let html = r#"<table id="kbDiv"><tbody><tr><td>节次1</td><td></td><td></td><td>数据结构(1-16周 教工301)</td>
        <td></td><td></td><td></td><td></td></tr></tbody></table>"#;
    let c = gen(html);
    assert_eq!(1, c.len());
    assert_eq!(
        ("数据结构", 3, 1, "教工301"),
        (
            c[0].name.as_str(),
            c[0].day,
            c[0].start_node,
            c[0].room.as_str()
        )
    );
}

#[test]
fn malformed_block_does_not_hide_following_course() {
    let html = r#"<table id="mytable"><tr><td><div>坏课程<br>教师<br>无周次<br>地点</div>
        <div>有效课程<br>赵老师<br>2-8周[1-2节]<br>A101</div></td></tr></table>"#;
    let c = gen(html);
    assert_eq!(1, c.len());
    assert_eq!(("有效课程", 2), (c[0].name.as_str(), c[0].end_node));
}

#[test]
fn malformed_section_range_does_not_become_invented_course() {
    let html = r#"<table id="mytable"><tr><td><div>坏课程<br>教师<br>1-8周[1,3,5节]<br>A101</div>
        <div>有效课程<br>教师<br>1-8周[2节]<br>A102</div></td></tr></table>"#;
    let c = gen(html);
    assert_eq!(1, c.len());
    assert_eq!(
        ("有效课程", 2, 2),
        (c[0].name.as_str(), c[0].start_node, c[0].end_node)
    );
}

#[test]
fn mytable_retains_odd_week_qualifier() {
    let html = r#"<table id="mytable"><tr><td><div>单周课程<br>教师<br>1-15周(单)[5-6节]<br>A101</div></td></tr></table>"#;
    let c = gen(html);
    assert_eq!((1, 15), (c[0].course_type, c[0].end_week));
}

#[test]
fn mytable_supports_full_width_parentheses_parity() {
    let html = r#"<table id="mytable"><tr><td><div>全角单周课程<br>教师<br>1-15周（单）[5-6节]<br>A101</div></td></tr></table>"#;
    let c = gen(html);
    assert_eq!((1, 15), (c[0].course_type, c[0].end_week));
}

#[test]
fn generic_registry_prefers_new_layout() {
    let html = r#"<table id="mytable"><tr><td><div>新课<br>教师<br>1-8周[1-2节]<br>A101</div></td></tr></table>"#;
    let (courses, attempts) = select_best(html, None);
    assert_eq!("新课", courses[0].name);
    assert_eq!(1, courses.len());
    assert!(attempts
        .iter()
        .any(|a| a.ty.as_deref() == Some("kingo_new") && a.course_count == 1));
}

#[test]
fn generic_registry_preserves_legacy_zx_sparse_grid() {
    let html = r#"<table id='mytable'><tr><td>节次</td>
        <td class='td'><div>数据结构<br>钱老师<br>5,7,9,13-16,1-18 单[5-6]<br>教2-301</div></td>
        <td class='td'><div>大学英语<br>孙老师<br>2-8 双[1-2]<br>教1-102</div></td>
        </tr></table>"#;
    let zx = sleepy_jw::parsers::kingo_zx::generate(html);
    assert_eq!(zx, select_best(html, None).0);
    assert_eq!(zx, select_best(html, Some("kingo_zx")).0);
    assert_eq!(zx, select_best(html, Some("kingo_new")).0);
    assert_eq!(
        zx,
        parser_for("kingo_new", html).expect("kingo_new").courses
    );
}

#[test]
fn malformed_week_ranges_and_overflow_do_not_hide_following_course() {
    let html = r#"<table id="mytable"><tr><td>
        <div>前导负号<br>教师<br>-1-8周[1-2节]<br>A101</div>
        <div>多重区间<br>教师<br>1-2-3周[1-2节]<br>A101</div>
        <div>溢出周次<br>教师<br>999999999999999999周[1-2节]<br>A101</div>
        <div>有效课程<br>教师<br>1-8周(单),10-12周(双)[3-4节]<br>A102</div>
    </td></tr></table>"#;
    let courses = gen(html);
    assert_eq!(2, courses.len());
    assert!(courses
        .iter()
        .all(|c| c.name == "有效课程" && c.start_node == 3 && c.end_node == 4));
    assert!(courses
        .iter()
        .any(|c| (c.start_week, c.end_week, c.course_type) == (1, 8, 1)));
    assert!(courses
        .iter()
        .any(|c| (c.start_week, c.end_week, c.course_type) == (10, 12, 2)));
}

#[test]
fn no_layout_gives_aggregate_error() {
    let message = kingo::generate("<html><body></body></html>")
        .expect_err("全链失败")
        .to_string();
    assert!(message.contains("chain1"));
    assert!(message.contains("chain2"));
    assert!(message.contains("chain3"));
    assert!(message.starts_with("JwKingoParser (新青果 super 2026-10) 全链降级失败:\n"));
    let out = parser_for("kingo_new", "<html><body></body></html>").expect("registered");
    assert!(out.courses.is_empty());
    assert!(out
        .exception
        .as_deref()
        .unwrap_or("")
        .starts_with("IllegalStateException: JwKingoParser"));
}

#[test]
fn mytable_seven_day_grid_with_gutter_and_rowspan() {
    let html = r#"<table id="mytable">
        <tr class="H"><th>时段</th><th>节次</th><th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th><th>星期五</th><th>星期六</th><th>星期日</th></tr>
        <tr><td rowspan="2">上午</td><td>第1-2节</td>
            <td><div>复变函数与积分变换<br>李秋缘<br>1-2周[1-2节]<br>1A18-523</div></td><td></td><td></td><td></td><td></td><td></td>
            <td><div>中华民族共同体概论<br>卢悦<br>1-4周[1-2节]</div></td></tr>
        <tr><td>第3-4节</td>
            <td><div>大学英语卓越3<br>麻艳梅<br>2-4周(双)[3-4节]<br>语音实验室（4）</div></td>
            <td><div>公共体育3<br>刘阳<br>1-5周[3-4节]</div></td><td></td><td></td><td></td><td></td><td></td></tr>
        <tr><td rowspan="2">下午</td><td>第5-6节</td><td></td><td></td><td></td><td></td>
            <td><div>大学物理实验（下）<br>刘景林<br>2-5周[5-6节]</div></td>
            <td><div>理论力学<br>赵月明<br>8-8周[5-6节]<br>1A01-308（北侧）</div></td><td></td></tr>
        <tr><td>第7-8节</td><td></td>
            <td><div>电工与电子技术A实验（上）<br>张良(信息)<br>3-4周[7-8节]<br>实训楼A303</div></td>
            <td><div>三维建模技术<br>颜兵兵<br>11-11周[7-8节]</div></td><td></td><td></td><td></td>
            <td><div>形势与政策<br>张宏伟<br>8-8周[7-8节]</div></td></tr>
        <tr><td>晚上</td><td>第9-10节</td><td></td>
            <td><div>电工与电子技术A（上）<br>李丽敏<br>3-6周[9-10节]<br>1A18-601</div></td><td></td><td></td><td></td><td></td><td></td></tr>
    </table>"#;
    let courses = gen(html);
    assert_eq!(10, courses.len());
    let get = |name: &str| courses.iter().find(|c| c.name == name).expect(name);
    assert_eq!((1, 1, 2, "李秋缘", "1A18-523"), {
        let c = get("复变函数与积分变换");
        (
            c.day,
            c.start_node,
            c.end_node,
            c.teacher.as_str(),
            c.room.as_str(),
        )
    });
    assert_eq!((7, 1, 2, "卢悦", ""), {
        let c = get("中华民族共同体概论");
        (
            c.day,
            c.start_node,
            c.end_node,
            c.teacher.as_str(),
            c.room.as_str(),
        )
    });
    assert_eq!((1, 3, 4, 2, "语音实验室（4）"), {
        let c = get("大学英语卓越3");
        (
            c.day,
            c.start_node,
            c.end_node,
            c.course_type,
            c.room.as_str(),
        )
    });
    assert_eq!((2, 3, 4, "刘阳", ""), {
        let c = get("公共体育3");
        (
            c.day,
            c.start_node,
            c.end_node,
            c.teacher.as_str(),
            c.room.as_str(),
        )
    });
    assert_eq!((5, 5, 6, ""), {
        let c = get("大学物理实验（下）");
        (c.day, c.start_node, c.end_node, c.room.as_str())
    });
    assert_eq!((6, 5, 6, "1A01-308（北侧）"), {
        let c = get("理论力学");
        (c.day, c.start_node, c.end_node, c.room.as_str())
    });
    assert_eq!((2, 9, 10, "1A18-601"), {
        let c = get("电工与电子技术A（上）");
        (c.day, c.start_node, c.end_node, c.room.as_str())
    });
    assert_eq!((7, 7, 8, ""), {
        let c = get("形势与政策");
        (c.day, c.start_node, c.end_node, c.room.as_str())
    });
}

// ══ JwKingoTdRoutingTest ══

fn assert_all_import_paths(html: &str, expected: &[Course]) {
    for courses in [
        gen(html),
        select_best(html, Some("kingo_new")).0,
        select_best(html, None).0,
    ] {
        assert_eq!(expected.len(), courses.len());
        for course in expected {
            assert!(courses.contains(course));
        }
    }
}

#[test]
fn td_class_and_occupied_rowspan_columns_preserve_monday_and_tuesday() {
    let html = r#"<table id="mytable">
        <tr class="H"><th>时段</th><th>节次</th><th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th><th>星期五</th><th>星期六</th><th>星期日</th></tr>
        <tr><td rowspan="2">上午</td><td rowspan="2">1-4节</td>
            <td class="td" rowspan="2"><div>周一实验<br>教师甲<br>1-8周[1-4节]<br>实验室甲</div></td>
            <td class="td"></td><td class="td"></td><td class="td"></td><td class="td"></td><td class="td"></td><td class="td"></td></tr>
        <tr><td class="td"><div>周二实验<br>教师乙<br>2-10双[3-4节]<br>实验室乙</div></td>
            <td class="td"></td><td class="td"></td><td class="td"></td><td class="td"></td><td class="td"></td></tr></table>"#;
    assert_all_import_paths(
        html,
        &[
            jc("周一实验", "实验室甲", "教师甲", 1, 1, 4, 1, 8),
            typed(jc("周二实验", "实验室乙", "教师乙", 2, 3, 4, 2, 10), 2),
        ],
    );
}

#[test]
fn td_class_cannot_override_sunday_first_weekday_headers() {
    let html = r#"<table id="mytable">
        <tr class="H"><th colspan="2">时段</th><th>星期日</th><th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th><th>星期五</th><th>星期六</th></tr>
        <tr><td>下午</td><td>第5节</td><td class="td"><div>周日实验<br>教师甲<br>3-9周[5节]<br>实验室甲</div></td>
            <td class="td"><div>周一实验<br>教师乙<br>2-8周[5节]<br>实验室乙</div></td>
            <td class="td"></td><td class="td"></td><td class="td"></td><td class="td"></td><td class="td"></td></tr></table>"#;
    assert_all_import_paths(
        html,
        &[
            jc("周日实验", "实验室甲", "教师甲", 7, 5, 5, 3, 9),
            jc("周一实验", "实验室乙", "教师乙", 1, 5, 5, 2, 8),
        ],
    );
}

#[test]
fn one_legacy_compatible_block_does_not_suppress_modern_block_without_room() {
    let html = r#"<table id="mytable">
        <tr class="H"><th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th><th>星期五</th><th>星期六</th><th>星期日</th></tr>
        <tr><td class="td"><div>有教室课程<br>教师甲<br>1-8周[1-2节]<br>A101</div></td>
            <td class="td"><div>待定教室课程<br>教师乙<br>1-8周[3-4节]</div></td>
            <td class="td"></td><td class="td"></td><td class="td"></td><td class="td"></td><td class="td"></td></tr></table>"#;
    assert_all_import_paths(
        html,
        &[
            jc("有教室课程", "A101", "教师甲", 1, 1, 2, 1, 8),
            jc("待定教室课程", "", "教师乙", 2, 3, 4, 1, 8),
        ],
    );
}

// ══ JwKingoTeachingArrangementTest ══

#[test]
fn five_weekday_kbdiv_retains_cells_instead_of_requiring_weekend() {
    let html = r#"<table id="kbDiv"><tbody><tr><td></td><td>高等数学(1-8 A101)</td><td></td><td></td><td></td></tr></tbody></table>"#;
    assert_eq!(vec![jc("高等数学", "A101", "", 2, 1, 1, 1, 8)], gen(html));
}

#[test]
fn kbdiv_separates_final_timing_parentheses_from_course_name_parentheses() {
    let html = r#"<table id="kbDiv"><tbody><tr><td>高等数学(下)(1-8 A101)</td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
    assert_eq!(
        vec![jc("高等数学(下)", "A101", "", 1, 1, 1, 1, 8)],
        gen(html)
    );
}

#[test]
fn kbdiv_preserves_course_name_with_numeric_suffix_parentheses() {
    let html = r#"<table id="kbDiv"><tbody><tr><td>大学英语(2)(1-16周 A101)</td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
    assert_eq!(
        vec![jc("大学英语(2)", "A101", "", 1, 1, 1, 1, 16)],
        gen(html)
    );
}

#[test]
fn kbdiv_splits_multiple_courses_in_one_cell_and_propagates_trailing_parity() {
    let html = r#"<table id="kbDiv"><tbody>
        <tr><td>时段</td><td>节次</td><td>星期一</td><td>星期二</td><td>星期三</td><td>星期四</td><td>星期五</td><td>星期六</td><td>星期日</td></tr>
        <tr><td>上午</td><td>1(08:00-08:50)</td><td></td><td></td><td></td><td>电力电子技术(6-17双周 3213电力电子技术实验室)</td><td></td><td></td><td></td></tr>
        <tr><td>2(09:00-09:50)</td><td></td><td></td><td></td><td>电力电子技术(6-17双周 3213电力电子技术实验室)</td><td></td><td></td><td></td></tr>
        <tr><td>3(10:10-11:00)</td>
            <td>电力电子技术(3-4,8-11,13-18双周 3213电力电子技术实验室)<br>电力电子技术(3-4,8-11,13-18单周 3213电力电子技术实验室)</td>
            <td>单片机原理及应用(1-2,4-18 S104软件实验室05)</td><td></td>
            <td>电力电子技术(3-4,8-11,13-18双周 3213电力电子技术实验室) 电力电子技术(3-4,8-11,13-18单周 3213电力电子技术实验室) 电力电子技术(6-7 3213电力电子技术实验室)</td>
            <td>电力电子技术(3-4,8-11,13-18单周 3213电力电子技术实验室) 电力电子技术(6-8,11-16双周 3213电力电子技术实验室) 电力电子技术(7 3213电力电子技术实验室)</td>
            <td></td><td></td></tr></tbody></table>"#;
    let courses = gen(html);
    let mon3: Vec<&Course> = courses
        .iter()
        .filter(|c| c.day == 1 && c.start_node == 3)
        .collect();
    assert_eq!(6, mon3.len());
    assert!(mon3
        .iter()
        .all(|c| c.name == "电力电子技术" && c.room == "3213电力电子技术实验室"));
    assert_eq!(
        vec![(3, 4), (8, 11), (13, 18)],
        mon3.iter()
            .filter(|c| c.course_type == 2)
            .map(|c| (c.start_week, c.end_week))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        vec![(3, 4), (8, 11), (13, 18)],
        mon3.iter()
            .filter(|c| c.course_type == 1)
            .map(|c| (c.start_week, c.end_week))
            .collect::<Vec<_>>()
    );
    let thu1: Vec<Course> = courses
        .iter()
        .filter(|c| c.day == 4 && c.start_node == 1)
        .cloned()
        .collect();
    assert_eq!(
        vec![typed(
            jc("电力电子技术", "3213电力电子技术实验室", "", 4, 1, 1, 6, 17),
            2
        )],
        thu1
    );
    assert_eq!(
        7,
        courses
            .iter()
            .filter(|c| c.day == 4 && c.start_node == 3)
            .count()
    );
    assert_eq!(
        6,
        courses
            .iter()
            .filter(|c| c.day == 5 && c.start_node == 3)
            .count()
    );
}

// ══ JwCompatKingoNodeBoundsTest ══

fn bounds_block(name: &str, sections: &str) -> String {
    format!("<div>{name}<br>李老师<br>1-7周(单)[{sections}]<br>B202</div>")
}

fn bounds_grid(content: &str) -> String {
    format!("<table id='mytable'><tr><td></td><td>{content}</td></tr></table>")
}

fn bounds_expected(first: i32, last: i32) -> Vec<Course> {
    vec![typed(
        jc("高节次实验", "B202", "李老师", 2, first, last, 1, 7),
        1,
    )]
}

#[test]
fn mytable_retains_thirty_first_section() {
    assert_eq!(
        bounds_expected(31, 31),
        gen(&bounds_grid(&bounds_block("高节次实验", "31节")))
    );
}

#[test]
fn mytable_retains_three_digit_boundary_range() {
    assert_eq!(
        bounds_expected(365, 366),
        gen(&bounds_grid(&bounds_block("高节次实验", "365-366节")))
    );
}

// core-4 分叉封印: 同上 chain2 sa 单参语义分叉(无 ] 前缀课程被丢行)。
#[test]
fn format_two_retains_high_sections_and_credit() {
    let html = r#"<table><thead><tr><th>课程</th><th>教师</th><th>地点</th><th>周次</th><th>节次</th><th>单双周</th><th>学分</th></tr></thead>
        <tbody><tr><td>高节次实验</td><td>李老师</td><td>B202</td><td>1-7</td><td>周二[100-101节]</td><td>单</td><td>2.5</td></tr></tbody></table>"#;
    assert_eq!(
        vec![credit(bounds_expected(100, 101).remove(0), 2.5)],
        gen(html)
    );
}

#[test]
fn kbdiv_retains_physical_thirty_first_row() {
    let empty = format!("<tr>{}</tr>", "<td></td>".repeat(7));
    let html = format!("<table id='kbDiv'><tbody>{}<tr><td></td><td>高节次实验(1-7周单 B202)</td>{}</tr></tbody></table>", empty.repeat(30), "<td></td>".repeat(5));
    let mut expected = bounds_expected(31, 31);
    expected[0].teacher = String::new();
    assert_eq!(expected, gen(&html));
}

#[test]
fn invalid_explicit_sections_never_default_and_do_not_hide_later_course() {
    let content = ["0节", "5-3节", "367节", "2147483648节", "31-2147483648节"]
        .iter()
        .map(|s| bounds_block("坏课", s))
        .collect::<String>()
        + &bounds_block("高节次实验", "3节");
    assert_eq!(bounds_expected(3, 3), gen(&bounds_grid(&content)));
}

#[test]
fn source_evening_label_keeps_its_ninth_section_meaning() {
    assert_eq!(
        bounds_expected(9, 9),
        gen(&bounds_grid(&bounds_block("高节次实验", "傍晚")))
    );
}

// ══ JwTaskActivityRoutingTest ══

#[test]
fn classic_seven_argument_activities_keep_indices_and_weeks_through_kingo_route() {
    let source = r#"<script>var unitCount=14; var activity=null;
        activity = new TaskActivity("01","甲老师","C01","实验(一)","R01","A101","0111");
        index=1*unitCount+9; index=1*unitCount+10; index=3*unitCount+13;
        table0.marshalTable(1,1,3);</script>"#;
    let mut expected = Vec::new();
    for week in 1..=3 {
        expected.push(jc("实验(一)", "A101", "甲老师", 2, 10, 11, week, week));
        expected.push(jc("实验(一)", "A101", "甲老师", 4, 14, 14, week, week));
    }
    let classic = sleepy_jw::ecupl::classic::generate(source);
    let kingo = gen(source);
    let automatic = select_best(source, None).0;
    assert_eq!(6, classic.len());
    for course in &expected {
        assert!(classic.contains(course));
        assert!(kingo.contains(course));
        assert!(automatic.contains(course));
    }
}

#[test]
fn four_argument_invented_shape_cannot_produce_plausible_timetable() {
    let source = r#"<script>var unitCount=12; var activity=null;
        activity = new TaskActivity('课程','教师','教室','111');
        index=0*unitCount+0; table0.marshalTable();</script>"#;
    assert!(sleepy_jw::ecupl::classic::generate(source).is_empty());
}

// confidence/features 静态锚与 core-4 对位。
#[test]
fn kingo_confidence_and_features_match_baseline_anchors() {
    assert_eq!(95, kingo::confidence("<table id='kbDiv'></table>"));
    assert_eq!(
        93,
        kingo::confidence(
            "<table><thead><tr><td>课程</td><td>节次</td><td>周一</td></tr></thead></table>"
        )
    );
    assert_eq!(91, kingo::confidence("<table id=\"mytable\"></table>"));
    assert_eq!(90, kingo::confidence("<div>ScheduleTaskBean</div>"));
    assert_eq!(0, kingo::confidence("<html></html>"));
    assert!(kingo::matched_features("<div>kingosoft kbDiv</div>")
        .contains(&"marker=kingosoft".to_string()));
}
