//! WeekDisplayResolver.kt + HolidayTransferOps.coursesForDate + DateUtils.dateOfWeek +
//! WeekGridWideWidgetProvider 日期/数据策略段(b356e2349)直译。
//! 学期状态/周次/调休映射复用 desktop reminder 与 core prefs 既有单点;
//! coursesForDate 为周课前置口径(widget 家族), 与 reminder courses_on 的
//! fixed-first(BeforeClassDataSource)显式分属两条基线, 不合并。

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};
use sleepy_core::model::Course;
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use sleepy_core::time_table::effective_course_time;

use crate::desktop::reminder::{
    course_date_for_date, current_week, semester_status, SemesterStatus,
};
use crate::widgets::geometry::{visible_dates, WeekGridWideMode};
use crate::widgets::models::{DayData, WeekData, WeekDisplayStatus};

/// NearestBusyDayTrigger(WeekDisplayResolver.kt:32-35)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NearestBusyDayTrigger {
    AfterClasses,
    EmptyDay,
}

/// WeekDisplayContext(:37-52)。
#[derive(Debug, Clone, PartialEq)]
pub struct WeekDisplayContext {
    pub actual_week: i32,
    pub target_date: NaiveDate,
    pub target_week: i32,
    pub today_has_remaining: bool,
    pub status: WeekDisplayStatus,
    pub semester_status: SemesterStatus,
    pub today: NaiveDate,
    pub enabled: bool,
}

/// DateUtils.mondayOf(:57-58)。
fn monday_of(date: NaiveDate) -> NaiveDate {
    date - chrono::Duration::days(date.weekday().num_days_from_monday() as i64)
}

/// DateUtils.dateOfWeek(:67-70): 解析失败 → None(基线抛异常由调用方兜底)。
pub fn date_of_week(start_date: &str, week: i32, day_of_week: i32) -> Option<NaiveDate> {
    let raw = NaiveDate::parse_from_str(start_date, "%Y-%m-%d").ok()?;
    Some(
        monday_of(raw)
            + chrono::Duration::weeks((week - 1) as i64)
            + chrono::Duration::days((day_of_week - 1) as i64),
    )
}

/// HolidayTransferOps.coursesForDate(HolidayRange.kt:159-170):
/// 周课在前 + 单次课追加; 放假日/学期外 source → 仅单次课。
pub fn courses_for_date(
    date: NaiveDate,
    start_date: &str,
    max_week: i32,
    courses: &[Course],
    transfers: &[HolidayTransferEntry],
) -> Vec<Course> {
    let date_str = date.to_string();
    let fixed: Vec<Course> = courses
        .iter()
        .filter(|c| c.fixed_date.as_deref() == Some(date_str.as_str()))
        .cloned()
        .collect();
    let Some(source) = course_date_for_date(date, transfers) else {
        return fixed;
    };
    if semester_status(start_date, max_week, source) != SemesterStatus::InRange {
        return fixed;
    }
    let week = current_week(start_date, source);
    let dow = source.weekday().number_from_monday() as i32;
    let mut weekly: Vec<Course> = courses
        .iter()
        .filter(|c| c.fixed_date.is_none() && c.day == dow && c.in_week(week))
        .cloned()
        .collect();
    weekly.extend(fixed);
    weekly
}

/// WeekDisplayResolver.courseEndMinutes(:171-180)。
fn course_end_minutes(course: &Course, time_json: &str) -> Option<i32> {
    let (_, end) = effective_course_time(
        course.is_irregular_time() || course.own_time,
        &course.start_time,
        &course.end_time,
        course.start_node,
        course.step,
        time_json,
    )?;
    parse_minutes_of_day(&end)
}

/// parseMinutesOfDay(:183-193): 兼容 H:mm/HH:mm/HH:mm:ss 与空白; 越界 → None。
fn parse_minutes_of_day(raw: &str) -> Option<i32> {
    let trimmed = sleepy_core::wakeup::compat::grammar::kotlin_trim(raw);
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() < 2 {
        return None;
    }
    let hour: i32 = sleepy_core::wakeup::compat::grammar::java_parse_int(parts[0])?;
    let minute: i32 = sleepy_core::wakeup::compat::grammar::java_parse_int(parts[1])?;
    if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) {
        return None;
    }
    Some(hour * 60 + minute)
}

