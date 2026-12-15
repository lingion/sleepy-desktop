//! UndergradHtml 族(jmucy/nuaajc/qmu/javtc/hitsz)。基线 JwUndergradHtmlParser.kt
//! (208 行, b356e2349)。JwUndergradHtmlNodeBoundsTest 9 例 +
//! JwUndergradHtmlContainerRenameTest 8 例逐字对位。
//! 候选表语义走 course_table_candidates 共享单点(JwCourseTableCandidates.kt)。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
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

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

// ─── NodeBoundsTest helpers(:86-97) ──────────────────────

fn jmucy(group: usize, course: &str, next_course: &str) -> String {
    let mut out =
        String::from("<table id='ctl00_ContentPlaceHolder3_ScheduleTable'><tr><th>课表</th></tr>");
    out.push_str(&"<tr><td></td></tr>".repeat(group - 1));
    out.push_str(&format!(
        "<tr><td>节次</td>{}<td>{course}</td></tr>",
        "<td></td>".repeat(6)
    ));
    if !next_course.is_empty() {
        out.push_str(&format!(
            "<tr><td>节次</td>{}<td>{next_course}</td></tr>",
            "<td></td>".repeat(6)
        ));
    }
    out.push_str("</table>");
    out
}

fn nuaajc(rows: &str) -> String {
    let header: String = ["weekly", "unit", "kcm", "week", "roomid", "lsjs", "jsm"]
        .iter()
        .map(|k| format!("<th>{k}</th>"))
        .collect();
    format!("<table id='GrwCourseTablePrint'><tr>{header}</tr>{rows}</table>")
}

fn nuaajc_row(name: &str, node: &str, length: &str, weeks: &str) -> String {
    format!("<tr><td>{weeks}</td><td>{node}</td><td>{name}</td><td>7</td><td>A</td><td>{length}</td><td>王老师</td></tr>")
}

fn qmu(rows: &str) -> String {
    format!("<table frame='box'>{rows}</table>")
}

fn qmu_row(course: &str) -> String {
    format!("<tr><td valign='top'>{course}</td></tr>")
}

fn hitsz(cards: &[&str]) -> String {
    let joined: String = cards
        .iter()
        .map(|c| format!("<div class='ivu-card-body'>{c}</div>"))
        .collect();
    format!("<table><tbody class='ivu-table-tbody'><tr><td>节次</td><td>{joined}</td></tr></tbody></table>")
}

// ─── ContainerRenameTest helpers(:9-32) ──────────────────

fn rename_jmucy(name: &str) -> String {
    format!(
        "<table id=\"layout\"><tr><th>课表</th></tr><tr><td>第一二节</td><td></td>\n<td>{name} A 王老师 第1-4周,6周★英语 李老师 第2-8双周</td></tr></table>"
    )
}

const RENAME_NUAAJC: &str = "<table id=\"print-v2\"><tr><th>weekly</th><th>unit</th><th>kcm</th><th>week</th><th>roomid</th><th>lsjs</th><th>jsm</th></tr>\n<tr><td>1-4,6</td><td>9</td><td>离散数学</td><td>7</td><td>A</td><td>3</td><td>王老师</td></tr></table>";

fn rename_qmu(name: &str) -> String {
    format!(
        "<table class=\"grid\"><tr><th>课表</th></tr><tr><td valign=\"top\"></td></tr>\n<tr><th>中午</th></tr><tr><td valign=\"top\"></td><td valign=\"top\">{name}<br>李老师<br>B<br>2-8.12周 双周 1节</td></tr></table>"
    )
}

const RENAME_TITLE: &str =
    "编号\n代码\n课程名称：离散数学\n授课教师：王老师\n班级\n上课周次：1-4,6\n开课地点：A\n备注";

fn rename_javtc(tip: &str) -> String {
    format!(
        "<table class=\"grid\"><tr><th>课表</th></tr><tr><td>第三四节</td>\n<td></td><td><a title=\"{tip}\">详情</a></td>{}{}",
        "<td></td>".repeat(5),
        "</tr></table>"
    )
}

const THEORY: &str = "离散数学 [王老师] [第1-8单周,10周][A] 第3-4节";
const LAB: &str = "【实验】物理 [第5-6节][第2-8双周] [实验楼]";

fn hitsz_body(cards: &str) -> String {
    format!("<tbody class='body-v2'><tr><td>节次</td><td></td><td>{cards}</td></tr></tbody>")
}

// ─── JwUndergradHtmlNodeBoundsTest ───────────────────────

