//! desktop-1 节假日提醒五规则契约 (HolidayReminderPolicyTest.kt 12 条逐条移植)。
//! 真源暂落 desktop/reminder_holiday.rs (core-5 未开工, 派单以该文件为迁移源)。

use chrono::NaiveDate;
use sleepy_app::desktop::reminder_holiday::{
    decide, Category, HolidayPolicyInput, HolidayPolicyResult,
};
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use std::collections::BTreeSet;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn public_holiday() -> NaiveDate {
    d(2026, 10, 1)
}
fn saturday() -> NaiveDate {
    d(2026, 10, 10)
}
fn sunday() -> NaiveDate {
    d(2026, 10, 11)
}
fn monday() -> NaiveDate {
    d(2026, 10, 12)
}

fn transfer(source: NaiveDate, target: NaiveDate, seg: &str) -> HolidayTransferEntry {
    HolidayTransferEntry {
        source_date: source,
        target_date: target,
        segment_id: seg.into(),
    }
}

/// 安卓测试 decide 辅助同构: 默认全开、数据可用。
fn input(date: NaiveDate) -> HolidayPolicyInput {
    HolidayPolicyInput {
        date,
        public_holidays: BTreeSet::new(),
        transfer_workdays: BTreeSet::new(),
        transfers: Vec::new(),
        rules_enabled: true,
        public_holiday_reminder: true,
        transfer_holiday_reminder: true,
        makeup_workday_reminder: true,
        ordinary_weekend_reminder: true,
        data_available: true,
    }
}

#[test]
fn disabled_master_allows_every_date_without_reading_child_settings() {
    let mut i = input(saturday());
    i.public_holidays.insert(saturday());
    i.rules_enabled = false;
    i.public_holiday_reminder = false;
    i.transfer_holiday_reminder = false;
    i.makeup_workday_reminder = false;
    i.ordinary_weekend_reminder = false;
    let r = decide(&i);
    assert_eq!(Category::PublicHoliday, r.category);
    assert!(r.allow_reminder);

    let mut i2 = input(saturday());
    i2.rules_enabled = false;
    i2.public_holiday_reminder = false;
    i2.transfer_holiday_reminder = false;
    i2.makeup_workday_reminder = false;
    i2.ordinary_weekend_reminder = false;
    let r2 = decide(&i2);
    assert_eq!(Category::OrdinaryWeekend, r2.category);
    assert!(r2.allow_reminder);
}

#[test]
fn disabled_master_allows_ordinary_weekend_without_holiday() {
    let mut i = input(saturday());
    i.rules_enabled = false;
    i.public_holiday_reminder = false;
    i.transfer_holiday_reminder = false;
    i.makeup_workday_reminder = false;
    i.ordinary_weekend_reminder = false;
    let r = decide(&i);
    assert_eq!(Category::OrdinaryWeekend, r.category);
    assert!(r.allow_reminder);
}

#[test]
fn mapped_public_holiday_uses_transfer_holiday_child_setting() {
    let mut i = input(public_holiday());
    i.public_holidays.insert(public_holiday());
    i.transfers = vec![transfer(public_holiday(), saturday(), "segment")];
    i.public_holiday_reminder = true;
    i.transfer_holiday_reminder = false;
    let r = decide(&i);
    assert_eq!(Category::TransferHoliday, r.category);
    assert!(!r.allow_reminder);
}

#[test]
fn unavailable_data_remains_conservative_even_when_sets_contain_the_date() {
    let mut i = input(saturday());
    i.public_holidays.insert(saturday());
    i.transfer_workdays.insert(saturday());
    i.transfers = vec![transfer(saturday(), monday(), "segment")];
    i.public_holiday_reminder = false;
    i.transfer_holiday_reminder = false;
    i.makeup_workday_reminder = false;
    i.ordinary_weekend_reminder = false;
    i.data_available = false;
    let r = decide(&i);
    assert_eq!(Category::DataUnavailable, r.category);
    assert!(r.allow_reminder);
}

#[test]
fn all_child_settings_true_allow_each_gated_category() {
    let mut i = input(public_holiday());
    i.public_holidays.insert(public_holiday());
    assert!(decide(&i).allow_reminder);
    i.transfers = vec![transfer(public_holiday(), saturday(), "segment")];
    assert!(decide(&i).allow_reminder);
    let mut j = input(saturday());
    j.transfer_workdays.insert(saturday());
    assert!(decide(&j).allow_reminder);
    assert!(decide(&input(saturday())).allow_reminder);
}

