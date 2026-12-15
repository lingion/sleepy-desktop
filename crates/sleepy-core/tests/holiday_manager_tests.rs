//! HolidayManagerTest.kt(13 用例, 其中 policy 联动 3 例待五规则策略迁入 core 后补)
//! + HolidaySkipDecisionTest.kt(4 用例) + HolidayGreyTransferTest.kt(3 用例)
//! + HolidayFastComputeGreyDaysTest.kt 纯决策部分逐条移植(b356e2349)。
//!
//! Context/缓存壳层(getCachedYearEntries/diskCache/网络 fetchEntries/
//! presentationCache 同步缓存引用)依赖 Android 平台, 归 app 壳层任务;
//! 本文件锁纯内存决策核: 参数化 entriesCache/开关/映射后行为逐位对齐。

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use sleepy_core::holiday_manager::{
    decide_grey, decide_skip_public_holiday, fast_compute_grey_days, is_weekend, parse_entries,
    refreshed_entries, should_grey_pure, year_data, HolidayEntry,
};
use sleepy_core::holiday_reminder_policy::{decide as policy_decide, Category, HolidayPolicyInput};
use sleepy_core::prefs::holiday::{
    merge_segments, to_sets, transfer_for, HolidayRange, HolidayTransferEntry, REMOVED,
    TYPE_PUBLIC_HOLIDAY, TYPE_TRANSFER_WORKDAY,
};

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn holiday() -> NaiveDate {
    d(2025, 1, 1)
}
fn saturday() -> NaiveDate {
    d(2025, 1, 4)
}
fn sunday_workday() -> NaiveDate {
    d(2025, 1, 26)
}
fn weekday() -> NaiveDate {
    d(2025, 1, 6)
}

fn entry(date: NaiveDate, name: &str, kind: &str) -> HolidayEntry {
    HolidayEntry {
        date,
        name: name.into(),
        kind: kind.into(),
    }
}

fn transfer(source: NaiveDate, target: NaiveDate, seg: &str) -> HolidayTransferEntry {
    HolidayTransferEntry {
        source_date: source,
        target_date: target,
        segment_id: seg.into(),
    }
}

// ===== decideGrey 三开关 =====

#[test]
fn decide_grey_respects_holiday_toggle() {
    assert!(decide_grey(
        holiday(),
        &BTreeSet::from([holiday()]),
        &BTreeSet::new(),
        true,
        false,
        false,
        false
    ));
    assert!(!decide_grey(
        holiday(),
        &BTreeSet::from([holiday()]),
        &BTreeSet::new(),
        false,
        false,
        false,
        false
    ));
}

#[test]
fn decide_grey_respects_weekend_toggle() {
    assert!(decide_grey(
        saturday(),
        &BTreeSet::new(),
        &BTreeSet::new(),
        false,
        true,
        false,
        false
    ));
    assert!(!decide_grey(
        saturday(),
        &BTreeSet::new(),
        &BTreeSet::new(),
        false,
        false,
        false,
        false
    ));
}

#[test]
fn decide_grey_can_ignore_makeup_workday() {
    let workdays = BTreeSet::from([sunday_workday()]);
    assert!(!decide_grey(
        sunday_workday(),
        &BTreeSet::new(),
        &workdays,
        false,
        true,
        true,
        false
    ));
    assert!(decide_grey(
        sunday_workday(),
        &BTreeSet::new(),
        &workdays,
        false,
        true,
        false,
        false
    ));
}

#[test]
fn decide_grey_never_greys_normal_weekday_without_holiday() {
    assert!(!decide_grey(
        weekday(),
        &BTreeSet::new(),
        &BTreeSet::new(),
        true,
        true,
        false,
        false
    ));
}

// ===== yearData / refreshedEntries =====

#[test]
fn effective_entries_preserve_network_rows_removed_by_user_overrides() {
    let effective_entry = entry(holiday(), "New Year", TYPE_PUBLIC_HOLIDAY);
    let result = year_data(vec![effective_entry.clone()], false, true);
    assert_eq!(vec![effective_entry], result.entries);
    assert!(result.available);
}

