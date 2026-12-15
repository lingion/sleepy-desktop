//! WeekDisplayResolver.kt + HolidayTransferOps.coursesForDate + DateUtils.dateOfWeek +
//! WeekGridWideWidgetProvider.coursesForDate/dataForSource 策略段(b356e2349)契约。
//! 基线测试 WeekDisplayWidgetContractTest resolver 用例逐值; coursesForDate 周课前置
//! 顺序为顺序锁(与 desktop reminder 的 fixed-first 口径显式区分); 宽窗预览/学期覆盖
//! 为自建契约锁(基线在 provider 内联, 无专属单测)。

use chrono::{NaiveDate, NaiveDateTime};
use sleepy_app::desktop::reminder::SemesterStatus;
use sleepy_app::widgets::models::{DayData, WeekData, WeekDisplayStatus};
use sleepy_app::widgets::week_display::{
    courses_for_date, courses_for_date_wide, date_of_week, find_nearest_busy_days, resolve,
    status_for_selected_date, wide_data_semester_status, wide_visible_days, NearestBusyDayTrigger,
};
use sleepy_core::model::Course;
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use sleepy_core::prefs::keys::DEFAULT_NEAREST_BUSY_DAY;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn dt(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").unwrap()
}

fn course(day: i32, name: &str, start_week: i32, end_week: i32) -> Course {
    Course {
        id: day as i64,
        group_id: format!("g{day}"),
        table_id: 1,
        course_name: name.into(),
        day,
        start_node: 1,
        step: 1,
        start_week,
        end_week,
        color: String::new(),
        ..Default::default()
    }
}

fn transfer(src: NaiveDate, dst: NaiveDate) -> HolidayTransferEntry {
    HolidayTransferEntry {
        source_date: src,
        target_date: dst,
        segment_id: String::new(),
    }
}

// ---- 基线 WeekDisplayWidgetContractTest ----

#[test]
fn nearest_busy_day_is_opt_in_by_default() {
    // 默认值是常量, 放进 const 块在编译期断言; 默认值翻转时直接编译失败。
    const { assert!(!DEFAULT_NEAREST_BUSY_DAY) };
}

#[test]
fn resolver_selects_nearest_future_class_day_rather_than_whole_next_week() {
    let context = resolve(
        "2026-09-14",
        3,
        dt("2026-09-14T23:00"),
        &[course(3, "周三课程", 1, 3)],
        sleepy_core::time_table::DEFAULT_TIME_JSON,
        true,
        &[],
        NearestBusyDayTrigger::AfterClasses,
    );
    assert_eq!(context.target_date, d(2026, 9, 16));
    assert_eq!(context.target_week, 1);
    assert_eq!(context.status, WeekDisplayStatus::NearestBusyDay);
}

#[test]
fn nearest_busy_day_window_returns_two_future_class_dates_in_calendar_order() {
    let dates = find_nearest_busy_days(
        "2026-09-21",
        1,
        12,
        d(2026, 9, 25),
        &[
            course(1, "十一月课程", 7, 7),
            course(3, "十二月课程", 11, 12),
        ],
        2,
        &[],
    );
    assert_eq!(dates, vec![d(2026, 11, 2), d(2026, 12, 2)]);
}

// ---- resolve 分支自建契约锁 ----

#[test]
fn resolver_disabled_or_out_of_semester_stays_today_normal() {
    let courses = [course(3, "周三课程", 1, 3)];
    let off = resolve(
        "2026-09-14",
        3,
        dt("2026-09-14T23:00"),
        &courses,
        "",
        false,
        &[],
        NearestBusyDayTrigger::AfterClasses,
    );
    assert_eq!(off.target_date, d(2026, 9, 14));
    assert_eq!(off.status, WeekDisplayStatus::Normal);
    let after = resolve(
        "2026-09-14",
        1,
        dt("2026-10-14T23:00"),
        &courses,
        "",
        true,
        &[],
        NearestBusyDayTrigger::AfterClasses,
    );
    assert_eq!(after.semester_status, SemesterStatus::AfterEnd);
    assert_eq!(after.target_date, d(2026, 10, 14));
    assert_eq!(after.status, WeekDisplayStatus::Normal);
}

