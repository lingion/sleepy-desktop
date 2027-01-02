//! UndergradClock 族(shsmu/ygu)。基线 JwUndergradClockParser.kt(b356e2349)。
//! JwUndergradRoundTwoBatchFourTest 7 例 + JwShsmuConfirmedOriginTest 8 例逐字对位。
//! JwShsmuDraftOriginTest 3 例已搬入 tests/longtail_shsmu_draft_origin.rs(收口批落地)。JwImportViewModel.parseHtmlStatic
//! 帧遍历腿尚未移植, 解析/注册/草稿三腿在 imported() 内断言。

use sleepy_jw::calendar::{date_of_week, resolve_start_date, shsmu};
use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{parser_for, select_best};

fn timed(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    start: &str,
    end: &str,
) -> Course {
    let mut value = Course::new(name, room, teacher, day, sn, en, sw, ew);
    value.start_time = start.into();
    value.end_time = end.into();
    value
}

fn typed_timed(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
    start: &str,
    end: &str,
) -> Course {
    let mut value = timed(name, room, teacher, day, sn, en, sw, ew, start, end);
    value.course_type = ty;
    value
}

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
            name: "协议回归".into(),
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

fn ygu_source(nodes: &str, weeks: &str, parity: &str, room: &str, day: i32, name: &str) -> String {
    format!(
        "{{\"data\":[{{\"weekList\":[{{\"kcbVoList\":[{{\"xq\":{day},\"jcs\":\"{nodes}\",\"zcs\":\"{weeks}\",\"dsz\":\"{parity}\",\"kcmc\":\"{name}\",\"rkls\":\"王老师\",\"jsmc\":\"{room}\"}}]}}]}}]}}"
    )
}

// ─── JwUndergradRoundTwoBatchFourTest ─────────────────────

#[test]
fn shsmu_uses_pinned_monday_baseline_and_both_actual_times() {
    let source = r#"{"list":[
      {"Curriculum":"医学基础","Teacher":"王老师","ClassroomAcademy":"A","Start":"2025-09-21 08:00:00","End":"2025-09-21 09:30:00"},
      {"Curriculum":"护理学","Teacher":null,"ClassroomAcademy":null,"Start":"2025-09-22T13:30:00","End":"2025-09-22T15:00:00"}
    ]}"#;
    assert_eq!(
        vec![
            timed("医学基础", "A", "王老师", 7, 1, 2, 1, 1, "08:00", "09:30"),
            timed("护理学", "", "", 1, 6, 7, 2, 2, "13:30", "15:00"),
        ],
        imported("shsmu", source)
    );
}

#[test]
fn shsmu_keeps_complete_interval_when_only_one_endpoint_matches_school_clock() {
    let source = r#"{"list":[
      {"Curriculum":"实验一","Start":"2025-09-23 08:00:00","End":"2025-09-23 09:25:00"},
      {"Curriculum":"实验二","Start":"2025-09-23 08:05:00","End":"2025-09-23 09:30:00"},
      {"Curriculum":"实验三","Start":"2025-09-23 08:05:00","End":"2025-09-23 09:25:00"}
    ]}"#;
    assert_eq!(
        vec![
            timed("实验一", "", "", 2, 1, 2, 2, 2, "08:00", "09:25"),
            timed("实验二", "", "", 2, 1, 2, 2, 2, "08:05", "09:30"),
            timed("实验三", "", "", 2, 1, 2, 2, 2, "08:05", "09:25"),
        ],
        imported("shsmu", source)
    );
}

#[test]
fn shsmu_rejects_invalid_dates_cross_day_and_reversed_times() {
    for (start, end) in [
        ("2025-09-14 08:00:00", "2025-09-14 09:30:00"),
        ("2025-02-30 08:00:00", "2025-02-30 09:30:00"),
        ("2025-09-22 24:00:00", "2025-09-22 25:30:00"),
        ("2025-09-22 23:00:00", "2025-09-23 01:00:00"),
        ("2025-09-22 09:30:00", "2025-09-22 08:00:00"),
        ("2025-09-22 08:00:00", "2025-09-22 08:00:00"),
        ("unknown", "2025-09-22 09:30:00"),
    ] {
        let source = format!(
            "{{\"list\":[{{\"Curriculum\":\"医学\",\"Start\":\"{start}\",\"End\":\"{end}\"}}]}}"
        );
        assert_eq!(Vec::<Course>::new(), imported("shsmu", &source), "{start}");
    }
}

