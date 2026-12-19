//! jw-5 长尾小校 RucCnuSeigXbellsoft 组: JwRucParser.kt(44 行)/JwCnuParser.kt(39 行)/
//! JwSeigParser.kt(43 行)/JwXbellsoftParser.kt(45 行)(b356e2349)直译回归。
//! 基线 JwRucOccurrenceTest.kt 5 例 + JwRucNodeBoundsTest.kt 2 例 +
//! JwCnuOccurrenceTest.kt 8 例 + JwSeigOccurrenceTest.kt 3 例 +
//! JwSeigNodeBoundsTest.kt 4 例 + JwXbellsoftOccurrenceTest.kt 10 例逐字搬入。
//! parseHtmlStatic/toCourseEntities 属宿主层不在本批接缝,
//! parser_for/select_best/draft codec 三锁替代, 报告归属表记档。
//! allCandidates 断言对位 candidate_types()(四键均不在 TYPE_PRIORITY)。

use serde_json::{json, Value};

use sleepy_jw::catalog::{parse_schools_json, School};
use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{candidate_types, parser_for, select_best, supports};

/// Kotlin occurrences(无 note): name|teacher|room|day|startNode|endNode|week。
fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for week in r.start_week..=r.end_week {
            if r.course_type != 0 && week % 2 != r.course_type % 2 {
                continue;
            }
            out.push(format!(
                "{}|{}|{}|{}|{}|{}|{week}",
                r.name, r.teacher, r.room, r.day, r.start_node, r.end_node
            ));
        }
    }
    out.sort();
    out
}

