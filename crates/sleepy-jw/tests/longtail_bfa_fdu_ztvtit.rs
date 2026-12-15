//! jw-5 长尾小校 BfaFduZtvtit 组: JwBfaParser.kt(27 行)/JwFduParser.kt(144 行)/
//! JwZtvtitParser.kt(25 行)(b356e2349)直译回归。
//! 基线 JwBfaFduZtvtitOccurrenceTest.kt 7 例 + JwZtvtitExplicitPeriodTest.kt 3 例
//! + JwFduCrossRepositoryTest.kt 18 例逐字搬入。
//!   parseHtmlStatic 属宿主层不在本批接缝, parser_for/select_best 双锁;
//!   allCandidates 断言对位 candidate_types()(三键均不在 TYPE_PRIORITY)。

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

fn verify(ty: &str, html: &str, expected: &[String]) {
    let mut want = expected.to_vec();
    want.sort();
    assert_eq!(
        want,
        occurrences(&parser_for(ty, html).unwrap().courses),
        "parserFor {ty}"
    );
    assert_eq!(
        want,
        occurrences(&select_best(html, Some(ty)).0),
        "selectBest {ty}"
    );
    assert!(!candidate_types().contains(&ty), "allCandidates 不含 {ty}");
}

fn strs(items: impl IntoIterator<Item = &'static str>) -> Vec<String> {
    items.into_iter().map(str::to_string).collect()
}

fn tr(cells: &[&str]) -> String {
    format!(
        "<tr>{}</tr>",
        cells
            .iter()
            .map(|c| format!("<td>{c}</td>"))
            .collect::<String>()
    )
}

#[test]
fn five_existing_school_entries_use_their_declared_layouts_and_remain_unverified() {
    let schools =
        sleepy_jw::catalog::parse_schools_json(include_str!("../assets/schools.json")).unwrap();
    for (name, ty) in [
        ("北京电影学院", "bfa"),
        ("复旦大学个人数据中心", "fdu"),
        ("复旦大学个人数据中心 - 研究生", "fdu"),
        ("复旦大学 - 研究生", "fdu"),
        ("浙江交通职业技术学院", "ztvtit"),
    ] {
        let matches: Vec<_> = schools.iter().filter(|s| s.name == name).collect();
        assert_eq!(1, matches.len(), "{name}");
        assert_eq!(Some(ty.to_string()), matches[0].ty, "{name}");
        assert!(matches[0].is_unverified(), "{name}");
    }
}

#[test]
fn bfa_preserves_six_columns_disjoint_periods_and_each_week_fragment() {
    let html = format!(
        "<table id=\"studentRecordTable\"><tbody>{}{}</tbody></table>",
        tr(&[
            "电影&amp;声音",
            "李老师",
            "第1-5单周,第8-10双周",
            "7",
            "1-2,5-6",
            "-"
        ]),
        tr(&["电影&amp;声音", "王老师", "12周", "3", "9", "摄影棚"]),
    );
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3, 5, 8, 10] {
        for n in [1, 2, 5, 6] {
            expected.push(format!("电影&声音|李老师||7|{n}|{w}"));
        }
    }
    expected.push("电影&声音|王老师|摄影棚|3|9|12".into());
    verify("bfa", &html, &expected);
}

#[test]
fn bfa_invalid_nodes_and_weeks_never_fall_back_to_another_row() {
    let html = format!(
        "<table id=\"studentRecordTable\"><tbody>{}{}{}{}</tbody></table>",
        tr(&["坏周", "T", "1-4,待定", "1", "1-2", "A"]),
        tr(&["坏节", "T", "1-4周", "1", "-1-2", "A"]),
        tr(&["缺日", "T", "1-4周", "0", "1-2", "A"]),
        tr(&["好课", "T", "9周", "2", "3", "B"]),
    );
    verify("bfa", &html, &strs(["好课|T|B|2|3|9"]));
}

#[test]
fn fdu_continuation_rows_keep_their_course_and_independently_scheduled_room_weeks() {
    let html = format!(
        "<table class=\"table table-hover\"><tbody>{}{}{}</tbody></table>",
        tr(&["1", "课程甲", "A", "星期一 第1-2节", "第1,3,7周", "备注"]),
        tr(&["B", "星期日 第5-6节", "第8-10双周", "备注"]),
        tr(&["2", "课程乙", "C", "星期三 第9节", "第4周", "备注"]),
    );
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3, 7] {
        for n in 1..=2 {
            expected.push(format!("课程甲||A|1|{n}|{w}"));
        }
    }
    for w in [8, 10] {
        for n in 5..=6 {
            expected.push(format!("课程甲||B|7|{n}|{w}"));
        }
    }
    expected.push("课程乙||C|3|9|4".into());
    verify("fdu", &html, &expected);
}

