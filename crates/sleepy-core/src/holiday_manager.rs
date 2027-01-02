//! HolidayManager.kt(b356e2349)纯决策核直译 — 灰显/跳过判定、年度数据
//! 可用性、刷新合并、API JSON 解析。全部纯函数, 无 Context/网络。
//!
//! 平台壳层(内存/磁盘缓存、HttpURLConnection fetchEntries、preload)归 app
//! 壳层任务; 本模块把缓存/开关/映射一律参数化, 决策行为逐位对齐。
//! HolidayEntry 数据类与 TYPE 常量单点复用 prefs::holiday。

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate};

pub use crate::prefs::holiday::{HolidayEntry, TYPE_PUBLIC_HOLIDAY, TYPE_TRANSFER_WORKDAY};

use crate::date_utils::parse_pattern_date;
use crate::prefs::holiday::{
    merge_segments, to_sets, transfer_for, HolidayRange, HolidayTransferEntry,
};
use crate::wakeup::compat::orgjson;

/// isWeekend: 周六(6)/周日(7)。
pub fn is_weekend(date: NaiveDate) -> bool {
    let day = date.weekday().number_from_monday();
    day == 6 || day == 7
}

/// decideSkipPublicHoliday: 在法定节假日集合内且未被调休映射 → 跳过课程提醒。
pub fn decide_skip_public_holiday(
    date: NaiveDate,
    holidays: &BTreeSet<NaiveDate>,
    date_has_transfer: bool,
) -> bool {
    holidays.contains(&date) && !date_has_transfer
}

/// HolidayYearData。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolidayYearData {
    pub entries: Vec<HolidayEntry>,
    pub available: bool,
}

/// yearData: 用户覆盖可分类具体日期, 但不能让失败的网络年份对其他日期变成权威。
pub fn year_data(
    entries: Vec<HolidayEntry>,
    fetch_failed: bool,
    has_cached_data: bool,
) -> HolidayYearData {
    HolidayYearData {
        entries,
        available: has_cached_data || !fetch_failed,
    }
}

/// refreshedEntries: 拉取失败有缓存保缓存, 无缓存回 fetched; 成功恒用 fetched。
pub fn refreshed_entries(
    cached: Option<Vec<HolidayEntry>>,
    fetched: Vec<HolidayEntry>,
    fetch_failed: bool,
) -> Vec<HolidayEntry> {
    if fetch_failed {
        cached.unwrap_or(fetched)
    } else {
        fetched
    }
}

/// parseEntries: org.json JSONObject 宽容解析; dates 缺失 → 空;
/// getJSONObject(i) 非对象行抛异常 → 整体 catch 返回空(缺陷保留, 非逐行跳过);
/// 日期坏行跳过(optString + Java SMART 解析), type 不筛; 按 date 稳定排序。
pub fn parse_entries(json: &str) -> Vec<HolidayEntry> {
    let Some(root) = orgjson::strict_object(json) else {
        return Vec::new();
    };
    let Some(dates) = orgjson::opt_array(&root, "dates") else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for element in dates {
        // dates.getJSONObject(i): 非对象抛 JSONException → 外层 catch 整体空。
        let Some(entry) = element.as_object() else {
            return Vec::new();
        };
        let Some(date) = parse_pattern_date(&orgjson::opt_string(entry, "date")) else {
            continue;
        };
        entries.push(HolidayEntry {
            date,
            name: orgjson::opt_string(entry, "name"),
            kind: orgjson::opt_string(entry, "type"),
        });
    }
    entries.sort_by_key(|e| e.date);
    entries
}

/// decideGrey 纯函数: 命中调休映射的放假日永不灰(issue#44) → 法定假开关 →
/// 周末开关(补班豁免需 ignoreWorkday) → 不灰。
#[allow(clippy::too_many_arguments)]
pub fn decide_grey(
    date: NaiveDate,
    holidays: &BTreeSet<NaiveDate>,
    workdays: &BTreeSet<NaiveDate>,
    grey_holiday: bool,
    grey_weekend: bool,
    ignore_workday: bool,
    date_has_transfer: bool,
) -> bool {
    if date_has_transfer {
        return false;
    }
    if grey_holiday && holidays.contains(&date) {
        return true;
    }
    if grey_weekend && is_weekend(date) {
        if ignore_workday && workdays.contains(&date) {
            return false;
        }
        return true;
    }
    false
}