#[test]
fn each_child_setting_false_blocks_only_its_selected_category() {
    let mut i = input(public_holiday());
    i.public_holidays.insert(public_holiday());
    i.public_holiday_reminder = false;
    let r = decide(&i);
    assert_eq!(Category::PublicHoliday, r.category);
    assert!(!r.allow_reminder);

    let mut j = input(saturday());
    j.transfer_workdays.insert(saturday());
    j.public_holiday_reminder = false;
    j.makeup_workday_reminder = true;
    let r2 = decide(&j);
    assert_eq!(Category::MakeupWorkday, r2.category);
    assert!(r2.allow_reminder);

    let mut k = input(public_holiday());
    k.public_holidays.insert(public_holiday());
    k.transfers = vec![transfer(public_holiday(), saturday(), "segment")];
    k.transfer_holiday_reminder = false;
    let r3 = decide(&k);
    assert_eq!(Category::TransferHoliday, r3.category);
    assert!(!r3.allow_reminder);

    let mut l = input(saturday());
    l.transfer_workdays.insert(saturday());
    l.makeup_workday_reminder = false;
    let r4 = decide(&l);
    assert_eq!(Category::MakeupWorkday, r4.category);
    assert!(!r4.allow_reminder);

    let mut m = input(saturday());
    m.ordinary_weekend_reminder = false;
    let r5 = decide(&m);
    assert_eq!(Category::OrdinaryWeekend, r5.category);
    assert!(!r5.allow_reminder);
}

#[test]
fn normal_weekday_always_allows_reminder() {
    let mut i = input(monday());
    i.public_holiday_reminder = false;
    i.ordinary_weekend_reminder = false;
    let r = decide(&i);
    assert_eq!(Category::NormalWeekday, r.category);
    assert!(r.allow_reminder);
}

#[test]
fn holiday_on_saturday_and_sunday_uses_public_holiday_category() {
    let mut i = input(saturday());
    i.public_holidays.insert(saturday());
    assert_eq!(Category::PublicHoliday, decide(&i).category);
    let mut j = input(sunday());
    j.public_holidays.insert(sunday());
    assert_eq!(Category::PublicHoliday, decide(&j).category);
}

#[test]
fn makeup_workday_on_saturday_and_sunday_has_priority() {
    let mut i = input(saturday());
    i.transfer_workdays.insert(saturday());
    i.ordinary_weekend_reminder = false;
    assert_eq!(Category::MakeupWorkday, decide(&i).category);
    let mut j = input(sunday());
    j.transfer_workdays.insert(sunday());
    j.ordinary_weekend_reminder = false;
    assert_eq!(Category::MakeupWorkday, decide(&j).category);
}

#[test]
fn same_date_matching_multiple_sets_follows_exact_priority() {
    let mut i = input(saturday());
    i.public_holidays.insert(saturday());
    i.transfer_workdays.insert(saturday());
    i.transfers = vec![transfer(saturday(), monday(), "segment")];
    i.makeup_workday_reminder = false;
    i.public_holiday_reminder = true;
    i.transfer_holiday_reminder = true;
    i.ordinary_weekend_reminder = true;
    let r = decide(&i);
    assert_eq!(Category::MakeupWorkday, r.category);
    assert!(!r.allow_reminder);
}

#[test]
fn mapping_without_a_public_holiday_does_not_change_classification() {
    let mut i = input(saturday());
    i.transfers = vec![transfer(saturday(), monday(), "segment")];
    i.transfer_holiday_reminder = false;
    i.ordinary_weekend_reminder = true;
    let r = decide(&i);
    assert_eq!(Category::OrdinaryWeekend, r.category);
    assert!(r.allow_reminder);
}

#[test]
fn transfer_mapping_is_isolated_to_the_supplied_timetable_list() {
    let other = vec![transfer(public_holiday(), saturday(), "other-table")];
    let current = vec![transfer(public_holiday(), sunday(), "current-table")];
    let mut i = input(public_holiday());
    i.public_holidays.insert(public_holiday());
    i.transfer_holiday_reminder = false;
    i.transfers = other.clone();
    let other_r = decide(&i);
    i.transfers = current.clone();
    let current_r = decide(&i);
    let mut j = input(public_holiday());
    j.public_holidays.insert(public_holiday());
    j.transfers = Vec::new();
    let unmapped_r = decide(&j);
    assert_eq!(Category::TransferHoliday, other_r.category);
    assert_eq!(Category::TransferHoliday, current_r.category);
    assert_eq!(Category::PublicHoliday, unmapped_r.category);
    assert!(!other_r.allow_reminder);
    assert!(!current_r.allow_reminder);
    assert!(unmapped_r.allow_reminder);
    assert!(other.iter().all(|t| t.segment_id != "current-table"));
    assert!(current.iter().all(|t| t.segment_id != "other-table"));
}
