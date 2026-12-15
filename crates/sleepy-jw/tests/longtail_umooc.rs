//! umooc 族: JwNativeHtmlProtocolTest umooc 1 / JwUmoocOccurrenceTest 9 /
//! JwUmoocNodeBoundsTest 4。基线 b356e2349; JwUmoocParser(
//! JwWakeUpCompatParsers.kt L1410) 的 sleepy-jw 接缝，解析本体 =
//! core compat::umooc 单点。parseHtmlStatic 属宿主层，不在本批接缝。

use sleepy_jw::catalog::School;
use sleepy_jw::course::Course;
use sleepy_jw::draft::{to_course_entities, JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::parsers::umooc::{confidence, generate, matched_features};
use sleepy_jw::registry::{parser_for, select_best};

fn block(weeks: &str, name: &str, room: &str, teacher: &str) -> String {
    format!("&lt;&lt;{name}&gt;&gt;<br>{room}<br>{teacher}<br>32学时<br>{weeks}<br>")
}

fn page(content: &str, id: &str, header: &str) -> String {
    format!("<table id=\"timetable\"><tr class=\"infolist_hr_common\"><th>{header}</th><td id=\"{id}\">{content}</td></tr></table>")
}

fn occurrences(courses: &[Course]) -> Vec<String> {
    let mut out = Vec::new();
    for c in courses {
        for week in c.start_week..=c.end_week {
            if c.course_type == 0 || week % 2 == c.course_type % 2 {
                out.push(format!(
                    "{}|{}|{}|{}|{}|{}|{week}",
                    c.name, c.teacher, c.room, c.day, c.start_node, c.end_node
                ));
            }
        }
    }
    out.sort();
    out
}

fn expected(weeks: &[i32], name: &str, room: &str, teacher: &str, node: i32) -> Vec<String> {
    let mut out: Vec<String> = weeks
        .iter()
        .map(|w| format!("{name}|{teacher}|{room}|3|{node}|{node}|{w}"))
        .collect();
    out.sort();
    out
}

fn assert_routes(html: &str, expected: &[String]) {
    assert_eq!(expected, occurrences(&generate(html)), "direct");
    assert_eq!(
        expected,
        occurrences(&parser_for("umooc", html).unwrap().courses),
        "parser_for"
    );
    assert_eq!(
        expected,
        occurrences(&select_best(html, Some("umooc")).0),
        "select_best"
    );
}

#[test]
fn umooc_reads_cell_identity_and_separate_course_blocks_with_correct_parity() {
    let html = r#"<table id="timetable"><tbody>
      <tr class="infolist_hr_common"><th>下午</th><td></td><td id="5-7">
        &lt;&lt;概率论&gt;&gt;<br>A102<br>张老师<br>32学时<br>2-8双周<br>
        &lt;&lt;研讨&gt;&gt;<br>B203<br>李老师<br>16学时<br>1,5,9周<br>
      </td></tr>
      <tr class="infolist_hr_common"><th>第9节</th><td id="2-10">
        &lt;&lt;晚课&gt;&gt;<br>C301<br>周老师<br>16学时<br>全周<br>
      </td></tr>
    </tbody></table>"#;
    let c = |name, room, teacher, day, node, sw, ew, ty| {
        let mut c = Course::new(name, room, teacher, day, node, node, sw, ew);
        c.course_type = ty;
        c
    };
    assert_eq!(
        vec![
            c("概率论", "A102", "张老师", 5, 7, 2, 8, 2),
            c("研讨", "B203", "李老师", 5, 7, 1, 1, 0),
            c("研讨", "B203", "李老师", 5, 7, 5, 5, 0),
            c("研讨", "B203", "李老师", 5, 7, 9, 9, 0),
            c("晚课", "C301", "周老师", 2, 9, 1, 18, 0),
        ],
        generate(html)
    );
}

#[test]
fn multiple_excluded_weeks_are_subtracted_before_comma_tokenization() {
    let expected = expected(&[1, 2, 4, 6, 7, 9, 10], "离散数学", "A301", "陈老师", 5);
    for text in ["1-10周（除3,5,8周）", "1-10周(除第3、5、8周)"] {
        assert_routes(
            &page(&block(text, "离散数学", "A301", "陈老师"), "3-5", "下午"),
            &expected,
        );
    }
}

#[test]
fn excluded_ranges_preserve_odd_week_parity() {
    assert_routes(
        &page(
            &block("1-11单周(除3-7周)", "离散数学", "A301", "陈老师"),
            "3-5",
            "下午",
        ),
        &expected(&[1, 9, 11], "离散数学", "A301", "陈老师", 5),
    );
}

#[test]
fn sparse_included_weeks_and_their_exclusions_remain_sparse() {
    assert_routes(
        &page(
            &block("1,3,7,11周(除3,11周)", "离散数学", "A301", "陈老师"),
            "3-5",
            "下午",
        ),
        &expected(&[1, 7], "离散数学", "A301", "陈老师", 5),
    );
}

#[test]
fn explicit_all_weeks_uses_verified_default_independently_of_previous_blocks() {
    let content = format!(
        "{}{}{}",
        block("7-9周", "短课", "A301", "陈老师"),
        block("全周(除2,4周)", "离散数学", "A301", "陈老师"),
        block("单周", "单周课", "A301", "陈老师")
    );
    let mut want = expected(&[7, 8, 9], "短课", "A301", "陈老师", 5);
    want.extend(expected(
        &[1, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18],
        "离散数学",
        "A301",
        "陈老师",
        5,
    ));
    want.extend(expected(
        &[1, 3, 5, 7, 9, 11, 13, 15, 17],
        "单周课",
        "A301",
        "陈老师",
        5,
    ));
    want.sort();
    assert_routes(&page(&content, "3-5", "下午"), &want);
}

#[test]
fn malformed_and_missing_week_fields_do_not_become_partial_valid_ranges() {
    for text in [
        "1-8周(除x周)",
        "1-8周(除0周)",
        "1-8周(除5-3周)",
        "-1-8周",
        "1-8周,错误",
        "0-8周",
        "1-999999999周",
        "待定",
    ] {
        assert_routes(
            &page(&block(text, "离散数学", "A301", "陈老师"), "3-5", "下午"),
            &[],
        );
    }
}

#[test]
fn overlapping_blocks_deduplicate_occurrences_while_room_and_teacher_changes_remain() {
    let content = format!(
        "{}{}{}{}",
        block("1-5周", "离散数学", "A301", "陈老师"),
        block("3-7周", "离散数学", "A301", "陈老师"),
        block("3周", "离散数学", "B202", "陈老师"),
        block("3周", "离散数学", "A301", "李老师")
    );
    let mut want = expected(&[1, 2, 3, 4, 5, 6, 7], "离散数学", "A301", "陈老师", 5);
    want.extend(expected(&[3], "离散数学", "B202", "陈老师", 5));
    want.extend(expected(&[3], "离散数学", "A301", "李老师", 5));
    want.sort();
    assert_routes(&page(&content, "3-5", "下午"), &want);
}

#[test]
fn numbered_headers_override_cell_period_while_invalid_coordinates_are_rejected() {
    assert_routes(
        &page(&block("2周", "离散数学", "A301", "陈老师"), "3-5", "第9节"),
        &expected(&[2], "离散数学", "A301", "陈老师", 9),
    );
    assert_routes(
        &page(&block("2周", "离散数学", "A301", "陈老师"), "3-31", "下午"),
        &expected(&[2], "离散数学", "A301", "陈老师", 31),
    );
    assert_routes(
        &page(&block("2周", "离散数学", "A301", "陈老师"), "3-5", "第31节"),
        &expected(&[2], "离散数学", "A301", "陈老师", 31),
    );
    for id in ["0-5", "8-5", "3-0", "3-367", "3-5-7", "3-1.5"] {
        assert_routes(
            &page(&block("2周", "离散数学", "A301", "陈老师"), id, "下午"),
            &[],
        );
    }
    assert_routes(
        &page(
            &block("2周", "离散数学", "A301", "陈老师"),
            "3-5",
            "第367节",
        ),
        &[],
    );
}

#[test]
fn excluded_occurrences_survive_draft_and_final_entity_mapping() {
    let html = page(
        &block("1-9周(除3-6周)", "离散数学", "A301", "陈老师"),
        "3-31",
        "下午",
    );
    let snapshot = JwImportDraftSnapshot {
        school: School {
            sort_key: "U".into(),
            name: "UMOOC".into(),
            ty: Some("umooc".into()),
            ..Default::default()
        },
        courses: generate(&html),
        ..Default::default()
    };
    let restored = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
    let expected = expected(&[1, 2, 7, 8, 9], "离散数学", "A301", "陈老师", 31);
    assert_eq!(expected, occurrences(&restored.courses));
    let entities = to_course_entities(&restored.courses, 1, "#FF6750A4").unwrap();
    let mut actual: Vec<String> = entities
        .iter()
        .flat_map(|c| {
            (c.start_week..=c.end_week)
                .filter(|w| c.week_type == 0 || w % 2 == c.week_type % 2)
                .map(|w| {
                    format!(
                        "{}|{}|{}|{}|{}|{}|{w}",
                        c.course_name,
                        c.teacher,
                        c.room,
                        c.day,
                        c.start_node,
                        c.start_node + c.step - 1
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
    actual.sort();
    assert_eq!(expected, actual);
}

#[test]
fn invalid_native_weeks_never_fall_back_to_unrelated_generic_row_fields() {
    let html = page(
        &block("1-8周(除x周)", "离散数学", "A301", "陈老师"),
        "3-5",
        "下午",
    )
    .replace(
        "<tr ",
        "<tr data-course='伪课程' data-day='1' data-node='1' data-weeks='1-16' ",
    )
    .replace("</tr>", "<td>附加字段</td></tr>");
    assert_routes(&html, &[]);
}

fn bounds_row(
    id: &str,
    header: &str,
    name: &str,
    room: &str,
    teacher: &str,
    weeks: &str,
) -> String {
    format!(
        "<tr class='infolist_hr_common'><th>{header}</th><td id='{id}'>{}</td></tr>",
        block(weeks, name, room, teacher)
    )
}

fn bounds_table(rows: &str) -> String {
    format!("<table id='timetable'>{rows}</table>")
}

fn expanded_courses(source: &str) -> Vec<Course> {
    let mut out = Vec::new();
    for c in generate(source) {
        for w in c.start_week..=c.end_week {
            if c.course_type == 0 || w % 2 == c.course_type % 2 {
                out.push(Course::new(
                    &c.name,
                    &c.room,
                    &c.teacher,
                    c.day,
                    c.start_node,
                    c.end_node,
                    w,
                    w,
                ));
            }
        }
    }
    out
}

#[test]
fn cell_identity_keeps_high_sunday_nodes_and_sparse_weeks() {
    let source = bounds_table(&bounds_row(
        "7-31",
        "下午",
        "离散数学",
        "A",
        "王老师",
        "1,3,7周",
    ));
    let expected: Vec<Course> = [1, 3, 7]
        .iter()
        .map(|w| Course::new("离散数学", "A", "王老师", 7, 31, 31, *w, *w))
        .collect();
    assert_eq!(expected, expanded_courses(&source));
}

#[test]
fn numbered_headers_keep_high_nodes_and_override_cell_identity() {
    let source = bounds_table(
        &(bounds_row("3-5", "第32节", "离散数学", "A", "王老师", "2周")
            + &bounds_row("7-32", "第31节", "物理", "B", "李老师", "4周")),
    );
    assert_eq!(
        vec![
            Course::new("离散数学", "A", "王老师", 3, 32, 32, 2, 2),
            Course::new("物理", "B", "李老师", 7, 31, 31, 4, 4),
        ],
        expanded_courses(&source)
    );
}

#[test]
fn resource_guard_keeps_boundary_headers_and_cell_coordinates() {
    let rows = [
        bounds_row("1-366", "下午", "边界课", "A", "王老师", "2周"),
        bounds_row("3-5", "第366节", "表头课", "B", "李老师", "4周"),
        bounds_row("3-367", "下午", "坏课", "C", "陈老师", "6周"),
        bounds_row("3-5", "第367节", "坏表头", "D", "周老师", "8周"),
    ]
    .concat();
    assert_eq!(
        vec![
            Course::new("边界课", "A", "王老师", 1, 366, 366, 2, 2),
            Course::new("表头课", "B", "李老师", 3, 366, 366, 4, 4),
        ],
        expanded_courses(&bounds_table(&rows))
    );
}

#[test]
fn bad_coordinates_and_weeks_never_erase_an_independent_high_course() {
    let bad: String = ["0-31", "8-31", "3-0", "3-2147483647", "3-1.5", "3-31-32"]
        .iter()
        .map(|id| bounds_row(id, "下午", "坏课", "X", "周老师", "2周"))
        .collect();
    let source = bounds_table(
        &(bad
            + &bounds_row("3-31", "第0节", "坏表头", "X", "周老师", "2周")
            + &bounds_row("3-31", "下午", "坏周次", "X", "周老师", "1-8周(除x周)")
            + &bounds_row("3-31", "下午", "正确", "A", "王老师", "2周")),
    );
    assert_eq!(
        vec![Course::new("正确", "A", "王老师", 3, 31, 31, 2, 2)],
        expanded_courses(&source)
    );
}

#[test]
fn umooc_confidence_and_features_follow_marker_semantics() {
    assert_eq!(0, confidence("<html>plain</html>"));
    assert_eq!(70, confidence("{}"));
    assert_eq!(90, confidence("<table class='timetable'></table>"));
    assert_eq!(
        vec!["marker=timetable".to_string()],
        matched_features("<table class='timetable'></table>")
    );
}
