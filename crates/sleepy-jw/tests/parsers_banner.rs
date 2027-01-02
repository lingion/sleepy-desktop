//! JwBannerParserTest.kt(171 行)直译: Ellucian Banner 课表解析、周次与起始日期。

use chrono::{Duration, NaiveDate};
use sleepy_jw::calendar::resolve_start_date;
use sleepy_jw::course::Course;
use sleepy_jw::parsers::banner;
use sleepy_jw::registry::{parser_for, select_best};

const REGISTERED: &str = "**Registered**";

const LECTURE: &str = "<tr><td>10:00 am - 10:50 am</td><td>MWF</td><td>Hall</td>
        <td>Sep 06, 2023 - Sep 12, 2023</td><td>Lecture</td><td></td></tr>";

const FIXTURE: &str = r#"
            <html><body>
            <table summary="This layout table is used to present the schedule course detail">
              <caption>Introduction to Programming. - COMP 202 - 001</caption>
              <tr><td>202309</td><td>12345</td><td>**Registered** on Aug 15, 2023</td><td>Smith, John</td>
                  <td>Standard Letter-Graded</td><td>3.000</td><td>Undergraduate</td><td>Downtown Campus</td></tr>
            </table>
            <table summary="This table lists the scheduled meeting times and assigned instructors for this class..">
              <tr><td>10:00 am - 10:50 am</td><td>MWF</td><td>Burnside Hall 1B39</td>
                  <td>Sep 04, 2023 - Dec 08, 2023</td><td>Lecture</td><td>Smith, John</td></tr>
            </table>

            <table summary="This layout table is used to present the schedule course detail">
              <caption>Calculus II. - MATH 141 - 002</caption>
              <tr><td>202309</td><td>23456</td><td>**Registered** on Aug 10, 2023</td><td></td><td></td>
                  <td>Lee, Anna</td><td>Standard Letter-Graded</td><td>4.000</td><td>Undergraduate</td><td>Downtown Campus</td></tr>
            </table>
            <table summary="This table lists the scheduled meeting times and assigned instructors for this class..">
              <tr><td>1:05 pm - 2:25 pm</td><td>TR</td><td>Leacock 132</td>
                  <td>Sep 05, 2023 - Oct 19, 2023</td><td>Lecture</td><td>Lee, Anna</td></tr>
            </table>

            <table summary="This layout table is used to present the schedule course detail">
              <caption>Organic Chemistry. - CHEM 212 - 001</caption>
              <tr><td>202309</td><td>34567</td><td>Waitlisted on Aug 20, 2023</td><td>Nguyen, T.</td>
                  <td>Standard Letter-Graded</td><td>4.000</td><td>Undergraduate</td><td>Downtown Campus</td></tr>
            </table>
            <table summary="This table lists the scheduled meeting times and assigned instructors for this class..">
              <tr><td>09:35 am - 10:55 am</td><td>TR</td><td>Otto Maass 10</td>
                  <td>Sep 05, 2023 - Dec 07, 2023</td><td>Lecture</td><td>Nguyen, T.</td></tr>
            </table>

            <table summary="This layout table is used to present the schedule course detail">
              <caption>Independent Study. - HIST 480 - 001</caption>
              <tr><td>202309</td><td>45678</td><td>**Registered** on Aug 18, 2023</td><td>Patel, R.</td>
                  <td>Satisfactory/Unsatisfactory</td><td>1.000</td><td>Undergraduate</td><td>Downtown Campus</td></tr>
            </table>
            <table summary="This table lists the scheduled meeting times and assigned instructors for this class..">
              <tr><td>TBA</td><td>F</td><td>TBA</td>
                  <td>Sep 11, 2023 - Dec 01, 2023</td><td>Independent Study</td><td>Patel, R.</td></tr>
            </table>
            </body></html>
"#;

fn detail(name: &str, status: &str) -> String {
    format!(
        "<table summary=\"schedule course detail\"><caption>{name} - TEST 100 - 001</caption>\n<tr><td>202309</td><td>12345</td><td>{status}</td><td>Smith</td>\n<td>Standard</td><td>3.000</td><td>Undergraduate</td><td>Campus</td></tr></table>"
    )
}

fn meetings(rows: &str) -> String {
    format!("<table summary=\"scheduled meeting times\">{rows}</table>")
}