#[test]
fn ygu_uses_building_specific_clocks_for_third_and_fourth_periods() {
    for building in ["文科楼", "商学楼", "音艺楼", "行政楼", "操场", "理科楼"] {
        let special = building != "理科楼";
        assert_eq!(
            vec![timed(
                "医学",
                &format!("{building}201"),
                "王老师",
                7,
                3,
                4,
                1,
                8,
                if special { "10:05" } else { "10:20" },
                if special { "11:40" } else { "12:00" },
            )],
            parser_for(
                "ygu",
                &ygu_source("3,4", "1-8", "", &format!("{building} 201"), 7, "医学")
            )
            .unwrap()
            .courses,
            "{building}"
        );
    }
}

#[test]
fn ygu_does_not_broaden_sparse_periods_or_weeks() {
    assert_eq!(
        vec![
            typed_timed(
                "医学",
                "文科楼201",
                "王老师",
                7,
                3,
                3,
                1,
                1,
                1,
                "10:05",
                "10:50"
            ),
            typed_timed(
                "医学",
                "文科楼201",
                "王老师",
                7,
                3,
                3,
                3,
                3,
                1,
                "10:05",
                "10:50"
            ),
            typed_timed(
                "医学",
                "文科楼201",
                "王老师",
                7,
                3,
                3,
                7,
                7,
                1,
                "10:05",
                "10:50"
            ),
            typed_timed(
                "医学",
                "文科楼201",
                "王老师",
                7,
                5,
                5,
                1,
                1,
                1,
                "14:00",
                "14:45"
            ),
            typed_timed(
                "医学",
                "文科楼201",
                "王老师",
                7,
                5,
                5,
                3,
                3,
                1,
                "14:00",
                "14:45"
            ),
            typed_timed(
                "医学",
                "文科楼201",
                "王老师",
                7,
                5,
                5,
                7,
                7,
                1,
                "14:00",
                "14:45"
            ),
        ],
        parser_for(
            "ygu",
            &ygu_source("3,5", "1,3,7", "单", "文科楼201", 7, "医学")
        )
        .unwrap()
        .courses
    );
}

#[test]
fn ygu_rejects_unmapped_clocks_and_malformed_bounds() {
    let sources = [
        ygu_source("12", "1-8", "", "文科楼201", 7, "医学"),
        ygu_source("0", "1-8", "", "文科楼201", 7, "医学"),
        ygu_source("4-3", "1-8", "", "文科楼201", 7, "医学"),
        ygu_source("3", "8-1", "", "文科楼201", 7, "医学"),
        ygu_source("3", "0,8", "", "文科楼201", 7, "医学"),
        ygu_source("3", "367", "", "文科楼201", 7, "医学"),
        ygu_source("3", "1-8", "", "文科楼201", 8, "医学"),
        ygu_source("3", "1-8", "未知", "文科楼201", 7, "医学"),
        ygu_source("3", "1-8", "", "文科楼201", 7, ""),
        ygu_source("3", "", "", "文科楼201", 7, "医学"),
        "{}".to_string(),
        "{\"data\":[{\"weekList\":[]}]}".to_string(),
        "not json".to_string(),
    ];
    for source in sources {
        assert_eq!(Vec::<Course>::new(), imported("ygu", &source), "{source}");
    }
}

#[test]
fn shsmu_calendar_uses_the_same_reference_date_as_its_course_weeks() {
    assert_eq!(
        "2025-09-15",
        resolve_start_date("{\"list\":[]}", Some("shsmu"), "2026-09-07")
    );
}

// ─── JwShsmuConfirmedOriginTest ───────────────────────────

const CAPTURE: &str = r#"{"sleepyShsmuCapture":true,"rangeStart":"2026-10-12","rangeEnd":"2026-10-18","list":[{"Curriculum":"解剖学","Start":"2026-10-13T08:00:00","End":"2026-10-13T09:30:00","Teacher":"张老师","ClassroomAcademy":"实验室"}]}"#;

fn origin(source: &str) -> String {
    resolve_start_date(source, Some("shsmu"), "")
}

fn parse(source: &str) -> Vec<Course> {
    imported("shsmu", source)
}

fn actual_date(origin: &str, course: &Course) -> chrono::NaiveDate {
    date_of_week(origin, course.start_week, course.day).unwrap()
}

