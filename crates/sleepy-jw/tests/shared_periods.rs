//! Contract tests for the source-period shared layer.
//! Kotlin parity: JwSourcePeriods.kt + JwUndergradCSourcePeriods.kt +
//! JwPostgradSourcePeriods.kt + JwAhuParser.JwAhuSourcePeriods +
//! JwEcuplScriptParser.sourcePeriods + JwEcuplSourcePeriods (b356e2349).
//! Cases ported verbatim from JwSourcePeriodsTest / JwSourcePeriodRowsTest /
//! JwUndergradCSourcePeriodsTest / JwAhuSourcePeriodsTest /
//! JwEcuplScriptSourcePeriodsTest / JwEcuplSourcePeriodsTest /
//! JwEcuplMixedSourcePeriodsTest. The ECUPL mixed cases require the annual
//! parser chain (JwEcuplParser + JwClassicEamsParser + Super), ported as the
//! minimal dependency set of the annualSelected gate.

use chrono::NaiveDate;
use indexmap::IndexMap;
use sleepy_jw::course::Course;
use sleepy_jw::ecupl::{
    annual_generate, annual_has_data, details, hhmm, re_list_table_contains, script_generate,
    script_parse_week_bitmap, script_source_periods, super_generate, Details, RE_COURSE_TABLE,
    RE_NEW_ACTIVITY_8, RE_TIME_PAIR,
};
use sleepy_jw::orgjson::strict_object;

fn object(entries: Vec<(&str, Value)>) -> Value {
    Value::Object(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

fn array(items: Vec<Value>) -> Value {
    Value::Array(items)
}
use serde_json::Value;
use sleepy_jw::periods::{confirmation_rows, resolve, resolve_at, shsmu_periods};
use sleepy_jw::script::grammar::java_s;

type Row = (i32, String, String);
type IRow = (i32, &'static str, &'static str);

fn rows(pairs: &[IRow]) -> Vec<Row> {
    pairs
        .iter()
        .map(|&(i, a, b)| (i, a.to_string(), b.to_string()))
        .collect()
}

fn clocks(times: &[&str]) -> Vec<Row> {
    times
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let (a, b) = t.split_once('-').unwrap();
            (i as i32 + 1, a.to_string(), b.to_string())
        })
        .collect()
}

// ---- JwSourcePeriodRowsTest, 5 cases verbatim ----

#[test]
fn complete_source_periods_survive_when_courses_end_at_fourth_period() {
    let declared = clocks(&[
        "08:30-09:15",
        "09:25-10:10",
        "10:30-11:15",
        "11:25-12:10",
        "12:20-13:05",
        "13:05-13:50",
        "14:00-14:45",
        "14:55-15:40",
        "16:00-16:45",
        "16:55-17:40",
        "19:00-19:45",
        "19:55-20:40",
        "20:40-21:25",
    ]);
    let out = confirmation_rows(4, &declared);
    assert_eq!(out.len(), 13);
    assert_eq!(out, declared);
    assert_eq!(out.last().unwrap(), &(13, "20:40".into(), "21:25".into()));
}

#[test]
fn captured_tail_uses_its_node_number_rather_than_number_of_captured_rows() {
    let captured = rows(&[(1, "08:00", "08:45"), (13, "20:40", "21:25")]);
    let out = confirmation_rows(2, &captured);
    let nodes: Vec<i32> = out.iter().map(|r| r.0).collect();
    assert_eq!(nodes, (1..=13).collect::<Vec<_>>());
    assert_eq!(out[1], (2, String::new(), String::new()));
    assert_eq!(out.last().unwrap(), captured.last().unwrap());
}

#[test]
fn later_course_still_gets_an_editable_row_without_fabricated_time() {
    let out = confirmation_rows(4, &rows(&[(1, "08:00", "08:45")]));
    let nodes: Vec<i32> = out.iter().map(|r| r.0).collect();
    assert_eq!(nodes, (1..=4).collect::<Vec<_>>());
    assert_eq!(out[0], (1, "08:00".into(), "08:45".into()));
    assert_eq!(out[3], (4, String::new(), String::new()));
}

#[test]
fn no_source_clocks_retain_only_course_range() {
    assert_eq!(
        confirmation_rows(2, &[]),
        vec![
            (1, String::new(), String::new()),
            (2, String::new(), String::new())
        ]
    );
    assert!(confirmation_rows(0, &[]).is_empty());
}

#[test]
fn source_order_cannot_change_printed_node_order() {
    let out = confirmation_rows(1, &rows(&[(3, "10:00", "10:45"), (1, "08:00", "08:45")]));
    assert_eq!(
        out,
        rows(&[(1, "08:00", "08:45"), (2, "", ""), (3, "10:00", "10:45")])
    );
}

// ---- JwSourcePeriodsTest, 4 cases verbatim ----

