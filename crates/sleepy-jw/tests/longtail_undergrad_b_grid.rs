//! UndergradBGrid 族(sicnu/nuist/sit/sysu)。基线 JwUndergradBGridParser.kt
//! (b356e2349)与 UndergradRoundThreeBGridTest 14 例 +
//! UndergradRoundThreeBFollowupTest sysu 2 例逐字对位。
//! 占位列 rowspan 网格; sysu colspan 边界 + sundayFirst。
//! 共用 JwUndergradBHtmlParser companion range/weeks/endNode/valid。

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
                    })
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
            })
        })
        .collect()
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

fn cell(content: &str, span: i32) -> String {
    format!("<td rowspan='{span}'>{content}</td>")
}

// ─── sicnu ──────────────────────────────────────────────

#[test]
fn sicnu_reads_three_two_and_one_line_courses_with_inherited_name() {
    let content = "数学**<br>王师<br>A(2-6周);英语*<br>李师[B(1-5周);赵师[C(7周)";
    let html = format!(
        "<table class='PintTableStyle'><tr><td width='10'>1</td>{}</tr></table>",
        cell(&format!("<span>{content}</span>"), 2)
    );
    let mut want = exp("数学", "A", "王师", &[2, 4, 6], 1, &[1, 2]);
    want.extend(exp("英语", "B", "李师", &[1, 3, 5], 1, &[1, 2]));
    want.extend(exp("英语", "C", "赵师", &[7], 1, &[1, 2]));
    assert_eq!(want, actual(&imported(&html, "sicnu")));
}

#[test]
fn sicnu_maintains_columns_after_empty_row_and_new_longer_span() {
    let html = format!(
        "<table class='PintTableStyle'><tr><td colspan='8'>上午</td></tr><tr><td width='10'>1</td>{}{}</tr><tr><td width='10'>2</td>{}</tr><tr><td width='10'>3</td>{}{}</tr><tr><td width='10'>4</td>{}</tr></table>",
        cell("数学<br>王师<br>A(1-2周)", 2),
        cell("", 1),
        cell("", 1),
        cell("物理<br>李师<br>B(4周)", 3),
        cell("", 1),
        cell("化学<br>赵师<br>C(6周)", 1)
    );
    let mut want = exp("数学", "A", "王师", &[1, 2], 1, &[1, 2]);
    want.extend(exp("物理", "B", "李师", &[4], 1, &[3, 4, 5]));
    want.extend(exp("化学", "C", "赵师", &[6], 2, &[4]));
    assert_eq!(want, actual(&imported(&html, "sicnu")));
}

#[test]
fn sicnu_rejects_bad_ranges_and_unbound_continuation() {
    let html = format!(
        "<table class='PintTableStyle'><tr>{}</tr></table>",
        cell("王师[A(1-8周);数学<br>李师<br>B(9-2周)", 1)
    );
    assert_eq!(BTreeSet::new(), actual(&imported(&html, "sicnu")));
}

// ─── nuist ──────────────────────────────────────────────

fn nuist(content: &str, label: &str, extra: &str) -> String {
    format!("<table id='TABLE1'><tr><td>时间</td><td>星期一</td><td>星期二</td></tr><tr><td>{label}</td><td>{content}</td><td></td></tr>{extra}</table>")
}

#[test]
fn nuist_decodes_four_and_three_digit_nodes_and_metadata_weeks() {
    let html = nuist(
        "数学◇王师(2-6)◇}A◇x◇}B◇2-6{1112节}双◆物理◇李师(1-3)◇}C◇x◇}◇1-3{910节}单",
        "1～2",
        "",
    );
    let mut want = exp("数学", "B", "王师", &[2, 4, 6], 1, &[11, 12]);
    want.extend(exp("物理", "C", "李师", &[1, 3], 1, &[9, 10]));
    assert_eq!(want, actual(&imported(&html, "nuist")));
}

#[test]
fn nuist_uses_field_three_weeks_and_row_nodes_when_packed_value_absent() {
    let html = nuist(
        "英语◇周师(备注)◇}A◇周次(4-6)◇}◇4-6{节}",
        "1～2",
        "<tr><td>3～4</td><td></td><td>化学◇赵师()◇}D◇()◇}◇8-10{节}双</td></tr>",
    );
    let mut want = exp("英语", "A", "周师", &[4, 5, 6], 1, &[1, 2]);
    want.extend(exp("化学", "D", "赵师", &[8, 10], 2, &[3, 4]));
    assert_eq!(want, actual(&imported(&html, "nuist")));
}

