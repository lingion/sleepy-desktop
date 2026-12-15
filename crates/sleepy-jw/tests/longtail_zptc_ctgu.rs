//! jw-5 长尾小校 ZptcCtgu 组: JwZptcParser.kt(48 行)/JwCtguParser.kt(91 行)
//! (b356e2349)直译回归。
//! 基线 JwZptcOccurrenceTest.kt 5 例 + JwCtguOccurrenceTest.kt 21 例逐字搬入;
//! JwSixDeclaredProtocolRoutingTest.kt 的 ZPTC/CTGU 两例解析面与 catalog 例随组
//! (frame/parseHtmlStatic/toCourseEntities 宿主层记档, parser_for/select_best 双锁)。
//! allCandidates 断言对位 candidate_types()(两键均不在 TYPE_PRIORITY)。

use sleepy_jw::course::Course;
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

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

fn zptc_course(
    id: &str,
    name: &str,
    parity: &str,
    nodes: &str,
    weeks: &str,
    teacher: &str,
    room: &str,
) -> String {
    format!("<div class='pbtd' id='{id}'>{name}/{parity}/第{nodes}节[教学班][{weeks}]【{teacher}】【{room}】</div>")
}

fn zptc_table(body: &str, headers: &[&str]) -> String {
    format!(
        "<table id='kb'><tr>{}</tr><tr><td>说明列</td><td>{body}</td></tr></table>",
        headers
            .iter()
            .map(|h| format!("<th>{h}</th>"))
            .collect::<String>(),
    )
}

const ZPTC_HEADERS: [&str; 4] = ["时间", "周日", "周二", "周一"];

// 基线: header day and two period span preserve each course and reset weekly parity。
#[test]
fn zptc_header_day_and_two_period_span_preserve_each_course_and_reset_weekly_parity() {
    let html = zptc_table(
        &format!(
            "{}{}{}",
            zptc_course("x1_1", "奇数课", "单周", "3-4", "1-7", "张老师", "A101"),
            zptc_course("x2_1", "每周课", "每周", "5-6", "2-4", "李老师", "B202"),
            zptc_course("x3_1", "偶数课", "双周", "9-10", "1-6", "王老师", "C303"),
        ),
        &ZPTC_HEADERS,
    );
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3, 5, 7] {
        for n in [3, 4] {
            expected.push(format!("奇数课|张老师|A101|7|{n}|{w}"));
        }
    }
    for w in [2, 3, 4] {
        for n in [5, 6] {
            expected.push(format!("每周课|李老师|B202|2|{n}|{w}"));
        }
    }
    for w in [2, 4, 6] {
        for n in [9, 10] {
            expected.push(format!("偶数课|王老师|C303|1|{n}|{w}"));
        }
    }
    verify("zptc", &html, &expected);
}

// 基线: explicit sparse weeks and overlapping duplicate records do not fill holes。
#[test]
fn zptc_explicit_sparse_weeks_and_overlapping_duplicate_records_do_not_fill_holes() {
    let a = zptc_course(
        "x1_1",
        "网络&amp;协议",
        "每周",
        "1-2",
        "1,3,7-8",
        "张&amp;李",
        "A&amp;B",
    );
    let html = zptc_table(
        &format!(
            "{a}{a}{}",
            zptc_course(
                "x1_2",
                "网络&amp;协议",
                "每周",
                "1-2",
                "7-9",
                "张&amp;李",
                "A&amp;B"
            )
        ),
        &ZPTC_HEADERS,
    );
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3, 7, 8, 9] {
        for n in [1, 2] {
            expected.push(format!("网络&协议|张&李|A&B|7|{n}|{w}"));
        }
    }
    verify("zptc", &html, &expected);
}