#[test]
fn unavailable_empty_fetch_is_distinct_from_successful_empty_year() {
    let unavailable = year_data(vec![], true, false);
    let successful_empty = year_data(vec![], false, true);
    assert!(!unavailable.available);
    assert!(unavailable.entries.is_empty());
    assert!(successful_empty.available);
    assert!(successful_empty.entries.is_empty());
}

#[test]
fn override_entries_do_not_make_failed_network_data_available() {
    let override_entries = vec![entry(holiday(), "User holiday", TYPE_PUBLIC_HOLIDAY)];
    let result = year_data(override_entries, true, false);
    assert!(!result.available);
}

#[test]
fn failed_refresh_with_cache_retains_cached_entries() {
    let cached = vec![entry(holiday(), "New Year", TYPE_PUBLIC_HOLIDAY)];
    let result = refreshed_entries(Some(cached.clone()), vec![], true);
    assert!(year_data(result.clone(), true, true).available);
    assert_eq!(cached, result);
}

#[test]
fn failed_refresh_without_cache_returns_unavailable_empty_data() {
    let result = refreshed_entries(None, vec![], true);
    assert!(result.is_empty());
    assert!(!year_data(result, true, false).available);
}

#[test]
fn successful_empty_refresh_replaces_cached_data_and_remains_available() {
    let cached = vec![entry(holiday(), "New Year", TYPE_PUBLIC_HOLIDAY)];
    let result = refreshed_entries(Some(cached), vec![], false);
    assert!(result.is_empty());
    assert!(year_data(result, false, true).available);
}

// ===== parseEntries =====

#[test]
fn parse_entries_sorts_and_keeps_supported_types() {
    let json = r#"{"year":2025,"dates":[
        {"date":"2025-01-26","name":"春节","type":"transfer_workday"},
        {"date":"2025-01-01","name":"元旦","type":"public_holiday"}]}"#;
    let entries = parse_entries(json);
    assert_eq!(
        vec![d(2025, 1, 1), sunday_workday()],
        entries.iter().map(|e| e.date).collect::<Vec<_>>()
    );
    assert_eq!(
        vec![TYPE_PUBLIC_HOLIDAY, TYPE_TRANSFER_WORKDAY],
        entries.iter().map(|e| e.kind.as_str()).collect::<Vec<_>>()
    );
}

#[test]
fn parse_entries_skips_bad_rows_and_malformed_documents() {
    // getJSONObject(i) 对非对象行抛异常 → 整体 catch 返回空(缺陷保留)。
    let json = r#"{"dates":[
        {"date":"bad","name":"x","type":"public_holiday"},
        {"date":"2025-01-06","name":"y","type":"other"}]}"#;
    assert_eq!(1, parse_entries(json).len());
    assert!(parse_entries("{not json").is_empty());
    assert!(parse_entries("{}").is_empty());
}

#[test]
fn parse_entries_non_object_row_aborts_whole_document() {
    // dates.getJSONObject(i) 非对象行抛 JSONException → catch 返回空, 不是逐行跳过。
    let json = r#"{"dates":[{"date":"2025-01-01","name":"x","type":"public_holiday"},5]}"#;
    assert!(parse_entries(json).is_empty());
}

#[test]
fn parse_entries_orgjson_lenient_and_smart_dates() {
    // org.json 宽容: 单引号; optString 数字强转; SMART 钳制 2025-02-31 → 02-28。
    let json = "{'dates':[{'date':'2025-02-31','name':7,'type':'public_holiday'}]}";
    let entries = parse_entries(json);
    assert_eq!(1, entries.len());
    assert_eq!(d(2025, 2, 28), entries[0].date);
    assert_eq!("7", entries[0].name);
    // 单位月日拒: 该行跳过。
    let json = r#"{"dates":[{"date":"2025-1-1","name":"x","type":"public_holiday"}]}"#;
    assert!(parse_entries(json).is_empty());
    // type 不筛: 未知类型行保留(安卓 parseEntries 不校验 type)。
    let json = r#"{"dates":[{"date":"2025-01-06","name":"y","type":"other"}]}"#;
    assert_eq!(1, parse_entries(json).len());
}

