//! JwHnustParserTest(6) + JwHnustOccurrenceTest(6)直译 + hnust-urp 九字段
//! oracle 三对。基线 b356e2349; oldQzType 默认 -1(现代协议不按可见性过滤)。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::parsers::hnust;
use sleepy_jw::registry::{parser_for, select_best};

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn html(name: &str) -> String {
    fixture(&format!("jw/hnust-urp/{name}.html"))
}

fn page(cells: &[&str]) -> String {
    let tds: String = cells.iter().map(|c| format!("<td>{c}</td>")).collect();
    format!("<table id='kbtable'><tr><td>节次</td>{tds}</tr></table>")
}

fn block(id: &str, text: &str, style: &str) -> String {
    format!("<div id='{id}' style='{style}'>{text}</div>")
}

fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out = Vec::new();
    for r in rows {
        for w in r.start_week..=r.end_week {
            if r.course_type == 0 || w % 2 == r.course_type % 2 {
                for n in r.start_node..=r.end_node {
                    out.push(format!(
                        "{}|{}|{}|{}|{n}|{w}",
                        r.name, r.teacher, r.room, r.day
                    ));
                }
            }
        }
    }
    out.sort();
    out
}

/// verify: selectBest(hnust) 展开断言 + 草稿 codec 往返(基线 JwImportDraftCodec)。
fn verify(source: &str, expected: Vec<String>) {
    let rows = select_best(source, Some("hnust")).0;
    let mut expected = expected;
    expected.sort();
    assert_eq!(expected, occurrences(&rows));
    let draft = JwImportDraftSnapshot {
        school: sleepy_jw::catalog::School::new("h", "湖南科技大学", "", Some("hnust")),
        courses: rows,
        ..Default::default()
    };
    assert_eq!(
        draft,
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&draft)).expect("草稿往返")
    );
}

fn assert_expected(name: &str, actual: &[Course]) {
    let raw = fixture(name);
    let root: serde_json::Value = serde_json::from_str(&raw).expect("expected.json");
    let list = if let Some(c) = root.get("courses") {
        c
    } else {
        &root
    };
    let expected = list.as_array().expect("courses array");
    assert_eq!(expected.len(), actual.len(), "{name} 课程数");
    for (i, e) in expected.iter().enumerate() {
        let a = &actual[i];
        let s = |k: &str| e.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let n = |k: &str| e.get(k).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        assert_eq!(s("name"), a.name, "{name}[{i}].name");
        assert_eq!(n("day"), a.day, "{name}[{i}].day");
        assert_eq!(n("startNode"), a.start_node, "{name}[{i}].startNode");
        assert_eq!(n("endNode"), a.end_node, "{name}[{i}].endNode");
        assert_eq!(n("startWeek"), a.start_week, "{name}[{i}].startWeek");
        assert_eq!(n("endWeek"), a.end_week, "{name}[{i}].endWeek");
        assert_eq!(n("type"), a.course_type, "{name}[{i}].type");
        assert_eq!(s("teacher"), a.teacher, "{name}[{i}].teacher");
        assert_eq!(s("room"), a.room, "{name}[{i}].room");
    }
}

// ══ JwHnustParserTest ══

#[test]
fn hnust_kbtable_hidden_div_six_courses() {
    let courses = hnust::generate(&html("hnust_kbtable_hidden_div"), 0);
    assert_eq!(6, courses.len());
    let math = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("高等数学");
    assert_eq!(1, math.day);
    assert_eq!((1, 2), (math.start_node, math.end_node));
    assert_eq!((1, 16), (math.start_week, math.end_week));
    assert_eq!(0, math.course_type);
    assert_eq!("张老师", math.teacher);
    assert_eq!("主楼A101", math.room);
    let mut eng: Vec<&Course> = courses.iter().filter(|c| c.name == "大学英语").collect();
    eng.sort_by_key(|c| c.start_week);
    assert_eq!(2, eng.len());
    assert_eq!(2, eng[0].day);
    assert_eq!((3, 4), (eng[0].start_node, eng[0].end_node));
    assert_eq!((2, 15), (eng[0].start_week, eng[0].end_week));
    assert_eq!((17, 17), (eng[1].start_week, eng[1].end_week));
    assert_eq!(
        5,
        courses
            .iter()
            .find(|c| c.name == "线性代数")
            .expect("线性代数")
            .start_node
    );
    let cs = courses
        .iter()
        .find(|c| c.name == "计算机基础")
        .expect("计算机基础");
    assert_eq!(9, cs.start_node);
    assert_eq!(10, cs.end_node);
    assert_eq!(5, cs.day);
    assert_eq!((5, 12), (cs.start_week, cs.end_week));
}