// 基线: invalid id label header node week or parity does not invent an arrangement。
#[test]
fn zptc_invalid_id_label_header_node_week_or_parity_does_not_invent_an_arrangement() {
    let mut invalid = String::new();
    for (id, name, parity, nodes, weeks, teacher, room) in [
        ("x0_1", "标签课", "每周", "1-2", "1-4", "张老师", "A101"),
        ("x8_1", "越界日", "每周", "1-2", "1-4", "张老师", "A101"),
        ("x1.5_1", "小数日", "每周", "1-2", "1-4", "张老师", "A101"),
        ("x-1_1", "负日", "每周", "1-2", "1-4", "张老师", "A101"),
        ("x1_1", "未知单双周", "待定", "1-2", "1-4", "张老师", "A101"),
        ("x1_1", "零节", "每周", "0-1", "1-4", "张老师", "A101"),
        ("x1_1", "小数节", "每周", "1.5-2", "1-4", "张老师", "A101"),
        ("x1_1", "倒序节", "每周", "4-3", "1-4", "张老师", "A101"),
        ("x1_1", "跨度不符", "每周", "1-4", "1-4", "张老师", "A101"),
        ("x1_1", "坏周", "每周", "1-2", "1-4,待定", "张老师", "A101"),
        ("x1_1", "负周", "每周", "1-2", "-1-4", "张老师", "A101"),
        ("x1_1", "小数周", "每周", "1-2", "1.5-4", "张老师", "A101"),
        ("x1_1", "好课", "每周", "3-4", "9", "", ""),
    ] {
        invalid.push_str(&zptc_course(id, name, parity, nodes, weeks, teacher, room));
    }
    verify(
        "zptc",
        &zptc_table(&invalid, &ZPTC_HEADERS),
        &["好课|||7|3|9".to_string(), "好课|||7|4|9".to_string()],
    );
}

// 基线: headers belong to their own table and unrelated pbtd is ignored。
#[test]
fn zptc_headers_belong_to_their_own_table_and_unrelated_pbtd_is_ignored() {
    let html = format!(
        "{}{}{}",
        zptc_course("x1_1", "表外课", "每周", "1-2", "1-2", "张老师", "A101"),
        zptc_table(
            &zptc_course("x1_1", "周日课", "每周", "1-2", "5", "张老师", "A101"),
            &ZPTC_HEADERS
        ),
        zptc_table(
            &zptc_course("x1_1", "周三课", "每周", "7-8", "6", "张老师", "A101"),
            &["时间", "周三"]
        ),
    );
    verify(
        "zptc",
        &html,
        &[
            "周三课|张老师|A101|3|7|6".to_string(),
            "周三课|张老师|A101|3|8|6".to_string(),
            "周日课|张老师|A101|7|1|5".to_string(),
            "周日课|张老师|A101|7|2|5".to_string(),
        ],
    );
}

// 基线: teacher room metadata can precede the independent square bracket week fields。
#[test]
fn zptc_teacher_room_metadata_can_precede_the_independent_square_bracket_week_fields() {
    let html = zptc_table(
        "<div class='pbtd' id='x1_1'>课程甲/每周/第5-6节【张老师】【B202】[教学班][7-8]</div>",
        &ZPTC_HEADERS,
    );
    let mut expected: Vec<String> = Vec::new();
    for w in [7, 8] {
        for n in [5, 6] {
            expected.push(format!("课程甲|张老师|B202|7|{n}|{w}"));
        }
    }
    verify("zptc", &html, &expected);
}

fn ctgu_block(
    name: &str,
    room: &str,
    weeks: &str,
    parity: &str,
    teacher: &str,
    separator: &str,
) -> String {
    [name, room, weeks, parity, teacher].join(separator)
}

fn ctgu_row(cells: &[&str]) -> String {
    format!(
        "<tr>{}</tr>",
        cells
            .iter()
            .map(|c| format!("<td>{c}</td>"))
            .collect::<String>()
    )
}

fn ctgu_table(body: &str) -> String {
    format!(
        "<table id='ctl00_MainContentPlaceHolder_GridScore'>\
         <tr><th>节次</th><th>周一</th><th>周二</th><th>周三</th><th>周四</th><th>周五</th><th>周六</th><th>周日</th></tr>\
         {body}</table>"
    )
}

// 基线: row offset label column and every parity produce full expected arrangements。
#[test]
fn ctgu_row_offset_label_column_and_every_parity_produce_full_expected_arrangements() {
    let html = ctgu_table(&format!(
        "{}{}",
        ctgu_row(&[
            &ctgu_block("标签假课", "L", "第1-3周", "每周", "假老师", "<br>"),
            &ctgu_block(
                "单周课程(班级一)",
                "A101",
                "第1-7周",
                "单周",
                "张老师",
                "<br>"
            ),
            "",
            "",
            "",
            "",
            "",
            &ctgu_block(
                "双周课程(班级二)",
                "B202",
                "第1-8周",
                "双周",
                "李老师",
                "<br>"
            ),
        ]),
        ctgu_row(&[
            "第三四节",
            "",
            "",
            &ctgu_block("每周课程", "C303", "第9-10周", "每周", "王老师", "<br>")
        ]),
    ));
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3, 5, 7] {
        for n in [1, 2] {
            expected.push(format!("单周课程|张老师|A101|1|{n}|{w}"));
        }
    }
    for w in [2, 4, 6, 8] {
        for n in [1, 2] {
            expected.push(format!("双周课程|李老师|B202|7|{n}|{w}"));
        }
    }
    for w in [9, 10] {
        for n in [3, 4] {
            expected.push(format!("每周课程|王老师|C303|3|{n}|{w}"));
        }
    }
    verify("ctgu", &html, &expected);
}

