//! host-runtime 节假日内存/磁盘缓存状态层, 对位 HolidayManager 的有状态
//! 部分(基线 b356e2349 util/HolidayManager.kt:42-116)。
//!
//! - `entriesCache`(:42) / `yearFetchFailed`(:48) → [`HolidayCache`] 的两个
//!   内存态字段(单线程 egui 主循环持有, 对位 Android 的
//!   `ConcurrentHashMap`, 桌面无跨线程并发访问故用普通 `BTreeMap`)。
//! - `peekYearEntries`(:45) → [`HolidayCache::peek_year_entries`]: 只读
//!   内存, 未缓存回 `None`, 缓存了空年份回 `Some(&[])`, 从不触发网络/磁盘
//!   读取/JSON 解析(首帧 UI 快照专用)。
//! - `diskCache`(:59-71) → [`disk_cache`]: 单年磁盘只读, `loaded` 标记
//!   必须为真且字符串存在才生效, 包成 `{"dates":[...]}" `走核心层
//!   `parse_entries`(与 `cacheKey`/`loadedKey`:54-57 键名格式逐位对齐:
//!   `holiday_entries_<year>` / `holiday_entries_<year>_loaded`)。
//! - `writeDiskCache`(:72-82) → [`write_disk_cache`]: 条目序列化为
//!   `[{"date":..,"name":..,"type":..}]` 字符串, 与 `loaded=true` 同写。
//! - `getCachedYearEntries`(:96-104) → [`HolidayCache::get_cached_year_entries`]:
//!   内存命中直接回; 否则读磁盘, 命中则回填内存并一并返回; 两者皆无命中回
//!   空列表; 全程零网络 I/O, 与 `getYearEntries`(:200-213, 本批不含)的
//!   区别只在"磁盘未命中时是否发起网络拉取"。
//!
//! `schedule_pipeline.rs:555-583`(修复前)已有的多年批量磁盘只读私有函数
//! 迁至本文件 [`cached_year_entries`] 并导出, `schedule_pipeline.rs` 改为
//! 调用本文件版本, 键名格式与读取逻辑保持原样未改动(两处各自定义同一套
//! 键名逻辑的重复代码问题随本批一并清除)。

use std::collections::BTreeMap;

use sleepy_core::holiday_manager::parse_entries;
use sleepy_core::prefs::holiday::HolidayEntry;
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

fn cache_key(year: i32) -> String {
    format!("holiday_entries_{year}")
}

fn loaded_key(year: i32) -> String {
    format!("{}_loaded", cache_key(year))
}

/// diskCache 单年读取核心(:59-71): `loaded` 未置真 → `None`;
/// 字符串缺失 → `None`; 否则包装成 `{"dates":[...]}" ` 走 `parse_entries`
/// (基线对解析异常整体吞掉回 `null`, `parse_entries` 本身对坏结构已回
/// 空列表, 故这里无需额外 catch)。
fn read_disk_entries<S: PrefsStore>(prefs: &AppPrefs<S>, year: i32) -> Option<Vec<HolidayEntry>> {
    if !prefs.store().get_bool(&loaded_key(year), false) {
        return None;
    }
    let json = prefs.store().get_string_opt(&cache_key(year))?;
    let wrapped = format!("{{\"dates\":{json}}}");
    Some(parse_entries(&wrapped))
}

/// diskCache(ctx, year)(:59-71) 对外单年版本, 供 [`HolidayCache::get_cached_year_entries`]
/// 与直接只读查询复用。
pub fn disk_cache<S: PrefsStore>(prefs: &AppPrefs<S>, year: i32) -> Option<Vec<HolidayEntry>> {
    read_disk_entries(prefs, year)
}

