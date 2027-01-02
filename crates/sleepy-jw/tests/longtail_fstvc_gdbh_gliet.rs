//! jw-5 长尾小校 FstvcGdbhGliet 组: JwFstvcParser.kt(26 行)/JwGdbhParser.kt(25 行)/
//! JwGlietParser.kt(42 行)(b356e2349)直译回归。
//! 基线 JwFstvcGdbhGlietOccurrenceTest.kt 8 例逐字搬入。
//! parseHtmlStatic 属宿主层不在本批接缝, parser_for/select_best/draft 三锁;
//! allCandidates(source) 断言对位 candidate_types()(三键均不在 TYPE_PRIORITY)。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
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

fn verify(ty: &str, source: &str, expected: &[String]) -> Vec<Course> {
    let mut want = expected.to_vec();
    want.sort();
    let rows = parser_for(ty, source).unwrap().courses;
    assert_eq!(want, occurrences(&rows), "parserFor {ty}");
    assert_eq!(
        want,
        occurrences(&select_best(source, Some(ty)).0),
        "selectBest {ty}"
    );
    assert!(!candidate_types().contains(&ty), "allCandidates 不含 {ty}");
    let snapshot = JwImportDraftSnapshot {
        school: sleepy_jw::catalog::School {
            sort_key: "T".into(),
            name: ty.into(),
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
    rows
}

fn strs(items: impl IntoIterator<Item = &'static str>) -> Vec<String> {
    items.into_iter().map(str::to_string).collect()
}

fn gdbh(day: &str, seq: &str, from: &str, to: &str, name: &str) -> String {
    format!(
        "{{\"cname\":\"{name}\",\"name\":\"张\",\"croomno\":\"海教楼\",\"week\":{day},\"seq\":{seq},\"startweek\":{from},\"endweek\":{to},\"xf\":\"2.5\"}}"
    )
}

fn envelope(rows: &[String]) -> String {
    format!("{{\"data\":[{}]}}", rows.join(","))
}

#[test]
fn gdbh_weekday_and_six_period_pairs_are_distinct_from_teaching_weeks() {
    let mut rows: Vec<String> = (1..=6)
        .map(|i| gdbh(&i.to_string(), &i.to_string(), "9", "10", "电子技术"))
        .collect();
    rows.push(gdbh("7", "6", "14", "14", "电子技术").replace("\"name\":\"张\"", "\"name\":null"));
    let source = envelope(&rows);
    let mut expected: Vec<String> = Vec::new();
    for d in 1..=6 {
        for w in [9, 10] {
            for n in [d * 2 - 1, d * 2] {
                expected.push(format!("电子技术|张|海教楼|{d}|{n}|{w}"));
            }
        }
    }
    for n in [11, 12] {
        expected.push(format!("电子技术||海教楼|7|{n}|14"));
    }
    let parsed = verify("gdbh", &source, &expected);
    assert!(parsed.iter().all(|c| c.credit == 2.5));
}

#[test]
fn gdbh_does_not_manufacture_default_weeks_or_clamp_malformed_fields() {
    let missing = gdbh("1", "1", "1", "20", "电子技术").replace("\"startweek\":1,", "");
    let source = envelope(&[
        missing,
        gdbh("1.5", "1", "1", "20", "电子技术"),
        gdbh("1", "0", "1", "20", "电子技术"),
        gdbh("1", "7", "1", "20", "电子技术"),
        gdbh("1", "1", "8", "3", "电子技术"),
        gdbh("1", "1", "\"1.0\"", "4", "电子技术"),
        gdbh("2", "3", "7", "7", "有效课"),
    ]);
    verify(
        "gdbh",
        &source,
        &strs(["有效课|张|海教楼|2|5|7", "有效课|张|海教楼|2|6|7"]),
    );
}

fn fstvc(name: &str, week: &str, day: &str, nodes: &str, teacher: &str, room: &str) -> String {
    format!(
        "{{\"skbjmc\":\"软件技术一班\",\"kcmc\":\"{name}\",\"skjsxm\":{teacher},\"zc\":{week},\"skrq\":\"2026-09-02\",\"jcshow\":\"{nodes}\",\"skcdmc\":{room},\"sknl\":\"实验内容\",\"xq\":1,\"xqs\":{day},\"xn\":\"2026-2027\"}}"
    )
}

#[test]
fn fstvc_uses_serializer_keys_and_preserves_single_week_meetings_and_notes() {
    let source = format!(
        "[{},{},{}]",
        fstvc("网络", "1", "3", "1-2", "\"李\"", "\"实训楼\""),
        fstvc("网络", "4", "5", "11-12", "\"王\"", "\"B\""),
        fstvc("实践", "8", "7", "7", "null", "null"),
    );
    let rows = verify(
        "fstvc",
        &source,
        &strs([
            "网络|李|实训楼|3|1|1",
            "网络|李|实训楼|3|2|1",
            "网络|王|B|5|11|4",
            "网络|王|B|5|12|4",
            "实践|||7|7|8",
        ]),
    );
    assert!(rows.iter().all(|c| c.note == "实验内容"));
}

#[test]
fn fstvc_ignores_injected_cached_nodes_and_rejects_invalid_coordinates() {
    let injected = fstvc("有效课", "7", "2", "3-4", "\"李\"", "\"实训楼\"")
        .replace("\"xq\":1", "\"_nodesLi\":[11,12],\"xq\":1");
    let source = format!(
        "[{},{},{},{},{},{}]",
        injected,
        fstvc("坏周", "0", "1", "1-2", "\"李\"", "\"实训楼\""),
        fstvc("坏日", "7", "0", "1-2", "\"李\"", "\"实训楼\""),
        fstvc("小数", "7.5", "1", "1-2", "\"李\"", "\"实训楼\""),
        fstvc("倒序", "1", "1", "4-2", "\"李\"", "\"实训楼\""),
        fstvc("负节", "1", "1", "-1-2", "\"李\"", "\"实训楼\""),
    );
    verify(
        "fstvc",
        &source,
        &strs(["有效课|李|实训楼|2|3|7", "有效课|李|实训楼|2|4|7"]),
    );
}

fn gliet(rows: &[Vec<&str>]) -> String {
    let body: String = rows
        .iter()
        .enumerate()
        .map(|(i, cells)| {
            format!(
                "<tr><td>第{}、{}节</td>{}</tr>",
                i * 2 + 1,
                i * 2 + 2,
                cells
                    .iter()
                    .map(|c| format!("<td>{c}</td>"))
                    .collect::<String>()
            )
        })
        .collect();
    format!("<table role='presentation'>{body}</table>")
}

#[test]
fn gliet_keeps_all_course_blocks_and_per_arrangement_rooms() {
    let source = gliet(&[vec![
        "<div>课号:101张老师<br>电路<br>(1-2)A<br>(7-8)B<br>课号:102李老师<br>信号<br>(4)C</div>",
        "<div>课号:103王老师<br>数学<br>(3-5)D</div>",
    ]]);
    let mut expected: Vec<String> = Vec::new();
    for n in [1, 2] {
        for w in [1, 2] {
            expected.push(format!("电路|张老师|A|1|{n}|{w}"));
        }
        for w in [7, 8] {
            expected.push(format!("电路|张老师|B|1|{n}|{w}"));
        }
        expected.push(format!("信号|李老师|C|1|{n}|4"));
        for w in [3, 4, 5] {
            expected.push(format!("数学|王老师|D|2|{n}|{w}"));
        }
    }
    verify("gliet", &source, &expected);
}

#[test]
fn gliet_source_positional_contract_has_single_11th_and_13th_periods() {
    let rows: Vec<Vec<&str>> = (0..7)
        .map(|i| {
            vec![if i < 5 {
                ""
            } else {
                "<div>课号:101张<br>晚课<br>(9)A</div>"
            }]
        })
        .collect();
    let source = gliet(&rows);
    verify(
        "gliet",
        &source,
        &strs(["晚课|张|A|1|11|9", "晚课|张|A|1|13|9"]),
    );
}

#[test]
fn gliet_nested_wrappers_do_not_duplicate_courses_and_invalid_ranges_do_not_leak() {
    let source = gliet(&[vec![
        "<div><div>课号:101张<br>电路<br>(1-2)A<br>(-1-3)B<br>(4-1)C</div></div>",
    ]]);
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 2] {
        for n in [1, 2] {
            expected.push(format!("电路|张|A|1|{n}|{w}"));
        }
    }
    verify("gliet", &source, &expected);
}

#[test]
fn production_paged_collectors_preserve_every_original_occurrence_through_draft() {
    for ty in ["fstvc", "gdbh"] {
        let path = format!(
            "{}/../../tests/fixtures/android/jw/fixtures/school-api/{ty}-offline-envelope.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let source = std::fs::read_to_string(&path).unwrap();
        let mut expected: Vec<String> = Vec::new();
        for i in 0..65 {
            let nodes: Vec<i32> = if ty == "fstvc" {
                if i % 2 == 0 {
                    vec![3, 4]
                } else {
                    vec![11, 12]
                }
            } else {
                vec![(i % 6) * 2 + 1, (i % 6) * 2 + 2]
            };
            let week = 1 + i % if ty == "fstvc" { 20 } else { 10 };
            for n in nodes {
                expected.push(format!("课程{i}|教师{i}|教室{i}|{}|{n}|{week}", 1 + i % 7));
            }
        }
        verify(ty, &source, &expected);
    }
}

#[test]
fn fstvc_catalog_uses_native_protocol_only_for_former_placeholders() {
    let schools =
        sleepy_jw::catalog::parse_schools_json(include_str!("../assets/schools.json")).unwrap();
    for name in [
        "福州职业技术学院",
        "福州软件职业技术学院",
        "福建体育职业技术学院",
    ] {
        let matches: Vec<_> = schools.iter().filter(|s| s.name == name).collect();
        assert_eq!(1, matches.len(), "{name}");
        assert_eq!(Some("fstvc".to_string()), matches[0].ty, "{name}");
        assert!(matches[0].is_unverified(), "{name}");
    }
    let fjxx: Vec<_> = schools
        .iter()
        .filter(|s| s.name == "福建信息职业技术学院")
        .collect();
    assert_eq!(1, fjxx.len());
    assert_eq!(Some("sg_asset".to_string()), fjxx[0].ty);
    // 2026-12-02: 无入口 URL 的行被剪除; 条目必须缺席或仍 pending 且无 URL。
    let private_entry = schools
        .iter()
        .find(|s| s.name == "桂林电子科技大学北海校区");
    assert!(private_entry.is_none() || private_entry.unwrap().status == "pending");
    assert!(private_entry.is_none() || private_entry.unwrap().url.is_empty());
}
