//! host-runtime 节假日组合取数管线, 对位 HolidayManager 的取数编排部分
//! (基线 b356e2349 util/HolidayManager.kt)。
//!
//! - `getYearEntries`(:200-213) → [`HolidayFetchPipeline::get_year_entries`]。
//! - `getYearData`(:215-226)、`yearData`(:228-237, 核心层 `year_data` 已就绪)
//!   → [`HolidayFetchPipeline::get_year_data`]。
//! - `refreshYearEntries`(:249-262)、`refreshedEntries`(:239-243, 核心层
//!   `refreshed_entries` 已就绪) → [`HolidayFetchPipeline::refresh_year_entries`]。
//! - `preload`(:329-332) → [`HolidayFetchPipeline::preload`]。
//! - `fetchEntries`(:265-297) 内部四处 `yearFetchFailed` 置位/清除已归纳进
//!   本文件 `apply_initial_outcome`/`apply_refresh_outcome` 两条落槽路径,
//!   与 Android `entriesCache`/`writeDiskCache` 落盘条件逐条对齐(见下)。
//!
//! Android 四个公开函数全是 `suspend`: 调用处在挂起点等待网络完成, 主线程
//! 本身不阻塞(Dispatchers.IO 切线程), 但"等到结果"这件事对调用方是同步的。
//! 桌面 egui/eframe 没有协程调度器, 一次绘制回调里阻塞等网络会直接冻帧,
//! 因此本文件改用"立即返回当前已知最佳值(内存/磁盘命中, 否则空) + 后台
//! 线程异步拉取 + 结果经 `mpsc::Sender`/`Receiver` 回投, 由 [`drain_results`]
//! 在下一次宿主调用时非阻塞取走并落槽"的桌面特有形状; 数据可见性因此滞后
//! 一帧（或若干帧, 取决于网络耗时), 但不改变最终落槽/缓存语义: 同一年份
//! 一旦后台拉取完成, 落盘/落内存的条件与 Android 源码逐条一致(见各方法
//! 文档)。这是实现方式差异(协程 vs 线程+通道), 不是数据语义差异, 按
//! plan_HOLIDAY_DATA.md 第四节"不做比安卓多的行为"口径, 本文件也不额外
//! 加重试/备用源/额外加固, 只做"不阻塞绘制"这一项平台适配。
//!
//! 本文件不改 main.rs, 不接界面(route_seam), 由后续批次(D: 设置页年份翻页
//! 接线; J: 提醒适配器)消费本文件导出的签名。

use std::collections::BTreeSet;
use std::sync::mpsc::{self, Receiver, Sender};

use sleepy_core::holiday_manager::{refreshed_entries, year_data, HolidayYearData};
use sleepy_core::prefs::holiday::HolidayEntry;
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

use crate::host::holiday_cache::{disk_cache, write_disk_cache, HolidayCache};
use crate::host::holiday_network::{fetch_entries, FetchFailed, HolidayHttp};

/// 某一年后台拉取的发起缘由: 初次取数(受 `pending` 去重保护, 缓存/磁盘已
/// 命中时根本不会触发)与强制刷新(每次调用必发起, 不去重, 对位 Android
/// `refreshYearEntries` 每次调用都新起一次 `fetchEntries`; 刷新分支额外
/// 携带发起时刻的缓存快照, 供完成时复算 `refreshedEntries` 落槽条件)。
#[derive(Debug, Clone, PartialEq, Eq)]
enum FetchKind {
    Initial,
    Refresh { cached: Option<Vec<HolidayEntry>> },
}

/// 后台线程拉取完成后经通道回投主线程的产物。
struct YearFetchOutcome {
    year: i32,
    kind: FetchKind,
    result: Result<Vec<HolidayEntry>, FetchFailed>,
}

/// 后台执行口: 生产实现用独立线程跑一次网络拉取, 完成后回调
/// `on_done`(闭包里把结果塞进通道发回主线程); 测试用同步内联执行, 既不
/// 新开线程也不等待, 保证单测确定性且绝不发真实网络请求(配合
/// `host::holiday_network::HolidayHttp` 的假传输层双重隔离)。
pub trait FetchSpawner<H: HolidayHttp> {
    fn spawn(
        &self,
        http: H,
        year: i32,
        on_done: Box<dyn FnOnce(Result<Vec<HolidayEntry>, FetchFailed>) + Send>,
    );
}