#[test]
fn resolver_today_with_remaining_class_stays_today() {
    // 09-16 周三 10:00, 周三课 1-2 节 08:00-09:40 已结束? 默认表第 1 节 08:00-08:45,
    // step=1 → 08:45 已结束 → 用第 5 节(14:00)未结束验证停留。
    let mut c = course(3, "周三课程", 1, 3);
    c.start_node = 5;
    let context = resolve(
        "2026-09-14",
        3,
        dt("2026-09-16T10:00"),
        &[c],
        sleepy_core::time_table::DEFAULT_TIME_JSON,
        true,
        &[],
        NearestBusyDayTrigger::AfterClasses,
    );
    assert!(context.today_has_remaining);
    assert_eq!(context.target_date, d(2026, 9, 16));
    assert_eq!(context.status, WeekDisplayStatus::Normal);
}

#[test]
fn resolver_empty_day_trigger_stays_today_until_classes_end() {
    // 今天有课但已全结束: AFTER_CLASSES 跳, EMPTY_DAY 停。
    let courses = [course(3, "周三课程", 1, 3), course(5, "周五课程", 1, 3)];
    let after_classes = resolve(
        "2026-09-14",
        3,
        dt("2026-09-16T23:00"),
        &courses,
        sleepy_core::time_table::DEFAULT_TIME_JSON,
        true,
        &[],
        NearestBusyDayTrigger::AfterClasses,
    );
    assert_eq!(after_classes.target_date, d(2026, 9, 18));
    let empty_day = resolve(
        "2026-09-14",
        3,
        dt("2026-09-16T23:00"),
        &courses,
        sleepy_core::time_table::DEFAULT_TIME_JSON,
        true,
        &[],
        NearestBusyDayTrigger::EmptyDay,
    );
    assert_eq!(empty_day.target_date, d(2026, 9, 16));
    assert_eq!(empty_day.status, WeekDisplayStatus::Normal);
}

#[test]
fn resolver_unparseable_end_counts_as_remaining() {
    // 结束分钟不可解析 → 视为还有课(宁停勿跳)。
    let mut c = course(3, "周三课程", 1, 3);
    c.own_time = true;
    c.start_time = "bad".into();
    c.end_time = "bad".into();
    let context = resolve(
        "2026-09-14",
        3,
        dt("2026-09-16T23:00"),
        &[c],
        "",
        true,
        &[],
        NearestBusyDayTrigger::AfterClasses,
    );
    assert!(context.today_has_remaining);
    assert_eq!(context.target_date, d(2026, 9, 16));
}

#[test]
fn resolver_no_future_classes_falls_back_to_today() {
    let courses = [course(3, "周三课程", 1, 1)];
    // 周三课只在第 1 周; 09-23(第 2 周周二)之后学期内(3 周)再无任何课 → 停今天。
    let context = resolve(
        "2026-09-14",
        3,
        dt("2026-09-23T23:00"),
        &courses,
        "",
        true,
        &[],
        NearestBusyDayTrigger::AfterClasses,
    );
    assert_eq!(context.target_date, d(2026, 9, 23));
    assert_eq!(context.status, WeekDisplayStatus::Normal);
}

#[test]
fn resolver_actual_week_clamped_to_safe_max_week() {
    let context = resolve(
        "2026-09-14",
        0,
        dt("2026-10-14T10:00"),
        &[],
        "",
        false,
        &[],
        NearestBusyDayTrigger::AfterClasses,
    );
    assert_eq!(
        context.actual_week, 1,
        "maxWeek<1 → 钳 1, actualWeek coerceIn(1,1)"
    );
}

#[test]
fn status_for_selected_date_only_lights_on_exact_target() {
    let context = resolve(
        "2026-09-14",
        3,
        dt("2026-09-14T23:00"),
        &[course(3, "周三课程", 1, 3)],
        sleepy_core::time_table::DEFAULT_TIME_JSON,
        true,
        &[],
        NearestBusyDayTrigger::AfterClasses,
    );
    assert_eq!(context.status, WeekDisplayStatus::NearestBusyDay);
    assert_eq!(
        status_for_selected_date(&context, d(2026, 9, 16)),
        WeekDisplayStatus::NearestBusyDay
    );
    // 同周其他日/今天 → NORMAL(按日期而非周次)。
    assert_eq!(
        status_for_selected_date(&context, d(2026, 9, 17)),
        WeekDisplayStatus::Normal
    );
    assert_eq!(
        status_for_selected_date(&context, d(2026, 9, 14)),
        WeekDisplayStatus::Normal
    );
    let mut off = context.clone();
    off.enabled = false;
    assert_eq!(
        status_for_selected_date(&off, d(2026, 9, 16)),
        WeekDisplayStatus::Normal
    );
}