fn course(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    start_week: i32,
    end_week: i32,
    start_time: &str,
    end_time: &str,
    credit: f32,
    note: &str,
) -> Course {
    let mut built = Course::new(name, room, teacher, day, 1, 2, start_week, end_week);
    built.start_time = start_time.to_string();
    built.end_time = end_time.to_string();
    built.credit = credit;
    built.note = note.to_string();
    built
}

fn distinct_names(courses: &[Course]) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for course in courses {
        if !out.contains(&course.name.as_str()) {
            out.push(course.name.as_str());
        }
    }
    out
}

#[test]
fn parses_registered_courses_splits_multi_day_and_computes_relative_weeks() {
    let courses = parser_for("banner", FIXTURE)
        .expect("banner is registered")
        .courses;
    assert_eq!(
        vec![
            course(
                "Introduction to Programming",
                "Burnside Hall 1B39",
                "Smith, John",
                1,
                1,
                14,
                "10:00",
                "10:50",
                3.0,
                "Lecture"
            ),
            course(
                "Introduction to Programming",
                "Burnside Hall 1B39",
                "Smith, John",
                3,
                1,
                14,
                "10:00",
                "10:50",
                3.0,
                "Lecture"
            ),
            course(
                "Introduction to Programming",
                "Burnside Hall 1B39",
                "Smith, John",
                5,
                1,
                14,
                "10:00",
                "10:50",
                3.0,
                "Lecture"
            ),
            course(
                "Calculus II",
                "Leacock 132",
                "Lee, Anna",
                2,
                1,
                7,
                "13:05",
                "14:25",
                4.0,
                "Lecture"
            ),
            course(
                "Calculus II",
                "Leacock 132",
                "Lee, Anna",
                4,
                1,
                7,
                "13:05",
                "14:25",
                4.0,
                "Lecture"
            ),
        ],
        courses,
    );
}

#[test]
fn confidence_and_matched_features_require_both_banner_anchor_tables() {
    assert_eq!(90, banner::confidence(FIXTURE));
    assert_eq!(
        vec![
            "banner:course-detail-table".to_string(),
            "banner:meeting-times-table".to_string(),
        ],
        banner::matched_features(FIXTURE),
    );

    let only_course_table = r#"<table summary="This layout table is used to present the schedule course detail"><caption>X. - Y 1 - 1</caption><tr><td>1</td></tr></table>"#;
    assert_eq!(55, banner::confidence(only_course_table));
    assert!(banner::generate(only_course_table).is_empty());

    assert_eq!(
        0,
        banner::confidence("<html><body>not banner at all</body></html>")
    );
}

#[test]
fn missing_schedule_does_not_steal_next_courses_rows() {
    let lab = LECTURE.replace("MWF", "T").replace("Hall", "Lab");
    let html = format!(
        "{}{}{}",
        detail("Missing", REGISTERED),
        detail("Science", REGISTERED),
        meetings(&format!("{LECTURE}{lab}")),
    );
    let courses = banner::generate(&html);
    assert_eq!(vec!["Science"], distinct_names(&courses));
    assert_eq!(
        vec!["Hall", "Hall", "Hall", "Lab"],
        courses.iter().map(|c| c.room.as_str()).collect::<Vec<_>>(),
    );
    assert!(courses.iter().all(|c| c.teacher == "Smith"));
}

#[test]
fn clips_each_weekday_to_the_inclusive_date_range() {
    let html = format!("{}{}", detail("Science", REGISTERED), meetings(LECTURE));
    let courses = banner::generate(&html);
    assert_eq!(
        vec![(1, 2, 2), (3, 1, 1), (5, 1, 1)],
        courses
            .iter()
            .map(|c| (c.day, c.start_week, c.end_week))
            .collect::<Vec<_>>(),
    );
}

#[test]
fn parses_saint_marys_type_column_and_day_first_dates() {
    let row = "<tr><td>Class</td><td>4:00 pm - 5:15 pm</td><td>TR</td>
            <td>Loyola Academic 273</td><td>03-SEP-2014 - 18-DEC-2014</td>
            <td>Lecture</td><td>Corrigan (P)</td></tr>";
    let html = format!("{}{}", detail("Business", REGISTERED), meetings(row));
    assert_eq!(
        "2014-09-01",
        resolve_start_date(&html, Some("banner"), "2020-01-01")
    );

    let courses = banner::generate(&html);
    let tuesday = course(
        "Business",
        "Loyola Academic 273",
        "Corrigan",
        2,
        2,
        16,
        "16:00",
        "17:15",
        3.0,
        "Lecture",
    );
    let thursday = Course {
        day: 4,
        start_week: 1,
        ..tuesday.clone()
    };
    assert_eq!(vec![tuesday, thursday], courses);
}