#[test]
fn nuist_single_rows_do_not_become_pairs_and_bad_weeks_do_not_use_defaults() {
    let html = nuist(
        "数学◇王师(8-2)◇}A◇x◇}◇8-2{12节}◆英语◇李师(6-6)◇}B◇x◇}◇6-6{节}",
        "1",
        "",
    );
    assert_eq!(
        exp("英语", "B", "李师", &[6], 1, &[1]),
        actual(&imported(&html, "nuist"))
    );
}

// ─── sit ────────────────────────────────────────────────

fn sit_table(rows: &str) -> String {
    format!("<form><table><tr><th>头</th></tr><tr><th>头二</th></tr>{rows}</table></form>")
}

fn sit_entry(name: &str, week: &str, room: &str, teacher: &str) -> String {
    format!("<div name='d1'>{name} {week} {room} x {teacher}</div>")
}

#[test]
fn sit_reads_star_parity_and_rowspan_as_nodes() {
    let html = sit_table(&format!(
        "<tr><td>1</td>{}{}</tr>",
        cell(&sit_entry("数学", "(2-6周**", "A", "王师"), 2),
        cell(&sit_entry("英语", "(5周*", "B", "李师"), 1)
    ));
    let mut want = exp("数学", "A", "王师", &[2, 4, 6], 1, &[1, 2]);
    want.extend(exp("英语", "B", "李师", &[5], 2, &[1]));
    assert_eq!(want, actual(&imported(&html, "sit")));
}

#[test]
fn sit_keeps_three_row_occupancy_across_shrinking_html_rows() {
    let html = sit_table(&format!(
        "<tr><td>1</td>{}{}</tr><tr><td>2</td>{}</tr><tr><td>3</td>{}</tr><tr><td>4</td>{}</tr>",
        cell(&sit_entry("数学", "(1-2周", "A", "王师"), 3),
        cell("", 1),
        cell("", 1),
        cell(&sit_entry("物理", "(4周", "B", "李师"), 1),
        cell(&sit_entry("化学", "(6周", "C", "赵师"), 1)
    ));
    let mut want = exp("数学", "A", "王师", &[1, 2], 1, &[1, 2, 3]);
    want.extend(exp("物理", "B", "李师", &[4], 2, &[3]));
    want.extend(exp("化学", "C", "赵师", &[6], 1, &[4]));
    assert_eq!(want, actual(&imported(&html, "sit")));
}

#[test]
fn sit_rejects_bad_week_and_does_not_treat_login_as_table() {
    assert_eq!(
        BTreeSet::new(),
        actual(&imported(
            &sit_table(&format!(
                "<tr><td>1</td>{}</tr>",
                cell(&sit_entry("数学", "(8-2周", "A", "王师"), 1)
            )),
            "sit"
        ))
    );
    assert_eq!(
        BTreeSet::new(),
        actual(&imported("<form><input name='password'></form>", "sit"))
    );
}

#[test]
fn sit_uses_last_body_and_accepts_source_week_prefix() {
    let schedule = sit_table(&format!(
        "<tr><td>1</td>{}</tr>",
        cell(&sit_entry("物理", "第2-6周**", "B", "李师"), 1)
    ));
    let earlier = sit_table(&format!(
        "<tr><td>1</td>{}</tr>",
        cell(&sit_entry("旧数据", "(1周", "A", "王师"), 1)
    ));
    assert_eq!(
        exp("物理", "B", "李师", &[2, 4, 6], 1, &[1]),
        actual(&imported(&format!("{earlier}<body>{schedule}"), "sit"))
    );
}

#[test]
fn grid_bounds_use_positive_integers_and_reject_only_overflowing_end() {
    let html = sit_table(&format!(
        "<tr><td>31</td>{}</tr>",
        cell(&sit_entry("物理", "第400-401周", "B", "李师"), 2)
    ));
    assert_eq!(
        exp("物理", "B", "李师", &[400, 401], 1, &[31, 32]),
        actual(&imported(&html, "sit"))
    );
    let overflow = sit_table(&format!(
        "<tr><td>2147483647</td>{}</tr>",
        cell(&sit_entry("物理", "第1周", "A", "王师"), 2)
    ));
    assert_eq!(Vec::<Course>::new(), imported(&overflow, "sit"));
    let last = sit_table(&format!(
        "<tr><td>2147483647</td>{}</tr>",
        cell(&sit_entry("物理", "第1周", "A", "王师"), 1)
    ));
    assert_eq!(
        vec![Course::new(
            "物理",
            "A",
            "王师",
            1,
            i32::MAX,
            i32::MAX,
            1,
            1
        )],
        imported(&last, "sit")
    );
}

// ─── sysu ───────────────────────────────────────────────

fn sysu_table(first: &str, second: &str, rows: &str) -> String {
    format!(
        "<table class='com-table class-schedule-table2'><tr><th class='th2'>节次</th><th colspan='2'>{first}</th><th colspan='3'>{second}</th></tr></table><table class='com-table class-schedule-table2'><tbody>{rows}</tbody></table>"
    )
}

