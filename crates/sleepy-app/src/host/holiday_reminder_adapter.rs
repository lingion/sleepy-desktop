//! 提醒侧节假日判定接入适配器 (对位 util/HolidayReminderPolicyAdapter.kt:8-31,
//! 基线 b356e2349)。
//!
//! Android `decide` 是 `suspend fun`, 但内部只调用 `HolidayManager.getYearData`
//! (非阻塞挂起点, 缓存命中直接返回, 未命中时发起一次异步拉取并以"本次先按
//! 已有数据/空数据回, 下次协程恢复时拿到新结果"的方式推进, 不会真的阻塞
//! UI 线程等网络)。桌面 C 批 `HolidayFetchPipeline::get_year_data` 走同一套
//! "内存/磁盘缓存优先命中, 未命中触发后台线程拉取后立即返回当前可用态"的
//! 非阻塞轮询口径, 因此本适配器直接调用 `get_year_data`, 不新增 peek 之外
//! 的第二套取数路径, 亦不在此处阻塞等待网络: 逐帧轮询调用与 Android 协程
//! 挂起点在"不阻塞主循环"这一行为上等价。
//!
//! 取不到数据(该年尚无缓存且首次拉取未完成或曾失败且无缓存兜底)时,
//! `HolidayYearData.available` 为 false; 向下传给纯核 `decide` 后走
//! `DataUnavailable` 分支恒放行提醒, 与 Android `dataAvailable=false` 分支
//! (:37-39) 逐位一致, 本文件不做任何额外兜底判断。
//!
//! 跨年: Android `decide` 仅用 `date.year` 取单一年度的 `publicHolidays`/
//! `transferWorkdays` 集合, `transfers`(`AppPrefs.getHolidayTransfers`)则不
//! 分年、全量返回, 调休记录本身自带 `source_date`/`target_date` 两个具体
//! 日期, 判定逻辑按这两个字段精确匹配, 不依赖"当年"口径。本适配器逐字
//! 照抄此分工: 只向节假日拉取管线请求 `date.year` 一个年度, 调休表来自
//! `AppPrefs::get_holiday_transfers` 的全量结果, 不额外为跨年(如 12/31→
//! 次年 1/2 的调休对)多取一个年度, 否则会比安卓多做行为。

use chrono::{Datelike, NaiveDate};

use sleepy_core::holiday_manager::{TYPE_PUBLIC_HOLIDAY, TYPE_TRANSFER_WORKDAY};
use sleepy_core::holiday_reminder_policy::{decide, HolidayPolicyInput, HolidayPolicyResult};
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

use crate::host::holiday_fetch_pipeline::{FetchSpawner, HolidayFetchPipeline};
use crate::host::holiday_network::HolidayHttp;

