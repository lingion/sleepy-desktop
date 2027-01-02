//! jw-5 长尾小校 DhuEcjtu 组: JwDhuParser.kt(82 行)/JwEcjtuParser.kt(60 行)
//! (b356e2349)直译回归。基线 JwDhuEcjtuOccurrenceTest.kt 13 例逐字搬入;
//! JwOld19ExplicitBoundsTest 的 DHU/ECJTU 2 例与 JwSixDeclaredProtocolRoutingTest
//! 的 dhu/ecjtu 解析面 2 例随本组落地(其余协议例归各自组)。
//! parseHtmlStatic/frame/toCourseEntities 属宿主层不在本批接缝,
//! parser_for/select_best/draft 三锁。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{parser_for, select_best};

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

fn verify(ty: &str, source: &str, expected: &[String]) {
    let mut want = expected.to_vec();
    want.sort();
    let rows = parser_for(ty, source).unwrap().courses;
    assert_eq!(want, occurrences(&rows), "parserFor {ty}");
    assert_eq!(
        want,
        occurrences(&select_best(source, Some(ty)).0),
        "selectBest {ty}"
    );
    let snapshot = JwImportDraftSnapshot {
        school: sleepy_jw::catalog::School {
            sort_key: "T".into(),
            name: "synthetic".into(),
            ty: Some(ty.into()),
            ..Default::default()
        },
        courses: rows.clone(),
        ..Default::default()
    };
    assert_eq!(
        rows,
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot))
            .unwrap()
            .courses
    );
}

fn strs(items: impl IntoIterator<Item = &'static str>) -> Vec<String> {
    items.into_iter().map(str::to_string).collect()
}

fn header() -> String {
    let days: String = (1..=7).map(|d| format!("<td>星期{d}</td>")).collect();
    format!("<tr><td>节次</td>{days}</tr>")
}

fn dhu(rows: &str) -> String {
    format!("<table>{}{rows}</table>", header())
}

fn ecjtu(rows: &str) -> String {
    format!("<table class='table_border'>{}{rows}</table>", header())
}

fn empty_cells(n: usize) -> String {
    "<td></td>".repeat(n)
}

#[test]
fn dhu_four_field_blocks_preserve_each_name_teacher_room_and_parity() {
    let page = dhu(&format!(
        "<tr><td>一节</td><td rowspan='2'>纺织 1-3单周,6双周 张 纺A 数学 4-5周 李 松B</td>\
         <td>英语 9周 王 语C</td>{}</tr>",
        empty_cells(5)
    ));
    let mut expected: Vec<String> = Vec::new();
    for node in [1, 2] {
        for w in [1, 3, 6] {
            expected.push(format!("纺织|张|纺A|1|{node}|{w}"));
        }
        for w in [4, 5] {
            expected.push(format!("数学|李|松B|1|{node}|{w}"));
        }
    }
    expected.push("英语|王|语C|2|1|9".into());
    verify("dhu", &page, &expected);
}

#[test]
fn dhu_empty_rowspan_and_colspan_reserve_weekdays_across_sparse_period_labels() {
    let page = dhu(&format!(
        "<tr><td>三节</td><td rowspan='2'></td><td colspan='2'></td><td rowspan='2'>设计 2周 陈 D</td>{}</tr>\
         <tr><td>四节</td><td>材料 7周 刘 E</td><td></td>{}</tr>\
         <tr><td>十一节</td><td rowspan='2'>晚课 11周 赵 F</td>{}</tr>",
        empty_cells(3),
        empty_cells(3),
        empty_cells(6),
    ));
    verify(
        "dhu",
        &page,
        &strs([
            "设计|陈|D|4|3|2",
            "设计|陈|D|4|4|2",
            "材料|刘|E|2|4|7",
            "晚课|赵|F|1|11|11",
            "晚课|赵|F|1|12|11",
        ]),
    );
}

#[test]
fn dhu_invalid_weeks_and_ambiguous_cross_weekday_courses_never_become_valid_meetings() {
    let page = dhu(&format!(
        "<tr><td>一节</td><td colspan='2'>不明 1周 张 A</td>\
         <td>负周 -1-3周 张 A 小数 1.5周 李 B 正常 7周 王 C</td>{}</tr>\
         <tr><td>一.五节</td><td>假节 1周 张 A</td>{}</tr>",
        empty_cells(4),
        empty_cells(6),
    ));
    verify("dhu", &page, &strs(["正常|王|C|3|1|7"]));
}

#[test]
fn dhu_invalid_rowspan_fails_closed_and_trailing_optional_fields_stay_empty() {
    verify(
        "dhu",
        &dhu(&format!(
            "<tr><td>一节</td><td rowspan='-2'>坏课 1周 张 A</td>{}</tr>",
            empty_cells(6)
        )),
        &[],
    );
    verify(
        "dhu",
        &dhu(&format!(
            "<tr><td>二节</td><td>独课 8周</td>{}</tr>",
            empty_cells(6)
        )),
        &strs(["独课|||1|2|8"]),
    );
}

