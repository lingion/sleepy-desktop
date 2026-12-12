//! DateUtils.kt(b356e2349)纯日期函数直译 — 完全不依赖平台时钟,
//! today 一律参数化(安卓默认 LocalDate.now(AppClock))。
//!
//! 解析口径: Java DateTimeFormatter.ofPattern("yyyy-MM-dd") 默认 SMART resolve —
//! 月日定宽 2 位、年至少 4 位数字; 2 月 31 日钳到月末(缺陷保留), 非法月/日拒绝。
//! chrono %Y-%m-%d 会收单位月日且不钳制, 不能直接用。

use chrono::{Datelike, Duration, NaiveDate};

/// DateUtils.SemesterStatus。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemesterStatus {
    BeforeStart,
    InRange,
    AfterEnd,
}

/// ofPattern("yyyy-MM-dd") SMART 解析: yyyy=YearOfEra(≥1, ≥4 位数字),
/// MM/dd 定宽 2 位; 日 1..31 钳到当月实际天数。
pub(crate) fn parse_pattern_date(s: &str) -> Option<NaiveDate> {
    let mut parts = s.split('-');
    let year_str = parts.next()?;
    let month_str = parts.next()?;
    let day_str = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    if year_str.len() < 4
        || year_str.len() > 19
        || !year_str.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let fixed2 = |v: &str| v.len() == 2 && v.bytes().all(|b| b.is_ascii_digit());
    if !fixed2(month_str) || !fixed2(day_str) {
        return None;
    }
    let year: i32 = year_str.parse().ok()?;
    let month: u32 = month_str.parse().ok()?;
    let day: u32 = day_str.parse().ok()?;
    if year < 1 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // SMART: 日超出当月天数时钳到月末, 不报错。
    let next_month_first = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)?
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)?
    };
    let month_len = (next_month_first - Duration::days(1)).day();
    NaiveDate::from_ymd_opt(year, month, day.min(month_len))
}

/// mondayOf: 归一到所在周周一(previousOrSame(MONDAY))。单点转发 format 侧。
pub fn monday_of(date: NaiveDate) -> NaiveDate {
    crate::format::monday_of(date)
}

/// semesterStatus: 与 currentWeek 同一归一口径(issue #5); 解析失败回 IN_RANGE。
pub fn semester_status(start_date: &str, max_week: i32, today: NaiveDate) -> SemesterStatus {
    let Some(parsed) = parse_pattern_date(start_date) else {
        return SemesterStatus::InRange;
    };
    let start = monday_of(parsed);
    if today < start {
        return SemesterStatus::BeforeStart;
    }
    let days = (today - start).num_days();
    if (days / 7 + 1) as i32 > max_week {
        return SemesterStatus::AfterEnd;
    }
    SemesterStatus::InRange
}

/// currentWeek: 学期第几周(1-based), 学期前钳 1; 解析失败回 1。
pub fn current_week(start_date: &str, today: NaiveDate) -> i32 {
    let Some(parsed) = parse_pattern_date(start_date) else {
        return 1;
    };
    let start = monday_of(parsed);
    let days = (today - start).num_days();
    ((days / 7) as i32 + 1).max(1)
}

/// todayDayOfWeek(1=周一, 7=周日)。
pub fn today_day_of_week(today: NaiveDate) -> i32 {
    today.weekday().number_from_monday() as i32
}

/// normalizeStartDate: 归一 yyyy-MM-dd 字符串到所在周周一; 解析失败原样返回。
pub fn normalize_start_date(start_date: &str) -> String {
    match parse_pattern_date(start_date) {
        Some(parsed) => monday_of(parsed).format("%Y-%m-%d").to_string(),
        None => start_date.to_string(),
    }
}

/// dateOfWeek: 周数+星期几 → 具体日期。安卓解析失败抛异常, 此处 panic 对位。
pub fn date_of_week(start_date: &str, week: i32, day_of_week: i32) -> NaiveDate {
    let start = monday_of(
        parse_pattern_date(start_date).expect("dateOfWeek: startDate must be a valid yyyy-MM-dd"),
    );
    start + Duration::weeks((week - 1) as i64) + Duration::days((day_of_week - 1) as i64)
}

/// dateOfWeekDay: 同一周内指定星期几的日期(以 ref 为参照)。
pub fn date_of_week_day(reference: NaiveDate, day_of_week: i32) -> NaiveDate {
    let offset = day_of_week - reference.weekday().number_from_monday() as i32;
    reference + Duration::days(offset as i64)
}

/// isDateToday: 比较具体日历日期, 不把 weekday 当跨周的「今天」标记。
pub fn is_date_today(date: NaiveDate, today: NaiveDate) -> bool {
    date == today
}