//! jw-5 Sues 单元: JwSuesParser.kt(71 行, b356e2349)直译回归。
//! 基线 UndergradRoundThreeBSuesTest.kt 5 例逐字搬入。
//! assertUndergradBImportRoutes 三腿中 parseHtmlStatic 属宿主层不在本批
//! 接缝(与 parsers_kingo 等批同口径), parser_for/select_best/draft 三锁;
//! sues 不走 assertDeclaredHtmlFrame(基线路由助手显式跳过)。
//! 例 1 的 JwSchoolApiCapture.scriptFor("sues") 断言属宿主层(ui.screen.
//! imports), 记档归属表; periods 断言腿在本文件落地。

use std::collections::BTreeSet;

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::periods;
use sleepy_jw::registry::{parser_for, select_best};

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
            name: "本科协议回归".into(),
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

/// Occurrence 集合: 按奇偶展开周×节笛卡尔积, 排序后比较(基线 toSet)。
fn actual(rows: &[Course]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for c in rows {
        for week in c.start_week..=c.end_week {
            if c.course_type != 0 && week % 2 != c.course_type % 2 {
                continue;
            }
            for node in c.start_node..=c.end_node {
                out.insert(format!(
                    "{}|{}|{}|{week}|{}|{node}|{}|{}|{}|{}",
                    c.name, c.room, c.teacher, c.day, c.start_time, c.end_time, c.credit, c.note
                ));
            }
        }
    }
    out
}

fn expected(
    name: &str,
    room: &str,
    teacher: &str,
    weeks: &[i32],
    day: i32,
    nodes: &[i32],
    start: &str,
    end: &str,
    credit: f32,
    note: &str,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for &week in weeks {
        for &node in nodes {
            out.insert(format!(
                "{name}|{room}|{teacher}|{week}|{day}|{node}|{start}|{end}|{credit}|{note}"
            ));
        }
    }
    out
}

fn activity(
    name: &str,
    room: &str,
    start: i32,
    end: i32,
    weeks: &str,
    first_time: &str,
    last_time: &str,
) -> String {
    format!(
        "{{\"courseName\":\"{name}\",\"room\":\"{room}\",\"weekday\":2,\"startUnit\":{start},\"endUnit\":{end},\"weekIndexes\":{weeks},\"teachers\":[\"王师\",\"李师\"],\"credits\":2.5,\"lessonCode\":\"001\",\"lessonRemark\":\"实验\",\"startTime\":\"{first_time}\",\"endTime\":\"{last_time}\"}}"
    )
}

#[test]
fn sues_capture_and_period_defaults_reach_unified_entry() {
    // scriptFor("sues") == JwSuesCaptureScript.script 属宿主层接缝, 记档。
    let sues = periods::resolve("", Some("sues"), "", &[]);
    assert_eq!(sues.len(), 15);
    let shu = periods::resolve("", Some("shu2024"), "", &[]);
    assert_eq!(shu.len(), 12);
    assert_eq!(shu[0], (1, "08:00".into(), "08:45".into()));
    let captured = vec![(1i32, "07:15".to_string(), "08:00".to_string())];
    for ty in ["sues", "shu2024"] {
        assert_eq!(captured, periods::resolve("", Some(ty), "", &captured));
    }
}

#[test]
fn sues_reads_plural_and_singular_tables_and_explicit_sparse_week_set() {
    let html = format!(
        "{{\"studentTableVms\":[{{\"activities\":[{}]}}],\"studentTableVm\":{{\"activities\":[{}]}}}}",
        activity("数学", "A101多", 3, 5, "[1,3,9]", "8:15", "9:35"),
        activity("物理", "D101多", 3, 5, "[2,6]", "8:15", "9:35"),
    );
    let mut want = expected(
        "数学",
        "A101多",
        "王师,李师",
        &[1, 3, 9],
        2,
        &[3, 4, 5],
        "09:55",
        "12:00",
        2.5,
        "001实验",
    );
    want.extend(expected(
        "物理",
        "D101多",
        "王师,李师",
        &[2, 6],
        2,
        &[3, 4, 5],
        "10:15",
        "12:20",
        2.5,
        "001实验",
    ));
    assert_eq!(want, actual(&imported("sues", &html)));
}

#[test]
fn sues_room_groups_correct_fourth_period_and_fallback_clock() {
    for (room, start, end) in [
        ("A101多", "10:40", "11:20"),
        ("J301多", "10:40", "11:20"),
        ("J303(中外教室）", "10:55", "11:35"),
        ("普通教室", "10:35", "11:15"),
    ] {
        let html = format!(
            "{{\"studentTableVm\":{{\"activities\":[{}]}}}}",
            activity("数学", room, 4, 4, "[4]", "8:15", "9:35")
        );
        assert_eq!(
            expected(
                "数学",
                room,
                "王师,李师",
                &[4],
                2,
                &[4],
                start,
                end,
                2.5,
                "001实验"
            ),
            actual(&imported("sues", &html)),
            "{room}"
        );
    }
    let html = format!(
        "{{\"studentTableVm\":{{\"activities\":[{}]}}}}",
        activity("英语", "A", 1, 2, "[6]", "8:15", "9:35")
    );
    assert_eq!(
        expected(
            "英语",
            "A",
            "王师,李师",
            &[6],
            2,
            &[1, 2],
            "08:15",
            "09:35",
            2.5,
            "001实验"
        ),
        actual(&imported("sues", &html))
    );
    let table = periods::resolve("", Some("sues"), "", &[]);
    assert_eq!(table.last().unwrap(), &(15, "20:20".into(), "21:00".into()));
    assert_eq!(table.len(), 15);
}

#[test]
fn sues_rejects_invalid_week_array_and_does_not_invent_clock() {
    for weeks in ["[]", "[1,0]", "[1,2147483648]", "[1,\"bad\"]"] {
        let html = format!(
            "{{\"studentTableVm\":{{\"activities\":[{}]}}}}",
            activity("数学", "A", 1, 2, weeks, "8:15", "9:35")
        );
        assert!(actual(&imported("sues", &html)).is_empty(), "{weeks}");
    }
    let html = format!(
        "{{\"studentTableVm\":{{\"activities\":[{}]}}}}",
        activity("英语", "A", 1, 2, "[6]", "25:00", "10:00")
    );
    assert_eq!(
        expected(
            "英语",
            "A",
            "王师,李师",
            &[6],
            2,
            &[1, 2],
            "",
            "",
            2.5,
            "001实验"
        ),
        actual(&imported("sues", &html))
    );
}

#[test]
fn sues_keeps_positive_weeks_and_nodes_without_arbitrary_ceilings() {
    let source = format!(
        "{{\"studentTableVm\":{{\"activities\":[{}]}}}}",
        activity("英语", "A", 31, 32, "[400,401]", "8:15", "9:35")
    );
    assert_eq!(
        expected(
            "英语",
            "A",
            "王师,李师",
            &[400, 401],
            2,
            &[31, 32],
            "08:15",
            "09:35",
            2.5,
            "001实验"
        ),
        actual(&imported("sues", &source))
    );
}