// ===== HolidaySkipDecisionTest =====

#[test]
fn skip_public_holiday_without_transfer() {
    let dd = d(2026, 10, 1);
    assert!(decide_skip_public_holiday(dd, &BTreeSet::from([dd]), false));
}

#[test]
fn public_holiday_with_transfer_mapping_is_not_skipped() {
    let dd = d(2026, 10, 1);
    assert!(!decide_skip_public_holiday(dd, &BTreeSet::from([dd]), true));
}

#[test]
fn date_not_in_holidays_is_not_skipped() {
    let dd = d(2026, 10, 1);
    assert!(!decide_skip_public_holiday(
        dd,
        &BTreeSet::from([d(2026, 5, 1)]),
        false
    ));
}

#[test]
fn empty_set_network_failed_state_is_not_skipped() {
    // 宁误报不丢课。
    let dd = d(2026, 10, 1);
    assert!(!decide_skip_public_holiday(dd, &BTreeSet::new(), false));
}

// ===== HolidayGreyTransferTest =====

fn national_day() -> NaiveDate {
    d(2026, 10, 1)
}
fn workday_oct() -> NaiveDate {
    d(2026, 10, 10)
}

#[test]
fn mapped_source_date_never_greys_even_if_holiday() {
    let holidays = BTreeSet::from([national_day(), d(2026, 10, 2), d(2026, 10, 3)]);
    let workdays = BTreeSet::from([workday_oct()]);
    let transfers = vec![transfer(national_day(), d(2026, 10, 8), "seg")];
    let is_mapped = transfer_for(national_day(), &transfers).is_some();
    assert!(!decide_grey(
        national_day(),
        &holidays,
        &workdays,
        true,
        true,
        true,
        is_mapped
    ));
}

#[test]
fn unmapped_holiday_still_greys() {
    let holidays = BTreeSet::from([national_day(), d(2026, 10, 2), d(2026, 10, 3)]);
    let workdays = BTreeSet::from([workday_oct()]);
    let transfers = vec![transfer(national_day(), d(2026, 10, 8), "seg")];
    let unmapped = d(2026, 10, 2); // 同段未映射的假日
    let is_mapped = transfer_for(unmapped, &transfers).is_some();
    assert!(decide_grey(
        unmapped, &holidays, &workdays, true, true, true, is_mapped
    ));
}

#[test]
fn empty_transfers_keeps_legacy_grey_behavior() {
    // 兼容锁: dateHasTransfer=false 时逐位等同旧签名结果。
    let holidays = BTreeSet::from([national_day(), d(2026, 10, 2), d(2026, 10, 3)]);
    let workdays = BTreeSet::from([workday_oct()]);
    let legacy = decide_grey(
        national_day(),
        &holidays,
        &workdays,
        true,
        true,
        true,
        false,
    );
    assert!(legacy);
}

// ===== fastComputeGreyDays 纯决策核(参数化缓存/开关) =====

fn year_cache(entries: Vec<HolidayEntry>) -> BTreeMap<i32, Vec<HolidayEntry>> {
    BTreeMap::from([(2025, entries)])
}

#[test]
fn fast_compute_grey_days_returns_empty_when_toggles_disabled() {
    let dates: BTreeMap<i32, NaiveDate> = (1..=7)
        .map(|day| (day as i32, d(2025, 1, day as u32)))
        .collect();
    let result = fast_compute_grey_days(
        &dates,
        false,
        false,
        false,
        Some(1),
        &[],
        &[],
        &year_cache(vec![]),
    );
    assert!(result.is_empty());
}