fn sysu_entry(name: &str, weeks: &str) -> String {
    format!("<span>{weeks}</span><span>(001){name}</span><span>王/师</span><span>A/B</span>")
}

fn sysu_td(name: &str, colspan: i32, rowspan: i32) -> String {
    format!(
        "<td colspan='{colspan}' rowspan='{rowspan}'>{}</td>",
        sysu_entry(name, "1-1每周")
    )
}

#[test]
fn sysu_uses_sunday_first_and_colspan_grouping() {
    let row = format!(
        "<tr><td class='td2-1'>1</td><td class='11111' colspan='1'></td><td colspan='1' rowspan='2'>{}</td><td colspan='3' rowspan='1'>{}</td></tr>",
        sysu_entry("数学", "1-5单周"),
        sysu_entry("英语", "8-8每周")
    );
    let mut want = exp("数学", "AB", "王师", &[1, 3, 5], 7, &[1, 2]);
    want.extend(exp("英语", "AB", "王师", &[8], 1, &[1]));
    assert_eq!(
        want,
        actual(&imported(&sysu_table("星期日", "星期一", &row), "sysu"))
    );
}

#[test]
fn sysu_monday_first_and_multiple_header_boundaries() {
    let row = format!(
        "<tr><td class='td2-1'>1</td><td colspan='2' rowspan='1'>{}</td><td colspan='3' rowspan='1'>{}</td></tr>",
        sysu_entry("物理", "2-6双周"),
        sysu_entry("化学", "7-7每周")
    );
    let mut want = exp("物理", "AB", "王师", &[2, 4, 6], 1, &[1]);
    want.extend(exp("化学", "AB", "王师", &[7], 2, &[1]));
    assert_eq!(
        want,
        actual(&imported(&sysu_table("星期一", "星期日", &row), "sysu"))
    );
}

#[test]
fn sysu_rejects_cell_crossing_day_boundary_and_missing_spans() {
    let row = format!(
        "<tr><td colspan='3' rowspan='1'>{}</td></tr>",
        sysu_entry("数学", "1-5单周")
    );
    assert_eq!(
        BTreeSet::new(),
        actual(&imported(&sysu_table("星期一", "星期日", &row), "sysu"))
    );
}

#[test]
fn sysu_keeps_two_and_three_row_physical_occupancy_with_different_column_widths() {
    let html = sysu_table(
        "星期一",
        "星期二",
        &format!(
            "<tr>{}{}{}</tr><tr>{}</tr><tr>{}{}</tr><tr>{}{}</tr>",
            sysu_td("数学", 2, 3),
            sysu_td("物理", 1, 2),
            sysu_td("英语", 2, 1),
            sysu_td("化学", 2, 1),
            sysu_td("地理", 1, 2),
            sysu_td("历史", 2, 1),
            sysu_td("艺术", 2, 1),
            sysu_td("体育", 2, 1)
        ),
    );
    let mut want = exp("数学", "AB", "王师", &[1], 1, &[1, 2, 3]);
    want.extend(exp("物理", "AB", "王师", &[1], 2, &[1, 2]));
    want.extend(exp("英语", "AB", "王师", &[1], 2, &[1]));
    want.extend(exp("化学", "AB", "王师", &[1], 2, &[2]));
    want.extend(exp("地理", "AB", "王师", &[1], 2, &[3, 4]));
    want.extend(exp("历史", "AB", "王师", &[1], 2, &[3]));
    want.extend(exp("艺术", "AB", "王师", &[1], 1, &[4]));
    want.extend(exp("体育", "AB", "王师", &[1], 2, &[4]));
    assert_eq!(want, actual(&imported(&html, "sysu")));
}

#[test]
fn sysu_empty_rowspan_cells_still_occupy_their_physical_columns() {
    let html = sysu_table(
        "星期一",
        "星期二",
        &format!(
            "<tr><td class='11111' colspan='2' rowspan='2'></td>{}</tr><tr>{}</tr><tr>{}{}</tr>",
            sysu_td("英语", 3, 1),
            sysu_td("物理", 3, 1),
            sysu_td("数学", 2, 1),
            sysu_td("化学", 3, 1)
        ),
    );
    let mut want = exp("英语", "AB", "王师", &[1], 2, &[1]);
    want.extend(exp("物理", "AB", "王师", &[1], 2, &[2]));
    want.extend(exp("数学", "AB", "王师", &[1], 1, &[3]));
    want.extend(exp("化学", "AB", "王师", &[1], 2, &[3]));
    assert_eq!(want, actual(&imported(&html, "sysu")));
}
