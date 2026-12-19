//! jw-5 长尾小校 CdutGzhuyjs 组: JwCdutParser.kt(103 行)/JwGzhuyjsParser.kt(73 行)
//! (b356e2349)直译回归。
//! 基线 JwCdutOccurrenceTest.kt 7 例 + JwGzhuyjsOccurrenceTest.kt 7 例逐字搬入;
//! JwSixDeclaredProtocolRoutingTest.kt 的 CDUT/广州研究生两例解析面随组落地
//! (frame/parseHtmlStatic/toCourseEntities 宿主层记档, parser_for/select_best 双锁)。
//! allCandidates 断言对位 candidate_types()(两键均不在 TYPE_PRIORITY)。

use sleepy_jw::course::Course;
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

fn occurrences_credit(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for week in r.start_week..=r.end_week {
            if r.course_type != 0 && week % 2 != r.course_type % 2 {
                continue;
            }
            for node in r.start_node..=r.end_node {
                out.push(format!(
                    "{}|{}|{}|{}|{node}|{week}|{:?}",
                    r.name, r.teacher, r.room, r.day, r.credit
                ));
            }
        }
    }
    out.sort();
    out
}

fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for week in r.start_week..=r.end_week {
            if r.course_type != 0 && week % 2 != r.course_type % 2 {
                continue;
            }
            for node in r.start_node..=r.end_node {
                out.push(format!(
                    "{}|{}|{}|{}|{node}|{week}",
                    r.name, r.teacher, r.room, r.day
                ));
            }
        }
    }
    out.sort();
    out
}

const LEGEND: &str = "<table class=\"tab2\"><tr><td><b>(G1)地质学(ID77) 学分[2.5]</b><br>\n班次-A01(一班) 教师[王]<br>班次-B02(二班) 教师[李]</td></tr></table>";

fn cdut_row(week: &str, cells: &str) -> String {
    format!("<tr><td class='td1'>{week}</td>{cells}</tr>")
}

fn cdut_page(rows: &str, metadata: &str) -> String {
    format!("{metadata}<table class='tab1'>{rows}</table>")
}

fn cdut_course(code: &str, span: i32, room: &str) -> String {
    format!("<td colspan='{span}'>{code}<span class='roomcss'>{room}</span></td>")
}

fn blank(span: i32) -> String {
    format!("<td colspan='{span}'></td>")
}