#[test]
fn jmucy_keeps_the_sixteenth_pair_and_sparse_weeks() {
    let source = jmucy(
        16,
        "离散数学 A 王老师 第1-4周,6周★英语 李老师 第2-8双周",
        "",
    );
    assert_eq!(
        vec![
            typed("离散数学", "A", "王老师", 7, 31, 32, 1, 4, 0),
            typed("离散数学", "A", "王老师", 7, 31, 32, 6, 6, 0),
            typed("英语", "", "李老师", 7, 31, 32, 2, 8, 2),
        ],
        imported("jmucy", &source)
    );
}

#[test]
fn jmucy_resource_guard_keeps_the_last_complete_pair() {
    let source = jmucy(183, "边界课 A 王老师 第2周", "越界课 B 李老师 第3周");
    assert_eq!(
        vec![typed("边界课", "A", "王老师", 7, 365, 366, 2, 2, 0)],
        imported("jmucy", &source)
    );
}

#[test]
fn nuaajc_keeps_explicit_length_and_discontinuous_weeks() {
    let source = nuaajc(&nuaajc_row("离散数学", "31", "3", "1-4,6"));
    assert_eq!(
        vec![
            typed("离散数学", "A", "王老师", 7, 31, 33, 1, 4, 0),
            typed("离散数学", "A", "王老师", 7, 31, 33, 6, 6, 0),
        ],
        imported("nuaajc", &source)
    );
}

#[test]
fn nuaajc_rejects_overflow_and_resource_violations_without_losing_good_rows() {
    let mut rows = String::new();
    for (node, length) in [
        ("0", "1"),
        ("367", "1"),
        ("366", "2"),
        ("31", "0"),
        ("31", "-1"),
        ("31", "2147483647"),
        ("-2147483648", "-2147483648"),
    ] {
        rows.push_str(&nuaajc_row("坏课", node, length, "2"));
    }
    rows.push_str(&nuaajc_row("边界课", "365", "2", "2"));
    rows.push_str(&nuaajc_row("单节课", "366", "1", "2"));
    rows.push_str(&nuaajc_row("正确", "1", "1", "2"));
    assert_eq!(
        vec![
            typed("边界课", "A", "王老师", 7, 365, 366, 2, 2, 0),
            typed("单节课", "A", "王老师", 7, 366, 366, 2, 2, 0),
            typed("正确", "A", "王老师", 7, 1, 1, 2, 2, 0),
        ],
        imported("nuaajc", &nuaajc(&rows))
    );
}

#[test]
fn qmu_counts_only_course_rows_and_keeps_its_one_or_two_period_length() {
    let source = qmu(&format!(
        "<tr><th>表头</th></tr>{}<tr><th>中午</th></tr>{}{}",
        qmu_row("").repeat(15),
        qmu_row("离散数学<br>王老师<br>A<br>1-4.6周 单周 2节"),
        qmu_row("英语<br>李老师<br>B<br>2-8周 双周 1节")
    ));
    assert_eq!(
        vec![
            typed("离散数学", "A", "王老师", 1, 31, 32, 1, 4, 1),
            typed("离散数学", "A", "王老师", 1, 31, 32, 6, 6, 1),
            typed("英语", "B", "李老师", 1, 33, 33, 2, 8, 2),
        ],
        imported("qmu", &source)
    );
}

#[test]
fn qmu_resource_guard_keeps_the_last_pair_and_rejects_zero_length() {
    let source = qmu(&format!(
        "{}{}{}{}",
        qmu_row("坏课<br>王老师<br>A<br>2周 全周 0节"),
        qmu_row("").repeat(181),
        qmu_row("边界课<br>王老师<br>A<br>2周 全周 2节"),
        qmu_row("越界课<br>李老师<br>B<br>3周 全周 2节")
    ));
    assert_eq!(
        vec![typed("边界课", "A", "王老师", 1, 365, 366, 2, 2, 0)],
        imported("qmu", &source)
    );
}

#[test]
fn hitsz_keeps_theory_and_lab_high_nodes_without_filling_gaps() {
    let source = hitsz(&[
        "离散数学 [王老师] [第1-8单周,10周][A] 第31,33节",
        "【实验】物理 [第35-36节][第2-8双周] [实验楼]",
    ]);
    assert_eq!(
        vec![
            typed("离散数学", "A", "王老师", 1, 31, 31, 1, 8, 1),
            typed("离散数学", "A", "王老师", 1, 33, 33, 1, 8, 1),
            typed("离散数学", "A", "王老师", 1, 31, 31, 10, 10, 0),
            typed("离散数学", "A", "王老师", 1, 33, 33, 10, 10, 0),
            typed("【实验】物理", "实验楼", "", 1, 35, 36, 2, 8, 2),
        ],
        imported("hitsz", &source)
    );
}