fn fstvc_resolve(name: &str, class: &str) -> Vec<Row> {
    resolve(
        &format!(r#"[{{"skbjmc":"{class}"}}]"#),
        Some("fstvc"),
        name,
        &[],
    )
}

#[test]
fn fstvc_staggered_mornings_are_restricted_to_exact_school_and_declared_class() {
    let first = fstvc_resolve("福州软件职业技术学院", "2026软件技术一班");
    let second = fstvc_resolve("福州软件职业技术学院", "2026艺术设计一班");
    assert_eq!(first.len(), 12);
    assert_eq!(first[0], (1, "08:25".into(), "09:10".into()));
    assert_eq!(first[3], (4, "11:00".into(), "11:45".into()));
    assert_eq!(second[0], (1, "08:45".into(), "09:30".into()));
    assert_eq!(second[3], (4, "11:20".into(), "12:05".into()));
    assert_eq!(first[4..], second[4..]);
    assert_eq!(first.last().unwrap(), &(12, "21:15".into(), "22:00".into()));
    assert!(fstvc_resolve("福州职业技术学院", "软件技术一班").is_empty());
    assert!(fstvc_resolve("福州软件职业技术学院", "").is_empty());
    let mixed = r#"[{"skbjmc":"软件技术一班"},{"skbjmc":"艺术设计一班"}]"#;
    assert!(resolve(mixed, Some("fstvc"), "福州软件职业技术学院", &[]).is_empty());
}

#[test]
fn gdbh_source_has_ten_clock_periods_even_when_course_data_uses_twelve() {
    let periods = resolve("{}", Some("gdbh"), "桂林电子科技大学北海校区", &[]);
    let nodes: Vec<i32> = periods.iter().map(|r| r.0).collect();
    assert_eq!(nodes, (1..=10).collect::<Vec<_>>());
    assert_eq!(periods[0], (1, "08:25".into(), "09:10".into()));
    assert_eq!(
        periods.last().unwrap(),
        &(10, "20:35".into(), "21:20".into())
    );
}

#[test]
fn captured_current_period_table_always_takes_precedence_over_apk_defaults() {
    let actual = rows(&[(1, "09:00", "09:45"), (2, "10:00", "10:45")]);
    for ty in ["gdbh", "fstvc", "unknown"] {
        assert_eq!(
            resolve("[]", Some(ty), "福州软件职业技术学院", &actual),
            actual
        );
    }
    assert!(resolve("[]", Some("unknown"), "", &[]).is_empty());
}

#[test]
fn wist_defaults_require_its_school_identity_and_preserve_all_twelve_clocks() {
    let expected = clocks(&[
        "08:10-08:55",
        "09:05-09:50",
        "10:10-10:55",
        "11:05-11:50",
        "12:30-13:10",
        "13:20-14:00",
        "14:00-14:45",
        "14:55-15:40",
        "16:00-16:45",
        "16:55-17:40",
        "19:00-19:45",
        "19:55-20:40",
    ]);
    assert_eq!(
        resolve("", Some("wist"), "武汉船舶职业技术学院（主校区）", &[]),
        expected
    );
    assert!(resolve("", Some("wist"), "其他学校", &[]).is_empty());
    let captured = rows(&[(1, "07:00", "07:45")]);
    assert_eq!(
        resolve("", Some("wist"), "武汉船舶职业技术学院", &captured),
        captured
    );
}

// ---- JwUndergradCSourcePeriodsTest, 4 cases verbatim ----

#[test]
fn undergrad_c_captured_periods_override_every_source_default() {
    let captured = rows(&[(1, "07:00", "07:45")]);
    for ty in ["lngd", "yzzy", "thu"] {
        assert_eq!(resolve("", Some(ty), "", &captured), captured);
    }
}

#[test]
fn lngd_all_twelve_explicit_source_periods() {
    assert_eq!(
        resolve("", Some("lngd"), "", &[]),
        clocks(&[
            "08:20-09:05",
            "09:15-10:00",
            "10:10-10:55",
            "11:05-11:50",
            "13:20-14:05",
            "14:15-15:00",
            "15:10-15:55",
            "16:05-16:50",
            "17:15-18:00",
            "18:10-18:55",
            "19:05-19:50",
            "20:00-20:45",
        ])
    );
}

#[test]
fn yzzy_thirteen_periods_keep_afternoon_boundary_and_evening_gap() {
    assert_eq!(
        resolve("", Some("yzzy"), "", &[]),
        clocks(&[
            "08:00-08:40",
            "08:50-09:30",
            "09:40-10:20",
            "10:30-11:10",
            "11:20-12:00",
            "12:50-13:30",
            "13:40-14:20",
            "14:30-15:10",
            "15:20-16:00",
            "16:10-16:50",
            "17:00-17:40",
            "19:30-20:10",
            "20:20-21:00",
        ])
    );
}

#[test]
fn thu_fourteen_source_periods_and_foreign_types_remain_empty() {
    assert_eq!(
        resolve("", Some("thu"), "", &[]),
        clocks(&[
            "08:00-08:45",
            "08:50-09:35",
            "09:50-10:35",
            "10:40-11:25",
            "11:30-12:15",
            "13:30-14:15",
            "14:20-15:05",
            "15:20-16:05",
            "16:10-16:55",
            "17:05-17:50",
            "17:55-18:40",
            "19:20-20:05",
            "20:10-20:55",
            "21:00-21:45",
        ])
    );
    assert!(resolve("", Some("unknown"), "", &[]).is_empty());
}

// ---- JwAhuSourcePeriodsTest, 7 cases verbatim ----

fn unit(index: i64, start: i64, end: i64) -> Value {
    object(vec![
        ("indexNo", Value::from(index)),
        ("startTime", Value::from(start)),
        ("endTime", Value::from(end)),
        ("dayPart", Value::from("MORNING")),
    ])
}

fn payload(units: Value) -> String {
    object(vec![
        ("timeTableLayout", object(vec![("courseUnitList", units)])),
        (
            "studentTableVms",
            array(vec![object(vec![(
                "activities",
                array(vec![object(vec![
                    ("startUnit", Value::from(7)),
                    ("endUnit", Value::from(8)),
                ])]),
            )])]),
        ),
    ])
    .to_string()
}

const AHU_EXPECTED: &[IRow] = &[
    (1, "08:00", "08:45"),
    (2, "08:55", "09:40"),
    (3, "10:00", "10:45"),
    (4, "10:55", "11:40"),
    (5, "12:00", "12:45"),
    (6, "12:55", "13:40"),
    (7, "14:00", "14:45"),
    (8, "14:55", "15:40"),
    (9, "16:00", "16:45"),
    (10, "16:55", "17:40"),
    (11, "19:00", "19:45"),
    (12, "20:00", "20:45"),
    (13, "21:30", "22:15"),
];

fn ahu_units() -> Value {
    array(
        AHU_EXPECTED
            .iter()
            .map(|&(i, a, b)| {
                let s: i64 = a.replace(':', "").parse().unwrap();
                let e: i64 = b.replace(':', "").parse().unwrap();
                unit(i as i64, s, e)
            })
            .collect(),
    )
}

#[test]
fn ahu_keeps_all_thirteen_source_periods_including_unused_tail_in_confirmation_rows() {
    let source = payload(ahu_units());
    let periods = resolve(&source, Some("eams5"), "安徽大学", &[]);
    assert_eq!(periods, rows(AHU_EXPECTED));
    assert_eq!(confirmation_rows(8, &periods), rows(AHU_EXPECTED));
}

#[test]
fn ahu_uses_explicit_indices_without_renumbering_or_depending_on_array_order() {
    let sparse = array(vec![unit(13, 2130, 2215), unit(1, 800, 845)]);
    assert_eq!(
        resolve(&payload(sparse), Some("eams5"), "安徽大学", &[]),
        rows(&[(1, "08:00", "08:45"), (13, "21:30", "22:15")])
    );
}

#[test]
fn ahu_accepts_integer_strings_but_does_not_invent_school_default_times() {
    let row = object(vec![
        ("indexNo", Value::from("13")),
        ("startTime", Value::from("0800")),
        ("endTime", Value::from("0845")),
    ]);
    assert_eq!(
        resolve(&payload(array(vec![row])), Some("eams5"), "安徽大学", &[]),
        rows(&[(13, "08:00", "08:45")])
    );
    for source in [
        "",
        "<html>登录</html>",
        "{}",
        r#"{"timeTableLayout":{}}"#,
        r#"{"timeTableLayout":{"courseUnitList":[]}}"#,
    ] {
        assert!(
            resolve(source, Some("eams5"), "安徽大学", &[]).is_empty(),
            "{source}"
        );
    }
}

#[test]
fn ahu_rejects_the_whole_matrix_when_any_row_or_required_column_is_invalid() {
    let invalid_rows = vec![
        Value::Null,
        Value::from("bad-row"),
        array(vec![]),
        object(vec![
            ("startTime", Value::from(900)),
            ("endTime", Value::from(945)),
        ]),
        object(vec![
            ("indexNo", Value::from(2)),
            ("endTime", Value::from(945)),
        ]),
        object(vec![
            ("indexNo", Value::from(2)),
            ("startTime", Value::from(900)),
        ]),
        object(vec![
            ("indexNo", Value::from(true)),
            ("startTime", Value::from(900)),
            ("endTime", Value::from(945)),
            ("dayPart", Value::from("MORNING")),
        ]),
        object(vec![
            ("indexNo", Value::from(2)),
            ("startTime", Value::from("9:00")),
            ("endTime", Value::from(945)),
            ("dayPart", Value::from("MORNING")),
        ]),
        object(vec![
            ("indexNo", Value::from(2)),
            ("startTime", Value::from(900)),
            ("endTime", Value::Null),
            ("dayPart", Value::from("MORNING")),
        ]),
    ];
    for row in invalid_rows {
        let matrix = array(vec![unit(1, 800, 845), row.clone(), unit(3, 1000, 1045)]);
        assert!(
            resolve(&payload(matrix), Some("eams5"), "安徽大学", &[]).is_empty(),
            "{row}"
        );
    }
}

#[test]
fn ahu_rejects_invalid_clock_ranges_instead_of_returning_the_remaining_rows() {
    for (start, end) in [
        (960, 1045),
        (2400, 2445),
        (-100, 945),
        (900, 900),
        (945, 900),
    ] {
        let matrix = array(vec![unit(1, 800, 845), unit(2, start, end)]);
        assert!(
            resolve(&payload(matrix), Some("eams5"), "安徽大学", &[]).is_empty(),
            "{start}-{end}"
        );
    }
}

#[test]
fn ahu_rejects_duplicate_or_invalid_explicit_indices_for_the_whole_matrix() {
    for index in [0i64, -1, 1, 367, i32::MAX as i64] {
        let matrix = array(vec![unit(1, 800, 845), unit(index, 900, 945)]);
        assert!(
            resolve(&payload(matrix), Some("eams5"), "安徽大学", &[]).is_empty(),
            "index={index}"
        );
    }
}

#[test]
fn ahu_retains_the_shared_resource_boundary_and_rejects_oversized_matrices() {
    assert_eq!(
        resolve(
            &payload(array(vec![unit(366, 800, 845)])),
            Some("eams5"),
            "安徽大学",
            &[]
        ),
        rows(&[(366, "08:00", "08:45")])
    );
    let oversized = array((1..=367).map(|i| unit(i, 800, 845)).collect());
    assert!(resolve(&payload(oversized), Some("eams5"), "安徽大学", &[]).is_empty());
}

// ---- JwEcuplScriptSourcePeriodsTest, 4 cases verbatim ----

fn ecupl_page(matrix: &str) -> String {
    format!(
        "<script>new CourseTable('2026-09-07',[{matrix}]);\n\
         var activity=newActivity(\"T1\",\"甲老师\",\"C01\",\"法学(C01)\",\"R1\",\"A101\",\"2026-09-07\",42);\n\
         addActivityByTime(activity,2,800,945);</script>"
    )
}

const ECUPL_MATRIX: &str = "[800,845],[900,945],[1900,1945],[1955,2040]";

fn ecupl_expected() -> Vec<Row> {
    rows(&[
        (1, "08:00", "08:45"),
        (2, "09:00", "09:45"),
        (3, "19:00", "19:45"),
        (4, "19:55", "20:40"),
    ])
}

#[test]
fn ecupl_script_preserves_whole_declared_matrix_across_script_routes() {
    for ty in ["ecupl_script", "ecupl", "ecupl_super", "classic_eams"] {
        assert_eq!(
            resolve(&ecupl_page(ECUPL_MATRIX), Some(ty), "华东政法大学", &[]),
            ecupl_expected(),
            "{ty}"
        );
    }
    let courses = script_generate(&ecupl_page(ECUPL_MATRIX));
    assert_eq!(courses.len(), 1);
    assert_eq!(courses[0].end_node, 2);
    assert_eq!(courses[0].end_time, "09:45");
}

#[test]
fn ecupl_script_invalid_or_incomplete_matrix_rejects_whole_group_without_renumbering() {
    for matrix in [
        "[800,845],[900,999],[1900,1945]",
        "[800,845],[900],[1900,1945]",
        "[800,845],[],[1900,1945]",
        "[800,845],[945,900]",
        "[800,845],[2400,2445]",
    ] {
        assert!(
            resolve(
                &ecupl_page(matrix),
                Some("ecupl_script"),
                "华东政法大学",
                &[]
            )
            .is_empty(),
            "{matrix}"
        );
        assert!(script_generate(&ecupl_page(matrix)).is_empty(), "{matrix}");
    }
}

#[test]
fn ecupl_script_preserves_original_indices_beyond_thirty_including_unused_tail_periods() {
    let matrix = vec!["[800,845]"; 32].join(",");
    let expected: Vec<Row> = (1..=32)
        .map(|i| (i, "08:00".into(), "08:45".into()))
        .collect();
    assert_eq!(
        resolve(
            &ecupl_page(&matrix),
            Some("ecupl_script"),
            "华东政法大学",
            &[]
        ),
        expected
    );
}

#[test]
fn ecupl_script_captured_periods_and_declared_protocol_boundary_remain_authoritative() {
    let captured = rows(&[(1, "10:00", "10:45")]);
    assert_eq!(
        resolve(
            &ecupl_page(ECUPL_MATRIX),
            Some("ecupl_script"),
            "华东政法大学",
            &captured
        ),
        captured
    );
    assert!(resolve(&ecupl_page(ECUPL_MATRIX), Some("qz"), "", &[]).is_empty());
    let bad_date = ecupl_page(ECUPL_MATRIX).replace("2026-09-07", "2026-02-30");
    assert!(resolve(&bad_date, Some("ecupl_script"), "", &[]).is_empty());
    let page = ecupl_page(ECUPL_MATRIX);
    let raw_script = page
        .split_once("<script>")
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    assert!(resolve(raw_script, Some("ecupl_script"), "", &[]).is_empty());
}

// ---- JwEcuplSourcePeriodsTest, 4 cases verbatim ----

fn ecupl_table(times: &[&str]) -> String {
    let cells: String = times.iter().map(|t| format!("<td>{t}</td>")).collect();
    format!("<table class='listTable extra'><tr><td>星期</td>{cells}</tr></table>")
}

#[test]
fn annual_time_columns_reach_the_import_confirmation_resolver() {
    let source = ecupl_table(&["8:00 - 8:45", "08:55-09:40", "10:00-10:45"])
        + "<table class='listTable'><tr><td>课程名</td><td>教师</td></tr></table>";
    let expected = rows(&[
        (1, "08:00", "08:45"),
        (2, "08:55", "09:40"),
        (3, "10:00", "10:45"),
    ]);
    for ty in ["ecupl", "ecupl_super"] {
        assert_eq!(
            resolve(&source, Some(ty), "华东政法大学", &[]),
            expected,
            "{ty}"
        );
    }
}

#[test]
fn broken_header_cannot_shift_later_period_numbers_or_borrow_another_table() {
    for value in [
        "坏时间",
        "24:00-24:45",
        "08:60-09:40",
        "09:00-08:45",
        "08:00-08:00",
    ] {
        let source =
            ecupl_table(&["08:00-08:45", value, "10:00-10:45"]) + &ecupl_table(&["11:00-11:45"]);
        assert!(
            resolve(&source, Some("ecupl"), "", &[]).is_empty(),
            "{value}"
        );
    }
    let metadata = ecupl_table(&["课程名称", "教师"]) + &ecupl_table(&["08:00-08:45"]);
    assert!(resolve(&metadata, Some("ecupl"), "", &[]).is_empty());
}

#[test]
fn ecupl_captured_values_and_other_protocols_keep_their_own_meaning() {
    let source = ecupl_table(&["08:00-08:45"]);
    let captured = rows(&[(7, "15:00", "15:45")]);
    assert_eq!(resolve(&source, Some("ecupl"), "", &captured), captured);
    for ty in ["classic_eams", "jz", "ecupl_script", "unknown"] {
        assert!(resolve(&source, Some(ty), "", &[]).is_empty(), "{ty}");
    }
}

#[test]
fn every_declared_time_column_keeps_its_original_section_index() {
    let source = ecupl_table(&vec!["08:00-08:45"; 32]);
    let actual = resolve(&source, Some("ecupl"), "", &[]);
    let nodes: Vec<i32> = actual.iter().map(|r| r.0).collect();
    assert_eq!(nodes, (1..=32).collect::<Vec<_>>());
    assert_eq!(
        actual.last().unwrap(),
        &(32, "08:00".into(), "08:45".into())
    );
}

// ---- JwEcuplMixedSourcePeriodsTest, 5 cases verbatim ----

fn mixed_page(last_annual_clock: &str) -> String {
    let bitmap = format!("{}1{}", "0".repeat(35), "0".repeat(18));
    format!(
        "<script>var table0=new CourseTable(2024,84);var unitCount=12;\n\
         activity=new TaskActivity(\"T1\",\"甲\",\"C1\",\"年表课(C1)\",\"R1\",\"A101\",\"{bitmap}\");\n\
         index=2*unitCount+4;index=2*unitCount+5;table0.activities[index][0]=activity;\n\
         table0.marshalTable(36,1,20);</script>\n\
         <table class=\"listTable\"><tr><td>星期</td><td>08:00-08:45</td><td>08:55-09:40</td>\n\
         <td>10:00-10:45</td><td>10:55-11:40</td><td>13:00-13:45</td><td>{last_annual_clock}</td></tr></table>\n\
         <table class=\"listTable\"><tr><td>课程序号</td><td>课程名称</td><td>教师</td><td>学分</td><td>备注</td></tr>\n\
         <tr><td>C1</td><td>年表课</td><td>乙</td><td>2.5</td><td>分组教学</td></tr></table>\n\
         <script>new CourseTable('2026-09-07',[[900,945],[955,1040],[1900,1945]]);\n\
         var activity=newActivity(\"T2\",\"丙\",\"C2\",\"脚本课(C2)\",\"R2\",\"B202\",\"2026-09-07\",2);\n\
         addActivityByTime(activity,2,900,1040);</script>"
    )
}

fn annual_periods() -> Vec<Row> {
    rows(&[
        (1, "08:00", "08:45"),
        (2, "08:55", "09:40"),
        (3, "10:00", "10:45"),
        (4, "10:55", "11:40"),
        (5, "13:00", "13:45"),
        (6, "13:55", "14:40"),
    ])
}

fn annual_course() -> Course {
    Course {
        credit: 2.5,
        note: "分组教学".into(),
        ..Course::new("年表课", "A101", "乙", 3, 5, 6, 1, 1)
    }
}

#[test]
fn successful_annual_courses_keep_their_own_periods_when_another_script_table_is_present() {
    let source = mixed_page("13:55-14:40");
    assert_eq!(annual_generate(&source), vec![annual_course()]);
    assert_eq!(super_generate(&source), vec![annual_course()]);
    let generated = script_generate(&source);
    let names: Vec<&str> = generated.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["脚本课"]);
    for ty in ["ecupl", "ecupl_super"] {
        assert_eq!(
            resolve(&source, Some(ty), "华东政法大学", &[]),
            annual_periods(),
            "{ty}"
        );
    }
}