// 基线: same cell courses preserve sparse weeks room and teacher separately。
#[test]
fn ctgu_same_cell_courses_preserve_sparse_weeks_room_and_teacher_separately() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        &format!(
            "<div>{}</div><div>{}</div>",
            ctgu_block("课程甲", "A", "第1,3,7-9周", "单周", "张老师", "<br>"),
            ctgu_block("课程乙", "B", "第2,8周", "每周", "李老师", "&nbsp;"),
        ),
    ]));
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3, 7, 9] {
        for n in [1, 2] {
            expected.push(format!("课程甲|张老师|A|1|{n}|{w}"));
        }
    }
    for w in [2, 8] {
        for n in [1, 2] {
            expected.push(format!("课程乙|李老师|B|1|{n}|{w}"));
        }
    }
    verify("ctgu", &html, &expected);
}

// 基线: flat repeated records decode markup and keep empty teacher or room positions。
#[test]
fn ctgu_flat_repeated_records_decode_markup_and_keep_empty_teacher_or_room_positions() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        &format!(
            "{}<br>{}",
            ctgu_block(
                "<span>网络&amp;协议</span>(A)",
                "",
                "第1-2周",
                "每周",
                "张&amp;李",
                "<BR />"
            ),
            ctgu_block("课程乙", "实验室", "第4周", "", "", "<br>"),
        ),
    ]));
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 2] {
        for n in [1, 2] {
            expected.push(format!("网络&协议|张&李||1|{n}|{w}"));
        }
    }
    expected.push("课程乙||实验室|1|1|4".into());
    expected.push("课程乙||实验室|1|2|4".into());
    verify("ctgu", &html, &expected);
}

// 基线: malformed coordinates and week tokens are rejected without contaminating later course。
#[test]
fn ctgu_malformed_coordinates_and_week_tokens_are_rejected_without_contaminating_later_course() {
    let mut invalid = String::new();
    for weeks in [
        "第0-3周",
        "第-1-3周",
        "第1.5-3周",
        "第5-2周",
        "第1-3,待定周",
    ] {
        invalid.push_str(&format!(
            "<div>{}</div>",
            ctgu_block("坏周", "A", weeks, "每周", "T", "<br>")
        ));
    }
    invalid.push_str(&format!(
        "<div>{}</div>",
        ctgu_block("坏单双", "A", "第1-3周", "待定", "T", "<br>")
    ));
    invalid.push_str(&format!(
        "<div>{}</div>",
        ctgu_block("冲突单双", "A", "第1-3周", "单双周", "T", "<br>")
    ));
    invalid.push_str(&format!(
        "<div>{}</div>",
        ctgu_block("好课", "B", "第6周", "双周", "老师", "<br>")
    ));
    let html = ctgu_table(&ctgu_row(&[
        "节次",
        &invalid,
        "",
        "",
        "",
        "",
        "",
        "",
        &ctgu_block("第八天", "A", "第1周", "每周", "T", "<br>"),
    ]));
    verify(
        "ctgu",
        &html,
        &[
            "好课|老师|B|1|1|6".to_string(),
            "好课|老师|B|1|2|6".to_string(),
        ],
    );
}

// 基线: duplicate and overlapping week records represent each physical occurrence once。
#[test]
fn ctgu_duplicate_and_overlapping_week_records_represent_each_physical_occurrence_once() {
    let a = format!(
        "<div>{}</div>",
        ctgu_block("课程甲", "A", "第1-5周", "单周", "张老师", "<br>")
    );
    let b = format!(
        "<div>{}</div>",
        ctgu_block("课程甲", "A", "第5-7周", "单周", "张老师", "<br>")
    );
    let html = ctgu_table(&ctgu_row(&["第一二节", &format!("{a}{a}{b}")]));
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3, 5, 7] {
        for n in [1, 2] {
            expected.push(format!("课程甲|张老师|A|1|{n}|{w}"));
        }
    }
    verify("ctgu", &html, &expected);
}

