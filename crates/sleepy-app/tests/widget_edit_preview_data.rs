use chrono::{Datelike, NaiveDate, NaiveDateTime};
use sleepy_app::host::float_runtime::{apply_prefs_to_forms, edit_preview_forms};
use sleepy_app::render::strings::resolve_string_locale;
use sleepy_app::widgets::forms::WidgetFamily;
use sleepy_app::widgets::instance_data::{assemble_widget_forms, WidgetWeekSource};
use sleepy_app::widgets::week_display::{resolve, NearestBusyDayTrigger};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
use sleepy_core::time_table::DEFAULT_TIME_JSON;

fn now() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 9, 7)
        .unwrap()
        .and_hms_opt(20, 0, 0)
        .unwrap()
}

fn source(courses: Vec<Course>, enabled: bool) -> WidgetWeekSource {
    let table = TimeTable {
        id: 7,
        start_date: now().date().to_string(),
        max_week: 16,
        time_json: DEFAULT_TIME_JSON.to_owned(),
        ..Default::default()
    };
    WidgetWeekSource {
        display: resolve(
            &table.start_date,
            table.max_week,
            now(),
            &courses,
            &table.time_json,
            enabled,
            &[],
            NearestBusyDayTrigger::AfterClasses,
        ),
        table,
        courses,
        transfers: Vec::new(),
        period_table: None,
    }
}

fn course(id: i64, day: i32) -> Course {
    Course {
        id,
        table_id: 7,
        group_id: format!("real-{id}"),
        course_name: format!("Real course {id}"),
        day,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        ..Default::default()
    }
}

#[test]
fn today_preview_forces_nearest_busy_day_without_changing_preferences() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_nearest_busy_day(false);
    prefs.set_nearest_busy_day_widget_today(false);
    let source = source(vec![course(10, 3)], false);
    let forms = edit_preview_forms(Some(&source), WidgetFamily::Today, now(), &prefs, true);
    assert_eq!(forms.today.date, now().date() + chrono::Duration::days(2));
    assert_eq!(forms.today.courses, source.courses);
    assert!(!forms.today.is_today);
    assert!(forms.today.is_dark);
    assert!(!prefs.is_nearest_busy_day());
    assert!(!prefs.is_nearest_busy_day_widget_today());
}

#[test]
fn today_preview_keeps_todays_courses_after_classes_even_if_display_jumps() {
    let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    let source = source(vec![course(10, 1), course(11, 3)], true);
    assert_ne!(source.display.target_date, now().date());
    let forms = edit_preview_forms(
        Some(&source),
        WidgetFamily::TodaySmall,
        now(),
        &prefs,
        false,
    );
    assert_eq!(forms.today.date, now().date());
    assert_eq!(forms.today.courses, [course(10, 1)]);
    assert!(forms.today.is_today);
}

#[test]
fn today_preview_empty_source_uses_localized_samples_and_default_periods() {
    // 安卓 values 默认资源及五张语言表，共六套资源配置；默认资源使用简体中文。
    for locale in ["", "zh-CN", "zh-TW", "en", "ja", "es"] {
        let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        prefs.set_language(locale);
        for source in [None, Some(source(Vec::new(), false))] {
            let forms = edit_preview_forms(
                source.as_ref(),
                WidgetFamily::TodayWide,
                now(),
                &prefs,
                true,
            );
            let data = forms.today;
            assert_eq!(
                data.courses.iter().map(|c| c.id).collect::<Vec<_>>(),
                [-1, -2]
            );
            assert_eq!(
                data.courses[0].course_name,
                resolve_string_locale("widget_preview_sample_math", locale)
            );
            assert_eq!(
                data.courses[1].room,
                resolve_string_locale("widget_preview_sample_english_room", locale)
            );
            assert_eq!(data.courses[0].table_id, -1);
            assert_eq!(
                data.courses[0].day,
                now().weekday().number_from_monday() as i32
            );
            assert_eq!(
                (
                    data.courses[0].start_node,
                    data.courses[0].step,
                    data.courses[0].end_week
                ),
                (1, 2, 16)
            );
            assert_eq!((data.courses[1].start_node, data.courses[1].step), (3, 2));
            assert_eq!(data.time_json, DEFAULT_TIME_JSON);
            assert!(data.has_table);
            assert_eq!(data.is_dark, source.is_some());
        }
    }
}