#[test]
fn hitsz_resource_guard_rejects_huge_nodes_while_keeping_independent_good_cards() {
    let source = hitsz(&[
        "边界课 [王老师] [第2周][A] 第366节",
        "坏课 [李老师] [第3周][B] 第367节",
        "溢出课 [李老师] [第3周][B] 第2147483647节",
        "正确 [陈老师] [第4周][C] 第1节",
    ]);
    assert_eq!(
        vec![
            typed("边界课", "A", "王老师", 1, 366, 366, 2, 2, 0),
            typed("正确", "C", "陈老师", 1, 1, 1, 4, 4, 0),
        ],
        imported("hitsz", &source)
    );
}

#[test]
fn javtc_still_requires_one_of_its_four_declared_pair_labels() {
    let title =
        "编号\n代码\n课程名称：离散数学\n授课教师：王老师\n班级\n上课周次：2\n开课地点：A\n备注";
    let row = |label: &str| {
        format!(
            "<tr><td>{label}</td><td><a title='{title}'>课程</a></td>{}</tr>",
            "<td></td>".repeat(6)
        )
    };
    let source = format!(
        "<table border='1' width='98%'><tr><th>课表</th></tr>{}{}</table>",
        row("第三十一三十二节"),
        row("第七八节")
    );
    assert_eq!(
        vec![typed("离散数学", "A", "王老师", 1, 7, 8, 2, 2, 0)],
        imported("javtc", &source)
    );
}

// ─── JwUndergradHtmlContainerRenameTest ──────────────────

#[test]
fn jmucy_keeps_star_groups_day_and_first_semester_fragment() {
    let expected = vec![
        typed("离散数学", "A", "王老师", 2, 1, 2, 1, 4, 0),
        typed("离散数学", "A", "王老师", 2, 1, 2, 6, 6, 0),
        typed("英语", "", "李老师", 2, 1, 2, 2, 8, 2),
    ];
    assert_eq!(
        expected,
        imported(
            "jmucy",
            &(rename_jmucy("离散数学") + "<head></head>" + &rename_jmucy("下学期"))
        )
    );
}

#[test]
fn nuaajc_keeps_reordered_columns_and_length() {
    let expected = vec![
        typed("离散数学", "A", "王老师", 7, 9, 11, 1, 4, 0),
        typed("离散数学", "A", "王老师", 7, 9, 11, 6, 6, 0),
    ];
    assert_eq!(expected, imported("nuaajc", RENAME_NUAAJC));
    let single = RENAME_NUAAJC
        .replace("<th>lsjs</th>", "")
        .replace("<td>3</td>", "");
    assert_eq!(
        vec![
            typed("离散数学", "A", "王老师", 7, 9, 9, 1, 4, 0),
            typed("离散数学", "A", "王老师", 7, 9, 9, 6, 6, 0),
        ],
        imported("nuaajc", &single)
    );
}

#[test]
fn qmu_counts_empty_course_rows_and_skips_lunch_before_first_semester_result() {
    let expected = vec![
        typed("英语", "B", "李老师", 2, 3, 3, 2, 8, 2),
        typed("英语", "B", "李老师", 2, 3, 3, 12, 12, 2),
    ];
    assert_eq!(
        expected,
        imported(
            "qmu",
            &(rename_qmu("英语") + "<head></head>" + &rename_qmu("下学期"))
        )
    );
}

#[test]
fn javtc_uses_labelled_title_from_the_weekday_cell() {
    assert_eq!(
        vec![
            typed("离散数学", "A", "王老师", 2, 3, 4, 1, 4, 0),
            typed("离散数学", "A", "王老师", 2, 3, 4, 6, 6, 0),
        ],
        imported("javtc", &rename_javtc(RENAME_TITLE))
    );
}

#[test]
fn hitsz_keeps_each_renamed_card_and_weekday() {
    let cards =
        format!("<div><div class='entry'>{THEORY}</div><div class='entry'>{LAB}</div></div>");
    assert_eq!(
        vec![
            typed("离散数学", "A", "王老师", 2, 3, 4, 1, 8, 1),
            typed("离散数学", "A", "王老师", 2, 3, 4, 10, 10, 0),
            typed("【实验】物理", "实验楼", "", 2, 5, 6, 2, 8, 2),
        ],
        imported(
            "hitsz",
            &format!("<table>{}{}</table>", hitsz_body(&cards), "</table>")
                .replace("</table></table>", "</table>")
        )
    );
}