#[test]
fn dhu_overlapping_week_segments_do_not_duplicate_the_same_meeting() {
    let page = dhu(&format!(
        "<tr><td>一节</td><td>材料 1-3周,3-5周 张 A 材料 3周 李 B</td>{}</tr>",
        empty_cells(6)
    ));
    let mut expected: Vec<String> = (1..=5).map(|w| format!("材料|张|A|1|1|{w}")).collect();
    expected.push("材料|李|B|1|1|3".into());
    verify("dhu", &page, &expected);
}

#[test]
fn ecjtu_br_separated_records_keep_teacher_room_and_sparse_nodes_without_filling_holes() {
    let page = ecjtu(&format!(
        "<tr><td>上午</td><td>线性代数<br>张老师@南A<br>1-5(单),8(双) 1,3,5<br>\
         大学物理<br>李老师@北B<br>6-7 7,8</td>{}</tr>",
        empty_cells(6)
    ));
    let mut expected: Vec<String> = Vec::new();
    for week in [1, 3, 5, 8] {
        for node in [1, 3, 5] {
            expected.push(format!("线性代数|张老师|南A|1|{node}|{week}"));
        }
    }
    for week in [6, 7] {
        for node in [7, 8] {
            expected.push(format!("大学物理|李老师|北B|1|{node}|{week}"));
        }
    }
    verify("ecjtu", &page, &expected);
}

#[test]
fn ecjtu_three_token_form_stores_numeric_teacher_prefix_without_manufacturing_a_room() {
    let page = ecjtu(&format!(
        "<tr><td>下午</td>{}<td>实验<br>10021 2-4(双) 9,11<br></td>{}</tr>",
        empty_cells(3),
        empty_cells(3),
    ));
    let mut expected: Vec<String> = Vec::new();
    for week in [2, 4] {
        for node in [9, 11] {
            expected.push(format!("实验|10021||4|{node}|{week}"));
        }
    }
    verify("ecjtu", &page, &expected);
}

#[test]
fn ecjtu_three_token_form_accepts_chinese_teacher_verified_against_kotlin_helper_bytecode() {
    let page = ecjtu(&format!(
        "<tr><td>下午</td><td>实验<br>张老师 2-4(双) 9,11<br></td>{}</tr>",
        empty_cells(6)
    ));
    let mut expected: Vec<String> = Vec::new();
    for week in [2, 4] {
        for node in [9, 11] {
            expected.push(format!("实验|张老师||1|{node}|{week}"));
        }
    }
    verify("ecjtu", &page, &expected);
}

#[test]
fn ecjtu_rowspan_and_blank_colspan_retain_visual_weekdays_without_duplicating_merged_courses() {
    let page = ecjtu(&format!(
        "<tr><td>一</td><td rowspan='2'>跨行<br>陈@C<br>3 1,2<br></td><td colspan='2'></td>\
         <td>中课<br>刘@D<br>4 3,4<br></td>{}</tr>\
         <tr><td>二</td><td>续课<br>王@E<br>7 5,6<br></td>{}</tr>",
        empty_cells(3),
        empty_cells(5),
    ));
    verify(
        "ecjtu",
        &page,
        &strs([
            "跨行|陈|C|1|1|3",
            "跨行|陈|C|1|2|3",
            "中课|刘|D|4|3|4",
            "中课|刘|D|4|4|4",
            "续课|王|E|2|5|7",
            "续课|王|E|2|6|7",
        ]),
    );
}

#[test]
fn ecjtu_malformed_blocks_terminate_locally_and_do_not_rename_later_valid_courses() {
    let bad: String = [
        "-1-4 1,2", "1.5 1,2", "4-1 1,2", "2 0,2", "3 1.5,2", "2 1,0",
    ]
    .iter()
    .enumerate()
    .map(|(index, value)| format!("错误{index}<br>坏教师@坏教室<br>{value}<br>"))
    .collect();
    let page = ecjtu(&format!(
        "<tr><td>上午</td><td>{bad}有效课<br>真教师@真教室<br>9 2,4<br></td>{}</tr>",
        empty_cells(6)
    ));
    verify(
        "ecjtu",
        &page,
        &strs(["有效课|真教师|真教室|1|2|9", "有效课|真教师|真教室|1|4|9"]),
    );
}

#[test]
fn ecjtu_semantic_html_text_and_final_line_without_trailing_break_are_preserved() {
    let page = ecjtu(&format!(
        "<tr><td>上午</td>{}<td><b>设计&amp;艺术</b><br/><span>张&amp;李@A&amp;B</span><br/>2 11,12</td></tr>",
        empty_cells(6)
    ));
    verify(
        "ecjtu",
        &page,
        &strs(["设计&艺术|张&李|A&B|7|11|2", "设计&艺术|张&李|A&B|7|12|2"]),
    );
}