#[test]
fn fast_compute_grey_days_greys_weekends_and_skips_transfers() {
    let wednesday = d(2025, 1, 1); // 元旦
    let sat = d(2025, 1, 4);
    let sun = d(2025, 1, 5);
    let dates = BTreeMap::from([(3, wednesday), (6, sat), (7, sun)]);
    let transfers = vec![transfer(wednesday, d(2025, 1, 2), "seg")];
    let cache = year_cache(vec![entry(wednesday, "元旦", TYPE_PUBLIC_HOLIDAY)]);
    let result = fast_compute_grey_days(&dates, true, true, true, Some(1), &transfers, &[], &cache);
    assert!(result.contains(&6));
    assert!(result.contains(&7));
    assert!(!result.contains(&3));
}

#[test]
fn fast_compute_custom_workdays_only_apply_with_table_id() {
    // tableId=None: 映射 targetDate 不进补班豁免集合; 周六照常灰。
    let sat = d(2025, 1, 4);
    let dates = BTreeMap::from([(6, sat)]);
    let transfers = vec![transfer(d(2025, 1, 1), sat, "seg")];
    let cache = year_cache(vec![]);
    let without_table =
        fast_compute_grey_days(&dates, true, true, true, None, &transfers, &[], &cache);
    assert!(without_table.contains(&6));
    let with_table =
        fast_compute_grey_days(&dates, true, true, true, Some(1), &transfers, &[], &cache);
    assert!(!with_table.contains(&6));
}

#[test]
fn fast_compute_workday_exemption_requires_both_toggles() {
    // greyWeekend && ignoreWorkday 才用补班集合; ignoreWorkday=false 时周六仍灰。
    let network_workday = d(2025, 1, 4); // 周六
    let dates = BTreeMap::from([(6, network_workday)]);
    let cache = year_cache(vec![entry(network_workday, "班", TYPE_TRANSFER_WORKDAY)]);
    let exempt = fast_compute_grey_days(&dates, true, true, true, None, &[], &[], &cache);
    assert!(!exempt.contains(&6));
    let not_exempt = fast_compute_grey_days(&dates, true, true, false, None, &[], &[], &cache);
    assert!(not_exempt.contains(&6));
}

// ===== shouldGrey 纯参数版(网络集合+用户覆盖+映射) =====

#[test]
fn should_grey_pure_merges_overrides_and_custom_workdays() {
    // 网络: 元旦放假; 用户 REMOVED 抹掉 → 不再灰。
    let network = vec![entry(holiday(), "元旦", TYPE_PUBLIC_HOLIDAY)];
    let ov = HolidayRange {
        id: "id1".into(),
        name: "元旦".into(),
        start_date: holiday(),
        end_date: holiday(),
        kind: REMOVED.into(),
        source_key: Some("holiday:2025-01-01".into()),
    };
    assert!(should_grey_pure(
        holiday(),
        &network,
        &[],
        true,
        true,
        true,
        Some(1),
        &[]
    ));
    assert!(!should_grey_pure(
        holiday(),
        &network,
        &[ov],
        true,
        true,
        true,
        Some(1),
        &[]
    ));
}

#[test]
fn should_grey_pure_mapped_holiday_never_greys_and_target_is_workday() {
    // 10/1 放假映射到 10/11 周六: 源日永不灰; 目标周六被 customWorkdays 豁免。
    let national = national_day();
    let target = d(2026, 10, 11); // 周日
    let network = vec![entry(national, "国庆节", TYPE_PUBLIC_HOLIDAY)];
    let transfers = vec![transfer(national, target, "seg")];
    assert!(!should_grey_pure(
        national,
        &network,
        &[],
        true,
        true,
        true,
        Some(1),
        &transfers
    ));
    assert!(!should_grey_pure(
        target,
        &network,
        &[],
        true,
        true,
        true,
        Some(1),
        &transfers
    ));
    // tableId=None: customWorkdays 不生效, 目标周日灰。
    assert!(should_grey_pure(
        target,
        &network,
        &[],
        true,
        true,
        true,
        None,
        &transfers
    ));
}