#[test]
fn fdu_malformed_rows_do_not_reuse_weeks_or_leak_course_identity_across_tables() {
    let html = format!(
        "<table class=\"table table-hover\"><tbody>{}{}{}{}</tbody></table>\
         <table class=\"table table-hover\"><tbody>{}</tbody></table>",
        tr(&["孤行", "星期一 第1节", "1周", "备注"]),
        tr(&["1", "课程甲", "A", "星期一 第1节", "第1-3,未知周", "备注"]),
        tr(&["2", "", "B", "星期一 第1节", "1周", "备注"]),
        tr(&["C", "星期一 第1节", "1周", "备注"]),
        tr(&["D", "星期一 第1节", "1周", "备注"]),
    );
    assert!(select_best(&html, Some("fdu")).0.is_empty());
}

fn info(name: &str, room: &str, teacher: &str, weeks: &str) -> String {
    format!(
        "<div class=\"courseInfo\"><span>{name}</span><span class=\"place\">{room}</span>\
         <span class=\"teacher\">{teacher}</span><span class=\"WeekDetail\">{weeks}</span></div>"
    )
}

#[test]
fn ztvtit_english_weekday_attribute_and_lesson_are_independent_of_dom_position() {
    let html = format!(
        "<table class=\"scheduleTable table table-bordered table-hover\"><tr>\
         <td week=\"sun\" lesson=\"9\">{}{}</td>\
         <td week=\"mon\" lesson=\"3\">{}</td></tr></table>",
        info("课程甲", "A", "张老师", "第1-5(单周),第8-10(双周)"),
        info("课程乙", "B", "李老师", "第12周"),
        info("课程甲", "C", "王老师", "6,8周"),
    );
    let mut expected: Vec<String> = [1, 3, 5, 8, 10]
        .iter()
        .map(|w| format!("课程甲|张老师|A|7|9|{w}"))
        .collect();
    expected.push("课程乙|李老师|B|7|9|12".into());
    for w in [6, 8] {
        expected.push(format!("课程甲|王老师|C|1|3|{w}"));
    }
    verify("ztvtit", &html, &expected);
}

#[test]
fn ztvtit_invalid_attributes_and_missing_week_detail_do_not_invent_schedules() {
    let html = format!(
        "<table class=\"scheduleTable table table-bordered table-hover\"><tr>\
         <td week=\"bad\" lesson=\"1\">{}</td><td week=\"mon\" lesson=\"0\">{}</td>\
         <td week=\"mon\" lesson=\"1\">{}</td></tr></table>",
        info("坏日", "A", "T", "1周"),
        info("坏节", "A", "T", "1周"),
        info("缺周", "A", "T", "待定"),
    );
    assert!(select_best(&html, Some("ztvtit")).0.is_empty());
}

fn ztvtit_parse(node: &str) -> Vec<Course> {
    let html = format!(
        "<table class='scheduleTable'><tr week='fri'><td lesson='{node}'>\
         <div class='courseInfo'><span>专题</span><span class='place'>A101</span>\
         <span class='teacher'>王</span><span class='WeekDetail'>第1-3单周</span>\
         </div></td></tr></table>"
    );
    parser_for("ztvtit", &html).unwrap().courses
}

fn ztvtit_course(node: i32) -> Course {
    let mut c = Course::new("专题", "A101", "王", 5, node, node, 1, 3);
    c.course_type = 1;
    c
}

#[test]
fn explicit_high_lesson_preserves_course_fields() {
    assert_eq!(vec![ztvtit_course(35)], ztvtit_parse("35"));
}

#[test]
fn resource_boundary_remains_a_valid_explicit_lesson() {
    assert_eq!(vec![ztvtit_course(366)], ztvtit_parse("366"));
}

#[test]
fn invalid_lesson_cannot_become_a_default_course() {
    for node in ["0", "-1", "367", "2147483648", "待定", ""] {
        assert!(ztvtit_parse(node).is_empty(), "{node}");
    }
}