#[test]
fn selected_annual_courses_cannot_borrow_another_script_table_when_annual_clocks_are_incomplete() {
    let source = mixed_page("缺失时间");
    assert_eq!(annual_generate(&source), vec![annual_course()]);
    assert_eq!(super_generate(&source), vec![annual_course()]);
    let generated = script_generate(&source);
    let names: Vec<&str> = generated.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["脚本课"]);
    for ty in ["ecupl", "ecupl_super"] {
        assert!(
            resolve(&source, Some(ty), "华东政法大学", &[]).is_empty(),
            "{ty}"
        );
    }
}

fn replace_word(source: &str, word: &str, replacement: &str) -> String {
    let re = fancy_regex::Regex::new(&format!(r"\b{word}\b")).unwrap();
    re.replace_all(source, replacement).into_owned()
}

#[test]
fn renamed_annual_bindings_still_select_annual_periods() {
    let mut source = mixed_page("13:55-14:40");
    source = replace_word(&source, "table0", "年度表");
    source = replace_word(&source, "activity", "年度活动");
    source = replace_word(&source, "unitCount", "每日节数");
    source = replace_word(&source, "index", "时段");
    source = source.replace("年度表.marshalTable", "年度表 . marshalTable");
    assert_eq!(
        resolve(&source, Some("ecupl"), "华东政法大学", &[]),
        annual_periods()
    );
    assert_eq!(
        resolve(&source, Some("ecupl_super"), "华东政法大学", &[]),
        annual_periods()
    );
}