#[test]
fn different_fallback_tables_reject_and_equivalent_copies_keep_one_layout() {
    let pages = [
        ("jmucy", rename_jmucy("离散数学")),
        ("nuaajc", RENAME_NUAAJC.to_string()),
        ("qmu", rename_qmu("离散数学")),
        ("javtc", rename_javtc(RENAME_TITLE)),
        (
            "hitsz",
            format!(
                "<table>{}</table>",
                hitsz_body(&format!("<div>{THEORY}</div>"))
            ),
        ),
    ];
    for (ty, page) in pages {
        let one = imported(ty, &page);
        assert!(!one.is_empty(), "{ty}");
        assert_eq!(one, imported(ty, &(page.clone() + &page)), "{ty}");
        let conflict = page.clone() + &page.replace("离散数学", "另一学期");
        assert_eq!(Vec::<Course>::new(), imported(ty, &conflict), "{ty}");
        assert_eq!(
            Vec::<Course>::new(),
            imported(ty, &(conflict + "<head></head>" + &page)),
            "{ty}"
        );
    }
}

#[test]
fn misleading_rows_and_split_fields_cannot_prove_a_course() {
    let decoys = [
        (
            "jmucy",
            rename_jmucy("设置")
                .replace("第一二节", "统计")
                .replace("第1-4周,6周", "12"),
        ),
        (
            "jmucy",
            rename_jmucy("设置").replace("第1-4周,6周★英语 李老师 第2-8双周", "12"),
        ),
        (
            "nuaajc",
            RENAME_NUAAJC.replace("<th>week</th>", "<th>unit</th>"),
        ),
        (
            "nuaajc",
            RENAME_NUAAJC.replace("<th>week</th>", "</tr><tr><th>week</th>"),
        ),
        (
            "nuaajc",
            RENAME_NUAAJC.replace("<th>roomid</th>", "<th>kcm</th>"),
        ),
        (
            "qmu",
            rename_qmu("英语").replace("B<br>2-8", "B</td><td valign='top'>2-8"),
        ),
        (
            "javtc",
            rename_javtc(
                &RENAME_TITLE
                    .replace("课程名称：", "")
                    .replace("上课周次：", ""),
            ),
        ),
        (
            "hitsz",
            format!(
                "<table>{}</table>",
                hitsz_body("<div>离散数学 [王老师]</div><div>[第2周][A] 第1节</div>")
            ),
        ),
        (
            "hitsz",
            format!(
                "<table>{}{}</table>",
                hitsz_body(&format!("<div>{THEORY}</div>")),
                hitsz_body(&format!("<div>{LAB}</div>"))
            ),
        ),
    ];
    for (ty, html) in decoys {
        assert_eq!(Vec::<Course>::new(), imported(ty, &html), "{ty}");
    }
}

#[test]
fn outer_layout_does_not_own_nested_courses_or_shift_inner_coordinates() {
    let pages = [
        ("jmucy", rename_jmucy("离散数学")),
        ("nuaajc", RENAME_NUAAJC.to_string()),
        ("qmu", rename_qmu("英语")),
        ("javtc", rename_javtc(RENAME_TITLE)),
        (
            "hitsz",
            format!(
                "<table>{}</table>",
                hitsz_body(&format!("<div>{THEORY}</div>"))
            ),
        ),
    ];
    for (ty, page) in pages {
        let nested = format!(
            "<table><tr><th>外围</th></tr><tr><td>第一二节</td><td>{page}</td></tr></table>"
        );
        assert_eq!(imported(ty, &page), imported(ty, &nested), "{ty}");
    }
    let foreign_cells = "<table><tr><td>1-4</td><td>9</td><td>离散数学</td><td>7</td></tr></table>";
    let headers = "<tr><th>weekly</th><th>unit</th><th>kcm</th><th>week</th></tr>";
    assert_eq!(
        Vec::<Course>::new(),
        imported(
            "nuaajc",
            &format!("<table>{headers}<tr><td>{foreign_cells}</td></tr></table>")
        )
    );
}

#[test]
fn other_schools_archived_timetables_are_rejected() {
    for path in [
        "jw_fixtures/xju-postgraduate-real-gwork.html",
        "jw/fixtures/ucas/person-schedule.real-0908.html",
    ] {
        let html = fixture(path);
        for ty in ["jmucy", "nuaajc", "qmu", "javtc", "hitsz"] {
            assert_eq!(Vec::<Course>::new(), imported(ty, &html), "{ty} {path}");
        }
    }
}