#[test]
fn should_grey_pure_weekend_workday_exemption_requires_both_toggles() {
    let sat_workday = workday_oct(); // 2026-10-10 周六补班
    let network = vec![entry(sat_workday, "班", TYPE_TRANSFER_WORKDAY)];
    assert!(!should_grey_pure(
        sat_workday,
        &network,
        &[],
        true,
        true,
        true,
        None,
        &[]
    ));
    assert!(should_grey_pure(
        sat_workday,
        &network,
        &[],
        true,
        true,
        false,
        None,
        &[]
    ));
}

#[test]
fn is_weekend_matches_saturday_and_sunday() {
    assert!(is_weekend(saturday()));
    assert!(is_weekend(sunday_workday()));
    assert!(!is_weekend(weekday()));
    assert!(!is_weekend(holiday())); // 2025-01-01 周三
}

fn policy_input(
    date: NaiveDate,
    holidays: BTreeSet<NaiveDate>,
    workdays: BTreeSet<NaiveDate>,
    available: bool,
) -> HolidayPolicyInput {
    HolidayPolicyInput {
        date,
        public_holidays: holidays,
        transfer_workdays: workdays,
        transfers: Vec::new(),
        rules_enabled: true,
        public_holiday_reminder: false,
        transfer_holiday_reminder: true,
        makeup_workday_reminder: true,
        ordinary_weekend_reminder: true,
        data_available: available,
    }
}

#[test]
fn merged_user_override_participates_in_policy_classification() {
    let override_range = HolidayRange {
        id: "user-holiday".into(),
        name: "User holiday".into(),
        start_date: holiday(),
        end_date: holiday(),
        kind: TYPE_PUBLIC_HOLIDAY.into(),
        source_key: None,
    };
    let merged = merge_segments(&[], &[override_range]);
    let (holidays, workdays) = to_sets(&merged.active);
    let result = policy_decide(&policy_input(holiday(), holidays.clone(), workdays, true));
    assert!(holidays.contains(&holiday()));
    assert_eq!(Category::PublicHoliday, result.category);
    assert!(!result.allow_reminder);
}

#[test]
fn unavailable_empty_fetch_yields_data_unavailable_policy_decision() {
    let unavailable = year_data(vec![], true, false);
    let i = HolidayPolicyInput {
        public_holiday_reminder: false,
        transfer_holiday_reminder: false,
        makeup_workday_reminder: false,
        ordinary_weekend_reminder: false,
        ..policy_input(
            holiday(),
            BTreeSet::new(),
            BTreeSet::new(),
            unavailable.available,
        )
    };
    let decision = policy_decide(&i);
    assert_eq!(Category::DataUnavailable, decision.category);
    assert!(decision.allow_reminder);
}

#[test]
fn override_entries_do_not_make_failed_year_authoritative_for_policy() {
    let override_entries = vec![entry(holiday(), "User holiday", TYPE_PUBLIC_HOLIDAY)];
    let result = year_data(override_entries, true, false);
    let decision = policy_decide(&policy_input(
        holiday(),
        BTreeSet::from([holiday()]),
        BTreeSet::new(),
        result.available,
    ));
    assert_eq!(Category::DataUnavailable, decision.category);
    assert!(decision.allow_reminder);
}

// ===== mergeSegments → toSets 与 decideGrey 联动(HolidayManagerTest 非 policy 部分) =====

#[test]
fn merged_user_override_participates_in_grey_classification() {
    let override_range = HolidayRange {
        id: "user-holiday".into(),
        name: "User holiday".into(),
        start_date: holiday(),
        end_date: holiday(),
        kind: TYPE_PUBLIC_HOLIDAY.into(),
        source_key: None,
    };
    let merged = merge_segments(&[], &[override_range]);
    let (holidays, workdays) = to_sets(&merged.active);
    assert!(holidays.contains(&holiday()));
    assert!(workdays.is_empty());
    assert!(decide_grey(
        holiday(),
        &holidays,
        &workdays,
        true,
        true,
        true,
        false
    ));
}