#[test]
fn unrelated_marshal_call_cannot_classify_an_annual_activity_from_another_script() {
    let source = mixed_page("13:55-14:40")
        .replace("table0.marshalTable(36,1,20);", "")
        .replace(
            "</script>\n<table class=\"listTable\"><tr><td>星期",
            "</script><script>unrelatedTable.marshalTable(36,1,20);</script>\n<table class=\"listTable\"><tr><td>星期",
        );
    let expected = script_source_periods(&source);
    assert!(!expected.is_empty());
    for ty in ["ecupl", "ecupl_super"] {
        assert_eq!(
            resolve(&source, Some(ty), "华东政法大学", &[]),
            expected,
            "{ty}"
        );
    }
}

#[test]
fn annual_activity_can_use_its_table_marshal_call_from_another_script() {
    let source = mixed_page("13:55-14:40").replace(
        "table0.marshalTable(36,1,20);</script>",
        "</script><script>table0.marshalTable(36,1,20);</script>",
    );
    assert_eq!(annual_generate(&source), vec![annual_course()]);
    assert_eq!(super_generate(&source), vec![annual_course()]);
    assert_eq!(
        resolve(&source, Some("ecupl"), "华东政法大学", &[]),
        annual_periods()
    );
}

// ---- Static fixture anchor: ecupl_script_sample.html (brief deliverable 4) ----
// Ported from JwEcuplScriptParserTest (R5/R6/R7 + isolation cases).

