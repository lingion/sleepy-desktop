//! JwPostgradSchoolParser.kt(622 行, b356e2349)直译族: 14 个声明协议
//! (xjtu_post/uestc_post/bfa_post/gdbyxy/cupl_post/ysu_post/whu_post/
//! hrbeu_post/shtu_post/ustc_post/xauat_post/zju_post/csv/shuwei_old)。
//! 基线三份测试逐字对位: RoundTwoSchoolTest 16 + RoundTwoRoutingTest 14
//! + ContainerResilienceTest 4×11 + MetadataTest 3 + ShtuNameRoundThreeTest 1
//! + ZjuPostExplicitPeriodTest 5 + LegacyScriptBindingTest 12。

use sleepy_jw::calendar;
use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::periods;
use sleepy_jw::registry::{parser_for, select_best};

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
    let mut value = Course::new(name, room, teacher, day, sn, en, sw, ew);
    value.course_type = ty;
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

fn credited(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
    credit: f32,
    note: &str,
) -> Course {
    let mut value = typed(name, room, teacher, day, sn, en, sw, ew, ty);
    value.credit = credit;
    value.note = note.into();
    value
}

fn clocked(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
    start_time: &str,
    end_time: &str,
    note: &str,
) -> Course {
    let mut value = noted(name, room, teacher, day, sn, en, sw, ew, ty, note);
    value.start_time = start_time.into();
    value.end_time = end_time.into();
    value
}