/// HolidayReminderPolicyAdapter.decide(ctx, date, tableId) (:9-30) 逐字移植。
///
/// `pipeline`/`prefs` 均为可变借用: `get_year_data` 可能据此发起一次后台
/// 拉取线程(落盘/落内存推迟到下一次 `drain_results`), `get_holiday_transfers`
/// 只读 `prefs`, 这里统一按管线签名要求可变借用, 不改变其只读语义。
pub fn decide_for_date<H, Sp, S>(
    pipeline: &mut HolidayFetchPipeline<H, Sp>,
    prefs: &mut AppPrefs<S>,
    date: NaiveDate,
    table_id: i64,
) -> HolidayPolicyResult
where
    H: HolidayHttp + Clone,
    Sp: FetchSpawner<H>,
    S: PrefsStore,
{
    let year_data = pipeline.get_year_data(prefs, date.year());

    let public_holidays = year_data
        .entries
        .iter()
        .filter(|e| e.kind == TYPE_PUBLIC_HOLIDAY)
        .map(|e| e.date)
        .collect();
    let transfer_workdays = year_data
        .entries
        .iter()
        .filter(|e| e.kind == TYPE_TRANSFER_WORKDAY)
        .map(|e| e.date)
        .collect();
    let transfers = prefs.get_holiday_transfers(table_id);

    decide(&HolidayPolicyInput {
        date,
        public_holidays,
        transfer_workdays,
        transfers,
        rules_enabled: prefs.is_holiday_reminder_rules_enabled(),
        public_holiday_reminder: prefs.is_holiday_reminder_public_holiday_enabled(),
        transfer_holiday_reminder: prefs.is_holiday_reminder_transfer_holiday_enabled(),
        makeup_workday_reminder: prefs.is_holiday_reminder_makeup_workday_enabled(),
        ordinary_weekend_reminder: prefs.is_holiday_reminder_ordinary_weekend_enabled(),
        data_available: year_data.available,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::holiday_fetch_pipeline::FetchSpawner;
    use crate::host::holiday_network::{fetch_entries, FetchFailed, HolidayHttpError};
    use sleepy_core::holiday_reminder_policy::Category;
    use sleepy_core::prefs::holiday::{HolidayEntry, HolidayTransferEntry};
    use sleepy_core::prefs::store::JsonFilePrefs;

    /// 不发真实网络请求: 固定返回传输层失败, 测试只关心缓存命中路径。
    #[derive(Clone)]
    struct AlwaysFailHttp;

    impl HolidayHttp for AlwaysFailHttp {
        fn get(&self, _url: &str) -> Result<(u16, String), HolidayHttpError> {
            Err(HolidayHttpError)
        }
    }

    /// 同步内联执行器(对位 `holiday_fetch_pipeline` 测试同款约定): 不新
    /// 开线程, `spawn` 调用内直接跑完并回调, 保证单测对"下一次调用落槽"
    /// 的时序断言确定性, 不依赖真实线程调度。
    #[derive(Clone, Copy, Default)]
    struct ImmediateSpawner;

    impl<H: HolidayHttp> FetchSpawner<H> for ImmediateSpawner {
        fn spawn(
            &self,
            http: H,
            year: i32,
            on_done: Box<dyn FnOnce(Result<Vec<HolidayEntry>, FetchFailed>) + Send>,
        ) {
            let result = fetch_entries(year, &http);
            on_done(result);
        }
    }

    fn pipeline() -> HolidayFetchPipeline<AlwaysFailHttp, ImmediateSpawner> {
        HolidayFetchPipeline::new(AlwaysFailHttp, ImmediateSpawner)
    }

    fn prefs() -> AppPrefs<JsonFilePrefs> {
        AppPrefs::new(JsonFilePrefs::in_memory())
    }

    fn enable_rules(prefs: &mut AppPrefs<JsonFilePrefs>) {
        prefs.set_holiday_reminder_rules_enabled(true);
        prefs.set_holiday_reminder_public_holiday_enabled(true);
        prefs.set_holiday_reminder_transfer_holiday_enabled(true);
        prefs.set_holiday_reminder_makeup_workday_enabled(true);
        prefs.set_holiday_reminder_ordinary_weekend_enabled(true);
    }

    /// 无数据(年份既无缓存且首次拉取已失败): available=false →
    /// DataUnavailable 放行, 对位 Android dataAvailable=false 分支
    /// (:37-39)。首次调用只发起后台拉取(`ImmediateSpawner` 同步跑完但
    /// 结果经通道回投, 要等下一次调用的 `drain_results` 才落槽失败态,
    /// 对位 `get_year_data_fetch_failure_without_cache_is_unavailable` 的
    /// 两次调用约定), 故丢弃首次结果, 断言第二次调用。
    #[test]
    fn no_data_yet_allows_reminder_as_unavailable() {
        let mut pipeline = pipeline();
        let mut prefs = prefs();
        enable_rules(&mut prefs);
        let date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();

        let _ = decide_for_date(&mut pipeline, &mut prefs, date, 1);
        let result = decide_for_date(&mut pipeline, &mut prefs, date, 1);

        assert_eq!(result.category, Category::DataUnavailable);
        assert!(result.allow_reminder);
    }

    /// 有数据: 命中法定节假日且当天无调休映射 → PublicHoliday 分类
    /// (与纯核 classify 优先级一致)。磁盘缓存先行写入, 规避依赖后台线程时序。
    /// 法定节假日提醒开关关闭(用户不想在节假日仍被提醒) → 拦截, 对位
    /// Android `publicHolidayReminder=false` 分支 (:44)。
    #[test]
    fn has_data_classifies_public_holiday_and_blocks() {
        let year = 2026;
        let date = NaiveDate::from_ymd_opt(year, 10, 1).unwrap();
        let entries = vec![HolidayEntry {
            date,
            name: "国庆节".to_string(),
            kind: TYPE_PUBLIC_HOLIDAY.to_string(),
        }];
        let mut prefs = prefs();
        enable_rules(&mut prefs);
        prefs.set_holiday_reminder_public_holiday_enabled(false);
        crate::host::holiday_cache::write_disk_cache(&mut prefs, year, &entries);
        let mut pipeline = pipeline();

        let result = decide_for_date(&mut pipeline, &mut prefs, date, 1);

        assert_eq!(result.category, Category::PublicHoliday);
        assert!(!result.allow_reminder);
    }

    /// 调休上班日(补班): 命中 transfer_workday 集合 → MakeupWorkday 分类
    /// (:60-61 补班日优先级最高)。补班日提醒开关关闭 → 拦截, 对位 Android
    /// `makeupWorkdayReminder=false` 分支 (:46)。
    #[test]
    fn transfer_workday_classifies_makeup_workday() {
        let year = 2026;
        let date = NaiveDate::from_ymd_opt(year, 2, 8).unwrap();
        let source = NaiveDate::from_ymd_opt(year, 1, 31).unwrap();
        let entries = vec![HolidayEntry {
            date,
            name: "春节调休".to_string(),
            kind: TYPE_TRANSFER_WORKDAY.to_string(),
        }];
        let mut prefs = prefs();
        enable_rules(&mut prefs);
        prefs.set_holiday_reminder_makeup_workday_enabled(false);
        crate::host::holiday_cache::write_disk_cache(&mut prefs, year, &entries);
        prefs.set_holiday_transfers(
            1,
            vec![HolidayTransferEntry {
                source_date: source,
                target_date: date,
                segment_id: "seg-1".to_string(),
            }],
        );
        let mut pipeline = pipeline();

        let result = decide_for_date(&mut pipeline, &mut prefs, date, 1);

        assert_eq!(result.category, Category::MakeupWorkday);
        assert!(!result.allow_reminder);
    }

    /// 跨年: 1 月 1 日(节假日年份=次年)只取该年度数据, 不把上一年 12 月的
    /// 公共节假日集合带进来; 验证只读该年并且不额外跨年合并。法定节假日
    /// 提醒开关关闭 → 拦截, 与 `has_data_classifies_public_holiday_and_blocks`
    /// 同一分支, 这里附带验证跨年取数口径。
    #[test]
    fn year_boundary_uses_only_target_year_entries() {
        let prev_year = 2025;
        let target_year = 2026;
        let jan1 = NaiveDate::from_ymd_opt(target_year, 1, 1).unwrap();
        let dec31_prev = NaiveDate::from_ymd_opt(prev_year, 12, 31).unwrap();
        let mut prefs = prefs();
        enable_rules(&mut prefs);
        prefs.set_holiday_reminder_public_holiday_enabled(false);
        crate::host::holiday_cache::write_disk_cache(
            &mut prefs,
            prev_year,
            &[HolidayEntry {
                date: dec31_prev,
                name: "上一年节假日".to_string(),
                kind: TYPE_PUBLIC_HOLIDAY.to_string(),
            }],
        );
        crate::host::holiday_cache::write_disk_cache(
            &mut prefs,
            target_year,
            &[HolidayEntry {
                date: jan1,
                name: "元旦".to_string(),
                kind: TYPE_PUBLIC_HOLIDAY.to_string(),
            }],
        );
        let mut pipeline = pipeline();

        let result = decide_for_date(&mut pipeline, &mut prefs, jan1, 1);

        assert_eq!(result.category, Category::PublicHoliday);
        assert!(!result.allow_reminder);
    }
}
