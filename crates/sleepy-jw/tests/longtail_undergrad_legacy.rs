//! UndergradLegacy 族(jnu/swust; bjtu 独立 JwBjtuParser 走现代优先回退, 本族
//! 只接 jnu/swust 两个注册键)。基线 JwUndergradLegacyParser.kt(b356e2349)
//! parseJnu/parseSwust 直译: 366 显式资源边界 + 相邻同课合并(jnu) +
//! 末七列与物理行号(swust)。confidence/matchedFeatures 继承基类 0/空。
//! 基线测试: JwUndergradLegacyNodeBoundsTest 6 例(bjtuLegacy 4 例随 bjtu 键
//! 在 bjtu 单校单元落地) + JwUndergradRoundTwoBatchTwoTest jnu/swust 8 例。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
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

fn imported(ty: &str, source: &str) -> Vec<Course> {
    let direct = parser_for(ty, source).unwrap().courses;
    if ty == "jnu" || ty == "swust" {
        assert_eq!(direct, select_best(source, Some(ty)).0, "selectBest {ty}");
    }
    let snapshot = JwImportDraftSnapshot {
        school: sleepy_jw::catalog::School {
            sort_key: "T".into(),
            name: "协议回归".into(),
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

// ─── 测试构造器(逐字对位基线) ──────────────────────────────

fn jnu(cells: &str) -> String {
    format!(
        "<div id='oReportCell'><table class='a8'>{}<tr><td>星期一</td>{cells}</tr>{}</table></div>",
        "<tr><td>表头</td></tr>".repeat(3),
        "<tr><td></td></tr>".repeat(6)
    )
}

fn jnu_cell(name: &str, room: &str) -> String {
    format!("<td><div>课程：{name}(理论) 从第2至10 双周 {room}</div></td>")
}

fn jnu_document(text: &str) -> String {
    format!(
        "<div id='oReportCell'><table class='a8'>{}<tr><td>星期一</td><td><div>{text}</div></td></tr>{}</table></div>",
        "<tr><td>表头</td></tr>".repeat(3),
        "<tr><td></td></tr>".repeat(6)
    )
}

fn swust(rows: &str) -> String {
    format!("<table class='UICourseTable'><tbody>{rows}</tbody></table>")
}

fn swust_row(day: i32, name: &str, room: &str) -> String {
    let mut out = String::from("<tr><td>时段</td>");
    for column in 1..=7 {
        if day == column {
            out.push_str(&format!(
                "<td><div class='lecture'><span class='course'>{name}</span><span class='place'>{room}</span><span class='week'>1-8(周)</span></div></td>"
            ));
        } else {
            out.push_str("<td></td>");
        }
    }
    out.push_str("</tr>");
    out
}

// ─── JwUndergradLegacyNodeBoundsTest(jnu/swust 4 例) ──────

#[test]
fn jnu_keeps_high_adjacent_cells_and_their_own_rooms() {
    let mut cells = String::new();
    for node in 1..=33 {
        let cell = match node {
            1 => jnu_cell("低节课", "L"),
            31 | 32 => jnu_cell("离散数学", "A"),
            33 => jnu_cell("离散数学", "B"),
            _ => "<td></td>".to_string(),
        };
        cells.push_str(&cell);
    }
    assert_eq!(
        vec![
            course("低节课", "L", "", 1, 1, 1, 2, 10, 2),
            course("离散数学", "A", "", 1, 31, 32, 2, 10, 2),
            course("离散数学", "B", "", 1, 33, 33, 2, 10, 2),
        ],
        imported("jnu", &jnu(&cells))
    );
}

#[test]
fn jnu_resource_guard_does_not_merge_unsupported_cell_into_last_good_cell() {
    let cells = format!(
        "{}{}",
        "<td></td>".repeat(365),
        jnu_cell("边界课", "A").repeat(2)
    );
    assert_eq!(
        vec![course("边界课", "A", "", 1, 366, 366, 2, 10, 2)],
        imported("jnu", &jnu(&cells))
    );
}

#[test]
fn swust_keeps_physical_rows_and_sunday_after_thirty_empty_rows() {
    let mut rows = String::new();
    for node in 1..=32 {
        rows.push_str(&match node {
            1 => swust_row(1, "低节课", "L"),
            31 => swust_row(7, "离散数学", "A"),
            32 => swust_row(1, "物理", "B"),
            _ => swust_row(0, "", ""),
        });
    }
    assert_eq!(
        vec![
            course("低节课", "L", "", 1, 1, 1, 1, 8, 0),
            course("离散数学", "A", "", 7, 31, 31, 1, 8, 0),
            course("物理", "B", "", 1, 32, 32, 1, 8, 0),
        ],
        imported("swust", &swust(&rows))
    );
}

#[test]
fn swust_resource_guard_keeps_the_last_supported_row_only() {
    let rows = format!(
        "{}{}",
        swust_row(0, "", "").repeat(365),
        swust_row(2, "边界课", "A").repeat(2)
    );
    assert_eq!(
        vec![course("边界课", "A", "", 2, 366, 366, 1, 8, 0)],
        imported("swust", &swust(&rows))
    );
}

// ─── JwUndergradRoundTwoBatchTwoTest(jnu/swust 8 例) ──────

#[test]
fn jnu_uses_second_document_and_merges_only_identical_adjacent_cells() {
    let course_text = "课程：离散数学(理论) 从第2至10 双周 理科楼201";
    let ignored = "<html><body><div id=\"oReportCell\"><table class=\"a8\"><tr><td>无效旧页</td></tr></table></div></body></html>";
    let headers = "<tr><td>表头</td></tr>".repeat(3);
    let rows = format!(
        "<tr><td>星期一</td><td><div>{course_text}</div></td><td><div>{course_text}</div></td><td></td><td><div>{course_text}</div></td></tr>\
         <tr><td>星期二</td><td><div>课程：物理(理论) 实验楼301 尾注</div></td></tr>{}",
        "<tr><td></td></tr>".repeat(5)
    );
    let source = format!("{ignored}<html><body><div id=\"oReportCell\"><table class=\"a8\">{headers}{rows}</table></div></body></html>");
    assert_eq!(
        vec![
            course("离散数学", "理科楼201", "", 1, 1, 2, 2, 10, 2),
            course("离散数学", "理科楼201", "", 1, 4, 4, 2, 10, 2),
            course("物理", "实验楼301", "", 2, 1, 1, 1, 18, 0),
        ],
        imported("jnu", &source)
    );
}

#[test]
fn swust_uses_last_seven_columns_and_one_based_periods() {
    let source = "<table class=\"UICourseTable\"><tbody><tr><td>时段</td><td></td><td></td><td></td><td></td><td></td><td></td><td><div class=\"lecture\"><span class=\"course\">离散数学</span><span class=\"place\">理科楼201</span><span class=\"week\">1-8(周)</span></div></td></tr></tbody></table>";
    assert_eq!(
        vec![course("离散数学", "理科楼201", "", 7, 1, 1, 1, 8, 0)],
        imported("swust", source)
    );
}

#[test]
fn jnu_accepts_single_fragment_and_single_closed_document() {
    let fragment = jnu_document("课程：离散数学(理论) 从第2至10 双周 A");
    let expected = vec![course("离散数学", "A", "", 1, 1, 1, 2, 10, 2)];
    assert_eq!(expected, imported("jnu", &fragment));
    assert_eq!(
        expected,
        imported("jnu", &format!("<html><body>{fragment}</body></html>"))
    );
}

#[test]
fn jnu_does_not_fall_back_to_old_document_when_second_has_no_timetable() {
    let source = format!(
        "<html><body>{}</body></html><html><body>请重新登录</body></html>",
        jnu_document("课程：旧课(理论) 从第2至10 双周 A")
    );
    assert_eq!(Vec::<Course>::new(), imported("jnu", &source));
}

#[test]
fn jnu_rejects_ambiguous_three_document_capture() {
    let page = format!(
        "<html><body>{}</body></html>",
        jnu_document("课程：数学(理论) 从第2至10 双周 A")
    );
    assert!(parser_for("jnu", &format!("{page}{page}{page}"))
        .unwrap()
        .courses
        .is_empty());
}

#[test]
fn jnu_rejects_malformed_weeks_and_metadata_cells() {
    for text in [
        "课程：数学(理论) 从第10至2 A 尾注",
        "课程：数学(理论) 从第0至8 A 尾注",
        "课程：数学(理论) 从第1至367 A 尾注",
        "课程：数学(理论) 从第999999999999999999至8 A 尾注",
        "课程：数学(理论) 从第未知至8 A 尾注",
        "教室开放时间(理论) A 尾注",
    ] {
        assert!(
            parser_for("jnu", &jnu_document(text))
                .unwrap()
                .courses
                .is_empty(),
            "{text}"
        );
    }
    assert!(parser_for(
        "jnu",
        "<div id='oReportCell'><table class='a8'><tr><td>课程：数学(理论)</td></tr></table></div>"
    )
    .unwrap()
    .courses
    .is_empty());
}

#[test]
fn swust_does_not_invent_teacher_or_accept_invalid_weeks() {
    let source = |weeks: &str, name: &str| {
        format!(
            "<table class='UICourseTable'><tbody><tr><td><div class='lecture'><span class='course'>{name}</span><span class='place'>A</span><span class='week'>{weeks}</span></div></td>{}</tr></tbody></table>",
            "<td></td>".repeat(6)
        )
    };
    assert_eq!(
        vec![course("离散数学", "A", "", 1, 1, 1, 1, 8, 0)],
        parser_for("swust", &source("1-8(周)", "离散数学"))
            .unwrap()
            .courses
    );
    for weeks in [
        "8-1(周)",
        "0-8(周)",
        "1-367(周)",
        "未知",
        "1-3-9(周)",
        "999999999999999999-8(周)",
    ] {
        assert!(
            parser_for("swust", &source(weeks, "离散数学"))
                .unwrap()
                .courses
                .is_empty(),
            "{weeks}"
        );
    }
    assert!(parser_for("swust", &source("1-8(周)", ""))
        .unwrap()
        .courses
        .is_empty());
    assert!(parser_for(
        "swust",
        "<table class='UICourseTable'><tbody><tr><td>不完整的一列</td></tr></tbody></table>"
    )
    .unwrap()
    .courses
    .is_empty());
}

#[test]
fn jnu_all_weeks_keeps_only_the_room_after_its_week_range() {
    assert_eq!(
        vec![course("数学", "A101", "", 1, 1, 1, 2, 10, 0)],
        imported("jnu", &jnu_document("课程：数学(理论) 从第2至10 A101 尾注"))
    );
}