/// resolve(:55-113)。
pub fn resolve(
    start_date: &str,
    max_week: i32,
    now: NaiveDateTime,
    courses: &[Course],
    time_json: &str,
    enabled: bool,
    transfers: &[HolidayTransferEntry],
    trigger: NearestBusyDayTrigger,
) -> WeekDisplayContext {
    let safe_max_week = max_week.max(1);
    let today = now.date();
    let semester = semester_status(start_date, safe_max_week, today);
    let actual_week = current_week(start_date, today).clamp(1, safe_max_week);

    let today_courses = courses_for_date(today, start_date, safe_max_week, courses, transfers);
    let now_min = (now.hour() * 60 + now.minute()) as i32;
    let today_has_remaining = match trigger {
        NearestBusyDayTrigger::AfterClasses => today_courses.iter().any(|c| {
            course_end_minutes(c, time_json)
                .map(|end| end > now_min)
                .unwrap_or(true)
        }),
        NearestBusyDayTrigger::EmptyDay => !today_courses.is_empty(),
    };

    let target_date = if !enabled || semester != SemesterStatus::InRange || today_has_remaining {
        today
    } else {
        find_nearest_busy_days(
            start_date,
            actual_week,
            safe_max_week,
            today,
            courses,
            1,
            transfers,
        )
        .first()
        .copied()
        .unwrap_or(today)
    };
    let today_is_transfer_target_in_range = transfers.iter().any(|t| {
        t.target_date == today
            && semester_status(start_date, safe_max_week, t.source_date) == SemesterStatus::InRange
    });
    let target_week = if target_date == today && !today_is_transfer_target_in_range {
        actual_week
    } else {
        current_week(start_date, target_date)
    };

    let status = if !enabled || semester != SemesterStatus::InRange || target_date == today {
        WeekDisplayStatus::Normal
    } else {
        WeekDisplayStatus::NearestBusyDay
    };
    WeekDisplayContext {
        actual_week,
        target_date,
        target_week,
        today_has_remaining,
        status,
        semester_status: semester,
        today,
        enabled,
    }
}

/// statusForSelectedDate(:122-129): 仅展示日恰为自动选中最近有课日(非今天)才亮标签。
pub fn status_for_selected_date(
    context: &WeekDisplayContext,
    selected_date: NaiveDate,
) -> WeekDisplayStatus {
    if !context.enabled {
        return WeekDisplayStatus::Normal;
    }
    if context.status == WeekDisplayStatus::NearestBusyDay && selected_date == context.target_date {
        WeekDisplayStatus::NearestBusyDay
    } else {
        WeekDisplayStatus::Normal
    }
}

/// findNearestBusyDays(:136-157): 明天起日历序扫未来有课日; 上限 = 学期末周日,
/// 学期内调休的最远补班日可再延长; 无结果 → [today]。
pub fn find_nearest_busy_days(
    start_date: &str,
    actual_week: i32,
    max_week: i32,
    today: NaiveDate,
    courses: &[Course],
    count: usize,
    transfers: &[HolidayTransferEntry],
) -> Vec<NaiveDate> {
    let _ = actual_week; // 基线签名保留(扫描按日历日推进, 周次由 coursesForDate 内部算)。
    if count == 0 {
        return Vec::new();
    }
    let Some(semester_end) = date_of_week(start_date, max_week, 7) else {
        return vec![today];
    };
    let extended = transfers
        .iter()
        .filter(|t| semester_status(start_date, max_week, t.source_date) == SemesterStatus::InRange)
        .map(|t| t.target_date)
        .max()
        .unwrap_or(semester_end);
    let end_date = semester_end.max(extended);
    let mut result = Vec::new();
    let mut cursor = today + chrono::Duration::days(1);
    while cursor <= end_date && result.len() < count {
        if !courses_for_date(cursor, start_date, max_week, courses, transfers).is_empty() {
            result.push(cursor);
        }
        cursor += chrono::Duration::days(1);
    }
    if result.is_empty() {
        vec![today]
    } else {
        result
    }
}

/// WeekGridWideWidgetProvider.coursesForDate(:92-101):
/// actual = 调休口径取课; 开学前且无调休触碰 → 追加第 1 周同星期预览;
/// (actual+preview) 按 startNode 稳定排序。
pub fn courses_for_date_wide(
    date: NaiveDate,
    start_date: &str,
    max_week: i32,
    courses: &[Course],
    transfers: &[HolidayTransferEntry],
) -> Vec<Course> {
    let mut actual = courses_for_date(date, start_date, max_week, courses, transfers);
    let untouched = transfers
        .iter()
        .all(|t| t.source_date != date && t.target_date != date);
    if untouched && semester_status(start_date, max_week, date) == SemesterStatus::BeforeStart {
        let dow = date.weekday().number_from_monday() as i32;
        actual.extend(
            courses
                .iter()
                .filter(|c| c.fixed_date.is_none() && c.day == dow && c.in_week(1))
                .cloned(),
        );
    }
    actual.sort_by_key(|c| c.start_node);
    actual
}

/// dataForSource 学期覆盖策略(:139-142): AFTER_END 且任一天有课 → IN_RANGE。
pub fn wide_data_semester_status(
    days: &[DayData],
    display_semester: SemesterStatus,
) -> SemesterStatus {
    if days.iter().any(|d| !d.courses.is_empty()) && display_semester == SemesterStatus::AfterEnd {
        SemesterStatus::InRange
    } else {
        display_semester
    }
}

/// dataForSource 锚点策略(:126-131): NEAREST_BUSY_DAY → targetDate, 否则 now.date;
/// 再按模式取可见日期窗。
pub fn wide_visible_days(
    data: &WeekData,
    now: NaiveDateTime,
    mode: WeekGridWideMode,
) -> Vec<NaiveDate> {
    let anchor = if data.week_display_status == WeekDisplayStatus::NearestBusyDay {
        data.nearest_busy_target_date.unwrap_or(now.date())
    } else {
        now.date()
    };
    visible_dates(anchor, mode)
}
