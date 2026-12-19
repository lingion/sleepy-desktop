//! jw-5 长尾小校 NyistJxau 组: JwNyistParser.kt(45 行)/JwJxauParser.kt(47 行)
//! (b356e2349)直译回归。
//! 基线 JwNyistJxauOccurrenceTest.kt 8 例 + JwJxauNodeBoundsTest.kt 2 例逐字搬入;
//! JwSixDeclaredProtocolRoutingTest.kt 的 NYIST/JXAU 两例解析面随本组落地
//! (frame 选择/parseHtmlStatic/toCourseEntities 属宿主层不在本批接缝,
//! parser_for/select_best 双锁替代, 报告归属表记档)。
//! allCandidates 断言对位 candidate_types()(两键均不在 TYPE_PRIORITY)。

use sleepy_jw::course::Course;
use sleepy_jw::registry::{candidate_types, parser_for, select_best, supports};

fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for week in r.start_week..=r.end_week {
            if r.course_type != 0 && week % 2 != r.course_type % 2 {
                continue;
            }
            for node in r.start_node..=r.end_node {
                out.push(format!(
                    "{}|{}|{}|{}|{node}|{week}|{}|{}",
                    r.name, r.teacher, r.room, r.day, r.start_time, r.end_time
                ));
            }
        }
    }
    out.sort();
    out
}

fn verify(ty: &str, source: &str, expected: &[String]) {
    let mut want = expected.to_vec();
    want.sort();
    assert_eq!(
        want,
        occurrences(&parser_for(ty, source).unwrap().courses),
        "parserFor {ty}"
    );
    assert_eq!(
        want,
        occurrences(&select_best(source, Some(ty)).0),
        "selectBest {ty}"
    );
    assert!(!candidate_types().contains(&ty), "allCandidates 不含 {ty}");
}

fn nyist(time: &str, room: &str, teacher: &str) -> String {
    format!(
        "<div class='course-content'><div class='name'>网络</div><div class='course-item-list'>\
         <div class='teacher'><p class='content'>{teacher}</p></div>\
         <div class='address'><p class='content'>{room}</p></div>\
         <div class='time'><p class='content'>{time}</p></div></div></div>"
    )
}

fn lesson(name: &str, weeks: &str, teacher: &str) -> String {
    format!("<dl><a>{name}</a><dd>{teacher}</dd><dd>{weeks}</dd><b>B</b></dl>")
}

fn jxau(cells: &[String], day: &str) -> String {
    format!(
        "<table id='KebiaoTable1'><tr><td>说明</td></tr><tr><td>表头</td></tr>\
         <tr><td class='left1'>{day}</td>{}</tr>{}</table>",
        cells
            .iter()
            .map(|c| format!("<td>{c}</td>"))
            .collect::<String>(),
        "<tr><td class='left1'>星期一</td></tr>".repeat(6),
    )
}

// 基线: NYIST independently preserves mixed parity weeks and actual clock。
#[test]
fn nyist_independently_preserves_mixed_parity_weeks_and_actual_clock() {
    let html = nyist(
        "第[1-5]周(单) 第[6-8]周(双) 周日 5-6节 14:30~16:00",
        "A",
        "张",
    );
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3, 5, 6, 8] {
        for n in [5, 6] {
            expected.push(format!("网络|张|A|7|{n}|{w}|14:30|16:00"));
        }
    }
    verify("nyist", &html, &expected);
}

// 基线: NYIST missing time never manufactures the source nineteenth week fallback。
#[test]
fn nyist_missing_time_never_manufactures_the_source_nineteenth_week_fallback() {
    verify("nyist", &nyist("", "A", "张"), &[]);
}