/// fastComputeGreyDays 纯决策核: 开关/缓存/映射参数化。
/// year_entries = 各年缓存条目(getCachedYearEntries 结果); ranges = 用户覆盖段;
/// table_id 给定才启用映射(customWorkdays + hasTransfer)。返回应灰的星期几(1..7)。
#[allow(clippy::too_many_arguments)]
pub fn fast_compute_grey_days(
    dates_by_day: &BTreeMap<i32, NaiveDate>,
    grey_holiday: bool,
    grey_weekend: bool,
    ignore_workday: bool,
    table_id: Option<i64>,
    transfers: &[HolidayTransferEntry],
    ranges: &[HolidayRange],
    year_entries: &BTreeMap<i32, Vec<HolidayEntry>>,
) -> BTreeSet<i32> {
    if !grey_holiday && !grey_weekend {
        return BTreeSet::new();
    }
    let custom_workdays: BTreeSet<NaiveDate> = if table_id.is_some() {
        transfers.iter().map(|t| t.target_date).collect()
    } else {
        BTreeSet::new()
    };
    let empty: Vec<HolidayEntry> = Vec::new();
    let mut year_data_cache: BTreeMap<i32, (BTreeSet<NaiveDate>, BTreeSet<NaiveDate>)> =
        BTreeMap::new();
    let mut result = BTreeSet::new();
    for (day, date) in dates_by_day {
        let (holidays, network_workdays) =
            year_data_cache.entry(date.year()).or_insert_with(|| {
                let entries = year_entries.get(&date.year()).unwrap_or(&empty);
                let merged = merge_segments(entries, ranges);
                to_sets(&merged.active)
            });
        let workdays: BTreeSet<NaiveDate> = if grey_weekend && ignore_workday {
            network_workdays.union(&custom_workdays).copied().collect()
        } else {
            BTreeSet::new()
        };
        let has_transfer = table_id.is_some() && transfer_for(*date, transfers).is_some();
        if decide_grey(
            *date,
            holidays,
            &workdays,
            grey_holiday,
            grey_weekend,
            ignore_workday,
            has_transfer,
        ) {
            result.insert(*day);
        }
    }
    result
}

/// shouldGrey 纯参数版: 网络集合+用户覆盖合并; 补班集合 = 网络法定补班日 +
/// 映射 targetDate(仅 tableId 给定); 周末豁免需 greyWeekend && ignoreWorkday。
#[allow(clippy::too_many_arguments)]
pub fn should_grey_pure(
    date: NaiveDate,
    network_entries: &[HolidayEntry],
    ranges: &[HolidayRange],
    grey_holiday: bool,
    grey_weekend: bool,
    ignore_workday: bool,
    table_id: Option<i64>,
    transfers: &[HolidayTransferEntry],
) -> bool {
    let merged = merge_segments(network_entries, ranges);
    let (holidays, network_workdays) = to_sets(&merged.active);
    let custom_workdays: BTreeSet<NaiveDate> = if table_id.is_some() {
        transfers.iter().map(|t| t.target_date).collect()
    } else {
        BTreeSet::new()
    };
    let workdays: BTreeSet<NaiveDate> = network_workdays.union(&custom_workdays).copied().collect();
    let workdays_for_weekend: BTreeSet<NaiveDate> = if grey_weekend && ignore_workday {
        workdays
    } else {
        BTreeSet::new()
    };
    let has_transfer = table_id.is_some() && transfer_for(date, transfers).is_some();
    decide_grey(
        date,
        &holidays,
        &workdays_for_weekend,
        grey_holiday,
        grey_weekend,
        ignore_workday,
        has_transfer,
    )
}