#[test]
fn limits_both_single_rows_and_the_combined_schedule_to_366_weeks() {
    let monday = NaiveDate::from_ymd_opt(2023, 9, 4).expect("valid monday");
    let last_sunday = (monday + Duration::weeks(366) - Duration::days(1))
        .format("%b %d, %Y")
        .to_string();
    let too_late = (monday + Duration::weeks(366))
        .format("%b %d, %Y")
        .to_string();
    let row = |start: &str, end: &str| {
        LECTURE
            .replace("MWF", "M")
            .replace("Sep 06, 2023 - Sep 12, 2023", &format!("{start} - {end}"))
    };
    let valid = row("Sep 04, 2023", &last_sunday);
    let invalid = row("Sep 04, 2023", &too_late);

    let html = format!(
        "{}{}",
        detail("Science", REGISTERED),
        meetings(&format!("{valid}{invalid}")),
    );
    let courses = banner::generate(&html);
    assert_eq!(1, courses.len());
    assert_eq!(366, courses[0].end_week);
    assert_eq!("2023-09-04", resolve_start_date(&html, Some("banner"), ""));

    for rows in [
        invalid.clone(),
        format!("{valid}{}", row(&too_late, &too_late)),
    ] {
        let rejected = format!("{}{}", detail("Science", REGISTERED), meetings(&rows));
        assert!(banner::generate(&rejected).is_empty());
        assert_eq!("", resolve_start_date(&rejected, Some("banner"), ""));
    }
}

#[test]
fn reads_every_row_and_resets_the_course_at_an_inactive_detail() {
    let lab = LECTURE.replace("MWF", "T").replace("Hall", "Lab");
    let html = format!(
        "{}{}{}{}",
        detail("Science", "Web Registered on Aug 01, 2023"),
        meetings(&format!("{LECTURE}{lab}")),
        detail("Inactive", "Pending"),
        meetings(&lab.replace("Lab", "Other")),
    );
    let courses = banner::generate(&html);
    assert_eq!(
        vec!["Hall", "Hall", "Hall", "Lab"],
        courses.iter().map(|c| c.room.as_str()).collect::<Vec<_>>(),
    );
    assert_eq!(
        vec![1, 3, 5, 2],
        courses.iter().map(|c| c.day).collect::<Vec<_>>(),
    );
}

#[test]
fn excludes_unregistered_and_unscheduled_rows_before_choosing_week_one() {
    for status in ["Pending", "Not Registered", "Waitlisted", "Dropped", ""] {
        let html = format!("{}{}", detail("Pending", status), meetings(LECTURE));
        assert!(banner::generate(&html).is_empty(), "{status}");
    }

    let early = LECTURE.replace("Sep 06", "Aug 01");
    let rows = format!(
        "{}{}{}{}{}{}",
        early.replace("MWF", "TBA"),
        early.replace("10:00 am - 10:50 am", "TBA"),
        early.replace("10:00 am", "13:00 am"),
        early.replace("10:00 am", "11:00 am"),
        early.replace("Aug 01", "Feb 30"),
        LECTURE.replace("Sep 12", "Sep 06"),
    );
    let html = format!("{}{}", detail("Science", REGISTERED), meetings(&rows));
    let courses = banner::generate(&html);
    assert_eq!(1, courses.len());
    let only = &courses[0];
    assert_eq!(3, only.day);
    assert_eq!(1, only.start_week);
    assert!(only.has_actual_time());
}

#[test]
fn select_best_picks_banner_when_declared() {
    let (courses, attempts) = select_best(FIXTURE, Some("banner"));
    assert_eq!(banner::generate(FIXTURE), courses);
    assert!(!courses.is_empty());
    assert!(attempts
        .iter()
        .any(|attempt| attempt.ty.as_deref() == Some("banner") && attempt.confidence == 90));
}