// 基线: NYIST separate arrangements retain their teacher and room(保序 List 断言)。
#[test]
fn nyist_separate_arrangements_retain_their_teacher_and_room() {
    let html = format!(
        "{}{}",
        nyist("第[3]周 周一 1-2节 08:00~09:30", "A", "张"),
        nyist("第[6]周 周四 9-10节 19:00~20:30", "实验室", "王"),
    );
    let mut first = Course::new("网络", "A", "张", 1, 1, 2, 3, 3);
    first.start_time = "08:00".into();
    first.end_time = "09:30".into();
    let mut second = Course::new("网络", "实验室", "王", 4, 9, 10, 6, 6);
    second.start_time = "19:00".into();
    second.end_time = "20:30".into();
    let expected = vec![first, second];
    assert_eq!(expected, parser_for("nyist", &html).unwrap().courses);
    assert_eq!(expected, select_best(&html, Some("nyist")).0);
}

// 基线: NYIST rejects unknown weeks coordinates and invalid clocks(7 变体)。
#[test]
fn nyist_rejects_unknown_weeks_coordinates_and_invalid_clocks() {
    for time in [
        "第[0-3]周 周一 1-2节 08:00~09:30",
        "第[1.5]周 周一 1-2节 08:00~09:30",
        "第[1]周 周八 1-2节 08:00~09:30",
        "第[1]周 周一 3-1节 08:00~09:30",
        "第[1]周 周一 1-2节 18:00~09:30",
        "待定 周一 1-2节 08:00~09:30",
        "第[[1]周 周一 1-2节 08:00~09:30",
    ] {
        assert!(
            parser_for("nyist", &nyist(time, "A", "张"))
                .unwrap()
                .courses
                .is_empty(),
            "{time}"
        );
    }
}

// 基线: JXAU empty cells advance nodes while separator columns do not。
#[test]
fn jxau_empty_cells_advance_nodes_while_separator_columns_do_not() {
    let cells: Vec<String> = vec![
        String::new(),
        lesson("农业", "1,3-4(周)", "李"),
        String::new(),
        String::new(),
        lesson("分隔假课", "1,3-4(周)", "李"),
        lesson("晚课", "8", "李"),
        lesson("第二分隔假课", "1,3-4(周)", "李"),
        lesson("末课", "9", "李"),
    ];
    let html = jxau(&cells, "星期三");
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3, 4] {
        for n in [3, 4] {
            expected.push(format!("农业|李|B|3|{n}|{w}||"));
        }
    }
    for n in [9, 10] {
        expected.push(format!("晚课|李|B|3|{n}|8||"));
    }
    for n in [11, 12] {
        expected.push(format!("末课|李|B|3|{n}|9||"));
    }
    verify("jxau", &html, &expected);
}

// 基线: JXAU multiple lessons in one cell retain sparse weeks and fields。
#[test]
fn jxau_multiple_lessons_in_one_cell_retain_sparse_weeks_and_fields() {
    let cells = vec![format!(
        "{}{}",
        lesson("农业", "2,5", "甲"),
        lesson("实验", "7-8", "乙"),
    )];
    let html = jxau(&cells, "星期三");
    let mut expected: Vec<String> = Vec::new();
    for w in [2, 5] {
        for n in [1, 2] {
            expected.push(format!("农业|甲|B|3|{n}|{w}||"));
        }
    }
    for w in [7, 8] {
        for n in [1, 2] {
            expected.push(format!("实验|乙|B|3|{n}|{w}||"));
        }
    }
    verify("jxau", &html, &expected);
}

// 基线: JXAU unknown weeks and merged positions are rejected。
#[test]
fn jxau_unknown_weeks_and_merged_positions_are_rejected() {
    let unknown = jxau(&[lesson("农业", "1,待定", "李")], "星期三");
    assert!(parser_for("jxau", &unknown).unwrap().courses.is_empty());
    let merged =
        jxau(&[lesson("农业", "1,3-4(周)", "李")], "星期三").replace("<td>", "<td colspan='2'>");
    assert!(parser_for("jxau", &merged).unwrap().courses.is_empty());
}