fn imported(ty: &str, source: &str) -> Vec<Course> {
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

/// RoundTwoSchoolTest.occurrences: 按奇偶展开所有周节组合后排序。
fn occurrences(courses: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for course in courses {
        for week in course.start_week..=course.end_week {
            if course.course_type != 0 && week % 2 != course.course_type % 2 {
                continue;
            }
            for node in course.start_node..=course.end_node {
                out.push(format!(
                    "{}|{}|{}|{}|{}|{}",
                    course.name, course.teacher, course.room, course.day, node, week
                ));
            }
        }
    }
    out.sort();
    out
}

const XJTU: &str = "<table id=\"tbl\"><tr><td id=\"abc3\">课程：数学分析2<br>班级：A班<br>教师：王<br>教室：东楼<br>节次：1,3-4<br>周次：第1-3单周，第7周</td></tr></table>";

// ─── JwPostgradRoundTwoSchoolTest ────────────────────────

#[test]
fn xjtu_distinct_weeks_and_nodes_keep_name_suffix_and_fields() {
    let actual = imported("xjtu_post", XJTU);
    assert_eq!(
        vec![
            typed("数学分析2A班", "东楼", "王", 3, 1, 1, 1, 3, 1),
            typed("数学分析2A班", "东楼", "王", 3, 3, 4, 1, 3, 1),
            typed("数学分析2A班", "东楼", "王", 3, 1, 1, 7, 7, 0),
            typed("数学分析2A班", "东楼", "王", 3, 3, 4, 7, 7, 0),
        ],
        actual
    );
    assert_eq!(
        vec![1, 3, 7]
            .into_iter()
            .flat_map(|w| [1, 3, 4].map(move |n| format!("数学分析2A班|王|东楼|3|{n}|{w}")))
            .collect::<Vec<_>>()
            .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn uestc_eight_slash_fields_align_separate_meetings() {
    let html = "<table id=\"tbl\"><tr><th>表头</th></tr><tr><td>节次</td><td>代码/光学/属性/院系/李/2-6双周,9周/(5~6)/A101， 代码/专题/属性/院系//5周/(9)/</td></tr></table>";
    let actual = imported("uestc_post", html);
    assert_eq!(
        vec![
            typed("光学", "A101", "李", 1, 5, 6, 2, 6, 2),
            typed("光学", "A101", "李", 1, 5, 6, 9, 9, 0),
            typed("专题", "", "", 1, 9, 9, 5, 5, 0),
        ],
        actual
    );
    assert_eq!(
        [2, 4, 6, 9]
            .into_iter()
            .flat_map(|w| [5, 6].map(move |n| format!("光学|李|A101|1|{n}|{w}")))
            .chain(std::iter::once("专题|||1|9|5".to_string()))
            .collect::<Vec<_>>()
            .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn bfa_empty_weekday_cell_retains_day_and_note_workload() {
    let html = "<div id=\"table\"><table class=\"pages-sec-student-scheme-pages-student-timetable-query-timetable-index-tableContent\"><tr><td _nk=\"\"></td><td _nk=\"2\"><div><p>序号</p><p>影像2</p><p>限选</p><p>周</p><p>摄影棚[1-8]</p></div><div>1-2节</div></td></tr></table></div>";
    let actual = imported("bfa_post", html);
    assert_eq!(
        vec![credited(
            "影像2",
            "摄影棚",
            "周",
            2,
            1,
            2,
            1,
            8,
            0,
            1.0,
            "限选"
        )],
        actual
    );
    assert_eq!(
        (1..=8)
            .flat_map(|w| [1, 2].map(move |n| format!("影像2|周|摄影棚|2|{n}|{w}")))
            .collect::<Vec<_>>()
            .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn gdbyxy_last_nested_table_discrete_weeks_and_underscore_room() {
    let html = "<div id=\"pageRpt\"><table><tr><td>[X1]伪课程<br>伪教师<br>[1-20周]一[1-2节]<br>伪教室<br></td></tr></table><table><tr><td>[A123]法理<br>陈<br>[1,3-5周]日[7-8节]单<br>主楼_201_多余<br></td></tr></table></div>";
    let actual = imported("gdbyxy", html);
    assert_eq!(
        vec![
            typed("法理", "主楼-201", "陈", 7, 7, 8, 1, 1, 1),
            typed("法理", "主楼-201", "陈", 7, 7, 8, 3, 5, 1),
        ],
        actual
    );
    assert_eq!(
        [1, 3, 5]
            .into_iter()
            .flat_map(|w| [7, 8].map(move |n| format!("法理|陈|主楼-201|7|{n}|{w}")))
            .collect::<Vec<_>>()
            .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn malformed_entries_preserve_later_valid_courses_without_defaults() {
    assert!(imported(
        "xjtu_post",
        "<table id='tbl'><tr><td id='abc0'>课程：坏课<br>A<br>王<br>房<br>1-2<br>1-20</td></tr></table>"
    )
    .is_empty());
    let html = "<table id=\"tbl\"><tr><th>头</th></tr><tr><td>节</td><td>x/坏课/x/x/王/待定/(1-2)/A， x/好课/x/x/李/5周/(3)/B</td></tr></table>";
    assert_eq!(
        vec![typed("好课", "B", "李", 1, 3, 3, 5, 5, 0)],
        imported("uestc_post", html)
    );
}

#[test]
fn cupl_sunday_header_rowspan_and_optional_campus_retain_each_arrangement() {
    let html = "<table id=\"tabCT\"><tr><th>节次</th><th>星期日</th><th>星期一</th></tr><tr><td>第1节</td><td rowspan=\"2\"><b>法史</b><br>周次：第1-3周<br>校区：海淀<br>教室：研101<br>教师：陈</td><td><b>专题</b><br>第5周<br>教室：昌平<br>教师：赵</td></tr><tr><td>第2节</td><td><b>周一后课</b><br>第7周<br>教室：A<br>教师：李</td></tr></table>";
    let actual = imported("cupl_post", html);
    assert_eq!(
        vec![
            typed("法史", "研101", "陈", 7, 1, 2, 1, 3, 0),
            typed("专题", "昌平", "赵", 1, 1, 1, 5, 5, 0),
            typed("周一后课", "A", "李", 1, 2, 2, 7, 7, 0),
        ],
        actual
    );
    assert_eq!(
        [1, 2, 3]
            .into_iter()
            .flat_map(|w| [1, 2].map(move |n| format!("法史|陈|研101|7|{n}|{w}")))
            .chain([
                "专题|赵|昌平|1|1|5".to_string(),
                "周一后课|李|A|1|2|7".to_string()
            ])
            .collect::<Vec<_>>()
            .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn ysu_alternate_anchor_separate_groups_and_rowspans_keep_weekday() {
    let html = "<table id=\"MainWork_DataGrid1\"><tr align=\"center\"><th>节次</th><th>星期一</th><th>星期二</th></tr><tr><td align=\"center\">1</td><td rowspan=\"2\">机械<br>[第1-5单周,第8周](教师：吴)(教室:B)<br><br>方法<br>[第6周](教师：王)(教室:C)</td><td>设计<br>[第2-4双周](教师：李)(教室:D)</td></tr><tr><td align=\"center\">2</td><td>后续<br>[第9周](教师：陈)(教室:E)</td></tr></table>";
    let actual = imported("ysu_post", html);
    assert_eq!(
        vec![
            typed("机械", "B", "吴", 1, 1, 2, 1, 5, 1),
            typed("机械", "B", "吴", 1, 1, 2, 8, 8, 0),
            typed("方法", "C", "王", 1, 1, 2, 6, 6, 0),
            typed("设计", "D", "李", 2, 1, 1, 2, 4, 2),
            typed("后续", "E", "陈", 2, 2, 2, 9, 9, 0),
        ],
        actual
    );
    assert_eq!(
        [1, 3, 5, 8]
            .into_iter()
            .flat_map(|w| [1, 2].map(move |n| format!("机械|吴|B|1|{n}|{w}")))
            .chain([
                "方法|王|C|1|1|6".to_string(),
                "方法|王|C|1|2|6".to_string(),
                "设计|李|D|2|1|2".to_string(),
                "设计|李|D|2|1|4".to_string(),
                "后续|陈|E|2|2|9".to_string(),
            ])
            .collect::<Vec<_>>()
            .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn whu_keeps_numeric_course_suffix_and_room_teacher_variants() {
    let html = "<div class=\"table_con\"><table><tr><td rowspan=\"2\">上午</td><td>1</td><td>数学分析2 1-3单周1-2节 A，B 张<br>123 5周3节 李</td></tr><tr><td>2</td><td>数学分析1 4周5节</td><td>实验 7周7-8节 王</td></tr></table></div>";
    let actual = imported("whu_post", html);
    assert_eq!(
        vec![
            typed("数学分析2", "A,B", "张", 1, 1, 2, 1, 3, 1),
            typed("123", "", "李", 1, 3, 3, 5, 5, 0),
            typed("数学分析1", "", "", 1, 5, 5, 4, 4, 0),
            typed("实验", "", "王", 2, 7, 8, 7, 7, 0),
        ],
        actual
    );
    assert_eq!(
        [
            "数学分析2|张|A,B|1|1|1",
            "数学分析2|张|A,B|1|2|1",
            "数学分析2|张|A,B|1|1|3",
            "数学分析2|张|A,B|1|2|3",
            "123|李||1|3|5",
            "数学分析1|||1|5|4",
            "实验|王||2|7|7",
            "实验|王||2|8|7",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn hrbeu_teacher_week_enumeration_does_not_insert_week_two() {
    let html = "<div id=\"StuCul_TimetableQry_TimeTable\"><table class=\"WtbodyZlistS\"><tr><td>节次</td><td field=\"Wednesday\">课程:数学分析2<br>教师:一班多师 2班<br>节次:1,3-4<br>周次:1,3周(甲);4-6双周(乙)<br>教室:研楼<br>备注:限选</td></tr></table></div>";
    let actual = imported("hrbeu_post", html);
    assert_eq!(
        vec![
            noted(
                "数学分析2(2班)",
                "研楼",
                "甲",
                3,
                1,
                1,
                1,
                1,
                0,
                "备注:限选"
            ),
            noted(
                "数学分析2(2班)",
                "研楼",
                "甲",
                3,
                3,
                4,
                1,
                1,
                0,
                "备注:限选"
            ),
            noted(
                "数学分析2(2班)",
                "研楼",
                "甲",
                3,
                1,
                1,
                3,
                3,
                0,
                "备注:限选"
            ),
            noted(
                "数学分析2(2班)",
                "研楼",
                "甲",
                3,
                3,
                4,
                3,
                3,
                0,
                "备注:限选"
            ),
            noted(
                "数学分析2(2班)",
                "研楼",
                "乙",
                3,
                1,
                1,
                4,
                6,
                2,
                "备注:限选"
            ),
            noted(
                "数学分析2(2班)",
                "研楼",
                "乙",
                3,
                3,
                4,
                4,
                6,
                2,
                "备注:限选"
            ),
        ],
        actual
    );
    assert_eq!(
        [1, 3]
            .into_iter()
            .flat_map(|w| [1, 3, 4].map(move |n| format!("数学分析2(2班)|甲|研楼|3|{n}|{w}")))
            .chain([4, 6].into_iter().flat_map(|w| {
                [1, 3, 4].map(move |n| format!("数学分析2(2班)|乙|研楼|3|{n}|{w}"))
            }))
            .collect::<Vec<_>>()
            .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn grid_invalid_spans_and_malformed_timing_do_not_invent_positions_or_weeks() {
    assert!(imported(
        "cupl_post",
        "<table id='tabCT'><tr><th>头</th></tr><tr><td rowspan='0'><b>法史</b><br>第5周<br>教室：B<br>教师：王</td></tr></table>"
    )
    .is_empty());
    assert!(imported(
        "hrbeu_post",
        "<div id='StuCul_TimetableQry_TimeTable'><table class='WtbodyZlistS'><tr><td>节</td><td field='monday'>课程:坏<br>教师:王<br>节次:1-2<br>周次:待定<br>教室:B</td></tr></table></div>"
    )
    .is_empty());
}

#[test]
fn old_shtu_singleton_exclusions_and_adjacent_node_differences_remain_exact() {
    let html = "<table id=\"div-table\"><tr><td>节次</td><td>周一</td></tr><tr><td>1</td><td>统计2班<br>王<br>A<br>第1-5周(除第2,4周)</td></tr><tr><td>2</td><td>统计2班<br>王<br>A<br>第1-5周(除第3周)</td></tr><tr><td>3</td><td>代数1班<br>李<br>B<br>第5周</td></tr></table>";
    let actual = imported("shtu_post", html);
    let mut expected: Vec<Course> = [1, 3, 5]
        .into_iter()
        .map(|w| typed("统计2班", "A", "王", 1, 1, 1, w, w, 0))
        .collect();
    expected.extend(
        [1, 2, 4, 5]
            .into_iter()
            .map(|w| typed("统计2班", "A", "王", 1, 2, 2, w, w, 0)),
    );
    expected.push(typed("代数1班", "B", "李", 1, 3, 3, 5, 5, 0));
    assert_eq!(expected, actual);
    assert_eq!(
        [
            "统计2班|王|A|1|1|1",
            "统计2班|王|A|1|1|3",
            "统计2班|王|A|1|1|5",
            "统计2班|王|A|1|2|1",
            "统计2班|王|A|1|2|2",
            "统计2班|王|A|1|2|4",
            "统计2班|王|A|1|2|5",
            "代数1班|李|B|1|3|5",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn ustc_semicolon_appointments_retain_note_sparse_periods_parity_and_explicit_clocks() {
    let fields = [
        "序号",
        "限选",
        "代码",
        "院系",
        "类别",
        "量子2",
        "1~3(单周);4~6(双周)",
        "周",
        "A101: 1(1,3);B201: 2(8:40~10:20)",
    ];
    let html = format!(
        "<table id='tablexskbcx-index-table'><tr>{}</tr></table>",
        fields
            .iter()
            .map(|f| format!("<td><span>{f}</span></td>"))
            .collect::<String>()
    );
    let actual = imported("ustc_post", &html);
    assert_eq!(
        vec![
            noted("量子2", "A101", "周", 1, 1, 1, 1, 3, 1, "限选"),
            noted("量子2", "A101", "周", 1, 3, 3, 1, 3, 1, "限选"),
            clocked("量子2", "B201", "周", 2, 2, 3, 4, 6, 2, "08:40", "10:20", "限选"),
        ],
        actual
    );
    assert_eq!(
        [
            "量子2|周|A101|1|1|1",
            "量子2|周|A101|1|3|1",
            "量子2|周|A101|1|1|3",
            "量子2|周|A101|1|3|3",
            "量子2|周|B201|2|2|4",
            "量子2|周|B201|2|3|4",
            "量子2|周|B201|2|2|6",
            "量子2|周|B201|2|3|6",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn xauat_script_assignments_ignore_comments_and_read_either_parity_marker() {
    let html = "<script>\n            var td = document.getElementById('td_3_47');\n            td.innerHTML += \"课程:结构2<br>编号:A1<br>教师：陈（主讲）<br>地点-主楼(第2-6周 双周)\";\n            // var td = document.getElementById('td_1_41'); td.innerHTML += \"课程:伪课<br>x<br>教师：伪<br>地点-伪(第1-20周 单周)\";\n            var td = document.getElementById('td_7_49');\n            td.innerHTML += \"课程:专题<br>编号:B1<br>主讲教师：李<br>地点-副楼(第5周 每周)\";\n        </script>";
    let actual = imported("xauat_post", html);
    assert_eq!(
        vec![
            typed("结构2", "主楼", "陈", 3, 7, 7, 2, 6, 2),
            typed("专题", "副楼", "李", 7, 9, 9, 5, 5, 0),
        ],
        actual
    );
    assert_eq!(
        [
            "结构2|陈|主楼|3|7|2",
            "结构2|陈|主楼|3|7|4",
            "结构2|陈|主楼|3|7|6",
            "专题|李|副楼|7|9|5"
        ]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn zju_json_html_rowspan_explicit_chinese_weeks_and_no_page_index_fallback() {
    fn anchor(name: &str, weeks: &str, teacher: &str, room: &str) -> String {
        format!("<a><strong>{name}</strong><br><br>类别<br>时间||({weeks} 周)<br>{teacher}<br>{room}</a>")
    }
    let page = format!(
        "<div><form id='kcbForm'></form><table><tr><th>头</th></tr><tr><td rowspan='2'>{}</td><td>{}</td></tr><tr><td>{}</td></tr></table></div>",
        anchor("研讨", "前二", "王", "A"),
        anchor("专题", "3,5", "李", "B"),
        anchor("坏课", "待定", "赵", "C")
    );
    let source = serde_json::json!([page]).to_string();
    let actual = imported("zju_post", &source);
    assert_eq!(
        vec![
            typed("研讨", "A", "王", 1, 1, 2, 1, 2, 0),
            typed("专题", "B", "李", 2, 1, 1, 3, 3, 0),
            typed("专题", "B", "李", 2, 1, 1, 5, 5, 0),
        ],
        actual
    );
    assert_eq!(
        [
            "研讨|王|A|1|1|1",
            "研讨|王|A|1|2|1",
            "研讨|王|A|1|1|2",
            "研讨|王|A|1|2|2",
            "专题|李|B|2|1|3",
            "专题|李|B|2|1|5",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .tap_sorted(),
        occurrences(&actual)
    );
}

#[test]
fn csv_quoted_commas_quotes_newlines_delimiters_and_invalid_calendar_text() {
    let header = "课程名称,星期,开始节数,结束节数,教师,教室,周数";
    let html = format!("{header}\r\n\"R,\"\"D\"\"\",星期三,1,2,\"王\n李\",A,\"1-5单周,8周\"\r\n坏日期,1,1,2,王,B,11月7日\r\n");
    let actual = imported("csv", &html);
    assert_eq!(
        vec![
            typed("R,\"D\"", "A", "王\n李", 3, 1, 2, 1, 5, 1),
            typed("R,\"D\"", "A", "王\n李", 3, 1, 2, 8, 8, 0),
        ],
        actual
    );
    assert_eq!(
        [1, 3, 5, 8]
            .into_iter()
            .flat_map(|w| [1, 2].map(move |n| format!("R,\"D\"|王\n李|A|3|{n}|{w}")))
            .collect::<Vec<_>>()
            .tap_sorted(),
        occurrences(&actual)
    );
    assert_eq!(
        vec![typed("分号", "B", "李", 7, 59, 60, 5, 5, 0)],
        imported(
            "csv",
            &format!("{}\n分号;7;59;60;李;B;5\n", header.replace(',', ";"))
        )
    );
    assert!(imported("csv", &format!("{header}\n\"未闭合,1,1,2,王,B,5")).is_empty());
    assert!(imported(
        "csv",
        &format!("{header}\n坏星期,8,1,2,王,B,5\n倒置,1,4,2,王,B,5")
    )
    .is_empty());
}

#[test]
fn legacy_shuwei_quoted_argument_shape_bitmap_and_carried_activity_coordinates() {
    let html = "<script>var activity = null;\n            var actTeachers = [{\"name\":\"王\"},{\"name\":\"李\"}];\n            activity = new TaskActivity(\"id\",\"计算2(旧名)\",\"roomId\",\"A101\",\"010100\",\"extra\",\"甲组\");\n            index = 0 * unitCount + 0;\n            index = 2 * unitCount + 2;\n            var courseName = \"专题\";\n            courseName += \"2\";\n            var actTeachers = [{\"name\":\"陈\"}];\n            activity = new TaskActivity(\"id\",\"被声明名覆盖\",\"roomId\",\"B201\",\"000010\",\"extra\",\"乙组\");\n            index = 6 * unitCount + 4;\n            table0.marshalTable();</script>";
    let actual = imported("shuwei_old", html);
    assert_eq!(
        vec![
            typed("计算2(甲组)", "A101", "王, 李", 1, 1, 1, 1, 1, 0),
            typed("计算2(甲组)", "A101", "王, 李", 1, 1, 1, 3, 3, 0),
            typed("计算2(甲组)", "A101", "王, 李", 3, 3, 3, 1, 1, 0),
            typed("计算2(甲组)", "A101", "王, 李", 3, 3, 3, 3, 3, 0),
            typed("专题2", "B201", "陈", 7, 5, 5, 4, 4, 0),
        ],
        actual
    );
    assert_eq!(
        [
            "计算2(甲组)|王, 李|A101|1|1|1",
            "计算2(甲组)|王, 李|A101|1|1|3",
            "计算2(甲组)|王, 李|A101|3|3|1",
            "计算2(甲组)|王, 李|A101|3|3|3",
            "专题2|陈|B201|7|5|4",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .tap_sorted(),
        occurrences(&actual)
    );
    assert!(imported("shuwei_old", &html.replace("010100", "110100"))
        .iter()
        .all(|course| !course.name.starts_with("计算")));
}

/// Kotlin `.sorted()` 对位: Vec<String> 排序后原样返回。
trait TapSorted {
    fn tap_sorted(self) -> Vec<String>;
}
impl TapSorted for Vec<String> {
    fn tap_sorted(mut self) -> Vec<String> {
        self.sort();
        self
    }
}

// ─── JwPostgradRoundTwoRoutingTest(14 参数化例) ──────────

fn routing_course(name: &str, day: i32, note: &str, credit: f32) -> Course {
    credited(name, "A", "王", day, 1, 1, 5, 5, 0, credit, note)
}

fn routing_cases() -> Vec<(&'static str, String, Course)> {
    let ustc = [
        "序号", "限选", "代码", "学院", "类别", "课程2", "5", "王", "A: 1(1)",
    ]
    .iter()
    .map(|f| format!("<td><span>{f}</span></td>"))
    .collect::<String>();
    let zju = "<div><form id='kcbForm'></form><table><tr><th>头</th></tr><tr><td><a><strong>课程2</strong><br><br>类别<br>时间||(5周)<br>王<br>A</a></td></tr></table></div>";
    vec![
        ("xjtu_post", "<table id='tbl'><tr><td id='abc1'>课程：课程2<br>班级：<br>教师：王<br>教室：A<br>节次：1<br>周次：5周</td></tr></table>".into(), routing_course("课程2", 1, "", 0.0)),
        ("uestc_post", "<table id='tbl'><tr><th>头</th></tr><tr><td>节</td><td>x/课程2/x/x/王/5周/(1)/A</td></tr></table>".into(), routing_course("课程2", 1, "", 0.0)),
        ("bfa_post", "<div id='table'><table class='pages-sec-student-scheme-pages-student-timetable-query-timetable-index-tableContent'><tr><td _nk='1'><div><p>序号</p><p>课程2</p><p>限选</p><p>王</p><p>A[5-5]</p></div><div>1节</div></td></tr></table></div>".into(), routing_course("课程2", 1, "限选", 0.0)),
        ("gdbyxy", "<div id='pageRpt'><table><tr><td>[A1]课程2<br>王<br>[5周]一[1节]<br>A<br></td></tr></table></div>".into(), routing_course("课程2", 1, "", 0.0)),
        ("cupl_post", "<table id='tabCT'><tr><th>节</th><th>星期一</th></tr><tr><td>第1节</td><td><b>课程2</b><br>第5周<br>教室：A<br>教师：王</td></tr></table>".into(), routing_course("课程2", 1, "", 0.0)),
        ("ysu_post", "<table id='DataGrid1'><tr align='center'><th>节</th><th>星期一</th></tr><tr><td align='center'>1</td><td>课程2<br>[第5周](教师：王)(教室:A)</td></tr></table>".into(), routing_course("课程2", 1, "", 0.0)),
        ("whu_post", "<table class='table_con'><tr><td>上午</td><td>节</td><td>课程2 5周1节 A 王</td></tr></table>".into(), routing_course("课程2", 1, "", 0.0)),
        ("hrbeu_post", "<div id='StuCul_TimetableQry_TimeTable'><table class='WtbodyZlistS'><tr><td>节</td><td field='monday'>课程:课程2<br>教师:王<br>节次:1<br>周次:5周<br>教室:A</td></tr></table></div>".into(), routing_course("课程2", 1, "", 0.0)),
        ("shtu_post", "<table id='div-table'><tr><td>节</td><td>周一</td></tr><tr><td>1</td><td>课程21班<br>王<br>A<br>第5周</td></tr></table>".into(), routing_course("课程21班", 1, "", 0.0)),
        ("ustc_post", format!("<table id='tablexskbcx-index-table'><tr>{ustc}</tr></table>"), routing_course("课程2", 1, "限选", 0.0)),
        ("xauat_post", "<script>var td=document.getElementById('td_1_41');td.innerHTML += \"课程:课程2<br>代码:A<br>教师：王<br>地点-A(第5周 每周)\";</script>".into(), routing_course("课程2", 1, "", 0.0)),
        ("zju_post", serde_json::json!([zju]).to_string(), routing_course("课程2", 1, "", 0.0)),
        ("csv", "课程名称,星期,开始节数,结束节数,教师,教室,周数\n课程2,1,1,1,王,A,5".into(), routing_course("课程2", 1, "", 0.0)),
        ("shuwei_old", "<script>var activity = null;\nvar actTeachers = [{\"name\":\"王\"}];\nactivity = new TaskActivity(\"id\",\"课程2\",\"roomId\",\"A\",\"000001\");\nindex = 0 * unitCount + 0;\ntable0.marshalTable();</script>".into(), routing_course("课程2", 1, "", 0.0)),
    ]
}

#[test]
fn declared_type_owns_explicit_course_fields_and_cannot_parse_another_protocol() {
    for (ty, source, expected) in routing_cases() {
        let (courses, attempts) = select_best(&source, Some(ty));
        assert_eq!(vec![expected.clone()], courses, "{ty}");
        assert!(
            attempts.iter().any(|a| a.ty.as_deref() == Some(ty)
                && a.course_count == 1
                && a.exception.is_none()),
            "{ty} attempts"
        );
        let foreign = "{\"activities\":[{\"courseName\":\"其他协议\",\"weekday\":1,\"beginSection\":1,\"weeks\":[1]}]}";
        assert!(select_best(foreign, Some(ty)).0.is_empty(), "{ty} foreign");
    }
}

// ─── JwPostgradContainerResilienceTest(4 例 × 11 协议) ───
// 参数集 = routing 14 例去掉 csv/shuwei_old/xauat_post。
// Jsoup 变更对位: 直接改 id/class 属性 + outerHtml 序列化重解析。

/// Jsoup attr(name, value) 对位: 改写既有属性, 不动其余属性序。
fn set_attr(doc: &mut scraper::Html, node_id: ego_tree::NodeId, name: &str, value: &str) {
    let mut node = doc.tree.get_mut(node_id).expect("node");
    if let scraper::node::Node::Element(el) = node.value() {
        for (key, val) in el.attrs.iter_mut() {
            if &*key.local == name {
                *val = value.into();
            }
        }
    }
}

fn rename_layout(html: &str) -> String {
    let mut doc = scraper::Html::parse_document(html);
    let targets: Vec<(ego_tree::NodeId, bool, bool)> = sleepy_core::wakeup::compat::html::select(
        &doc,
        "table, #table, #pageRpt, #StuCul_TimetableQry_TimeTable, form#kcbForm",
    )
    .into_iter()
    .map(|el| {
        (
            el.id(),
            sleepy_core::wakeup::compat::html::has_attr(el, "id"),
            sleepy_core::wakeup::compat::html::has_attr(el, "class"),
        )
    })
    .collect();
    for (id, has_id, has_class) in targets {
        if has_id {
            set_attr(&mut doc, id, "id", "arbitrary-container");
        }
        if has_class {
            set_attr(&mut doc, id, "class", "arbitrary-presentation");
        }
    }
    doc.html()
}

fn mutate_source(ty: &str, source: &str, transform: impl Fn(&str) -> String) -> String {
    if ty == "zju_post" {
        let pages = serde_json::from_str::<Vec<String>>(source).unwrap();
        serde_json::json!([transform(&pages[0])]).to_string()
    } else {
        transform(source)
    }
}

/// verify(): parserFor 出课 + confidence>0 + selectBest 一致。
fn verify_resilience(ty: &str, text: &str, expected: &Course) {
    let parser = parser_for(ty, text).unwrap();
    assert_eq!(vec![expected.clone()], parser.courses, "{ty}");
    assert!(parser.confidence > 0, "{ty} confidence");
    assert_eq!(
        vec![expected.clone()],
        select_best(text, Some(ty)).0,
        "{ty} selectBest"
    );
}

const NOISE: &str = "<table><tr><td>菜单</td><td>公告</td></tr></table>";

fn resilience_cases() -> Vec<(&'static str, String, Course)> {
    routing_cases()
        .into_iter()
        .filter(|(ty, _, _)| !matches!(*ty, "csv" | "shuwei_old" | "xauat_post"))
        .collect()
}

#[test]
fn semantic_course_layout_survives_presentation_changes() {
    for (ty, source, expected) in resilience_cases() {
        verify_resilience(ty, &mutate_source(ty, &source, rename_layout), &expected);
        if matches!(ty, "cupl_post" | "ysu_post" | "shtu_post" | "zju_post") {
            let titled = mutate_source(ty, &source, |html| {
                let renamed = rename_layout(html);
                // Jsoup selectFirst("table tr").before(titleRow) 对位:
                // 解析标题行片段后 insert_before 首个 tr。
                let mut doc = scraper::Html::parse_document(&renamed);
                let tr_id = sleepy_core::wakeup::compat::html::select_first(&doc, "table tr")
                    .expect("table tr")
                    .id();
                // parse_fragment 裸 tr 会被 foster-parent 丢出表外, 用
                // table 包裹解析再取 tr; Node.clone 不带子树, 须递归深拷,
                // 否则插入的是空 tr(无 th), zju 行计数会多算一行。
                let title = scraper::Html::parse_fragment(
                    "<table><tr><th colspan=\"8\">课程表标题</th></tr></table>",
                );
                let title_tr =
                    sleepy_core::wakeup::compat::html::select_first(&title, "tr").unwrap();
                fn copy_children(
                    dst: &mut ego_tree::Tree<scraper::node::Node>,
                    dst_id: ego_tree::NodeId,
                    src: &ego_tree::Tree<scraper::node::Node>,
                    src_id: ego_tree::NodeId,
                ) {
                    let kids: Vec<ego_tree::NodeId> = src
                        .get(src_id)
                        .unwrap()
                        .children()
                        .map(|k| k.id())
                        .collect();
                    for kid in kids {
                        let value = src.get(kid).unwrap().value().clone();
                        let new_id = dst.get_mut(dst_id).unwrap().append(value).id();
                        copy_children(dst, new_id, src, kid);
                    }
                }
                let new_tr = doc
                    .tree
                    .get_mut(tr_id)
                    .unwrap()
                    .insert_before(title.tree.get(title_tr.id()).unwrap().value().clone())
                    .id();
                copy_children(&mut doc.tree, new_tr, &title.tree, title_tr.id());
                doc.html()
            });
            verify_resilience(ty, &titled, &expected);
        }
    }
}

#[test]
fn unrelated_surrounding_tables_cannot_shadow_the_complete_layout() {
    type Wrapper = Box<dyn Fn(&str) -> String>;
    for (ty, source, expected) in resilience_cases() {
        let wrappers: [Wrapper; 3] = [
            Box::new(|it: &str| format!("{NOISE}{it}")),
            Box::new(|it: &str| format!("{it}{NOISE}")),
            Box::new(|it: &str| format!("<section>{NOISE}{}{NOISE}</section>", rename_layout(it))),
        ];
        for wrap in wrappers {
            let text = mutate_source(ty, &source, |html| wrap(html));
            verify_resilience(ty, &text, &expected);
        }
    }
}

#[test]
fn ambiguous_fallback_layouts_are_not_combined_or_chosen_by_document_order() {
    for (ty, source, _) in resilience_cases() {
        let text = mutate_source(ty, &source, |html| {
            let first = rename_layout(html);
            let second = rename_layout(html).replace("课程2", "另一课");
            // Jsoup body.appendChildren(second.body.children): 序列化对位。
            let doc1 = scraper::Html::parse_document(&first);
            let doc2 = scraper::Html::parse_document(&second);
            let body1 = sleepy_core::wakeup::compat::html::select_first(&doc1, "body").unwrap();
            let body2 = sleepy_core::wakeup::compat::html::select_first(&doc2, "body").unwrap();
            format!("{}{}", body1.html(), body2.html())
        });
        assert!(
            parser_for(ty, &text).unwrap().courses.is_empty(),
            "{ty} ambiguous"
        );
    }
}

#[test]
fn equivalent_repeated_layouts_keep_one_complete_copy() {
    for (ty, source, expected) in resilience_cases() {
        let text = mutate_source(ty, &source, |html| {
            let renamed = rename_layout(html);
            let doc = scraper::Html::parse_document(&renamed);
            let body = sleepy_core::wakeup::compat::html::select_first(&doc, "body").unwrap();
            format!("{}{}", body.html(), body.html())
        });
        verify_resilience(ty, &text, &expected);
    }
}

// ─── JwPostgradMetadataTest(3 例) ────────────────────────

#[test]
fn fixed_school_defaults_retain_every_period() {
    let defaults: [(&str, &str); 5] = [
        ("shtu_post", "08:15-09:00 09:10-09:55 10:15-11:00 11:10-11:55 13:00-13:45 13:55-14:40 15:00-15:45 15:55-16:40 16:50-17:35 18:00-18:45 18:55-19:40 19:50-20:35 20:45-21:30"),
        ("shtu_post_2024", "08:15-09:00 09:10-09:55 10:15-11:00 11:10-11:55 13:00-13:45 13:55-14:40 15:00-15:45 15:55-16:40 16:50-17:35 18:00-18:45 18:55-19:40 19:50-20:35 20:45-21:30"),
        ("xjtu_post", "08:00-08:50 09:00-09:50 10:10-11:00 11:10-12:00 14:30-15:20 15:30-16:20 16:40-17:30 17:40-18:30 19:40-20:30 20:40-21:30 21:40-22:30"),
        ("ustc_post", "07:50-08:35 08:40-09:25 09:45-10:30 10:35-11:20 11:25-12:10 14:00-14:45 14:50-15:35 15:55-16:40 16:45-17:30 17:35-18:20 19:30-20:15 20:20-21:05 21:10-21:55"),
        ("bfa_post", "08:30-09:15 09:15-10:00 10:15-11:00 11:00-11:45 13:30-14:15 14:15-15:00 15:15-16:00 16:00-16:45 18:00-18:45 18:45-19:30 19:45-20:30 20:30-21:15"),
    ];
    for (ty, times) in defaults {
        let expected: Vec<(i32, String, String)> = times
            .split(' ')
            .enumerate()
            .map(|(index, time)| {
                let (start, end) = time.split_once('-').unwrap();
                (index as i32 + 1, start.to_string(), end.to_string())
            })
            .collect();
        let actual = periods::resolve("<html></html>", Some(ty), "", &[]);
        assert_eq!(expected, actual, "{ty}");
        assert!(
            actual.windows(2).all(|pair| pair[0].2 <= pair[1].1),
            "{ty} ordered"
        );
    }
}

#[test]
fn captured_times_override_school_defaults() {
    let captured: Vec<(i32, String, String)> = vec![
        (1, "09:01".into(), "09:46".into()),
        (2, "10:01".into(), "10:46".into()),
    ];
    for ty in [
        "shtu_post",
        "shtu_post_2024",
        "xjtu_post",
        "ustc_post",
        "bfa_post",
        "nwpu_post",
        "shsmu",
    ] {
        assert_eq!(
            captured,
            periods::resolve("", Some(ty), "", &captured),
            "{ty}"
        );
    }
}

#[test]
fn nwpu_week_count_is_available_for_html_input() {
    assert_eq!(
        22,
        calendar::resolve_week_count("<table id='sample-table-1'></table>", Some("nwpu_post"), "")
    );
    assert_eq!(
        0,
        calendar::resolve_week_count("<html></html>", Some("unknown"), "")
    );
    assert!(periods::resolve("<html></html>", Some("nwpu_post"), "西北工业大学", &[]).is_empty());
}

// ─── JwShtuNameRoundThreeTest(1 例) ──────────────────────

#[test]
fn ambiguous_class_digits_preserve_label_while_separately_delimited_class_suffix_can_be_removed() {
    let names = [
        "统计2班",
        "数学分析21班",
        "数学分析2 1班",
        "数学分析2（12班）",
        "123",
    ];
    let rows: String = names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            format!(
                "<tr><td>{}</td><td>{name}<br>王<br>A<br>第5周</td></tr>",
                index + 1
            )
        })
        .collect();
    let html = format!("<table id='div-table'><tr><td>节次</td><td>周一</td></tr>{rows}</table>");
    let actual = parser_for("shtu_post", &html).unwrap().courses;
    assert_eq!(
        vec![
            typed("统计2班", "A", "王", 1, 1, 1, 5, 5, 0),
            typed("数学分析21班", "A", "王", 1, 2, 2, 5, 5, 0),
            typed("数学分析2", "A", "王", 1, 3, 3, 5, 5, 0),
            typed("数学分析2", "A", "王", 1, 4, 4, 5, 5, 0),
            typed("123", "A", "王", 1, 5, 5, 5, 5, 0),
        ],
        actual
    );
    assert_eq!(
        [
            "统计2班|王|A|1|1|5",
            "数学分析21班|王|A|1|2|5",
            "数学分析2|王|A|1|3|5",
            "数学分析2|王|A|1|4|5",
            "123|王|A|1|5|5",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .tap_sorted(),
        occurrences(&actual)
    );
}

// ─── JwZjuPostExplicitPeriodTest(5 例) ───────────────────

fn zju_cell(name: &str, height: Option<&str>) -> String {
    let attr = height
        .map(|h| format!(" rowspan='{h}'"))
        .unwrap_or_default();
    format!("<td{attr}><a><strong>{name}</strong><br><br>类别<br>时间||(前二 周)<br>王<br>A101</a></td>")
}

fn zju_parse(rows: &str) -> Vec<Course> {
    let page =
        format!("<div><form id='kcbForm'></form><table><tr><th>头</th></tr>{rows}</table></div>");
    parser_for("zju_post", &serde_json::json!([page]).to_string())
        .unwrap()
        .courses
}

#[test]
fn large_rowspan_preserves_physical_nodes_and_next_row_weekday_occupancy() {
    assert_eq!(
        vec![
            typed("研讨", "A101", "王", 1, 1, 35, 1, 2, 0),
            typed("专题", "A101", "王", 2, 2, 2, 1, 2, 0),
        ],
        zju_parse(&format!(
            "<tr>{}</tr><tr>{}</tr>",
            zju_cell("研讨", Some("35")),
            zju_cell("专题", None)
        ))
    );
}

#[test]
fn late_physical_row_plus_rowspan_preserves_explicit_high_endpoints() {
    assert_eq!(
        vec![typed("专题", "A101", "王", 1, 35, 37, 1, 2, 0)],
        zju_parse(&format!(
            "{}<tr>{}</tr>",
            "<tr></tr>".repeat(34),
            zju_cell("专题", Some("3"))
        ))
    );
}

#[test]
fn rowspan_may_end_exactly_at_resource_boundary() {
    assert_eq!(
        vec![typed("专题", "A101", "王", 1, 1, 366, 1, 2, 0)],
        zju_parse(&format!("<tr>{}</tr>", zju_cell("专题", Some("366"))))
    );
    assert_eq!(
        vec![typed("专题", "A101", "王", 1, 365, 366, 1, 2, 0)],
        zju_parse(&format!(
            "{}<tr>{}</tr>",
            "<tr></tr>".repeat(364),
            zju_cell("专题", Some("2"))
        ))
    );
}

#[test]
fn invalid_explicit_rowspan_never_becomes_missing_rowspan_default() {
    assert_eq!(
        vec![typed("专题", "A101", "王", 1, 1, 1, 1, 2, 0)],
        zju_parse(&format!("<tr>{}</tr>", zju_cell("专题", None)))
    );
    for height in ["0", "-1", "367", "2147483647", "2147483648", "待定", ""] {
        assert_eq!(
            Vec::<Course>::new(),
            zju_parse(&format!("<tr>{}</tr>", zju_cell("专题", Some(height)))),
            "{height}"
        );
    }
}

#[test]
fn span_endpoint_beyond_resource_bound_rejects_overflowing_arrangement() {
    assert_eq!(
        Vec::<Course>::new(),
        zju_parse(&format!(
            "{}<tr>{}</tr>",
            "<tr></tr>".repeat(365),
            zju_cell("专题", Some("2"))
        ))
    );
}

// ─── JwLegacyScriptBindingTest(12 例) ────────────────────

const DETAIL: &str = "课程:结构2<br>编号:A1<br>教师：陈（主讲）<br>地点-主楼(第2-6周 双周)";

fn binding_expected() -> Vec<Course> {
    vec![typed("结构2", "主楼", "陈", 3, 7, 7, 2, 6, 2)]
}

fn parse_binding(ty: &str, html: &str) -> Vec<Course> {
    parser_for(ty, html).unwrap().courses
}

/// org.json JSONObject.quote 对位: serde_json 字符串序列化。
fn quote(s: &str) -> String {
    serde_json::json!(s).to_string()
}

#[test]
fn xauat_binds_its_actual_cell_receiver_across_unrelated_scripts() {
    let page = format!(
        "<script>const banner='欢迎';</script><script>const courseCell=document.getElementById('td_3_47');courseCell.innerHTML += {};</script>",
        quote(DETAIL)
    );
    assert_eq!(binding_expected(), parse_binding("xauat_post", &page));
}

#[test]
fn xauat_unrelated_coordinates_cannot_shift_lesson_assignments() {
    let page = format!(
        "<script>var menu=document.getElementById('td_1_41'); var tip='td_2_42'; var td=document.getElementById('td_3_47');td.innerHTML += {};</script>",
        quote(DETAIL)
    );
    assert_eq!(binding_expected(), parse_binding("xauat_post", &page));
}

#[test]
fn xauat_multiple_writes_retain_their_actual_cell_and_comments_stay_inert() {
    let page = format!(
        "<script>let cell=document.getElementById('td_3_47'); /* td_1_41 */ cell . innerHTML += {};cell.innerHTML += {};</script>",
        quote(DETAIL),
        quote(&DETAIL.replace("结构2", "另一课"))
    );
    let mut expected = binding_expected();
    expected.extend(binding_expected().into_iter().map(|mut c| {
        c.name = "另一课".into();
        c
    }));
    assert_eq!(expected, parse_binding("xauat_post", &page));
}

fn old_page(args: &str, prelude: &str, slot: &str, stride: &str) -> String {
    format!(
        "<script>let session=null;{prelude}const teachers=[{{\"name\":\"王\"}}];session = new TaskActivity({args});{slot} = 0 * {stride} + 2;grid.activities[{slot}][0]=session;grid.marshalTable();</script>"
    )
}

#[test]
fn old_shuwei_retains_its_five_argument_schema_with_arbitrary_bindings() {
    let page = old_page(
        "\"id\",title,\"roomId\",\"A\",\"01010\"",
        "const title=\"专题\";",
        "slot",
        "stride",
    );
    assert_eq!(
        vec![
            typed("专题", "A", "王", 1, 3, 3, 1, 1, 0),
            typed("专题", "A", "王", 1, 3, 3, 3, 3, 0),
        ],
        parse_binding("shuwei_old", &page)
    );
}

#[test]
fn old_shuwei_seven_and_eleven_quoted_argument_group_positions_stay_distinct() {
    for args in [
        "\"id\",\"专题(旧)\",\"roomId\",\"A\",\"010\",\"extra\",\"甲组\"",
        "\"id\",\"专题(旧)\",\"roomId\",\"A\",\"010\",\"extra\",\"x\",\"y\",\"甲组\",\"z\",\"q\"",
    ] {
        assert_eq!(
            vec![typed("专题(甲组)", "A", "王", 1, 3, 3, 1, 1, 0)],
            parse_binding("shuwei_old", &old_page(args, "", "slot", "stride")),
            "{args}"
        );
    }
}

#[test]
fn old_shuwei_uses_only_the_index_actually_received_by_activities() {
    let page = old_page(
        "\"id\",\"专题\",\"roomId\",\"A\",\"010\"",
        "",
        "slot",
        "stride",
    )
    .replace("slot =", "unrelated=4*stride+8;slot =");
    assert_eq!(
        vec![typed("专题", "A", "王", 1, 3, 3, 1, 1, 0)],
        parse_binding("shuwei_old", &page)
    );
}

#[test]
fn old_shuwei_stops_coordinate_fallback_at_its_marshal_call() {
    let page = "<script>var activity=null;var actTeachers=[{\"name\":\"王\"}];\n            activity=new TaskActivity(\"id\",\"专题\",\"roomId\",\"A\",\"010\");\n            index=0*unitCount+2;table0.marshalTable();index=4*unitCount+8;</script>";
    assert_eq!(
        vec![typed("专题", "A", "王", 1, 3, 3, 1, 1, 0)],
        parse_binding("shuwei_old", page)
    );
}

#[test]
fn old_shuwei_binds_coordinates_to_the_task_actually_inserted() {
    let page = old_page(
        "\"id\",\"专题\",\"roomId\",\"A\",\"010\"",
        "",
        "slot",
        "stride",
    )
    .replace(
        "grid.marshalTable();",
        "other=4*stride+8;grid.activities[other][0]=unrelated;grid.marshalTable();",
    );
    assert_eq!(
        vec![typed("专题", "A", "王", 1, 3, 3, 1, 1, 0)],
        parse_binding("shuwei_old", &page)
    );
}

#[test]
fn xauat_follows_aliases_and_spaced_member_bindings() {
    let page = format!(
        "<script>view . cell=document.getElementById('td_3_47');const alias=view.cell;alias . innerHTML += {};</script>",
        quote(DETAIL)
    );
    assert_eq!(binding_expected(), parse_binding("xauat_post", &page));
}

#[test]
fn xauat_invalid_reassignment_clears_a_prior_cell_coordinate() {
    let page = format!(
        "<script>let cell=document.getElementById('td_3_47');cell=null;cell.innerHTML += {};</script>",
        quote(DETAIL)
    );
    assert!(parse_binding("xauat_post", &page).is_empty());
}

#[test]
fn old_shuwei_renamed_title_accumulator_replaces_placeholder_literal() {
    let page = "<script>let 当前标题 = \"专题\";\n            当前标题 += \"2\";\n            let 当前活动 = null;\n            当前活动 = new TaskActivity(\"id\",\"占位\",\"roomId\",\"A\",\"010\");\n            当前索引 = 0 * 每日节数 + 2;\n            当前表.marshalTable();</script>";
    assert_eq!(
        vec![typed("专题2", "A", "", 1, 3, 3, 1, 1, 0)],
        parse_binding("shuwei_old", page)
    );
}

#[test]
fn old_shuwei_keeps_the_declared_title_when_multiple_string_accumulators_are_ambiguous() {
    let page = "<script>let 课程标题 = \"专题\";\n            课程标题 += \"2\";\n            let 页面标题 = \"教务\";\n            页面标题 += \"系统\";\n            let 任课教师 = [{\"name\":\"王\"}];\n            let 当前活动 = null;\n            当前活动 = new TaskActivity(\"id\",\"明确课程\",\"roomId\",\"A\",\"010\");\n            当前索引 = 0 * 每日节数 + 2;\n            当前表.marshalTable();</script>";
    assert_eq!(
        vec![typed("明确课程", "A", "王", 1, 3, 3, 1, 1, 0)],
        parse_binding("shuwei_old", page)
    );
}

// ─── JwStaticScriptIdentifierRenameTest(本族归属 1 例) ────
// 其余 5 例归 classic_eams/thu/script_source 单元(既有覆盖已核)。

#[test]
fn shuwei_old_confidence_follows_renamed_script_bindings() {
    let source = "<script>\n            let 当前活动 = null;\n            let 任课教师 = [{\"name\":\"王\"}];\n            当前活动 = new TaskActivity(\"id\",\"课程2\",\"roomId\",\"A\",\"000001\");\n            时段 = 0 * 每日节数 + 0;\n            课表.marshalTable();\n        </script>";
    let parser = parser_for("shuwei_old", source).unwrap();
    assert_eq!(100, parser.confidence);
    assert_eq!(
        vec![typed("课程2", "A", "王", 1, 1, 1, 5, 5, 0)],
        parser.courses
    );
}