/// writeDiskCache(ctx, year, entries)(:72-82): 条目数组序列化 + `loaded=true`
/// 同写(基线用 `apply()` 异步落盘, `PrefsStore` 写入语义按仓库既有实现,
/// 本函数只负责设值, 不额外加同步/异步保证)。
pub fn write_disk_cache<S: PrefsStore>(
    prefs: &mut AppPrefs<S>,
    year: i32,
    entries: &[HolidayEntry],
) {
    let arr: Vec<serde_json::Value> = entries
        .iter()
        .map(|e| {
            serde_json::json!({
                "date": e.date.to_string(),
                "name": e.name,
                "type": e.kind,
            })
        })
        .collect();
    let json = serde_json::to_string(&arr).unwrap_or_else(|_| "[]".to_string());
    prefs.store_mut().put_string(&cache_key(year), &json);
    prefs.store_mut().put_bool(&loaded_key(year), true);
}

/// schedule_pipeline.rs 迁入: getCachedYearEntries 的磁盘批量只读版本
/// (无内存态参与, `fast_compute_grey_days` 消费口径不变: 缺失年份即
/// 从结果 map 中缺席, 消费方按空集合兜底)。
pub fn cached_year_entries<S: PrefsStore>(
    prefs: &AppPrefs<S>,
    years: impl Iterator<Item = i32>,
) -> BTreeMap<i32, Vec<HolidayEntry>> {
    let mut out = BTreeMap::new();
    for year in years {
        if out.contains_key(&year) {
            continue;
        }
        if let Some(entries) = read_disk_entries(prefs, year) {
            out.insert(year, entries);
        }
    }
    out
}

/// HolidayManager 的内存态部分(`entriesCache`:42 / `yearFetchFailed`:48)。
/// 单线程持有, 生命周期由宿主(未来的 C 批取数管线)决定; 本批只暴露
/// `peekYearEntries`/`getCachedYearEntries` 两条读路径与回填写路径。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HolidayCache {
    entries_cache: BTreeMap<i32, Vec<HolidayEntry>>,
    year_fetch_failed: BTreeMap<i32, bool>,
}

