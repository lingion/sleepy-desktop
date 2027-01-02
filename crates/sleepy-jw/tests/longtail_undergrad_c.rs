//! UndergradC 族十布局(xhtd/xytc/cidp/sdpei/shu/cqu/jmpt/lngd/vatuu/yzzy)。
//! 基线 JwUndergradCParser.kt(b356e2349)与 JwUndergradCRoundThreeTest 11 例 +
//! JwUndergradCBoundaryTest 2 例 + JwUndergradCRoutingTest 10 例 +
//! JwUndergradCSourceShapeTest 4 例逐字对位, 另加 confidence 锚点锁定 1 例。
//! JwImportViewModel.parseHtmlStatic 与 assertDeclaredHtmlFrame 两腿中,
//! 帧遍历树尚未移植, 解析/注册/草稿三腿在 imported() 内断言。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{parser_for, select_best};

const C_TYPES: [&str; 10] = [
    "xhtd", "xytc", "cidp", "sdpei", "shu", "cqu", "jmpt", "lngd", "vatuu", "yzzy",
];

fn course(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
) -> Course {
    Course::new(name, room, teacher, day, sn, en, sw, ew)
}

fn typed(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
) -> Course {
    let mut value = course(name, room, teacher, day, sn, en, sw, ew);
    value.course_type = ty;
    value
}

fn credited(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    credit: f32,
) -> Course {
    let mut value = course(name, room, teacher, day, sn, en, sw, ew);
    value.credit = credit;
    value
}

fn noted(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
    note: &str,
) -> Course {
    let mut value = typed(name, room, teacher, day, sn, en, sw, ew, ty);
    value.note = note.into();
    value
}

fn imported(source: &str, ty: &str) -> Vec<Course> {
    let out = parser_for(ty, source).unwrap();
    assert_eq!(
        out.courses,
        select_best(source, Some(ty)).0,
        "selectBest {ty}"
    );
    let snapshot = JwImportDraftSnapshot {
        school: sleepy_jw::catalog::School {
            sort_key: "T".into(),
            name: "协议回归".into(),
            ty: Some(ty.into()),
            ..Default::default()
        },
        courses: out.courses.clone(),
        ..Default::default()
    };
    assert_eq!(
        out.courses,
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot))
            .unwrap()
            .courses
    );
    out.courses
}

fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = rows
        .iter()
        .flat_map(|c| {
            (c.start_week..=c.end_week)
                .filter(|week| c.course_type == 0 || week % 2 == c.course_type % 2)
                .flat_map(move |week| {
                    (c.start_node..=c.end_node).map(move |node| {
                        format!(
                            "{}|{}|{}|{}|{}|{}",
                            c.name, c.teacher, c.room, c.day, node, week
                        )
                    })
                })
        })
        .collect();
    out.sort();
    out
}

fn expected(
    name: &str,
    teacher: &str,
    room: &str,
    day: i32,
    nodes: &[i32],
    weeks: &[i32],
) -> Vec<String> {
    let mut out: Vec<String> = weeks
        .iter()
        .flat_map(|week| {
            nodes
                .iter()
                .map(move |node| format!("{name}|{teacher}|{room}|{day}|{node}|{week}"))
        })
        .collect();
    out.sort();
    out
}

fn span(name: &str, weeks: &str, teacher: &str, building: &str, room: &str) -> String {
    format!(
        "<div class='divOneClass'><span class='spLUName'>{name}</span><span class='spTeacherName'>{teacher}</span><span class='spWeekInfo'>{weeks}</span><span class='spBuilding'>{building}</span><span class='spClassroom'>{room}</span></div>"
    )
}

fn span_default(name: &str, weeks: &str) -> String {
    span(name, weeks, "王", "主", "101")
}

// ─── RoundThree 11 例 ────────────────────────────────────

