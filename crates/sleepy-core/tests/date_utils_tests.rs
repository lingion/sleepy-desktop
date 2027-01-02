//! DateUtilsTest.kt(10 用例) + DateUtilsMondayNormalizeTest.kt(15 用例)逐条移植
//! (b356e2349)。另锁 Java DateTimeFormatter.ofPattern("yyyy-MM-dd") SMART 语义:
//! 单位月日拒绝、2 月 31 日钳到月末(SMART resolve)、非法月日拒绝。

use chrono::NaiveDate;
use sleepy_core::date_utils::{
    current_week, date_of_week, is_date_today, monday_of, normalize_start_date, semester_status,
    SemesterStatus,
};

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn before_semester_never_produces_negative_week() {
    assert_eq!(1, current_week("2026-09-07", d("2026-08-24")));
    assert_eq!(
        SemesterStatus::BeforeStart,
        semester_status("2026-09-07", 20, d("2026-08-24"))
    );
}

#[test]
fn detects_after_semester() {
    assert_eq!(
        SemesterStatus::AfterEnd,
        semester_status("2026-09-07", 20, d("2027-02-01"))
    );
}

#[test]
fn semester_start_day_is_in_range() {
    assert_eq!(
        SemesterStatus::InRange,
        semester_status("2026-09-07", 20, d("2026-09-07"))
    );
}

#[test]
fn last_day_of_max_week_is_still_in_range() {
    // 第20周最后一天: start + 20*7 - 1
    assert_eq!(
        SemesterStatus::InRange,
        semester_status("2026-09-07", 20, d("2027-01-24"))
    );
}

#[test]
fn day_after_max_week_is_after_end() {
    assert_eq!(
        SemesterStatus::AfterEnd,
        semester_status("2026-09-07", 20, d("2027-01-25"))
    );
}

#[test]
fn invalid_start_date_falls_back_to_in_range() {
    assert_eq!(
        SemesterStatus::InRange,
        semester_status("garbage", 20, d("2026-08-24"))
    );
}

#[test]
fn after_end_week_is_clamped_for_browsing() {
    // 2027-02-01 真实周数=21, 浏览仍钳在 20
    assert_eq!(20, current_week("2026-09-07", d("2027-02-01")).min(20));
}

#[test]
fn first_day_is_week_one() {
    assert_eq!(1, current_week("2026-09-07", d("2026-09-07")));
}

#[test]
fn invalid_start_fallback_is_week_one() {
    assert_eq!(1, current_week("bad-date", d("2026-08-24")));
}

#[test]
fn only_the_concrete_date_is_today_across_weeks() {
    let today = d("2026-09-19"); // Saturday
    let current_saturday = date_of_week("2026-09-14", 1, 6);
    let next_saturday = date_of_week("2026-09-14", 2, 6);
    assert!(is_date_today(current_saturday, today));
    assert!(!is_date_today(next_saturday, today));
    assert!(!is_date_today(date_of_week("2026-09-14", 1, 5), today));
}

// ---- 非周一 startDate 归一回归 (issue #5: 2026-09-01 是周二, 显示成周一) ----
// 2026-08-31 是周一, 2026-09-01 是周二。

#[test]
fn normalize_tuesday_to_its_monday() {
    assert_eq!(d("2026-08-31"), monday_of(d("2026-09-01")));
}

#[test]
fn normalize_is_identity_for_monday() {
    assert_eq!(d("2026-08-31"), monday_of(d("2026-08-31")));
}

#[test]
fn normalize_sunday_to_same_week_monday() {
    assert_eq!(d("2026-08-31"), monday_of(d("2026-09-06")));
}

#[test]
fn date_of_week_normalizes_non_monday_start() {
    // 用户填 09-01 当第一周起点 → 第1周周一应是 08-31 而非 09-01 本身
    assert_eq!(d("2026-08-31"), date_of_week("2026-09-01", 1, 1));
}

#[test]
fn date_of_week_tuesday_from_non_monday_start() {
    assert_eq!(d("2026-09-01"), date_of_week("2026-09-01", 1, 2));
}

#[test]
fn date_of_week_sunday_from_non_monday_start() {
    assert_eq!(d("2026-09-06"), date_of_week("2026-09-01", 1, 7));
}

#[test]
fn date_of_week_monday_start_unchanged() {
    assert_eq!(d("2026-09-07"), date_of_week("2026-09-07", 1, 1));
    assert_eq!(d("2026-09-08"), date_of_week("2026-09-07", 1, 2));
    assert_eq!(d("2026-09-14"), date_of_week("2026-09-07", 2, 1));
}