// 基线: missing header or wrong table never supplies negative or guessed nodes。
#[test]
fn ctgu_missing_header_or_wrong_table_never_supplies_negative_or_guessed_nodes() {
    let data = ctgu_row(&[
        "节次",
        &ctgu_block("不应导入", "A", "第1周", "每周", "T", "<br>"),
    ]);
    assert!(parser_for("ctgu", &format!("<table>{data}</table>"))
        .unwrap()
        .courses
        .is_empty());
    assert!(parser_for(
        "ctgu",
        &format!("<table id='ctl00_MainContentPlaceHolder_GridScore'>{data}</table>")
    )
    .unwrap()
    .courses
    .is_empty());
}

// 基线: teacher remains the final field when a course has extra explanatory metadata。
#[test]
fn ctgu_teacher_remains_the_final_field_when_a_course_has_extra_explanatory_metadata() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        "课程甲(班级)<br>A101<br>第2-4周<br>双周<br>必修课说明<br>张老师",
    ]));
    let mut expected: Vec<String> = Vec::new();
    for w in [2, 4] {
        for n in [1, 2] {
            expected.push(format!("课程甲|张老师|A101|1|{n}|{w}"));
        }
    }
    verify("ctgu", &html, &expected);
}

// 基线: nested wrapper does not concatenate separate course containers。
#[test]
fn ctgu_nested_wrapper_does_not_concatenate_separate_course_containers() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        &format!(
            "<div class='wrapper'><div>{}</div><div>{}</div></div>",
            ctgu_block("课程甲", "A", "第3周", "单周", "张老师", "<br>"),
            ctgu_block("课程乙", "B", "第6周", "双周", "李老师", "<br>"),
        ),
    ]));
    verify(
        "ctgu",
        &html,
        &[
            "课程乙|李老师|B|1|1|6".to_string(),
            "课程乙|李老师|B|1|2|6".to_string(),
            "课程甲|张老师|A|1|1|3".to_string(),
            "课程甲|张老师|A|1|2|3".to_string(),
        ],
    );
}

// 基线: merged weekday cells are rejected instead of shifting the following course。
#[test]
fn ctgu_merged_weekday_cells_are_rejected_instead_of_shifting_the_following_course() {
    let html = ctgu_table(&format!(
        "<tr><td>第一二节</td><td colspan='2'></td><td>{}</td></tr>",
        ctgu_block("不能猜星期", "A", "第1周", "每周", "T", "<br>"),
    ));
    verify("ctgu", &html, &[]);
}

// 基线: rowspanned labels are rejected instead of shifting later row weekdays。
#[test]
fn ctgu_rowspanned_labels_are_rejected_instead_of_shifting_later_row_weekdays() {
    let html = ctgu_table(&format!(
        "<tr><td rowspan='2'>说明</td><td>{}</td></tr>{}",
        ctgu_block("不能猜坐标", "A", "第1周", "每周", "T", "<br>"),
        ctgu_row(&[
            &ctgu_block("不能漏周一", "A", "第1周", "每周", "T", "<br>"),
            &ctgu_block("不能猜周二", "B", "第1周", "每周", "T", "<br>"),
        ]),
    ));
    verify("ctgu", &html, &[]);
}
// 基线: invalid weeks in a flat second record never donate its teacher to the first。
#[test]
fn ctgu_invalid_weeks_in_a_flat_second_record_never_donate_its_teacher_to_the_first() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        &format!(
            "{}<br>{}",
            ctgu_block("首课", "A", "第3周", "每周", "张老师", "<br>"),
            ctgu_block("坏周课", "B", "第1-3,待定周", "每周", "李老师", "<br>"),
        ),
    ]));
    verify(
        "ctgu",
        &html,
        &[
            "首课|张老师|A|1|1|3".to_string(),
            "首课|张老师|A|1|2|3".to_string(),
        ],
    );
}

// 基线: ten fields with one course keep explanatory metadata and the final teacher。
#[test]
fn ctgu_ten_fields_with_one_course_keep_explanatory_metadata_and_the_final_teacher() {
    let cell = [
        "课程甲",
        "A101",
        "第2-4周",
        "双周",
        "必修",
        "教学班一",
        "学分三",
        "说明甲",
        "说明乙",
        "张老师",
    ]
    .join("<br>");
    let html = ctgu_table(&ctgu_row(&["第一二节", &cell]));
    let mut expected: Vec<String> = Vec::new();
    for w in [2, 4] {
        for n in [1, 2] {
            expected.push(format!("课程甲|张老师|A101|1|{n}|{w}"));
        }
    }
    verify("ctgu", &html, &expected);
}