#[test]
fn xhtd_five_field_groups_keep_separate_names_weeks_and_block_nodes() {
    let html = "<table id='kbtable'><tr><td><div id='2-3'><nobr>分析2</nobr><br>类别<br>王<br>第1-5周(单)<br>A<br>数字3<br>类别<br>李<br>第2,4周<br>B</div></td></tr></table>";
    let actual = imported(html, "xhtd");
    assert_eq!(
        vec![
            typed("分析2", "A", "王", 3, 3, 4, 1, 5, 1),
            course("数字3", "B", "李", 3, 3, 4, 2, 2),
            course("数字3", "B", "李", 3, 3, 4, 4, 4),
        ],
        actual
    );
    let mut want = expected("分析2", "王", "A", 3, &[3, 4], &[1, 3, 5]);
    want.extend(expected("数字3", "李", "B", 3, &[3, 4], &[2, 4]));
    want.sort();
    assert_eq!(want, occurrences(&actual));
}

#[test]
fn xytc_six_seven_eleven_thirteen_token_shapes_retain_the_bridge_records() {
    let cell = |tokens: &[&str]| format!("<td>{}</td>", tokens.join("&nbsp;"));
    let html = format!(
        "<table id='report_tSxsgrkbcx'><tr>{}{}{}{}</tr></table>",
        cell(&["一", "1-3单周", "星期1", "1-2节", "A", "王"]),
        cell(&["二", "2-4双周", "忽略", "星期2", "3-4节", "B", "李"]),
        cell(&[
            "三",
            "5周",
            "星期3",
            "5节",
            "C",
            "陈<br>四",
            "7周",
            "星期4",
            "7节",
            "D",
            "周"
        ]),
        cell(&[
            "五",
            "9周",
            "忽略",
            "星期5",
            "9节",
            "E",
            "吴<br>六",
            "11周",
            "忽略",
            "星期6",
            "11节",
            "F",
            "赵"
        ]),
    );
    let actual = imported(&html, "xytc");
    let records = vec![
        typed("一", "A", "王", 1, 1, 2, 1, 3, 1),
        typed("二", "B", "李", 2, 3, 4, 2, 4, 2),
        course("三", "C", "陈", 3, 5, 5, 5, 5),
        course("四", "D", "周", 4, 7, 7, 7, 7),
        course("五", "E", "吴", 5, 9, 9, 9, 9),
        course("六", "F", "赵", 6, 11, 11, 11, 11),
    ];
    assert_eq!(records, actual);
    let mut want = expected("一", "王", "A", 1, &[1, 2], &[1, 3]);
    want.extend(expected("二", "李", "B", 2, &[3, 4], &[2, 4]));
    want.extend(
        [
            "三|陈|C|3|5|5",
            "四|周|D|4|7|7",
            "五|吴|E|5|9|9",
            "六|赵|F|6|11|11",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    want.sort();
    assert_eq!(want, occurrences(&actual));
}

#[test]
fn cidp_data_class_is_already_the_first_node_and_circled_step_is_exact() {
    let html = format!(
        "<div id='scheduleTable'><div class='Content' data-week='7' data-class='3'>{}</div></div>",
        span_default("地学2", "1-8隔③周")
    );
    let actual = imported(&html, "cidp");
    assert_eq!(
        vec![1, 4, 7]
            .into_iter()
            .map(|w| course("地学2", "主101", "王", 7, 3, 4, w, w))
            .collect::<Vec<_>>(),
        actual
    );
    assert_eq!(
        expected("地学2", "王", "主101", 7, &[3, 4], &[1, 4, 7]),
        occurrences(&actual)
    );
    assert!(imported(&html.replace('③', "X"), "cidp").is_empty());
}

#[test]
fn sdpei_labelled_teaching_rows_and_rowspans_keep_weekday_coordinates() {
    let html = format!(
        "<table id='tableMain'><tr><th></th></tr><tr><th>第一节</th><td rowspan='2'>{}</td><td>{}</td></tr><tr><th>第二节</th><td>{}</td></tr><tr><th></th><td>忽略说明</td></tr></table>",
        span_default("《训练2》", "1,3周"),
        span("理论", "2-4双周", "李", "副", "202"),
        span("实践", "5周", "陈", "", "C"),
    );
    let actual = imported(&html, "sdpei");
    assert_eq!(
        vec![
            course("训练2", "主101", "王", 1, 1, 2, 1, 1),
            course("训练2", "主101", "王", 1, 1, 2, 3, 3),
            typed("理论", "副202", "李", 2, 1, 1, 2, 4, 2),
            course("实践", "C", "陈", 2, 2, 2, 5, 5),
        ],
        actual
    );
    let mut want = expected("训练2", "王", "主101", 1, &[1, 2], &[1, 3]);
    want.extend(expected("理论", "李", "副202", 2, &[1], &[2, 4]));
    want.push("实践|陈|C|2|2|5".into());
    want.sort();
    assert_eq!(want, occurrences(&actual));
}

#[test]
fn shu_credits_numeric_name_and_separate_weekday_week_sets_survive() {
    let fields = [
        "编号",
        "类别",
        "代数2",
        "2.5",
        "忽略",
        "李",
        "一1-2(1,3周)三5-6(2-6双周)",
        "A",
    ];
    let cells: String = fields.iter().map(|f| format!("<td>{f}</td>")).collect();
    let html = format!("<table><tr name='rowclass'>{cells}</tr></table>");
    let actual = imported(&html, "shu");
    assert_eq!(
        vec![
            credited("代数2", "A", "李", 1, 1, 2, 1, 1, 2.5),
            credited("代数2", "A", "李", 1, 1, 2, 3, 3, 2.5),
            {
                // 基线 JwCourse(...,2,6,2,credit=2.5f): 第 9 位参数是双周 type=2。
                let mut row = credited("代数2", "A", "李", 3, 5, 6, 2, 6, 2.5);
                row.course_type = 2;
                row
            },
        ],
        actual
    );
    let mut want = expected("代数2", "李", "A", 1, &[1, 2], &[1, 3]);
    want.extend(expected("代数2", "李", "A", 3, &[5, 6], &[2, 4, 6]));
    want.sort();
    assert_eq!(want, occurrences(&actual));
    assert!(imported(&html.replace("(1,3周)三5-6(2-6双周)", ""), "shu").is_empty());
}

#[test]
fn cqu_html_explicit_time_keeps_sparse_weeks_without_five_day_fallback() {
    let item = |time: &str| {
        format!(
            "<div class='item-box'><div class='item-name'>物理2[代码]</div><div class='item-location'>A</div><div class='item-instr'>王-主讲</div><div class='item-time'>{time}</div></div>"
        )
    };
    let html = format!(
        "<div class='print-schedule-table'>{}{}</div>",
        item("1,3周 3-4节 星期日"),
        item("1-16周 时间待定")
    );
    let actual = imported(&html, "cqu");
    assert_eq!(
        vec![
            course("物理2", "A", "王", 7, 3, 4, 1, 1),
            course("物理2", "A", "王", 7, 3, 4, 3, 3)
        ],
        actual
    );
    assert_eq!(
        expected("物理2", "王", "A", 7, &[3, 4], &[1, 3]),
        occurrences(&actual)
    );
}

#[test]
fn jmpt_day_rowspan_expires_and_note_inverse_parity_do_not_leak_between_tokens() {
    let row = |lead: &str, name: &str, weeks: &str, note: &str| {
        let rest: String = [
            weeks,
            "3",
            "4",
            name,
            "忽略",
            "李",
            "B",
            note,
            "不单周",
            "其他",
            "其他",
        ]
        .iter()
        .map(|v| format!("<td>{v}</td>"))
        .collect();
        format!("<tr>{lead}{rest}</tr>")
    };
    let html = format!(
        "<table class='admintable'></table><table class='admintable'>{}{}{}</table>",
        row(
            "<td rowspan='2'>星期三</td>",
            "工程2",
            "第1-4周、6周",
            "限选"
        ),
        row("", "工程3", "第8周", "实验"),
        row("", "错误继承", "第10周", ""),
    );
    let actual = imported(&html, "jmpt");
    assert_eq!(
        vec![
            noted("工程2", "B", "李", 3, 3, 4, 1, 4, 2, "限选"),
            noted("工程2", "B", "李", 3, 3, 4, 6, 6, 2, "限选"),
            noted("工程3", "B", "李", 3, 3, 4, 8, 8, 2, "实验"),
        ],
        actual
    );
    let mut want = expected("工程2", "李", "B", 3, &[3, 4], &[2, 4, 6]);
    want.extend(expected("工程3", "李", "B", 3, &[3, 4], &[8]));
    want.sort();
    assert_eq!(want, occurrences(&actual));
}

#[test]
fn lngd_modern_and_legacy_credits_are_decimal_and_teacher_does_not_cross_courses() {
    let modern = "<div id='root'><div class='kbappTimetableDayColumnRoot___1DlDV'><div class='kbappTimetableCourseRenderCourseItem___MgPtp'><div class='title___3o2RH'>机械2 2学分</div><div class='kbappTimetableCourseRenderCourseItemInfoText___2Zmwu'>1-3周张三 第1节-第2节 A</div></div><div class='kbappTimetableCourseRenderCourseItem___MgPtp'><div class='title___3o2RH'>力学3 2.5学分</div><div class='kbappTimetableCourseRenderCourseItemInfoText___2Zmwu'>5周 第3节-第4节 B</div></div></div></div>";
    let actual = imported(modern, "lngd");
    assert_eq!(
        vec![
            credited("机械2", "A", "张三", 1, 1, 2, 1, 3, 2.0),
            credited("力学3", "B", "", 1, 3, 4, 5, 5, 2.5),
        ],
        actual
    );
    let mut want = expected("机械2", "张三", "A", 1, &[1, 2], &[1, 2, 3]);
    want.extend(expected("力学3", "", "B", 1, &[3, 4], &[5]));
    want.sort();
    assert_eq!(want, occurrences(&actual));
    let old = "<div id='wdkb-kb'><div class='kbappTimetableContentContainer'><div class='kbappTimetableDayColumnRoot'><div class='kbappTimetableCourseRenderCourseItemContainer'><div class='kbappTimetableCourseRenderCourseItemInfoText'>旧课2 1.5学分</div><div class='kbappTimetableCourseRenderCourseItemInfoText'>2周李四 第5节-第6节 C</div></div></div></div></div>";
    let old_actual = imported(old, "lngd");
    assert_eq!(
        vec![credited("旧课2", "C", "李四", 1, 5, 6, 2, 2, 1.5)],
        old_actual
    );
    assert_eq!(
        expected("旧课2", "李四", "C", 1, &[5, 6], &[2]),
        occurrences(&old_actual)
    );
}

#[test]
fn vatuu_header_offset_and_parenthesized_teacher_preserve_all_four_field_groups() {
    let html = "<table class='table_border'><tr><td>节次</td><td>星期一</td><td>星期二</td></tr><tr><td>1</td><td>英语2（王）<br>1,3周<br>A<br><br>英语3(李)<br>2-4双周<br>B<br></td><td></td></tr></table>";
    let actual = imported(html, "vatuu");
    assert_eq!(
        vec![
            course("英语2", "A", "王", 1, 1, 1, 1, 1),
            course("英语2", "A", "王", 1, 1, 1, 3, 3),
            typed("英语3", "B", "李", 1, 1, 1, 2, 4, 2),
        ],
        actual
    );
    let mut want = expected("英语2", "王", "A", 1, &[1], &[1, 3]);
    want.extend(expected("英语3", "李", "B", 1, &[1], &[2, 4]));
    want.sort();
    assert_eq!(want, occurrences(&actual));
    assert!(imported(
        &html.replace("class='table_border'", "class='table_border' id='table3'"),
        "vatuu"
    )
    .is_empty());
}

#[test]
fn yzzy_adjacent_names_with_different_teachers_rooms_never_blend_fields() {
    let cell = |teacher: &str, room: &str| {
        format!(
            "<td><div class='kbcontent'><font onmouseover='kbtc(this);'>护理2</font><font title='周次(节次)'>1,3(周)</font><font title='教室'>{room}</font><font title='教师'>{teacher}</font></div></td>"
        )
    };
    let html = format!(
        "<table id='timetable'><tr><td>标题</td></tr><tr>{}</tr><tr>{}</tr></table>",
        cell("王", "A"),
        cell("李", "B")
    );
    let actual = imported(&html, "yzzy");
    assert_eq!(
        vec![
            course("护理2", "A", "王", 1, 1, 1, 1, 1),
            course("护理2", "A", "王", 1, 1, 1, 3, 3),
            course("护理2", "B", "李", 1, 2, 2, 1, 1),
            course("护理2", "B", "李", 1, 2, 2, 3, 3),
        ],
        actual
    );
    let mut want = expected("护理2", "王", "A", 1, &[1], &[1, 3]);
    want.extend(expected("护理2", "李", "B", 1, &[2], &[1, 3]));
    want.sort();
    assert_eq!(want, occurrences(&actual));
}

#[test]
fn declared_layouts_never_manufacture_classes_from_foreign_json() {
    let foreign = "{\"courseName\":\"外来课程\",\"day\":1,\"startWeek\":1,\"endWeek\":20}";
    for ty in C_TYPES {
        assert!(imported(foreign, ty).is_empty(), "{ty}");
    }
}

// ─── Boundary 2 例 ─────────────────────────────────────

#[test]
fn xhtd_more_than_fifteen_blocks_and_blank_optional_teacher_remain_aligned() {
    let html = "<div id='kbtable'><div id='16-7'><nobr>远端2</nobr><br>类别<br><br>第5周<br>A<br></div></div>";
    let actual = parser_for("xhtd", html).unwrap().courses;
    assert_eq!(vec![course("远端2", "A", "", 7, 31, 32, 5, 5)], actual);
    assert_eq!(
        vec!["远端2||A|7|31|5", "远端2||A|7|32|5"],
        actual
            .iter()
            .flat_map(|c| {
                (c.start_week..=c.end_week).flat_map(move |w| {
                    (c.start_node..=c.end_node).map(move |n| {
                        format!("{}|{}|{}|{}|{}|{}", c.name, c.teacher, c.room, c.day, n, w)
                    })
                })
            })
            .collect::<Vec<_>>()
    );
}

#[test]
fn cqu_explicit_thirty_first_node_remains_valid_without_school_bound_evidence() {
    let html = "<div class='print-schedule-table'><div class='item-box'><div class='item-name'>高节2</div><div class='item-location'>B</div><div class='item-instr'>王</div><div class='item-time'>5周 31-32节 星期一</div></div></div>";
    let actual = parser_for("cqu", html).unwrap().courses;
    assert_eq!(vec![course("高节2", "B", "王", 1, 31, 32, 5, 5)], actual);
    assert_eq!(
        vec!["高节2|王|B|1|31|5", "高节2|王|B|1|32|5"],
        actual
            .iter()
            .flat_map(|c| {
                (c.start_week..=c.end_week).flat_map(move |w| {
                    (c.start_node..=c.end_node).map(move |n| {
                        format!("{}|{}|{}|{}|{}|{}", c.name, c.teacher, c.room, c.day, n, w)
                    })
                })
            })
            .collect::<Vec<_>>()
    );
}

// ─── Routing 10 例(逐字为参数化表) ─────────────────────

fn routing(type_: &str, source: &str, expected_course: Course) {
    let (courses, attempts) = select_best(source, Some(type_));
    assert_eq!(vec![expected_course], courses, "{type_}");
    assert!(
        attempts.iter().any(|a| a.ty.as_deref() == Some(type_)
            && a.course_count == 1
            && a.exception.is_none()),
        "{type_}"
    );
    assert!(
        select_best(
            "{\"activities\":[{\"courseName\":\"外来\",\"weekday\":1,\"weeks\":[5]}]}",
            Some(type_)
        )
        .0
        .is_empty(),
        "{type_}"
    );
}

#[test]
fn routing_xhtd() {
    let html = "<div id='kbtable'><div id='1-1'><nobr>课程2</nobr><br>类别<br>王<br>第5周<br>A</div></div>";
    routing("xhtd", html, course("课程2", "A", "王", 1, 1, 2, 5, 5));
}

#[test]
fn routing_xytc() {
    let html = "<table id='report_tSxsgrkbcx'><tr><td>课程2&nbsp;5周&nbsp;星期1&nbsp;1节&nbsp;A&nbsp;王</td></tr></table>";
    routing("xytc", html, course("课程2", "A", "王", 1, 1, 1, 5, 5));
}

#[test]
fn routing_cidp() {
    let html = format!(
        "<div id='scheduleTable'><div class='Content' data-week='1' data-class='1'>{}</div></div>",
        "<div class='divOneClass'><span class='spLUName'>课程2</span><span class='spTeacherName'>王</span><span class='spWeekInfo'>5周</span><span class='spClassroom'>A</span></div>"
    );
    routing(
        "cidp",
        html.as_str(),
        course("课程2", "A", "王", 1, 1, 2, 5, 5),
    );
}

#[test]
fn routing_sdpei() {
    let html = format!(
        "<table id='tableMain'><tr><th>第一节</th><td>{}</td></tr></table>",
        "<div class='divOneClass'><span class='spLUName'>课程2</span><span class='spTeacherName'>王</span><span class='spWeekInfo'>5周</span><span class='spClassroom'>A</span></div>"
    );
    routing(
        "sdpei",
        html.as_str(),
        course("课程2", "A", "王", 1, 1, 1, 5, 5),
    );
}

#[test]
fn routing_shu() {
    let cells: String = [
        "编号",
        "类别",
        "课程2",
        "2.5",
        "其他",
        "王",
        "一1-1(5周)",
        "A",
    ]
    .iter()
    .map(|v| format!("<td>{v}</td>"))
    .collect();
    let html = format!("<table><tr name='rowclass'>{cells}</tr></table>");
    routing(
        "shu",
        html.as_str(),
        credited("课程2", "A", "王", 1, 1, 1, 5, 5, 2.5),
    );
}

#[test]
fn routing_cqu() {
    let html = "<div class='print-schedule-table'><div class='item-box'><div class='item-name'>课程2[代码]</div><div class='item-location'>A</div><div class='item-instr'>王-主讲</div><div class='item-time'>5周 1节 星期一</div></div></div>";
    routing("cqu", html, course("课程2", "A", "王", 1, 1, 1, 5, 5));
}

#[test]
fn routing_jmpt() {
    let cells: String = [
        "第5周", "1", "1", "课程2", "其他", "王", "A", "限选", "每周", "其他", "其他",
    ]
    .iter()
    .map(|v| format!("<td>{v}</td>"))
    .collect();
    let html = format!(
        "<table class='admintable'></table><table class='admintable'><tr><td rowspan='1'>星期一</td>{cells}</tr></table>"
    );
    routing(
        "jmpt",
        html.as_str(),
        noted("课程2", "A", "王", 1, 1, 1, 5, 5, 0, "限选"),
    );
}

#[test]
fn routing_lngd() {
    let html = "<div id='root'><div class='kbappTimetableDayColumnRoot___1DlDV'><div class='kbappTimetableCourseRenderCourseItem___MgPtp'><div class='title___3o2RH'>课程2 2.5学分</div><div class='kbappTimetableCourseRenderCourseItemInfoText___2Zmwu'>5周王 第1节-第1节 A</div></div></div></div>";
    routing(
        "lngd",
        html,
        credited("课程2", "A", "王", 1, 1, 1, 5, 5, 2.5),
    );
}

#[test]
fn routing_vatuu() {
    let html = "<table class='table_border'><tr><td>节</td><td>星期一</td></tr><tr><td>1</td><td>课程2(王)<br>5周<br>A<br></td></tr></table>";
    routing("vatuu", html, course("课程2", "A", "王", 1, 1, 1, 5, 5));
}

#[test]
fn routing_yzzy() {
    let html = "<table id='timetable'><tr><td>标题</td></tr><tr><td><div class='kbcontent'><font onmouseover='kbtc(this);'>课程2</font><font title='周次(节次)'>5(周)</font><font title='教室'>A</font><font title='教师'>王</font></div></td></tr></table>";
    routing("yzzy", html, course("课程2", "A", "王", 1, 1, 1, 5, 5));
}

// ─── SourceShape 4 例 ──────────────────────────────────

#[test]
fn xytc_three_bridge_fragments_use_both_source_length_branches() {
    let cell = |bridge: &str| {
        format!("<td>前课&nbsp;5周&nbsp;星期1&nbsp;1节&nbsp;A&nbsp;{bridge}&nbsp;7周&nbsp;星期2&nbsp;3节&nbsp;B&nbsp;李</td>")
    };
    let html = format!(
        "<table id='report_tSxsgrkbcx'><tr>{}{}</tr></table>",
        cell("王<br>陈<br>后课"),
        cell("王<br><b>陈</b><br>后课")
    );
    let actual = imported(&html, "xytc");
    assert_eq!(
        vec![
            course("前课", "A", "王陈", 1, 1, 1, 5, 5),
            course("后课", "B", "李", 2, 3, 3, 7, 7),
            course("前课", "A", "王", 1, 1, 1, 5, 5),
            course("陈后课", "B", "李", 2, 3, 3, 7, 7),
        ],
        actual
    );
    let mut want = vec![
        "前课|王陈|A|1|1|5".to_string(),
        "后课|李|B|2|3|7".to_string(),
        "前课|王|A|1|1|5".to_string(),
        "陈后课|李|B|2|3|7".to_string(),
    ];
    want.sort();
    assert_eq!(want, occurrences(&actual));
}

#[test]
fn shu_leading_parity_before_explicit_weeks_does_not_default_whole_semester() {
    let cells: String = [
        "编号",
        "类别",
        "上海2",
        "2",
        "其他",
        "王",
        "一1-2(单第1-5周)三3-4(双第2-6周)",
        "A",
    ]
    .iter()
    .map(|v| format!("<td>{v}</td>"))
    .collect();
    let html = format!("<table><tr name='rowclass'>{cells}</tr></table>");
    let actual = imported(&html, "shu");
    assert_eq!(
        vec![
            typed("上海2", "A", "王", 1, 1, 2, 1, 5, 1),
            typed("上海2", "A", "王", 3, 3, 4, 2, 6, 2),
        ]
        .into_iter()
        .map(|mut c| {
            c.credit = 2.0;
            c
        })
        .collect::<Vec<_>>(),
        actual
    );
    let mut want: Vec<String> = Vec::new();
    for week in [1, 3, 5] {
        for node in [1, 2] {
            want.push(format!("上海2|王|A|1|{node}|{week}"));
        }
    }
    for week in [2, 4, 6] {
        for node in [3, 4] {
            want.push(format!("上海2|王|A|3|{node}|{week}"));
        }
    }
    want.sort();
    assert_eq!(want, occurrences(&actual));
}

#[test]
fn vatuu_leading_descriptive_text_does_not_discard_final_four_source_fields() {
    let html = "<table class='table_border'><tr><td>节</td><td>星期一</td></tr><tr><td>1</td><td>课表提示<br>英语2(王)<br>5周<br>A<br></td></tr></table>";
    let actual = imported(html, "vatuu");
    assert_eq!(vec![course("英语2", "A", "王", 1, 1, 1, 5, 5)], actual);
    assert_eq!(vec!["英语2|王|A|1|1|5".to_string()], occurrences(&actual));
}

#[test]
fn xhtd_parity_parentheses_before_week_character_retain_exact_odd_occurrences() {
    let html = "<div id='kbtable'><div id='1-1'><nobr>西华2</nobr><br>类别<br>王<br>第1-5(单)周<br>A</div></div>";
    let actual = imported(html, "xhtd");
    assert_eq!(vec![typed("西华2", "A", "王", 1, 1, 2, 1, 5, 1)], actual);
    assert_eq!(
        expected("西华2", "王", "A", 1, &[1, 2], &[1, 3, 5]),
        occurrences(&actual)
    );
}

// ─── confidence 锚点锁定 ───────────────────────────────

#[test]
fn confidence_is_one_hundred_on_anchor_hits_and_zero_off_layout() {
    let cases: [(&str, String); 10] = [
        (
            "xhtd",
            "<div id='kbtable'><div id='1-1'></div></div>".into(),
        ),
        ("xytc", "<table id='report_tSxsgrkbcx'></table>".into()),
        (
            "cidp",
            "<div id='scheduleTable'><div class='Content'></div></div>".into(),
        ),
        ("sdpei", "<table id='tableMain'></table>".into()),
        ("shu", "<div name='rowclass'></div>".into()),
        (
            "cqu",
            "<div class='print-schedule-table'><div class='item-box'></div></div>".into(),
        ),
        (
            "jmpt",
            "<table class='admintable'></table><table class='admintable'></table>".into(),
        ),
        (
            "lngd",
            "<div id='root'><div class='kbappTimetableDayColumnRoot___1DlDV'></div></div>".into(),
        ),
        ("vatuu", "<table class='table_border'></table>".into()),
        // div 必须是 td 后代: table 直属 div 会被 HTML5 寄养规则移出表外。
        (
            "yzzy",
            "<table id='timetable'><tr><td><div class='kbcontent'></div></td></tr></table>".into(),
        ),
    ];
    for (ty, html) in cases {
        assert_eq!(100, parser_for(ty, &html).unwrap().confidence, "{ty}");
        assert_eq!(0, parser_for(ty, "").unwrap().confidence, "{ty} empty");
    }
}