#[test]
fn two_day_preview_keeps_nonempty_normal_data_before_trying_nearest() {
    let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    for busy_day in [1, 2] {
        let source = source(vec![course(10, busy_day), course(11, 3)], false);
        let forms = edit_preview_forms(Some(&source), WidgetFamily::TwoDay, now(), &prefs, true);
        assert_eq!(forms.two_day.days[0].date, now().date());
        assert_eq!(
            forms.two_day.days[1].date,
            now().date() + chrono::Duration::days(1)
        );
        assert_eq!(
            forms.two_day.days[(busy_day - 1) as usize].courses,
            [course(10, busy_day)]
        );
        assert!(forms.two_day.days[(2 - busy_day) as usize]
            .courses
            .is_empty());
        assert!(forms.two_day.is_dark);
    }
}

#[test]
fn two_day_preview_retries_nearest_only_when_both_normal_days_are_empty() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_nearest_busy_day(false);
    prefs.set_nearest_busy_day_widget_two_day(false);
    prefs.set_theme_key("custom:preview");
    let source = source(vec![course(10, 3), course(11, 5)], false);
    let forms = edit_preview_forms(Some(&source), WidgetFamily::TwoDayWide, now(), &prefs, true);
    assert_eq!(
        forms
            .two_day
            .days
            .iter()
            .map(|d| d.date)
            .collect::<Vec<_>>(),
        [
            now().date() + chrono::Duration::days(2),
            now().date() + chrono::Duration::days(4),
        ]
    );
    assert_eq!(forms.two_day.days[0].courses, [course(10, 3)]);
    assert_eq!(forms.two_day.days[1].courses, [course(11, 5)]);
    assert_eq!(
        forms.two_day.week_display_status,
        sleepy_app::widgets::models::WeekDisplayStatus::Normal
    );
    assert!(forms.two_day.is_dark);
    assert_eq!(forms.two_day.theme_key, "custom:preview");
    assert!(!prefs.is_nearest_busy_day());
    assert!(!prefs.is_nearest_busy_day_widget_two_day());
}

#[test]
fn two_day_retry_preserves_transfers_cross_week_projection_and_each_days_periods() {
    let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    let mut first = course(10, 3);
    first.end_week = 1;
    let mut second = course(11, 1);
    second.start_week = 2;
    second.end_week = 2;
    let mut source = source(vec![first, second], false);
    source
        .transfers
        .push(sleepy_core::prefs::holiday::HolidayTransferEntry {
            source_date: now().date() + chrono::Duration::days(2),
            target_date: now().date() + chrono::Duration::days(3),
            segment_id: "transfer".to_owned(),
        });
    source.period_table = Some(sleepy_core::model::PeriodTable {
        id: 9, time_json: DEFAULT_TIME_JSON.to_owned(),
        combo_schedule_json: r#"{"publicSchedules":[{"name":"special","startDate":"2026-09-10","endDate":"2026-09-10","timeSlots":[{"number":1,"startTime":"07:00","endTime":"07:45"}]}]}"#.to_owned(),
        ..Default::default()
    });
    source.table.period_table_id = Some(9);
    let forms = edit_preview_forms(
        Some(&source),
        WidgetFamily::TwoDaySmall,
        now(),
        &prefs,
        false,
    );
    assert_eq!(forms.two_day.days[0].date.to_string(), "2026-09-10");
    assert_eq!(forms.two_day.days[1].date.to_string(), "2026-09-14");
    assert_eq!(forms.two_day.days[0].courses[0].id, 10);
    assert_eq!(forms.two_day.days[1].courses[0].id, 11);
    assert!(forms.two_day.days[0].time_json.contains("07:00"));
    assert!(forms.two_day.days[1].time_json.contains("08:00"));
    assert!(!forms.two_day.days[1].time_json.contains("07:00"));
}