// 基线: weekly rows preserve holes room changes teacher groups and all seven days。
#[test]
fn cdut_weekly_rows_preserve_holes_room_changes_teacher_groups_and_all_seven_days() {
    let first = format!(
        "{}{}{}{}{}",
        cdut_course("G1A1", 2, "A101"),
        blank(4),
        cdut_course("G1B2", 2, "B201"),
        blank(64),
        cdut_course("G1A1", 1, "A101"),
    );
    let second = format!(
        "{}{}{}",
        cdut_course("G1A1", 2, "A101"),
        blank(4),
        cdut_course("G1B2", 2, "C301"),
    );
    let source = cdut_page(
        &format!("{}{}", cdut_row("01周", &first), cdut_row("03周", &second)),
        LEGEND,
    );
    let result = parser_for("cdut", &source).unwrap().courses;
    let mut expected: Vec<String> = [
        "地质学|王|A101|1|1|1|2.5",
        "地质学|王|A101|1|2|1|2.5",
        "地质学|王|A101|1|1|3|2.5",
        "地质学|王|A101|1|2|3|2.5",
        "地质学|李|B201|1|6|1|2.5",
        "地质学|李|B201|1|7|1|2.5",
        "地质学|李|C301|1|6|3|2.5",
        "地质学|李|C301|1|7|3|2.5",
        "地质学|王|A101|7|1|1|2.5",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    expected.sort();
    assert_eq!(expected, occurrences_credit(&result));
    assert_eq!(
        expected,
        occurrences_credit(&select_best(&source, Some("cdut")).0)
    );
    assert!(!candidate_types().contains(&"cdut"));
    assert!(!result
        .iter()
        .any(|c| c.start_week <= 2 && c.end_week >= 2 && c.course_type != 1));
}

// 基线: empty merged cells advance coordinates and room-only nodes are not courses。
#[test]
fn cdut_empty_merged_cells_advance_coordinates_and_room_only_nodes_are_not_courses() {
    let cells = format!(
        "{}<td><span class='roomcss'>提示</span></td>{}",
        blank(12),
        cdut_course("未知课程", 2, "东楼"),
    );
    let source = cdut_page(&cdut_row("12周", &cells), "");
    let expected: Vec<String> = ["未知课程||东楼|2|2|12|0.0", "未知课程||东楼|2|3|12|0.0"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(
        expected,
        occurrences_credit(&parser_for("cdut", &source).unwrap().courses)
    );
    assert_eq!(
        expected,
        occurrences_credit(&select_best(&source, Some("cdut")).0)
    );
}

// 基线: ambiguous sixth slot and cross-midday spans do not manufacture periods。
#[test]
fn cdut_ambiguous_sixth_slot_and_cross_midday_spans_do_not_manufacture_periods() {
    let cells = format!(
        "{}{}{}",
        blank(4),
        cdut_course("跨午间", 3, "A101"),
        cdut_course("后续课", 2, "A101")
    );
    let sixth = format!(
        "{}{}{}",
        blank(5),
        cdut_course("占位课", 1, "A101"),
        cdut_course("午后课", 1, "A101")
    );
    let source = cdut_page(
        &format!("{}{}", cdut_row("04周", &cells), cdut_row("05周", &sixth)),
        "",
    );
    let mut expected: Vec<String> = [
        "后续课||A101|1|7|4|0.0",
        "后续课||A101|1|8|4|0.0",
        "午后课||A101|1|6|5|0.0",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    expected.sort();
    assert_eq!(
        expected,
        occurrences_credit(&parser_for("cdut", &source).unwrap().courses)
    );
}

// 基线: invalid spans invalidate their row rather than shifting subsequent classes。
#[test]
fn cdut_invalid_spans_invalidate_their_row_rather_than_shifting_subsequent_classes() {
    let rows = format!(
        "{}{}{}{}",
        cdut_row(
            "01周",
            &format!(
                "{}<td colspan='1.5'>坏格</td>{}",
                cdut_course("不可部分导入", 1, "A101"),
                cdut_course("错位课", 1, "A101")
            )
        ),
        cdut_row(
            "02周",
            &format!(
                "{}{}{}",
                blank(11),
                cdut_course("跨天", 2, "A101"),
                cdut_course("星期二", 1, "A101")
            )
        ),
        cdut_row(
            "03周",
            &format!("{}{}", blank(84), cdut_course("第八天", 1, "A101"))
        ),
        cdut_row("04周", &cdut_course("有效课", 1, "A101")),
    );
    let source = cdut_page(&rows, "");
    assert_eq!(
        vec!["有效课||A101|1|1|4|0.0".to_string()],
        occurrences_credit(&parser_for("cdut", &source).unwrap().courses)
    );
}

// 基线: explicit weeks are required and table rowspans are not guessed。
#[test]
fn cdut_explicit_weeks_are_required_and_table_rowspans_are_not_guessed() {
    let mut rows = String::new();
    for week in ["", "-1周", "1.5周", "01到02周", "0周", "367周"] {
        rows.push_str(&cdut_row(week, &cdut_course("坏周", 1, "A101")));
    }
    rows.push_str(&cdut_row("第 8 周", &cdut_course("有效课", 1, "A101")));
    let source = cdut_page(&rows, "");
    assert_eq!(
        vec!["有效课||A101|1|1|8|0.0".to_string()],
        occurrences_credit(&parser_for("cdut", &source).unwrap().courses)
    );
    let rowspanned = cdut_page(
        &format!(
            "{}{}",
            cdut_row("01周", "<td rowspan='2'>跨周课</td>"),
            cdut_row("02周", &cdut_course("错位课", 1, "A101")),
        ),
        "",
    );
    assert!(parser_for("cdut", &rowspanned).unwrap().courses.is_empty());
}

// 基线: conflicting code maps do not silently replace the teacher and name。
#[test]
fn cdut_conflicting_code_maps_do_not_silently_replace_the_teacher_and_name() {
    let conflicting =
        "<table class='tab2'><tr><td><b>(G1)甲课(ID1) 学分[2]</b><br>班次-A01(一班) 教师[甲]</td>\
        <td><b>(G1)乙课(ID2) 学分[3]</b><br>班次-A01(二班) 教师[乙]</td></tr></table>";
    let source = cdut_page(
        &cdut_row("01周", &cdut_course("G1A1", 1, "A101")),
        conflicting,
    );
    assert_eq!(
        vec!["G1A1||A101|1|1|1|0.0".to_string()],
        occurrences_credit(&parser_for("cdut", &source).unwrap().courses)
    );
}

// 基线: unrelated id-only tables cannot satisfy the source class anchors。
#[test]
fn cdut_unrelated_id_only_tables_cannot_satisfy_the_source_class_anchors() {
    let source = format!(
        "<table id='tab1'>{}</table>",
        cdut_row("01周", &cdut_course("不是协议", 1, "A101"))
    );
    assert!(parser_for("cdut", &source).unwrap().courses.is_empty());
}

fn gz_block(name: &str, time: &str, teacher: &str, room: &str) -> String {
    format!("<div>{name}<br>课程代码<br>培养环节<br>{teacher}<br>{time}<br>{room}</div>")
}

fn gz_row(cells: &str) -> String {
    format!("<tr>{cells}</tr>")
}

fn gz_page(rows: &[String]) -> String {
    let headers: String = (1..=4)
        .map(|i| gz_row(&format!("<td colspan='8'>表头{i}</td>")))
        .collect();
    format!(
        "<table class='tab_0'><tbody>{headers}{}</tbody></table>",
        rows.join("")
    )
}

// 基线: three source rows retain individual teachers rooms periods and week holes。
#[test]
fn gzhuyjs_three_source_rows_retain_individual_teachers_rooms_periods_and_week_holes() {
    let source = gz_page(&[
        gz_row(&format!(
            "<td>上午</td><td>{}{}</td>{}<td>{}</td>",
            gz_block("方法论", "1-2周 1到2小节", "王", "研教楼"),
            gz_block("方法论", "5-5周 3到4小节", "李", "B"),
            "<td></td>".repeat(5),
            gz_block("周日课", "8-9周 2到3小节", "王", "研教楼"),
        )),
        gz_row(&format!(
            "<td>下午</td><td></td><td>{}</td>",
            gz_block("实验", "3-4周 7到8小节", "赵", "C")
        )),
        gz_row(&format!(
            "<td>晚上</td><td></td><td></td><td>{}</td>",
            gz_block("专题", "6-6周 11到12小节", "孙", "D")
        )),
        gz_row(&format!(
            "<td>说明</td><td>{}</td>",
            gz_block("不能读第八行", "1-20周 1到2小节", "王", "研教楼")
        )),
    ]);
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 2] {
        for n in [1, 2] {
            expected.push(format!("方法论|王|研教楼|1|{n}|{w}"));
        }
    }
    for n in [3, 4] {
        expected.push(format!("方法论|李|B|1|{n}|5"));
    }
    for w in [8, 9] {
        for n in [2, 3] {
            expected.push(format!("周日课|王|研教楼|7|{n}|{w}"));
        }
    }
    for w in [3, 4] {
        for n in [7, 8] {
            expected.push(format!("实验|赵|C|2|{n}|{w}"));
        }
    }
    for n in [11, 12] {
        expected.push(format!("专题|孙|D|3|{n}|6"));
    }
    expected.sort();
    assert_eq!(
        expected,
        occurrences(&parser_for("gzhuyjs", &source).unwrap().courses)
    );
    assert_eq!(
        expected,
        occurrences(&select_best(&source, Some("gzhuyjs")).0)
    );
    assert!(!candidate_types().contains(&"gzhuyjs"));
}

// 基线: nested wrappers html entities and empty fields retain one course per block。
#[test]
fn gzhuyjs_nested_wrappers_html_entities_and_empty_fields_retain_one_course_per_block() {
    let source = gz_page(&[gz_row(&format!(
        "<td>上午</td><td><div>{}</div></td>",
        gz_block("<b>R&amp;D</b>", "2-3周 1到2小节", "", ""),
    ))]);
    let mut expected: Vec<String> = Vec::new();
    for w in [2, 3] {
        for n in [1, 2] {
            expected.push(format!("R&D|||1|{n}|{w}"));
        }
    }
    expected.sort();
    assert_eq!(
        expected,
        occurrences(&parser_for("gzhuyjs", &source).unwrap().courses)
    );
}

// 基线: blank colspans and label rowspans preserve weekday columns。
#[test]
fn gzhuyjs_blank_colspans_and_label_rowspans_preserve_weekday_columns() {
    let source = gz_page(&[
        gz_row(&format!(
            "<td rowspan='2'>白天</td><td colspan='2'></td><td>{}</td>",
            gz_block("周三课", "2-2周 3到4小节", "王", "研教楼"),
        )),
        gz_row(&format!(
            "<td>{}</td>",
            gz_block("周一课", "3-3周 7到8小节", "王", "研教楼")
        )),
    ]);
    let mut expected: Vec<String> = Vec::new();
    for n in [3, 4] {
        expected.push(format!("周三课|王|研教楼|3|{n}|2"));
    }
    for n in [7, 8] {
        expected.push(format!("周一课|王|研教楼|1|{n}|3"));
    }
    expected.sort();
    assert_eq!(
        expected,
        occurrences(&parser_for("gzhuyjs", &source).unwrap().courses)
    );
}

// 基线: explicit sparse weeks and periods do not fill gaps or duplicate overlaps。
#[test]
fn gzhuyjs_explicit_sparse_weeks_and_periods_do_not_fill_gaps_or_duplicate_overlaps() {
    let course = gz_block("离散课", "1-3,3,7周 1,3-4小节", "王", "研教楼");
    let source = gz_page(&[gz_row(&format!("<td>上午</td><td>{course}{course}</td>"))]);
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 2, 3, 7] {
        for n in [1, 3, 4] {
            expected.push(format!("离散课|王|研教楼|1|{n}|{w}"));
        }
    }
    expected.sort();
    assert_eq!(
        expected,
        occurrences(&parser_for("gzhuyjs", &source).unwrap().courses)
    );
}

// 基线: malformed and missing coordinates are skipped without full-semester defaults。
#[test]
fn gzhuyjs_malformed_and_missing_coordinates_are_skipped_without_full_semester_defaults() {
    let mut blocks = String::new();
    for time in [
        "全周 1到2小节",
        "-1-3周 1到2小节",
        "1.5-3周 1到2小节",
        "4-1周 1到2小节",
        "1-3周 0到2小节",
        "1-3周 4到2小节",
        "1-3周 -1到2小节",
        "1-3周 1.5到2小节",
        "待定",
        "",
    ] {
        blocks.push_str(&gz_block("坏课", time, "王", "研教楼"));
    }
    let source = gz_page(&[gz_row(&format!(
        "<td>上午</td><td>{blocks}<div>短块<br>不能导致整表崩溃</div>{}</td>",
        gz_block("有效课", "6-6周 1到2小节", "王", "研教楼"),
    ))]);
    assert_eq!(
        vec![
            "有效课|王|研教楼|1|1|6".to_string(),
            "有效课|王|研教楼|1|2|6".to_string()
        ],
        occurrences(&parser_for("gzhuyjs", &source).unwrap().courses)
    );
}

// 基线: ambiguous course colspans never expand one course into several weekdays。
#[test]
fn gzhuyjs_ambiguous_course_colspans_never_expand_one_course_into_several_weekdays() {
    let source = gz_page(&[gz_row(&format!(
        "<td>上午</td><td colspan='2'>{}</td><td>{}</td>",
        gz_block("跨日未知课", "1-3周 1到2小节", "王", "研教楼"),
        gz_block("周三课", "1-1周 3到4小节", "王", "研教楼"),
    ))]);
    assert_eq!(
        vec![
            "周三课|王|研教楼|3|3|1".to_string(),
            "周三课|王|研教楼|3|4|1".to_string()
        ],
        occurrences(&parser_for("gzhuyjs", &source).unwrap().courses)
    );
}

// 基线: source row and class anchors exclude incidental course-shaped text。
#[test]
fn gzhuyjs_source_row_and_class_anchors_exclude_incidental_course_shaped_text() {
    let other_class = format!(
        "<table class='other'><tr><td>{}</td></tr></table>",
        gz_block("误报", "1-20周 1到2小节", "王", "研教楼"),
    );
    assert!(parser_for("gzhuyjs", &other_class)
        .unwrap()
        .courses
        .is_empty());
    let no_tbody = format!(
        "<table class='tab_0'><tr><td>标题</td><td>{}</td></tr></table>",
        gz_block("误报", "1-20周 1到2小节", "王", "研教楼"),
    );
    assert!(parser_for("gzhuyjs", &no_tbody).unwrap().courses.is_empty());
}

// 基线 SixDeclared: CDUT declared frame to entity(解析面, 宿主层腿记档)。
#[test]
fn cdut_declared_route_preserves_full_field_course() {
    let html = "<table class='tab1'><tr><td class='td1'>01周</td><td colspan='2'>地质学<span class='roomcss'>A101</span></td></tr></table>";
    let expected = Course::new("地质学", "A101", "", 1, 1, 2, 1, 1);
    assert_eq!(
        vec![expected.clone()],
        parser_for("cdut", html).unwrap().courses
    );
    assert_eq!(vec![expected], select_best(html, Some("cdut")).0);
    let unrelated =
        "[{\"courseName\":\"其他协议\",\"weekday\":1,\"beginSection\":1,\"weeks\":[1]}]";
    assert!(select_best(unrelated, Some("cdut")).0.is_empty());
}

// 基线 SixDeclared: Guangzhou postgraduate declared frame to entity(解析面)。
#[test]
fn gzhuyjs_declared_route_preserves_full_field_course() {
    let html = format!(
        "<table class='tab_0'><tbody>{}<tr><td>上午</td><td><div>方法论<br>代码<br>培养环节<br>王<br>1-2周 1到2小节<br>研教楼</div></td></tr></tbody></table>",
        "<tr><td>表头</td></tr>".repeat(4),
    );
    let expected = Course::new("方法论", "研教楼", "王", 1, 1, 2, 1, 2);
    assert_eq!(
        vec![expected.clone()],
        parser_for("gzhuyjs", &html).unwrap().courses
    );
    assert_eq!(vec![expected], select_best(&html, Some("gzhuyjs")).0);
    let unrelated =
        "[{\"courseName\":\"其他协议\",\"weekday\":1,\"beginSection\":1,\"weeks\":[1]}]";
    assert!(select_best(unrelated, Some("gzhuyjs")).0.is_empty());
}