impl HolidayCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// peekYearEntries(:45): 只读内存, 未缓存 → `None`, 缓存空年份 →
    /// `Some(&[])`; 从不触发磁盘读取/JSON 解析。
    pub fn peek_year_entries(&self, year: i32) -> Option<&Vec<HolidayEntry>> {
        self.entries_cache.get(&year)
    }

    /// isYearFetchFailed(:246): `yearFetchFailed[year] == true`。
    pub fn is_year_fetch_failed(&self, year: i32) -> bool {
        self.year_fetch_failed.get(&year).copied().unwrap_or(false)
    }

    /// `yearFetchFailed[year] = true`(:274,279,286,292 四处失败落槽), 供
    /// 未来取数管线(C 批)在拉取失败时调用; 本批无调用方, 仅作状态面导出。
    pub fn mark_year_fetch_failed(&mut self, year: i32) {
        self.year_fetch_failed.insert(year, true);
    }

    /// `yearFetchFailed.remove(year)`(:252,288 两处成功/强刷新清除失败态)。
    pub fn clear_year_fetch_failed(&mut self, year: i32) {
        self.year_fetch_failed.remove(&year);
    }

    /// `entriesCache[year] = entries`(:209,218,251,258 等多处写入), 供未来
    /// 取数管线在拉取成功后把结果回填内存; 本批无调用方, 仅作状态面导出。
    pub fn put_memory(&mut self, year: i32, entries: Vec<HolidayEntry>) {
        self.entries_cache.insert(year, entries);
    }

    /// getCachedYearEntries(:96-104): 内存命中直接回; 否则磁盘命中回填
    /// 内存并回; 否则空列表。全程零网络。
    pub fn get_cached_year_entries<S: PrefsStore>(
        &mut self,
        prefs: &AppPrefs<S>,
        year: i32,
    ) -> Vec<HolidayEntry> {
        if let Some(entries) = self.entries_cache.get(&year) {
            return entries.clone();
        }
        if let Some(entries) = disk_cache(prefs, year) {
            self.entries_cache.insert(year, entries.clone());
            return entries;
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleepy_core::prefs::store::JsonFilePrefs;

    fn prefs() -> AppPrefs<JsonFilePrefs> {
        AppPrefs::new(JsonFilePrefs::in_memory())
    }

    fn entry(date: &str, name: &str, kind: &str) -> HolidayEntry {
        HolidayEntry {
            date: date.parse().expect("valid date"),
            name: name.to_string(),
            kind: kind.to_string(),
        }
    }

    /// 移植 HolidayMemorySnapshotTest.snapshotOnlyExposesAlreadyLoadedYearsIncludingEmptyYears:
    /// 首帧 peek 对"磁盘已有但内存未加载"的年份必须是 None(不得偷读磁盘);
    /// 经 get_cached_year_entries 促成内存命中后 peek 才能看到, 空年份同理
    /// 回 Some(空), 完全未缓存的年份(year+2)全程 None。
    #[test]
    fn snapshot_only_exposes_already_loaded_years_including_empty_years() {
        let mut prefs = prefs();
        let year = 2043;
        write_disk_cache(
            &mut prefs,
            year,
            &[entry("2043-01-01", "New Year", "public_holiday")],
        );
        write_disk_cache(&mut prefs, year + 1, &[]);

        let mut cache = HolidayCache::new();
        assert_eq!(cache.peek_year_entries(year), None);
        assert_eq!(cache.peek_year_entries(year + 1), None);

        let entries = cache.get_cached_year_entries(&prefs, year);
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].date,
            "2043-01-01".parse::<chrono::NaiveDate>().unwrap()
        );
        assert_eq!(cache.peek_year_entries(year), Some(&entries));

        cache.get_cached_year_entries(&prefs, year + 1);
        assert_eq!(cache.peek_year_entries(year + 1), Some(&Vec::new()));
        assert_eq!(cache.peek_year_entries(year + 2), None);
    }

    /// 写入后能读回(任务书点名的额外用例): write_disk_cache → disk_cache
    /// 原样取回, 字段逐一核对。
    #[test]
    fn write_disk_cache_then_read_back_roundtrips() {
        let mut prefs = prefs();
        let entries = vec![
            entry("2026-01-01", "元旦", "public_holiday"),
            entry("2026-02-15", "调休", "transfer_workday"),
        ];
        write_disk_cache(&mut prefs, 2026, &entries);

        let read_back = disk_cache(&prefs, 2026).expect("loaded flag set");
        assert_eq!(read_back, entries);
    }

    #[test]
    fn disk_cache_without_loaded_flag_is_none() {
        let prefs = prefs();
        assert_eq!(disk_cache(&prefs, 1999), None);
    }

    #[test]
    fn get_cached_year_entries_memory_hit_skips_disk() {
        let prefs = prefs();
        let mut cache = HolidayCache::new();
        cache.put_memory(
            2050,
            vec![entry("2050-05-01", "Labour Day", "public_holiday")],
        );
        let entries = cache.get_cached_year_entries(&prefs, 2050);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "Labour Day");
    }

    #[test]
    fn fetch_failed_flag_marks_and_clears() {
        let mut cache = HolidayCache::new();
        assert!(!cache.is_year_fetch_failed(2025));
        cache.mark_year_fetch_failed(2025);
        assert!(cache.is_year_fetch_failed(2025));
        cache.clear_year_fetch_failed(2025);
        assert!(!cache.is_year_fetch_failed(2025));
    }

    #[test]
    fn cached_year_entries_batch_reads_only_loaded_years() {
        let mut prefs = prefs();
        write_disk_cache(
            &mut prefs,
            2030,
            &[entry("2030-10-01", "国庆", "public_holiday")],
        );
        let out = cached_year_entries(&prefs, vec![2029, 2030, 2031].into_iter());
        assert_eq!(out.len(), 1);
        assert!(out.contains_key(&2030));
        assert!(!out.contains_key(&2029));
        assert!(!out.contains_key(&2031));
    }
}