fn bind(date: &str, basis: shsmu::Basis) -> String {
    shsmu::bind(CAPTURE, date, basis).unwrap()
}

fn with_fields(source: &str, fields: &[(&str, &str)]) -> String {
    let mut root = sleepy_jw::orgjson::strict_object(source).unwrap();
    for (key, value) in fields {
        root.insert(
            (*key).to_string(),
            serde_json::Value::String((*value).to_string()),
        );
    }
    serde_json::Value::Object(root).to_string()
}

#[test]
fn selected_week_does_not_become_week_one() {
    assert_eq!("", origin(CAPTURE));
    assert!(parse(CAPTURE).is_empty());
}

#[test]
fn old_inferred_monday_is_rejected_without_confirmed_basis() {
    let bad = with_fields(CAPTURE, &[("semesterStartDate", "2026-10-12")]);
    assert_eq!("", origin(&bad));
    assert!(parse(&bad).is_empty());
}

#[test]
fn selected_date_range_is_not_an_accepted_calendar_basis() {
    let bad = with_fields(
        CAPTURE,
        &[
            ("semesterStartDate", "2026-10-12"),
            ("semesterStartBasis", "selected-date-range"),
        ],
    );
    assert_eq!("", origin(&bad));
    assert!(parse(&bad).is_empty());
}

#[test]
fn confirmed_semester_origin_gives_week_six_and_preserves_all_actual_fields() {
    let source = bind("2026-09-07", shsmu::Basis::UserConfirmed);
    let courses = parse(&source);
    assert_eq!(1, courses.len());
    let course = &courses[0];
    assert_eq!("2026-09-07", origin(&source));
    assert_eq!(6, course.start_week);
    assert_eq!(
        chrono::NaiveDate::from_ymd_opt(2026, 10, 13).unwrap(),
        actual_date(&origin(&source), course)
    );
    assert_eq!("08:00", course.start_time);
    assert_eq!("09:30", course.end_time);
    assert_eq!("张老师", course.teacher);
    assert_eq!("实验室", course.room);
    assert_eq!("解剖学", course.name);
    assert_eq!(2, course.day);
    assert_eq!(1, course.start_node);
    assert_eq!(2, course.end_node);
    assert_eq!(6, course.end_week);
    assert_eq!(0, course.course_type);
}

#[test]
fn existing_table_date_is_an_explicit_independent_calendar_origin() {
    let source = bind("2026-09-14", shsmu::Basis::ExistingTable);
    let courses = parse(&source);
    assert_eq!(1, courses.len());
    assert_eq!(5, courses[0].start_week);
    assert_eq!(
        chrono::NaiveDate::from_ymd_opt(2026, 10, 13).unwrap(),
        actual_date(&origin(&source), &courses[0])
    );
}

#[test]
fn changing_first_week_rebases_courses_without_moving_lesson_dates() {
    let source = bind("2026-09-07", shsmu::Basis::UserConfirmed);
    let courses = parse(&source);
    let rebased = shsmu::rebase(&courses, "2026-09-07", "2026-09-14").unwrap();
    assert_eq!(1, rebased.len());
    assert_eq!(5, rebased[0].start_week);
    assert_eq!(
        actual_date("2026-09-07", &courses[0]),
        actual_date("2026-09-14", &rebased[0])
    );
    let mut expected = courses[0].clone();
    expected.start_week = 5;
    expected.end_week = 5;
    assert_eq!(expected, rebased[0]);
}

#[test]
fn confirmed_origin_after_captured_lesson_is_rejected() {
    assert!(shsmu::bind(CAPTURE, "2026-10-19", shsmu::Basis::UserConfirmed).is_err());
}

#[test]
fn historical_unmarked_payload_retains_its_pinned_source_baseline() {
    let mut root = sleepy_jw::orgjson::strict_object(CAPTURE).unwrap();
    root.remove("sleepyShsmuCapture");
    let list = root.get_mut("list").unwrap().as_array_mut().unwrap();
    let item = list[0].as_object_mut().unwrap();
    item.insert(
        "Start".into(),
        serde_json::Value::String("2025-09-16T08:00:00".into()),
    );
    item.insert(
        "End".into(),
        serde_json::Value::String("2025-09-16T09:30:00".into()),
    );
    let old = serde_json::Value::Object(root).to_string();
    assert_eq!("2025-09-15", origin(&old));
    let courses = parse(&old);
    assert_eq!(1, courses.len());
    assert_eq!(1, courses[0].start_week);
}