// ---- findNearestBusyDays 边界 ----

#[test]
fn find_nearest_busy_days_zero_count_is_empty_and_no_result_falls_back_today() {
    let courses = [course(3, "周三课程", 1, 1)];
    assert!(
        find_nearest_busy_days("2026-09-14", 1, 3, d(2026, 9, 16), &courses, 0, &[]).is_empty()
    );
    // 周三课只在第 1 周, 今天已是周三之后 → 学期内无未来课 → [today]。
    assert_eq!(
        find_nearest_busy_days("2026-09-14", 1, 3, d(2026, 9, 16), &courses, 2, &[]),
        vec![d(2026, 9, 16)]
    );
}

#[test]
fn find_nearest_busy_days_scan_never_crosses_semester_end() {
    // maxWeek=1 → 扫描止于 09-20 周日; 下周一(09-21)有课也不得越界。
    let courses = [course(1, "下周一课", 2, 2)];
    assert_eq!(
        find_nearest_busy_days("2026-09-14", 1, 1, d(2026, 9, 16), &courses, 2, &[]),
        vec![d(2026, 9, 16)]
    );
}

#[test]
fn find_nearest_busy_days_extends_scan_to_in_range_transfer_target() {
    // 学期止 09-20; 调休把学期内 09-18(周五)调到学期外 09-26 → 扫描延至 09-26。
    let courses = [course(5, "周五课", 1, 3)];
    let transfers = [transfer(d(2026, 9, 18), d(2026, 9, 26))];
    let dates = find_nearest_busy_days("2026-09-14", 1, 1, d(2026, 9, 16), &courses, 2, &transfers);
    assert_eq!(dates, vec![d(2026, 9, 26)], "补班日上被调走那天的课");
}

// ---- dateOfWeek ----

#[test]
fn date_of_week_normalizes_non_monday_start_date() {
    // startDate=2026-09-15 周二 → 归一到 09-14 周一。
    assert_eq!(date_of_week("2026-09-15", 1, 1).unwrap(), d(2026, 9, 14));
    assert_eq!(date_of_week("2026-09-14", 2, 3).unwrap(), d(2026, 9, 23));
    assert_eq!(
        date_of_week("bad", 1, 1),
        None,
        "解析失败 → None(调用方 catch 兜底)"
    );
}

// ---- coursesForDate(weekly-first 顺序锁, 与 reminder fixed-first 显式区分) ----

#[test]
fn courses_for_date_puts_weekly_courses_before_fixed() {
    let mut fixed = course(1, "单次课", 1, 20);
    fixed.fixed_date = Some("2026-09-14".into());
    let weekly = course(1, "每周课", 1, 20);
    let out = courses_for_date(
        d(2026, 9, 14),
        "2026-09-14",
        3,
        &[fixed.clone(), weekly.clone()],
        &[],
    );
    assert_eq!(
        out.iter()
            .map(|c| c.course_name.clone())
            .collect::<Vec<_>>(),
        vec!["每周课", "单次课"],
        "周课在前, 单次课追加(顺序契约)"
    );
}

#[test]
fn courses_for_date_moved_out_source_day_is_fixed_only() {
    let mut fixed = course(5, "单次课", 1, 20);
    fixed.fixed_date = Some("2026-09-18".into());
    let weekly = course(5, "周五课", 1, 20);
    let transfers = [transfer(d(2026, 9, 18), d(2026, 9, 26))];
    // 放假日: 周课调走, 只剩单次课。
    let out = courses_for_date(
        d(2026, 9, 18),
        "2026-09-14",
        3,
        &[fixed.clone(), weekly.clone()],
        &transfers,
    );
    assert_eq!(
        out.iter()
            .map(|c| c.course_name.clone())
            .collect::<Vec<_>>(),
        vec!["单次课"]
    );
    // 补班日(周六): 上周五的课。
    let out = courses_for_date(
        d(2026, 9, 26),
        "2026-09-14",
        3,
        &[fixed, weekly],
        &transfers,
    );
    assert_eq!(
        out.iter()
            .map(|c| c.course_name.clone())
            .collect::<Vec<_>>(),
        vec!["周五课"]
    );
}

