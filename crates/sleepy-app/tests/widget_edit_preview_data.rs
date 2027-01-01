use chrono::{Datelike, NaiveDate, NaiveDateTime};
use sleepy_app::host::float_runtime::edit_preview_forms;
use sleepy_app::render::strings::resolve_string_locale;
use sleepy_app::widgets::forms::WidgetFamily;
use sleepy_app::widgets::instance_data::WidgetWeekSource;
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
