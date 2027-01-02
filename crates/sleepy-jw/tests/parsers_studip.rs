//! JwStudIpParserTest.kt(143 行, 9 个 @Test)直译: Stud.IP 个人课表解析、周次与起始日期。

use sleepy_jw::calendar::{resolve_start_date, resolve_week_count};
use sleepy_jw::course::Course;
use sleepy_jw::parsers::studip;
use sleepy_jw::registry::parser_for;

const WRAPPER: &str = r##"{"sleepyStudIp":true,"semesterBegin":1694390400,"semesterEnd":1702853999,"schedule":SCHEDULE}"##;

const WRAPPED_ZERO_BASED: &str = r##"
            {
              "sleepyStudIp": true, "semesterBegin":1694390400, "semesterEnd":1702853999,
              "schedule": {
                "0": {
                  "e1": {"start":1000,"end":1130,
                    "content":"01-123 Einführung in die Informatik (Mustermann, Weber et al.)",
                    "title":"Vorlesung(Raum 101)", "color":"#4e89c1", "type":"sem"}
                },
                "2": {
                  "e2": {"start":1400,"end":1530,
                    "content":"Seminar Datenbanken (Lehmann)",
                    "title":"Seminar", "color":"#4e89c1", "type":"sem"},
                  "e3": {"start":1600,"end":1700,
                    "content":"99-000 Vorgemerkt (Niemand)",
                    "title":"Vorlesung(Raum 999)", "color":"#4e89c1", "type":"virtual"}
                }
              }
            }
"##;

const RAW_SCHEDULE: &str = r##"
            {
              "4": {
                "e1": {"start":915,"end":1045,
                  "content":"Praktikum Softwaretechnik (Prof. Fischer, Dr. Wagner et al.)",
                  "title":"Praktikum(Hörsaal 1), (Labor 2)", "color":"#ff0000", "type":"sem"}
              }
            }
"##;

fn course(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    start_week: i32,
    end_week: i32,
    start_time: &str,
    end_time: &str,
) -> Course {
    let mut built = Course::new(name, room, teacher, day, 1, 2, start_week, end_week);
    built.start_time = start_time.to_string();
    built.end_time = end_time.to_string();
    built
}

fn wrap(schedule: &str) -> String {
    WRAPPER.replace("SCHEDULE", schedule)
}

fn parse_courses(source: &str) -> Vec<Course> {
    parser_for("studip", source)
        .expect("studip is registered")
        .courses
}

#[test]
fn parses_wrapped_zero_based_schedule_filters_virtual_and_splits_content_title() {
    assert_eq!(
        vec![
            course(
                "Einführung in die Informatik",
                "Raum 101",
                "Mustermann, Weber et al.",
                1,
                1,
                14,
                "10:00",
                "11:30",
            ),
            course(
                "Seminar Datenbanken",
                "",
                "Lehmann",
                3,
                1,
                14,
                "14:00",
                "15:30"
            ),
        ],
        parse_courses(WRAPPED_ZERO_BASED),
    );
}

#[test]
fn sparse_days_and_monday_array_use_core_numbering() {
    let bucket = r#"{"id":{"start":915,"end":1045,"content":"Mathe","title":"","type":"sem"}}"#;
    let parse = |schedule: &str| parse_courses(&wrap(schedule));
    assert_eq!(
        3,
        parse(&format!(r#"{{"1":[],"2":{bucket}}}"#)).single().day
    );
    assert_eq!(1, parse(&format!("[{bucket}]")).single().day);
    assert_eq!(7, parse(&format!(r#"{{"6":{bucket}}}"#)).single().day);
    assert!(parse(&format!(r#"{{"7":{bucket}}}"#)).is_empty());
    assert!(parse(&format!(r#"{{"0":{bucket},"7":[]}}"#)).is_empty());
}

#[test]
fn missing_dates_and_raw_schedules_are_rejected() {
    assert!(studip::generate(RAW_SCHEDULE).is_empty());
    let missing = r#"{"sleepyStudIp":true,"schedule":SCHEDULE}"#.replace("SCHEDULE", RAW_SCHEDULE);
    assert!(studip::generate(&missing).is_empty());
    assert_eq!(
        "",
        resolve_start_date(&missing, Some("studip"), "2026-09-07")
    );
    assert_eq!(0, resolve_week_count(&missing, Some("studip"), ""));
}

#[test]
fn clips_partial_weeks_across_berlin_summer_time_change() {
    let json = r#"{"sleepyStudIp":true,"schedule":SCHEDULE,
            "semesterBegin":1711753200,"semesterEnd":1712872799}"#
        .replace("SCHEDULE", RAW_SCHEDULE);
    let course = studip::generate(&json)
        .into_iter()
        .next()
        .expect("one course");
    assert_eq!(
        "2024-03-25",
        resolve_start_date(&json, Some("studip"), "2026-09-07")
    );
    assert_eq!(3, resolve_week_count(&json, Some("studip"), ""));
    assert_eq!("Hörsaal 1/Labor 2", course.room);
    assert_eq!(5, course.day);
    assert_eq!(2, course.start_week);
    assert_eq!(2, course.end_week);
}

#[test]
fn computes_real_week_count_when_semester_bounds_provided() {
    let json = r#"
            {"sleepyStudIp":true,"schedule":{"0":{"e1":{"start":800,"end":930,
              "content":"Mathematik I (Prof. Klein)","title":"(Raum A)","type":"sem"}}},
             "semesterBegin":1694383200,"semesterEnd":1702853999}
        "#;
    let course = parse_courses(json).into_iter().next().expect("one course");
    assert_eq!("2023-09-11", resolve_start_date(json, Some("studip"), ""));
    assert_eq!(1, course.start_week);
    assert_eq!(14, course.end_week);
}

#[test]
fn rejects_invalid_times_and_malformed_json_gracefully() {
    let bad_time = r#"{"sleepyStudIp":true,"semesterBegin":1694390400,"semesterEnd":1702853999,"schedule":{"0":{"e1":{
            "start":2500,"end":2600,"content":"X (Y)","title":"(Z)","type":"sem"}}}}"#;
    assert!(parse_courses(bad_time).is_empty());
    assert!(parse_courses("not json at all").is_empty());
    assert!(parse_courses("{}").is_empty());
}

#[test]
fn confidence_is_requires_dated_wrapper() {
    assert_eq!(90, studip::confidence(WRAPPED_ZERO_BASED));
    assert_eq!(0, studip::confidence(RAW_SCHEDULE));
    assert_eq!(0, studip::confidence(r#"{"foo":"bar"}"#));
    assert_eq!(0, studip::confidence("<html></html>"));
}

#[test]
fn split_content_handles_missing_number_prefix_and_missing_teacher_parens() {
    assert_eq!(
        ("Mathe".to_string(), "Prof. X".to_string()),
        studip::split_content("Mathe (Prof. X)"),
    );
    assert_eq!(
        ("Mathe".to_string(), "Prof. X".to_string()),
        studip::split_content("01-9 Mathe (Prof. X)"),
    );
    assert_eq!(
        ("Mathe".to_string(), String::new()),
        studip::split_content("Mathe")
    );
}

#[test]
fn extract_rooms_joins_multiple_paren_groups_and_handles_empty_title() {
    assert_eq!(
        "Raum A/Raum B",
        studip::extract_rooms("Vorlesung(Raum A), (Raum B)"),
    );
    assert_eq!("", studip::extract_rooms("Vorlesung"));
    assert_eq!("", studip::extract_rooms(""));
}