#[test]
fn courses_for_date_out_of_semester_source_is_fixed_only() {
    let mut fixed = course(1, "单次课", 1, 20);
    fixed.fixed_date = Some("2026-10-19".into());
    let weekly = course(1, "每周课", 1, 20);
    let out = courses_for_date(d(2026, 10, 19), "2026-09-14", 3, &[fixed, weekly], &[]);
    assert_eq!(
        out.iter()
            .map(|c| c.course_name.clone())
            .collect::<Vec<_>>(),
        vec!["单次课"]
    );
}

#[test]
fn courses_for_date_week_type_filters_apply() {
    let mut odd = course(1, "单周课", 1, 3);
    odd.week_type = 1;
    let out = courses_for_date(d(2026, 9, 21), "2026-09-14", 3, &[odd], &[]);
    assert!(out.is_empty(), "第 2 周不上单周课");
}

// ---- 宽网格 provider 策略段 ----

#[test]
fn wide_courses_for_date_adds_week_one_preview_before_semester_start() {
    // 开学前(09-07 < start 09-14)且无调休触碰 → 预览第 1 周同星期课, 按 startNode 稳定排序。
    let weekly = course(1, "周一课", 1, 3);
    let mut fixed = course(1, "单次课", 1, 20);
    fixed.fixed_date = Some("2026-09-07".into());
    let out = courses_for_date_wide(
        d(2026, 9, 7),
        "2026-09-14",
        3,
        &[fixed.clone(), weekly.clone()],
        &[],
    );
    assert_eq!(
        out.iter()
            .map(|c| c.course_name.clone())
            .collect::<Vec<_>>(),
        vec!["单次课", "周一课"],
        "actual(仅单次) + preview(周课)"
    );
    // 学期内不预览。
    let out = courses_for_date_wide(d(2026, 9, 14), "2026-09-14", 3, &[fixed, weekly], &[]);
    assert_eq!(
        out.iter()
            .map(|c| c.course_name.clone())
            .collect::<Vec<_>>(),
        vec!["周一课"]
    );
}

#[test]
fn wide_courses_for_date_no_preview_when_transfer_touches_date() {
    let weekly = course(1, "周一课", 1, 3);
    let transfers = [transfer(d(2026, 9, 7), d(2026, 9, 30))];
    let out = courses_for_date_wide(d(2026, 9, 7), "2026-09-14", 3, &[weekly], &transfers);
    assert!(out.is_empty(), "调休触碰日不预览(放假日课已调走)");
}

#[test]
fn wide_data_semester_status_overrides_after_end_when_any_courses() {
    // AFTER_END 且任一天有课 → 覆盖 IN_RANGE(补班日在学期外仍有课)。
    let days = vec![DayData::new(
        d(2026, 9, 26),
        6,
        vec![course(5, "周五课", 1, 3)],
        String::new(),
    )];
    assert_eq!(
        wide_data_semester_status(&days, SemesterStatus::AfterEnd),
        SemesterStatus::InRange
    );
    let empty = vec![DayData::new(d(2026, 9, 26), 6, vec![], String::new())];
    assert_eq!(
        wide_data_semester_status(&empty, SemesterStatus::AfterEnd),
        SemesterStatus::AfterEnd
    );
    let days = vec![DayData::new(
        d(2026, 9, 26),
        6,
        vec![course(5, "周五课", 1, 3)],
        String::new(),
    )];
    assert_eq!(
        wide_data_semester_status(&days, SemesterStatus::BeforeStart),
        SemesterStatus::BeforeStart,
        "只覆盖 AFTER_END"
    );
}

#[test]
fn wide_visible_days_follow_anchor_and_mode() {
    // NEAREST_BUSY_DAY → 锚 targetDate; NORMAL → now.date。
    let data = WeekData::new(vec![], true);
    let days = wide_visible_days(
        &data,
        dt("2026-09-14T10:00"),
        sleepy_app::widgets::geometry::WeekGridWideMode::Horizontal,
    );
    assert_eq!(days[0], d(2026, 9, 14));
    let mut jumped = data;
    jumped.week_display_status = WeekDisplayStatus::NearestBusyDay;
    jumped.nearest_busy_target_date = Some(d(2026, 9, 16));
    let days = wide_visible_days(
        &jumped,
        dt("2026-09-14T10:00"),
        sleepy_app::widgets::geometry::WeekGridWideMode::Horizontal,
    );
    assert_eq!(days, vec![d(2026, 9, 16), d(2026, 9, 17), d(2026, 9, 18)]);
}