#[test]
fn current_week_treats_non_monday_start_as_its_monday() {
    assert_eq!(1, current_week("2026-09-01", d("2026-09-01")));
    assert_eq!(1, current_week("2026-09-01", d("2026-08-31")));
    // 09-07 周一 → 第2周 (08-31 起算已过7天)
    assert_eq!(2, current_week("2026-09-01", d("2026-09-07")));
}

#[test]
fn normalize_start_date_string() {
    assert_eq!("2026-08-31", normalize_start_date("2026-09-01"));
    assert_eq!("2026-08-31", normalize_start_date("2026-09-06"));
    assert_eq!("2026-08-31", normalize_start_date("2026-08-31"));
}

#[test]
fn normalize_start_date_invalid_passthrough() {
    assert_eq!("garbage", normalize_start_date("garbage"));
    assert_eq!("", normalize_start_date(""));
}

#[test]
fn semester_status_treats_non_monday_start_as_its_monday() {
    // 存的 09-01(周二), 今天 08-31(周一): currentWeek 说第1周, semesterStatus
    // 不得再说「未开始」(raw 比较 08-31 isBefore 09-01 = true = 劈叉根因)
    assert_eq!(
        SemesterStatus::InRange,
        semester_status("2026-09-01", 20, d("2026-08-31"))
    );
}

#[test]
fn semester_status_week_one_sunday_in_range_for_non_monday_start() {
    assert_eq!(
        SemesterStatus::InRange,
        semester_status("2026-09-01", 20, d("2026-09-06"))
    );
}

#[test]
fn semester_status_after_end_boundary_uses_normalized_start() {
    // maxWeek=1: 归一后第 2 周起点 = 08-31+7 = 09-07 → AFTER_END
    assert_eq!(
        SemesterStatus::AfterEnd,
        semester_status("2026-09-01", 1, d("2026-09-07"))
    );
}

#[test]
fn semester_status_monday_start_behavior_unchanged() {
    assert_eq!(
        SemesterStatus::BeforeStart,
        semester_status("2026-09-07", 20, d("2026-09-06"))
    );
    assert_eq!(
        SemesterStatus::InRange,
        semester_status("2026-09-07", 20, d("2026-09-07"))
    );
    assert_eq!(
        SemesterStatus::AfterEnd,
        semester_status("2026-09-07", 1, d("2026-09-14"))
    );
}

#[test]
fn semester_status_agrees_with_current_week_on_normalization() {
    // 契约: 两函数必须同一归一口径 — currentWeek=1 (≤maxWeek) 时 semesterStatus 恒 IN_RANGE
    for day in ["2026-08-31", "2026-09-01", "2026-09-06"] {
        let today = d(day);
        assert_eq!(1, current_week("2026-09-01", today));
        assert_eq!(
            SemesterStatus::InRange,
            semester_status("2026-09-01", 20, today),
            "currentWeek(2026-09-01, {day})=1 但 semesterStatus 不在学期内 (D1 劈叉)"
        );
    }
}

// ---- Java ofPattern("yyyy-MM-dd") SMART 解析口径(缺陷保留) ----

#[test]
fn pattern_parse_clamps_feb_31_to_month_end_smart_resolver() {
    // SMART resolve: 2025-02-31 钳到 02-28(周五), normalize 再归周一 02-24;
    // 闰年钳到 02-29(周四) → 周一 02-26。
    assert_eq!("2025-02-24", normalize_start_date("2025-02-31"));
    assert_eq!("2024-02-26", normalize_start_date("2024-02-31"));
    assert_eq!("2025-02-24", normalize_start_date("2025-02-28"));
    assert_eq!("2024-02-26", normalize_start_date("2024-02-29"));
}

#[test]
fn pattern_parse_rejects_single_digit_month_or_day() {
    // Java "MM"/"dd" 定宽 2 位; chrono %m/%d 会收单位数, 不得直接用。
    assert_eq!("2026-9-7", normalize_start_date("2026-9-7"));
    assert_eq!(1, current_week("2026-9-7", d("2026-09-07")));
    assert_eq!(
        SemesterStatus::InRange,
        semester_status("2026-9-7", 1, d("2027-09-07"))
    );
}

#[test]
fn pattern_parse_rejects_invalid_month_day_and_year_zero() {
    assert_eq!("2026-13-01", normalize_start_date("2026-13-01"));
    assert_eq!("2026-00-01", normalize_start_date("2026-00-01"));
    assert_eq!("2026-01-00", normalize_start_date("2026-01-00"));
    assert_eq!("2026-01-32", normalize_start_date("2026-01-32"));
    // yyyy = YearOfEra, 0 非法。
    assert_eq!("0000-01-01", normalize_start_date("0000-01-01"));
}