/// 生产后台执行器: 单发线程, 不阻塞调用方(对位 Android
/// `withContext(Dispatchers.IO)` 切线程语义, 桌面无协程调度器故用线程
/// 池外的单发 `std::thread::spawn`, 与仓库既有 `jw_login::runtime::
/// ThreadViewportTimer` 单发线程风格一致)。
#[derive(Debug, Default, Clone, Copy)]
pub struct ThreadFetchSpawner;

impl<H> FetchSpawner<H> for ThreadFetchSpawner
where
    H: HolidayHttp + Send + 'static,
{
    fn spawn(
        &self,
        http: H,
        year: i32,
        on_done: Box<dyn FnOnce(Result<Vec<HolidayEntry>, FetchFailed>) + Send>,
    ) {
        std::thread::spawn(move || {
            let result = fetch_entries(year, &http);
            on_done(result);
        });
    }
}

/// 节假日组合取数管线: 持有内存/失败态缓存([`HolidayCache`])、可注入的
/// HTTP 传输层与后台执行器, 对外四个方法逐一对位 Android
/// `getYearEntries`/`getYearData`/`refreshYearEntries`/`preload`。
///
/// 单线程 egui 主循环持有(与 `HolidayCache` 本身的并发假设一致); 磁盘读写
/// 走调用方传入的 `&mut AppPrefs<S>`, 不在后台线程内触碰(后台线程只做纯
/// 网络 I/O, 落盘/落内存一律回到主线程在 [`Self::drain_results`] 里做,
/// 规避 `PrefsStore` 跨线程 `Send` 约束, 也更贴近"网络层只管网络"的 A 批
/// 边界)。
pub struct HolidayFetchPipeline<H, Sp>
where
    H: HolidayHttp + Clone,
    Sp: FetchSpawner<H>,
{
    cache: HolidayCache,
    http: H,
    spawner: Sp,
    /// 已发起且尚未 drain 的初次取数年份集合, 防止同一年份在后台拉取完成
    /// 前被逐帧重复调用而反复起新线程(Android 协程挂起点天然只有一个
    /// in-flight 调用; 桌面逐帧轮询式调用若不去重会比安卓更激进地重复
    /// 发起网络请求, 这里的去重是为了不超过安卓的请求频度, 不是额外加固)。
    pending: BTreeSet<i32>,
    /// 批次D新增: 在途强制刷新年份集合(`refresh_year_entries` 不走
    /// `pending` 去重, 需独立集合才能对调用方暴露"是否正在刷新"这一真实
    /// 加载态——Android 侧对应 `HolidaySettingsScreen` 的 `isLoading` 局部
    /// 变量在 loadJob 协程挂起期间为真, 本集合是其桌面等价物, 仅供
    /// `is_year_loading` 读, 不参与取数/落槽判定)。
    refreshing: BTreeSet<i32>,
    tx: Sender<YearFetchOutcome>,
    rx: Receiver<YearFetchOutcome>,
}

