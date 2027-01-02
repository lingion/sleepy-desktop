//! UndergradBHtml 族(huat/seu_2017/shu2024/tju/hqu/changzhou)。
//! 基线 JwUndergradBHtmlParser.kt(b356e2349)与
//! UndergradRoundThreeBHtmlTest 15 例 + UndergradRoundThreeBFollowupTest
//! 本族 3 例逐字对位; BGrid/Sues/Pku 用例归各自单元。
//! shu2024 来源作息消费既有 periods::resolve 单点。

use std::collections::BTreeSet;

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{parser_for, select_best};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Occurrence {
    name: String,
    room: String,
    teacher: String,
    week: i32,
    day: i32,
    node: i32,
    credit_bits: u32,
    note: String,
    start: String,
    end: String,
}

fn actual(rows: &[Course]) -> BTreeSet<Occurrence> {
    rows.iter()
        .flat_map(|c| {
            (c.start_week..=c.end_week)
                .filter(|week| c.course_type == 0 || week % 2 == c.course_type % 2)
                .flat_map(move |week| {
                    (c.start_node..=c.end_node).map(move |node| Occurrence {
                        name: c.name.clone(),
                        room: c.room.clone(),
                        teacher: c.teacher.clone(),
                        week,
                        day: c.day,
                        node,
                        credit_bits: c.credit.to_bits(),
                        note: c.note.clone(),
                        start: c.start_time.clone(),
                        end: c.end_time.clone(),
                    })
                })
        })
        .collect()
}

fn expected(
    name: &str,
    room: &str,
    teacher: &str,
    weeks: &[i32],
    day: i32,
    nodes: &[i32],
    credit: f32,
    note: &str,
) -> BTreeSet<Occurrence> {
    weeks
        .iter()
        .flat_map(|week| {
            nodes.iter().map(move |node| Occurrence {
                name: name.into(),
                room: room.into(),
                teacher: teacher.into(),
                week: *week,
                day,
                node: *node,
                credit_bits: credit.to_bits(),
                note: note.into(),
                start: String::new(),
                end: String::new(),
            })
        })
        .collect()
}

fn exp(
    name: &str,
    room: &str,
    teacher: &str,
    weeks: &[i32],
    day: i32,
    nodes: &[i32],
) -> BTreeSet<Occurrence> {
    expected(name, room, teacher, weeks, day, nodes, 0.0, "")
}

fn imported(source: &str, ty: &str) -> Vec<Course> {
    let direct = parser_for(ty, source).unwrap().courses;
    assert_eq!(direct, select_best(source, Some(ty)).0, "selectBest {ty}");
    let snapshot = JwImportDraftSnapshot {
        school: sleepy_jw::catalog::School {
            sort_key: "T".into(),
            name: "本科协议回归".into(),
            ty: Some(ty.into()),
            ..Default::default()
        },
        courses: direct.clone(),
        ..Default::default()
    };
    assert_eq!(
        direct,
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot))
            .unwrap()
            .courses
    );
    direct
}

fn shu_card(time: &str, name: &str) -> String {
    let fields = [
        ("#", "001"),
        ("课程名", name),
        ("学分", "3.5"),
        ("上课教师", "陈师"),
        ("上课时间", time),
        ("上课地点", "A101"),
    ];
    let body = fields
        .iter()
        .map(|(key, value)| {
            format!("<div class='card-item cv-clearfix'><div class='label cv-pull-left'>{key}:</div><div class='value cv-pull-left'>{value}</div></div>")
        })
        .collect::<String>();
    format!("<div class='arranged-content'><div class='el-card arranged-course-card'>{body}</div></div>")
}