fn script_sample() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/android/jw/ecupl_script_sample.html"
    ))
    .expect("ecupl_script_sample.html")
}

#[test]
fn fixture_r5_new_course_table_matches_across_newlines() {
    let re = fancy_regex::Regex::new(&java_s(RE_COURSE_TABLE)).unwrap();
    let sample = script_sample();
    let caps = re.captures(&sample).unwrap().expect("R5 match");
    assert_eq!(caps.get(1).unwrap().as_str(), "2024-02-26");
}

#[test]
fn fixture_r6_time_pair_regex_finds_at_least_12_pairs() {
    let re = fancy_regex::Regex::new(&java_s(RE_TIME_PAIR)).unwrap();
    let sample = script_sample();
    let pairs: Vec<_> = re.captures_iter(&sample).map(|c| c.unwrap()).collect();
    assert!(
        pairs.len() >= 12,
        "expected at least 12 pairs, got {}",
        pairs.len()
    );
    assert_eq!(pairs[0].get(1).unwrap().as_str(), "800");
    assert_eq!(pairs[0].get(2).unwrap().as_str(), "845");
}

#[test]
fn fixture_r7_new_activity_yields_4_observed_slots_via_script_path() {
    let courses = script_generate(&script_sample());
    assert_eq!(courses.len(), 4);
    let civil = &courses[0];
    assert_eq!(civil.name, "民法(总则)");
    assert_eq!(civil.teacher, "张教授");
    assert_eq!(civil.room, "明法楼A101");
    assert_eq!((civil.day, civil.start_node, civil.end_node), (1, 1, 2));
    assert_eq!((civil.start_week, civil.end_week), (1, 16));
    assert!(courses
        .iter()
        .any(|c| c.name == "民法(总则)" && c.day == 4 && c.start_node == 3 && c.end_node == 4));
}