#[test]
fn hnust_empty_kbtable_returns_empty() {
    assert_eq!(0, hnust::generate(&html("hnust_empty_kbtable"), 0).len());
}

#[test]
fn hnust_login_page_no_kbtable_empty_no_throw() {
    assert_eq!(0, hnust::generate(&html("hnust_login_page"), 0).len());
}

#[test]
fn hnust_style_both_spellings_recognized() {
    let with_space = "<html><body><table id=\"kbtable\"><tr>\n<td>节次</td><td><div id=\"1-1\" style=\"display: none;\">课A<br>王老师<br>1-10周<br>教室X</div></td>\n<td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td>\n</tr></table></body></html>";
    let no_space = with_space.replace("display: none;", "display:none;");
    let c1 = hnust::generate(with_space, 0);
    let c2 = hnust::generate(&no_space, 0);
    assert_eq!(1, c1.len(), "带空格写法应命中");
    assert_eq!(1, c2.len(), "无空格写法应命中");
    assert_eq!("课A", c1[0].name);
    assert_eq!((1, 2), (c1[0].start_node, c1[0].end_node));
    assert_eq!(1, c1[0].day);
    assert_eq!((1, 10), (c1[0].start_week, c1[0].end_week));
}

#[test]
fn hnust_old_qz_type_1_reverse_filter() {
    let src = "<html><body><table id=\"kbtable\"><tr>\n<td>节次</td><td><div id=\"1-1\">课B<br>李老师<br>1-8周<br>教室Y</div></td>\n<td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td><td>&nbsp;</td>\n</tr></table></body></html>";
    let courses = hnust::generate(src, 1);
    assert_eq!(1, courses.len());
    assert_eq!("课B", courses[0].name);
    assert_eq!(0, hnust::generate(src, 0).len());
}

#[test]
fn hnust_default_modern_reads_visible_courses() {
    let plain = "<html><body><table id=\"kbtable\"><tr><td>节次</td><td><div id=\"1-1\">课C<br>师<br>1-2周<br>房</div></td></tr></table></body></html>";
    assert_eq!(1, hnust::generate(plain, -1).len());
    assert_eq!(1, hnust::generate(plain, 1).len());
}

// ══ JwHnustOccurrenceTest ══

#[test]
fn same_div_independent_course_names_teachers_rooms_week_sets() {
    let source = page(&[&block(
        "2-1",
        "课程甲<br>张<br>1-2周<br>A<br>课程乙<br>李<br>7周,9周<br>B",
        "display:none;",
    )]);
    let mut expected = Vec::new();
    for n in [3, 4] {
        for w in [1, 2] {
            expected.push(format!("课程甲|张|A|1|{n}|{w}"));
        }
        for w in [7, 9] {
            expected.push(format!("课程乙|李|B|1|{n}|{w}"));
        }
    }
    verify(&source, expected);
}

#[test]
fn modern_hnust_does_not_discard_visible_or_duplicate_hidden_copy() {
    let content = "课程甲<br>张<br>1-2周<br>A";
    let source = page(&[&format!(
        "{}{}",
        block("1-1", content, ""),
        block("1-2", content, "display:none;")
    )]);
    let mut expected = Vec::new();
    for w in [1, 2] {
        for n in [1, 2] {
            expected.push(format!("课程甲|张|A|1|{n}|{w}"));
        }
    }
    verify(&page(&[&block("1-1", content, "")]), expected.clone());
    verify(&source, expected);
    assert_eq!(1, hnust::generate(&source, 0).len());
    assert_eq!(1, hnust::generate(&source, 1).len());
}