#[test]
fn huat_uses_nested_body_and_fifth_row_has_three_nodes() {
    let rows = (0..=4)
        .map(|row| {
            format!(
                "<tr valign='middle'><td align='center'>标签</td>{}<td><table><tbody><tr><td>英语 王师 H 1301 2-4周</td></tr></tbody></table></td></tr>",
                if row == 4 {
                    "<td><table><tbody><tr><td>数学 王师 H 1201 1-3周</td></tr></tbody></table></td>"
                } else {
                    "<td></td>"
                }
            )
        })
        .collect::<String>();
    let courses = imported(
        &format!("<table id='ctl00_ContentPlaceHolder1_CourseTable'>{rows}</table>"),
        "huat",
    );
    let mut want = exp("数学", "1201", "王师", &[1, 2, 3], 1, &[9, 10, 11]);
    for row in 0..=4 {
        let nodes: Vec<i32> = if row == 4 {
            vec![9, 10, 11]
        } else {
            vec![row * 2 + 1, row * 2 + 2]
        };
        want.extend(exp("英语", "1301", "王师", &[2, 3, 4], 2, &nodes));
    }
    assert_eq!(want, actual(&courses));
}

#[test]
fn huat_does_not_invent_courses_for_malformed_tail() {
    let raw = "<table id='ctl00_ContentPlaceHolder1_CourseTable'><tr valign='middle'><td><table><tr><td>数学 王师 H 1201 9-2周</td></tr></table></td></tr></table>";
    assert_eq!(BTreeSet::new(), actual(&imported(raw, "huat")));
    assert_eq!(
        Vec::<Course>::new(),
        imported("<table><tr><td>数学</td></tr></table>", "huat")
    );
}

#[test]
fn huat_retains_hyphen_in_course_name_while_splitting_only_week_tail() {
    let html = "<table id='ctl00_ContentPlaceHolder1_CourseTable'><tr valign='middle'><td><table><tr><td>设计-实验 王师 H 1201 1-3周</td></tr></table></td></tr></table>";
    assert_eq!(
        exp("设计-实验", "1201", "王师", &[1, 2, 3], 1, &[1, 2]),
        actual(&imported(html, "huat"))
    );
}

#[test]
fn seu2017_joins_teacher_credit_and_retains_separate_weeks() {
    let html = "<table class='tableline'><tr><th>头</th></tr><tr><td>1</td><td>数学</td><td>陈师</td><td>2.5</td></tr></table><table class='tableline'><tr><th>头</th></tr><tr><td>上午</td><td>1-2节</td><td>数学<br>[1-5周]3-4节<br>A(单)<br>英语<br>[8周]5节<br>B</td></tr></table>";
    let mut want = expected("数学", "A", "陈师", &[1, 3, 5], 1, &[3, 4], 2.5, "");
    want.extend(exp("英语", "B", "", &[8], 1, &[5]));
    assert_eq!(want, actual(&imported(html, "seu_2017")));
    assert_eq!(
        BTreeSet::new(),
        actual(&imported(
            &html
                .replace("3-4节", "4-3节")
                .replace("[8周]5节", "[8周]0节"),
            "seu_2017"
        ))
    );
}

#[test]
fn shu_preserves_sparse_odd_weeks_and_second_arrangement() {
    let html = shu_card("一3-4单(1-3周,9周) 日11-12(2周,6周)", "数学");
    let mut want = expected("数学", "A101", "陈师", &[1, 3, 9], 1, &[3, 4], 3.5, "");
    want.extend(expected(
        "数学",
        "A101",
        "陈师",
        &[2, 6],
        7,
        &[11, 12],
        3.5,
        "",
    ));
    assert_eq!(want, actual(&imported(&html, "shu2024")));
    assert_eq!(
        BTreeSet::new(),
        actual(&imported(&shu_card("一3-4单(2周)", "数学"), "shu2024"))
    );
}

#[test]
fn shu_falls_back_to_desktop_and_uses_ten_week_schedule_default() {
    let cells = [
        "1", "物理", "代码", "2", "班级", "周师", "二1-2", "B", "x", "x", "x",
    ];
    let html = format!(
        "<div class='arranged-content'><table class='el-table__body'><tbody><tr class='el-table__row'>{}</tr></tbody></table></div>",
        cells.iter().map(|cell| format!("<td>{cell}</td>")).collect::<String>()
    );
    let weeks = (1..=10).collect::<Vec<_>>();
    assert_eq!(
        expected("物理", "B", "周师", &weeks, 2, &[1, 2], 2.0, ""),
        actual(&imported(&html, "shu2024"))
    );
    let periods = sleepy_jw::periods::resolve("", Some("shu2024"), "", &[]);
    assert_eq!(Some(&(12, "20:55".into(), "21:40".into())), periods.last());
}