#[test]
fn ecjtu_repeated_arrangements_union_overlapping_weeks_and_retain_different_teachers() {
    let page = ecjtu(&format!(
        "<tr><td>上午</td><td>材料<br>张@A<br>1-3 1,3<br>材料<br>张@A<br>3-5 1,3<br>材料<br>李@B<br>3 1,3<br></td>{}</tr>",
        empty_cells(6)
    ));
    let mut expected: Vec<String> = Vec::new();
    for week in 1..=5 {
        for node in [1, 3] {
            expected.push(format!("材料|张|A|1|{node}|{week}"));
        }
    }
    for node in [1, 3] {
        expected.push(format!("材料|李|B|1|{node}|3"));
    }
    verify("ecjtu", &page, &expected);
}

#[test]
fn ecjtu_malformed_row_width_and_nonempty_colspan_never_guess_a_weekday() {
    let source = ecjtu(&format!(
        "<tr><td>一</td><td colspan='2'>未知<br>张@A<br>1 1,2<br></td>\
         <td>明确<br>李@B<br>3 5,6<br></td>{}</tr>\
         <tr><td>二</td><td>短行<br>赵@C<br>8 7,8<br></td></tr>",
        empty_cells(4)
    ));
    verify(
        "ecjtu",
        &source,
        &strs(["明确|李|B|3|5|3", "明确|李|B|3|6|3"]),
    );
    verify("ecjtu", "<table><tr><td>普通页面</td></tr></table>", &[]);
}

/// JwOld19ExplicitBoundsTest: DHU 中文起始节 + 实际 rowspan。
#[test]
fn dhu_end_period_comes_from_chinese_start_plus_actual_rowspan() {
    let source = format!(
        "<table><tr><td>二十节</td><td rowspan='12'>课程甲 1-2周 甲老师 A101</td>{}</tr></table>",
        empty_cells(6)
    );
    let expected = vec![Course::new("课程甲", "A101", "甲老师", 1, 20, 31, 1, 2)];
    assert_eq!(expected, parser_for("dhu", &source).unwrap().courses);
    assert_eq!(expected, select_best(&source, Some("dhu")).0);
}

/// JwOld19ExplicitBoundsTest: ECJTU 显式第 31 节不是非法输入。
#[test]
fn ecjtu_explicit_period_thirty_one_is_not_invalid_input() {
    let source = format!(
        "<table class='table_border'><tr><td>上午</td><td>课程甲<br>甲老师@A101<br>1-2 31<br></td>{}</tr></table>",
        empty_cells(6)
    );
    let expected = vec![Course::new("课程甲", "A101", "甲老师", 1, 31, 31, 1, 2)];
    assert_eq!(expected, parser_for("ecjtu", &source).unwrap().courses);
    assert_eq!(expected, select_best(&source, Some("ecjtu")).0);
}

/// JwSixDeclaredProtocolRoutingTest: DHU 声明路由解析面(frame/entity 宿主层记档)。
#[test]
fn dhu_declared_frame_to_entity() {
    let html = format!(
        "<table>{}<tr><td>一节</td><td>纺织 1-2周 张 A</td>{}</tr></table>",
        header(),
        empty_cells(6)
    );
    let expected = vec![Course::new("纺织", "A", "张", 1, 1, 1, 1, 2)];
    assert_eq!(expected, parser_for("dhu", &html).unwrap().courses);
    assert_eq!(expected, select_best(&html, Some("dhu")).0);
    let unrelated =
        "[{\"courseName\":\"其他协议\",\"weekday\":1,\"beginSection\":1,\"weeks\":[1]}]";
    assert!(select_best(unrelated, Some("dhu")).0.is_empty());
}

/// JwSixDeclaredProtocolRoutingTest: ECJTU 声明路由解析面(frame/entity 宿主层记档)。
#[test]
fn ecjtu_declared_frame_to_entity() {
    let html = format!(
        "<table class='table_border'>{}<tr><td>上午</td><td>物理<br>李@B<br>3-4 1,2<br></td>{}</tr></table>",
        header(),
        empty_cells(6)
    );
    let expected = vec![Course::new("物理", "B", "李", 1, 1, 2, 3, 4)];
    assert_eq!(expected, parser_for("ecjtu", &html).unwrap().courses);
    assert_eq!(expected, select_best(&html, Some("ecjtu")).0);
    let unrelated =
        "[{\"courseName\":\"其他协议\",\"weekday\":1,\"beginSection\":1,\"weeks\":[1]}]";
    assert!(select_best(unrelated, Some("ecjtu")).0.is_empty());
}