/// RUC occurrences 带钟点: name|teacher|room|day|startNode|endNode|week|startTime|endTime。
fn occurrences_clock(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for week in r.start_week..=r.end_week {
            if r.course_type != 0 && week % 2 != r.course_type % 2 {
                continue;
            }
            out.push(format!(
                "{}|{}|{}|{}|{}|{}|{week}|{}|{}",
                r.name,
                r.teacher,
                r.room,
                r.day,
                r.start_node,
                r.end_node,
                r.start_time,
                r.end_time
            ));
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

fn schools() -> Vec<School> {
    parse_schools_json(include_str!("../assets/schools.json")).expect("schools.json")
}

// ══ RUC: JwRucOccurrenceTest 5 例 + JwRucNodeBoundsTest 2 例 ══

fn ruc_lesson(name: &str, day: &str, start: &str, length: &str, weeks: &str) -> Value {
    json!({
        "title": name, "place": "地点：明德楼301", "teacher": "教师：王老师",
        "week": day, "start": start, "quittingTime": length, "weekly": weeks
    })
}

fn ruc_default_lesson() -> Value {
    ruc_lesson("研讨{甲}", "5", "3", "2", "1-7,11-15单周")
}

fn ruc_source(rows: Vec<Value>, hours: Vec<Value>) -> String {
    let data = json!({ "schoolHours": hours, "course": rows });
    format!("<script>var unrelated = 'var morning ='; var data = {data}; var morning = 4;</script>")
}

fn ruc_default_hours() -> Vec<Value> {
    ["8:00~8:45", "8:55~9:40", "10:00~10:45", "10:55~11:40"]
        .iter()
        .map(|s| json!(s))
        .collect()
}

// 基线: RUC parser availability does not bypass the existing catalog ownership gate。
// 2026-12-02 无入口 URL 行已剪除: 缺席或仍无 URL 未路由皆过。
#[test]
fn ruc_parser_availability_does_not_bypass_the_existing_catalog_ownership_gate() {
    let schools = schools();
    let school = schools
        .iter()
        .find(|s| s.name == "中国人民大学（微人大） - 研究生");
    assert!(supports(Some("ruc")));
    assert_eq!(None, school.and_then(|s| s.ty.as_deref()));
    assert_eq!(
        "grad_pending",
        school.map(|s| s.status.as_str()).unwrap_or("grad_pending")
    );
    assert_eq!("", school.map(|s| s.url.as_str()).unwrap_or(""));
}

// 基线: RUC duration sparse weeks and clock stay attached to each occurrence。
#[test]
fn ruc_duration_sparse_weeks_and_clock_stay_attached_to_each_occurrence() {
    let html = ruc_source(
        vec![
            Value::Null,
            ruc_default_lesson(),
            ruc_lesson("研讨{甲}", "7", "1", "1", "2,6,10周"),
        ],
        ruc_default_hours(),
    );
    let mut expected: Vec<String> = [1, 3, 5, 7, 11, 13, 15]
        .iter()
        .map(|w| format!("研讨{{甲}}|王老师|明德楼301|5|3|4|{w}|10:00|11:40"))
        .collect();
    expected.extend(
        [2, 6, 10]
            .iter()
            .map(|w| format!("研讨{{甲}}|王老师|明德楼301|7|1|1|{w}|08:00|08:45")),
    );
    expected.sort();
    assert_eq!(
        expected,
        occurrences_clock(&parser_for("ruc", &html).unwrap().courses)
    );
    assert_eq!(
        expected,
        occurrences_clock(&select_best(&html, Some("ruc")).0)
    );
    assert!(!candidate_types().contains(&"ruc"));
}

// 基线: RUC rejects invalid coordinates and malformed week expressions without defaults。
#[test]
fn ruc_rejects_invalid_coordinates_and_malformed_week_expressions_without_defaults() {
    let invalid = vec![
        ruc_lesson("研讨{甲}", "0", "3", "2", "1-7,11-15单周"),
        ruc_lesson("研讨{甲}", "8", "3", "2", "1-7,11-15单周"),
        ruc_lesson("研讨{甲}", "5", "-1", "2", "1-7,11-15单周"),
        ruc_lesson("研讨{甲}", "5", "3", "0", "1-7,11-15单周"),
        ruc_lesson("研讨{甲}", "5", "3", "2147483647", "1-7,11-15单周"),
        ruc_lesson("研讨{甲}", "5", "3", "2", "待定"),
        ruc_lesson("研讨{甲}", "5", "3", "2", "-1-7周"),
        ruc_lesson("研讨{甲}", "5", "3", "2", "1-7,待定"),
        ruc_lesson("", "5", "3", "2", "1-7,11-15单周"),
    ];
    assert!(
        select_best(&ruc_source(invalid, ruc_default_hours()), Some("ruc"))
            .0
            .is_empty()
    );
}

// 基线: RUC missing clock bucket does not shift following periods or invent a partial clock。
#[test]
fn ruc_missing_clock_bucket_does_not_shift_following_periods_or_invent_a_partial_clock() {
    let html = ruc_source(
        vec![
            ruc_lesson("研讨{甲}", "5", "1", "2", "1周"),
            ruc_lesson("研讨{甲}", "5", "3", "1", "2周"),
        ],
        vec![json!("8:00~8:45"), Value::Null, json!("10:00~10:45")],
    );
    let mut second = Course::new("研讨{甲}", "明德楼301", "王老师", 5, 3, 3, 2, 2);
    second.start_time = "10:00".into();
    second.end_time = "10:45".into();
    assert_eq!(
        vec![
            Course::new("研讨{甲}", "明德楼301", "王老师", 5, 1, 2, 1, 1),
            second
        ],
        parser_for("ruc", &html).unwrap().courses
    );
}

// 基线: RUC strings containing delimiter text do not truncate JSON and draft retains clock。
// toCourseEntities/ownTime 宿主层记档; draft codec 锁钟点字段往返。
#[test]
fn ruc_strings_containing_delimiter_text_do_not_truncate_json_and_draft_retains_clock() {
    let html = ruc_source(
        vec![ruc_lesson(
            "var morning = 和 \"转义\"",
            "5",
            "1",
            "2",
            "2-4双周",
        )],
        ruc_default_hours(),
    );
    let mut expected = Course::new(
        "var morning = 和 \"转义\"",
        "明德楼301",
        "王老师",
        5,
        1,
        2,
        2,
        4,
    );
    expected.course_type = 2;
    expected.start_time = "08:00".into();
    expected.end_time = "09:40".into();
    let courses = parser_for("ruc", &html).unwrap().courses;
    assert_eq!(vec![expected], courses);
    let snapshot = JwImportDraftSnapshot {
        school: School {
            sort_key: "R".into(),
            name: "人大".into(),
            ty: Some("ruc".into()),
            ..Default::default()
        },
        courses: courses.clone(),
        ..Default::default()
    };
    let restored = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
    assert_eq!(courses, restored.courses);
    assert_eq!(
        ("08:00", "09:40"),
        (
            restored.courses[0].start_time.as_str(),
            restored.courses[0].end_time.as_str()
        )
    );
}

fn ruc_bounds_parse(first: i32, length: i32) -> Vec<Course> {
    sleepy_jw::parsers::ruc::generate(&format!(
        "{{\"schoolHours\": [], \"course\": [{{\"title\":\"数学\",\"place\":\"地点：A\",\"teacher\":\"教师：王老师\",\"week\":\"2\",\"start\":\"{first}\",\"quittingTime\":\"{length}\",\"weekly\":\"1-8周\"}}]}}"
    ))
}

// 基线 JwRucNodeBoundsTest: keepsExplicitPeriodsAboveThirtyAndCrossingThirty。
#[test]
fn ruc_keeps_explicit_periods_above_thirty_and_crossing_thirty() {
    for (first, length, last) in [(31, 2, 32), (30, 3, 32), (2, 31, 32)] {
        assert_eq!(
            vec![Course::new("数学", "A", "王老师", 2, first, last, 1, 8)],
            ruc_bounds_parse(first, length),
            "first={first} length={length}"
        );
    }
}

// 基线 JwRucNodeBoundsTest: resourceBoundaryPreservesLastPeriodAndRejectsInvalidSpans。
#[test]
fn ruc_resource_boundary_preserves_last_period_and_rejects_invalid_spans() {
    assert_eq!(
        vec![Course::new("数学", "A", "王老师", 2, 366, 366, 1, 8)],
        ruc_bounds_parse(366, 1)
    );
    for (first, length) in [
        (367, 1),
        (366, 2),
        (1, 367),
        (0, 1),
        (1, 0),
        (-1, 1),
        (i32::MAX, 2),
        (1, i32::MAX),
    ] {
        assert!(
            ruc_bounds_parse(first, length).is_empty(),
            "first={first} length={length}"
        );
    }
}

// ══ CNU: JwCnuOccurrenceTest 8 例 ══

fn cnu_course(name: &str, timing: &str, teacher: &str, room: &str) -> String {
    format!(
        "<div class=\"curriculum-item\"><div><span>{name}</span><span>查看更多</span></div><div>{teacher}</div><div>{timing}</div><div>{room}</div></div>"
    )
}

fn cnu_default_course(name: &str, timing: &str) -> String {
    cnu_course(name, timing, "张老师", "A301")
}

fn cnu_row(gutters: usize, day: usize, content: &str) -> String {
    let mut out = String::from("<tr>");
    for _ in 0..gutters {
        out.push_str("<td>标签</td>");
    }
    for d in 1..=7 {
        out.push_str(&format!("<td>{}</td>", if d == day { content } else { "" }));
    }
    out.push_str("</tr>");
    out
}

fn cnu_table(rows: &str) -> String {
    format!("<table><tbody>{rows}</tbody></table>")
}

fn cnu_parsed(html: &str) -> Vec<Course> {
    parser_for("cnu", html).unwrap().courses
}

// 基线: eight and nine column rows retain weekdays and isolated course fields。
#[test]
fn cnu_eight_and_nine_column_rows_retain_weekdays_and_isolated_course_fields() {
    let html = cnu_table(&format!(
        "{}{}",
        cnu_row(1, 1, &cnu_default_course("数学I", "1-3,7-8周[1-2节]")),
        cnu_row(
            2,
            7,
            &cnu_course("数学II", "2-4周[5-6节]", "李老师", "B202")
        )
    ));
    let expected = vec![
        Course::new("数学I", "A301", "张老师", 1, 1, 2, 1, 3),
        Course::new("数学I", "A301", "张老师", 1, 1, 2, 7, 8),
        Course::new("数学II", "B202", "李老师", 7, 5, 6, 2, 4),
    ];
    assert_eq!(expected, cnu_parsed(&html));
    assert_eq!(expected, select_best(&html, Some("cnu")).0);
}

// 基线: multiple courses in one cell never concatenate names or inherit teachers。
#[test]
fn cnu_multiple_courses_in_one_cell_never_concatenate_names_or_inherit_teachers() {
    let html = cnu_table(&cnu_row(
        1,
        3,
        &format!(
            "{}{}",
            cnu_default_course("数据库", "2-4周[3-4节]"),
            cnu_course("编译原理", "6-7周[3-4节]", "王老师", "C303")
        ),
    ));
    assert_eq!(
        vec![
            Course::new("数据库", "A301", "张老师", 3, 3, 4, 2, 4),
            Course::new("编译原理", "C303", "王老师", 3, 3, 4, 6, 7),
        ],
        cnu_parsed(&html)
    );
}

// 基线: sparse periods never become a continuous class and parity is retained。
#[test]
fn cnu_sparse_periods_never_become_a_continuous_class_and_parity_is_retained() {
    let html = cnu_table(&cnu_row(
        1,
        2,
        &cnu_default_course("实验", "1-7单周[1,3-4节]"),
    ));
    let mut expected = Vec::new();
    for week in [1, 3, 5, 7] {
        expected.push(format!("实验|张老师|A301|2|1|1|{week}"));
        expected.push(format!("实验|张老师|A301|2|3|4|{week}"));
    }
    expected.sort();
    assert_eq!(expected, occurrences(&cnu_parsed(&html)));
}

// 基线: invalid timing and label columns cannot create default courses。
#[test]
fn cnu_invalid_timing_and_label_columns_cannot_create_default_courses() {
    for timing in [
        "周[1-2节]",
        "0-8周[1-2节]",
        "1-8周[0-2节]",
        "1-8周[5-3节]",
        "-1-8周[1-2节]",
        "1-8周[1.5节]",
        "1-8周[2147483648节]",
        "1-8,待定周[1-2节]",
    ] {
        assert!(
            cnu_parsed(&cnu_table(&cnu_row(
                1,
                1,
                &cnu_default_course("错误课", timing)
            )))
            .is_empty(),
            "{timing}"
        );
    }
    let labels = format!(
        "<tr><td>{}</td>{}</tr>",
        cnu_default_course("标签课", "1-8周[1-2节]"),
        "<td></td>".repeat(7)
    );
    assert!(cnu_parsed(&cnu_table(&labels)).is_empty());
    let wrong_width = format!(
        "<tr><td>标签</td><td>{}</td></tr>",
        cnu_default_course("列不完整", "1-8周[1-2节]")
    );
    assert!(cnu_parsed(&cnu_table(&wrong_width)).is_empty());
}

// 基线: explicit high section survives without an invented thirty section cap。
#[test]
fn cnu_explicit_high_section_survives_without_an_invented_thirty_section_cap() {
    let html = cnu_table(&cnu_row(
        1,
        1,
        &cnu_default_course("高级实验", "1-8周[31节]"),
    ));
    assert_eq!(
        vec![Course::new("高级实验", "A301", "张老师", 1, 31, 31, 1, 8)],
        cnu_parsed(&html)
    );
}

// 基线: menu tbody cannot hide the real timetable and duplicate blocks do not duplicate occurrences。
#[test]
fn cnu_menu_tbody_cannot_hide_the_real_timetable_and_duplicate_blocks_do_not_duplicate() {
    let item = cnu_default_course("课程甲", "1-4周[7-8节]");
    let html = format!(
        "{}{}",
        cnu_table("<tr><td>菜单</td></tr>"),
        cnu_table(&cnu_row(1, 4, &format!("{item}{item}")))
    );
    assert_eq!(
        vec![Course::new("课程甲", "A301", "张老师", 4, 7, 8, 1, 4)],
        cnu_parsed(&html)
    );
}

// 基线: all fields survive draft and entity mapping。
// toCourseEntities 宿主层记档, draft codec 锁九字段往返。
#[test]
fn cnu_all_fields_survive_draft_and_entity_mapping() {
    let expected = vec![Course::new("机器学习2", "D404", "赵老师", 6, 9, 10, 3, 6)];
    let courses = cnu_parsed(&cnu_table(&cnu_row(
        2,
        6,
        &cnu_course("机器学习2", "3-6周[9-10节]", "赵老师", "D404"),
    )));
    let snapshot = JwImportDraftSnapshot {
        school: School {
            sort_key: "C".into(),
            name: "长春师范大学".into(),
            ty: Some("cnu".into()),
            ..Default::default()
        },
        courses: courses.clone(),
        ..Default::default()
    };
    let restored = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
    assert_eq!(expected, restored.courses);
}

// 基线: declared source catalog uses the native protocol without changing verification status.
#[test]
fn cnu_declared_source_catalog_uses_the_native_protocol_without_changing_verification() {
    let schools = schools();
    let school = schools
        .iter()
        .find(|s| s.name == "长春师范大学")
        .expect("长春师范大学");
    assert_eq!(Some("cnu"), school.ty.as_deref());
    assert!(school.is_unverified());
}

// ══ SEIG: JwSeigOccurrenceTest 3 例 + JwSeigNodeBoundsTest 4 例 ══

fn seig_table(rows: &str) -> String {
    let header: String = ["一", "二", "三", "四", "五", "六", "日"]
        .iter()
        .map(|d| format!("<td>星期{d}</td>"))
        .collect();
    format!("<table><tr><td>节次</td>{header}</tr>{rows}</table>")
}

fn seig_row(course: &str, day: usize) -> String {
    let cells: String = (1..=7)
        .map(|d| format!("<td>{}</td>", if d == day { course } else { "" }))
        .collect();
    format!("<tr><td>标签</td>{cells}</tr>")
}

// 基线: both SEIG catalog declarations use the explicit grid parser。
#[test]
fn seig_both_catalog_declarations_use_the_explicit_grid_parser() {
    let schools = schools();
    for name in ["广州大学华软软件学院", "广州软件学院"] {
        let matches: Vec<&School> = schools.iter().filter(|s| s.name == name).collect();
        assert_eq!(1, matches.len(), "{name}");
        assert_eq!(Some("seig"), matches[0].ty.as_deref());
        assert!(matches[0].is_unverified());
    }
}

// 基线: SEIG row order and last parenthesis preserve sparse weeks Sunday and course title。
#[test]
fn seig_row_order_and_last_parenthesis_preserve_sparse_weeks_sunday_and_course_title() {
    let mut rows = String::new();
    for cells in [
        [
            "程序设计(实验)(A 王老师 1周 3周 7周 [B201])",
            "",
            "",
            "",
            "",
            "",
            "体育(B 李老师 2周 6周 [操场])",
        ],
        ["", "数据库(C 张老师 4周 5周 [C302])", "", "", "", "", ""],
    ] {
        let tds: String = cells.iter().map(|c| format!("<td>{c}</td>")).collect();
        rows.push_str(&format!("<tr><td>标签</td>{tds}</tr>"));
    }
    let html = seig_table(&rows);
    let mut expected: Vec<String> = [1, 3, 7]
        .iter()
        .map(|w| format!("程序设计(实验)|王老师|B201|1|1|2|{w}"))
        .collect();
    expected.extend([2, 6].iter().map(|w| format!("体育|李老师|操场|7|1|2|{w}")));
    expected.extend(
        [4, 5]
            .iter()
            .map(|w| format!("数据库|张老师|C302|2|3|4|{w}")),
    );
    verify("seig", &html, &expected);
}

// 基线: SEIG bad cells and empty rows do not shift later periods or invent weeks。
#[test]
fn seig_bad_cells_and_empty_rows_do_not_shift_later_periods_or_invent_weeks() {
    let mut rows = String::new();
    for cells in [
        vec!["坏课", "坏周(A 李老师 -1周 [A])", "缺周(A 李老师 [A])"],
        vec!["", "", ""],
        vec!["正确(A 王老师 9周 9周 [B])", "", ""],
    ] {
        let tds: String = cells.iter().map(|c| format!("<td>{c}</td>")).collect();
        rows.push_str(&format!("<tr><td>标签</td>{tds}</tr>"));
    }
    let html = seig_table(&rows);
    assert_eq!(
        vec!["正确|王老师|B|1|5|6|9"],
        occurrences(&select_best(&html, Some("seig")).0)
    );
    assert!(select_best(&html.replace("星期三", "其它"), Some("seig"))
        .0
        .is_empty());
}

// 基线 JwSeigNodeBoundsTest: sixteenthPairKeepsSundaySparseWeeksAndParenthesizedTitle。
#[test]
fn seig_sixteenth_pair_keeps_sunday_sparse_weeks_and_parenthesized_title() {
    let source = seig_table(&format!(
        "{}{}",
        seig_row("", 0).repeat(15),
        seig_row("程序设计(实验)(A 王老师 1周 3周 7周 [B201])", 7)
    ));
    let mut first = Course::new("程序设计(实验)", "B201", "王老师", 7, 31, 32, 1, 3);
    first.course_type = 1;
    assert_eq!(
        vec![
            first,
            Course::new("程序设计(实验)", "B201", "王老师", 7, 31, 32, 7, 7)
        ],
        sleepy_jw::parsers::seig::generate(&source)
    );
}

// 基线 JwSeigNodeBoundsTest: resourceGuardKeepsTheLastCompletePairAndIndependentLowCourse。
#[test]
fn seig_resource_guard_keeps_the_last_complete_pair_and_independent_low_course() {
    let source = seig_table(&format!(
        "{}{}{}{}",
        seig_row("正确(A 陈老师 2周 [C])", 1),
        seig_row("", 0).repeat(181),
        seig_row("边界课(A 王老师 4周 [A])", 2),
        seig_row("越界课(A 李老师 6周 [B])", 3)
    ));
    assert_eq!(
        vec![
            Course::new("正确", "C", "陈老师", 1, 1, 2, 2, 2),
            Course::new("边界课", "A", "王老师", 2, 365, 366, 4, 4),
        ],
        sleepy_jw::parsers::seig::generate(&source)
    );
}

// 基线 JwSeigNodeBoundsTest: invalidCellsAndBlankRowsDoNotShiftLaterHighPairs。
#[test]
fn seig_invalid_cells_and_blank_rows_do_not_shift_later_high_pairs() {
    let source = seig_table(&format!(
        "{}{}{}",
        seig_row("", 0).repeat(15),
        seig_row("坏课(A 李老师 2147483647周 [A])", 1),
        seig_row("正确(B 王老师 9周 [B])", 2)
    ));
    assert_eq!(
        vec![Course::new("正确", "B", "王老师", 2, 33, 34, 9, 9)],
        sleepy_jw::parsers::seig::generate(&source)
    );
}

// 基线 JwSeigNodeBoundsTest: unsupportedMergedCellsStillInvalidateThePositionalForm。
#[test]
fn seig_unsupported_merged_cells_still_invalidate_the_positional_form() {
    let source = seig_table(&format!(
        "{}{}",
        seig_row("", 0).repeat(15),
        seig_row("正确(A 王老师 9周 [A])", 1)
    ))
    .replace("<td>标签", "<td rowspan='2'>标签");
    assert!(sleepy_jw::parsers::seig::generate(&source).is_empty());
}

// ══ Xbellsoft: JwXbellsoftOccurrenceTest 10 例 ══

fn xb_row() -> Value {
    json!({"kcmc":"操作系统","xqj":7,"djj":5,"dsz":2,"qmz":"1-8;10-12","jsxm":"何老师","skdd":"E501","qz":99,"mz":99,"bjmc":"计科"})
}

fn xb_parse(source: &str) -> Vec<Course> {
    parser_for("login_xbellsoft", source).unwrap().courses
}

fn xb_set(row: &mut Value, key: &str, value: Value) {
    row.as_object_mut().unwrap().insert(key.into(), value);
}

// 基线: source parity codes and single period semantics preserve exact occurrences。
#[test]
fn xb_source_parity_codes_and_single_period_semantics_preserve_exact_occurrences() {
    for code in [0, 1, 2, 6] {
        let mut row = xb_row();
        xb_set(&mut row, "dsz", json!(code));
        let source = format!("[{row}]");
        let parity = if code == 1 { 1 } else { 0 };
        let mut expected: Vec<String> = (1..=8)
            .chain(10..=12)
            .filter(|w| code == 2 || w % 2 == parity)
            .map(|w| format!("操作系统|何老师|E501|7|5|5|{w}"))
            .collect();
        expected.sort();
        assert_eq!(expected, occurrences(&xb_parse(&source)), "code={code}");
        assert_eq!(
            expected,
            occurrences(&select_best(&source, Some("login_xbellsoft")).0),
            "code={code}"
        );
        assert_eq!(
            expected,
            occurrences(&sleepy_jw::parsers::jz::generate(&source)),
            "JwJz code={code}"
        );
    }
}

// 基线: sparse ranges empty trailing separators and nullable text preserve fields。
#[test]
fn xb_sparse_ranges_empty_trailing_separators_and_nullable_text_preserve_fields() {
    let mut row = xb_row();
    xb_set(&mut row, "qmz", json!("1;4;10-12;"));
    xb_set(&mut row, "jsxm", Value::Null);
    xb_set(&mut row, "skdd", Value::Null);
    let mut expected: Vec<String> = [1, 4, 10, 11, 12]
        .iter()
        .map(|w| format!("操作系统|||7|5|5|{w}"))
        .collect();
    expected.sort();
    assert_eq!(expected, occurrences(&xb_parse(&format!("[{row}]"))));
}

// 基线: malformed week expressions invalidate the whole row without numeric stripping。
#[test]
fn xb_malformed_week_expressions_invalidate_the_whole_row_without_numeric_stripping() {
    for weeks in [
        "-1-8",
        "1.5-8",
        "1-3;bad;7-9",
        "0-8",
        "8-1",
        "1-367",
        "1-3-5",
        "999999999999999999",
        "",
    ] {
        let mut row = xb_row();
        xb_set(&mut row, "qmz", json!(weeks));
        let source = format!("[{row}]");
        assert!(
            sleepy_jw::parsers::jz::generate(&source).is_empty(),
            "{weeks}"
        );
        assert!(xb_parse(&source).is_empty(), "{weeks}");
    }
}

// 基线: missing and fractional integer fields are never truncated or defaulted。
#[test]
fn xb_missing_and_fractional_integer_fields_are_never_truncated_or_defaulted() {
    for (key, value) in [
        ("xqj", json!(7.9)),
        ("xqj", json!(8)),
        ("djj", json!(5.5)),
        ("djj", json!(0)),
        ("djj", json!(367)),
        ("dsz", json!(1.5)),
    ] {
        let mut row = xb_row();
        xb_set(&mut row, key, value.clone());
        let source = format!("[{row}]");
        assert!(
            sleepy_jw::parsers::jz::generate(&source).is_empty(),
            "{key}={value}"
        );
        assert!(xb_parse(&source).is_empty(), "{key}={value}");
    }
    for key in ["xqj", "djj", "dsz", "qmz"] {
        let mut row = xb_row();
        row.as_object_mut().unwrap().remove(key);
        let source = format!("[{row}]");
        assert!(xb_parse(&source).is_empty(), "{key}");
        assert!(
            sleepy_jw::parsers::jz::generate(&source).is_empty(),
            "{key}"
        );
    }
}

// 基线: explicit high periods survive declared import and the resource boundary。
#[test]
fn xb_explicit_high_periods_survive_declared_import_and_the_resource_boundary() {
    for node in [31, 366] {
        let mut row = xb_row();
        xb_set(&mut row, "djj", json!(node));
        xb_set(&mut row, "qmz", json!("3-4"));
        let source = format!("[{row}]");
        let expected = vec![Course::new(
            "操作系统",
            "E501",
            "何老师",
            7,
            node,
            node,
            3,
            4,
        )];
        assert_eq!(expected, xb_parse(&source), "node={node}");
        assert_eq!(
            expected,
            sleepy_jw::parsers::jz::generate(&source),
            "node={node}"
        );
    }
}

// 基线: one invalid row cannot contaminate another or trigger a different protocol。
#[test]
fn xb_one_invalid_row_cannot_contaminate_another_or_trigger_a_different_protocol() {
    let mut good = xb_row();
    xb_set(&mut good, "qmz", json!("3-4"));
    let mut bad = xb_row();
    xb_set(&mut bad, "kcmc", json!("错误课"));
    xb_set(&mut bad, "djj", json!(0));
    assert_eq!(
        vec![Course::new("操作系统", "E501", "何老师", 7, 5, 5, 3, 4)],
        xb_parse(&format!("[{good},{bad},{good}]"))
    );
    assert!(select_best(
        r#"[{"courseName":"异协议","weekday":1,"beginSection":1,"weeks":[1]}]"#,
        Some("login_xbellsoft")
    )
    .0
    .is_empty());
}

// 基线: declared raw rows survive draft and entity conversion。
// toCourseEntities 宿主层记档, draft codec 锁九字段往返。
#[test]
fn xb_declared_raw_rows_survive_draft_and_entity_conversion() {
    let mut row = xb_row();
    xb_set(&mut row, "qmz", json!("3-7"));
    xb_set(&mut row, "dsz", json!(1));
    let courses = xb_parse(&format!("[{row}]"));
    let snapshot = JwImportDraftSnapshot {
        school: School {
            sort_key: "X".into(),
            name: "Xbellsoft".into(),
            ty: Some("login_xbellsoft".into()),
            ..Default::default()
        },
        courses: courses.clone(),
        ..Default::default()
    };
    let restored = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
    assert_eq!(courses, restored.courses);
}

// 基线: overlapping ranges and records represent each physical occurrence once。
#[test]
fn xb_overlapping_ranges_and_records_represent_each_physical_occurrence_once() {
    let mut first = xb_row();
    xb_set(&mut first, "qmz", json!("1-5;3-7"));
    xb_set(&mut first, "dsz", json!(1));
    let mut second = xb_row();
    xb_set(&mut second, "qmz", json!("5-9"));
    xb_set(&mut second, "dsz", json!(1));
    let mut moved = xb_row();
    xb_set(&mut moved, "qmz", json!("5"));
    xb_set(&mut moved, "skdd", json!("另一教室"));
    xb_set(&mut moved, "dsz", json!(1));
    let mut expected: Vec<String> = [1, 3, 5, 7, 9]
        .iter()
        .map(|w| format!("操作系统|何老师|E501|7|5|5|{w}"))
        .collect();
    expected.push("操作系统|何老师|另一教室|7|5|5|5".to_string());
    expected.sort();
    let source = format!("[{first},{second},{moved}]");
    assert_eq!(expected, occurrences(&xb_parse(&source)));
    assert_eq!(
        expected,
        occurrences(&sleepy_jw::parsers::jz::generate(&source))
    );
}

// 基线: parity without any matching week is not an importable course。
#[test]
fn xb_parity_without_any_matching_week_is_not_an_importable_course() {
    let mut row = xb_row();
    xb_set(&mut row, "qmz", json!("2"));
    xb_set(&mut row, "dsz", json!(1));
    assert!(xb_parse(&format!("[{row}]")).is_empty());
    let mut row = xb_row();
    xb_set(&mut row, "qmz", json!("3"));
    xb_set(&mut row, "dsz", json!(0));
    assert!(xb_parse(&format!("[{row}]")).is_empty());
}
// ══ G9 修复轮1: xbellsoft jw 入口级复核(rereview-fix-b1-verdict 要求) ══
// core compat/xbellsoft.rs 切 android_array_construct 后, jw parsers/xbellsoft.rs
// 为直转 core 薄接缝 + registry.rs login_xbellsoft 分派, 本例以入口级探针复核
// 生产链真走到新词法(正反例各一, 禁默认未证)。

#[test]
fn xbellsoft_object_trailing_comma_falls_back_via_registry() {
    let bad = r#"[{"kcmc":"数据结构","xqj":3,"jsxm":"钱老师","skdd":"教2-301","djj":5,"dsz":2,"qmz":"1-8",}]"#;
    assert!(
        parser_for("login_xbellsoft", bad)
            .unwrap()
            .courses
            .is_empty(),
        "行对象尾逗号 → JSONArray 构造失败 → 整表回退空(jw 生产入口)"
    );
    let ok = r#"[{"kcmc":"数据结构","xqj":3,"jsxm":"钱老师","skdd":"教2-301","djj":5,"dsz":2,"qmz":"1-8"}]"#;
    assert_eq!(
        1,
        parser_for("login_xbellsoft", ok).unwrap().courses.len(),
        "正例对照"
    );
}