#[test]
fn shu_rejects_malformed_nonempty_week_or_node_tokens_completely() {
    for timing in [
        "一3-4(abc5)",
        "一3-4(第2-坏5)",
        "一3-4(1周,abc5)",
        "前缀一3-4(2周)",
        "一3-4后缀(2周)",
        "一3-4(2周)后缀",
        "一3-4(3-2周)",
        "一3-4(2147483648周)",
    ] {
        assert_eq!(
            BTreeSet::new(),
            actual(&imported(&shu_card(timing, "数学"), "shu2024")),
            "{timing}"
        );
    }
}

#[test]
fn source_does_not_impose_thirty_node_or_366_week_limits_and_does_not_enumerate_huge_ranges() {
    let shu = imported(&shu_card("一31-32(400-401周)", "数学"), "shu2024");
    assert_eq!(
        expected("数学", "A101", "陈师", &[400, 401], 1, &[31, 32], 3.5, ""),
        actual(&shu)
    );
    let large = imported(&shu_card("一31-32单(1-2147483647周)", "数学"), "shu2024");
    let mut course = Course::new("数学", "A101", "陈师", 1, 31, 32, 1, i32::MAX);
    course.course_type = 1;
    course.credit = 3.5;
    assert_eq!(vec![course], large);
}

#[test]
fn tju_uses_headers_and_independent_week_fragments() {
    let labels = ["备注", "上课地点", "教师", "课程名称", "学分", "上课时间"];
    let values = [
        "实验",
        "B210",
        "陈师(主讲)王师(助教)",
        "数据库",
        "2.5",
        "星期一 3-4节[1-5单,8],星期三 7节[2-4双]",
    ];
    let html = format!(
        "<table class='el-table__header'><tr>{}</tr></table><table class='el-table__body'><tr>{}</tr></table>",
        labels.iter().map(|v| format!("<th>{v}</th>")).collect::<String>(),
        values.iter().map(|v| format!("<td>{v}</td>")).collect::<String>()
    );
    let mut want = expected(
        "数据库",
        "B210",
        "陈师,王师",
        &[1, 3, 5, 8],
        1,
        &[3, 4],
        2.5,
        "实验",
    );
    want.extend(expected(
        "数据库",
        "B210",
        "陈师,王师",
        &[2, 4],
        3,
        &[7],
        2.5,
        "实验",
    ));
    assert_eq!(want, actual(&imported(&html, "tju")));
    assert_eq!(
        BTreeSet::new(),
        actual(&imported(
            &html.replace("3-4节", "4-3节").replace("7节", "0节"),
            "tju"
        ))
    );
}

#[test]
fn tju_reads_embedded_room_when_location_column_is_absent() {
    let html = "<table class='el-table__header'><tr><th>课程名称</th><th>教师</th><th>教学安排</th></tr></table><table class='el-table__body'><tr><td>物理</td><td>李师</td><td>星期日 9-10节[6]D</td></tr></table>";
    assert_eq!(
        exp("物理", "D", "李师", &[6], 7, &[9, 10]),
        actual(&imported(html, "tju"))
    );
}

#[test]
fn hqu_transposes_day_and_node_and_room_length_overrides_last_pair() {
    let plan = "<table id='CoursePlanTable'><tr><td>数学</td><td>李师</td><td>4</td></tr></table>";
    let cells = format!("<td>星期一</td>{}<td><div>代码 数学</div><div>C(2节)</div><div>1-5周</div><div>单周</div></td>", "<td></td>".repeat(5));
    let html =
        format!("{plan}<table id='ArrangeTable'><tr><th>头</th></tr><tr>{cells}</tr></table>");
    assert_eq!(
        expected("数学", "C", "李师", &[1, 3, 5], 1, &[11, 12], 4.0, ""),
        actual(&imported(&html, "hqu"))
    );
    assert_eq!(
        expected("数学", "C", "李师", &[1, 3, 5], 1, &[11, 12, 13], 4.0, ""),
        actual(&imported(&html.replace("(2节)", ""), "hqu"))
    );
}