// 基线: empty final teacher after explanatory metadata remains empty。
#[test]
fn ctgu_empty_final_teacher_after_explanatory_metadata_remains_empty() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        "课程甲<br>A101<br>第3周<br>每周<br>仅备注<br>",
    ]));
    verify(
        "ctgu",
        &html,
        &[
            "课程甲||A101|1|1|3".to_string(),
            "课程甲||A101|1|2|3".to_string(),
        ],
    );
}

// 基线: multiple flat courses can have their own extra metadata without changing teachers。
#[test]
fn ctgu_multiple_flat_courses_can_have_their_own_extra_metadata_without_changing_teachers() {
    let first = "课程甲<br>A<br>第3周<br>每周<br>甲的说明<br>张老师";
    let second = "课程乙<br>B<br>第6周<br>双周<br>乙的说明<br>李老师";
    let html = ctgu_table(&ctgu_row(&["第一二节", &format!("{first}<br>{second}")]));
    verify(
        "ctgu",
        &html,
        &[
            "课程乙|李老师|B|1|1|6".to_string(),
            "课程乙|李老师|B|1|2|6".to_string(),
            "课程甲|张老师|A|1|1|3".to_string(),
            "课程甲|张老师|A|1|2|3".to_string(),
        ],
    );
}

// 基线: invalid parity in later flat course does not donate its teacher to earlier course。
#[test]
fn ctgu_invalid_parity_in_later_flat_course_does_not_donate_its_teacher_to_earlier_course() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        &format!(
            "{}<br>{}",
            ctgu_block("首课", "A", "第3周", "每周", "张老师", "<br>"),
            ctgu_block("坏单双课", "B", "第6周", "待定", "李老师", "<br>"),
        ),
    ]));
    verify(
        "ctgu",
        &html,
        &[
            "首课|张老师|A|1|1|3".to_string(),
            "首课|张老师|A|1|2|3".to_string(),
        ],
    );
}

// 基线: mixed flat and nested course structure is rejected instead of concatenated。
#[test]
fn ctgu_mixed_flat_and_nested_course_structure_is_rejected_instead_of_concatenated() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        &format!(
            "{}<div>{}</div>",
            ctgu_block("首课", "A", "第3周", "每周", "张老师", "<br>"),
            ctgu_block("后课", "B", "第6周", "每周", "李老师", "<br>"),
        ),
    ]));
    verify("ctgu", &html, &[]);
}

// 基线: wrapper labels are not absorbed into course names。
#[test]
fn ctgu_wrapper_labels_are_not_absorbed_into_course_names() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        &format!(
            "<div><span>提示</span><div>{}</div></div>",
            ctgu_block("首课", "A", "第3周", "每周", "张老师", "<br>"),
        ),
    ]));
    verify("ctgu", &html, &[]);
}

// 基线: data header cell does not shift following weekday。
#[test]
fn ctgu_data_header_cell_does_not_shift_following_weekday() {
    let html = ctgu_table(&format!(
        "<tr><th>第一二节</th><td>{}</td><td>{}</td></tr>",
        ctgu_block("周一课", "A", "第3周", "每周", "张老师", "<br>"),
        ctgu_block("周二课", "B", "第6周", "双周", "李老师", "<br>"),
    ));
    verify("ctgu", &html, &[]);
}

// 基线: trailing separator is preserved as the explicit empty teacher。
#[test]
fn ctgu_trailing_separator_is_preserved_as_the_explicit_empty_teacher() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        &format!(
            "{}<br>",
            ctgu_block("首课", "A", "第3周", "每周", "老师形文字", "<br>")
        ),
    ]));
    verify(
        "ctgu",
        &html,
        &["首课||A|1|1|3".to_string(), "首课||A|1|2|3".to_string()],
    );
}

// 基线: blank separators between flat records cannot create partial course names。
#[test]
fn ctgu_blank_separators_between_flat_records_cannot_create_partial_course_names() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        &format!(
            "{}<br><br>{}",
            ctgu_block("首课", "A", "第3周", "每周", "张老师", "<br>"),
            ctgu_block("后课", "B", "第6周", "每周", "李老师", "<br>"),
        ),
    ]));
    verify("ctgu", &html, &[]);
}