#[test]
fn fixture_unmatched_minutes_and_overflowing_bitmap_emit_no_invented_courses() {
    let unmatched = script_sample().replace("activity,1,800,940", "activity,1,801,940");
    assert_eq!(script_generate(&unmatched).len(), 3);
    let overflow = script_sample().replace("131070", "18446744073709551616");
    assert_eq!(script_generate(&overflow).len(), 0);
}

#[test]
fn fixture_code_with_out_of_class_characters_keeps_raw_name() {
    // JwEcuplScriptParser.kt:100 uses code.matches(Regex(...)) = matchEntire.
    // A code containing CJK fails matchEntire, so Kotlin keeps the rawName
    // verbatim instead of stripping the "(code)" suffix.
    let sample = script_sample();
    let base = sample.replace("民法(总则)", "民法(A1)");
    let ascii = script_generate(&base);
    assert_eq!(ascii.len(), 4);
    assert!(
        ascii
            .iter()
            .filter(|c| c.teacher == "张教授")
            .all(|c| c.name == "民法"),
        "ASCII code strips suffix"
    );
    let cjk = script_generate(&sample.replace("民法(总则)", "民法(总1)"));
    assert_eq!(cjk.len(), 4);
    assert!(
        cjk.iter()
            .filter(|c| c.teacher == "张教授")
            .all(|c| c.name == "民法(总1)"),
        "CJK code keeps rawName"
    );
    let spaced = script_generate(&sample.replace("民法(总则)", "民法(A 1)"));
    assert!(
        spaced
            .iter()
            .filter(|c| c.teacher == "张教授")
            .all(|c| c.name == "民法(A 1)"),
        "space keeps rawName"
    );
}