impl<H, Sp> HolidayFetchPipeline<H, Sp>
where
    H: HolidayHttp + Clone,
    Sp: FetchSpawner<H>,
{
    pub fn new(http: H, spawner: Sp) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            cache: HolidayCache::new(),
            http,
            spawner,
            pending: BTreeSet::new(),
            refreshing: BTreeSet::new(),
            tx,
            rx,
        }
    }

    /// peekYearEntries(:45) 透传: 只读内存快照, 从不触发磁盘/网络。
    pub fn peek_year_entries(&self, year: i32) -> Option<&Vec<HolidayEntry>> {
        self.cache.peek_year_entries(year)
    }

    /// isYearFetchFailed(:246) 透传。
    pub fn is_year_fetch_failed(&self, year: i32) -> bool {
        self.cache.is_year_fetch_failed(year)
    }

    /// 批次D新增(桌面特有, Android 无对应导出函数——协程挂起点本身即是
    /// "是否在等待"的天然信号, 桌面逐帧轮询需要显式暴露): 该年份是否仍有
    /// 在途后台取数(初次取数 `pending` 或强制刷新 `refreshing` 任一命中)。
    /// 供设置页数据源卡渲染"加载中"转圈态, 不影响取数/落槽逻辑。
    pub fn is_year_loading(&self, year: i32) -> bool {
        self.pending.contains(&year) || self.refreshing.contains(&year)
    }

    /// 非阻塞取走后台线程已完成的取数结果并落槽(桌面特有收齐口, Android
    /// 无对应函数 — 协程挂起点本身就是"收齐", 桌面用帧驱动轮询代替)。
    /// 建议每帧调用一次(或在四个公开方法入口各自先调一次, 本文件四个
    /// 方法均已这样做, 调用方无需额外操心时序)。
    pub fn drain_results<S: PrefsStore>(&mut self, prefs: &mut AppPrefs<S>) {
        while let Ok(outcome) = self.rx.try_recv() {
            self.pending.remove(&outcome.year);
            self.refreshing.remove(&outcome.year);
            match outcome.kind {
                FetchKind::Initial => {
                    self.apply_initial_outcome(prefs, outcome.year, outcome.result)
                }
                FetchKind::Refresh { cached } => {
                    self.apply_refresh_outcome(prefs, outcome.year, cached, outcome.result)
                }
            }
        }
    }

    /// getYearEntries 取到 fetchEntries 结果后的落槽条件(:206-210):
    /// `entries.isNotEmpty() || !isYearFetchFailed(year)` 才写
    /// `entriesCache`+`writeDiskCache`。`fetchEntries` 本身的四处失败分支
    /// (:273-293)统一先把 `yearFetchFailed` 置真, 唯一的成功分支(非异常
    /// 结构)恒清除该标记(:288) — 因此成功时该条件恒真, 失败时
    /// `isYearFetchFailed` 恒真导致条件恒假, 等价于"成功必写, 失败必不写"
    /// 这一更简形式, 本函数直接按该等价形式实现。
    fn apply_initial_outcome<S: PrefsStore>(
        &mut self,
        prefs: &mut AppPrefs<S>,
        year: i32,
        result: Result<Vec<HolidayEntry>, FetchFailed>,
    ) {
        match result {
            Ok(entries) => {
                self.cache.clear_year_fetch_failed(year);
                self.cache.put_memory(year, entries.clone());
                write_disk_cache(prefs, year, &entries);
            }
            Err(FetchFailed) => {
                self.cache.mark_year_fetch_failed(year);
            }
        }
    }

    /// refreshYearEntries 取到 fetchEntries 结果后的落槽(:255-261):
    /// 失败 → 保留此前发起刷新那一刻的快照(已在 [`Self::refresh_year_entries`]
    /// 同步写回内存, 本函数失败分支无需再动内存, 只补标失败态);
    /// 成功 → 用新结果覆盖内存+磁盘, 并清除失败态。`resolved`
    /// (`refreshed_entries` 的返回值, 对位 Android 该 suspend 调用的直接
    /// 返回值)桌面不作为本函数返回值(后台完成时同步调用早已返回), 其效果
    /// 已通过内存落槽体现: 下一次 `get_year_entries`/`get_year_data` 会读到
    /// 与该值一致的内存态(失败时内存已是 `cached`, 成功时内存是 `fetched`,
    /// 与 `refreshed_entries(cached, fetched, fetch_failed)` 的两条分支结果
    /// 逐一对应)。
    fn apply_refresh_outcome<S: PrefsStore>(
        &mut self,
        prefs: &mut AppPrefs<S>,
        year: i32,
        cached: Option<Vec<HolidayEntry>>,
        result: Result<Vec<HolidayEntry>, FetchFailed>,
    ) {
        let fetch_failed = result.is_err();
        if fetch_failed {
            self.cache.mark_year_fetch_failed(year);
        } else {
            self.cache.clear_year_fetch_failed(year);
        }
        let fetched = result.unwrap_or_default();
        // 等价性核对(不改变落槽行为, 仅用于单测断言复算口径与核心层一致)。
        let _resolved = refreshed_entries(cached, fetched.clone(), fetch_failed);
        if !fetch_failed {
            self.cache.put_memory(year, fetched.clone());
            write_disk_cache(prefs, year, &fetched);
        }
    }

    fn spawn_fetch(&self, year: i32, kind: FetchKind) {
        let tx = self.tx.clone();
        let http = self.http.clone();
        self.spawner.spawn(
            http,
            year,
            Box::new(move |result| {
                let _ = tx.send(YearFetchOutcome { year, kind, result });
            }),
        );
    }

    /// getYearEntries(:200-213): 内存命中直接回; 否则磁盘命中回填内存并回;
    /// 否则发起一次后台拉取(若该年份尚无在途拉取), 本次调用立即回空列表
    /// (不阻塞绘制; 拉取结果由下一次 [`Self::drain_results`] 落槽后, 后续
    /// 调用方能看到)。
    pub fn get_year_entries<S: PrefsStore>(
        &mut self,
        prefs: &mut AppPrefs<S>,
        year: i32,
    ) -> Vec<HolidayEntry> {
        self.drain_results(prefs);
        if let Some(entries) = self.cache.peek_year_entries(year) {
            return entries.clone();
        }
        if let Some(entries) = disk_cache(prefs, year) {
            self.cache.put_memory(year, entries.clone());
            return entries;
        }
        if self.pending.insert(year) {
            self.spawn_fetch(year, FetchKind::Initial);
        }
        Vec::new()
    }

    /// getYearData(:215-226)+yearData(:228-237): `cacheEntries` 只读内存/
    /// 磁盘(不发起网络); 缺失时退回 [`Self::get_year_entries`](会按需发起
    /// 后台拉取)。`effective` 展开成逐日条目的口径与 Android
    /// `generateSequence` 等价(按用户覆盖 `merge_segments` 合并后的生效段
    /// 逐日展开)。`available` 由核心层 `year_data` 计算, 逐位对齐。
    pub fn get_year_data<S: PrefsStore>(
        &mut self,
        prefs: &mut AppPrefs<S>,
        year: i32,
    ) -> HolidayYearData {
        self.drain_results(prefs);
        let cache_entries = match self.cache.peek_year_entries(year) {
            Some(entries) => Some(entries.clone()),
            None => disk_cache(prefs, year),
        };
        let entries = match &cache_entries {
            Some(entries) => entries.clone(),
            None => self.get_year_entries(prefs, year),
        };
        if let Some(entries) = &cache_entries {
            self.cache.put_memory(year, entries.clone());
        }
        let ranges = prefs.get_holiday_ranges();
        let merged = sleepy_core::prefs::holiday::merge_segments(&entries, &ranges);
        let mut effective_entries = Vec::new();
        for segment in &merged.active {
            let mut date = segment.start_date;
            loop {
                effective_entries.push(HolidayEntry {
                    date,
                    name: segment.name.clone(),
                    kind: segment.kind.clone(),
                });
                if date >= segment.end_date {
                    break;
                }
                date = date.succ_opt().expect("holiday segment date overflow");
            }
        }
        year_data(
            effective_entries,
            self.cache.is_year_fetch_failed(year),
            cache_entries.is_some(),
        )
    }

    /// refreshYearEntries(:249-262): 先同步快照当前内存/磁盘缓存并回填
    /// 内存(对位 :250-251), 清除失败态(对位 :252), 再发起一次强制刷新的
    /// 后台拉取(不去重, 每次调用必发起新请求, 对位协程每次调用必新起一次
    /// `fetchEntries`)。本次调用立即返回该快照值(无缓存则空列表), 对位
    /// Android 挂起点返回值在"拉取仍在进行时调用方能看到的中间态"——两者
    /// 的真实区别只在"何时能看到刷新后的新值"(安卓挂起等待, 桌面下一帧
    /// drain 后可见), 不是返回值语义差异。
    pub fn refresh_year_entries<S: PrefsStore>(
        &mut self,
        prefs: &mut AppPrefs<S>,
        year: i32,
    ) -> Vec<HolidayEntry> {
        self.drain_results(prefs);
        let cached = match self.cache.peek_year_entries(year) {
            Some(entries) => Some(entries.clone()),
            None => disk_cache(prefs, year),
        };
        if let Some(entries) = &cached {
            self.cache.put_memory(year, entries.clone());
        }
        self.cache.clear_year_fetch_failed(year);
        self.refreshing.insert(year);
        self.spawn_fetch(
            year,
            FetchKind::Refresh {
                cached: cached.clone(),
            },
        );
        cached.unwrap_or_default()
    }

    /// preload(:329-332): 当前年 + 明年各调一次 `get_year_entries`(取数顺序
    /// 与去重逻辑完全复用, 不重复实现)。调用方(未来接线处)负责算出
    /// `current_year`(时钟原点归既有 `host::boot_clock`, 本函数不碰时钟)。
    pub fn preload<S: PrefsStore>(&mut self, prefs: &mut AppPrefs<S>, current_year: i32) {
        self.get_year_entries(prefs, current_year);
        self.get_year_entries(prefs, current_year + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::holiday_network::HolidayHttpError;
    use sleepy_core::prefs::store::JsonFilePrefs;
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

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

    fn body_with_entry(date: &str, name: &str, kind: &str) -> String {
        format!(r#"{{"dates":[{{"date":"{date}","name":"{name}","type":"{kind}"}}]}}"#)
    }

    /// FakeHttp 预设结果表的别名(clippy::type_complexity: 具名类型代替
    /// 内联嵌套泛型)。
    type FakeHttpTable = BTreeMap<i32, Result<(u16, String), HolidayHttpError>>;

    /// 假 HTTP 层: 按年份返回预设结果队列(每年一个固定结果, 够本文件场景
    /// 用; 不发真实网络请求)。
    #[derive(Clone)]
    struct FakeHttp(Rc<RefCell<FakeHttpTable>>);

    impl FakeHttp {
        fn new() -> Self {
            Self(Rc::new(RefCell::new(BTreeMap::new())))
        }

        fn set(&self, year: i32, result: Result<(u16, String), HolidayHttpError>) {
            self.0.borrow_mut().insert(year, result);
        }
    }

    impl HolidayHttp for FakeHttp {
        fn get(&self, url: &str) -> Result<(u16, String), HolidayHttpError> {
            // URL 固定格式 BASE_URL + year + ".json", 从中反解年份以匹配预设。
            let year: i32 = url
                .rsplit('/')
                .next()
                .and_then(|tail| tail.strip_suffix(".json"))
                .and_then(|y| y.parse().ok())
                .expect("fake url carries a year");
            self.0
                .borrow()
                .get(&year)
                .cloned()
                .unwrap_or(Err(HolidayHttpError))
        }
    }

    /// 同步内联执行器: 不新开线程, 调用即完成, 保证单测确定性且绝不发
    /// 真实网络请求(配合 `FakeHttp` 双重隔离)。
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

    /// 计数执行器: 记录 `spawn` 实际被调用的次数, 内部仍同步转发给
    /// `ImmediateSpawner`, 用于验证去重逻辑不重复起后台拉取。
    #[derive(Clone)]
    struct CountingSpawner(Rc<RefCell<u32>>);

    impl CountingSpawner {
        fn new() -> Self {
            Self(Rc::new(RefCell::new(0)))
        }

        fn count(&self) -> u32 {
            *self.0.borrow()
        }
    }

    impl<H: HolidayHttp> FetchSpawner<H> for CountingSpawner {
        fn spawn(
            &self,
            http: H,
            year: i32,
            on_done: Box<dyn FnOnce(Result<Vec<HolidayEntry>, FetchFailed>) + Send>,
        ) {
            *self.0.borrow_mut() += 1;
            ImmediateSpawner.spawn(http, year, on_done);
        }
    }

    fn pipeline() -> HolidayFetchPipeline<FakeHttp, ImmediateSpawner> {
        HolidayFetchPipeline::new(FakeHttp::new(), ImmediateSpawner)
    }

    /// getYearEntries 内存命中分支(:201): 不碰磁盘/网络, 直接回内存值。
    #[test]
    fn get_year_entries_memory_hit_skips_network() {
        let mut pipeline = pipeline();
        let mut prefs = prefs();
        pipeline
            .cache
            .put_memory(2030, vec![entry("2030-01-01", "元旦", "public_holiday")]);
        let entries = pipeline.get_year_entries(&mut prefs, 2030);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "元旦");
    }

    /// getYearEntries 磁盘命中分支(:202-205): 回填内存并返回, 不发起网络。
    #[test]
    fn get_year_entries_disk_hit_backfills_memory_skips_network() {
        let mut pipeline = pipeline();
        let mut prefs = prefs();
        write_disk_cache(
            &mut prefs,
            2031,
            &[entry("2031-05-01", "劳动节", "public_holiday")],
        );
        let entries = pipeline.get_year_entries(&mut prefs, 2031);
        assert_eq!(entries.len(), 1);
        assert_eq!(pipeline.peek_year_entries(2031), Some(&entries));
    }

    /// getYearEntries 全未命中分支(:206-212): 本次立即回空(不阻塞), 后台
    /// 拉取结果经下一次调用的 `drain_results` 落槽后方可见, 成功写
    /// 内存+磁盘且清除失败态。
    #[test]
    fn get_year_entries_miss_then_fetch_success_lands_next_call() {
        let mut pipeline = pipeline();
        let mut prefs = prefs();
        pipeline.http.set(
            2032,
            Ok((200, body_with_entry("2032-10-01", "国庆", "public_holiday"))),
        );

        let first = pipeline.get_year_entries(&mut prefs, 2032);
        assert!(first.is_empty(), "首次调用不阻塞绘制, 立即回空");

        let second = pipeline.get_year_entries(&mut prefs, 2032);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].name, "国庆");
        assert!(!pipeline.is_year_fetch_failed(2032));
        assert_eq!(
            disk_cache(&prefs, 2032).expect("success must write disk"),
            second
        );
    }

    /// getYearEntries 拉取失败分支(:273-293 四种失败统一到 `FetchFailed`):
    /// 不写内存/磁盘, 失败态持续可查。
    #[test]
    fn get_year_entries_fetch_failure_does_not_cache() {
        let mut pipeline = pipeline();
        let mut prefs = prefs();
        pipeline.http.set(2033, Ok((404, String::new())));

        let _ = pipeline.get_year_entries(&mut prefs, 2033);
        let second = pipeline.get_year_entries(&mut prefs, 2033);
        assert!(second.is_empty());
        assert!(pipeline.is_year_fetch_failed(2033));
        assert_eq!(disk_cache(&prefs, 2033), None);
        assert_eq!(pipeline.peek_year_entries(2033), None);
    }

    /// 批次 9①: 失败态不阻止下一次调用重新联网(`get_year_entries` 本身
    /// 不查 `is_year_fetch_failed`, 只有 `pending`/`refreshing` 去重"在途
    /// 请求", 失败完成后两者都已被 `drain_results` 清空)——与安卓源码
    /// `HolidayManager.getYearEntries`(:200-213) 逐行对照同样没有失败退避,
    /// 这是上游(调用方多久调一次)决定实际联网频度, 不是本管线该加的
    /// 限制。用 `CountingSpawner` 实测: 同一年份连续三次调用、每次之间都
    /// 等前一次失败结果落槽, 应该发起三次独立网络请求, 不是只发一次。
    #[test]
    fn get_year_entries_retries_network_on_every_call_after_failure() {
        let http = FakeHttp::new();
        http.set(2044, Ok((404, String::new())));
        let spawner = CountingSpawner::new();
        let mut pipeline = HolidayFetchPipeline::new(http, spawner.clone());
        let mut prefs = prefs();

        let _ = pipeline.get_year_entries(&mut prefs, 2044);
        let _ = pipeline.get_year_entries(&mut prefs, 2044);
        let _ = pipeline.get_year_entries(&mut prefs, 2044);

        assert_eq!(
            spawner.count(),
            3,
            "失败态持续存在不该拦住任何一次新调用重新发起网络请求, 与安卓同款行为一致"
        );
        assert!(pipeline.is_year_fetch_failed(2044));
    }

    /// 去重(:仅桌面特有, 对位"不做比安卓多的行为"): 同一年份在后台拉取
    /// 完成(被 drain)前被多次调用, 只应起一次后台拉取。
    #[test]
    fn get_year_entries_does_not_duplicate_in_flight_fetch() {
        let http = FakeHttp::new();
        http.set(
            2034,
            Ok((200, body_with_entry("2034-01-01", "元旦", "public_holiday"))),
        );
        let spawner = CountingSpawner::new();
        let mut pipeline = HolidayFetchPipeline::new(http, spawner.clone());
        let mut prefs = prefs();

        let _ = pipeline.get_year_entries(&mut prefs, 2034);
        let _ = pipeline.get_year_entries(&mut prefs, 2034);
        let _ = pipeline.get_year_entries(&mut prefs, 2034);

        assert_eq!(
            spawner.count(),
            1,
            "同一年份在完成前重复调用不应重复起后台拉取"
        );
    }

    /// getYearData hasCachedData=false 且拉取中分支: available 由
    /// `!fetch_failed` 决定(此刻尚未失败也未成功, 视为可用, 对位 Android
    /// `yearData` 的 `hasCachedData || !fetchFailed`)。
    #[test]
    fn get_year_data_no_cache_pending_fetch_is_available_until_marked_failed() {
        let mut pipeline = pipeline();
        let mut prefs = prefs();
        pipeline.http.set(
            2035,
            Ok((
                200,
                body_with_entry("2035-06-01", "儿童节", "public_holiday"),
            )),
        );

        let data = pipeline.get_year_data(&mut prefs, 2035);
        assert!(data.entries.is_empty());
        assert!(data.available, "尚未标记失败前默认可用");
    }

    /// getYearData 拉取失败后 available=false(无缓存+失败), entries 为空
    /// (覆盖无法让失败年份变权威, 对位 `yearData` 文档注释)。
    #[test]
    fn get_year_data_fetch_failure_without_cache_is_unavailable() {
        let mut pipeline = pipeline();
        let mut prefs = prefs();
        pipeline.http.set(2036, Ok((500, String::new())));

        let _ = pipeline.get_year_data(&mut prefs, 2036);
        let data = pipeline.get_year_data(&mut prefs, 2036);
        assert!(data.entries.is_empty());
        assert!(!data.available);
    }

    /// getYearData 命中缓存后按用户覆盖段展开逐日条目, available 恒真
    /// (hasCachedData=true)。
    #[test]
    fn get_year_data_cached_year_expands_segments_per_day() {
        let mut pipeline = pipeline();
        let mut prefs = prefs();
        write_disk_cache(
            &mut prefs,
            2037,
            &[
                entry("2037-10-01", "国庆", "public_holiday"),
                entry("2037-10-02", "国庆", "public_holiday"),
            ],
        );
        let data = pipeline.get_year_data(&mut prefs, 2037);
        assert_eq!(data.entries.len(), 2);
        assert!(data.available);
    }

    /// refreshYearEntries 成功分支(:255-258): 用新结果覆盖内存+磁盘并清除
    /// 失败态, 本次调用立即返回发起时刻的旧缓存快照。
    #[test]
    fn refresh_year_entries_success_overwrites_cache_after_drain() {
        let mut pipeline = pipeline();
        let mut prefs = prefs();
        write_disk_cache(
            &mut prefs,
            2038,
            &[entry("2038-01-01", "旧元旦", "public_holiday")],
        );
        pipeline.http.set(
            2038,
            Ok((
                200,
                body_with_entry("2038-01-02", "新年份", "public_holiday"),
            )),
        );

        let immediate = pipeline.refresh_year_entries(&mut prefs, 2038);
        assert_eq!(immediate[0].name, "旧元旦", "刷新发起瞬间返回旧快照");

        let after = pipeline.get_year_entries(&mut prefs, 2038);
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].name, "新年份", "下一帧 drain 后可见刷新结果");
        assert!(!pipeline.is_year_fetch_failed(2038));
    }

    /// refreshYearEntries 失败分支(:259-261): 内存保留发起时刻的快照不变
    /// (对位 `refreshedEntries(cached, fetched, true) == cached`), 不写磁盘。
    #[test]
    fn refresh_year_entries_failure_keeps_previous_cache() {
        let mut pipeline = pipeline();
        let mut prefs = prefs();
        write_disk_cache(
            &mut prefs,
            2039,
            &[entry("2039-01-01", "元旦", "public_holiday")],
        );
        pipeline.http.set(2039, Ok((500, String::new())));

        let immediate = pipeline.refresh_year_entries(&mut prefs, 2039);
        assert_eq!(immediate[0].name, "元旦");

        let after = pipeline.get_year_entries(&mut prefs, 2039);
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].name, "元旦", "刷新失败保留旧缓存, 不被清空");
        assert!(pipeline.is_year_fetch_failed(2039));
    }

    /// refreshYearEntries 无缓存且失败分支: 立即返回空列表(`cached=None`时
    /// `refreshed_entries` 的 `unwrap_or(fetched)` 分支, fetched 此刻尚未
    /// 知道, 桌面直接回空, 失败落槽后内存仍为空, 对位"无缓存失败回退
    /// fetched(此时也是空)"的等价结果)。
    #[test]
    fn refresh_year_entries_without_cache_and_failure_returns_empty() {
        let mut pipeline = pipeline();
        let mut prefs = prefs();
        pipeline.http.set(2040, Ok((404, String::new())));

        let immediate = pipeline.refresh_year_entries(&mut prefs, 2040);
        assert!(immediate.is_empty());

        let after = pipeline.get_year_entries(&mut prefs, 2040);
        assert!(after.is_empty());
        assert!(pipeline.is_year_fetch_failed(2040));
    }

    /// refreshYearEntries 不去重(对位协程每次调用必新起一次 fetchEntries):
    /// 与 `get_year_entries` 的去重形成对比, 本测试只断言"刷新调用必发起
    /// 后台拉取"这一点, 不断言并发语义(单测同步执行, 无真实并发竞争场景)。
    #[test]
    fn refresh_year_entries_always_spawns_a_new_fetch() {
        let http = FakeHttp::new();
        http.set(
            2041,
            Ok((200, body_with_entry("2041-01-01", "元旦", "public_holiday"))),
        );
        let spawner = CountingSpawner::new();
        let mut pipeline = HolidayFetchPipeline::new(http, spawner.clone());
        let mut prefs = prefs();

        let _ = pipeline.refresh_year_entries(&mut prefs, 2041);
        let _ = pipeline.refresh_year_entries(&mut prefs, 2041);

        assert_eq!(spawner.count(), 2, "刷新每次调用都应发起新的后台拉取");
    }

    /// preload(:329-332): 当前年与明年各触发一次 getYearEntries(复用其去重
    /// 与取数顺序), 两年份各自独立起一次后台拉取。
    #[test]
    fn preload_triggers_current_and_next_year() {
        let http = FakeHttp::new();
        http.set(
            2042,
            Ok((200, body_with_entry("2042-01-01", "元旦", "public_holiday"))),
        );
        http.set(
            2043,
            Ok((200, body_with_entry("2043-01-01", "元旦", "public_holiday"))),
        );
        let spawner = CountingSpawner::new();
        let mut pipeline = HolidayFetchPipeline::new(http, spawner.clone());
        let mut prefs = prefs();

        pipeline.preload(&mut prefs, 2042);
        assert_eq!(spawner.count(), 2, "当前年与明年各起一次后台拉取");

        let current = pipeline.get_year_entries(&mut prefs, 2042);
        let next = pipeline.get_year_entries(&mut prefs, 2043);
        assert_eq!(current.len(), 1);
        assert_eq!(next.len(), 1);
    }
}