// 基线: opaque second week field is rejected when its record boundary is ambiguous。
#[test]
fn ctgu_opaque_second_week_field_is_rejected_when_its_record_boundary_is_ambiguous() {
    let html = ctgu_table(&ctgu_row(&[
        "第一二节",
        &format!(
            "{}<br>{}",
            ctgu_block("首课", "A", "第3周", "每周", "张老师", "<br>"),
            ctgu_block("后课", "B", "opaque", "每周", "李老师", "<br>"),
        ),
    ]));
    verify("ctgu", &html, &[]);
}

// 基线 SixDeclared: ZPTC declared frame to entity(解析面, 宿主层腿记档)。
#[test]
fn zptc_declared_route_preserves_full_field_course() {
    let html = "<table id='kb'><tr><th>时间</th><th>周日</th></tr><tr><td></td><td>\
        <div class='pbtd' id='x1_1'>网络/每周/第1-2节[教学班][3-4]【张】【A】</div></td></tr></table>";
    let expected = Course::new("网络", "A", "张", 7, 1, 2, 3, 4);
    assert_eq!(
        vec![expected.clone()],
        parser_for("zptc", html).unwrap().courses
    );
    assert_eq!(vec![expected], select_best(html, Some("zptc")).0);
    let unrelated =
        "[{\"courseName\":\"其他协议\",\"weekday\":1,\"beginSection\":1,\"weeks\":[1]}]";
    assert!(select_best(unrelated, Some("zptc")).0.is_empty());
}

// 基线 SixDeclared: CTGU declared frame to entity(解析面)。
#[test]
fn ctgu_declared_route_preserves_full_field_course() {
    let html =
        "<table id='ctl00_MainContentPlaceHolder_GridScore'><tr><th>节次</th><th>周一</th></tr>\
        <tr><td>一二节</td><td>水利<br>A<br>第3-4周<br>每周<br>张</td></tr></table>";
    let expected = Course::new("水利", "A", "张", 1, 1, 2, 3, 4);
    assert_eq!(
        vec![expected.clone()],
        parser_for("ctgu", html).unwrap().courses
    );
    assert_eq!(vec![expected], select_best(html, Some("ctgu")).0);
    let unrelated =
        "[{\"courseName\":\"其他协议\",\"weekday\":1,\"beginSection\":1,\"weeks\":[1]}]";
    assert!(select_best(unrelated, Some("ctgu")).0.is_empty());
}

// 基线 SixDeclared: dedicated declarations preserve independently established school routes。
#[test]
fn dedicated_declarations_preserve_independently_established_school_routes() {
    let schools =
        sleepy_jw::catalog::parse_schools_json(include_str!("../assets/schools.json")).unwrap();
    let graduate: Vec<_> = schools
        .iter()
        .filter(|s| s.name == "广州大学 - 研究生")
        .collect();
    assert_eq!(1, graduate.len());
    assert_eq!(Some("gzhuyjs"), graduate[0].ty.as_deref());
    assert!(graduate[0].is_unverified());
    assert!(!graduate[0].enable_fetch);
    for (name, ty) in [
        ("成都理工大学", "qz"),
        ("东华大学", "wisedu"),
        ("三峡大学", "wisedu"),
        ("华东交通大学", "sg_asset"),
    ] {
        let hits: Vec<_> = schools.iter().filter(|s| s.name == name).collect();
        assert_eq!(1, hits.len(), "{name}");
        assert_eq!(Some(ty), hits[0].ty.as_deref(), "{name}");
    }
    let zptc: Vec<_> = schools
        .iter()
        .filter(|s| s.name == "浙江邮电职业技术学院")
        .collect();
    assert_eq!(1, zptc.len());
    assert_eq!(Some("zptc"), zptc[0].ty.as_deref());
    assert_eq!("https://www.zptc.cn", zptc[0].url);
    assert!(zptc[0].is_unverified());
    assert!(!zptc[0].enable_fetch);
    // 2026-12-02: 无入口 URL 行已从目录剪除; 脱敏 URL 学校必须缺席或不可导入。
    let redacted = schools.iter().find(|s| s.name == "三峡电力职业学院");
    assert!(redacted.is_none() || redacted.unwrap().url.is_empty());
    assert!(redacted.is_none() || !redacted.unwrap().can_import());
}