#[test]
fn hqu_keeps_day_across_empty_row_and_unknown_plan() {
    let html = "<table id='ArrangeTable'><tr><th>头</th></tr><tr><td>周一</td></tr><tr><td>周二</td><td><div>未知课</div><div>A</div><div>4周</div></td></tr></table>";
    assert_eq!(
        exp("未知课", "A", "", &[4], 2, &[1, 2]),
        actual(&imported(html, "hqu"))
    );
}

#[test]
fn hqu_matches_the_longest_unique_plan_name_instead_of_its_short_suffix() {
    let plans = "<table id='CoursePlanTable'><tr><td>数学</td><td>短名教师</td><td>1</td></tr><tr><td>高等数学</td><td>长名教师</td><td>4</td></tr></table>";
    let arrangement = "<table id='ArrangeTable'><tr><td>头</td></tr><tr><td>星期一</td><td><div>代码 高等数学</div><div>A</div><div>1-1周</div></td></tr></table>";
    assert_eq!(
        expected("高等数学", "A", "长名教师", &[1], 1, &[1, 2], 4.0, ""),
        actual(&imported(&format!("{plans}{arrangement}"), "hqu"))
    );
}

#[test]
fn changzhou_joins_teacher_and_keeps_slash_name_and_single_weeks() {
    let html = "<table id='GVxkall'><tr class='dg1-item'><td>x</td><td>数学</td><td>x</td><td>x</td><td>x</td><td>李师</td></tr></table><table id='GVxkkb'><tr class='dg1-item'><td>第一节</td><td>数学 A 单 1-5,8</td><td>实验/物理 B 全 2,6</td></tr><tr class='dg1-item'><td>第二节</td><td>数学 C 双 2-4</td></tr></table>";
    let mut want = exp("数学", "A", "李师", &[1, 3, 5], 1, &[1]);
    want.extend(exp("实验/物理", "B", "", &[2, 6], 2, &[1]));
    want.extend(exp("数学", "C", "李师", &[2, 4], 1, &[2]));
    assert_eq!(want, actual(&imported(html, "changzhou")));
}

#[test]
fn changzhou_rejects_reversed_zero_and_integer_overflow_weeks() {
    for week in ["9-2", "0-8", "1-2147483648"] {
        let html = format!("<table id='GVxkkb'><tr class='dg1-item'><td>1</td><td>数学 A 全 {week}</td></tr></table>");
        assert_eq!(BTreeSet::new(), actual(&imported(&html, "changzhou")));
    }
}

#[test]
fn changzhou_allows_positive_week_outside_former_artificial_bound() {
    let html =
        "<table id='GVxkkb'><tr class='dg1-item'><td>1</td><td>数学 A 全 400-401</td></tr></table>";
    assert_eq!(
        exp("数学", "A", "", &[400, 401], 1, &[1]),
        actual(&imported(html, "changzhou"))
    );
}

#[test]
fn huat_has_no_actual_credit_field_and_keeps_unknown_credit_zero() {
    let html = "<table id='ctl00_ContentPlaceHolder1_CourseTable'><tr valign='middle'><td><table><tbody><tr><td>设计-实验 王师 H 1201 1-1周</td></tr></tbody></table></td></tr></table>";
    assert_eq!(
        exp("设计-实验", "1201", "王师", &[1], 1, &[1, 2]),
        actual(&imported(html, "huat"))
    );
}

#[test]
fn shared_b_week_parsing_rejects_partial_malformed_lists_instead_of_keeping_valid_prefix() {
    for weeks in ["1-2,bad", "1-2,0", "1-2,9-3", "1-2,2147483648"] {
        let html = format!("<table class='el-table__header'><tr><th>课程名称</th><th>教师</th><th>上课时间</th></tr></table><table class='el-table__body'><tr><td>数学</td><td>王师</td><td>星期一 1-2节[{weeks}]A</td></tr></table>");
        assert_eq!(
            Vec::<Course>::new(),
            parser_for("tju", &html).unwrap().courses,
            "{weeks}"
        );
    }
}