#[test]
fn unknown_signed_fractional_weeks_and_period_ids_never_manufacture() {
    let source = page(&[&format!(
        "{}{}{}{}",
        block(
            "1-1",
            "负周<br>张<br>-1-4周<br>A<br>坏周<br>李<br>1.5周<br>B<br>有效课<br>王<br>7周<br>C",
            "display:none;"
        ),
        block("0-1", "零节<br>张<br>1周<br>A", "display:none;"),
        block("x2-1", "坏节<br>张<br>1周<br>A", "display:none;"),
        block("2147483647-1", "溢出<br>张<br>1周<br>A", "display:none;")
    )]);
    verify(
        &source,
        vec![
            "有效课|王|C|1|1|7".to_string(),
            "有效课|王|C|1|2|7".to_string(),
        ],
    );
}

#[test]
fn parity_and_whitespace_remain_local_to_one_arrangement() {
    let source = page(&[
        "",
        &block(
            "5-2",
            "课程甲<br/>张<br/>1-5单周,8-10双周<br/>A<br/>课程乙<br/>李<br/>12周<br/>B",
            "",
        ),
    ]);
    let mut expected = Vec::new();
    for n in [9, 10] {
        for w in [1, 3, 5, 8, 10] {
            expected.push(format!("课程甲|张|A|2|{n}|{w}"));
        }
        expected.push(format!("课程乙|李|B|2|{n}|12"));
    }
    verify(&source, expected);
}

#[test]
fn per_block_metadata_does_not_set_name_offset_for_later_courses() {
    let source = page(&[&block(
        "1-1",
        "课程甲<br>一班<br>张<br>1周<br>A<br>课程乙<br>李<br>2周<br>B",
        "",
    )]);
    let mut expected = Vec::new();
    for n in [1, 2] {
        expected.push(format!("课程甲|张|A|1|{n}|1"));
        expected.push(format!("课程乙|李|B|1|{n}|2"));
    }
    verify(&source, expected);
}

#[test]
fn course_in_label_column_or_eighth_weekday_not_clamped() {
    let content = block("1-1", "错误位置<br>张<br>1周<br>A", "display:none;");
    let source = format!(
        "<table id='kbtable'><tr><td>{content}</td>{}<td>{content}</td></tr></table>",
        "<td></td>".repeat(7)
    );
    verify(&source, Vec::new());
}

// ══ oracle + confidence/features + registry ══

#[test]
fn hnust_oracle_subset() {
    for name in [
        "hnust_kbtable_hidden_div",
        "hnust_empty_kbtable",
        "hnust_login_page",
    ] {
        let html = fixture(&format!("jw_fixtures/hnust-urp/{name}.html"));
        let courses = hnust::generate(&html, -1);
        assert_expected(
            &format!("jw_fixtures/hnust-urp/{name}.expected.json"),
            &courses,
        );
    }
}

#[test]
fn confidence_three_tiers_and_features() {
    let full = html("hnust_kbtable_hidden_div");
    assert_eq!(100, hnust::confidence(&full));
    assert_eq!(0, hnust::confidence(&html("hnust_login_page")));
    let only_style = "<table id='kbtable'><tr><td style='color:red'>x</td></tr></table>";
    assert_eq!(80, hnust::confidence(only_style));
    let bare = "<table id='kbtable'><tr><td>x</td></tr></table>";
    assert_eq!(60, hnust::confidence(bare));
    let feats = hnust::matched_features(&full);
    assert!(feats.contains(&"id=kbtable".to_string()));
    assert!(feats.contains(&"div[style=display:none]".to_string()));
    assert!(feats.contains(&"div id=N-M".to_string()));
}

#[test]
fn registry_hnust_wired_with_diag_suffix() {
    let full = html("hnust_kbtable_hidden_div");
    let out = parser_for("hnust", &full).unwrap();
    assert_eq!(6, out.courses.len());
    let (_, attempts) = select_best(&full, Some("hnust"));
    let a = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("hnust"))
        .expect("attempt");
    assert_eq!("JwHnustParser(oldQzType=-1)", a.parser_name);
}