#[test]
fn fixture_sparse_decimal_bitmap_retains_gaps_and_date_offset() {
    let html = script_sample().replace("\"2024-02-26\",131070", "\"2024-03-04\",42");
    let all = script_generate(&html);
    let courses: Vec<&Course> = all
        .iter()
        .filter(|c| c.name == "民法(总则)" && c.day == 1)
        .collect();
    let weeks: Vec<i32> = courses
        .iter()
        .flat_map(|c| {
            let step = if c.course_type == 0 { 1 } else { 2 };
            (c.start_week..=c.end_week)
                .step_by(step)
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(weeks, vec![2, 4, 6]);
}

#[test]
fn fixture_separate_scripts_do_not_cross_pair_slots() {
    let unrelated = "<script language=\"JavaScript\">newActivity(\"bad\",\"bad\",\"x\",\"bad\",\"x\",\"bad\",\"2024-02-26\",131070);addActivityByTime(activity,7,480,525);</script>";
    let html = format!("{unrelated}{}", script_sample());
    assert_eq!(script_generate(&html).len(), 4);
}

#[test]
fn fixture_confidence_and_isolation() {
    let sample = script_sample();
    let re_activity = fancy_regex::Regex::new(&java_s(RE_NEW_ACTIVITY_8)).unwrap();
    let re_table = fancy_regex::Regex::new(&java_s(RE_COURSE_TABLE)).unwrap();
    let re_pair = fancy_regex::Regex::new(&java_s(RE_TIME_PAIR)).unwrap();
    let hits = [
        re_table.is_match(&sample).unwrap(),
        re_pair.captures_iter(&sample).count() >= 1,
        re_activity.is_match(&sample).unwrap() && sample.contains("addActivityByTime("),
        sample.contains("<script") && sample.contains("language=\"JavaScript\""),
    ]
    .iter()
    .filter(|h| **h)
    .count();
    assert!(hits >= 3, "expected confidence >= 80, hits {hits}");

    for empty in [
        "<html><body></body></html>",
        "<html><body><script>alert('hello');</script></body></html>",
    ] {
        assert!(script_generate(empty).is_empty());
        assert!(!re_table.is_match(empty).unwrap());
        assert_eq!(re_pair.captures_iter(empty).count(), 0);
        assert!(!re_activity.is_match(empty).unwrap());
    }
}

// ---- Supporting ported surface: details / hhmm / bitmap / strict org.json ----

#[test]
fn hhmm_and_bitmap_helpers_match_kotlin_boundaries() {
    assert_eq!(hhmm(800).as_deref(), Some("08:00"));
    assert_eq!(hhmm(0).as_deref(), Some("00:00"));
    assert_eq!(hhmm(2359).as_deref(), Some("23:59"));
    assert_eq!(hhmm(-1), None);
    assert_eq!(hhmm(2400), None);
    assert_eq!(hhmm(960), None);
    assert_eq!(script_parse_week_bitmap("0101"), Some((2, 4, 2)));
    assert_eq!(script_parse_week_bitmap("1"), Some((1, 1, 0)));
    assert_eq!(script_parse_week_bitmap("101"), Some((1, 3, 1)));
    assert_eq!(script_parse_week_bitmap(&"1".repeat(31)), None);
    assert_eq!(script_parse_week_bitmap("2"), None);
}

#[test]
fn details_table_requires_all_five_headers_and_finite_credit() {
    let good = "<table class=\"listTable\"><tr><td>课程序号</td><td>课程名称</td><td>教师</td><td>学分</td><td>备注</td></tr>\
                <tr><td>C9</td><td>课名</td><td>师</td><td>2.5</td><td>备注文</td></tr></table>";
    let map: IndexMap<String, Details> = details(good);
    assert_eq!(
        map.get("C9"),
        Some(&Details {
            name: "课名".into(),
            teacher: "师".into(),
            credit: 2.5,
            note: "备注文".into()
        })
    );
    let bad_credit = good.replace("2.5", "NaN");
    assert_eq!(details(&bad_credit).get("C9").unwrap().credit, 0.0);
    let missing_header = good.replace("<td>学分</td>", "<td>其它</td>");
    assert!(details(&missing_header).is_empty());
}

#[test]
fn annual_gate_predicates_follow_source_facts() {
    let source = mixed_page("13:55-14:40");
    assert!(annual_has_data(&source));
    assert!(re_list_table_contains(&source));
    let no_marshal = source.replace("table0.marshalTable(36,1,20);", "");
    assert!(!annual_has_data(&no_marshal));
}

#[test]
fn strict_object_rejects_trailing_garbage_like_org_json_constructor() {
    assert!(strict_object("{} {}").is_none());
    assert!(strict_object("{\"a\":1}x").is_none());
    assert!(strict_object("{\"a\":1} ").is_some());
    assert!(strict_object("[1]").is_none());
}

#[test]
fn nwpu_post_tables_pick_campus_then_season() {
    let page = |times: &[&str]| {
        format!(
            "<table id=\"sample-table-1\"><thead><tr><th>节次</th><th>上课时间</th></tr></thead>\
             <tbody>{}</tbody></table>",
            times
                .iter()
                .map(|t| format!("<tr><td>1</td><td>{t}</td></tr>"))
                .collect::<String>()
        )
    };
    // 长安占优 → 长安表, 与月份无关。
    let changan = page(&["长安 08:30", "长安 09:25", "友谊 08:00"]);
    let rows_jan = resolve_at(
        &changan,
        Some("nwpu_post"),
        "西北工业大学",
        &[],
        NaiveDate::from_ymd_opt(2026, 1, 10).unwrap(),
    );
    assert_eq!(rows_jan[0], (1, "08:30".into(), "09:15".into()));
    assert_eq!(rows_jan.len(), 13);
    // 友谊占优 → 夏季表(5..9月) vs 冬季表。
    let youyi = page(&["友谊 08:00", "友谊 09:00"]);
    let summer = resolve_at(
        &youyi,
        Some("nwpu_post"),
        "西北工业大学",
        &[],
        NaiveDate::from_ymd_opt(2026, 7, 1).unwrap(),
    );
    let winter = resolve_at(
        &youyi,
        Some("nwpu_post"),
        "西北工业大学",
        &[],
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
    );
    assert_eq!(summer[4], (5, "12:10".into(), "13:10".into()));
    assert_eq!(winter[4], (5, "12:10".into(), "13:00".into()));
    assert_eq!(
        summer.last().unwrap(),
        &(13, "20:40".into(), "21:25".into())
    );
    // 无表/无时间列 → 空。
    assert!(resolve_at(
        "<html></html>",
        Some("nwpu_post"),
        "",
        &[],
        NaiveDate::from_ymd_opt(2026, 7, 1).unwrap()
    )
    .is_empty());
}

#[test]
fn sues_shu2024_shsmu_static_tables_are_verbatim() {
    let sues = resolve("", Some("sues"), "", &[]);
    assert_eq!(sues.len(), 15);
    assert_eq!(sues[0], (1, "08:15".into(), "08:55".into()));
    assert_eq!(sues[14], (15, "20:20".into(), "21:00".into()));
    let shu = resolve("", Some("shu2024"), "", &[]);
    assert_eq!(shu.len(), 12);
    assert_eq!(shu[0], (1, "08:00".into(), "08:45".into()));
    assert_eq!(shu[11], (12, "20:55".into(), "21:40".into()));
    let shsmu = resolve("", Some("shsmu"), "", &[]);
    assert_eq!(shsmu.len(), 13);
    assert_eq!(shsmu, shsmu_periods());
    assert_eq!(shsmu[12], (13, "19:20".into(), "20:00".into()));
    let qz = resolve("", Some("qz_fspt"), "", &[]);
    assert_eq!(qz.len(), 12);
    assert_eq!(qz[0], (1, "08:40".into(), "09:20".into()));
    assert_eq!(qz[11], (12, "21:20".into(), "22:00".into()));
}