// 基线: both legacy protocols have explicit routes without cross family fallback。
#[test]
fn both_legacy_protocols_have_explicit_routes_without_cross_family_fallback() {
    let cases = [
        ("nyist", nyist("第[3]周 周一 1-2节 08:00~09:30", "A", "张")),
        ("jxau", jxau(&[lesson("农业", "3", "李")], "星期三")),
    ];
    for (ty, source) in cases {
        assert!(supports(Some(ty)), "{ty}");
        assert!(!select_best(&source, Some(ty)).0.is_empty(), "{ty}");
        assert!(
            select_best("[{\"courseName\":\"无关\",\"weeks\":[1]}]", Some(ty))
                .0
                .is_empty(),
            "{ty}"
        );
    }
}

fn jxau_group(group: i32) -> Vec<Course> {
    let mut cells = String::new();
    for index in 0..group + 2 {
        if index == group + 1 {
            cells.push_str("<td><dl><a>数学</a><dd>王老师</dd><dd>1-8(周)</dd><b>A</b></dl></td>");
        } else {
            cells.push_str("<td></td>");
        }
    }
    let html = format!(
        "<table id='KebiaoTable1'><tr></tr><tr></tr><tr><td class='left1'>星期二</td>{cells}</tr></table>"
    );
    parser_for("jxau", &html).unwrap().courses
}

// 基线 JwJxauNodeBoundsTest: preservesHighColumnsAfterBothSeparatorsAndEmptyCells。
#[test]
fn jxau_preserves_high_columns_after_both_separators_and_empty_cells() {
    for group in [16, 183] {
        assert_eq!(
            vec![Course::new(
                "数学",
                "A",
                "王老师",
                2,
                group * 2 - 1,
                group * 2,
                1,
                8
            )],
            jxau_group(group),
            "group {group}"
        );
    }
}

// 基线 JwJxauNodeBoundsTest: rejectsColumnsBeyondResourceBoundary。
#[test]
fn jxau_rejects_columns_beyond_resource_boundary() {
    assert!(jxau_group(184).is_empty());
}

// 基线 JwSixDeclaredProtocolRoutingTest: NYIST declared frame to entity(解析面)。
// frame 选择/parseHtmlStatic/draft codec/toCourseEntities 属宿主层, 报告归属表记档。
#[test]
fn nyist_declared_route_preserves_full_field_course() {
    let html = "<div class='course-content'><div class='name'>网络</div><div class='course-item-list'>\
         <div class='teacher'><p class='content'>张</p></div><div class='address'><p class='content'>A</p></div>\
         <div class='time'><p class='content'>第[3-4]周 周一 1-2节 08:00~09:30</p></div></div></div>";
    let mut expected = Course::new("网络", "A", "张", 1, 1, 2, 3, 4);
    expected.start_time = "08:00".into();
    expected.end_time = "09:30".into();
    assert_eq!(
        vec![expected.clone()],
        parser_for("nyist", html).unwrap().courses
    );
    assert_eq!(vec![expected], select_best(html, Some("nyist")).0);
    let unrelated =
        "[{\"courseName\":\"其他协议\",\"weekday\":1,\"beginSection\":1,\"weeks\":[1]}]";
    assert!(select_best(unrelated, Some("nyist")).0.is_empty());
}

// 基线 JwSixDeclaredProtocolRoutingTest: JXAU declared frame to entity(解析面)。
#[test]
fn jxau_declared_route_preserves_full_field_course() {
    let html = format!(
        "<table id='KebiaoTable1'><tr><th>课表</th></tr><tr><th>星期</th></tr>\
         <tr><td class='left1'>星期三</td><td><dl><a>农业</a><dd>李</dd><dd>3-4(周)</dd><b>B</b></dl></td></tr>\
         {}</table>",
        "<tr><td class='left1'>星期一</td></tr>".repeat(6),
    );
    let expected = Course::new("农业", "B", "李", 3, 1, 2, 3, 4);
    assert_eq!(
        vec![expected.clone()],
        parser_for("jxau", &html).unwrap().courses
    );
    assert_eq!(vec![expected], select_best(&html, Some("jxau")).0);
    let unrelated =
        "[{\"courseName\":\"其他协议\",\"weekday\":1,\"beginSection\":1,\"weeks\":[1]}]";
    assert!(select_best(unrelated, Some("jxau")).0.is_empty());
}