#[test]
fn two_day_retry_with_one_busy_day_uses_the_following_calendar_day() {
    let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    let mut source = source(vec![course(10, 3)], false);
    source.table.max_week = 1;
    let forms = edit_preview_forms(Some(&source), WidgetFamily::TwoDay, now(), &prefs, false);
    assert_eq!(forms.two_day.days[0].date.to_string(), "2026-09-09");
    assert_eq!(forms.two_day.days[1].date.to_string(), "2026-09-10");
    assert_eq!(forms.two_day.days[0].courses[0].id, 10);
    assert!(forms.two_day.days[1].courses.is_empty());
}

#[test]
fn two_day_preview_final_fallback_uses_localized_samples_then_empty_tomorrow() {
    for locale in ["", "zh-CN", "zh-TW", "en", "ja", "es"] {
        let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        prefs.set_language(locale);
        prefs.set_theme_key("custom:preview");
        for source in [None, Some(source(Vec::new(), false))] {
            let forms =
                edit_preview_forms(source.as_ref(), WidgetFamily::TwoDay, now(), &prefs, true);
            let data = forms.two_day;
            assert!(data.has_table);
            assert_eq!(data.days.len(), 2);
            assert_eq!(data.days[0].date, now().date());
            assert_eq!(
                data.days[0].courses[0].course_name,
                resolve_string_locale("widget_preview_sample_math", locale)
            );
            assert_eq!(data.days[0].courses[0].id, -1);
            assert_eq!(data.days[0].courses[1].id, -2);
            for (course, name_key, room_key) in [
                (
                    &data.days[0].courses[0],
                    "widget_preview_sample_math",
                    "widget_preview_sample_math_room",
                ),
                (
                    &data.days[0].courses[1],
                    "widget_preview_sample_english",
                    "widget_preview_sample_english_room",
                ),
            ] {
                assert_eq!(course.course_name, resolve_string_locale(name_key, locale));
                assert_eq!(course.room, resolve_string_locale(room_key, locale));
                assert_ne!(course.course_name, name_key);
                assert_ne!(course.room, room_key);
            }
            assert_eq!(data.days[1].date, now().date() + chrono::Duration::days(1));
            assert!(data.days[1].courses.is_empty());
            assert!(data
                .days
                .iter()
                .all(|day| day.time_json == DEFAULT_TIME_JSON));
            assert_eq!(data.theme_key, "custom:preview");
            assert!(!data.is_dark);
        }
    }
}

#[test]
fn widget_forms_follow_theme_visible_days_date_switch_and_holiday_grey() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_theme_key("ocean");
    prefs.set_show_date(true);
    prefs.set_visible_days(&[1, 3, 6].into_iter().collect());
    prefs.set_holiday_grey_weekend(true);
    let source = source(vec![course(10, 1), course(11, 6)], false);

    let mut forms = assemble_widget_forms(&source, now());
    apply_prefs_to_forms(&mut forms, Some(&source), &prefs, true);
    assert!(forms.today.is_dark && forms.two_day.is_dark && forms.week.is_dark);
    assert_eq!(forms.today.theme_key, "ocean");
    assert_eq!(forms.two_day.theme_key, "ocean");
    assert_eq!(forms.week.theme_key, "ocean");
    assert!(forms.week.show_date);
    assert_eq!(forms.week.visible_days, [1, 3, 6]);
    let grey: Vec<i32> = forms
        .week
        .days
        .iter()
        .filter(|day| day.is_grey)
        .map(|day| day.day_of_week)
        .collect();
    assert_eq!(grey, [6, 7]);

    prefs.set_show_date(false);
    prefs.set_holiday_grey_weekend(false);
    let preview = edit_preview_forms(Some(&source), WidgetFamily::WeekList, now(), &prefs, false);
    assert!(!preview.week.show_date);
    assert_eq!(preview.week.visible_days, [1, 3, 6]);
    assert!(preview.week.days.iter().all(|day| !day.is_grey));
}
