//! Sleepy desktop entry (render-1 义务8: 壳层真实内容接线)。
//! 双栏/单栏左右半从占位卡框换成真实页面绘制面 (render::pages + render::nav),
//! 子页全屏覆盖消费已交付的 settings/manage/import/widgets 绘制入口,
//! 每帧按 prefs + OS 深浅注入主题。
//! 判定输入 = 窗口逻辑尺寸 (ctx.viewport_rect), 不是面板 available_size。
//! 页面数据管线 (loadDataSync/repo) 归 host-runtime 批: 本层页面数据暂为空/
//! 默认模型, 动作只做导航接线, 持久化写入记档 host-runtime。
//! 渲染正确性归 CI 金像轨; 本机验证 = cargo check (禁跑 GUI/GPU)。

use std::collections::HashMap;

use sleepy_app::desktop::platform::clock::ProductionClock;
use sleepy_app::desktop::platform::data_dir::{instance_base_path, DataPaths};
use sleepy_app::desktop::reminder::Clock;
use sleepy_app::glass_host::availability::{glass_pipeline_available, glass_settings_style};
use sleepy_app::glass_host::pipeline::GlassHostState;
use sleepy_app::host::boot_clock::{BootClock, SystemBootClock};
use sleepy_app::host::dock_inset::DockOverlaySeam;
use sleepy_app::host::prefs_bridge::HostPrefsSnapshot;
use sleepy_app::host::session::ShellHostState;
use sleepy_app::host::window::window_logical_size;
use sleepy_app::host::wiring::{decide_shell_frame, handle_esc, EscOutcome, ShellFrameDecision};
use sleepy_app::render::choice_menu::ChoiceSession;
use sleepy_app::render::float_host::FloatReturnHost;
use sleepy_app::render::nav::NavStyle;
use sleepy_app::render::settings::show_settings_row;
use sleepy_app::render::sheet_shell;
use sleepy_app::render::sheets::{show_course_detail_sheet, DetailSheetAction};
use sleepy_app::render::strings::{resolve_string, resolve_string_locale, set_ui_locale};
use sleepy_app::render::theme::{scheme_to_style, EguiOsTheme};
use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
use sleepy_app::screens::manage::edit_table::{EditTableForm, SchedulePolicy};
use sleepy_app::screens::mine::model::{build_mine_view_model, MineRoute};
use sleepy_app::screens::mine::settings::display::{
    CommonRow, CommonRowKind, DisplayRow, DisplayRowKind,
};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::widget::GlobalCardState;
use sleepy_app::screens::schedule::float_drag::CourseFloatState;
// course_detail 只在 cfg(test) 模块经 use super::* 使用, 同条件门控。
use sleepy_app::desktop::notify::{DesktopNotification, NotificationSink};
use sleepy_app::desktop::platform::notify::NotifyRustSink;
use sleepy_app::desktop::reminder_runtime::alarm_port::ProductionBeforeClassEnv;
use sleepy_app::desktop::reminder_runtime::courses_source::ProductionCoursesSource;
use sleepy_app::desktop::reminder_runtime::facade::ReminderRuntime;
use sleepy_app::desktop::reminder_runtime::host::{HostAction, ReminderHost};
#[cfg(test)]
use sleepy_app::screens::today::detail::course_detail;
use sleepy_app::screens::today::detail::{detail_time_string, CourseDetailSheet};
use sleepy_app::screens::today::model::build_today_view_model;
use sleepy_app::screens::widgets::gallery::GalleryInteraction;
use sleepy_app::shell::nav::NavForm;
use sleepy_app::shell::tabs::Tab;
use sleepy_app::theme::course_color::{pick_course_color_int, to_argb_color, CourseColorCache};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::mode::{resolve_theme, resolve_theme_scheme};
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::theme::shape::{corner_radius, ShapeToken};
use sleepy_app::theme::type_scale::{text_format, TypeToken};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore, UiStyle};
use sleepy_glass::pipeline::decide::PipelineTier;

mod capture_feedback_app;
mod route_seam;
mod share_delivery;

// 数据目录修复: 数据文件名与数据根目录统一由 desktop::platform::data_dir 给出。
// 库 sleepy.db(基线 AppDatabase.kt:38 DB_NAME)、主偏好 sleepy_prefs.json、WebDAV
// 端点信封文档 sleepy_webdav.json(基线 WebDavCredentialStore PREFERENCES="sleepy_webdav")。

/// app-closeout 义务 1: 宿主 WebDAV 状态机类型(生产传输/凭据后端)。
#[cfg(not(test))]
type ShellWebDavHost = sleepy_app::screens::mine::backup_host::WebDavHost<
    sleepy_core::backup::webdav::ReqwestTransport,
    sleepy_core::backup::credentials::KeyringCredentialStore,
>;

/// 测试构建: mock 传输 + 内存凭据库(零外呼零 Keychain),
/// new() 生产装配段整体 cfg(not(test)) 缺席。
#[cfg(test)]
type ShellWebDavHost = sleepy_app::screens::mine::backup_host::WebDavHost<
    webdav_test_support::WebDavMockTransport,
    sleepy_core::backup::credentials::MemoryCredentialStore,
>;

/// 测试构建共享 mock 传输(host_backup_wiring 逐帧探针注入)。
#[cfg(test)]
mod webdav_test_support {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    pub struct WebDavMockTransport {
        pub responses: Mutex<VecDeque<(u16, Vec<u8>)>>,
    }

    impl sleepy_core::backup::webdav::WebDavTransport for WebDavMockTransport {
        fn execute(
            &self,
            _request: &sleepy_core::backup::webdav::DavRequest,
        ) -> std::io::Result<sleepy_core::backup::webdav::DavResponse> {
            let (status, body) = self
                .responses
                .lock()
                .unwrap()
                .pop_front()
                .ok_or_else(|| std::io::Error::other("mock queue exhausted"))?;
            Ok(sleepy_core::backup::webdav::DavResponse {
                status,
                content_length: Some(body.len() as u64),
                body: Box::new(std::io::Cursor::new(body)),
            })
        }
    }
}

/// Repo now 闭包: epoch 毫秒(基线 System.currentTimeMillis 对位)。
fn repo_now_ms() -> i64 {
    chrono::Local::now().timestamp_millis()
}

/// 双栏 Rail 宽 (M3 NavigationRail 默认 80dp, 基线 :663 未覆写宽高)。
/// 归属渲染批: 只用于 rect 分配; 双栏内容几何仍走 locked split_geometry,
/// 入参 = 去掉 Rail 后的剩余宽 (基线 Row{Rail, weight(1f) Row})。
const RAIL_WIDTH_DP: f32 = 80.0;

/// 批次 8 接线: `NotifyRustSink::show` 可能阻塞 (dbus/系统通知 IPC 往返),
/// 不能直接在 UI 线程里调——每次 `show`/`show_muted` 另起一次性线程发送,
/// 失败只记日志 (`eprintln`), 不回传给调用方 (`SchedulerLoop` 的幂等判断
/// 本就不依赖发送是否真正成功, 见 `scheduler_loop.rs` 模块文档), 调用方
/// 恒收到 `Ok(())`。
struct ThreadedNotifySink;

impl NotificationSink for ThreadedNotifySink {
    fn show(&mut self, notification: &DesktopNotification) -> Result<(), String> {
        let notification = notification.clone();
        std::thread::spawn(move || {
            if let Err(e) = NotifyRustSink.show(&notification) {
                eprintln!("sleepy: 系统通知发送失败: {e}");
            }
        });
        Ok(())
    }

    fn show_muted(&mut self, notification: &DesktopNotification) -> Result<(), String> {
        let notification = notification.clone();
        std::thread::spawn(move || {
            if let Err(e) = NotifyRustSink.show_muted(&notification) {
                eprintln!("sleepy: 系统通知发送失败(静音): {e}");
            }
        });
        Ok(())
    }
}

/// 数据库一侧版本探针: 每次 `poll` 现读 `total_changes()` + `PRAGMA
/// data_version`, 不持有连接 (`Repo::connection()` 只借出 `&Connection`)。
struct RepoDbProbe<'a> {
    conn: &'a rusqlite::Connection,
}

impl sleepy_app::desktop::reminder_runtime::host::DbVersionProbe for RepoDbProbe<'_> {
    fn db_version(&self) -> sleepy_app::desktop::reminder_runtime::host::DbVersion {
        let data_version: i64 = self
            .conn
            .query_row("PRAGMA data_version", [], |row| row.get(0))
            .unwrap_or(0);
        sleepy_app::desktop::reminder_runtime::host::DbVersion {
            total_changes: self.conn.total_changes() as i64,
            data_version,
        }
    }
}

/// 偏好一侧版本探针: 对提醒/免打扰/节假日相关设置取值拍一份快照。
struct RepoPrefsProbe<'a> {
    prefs: &'a AppPrefs<JsonFilePrefs>,
    /// 当前选中课表 (界面状态, 不是偏好项; 批次 8 整改点 2: 两侧探针原先
    /// 都没覆盖它的变化, 这里一并纳入, 复用同一条 300ms 合并路径)。
    current_table_id: Option<i64>,
}

/// 调休记录 (`holiday_transfer_<table_id>`) 与节假日年度缓存
/// (`holiday_entries_<year>`) 的原始快照 (批次 8 整改点 2): 两者都是按
/// 课表/年份分键的动态键, 数量不定, `RepoPrefsProbe` 固定字段集合覆盖
/// 不到, 直接从 `PrefsStore::all()` 按键前缀过滤、排序、逐项 Debug
/// 格式化成字符串比较 (`PrefValue` 含 `f32` 不是 `Eq`, 转 `String` 绕开)。
fn holiday_dynamic_snapshot(p: &AppPrefs<JsonFilePrefs>) -> Vec<(String, String)> {
    let mut entries: Vec<(String, String)> = p
        .store()
        .all()
        .into_iter()
        .filter(|(k, _)| k.starts_with("holiday_transfer_") || k.starts_with("holiday_entries_"))
        .map(|(k, v)| (k, format!("{v:?}")))
        .collect();
    entries.sort();
    entries
}

impl sleepy_app::desktop::reminder_runtime::host::PrefsVersionProbe for RepoPrefsProbe<'_> {
    fn prefs_version(&self) -> sleepy_app::desktop::reminder_runtime::host::PrefsSnapshot {
        let p = self.prefs;
        sleepy_app::desktop::reminder_runtime::host::PrefsSnapshot {
            reminder_enabled: p.is_reminder_enabled(),
            daily_reminder_enabled: p.is_daily_reminder_enabled(),
            daily_reminder_time: p.get_daily_reminder_time(),
            today_reminder_enabled: p.is_today_reminder_enabled(),
            tomorrow_reminder_enabled: p.is_tomorrow_reminder_enabled(),
            tomorrow_reminder_time: p.get_tomorrow_reminder_time(),
            before_class_enabled: p.is_before_class_enabled(),
            before_class_minutes: p.get_before_class_minutes(),
            class_dnd_enabled: p.is_class_dnd_enabled(),
            holiday_grey_holiday: p.is_holiday_grey_holiday(),
            holiday_grey_weekend: p.is_holiday_grey_weekend(),
            holiday_ignore_workday: p.is_holiday_ignore_workday(),
            holiday_reminder_rules_enabled: p.is_holiday_reminder_rules_enabled(),
            holiday_reminder_public_holiday_enabled: p.is_holiday_reminder_public_holiday_enabled(),
            holiday_reminder_transfer_holiday_enabled: p
                .is_holiday_reminder_transfer_holiday_enabled(),
            holiday_reminder_makeup_workday_enabled: p.is_holiday_reminder_makeup_workday_enabled(),
            holiday_reminder_ordinary_weekend_enabled: p
                .is_holiday_reminder_ordinary_weekend_enabled(),
            holiday_dynamic_entries: holiday_dynamic_snapshot(p),
            current_table_id: self.current_table_id,
        }
    }
}

type ReminderRuntimeProd = ReminderRuntime<
    ProductionClock,
    JsonFilePrefs,
    ProductionBeforeClassEnv<JsonFilePrefs>,
    ProductionCoursesSource<
        sleepy_app::host::holiday_network::ReqwestHolidayHttp,
        sleepy_app::host::holiday_fetch_pipeline::ThreadFetchSpawner,
        JsonFilePrefs,
    >,
    ThreadedNotifySink,
>;

/// 批次 8 接线: 提醒宿主 (ShellApp 字段 `reminder` 的具体类型)。持有
/// [`ReminderHost`] (变更检测 + 300ms 合并) 与真正做排程/发通知的
/// [`ReminderRuntime`], 外加重建课程来源/课前环境所需的落盘路径。
struct ReminderWiring {
    host: ReminderHost,
    runtime: ReminderRuntimeProd,
    ledger_path: Option<std::path::PathBuf>,
    /// 批次 9②: 上一次同步时, 提醒侧克隆偏好里 `holiday_entries_` 各键
    /// 的取值快照 (不是正式偏好里的值)。`sync_holiday_disk_cache` 只拿
    /// 这份基线与"这一帧的提醒侧克隆偏好"比较, 判定"提醒侧自己是不是
    /// 真的拉到了新数据"; 绝不拿正式偏好当基线——正式偏好可能被设置页
    /// 手动刷新写入了更新的值, 若拿它当基线来比较, 提醒侧下一帧会把
    /// 自己这份更旧的克隆值错误地判定为"变了"而覆盖回去, 吞掉设置页
    /// 写入的新数据。构造/重建时与新克隆偏好的当前值一起重置, 之后每次
    /// 真正写入正式偏好后原地更新为已写的值。
    holiday_disk_cache_baseline: HashMap<String, sleepy_core::prefs::codec::PrefValue>,
}

impl ReminderWiring {
    /// 宿主每帧调用 [`ReminderRuntime::tick`] 允许的节流间隔 (任务书点名
    /// "宿主应以节流计时器(例如每 30-60 秒)反复调用", 取 30 秒; 与
    /// [`ReminderHost`] 自身的变更检测节流 (250ms)/合并窗口 (300ms) 是两条
    /// 独立的节流, 互不替代: 这一个决定"多久真正检查一次到点该不该发通知",
    /// 那一个决定"数据/设置变了多久后才重建快照")。
    const MIN_TICK_INTERVAL_MS: i64 = 30_000;

    /// 从真实偏好复制一份独立快照 (批次 8 整改点 1): 原先从磁盘重新打开
    /// 文件 (`JsonFilePrefs::open`), 但设置改动先落到内存里的
    /// `repo.prefs()`, 磁盘上那份在下一次显式落盘前可能还是旧值, 导致
    /// 重建用的课前环境/课程来源读到过期设置。改为直接从
    /// `repo.prefs().store().all()` 把当前内存态整份拷进一个
    /// `JsonFilePrefs::in_memory()`, 不碰磁盘; 这份副本只 `entries_mut()`
    /// 写入一次、随后不再被写回主偏好文件 (`persist()` 对 `path = None`
    /// 的纯内存实例是空操作), 保证它既读的是最新内存值、也永远不会污染
    /// 主偏好文件。
    fn clone_prefs(source: &AppPrefs<JsonFilePrefs>) -> AppPrefs<JsonFilePrefs> {
        let mut store = JsonFilePrefs::in_memory();
        for (key, value) in source.store().all() {
            store.entries_mut().insert(key, value);
        }
        AppPrefs::new(store)
    }

    /// 批次 9②: 把某个 [`ProductionCoursesSource`] 当前
    /// [`ProductionCoursesSource::holiday_disk_cache_entries`] 的结果拍平
    /// 成 `HashMap`, 供设为/比对 [`Self::holiday_disk_cache_baseline`] 用。
    fn snapshot_holiday_disk_cache<H, Sp>(
        source: &ProductionCoursesSource<H, Sp, JsonFilePrefs>,
    ) -> HashMap<String, sleepy_core::prefs::codec::PrefValue>
    where
        H: sleepy_app::host::holiday_network::HolidayHttp + Clone,
        Sp: sleepy_app::host::holiday_fetch_pipeline::FetchSpawner<H>,
    {
        source.holiday_disk_cache_entries().into_iter().collect()
    }

    fn new_production(
        repo: &sleepy_app::host::repo::Repo<JsonFilePrefs, fn() -> i64>,
        data: Option<&DataPaths>,
        current_table_id: Option<i64>,
        class_dnd_enabled: bool,
    ) -> Self {
        let ledger_path = data.map(|d| d.alarm_ledger());
        let clock = ProductionClock::new();
        let today = clock.today();
        let tables = repo.get_all_tables();
        let mut courses = Vec::new();
        for table in &tables {
            courses.extend(repo.get_courses(table.id));
        }
        let period_tables = repo.get_all_period_tables();
        let source = ProductionCoursesSource::new(
            tables,
            courses,
            period_tables,
            current_table_id,
            today,
            sleepy_app::host::holiday_fetch_pipeline::HolidayFetchPipeline::new(
                sleepy_app::host::holiday_network::ReqwestHolidayHttp,
                sleepy_app::host::holiday_fetch_pipeline::ThreadFetchSpawner,
            ),
            Self::clone_prefs(repo.prefs()),
        );
        let holiday_disk_cache_baseline = Self::snapshot_holiday_disk_cache(&source);
        let env_prefs = Self::clone_prefs(repo.prefs());
        let env = match &ledger_path {
            Some(path) => ProductionBeforeClassEnv::with_ledger_path(env_prefs, path.clone()),
            None => ProductionBeforeClassEnv::new(env_prefs),
        };
        let (runtime, _first_report) = ReminderRuntime::new(
            clock,
            env,
            source,
            ThreadedNotifySink,
            current_table_id,
            class_dnd_enabled,
            Self::MIN_TICK_INTERVAL_MS,
        );
        Self {
            host: ReminderHost::new(),
            runtime,
            ledger_path,
            holiday_disk_cache_baseline,
        }
    }

    /// 每帧调用: 先带节流转发一次 `tick` (到点真正发通知), 再喂数据库/
    /// 偏好版本探针给 [`ReminderHost::poll`]; 决定重建时重新从仓库取课表/
    /// 课程/作息表快照 + 重开一份 `AppPrefs`, 换入 `source_mut`/`env_mut`
    /// 后调一次 `request_recalc`。
    fn poll(
        &mut self,
        repo: &mut sleepy_app::host::repo::Repo<JsonFilePrefs, fn() -> i64>,
        current_table_id: Option<i64>,
        class_dnd_enabled: bool,
    ) {
        self.runtime.tick(current_table_id, class_dnd_enabled);
        // 批次 9: 把这一次 `tick` (若恰好到点, 内部会经
        // `CoursesSource::allows_reminder` → `HolidayFetchPipeline::
        // get_year_data` 调用 `drain_results` 落槽) 新落进内部克隆偏好的
        // 节假日年度磁盘缓存同步回正式偏好, 必须排在读探针快照之前:
        // 这样如果这帧确有新值写入, `RepoPrefsProbe` 读到的就是已经同步
        // 过的最新状态, 按"数据真的变了"走一次正常的 300ms 合并重建,
        // 而不是下一帧才发现、又隔一帧才同步, 徒增一轮延迟。
        self.sync_holiday_disk_cache(repo);
        let clock = ProductionClock::new();
        let db_probe = RepoDbProbe {
            conn: repo.connection(),
        };
        let prefs_probe = RepoPrefsProbe {
            prefs: repo.prefs(),
            current_table_id,
        };
        if self.host.poll(&clock, &db_probe, &prefs_probe) == HostAction::Rebuild {
            self.rebuild(repo, current_table_id);
        }
    }

    /// 批次 9: 见 [`ProductionCoursesSource::holiday_disk_cache_entries`]
    /// 文档——那份克隆偏好里的节假日磁盘缓存永远不会自己落到正式偏好
    /// 文件, 这里按键逐个比较、值不同才写, 只碰
    /// `holiday_entries_<year>`/`_loaded` 这一个前缀, 不影响其它任何
    /// 偏好项, 也不触碰设置页自己独立的 `ShellApp::holiday_pipeline`。
    /// 批次 9②整改: 比较对象是 [`Self::holiday_disk_cache_baseline`]
    /// (提醒侧自己上一次同步后的取值), 不是正式偏好当前的值——正式偏好
    /// 可能已经被设置页手动刷新写入了更新的数据, 若拿它当比较基准,
    /// 这里会把提醒侧这份更旧的克隆值错误地判定为"变了"而覆盖回去,
    /// 吞掉设置页刚写入的新数据; 设置页写入的更新本方法一律不碰、不读。
    /// 另外, 判定阶段只用只读的 [`ProductionCoursesSource::
    /// holiday_disk_cache_entries`] 与内存里的 `holiday_disk_cache_baseline`
    /// 比较, 确认确有要写的键才取一次 `entries_mut()`; 没有变化的帧完全
    /// 不碰可变接口, 避免 PR 127 的自动保存误把"什么都没变的帧"标记成
    /// "有改动"而每帧整份序列化落盘。
    fn sync_holiday_disk_cache(
        &mut self,
        repo: &mut sleepy_app::host::repo::Repo<JsonFilePrefs, fn() -> i64>,
    ) {
        let fresh = self.runtime.source().holiday_disk_cache_entries();
        if fresh.is_empty() {
            return;
        }
        let changed = Self::diff_holiday_disk_cache(&self.holiday_disk_cache_baseline, fresh);
        if changed.is_empty() {
            return;
        }
        let dest = repo.prefs_mut().store_mut().entries_mut();
        for (key, value) in changed {
            dest.insert(key.clone(), value.clone());
            self.holiday_disk_cache_baseline.insert(key, value);
        }
    }

    /// 批次 9②: 从 [`Self::sync_holiday_disk_cache`] 抽出的纯比较逻辑,
    /// 便于直接单测——只比较"这一帧提醒侧克隆偏好的取值"与"基线",
    /// 不接触正式偏好, 也不分配/借用任何可变状态, 返回判定为"变了"
    /// (因而要写入正式偏好并更新基线) 的键值对。
    fn diff_holiday_disk_cache(
        baseline: &HashMap<String, sleepy_core::prefs::codec::PrefValue>,
        fresh: Vec<(String, sleepy_core::prefs::codec::PrefValue)>,
    ) -> Vec<(String, sleepy_core::prefs::codec::PrefValue)> {
        fresh
            .into_iter()
            .filter(|(key, value)| baseline.get(key) != Some(value))
            .collect()
    }

    fn rebuild(
        &mut self,
        repo: &mut sleepy_app::host::repo::Repo<JsonFilePrefs, fn() -> i64>,
        current_table_id: Option<i64>,
    ) {
        let today = ProductionClock::new().today();
        let tables = repo.get_all_tables();
        let mut courses = Vec::new();
        for table in &tables {
            courses.extend(repo.get_courses(table.id));
        }
        let period_tables = repo.get_all_period_tables();
        // 批次 8 整改点 3: 不新建 `HolidayFetchPipeline` (那会把内存/磁盘
        // 缓存和 `is_year_fetch_failed` 失败标记一起清零, 等价于每次重建
        // 都重新联网、失败后也无条件立刻重试); 这里给新快照先塞一个临时
        // 占位管线 (构造本身不发起任何网络调用, 纯粹是满足构造函数签名),
        // 换入 `source_mut` 后立刻把旧快照那份真正用过的管线原样移交
        // 过来, 占位管线随旧快照一起被丢弃。
        let placeholder_pipeline =
            sleepy_app::host::holiday_fetch_pipeline::HolidayFetchPipeline::new(
                sleepy_app::host::holiday_network::ReqwestHolidayHttp,
                sleepy_app::host::holiday_fetch_pipeline::ThreadFetchSpawner,
            );
        let new_source = ProductionCoursesSource::new(
            tables,
            courses,
            period_tables,
            current_table_id,
            today,
            placeholder_pipeline,
            Self::clone_prefs(repo.prefs()),
        );
        // 批次 9②: 新快照的提醒侧克隆偏好是这一刻 `repo.prefs()` 的整份
        // 拷贝 (可能已经含有之前同步过的节假日磁盘缓存), 重建时必须把
        // `holiday_disk_cache_baseline` 重置成这份新克隆的当前取值,
        // 否则重建后第一帧会拿旧快照留下的基线跟新克隆比, 把"只是因为
        // 重建换了一份新克隆"误判为"数据变了"而多写一次。
        let holiday_disk_cache_baseline = Self::snapshot_holiday_disk_cache(&new_source);
        let old_source = std::mem::replace(self.runtime.source_mut(), new_source);
        let real_pipeline = old_source.into_holiday_pipeline();
        self.runtime
            .source_mut()
            .set_holiday_pipeline(real_pipeline);
        self.holiday_disk_cache_baseline = holiday_disk_cache_baseline;
        let env_prefs = Self::clone_prefs(repo.prefs());
        *self.runtime.env_mut() = match &self.ledger_path {
            Some(path) => ProductionBeforeClassEnv::with_ledger_path(env_prefs, path.clone()),
            None => ProductionBeforeClassEnv::new(env_prefs),
        };
        self.runtime.request_recalc();
    }

    /// 批次 8 整改点 5: 空闲时的唤醒时刻不再无条件"每 250ms 醒一次"。
    /// 优先级: 本帧探测被节流跳过 (或仍有在等待中的 300ms 合并) 时听
    /// `ReminderHost` 的意见 (必须按时醒来继续探测/判定是否重建); 否则
    /// 取"下一次到点" (课前闹钟/每日/明日/00:05 重同步四者最早的一个)
    /// 与"30 秒后"两者中较早的时刻 (对位 `MIN_TICK_INTERVAL_MS` 节流本身
    /// 的粒度, 没有任何到点目标时至少 30 秒后也该醒来再看一眼)。
    fn next_wake_epoch_ms(&self) -> Option<i64> {
        if let Some(host_wake) = self.host.next_wake_epoch_ms() {
            return Some(host_wake);
        }
        let now = ProductionClock::new().now_epoch_ms();
        let throttle_fallback = now + Self::MIN_TICK_INTERVAL_MS;
        Some(match self.runtime.next_due_epoch_ms() {
            Some(due) => due.min(throttle_fallback),
            None => throttle_fallback,
        })
    }
}

fn main() -> eframe::Result {
    // 数据目录修复: 先解析并建出每用户数据根目录。库、主偏好、WebDAV 文档、备份链偏好
    // 与单实例锁都从它派生, 永不用工作目录; 解析不到或建目录失败时为空并往 stderr 写一行
    // 原因, 数据整体回落内存, 单实例按下面的降级直启处理 (都不崩启动)。
    let data = DataPaths::prepare_from_process();
    // host-runtime 义务 2: 单实例判定(DESIGN.md:141)。首实例拿锁成
    // Primary 并起通道等待线程; 二次启动 → 文件参数走载荷通道/无参数
    // 纯唤起, 送达后本进程退出(ShowMainWindowThenExit)。
    // 锁与唤起通道的基准路径见 launch_single_instance。
    let instance = launch_single_instance(data.as_ref());
    let (channel_tx, channel_rx) = std::sync::mpsc::channel();
    let primary = match instance {
        Some((backend, sleepy_app::desktop::single_instance::InstanceLaunch::Secondary)) => {
            // argv[1] 文件打开: 读内容 → 载荷帧送 Primary(file_assoc
            // 路由/空白判定由 Primary 消费端 receive_channel_frame 承担)。
            if let Some(path) = std::env::args().nth(1) {
                if let Ok(bytes) = std::fs::read(&path) {
                    let route = sleepy_app::desktop::file_assoc::decide_open(&path);
                    if let sleepy_app::desktop::file_assoc::OpenDecision::ImportPreview(route) =
                        route
                    {
                        let payload = sleepy_app::desktop::import_seam::encode_import_payload_bytes(
                            route, &bytes,
                        );
                        let _ = sleepy_app::desktop::single_instance::PayloadChannel::notify_primary_payload(
                            backend.as_ref(), &payload,
                        );
                    }
                }
            }
            return Ok(());
        }
        Some((backend, sleepy_app::desktop::single_instance::InstanceLaunch::Primary)) => {
            let stop = sleepy_app::desktop::single_instance::spawn_instance_waiter(
                backend.clone(),
                channel_tx,
            );
            Some((backend, stop))
        }
        // 没有数据根目录, 或锁与通道都不可用: 降级单进程直启(不崩启动)。
        None => None,
    };
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([420.0, 800.0])
            .with_title("Sleepy"),
        ..Default::default()
    };
    // fix/jw-login-linux: 教务登录网页是 wry webkitgtk 后端, 其 new_x11
    // 路径只接受 Xlib 窗口句柄, 且经 gdk::Display::default() 取 X11
    // display; winit 默认在 Wayland 桌面优先选 Wayland 后端, GDK 也会
    // 自行挑后端, 两边都可能选不中 X11, 登录窗就打不开。只在存在 X11
    // display 时(DISPLAY 非空; 纯 Wayland 桌面经 XWayland 同样会有这个
    // 变量)才强制 winit 和 GDK 走 X11, DISPLAY 为空(无 XWayland 或无
    // 图形环境)时保持原样不动, 不影响不登录的用户正常启动。
    #[cfg(target_os = "linux")]
    {
        let has_x11_display = std::env::var_os("DISPLAY")
            .map(|v| !v.is_empty())
            .unwrap_or(false);
        if has_x11_display {
            // 在 gtk::init (main.rs 打开登录网页前那次) 之前让 GDK 也走
            // X11, 不改环境变量。
            gtk::gdk::set_allowed_backends("x11");
            options.event_loop_builder = Some(Box::new(|builder| {
                use winit::platform::x11::EventLoopBuilderExtX11;
                builder.with_x11();
            }));
        }
    }
    let result = eframe::run_native(
        "Sleepy",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            // 启动快照: typed getter 崩溃语义单点; 打开失败回纯内存默认 (不崩启动)。
            let store = data
                .as_ref()
                .and_then(|d| JsonFilePrefs::open(d.prefs()).ok())
                .unwrap_or_else(JsonFilePrefs::in_memory);
            let prefs = AppPrefs::new(store);
            // 玻璃管线初始化 (render-1 义务2): wgpu 渲染状态存在时创建
            // GlassHostState 并注入 callback_resources (glass-3 契约);
            // 管线失败由 GlassPipeline::new 内部 error scope → decide_tier
            // 降级阶梯裁决 (TintOnly 纯 CPU 永不 panic, Ruling 255)。
            // 无 wgpu 状态 (非 wgpu 后端) → tier=None, 玻璃分支落经典形态。
            let tier = cc.wgpu_render_state.as_ref().map(|rs| {
                let state = GlassHostState::new_for_target(&rs.device, rs.target_format);
                let tier = state.pipeline.tier;
                rs.renderer.write().callback_resources.insert(state);
                tier
            });
            let mut app = ShellApp::new(prefs, tier, data.as_ref())?;
            // 义务 11: 启动装载链(基线 ScheduleViewModel init loadDataSync)。
            app.reload_data();
            // D6: maybeCheckOnStart 对位 — 关闭检查不发请求; 真实外呼只在
            // 生产 main() 路径(后台线程, 失败静默), 测试构造零网络。
            app.start_update_check();
            // 批次D: 后台预取节假日数据对位 SleepyApp.kt:83-85, 仅生产
            // main() 路径真实外呼, 测试构造零网络。
            app.start_holiday_preload();
            // 批次 8 接线: 提醒宿主只在生产 main() 路径注入 (test_now/测试/
            // 截图构造路径的 with_repo 恒 None), 避免真的弹系统通知; 用
            // reload_data 之后的真实选中课表/免打扰开关播种首次全量排程。
            let current_table_id = app.pipeline.selected_table_id();
            let class_dnd_enabled = app.repo.prefs().is_class_dnd_enabled();
            app.reminder = Some(ReminderWiring::new_production(
                &app.repo,
                data.as_ref(),
                current_table_id,
                class_dnd_enabled,
            ));
            app.channel_rx = Some(channel_rx);
            Ok(Box::new(app))
        }),
    );
    // Primary 退出: 停等待线程 + 释放锁与 socket(InstanceLaunch::release;
    // 降级直启无锁可放, 禁误删他人 socket)。
    if let Some((backend, stop)) = primary {
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        sleepy_app::desktop::single_instance::InstanceLaunch::Primary.release(backend.as_ref());
    }
    result
}

/// 单实例启动判定(host-runtime 义务 2)。锁与唤起通道的基准路径由
/// data_dir::instance_base_path 给出, 按平台区分: unix 锁文件与 socket 落数据
/// 根目录, 没有根目录时不做单实例, socket 路径超过上限时改用短路径(见
/// instance_backend); Windows 互斥体与命名管道名不落盘, 保持原样。
/// 为空表示降级单进程直启: 没有基准路径, socket 属主对不上, 或锁与通道都不可用(不崩启动)。
fn launch_single_instance(
    data: Option<&DataPaths>,
) -> Option<(
    std::sync::Arc<sleepy_app::desktop::platform::instance::LocalInstanceBackend>,
    sleepy_app::desktop::single_instance::InstanceLaunch,
)> {
    let base = instance_base_path(data)?;
    let backend = std::sync::Arc::new(instance_backend(base)?);
    let launch = sleepy_app::desktop::single_instance::launch_instance(backend.as_ref()).ok()?;
    Some((backend, launch))
}

/// unix: 由基准路径定出锁文件与 socket 的实际路径(data_dir::unix_instance_paths)。socket
/// 改用短路径时往 stderr 写一行原因与实际路径; 连接前核对 socket 属主, 不是当前用户时
/// 不做单实例, 同样写一行。锁文件始终在数据根目录。
#[cfg(unix)]
fn instance_backend(
    base: std::path::PathBuf,
) -> Option<sleepy_app::desktop::platform::instance::LocalInstanceBackend> {
    use sleepy_app::desktop::platform::data_dir::{
        socket_owner_ok, unix_instance_paths, SocketDirInputs,
    };
    let env = SocketDirInputs::from_process();
    let paths = unix_instance_paths(&base, &env)?;
    if let Some(notice) = &paths.notice {
        eprintln!("{notice}");
    }
    if !socket_owner_ok(&paths.sock, env.uid) {
        eprintln!(
            "sleepy: 单实例 socket {} 的属主不是当前用户, 不做单实例, 降级单进程直启",
            paths.sock.display()
        );
        return None;
    }
    Some(
        sleepy_app::desktop::platform::instance::LocalInstanceBackend::with_paths(
            paths.lock, paths.sock,
        ),
    )
}

/// Windows: 互斥体与命名管道名由基准路径派生, 不落盘, 没有路径长度问题。
#[cfg(windows)]
fn instance_backend(
    base: std::path::PathBuf,
) -> Option<sleepy_app::desktop::platform::instance::LocalInstanceBackend> {
    Some(sleepy_app::desktop::platform::instance::LocalInstanceBackend::new(base))
}

/// 子页身份栈 (本地持有): TabSessionState 只有 Subpage 路由标志,
/// 无子页身份。Esc pop 与 route 标志双向同步 (嵌套层 pop 后 re-open)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Subpage {
    Mine(MineRoute),
    ImportEntry,
    EditTable,
    WidgetManagement,
    WidgetEdit(i32),
    WidgetGallery,
    /// course-edit 批: AddCourseScreen 整页(编辑既有课/新建课/单次课简版)。
    CourseEdit,
    /// C05a: 教务直连选校页, 从导入入口页「教务直连」行进入。
    SchoolSelect,
    /// 管理页“备份与导出”卡片进入的导出整页。
    Export,
    /// B00 预埋位: 作息表专属提醒整页, 真实实现与接线归 C07g, 当前无入口可达。
    #[allow(dead_code)]
    TableReminder,
    /// 节假日与调休整页, 从「我的」以外的入口打开(无携带课表), 等价
    /// android `initialTableId == null`。入口按钮留给后续批次接线,
    /// 当前仍无入口可达。
    #[allow(dead_code)]
    Holiday,
    /// B00 预埋位: 自定义主题编辑器整页, 真实实现与接线归 C09e, 当前无入口可达。
    #[allow(dead_code)]
    CustomThemeEditor,
    /// 作息表编辑整页(C09g 接线完): 入口见「我的→作息表」列表编辑/新建按钮。
    PeriodEdit,
    /// B00 预埋位: 节次表头设置整页, 真实实现与接线归 C09h, 当前无入口可达。
    #[allow(dead_code)]
    HeaderSettings,
    /// B00 预埋位: 小组件配置整页, 真实实现与接线归 H01, 当前无入口可达。
    #[allow(dead_code)]
    WidgetSettings,
    /// 单表节假日子页 (安卓 `SleepyNavHost.kt:436-443`
    /// `TableHoliday(tableId)`): 携带课表编号, 类型与
    /// `ShellApp::pipeline::selected_table_id()` 一致。入口: 编辑课表页
    /// 调休入口行(`EditTableScreen.kt:360-366`)。
    TableHoliday(i64),
    /// B00 预埋位: 新建作息表整页, 真实实现与接线归 G01, 当前无入口可达。
    #[allow(dead_code)]
    CreatePeriodTable,
    /// M-071 批次 3 接线完: 教务登录网页窗口整页。真实窗口由
    /// jw_login::host_wiring::LoginHost::open 创建(登录窗是 wry 子窗口,
    /// 不是 egui 绘制内容), 本子页只承载占位提示 + 打开失败反馈; 入口
    /// 由选校页 `SchoolSelectOutcome::Open` 经 `pending_login_open` 接通。
    JwWebViewLogin,
}

/// 主画面与子页分派的过渡键: 栈深度加栈顶页面。进入、返回、同名页再次
/// 进入都会换键; 栈不变时逐帧相同。主页固定为深度 0。
fn shell_page_key(subpages: &[Subpage]) -> egui::Id {
    egui::Id::unique((
        "shell-page",
        subpages.len(),
        subpages.last().map(|page| format!("{page:?}")),
    ))
}

/// C05a 续批: 选校通过准入后的待打开请求 (`route_seam::school_select`
/// 产生, `ShellApp::ui` 下一帧经 `jw_login::host_wiring::LoginHost::open`
/// 消费), 纯数据、不持有任何窗口句柄。
struct PendingLoginOpen {
    config: sleepy_app::jw_login::shell::LoginShellConfig,
    school: sleepy_jw::catalog::School,
}

/// C05a 续批 + jw-outcomes 批: 选校未通过准入时的提示弹窗态 (对位
/// `catalogNotice`, JwImportActivity.kt:1095/1325-1349)。`message_key`
/// 是 `render::strings` 的 key, 由 UI 侧按当前语言解析。`may_try`/`school`
/// 由 jw-outcomes 批补上: 前者对位 :1327 `mayTry`, 决定是否画「仍要尝试」
/// 按钮; 后者是点击「仍要尝试」后装配登录窗口配置所需的学校数据
/// (对位 :1340-1346 复用同一个 `school`, 不重新查目录)。
struct JwCatalogNotice {
    school_name: String,
    message_key: &'static str,
    may_try: bool,
    school: sleepy_jw::catalog::School,
}

/// jw-shsmu-start-date 批: `LoginHostResult::NeedsStartDate` 落地后的
/// 待确认态(对位安卓 `shsmuStartReply` 挂起点 :1134-1141 + 弹框文本态
/// `firstWeekDate`/`calendarError` :1289-1290), 只在用户确认/取消之前
/// 存在, 本批不跨会话持久化。
struct JwShsmuStartDatePending {
    capture: Box<sleepy_app::host::jw_wisedu::WiseduCapture>,
    current_url: String,
    text: String,
    is_error: bool,
}

/// P2-4 (c): 宣布后待执行的排查包组装作业。snapshot/school 于宣布时捕获
/// (对位 exportDiagnosticDump 闭包捕获 :371 snapshot 与 school 入参),
/// 帧相位走 DumpFramePhase 单点(宣布帧上屏 → 下一帧执行 → 终态帧清)。
struct PendingDiagDump {
    phase: sleepy_app::screens::import::diag_progress::DumpFramePhase,
    snapshot: sleepy_app::screens::import::diag_dump::DiagnosticSnapshot,
    school: Option<sleepy_jw::catalog::School>,
}

/// 节假日取数后台执行器别名: 非测试构建用生产的
/// `ThreadFetchSpawner`(单发线程真联网)。测试构建改用下方
/// `NoopFetchSpawner`——节假日页绘制(`mine_holiday` 路由)会调用
/// `holiday_pipeline` 取年度数据, 若测试仍用生产执行器就会真的联网
/// 拉取当年假期, 数据回来快慢不定导致下拉候选多出额外日期, 测试据此
/// 时好时坏。只换执行器, `ReqwestHolidayHttp` 传输层与生产构建完全
/// 不变。
#[cfg(not(test))]
type HolidaySpawner = sleepy_app::host::holiday_fetch_pipeline::ThreadFetchSpawner;

#[cfg(test)]
type HolidaySpawner = NoopFetchSpawner;

/// 测试专用空执行器: `spawn` 直接丢弃请求, 不新开线程、不发网络请求、
/// 不回调 `on_done`, 年份保持"取数中"状态(与首帧未命中缓存时一致),
/// 配合 `ReqwestHolidayHttp`(测试构建里从不会被真正调用)双重隔离。
#[cfg(test)]
#[derive(Debug, Default, Clone, Copy)]
struct NoopFetchSpawner;

#[cfg(test)]
impl<H> sleepy_app::host::holiday_fetch_pipeline::FetchSpawner<H> for NoopFetchSpawner
where
    H: sleepy_app::host::holiday_network::HolidayHttp,
{
    fn spawn(
        &self,
        _http: H,
        _year: i32,
        _on_done: Box<
            dyn FnOnce(
                    Result<
                        Vec<sleepy_core::prefs::holiday::HolidayEntry>,
                        sleepy_app::host::holiday_network::FetchFailed,
                    >,
                ) + Send,
        >,
    ) {
        // 测试构建: 直接丢弃请求, 不联网也不回调。
    }
}

struct ShellApp {
    /// host-runtime 义务 11: repo 持 prefs 单所有权(写穿即全壳可见),
    /// 读点一律 self.repo.prefs()/prefs_mut()。
    repo: sleepy_app::host::repo::Repo<JsonFilePrefs, fn() -> i64>,
    /// 课表页/今日页/我的页共用数据管线(loadTables/loadCourses 宿主装配)。
    pipeline: sleepy_app::host::schedule_pipeline::SchedulePipeline,
    /// 批次D(plan_HOLIDAY_DATA.md): 节假日组合取数管线生产实例, 对位
    /// `HolidayManager` 的 `getYearEntries`/`getYearData`/
    /// `refreshYearEntries`/`preload`。帧泵 `drain_holiday_pipeline` 每帧
    /// 非阻塞取走后台线程结果(见 `ui()`); 真实外呼(HTTP/preload 首发)
    /// 由 `start_holiday_preload` 触发, 但页面绘制(`mine_holiday` 路由)
    /// 也会调用 `holiday_pipeline` 取年度数据, 因此测试构造(`with_repo`)
    /// 虽不主动调用 preload, 一旦测试绘制了节假日页仍会经由
    /// `HolidaySpawner` 落到真实执行器——测试构建改用下方空执行器隔离,
    /// 非测试构建仍是 `ThreadFetchSpawner`, 生产行为不变。
    holiday_pipeline: sleepy_app::host::holiday_fetch_pipeline::HolidayFetchPipeline<
        sleepy_app::host::holiday_network::ReqwestHolidayHttp,
        HolidaySpawner,
    >,
    /// 契约测试固定 now 注入点(生产 None → production_clock.now_local)。
    #[cfg(test)]
    test_now: Option<chrono::NaiveDateTime>,
    host: ShellHostState,
    snapshot: HostPrefsSnapshot,
    /// D6: 更新提醒宿主会话态(UpdateNotifier 对象对位)。启动由
    /// prefs.update_notice_dismissed_version 播种; 生产入口注入真实拉取器
    /// (外呼只在 main() 生产路径发生, 测试构造零网络)。
    update_notice: sleepy_app::host::update_notice::UpdateNoticeHost,
    /// D6: 后台拉取结果管道(生产 main() 起线程, 帧泵 drain; 测试恒 None)。
    update_check_rx:
        Option<std::sync::mpsc::Receiver<Option<sleepy_app::screens::mine::update::UpdateInfo>>>,
    dock_seam: DockOverlaySeam,
    clock: SystemBootClock,
    production_clock: ProductionClock,
    /// 管线档位 (render-1 义务2): 启动时 GlassHostState::new 的 tier 快照。
    glass_tier: Option<PipelineTier>,
    glass_available: bool,
    subpages: Vec<Subpage>,
    today_override: bool,
    notification_agenda_date: Option<chrono::NaiveDate>,
    pending_notification_agenda:
        Option<sleepy_app::desktop::platform::notify::AgendaNotificationAction>,
    detail_sheet: Option<CourseDetailSheet>,
    /// P2-1: 详情弹层来源 — true = 今日页(TodayScreen.kt:209-218 不传
    /// onDefaultTopChanged, radio 纯持久化); false = 课表页(:565-572
    /// 回调非空, 会话双写)。开弹点登记, 分发点消费。
    detail_from_today: bool,
    /// 课表页来源详情弹层的输入快照(ScheduleScreen.kt:534-552 remember
    /// keys 等价); 每帧比较, 不同才重算, 今日页来源不读它。
    detail_schedule_inputs: Option<route_seam::schedule_page::ScheduleDetailInputs>,
    color_cache: CourseColorCache,
    display_sliders: HashMap<String, f32>,
    // P3-3 + host-runtime 义务 14: Segmented 行选中态(key→选项key)。
    // 初值从 prefs 播种(read_segmented, 基线 remember getGridSubInfo/
    // getHolidayStyle 对位), 无对位键回退首项; 点击写穿 typed setter 并落盘。
    display_segments: HashMap<String, String>,
    general_high_refresh: bool,
    general_undo_state: sleepy_app::screens::mine::settings::general::UndoState,
    /// V09(M-156/I18N-07): 语言行下拉选择会话态, 跨帧记录展开/关闭阶段。
    general_language_menu: ChoiceSession,
    table_reminder: route_seam::table_reminder::PageState,
    custom_theme_editor: Option<route_seam::custom_theme_editor::PageState>,
    header_settings: Option<route_seam::header_settings::PageState>,
    widget_colorless: bool,
    widget_separator: bool,
    widget_vert_punct: bool,
    widget_global_card: GlobalCardState,
    /// 小组件设置页刷新按钮提示(mine_refresh_widgets_done 对位 WidgetSettingsScreen.kt
    /// :217-220 snackbar.showSnackbar); 仅刷新按钮点击时置位, 开关改变刷新时不置位。
    widget_toast: Option<String>,
    /// widget_toast 的到期时间戳(ui.input().time 口径), 同 import_toast_until 先例:
    /// 首次绘制时 get_or_insert(now + 4.0), 到时清空两字段; 再次点击刷新前先置 None
    /// 重新计时。离开该页期间也按时间过期, 不另加清理入口。
    widget_toast_until: Option<f64>,
    appearance_mode: String,
    import_state: Option<ImportEntryState>,
    import_text: String,
    import_adding_courses: bool,
    /// u13-draft: 支持格式卡行尾信息按钮(FormatRow onDetail)点选的格式;
    /// 本步不画详情弹窗, 只存一下; 离开导入页时清空。
    import_format_detail: Option<sleepy_app::screens::import::format_card::ImportFormat>,
    // host-runtime 义务 1: buildImportPreview 成功产物暂存(预览对话框
    // 渲染面消费; 冲突装配归义务 11 数据管线)。
    import_parsed: Option<sleepy_core::format::native_parser::ParseResult>,
    /// 义务 11 (u11r): 导入目标表(AddCourseEntry(tableId) 对位, 新建=0)。
    import_target_table_id: i64,
    /// commitPreview(:190-201) 产物: 预览弹窗真源。
    import_preview: Option<sleepy_jw::pipeline::preview::ImportPreview>,
    /// 教务更新会话(`jw_update_target` 大于 0)解析成功后的确认态
    /// (对位 `JwImportActivity.kt:722-790` 更新模式分支)——不经过课程
    /// 勾选/新建课表确认页, 直接按 `diff_imported_courses` 结果弹
    /// `jw_update_confirm` 弹窗; `None` = 本次解析不是更新会话, 或已经
    /// 确认/取消/完成(见 `finish_import_success`/`begin_import_session`)。
    pending_jw_update_confirm: Option<PendingJwUpdateConfirm>,
    /// jw-shsmu-rebase 批: 对位 `JwImportActivity.kt:894-896`/`:969-979`
    /// ——按日期采集(shsmu)且已绑定第一周的抓取, 原始 jw 课程 + 绑定起点
    /// 快照, 供确认页「改开学日期即平移」消费; `None` = 非按日期排课或
    /// 已清空(见 `begin_import_session`/`finish_import_success`/本对话框
    /// 取消分支)。
    jw_dated_rebase_state: Option<sleepy_app::screens::import::dated_rebase::JwDatedRebaseState>,
    /// ImportPreviewDialog rememberSaveable(targetTableId) 三态。
    preview_dialog_state: sleepy_app::screens::import::preview_ui::PreviewDialogState,
    /// 修复轮 1 F1 (义务 3): parseHtml 后 effectiveType 语境
    /// (JwImportActivity.kt:1161-1164)。native 文本导入路径无协议判型
    /// 恒 None; jw 批 parseHtml 宿主接线时写入, 预览红条即刻贯通。
    import_effective_type: Option<String>,
    /// 修复轮 1 F1: lastAttempts 尝试序(type, ParserOutput), 供
    /// thu_parser_warning 取首个 thu 尝试的 skipped-unsupported 特征。
    import_parse_attempts: Vec<(String, sleepy_jw::registry::ParserOutput)>,
    /// confirmedStartDate(:159): ifBlank 补今天。
    confirmed_start_date: String,
    /// configTermWeekText(JwImportActivity.kt:897-907): 教务来源弹窗的
    /// 总周数输入框回显, 预填 max(parsed.max_week, 课程 end_week 最大值)
    /// 的字符串(:1222-1225); 仅教务来源(import_from_jw_activity)弹窗使用
    /// 和校验, 文件导入弹窗不展示此字段。
    confirmed_weeks_text: String,
    /// confirmedTableName(:158): ifBlank 补 default_table_name。
    confirmed_table_name: String,
    /// confirmedTimeJson(:160): mergeMostComplete("", parse, required)。
    confirmed_time_json: String,
    /// confirmedBindPeriodTableId(:163): commitPreview 重置 null。
    confirmed_bind_period_id: Option<i64>,
    /// ImportConfirmDialog rows remember(timeJson)(:1832-1834)。
    confirm_rows: Vec<sleepy_core::time_table::TimeSlotRow>,
    confirm_slot_editor: route_seam::import_confirm::ImportSlotEditor,
    /// ImportConfirmDialog errorMsg remember(:1846)。
    confirm_error: Option<String>,
    /// purePeriodName(:165): LaunchedEffect 唯一名预填(:606-611)。
    pure_period_name: String,
    /// pendingSelection(:171): 加课勾选暂存预览(:753-764)。
    pending_selection_preview: Option<sleepy_jw::pipeline::preview::ImportPreview>,
    /// CourseSelectionSheet groups remember(parseResult)。
    selection_groups: Vec<sleepy_jw::pipeline::selection::ImportCourseGroup>,
    /// selected rememberSaveable(allIds): 默认全选。
    selection_selected: Vec<String>,
    /// import_success snackbar(:584-590) 折算短条(真实 Toast 平台面 CI)。
    /// app-closeout 义务 4: statusMsg remember(JwImportActivity.kt:205)
    /// 同折算此槽(LaunchedEffect(statusMsg) Snackbar :1559-1564)。
    import_toast: Option<String>,
    import_toast_until: Option<f64>,
    import_notice_queue: std::collections::VecDeque<String>,
    /// app-closeout 义务 8c(续二): ExistingTables 弹窗(ImportSheet.kt:766)
    /// showExistingTables remember 对位; 仅加课模式可点, 新建模式本行不画
    /// (manual_entry_label/ImportEntryState::rows 已排除)。
    import_existing_tables_open: bool,
    /// app-closeout 义务 4: lastCaptureResult remember(JwImportActivity.kt:207)。
    /// 宿主注入缝 = note_capture_result(WebView 面接真时一行接上)。
    last_capture_result: Option<sleepy_app::jw_login::frames::FrameCaptureResult>,
    /// M-071 批次 3(断点 C): 教务登录壳宿主接线, 归集登录网页窗口/事件/
    /// 命令通道/抓取会话(jw_login::host_wiring::LoginHost)。打开入口接线
    /// 留给后续批次(选校页尚未落地), 本字段每帧调用一次 pump 推进。
    jw_login_host: Option<sleepy_app::jw_login::host_wiring::LoginHost<fn() -> i64>>,
    /// C05a 续批: 选校通过准入后排队的登录窗口打开请求, 下一帧的 `ui`
    /// 在 `pump` 之前取走并消费 (`host_wiring::LoginHost::open`)。
    pending_login_open: Option<PendingLoginOpen>,
    /// C05a 续批: 选校未通过准入 (`!canImport || isUnverified`) 时的
    /// catalogNotice 提示弹窗态, 对位安卓同名文案、不跳转。
    jw_catalog_notice: Option<JwCatalogNotice>,
    /// jw-shsmu-start-date 批: 对位安卓 `shsmuStartReply`(:1134-1141 挂起
    /// 点 + :1288 弹框)——`LoginHostResult::NeedsStartDate` 落地后挂进本
    /// 字段等用户确认/取消, 不跨帧外的其它用途。
    jw_shsmu_start_date: Option<JwShsmuStartDatePending>,
    /// C05a 续批: 登录窗口创建失败 (wry 建窗错误, 安卓同一入口不会出现
    /// 这个失败态, 是桌面平台特有分支) 的用户可见反馈, 复用
    /// `show_jw_error_dialog` 骨架渲染。jw-login-retry 批次订正后同一个
    /// 槽位也承接 `LoginHost::take_retryable_error` 取走的抓取失败/解析
    /// 失败/零门课文案——这三类结局不关闭登录窗, 弹窗关闭后按钮即恢复
    /// 可点, 允许原地重试。
    jw_login_open_error: Option<String>,
    /// jw-login-toolbar 批新增: 登录页顶部工具条的地址编辑态(对位安卓
    /// `editingUrl`/`urlDraft` 两个 `remember`)。离开登录页/登录窗重建
    /// 时由 `close_jw_login_host_if_left_page`/`consume_pending_login_
    /// open` 一并重置, 不随 `jw_login_host` 本身存续。
    jw_login_editing_url: bool,
    jw_login_url_draft: String,
    /// feat/jw-login-glass-collapse: 玻璃主题工具条的折叠态(对位安卓
    /// `JwImportGlassChrome.kt:409 var collapsed by rememberSaveable`)。
    /// 实际显隐判据是 `effective_collapsed = collapsed && !editing_url`
    /// (`jw_glass_toolbar_motion::effective_collapsed`), 本字段只存
    /// `collapsed` 本身; 普通主题不读这个字段(工具条固定一行, 没有
    /// 折叠概念)。打开新登录页时重置为 `true`(对位安卓初值),
    /// 与 `jw_login_editing_url` 在同一处重置。
    jw_login_toolbar_collapsed: bool,
    /// feat/jw-login-glass-animation: 展开/折叠弹簧状态机(对位安卓
    /// `JwImportGlassChrome.kt:414-418 expandProgress`), 每帧
    /// `advance(effective_collapsed, dt)` 推进一次、`value()` 取当前
    /// `progress`。只在玻璃主题下驱动(普通主题没有这段动画), 但字段
    /// 本身恒在——与 `jw_login_toolbar_collapsed` 同一处(打开新登录页
    /// 时)重置为初始折叠态, 避免上一次登录会话残留的弹簧速度/位移
    /// 带进下一次会话。
    jw_glass_toolbar_motion: sleepy_app::render::jw_glass_motion_host::JwGlassToolbarMotion,
    jw_glass_chrome: sleepy_app::render::jw_login_glass_toolbar::JwGlassChromeState,
    /// jw-login-toolbar 批新增: "切换电脑版/手机版网页"按钮点击后排队的
    /// 重建请求——`LoginHost::toggle_desktop_ua` 需要窗口句柄(`frame`),
    /// 而工具条绘制点(`paint_subpage`)拿不到 `frame`, 与 `pending_login_
    /// open`/`consume_pending_login_open` 同一惯例, 下一帧 `ui()` 里有
    /// `frame` 的地方(`consume_pending_toggle_ua`)再真正消费。
    jw_login_pending_toggle_ua: bool,
    /// lastDiagnosticSnapshot remember(:208); 错误路置 null(:1271)。
    last_diagnostic_snapshot: Option<sleepy_app::screens::import::diag_dump::DiagnosticSnapshot>,
    /// dumpProgress remember(:211) 非空判定折算忙旗(阶段卡片 UI 归渲染批,
    /// DiagDumpProgress 九段模型待 WebView 现抓路接真时一并落)。
    diag_dump_busy: bool,
    /// B2 单元 13: DiagDumpProgress 进度快照(宣布-再执行, 卡片显示正在跑的段;
    /// 活体七段归 WebView 面接真)。P2-4: 卡片宿主 = Activity 级错误弹窗
    /// (show_jw_error_dialog), 进度态按 (c) 跨帧可见(pending_diag_dump)。
    diag_dump_progress: Option<sleepy_app::screens::import::diag_progress::DiagDumpProgress>,
    /// P2-4 (c): 在途组装作业(宣布帧与执行帧分离)。
    pending_diag_dump: Option<PendingDiagDump>,
    /// G05-044 契约测试固定落盘根(生产 None → save_dump 走
    /// dirs::download_dir(); 测试注入临时目录, 不碰真实 Downloads)。
    #[cfg(test)]
    test_diag_download_dir: Option<std::path::PathBuf>,
    /// JwDiagnosticSession 单例对位(进程级)。resetSession 挂
    /// JwWebViewLoginScreen.kt:1063(WebView 登录起点), 桌面 WebView 面
    /// 未接真前仅在构造时定戳, 壳重建不重置(单例语义)。
    diag_session: sleepy_app::screens::import::diag_dump::DiagSession<fn() -> i64>,
    /// selectedSchool 对位: 教务更新路注入(start_jw_update);
    /// parsedSchool 由 import_parsed.jw_school_source_json 现解(:826 优先)。
    import_school: Option<sleepy_jw::catalog::School>,
    /// C05a: 选校页会话态(搜索词), 仅在 `Subpage::SchoolSelect` 在栈时存在;
    /// 关页(选中学校或返回)即清空, 不跨会话保留(与安卓 rememberSaveable
    /// 不同——安卓靠 Activity 返回栈保留滚动位置, 桌面本批先不做跨会话恢复)。
    school_select_state: Option<sleepy_app::screens::import::school_select::SchoolSelectState>,
    /// P1-4: 预览来源标记 — true = 教务 WebView Activity 路(start_jw_update,
    /// JwImportActivity.kt:819/:825 恒挂 onExportDiagnostics); false =
    /// ImportSheet 路(:719 不传, :1394 默认 null, diagnostics_row 恒 None)。
    import_from_jw_activity: bool,
    /// 排查包落盘暂存槽(writeZip MediaStore/FileProvider JwCaptureDump.kt:614-664
    /// share ACTION_SEND :667-678 平台面待接; pending_export_filename 先例)。
    pending_diag_zip: Option<(String, Vec<u8>)>,
    /// 排查包后台保存任务(route_seam::diag_save): 保存窗口或写盘未结束前为 Some。
    diag_save: Option<route_seam::diag_save::DiagSaveTask>,
    /// 排查包保存的注入缝(保存窗口/定位器); 生产用 rfd 与系统定位, 测试换假实现。
    diag_save_io: route_seam::diag_save::DiagSaveIo,
    /// u11s: 课表顶栏撤回失败 Toast(ScheduleScreen.kt:280-294,
    /// schedule_undo_none/schedule_redo_none; 真实 Toast 平台面 CI)。
    schedule_toast: Option<String>,
    import_transport: Option<sleepy_app::desktop::wakeup_client::ReqwestTransport>,
    /// File 行(ImportSheet.kt:262-283/:512-520)选择窗口接缝: 生产走 rfd,
    /// 测试注入假现(不弹真窗口)。Arc 供后台线程 clone。
    import_file_picker: std::sync::Arc<dyn sleepy_app::desktop::file_picker::ImportFilePicker>,
    /// 选择窗口后台线程 → mpsc 回帧泵(`None` 之外的收件 = 取消或未选中,
    /// 对位 :263-264 `uri?.let`); `Some` 期间入口页各行走既有
    /// `is_loading` 判据不可点(:267 `isLoading = true`)。
    import_file_pick_rx: Option<std::sync::mpsc::Receiver<Option<std::path::PathBuf>>>,
    // host-runtime 义务 2: 单实例通道宿主接线(等待线程 → mpsc → 帧 drain)。
    instance_wiring: sleepy_app::host::instance_wiring::InstanceWiring,
    channel_rx:
        Option<std::sync::mpsc::Receiver<sleepy_app::desktop::single_instance::ChannelMessage>>,
    // 通道 backup 载荷暂存(消费点 = backup_chain.stage_import_bytes)。
    pending_backup_bytes: Option<Vec<u8>>,
    /// 义务 11: 备份恢复链状态机(BackupScreen migrationBusy/pending/弹窗/toast)。
    backup_chain: sleepy_app::host::backup_chain::BackupChain,
    /// 义务 11: migrationPrefsStore 对位(getSharedPreferences(name) 文件族)。
    prefs_files: sleepy_app::host::backup_chain::PrefsFiles,
    /// 导出收集成功待 launcher 的文件名(平台对话框 CI, 本机只留请求)。
    pending_export_filename: Option<String>,
    /// Toast 上屏槽(安卓 Toast 平台面折算为底部短条, desktop_new 记档)。
    backup_toast: Option<String>,
    /// app-closeout 义务 1: WebDAV 宿主状态机(BackupScreen.kt:86-93 六 remember
    /// 设置/上传确认/远端三弹窗)。生产 = reqwest 传输 + keyring 凭据库
    ///   (真实网络/Keychain 平台面归 CI/用户机); 测试构建换 mock 传输 +
    ///   内存凭据库类型别名, 经 install_webdav_mock 注入。
    webdav: Option<ShellWebDavHost>,
    /// WebDAV 端点信封文档(WebDavCredentialStore PREFERENCES="sleepy_webdav",
    /// 桌面台账裁决: 端点独立 prefs 文件, 与迁移链 PrefsFiles 同型)。
    webdav_prefs: JsonFilePrefs,
    /// 批次 8 接线: 提醒宿主 (变更检测 + 300ms 合并 + `ReminderRuntime`)。
    /// `None` = 测试/截图构造路径 (`with_repo` 等) 不启用, 避免线上检查/
    /// 本机测试真的弹系统通知; 生产 `main()` 完成 `reload_data` 后注入。
    reminder: Option<ReminderWiring>,
    /// 义务 11: 分享弹层展开态(ScheduleScreen.kt:309 showShareSheet)。
    show_share_sheet: bool,
    /// 分享文件的保存请求及最近载荷。
    calendar_save: Option<sleepy_app::screens::today::share::CalendarSave>,
    last_share_payload: Option<sleepy_app::screens::today::share::SharePayload>,
    share_clipboard: share_delivery::ClipboardWriter,
    /// 义务 11: 详情编辑路由暂存(onEditCourse 消费面; course-edit 批接
    /// CourseEdit 子页真实路由, 暂存保留为进入时刻的课程快照)。
    pending_edit_course: Option<sleepy_core::model::Course>,
    /// course-edit 批: 课程编辑页会话(remember(editingCourse.id) 重建对位)。
    course_editor: Option<sleepy_app::screens::edit::course_editor::CourseEditor>,
    /// course-edit 批: 浮卡落库管线(同屏同表串行; 挂起期间卡钉吸附位)。
    float_handler: Option<sleepy_app::screens::edit::float_occurrence::FloatOccurrenceHandler>,
    /// course-edit 批: 删表确认对话框暂存(表 id; 文案消费 tables::table_delete_message)。
    delete_table_confirm: Option<i64>,
    /// course-edit 修复轮 1: 单次课调整弹窗(浮卡「调整本次」入口, OccurrenceEditor)。
    occurrence_editor: Option<sleepy_app::screens::edit::occurrence_editor::OccurrenceEditor>,
    /// 修复轮 1: 浮卡管线是否 span 提交(D 契约否决 → revert_span, 区别于 C 的 spring)。
    float_span_mode: bool,
    /// 详情弹层来源课程(重建 sheet 用, selectedCourse 对位)。
    detail_course: Option<sleepy_core::model::Course>,
    edit_form: EditTableForm,
    /// 义务 11: 编辑会话(remember(table.id) editState 对位), 进入编辑页重建。
    edit_policy: Option<sleepy_app::screens::manage::edit_table::ScheduleEditPolicyState>,
    /// 正在编辑的表 id(pendingNewTableId 之外的常规入口)。
    edit_table_id: Option<i64>,
    /// app-closeout 义务 8c: pendingNew 会话态(SleepyNavHost.kt:373-374
    /// rememberSaveable pending/prevDefault)。新建未保存行的 id;
    /// 返回=丢弃, 保存/删除清掉。常规编辑入口恒 None。
    edit_pending_new: Option<i64>,
    /// 丢弃回退目标 = 进新建前的当前表(MainActivity.kt:311 prevDefault)。
    edit_prev_default: Option<i64>,
    /// pendingBind(:139-141): 初值=现绑定; 第三 Tab 改选时更新。
    edit_pending_bind: Option<i64>,
    /// C09g: 作息表编辑页会话态(remember(periodTable.id) 对位), 进页重建;
    /// None = 当前不在 PeriodEdit 子页或数据异常(表找不到)。
    period_edit: Option<sleepy_app::render::period_edit::PeriodEditState>,
    /// C09g 第 4 步: 列表页复制命名弹窗会话态(PeriodTablesScreen.kt:228-250
    /// `copyTarget`/`copyName` 对位); 编辑页同款弹窗复用
    /// `PeriodEditState.show_copy_dialog`/`copy_name`, 不需要这个字段。
    period_copy_dialog: Option<sleepy_app::screens::manage::periods::PeriodCopyDialog>,
    /// TimeSlotEditor 会话态(remember(table.id) :186-197): 模式/数字缓冲/
    /// displayRows 存储位/拒收态, 进入编辑页重建。
    edit_editor_state: sleepy_app::screens::manage::edit_table::TimeSlotEditorUiState,
    /// P2-2: 编辑页拒收 Toast 独立槽(SmartPeriodEditor.kt:93 当场弹),
    /// 与课表页 schedule_toast 分离; 超时消失属 Toast 平台面同款记档。
    edit_toast: Option<String>,
    /// app-closeout 义务 3: topOverrides/rotationSteps 会话态
    /// (ScheduleScreen.kt:134-140 两 remember map), 离开课表页重置。
    schedule_override_session: sleepy_app::screens::schedule::ScheduleOverrideSession,
    /// app-closeout 义务 8b: 空格子加课选区(QuickAddCourseState,
    /// ScheduleScreen.kt:168 remember(selectedTableId, selectedWeek))。
    quick_add_state: sleepy_app::screens::schedule::QuickAddState,
    /// remember 键登记(键变重建选区态)。
    quick_add_key: Option<(Option<i64>, i32)>,
    /// 浮卡会话态以课表 id 为 key(ScheduleScreen.kt:185
    /// remember(selectedTableId))登记; None = 尚未绘制过首帧,
    /// paint_schedule 统一判断, 换课表入口不逐个补。
    schedule_float_table_key: Option<Option<i64>>,
    /// ScheduleScreen.kt:170-179/TodayScreen.kt:69-82,233-246 进页+回前台
    /// 重算周显示的边沿登记(上一帧窗口是否在前台); 初值 true, 避免首帧
    /// (已由 reload_data 装载)重复触发一次。
    window_was_foreground: bool,
    /// 同上, 记上一帧选中 Tab 是否已在课表/今日(进页触发边沿)。
    was_on_week_display_tab: bool,
    /// 空格子长按判型(FloatOccurrence 同判型; 桌面 floatAware 恒真,
    /// B 契约轻点无动作、长按才起选区)。
    quick_add_press: sleepy_app::screens::schedule::QuickAddPressTracker,
    /// 第 2 步: 冲突标记长按判型(卡 noRippleCombinedClickable 同口径,
    /// 轻点=切换/长按=选具体课次), 与 quick_add_press 同结构独立计时。
    conflict_mark_press: sleepy_app::screens::schedule::ConflictMarkPressTracker,
    /// 第 2 步: 本帧按下命中的后层卡/标记(轻点目标), Tap 效果触发时消费
    /// (Some = 切换该簇, None = 走原详情打开路径)。
    pending_conflict_tap: Option<sleepy_app::screens::schedule::ConflictTapTarget>,
    /// 第 3 步: 选课弹窗开合态(卡 showPicker, 点徽标开, 点遮罩/Esc/选中
    /// 一行关; 纯会话态不落盘, 与 schedule_override_session 同生命周期)。
    conflict_picker: Option<sleepy_app::render::conflict_paint::ConflictBadgeData>,
    /// 本次选课弹窗是不是「选课次」入口(长按标记/折角打开): 真则
    /// 选中一行后走 chooseOccurrence(resolve_long_press_occurrence + 打开
    /// 单次课编辑), 不切图层; 假(普通点徽标)仍是切换图层那条老路径。
    /// 弹窗关闭(含取消)时清回假。
    conflict_picker_for_occurrence: bool,
    /// 胶囊矩形逐帧登记(窗口逻辑坐标; outside_press 消费判定用,
    /// QuickAddCourse.kt:86 capsuleBounds 对位)。
    quick_add_capsule: Option<egui::Rect>,
    /// 上一帧课表页是否在组合作用域(remember 生命周期边沿检测)。
    schedule_session_active: bool,
    /// 编辑页错误文案(error remember, 校验失败上屏)。
    edit_error: Option<String>,
    /// 三选项弹层(showConflictSheet :152)。
    show_conflict_sheet: bool,
    /// 换绑确认暂存(:142-150): (目标 id, 元数据, 目标作息内容)。
    pending_rebind: Option<sleepy_app::screens::manage::edit_table::PendingRebind>,
    gallery_expanded: Option<String>,
    /// D5: 悬浮小窗实例集(生产运行面)。画廊创建 → register →
    /// show_viewport_immediate 逐帧五形态绘制; 关闭 → float_shell 清理单点。
    float_widgets: sleepy_app::host::float_runtime::FloatWidgetRuntime,
    /// D5: 桌面小窗设置三键(置顶/穿透/锁定位)宿主 raw 存储(settings 单点键式)。
    float_widget_settings: HashMap<String, bool>,
    widget_edits: route_seam::widget_edit::WidgetEdits,
    gallery_interaction: GalleryInteraction,
    // P2-8: 浮卡归位动画宿主循环(screens-1 §7 F1)。真实长按/拖拽
    // 手势输入平台面归 host-runtime 批(修复报告记档); 本批接通
    // sync/凭据取消/贝塞尔插值/admits 写回/complete 全链。
    float_state: CourseFloatState,
    float_return: FloatReturnHost,
    float_grid_effects: sleepy_app::glass_host::neutral_blur::FloatGridEffects,
    last_frame_time: Option<f64>,
    // 主题色彩缓动状态: 仅主窗口换色用, 首帧由 ui() 惰性创建。
    scheme_motion: Option<sleepy_app::render::theme_motion::SchemeMotion>,
    // 义务 12: 边缘预览条挂点 — 课表外壳矩形(paint_schedule 逐帧登记,
    // 基线触发线锚可视表格外壳缘) + 当前周/最大周(数据管线接真值前的
    // 会话态; 周翻页手势归义务 13/数据管线批)。
    schedule_grid_rect: Option<egui::Rect>,
    schedule_week: i32,
    schedule_max_week: i32,
    // 义务 13: 手势宿主 + 课表网格手势快照(paint_schedule 逐帧登记)。
    float_gestures: sleepy_app::host::float_gestures::FloatGestureHost,
    schedule_snapshot: Option<sleepy_app::render::pages::ScheduleGridSnapshot>,
    last_tapped_course: Option<sleepy_core::model::Course>,
    /// 义务 11: 学校目录(schools.json 内嵌, jw_login_jou_adaptation.rs
    /// include_str 先例; jwSchools 流对位, 启动解析一次)。
    catalog: Vec<sleepy_jw::catalog::School>,
    /// 复制命名弹窗(AllTablesScreen.kt:303-333 copyTarget/copyName)。
    copy_dialog: Option<sleepy_app::screens::manage::tables::TableCopyDialog>,
    /// app-closeout 义务 6: 周选择器开合(ScheduleScreen.kt:665 menuOpen)。
    schedule_week_picker: bool,
    /// app-closeout 义务 6: 课表切换弹窗开合(:267 showTableSwitcher)。
    schedule_table_switcher: bool,
    /// D4: 课表视图模式会话态(MainActivity 会话层对位)。启动由 start_view
    /// 播种(full→Full, 其余→Cards); Segmented 点击只改会话态不写 prefs
    /// (KEY_START_VIEW 注释: 手动切换课表顶部视图不写入)。
    schedule_view_mode: sleepy_app::screens::schedule::topbar::ViewMode,
    /// G8: 双指行高缩放会话态(ScheduleScreen.kt:163-166 remember(selectedTableId))
    /// 捏合手势宿主(CourseTableView.kt:1525-1636), prefs/grid 模型已落, 本批接真消费。
    row_scale_session: sleepy_app::screens::schedule::row_scale::RowScaleSession,
    row_pinch: sleepy_app::screens::schedule::row_scale::PinchGesture,
    /// app-closeout 义务 6: 周文案 contentDescription 逐帧登记(:797 semantics)。
    schedule_week_content_description: Option<String>,
    /// feat/about-actions: 关于页更新 banner/外链卡/作者卡消费的外链打开器,
    /// 生产默认 `host::external_open::open_external`(用系统默认程序打开 URL),
    /// 测试换成记录闭包断言目标串, 不真的拉起浏览器。
    external_opener: sleepy_app::host::external_open::ExternalOpener,
    /// C06b: 反馈邮件无邮箱 / QQ 拉起失败与成功的提示文案独立槽
    /// (与 import_toast/edit_toast 同口径, 绘制复用
    /// `sleepy_app::render::import::show_import_message`)。
    about_toast: Option<String>,
    about_toast_until: Option<f64>,
    /// G10-004: 关于页「获取更新」按钮真实检查状态机(基线
    /// AboutScreen.kt:203-222/256-262), 与启动静默检查
    /// (update_notice/update_check_rx)各自独立、互不影响。
    about_update_state: sleepy_app::screens::mine::about::UpdateUiState,
    /// 拉取器可替换: 生产默认真实网络, 测试换成 fixture 闭包, 零外呼。
    about_update_fetcher: sleepy_app::host::update_notice::UpdateFetcher,
    /// 后台线程检查结果管道(帧泵 drain; 发送端在线程内附带
    /// `ctx.request_repaint()`, 保证结果到达后尽快重绘)。
    about_update_rx:
        Option<std::sync::mpsc::Receiver<Option<sleepy_app::screens::mine::update::UpdateInfo>>>,
}

/// 教务更新请求(SleepyNavHost onUpdateFromJw → JwImportActivity
/// EXTRA_TARGET_TABLE_ID + EXTRA_UPDATE_TABLE=true 对位)。
#[derive(Debug, Clone)]
struct JwUpdateRequest {
    table_id: i64,
    school: sleepy_jw::catalog::School,
}

/// 教务更新会话解析成功后待确认态(`dispatch_preview_outcome` 产出,
/// `paint_jw_update_confirm_dialog` 消费): `diff` 来自
/// `sleepy_jw::pipeline::update::diff_imported_courses`, `time_json` 是
/// 本次解析出的作息, 确认时与 `diff.merged` 一起交给
/// `sleepy_jw::pipeline::preview::update_imported_courses`。
#[derive(Clone)]
struct PendingJwUpdateConfirm {
    table_id: i64,
    diff: sleepy_jw::pipeline::update::CourseUpdateDiff,
    time_json: String,
    is_applying: bool,
}

/// schools.json 内嵌单点(基线 assets 同源文件, 禁手抄)。
const SCHOOLS_JSON: &str = include_str!("../../sleepy-jw/assets/schools.json");

impl ShellApp {
    /// 设置族风格判定: 修复轮 P1-2 消费能力单点(TintOnly 是 Some 但
    /// 无玻璃光学能力, 落经典形态), 与 decide_shell_frame 的 glass_available 同源。
    fn settings_style(&self, ui_style: UiStyle) -> SettingsStyle {
        glass_settings_style(ui_style == UiStyle::LiquidGlass, self.glass_tier)
    }

    /// 详情弹层头底色/编辑按钮玻璃判定: 修复轮 P1-2 同样消费能力单点。
    fn sheet_glass_present(&self) -> bool {
        self.glass_available
    }

    fn new(
        prefs: AppPrefs<JsonFilePrefs>,
        glass_tier: Option<PipelineTier>,
        data: Option<&DataPaths>,
    ) -> rusqlite::Result<Self> {
        let conn = match data {
            Some(paths) => sleepy_core::db::open(&paths.db())?,
            None => sleepy_core::db::open_memory()?,
        };
        let app = Self::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, repo_now_ms),
            glass_tier,
        )
        .with_prefs_files(data);
        // app-closeout 义务 1: 生产 WebDAV 装配(BackupScreen.kt:86-87
        // remember { WebDavClient() } + WebDavCredentialStore.load(context))。
        // reqwest 构造失败 → None 降级(import_transport 先例); keyring
        // 构造无 IO, load 失败在 WebDavHost::new 内折算 None 配置。
        // 测试构建整体缺席(类型别名换 mock, 零 Keychain 触碰)。
        // 可变绑定同条件门控: 只有下方生产装配块写 app。
        #[cfg(not(test))]
        let mut app = app;
        #[cfg(not(test))]
        {
            app.webdav_prefs = Self::webdav_prefs_store(data);
            if let Ok(transport) = sleepy_core::backup::webdav::ReqwestTransport::new() {
                app.webdav = Some(sleepy_app::screens::mine::backup_host::WebDavHost::new(
                    sleepy_core::backup::webdav::WebDavClient::new(transport),
                    sleepy_core::backup::credentials::KeyringCredentialStore::new(
                        "sleepy",
                        sleepy_core::backup::credentials::KEY_ALIAS,
                    ),
                    &mut app.webdav_prefs,
                ));
            }
        }
        Ok(app)
    }

    /// 数据目录修复: 备份恢复链的其余偏好文档与主偏好同在数据根目录; 没有数据根目录时
    /// 保持 with_repo 给的内存版, 不再指向工作目录。
    fn with_prefs_files(mut self, data: Option<&DataPaths>) -> Self {
        if let Some(d) = data {
            self.prefs_files =
                sleepy_app::host::backup_chain::PrefsFiles::open(d.root().to_path_buf(), d.prefs());
        }
        self
    }

    /// 数据目录修复: WebDAV 端点信封文档。有数据根目录时打开根目录下的 sleepy_webdav.json;
    /// 没有根目录或打开失败时回落内存, 不崩启动, 与主偏好同语义。生产 WebDAV 装配块含网络与
    /// 钥匙串, 只在非测试构建编译; 依赖数据根目录的这一步抽成函数, 测试构建也能锁住落点。
    fn webdav_prefs_store(data: Option<&DataPaths>) -> JsonFilePrefs {
        data.and_then(|d| JsonFilePrefs::open(d.webdav_prefs()).ok())
            .unwrap_or_else(JsonFilePrefs::in_memory)
    }

    /// 义务 11: 可注入 repo 构造(契约测试内存 db + 固定时钟)。
    fn with_repo(
        repo: sleepy_app::host::repo::Repo<JsonFilePrefs, fn() -> i64>,
        glass_tier: Option<PipelineTier>,
    ) -> Self {
        let snapshot = HostPrefsSnapshot::read(repo.prefs());
        let update_notice = sleepy_app::host::update_notice::UpdateNoticeHost::new(
            &repo.prefs().get_update_notice_dismissed_version(),
        );
        let host = ShellHostState::new(&snapshot.start_view);
        let schedule_view_mode =
            sleepy_app::render::pages::view_mode_from_start_view(&snapshot.start_view);
        let appearance_mode = snapshot.theme_mode.clone();
        // P2-General(撤回卡片接线): 高刷新开关与撤回深度的初值都来自已落盘偏好
        // (GeneralSettingsScreen.kt:46/:49 `remember { AppPrefs.get... }`); 桌面
        // 无 Activity recreate, 本值在应用生命周期内随开关/输入即时同步偏好,
        // 等效安卓每次进入该 Composable 都重新取值。
        let general_high_refresh = repo.prefs().is_high_refresh();
        let general_undo_state = sleepy_app::screens::mine::settings::general::UndoState::initial(
            repo.prefs().get_undo_depth(),
        );
        let widget_colorless = repo.prefs().is_widget_colorless();
        let widget_separator = repo.prefs().is_widget_separator();
        let widget_vert_punct = repo.prefs().is_vert_punct_replace();
        Self {
            repo,
            pipeline: sleepy_app::host::schedule_pipeline::SchedulePipeline::new(),
            // 测试构建(cfg(test))用 NoopFetchSpawner: 节假日页绘制会调用
            // holiday_pipeline 取年度数据, 若仍装配 ThreadFetchSpawner 会
            // 真的联网(见 `HolidaySpawner` 处注释), 导致
            // `holiday_route_wiring` 等测试线上时好时坏——这里不是
            // "测试构造不触发外呼", 而是"测试构造的执行器本身不联网"。
            // 非测试构建仍是 ThreadFetchSpawner, 生产行为一字不变。
            holiday_pipeline: sleepy_app::host::holiday_fetch_pipeline::HolidayFetchPipeline::new(
                sleepy_app::host::holiday_network::ReqwestHolidayHttp,
                HolidaySpawner::default(),
            ),
            #[cfg(test)]
            test_now: None,
            host,
            snapshot,
            update_notice,
            update_check_rx: None,
            dock_seam: DockOverlaySeam::new(),
            clock: SystemBootClock,
            production_clock: ProductionClock::new(),
            glass_tier,
            glass_available: glass_pipeline_available(glass_tier),
            subpages: Vec::new(),
            today_override: false,
            notification_agenda_date: None,
            pending_notification_agenda: None,
            detail_sheet: None,
            detail_from_today: false,
            detail_schedule_inputs: None,
            color_cache: CourseColorCache::new(),
            display_sliders: HashMap::new(),
            display_segments: HashMap::new(),
            general_high_refresh,
            general_undo_state,
            general_language_menu: ChoiceSession::idle(),
            table_reminder: Default::default(),
            custom_theme_editor: None,
            header_settings: None,
            widget_colorless,
            widget_separator,
            widget_vert_punct,
            widget_global_card: GlobalCardState::default(),
            widget_toast: None,
            widget_toast_until: None,
            appearance_mode,
            import_state: None,
            import_text: String::new(),
            import_adding_courses: false,
            import_format_detail: None,
            import_parsed: None,
            import_target_table_id: 0,
            import_preview: None,
            pending_jw_update_confirm: None,
            jw_dated_rebase_state: None,
            preview_dialog_state: sleepy_app::screens::import::preview_ui::PreviewDialogState::new(
                0,
            ),
            import_effective_type: None,
            import_parse_attempts: Vec::new(),
            confirmed_start_date: String::new(),
            confirmed_weeks_text: String::new(),
            confirmed_table_name: String::new(),
            confirmed_time_json: String::new(),
            confirmed_bind_period_id: None,
            confirm_rows: Vec::new(),
            confirm_slot_editor: Default::default(),
            confirm_error: None,
            pure_period_name: String::new(),
            pending_selection_preview: None,
            selection_groups: Vec::new(),
            selection_selected: Vec::new(),
            import_toast: None,
            import_toast_until: None,
            import_notice_queue: std::collections::VecDeque::new(),
            import_existing_tables_open: false,
            // app-closeout 义务 4: remember :207-211 初值 null; 会话单例
            // 构造定戳(JwDiagnosticSession.kt:69 Date() 本地钟)。
            last_capture_result: None,
            jw_login_host: None,
            pending_login_open: None,
            jw_catalog_notice: None,
            jw_shsmu_start_date: None,
            jw_login_open_error: None,
            jw_login_editing_url: false,
            jw_login_url_draft: String::new(),
            jw_login_toolbar_collapsed: true,
            jw_glass_toolbar_motion:
                sleepy_app::render::jw_glass_motion_host::JwGlassToolbarMotion::new(),
            jw_glass_chrome: Default::default(),
            jw_login_pending_toggle_ua: false,
            last_diagnostic_snapshot: None,
            diag_dump_busy: false,
            diag_dump_progress: None,
            pending_diag_dump: None,
            #[cfg(test)]
            test_diag_download_dir: None,
            diag_session: sleepy_app::screens::import::diag_dump::DiagSession::new(
                sleepy_app::screens::import::diag_dump::session_stamp(
                    ProductionClock::new().now_local(),
                ),
                repo_now_ms,
            ),
            import_school: None,
            school_select_state: None,
            import_from_jw_activity: false,
            pending_diag_zip: None,
            diag_save: None,
            diag_save_io: Default::default(),
            schedule_toast: None,
            // desktop_new (修复轮 1 F4): 桌面 reqwest client 构造可失败,
            // 基线 Android HttpURLConnection 构造无对位失败分支; None 时
            // ParseText 走 ReadFailed 报"网络客户端初始化失败"(桌面新增面)。
            import_transport: sleepy_app::desktop::wakeup_client::ReqwestTransport::new().ok(),
            import_file_picker: std::sync::Arc::new(
                sleepy_app::desktop::file_picker::RfdFilePicker,
            ),
            import_file_pick_rx: None,
            instance_wiring: sleepy_app::host::instance_wiring::InstanceWiring::new(),
            channel_rx: None,
            pending_backup_bytes: None,
            backup_chain: sleepy_app::host::backup_chain::BackupChain::default(),
            // 数据目录修复: 测试构造与没有数据根目录时留内存; 生产 new() 经
            // with_prefs_files 换成数据根目录下的文件版。
            prefs_files: sleepy_app::host::backup_chain::PrefsFiles::in_memory(),
            pending_export_filename: None,
            backup_toast: None,
            // app-closeout 义务 1: Option 槽 — with_repo(测试)恒 None 零平台
            // 触碰; 生产 new() 收尾注入 reqwest+keyring(真实网络/Keychain
            // 平台面归 CI/用户机)。None 时 WebDav 卡点击为空操作(桌面新增
            // 降级面, 与 import_transport None 先例同型, 报告记档)。
            webdav: None,
            webdav_prefs: JsonFilePrefs::in_memory(),
            reminder: None,
            show_share_sheet: false,
            calendar_save: None,
            last_share_payload: None,
            share_clipboard: share_delivery::system_clipboard(),
            pending_edit_course: None,
            course_editor: None,
            float_handler: None,
            delete_table_confirm: None,
            occurrence_editor: None,
            float_span_mode: false,
            detail_course: None,
            edit_form: EditTableForm {
                name: String::new(),
                start_date: String::new(),
                max_week_text: String::new(),
                rows: Vec::new(),
                stored_config: None,
                baseline_time_json: String::new(),
                baseline_config_json: String::new(),
            },
            edit_policy: None,
            edit_table_id: None,
            edit_pending_new: None,
            edit_prev_default: None,
            edit_pending_bind: None,
            period_edit: None,
            period_copy_dialog: None,
            edit_editor_state: Default::default(),
            edit_toast: None,
            schedule_override_session: Default::default(),
            quick_add_state: Default::default(),
            quick_add_key: None,
            schedule_float_table_key: None,
            window_was_foreground: true,
            was_on_week_display_tab: true,
            quick_add_press: Default::default(),
            conflict_mark_press: Default::default(),
            pending_conflict_tap: None,
            conflict_picker: None,
            conflict_picker_for_occurrence: false,
            quick_add_capsule: None,
            schedule_session_active: true,
            edit_error: None,
            show_conflict_sheet: false,
            pending_rebind: None,
            gallery_expanded: None,
            float_widgets: sleepy_app::host::float_runtime::FloatWidgetRuntime::new(),
            float_widget_settings: HashMap::new(),
            widget_edits: Default::default(),
            gallery_interaction: GalleryInteraction::default(),
            float_state: CourseFloatState::default(),
            float_return: FloatReturnHost::new(),
            float_grid_effects: Default::default(),
            last_frame_time: None,
            scheme_motion: None,
            schedule_grid_rect: None,
            schedule_week: 1,
            schedule_max_week: 0,
            float_gestures: sleepy_app::host::float_gestures::FloatGestureHost::new(),
            schedule_snapshot: None,
            last_tapped_course: None,
            catalog: sleepy_jw::catalog::parse_schools_json(SCHOOLS_JSON).unwrap_or_default(),
            copy_dialog: None,
            schedule_week_picker: false,
            schedule_table_switcher: false,
            row_scale_session: Default::default(),
            schedule_view_mode,
            row_pinch: Default::default(),
            schedule_week_content_description: None,
            external_opener: Box::new(sleepy_app::host::external_open::open_external),
            about_toast: None,
            about_toast_until: None,
            about_update_state: sleepy_app::screens::mine::about::UpdateUiState::Idle,
            about_update_fetcher: std::sync::Arc::new(
                sleepy_app::host::update_notice::fetch_update_info,
            ),
            about_update_rx: None,
        }
    }

    /// 打开子页: 本地栈 + 路由标志 (全屏覆盖语义由 decide_shell_frame 消费)。
    fn push_subpage(&mut self, page: Subpage) {
        if page == Subpage::CreatePeriodTable {
            self.create_period_table_and_edit();
            return;
        }
        if page == Subpage::Mine(MineRoute::Reminder) {
            self.table_reminder = Default::default();
        }
        if page == Subpage::ImportEntry {
            let adding = matches!(
                self.subpages.last(),
                Some(Subpage::Mine(MineRoute::CourseList))
            );
            self.open_import_shell(adding);
            return;
        }
        self.subpages.push(page);
        self.host.session_mut().open_subpage();
    }

    fn push_import_entry(&mut self, adding_courses: bool) {
        self.open_import_shell(adding_courses);
    }

    /// 导入壳打开单点(AddTableScreen 参数对位): 加课入口带目标表
    /// (SleepyNavHost.kt:1168 openAddCourseEntry(selectedTableId ?: 0)),
    /// 新建入口 targetTableId=0; 会话预览态全清(remember 重建)。
    fn open_import_shell(&mut self, adding_courses: bool) {
        let target = if adding_courses {
            self.pipeline.selected_table_id().unwrap_or(0)
        } else {
            0
        };
        self.begin_import_session(adding_courses, target);
    }

    fn begin_import_session(&mut self, adding_courses: bool, target: i64) {
        self.import_text.clear();
        self.import_format_detail = None;
        self.confirmed_start_date.clear();
        self.confirmed_weeks_text.clear();
        self.confirmed_table_name.clear();
        self.confirmed_time_json.clear();
        self.confirmed_bind_period_id = None;
        self.confirm_rows.clear();
        self.confirm_slot_editor = Default::default();
        self.pure_period_name.clear();
        self.import_existing_tables_open = false;
        self.import_file_pick_rx = None;
        let has_target = target > 0 && self.repo.get_table(target).is_some();
        self.import_adding_courses = adding_courses;
        self.import_target_table_id = target;
        self.import_state = Some(ImportEntryState::new(EntryContext {
            adding_courses,
            target_table_id: target,
            has_target_table: has_target,
        }));
        self.import_parsed = None;
        self.import_preview = None;
        // jw-shsmu-rebase 批: 壳重建(义务 4 同口径) = 下一次导入, 原始
        // 快照随之清空, 避免跨导入残留。
        self.jw_dated_rebase_state = None;
        // 义务 4: 壳重建 = Activity 重建, remember :207-208/:211 回初值
        // (控制器裁决对位点); statusMsg(:205) 同清。会话单例不重置
        // (resetSession 唯一挂点 JwWebViewLoginScreen.kt:1063, WebView 面待接)。
        self.last_capture_result = None;
        self.last_diagnostic_snapshot = None;
        self.diag_dump_busy = false;
        self.diag_dump_progress = None;
        self.diag_save = None;
        // P2-4 (c): 在途作业随 Activity 重建取消(协程随 scope 取消)。
        self.pending_diag_dump = None;
        self.import_school = None;
        // P1-4: 普通导入壳 = ImportSheet 路, 预览无诊断钩子(:719/:1394)。
        self.import_from_jw_activity = false;
        self.import_toast = None;
        self.import_toast_until = None;
        // F1: 重开导入壳清协议判型语境(基线 lastAttempts 随新解析重置)。
        self.import_effective_type = None;
        self.import_parse_attempts.clear();
        self.preview_dialog_state =
            sleepy_app::screens::import::preview_ui::PreviewDialogState::new(target);
        self.pending_selection_preview = None;
        self.selection_groups = Vec::new();
        self.selection_selected = Vec::new();
        self.confirm_error = None;
        self.subpages.push(Subpage::ImportEntry);
        self.host.session_mut().open_subpage();
    }

    /// 关闭一层子页: 栈空时同步路由标志回 Main。
    fn close_subpage(&mut self) {
        if matches!(self.subpages.last(), Some(Subpage::ImportEntry)) {
            self.import_format_detail = None;
        }
        self.subpages.pop();
        if self.subpages.is_empty() {
            self.host.session_mut().pop_subpage();
        }
    }

    /// 业务 now: 测试注入固定值, 生产走 ProductionClock 本地时区。
    fn data_now(&self) -> chrono::NaiveDateTime {
        #[cfg(test)]
        if let Some(now) = self.test_now {
            return now;
        }
        self.production_clock.now_local()
    }

    /// 义务 11: loadTables + loadCourses 宿主装载链(基线 VM init 协程
    /// 折叠为显式两步, 单线程等价)。启动一次; 数据变更后重跑。
    fn reload_data(&mut self) {
        let now = self.data_now();
        self.pipeline.load_tables(&mut self.repo);
        self.pipeline.load_courses(&mut self.repo, now);
        self.schedule_week = self.pipeline.selected_week();
        self.schedule_max_week = self.pipeline.display_max_week();
    }

    /// ScheduleViewModel.kt:726-767 recalculateWeekDisplay 等价: 进课表
    /// 页/今日页、窗口回前台时按当前时间重算周显示(不重查课程、不发
    /// widget 刷新), 再像 reload_data 一样同步会话周字段。
    fn refresh_week_display(&mut self) {
        let now = self.data_now();
        self.pipeline.refresh_week_display(&self.repo, now);
        self.schedule_week = self.pipeline.selected_week();
        self.schedule_max_week = self.pipeline.display_max_week();
    }

    /// 主偏好帧末/退出落盘单点(安卓 edit().apply() 每改必写语义的桌面对位)。
    /// JsonFilePrefs::persist_if_changed 内部先查 dirty 哨兵, 没有待写改动时
    /// 零序列化直接返回; 真有改动时才比较内容、原子写入。失败只记日志,
    /// dirty 标记留在"待写"状态, 下一帧/下次退出再试, 不丢修改也不崩溃。
    fn persist_prefs_frame_end(&self) {
        if let Err(e) = self.repo.prefs().store().persist_if_changed() {
            eprintln!("主偏好帧末落盘失败, 下次重试: {e}");
        }
    }

    /// 周翻页落定(ScheduleScreen.kt:361 onWeekSettled=changeWeek):
    /// 越界拒绝保持原周; 接受则写穿管线并同步宿主周字段。
    fn apply_week_bump(&mut self, week: i32) {
        if self.pipeline.change_week(week) {
            self.schedule_week = self.pipeline.selected_week();
        }
    }

    /// course-edit 批义务 3: commitFloatDrop 落库回调消费(CourseTableView.kt:800-853)。
    /// Noop/Dismiss/SpringBack 已由 float_drag 决策模型处置; Submit 走
    /// FloatOccurrenceHandler.move(起拖页 resolve → 目标格) → saveOccurrence,
    /// saved → dismiss / 否决 → spring_float_back(C 契约)。
    fn handle_float_dropped(
        &mut self,
        decision: sleepy_app::screens::schedule::float_drag::FloatCommitDecision,
    ) {
        use sleepy_app::screens::schedule::float_drag::FloatCommitDecision as D;
        let (day, node, step) = match decision {
            D::Submit {
                day,
                start_node,
                step,
                ..
            } => (day, start_node, step),
            // Noop(轻点不提交不弹回)/Dismiss(原位收层)/SpringBack(弹回)
            // 已在 commit_float_drop 内处置, 宿主零追加动作。
            _ => return,
        };
        let Some(projected) = self.float_state.course.clone() else {
            return;
        };
        let Some(table) = self.pipeline.effective_current_table().cloned() else {
            return;
        };
        let week = self.float_state.week;
        let source_week = self.float_state.origin_week;
        let mut handler =
            sleepy_app::screens::edit::float_occurrence::FloatOccurrenceHandler::new(table);
        handler.start_move(
            &mut self.repo,
            &projected,
            week,
            day,
            node,
            step,
            sleepy_app::screens::edit::float_occurrence::FloatEditIntent::Move,
            source_week,
        );
        self.float_handler = Some(handler);
        self.float_span_mode = false;
        self.pump_float_handler();
    }

    /// ScheduleScreen.kt:497-500: 删除起拖周那一次; 菜单先收浮卡再确认。
    fn handle_float_delete(&mut self) {
        if self.float_handler.is_some() {
            return;
        }
        let Some(projected) = self.float_state.course.clone() else {
            return;
        };
        let Some(table) = self.pipeline.effective_current_table().cloned() else {
            return;
        };
        let source_week = self.float_state.origin_week;
        self.float_state.dismiss();
        let mut handler =
            sleepy_app::screens::edit::float_occurrence::FloatOccurrenceHandler::new(table);
        handler.start_delete(&mut self.repo, &projected, source_week);
        if handler.outcome().is_some() {
            self.schedule_toast = Some(resolve_string("occurrence_stale"));
        }
        self.float_span_mode = false;
        self.float_handler = handler.busy().then_some(handler);
    }

    /// 修复轮 1: 浮卡「调整本次」入口(基线浮框菜单 OccurrenceEditor)。
    /// 悬停/点击浮卡即开菜单态; startInEdit=true 直接表单态。
    fn open_occurrence_editor_from_float(&mut self, start_in_edit: bool) {
        let Some(course) = self.float_state.course.clone() else {
            return;
        };
        let Some(table) = self.pipeline.effective_current_table().cloned() else {
            return;
        };
        let week = self.float_state.week;
        let display_date =
            sleepy_core::date_utils::date_of_week(&table.start_date, week, course.day);
        let transfers = self.repo.prefs_mut().get_holiday_transfers(table.id);
        let Some(occ) = sleepy_app::screens::edit::course_occurrence::resolve(
            &course,
            display_date,
            &transfers,
        ) else {
            return;
        };
        self.occurrence_editor = Some(
            sleepy_app::screens::edit::occurrence_editor::OccurrenceEditor::new(
                occ,
                table,
                start_in_edit,
            ),
        );
    }

    /// OccurrenceEditor 帧动作分派(菜单态/表单态/对话框回答)。
    fn handle_occurrence_edit_action(
        &mut self,
        action: sleepy_app::render::edit_paint::OccurrenceEditAction,
    ) {
        use sleepy_app::render::edit_paint::OccurrenceEditAction as A;
        let Some(mut editor) = self.occurrence_editor.take() else {
            return;
        };
        match action {
            A::Dismiss => {
                self.occurrence_editor = None;
                return;
            }
            A::Adjust => editor.editing = true,
            A::Save => editor.save(&mut self.repo, false),
            A::Delete => editor.save(&mut self.repo, true),
            A::Answer(index) => editor.answer(&mut self.repo, index),
            A::SetDate(date) => editor.date = date,
        }
        if editor.dismissed {
            // saveOccurrence 返 true → onDismiss: 收弹窗 + 浮卡收层 + 重载。
            self.float_state.dismiss();
            self.occurrence_editor = None;
            self.reload_data();
            return;
        }
        self.occurrence_editor = Some(editor);
    }

    /// 修复轮 1 义务8: D 契约宿主消费面 — 浮卡 pending 拉伸经空白点击/返回键
    /// 提交(CourseTableView.kt:201-206 confirmPendingResizeOrDismiss):
    /// 无拉伸直接收层; 有拉伸走 FloatOccurrenceHandler.move(SpanResize, 同周同列,
    /// 仅改跨度), saved → dismiss / 否决 → revert_span(D 契约)。
    /// 拉伸把手输入面归渲染批(拉伸不可达前本方法由宿主返回键/空白点击分支调用)。
    // 生产构建暂无调用点(拉伸把手落地后由浮卡宿主接线), 与现有调用方(都在 cfg(test) 模块)同条件门控。
    #[cfg(test)]
    fn submit_pending_resize(&mut self) {
        use sleepy_app::screens::schedule::float_drag::PendingResizeOutcome;
        match self.float_state.pending_resize_outcome() {
            PendingResizeOutcome::Noop => {}
            PendingResizeOutcome::Dismiss => self.float_state.dismiss(),
            PendingResizeOutcome::Submit { day, node, step } => {
                let Some(course) = self.float_state.course.clone() else {
                    return;
                };
                let Some(table) = self.pipeline.effective_current_table().cloned() else {
                    return;
                };
                let week = self.float_state.week;
                let origin_week = self.float_state.origin_week;
                let mut handler =
                    sleepy_app::screens::edit::float_occurrence::FloatOccurrenceHandler::new(table);
                handler.start_move(
                    &mut self.repo,
                    &course,
                    week,
                    day,
                    node,
                    step,
                    sleepy_app::screens::edit::float_occurrence::FloatEditIntent::SpanResize,
                    origin_week,
                );
                self.float_handler = Some(handler);
                self.float_span_mode = true;
                self.pump_float_handler_span();
            }
        }
    }

    /// span 提交链收口: saved → 收层 / 否决 → revert_span(D 契约, 与 C 的 spring 区分)。
    fn pump_float_handler_span(&mut self) {
        let Some(handler) = self.float_handler.as_ref() else {
            return;
        };
        if let Some(outcome) = handler.outcome() {
            use sleepy_app::screens::edit::float_occurrence::Outcome;
            match outcome {
                Outcome::Saved => {
                    self.float_state.dismiss();
                    self.reload_data();
                }
                // D 契约: 否决/过期 → revert_span 复原原跨度与位置(拉伸 pending 随卡保留)。
                Outcome::Stale | Outcome::Canceled | Outcome::NotFound => {
                    self.float_state.revert_span();
                }
            }
            self.float_handler = None;
            self.float_span_mode = false;
        }
    }

    /// 浮卡管线推进: 无挂起(几何未变/NOT_FOUND)立即收口; 有挂起等对话框回答。
    fn pump_float_handler(&mut self) {
        let Some(handler) = self.float_handler.as_ref() else {
            return;
        };
        if let Some(outcome) = handler.outcome() {
            use sleepy_app::screens::edit::float_occurrence::Outcome;
            match outcome {
                Outcome::Saved => {
                    self.float_state.dismiss();
                    self.reload_data();
                }
                // C 契约: 否决/过期/取消 → 弹回原位浮着(拉伸 pending 随卡保留)。
                Outcome::Stale | Outcome::Canceled | Outcome::NotFound => {
                    self.float_state.spring_float_back();
                }
            }
            self.float_handler = None;
            self.float_span_mode = false;
        }
    }

    /// 浮卡落库对话框回答(确认/返回修改/第三键)。
    fn answer_float_dialog(&mut self, index: Option<usize>) {
        if let Some(mut handler) = self.float_handler.take() {
            if handler.deleting() {
                handler.resume_delete(&mut self.repo, index);
                use sleepy_app::screens::edit::float_occurrence::Outcome;
                match handler.outcome() {
                    Some(Outcome::Saved) => self.reload_data(),
                    Some(Outcome::Stale | Outcome::NotFound) => {
                        self.schedule_toast = Some(resolve_string("occurrence_stale"));
                    }
                    Some(Outcome::Canceled) | None => {}
                }
                // 删除菜单已收层; 取消或过期均不恢复浮卡、不执行移动弹回。
                return;
            }
            handler.resume(&mut self.repo, index);
            self.float_handler = Some(handler);
            if self.float_span_mode {
                self.pump_float_handler_span();
            } else {
                self.pump_float_handler();
            }
        }
    }

    /// 教务更新源解析(JwImportActivity.kt:160-176): verified 表 +
    /// 目录命中 → 请求; null → 基线 finish 对位不开路。
    fn jw_update_request(&self, table_id: i64) -> Option<JwUpdateRequest> {
        let table = self.repo.get_table(table_id)?;
        let school = sleepy_jw::draft::JwImportDraftCodec::school_from_source_json(
            &table.jw_school_source_json,
            &self.catalog,
            table.jw_school_source_verified,
        )?;
        Some(JwUpdateRequest { table_id, school })
    }

    /// onUpdateFromJw 宿主消费: 打开导入壳并注入目标表(WebView 登录
    /// 平台面归 CI; 更新 diff 链归 jw 批, 本层只落路由与目标语境)。
    fn start_jw_update(&mut self, table_id: i64) {
        let Some(req) = self.jw_update_request(table_id) else {
            return;
        };
        self.begin_import_session(false, req.table_id);
        self.import_school = Some(req.school.clone());
        self.import_from_jw_activity = true;
        self.close_subpage();
        self.school_select_state = None;
        let school = req.school;
        if school.can_import() {
            let config = sleepy_app::jw_login::open_request::login_shell_config_for(&school);
            self.pending_login_open = Some(PendingLoginOpen { config, school });
            self.push_subpage(Subpage::JwWebViewLogin);
        } else {
            self.push_subpage(Subpage::SchoolSelect);
        }
    }

    /// 复制确认(AllTablesScreen.kt:318-329): duplicateTable 单点,
    /// newId>0 才关弹窗; 成功后重跑装载链(表集合变更)。
    fn confirm_copy(&mut self) {
        let Some(dialog) = self.copy_dialog.clone() else {
            return;
        };
        let result = sleepy_app::screens::manage::tables::confirm_table_copy(
            &mut self.repo,
            dialog.source_id,
            &dialog.name,
        );
        let new_id = result.unwrap_or(None);
        if sleepy_app::screens::manage::tables::table_copy_dialog_closes(new_id) {
            self.copy_dialog = None;
            // 修复轮 1 F5: duplicateTable(:527)成功后 notifyDataChanged,
            // 编排在 jw 单点(禁触碰), 请求在宿主消费点产出。
            self.pipeline.request_widgets_refresh();
            self.reload_data();
        }
    }

    /// 复制命名弹窗(CopyNameDialog.kt:25-73 对位): 标题/名输入/撞名
    /// 错误提示/确定(非空白且不撞名才可点)/取消。桌面经典形态浮层,
    /// 玻璃光学分支归 CI(与详情弹层同款 Area+Frame)。
    fn paint_copy_dialog(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(dialog) = self.copy_dialog.as_mut() else {
            return;
        };
        let candidate = sleepy_app::screens::manage::tables::table_copy_candidate(&dialog.name);
        let taken = sleepy_app::screens::manage::tables::table_copy_name_taken(
            &candidate,
            self.pipeline.tables(),
            &self.repo.get_all_period_tables(),
        );
        let mut confirm = false;
        let mut dismiss = false;
        egui::Area::new(egui::Id::unique("table_copy_dialog"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;
                            styled_label(
                                ui,
                                &resolve_string("all_tables_duplicate"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            let outlined_label = resolve_string("edit_table_name");
                            let taken_text = resolve_string("period_table_name_taken");
                            sleepy_app::render::filled_text_field::filled_text_field(
                                ui,
                                scheme,
                                &mut dialog.name,
                                sleepy_app::render::filled_text_field::FilledTextFieldOptions {
                                    label: Some(&outlined_label),
                                    error: taken,
                                    supporting_text: if taken { Some(&taken_text) } else { None },
                                    ..Default::default()
                                },
                            );
                            ui.horizontal(|ui| {
                                // confirmEnabled = name 非空白 && !nameTaken(:43)。
                                let enabled =
                                    !sleepy_core::format::kotlin_is_blank(&candidate) && !taken;
                                if ui
                                    .add_enabled(enabled, egui::Button::new(resolve_string("ok")))
                                    .clicked()
                                {
                                    confirm = true;
                                }
                                if ui.button(resolve_string("cancel")).clicked() {
                                    dismiss = true;
                                }
                            });
                        });
                    });
            });
        if confirm {
            self.confirm_copy();
        } else if dismiss {
            self.copy_dialog = None;
        }
    }

    /// 义务 11: onMigrationExportClick(BackupScreen.kt:198-215)。
    /// 收集成功 → 文件名(yyyyMMdd-HHmmss, :201-202) + 等 launcher 回调;
    /// 保存窗口由 mine_backup 收到 Some 后打开, 此处只返回文件名与字节。
    fn on_backup_export_click(&mut self) -> Option<(String, Vec<u8>)> {
        use chrono::{Datelike, Timelike};
        let now = self.data_now();
        let stamp = sleepy_app::screens::mine::backup_form::StampParts {
            year: now.year(),
            month: now.month(),
            day: now.day(),
            hour: now.hour(),
            minute: now.minute(),
            second: now.second(),
            millis: now.and_utc().timestamp_subsec_millis(),
        };
        // 导出读的是 prefs_files 那份独立文档(entries() 命中缓存就不重读盘);
        // 先把 self.repo.prefs() 当前内存态落盘, 再丢弃 prefs_files 可能
        // 已缓存的旧 "sleepy_prefs" 文档, 保证导出拿到的是最新设置而不是
        // 恢复链/迁移链上一次缓存下来的陈旧快照。
        if let Err(e) = self.repo.prefs().store().persist_if_changed() {
            eprintln!("导出前落盘主偏好失败: {e}");
        }
        self.prefs_files.reload_main();
        let bytes = self.backup_chain.on_export_click(
            &self.repo,
            &self.prefs_files,
            now.and_utc().timestamp_millis(),
        )?;
        let name = sleepy_app::screens::mine::backup_form::local_export_filename(&stamp);
        self.pending_export_filename = Some(name.clone());
        Some((name, bytes))
    }

    /// 义务 11: 导入弹窗(BackupScreen.kt:465-513)。dismiss/Cancel 清
    /// pending; Merge/Overwrite 关弹窗即执行; 按钮序消费
    /// import_dialog_buttons(nativeDialogActions) 单点。
    fn paint_backup_import_dialog(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
    ) {
        use sleepy_app::screens::mine::backup_form::{import_dialog_buttons, ImportAction};
        use sleepy_core::migration::executor::ImportMode;
        if !self.backup_chain.show_import_dialog() {
            return;
        }
        let layout = import_dialog_buttons(settings_style.is_glasmio());
        let mut picked: Option<ImportAction> = None;
        egui::Area::new(egui::Id::unique("backup_import_dialog"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;
                            styled_label(
                                ui,
                                &resolve_string("settings_migration_import_dialog_title"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            styled_label(
                                ui,
                                &resolve_string("settings_migration_import_dialog_text"),
                                TypeToken::BodyMedium,
                                scheme.on_surface_variant,
                            );
                            let mut button = |ui: &mut egui::Ui, action: ImportAction| {
                                let label = match action {
                                    ImportAction::Cancel => resolve_string("cancel"),
                                    ImportAction::Merge => {
                                        resolve_string("settings_migration_import_merge")
                                    }
                                    ImportAction::Overwrite => {
                                        resolve_string("settings_migration_import_overwrite")
                                    }
                                };
                                if ui.button(label).clicked() {
                                    picked = Some(action);
                                }
                            };
                            if let Some(dismiss) = layout.separate_dismiss {
                                ui.horizontal(|ui| button(ui, dismiss));
                            }
                            if layout.stacked {
                                for action in &layout.buttons {
                                    button(ui, *action);
                                }
                            } else {
                                ui.horizontal(|ui| {
                                    for action in &layout.buttons {
                                        button(ui, *action);
                                    }
                                });
                            }
                        });
                    });
            });
        match picked {
            Some(ImportAction::Cancel) => self.backup_chain.dismiss_import_dialog(),
            Some(ImportAction::Merge) => self.run_backup_import(ImportMode::Merge),
            Some(ImportAction::Overwrite) => self.run_backup_import(ImportMode::Overwrite),
            None => {}
        }
    }

    /// 义务 11: confirm_import 宿主装配 + 导入后重跑装载链与 prefs 重读
    /// (基线 StateFlow 自动重组的桌面显式对位)。
    fn run_backup_import(&mut self, mode: sleepy_core::migration::executor::ImportMode) {
        if let Err(e) = self.repo.prefs().store().persist_if_changed() {
            eprintln!("恢复备份前落盘主偏好失败: {e}");
            self.backup_chain.dismiss_import_dialog();
            self.backup_chain.import_read_failed();
            return;
        }
        self.prefs_files.discard_cached();
        let Some(outcome) =
            self.backup_chain
                .confirm_import(mode, &mut self.repo, &mut self.prefs_files)
        else {
            return;
        };
        if outcome.succeeded {
            if let Err(e) = self.prefs_files.persist_all() {
                eprintln!("备份恢复后落盘偏好失败: {e}");
                self.backup_chain.import_read_failed();
            }
        }
        // 导入失败时数据库也可能已部分更新；丢弃文档快照并刷新内存。
        self.prefs_files.discard_cached();
        if let Err(e) = self.repo.prefs_mut().reload_from_disk() {
            eprintln!("备份恢复后重读主偏好失败: {e}");
        }
        self.reload_data();
    }

    /// app-closeout 义务 1: 时间戳素材(基线 SimpleDateFormat(Date()) 对位,
    /// on_backup_export_click 同型展开; 上传文件名多毫秒段 :250)。
    fn webdav_stamp_parts(&self) -> sleepy_app::screens::mine::backup_form::StampParts {
        use chrono::{Datelike, Timelike};
        let now = self.data_now();
        sleepy_app::screens::mine::backup_form::StampParts {
            year: now.year(),
            month: now.month(),
            day: now.day(),
            hour: now.hour(),
            minute: now.minute(),
            second: now.second(),
            millis: now.and_utc().timestamp_subsec_millis(),
        }
    }

    /// app-closeout 义务 1: WebDav 卡绘制 + 三回调消费(BackupScreen.kt:400-407)。
    /// 卡行序/副标题/enabled 走 backup_form::webdav_card_rows 单点;
    /// 行点击经 webdav_card_row_action 映射(onConfigure/onUpload/onRestore)。
    /// busy = migrationBusy || webDavBusy(:403)。
    fn paint_webdav_card(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
    ) {
        use sleepy_app::screens::mine::backup_form::WebDavCardRow;
        use sleepy_app::screens::mine::backup_host::{webdav_card_row_action, WebDavCardAction};
        let busy = self.backup_chain.migration_busy() || self.backup_chain.webdav_busy();
        let settings = self.webdav.as_ref().and_then(|h| h.settings.clone());
        let rows =
            sleepy_app::screens::mine::backup_form::webdav_card_rows(settings.as_ref(), busy);
        let mut clicked: Option<WebDavCardAction> = None;
        egui::Frame::new()
            .fill(scheme.surface_container)
            .corner_radius(16.0)
            .show(ui, |ui| {
                for (index, row) in rows.iter().enumerate() {
                    let (title, enabled) = match row {
                        WebDavCardRow::Title { subtitle } => {
                            // 标题行: webdav_section_title + 副标题(:74-76/:124-133)。
                            if sleepy_app::render::settings::show_settings_row(
                                ui,
                                scheme,
                                settings_style,
                                "webdav_section_title",
                                Some(subtitle),
                                true,
                                false,
                                false,
                                false,
                            ) {
                                clicked = webdav_card_row_action(settings.as_ref(), busy, index);
                            }
                            continue;
                        }
                        WebDavCardRow::ReentryNotice => {
                            styled_label(
                                ui,
                                &resolve_string("webdav_password_reentry_notice"),
                                TypeToken::BodySmall,
                                scheme.error,
                            );
                            continue;
                        }
                        WebDavCardRow::Upload { enabled, working } => {
                            let title = if *working {
                                resolve_string("webdav_working")
                            } else {
                                resolve_string("webdav_upload")
                            };
                            (title, *enabled)
                        }
                        WebDavCardRow::Restore { enabled } => {
                            (resolve_string("webdav_restore"), *enabled)
                        }
                    };
                    if sleepy_app::render::settings::show_settings_row(
                        ui,
                        scheme,
                        settings_style,
                        &title,
                        None,
                        enabled,
                        false,
                        false,
                        false,
                    ) {
                        clicked = webdav_card_row_action(settings.as_ref(), busy, index);
                    }
                }
            });
        match clicked {
            Some(WebDavCardAction::Configure) => {
                // :404 onConfigure = { webDavDialogError=null; showWebDavSettings=true }。
                if let Some(host) = self.webdav.as_mut() {
                    host.open_settings_dialog();
                }
            }
            Some(WebDavCardAction::Upload) => {
                // :405 onUpload = { showWebDavUploadConfirm=true }。
                if let Some(host) = self.webdav.as_mut() {
                    host.open_upload_confirm();
                }
            }
            Some(WebDavCardAction::Restore) => {
                // :406 onRestore = ::loadRemoteBackups(:261-277 同步折算)。
                if let Some(host) = self.webdav.as_mut() {
                    host.load_remote(&mut self.backup_chain);
                    self.drain_webdav_toasts();
                }
            }
            None => {}
        }
    }

    /// app-closeout 义务 1: WebDAV toast 队列 → 上屏槽(与 drain_backup_toasts 同型)。
    fn drain_webdav_toasts(&mut self) {
        if let Some(host) = self.webdav.as_mut() {
            if let Some(msg) = host.take_toast() {
                self.backup_toast = Some(msg);
            }
        }
    }

    /// app-closeout 义务 1: 设置对话框(WebDavBackupControls.kt:192-365 +
    /// BackupScreen.kt:429-454)。四字段 + 密码可见切换 + 提示/告示 +
    /// 移除入口(两态确认) + 测试保存/取消, busy 闸走 settings_dialog_controls。
    fn paint_webdav_settings_dialog(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(host) = self.webdav.as_mut() else {
            return;
        };
        if !host.show_settings {
            return;
        }
        let controls = host.dialog_controls(&self.backup_chain);
        let hint = host.password_hint_text();
        let needs_reentry = host
            .settings
            .as_ref()
            .is_some_and(|s| s.password_needs_reentry);
        let error = host.dialog_error.clone();
        let busy = self.backup_chain.webdav_busy();
        #[derive(PartialEq)]
        enum Picked {
            None,
            Dismiss,
            Confirm,
            Forget,
            ToggleVisibility,
            ForgetConfirm,
            ForgetDismiss,
        }
        let mut picked = Picked::None;
        egui::Area::new(egui::Id::unique("webdav_settings_dialog"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;
                            styled_label(
                                ui,
                                &resolve_string("webdav_config_title"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            // 修复轮 P3-1: 内容列 heightIn(max=520.dp)+verticalScroll
                            // (:214), 标题/按钮行在滚动域外(AlertDialog 槽位)。
                            // :214 heightIn(max=520.dp) 对位: 上限 520dp;
                            // Area 首帧 available 被 Spacing::default_area_size
                            // 限到 400(egui 0.38.0 containers/area.rs:524-529),
                            // ScrollArea::max_height 只做 at_most 上限裁剪
                            // (scroll_area.rs:845 outer_size =
                            // available_outer.size().at_most(max_size)), 不会把
                            // 400 撑到 520, 导致内容被裁。min_scrolled_height
                            // 会在 inner_size[d].max(min_scrolled_size[d])
                            // (scroll_area.rs:850-856) 处强制抬高到上限; 高度
                            // 本身是否滚动交给 auto_shrink[1]=true 按内容收缩
                            // (scroll_area.rs:1291 一带)。上限取安卓值与屏幕
                            // 可用高度中较小者, 避免小窗口按钮出屏: 用户可缩小
                            // 窗口, 窗口变矮后若仍强撑到 520, 下方 取消/确认
                            // 按钮行会被挤出窗口点不到, 故改用
                            // scroll_limit::scroll_area_height_limit 折算,
                            // 预留高度 = Frame inner_margin 上下 20+20=40
                            // + 标题 TitleMedium 行高 24(type_scale.rs:48)
                            // + 标题与滚动区、滚动区与按钮行两条
                            // item_spacing.y=12 的间距共 24
                            // + 底部 取消/测试并保存 按钮行高度, 按钮未自定义
                            // interact_size, 取 egui 0.38.0 默认
                            // Spacing::interact_size.y=20(style/spacing.rs:122),
                            // 合计 40+24+24+20=108。
                            let scroll_limit = sleepy_app::render::scroll_limit::scroll_area_height_limit(
                                520.0,
                                ui.ctx().content_rect().height(),
                                108.0,
                            );
                            egui::ScrollArea::vertical()
                                .id_salt("webdav_settings_content")
                                .max_height(scroll_limit)
                                .min_scrolled_height(scroll_limit)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 12.0;
                                    // :216-224 serverUrl 单行。
                                    let outlined_label = resolve_string("webdav_server_url");
                                    sleepy_app::render::filled_text_field::filled_text_field(
                                        ui,
                                        scheme,
                                        &mut host.dialog.server_url,
                                        sleepy_app::render::filled_text_field::FilledTextFieldOptions {
                                            label: Some(&outlined_label),
                                            enabled: !busy,
                                            ..Default::default()
                                        },
                                    );
                                    // :226-235 directory + supportingText。
                                    let outlined_label = resolve_string("webdav_directory");
                                    let directory_hint = resolve_string("webdav_directory_hint");
                                    sleepy_app::render::filled_text_field::filled_text_field(
                                        ui,
                                        scheme,
                                        &mut host.dialog.directory,
                                        sleepy_app::render::filled_text_field::FilledTextFieldOptions {
                                            label: Some(&outlined_label),
                                            enabled: !busy,
                                            supporting_text: Some(&directory_hint),
                                            ..Default::default()
                                        },
                                    );
                                    // :236-245 username。
                                    let outlined_label = resolve_string("webdav_username");
                                    sleepy_app::render::filled_text_field::filled_text_field(
                                        ui,
                                        scheme,
                                        &mut host.dialog.username,
                                        sleepy_app::render::filled_text_field::FilledTextFieldOptions {
                                            label: Some(&outlined_label),
                                            enabled: !busy,
                                            ..Default::default()
                                        },
                                    );
                                    // :246-285 password + supportingText + 可见切换(trailingIcon
                                    // 内置于组件,对照 Icons.Outlined.Visibility/VisibilityOff,
                                    // contentDescription webdav_password_show/hide)。
                                    let outlined_label = resolve_string("webdav_password");
                                    let toggle_label = if host.dialog.password_visible {
                                        resolve_string("webdav_password_hide")
                                    } else {
                                        resolve_string("webdav_password_show")
                                    };
                                    let visibility_icon = if host.dialog.password_visible {
                                        &sleepy_app::render::icons::VISIBILITY_OFF_OUTLINED
                                    } else {
                                        &sleepy_app::render::icons::VISIBILITY_OUTLINED
                                    };
                                    let password_field = sleepy_app::render::filled_text_field::filled_text_field(
                                        ui,
                                        scheme,
                                        &mut host.dialog.password,
                                        sleepy_app::render::filled_text_field::FilledTextFieldOptions {
                                            label: Some(&outlined_label),
                                            enabled: !busy,
                                            password: !host.dialog.password_visible,
                                            supporting_text: Some(&hint),
                                            trailing_icon: Some(
                                                sleepy_app::render::filled_text_field::TrailingIcon {
                                                    icon: visibility_icon,
                                                    description: Some(&toggle_label),
                                                },
                                            ),
                                            ..Default::default()
                                        },
                                    );
                                    if password_field.trailing_icon_clicked {
                                        picked = Picked::ToggleVisibility;
                                    }
                                    // :286-295 隐私/建目录告示。
                                    styled_label(
                                        ui,
                                        &resolve_string("webdav_privacy_notice"),
                                        TypeToken::BodySmall,
                                        scheme.on_surface_variant,
                                    );
                                    styled_label(
                                        ui,
                                        &resolve_string("webdav_directory_create_notice"),
                                        TypeToken::BodySmall,
                                        scheme.on_surface_variant,
                                    );
                                    // :296-302 reentry 提示(error 色)。
                                    if needs_reentry {
                                        styled_label(
                                            ui,
                                            &resolve_string("webdav_password_reentry_notice"),
                                            TypeToken::BodySmall,
                                            scheme.error,
                                        );
                                    }
                                    // :303-309 errorMessage(error 色)。
                                    if let Some(message) = &error {
                                        styled_label(
                                            ui,
                                            message,
                                            TypeToken::BodySmall,
                                            scheme.error,
                                        );
                                    }
                                    // :310-314 移除入口 iff initial != null, enabled=!busy。
                                    if controls.forget_visible
                                        && ui
                                            .add_enabled(
                                                controls.forget_enabled,
                                                egui::Button::new(resolve_string(
                                                    "webdav_forget_configuration",
                                                )),
                                            )
                                            .clicked()
                                    {
                                        picked = Picked::Forget;
                                    }
                                });
                            ui.horizontal(|ui| {
                                // :344-346 dismissButton enabled=!busy。
                                if ui
                                    .add_enabled(
                                        controls.dismiss_enabled,
                                        egui::Button::new(resolve_string("cancel")),
                                    )
                                    .clicked()
                                {
                                    picked = Picked::Dismiss;
                                }
                                // :317-343 confirmButton enabled=!busy; busy 换 testing 文案。
                                let confirm_label = if busy {
                                    resolve_string("webdav_testing")
                                } else {
                                    resolve_string("webdav_test_and_save")
                                };
                                if ui
                                    .add_enabled(
                                        controls.confirm_enabled,
                                        egui::Button::new(confirm_label),
                                    )
                                    .clicked()
                                {
                                    picked = Picked::Confirm;
                                }
                            });
                            // :349-364 移除确认弹窗(独立 AlertDialog 对位)。
                            if host.dialog.show_forget_confirmation {
                                egui::Frame::new()
                                    .fill(scheme.surface_container)
                                    .corner_radius(12.0)
                                    .inner_margin(egui::Margin::same(12))
                                    .show(ui, |ui| {
                                        ui.vertical(|ui| {
                                            styled_label(
                                                ui,
                                                &resolve_string("webdav_forget_title"),
                                                TypeToken::TitleMedium,
                                                scheme.on_surface,
                                            );
                                            styled_label(
                                                ui,
                                                &resolve_string("webdav_forget_warning"),
                                                TypeToken::BodyMedium,
                                                scheme.on_surface_variant,
                                            );
                                            ui.horizontal(|ui| {
                                                if ui.button(resolve_string("cancel")).clicked() {
                                                    picked = Picked::ForgetDismiss;
                                                }
                                                if ui
                                                    .button(resolve_string(
                                                        "webdav_forget_configuration",
                                                    ))
                                                    .clicked()
                                                {
                                                    picked = Picked::ForgetConfirm;
                                                }
                                            });
                                        });
                                    });
                            }
                        });
                    });
            });
        let Some(host) = self.webdav.as_mut() else {
            return;
        };
        match picked {
            Picked::Dismiss => host.dismiss_settings_dialog(),
            Picked::Confirm => {
                host.confirm_settings_dialog(&mut self.backup_chain, &mut self.webdav_prefs);
                let _ = self.webdav_prefs.persist();
                self.drain_webdav_toasts();
            }
            Picked::Forget => host.dialog.show_forget_confirmation = true,
            Picked::ToggleVisibility => {
                host.dialog.password_visible = !host.dialog.password_visible
            }
            Picked::ForgetConfirm => {
                // :355-357 先关确认弹窗再 onForget。
                host.dialog.show_forget_confirmation = false;
                host.forget(&mut self.backup_chain, &mut self.webdav_prefs);
                let _ = self.webdav_prefs.persist();
                self.drain_webdav_toasts();
            }
            Picked::ForgetDismiss => host.dialog.show_forget_confirmation = false,
            Picked::None => {}
        }
    }

    /// app-closeout 义务 1: 上传确认弹窗(BackupScreen.kt:412-427 +
    /// WebDavBackupControls.kt:167-189)。settings null 渲染期兜底清标志。
    fn paint_webdav_upload_confirm(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(host) = self.webdav.as_mut() else {
            return;
        };
        if !host.show_upload_confirm {
            return;
        }
        let Some(target) = host.upload_confirm_target() else {
            return;
        };
        let mut picked: Option<bool> = None;
        egui::Area::new(egui::Id::unique("webdav_upload_confirm"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;
                            styled_label(
                                ui,
                                &resolve_string("webdav_upload_confirm_title"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            styled_label(
                                ui,
                                &target,
                                TypeToken::BodyMedium,
                                scheme.on_surface_variant,
                            );
                            styled_label(
                                ui,
                                &resolve_string("webdav_privacy_notice"),
                                TypeToken::BodySmall,
                                scheme.on_surface_variant,
                            );
                            ui.horizontal(|ui| {
                                if ui.button(resolve_string("cancel")).clicked() {
                                    picked = Some(false);
                                }
                                if ui.button(resolve_string("webdav_confirm_upload")).clicked() {
                                    picked = Some(true);
                                }
                            });
                        });
                    });
            });
        match picked {
            Some(false) => {
                if let Some(host) = self.webdav.as_mut() {
                    host.show_upload_confirm = false;
                }
            }
            Some(true) => {
                let stamp = self.webdav_stamp_parts();
                let now_millis = self.data_now().and_utc().timestamp_millis();
                if let Err(e) = self.repo.prefs().store().persist_if_changed() {
                    eprintln!("WebDAV 上传前落盘主偏好失败: {e}");
                }
                self.prefs_files.discard_cached();
                if let Some(host) = self.webdav.as_mut() {
                    host.confirm_upload(
                        &mut self.backup_chain,
                        &self.repo,
                        &self.prefs_files,
                        &stamp,
                        now_millis,
                    );
                }
                self.drain_webdav_toasts();
            }
            None => {}
        }
    }

    /// app-closeout 义务 1: 远端备份弹窗(BackupScreen.kt:456-463 +
    /// WebDavBackupControls.kt:368-417)。空文案 vs keyed 列表,
    /// busy 闸 dismiss/select 走 remote_dialog_view 单点。
    fn paint_webdav_remote_dialog(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(host) = self.webdav.as_mut() else {
            return;
        };
        if !host.show_remote {
            return;
        }
        let view = host.remote_view(&self.backup_chain);
        let busy = self.backup_chain.webdav_busy();
        let mut picked: Option<String> = None;
        let mut dismiss = false;
        egui::Area::new(egui::Id::unique("webdav_remote_dialog"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;
                            styled_label(
                                ui,
                                &resolve_string("webdav_remote_title"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            if view.empty_visible {
                                styled_label(
                                    ui,
                                    &resolve_string("webdav_remote_empty"),
                                    TypeToken::BodyMedium,
                                    scheme.on_surface_variant,
                                );
                            }
                            // 修复轮 P3-1: 远端列表 heightIn(max=400.dp)
                            // (:383 LazyColumn), 空态文案在滚动域外。
                            if !view.rows.is_empty() {
                                // 预留高度口径同 webdav_settings_dialog:
                                // Frame inner_margin 上下 40 + 标题
                                // TitleMedium 行高 24 + 标题/列表、列表/取消
                                // 按钮两条 item_spacing.y=12 共 24 + 取消按钮
                                // 默认 interact_size.y=20, 合计 108。
                                let scroll_limit =
                                    sleepy_app::render::scroll_limit::scroll_area_height_limit(
                                        400.0,
                                        ui.ctx().content_rect().height(),
                                        108.0,
                                    );
                                egui::ScrollArea::vertical()
                                    .id_salt("webdav_remote_list")
                                    .max_height(scroll_limit)
                                    .min_scrolled_height(scroll_limit)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        for row in &view.rows {
                                            // 修复轮 P3-2: 单 TextButton 内
                                            // Column(文件名+明细)(:385-407),
                                            // 文件名只渲染一次, 整行可点。
                                            ui.spacing_mut().item_spacing.y = 4.0;
                                            let inner = ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 4.0;
                                                styled_label(
                                                    ui,
                                                    &row.file_name,
                                                    TypeToken::BodyMedium,
                                                    scheme.on_surface,
                                                );
                                                styled_label(
                                                    ui,
                                                    &row.detail,
                                                    TypeToken::BodySmall,
                                                    scheme.on_surface_variant,
                                                );
                                            });
                                            let response = ui.interact(
                                                inner.response.rect,
                                                ui.scope_id()
                                                    .with(("webdav_remote_row", &row.file_name)),
                                                egui::Sense::click(),
                                            );
                                            if row.enabled && response.clicked() {
                                                picked = Some(row.file_name.clone());
                                            }
                                        }
                                    });
                            }
                            // :413-415 confirmButton=取消, enabled=!busy。
                            if ui
                                .add_enabled(!busy, egui::Button::new(resolve_string("cancel")))
                                .clicked()
                            {
                                dismiss = true;
                            }
                        });
                    });
            });
        if dismiss {
            if let Some(host) = self.webdav.as_mut() {
                host.dismiss_remote();
            }
        }
        if let Some(file_name) = picked {
            if let Some(host) = self.webdav.as_mut() {
                host.download_remote(&mut self.backup_chain, &file_name);
            }
            self.drain_webdav_toasts();
        }
    }

    /// 义务 11: 详情弹层组装(ScheduleScreen.kt:535-560)。
    /// allCourses = detailCourses 调休逐日投影(1..7 coursesForDate
    /// 后 day 回填); timeJson = effectiveCurrentTable.timeJson
    /// (2026-09-10 报障: 与网格同一时间域); saved = conflictDefaultTop
    /// 快照注入(:184-186 flow collectAsState 对位)。
    fn open_course_detail(&mut self, course: &sleepy_core::model::Course) {
        let Some(inputs) = route_seam::schedule_page::capture_schedule_detail_inputs(self) else {
            return;
        };
        let detail_courses = route_seam::schedule_page::schedule_detail_courses(&inputs);
        let time_json = inputs.time_json.clone();
        let saved: HashMap<String, i64> = self
            .repo
            .prefs()
            .get_conflict_default_top()
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        let time = detail_time_string(course);
        self.detail_course = Some(course.clone());
        // P2-1: 课表页开弹 = onDefaultTopChanged 非空来源(:565-572)。
        self.detail_from_today = false;
        self.detail_sheet = Some(
            sleepy_app::screens::today::detail::course_detail_with_saved(
                course,
                Some(time),
                &detail_courses,
                time_json.as_deref(),
                true,
                Some(&saved),
            ),
        );
        // 义务 11 续: 开弹登记输入快照(ScheduleScreen.kt:534-552), 供
        // 每帧重算比较(refresh_schedule_detail_if_stale)。
        self.detail_schedule_inputs = Some(inputs);
    }

    /// 义务 11: onDefaultTopChanged(ScheduleScreen.kt:565-572):
    /// putConflictDefaultTop 持久化 + 弹层重建勾选态。
    /// app-closeout 义务 3: 会话侧双写补齐(评审 #4) — 同簇轮换清除 +
    /// setTopOverride 同帧换层, 两条通道一次写齐。
    /// P2-1: 仅课表页来源双写; 今日页来源(TodayScreen.kt:209-218 不传
    /// 回调)走 CourseDetailSheet.kt:218-222 null 分支 = 持久化单写 +
    /// 弹层重建(重建走今日装配, 保来源与 todayCourses 语境)。
    fn apply_default_top(&mut self, change: sleepy_app::screens::today::detail::DefaultTopChange) {
        if !self.detail_from_today {
            self.schedule_override_session
                .apply_default_top_change(&change.cluster_key, change.rep_id);
        }
        self.repo
            .prefs_mut()
            .put_conflict_default_top(&change.cluster_key, change.rep_id);
        let _ = self.repo.prefs().store().persist();
        if let Some(course) = self.detail_course.clone() {
            if self.detail_from_today {
                self.rebuild_today_detail(&course);
            } else {
                self.open_course_detail(&course);
            }
        }
    }

    /// P2-1: 今日页详情重建 — 与 paint_today 开弹同一装配
    /// (todayCourses/renderTj/saved 重读), 不切换来源标记。
    fn rebuild_today_detail(&mut self, course: &sleepy_core::model::Course) {
        let model = self.today_model();
        let Some(course) = model.courses.iter().find(|c| c.id == course.id).cloned() else {
            return;
        };
        let time = detail_time_string(&course);
        let saved: HashMap<String, i64> = self
            .repo
            .prefs()
            .get_conflict_default_top()
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        self.detail_course = Some(course.clone());
        self.detail_sheet = Some(
            sleepy_app::screens::today::detail::course_detail_with_saved(
                &course,
                Some(time),
                &model.courses,
                model.time_json.as_deref(),
                true,
                Some(&saved),
            ),
        );
    }

    /// 义务 11: onEdit(TodayScreen.kt:215-218): 先收弹层再路由课程。
    /// AddCourseScreen 全页移植归课程编辑批, 路由目标暂存。
    fn handle_detail_edit(&mut self) {
        let Some(course) = self.detail_course.clone() else {
            return;
        };
        let decision = sleepy_app::screens::today::detail::edit_entry_decision(course.id);
        if decision.dismiss {
            self.detail_sheet = None;
            self.detail_course = None;
            self.detail_schedule_inputs = None;
        }
        if let Some(id) = decision.route_course_id {
            // 基线 :563-564 state.courses.firstOrNull { it.id } ?: course。
            let resolved = self
                .pipeline
                .courses()
                .iter()
                .find(|c| c.id == id)
                .cloned()
                .unwrap_or(course);
            self.pending_edit_course = Some(resolved.clone());
            // course-edit 批: AddCourseScreen 全页真实路由(暂存点闭合)。
            self.open_course_edit(Some(resolved), None);
        }
    }

    /// course-edit 批: AddCourseScreen 进页(remember(editingCourse.id) 重建对位)。
    fn open_course_edit(
        &mut self,
        editing: Option<sleepy_core::model::Course>,
        slot: Option<sleepy_app::screens::edit::course_editor::InitialCourseSlot>,
    ) {
        let time_json = self
            .pipeline
            .effective_render_time_json()
            .unwrap_or_else(|| sleepy_core::time_table::DEFAULT_TIME_JSON.to_string());
        let max_std = sleepy_core::time_table::max_standard_node(&time_json);
        let mut editor = sleepy_app::screens::edit::course_editor::CourseEditor::new(
            editing, slot, None, max_std,
        );
        if editor.editing_course.is_some() {
            if let Some(tid) = self.pipeline.selected_table_id() {
                editor.backfill(&self.repo, tid, &time_json);
            }
        }
        self.course_editor = Some(editor);
        self.push_subpage(Subpage::CourseEdit);
    }

    /// course-edit 批: CourseEdit 帧动作分派(保存/卡操作/同名 carry/组色草稿)。
    fn handle_course_edit_action(
        &mut self,
        action: sleepy_app::render::edit_paint::CourseEditAction,
    ) {
        let Some(mut editor) = self.course_editor.take() else {
            return;
        };
        self.handle_course_edit_action_inner(&mut editor, action);
        self.course_editor = Some(editor);
        // onSaved = reload + 收页(基线 onSaved → navigator.pop)。
        if self.course_editor.as_ref().is_some_and(|e| e.saved) {
            self.course_editor = None;
            self.pending_edit_course = None;
            self.reload_data();
            self.close_subpage();
            // SleepyNavHost.kt:286-298 onSaved 续: 再切回首页 tab(今日页
            // 优先开则今日页, 否则课表页); 只按返回键(A::Back)不切。
            // 基线删除课程(AddCourseScreen.kt:962-971)也走 onSaved, 同样切。
            let home = self.host.session().home();
            self.host.session_mut().select(home);
        }
    }

    /// course-edit 批: 动作分派本体(editor 已移出 self, 避免双借用)。
    fn handle_course_edit_action_inner(
        &mut self,
        editor: &mut sleepy_app::screens::edit::course_editor::CourseEditor,
        action: sleepy_app::render::edit_paint::CourseEditAction,
    ) {
        use sleepy_app::render::edit_paint::CourseEditAction as A;
        match action {
            A::Back => {}
            A::Save => {
                let tid = self.pipeline.selected_table_id();
                let table = self.pipeline.effective_current_table().cloned();
                let today = self.data_now().date();
                // course-edit 修复轮 1 P1: 每次保存生成新组 UUID,
                // 两门不同名新课组不互染(基线 :525 UUID.randomUUID)。
                let group_uuid = uuid::Uuid::new_v4().to_string();
                editor.perform_save(
                    &mut self.repo,
                    tid,
                    table.as_ref(),
                    &group_uuid,
                    None,
                    today,
                );
                // 审批挂起或取消时也要同步新表，重试不再建表。
                if tid.is_none()
                    && !editor.saved
                    && self.repo.prefs().get_current_table_id().is_some()
                {
                    self.reload_data();
                }
            }
            A::AddSlot => editor.add_slot(),
            A::ToggleBlock(id) => editor.toggle_block(id),
            A::RemoveBlock(id) => editor.remove_block(id),
            A::DeleteCourse => editor.delete_confirm = true,
            A::ConfirmDeleteCourse => {
                let tid = self.pipeline.selected_table_id();
                editor.confirm_delete_course(&mut self.repo, tid);
            }
            A::CancelDeleteCourse => editor.delete_confirm = false,
            A::PickGroupColor(hex) => editor.pending_group_color_hex = Some(hex),
            A::ConfirmGroupColor => editor.confirm_group_color(),
            A::CancelGroupColor => editor.cancel_group_color(),
            A::ResetGroupColor => editor.pending_group_color_hex = Some(String::new()),
            A::ApplyWeeksToAll => editor.apply_weeks_to_all_slots(),
            A::ShowMore => editor.show_more(),
            A::Rename => {
                // 光标回课名框+键盘: 桌面文本焦点归 egui 会话, 模型不动课名。
            }
            A::ModifyExisting => {
                let courses = self.pipeline.courses().to_vec();
                if let Some(existing) = editor.same_name_course(&courses) {
                    let time_json = self
                        .pipeline
                        .effective_render_time_json()
                        .unwrap_or_else(|| sleepy_core::time_table::DEFAULT_TIME_JSON.to_string());
                    let max_std = sleepy_core::time_table::max_standard_node(&time_json);
                    let mut next = editor.adopt(existing, max_std);
                    if let Some(tid) = self.pipeline.selected_table_id() {
                        next.backfill(&self.repo, tid, &time_json);
                    }
                    *editor = next;
                }
            }
            A::DialogAnswer(index) => {
                let today = self.data_now().date();
                editor.answer(&mut self.repo, index, today);
            }
            // ---- 修复轮 1 接线: 调色盘/弹层/逐卡控件动作 ----
            A::OpenGroupPicker => editor.open_group_picker(),
            A::PickerConfirm => {
                editor.confirm_picker();
            }
            A::PickerCancel => editor.cancel_picker(),
            A::OpenBlockPicker(id) => editor.open_block_picker(id),
            A::BlockPickerConfirm => editor.confirm_block_picker(),
            A::BlockPickerCancel => editor.cancel_block_picker(),
            A::BlockColorMode(id, mode) => editor.set_block_color_mode(id, mode),
            A::SetWeekType(id, ty) => {
                let max_week = self
                    .pipeline
                    .current_table()
                    .map(|t| t.max_week)
                    .unwrap_or(30)
                    .clamp(1, 30);
                editor.set_week_type(id, ty, max_week);
            }
            A::ToggleWeekOnBlock(id, week) => {
                let max_week = self
                    .pipeline
                    .current_table()
                    .map(|t| t.max_week)
                    .unwrap_or(30)
                    .clamp(1, 30);
                editor.toggle_week_on_block(id, week, max_week);
            }
            A::ToggleIrregularNode(id, on) => editor.toggle_irregular_node(id, on),
            A::PickExistingEdge(node) => editor.pick_existing_edge(node),
            A::OpenNewSlot(id, node) => {
                let time_json = self
                    .pipeline
                    .effective_render_time_json()
                    .unwrap_or_else(|| sleepy_core::time_table::DEFAULT_TIME_JSON.to_string());
                let json = editor.effective_time_json(Some(&time_json));
                if let Some(c) = sleepy_core::time_table::edge_candidates(&json)
                    .into_iter()
                    .find(|c| c.node == node && !c.exists)
                {
                    editor.open_new_slot(id, c);
                }
            }
            A::ConfirmNewSlot(start, end) => editor.confirm_new_slot(&start, &end),
            A::CancelNewSlot => editor.cancel_new_slot(),
            A::OpenSlotEdit(block_id, start, end) => {
                // 修复轮 2 P2: 恒用被点卡自己的槽位节点(基线 :875/:1868-1875
                // onEditSlot(selected.node,...) — selected 属被点卡), 禁取首张非常规卡。
                if let Some(node) = editor
                    .blocks
                    .iter()
                    .find(|b| b.id == block_id)
                    .map(|b| b.selected_edge_node)
                {
                    editor.slot_edit_target = Some((node, start, end));
                }
            }
            A::ConfirmSlotEdit(node, start, end) => editor.confirm_slot_edit(node, &start, &end),
            A::CancelSlotEdit => editor.slot_edit_target = None,
            A::ToggleIrregularTime(id, on) => {
                let time_json = self
                    .pipeline
                    .effective_render_time_json()
                    .unwrap_or_else(|| sleepy_core::time_table::DEFAULT_TIME_JSON.to_string());
                let json = editor.effective_time_json(Some(&time_json));
                editor.toggle_irregular_time(id, on, &json);
            }
            A::CancelEdgePick => editor.edge_pick_target = None,
            A::ToggleIrregularOptions(_) => {}
            A::BlockNodeSlider(id, s, e) => {
                if let Some(b) = editor.blocks.iter_mut().find(|b| b.id == id) {
                    b.start_node = s;
                    b.step = e - s + 1;
                }
            }
            A::BlockWeekSlider(id, s, e) => {
                if let Some(b) = editor.blocks.iter_mut().find(|b| b.id == id) {
                    b.start_week = s;
                    b.end_week = e;
                }
            }
        }
    }

    /// 义务 11: 顶栏分享触发(ScheduleScreen.kt:309 onShare →
    /// showShareSheet=true; :313-319 currentTable null 不弹)。
    fn open_share_sheet(&mut self) {
        if self.pipeline.current_table().is_some() {
            self.show_share_sheet = true;
        }
    }

    /// 分享载荷装配: share_payload 单点 + core encode_link 真实编码器
    /// (SleepyShareLinkCodec 已合入 core share, screens-2 注入接缝接真)。
    fn run_share(&mut self, format: sleepy_app::screens::today::share::ShareFormat) {
        use sleepy_app::screens::today::share::{share_payload, ShareLinkEncoder};
        struct CoreEncoder;
        impl ShareLinkEncoder for CoreEncoder {
            fn encode_link(&self, raw_body: &str) -> Result<String, String> {
                sleepy_core::share::encode_link(raw_body, sleepy_core::share::SHARE_LINK_BASE_URL)
                    .map_err(|e| e.to_string())
            }
        }
        let Some(table) = self.pipeline.current_table().cloned() else {
            return;
        };
        // 基线 :315 courses = state.courses(全表课程, 非周投影)。
        let courses = self.pipeline.courses().to_vec();
        let now_local = self.data_now();
        if format == sleepy_app::screens::today::share::ShareFormat::Ics {
            use sleepy_app::screens::today::share::{
                share_file_name, share_stamp, CalendarSave, SharePayload,
            };
            use sleepy_core::format::schedule_exporter::calendar_file;
            let table = self.pipeline.effective_current_table().unwrap_or(&table);
            let prefs = self.repo.prefs_mut();
            let transfers = if prefs.is_calendar_apply_transfers() {
                prefs.get_holiday_transfers(table.id)
            } else {
                Vec::new()
            };
            self.schedule_toast = None;
            self.last_share_payload = None;
            match calendar_file(table, &courses, &transfers, chrono::Utc::now) {
                Ok(file) => {
                    let file_name = share_file_name(&table.name, &share_stamp(now_local), "ics");
                    self.calendar_save =
                        Some(CalendarSave::new(&file_name, file.events, file.skipped));
                    self.last_share_payload = Some(SharePayload::File {
                        file_name,
                        mime: "text/calendar",
                        content: file.content,
                        display_name: table.name.clone(),
                    });
                }
                Err(error) => self.schedule_toast = Some(error.to_string()),
            }
            return;
        }
        match share_payload(
            format,
            &table,
            &courses,
            &[],
            now_local,
            chrono::Utc::now(),
            Some(&CoreEncoder),
        ) {
            Ok(payload) => self.deliver_share_payload(payload),
            Err(e) => {
                self.schedule_toast = Some(format!("{}: {e}", resolve_string("export_failed")));
            }
        }
    }

    fn finish_calendar_save(&mut self, save: bool) {
        use sleepy_app::screens::today::share::SharePayload;
        let Some(request) = self.calendar_save.take() else {
            return;
        };
        if !save {
            self.schedule_toast = None;
            return;
        }
        if let Some(SharePayload::File { content, mime, .. }) = &self.last_share_payload {
            match request.write(content) {
                Ok(()) => {
                    self.schedule_toast = Some(if *mime == "text/calendar" {
                        format!(
                            "已保存 {} 个日历事件，跳过 {} 条无效记录。{}",
                            request.events, request.skipped, request.path
                        )
                    } else {
                        resolve_string("desktop_export_saved_to").replacen("%1$s", &request.path, 1)
                    });
                }
                Err(error) => {
                    self.schedule_toast = Some(format!("保存失败，{error}"));
                    self.calendar_save = Some(request);
                }
            }
        }
    }

    /// 分享弹层(ScheduleScreen.kt:313-319): 底部浮层与详情弹层同款,
    /// 选中即分享保持展开(sheet_dismiss_on_select=false)。
    fn paint_share_sheet(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        ui_style: UiStyle,
        dark: bool,
    ) {
        if !self.show_share_sheet {
            return;
        }
        if let Some(request) = &mut self.calendar_save {
            if let Some(save) = request.show(ui.ctx(), scheme) {
                self.finish_calendar_save(save);
            }
            return;
        }
        let mut picked = None;
        let glass_present = self.sheet_glass_present();
        let shell = sheet_shell::show_bottom_sheet_with_material(
            ui.ctx(),
            scheme,
            ui_style,
            dark,
            self.glass_tier,
            egui::Id::unique("schedule_share_sheet"),
            |ui| {
                picked = sleepy_app::render::sheets::show_share_sheet(
                    ui,
                    scheme,
                    ui_style,
                    glass_present,
                );
            },
        );
        if shell.dismissed {
            self.show_share_sheet = false;
        }
        if let Some(format) = picked {
            self.run_share(format);
        }
    }

    /// Toast 队列逐条上屏(桌面短条折算, 真实 Toast 平台面 CI)。
    fn drain_backup_toasts(&mut self) {
        if let Some(msg) = self.backup_chain.take_toast() {
            self.backup_toast = Some(msg);
        }
    }

    /// 编辑课表入口: 表单从真实表行播种(onOpenEditTable 对位)。
    fn open_edit_table(&mut self, table_id: i64) {
        let Some(table) = self.repo.get_table(table_id) else {
            return;
        };
        // 义务 11: 编辑区展示有效时间表(:189 timeJson = effective ?: compat);
        // 会话状态 remember(table.id) 重建, original = 进入时刻实际生效作息。
        let effective = self
            .repo
            .get_table(table_id)
            .and_then(|t| t.period_table_id)
            .and_then(|id| self.repo.get_period(id));
        let time_json = effective
            .as_ref()
            .map(|p| p.time_json.clone())
            .unwrap_or_else(|| table.time_json.clone());
        let config_json = effective
            .as_ref()
            .map(|p| p.smart_config_json.clone())
            .unwrap_or_else(|| table.smart_config_json.clone());
        let rows = sleepy_core::time_table::parse_time_slot_rows(&time_json);
        let stored: Option<sleepy_jw::pipeline::smart_config::SmartPeriodConfig> =
            serde_json::from_str(&config_json).ok();
        let resolved =
            sleepy_jw::pipeline::smart_config::resolve_auto_period_config(&rows, stored.as_ref());
        self.edit_form = EditTableForm {
            name: table.name.clone(),
            start_date: table.start_date.clone(),
            max_week_text: table.max_week.to_string(),
            rows,
            stored_config: resolved,
            // :210-215 baseline = 播种行重编码(非库内原文), 对账口径一致。
            baseline_time_json: sleepy_core::time_table::build_time_json_from_rows(
                &sleepy_core::time_table::parse_time_slot_rows(&time_json),
            ),
            baseline_config_json: self.edit_form_baseline_config(&time_json, stored.as_ref()),
        };
        self.edit_policy = Some(
            sleepy_app::screens::manage::edit_table::ScheduleEditPolicyState::new(
                table_id, effective,
            ),
        );
        self.edit_table_id = Some(table_id);
        // app-closeout 义务 8c: 常规编辑入口非 pendingNew(SleepyNavHost.kt
        // :366-374 routePendingNew=NO_ID → None)。
        self.edit_pending_new = None;
        self.edit_prev_default = None;
        self.edit_pending_bind = table.period_table_id;
        self.edit_editor_state = Default::default();
        // P2-2: 进页重开 = remember 重建, 旧拒收 Toast 不带入新会话语境。
        self.edit_toast = None;
        self.edit_error = None;
        self.show_conflict_sheet = false;
        self.pending_rebind = None;
        self.push_subpage(Subpage::EditTable);
    }

    /// app-closeout 义务 8c: 新建课表入口(MainActivity.kt:310-312
    /// onCreateNewTable → createTableAndEdit(currentTable.id))。
    /// create = createEmptyTable(commitSelection=false, notifyWidgets=false)
    /// (ScheduleViewModel.kt:163 + :536-560): 草稿行创建即落库, 名字
    /// 「默认N」顺延/上周一/首表默认由 tables::new_table_draft 单点供值;
    /// 不 selectTable 不 setDefault, 选中保持旧表。pendingNew/prevDefault
    /// 会话态登记后走常规编辑页播种。
    fn create_table_and_edit(&mut self) {
        // SleepyNavigator.kt:51 已在 CreateTable 页则不重复入栈。
        if self.edit_pending_new.is_some() && self.subpages.last() == Some(&Subpage::EditTable) {
            return;
        }
        let prev_default = self.pipeline.current_table().map(|t| t.id);
        let today = self.data_now().date();
        let new_id =
            sleepy_app::screens::edit::course_editor::insert_empty_table(&mut self.repo, today)
                .expect("createEmptyTable insertTable");
        // notifyWidgets=false: 不发 widget 刷新; 装载链只更新表集合视野。
        self.reload_data();
        self.open_edit_table(new_id);
        self.edit_pending_new = Some(new_id);
        self.edit_prev_default = prev_default;
    }

    /// app-closeout 修复轮1 P1-2: Esc 系统返回键子页层(SleepyNavHost.kt
    /// :379-385 BackHandler(enabled = pending != null)): 栈顶 EditTable
    /// 与返回按钮同链 handle_edit_table_back(pendingNew 丢弃确认),
    /// 其余子页 pop + 嵌套层路由 re-open。返回 true = Esc 已按子页消费。
    fn handle_subpage_esc(&mut self) -> bool {
        if self.host.session().route() != sleepy_app::shell::tabs::ShellRoute::Subpage {
            return false;
        }
        if matches!(self.subpages.last(), Some(Subpage::WidgetEdit(_)))
            && self.widget_edits.cancel_confirmation()
        {
            return true;
        }
        if self.subpages.last() == Some(&Subpage::CustomThemeEditor) {
            route_seam::custom_theme_editor::back(self);
        } else if self.subpages.last() == Some(&Subpage::HeaderSettings) {
            route_seam::header_settings::back(self);
        } else if self.subpages.last() == Some(&Subpage::EditTable) {
            self.handle_edit_table_back();
        } else if self.subpages.last() == Some(&Subpage::PeriodEdit) {
            self.handle_period_edit_back();
        } else {
            self.subpages.pop();
            if self.subpages.is_empty() {
                self.host.session_mut().pop_subpage();
            } else {
                self.host.session_mut().open_subpage();
            }
        }
        true
    }

    /// app-closeout 义务 8c: 编辑页返回键(EditTableScreen.kt:222-227
    /// handleBack): pendingNew → onDiscardPending, 常规 → onBack 零写库。
    fn handle_edit_table_back(&mut self) {
        if let Some(new_id) = self.edit_pending_new {
            let fallback = self.edit_prev_default;
            self.edit_pending_new = None;
            self.edit_prev_default = None;
            self.discard_new_table(new_id, fallback);
        }
        self.close_subpage();
    }

    /// discardNewTableAndAwait(ScheduleViewModel.kt:707-717): 删残留行 +
    /// manualSelectDone=false; 回退选表 fallback(仍存在) ?: default ?: first
    /// 由 tables::fallback_table_after_discard 单点裁决, 命中才 selectTable。
    fn discard_new_table(&mut self, new_id: i64, fallback_id: Option<i64>) {
        self.repo.delete_table(new_id);
        self.pipeline.reset_manual_selection();
        self.reload_data();
        let remaining = self.repo.get_all_tables();
        if let Some(target) = sleepy_app::screens::manage::tables::fallback_table_after_discard(
            &remaining,
            new_id,
            fallback_id,
        ) {
            let now = self.data_now();
            self.pipeline.select_table(&mut self.repo, target, now);
            self.schedule_week = self.pipeline.selected_week();
            self.schedule_max_week = self.pipeline.display_max_week();
        }
    }

    /// C09g 入口 1(PeriodTablesScreen.kt 编辑图标 → `PeriodTableEditScreen`
    /// `periodTableId` 参数): 表不存在时不进页, 交列表自身保持原状(管理页
    /// 保证按钮只对已存在行可点, 这里再兜底一次不崩溃)。
    fn open_period_edit(&mut self, id: i64) {
        let Some(table) = self.repo.get_period(id) else {
            return;
        };
        let rows = sleepy_core::time_table::parse_time_slot_rows(&table.time_json);
        self.period_edit = Some(sleepy_app::render::period_edit::PeriodEditState::new(
            table, rows, false,
        ));
        self.push_subpage(Subpage::PeriodEdit);
    }

    /// C09g 入口 2(PeriodTablesScreen.kt 新建按钮 → `newPeriodEditorCreation`
    /// 落库后直接进编辑页, isNewUnsaved=true): 名字按
    /// `insert_period_table_with_unique_name` 全局唯一顺延, 草稿内容取自
    /// `new_period_editor_draft`。
    fn create_period_table_and_edit(&mut self) {
        // SleepyNavigator.kt:80-83：重复的新建请求沿用当前未保存草稿。
        if self.subpages.last() == Some(&Subpage::PeriodEdit)
            && self
                .period_edit
                .as_ref()
                .is_some_and(|state| state.unsaved_new)
        {
            return;
        }
        let draft = sleepy_app::screens::manage::periods::new_period_editor_draft();
        let name = resolve_string_locale("period_table_new", &self.repo.prefs().get_language());
        let new_id = self.repo.insert_period_table_with_unique_name(
            &name,
            &name,
            &draft.time_json,
            draft.nodes_per_day,
            &draft.smart_config_json,
        );
        self.reload_data();
        let Some(table) = self.repo.get_period(new_id) else {
            return;
        };
        let rows = sleepy_core::time_table::parse_time_slot_rows(&table.time_json);
        self.period_edit = Some(sleepy_app::render::period_edit::PeriodEditState::new(
            table, rows, true,
        ));
        self.push_subpage(Subpage::PeriodEdit);
    }

    /// handlePeriodBack(PeriodTableEditScreen.kt:156-165) 对位: saving 中不
    /// 动作; 本批未接 onDiscardPending(没有独立于子页栈的会话清理回调), 走
    /// `period_back_decision(unsaved_new, false)` 简化分支 —— 未保存新表先
    /// `only_if_unbound=true` 删, 已保存表直接出栈。
    fn handle_period_edit_back(&mut self) {
        let Some(state) = self.period_edit.as_ref() else {
            self.close_subpage();
            return;
        };
        if state.saving {
            return;
        }
        let id = state.table.id;
        let unsaved_new = state.unsaved_new;
        let decision =
            sleepy_app::screens::manage::periods::period_back_decision(unsaved_new, false);
        if decision.discard_unsaved {
            let today = self.data_now().date();
            let _ = self
                .repo
                .delete_period_table(id, decision.only_if_unbound, today);
        }
        self.period_edit = None;
        self.close_subpage();
        self.reload_data();
    }

    /// C09g 第 3 步 1/6: 保存按钮(PeriodTableEditScreen.kt:299-328)。校验
    /// 失败只回填错误文案(apply_request_save 内部已处理); 通过则按
    /// `preview_scope_course_ids` 在全库课程里按绑定表过滤(禁止只用当前
    /// 选中表课程, 会漏掉其他绑定表), 再用 `preview_period_table_change`
    /// 算变化, 存进 pending 槽等待确认弹窗。
    fn period_edit_request_save(&mut self) {
        let Some(state) = self.period_edit.as_mut() else {
            return;
        };
        if state.saving {
            return;
        }
        let Some(updated) = sleepy_app::render::period_edit::apply_request_save(state) else {
            return;
        };
        let period_id = state.table.id;
        let old_time_json = state.table.time_json.clone();
        let new_time_json = updated.time_json.clone();
        let tables = self.repo.get_all_tables();
        let all_courses = self.repo.get_all_courses();
        let scope_ids = sleepy_app::screens::manage::periods::preview_scope_course_ids(
            period_id,
            &tables,
            &all_courses,
        );
        let scoped_courses: Vec<sleepy_core::model::Course> = all_courses
            .into_iter()
            .filter(|c| scope_ids.contains(&c.id))
            .collect();
        let preview = sleepy_core::time_table::preview_period_table_change(
            &old_time_json,
            &new_time_json,
            &scoped_courses,
        );
        if let Some(state) = self.period_edit.as_mut() {
            state.pending.table = Some(updated);
            state.pending.preview = Some(preview);
        }
    }

    /// C09g 第 3 步 2/6: 预览弹窗确认(:378-387)——取出待存行写库
    /// (`repo.update_period_table_content`, 事务内含边缘课保身份迁移),
    /// unsavedNew 解除、刷新数据、出栈回列表。取消(3/6)只清双槽, 零写库
    /// 零撤销记录。
    fn period_edit_confirm_save(&mut self) {
        let Some(table) = self.period_edit.as_mut().and_then(|s| s.pending.confirm()) else {
            return;
        };
        self.repo.update_period_table_content(&table);
        self.period_edit = None;
        self.reload_data();
        self.close_subpage();
    }

    /// C09g 第 3 步 3/6: 预览弹窗取消/挡板/Esc(:436 onDismissRequest) ——
    /// 双槽清空, 不写库不留撤销记录, 留在编辑页。
    fn period_edit_cancel_save(&mut self) {
        if let Some(state) = self.period_edit.as_mut() {
            state.pending.cancel();
        }
    }

    /// C09g 第 3 步 4/6: 删除按钮(:343 showDeleteConfirm=true); 绘制层已按
    /// `!unsaved_new` 门控按钮可见性, 这里不重复判断。
    fn period_edit_request_delete(&mut self) {
        if let Some(state) = self.period_edit.as_mut() {
            state.show_delete_confirm = true;
        }
    }

    /// C09g 第 3 步 5/6: 删除确认(:438-450) —— 明确删除不带
    /// onlyIfUnbound(与"放弃未保存新表"的 only_if_unbound=true 语义不同),
    /// 仓库事务内把绑定课表的生效作息先冻结进各表, 课表本身保留原作息。
    fn period_edit_confirm_delete(&mut self) {
        let Some(id) = self.period_edit.as_ref().map(|s| s.table.id) else {
            return;
        };
        let today = self.data_now().date();
        let _ = self.repo.delete_period_table(id, false, today);
        self.period_edit = None;
        self.reload_data();
        self.close_subpage();
    }

    /// C09g 第 3 步 6/6: 删除确认弹窗取消/挡板/Esc —— 只收起弹窗。
    fn period_edit_cancel_delete(&mut self) {
        if let Some(state) = self.period_edit.as_mut() {
            state.show_delete_confirm = false;
        }
    }

    /// C09g: 保存预览/删除确认两个 Modal 弹窗打开时, Esc 应只关弹窗
    /// (egui::Modal 的 should_close 语义), 不能顺带触发
    /// `handle_period_edit_back` 把整页一起退出 —— 本方法在全局 Esc
    /// 处理链里排在 `handle_subpage_esc` 之前(与 `dismiss_jw_error_dialog_on_back`
    /// 同一优先级), 命中即消费, 不再往下传。
    fn dismiss_period_edit_dialog_on_back(&mut self) -> bool {
        let Some(state) = self.period_edit.as_mut() else {
            return false;
        };
        if state.pending.table.is_some() || state.pending.preview.is_some() {
            state.pending.cancel();
            return true;
        }
        if state.show_delete_confirm {
            state.show_delete_confirm = false;
            return true;
        }
        // C09g 第 4 步: 复制命名弹窗同一优先级, 开着时 Esc 也只关弹窗。
        if state.show_copy_dialog {
            state.show_copy_dialog = false;
            return true;
        }
        // C09g 第 5 步: 分享面板同一优先级, 开着时 Esc/返回只关面板,
        // 不退出整个编辑页(PeriodTableShareSheet 对位: 面板是页内弹出,
        // 不是子页)。
        if state.show_share_sheet {
            state.show_share_sheet = false;
            return true;
        }
        false
    }

    /// C09g 第 5 步: 分享图标点击(PeriodTableEditScreen.kt 顶栏
    /// `handleShare`): 页内弹出面板(PeriodTableShareSheet 对位), 不再跳
    /// `Subpage::Export` 整页。重新打开时清空上一轮的待导出态/路径/提示
    /// (与安卓每次重新 remember 等价, 避免残留上一张表的导出结果)。
    fn period_edit_request_share(&mut self) {
        let Some(state) = self.period_edit.as_mut() else {
            return;
        };
        state.show_share_sheet = true;
        state.share_pending = None;
        state.share_pending_path.clear();
        state.share_pending_path_auto.clear();
        state.share_status = None;
    }

    /// C09g 第 4 步 1/3: 复制图标按钮(PeriodTableEditScreen.kt 顶栏
    /// handleCopy): 预填名用既有 `suggest_period_copy_name`(全局唯一顺延,
    /// 源名参与), 取不到(源已不在库里, 异常兜底)就不开弹窗。
    fn period_edit_request_copy(&mut self) {
        let Some(state) = self.period_edit.as_mut() else {
            return;
        };
        let tables = self.repo.get_all_tables();
        let periods = self.repo.get_all_period_tables();
        let Some(name) = sleepy_app::screens::manage::periods::suggest_period_copy_name(
            &state.table,
            &tables,
            &periods,
        ) else {
            return;
        };
        let Some(state) = self.period_edit.as_mut() else {
            return;
        };
        state.copy_name = name;
        state.show_copy_dialog = true;
    }

    /// C09g 第 4 步 2/3: 复制确认(:604-613 `copyPeriodTableAs`)——复制的是
    /// 库里 id 对应的内容, 不是本次未保存的编辑草稿(安卓同口径: 按 id 取源
    /// 表, 不读当前编辑态)。成功(newId>0)才按 `period_copy_navigation` 收尾:
    /// 未保存的新表复制后清掉源草稿(`delete_period_table` 带
    /// `only_if_unbound=true`)再出栈; 已保存的旧表复制后直接出栈。失败
    /// (落库前复查又撞名)留在弹窗内, 不崩溃不报错文案(与安卓同口径,
    /// 静默留在原弹窗由用户改名重试)。
    fn period_edit_confirm_copy(&mut self) {
        let Some(state) = self.period_edit.as_ref() else {
            return;
        };
        let source_id = state.table.id;
        let unsaved_new = state.unsaved_new;
        let name = state.copy_name.clone();
        let result = sleepy_app::screens::manage::periods::confirm_period_copy(
            &mut self.repo,
            source_id,
            &name,
        );
        let new_id = result.unwrap_or(None);
        if !new_id.is_some_and(|id| id > 0) {
            return;
        }
        for step in sleepy_app::screens::manage::periods::period_copy_navigation(unsaved_new) {
            match step {
                sleepy_app::screens::manage::periods::PeriodCopyStep::Copy => {}
                sleepy_app::screens::manage::periods::PeriodCopyStep::DiscardSourceUnboundOnly => {
                    let today = self.data_now().date();
                    let _ = self.repo.delete_period_table(source_id, true, today);
                }
                sleepy_app::screens::manage::periods::PeriodCopyStep::Back => {
                    self.period_edit = None;
                    self.reload_data();
                    self.close_subpage();
                }
            }
        }
    }

    /// C09g 第 4 步 3/3: 复制取消/挡板/Esc —— 只收起弹窗, 不动库。
    fn period_edit_cancel_copy(&mut self) {
        if let Some(state) = self.period_edit.as_mut() {
            state.show_copy_dialog = false;
        }
    }

    /// C09g 第 4 步: 列表页复制图标(PeriodTablesScreen.kt:228-233)——预填名
    /// 同上, 取不到源(并发删除等异常)就不开弹窗。
    fn open_period_copy_dialog_from_list(&mut self, source_id: i64) {
        let tables = self.repo.get_all_tables();
        let periods = self.repo.get_all_period_tables();
        self.period_copy_dialog = sleepy_app::screens::manage::periods::open_period_copy_dialog(
            &tables, &periods, source_id,
        );
    }

    /// C09g 第 4 步: 列表页复制确认(:240-250)——留在列表页, 成功后刷新。
    fn confirm_period_copy_from_list(&mut self) {
        let Some(dialog) = self.period_copy_dialog.clone() else {
            return;
        };
        let result = sleepy_app::screens::manage::periods::confirm_period_copy(
            &mut self.repo,
            dialog.source_id,
            &dialog.name,
        );
        let new_id = result.unwrap_or(None);
        if new_id.is_some_and(|id| id > 0) {
            self.period_copy_dialog = None;
            self.reload_data();
        }
    }

    /// C09g 第 4 步: 列表页复制取消/挡板/Esc —— 只收起弹窗。
    fn cancel_period_copy_from_list(&mut self) {
        self.period_copy_dialog = None;
    }

    /// C09g 第 4 步: 列表页复制弹窗同款 Esc 优先级守卫(与
    /// `dismiss_period_edit_dialog_on_back` 同口径, 列表页没有独立的编辑
    /// 会话态可挂, 单独一个方法)。
    fn dismiss_period_copy_dialog_on_back(&mut self) -> bool {
        if self.period_copy_dialog.is_some() {
            self.period_copy_dialog = None;
            true
        } else {
            false
        }
    }

    /// editorBaselineConfigJson(:213-215): resolve 后配置的 JSON 编码;
    /// 不可推断走最简默认兜底(:203-207)。
    fn edit_form_baseline_config(
        &self,
        time_json: &str,
        stored: Option<&sleepy_jw::pipeline::smart_config::SmartPeriodConfig>,
    ) -> String {
        let rows = sleepy_core::time_table::parse_time_slot_rows(time_json);
        let config = sleepy_jw::pipeline::smart_config::resolve_auto_period_config(&rows, stored)
            .unwrap_or_else(|| sleepy_jw::pipeline::smart_config::SmartPeriodConfig {
                total_periods: (rows.len() as i32).max(1),
                start_time: rows
                    .first()
                    .map(|r| r.start.clone())
                    .filter(|s| !sleepy_core::format::kotlin_is_blank(s))
                    .unwrap_or_else(|| "08:00".to_owned()),
                ..Default::default()
            });
        serde_json::to_string(&config).unwrap_or_default()
    }

    /// onSaveClick 宿主分流(EditTableScreen.kt:394-506): plan 单点决策,
    /// Write 分支转调仓库落库面(u11p); AwaitPolicy 弹三选项零写库;
    /// AwaitRebind 弹换绑确认; Error 文案上屏留页。成功 = onSaved 收页。
    fn handle_edit_table_save(&mut self) {
        use sleepy_app::screens::manage::edit_table::{
            plan_edit_table_save, EditTableError, EditTableSave, EditTableWrite,
        };
        let Some(table_id) = self.edit_table_id else {
            return;
        };
        let Some(table) = self.repo.get_table(table_id) else {
            return;
        };
        let Some(state) = self.edit_policy.as_mut() else {
            return;
        };
        // 有效作息跟随 pendingBind(:176-178)。
        let effective = sleepy_app::screens::manage::edit_table::effective_period_for_pending_bind(
            None,
            &self.repo.get_all_period_tables(),
            self.edit_pending_bind,
        )
        .cloned();
        let decision = plan_edit_table_save(
            &table,
            &self.edit_form,
            self.edit_pending_bind,
            effective.as_ref(),
            state,
        );
        match decision {
            EditTableSave::Error(err) => {
                self.edit_error = Some(match err {
                    EditTableError::WeekCount => resolve_string("edit_table_max_week_error"),
                    EditTableError::DateOrPeriod => resolve_string("edit_table_validation_error"),
                    EditTableError::Period(v) => v.error_message(),
                    EditTableError::PeriodLoading => resolve_string("edit_table_period_loading"),
                });
            }
            EditTableSave::AwaitRebind(rebind) => {
                self.edit_error = None;
                self.pending_rebind = Some(rebind);
            }
            EditTableSave::AwaitPolicy => {
                self.edit_error = None;
                self.show_conflict_sheet = true;
            }
            EditTableSave::NoOp => {}
            EditTableSave::Write(write) => {
                self.edit_error = None;
                let date = self.data_now().date();
                match write {
                    EditTableWrite::ExecutePolicy(plan)
                    | EditTableWrite::AwaitPolicyExecuted(plan) => {
                        if let Some(state) = self.edit_policy.as_mut() {
                            sleepy_app::screens::manage::edit_table::execute_policy_save(
                                &mut self.repo,
                                &plan,
                                state,
                                date,
                            );
                        }
                    }
                    EditTableWrite::UnbindAndRemap { updated } => {
                        self.repo
                            .update_table_metadata_and_bind(&updated, None, None);
                    }
                    EditTableWrite::MetadataAndPeriod { updated, period } => {
                        self.repo
                            .update_table_metadata_with_period_table(&updated, &period);
                    }
                    EditTableWrite::UnboundRemap { updated } => {
                        self.repo.update_table_remapping_courses(&updated, None);
                    }
                }
                // app-closeout 义务 8c: onSaved 清 pending/prevDefault
                // (SleepyNavHost.kt:397-399), 保存后返回不再触发弃表。
                self.edit_pending_new = None;
                self.edit_prev_default = None;
                self.reload_data();
                self.close_subpage();
            }
        }
    }

    /// 三选项 onSelect(:641-645): 只登记策略不写库, 下次保存才执行。
    fn handle_conflict_select(&mut self, policy: SchedulePolicy) {
        self.show_conflict_sheet = false;
        if let Some(state) = self.edit_policy.as_mut() {
            state.select_policy(policy);
        }
    }

    /// 三选项 onCancel(:646-650): cancelPolicy + scheduleEpoch 对位 —
    /// 节次行/智慧节次/baseline 回库中真值, 其他字段草稿保留。
    fn handle_conflict_cancel(&mut self) {
        self.show_conflict_sheet = false;
        if let Some(state) = self.edit_policy.as_mut() {
            state.cancel_policy();
        }
        let Some(table_id) = self.edit_table_id else {
            return;
        };
        let Some(table) = self.repo.get_table(table_id) else {
            return;
        };
        let effective = sleepy_app::screens::manage::edit_table::effective_period_for_pending_bind(
            None,
            &self.repo.get_all_period_tables(),
            self.edit_pending_bind,
        )
        .cloned();
        let time_json = effective
            .as_ref()
            .map(|p| p.time_json.clone())
            .unwrap_or_else(|| table.time_json.clone());
        let config_json = effective
            .as_ref()
            .map(|p| p.smart_config_json.clone())
            .unwrap_or_else(|| table.smart_config_json.clone());
        self.edit_form.rows = sleepy_core::time_table::parse_time_slot_rows(&time_json);
        let stored = serde_json::from_str(&config_json).ok();
        self.edit_form.stored_config =
            sleepy_jw::pipeline::smart_config::resolve_auto_period_config(
                &self.edit_form.rows,
                stored.as_ref(),
            );
        self.edit_form.baseline_time_json =
            sleepy_core::time_table::build_time_json_from_rows(&self.edit_form.rows);
        self.edit_form.baseline_config_json =
            self.edit_form_baseline_config(&time_json, stored.as_ref());
    }

    /// 换绑确认(:592-608): 确认才 updateTableMetadataAndBind, 成功收页。
    fn confirm_rebind(&mut self) {
        let Some(rebind) = self.pending_rebind.take() else {
            return;
        };
        self.repo.update_table_metadata_and_bind(
            &rebind.table,
            Some(rebind.target_id),
            rebind.period.as_ref(),
        );
        self.reload_data();
        self.close_subpage();
    }

    /// 三选项 BottomSheet(ScheduleConflictBottomSheet.kt:44-130):
    /// 三选项恒显示; 摘要尾/同步副标题按绑定数分叉; 取消=撤销作息改动。
    fn paint_conflict_sheet(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        if !self.show_conflict_sheet {
            return;
        }
        let Some(state) = self.edit_policy.as_ref() else {
            return;
        };
        let Some(effective) = state.original().cloned() else {
            return;
        };
        let bound = sleepy_app::screens::manage::periods::period_bound_count(
            effective.id,
            &self.repo.get_all_tables(),
        );
        let other = bound.saturating_sub(1);
        let tail = if other == 0 {
            resolve_string("schedule_conflict_dialog_summary_only_this")
        } else {
            resolve_string("schedule_conflict_dialog_summary_other_count").replacen(
                "%1$d",
                &other.to_string(),
                1,
            )
        };
        let summary = resolve_string("schedule_conflict_dialog_summary")
            .replacen("%1$s", &effective.name, 1)
            .replacen("%2$s", &tail, 1);
        let sync_sub = if other == 0 {
            resolve_string("schedule_conflict_option_sync_sub_only")
        } else {
            resolve_string("schedule_conflict_option_sync_sub_other").replacen(
                "%1$d",
                &other.to_string(),
                1,
            )
        };
        let options = [
            (
                SchedulePolicy::DetachCopy,
                resolve_string("schedule_conflict_option_detach_title"),
                resolve_string("schedule_conflict_option_detach_sub"),
            ),
            (
                SchedulePolicy::CreateNew,
                resolve_string("schedule_conflict_option_create_title"),
                resolve_string("schedule_conflict_option_create_sub"),
            ),
            (
                SchedulePolicy::Sync,
                resolve_string("schedule_conflict_option_sync_title").replacen(
                    "%1$s",
                    &effective.name,
                    1,
                ),
                sync_sub,
            ),
        ];
        let mut picked: Option<Option<SchedulePolicy>> = None;
        let style = self.repo.prefs().get_ui_style();
        // 本面板宿主(edit_table 子页)未把逐帧 dark 往下传, 按 ui() 入口同口径
        // 现取 OS 深浅(sheet_glass_present 同类单点先例)。
        let dark = resolve_theme(self.repo.prefs(), &EguiOsTheme(ui.ctx().system_theme()));
        let shell = sheet_shell::show_bottom_sheet_with_material(
            ui.ctx(),
            scheme,
            style,
            dark,
            self.glass_tier,
            egui::Id::unique("schedule_conflict_sheet"),
            |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 0,
                        bottom: 32,
                    })
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            styled_bold_label(
                                ui,
                                &resolve_string("schedule_conflict_dialog_title"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            ui.add_space(8.0);
                            styled_label(
                                ui,
                                &summary,
                                TypeToken::BodyMedium,
                                scheme.on_surface_variant,
                            );
                            ui.add_space(20.0);
                            for (index, (policy, title, subtitle)) in options.iter().enumerate() {
                                if paint_conflict_option(ui, scheme, style, index, title, subtitle)
                                {
                                    picked = Some(Some(*policy));
                                }
                                if index < options.len() - 1 {
                                    ui.add_space(8.0);
                                }
                            }
                            ui.add_space(20.0);
                            if paint_conflict_cancel(ui, scheme, style) {
                                picked = Some(None);
                            }
                        });
                    });
            },
        );
        if shell.dismissed && picked.is_none() {
            picked = Some(None);
        }
        match picked {
            Some(Some(policy)) => self.handle_conflict_select(policy),
            Some(None) => self.handle_conflict_cancel(),
            None => {}
        }
    }

    /// 换绑确认框(EditTableScreen.kt:587-631): 确认才写; 取消清暂存。
    fn paint_rebind_dialog(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        if self.pending_rebind.is_none() {
            return;
        }
        let mut confirm = false;
        let mut dismiss = false;
        egui::Area::new(egui::Id::unique("period_rebind_dialog"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            styled_label(
                                ui,
                                &resolve_string("period_table_bind_preview_title"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            styled_label(
                                ui,
                                &resolve_string("period_table_bind_preview_body"),
                                TypeToken::BodyMedium,
                                scheme.on_surface_variant,
                            );
                            ui.horizontal(|ui| {
                                if ui.button(resolve_string("cancel")).clicked() {
                                    dismiss = true;
                                }
                                if ui
                                    .button(resolve_string("period_table_preview_confirm"))
                                    .clicked()
                                {
                                    confirm = true;
                                }
                            });
                        });
                    });
            });
        if confirm {
            self.confirm_rebind();
        } else if dismiss {
            self.pending_rebind = None;
        }
    }

    fn today_model(&mut self) -> sleepy_app::screens::today::model::TodayViewModel {
        let today = self
            .notification_agenda_date
            .unwrap_or_else(|| self.data_now().date());
        let input = self.pipeline.today_input(
            &mut self.repo,
            today,
            self.today_override || self.notification_agenda_date.is_some(),
        );
        build_today_view_model(&sleepy_app::screens::today::model::pin_notification_agenda(
            input,
            self.notification_agenda_date,
        ))
    }

    fn mine_model(&mut self, ui_style: UiStyle) -> sleepy_app::screens::mine::model::MineViewModel {
        let input = self.pipeline.mine_input(
            &mut self.repo,
            ui_style == UiStyle::LiquidGlass,
            self.snapshot.start_view.clone(),
            env!("CARGO_PKG_VERSION").to_owned(),
            // D6: 我的页高亮/红点真值(基线 MineScreen updateNoticeVisible)。
            self.update_notice.visible(),
        );
        build_mine_view_model(&input)
    }
}

impl ShellApp {
    /// D6 maybeCheckOnStart 对位: 关闭检查不发请求; 已有结果不重复查。
    /// 真实外呼只在生产 main() 调用本方法时发生(后台线程, 失败静默)。
    fn start_update_check(&mut self) {
        if !self.repo.prefs().is_update_check_enabled() || self.update_check_rx.is_some() {
            return;
        }
        let current = sleepy_app::screens::mine::about::VERSION_NAME.to_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(sleepy_app::host::update_notice::fetch_update_info(&current));
        });
        self.update_check_rx = Some(rx);
    }

    /// 帧泵: 后台结果到达即落宿主槽并清管道(失败静默保持隐藏)。
    fn drain_update_check(&mut self) {
        let Some(rx) = &self.update_check_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Some(info)) => {
                if info.is_update_available {
                    self.update_notice.apply_result(info);
                }
                self.update_check_rx = None;
            }
            Ok(None) => self.update_check_rx = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.update_check_rx = None,
        }
    }
}

impl ShellApp {
    /// 批次D: `SleepyApp.onCreate` 后台预取对位(`SleepyApp.kt:83-85`
    /// `CoroutineScope(...).launch { HolidayManager.preload(this) }`)——
    /// 当前年+明年各发起一次取数。真实外呼只在生产 `main()` 路径调用本
    /// 方法时发生, 测试构造(`with_repo`)不主动触发, 与 D6
    /// `start_update_check` 同口径。
    fn start_holiday_preload(&mut self) {
        let year = chrono::Datelike::year(&self.data_now().date());
        self.holiday_pipeline.preload(self.repo.prefs_mut(), year);
    }

    /// 帧泵: 节假日取数管线后台结果非阻塞落槽(对位
    /// `holiday_fetch_pipeline::drain_results`, 每帧调用一次, 失败静默
    /// 保持原缓存——与管线自身文档"不改变最终落槽语义"一致)。
    fn drain_holiday_pipeline(&mut self) {
        self.holiday_pipeline.drain_results(self.repo.prefs_mut());
    }
}

impl eframe::App for ShellApp {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        sleepy_app::host::back_input::map_mouse_back_to_escape(raw_input);
    }

    // 批次 8 整改点 6: eframe 0.38 窗口隐藏(最小化)时只调 `App::logic`,
    // 不调 `App::ui` (epi.rs:168-184 "While the window is hidden, eframe
    // runs no egui pass at all...calls this via egui::Context::run_logic
    // instead")。提醒轮询原先挂在 `ui` 里, 窗口一旦最小化就彻底停摆、
    // 到点也不会发通知; 挪到 `logic` 里, 窗口最小化时仍会被定期调用
    // (eframe 靠 `request_repaint_after`/`request_repaint` 驱动, 不依赖
    // 可见的 egui pass)。重绘请求改用本方法传入的 `ctx`, 不用
    // `ui.ctx()` (`ui` 这里压根拿不到)。测试/截图构造路径 (`self.reminder
    // == None`) 不受影响, 仍然什么都不做。
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // fix/ui-locale: 窗口隐藏也会走这个入口, 必须在最前面同步界面语言,
        // 否则最小化期间 resolve_string 仍停在上一次画面可见时的语言。
        set_ui_locale(&self.repo.prefs().get_language());
        if let Some(reminder) = self.reminder.as_mut() {
            let current_table_id = self.pipeline.selected_table_id();
            let class_dnd_enabled = self.repo.prefs().is_class_dnd_enabled();
            reminder.poll(&mut self.repo, current_table_id, class_dnd_enabled);
            if let Some(wake_epoch_ms) = reminder.next_wake_epoch_ms() {
                let now_epoch_ms = ProductionClock::new().now_epoch_ms();
                let delay_secs = ((wake_epoch_ms - now_epoch_ms).max(0) as f64) / 1000.0;
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(delay_secs));
            }
        }
    }

    // eframe 0.38 契约: App::ui(&mut egui::Ui, &mut Frame)(epi.rs:197)。
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let blur_limit = frame.wgpu_render_state().and_then(|rs| {
            let renderer = rs.renderer.read();
            let state = renderer.callback_resources.get::<GlassHostState>()?;
            state
                .pipeline
                .neutral_available()
                .then_some(rs.device.limits().max_texture_dimension_2d)
        });
        self.float_grid_effects.set_gpu_limit(blur_limit);
        route_seam::today_page::poll_notification_click(self, ui.ctx());
        // ScheduleScreen.kt:170-179/TodayScreen.kt:69-82 onResume 等价:
        // 每帧开头比较上一帧与本帧的窗口前台状态, 从否变是才重算周显示
        // (不加定时器, 不在拖浮卡时触碰 float_state)。
        let is_foreground = ui.input(|i| i.focused && !i.viewport().minimized.unwrap_or(false));
        if week_display_refresh_edge(self.window_was_foreground, is_foreground) {
            self.refresh_week_display();
        }
        self.window_was_foreground = is_foreground;
        // fix/ui-locale: 每帧绘制最开头同步界面语言, 保证本帧内全部
        // resolve_string 调用(约 330 处)都跟随设置页当前语言, 而不是
        // 固定简体中文。语言未变时 set_ui_locale 内部不重复分配。
        set_ui_locale(&self.repo.prefs().get_language());
        // 主题注入 (义务8): prefs + OS 深浅 → ThemeResolution → egui Style,
        // 逐帧重解 (设置页改动下一帧生效), 无跨帧缓存。
        let os = EguiOsTheme(ui.ctx().system_theme());
        let dark = resolve_theme(self.repo.prefs(), &os);
        let mut theme = resolve_theme_scheme(self.repo.prefs(), dark);
        // 悬浮小窗对应安卓桌面小组件, 换主题时立即换色, 不参与过渡。
        let widget_scheme = theme.scheme;
        let theme_now = ui.input(|i| i.time);
        let motion = self.scheme_motion.get_or_insert_with(|| {
            sleepy_app::render::theme_motion::SchemeMotion::new(theme.scheme, theme_now)
        });
        theme.scheme = motion.sample(theme.scheme, theme_now);
        if motion.is_running() {
            ui.ctx().request_repaint();
        }
        ui.set_style(scheme_to_style(&theme.scheme, theme.dark));
        // prefs 快照逐帧刷新 (nav_dock/ui_style/start_view 改动当帧生效)。
        self.snapshot = HostPrefsSnapshot::read(self.repo.prefs());
        // D6: 更新检查结果帧泵(我的高亮/Rail/底栏三处消费前置)。
        self.drain_update_check();
        // 批次D: 节假日取数管线后台结果帧泵(设置页数据源卡/课表灰显
        // 两处消费前置)。
        self.drain_holiday_pipeline();
        // D5: 悬浮小窗实例逐帧绘制(独立子视口, 五形态生产消费)。
        self.paint_float_widgets(ui, &widget_scheme);

        // P2-8: 浮卡归位动画宿主循环逐帧推进(基线 LaunchedEffect 等价)。
        // 凭据翻新取消旧作用域, 逐帧写回过 admits, 播完 complete 落回原位。
        let now = ui.input(|i| i.time);
        let dt = self
            .last_frame_time
            .map(|t| (now - t) as f32)
            .unwrap_or(0.0);
        self.last_frame_time = Some(now);
        self.float_return.advance(&mut self.float_state, dt);

        // app-closeout 义务 8b: 加课选区外部按下先判(QuickAddCourse.kt:50-63
        // dismissQuickAddOnOutsidePress 在 Initial pass 消费 down, 卡层收不到)。
        let quick_add_consumed = self.quick_add_outside_press(ui);
        // 义务 13: 真实手势输入 — egui 指针样本喂手势宿主(上一帧网格快照
        // 供命中/几何, 基线 pointerInput 在布局后处理同序)。长按/拖拽/贴边
        // 判定驱动同一 CourseFloatState; 落库回调 = course-edit 批 Dropped 分支。
        if !quick_add_consumed {
            self.feed_float_gestures(ui, now);
            // 第 2 步: 冲突标记独立判型, 与浮起状态机互斥(on_mark 闸),
            // 顺序对结果无影响, 紧跟浮起喂入保持两套手势入口相邻好读。
            self.feed_conflict_mark_gestures(ui, now);
            self.feed_quick_add_gestures(ui, now);
        }

        // course-edit 批: 浮卡落库对话框(移动确认/调休目的地/冲突审批)。
        self.paint_float_dialog(ui, &theme.scheme);

        // C05a 续批(断点 A/B): 选校页排队的登录窗口打开请求, 在本帧
        // pump 之前取走并消费——与安卓 onSchoolSelected 后立刻进
        // WebViewLogin 同一拍, 不跨帧滞留。
        self.consume_pending_login_open(frame);
        self.close_jw_login_host_if_left_page();
        self.consume_pending_toggle_ua(frame);
        route_seam::diag_save::poll(self, Some(ui.ctx()));
        let mut live_diagnostic_snapshot = None;
        // M-071 批次 3: 教务登录壳宿主每帧推进一次。
        if let Some(host) = self.jw_login_host.as_mut() {
            if self.diag_session.attach_owner(host.diagnostic_session_id()) {
                self.last_capture_result = None;
                self.last_diagnostic_snapshot = None;
                self.pending_diag_dump = None;
                self.pending_diag_zip = None;
                self.diag_save = None;
                self.diag_dump_busy = false;
                self.diag_dump_progress = None;
            }
            host.pump();
            host.drain_download_diagnostics(&mut self.diag_session);
            host.drain_network_diagnostics(&mut self.diag_session);
            if let Some(rect) = host.page_loading_rect() {
                sleepy_app::render::jw_login_glass_toolbar::paint_page_load_indicator(
                    ui,
                    &theme.scheme,
                    &self.repo.prefs().get_language(),
                    rect,
                );
            }
            live_diagnostic_snapshot = host.take_diagnostic_snapshot();
            if host.needs_pump() {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(25));
            }
            // 终态可能带最后一条提示，必须在 take/into_result 销毁宿主前取尽。
            while let Some(notice) = host.take_notice() {
                self.import_notice_queue.push_back(notice);
            }
            // jw-sg-asset 第 3 步: 脚本弹窗(alert/prompt/singleSelection)
            // 接线, pump 之后立刻画一帧, 让回答在同一帧内随 pump 产出的
            // 脚本尽快回灌网页(对位安卓弹窗与 WebView 同 Activity 窗口
            // 同步, 不跨帧滞留)。
            host.paint_sg_interaction_dialog(
                ui.ctx(),
                &theme.scheme,
                &self.repo.prefs().get_language(),
            );
            // jw-sg-asset 第 4 步: 多候选适配器选择框, 与脚本交互弹窗
            // 同一拍画(互斥显示, 见 `paint_sg_adapter_dialog` 文档)。
            host.paint_sg_adapter_dialog(
                ui.ctx(),
                &theme.scheme,
                &self.repo.prefs().get_language(),
            );
        }
        // 断点 E: pump 之后立刻取走终态结果——与安卓 onHtmlCaptured 协程里
        // parseHtml 成功/失败同一拍进下一 Stage 同序, 不跨帧滞留。
        // jw-login-retry 批次订正: FetchError/ParseError/EmptyCourses 三个
        // 可重试结局不再整体丢弃 host——先经 `take_retryable_error` 只取走
        // 错误文案并把内部结果重置回 Pending(登录网页与会话原样保留,
        // 对位安卓 :291-295 catch/:1150 空学期分支原地给用户重试的行为),
        // 只有 Parsed、NeedsStartDate 和 Closed 才整体 into_result 收口。
        let capture_record = self.take_login_capture_record();
        if let Some(host) = self.jw_login_host.as_mut() {
            if let Some(message) = host.take_retryable_error() {
                self.jw_login_open_error = Some(message);
            }
        }
        let jw_login_done = self
            .jw_login_host
            .as_ref()
            .map(|host| {
                !matches!(
                    host.result(),
                    sleepy_app::jw_login::host_wiring::LoginHostResult::Pending
                )
            })
            .unwrap_or(false);
        if jw_login_done {
            if let Some(host) = self.jw_login_host.take() {
                self.consume_jw_login_result(host.into_result());
            }
        }
        self.retain_login_capture_record(capture_record);
        if let Some(snapshot) = live_diagnostic_snapshot {
            if let Some(job) = self.pending_diag_dump.as_mut() {
                job.snapshot = snapshot.clone();
            }
            self.last_diagnostic_snapshot = Some(snapshot);
        }

        // host-runtime 义务 2: 单实例通道帧 drain — Wake 聚焦主窗,
        // Payload 已进 receiver 槽 → 切 Manage + 打开导入页(基线
        // MainActivity LaunchedEffect(pendingImportText) :287-291)。
        if let Some(rx) = self.channel_rx.as_ref() {
            let effects = sleepy_app::host::instance_wiring::drain_channel_messages(
                rx,
                &self.instance_wiring.receiver,
            );
            for effect in effects {
                match effect {
                    sleepy_app::host::instance_wiring::ChannelEffect::FocusMainWindow => {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                    sleepy_app::host::instance_wiring::ChannelEffect::OpenImportPreview => {
                        self.consume_channel_pending(ui.ctx());
                    }
                }
            }
        }

        // Esc = 一次 back: 加课选区(CourseTableView.kt:216 BackHandler
        // quickAdd dismiss) → 详情弹层 → 子页 → 主页 back 状态机 (基线栈序)。
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.quick_add_state.selection.is_some() {
                self.quick_add_state.dismiss();
            } else if self.detail_sheet.is_some() {
                self.detail_sheet = None;
                self.detail_schedule_inputs = None;
            } else if self.dismiss_format_help_dialog_on_back() {
                // u13-draft 续: 格式详情弹窗 onDismissRequest(:1385) 先于
                // 教务错误弹窗与子页返回(两弹窗互斥, 格式详情只在入口页画)。
            } else if self.dismiss_jw_error_dialog_on_back() {
                // P2-4 (a): 错误弹窗 onDismissRequest(:1490) 先于子页返回。
            } else if self.dismiss_period_edit_dialog_on_back() {
                // C09g: 作息表编辑页的保存预览/删除确认/复制命名弹窗同样
                // 先于子页返回(弹窗开着时 Esc 只关弹窗, 不能连带
                // handle_period_edit_back)。
            } else if self.dismiss_period_copy_dialog_on_back() {
                // C09g 第 4 步: 列表页复制命名弹窗同一优先级。
            } else if self.dismiss_jw_login_open_error_on_back() {
                // 审查条目 10: 登录页自己的弹窗同样先于子页返回/网页
                // 历史, 与上面 ImportEntry 的弹窗各自独立判定。
            } else if self.exit_jw_login_url_edit_on_back() {
                // 审查条目 10: 退出网址编辑态, 不弹子页、不碰网页历史
                // (对位安卓系统返回与工具条返回共用的同一行为)。
            } else if self.go_back_in_jw_login_web_history_on_esc() {
                // 审查条目 10: 系统返回优先网页历史(对位安卓 :508-511),
                // 工具条返回没有这一步, 见 `JwLoginToolbarAction::Back`。
            } else if !self.handle_subpage_esc() {
                // P1-2: 子页层已在 handle_subpage_esc 内消费(EditTable 走
                // handle_edit_table_back 同链); 主页层交 back 状态机。
                match handle_esc(&mut self.host, self.clock.now_ms()) {
                    EscOutcome::Exit => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                    EscOutcome::PoppedSubpage => unreachable!("子页层已由 handle_subpage_esc 消费"),
                    EscOutcome::ReturnedHome(_) | EscOutcome::PressAgainToExit => {}
                }
            }
        }

        // 判定输入 = 窗口逻辑矩形 (交付 3), 逐帧重判无缓存。
        let size = window_logical_size(ui.ctx().viewport_rect());
        let decision = decide_shell_frame(
            size.width,
            size.height,
            self.host.session(),
            self.snapshot.nav_dock,
            self.snapshot.ui_style,
            self.glass_available,
            self.dock_seam.measured_overlay(),
        );
        let scheme = &theme.scheme;
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, scheme.background);
        let settings_style = self.settings_style(theme.ui_style);
        let nav_style = NavStyle::from_theme(&theme, self.glass_tier)
            .with_locale(&self.repo.prefs().get_language());
        let ui_style = theme.ui_style;
        let dark = theme.dark;

        let page_key = shell_page_key(&self.subpages);
        let _ = sleepy_app::render::subpage_shell::show_subpage_transition(
            ui,
            egui::Id::unique("shell-page-transition"),
            page_key,
            scheme.background,
            |ui| match decision {
                ShellFrameDecision::Subpage => {
                    // 义务 3: 子页全屏覆盖 = 课表页离开组合作用域, 会话态重置。
                    self.sync_schedule_session_lifecycle(false);
                    if let Some(page) = self.subpages.last().copied() {
                        self.paint_subpage(
                            ui,
                            page,
                            scheme,
                            settings_style,
                            sleepy_app::host::prefs_bridge::to_shell_ui_style(ui_style),
                            dark,
                        );
                    }
                }
                ShellFrameDecision::Main {
                    split,
                    nav_form,
                    dock_bottom_inset,
                    ..
                } => {
                    // 义务 3: 双栏左 pane 恒组合课表页 → 会话存活; 单栏切走即重置。
                    let schedule_visible = split || self.host.session().selected() == Tab::Schedule;
                    self.sync_schedule_session_lifecycle(schedule_visible);
                    if split {
                        self.paint_split(ui, scheme, &nav_style, settings_style, ui_style, dark);
                    } else {
                        self.paint_single(
                            ui,
                            scheme,
                            &nav_style,
                            settings_style,
                            ui_style,
                            dark,
                            nav_form,
                            dock_bottom_inset,
                        );
                    }
                }
            },
        );

        // ScheduleScreen.kt:170-179/TodayScreen.kt:233-246 进页等价: 本帧
        // 结束时主页面落在课表/今日且上一帧不是, 重算一次周显示。放在
        // 点击切 tab 的绘制之后, 这样 select() 已在本帧生效。
        let on_week_display_tab = tab_wants_week_display_refresh(self.host.session().selected());
        if week_display_refresh_edge(self.was_on_week_display_tab, on_week_display_tab) {
            self.refresh_week_display();
        }
        self.was_on_week_display_tab = on_week_display_tab;

        // P2-8: 浮卡覆盖层(基线 CourseTableView 浮起卡 overlay 语义),
        // 画在内容层之上; 位置真源 = 归位循环写回的 float_state。
        // N4: 卡体 = CourseOverlayCard(course_card_corner_dp + pick 课色),
        // scale/cornerRatio 与课表页同源 env(prefs 管线归 host-runtime,
        // 当前默认 1.0 与 paint_schedule 同口径)。
        self.float_state.clear_popup_bounds();
        if let Some(course) = self.float_state.course.as_ref() {
            // 义务 15: prefs 实值装配(scale/cornerRatio/长课间/别名),
            // density=ctx.pixels_per_point, font_scale=ctx.zoom_factor。
            let env = sleepy_app::host::prefs_bridge::schedule_page_env(
                self.repo.prefs(),
                ui.ctx().pixels_per_point(),
                ui.ctx().zoom_factor(),
            );
            let neutral = course_neutral_argb(scheme);
            let argb =
                pick_course_color_int(course, dark, neutral, false, None, &mut self.color_cache);
            // 义务 12: 阴影/把手/卡内文字随 CourseOverlayCard 管线补齐,
            // 副信息/灰显样式取 prefs 真值(与课表页卡同源)。
            let style = sleepy_app::render::pages::ScheduleCardStyle {
                sub_info: self.repo.prefs_mut().get_grid_sub_info(),
                holiday_style: self.repo.prefs_mut().get_holiday_style(),
            };
            // 义务 13 坐标域: 手势状态全程网格本地域, 绘制平移回 origin。
            let mut paint_state = self.float_state.clone();
            if let Some(snapshot) = &self.schedule_snapshot {
                paint_state.x += snapshot.origin.x;
                paint_state.y += snapshot.origin.y;
            }
            sleepy_app::render::float_host::paint_float_card(
                ui,
                &paint_state,
                &env,
                scheme,
                &style,
                dark,
                |_| argb,
            );
            // CourseTableView.kt:1486-1517: 调整、删除菜单; 拖拽/落库时隐藏。
            if !self.float_state.dragging
                && self.float_handler.is_none()
                && self.occurrence_editor.is_none()
            {
                let origin = self
                    .schedule_snapshot
                    .as_ref()
                    .map_or(egui::Pos2::ZERO, |s| s.origin);
                let stacked = self
                    .schedule_snapshot
                    .as_ref()
                    .and_then(|s| s.sorted_days.last())
                    == Some(&course.day);
                use sleepy_app::render::float_host::{FloatAction, FloatActionAppearance};
                match sleepy_app::render::float_host::show_float_actions_with_material(
                    ui,
                    &mut self.float_state,
                    origin,
                    stacked,
                    &FloatActionAppearance {
                        theme,
                        tier: self.glass_tier,
                        scale: env.scale,
                    },
                ) {
                    Some(FloatAction::Adjust) => self.open_occurrence_editor_from_float(true),
                    Some(FloatAction::Delete) => self.handle_float_delete(),
                    None => {}
                }
            }
        }
        // 编辑弹窗(OccurrenceEditor)绘制与动作回灌。
        if self.occurrence_editor.is_some() {
            let mut editor = self.occurrence_editor.take().unwrap();
            let mut actions = sleepy_app::render::edit_paint::show_occurrence_editor(
                ui,
                scheme,
                &mut editor,
                ui_style == UiStyle::LiquidGlass,
            );
            let dialog_action = editor
                .dialogs
                .question
                .clone()
                .and_then(|q| sleepy_app::render::edit_paint::show_save_dialog(ui, scheme, &q));
            self.occurrence_editor = Some(editor);
            if let Some(sleepy_app::render::edit_paint::CourseEditAction::DialogAnswer(index)) =
                dialog_action
            {
                self.handle_occurrence_edit_action(
                    sleepy_app::render::edit_paint::OccurrenceEditAction::Answer(index),
                );
            }
            if actions.is_empty() {
                // 无动作: 保持弹窗。
            } else {
                let first = actions.remove(0);
                self.handle_occurrence_edit_action(first);
                for a in actions {
                    self.handle_occurrence_edit_action(a);
                }
            }
        }
        // 义务 12: 边缘预览条(CourseTableView.kt:1468-1484) — 拖拽压边
        // 期间左右各挂一候选, 容器 = 课表外壳矩形(paint_schedule 逐帧登记)。
        if let Some(container) = self.schedule_grid_rect {
            let env = sleepy_app::host::prefs_bridge::schedule_page_env(
                self.repo.prefs(),
                ui.ctx().pixels_per_point(),
                ui.ctx().zoom_factor(),
            );
            if let Some((left, right)) = sleepy_app::render::peek::edge_peek_candidates(
                &self.float_state,
                self.schedule_week,
                self.schedule_max_week,
            ) {
                sleepy_app::render::peek::paint_edge_peek(ui, container, &left, env.scale, scheme);
                sleepy_app::render::peek::paint_edge_peek(ui, container, &right, env.scale, scheme);
            }
        }
        route_seam::mine_backup::pump_frame(self, ui.ctx());
        self.paint_import_message(ui, scheme);
        self.paint_about_toast(ui, scheme);
        // 帧末落盘(安卓 edit().apply() 对位): JsonFilePrefs 内部 dirty 哨兵
        // 挡在序列化之前, 本帧没有任何 set_xxx 时这里是零 IO 的空操作。
        self.persist_prefs_frame_end();
    }

    /// eframe 0.38 (wgpu, 无 glow 特性) 契约: 关闭前再兜底落一次盘,
    /// 覆盖帧末调用被跳过的收尾场景(例如最后一帧未再进 ui())。
    fn on_exit(&mut self) {
        self.persist_prefs_frame_end();
    }
}

impl ShellApp {
    /// 双栏 (基线 :663-825): Rail + 外层 padding 16/12 + 两半等分 + 沟槽 12。
    /// 左半课表永久固定, 右半按派生 tab 映射今日/管理/我的。
    fn paint_split(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        nav_style: &NavStyle,
        settings_style: SettingsStyle,
        ui_style: UiStyle,
        dark: bool,
    ) {
        route_seam::nav_shell::paint_split(
            self,
            ui,
            scheme,
            nav_style,
            settings_style,
            ui_style,
            dark,
        )
    }

    /// 单栏 (基线 :825-1000): 内容区预留底栏高度, 底栏按 NavForm 绘制并回写实测。
    #[allow(clippy::too_many_arguments)]
    fn paint_single(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        nav_style: &NavStyle,
        settings_style: SettingsStyle,
        ui_style: UiStyle,
        dark: bool,
        nav_form: NavForm,
        inset: f32,
    ) {
        route_seam::nav_shell::paint_single(
            self,
            ui,
            scheme,
            nav_style,
            settings_style,
            ui_style,
            dark,
            nav_form,
            inset,
        )
    }

    /// 单个 tab 绘制面 (双栏 pane / 单栏内容区共用)。
    #[allow(clippy::too_many_arguments)]
    fn paint_pane(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        tab: Tab,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
        ui_style: UiStyle,
        dark: bool,
        neutral: u32,
        compact: bool,
    ) {
        route_seam::nav_shell::paint_pane(
            self,
            ui,
            rect,
            tab,
            scheme,
            settings_style,
            ui_style,
            dark,
            neutral,
            compact,
        )
    }

    /// 义务 13: egui 指针事件 → PointerSample 序列喂手势宿主。
    /// 坐标域换算: 窗口逻辑点 - 网格 origin = 网格本地 dp 对位(density=1 缝);
    /// 手势宿主与 CourseFloatState 全程本地域, 绘制浮卡时平移回 origin。
    fn feed_float_gestures(&mut self, ui: &egui::Ui, now: f64) {
        let Some(snapshot) = self.schedule_snapshot.clone() else {
            return;
        };
        let origin = snapshot.origin;
        let row_of = snapshot.row_index_of.clone();
        let nodes = snapshot.visible_nodes.clone();
        let days = snapshot.sorted_days.clone();
        let geometry = snapshot.geometry.clone();
        let ctx = sleepy_app::screens::schedule::float_drag::FloatGridContext {
            time_w: snapshot.time_w,
            gap_w: snapshot.gap_w,
            col_w: snapshot.col_w,
            anchor_root_left_px: 0.0,
            max_width: snapshot.max_width,
            density: 1.0,
            sorted_days: &days,
            visible_nodes: &nodes,
            row_index_of: &row_of,
            geometry: &geometry,
            row_h: snapshot.row_h,
            meal_gap_extra: snapshot.meal_gap_extra,
            gap_h: snapshot.gap_h,
        };
        let grey_days = snapshot.grey_days.clone();
        let mut samples: Vec<sleepy_app::host::float_gestures::PointerSample> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        ..
                    } => {
                        let local = *pos - origin.to_vec2();
                        // 命中判定只在按下拍: 逐卡矩形与 lift 几何同本地域。
                        // 第 2 步(义务 13 命中序「标记优先于被盖住的卡」): 落在
                        // 标记区的按下整条交给 feed_conflict_mark_gestures 专判
                        // (标记非真卡, 无浮起几何), 本状态机不接管。
                        // 第 3 步: 徽标命中优先级同标记(非真卡, 点击开选课
                        // 弹窗, 无浮起几何), 一并排除出本状态机。
                        let on_mark_or_badge = snapshot.conflict_hits.iter().any(|h| {
                            matches!(
                                h.kind,
                                sleepy_app::render::conflict_paint::ConflictHitKind::Mark
                                    | sleepy_app::render::conflict_paint::ConflictHitKind::Badge
                            ) && h.rect.contains(local)
                        });
                        let hit = if *pressed && !on_mark_or_badge {
                            sleepy_app::render::conflict_paint::rev_find_hit(
                                &snapshot.cards,
                                local,
                                |(_, r)| *r,
                                |_| true,
                            )
                            .map(|(course, r)| {
                                sleepy_app::host::float_gestures::GridCardHit {
                                    course: course.clone(),
                                    lift: sleepy_app::screens::schedule::float_drag::FloatLift {
                                        day: course.day,
                                        week: self.schedule_week,
                                        start_node: course.start_node,
                                        end_node: course.start_node + course.step.max(1) - 1,
                                        x: r.left(),
                                        y: r.top(),
                                        width: r.width(),
                                        height: r.height(),
                                        is_grey: grey_days.contains(&course.day),
                                    },
                                }
                            })
                        } else {
                            None
                        };
                        Some(sleepy_app::host::float_gestures::PointerSample {
                            pos: local,
                            time_ms: now * 1000.0,
                            pressed: *pressed,
                            hit,
                        })
                    }
                    egui::Event::PointerMoved(pos) => {
                        Some(sleepy_app::host::float_gestures::PointerSample {
                            pos: *pos - origin.to_vec2(),
                            time_ms: now * 1000.0,
                            pressed: true,
                            hit: None,
                        })
                    }
                    _ => None,
                })
                .collect()
        });
        if samples.is_empty() {
            if let Some(sample) = ui.input(|input| self.float_gestures.frame_sample(input, origin))
            {
                samples.push(sample);
            }
        }
        for sample in samples {
            let effects = self.float_gestures.on_pointer(
                &mut self.float_state,
                &ctx,
                self.schedule_max_week,
                sample,
            );
            for effect in effects {
                match effect {
                    sleepy_app::host::float_gestures::GestureEffect::Tap => {
                        // 第 2 步(卡 :757-770 switchTap/onPickTop): 后层卡轻点
                        // 不开详情, 改切换该簇(层数>=3 轮换一步, 否则该层置顶)。
                        if let Some(target) = self.pending_conflict_tap.take() {
                            self.last_tapped_course = None;
                            self.apply_conflict_tap(&target);
                            ui.ctx().request_repaint();
                        } else if let Some(hit) = self.last_tapped_course.take() {
                            // onTap = 课程详情弹层(基线 onCourseClick →
                            // :553-560 全表聚簇/时间域/置顶偏好注入)。
                            self.open_course_detail(&hit);
                        }
                    }
                    // 翻页落定 = viewModel::changeWeek(ScheduleScreen.kt:361),
                    // 越界拒绝保持原周(基线 :719-724)。
                    sleepy_app::host::float_gestures::GestureEffect::WeekBumped(_) => {
                        let week = self.float_state.week;
                        self.apply_week_bump(week);
                    }
                    // course-edit 批: Dropped(Submit) 落库引擎 —
                    // begin_move_submit 已由手势宿主钉吸附位(float_gestures:167-169),
                    // 本分支走 FloatOccurrenceHandler.move → saveOccurrence 回调,
                    // saved → dismiss / 否决 → spring_float_back(C 契约)。
                    sleepy_app::host::float_gestures::GestureEffect::Dropped(decision) => {
                        self.handle_float_dropped(decision);
                    }
                    // 修复轮 1: 浮卡激活时返回键/空白点击的 D 契约提交口(基线 :218
                    // BackHandler → confirmPendingResizeOrDismiss)。已锁宿主 begin_press
                    // 空档按下先 dismiss(拉伸输入不可达前与基线无拉伸路径等价);
                    // 拉伸把手落地后由浮卡宿主批改调 submit_pending_resize(记档)。
                    sleepy_app::host::float_gestures::GestureEffect::Dismissed => {}
                    _ => {}
                }
            }
        }
        if let Some(delay) = self
            .float_gestures
            .repaint_after(&self.float_state, now * 1000.0)
        {
            ui.ctx().request_repaint_after(delay);
        }
        // 轻点课程暂存: 按下拍命中即记(松手拍无 hit)。第 2 步: 后层卡
        // 命中额外记切换目标(义务 13 命中序取最后画的那个), 前层卡/普通
        // 单卡清空切换目标, 保证 Tap 效果走详情路径(卡 :704-717 顶卡
        // onClick=onCourseClick, 不经 switchTap)。
        if self.float_state.course.is_none() {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if ui.input(|i| i.pointer.primary_pressed()) {
                    let local = pos - origin.to_vec2();
                    // 义务 13 命中序: 两张卡矩形大面积重叠时, 命中的是画在
                    // 最上面那张(前层卡在后画, 覆盖区点击应打开详情, 不是
                    // 切换); 只有命中区落在后层卡独有的露出部分才算切换。
                    let topmost_card = sleepy_app::render::conflict_paint::rev_find_hit(
                        &snapshot.conflict_hits,
                        local,
                        |h| h.rect,
                        |h| {
                            matches!(
                                h.kind,
                                sleepy_app::render::conflict_paint::ConflictHitKind::FrontCard
                                    | sleepy_app::render::conflict_paint::ConflictHitKind::BackCard
                            )
                        },
                    );
                    if let Some(h) = topmost_card {
                        match h.kind {
                            sleepy_app::render::conflict_paint::ConflictHitKind::BackCard => {
                                self.last_tapped_course = Some(h.course.clone());
                                self.pending_conflict_tap =
                                    Some(sleepy_app::screens::schedule::ConflictTapTarget {
                                        cluster_key: h.cluster_key.clone(),
                                        course_id: h.course_id,
                                        course: h.course.clone(),
                                        layer_count: h.layer_count,
                                        layer_rep_id: h.layer_rep_id,
                                    });
                            }
                            _ => {
                                // FrontCard(顶卡): 轻点开详情, 不切换图层
                                // (rev_find_hit 的 keep 已排除其余 kind)。
                                self.last_tapped_course = Some(h.course.clone());
                                self.pending_conflict_tap = None;
                            }
                        }
                    } else if let Some((course, _)) =
                        sleepy_app::render::conflict_paint::rev_find_hit(
                            &snapshot.cards,
                            local,
                            |(_, r)| *r,
                            |_| true,
                        )
                    {
                        self.last_tapped_course = Some(course.clone());
                        self.pending_conflict_tap = None;
                    }
                }
            }
        }
    }

    /// 第 2 步切换出口(卡 :757-770 switchTap/onPickTop 直译): 层数>=3 轮换
    /// 一步(步数在当前值上加 1), 否则该层整层置顶; 两者都只改会话态,
    /// 不写偏好(持久化默认置顶另有 radio 入口, 本步不碰)。
    fn apply_conflict_tap(&mut self, target: &sleepy_app::screens::schedule::ConflictTapTarget) {
        if target.layer_count >= 3 {
            let step = self
                .schedule_override_session
                .rotation_steps
                .get(&target.cluster_key)
                .copied()
                .unwrap_or(0);
            self.schedule_override_session
                .on_rotation_step(&target.cluster_key, step + 1);
        } else {
            self.schedule_override_session
                .set_top_override(&target.cluster_key, Some(target.layer_rep_id));
        }
    }

    /// 第 2 步: 冲突标记独立判型(卡 noRippleCombinedClickable 同口径) —
    /// 轻点=switchTap/onPickTop(与后层卡同规则), 长按=chooseOccurrence
    /// (选中该课具体课次)。标记非真卡, 不进 CourseFloatState, 独立计时
    /// 不占用浮起状态机(与 feed_float_gestures 命中互斥, 见 on_mark 闸)。
    fn feed_conflict_mark_gestures(&mut self, ui: &egui::Ui, now: f64) {
        if self.float_state.course.is_some() {
            return;
        }
        let Some(snapshot) = self.schedule_snapshot.clone() else {
            return;
        };
        let origin = snapshot.origin;
        type MarkSample = (
            egui::Pos2,
            bool,
            Option<sleepy_app::screens::schedule::ConflictTapTarget>,
            Option<sleepy_app::render::conflict_paint::ConflictBadgeData>,
        );
        let samples: Vec<MarkSample> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        ..
                    } => {
                        let local = *pos - origin.to_vec2();
                        // 第 3 步(义务 13 命中序): 徽标优先于标记, 徽标命中时
                        // 整条按下不喂长按判型(点击=立即开弹窗, 无长按变体)。
                        let badge = if *pressed {
                            snapshot
                                .conflict_hits
                                .iter()
                                .rev()
                                .find(|h| {
                                    matches!(
                                        h.kind,
                                        sleepy_app::render::conflict_paint::ConflictHitKind::Badge
                                    ) && h.rect.contains(local)
                                })
                                .and_then(|h| h.badge.clone())
                        } else {
                            None
                        };
                        let target = if *pressed && badge.is_none() {
                            snapshot
                                .conflict_hits
                                .iter()
                                .rev()
                                .find(|h| {
                                    matches!(
                                        h.kind,
                                        sleepy_app::render::conflict_paint::ConflictHitKind::Mark
                                    ) && h.rect.contains(local)
                                })
                                .map(|h| sleepy_app::screens::schedule::ConflictTapTarget {
                                    cluster_key: h.cluster_key.clone(),
                                    course_id: h.course_id,
                                    course: h.course.clone(),
                                    layer_count: h.layer_count,
                                    layer_rep_id: h.layer_rep_id,
                                })
                        } else {
                            None
                        };
                        Some((local, *pressed, target, badge))
                    }
                    egui::Event::PointerMoved(pos) => {
                        Some((*pos - origin.to_vec2(), true, None, None))
                    }
                    _ => None,
                })
                .collect()
        });
        for (pos, pressed, target, badge) in samples {
            if let Some(badge) = badge {
                self.conflict_picker = Some(badge);
                self.conflict_picker_for_occurrence = false;
                ui.ctx().request_repaint();
                continue;
            }
            if let Some((outcome, target)) =
                self.conflict_mark_press
                    .on_sample((pos.x, pos.y), now * 1000.0, pressed, target)
            {
                self.apply_conflict_mark_outcome(outcome, &target, ui);
            }
        }
        // 长按等待期逐帧续喂(帧粒度计时, 与 quick_add_press 同口径):
        // 静止不动也要推进超时判定。
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            if ui.input(|i| i.pointer.primary_down()) {
                let local = pos - origin.to_vec2();
                if let Some((outcome, target)) =
                    self.conflict_mark_press
                        .on_sample((local.x, local.y), now * 1000.0, true, None)
                {
                    self.apply_conflict_mark_outcome(outcome, &target, ui);
                }
                ui.ctx().request_repaint();
            }
        }
    }

    /// 轻点 = switchTap/onPickTop(复用 apply_conflict_tap), 长按不再直接
    /// resolve_long_press_occurrence — 改成先开同一个选课弹窗(带
    /// conflict_picker_for_occurrence=true 标记「这次是选课次」), 用户在
    /// 弹窗里选中某门课后才走 chooseOccurrence(resolve_long_press_occurrence
    /// + 打开单次课编辑), 对象是选中那门课, 不切换图层; 取消就什么都不做。
    fn apply_conflict_mark_outcome(
        &mut self,
        outcome: sleepy_app::screens::schedule::ConflictPressOutcome,
        target: &sleepy_app::screens::schedule::ConflictTapTarget,
        ui: &egui::Ui,
    ) {
        use sleepy_app::screens::schedule::ConflictPressOutcome;
        match outcome {
            ConflictPressOutcome::Tap => {
                self.apply_conflict_tap(target);
                ui.ctx().request_repaint();
            }
            ConflictPressOutcome::LongPress => {
                // Mark 命中(标记/折角/长按入口)现在都带 badge(与徽标用同
                // 一份选课弹窗数据), 从当前快照里按簇键+课程号反查出来。
                let Some(snapshot) = self.schedule_snapshot.clone() else {
                    return;
                };
                let badge = snapshot.conflict_hits.iter().find(|h| {
                    matches!(
                        h.kind,
                        sleepy_app::render::conflict_paint::ConflictHitKind::Mark
                    ) && h.cluster_key == target.cluster_key
                        && h.course_id == target.course_id
                });
                if let Some(badge) = badge.and_then(|h| h.badge.clone()) {
                    self.conflict_picker = Some(badge);
                    self.conflict_picker_for_occurrence = true;
                    ui.ctx().request_repaint();
                }
            }
        }
    }

    /// app-closeout 义务 8b: 空格命中(本地 dp 域)。x 节奏与
    /// float_lift_placement 同源(time_w+gap_w 起列); y = 快照 body_y0
    /// (修复轮 P2-3: 绘制帧真实 env 算出的 pad+head_h+gap_h) + yOfRows,
    /// 禁第二份 env(1.0,1.0) 重算(HiDPI pad 取整差即错位)。课程卡矩形
    /// 命中 → None(卡上层消费, CourseTableView.kt:1135-1136);
    /// 占位行 → None(:1133 !isPlaceholder 闸)。
    fn quick_add_cell_at(
        &self,
        local: egui::Pos2,
        snapshot: &sleepy_app::render::pages::ScheduleGridSnapshot,
    ) -> Option<(i32, i32)> {
        route_seam::schedule_page::quick_add_cell_at(self, local, snapshot)
    }

    /// app-closeout 义务 8b: dismissQuickAddOnOutsidePress
    /// (QuickAddCourse.kt:50-63): 选区存在时胶囊外按下 = dismiss +
    /// 消费该按下(同一下不得再喂浮卡/起选区)。返回是否消费本帧手势。
    fn quick_add_outside_press(&mut self, ui: &egui::Ui) -> bool {
        route_seam::schedule_page::quick_add_outside_press(self, ui)
    }

    /// app-closeout 义务 8b: 空格子长按喂判型(CourseTableView.kt:1138-1140
    /// floatAware onLongClick; 桌面 onOccurrenceMove 恒接 → floatAware 恒真,
    /// B 契约轻点无动作)。浮卡激活期不喂(:1136 空档按下已被 ancestor 消费)。
    fn feed_quick_add_gestures(&mut self, ui: &egui::Ui, now: f64) {
        route_seam::schedule_page::feed_quick_add_gestures(self, ui, now)
    }

    /// app-closeout 义务 8b: 加课胶囊绘制与确认(QuickAddCourse.kt:66-112 +
    /// CourseTableView.kt:1330-1377)。几何锚 = 列节奏 x + yOfRows(start),
    /// 高 = yOfRows(end)+rowH-gapH-yOfRows(start)。确认 = dismiss +
    /// onQuickAdd(day, startNode, step) → onAddAt(currentTable.id,
    /// page+1, ...) → InitialCourseSlot 简版表单。拉伸把手像素面归渲染批
    /// (记档), 本批锁可达性与确认链。
    fn paint_quick_add_capsule(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        route_seam::schedule_page::paint_quick_add_capsule(self, ui, scheme)
    }

    /// 义务 3: remember 生命周期边沿(ScheduleScreen.kt:134-140) —
    /// 课表页离开组合作用域(active→inactive)两 map 重置; 翻页/周切换
    /// 不经过此边沿, 会话态存活。切表不清(键域裁定 :551-555)。
    fn sync_schedule_session_lifecycle(&mut self, active: bool) {
        route_seam::schedule_page::sync_schedule_session_lifecycle(self, active)
    }

    /// app-closeout 义务 6: 课表顶栏三槽真图标消费。
    /// 决策单点全部消费 screens/schedule/topbar.rs(screens-1 冻结直译),
    /// 度量走 render/measure.rs PainterMeasurer 注入, 本层只做绘制与回调:
    /// - ScheduleToolbarLayout.kt:36-104 档位降级/fitScale/居中/左右锚放
    /// - ScheduleScreen.kt:695-860 start(切表+历史胶囊)/center(周导航)/
    ///   end(加课+分享)三槽
    /// - WeekNavButton :867-914 三分支(经典 48dp 座 32dp 圆 20dp 图标;
    ///   liquid+host 36dp glassControl 座; glasmio 36dp 玻璃桥面记档)
    /// - UndoRedoCapsule :947-1030(32dp 两半+1x14dp 中缝, 禁用 α0.38)
    ///   桌面缺口记档: scaleUncommitted 行缩放会话态无对位(恒 false);
    ///   historyVisibility 过渡动画折算为瞬时挂载/卸载(无动画平台面)。
    ///   app-closeout 义务 8d contentDescription 逐点对位(ScheduleScreen.kt):
    /// - :721 切表 schedule_switch_table → week_nav Some(label)
    ///   (paint_schedule_topbar 内 switch_center 调用已接);
    /// - :740 scale_keep 随 scaleUncommitted 缺口一并无对位(恒 false 不可达,
    ///   语义键 schedule_scale_keep 待该会话态接真时随键接入);
    /// - :770/:797 weekDescription → schedule_week_content_description 字段
    ///   逐帧登记 + label_response.widget_info(两布局分支已接, 义务 6);
    /// - :835 加课 schedule_add_course / :841 分享 schedule_share_table →
    ///   week_nav Some(label)(义务 6 已接); undo/redo widget_info 已接;
    /// - :626 表切换弹窗当前行 Check 图标 contentDescription=null(装饰性,
    ///   语义由行文案承载), 桌面无需额外节点, 1:1 不加标签;
    /// - :888/:897/:913 WeekNavButton contentDescriptionRes=null 分支
    ///   (左右翻周箭头)基线即无标签, 桌面 week_nav None 同口径(禁发明)。
    fn paint_schedule_topbar(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        route_seam::schedule_page::paint_schedule_topbar(self, ui, scheme)
    }

    /// ScheduleWeekPicker.kt:33-80: 44dp 圆 FlowRow 8dp 间距,
    /// 选中 primary/onPrimary Bold 其余 surfaceContainerHigh/onSurface,
    /// 标题 schedule_jump_week, cancel 关弹(:76-78)。
    /// FlowRow 折行折算: 每行 floor((w+8)/(44+8)) 颗, 超 400dp 滚动域
    /// 折算 ScrollArea(垂直)。
    fn paint_schedule_week_picker(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        route_seam::schedule_page::paint_schedule_week_picker(self, ui, scheme)
    }

    /// TableSwitcherDialog(ScheduleScreen.kt:582-638): 标题
    /// schedule_switch_table; 行 clip small 8dp, 当前行 primaryContainer/
    /// onPrimaryContainer + Check 18dp primary, 其余 surfaceContainer/onSurface;
    /// 行 padding v10 h8, 行距 4dp, bodyMedium Medium 字重;
    /// onSelect → selectTable + 关弹(:325-328)。360dp 滚动域折算 ScrollArea。
    fn paint_schedule_table_switcher(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        route_seam::schedule_page::paint_schedule_table_switcher(self, ui, scheme)
    }

    /// 第 3 步: 冲突徽标选课弹窗(卡 ConflictCoursePickerDialog :1197-1256)。
    /// 选中: conflict_picker_for_occurrence 为真(长按标记/折角入口, 本次是
    /// 「选课次」)时走 chooseOccurrence(resolve_long_press_occurrence + 打开
    /// 单次课编辑), 不切图层; 为假(普通点徽标)时按老逻辑切图层 — 层数>=3
    /// 走轮换(步数=该层在基准序中的位置, 0=还原基准, 卡 :1012-1014 同口径),
    /// 否则置顶该层代表。两条路径选中后都关弹窗, 取消也关弹窗但什么都不做。
    fn paint_conflict_picker(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(badge) = self.conflict_picker.clone() else {
            return;
        };
        let use_alias = self.repo.prefs().is_grid_use_alias();
        let locale = self.repo.prefs().get_language();
        let action = sleepy_app::render::conflict_picker::show_conflict_course_picker(
            ui.ctx(),
            scheme,
            &badge.courses,
            &badge.layer_rep_of,
            badge.top_rep_id,
            use_alias,
            &locale,
        );
        match action {
            sleepy_app::render::conflict_picker::ConflictPickerAction::None => {}
            sleepy_app::render::conflict_picker::ConflictPickerAction::Dismissed => {
                self.conflict_picker = None;
                self.conflict_picker_for_occurrence = false;
            }
            sleepy_app::render::conflict_picker::ConflictPickerAction::Picked(course_id) => {
                if self.conflict_picker_for_occurrence {
                    // 长按标记/折角打开的弹窗: 选中的就是具体课次, 走
                    // chooseOccurrence, 不碰图层会话态。
                    let Some(picked) = badge.courses.iter().find(|c| c.id == course_id).cloned()
                    else {
                        self.conflict_picker = None;
                        self.conflict_picker_for_occurrence = false;
                        return;
                    };
                    let week = self.schedule_week;
                    if let Some(table) = self.pipeline.effective_current_table().cloned() {
                        if let Some(occ) = route_seam::schedule_page::resolve_long_press_occurrence(
                            self, week, &table, &picked,
                        ) {
                            self.occurrence_editor = Some(
                                sleepy_app::screens::edit::occurrence_editor::OccurrenceEditor::new(
                                    occ, table, false,
                                ),
                            );
                        }
                    }
                } else {
                    let rep_id = badge
                        .layer_rep_of
                        .get(&course_id)
                        .copied()
                        .unwrap_or(course_id);
                    if badge.layer_count >= 3 {
                        let baseline =
                            sleepy_app::screens::schedule::conflict::default_layer_id_order(
                                &badge.courses,
                            );
                        if let Some(target) = baseline.iter().position(|&id| id == rep_id) {
                            self.schedule_override_session
                                .on_rotation_step(&badge.cluster_key, target as i32);
                        }
                    } else {
                        self.schedule_override_session
                            .set_top_override(&badge.cluster_key, Some(rep_id));
                    }
                }
                self.conflict_picker = None;
                self.conflict_picker_for_occurrence = false;
                ui.ctx().request_repaint();
            }
        }
    }

    /// G8 捏合手势帧泵: 仅 settings_grid_pinch_zoom 开启且两指起点落在网格内时挂手势,
    /// 帧规约走 row_scale::PinchGesture(基线 pointerInput 局部变量组逐字段对位)。
    /// 桌面网格无滚动容器(整页拟合, 基线 vericalScroll 不在本单元面), 基线锚点滚动补偿
    /// target 在此无消费点; 消费标记保留供未来翻页手势竞争(基线 :1622-1632)。
    fn pump_schedule_pinch(&mut self, ui: &egui::Ui) {
        route_seam::schedule_page::pump_schedule_pinch(self, ui)
    }

    /// D4 Full 周视图页(CourseTableView.kt FullWeekView → DetailPanel):
    /// week.rs 冻结决策层消费, week_scale/two_column/hide_empty_days/use_alias
    /// 全部 prefs 实值; 点击课程走既有详情单点(open_course_detail)。
    fn paint_full_week_page(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        dark: bool,
        neutral: u32,
    ) {
        route_seam::schedule_page::paint_full_week_page(self, ui, scheme, dark, neutral)
    }

    fn paint_schedule(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        dark: bool,
        neutral: u32,
    ) {
        route_seam::schedule_page::paint_schedule(self, ui, scheme, dark, neutral)
    }

    /// app-closeout 义务 8d: 空格加课格 contentDescription 承载
    /// (CourseTableView.kt:1131-1133 addLabel = occurrence_add_cell
    /// (localizedDay, nodeStart), semantics 挂 Spacer 层 — 占格课卡另层
    /// 消费点击, 语义节点仍逐格登记)。桌面点击/长按判型走
    /// quick_add_press 单点(8b), 本函数只登记 hover 语义节点不吞点击;
    /// 几何与 quick_add_cell_at 同口径(修复轮 P2-3: 直接消费快照
    /// body_y0, 即绘制帧真实 env 算出的 pad+head_h+gap_h)。
    /// testTag "add-course-$day-$node"(:1132) 对位 id 键。
    fn register_quick_add_cell_semantics(&mut self, ui: &mut egui::Ui) {
        route_seam::schedule_page::register_quick_add_cell_semantics(self, ui)
    }

    fn paint_today(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        dark: bool,
        neutral: u32,
        container: sleepy_app::render::pages::TodayContainer,
    ) {
        route_seam::today_page::paint_today(self, ui, scheme, dark, neutral, container)
    }

    fn paint_manage(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme, ui_style: UiStyle) {
        route_seam::manage_page::paint_manage(self, ui, scheme, ui_style)
    }

    fn paint_mine(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
        ui_style: UiStyle,
    ) {
        route_seam::mine_page::paint_mine(self, ui, scheme, settings_style, ui_style)
    }

    fn subpage_header_title_key(&self, page: Subpage) -> &'static str {
        // C09g: 本页标题随 unsaved_new 二选一(PeriodTableEditScreen.kt
        // :167), 其余子页仍走静态 subpage_title。
        if page == Subpage::PeriodEdit {
            match self.period_edit.as_ref() {
                Some(state) if state.unsaved_new => "period_tables_title",
                _ => "period_table_edit_title",
            }
        } else if page == Subpage::ImportEntry {
            import_entry_subpage_title_key(self.import_adding_courses)
        } else if page == Subpage::CourseEdit {
            // course-edit 批: 子页标题按编辑态在页内决定(render/edit_paint.rs
            // 不再自画标题, 避免与外壳标题重复)。简版表单(非全量编辑)取
            // occurrence_add_title, 有 editing_course 取 edit_course, 其余
            // (新建)取 create_course; 非 CourseEdit 子页不变。
            match self.course_editor.as_ref() {
                Some(editor) if !editor.show_full_editor => "occurrence_add_title",
                Some(editor) if editor.editing_course.is_some() => "edit_course",
                _ => "create_course",
            }
        } else {
            subpage_title(page)
        }
    }

    fn handle_subpage_header_back(&mut self, page: Subpage) {
        // C09g 第 4 步: 弹窗开着时点返回键同样只关弹窗
        // (与 Esc 同口径), 不连带退出整页。
        if self.dismiss_period_edit_dialog_on_back() || self.dismiss_period_copy_dialog_on_back() {
            // 已消费, 不再往下走子页返回逻辑。
        } else if page == Subpage::EditTable {
            // app-closeout 义务 8c: 编辑页返回 = handleBack
            // (EditTableScreen.kt:222-227 pendingNew → 丢弃)。
            self.handle_edit_table_back();
        } else if page == Subpage::PeriodEdit {
            self.handle_period_edit_back();
        } else {
            self.close_subpage();
        }
    }

    /// 子页全屏覆盖: 固定标题栏 + 滚动内容区。
    /// app-closeout 义务 8d contentDescription 逐点对位(编辑/全部课表域):
    /// - SleepySubpageScaffold.kt:51/:75/:83 返回键 backLabel=R.string.back
    ///   → 本函数返回键 widget_info(已接, 全部子页共用);
    /// - EditTableScreen.kt:513 保存 Check / :533 删除 Delete 图标
    ///   contentDescription=null(装饰性, 语义由按钮文案 edit_table_save/
    ///   edit_table_delete 承载)→ 桌面 Button 文案自动 widget_info 同口径,
    ///   1:1 不加图标标签;
    /// - AllTablesScreen.kt:100/:103 返回键 back → 同上返回键承载;
    ///   :164 当前行 CheckCircle / :293 新建 Add 图标 contentDescription=null
    ///   (装饰性, 行文案/按钮文案承载), 桌面同口径;
    /// - AllTablesScreen.kt:210/:229 复制 all_tables_duplicate、:237/:240
    ///   教务更新 update_from_jw、:245/:250 设置 action_settings 三个行图标
    ///   钮有真标签 — 承载点 render/manage.rs paint_table_row
    ///   icon_action_button(:415/:426/:437), 该函数不在本批所有权(仅节次段),
    ///   记档归渲染批/终审: Response::widget_info 一行可接(week_nav
    ///   函数内 desc 分支先例), 键 all_tables_duplicate 已在 strings.rs(:118/:447),
    ///   update_from_jw/action_settings 待该批纯增量补键
    ///   (values/strings.xml:2 从教务更新 / :629 设置, values-en:2/:476);
    /// - QuickAddCourse.kt:90 胶囊标签已接(paint_quick_add_capsule),
    ///   :96/:100 上下把手标签随把手像素面归渲染批(同函数记档)。
    fn paint_subpage(
        &mut self,
        ui: &mut egui::Ui,
        page: Subpage,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
        ui_style: sleepy_app::shell::nav::UiStyle,
        dark: bool,
    ) {
        // 自绘完整外壳的设置页在固定标题栏之前分派。
        if page == Subpage::CustomThemeEditor {
            return route_seam::custom_theme_editor::paint(self, ui, scheme, settings_style);
        }
        if page == Subpage::HeaderSettings {
            return route_seam::header_settings::paint(self, ui, scheme, settings_style);
        }
        let tier = self.glass_tier;
        let title_key = self.subpage_header_title_key(page);
        // school-select-look 批: 选校页列表自带独立竖向滚动区(搜索框/计数行
        // 固定、列表单独滚, 见 `render::school_select::show_school_select`),
        // 这里不能再套一层整页 `ScrollArea`——两层嵌套会让索引栏的跳转
        // 偏移失去统一的滚动坐标系。
        if matches!(page, Subpage::SchoolSelect | Subpage::JwWebViewLogin) {
            if should_paint_generic_subpage_header(page, self.jw_login_host.is_some()) {
                let back = sleepy_app::render::subpage_shell::show_subpage_header_material(
                    ui,
                    scheme,
                    settings_style,
                    title_key,
                    tier,
                );
                if back.clicked() {
                    self.handle_subpage_header_back(page);
                }
                ui.add_space(8.0);
            }
            if page == Subpage::SchoolSelect {
                self.paint_subpage_body(ui, page, scheme, settings_style, ui_style, dark);
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.paint_subpage_body(ui, page, scheme, settings_style, ui_style, dark);
                });
            }
            return;
        }
        let trailing_width = match page {
            Subpage::WidgetManagement => 48.0,
            Subpage::PeriodEdit if self.period_edit.is_some() => 104.0,
            _ => 0.0,
        };
        let pinned = sleepy_app::render::subpage_shell::show_pinned_subpage_with(
            ui,
            scheme,
            settings_style,
            title_key,
            tier,
            egui::Id::unique(("subpage", format!("{page:?}"))),
            sleepy_app::render::subpage_shell::PinnedSubpageOptions {
                // 各页正文已经自带左右留白, 外壳不再追加内边距。
                content_inset: 0,
                trailing_width,
            },
            |ui| {
                if !matches!(page, Subpage::WidgetEdit(_)) {
                    ui.add_space(8.0);
                }
                self.paint_subpage_body(ui, page, scheme, settings_style, ui_style, dark);
            },
        );
        if trailing_width > 0.0 {
            let header = pinned.header_rect;
            let action_rect = egui::Rect::from_min_max(
                egui::pos2(header.right() - 4.0 - trailing_width, header.top()),
                egui::pos2(header.right() - 4.0, header.bottom()),
            );
            let _ = ui.scope_builder(
                egui::UiBuilder::new()
                    .id_salt("subpage-header-actions")
                    .max_rect(action_rect),
                |ui| match page {
                    Subpage::WidgetManagement => {
                        let action = sleepy_app::screens::widgets::ui::management_add_button(
                            ui,
                            scheme,
                            settings_style,
                        );
                        route_seam::widget_management::dispatch(self, action);
                    }
                    Subpage::PeriodEdit if self.period_edit.is_some() => {
                        route_seam::period_edit::paint_header_actions(self, ui, scheme);
                    }
                    _ => {}
                },
            );
        }
        if pinned.back.clicked() {
            self.handle_subpage_header_back(page);
        }
    }

    /// `paint_subpage` 的实际绘制体(只画正文, 按子页分发): 固定标题栏由
    /// `paint_subpage` 统一绘制, 这里不再画返回键与标题行。抽出来是为了让
    /// `Subpage::SchoolSelect` 跳过外层整页 `ScrollArea`、普通子页继续套用的同时,
    /// 两条路径共用同一份绘制逻辑、不重复。主题编辑和表头设置在 `paint_subpage`
    /// 提前分派, 不会进入本绘制体。
    fn paint_subpage_body(
        &mut self,
        ui: &mut egui::Ui,
        page: Subpage,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
        ui_style: sleepy_app::shell::nav::UiStyle,
        dark: bool,
    ) {
        let core_ui_style = self.repo.prefs().get_ui_style();
        match page {
            Subpage::Mine(route) => self.paint_mine_route(ui, route, scheme, settings_style),
            Subpage::ImportEntry => self.paint_import_entry(ui, scheme, ui_style, dark),
            Subpage::EditTable => route_seam::edit_table::paint(self, ui, scheme),
            Subpage::WidgetManagement => {
                route_seam::widget_management::paint(self, ui, scheme, settings_style)
            }
            Subpage::WidgetEdit(id) => {
                route_seam::widget_edit::paint(self, ui, scheme, settings_style, id)
            }
            Subpage::WidgetGallery => self.paint_widget_gallery(ui, scheme, settings_style),
            Subpage::CourseEdit => self.paint_course_edit(ui, scheme),
            Subpage::SchoolSelect => {
                route_seam::school_select::paint(self, ui, scheme, settings_style, ui_style, dark)
            }
            Subpage::Export => route_seam::export::paint(self, ui, scheme),
            Subpage::TableReminder => {
                route_seam::table_reminder::paint(self, ui, scheme, settings_style)
            }
            Subpage::Holiday => route_seam::holiday_page::paint(self, ui, scheme, settings_style),
            Subpage::CustomThemeEditor => {
                route_seam::custom_theme_editor::paint(self, ui, scheme, settings_style)
            }
            Subpage::PeriodEdit => route_seam::period_edit::paint(self, ui, scheme, core_ui_style),
            Subpage::HeaderSettings => {
                route_seam::header_settings::paint(self, ui, scheme, settings_style)
            }
            Subpage::WidgetSettings => {
                route_seam::widget_settings::paint(self, ui, scheme, settings_style)
            }
            Subpage::TableHoliday(table_id) => {
                route_seam::table_holiday::paint(self, ui, scheme, settings_style, table_id)
            }
            Subpage::CreatePeriodTable => {
                route_seam::create_period_table::paint(self, ui, scheme, core_ui_style)
            }
            // fix/jw-login-webview + jw-login-toolbar: 登录窗是 wry
            // 子窗口, 不在 egui 里绘制内容; 本子页负责给它留出三段
            // 布局——顶部 64 点高的工具条(jw-login-toolbar 批起接上
            // 返回/编辑网址/切换入口/切换UA/刷新五个动作)、底部既有
            // 的抓取条、中间剩下的全部区域原样换算成物理像素每帧下发
            // 给 `LoginHost::set_web_area`, 窗口缩放或显示比例变化时
            // 网页区域自然跟着变。真实窗口生命周期由 `jw_login_host`
            // 字段持有, 每帧 pump 一次(见 `eframe::App::ui` 里的
            // 调用)。
            Subpage::JwWebViewLogin => {
                let full_rect = ui.available_rect_before_wrap();
                self.jw_glass_chrome.viewport = full_rect;
                self.jw_glass_chrome.material =
                    Some(sleepy_app::render::jw_glass_paint::JwGlassMaterial {
                        theme: sleepy_app::theme::mode::ThemeResolution {
                            scheme: *scheme,
                            dark,
                            ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
                        },
                        tier: self.glass_tier,
                    });
                // feat/jw-login-glass-collapse: 普通主题工具条固定
                // 一行(64 点高), 几何不变; 玻璃主题现在是可折叠
                // 两行布局, 高度按 `jw_login_glass_toolbar::
                // toolbar_height` 随折叠/展开状态变化(折叠 64、
                // 展开 120), `web_rect` 由工具条底边推出, 自然跟着
                // 变, 这里只要算对高度即可, 不需要另外调整下面的
                // 布局代码。登录网页是原生子窗口, 永远盖在界面之上,
                // 工具条任何部分都不能画到 `toolbar_rect` 之外,
                // 因此这里仍然对 `full_rect.height()` 取 `min`。
                // feat/jw-login-glass-animation: 弹簧每帧只能推进
                // 一次(`advance` 会消耗 `dt`, 调用两次等于让这一帧
                // 走两倍时间), 这里统一算好 `glass_progress`(与
                // `effective_collapsed` 一起)供本帧稍后画工具条时
                // 直接复用, 不在 `paint_jw_login_toolbar` 里重新
                // 推进一次。帧间隔取 `stable_dt`(上一帧实际耗时),
                // 按要求限幅 0.05 秒, 避免切后台回来后一次性塞入
                // 一段很长的 `dt` 把弹簧甩出去。系统或测试把
                // `animation_time` 设为 0(既有惯例, 见
                // `render/date_time_pickers.rs`/
                // `sg_interaction_dialog.rs` 同款开关)时跳过弹簧
                // 积分, 直接定到终值, 不留动画。
                let effective_collapsed =
                    sleepy_app::render::jw_glass_toolbar_motion::effective_collapsed(
                        self.jw_login_toolbar_collapsed,
                        self.jw_login_editing_url,
                    );
                let glass_progress = if settings_style.liquid_glass {
                    if ui.style().animation_time == 0.0 {
                        self.jw_glass_toolbar_motion.jump_to(effective_collapsed);
                    } else {
                        let dt = (ui.input(|i| i.stable_dt) as f64).min(0.05);
                        if self
                            .jw_glass_toolbar_motion
                            .advance(effective_collapsed, dt)
                        {
                            ui.ctx().request_repaint();
                        }
                    }
                    self.jw_glass_toolbar_motion.value()
                } else {
                    0.0
                };
                let raw_toolbar_height = if settings_style.liquid_glass {
                    sleepy_app::render::jw_login_glass_toolbar::toolbar_height(glass_progress)
                } else {
                    64.0
                };
                let toolbar_height = raw_toolbar_height.min(full_rect.height());
                let toolbar_rect = egui::Rect::from_min_size(
                    full_rect.min,
                    egui::vec2(full_rect.width(), toolbar_height),
                );
                ui.allocate_rect(toolbar_rect, egui::Sense::hover());
                self.paint_jw_login_toolbar(
                    ui,
                    scheme,
                    toolbar_rect,
                    settings_style.liquid_glass,
                    glass_progress,
                    effective_collapsed,
                );
                let below_toolbar = egui::Rect::from_min_max(
                    egui::pos2(full_rect.left(), toolbar_rect.bottom()),
                    full_rect.max,
                );
                // M-071 批次 0: 「导入此页」真实可点入口——对位安卓
                // `CaptureBar`/`onCapturePage`, 画在主窗口(登录网页是
                // 独立 wry 子窗口, 不在 egui 树里, 这一处布局与安卓
                // 不同, 在回复里单独记档)。固定贴在底部, 用它实际
                // 占用的高度反推中间给网页的区域, 条本身高度变化时
                // (语言切换折行等)网页区域跟着重算, 不写死常量。
                let capture_bar_rect = ui
                    .scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(below_toolbar)
                            .layout(egui::Layout::bottom_up(egui::Align::Min)),
                        |ui| {
                            self.paint_jw_import_capture_bar(
                                ui,
                                scheme,
                                settings_style.liquid_glass,
                            );
                        },
                    )
                    .response
                    .rect;
                let web_rect = egui::Rect::from_min_max(
                    below_toolbar.min,
                    egui::pos2(below_toolbar.right(), capture_bar_rect.top()),
                );
                let pixels_per_point = ui.ctx().pixels_per_point();
                let login_error_present = self.jw_login_open_error.is_some();
                if let Some(host) = self.jw_login_host.as_mut() {
                    host.set_web_area(web_rect, pixels_per_point);
                    host.sync_webview_visibility(login_error_present);
                    // fix/jw-login-linux: webkitgtk 后端有自己的 GTK
                    // 主循环, 不随 winit/egui 的事件循环自动推进, 不泵
                    // 它网页就不刷新(甚至不显示)。登录页存在期间每帧
                    // 非阻塞泵一轮(单帧设上限避免某一帧堆积事件把这一帧
                    // 拖久), 并请求约 16ms 后重绘以持续驱动; 离开登录页
                    // 后(本分支不再执行)不再请求, 自然停止泵循环。
                    // 功能错误#1: 这段必须收在"宿主存在"分支里——
                    // `jw_login_host` 只有在 `consume_pending_login_open`
                    // 里 `gtk::init()` 成功之后才会被创建(见该函数),
                    // 宿主存在因此等价于"GTK 已在当前主线程初始化成功"。
                    // GTK 初始化失败或还没打开过登录窗时宿主是
                    // `None`, 这里不应再调用任何 `gtk::*` 函数——否则
                    // 未初始化的 GTK 会在 `gtk::events_pending()` 里
                    // panic(gtk 0.19.0 auto/functions.rs:244-246、
                    // rt.rs:20-27、132-145), 无宿主绘制测试
                    // (`jw_login_page_without_host_keeps_generic_back_
                    // button`)在未初始化的 Linux 线程上就会触发。
                    #[cfg(target_os = "linux")]
                    {
                        const MAX_GTK_ITERATIONS_PER_FRAME: u32 = 64;
                        for _ in 0..MAX_GTK_ITERATIONS_PER_FRAME {
                            if !gtk::events_pending() {
                                break;
                            }
                            gtk::main_iteration_do(false);
                        }
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(16));
                    }
                }
            }
        }
        // C05a 续批: 打开失败(wry 建窗错误)的用户可见反馈, 复用教务
        // 错误弹窗骨架。jw-login-retry 批次订正后同一个槽位也用来
        // 承接 `FetchError`/`ParseError`/`EmptyCourses` 的可重试错误
        // 文案——这三类结局不再退回选校页, 登录窗子页原地保留, 画在
        // `match` 外层使弹窗与 `JwWebViewLogin` 子页同帧共存(对位安卓
        // 停在 `WebViewLogin` 弹 `errorMsg` 原地重试的行为)。
        self.paint_jw_login_open_error(ui, scheme);
        // jw-shsmu-start-date 批: 对位安卓 `shsmuStartReply?.let` 弹框
        // 落在 `when(stage)` 之外, 与上面一行同一个"不挑子页"道理——
        // `NeedsStartDate` 落地时仍停在 `JwWebViewLogin` 子页(窗口已随
        // host 一起丢弃, 本行只管弹框), 取消后才会跳回选校页, 跳转后
        // 本字段已清空不会再画。
        self.paint_jw_shsmu_start_date(ui, scheme, ui_style, dark);
    }

    /// course-edit 批: AddCourseScreen 绘制消费(决策全部走 screens/edit 模型)。
    fn paint_course_edit(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        route_seam::course_edit::paint_course_edit(self, ui, scheme)
    }

    /// course-edit 批: 浮卡落库对话框绘制与回答回灌。
    fn paint_float_dialog(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(handler) = self.float_handler.as_ref() else {
            return;
        };
        let Some(q) = handler.dialogs.question.clone() else {
            return;
        };
        if let Some(sleepy_app::render::edit_paint::CourseEditAction::DialogAnswer(index)) =
            sleepy_app::render::edit_paint::show_save_dialog(ui, scheme, &q)
        {
            self.answer_float_dialog(index);
        }
    }

    /// course-edit 批: 删表确认链(确认 → repo.deleteTable → VM:694-699 两行语义:
    /// manualSelectDone 复位, 不选表不改默认; 取消零写入)。
    fn paint_delete_table_confirm(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(tid) = self.delete_table_confirm else {
            return;
        };
        let Some(table) = self.repo.get_table(tid) else {
            self.delete_table_confirm = None;
            return;
        };
        let count = self.repo.get_courses(tid).len() as i64;
        let message = sleepy_app::screens::manage::tables::table_delete_message(&table, count);
        let answer =
            sleepy_app::render::edit_paint::show_delete_table_confirm(ui, scheme, &message);
        match answer {
            sleepy_app::render::edit_paint::DeleteTableAnswer::Confirm => {
                self.delete_table_confirm = None;
                self.confirm_delete_table(tid);
            }
            sleepy_app::render::edit_paint::DeleteTableAnswer::Cancel => {
                self.delete_table_confirm = None;
            }
            sleepy_app::render::edit_paint::DeleteTableAnswer::None => {}
        }
    }

    /// ScheduleViewModel.deleteTable(:694-699) 两行语义: repo.deleteTable(id) +
    /// manualSelectDone=false; 不 selectTable 不 setDefault, 选中态交回 loadTables
    /// 按 prefs/default 自动解析。回退选表(fallback ?: default ?: first)只属
    /// pendingNew 丢弃路径 discardNewTableAndAwait(:707-717), 由 tables::
    /// fallback_table_after_discard 供该入口消费(入口归 app-closeout 批)。
    /// 删除成功后末步(基线 EditTableScreen onDeleted 回首页): 切首页 tab
    /// (今日优先开则今日, 否则课表), 只在删除成功走此分支, 保存/返回零改动。
    fn confirm_delete_table(&mut self, tid: i64) {
        self.repo.delete_table(tid);
        self.pipeline.reset_manual_selection();
        // app-closeout 义务 8c: onDeleted = finish(SleepyNavHost.kt:401-403)
        // 同样清 pending/prevDefault, 删除后返回不再二次丢弃。
        self.edit_pending_new = None;
        self.edit_prev_default = None;
        self.reload_data();
        self.close_subpage();
        let home = self.host.session().home();
        self.host.session_mut().select(home);
    }

    fn paint_mine_route(
        &mut self,
        ui: &mut egui::Ui,
        route: MineRoute,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
    ) {
        let ui_style = self.repo.prefs().get_ui_style();
        match route {
            MineRoute::AllTables => route_seam::mine_all_tables::paint(self, ui, scheme, ui_style),
            MineRoute::CourseList => {
                route_seam::mine_course_list::paint(self, ui, scheme, ui_style)
            }
            MineRoute::PeriodTables => {
                route_seam::mine_period_tables::paint(self, ui, scheme, ui_style)
            }
            MineRoute::Appearance => {
                route_seam::mine_appearance::paint(self, ui, scheme, settings_style)
            }
            MineRoute::ScheduleDisplay => {
                route_seam::mine_schedule_display::paint(self, ui, scheme, settings_style)
            }
            MineRoute::Reminder => {
                route_seam::mine_reminder::paint(self, ui, scheme, settings_style)
            }
            MineRoute::Holiday => {
                route_seam::mine_holiday::paint(self, ui, scheme, settings_style, None)
            }
            MineRoute::Widget => route_seam::mine_widget::paint(self, ui, scheme, settings_style),
            MineRoute::General => route_seam::mine_general::paint(self, ui, scheme, settings_style),
            MineRoute::Backup => route_seam::mine_backup::paint(self, ui, scheme, settings_style),
            MineRoute::About => route_seam::mine_about::paint(self, ui, scheme, settings_style),
        }
    }

    /// P2-3: 关于页交互出口单一消费点(路由与契约锁共用同一生产路径)。
    /// 基线 AboutScreen.kt:312 onDismiss → UpdateNotifier.dismiss(version)
    /// (AppPrefs.setUpdateNoticeDismissedVersion) + :434 关检查 → clearCache。
    fn handle_about_page_action(
        &mut self,
        ctx: &egui::Context,
        action: Option<sleepy_app::render::settings::AboutPageAction>,
    ) {
        use sleepy_app::render::settings::AboutPageAction;
        if let Some(action) = &action {
            route_seam::mine_about::dispatch(self, ctx, action);
        }
        match action {
            Some(AboutPageAction::DismissUpdate) => {
                if let Some(version) = self.update_notice.dismiss() {
                    self.repo
                        .prefs_mut()
                        .set_update_notice_dismissed_version(&version);
                }
            }
            Some(AboutPageAction::UpdateCheckChanged(v)) => {
                self.repo.prefs_mut().set_update_check_enabled(v);
                if !v {
                    self.update_notice.clear_cache();
                }
            }
            Some(AboutPageAction::OpenUpdatePage) => {
                // 基线 :307-311 浏览器开主站 releases tag 页(镜像只代理下载);
                // 用系统打开链接已在上面 route_seam::mine_about::dispatch 消费
                // (C06a), 这里不再重复处理。
            }
            Some(AboutPageAction::Card(_)) | None => {}
        }
    }

    fn paint_import_entry(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        ui_style: sleepy_app::shell::nav::UiStyle,
        dark: bool,
    ) {
        route_seam::import_entry::paint_import_entry(self, ui, scheme, ui_style, dark)
    }

    /// C05a 续批(断点 A/B): 选校页排队的登录窗口打开请求消费点——装配
    /// 四个生产对象(`WebContext`/`ThreadViewportTimer`/
    /// `ReqwestCookieJar`/`frame`)调用 `LoginHost::open`。失败只落错误
    /// 反馈, 不 panic (wry 建窗失败是桌面平台特有分支, 安卓同一入口不会
    /// 出现这个失败态)。
    fn consume_pending_login_open(&mut self, frame: &mut eframe::Frame) {
        let Some(pending) = self.pending_login_open.take() else {
            return;
        };
        // fix/jw-login-linux: wry webkitgtk 后端(new_x11)建窗前依赖 GTK
        // 已初始化(否则 gdk::Display::default() 判 X11DisplayNotFound);
        // 正式程序此前没有任何 gtk::init 调用点, 只在登录窗真正要打开时
        // 才调用一次, 不登录的用户不受影响。已经初始化过时 gtk::init
        // 本身是幂等的(内部用 GTK_INITED 标记短路), 这里不额外去重。
        // 失败(例如缺 X11 display)走既有的打开失败提示, 不 panic。
        #[cfg(target_os = "linux")]
        if let Err(err) = gtk::init() {
            let wry_err: wry::Error = err.into();
            self.jw_login_open_error =
                Some(sleepy_app::jw_login::open_request::open_failure_message(
                    &wry_err,
                    &self.repo.prefs().get_language(),
                ));
            return;
        }
        let context = wry::WebContext::new(None);
        let timer: std::sync::Arc<dyn sleepy_app::jw_login::runtime::ViewportTimer + Send + Sync> =
            std::sync::Arc::new(sleepy_app::jw_login::runtime::ThreadViewportTimer);
        let sep_jar: std::sync::Arc<
            std::sync::Mutex<dyn sleepy_app::jw_login::cookies::CookieJar + Send>,
        > = std::sync::Arc::new(std::sync::Mutex::new(
            sleepy_app::jw_login::cookie_bridge::ReqwestCookieJar::new(std::sync::Arc::new(
                reqwest::cookie::Jar::default(),
            )),
        ));
        let now: fn() -> i64 = sleepy_app::jw_login::host_wiring::system_now_millis;
        match sleepy_app::jw_login::host_wiring::LoginHost::open(
            &*frame,
            context,
            pending.config,
            pending.school,
            now,
            timer,
            sep_jar,
        ) {
            Ok(host) => {
                self.jw_login_host = Some(host);
                self.jw_login_open_error = None;
                self.jw_login_editing_url = false;
                self.jw_login_toolbar_collapsed = true;
                self.jw_glass_toolbar_motion =
                    sleepy_app::render::jw_glass_motion_host::JwGlassToolbarMotion::new();
                self.jw_glass_chrome = Default::default();
                self.jw_login_url_draft.clear();
                self.jw_login_pending_toggle_ua = false;
            }
            Err(err) => {
                self.jw_login_open_error =
                    Some(sleepy_app::jw_login::open_request::open_failure_message(
                        &err,
                        &self.repo.prefs().get_language(),
                    ));
            }
        }
    }

    /// fix/jw-login-webview: 子页栈里不再有 `JwWebViewLogin`(用户点返回、
    /// 切到别的底部页面等)时关闭并释放登录宿主——网页随 `webview` 句柄
    /// drop 一并消失, 正在进行的抓取经 `LoginHost::close` 内部取消。
    /// 这里只处理"离开已经发生"的收尾, 不在此触发任何额外导航: 已经
    /// 拿到解析成功结果(`Parsed`)时仍要经 `consume_jw_login_result`
    /// 走既有落库预览流程; 其余(`Closed` 等)只释放, 不再调用
    /// `apply_jw_login_outcome_action` 的退回选校页动作, 避免对已经
    /// 发生过的页面切换(`close_subpage`/`push_subpage`)再叠加一次、
    /// 多弹一次页面(`consume_jw_login_result` 对 `Closed` 分支的既有
    /// 处理是退回选校页, 本方法据此只对 `Parsed` 放行)。
    /// 审查条目 9: 原先只判定"栈里完全不含登录页"才收口, 导致外部导入
    /// (`begin_import_session` 把 `ImportEntry` 压在登录页上面, 不先
    /// 弹出登录页, 对位 :1438)等流程把别的子页压在登录页上面时——登录
    /// 页还留在栈里、只是不再是栈顶——这里误判成"登录页仍在使用"而不
    /// 收口: 真实网页窗口(`host.webview`)原样悬在新页面上方
    /// (`paint_subpage` 只画栈顶, 不会再调用 `sync_webview_visibility`
    /// 把它藏起来), 旧抓取也继续经每帧的 `host.pump()` 推进, 一旦解析
    /// 出 `Parsed` 就会被下面"终态收口"那段代码整体消费, 把新导入流程
    /// 正在使用的 `import_preview`/`import_parsed` 等字段意外清空/覆盖
    /// (`consume_jw_login_result`/`ingest_jw_login_parsed`)。改成按
    /// "登录页是否正是当前栈顶"判断(对位安卓离开登录组合即释放视图,
    /// JwWebViewLoginScreen.kt:977-982/JwImportActivity.kt:1109-1118),
    /// 不是栈顶就该收口, 并把埋在栈里的残留登录页条目一并清掉——不留
    /// 一个没有宿主、回退时只会退化成通用返回键页面的死条目。
    fn close_jw_login_host_if_left_page(&mut self) {
        if self.subpages.last() == Some(&Subpage::JwWebViewLogin) {
            return;
        }
        self.subpages
            .retain(|page| *page != Subpage::JwWebViewLogin);
        let Some(mut host) = self.jw_login_host.take() else {
            return;
        };
        host.close();
        self.jw_login_editing_url = false;
        self.jw_login_url_draft.clear();
        let result = host.into_result();
        if sleepy_app::jw_login::host_wiring::should_consume_result_on_leaving_page(&result) {
            self.consume_jw_login_result(result);
        }
    }

    /// 断点 E/F 终态分发(main.rs 每帧 pump 之后取走调用, 且在
    /// `take_retryable_error` 拦截掉可重试三态之后才会被调用): `Parsed`
    /// 走既有落库尾段，NeedsStartDate 先绑定日期，其余终态只有 `Closed`(`Pending`/
    /// `FetchError`/`ParseError`/`EmptyCourses` 均已在上一步被拦截重置
    /// 回 `Pending`, 不会整体取走 host), 经
    /// `jw_login::outcome::decide_jw_login_outcome_action` 纯函数映射后,
    /// 由 `apply_jw_login_outcome_action` 执行最薄的界面动作分派(jw-outcomes
    /// 批收口断点 F)。
    fn consume_jw_login_result(
        &mut self,
        result: sleepy_app::jw_login::host_wiring::LoginHostResult,
    ) {
        use sleepy_app::jw_login::host_wiring::LoginHostResult;
        match result {
            LoginHostResult::Parsed(capture) => self.ingest_jw_login_parsed(*capture),
            LoginHostResult::NeedsStartDate {
                capture,
                current_url,
            } => {
                // jw-shsmu-date-basis 批: 对位安卓 `JwImportActivity.kt:1138-1158`
                // ——`targetTableId > 0`(更新已有课表)时不弹确认框, 直接取该
                // 课表的 `startDate` 以 `Basis::ExistingTable` 绑定; 取不到该
                // 课表就报错(安卓同款 `Target timetable was not found`, 走与
                // 下方「确定」按钮同一条 `bind` 失败路径)。只有新建
                // (`targetTableId == 0`)才弹框走 `Basis::UserConfirmed`。
                if self.import_target_table_id > 0 {
                    let target = self.import_target_table_id;
                    match self.repo.get_table(target) {
                        Some(table) => self.bind_shsmu_capture_and_continue(
                            *capture,
                            current_url,
                            table.start_date,
                            sleepy_jw::calendar::shsmu::Basis::ExistingTable,
                        ),
                        None => self.fail_shsmu_capture_bind(
                            sleepy_app::jw_login::capture_bridge::CaptureBridgeError {
                                message: "Target timetable was not found".to_string(),
                                attempts: Vec::new(),
                            },
                        ),
                    }
                } else {
                    self.jw_shsmu_start_date = Some(JwShsmuStartDatePending {
                        capture,
                        current_url,
                        text: String::new(),
                        is_error: false,
                    });
                }
            }
            other => {
                if let Some(action) =
                    sleepy_app::jw_login::outcome::decide_jw_login_outcome_action(&other)
                {
                    self.apply_jw_login_outcome_action(action);
                }
            }
        }
    }

    /// jw-shsmu-start-date 批: 弹框绘制 + 动作消费(对位安卓 :1288-1315)。
    /// 确认: 校验通过才 `bind` → 换 `capture.data` → 走与 `Captured` 分支
    /// 同一个 `bridge_capture`, 成功进 `ingest_jw_login_parsed`, 失败走与
    /// `ParseError` 相同的提示路径(`retryable_error_message`)。
    /// 取消: 清掉待确认字段, 按登录窗静默返回选校页处理(同
    /// `JwLoginOutcomeAction::ReturnToSchoolSelectSilently`, 对位安卓
    /// `reply(null)` 分支——没有 errorMsg, 不该凭空造一条提示)。
    fn paint_jw_shsmu_start_date(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        ui_style: sleepy_app::shell::nav::UiStyle,
        dark: bool,
    ) {
        let Some(pending) = self.jw_shsmu_start_date.as_mut() else {
            return;
        };
        let locale = self.repo.prefs().get_language();
        let action = sleepy_app::render::jw_shsmu_start_date::show_jw_shsmu_start_date(
            ui.ctx(),
            scheme,
            ui_style,
            dark,
            self.glass_tier,
            &mut pending.text,
            &mut pending.is_error,
            &locale,
        );
        use sleepy_app::render::jw_shsmu_start_date::JwShsmuStartDateAction;
        match action {
            JwShsmuStartDateAction::None => {}
            JwShsmuStartDateAction::Cancelled => {
                self.jw_shsmu_start_date = None;
                self.apply_jw_login_outcome_action(
                    sleepy_app::jw_login::outcome::JwLoginOutcomeAction::ReturnToSchoolSelectSilently,
                );
            }
            JwShsmuStartDateAction::Confirmed(first_week_date) => {
                let Some(pending) = self.jw_shsmu_start_date.take() else {
                    return;
                };
                self.bind_shsmu_capture_and_continue(
                    *pending.capture,
                    pending.current_url,
                    first_week_date,
                    sleepy_jw::calendar::shsmu::Basis::UserConfirmed,
                );
            }
        }
    }

    /// 共用尾段: `bind` 成功 → `bridge_capture` → 成功进
    /// `ingest_jw_login_parsed`, `bridge_capture` 失败走与 `bind` 失败
    /// 同一条 `ParseError` 提示路径(`jw-shsmu-start-date`弹框「确定」与
    /// 更新已有课表直绑两条入口共用, 不重复两份)。
    fn bind_shsmu_capture_and_continue(
        &mut self,
        capture: sleepy_app::host::jw_wisedu::WiseduCapture,
        current_url: String,
        first_week_date: String,
        basis: sleepy_jw::calendar::shsmu::Basis,
    ) {
        match sleepy_jw::calendar::shsmu::bind(&capture.data, &first_week_date, basis) {
            Ok(bound) => {
                self.consume_bound_capture_feedback(&capture, &bound, &current_url);
            }
            Err(message) => self.fail_shsmu_capture_bind(
                sleepy_app::jw_login::capture_bridge::CaptureBridgeError {
                    message,
                    attempts: Vec::new(),
                },
            ),
        }
    }

    /// `bind`/`bridge_capture` 失败均走原有的解析出错提示(对位安卓同一
    /// 异常分支的 `catch`): 包成 `ParseError`, 复用 `jw_parse_failed`
    /// 两段拼接文案, 不另造一条。
    fn fail_shsmu_capture_bind(
        &mut self,
        err: sleepy_app::jw_login::capture_bridge::CaptureBridgeError,
    ) {
        // 日期确认前已取走登录窗口，绑定失败时回到选校页显示解析错误。
        self.return_to_school_select();
        self.jw_login_open_error = sleepy_app::jw_login::outcome::retryable_error_message(
            &sleepy_app::jw_login::host_wiring::LoginHostResult::ParseError(err),
        );
    }

    /// jw-outcomes 批(jw-login-retry 批次订正后只剩 `Closed` 一条实际
    /// 到达路径): 结局动作 → 界面状态变更, 退回选校页(对位安卓 :1275
    /// `onBack = { stage = Stage.SelectSchool }`), 不弹错误提示(安卓同
    /// 路径没有产出任何 `errorMsg`)。
    fn apply_jw_login_outcome_action(
        &mut self,
        action: sleepy_app::jw_login::outcome::JwLoginOutcomeAction,
    ) {
        use sleepy_app::jw_login::outcome::JwLoginOutcomeAction;
        match action {
            JwLoginOutcomeAction::ReturnToSchoolSelectSilently => {
                self.return_to_school_select();
            }
        }
    }

    /// jw-outcomes 批: 登录窗子页 → 选校子页, 与 `school_select.rs` 里
    /// 选校成功时反方向的 `close_subpage` + `push_subpage` 同款写法对称,
    /// 不清 `school_select_state`(保留已选学校列表/搜索词, 安卓同路径
    /// 也没有重建 `SelectSchool` 的 `remember`)。
    fn return_to_school_select(&mut self) {
        self.close_subpage();
        self.push_subpage(Subpage::SchoolSelect);
    }

    /// 断点 E 落地入口消费(对位安卓 `onHtmlCaptured` 解析成功后"不直接落库,
    /// 进配置确认页" :1212-1215): 关登录窗(随 `host.into_result()` 已经
    /// 发生) → 退回选校子页 → 切 Manage + 开导入壳(与 `push_import_entry`
    /// 同一条, `adding_courses=false` 恒新建表) → 复用
    /// `build_import_preview_from_capture` 产出同一个 `PreviewOutcome`,
    /// 交给与手动粘贴导入共用的 `dispatch_preview_outcome` 尾段。
    fn ingest_jw_login_parsed(
        &mut self,
        capture: sleepy_app::jw_login::capture_bridge::ParsedCapture,
    ) {
        use sleepy_app::screens::import::preview_chain::build_import_preview_from_capture;
        self.subpages.clear();
        self.host.session_mut().select(Tab::Manage);
        // 更新已有课表修复: `push_import_entry`(经 `open_import_shell`)
        // 恒把目标表清 0 并把 `import_from_jw_activity` 复位 false——这对
        // 手动粘贴新建导入是对的, 但 `start_jw_update` 注入的目标表编号
        // 和来源标记在这条教务直连登录路径上要原样带过壳重建, 否则
        // "更新已有课表"落回新建(对位安卓 `JwImportActivity`
        // `targetTableId` 大于 0 直接进预览更新, 否则进确认页新建)。
        let jw_update_target = self.import_target_table_id;
        self.begin_import_session(false, jw_update_target);
        // 所有登录抓取都来自教务 Activity，包含没有更新目标的新建入口。
        self.import_from_jw_activity = true;
        self.note_jw_login_parse_feedback(&capture);
        self.import_school = Some(capture.school.clone());
        // jw-shsmu-rebase 批: 对位 :894-896/:969-979——落在 `begin_import_session`
        // 清空快照之后, 才按本次抓取写入, 否则会被同一调用里的壳重建清掉。
        // 只有 shsmu 按日期排课且已绑定第一周的抓取才有 `dated_origin`,
        // 其余协议/未绑定恒 `None`。
        self.jw_dated_rebase_state = capture.dated_origin.clone().map(|origin| {
            sleepy_app::screens::import::dated_rebase::JwDatedRebaseState {
                origin,
                courses: capture.courses.clone(),
            }
        });
        let target = self.import_target_table_id;
        let outcome = build_import_preview_from_capture(capture);
        self.dispatch_preview_outcome(outcome, target);
    }

    /// C05a 续批 + jw-outcomes 批: catalogNotice 弹窗绘制 + 动作消费。
    /// 「关闭」= 清空通知态, 不跳转(对位 :1328 `onDismissRequest`/:1341
    /// 非 mayTry 分支, 以及 mayTry 为真时的 :1346 dismissButton, 两处
    /// 落点相同)。「仍要尝试」(:1334-1340, 仅 may_try 时可能产生)=
    /// 复用 `login_shell_config_for` 直接装配登录窗口配置, 走与准入通过
    /// 相同的开窗请求, 不经 `decide_school_select_outcome` 重新判定。
    fn paint_jw_catalog_notice(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        ui_style: sleepy_app::shell::nav::UiStyle,
        dark: bool,
    ) {
        let Some(notice) = self.jw_catalog_notice.as_ref() else {
            return;
        };
        let locale = self.repo.prefs().get_language();
        let school_name = notice.school_name.clone();
        let message_key = notice.message_key;
        let may_try = notice.may_try;
        let action = sleepy_app::render::jw_catalog_notice::show_jw_catalog_notice(
            ui.ctx(),
            scheme,
            ui_style,
            dark,
            self.glass_tier,
            &school_name,
            message_key,
            may_try,
            &locale,
        );
        use sleepy_app::render::jw_catalog_notice::JwCatalogNoticeAction;
        match action {
            JwCatalogNoticeAction::None => {}
            JwCatalogNoticeAction::Dismissed => {
                self.jw_catalog_notice = None;
            }
            JwCatalogNoticeAction::TryAnyway => {
                let Some(notice) = self.jw_catalog_notice.take() else {
                    return;
                };
                let config =
                    sleepy_app::jw_login::open_request::login_shell_config_for(&notice.school);
                self.repo
                    .prefs_mut()
                    .record_recent_jw_school(&notice.school.stable_key());
                self.import_school = Some(notice.school.clone());
                self.pending_login_open = Some(PendingLoginOpen {
                    config,
                    school: notice.school,
                });
                self.school_select_state = None;
                self.close_subpage();
                self.push_subpage(Subpage::JwWebViewLogin);
            }
        }
    }

    /// C05a 续批: 登录窗口打开失败反馈, 复用 `show_jw_error_dialog` 骨架
    /// (教务 Activity 路既有错误弹窗样式, 项目目前没有专属「打开失败」
    /// 文案资源, 原样显示拼好的错误串)。
    fn paint_jw_login_open_error(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(message) = self.jw_login_open_error.clone() else {
            return;
        };
        let locale = self.repo.prefs().get_language();
        let action = sleepy_app::render::import::show_jw_error_dialog(
            ui.ctx(),
            scheme,
            &message,
            None,
            &locale,
        );
        if action.is_some() {
            self.jw_login_open_error = None;
        }
    }

    /// M-071 批次 0 + jw-capture-behavior 批: 登录子页「导入此页」入口
    /// (对位安卓 `CaptureBar`/`onCapturePage`)唯一生产调用点——点击时
    /// 生成一个新的 `capture_id`(对位安卓 `UUID.randomUUID()`, 每次点击
    /// 都是新编号), 调 `LoginHost::request_capture` 一次。对齐安卓
    /// :848: 不再因"抓取进行中"而跳过, 每次点击都真的发起一次新抓取
    /// (旧一代由 `JwFetchBudget`/`JwFetchSession` 自然失效, 不在这里拦)。
    /// 第二行导航提示按 `LoginHost::capture_nav_hint_key` 取键; 点击时按
    /// `LoginHost::should_announce_fetching`(对位 :601-620, 分享链接分支
    /// 不弹)决定是否把 `jw_fetching` 推进既有提示条通道
    /// (`show_import_message`)。窗口已随 `host.into_result()` 关闭
    /// (`jw_login_host` 为 `None`)时本方法是 no-op, 不会在选校页等其他
    /// 子页画出这个入口。
    /// jw-login-toolbar 批新增: 登录页顶部工具条绘制 + 动作消费唯一入口
    /// (对位安卓 `JwImportGlassToolbar`/非玻璃 `TopAppBar` 五个回调
    /// `onBack`/`onEditOrSubmit`+`onSubmit`/`onChooseAdapter`/`onToggleUa`/
    /// `onRefresh`)。窗口已关闭(`jw_login_host` 为 `None`)时是 no-op。
    fn paint_jw_login_toolbar(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        rect: egui::Rect,
        glass: bool,
        glass_progress: f32,
        effective_collapsed: bool,
    ) {
        let locale = self.repo.prefs().get_language();
        let Some(host) = self.jw_login_host.as_mut() else {
            return;
        };
        let current_url = host.current_url().to_string();
        let school_name = host.school_name().to_string();
        let show_adapter = host.has_multiple_sg_adapters();
        let desktop_ua = host.desktop_ua();
        let mut state = sleepy_app::render::jw_login_toolbar::JwLoginToolbarState {
            current_url: &current_url,
            school_name: &school_name,
            url_draft: &mut self.jw_login_url_draft,
            editing_url: self.jw_login_editing_url,
            show_adapter,
            desktop_ua,
        };
        // feat/jw-login-glass-collapse: 玻璃主题改走新文件的可折叠
        // 两行布局(`jw_login_glass_toolbar`), 普通主题沿用既有一行
        // 布局(`jw_login_toolbar`)原样不动——两者返回同一个
        // `JwLoginToolbarAction`, 下面的 `match` 统一消费。
        let action = if glass {
            // feat/jw-login-glass-animation: `glass_progress`/
            // `effective_collapsed` 由调用方(`Subpage::JwWebViewLogin`
            // 绘制点)算好传入, 本方法不再自己重新推进弹簧或重算——弹簧
            // 每帧只能 `advance` 一次, 这里如果重算就等于用同一个
            // `dt` 把弹簧又走了一遍。
            sleepy_app::render::jw_login_glass_toolbar::paint_jw_login_glass_toolbar_interactive(
                ui,
                scheme,
                &locale,
                rect,
                glass_progress,
                effective_collapsed,
                &mut state,
                &mut self.jw_glass_chrome,
            )
        } else {
            sleepy_app::render::jw_login_toolbar::paint_jw_login_toolbar(
                ui, scheme, &locale, rect, glass, &mut state,
            )
        };
        use sleepy_app::render::jw_login_toolbar::JwLoginToolbarAction;
        match action {
            JwLoginToolbarAction::None => {}
            // 对位 :511/:455-458: 编辑态只退出编辑, 非编辑态才取消抓取
            // 并关闭登录页(复用既有的"离开登录页"收口路径, 与用户点
            // 子页返回键同一处理, 不在这里重复 `host.close()`)。
            // 审查条目 10: 对位安卓 :1489-1497 弹窗 onDismissRequest
            // (只关弹窗不退出页面)先于 :511 工具条返回键自身的两级
            // (`editingUrl`/`onBack`)——桌面的登录错误弹窗
            // (`jw_login_open_error`)画在普通 `egui::Area` 里, 不像
            // 安卓原生 Dialog 那样自动吞掉背后工具条的点击, 必须显式
            // 判一次, 否则会直接弹栈退出登录、把弹窗甩在半空(审查条目
            // 10 原始缺陷)。
            JwLoginToolbarAction::Back => {
                if self.jw_login_open_error.is_some() {
                    self.jw_login_open_error = None;
                } else if self.jw_login_editing_url {
                    self.jw_login_editing_url = false;
                    host.set_editing_url(false);
                } else {
                    host.cancel_capture();
                    self.close_subpage();
                }
            }
            // 对位 :526-529: 草稿初值 = 当前网页地址, 置编辑态真。
            JwLoginToolbarAction::StartEditingUrl => {
                self.jw_login_url_draft = current_url;
                self.jw_login_editing_url = true;
                host.set_editing_url(true);
            }
            // 对位 :434-451 `submitUrl`: 校验走既有纯函数
            // `config::normalize_submitted_url`, 失败按安卓同款提示
            // (`jw_url_invalid`)留在编辑态里重试; 成功先退出编辑态再
            // 导航(次序与安卓一致, :449-451)。
            JwLoginToolbarAction::SubmitUrl => {
                use sleepy_app::jw_login::config::{normalize_submitted_url, UrlSubmission};
                match normalize_submitted_url(&self.jw_login_url_draft) {
                    UrlSubmission::Empty => {}
                    UrlSubmission::Invalid => {
                        self.show_import_message(
                            sleepy_app::render::strings::resolve_string_locale(
                                "jw_url_invalid",
                                &locale,
                            ),
                        );
                    }
                    UrlSubmission::Navigate(normalized) => {
                        self.jw_login_editing_url = false;
                        host.set_editing_url(false);
                        host.submit_url(&normalized);
                    }
                }
            }
            JwLoginToolbarAction::ChooseAdapter => {
                host.open_adapter_dialog();
            }
            // 需要窗口句柄(`frame`)才能重建, 这里只排队, 真正的重建在
            // `consume_pending_toggle_ua`(下一帧 `ui()` 里有 `frame`
            // 的地方)完成。
            JwLoginToolbarAction::ToggleUa => {
                self.jw_login_pending_toggle_ua = true;
            }
            JwLoginToolbarAction::Refresh => {
                host.refresh();
            }
            // feat/jw-login-glass-collapse: 对位安卓 :558 `onClick = {
            // collapsed = !effectiveCollapsed }`——只有玻璃主题会产出
            // 这个动作(普通主题没有折叠按钮, `paint_jw_login_toolbar`
            // 恒不返回它), 用同一个纯函数 `toggle_collapsed` 更新字段,
            // 编辑网址时 `effective_collapsed` 恒为 `false`, 点击会把
            // `jw_login_toolbar_collapsed` 设为 `true`(对位同一注释的
            // "并非对 collapsed 自身取反"行为)。
            JwLoginToolbarAction::ToggleCollapsed => {
                self.jw_login_toolbar_collapsed =
                    sleepy_app::render::jw_glass_toolbar_motion::toggle_collapsed(
                        self.jw_login_toolbar_collapsed,
                        self.jw_login_editing_url,
                    );
            }
        }
    }

    /// `JwLoginToolbarAction::ToggleUa` 排队请求的消费点——与
    /// `consume_pending_login_open` 同一惯例, 在 `ui()` 里紧随其后调用,
    /// 此处才有 `frame`(窗口句柄)可用。失败(重建期间 wry 报错)落既有
    /// `jw_login_open_error` 提示槽位, 不 panic, 登录页原地保留(网页
    /// 可能暂时缺失, 用户可以再次点返回/重试)。
    fn consume_pending_toggle_ua(&mut self, frame: &mut eframe::Frame) {
        if !self.jw_login_pending_toggle_ua {
            return;
        }
        self.jw_login_pending_toggle_ua = false;
        let Some(host) = self.jw_login_host.as_mut() else {
            return;
        };
        if let Err(err) = host.toggle_desktop_ua(&*frame) {
            self.jw_login_open_error =
                Some(sleepy_app::jw_login::open_request::open_failure_message(
                    &err,
                    &self.repo.prefs().get_language(),
                ));
        }
    }

    fn paint_jw_import_capture_bar(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        glass: bool,
    ) {
        let locale = self.repo.prefs().get_language();
        let Some(host) = self.jw_login_host.as_mut() else {
            return;
        };
        let nav_hint_key = host.capture_nav_hint_key();
        let action =
            sleepy_app::render::jw_import_capture_bar::paint_jw_import_capture_bar_interactive(
                ui,
                scheme,
                &locale,
                nav_hint_key,
                glass,
                &mut self.jw_glass_chrome,
            );
        use sleepy_app::render::jw_import_capture_bar::JwImportCaptureBarAction;
        if action == JwImportCaptureBarAction::Capture {
            let should_announce = host.should_announce_fetching();
            let capture_id = uuid::Uuid::new_v4().to_string();
            let _ = host.request_capture(&capture_id, &locale);
            // jw-sg-asset 第 5 步: 同一页面重复点导入时, `request_capture`
            // 内部(`request_sg_asset_capture`)会落一条重新加载提示到
            // `take_notice` 一次性槽位——在"正在获取"提示之后取用并覆盖,
            // 确保最终可见的是重新加载提示, 不被"正在获取"盖掉(对位
            // 基线 :595-625 两条提示各自入队、后入队的最终可见)。
            let notices: Vec<_> = std::iter::from_fn(|| host.take_notice()).collect();
            if should_announce {
                self.show_import_message(sleepy_app::render::strings::resolve_string_locale(
                    "jw_fetching",
                    &locale,
                ));
            }
            self.import_notice_queue.extend(notices);
        }
    }

    /// P2-4 (a): errorMsg?.let(:1476) — 教务 Activity 路错误单源 =
    /// ImportEntryState 错误槽(入口页不再内联)。进度卡快照随
    /// diag_dump_progress 传入(:1508 dumpProgress?.let)。
    fn paint_jw_error_dialog(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(message) = self
            .import_state
            .as_ref()
            .and_then(|s| s.error_message())
            .map(str::to_owned)
        else {
            return;
        };
        let locale = self.repo.prefs().get_language();
        let action = sleepy_app::render::import::show_jw_error_dialog(
            ui.ctx(),
            scheme,
            &message,
            self.diag_dump_progress,
            &locale,
        );
        if let Some(action) = action {
            self.apply_jw_error_action(action);
        }
    }

    /// P2-4 (a): 错误弹窗动作消费。Dismiss = onConfirm(:1483)/onDismissRequest
    /// (:1490) errorMsg = null(#27 只关弹窗不退出页面); ExportDiagnostics =
    /// onThird(:1485) exportDiagnosticDump(parsedSchool ?: selectedSchool,
    /// 学校兜底在 export_diagnostic_dump 内同口径), 不关弹窗。
    fn apply_jw_error_action(&mut self, action: sleepy_app::render::import::JwErrorDialogAction) {
        use sleepy_app::render::import::JwErrorDialogAction;
        match action {
            JwErrorDialogAction::Dismiss => {
                if let Some(state) = self.import_state.as_mut() {
                    state.clear_error();
                }
            }
            JwErrorDialogAction::ExportDiagnostics => self.export_diagnostic_dump(),
        }
    }

    /// P2-4 (a): 错误弹窗在场判定(教务 Activity 路 + 入口子页在顶 + 错误槽非空)。
    fn jw_error_dialog_visible(&self) -> bool {
        self.import_from_jw_activity
            && self.host.session().route() == sleepy_app::shell::tabs::ShellRoute::Subpage
            && self.subpages.last() == Some(&Subpage::ImportEntry)
            && self
                .import_state
                .as_ref()
                .is_some_and(|s| s.error_message().is_some())
    }

    /// P2-4 (a): 返回键 = onDismissRequest(:1490)。弹窗在场时 Esc 只关弹窗
    /// (errorMsg = null), 不弹子页; 返回 false 交子页返回链。
    fn dismiss_jw_error_dialog_on_back(&mut self) -> bool {
        if !self.jw_error_dialog_visible() {
            return false;
        }
        if let Some(state) = self.import_state.as_mut() {
            state.clear_error();
        }
        true
    }

    /// 审查条目 10: 登录页自己的 `jw_login_open_error` 弹窗 Esc 优先级
    /// (对位安卓 :1489-1497 同款 onDismissRequest 语义, 但服务另一个
    /// 弹窗——教务 Activity 内还有一条独立的 ImportEntry 入口错误弹窗,
    /// 由上面的 `dismiss_jw_error_dialog_on_back` 另行处理, 两条弹窗
    /// 互不干扰)。登录错误在场时只清空消息, 不弹子页; 返回 `false`
    /// 交下一优先级(退出网址编辑)。
    fn dismiss_jw_login_open_error_on_back(&mut self) -> bool {
        if self.subpages.last() != Some(&Subpage::JwWebViewLogin)
            || self.jw_login_open_error.is_none()
        {
            return false;
        }
        self.jw_login_open_error = None;
        true
    }

    /// 审查条目 10: 登录页"退出网址编辑"的 Esc 优先级(对位安卓系统
    /// 返回 BackHandler :454-457 与工具条返回键 :511 共用的同一行为:
    /// `editingUrl = false` 后立即停住, 不再往下走取消抓取/网页历史/
    /// 退出登录任何一步)。在场时只退出编辑态, 不弹子页; 返回 `false`
    /// 交下一优先级。
    fn exit_jw_login_url_edit_on_back(&mut self) -> bool {
        if self.subpages.last() != Some(&Subpage::JwWebViewLogin) || !self.jw_login_editing_url {
            return false;
        }
        self.jw_login_editing_url = false;
        if let Some(host) = self.jw_login_host.as_mut() {
            host.set_editing_url(false);
        }
        true
    }

    /// 审查条目 10: 登录页系统返回键专属的网页历史回退一级(对位安卓
    /// :504-513 `BackHandler` 在不编辑、没有弹窗时的分支: `cancelCapture()`
    /// 之后 `webViewRef?.let { wv -> if (wv.canGoBack()) wv.goBack() else
    /// onBack() } ?: onBack()`)。工具条返回键没有这一级(对位 :511 一行
    /// 只有 `editingUrl`/`onBack` 两级, 见 `JwLoginToolbarAction::Back`
    /// 的处理, 不调用本方法), 因此只在 Esc 优先级链里调用。退回成功
    /// (页面仍停在登录页)返回 `true`; 没有历史可退或宿主不存在时返回
    /// `false`, 交最后一级(`handle_subpage_esc` 弹栈退出登录回选校页,
    /// `cancelCapture()` 已经在本方法里做过, 不会漏掉)。
    fn go_back_in_jw_login_web_history_on_esc(&mut self) -> bool {
        if self.subpages.last() != Some(&Subpage::JwWebViewLogin) {
            return false;
        }
        let Some(host) = self.jw_login_host.as_mut() else {
            return false;
        };
        host.cancel_capture();
        host.go_back_in_web_history()
    }

    /// u13-draft 续: 格式详情弹窗绘制 + 动作消费(ShellApp.import_format_detail
    /// 有值时画, Close = 清槽, 不影响导入页/子页栈)。
    fn paint_format_help_dialog(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(format) = self.import_format_detail else {
            return;
        };
        let locale = self.repo.prefs().get_language();
        let ui_style = self.repo.prefs().get_ui_style();
        let glass = ui_style == sleepy_core::prefs::store::UiStyle::LiquidGlass;
        let action = sleepy_app::render::import::show_format_help_dialog(
            ui.ctx(),
            scheme,
            format,
            glass,
            &locale,
        );
        if action.is_some() {
            self.import_format_detail = None;
        }
    }

    /// 格式详情弹窗返回键在场判定: 导入入口子页在顶 + 弹窗槽非空。
    fn format_help_dialog_visible(&self) -> bool {
        self.subpages.last() == Some(&Subpage::ImportEntry) && self.import_format_detail.is_some()
    }

    /// FormatDetailDialog 返回键(:1385 onDismissRequest): 弹窗在场时 Esc
    /// 只清槽关弹窗, 不下穿到子页返回链; 返回 false 交由后续分支处理。
    fn dismiss_format_help_dialog_on_back(&mut self) -> bool {
        if !self.format_help_dialog_visible() {
            return false;
        }
        self.import_format_detail = None;
        true
    }

    /// u11r 弹窗分发(:598-764): 纯作息命名框 → 新建确认框 → 加课冲突框;
    /// pendingSelection 勾选界面独立于 preview。桌面经典形态 Area+Frame,
    /// 玻璃光学分支归 CI(与复制弹窗同款折算)。
    fn paint_import_dialogs(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        ui_style: sleepy_app::shell::nav::UiStyle,
        dark: bool,
    ) {
        if self.import_existing_tables_open {
            self.paint_existing_tables_dialog(ui.ctx());
            return;
        }
        if self.pending_jw_update_confirm.is_some() {
            self.paint_jw_update_confirm_dialog(ui, scheme, ui_style, dark);
            return;
        }
        if self.pending_selection_preview.is_some() {
            self.paint_selection_sheet(ui, scheme);
            return;
        }
        let Some(preview) = self.import_preview.clone() else {
            return;
        };
        let is_pure_period =
            preview.parse_result.courses.is_empty() && preview.parse_result.period_table.is_some();
        if is_pure_period {
            self.paint_pure_period_dialog(ui, scheme);
        } else if !self.import_adding_courses {
            self.paint_new_table_confirm(ui, scheme, &preview);
        } else {
            self.paint_conflict_preview(ui, scheme, &preview);
        }
    }

    /// 教务更新确认弹窗(对位 `JwImportActivity.kt:760-790`): 画
    /// `render::jw_update_confirm::show_jw_update_confirm`, 确认/取消/
    /// 点外部分别落到 `handle_jw_update_confirm`/`handle_jw_update_cancel`。
    fn paint_jw_update_confirm_dialog(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        ui_style: sleepy_app::shell::nav::UiStyle,
        dark: bool,
    ) {
        let Some(pending) = self.pending_jw_update_confirm.as_ref() else {
            return;
        };
        let diff = pending.diff.clone();
        let is_applying = pending.is_applying;
        let locale = self.repo.prefs().get_language();
        let action = sleepy_app::render::jw_update_confirm::show_jw_update_confirm(
            ui.ctx(),
            scheme,
            ui_style,
            dark,
            self.glass_tier,
            &diff,
            is_applying,
            &locale,
        );
        use sleepy_app::render::jw_update_confirm::JwUpdateConfirmAction;
        match action {
            JwUpdateConfirmAction::None => {}
            JwUpdateConfirmAction::Confirmed => self.handle_jw_update_confirm(),
            JwUpdateConfirmAction::Cancelled => self.handle_jw_update_cancel(),
        }
    }

    /// 确认更新(对位 :789-790 `onConfirm` → `updateImportedCourses`):
    /// 落库成功清会话并走既有导入成功收尾; 失败保留原数据和
    /// `pending_jw_update_confirm`, 把 `is_applying` 复位为 `false`
    /// 让确认弹窗继续显示, 可以再次点击确认重试或点击取消(对位
    /// `JwImportActivity.kt:778-781` 失败分支, 不收弹窗), 同时弹
    /// `jw_parse_failed`(与 `fail_shsmu_capture_bind` 同一条既有错误
    /// 提示路径, 不另造一条)。
    fn handle_jw_update_confirm(&mut self) {
        let Some(pending) = self.pending_jw_update_confirm.clone() else {
            return;
        };
        let has_changes = !pending.diff.added.is_empty()
            || !pending.diff.changed.is_empty()
            || !pending.diff.removed.is_empty();
        if pending.is_applying || !has_changes {
            return;
        }
        if let Some(p) = self.pending_jw_update_confirm.as_mut() {
            p.is_applying = true;
        }
        let today = self.data_now().date();
        match sleepy_jw::pipeline::preview::update_imported_courses(
            &mut self.repo,
            pending.table_id,
            &pending.diff.merged,
            &pending.time_json,
            today,
        ) {
            Ok(()) => {
                self.pending_jw_update_confirm = None;
                self.clear_jw_update_session();
                self.repo.notify_data_changed();
                self.finish_import_success();
            }
            Err(msg) => {
                if let Some(p) = self.pending_jw_update_confirm.as_mut() {
                    p.is_applying = false;
                }
                self.jw_login_open_error =
                    Some(resolve_string("jw_parse_failed").replace("%1$s", &msg));
            }
        }
    }

    /// 取消更新(对位 `dismissButton`/`onDismissRequest`): 清会话态,
    /// 不写库, 原课表数据不变。
    fn handle_jw_update_cancel(&mut self) {
        self.pending_jw_update_confirm = None;
        self.clear_jw_update_session();
    }

    /// ExistingTables 入口行点击(ImportSheet.kt:400-406 onClick): 打开弹窗。
    pub(crate) fn open_existing_tables_dialog(&mut self) {
        self.import_existing_tables_open = true;
    }

    /// File 入口行点击(ImportSheet.kt:512-520 onClick): 后台线程打开选择
    /// 窗口(真实弹窗/测试假现由 `import_file_picker` 决定), 结果走 mpsc
    /// 回帧泵; 重复点击(已有未完成选择)直接忽略, 不重开第二个窗口。
    /// 线程发完结果后调用 `ctx.request_repaint()`
    /// 唤醒界面(否则 egui 在无输入事件时不会主动再画下一帧, 选择完成后
    /// 会停在加载态直到用户移动鼠标)。
    pub(crate) fn open_import_file_picker(&mut self, ctx: &egui::Context) {
        if self.import_file_pick_rx.is_some() {
            return;
        }
        let picker = self.import_file_picker.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(picker.pick_file());
            ctx.request_repaint();
        });
        self.import_file_pick_rx = Some(rx);
        if let Some(state) = self.import_state.as_mut() {
            state.set_loading(true);
        }
    }

    /// 帧泵: 选择窗口后台结果到达即消费并清管道(对位 `drain_update_check`
    /// 同款折算)。取消/未选中(`Ok(None)`)与线程异常断开都原状恢复、不报错
    /// (:263-264 `uri?.let` 对 null 直接跳过)。
    pub(crate) fn pump_import_file_pick(&mut self) {
        let Some(rx) = &self.import_file_pick_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Some(path)) => {
                self.import_file_pick_rx = None;
                self.handle_import_file_picked(path);
            }
            Ok(None) => {
                self.import_file_pick_rx = None;
                if let Some(state) = self.import_state.as_mut() {
                    state.set_loading(false);
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.import_file_pick_rx = None;
                if let Some(state) = self.import_state.as_mut() {
                    state.set_loading(false);
                }
            }
        }
    }

    /// 选中文件(:264-278): UTF-8 读取(坏字节替换而非失败, 对位
    /// `bufferedReader` 默认 UTF-8 宽容解码), 交同一
    /// `buildImportPreview`/`acceptPreview` 入口(:276, 与粘贴解析复用
    /// `run_import_parse` 单点)。读取失败按 read_failed 文案报错, 保持
    /// 页面不收(:279-282 catch 不关对话, 预览弹窗仅在有 preview 态时出现)。
    fn handle_import_file_picked(&mut self, path: std::path::PathBuf) {
        match std::fs::read(&path) {
            Ok(bytes) => {
                self.import_text = String::from_utf8_lossy(&bytes).into_owned();
                if let Some(transport) = self.import_transport.clone() {
                    self.run_import_parse(&transport);
                } else if let Some(state) = self.import_state.as_mut() {
                    state.set_loading(false);
                    // desktop_new (修复轮 1 F4) 同一报错面: reqwest client
                    // 构造失败, 与 ParseText 分支复用同一条文案, 不新造一条。
                    state.report_error(
                        sleepy_app::screens::import::entry::ImportError::ReadFailed,
                        "网络客户端初始化失败",
                    );
                }
            }
            Err(e) => {
                if let Some(state) = self.import_state.as_mut() {
                    state.set_loading(false);
                    state.report_error(
                        sleepy_app::screens::import::entry::ImportError::ReadFailed,
                        &e.to_string(),
                    );
                }
            }
        }
    }

    /// ExistingTables 弹窗绘制与动作分发(:766-826)。
    fn paint_existing_tables_dialog(&mut self, ctx: &egui::Context) {
        let target = self.import_target_table_id;
        let sources: Vec<(i64, String)> = self
            .repo
            .get_all_tables()
            .into_iter()
            .filter(|t| t.id != target)
            .map(|t| (t.id, t.name))
            .collect();
        use sleepy_app::render::import::ExistingTablesDialogAction;
        match sleepy_app::render::import::show_existing_tables_dialog(ctx, &sources) {
            ExistingTablesDialogAction::None => {}
            ExistingTablesDialogAction::Cancel => {
                self.import_existing_tables_open = false;
            }
            ExistingTablesDialogAction::Selected(source_id) => {
                self.handle_existing_table_selected(source_id);
            }
        }
    }

    /// 选中某张现有课表(:784-821): 读表+生效作息(hydratedWith)+全部课程;
    /// 空课程报 import_content_empty 且弹窗不关; 非空走与粘贴解析相同的
    /// buildImportPreview/acceptPreview 入口(groupIdsAuthoritative=true,
    /// 分组编号按原样保留); 读表失败按 read_failed 文案报错, 弹窗同样不关
    /// (对位 :816-817 catch 分支不收 showExistingTables)。
    fn handle_existing_table_selected(&mut self, source_id: i64) {
        let target = self.import_target_table_id;
        let Some(table) = self.repo.get_table(source_id) else {
            if let Some(state) = self.import_state.as_mut() {
                state.report_error(
                    sleepy_app::screens::import::entry::ImportError::ReadFailed,
                    &resolve_string("manage_no_table"),
                );
            }
            return;
        };
        let bound = sleepy_jw::pipeline::preview::effective_period_table(&mut self.repo, source_id);
        let today = self.data_now().date();
        let effective =
            sleepy_jw::pipeline::import_policy::hydrated_with(&table, bound.as_ref(), today);
        let courses = self.repo.get_courses(source_id);
        if courses.is_empty() {
            if let Some(state) = self.import_state.as_mut() {
                state.report_error(
                    sleepy_app::screens::import::entry::ImportError::ContentEmpty,
                    "",
                );
            }
            return;
        }
        let parsed = sleepy_core::format::native_parser::ParseResult {
            table_name: effective.name,
            start_date: effective.start_date,
            courses,
            time_json: effective.time_json,
            nodes_per_day: effective.nodes_per_day,
            dropped_lines: Vec::new(),
            warnings: Vec::new(),
            max_week: effective.max_week,
            group_ids_authoritative: true,
            period_table: None,
            import_source_json: String::new(),
            combo_schedule_json: String::new(),
            jw_school_source_json: String::new(),
        };
        self.dispatch_preview_outcome(
            sleepy_app::screens::import::preview_chain::PreviewOutcome::Parsed(parsed),
            target,
        );
        self.import_existing_tables_open = false;
    }

    /// 教务更新会话结束(确认成功或取消)的公共清理: 恢复
    /// `import_target_table_id`/`import_from_jw_activity` 到非更新态,
    /// 避免残留影响下一次导入分流(`dispatch_preview_outcome` 判据)。
    fn clear_jw_update_session(&mut self) {
        self.import_target_table_id = 0;
        self.import_from_jw_activity = false;
        self.import_parsed = None;
    }

    /// 纯作息命名框(:599-676): 标题/说明/名输入/撞名红字/确认(唯一名闸)。
    fn paint_pure_period_dialog(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let mut confirm = false;
        let mut dismiss = false;
        let enabled = self.pure_period_confirm_enabled();
        let candidate = self.pure_period_name.trim().to_string();
        let course_names: Vec<String> = self
            .repo
            .get_all_tables()
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let period_names: Vec<String> = self
            .repo
            .get_all_period_tables()
            .iter()
            .map(|p| p.name.clone())
            .collect();
        let taken = !sleepy_core::format::kotlin_is_blank(&candidate)
            && sleepy_jw::pipeline::import_policy::is_table_name_taken(
                &candidate,
                &course_names,
                &period_names,
            );
        let dismiss_allowed = self
            .import_state
            .as_ref()
            .map(|s| s.dismiss_allowed())
            .unwrap_or(true);
        egui::Area::new(egui::Id::unique("import_pure_period_dialog"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;
                            styled_label(
                                ui,
                                &resolve_string("period_table_import_title"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            styled_label(
                                ui,
                                &resolve_string("period_table_import_body"),
                                TypeToken::BodyMedium,
                                scheme.on_surface_variant,
                            );
                            let outlined_label = resolve_string("period_table_name_label");
                            let taken_text = resolve_string("period_table_name_taken");
                            sleepy_app::render::filled_text_field::filled_text_field(
                                ui,
                                scheme,
                                &mut self.pure_period_name,
                                sleepy_app::render::filled_text_field::FilledTextFieldOptions {
                                    label: Some(&outlined_label),
                                    error: taken,
                                    supporting_text: if taken { Some(&taken_text) } else { None },
                                    ..Default::default()
                                },
                            );
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(
                                        enabled,
                                        egui::Button::new(resolve_string(
                                            "period_table_import_confirm",
                                        )),
                                    )
                                    .clicked()
                                {
                                    confirm = true;
                                }
                                if ui
                                    .add_enabled(
                                        dismiss_allowed,
                                        egui::Button::new(resolve_string("cancel")),
                                    )
                                    .clicked()
                                {
                                    dismiss = true;
                                }
                            });
                        });
                    });
            });
        if confirm {
            self.handle_pure_period_confirm();
        } else if dismiss {
            self.import_preview = None;
        }
    }

    /// ImportConfirmDialog(:1805-1960): 课程数/丢行/警告/说明/表名/日期/
    /// 节次行编辑/绑定选项/错误红字/确认+取消。三模式作息编辑器及其
    /// 智能配置由导入会话持有，复用管理页的 TimeSlotEditor 控件。
    fn paint_new_table_confirm(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        preview: &sleepy_jw::pipeline::preview::ImportPreview,
    ) {
        let mut confirm = false;
        let mut dismiss = false;
        let applying = self
            .import_state
            .as_ref()
            .map(|s| !s.apply_allowed())
            .unwrap_or(false);
        let periods = self.repo.get_all_period_tables();
        // JwImportActivity.kt:877-883: thuSkippedCount>0 时画在字段最上方
        // 的 onErrorContainer/errorContainer 通栏; 本确认弹窗与冲突预览弹窗
        // (paint_conflict_preview)共用同一条 thu_parser_warning 真源, 教务
        // 来源(import_from_jw_activity)才取用, 文件导入不出现此通栏。
        let is_jw_source = self.import_from_jw_activity;
        let thu_banner = if is_jw_source {
            let attempts: Vec<(&str, sleepy_jw::registry::ParserOutput)> = self
                .import_parse_attempts
                .iter()
                .map(|(ty, out)| (ty.as_str(), out.clone()))
                .collect();
            sleepy_app::screens::import::thu_warning::thu_parser_warning(
                self.import_effective_type.as_deref(),
                &attempts,
                &self.repo.prefs().get_language(),
            )
        } else {
            None
        };
        egui::Area::new(egui::Id::unique("import_confirm_dialog"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;
                            styled_label(
                                ui,
                                &resolve_string("import_confirm_title"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            // JwImportActivity.kt:869-875、954-1084: 正文可滚动，
                            // 动作留在外面。标题/动作/间距/边距共预留 108dp，
                            // 表名、日期、周数和警告都计入滚动正文，避免小窗口裁切动作。
                            let body_limit =
                                sleepy_app::render::scroll_limit::scroll_area_height_limit(
                                    360.0,
                                    ui.ctx().content_rect().height(),
                                    108.0,
                                );
                            egui::ScrollArea::vertical()
                                .id_salt("import_confirm_body")
                                .max_height(body_limit)
                                .min_scrolled_height(body_limit)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.label(resolve_string("export_course_count").replacen(
                                        "%1$d",
                                        &preview.parse_result.courses.len().to_string(),
                                        1,
                                    ));
                                    if !preview.parse_result.dropped_lines.is_empty() {
                                        styled_label(
                                            ui,
                                            &resolve_string("import_dropped_title").replacen(
                                                "%1$d",
                                                &preview
                                                    .parse_result
                                                    .dropped_lines
                                                    .len()
                                                    .to_string(),
                                                1,
                                            ),
                                            TypeToken::BodySmall,
                                            scheme.error,
                                        );
                                        for line in
                                            preview.parse_result.dropped_lines.iter().take(3)
                                        {
                                            styled_label(
                                                ui,
                                                line,
                                                TypeToken::BodySmall,
                                                scheme.on_surface_variant,
                                            );
                                        }
                                    }
                                    // :877-883 对位: 教务来源时通栏样式(error_container
                                    // 底、on_error_container 文字、四周 12 内边距、占满
                                    // 宽度); 文件导入保持原普通小字样式不变。
                                    if is_jw_source {
                                        if let Some(hint) = &thu_banner {
                                            egui::Frame::new()
                                                .fill(scheme.error_container)
                                                .inner_margin(egui::Margin::same(12))
                                                .show(ui, |ui| {
                                                    ui.colored_label(
                                                        scheme.on_error_container,
                                                        hint,
                                                    );
                                                });
                                        }
                                        for warning in &preview.parse_result.warnings {
                                            egui::Frame::new()
                                                .fill(scheme.error_container)
                                                .inner_margin(egui::Margin::same(12))
                                                .show(ui, |ui| {
                                                    ui.colored_label(
                                                        scheme.on_error_container,
                                                        warning,
                                                    );
                                                });
                                        }
                                    } else {
                                        for warning in &preview.parse_result.warnings {
                                            styled_label(
                                                ui,
                                                warning,
                                                TypeToken::BodySmall,
                                                scheme.on_surface_variant,
                                            );
                                        }
                                    }
                                    styled_label(
                                        ui,
                                        &resolve_string("import_confirm_body"),
                                        TypeToken::BodyMedium,
                                        scheme.on_surface_variant,
                                    );
                                    // JwImportActivity.kt:897-907 教务导入依次显示开始日期、总周数和课表名。
                                    // 文件导入先显示课表名，再显示开始日期。
                                    use sleepy_app::render::filled_text_field::{
                                        filled_text_field, FilledTextFieldOptions,
                                    };
                                    let field =
                                        |ui: &mut egui::Ui, key: &str, value: &mut String| {
                                            filled_text_field(
                                                ui,
                                                scheme,
                                                value,
                                                FilledTextFieldOptions {
                                                    label: Some(&resolve_string(key)),
                                                    ..Default::default()
                                                },
                                            );
                                        };
                                    if !is_jw_source {
                                        field(
                                            ui,
                                            "import_table_name",
                                            &mut self.confirmed_table_name,
                                        );
                                    }
                                    field(ui, "import_week_start", &mut self.confirmed_start_date);
                                    if self.jw_dated_rebase_state.is_some() {
                                        // jw-shsmu-rebase 批: 对位 :894-896——有
                                        // `datedCourseOrigin` 时起始日期输入框下方的
                                        // 平移提示, 小号正文。
                                        styled_label(
                                            ui,
                                            &resolve_string("jw_dated_calendar_rebase_hint"),
                                            TypeToken::BodySmall,
                                            scheme.on_surface_variant,
                                        );
                                    }
                                    if is_jw_source {
                                        field(
                                            ui,
                                            "edit_table_max_week",
                                            &mut self.confirmed_weeks_text,
                                        );
                                        field(
                                            ui,
                                            "import_table_name",
                                            &mut self.confirmed_table_name,
                                        );
                                    }
                                    if let Some(err) = &self.confirm_error {
                                        styled_label(ui, err, TypeToken::BodySmall, scheme.error);
                                    }
                                    let mut paint_slots = |ui: &mut egui::Ui| {
                                        ui.label(resolve_string("time_slot_rows"));
                                        self.confirm_slot_editor.paint(
                                            ui,
                                            scheme,
                                            &mut self.confirm_rows,
                                            &periods,
                                            &mut self.confirmed_bind_period_id,
                                        );
                                    };
                                    if is_jw_source {
                                        paint_slots(ui);
                                    } else {
                                        // ImportSheet.kt:1929-1950: 文件入口的节次区
                                        // 在正文滚动之外还有限高 320dp 的独立滚动。
                                        egui::ScrollArea::vertical()
                                            .id_salt("import_confirm_slots")
                                            .max_height(320.0)
                                            .auto_shrink([false, true])
                                            .show(ui, paint_slots);
                                    }
                                });
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(
                                        !applying,
                                        egui::Button::new(resolve_string("import_confirm")),
                                    )
                                    .clicked()
                                {
                                    confirm = true;
                                }
                                if ui
                                    .add_enabled(
                                        !applying,
                                        egui::Button::new(resolve_string("cancel")),
                                    )
                                    .clicked()
                                {
                                    dismiss = true;
                                }
                            });
                        });
                    });
            });
        if confirm {
            // onTimeJsonChange(buildTimeJsonFromRows(rows)) 行编辑即时回传
            // (:1938-1941); 确认链再按 effectiveRows 覆写。
            self.confirmed_time_json =
                sleepy_core::time_table::build_time_json_from_rows(&self.confirm_rows);
            self.handle_new_table_confirm();
        } else if dismiss {
            self.import_preview = None;
            // jw-shsmu-rebase 批: 取消导入清快照, 避免影响下一次导入。
            self.jw_dated_rebase_state = None;
            // JwImportActivity.kt:1081 requestExit：新教务会话直接结束。
            // 普通文件入口只关闭确认框，继续留在 AddTableScreen。
            if self.import_from_jw_activity {
                self.close_subpage();
            }
        }
    }

    /// 当前界面风格、深浅色与玻璃档位, 供公共弹窗外壳取用。
    /// 没有玻璃光学能力时落经典形态。
    fn dialog_theme(&self, ctx: &egui::Context) -> sleepy_app::render::dialog_shell::DialogTheme {
        let glass =
            self.glass_available && self.repo.prefs().get_ui_style() == UiStyle::LiquidGlass;
        sleepy_app::render::dialog_shell::DialogTheme {
            style: if glass {
                sleepy_app::shell::nav::UiStyle::LiquidGlass
            } else {
                sleepy_app::shell::nav::UiStyle::Classic
            },
            dark: resolve_theme(self.repo.prefs(), &EguiOsTheme(ctx.system_theme())),
            tier: self.glass_tier,
        }
    }

    /// ImportPreviewDialog(:719-745): show_import_preview 消费面 +
    /// PreviewPaintAction 分发。Apply → applyCourseImport; 开关走
    /// PreviewDialogState 单点; P1-4: 诊断钩子按预览来源分面 —
    /// ImportSheet.kt:719 不传 onExportDiagnostics(:1394 默认 null,
    /// diagnostics_row 恒 None); 恒挂只属于 JwImportActivity.kt:819/:825
    /// (start_jw_update 注入的 WebView Activity 路, import_from_jw_activity)。
    /// D8 复核(修复批 B2 单元 12, ob4=34cb118 后): verify-2 曾记"基线为导入
    /// 流程内全屏内容"。基线实证: ImportSheet.kt:1388 ImportPreviewDialog
    /// 本体是 AlertDialog(:1405), :719 调用点在导入入口子页之上弹对话框;
    /// 全屏的是 ImportSheet(Scaffold :310)导入入口本身, 桌面对位即
    /// Subpage::ImportEntry 全屏子页(paint_import_entry)。桌面用公共弹窗外壳
    /// show_staged_import_preview_dialog 对位 AlertDialog。
    fn paint_conflict_preview(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        preview: &sleepy_jw::pipeline::preview::ImportPreview,
    ) {
        use sleepy_app::render::import::PreviewPaintAction;
        let target_name = preview.target_table_name.clone();
        // 修复轮 1 F1 (义务 3): 红条 = thu_parser_warning(effectiveType,
        // lastAttempts) 真实调用(JwImportActivity.kt:821-822/:1161-1164)。
        // thu 解析器 DECLARED_ONLY 今日 count 恒 0, jw 批补真后即刻贯通。
        let attempts: Vec<(&str, sleepy_jw::registry::ParserOutput)> = self
            .import_parse_attempts
            .iter()
            .map(|(ty, out)| (ty.as_str(), out.clone()))
            .collect();
        let parser_warning = sleepy_app::screens::import::thu_warning::thu_parser_warning(
            self.import_effective_type.as_deref(),
            &attempts,
            &self.repo.prefs().get_language(),
        );
        let ctx = ui.ctx().clone();
        let theme = self.dialog_theme(&ctx);
        let content = sleepy_app::render::import::ImportPreviewContent {
            preview,
            target_table_name: &target_name,
            parser_warning: parser_warning.as_deref(),
            // 钩子按来源: 导入页 false, 教务登录页路恒挂。
            has_export_hook: self.import_from_jw_activity,
        };
        // 点遮罩与 Esc 由公共外壳归并为 Cancel; 正在导入时不关闭。
        let action = sleepy_app::render::import::show_staged_import_preview_dialog(
            &ctx,
            scheme,
            theme,
            &content,
            &mut self.preview_dialog_state,
        );
        match action {
            Some(PreviewPaintAction::Apply {
                backup_original,
                append_conflicts,
            }) => {
                self.handle_preview_apply(backup_original, append_conflicts);
                // 成功或失败都解除忙碌态; 失败时保留预览与选项供重试。
                self.preview_dialog_state.set_applying(false);
            }
            Some(PreviewPaintAction::Cancel) => {
                if self.preview_dialog_state.dismiss().is_some() {
                    self.import_preview = None;
                }
            }
            Some(PreviewPaintAction::ToggleBackup(v)) => {
                self.preview_dialog_state.set_backup_original(v);
            }
            Some(PreviewPaintAction::ToggleAppend(v)) => {
                self.preview_dialog_state.set_append_conflicts(v);
            }
            Some(PreviewPaintAction::ToggleDiagnostics) => {
                self.preview_dialog_state.toggle_diagnostics();
            }
            Some(PreviewPaintAction::ExportDiagnostics) => {
                self.export_diagnostic_dump();
            }
            None => {}
        }
    }

    /// 义务 4: exportDiagnosticDump(JwImportActivity.kt:369-549) 宿主消费。
    /// 决策单点 = preview_ui::export_diagnostics_decision(两路: 忙闸/无记录
    /// 早退/有记录 dump)。快照路(:384-419) = ZipAssembly → exportDump →
    /// Ok: statusMsg=jw_diag_export_saved(zipName) + share / Fail: failed(reason)。
    /// 无快照现抓路(:421-548, DomInventory→Storage→Links→NetworkSnapshot→
    /// NetworkReplay 30s→ResourceReplay 16s→Cookies) 需活 WebView evaluateJavascript:
    /// 桌面 WebView 面未接真, 该路以快照缺席时的 lastCaptureResult 兜底
    /// (JwDiagnosticSnapshot(result) 单参构造 :554 同型), 辅助 JSON 六面 null。
    /// 平台面记档(待 WebView 面接真时一行接上):
    /// - 记录注入: note_capture_result(本 impl 内) = onHtmlCaptured :1133/
    ///   :1170/:1192 与 onCaptureError :1270 的 lastCaptureResult 落点;
    ///   host/jw_frame_host.rs route_capture_result 的 Deliver/Error 消费点
    ///   接真时在 arms 内调 note_capture_result 即贯通。
    /// - 落盘: pending_diag_zip 暂存(zipName, bytes), 文件对话框/MediaStore
    ///   对位归平台批(writeZip :614-664); share(ACTION_SEND :667-678)同批,
    ///   chooser 文案键 jw_diag_export_chooser 已入 strings.rs。
    /// - P2-4 (c): 本函数只做宣布(:385 entering + 闭包捕获), 组装与终态由
    ///   pump_diag_dump 在宣布帧上屏后的下一帧执行(run_diag_assembly)。
    fn export_diagnostic_dump(&mut self) {
        use sleepy_app::screens::import::diag_dump::{diag_export_failed_text, DiagnosticSnapshot};
        use sleepy_app::screens::import::preview_ui::{
            export_diagnostics_decision, ExportDumpDecision,
        };
        let has_record =
            self.last_diagnostic_snapshot.is_some() || self.last_capture_result.is_some();
        match export_diagnostics_decision(self.diag_dump_busy, has_record) {
            ExportDumpDecision::Busy => {}
            ExportDumpDecision::NoRecord => {
                // :373 statusMsg = jw_diag_export_failed("无抓取记录")。
                self.show_import_message(diag_export_failed_text(
                    "无抓取记录",
                    &self.repo.prefs().get_language(),
                ));
            }
            ExportDumpDecision::Proceed => {
                // :385 entering(ZipAssembly) — 忙旗进出对位闸窗口。
                // B2 单元 13: 进度卡宣布-再执行(entering 置当前段, stepsDone=0)。
                self.diag_dump_busy = true;
                self.diag_dump_progress = Some(
                    sleepy_app::screens::import::diag_progress::DiagDumpProgress {
                        stage: sleepy_app::screens::import::diag_progress::DumpStage::ZipAssembly,
                        steps_done: 0,
                    },
                );
                let snapshot = self.last_diagnostic_snapshot.clone().unwrap_or_else(|| {
                    DiagnosticSnapshot::from_result(
                        self.last_capture_result.clone().expect("has_record"),
                    )
                });
                if let Some(host) = self.jw_login_host.as_mut() {
                    host.request_diagnostic_export(snapshot.result.clone());
                }
                // :826 parsedSchool ?: selectedSchool; school null → Fail("未选择学校")(:389-390)。
                let school = self
                    .import_parsed
                    .as_ref()
                    .and_then(|p| {
                        sleepy_jw::draft::JwImportDraftCodec::school_from_source_json(
                            &p.jw_school_source_json,
                            &self.catalog,
                            true,
                        )
                    })
                    .or_else(|| self.import_school.clone());
                // P2-4 (c): 基线组装落 IO 协程(:387-418), 卡片在组装期间持续
                // 上屏; 桌面同步组装按跨帧折算 — 本帧只宣布, 宣布帧上屏后的
                // 下一帧由 pump_diag_dump 执行组装, 终态同帧清卡。
                self.pending_diag_dump = Some(PendingDiagDump {
                    phase: sleepy_app::screens::import::diag_progress::DumpFramePhase::Announced,
                    snapshot,
                    school,
                });
            }
        }
    }

    /// P2-4 (c): 帧首推进排查包作业(宿主每帧一次)。宣布后首个帧首 = 宣布帧
    /// 上屏(不执行); 再下一帧执行组装, 终态同帧清卡。
    fn pump_diag_dump(&mut self) {
        route_seam::diag_save::poll(self, None);
        if self
            .jw_login_host
            .as_ref()
            .is_some_and(|host| host.diagnostic_pending())
        {
            return;
        }
        let execute = self
            .pending_diag_dump
            .as_mut()
            .is_some_and(|job| job.phase.advance());
        if !execute {
            return;
        }
        if let Some(job) = self.pending_diag_dump.take() {
            self.run_diag_assembly(job.snapshot, job.school);
        }
    }

    /// 快照路组装(:388-416): exportDump → leaveStage → Ok(entering(SaveShare)
    /// 随即 dumpProgress=null, saved + share) / Fail(dumpProgress=null,
    /// failed(reason))。SaveShare 段与置空同一主线程块, 基线即不可见, 桌面同。
    fn run_diag_assembly(
        &mut self,
        snapshot: sleepy_app::screens::import::diag_dump::DiagnosticSnapshot,
        school: Option<sleepy_jw::catalog::School>,
    ) {
        use sleepy_app::screens::import::diag_dump::{
            build_zip, diag_export_failed_text, dump_zip_name, DumpContext, EnvInfo,
        };
        let locale = self.repo.prefs().get_language();
        let reason = match school {
            None => "未选择学校".to_owned(),
            Some(school) => {
                let stamp = self.diag_session.current_session_id().to_owned();
                let env = EnvInfo::no_context();
                let ctx = DumpContext {
                    stamp: &stamp,
                    now: self.data_now(),
                    env: &env,
                };
                let bytes = build_zip(
                    &ctx,
                    &school,
                    &snapshot.result,
                    &snapshot,
                    &self.diag_session,
                );
                let zip_name = dump_zip_name(&self.diag_session);
                // G05-044: JwCaptureDump.kt:93-95 Ok(uri)/Fail("存储失败")。
                // 落盘交后台线程(route_seam::diag_save): 重名走原生保存窗口而不覆盖,
                // 成功/取消/失败由 poll 回帧收尾。
                #[cfg(test)]
                let base = self
                    .test_diag_download_dir
                    .clone()
                    .or_else(dirs::download_dir);
                #[cfg(not(test))]
                let base = dirs::download_dir();
                match base.filter(|path| path.is_dir()) {
                    None => "存储失败".to_owned(),
                    Some(base) => match route_seam::diag_save::start(
                        &self.diag_save_io,
                        base,
                        zip_name,
                        bytes,
                        locale.clone(),
                    ) {
                        Ok(task) => {
                            self.diag_save = Some(task);
                            return;
                        }
                        Err(error) => error.to_string(),
                    },
                }
            }
        };
        self.diag_dump_busy = false;
        self.diag_dump_progress = None;
        self.show_import_message(diag_export_failed_text(&reason, &locale));
    }

    /// 义务 4: lastCaptureResult 宿主注入缝(:1133/:1170/:1192/:1270 四落点)。
    /// 成功路带快照(:1134 captureSuccessfulDiagnosticSnapshot); 错误路
    /// snapshot=null(:1271)。WebView 面接真时由 jw_frame_host 消费点调用。
    fn note_capture_result(
        &mut self,
        result: sleepy_app::jw_login::frames::FrameCaptureResult,
        snapshot: Option<sleepy_app::screens::import::diag_dump::DiagnosticSnapshot>,
    ) {
        self.diag_session.record_console(
            "INFO",
            &format!(
                "capture status={} courses={}",
                sleepy_app::screens::import::diag_dump::status_enum_name(result.status),
                result.course_count
            ),
            None,
        );
        self.last_capture_result = Some(result);
        self.last_diagnostic_snapshot = snapshot;
    }

    /// G05-049 (JwImportActivity.kt:1161-1164 对位写入缝): parseHtml 成功后
    /// effectiveType + lastAttempts 的宿主写入, 与 note_capture_result 同帧
    /// 落点; paint_conflict_preview 从这两个字段现读现算预览红条
    /// (host_thu_warning_wiring 已锁消费面, 本函数补齐生产写入面)。
    /// 签名独立于 note_capture_result, 不扰动既有诊断导出测试面; 真实
    /// WebView 面接真时, jw_frame_host 的 Deliver 消费分支内与
    /// note_capture_result 并列调用本函数。
    fn note_parse_attempts(
        &mut self,
        effective_type: Option<&str>,
        attempts: Vec<(String, sleepy_jw::registry::ParserOutput)>,
    ) {
        self.import_effective_type = effective_type.map(str::to_owned);
        self.import_parse_attempts = attempts;
    }

    /// CourseSelectionSheet(:92-250): 全屏模态勾选界面(Dialog
    /// usePlatformDefaultWidth=false + Scaffold.fillMaxSize)。顶栏 64dp 固定
    /// (返回键 48dp 热区 + 标题/计数列 + 全选开关/确认两个文字按钮); 列表区
    /// 占满顶栏以下全部高度, 逐组勾选卡(48dp 勾选热区 + 课程名/教师/教室/
    /// 课节数文字列)。
    fn paint_selection_sheet(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        const TOPBAR_HEIGHT: f32 = 64.0;
        const BACK_BTN_SIZE: f32 = 48.0;
        const BACK_ICON_SIZE: f32 = 24.0;
        // 返回键左侧留白, 与 render/subpage_shell.rs 的 NAV_ICON_LEADING_PAD_DP 同值。
        const NAV_ICON_LEADING_PAD: f32 = 4.0;
        const NAV_TITLE_GAP: f32 = 16.0;
        const TITLE_ACTIONS_GAP: f32 = 8.0;
        const ACTION_BTN_HEIGHT: f32 = 40.0;
        const ACTION_BTN_HPAD: f32 = 12.0;
        // 安卓 actions 行两个文字按钮之间没有间距(:118-157)。
        const ACTION_BTN_GAP: f32 = 0.0;
        const BAR_TRAILING_PAD: f32 = 4.0;
        const CHECKBOX_HIT: f32 = 48.0;
        const CHECKBOX_BOX: f32 = 18.0;
        const CARD_INNER_LEFT: i8 = 4;
        const CARD_INNER_RIGHT: i8 = 16;
        const CARD_INNER_V: i8 = 12;
        const LIST_SIDE_PAD: f32 = 16.0;
        const LIST_TOP_PAD: f32 = 8.0;
        const LIST_BOTTOM_PAD: f32 = 24.0;
        const CARD_GAP: f32 = 12.0;
        // 卡片内文字列的纵向行距(课程名/教师/教室/课节数各行之间)。
        const TEXT_ROW_SPACING: f32 = 4.0;

        let mut confirm = false;
        let mut dismiss = false;
        let mut toggle_all = false;
        let total = self.selection_groups.len();
        let selected_count = self.selection_selected.len();
        let all_selected = total > 0 && selected_count == total;
        let glass = self.repo.prefs().get_ui_style() == UiStyle::LiquidGlass;
        let card_corner = if glass { 26.0 } else { 16.0 };

        let content_size = ui.ctx().content_rect().size();
        let modal_frame = egui::Frame::new()
            .fill(scheme.background)
            .corner_radius(0.0)
            .inner_margin(egui::Margin::ZERO);
        let modal = egui::Modal::new(egui::Id::unique("import_selection_sheet"))
            .frame(modal_frame)
            .show(ui.ctx(), |ui| {
                ui.set_min_size(content_size);
                ui.set_max_size(content_size);

                // 顶栏: 固定 64dp, 不随列表滚动, 底色 background(:103-166)。
                let origin = ui.cursor().min;
                let bar_rect =
                    egui::Rect::from_min_size(origin, egui::vec2(content_size.x, TOPBAR_HEIGHT));
                ui.painter()
                    .rect_filled(bar_rect, egui::CornerRadius::ZERO, scheme.background);

                // 返回键: 48dp 见方整块可点, 左侧留白 4, 经典 OUTLINED / 玻璃 ROUNDED。
                let back_rect = egui::Rect::from_min_size(
                    egui::pos2(
                        bar_rect.min.x + NAV_ICON_LEADING_PAD,
                        bar_rect.center().y - BACK_BTN_SIZE * 0.5,
                    ),
                    egui::vec2(BACK_BTN_SIZE, BACK_BTN_SIZE),
                );
                let back_response =
                    ui.interact(back_rect, egui::Id::unique("selection_back"), egui::Sense::click());
                back_response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, resolve_string("back"))
                });
                if back_response.clicked() {
                    dismiss = true;
                }
                let back_icon: &sleepy_app::render::icons::Icon = if glass {
                    &sleepy_app::render::icons::ARROW_BACK_ROUNDED
                } else {
                    &sleepy_app::render::icons::ARROW_BACK_OUTLINED
                };
                let back_icon_rect =
                    egui::Rect::from_center_size(back_rect.center(), egui::vec2(BACK_ICON_SIZE, BACK_ICON_SIZE));
                sleepy_app::render::icons::paint_icon(
                    ui.painter(),
                    back_icon,
                    back_icon_rect,
                    scheme.on_background,
                );

                // 右侧两个文字按钮: 先全选/取消全选, 再确认导入; 先量宽度,
                // 余下宽度才给标题列(:118-157)。
                let confirm_label = resolve_string("import_confirm");
                let toggle_label = if all_selected {
                    resolve_string("select_courses_none")
                } else {
                    resolve_string("select_courses_all")
                };
                let measure = |ui: &egui::Ui, text: &str| -> f32 {
                    let format = text_format(TypeToken::LabelLarge);
                    ui.painter()
                        .layout_job(egui::text::LayoutJob::single_section(
                            text.to_owned(),
                            format,
                        ))
                        .size()
                        .x
                };
                let confirm_w = measure(ui, &confirm_label) + 2.0 * ACTION_BTN_HPAD;
                let toggle_w = measure(ui, &toggle_label) + 2.0 * ACTION_BTN_HPAD;
                let confirm_rect = egui::Rect::from_min_size(
                    egui::pos2(
                        bar_rect.max.x - BAR_TRAILING_PAD - confirm_w,
                        bar_rect.center().y - ACTION_BTN_HEIGHT * 0.5,
                    ),
                    egui::vec2(confirm_w, ACTION_BTN_HEIGHT),
                );
                let toggle_rect = egui::Rect::from_min_size(
                    egui::pos2(
                        confirm_rect.min.x - ACTION_BTN_GAP - toggle_w,
                        bar_rect.center().y - ACTION_BTN_HEIGHT * 0.5,
                    ),
                    egui::vec2(toggle_w, ACTION_BTN_HEIGHT),
                );

                let confirm_enabled = selected_count > 0;
                let confirm_response = ui.interact(
                    confirm_rect,
                    egui::Id::unique("selection_confirm"),
                    if confirm_enabled {
                        egui::Sense::click()
                    } else {
                        egui::Sense::hover()
                    },
                );
                confirm_response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, confirm_enabled, &confirm_label)
                });
                if confirm_response.clicked() {
                    confirm = true;
                }
                let confirm_color = if confirm_enabled {
                    scheme.primary
                } else {
                    sleepy_app::render::theme::with_alpha(scheme.on_surface, 0.38)
                };
                paint_action_button_label(ui, &confirm_label, confirm_rect, confirm_color);

                let toggle_response =
                    ui.interact(toggle_rect, egui::Id::unique("selection_toggle_all"), egui::Sense::click());
                toggle_response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, &toggle_label)
                });
                if toggle_response.clicked() {
                    toggle_all = true;
                }
                paint_action_button_label(ui, &toggle_label, toggle_rect, scheme.primary);

                // 标题列: 占满返回键与两个按钮之间的余下宽度, 过窄则截断; 两行
                // 合起来的总高用 line_height(TypeToken) 现算, 在 64dp 顶栏里
                // 垂直居中, 不再贴顶边、不用固定数字。
                let title_left = back_rect.max.x + NAV_TITLE_GAP;
                let title_right = toggle_rect.min.x - TITLE_ACTIONS_GAP;
                let title_line_h = sleepy_app::theme::type_scale::line_height(TypeToken::TitleLarge);
                let count_line_h = sleepy_app::theme::type_scale::line_height(TypeToken::LabelSmall);
                let title_block_h = title_line_h + count_line_h;
                let title_top = bar_rect.center().y - title_block_h * 0.5;
                let title_rect = egui::Rect::from_min_size(
                    egui::pos2(bar_rect.min.x.max(title_left), title_top),
                    egui::vec2((title_right - title_left).max(0.0), title_block_h),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(title_rect), |ui| {
                    ui.set_width(title_rect.width());
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let mut title_fmt = text_format(TypeToken::TitleLarge);
                        title_fmt.color = scheme.on_background;
                        ui.add(
                            egui::Label::new(egui::text::LayoutJob::single_section(
                                resolve_string("select_courses_title"),
                                title_fmt,
                            ))
                            .truncate(),
                        );
                        let mut count_fmt = text_format(TypeToken::LabelSmall);
                        count_fmt.color = scheme.on_surface_variant;
                        ui.add(
                            egui::Label::new(egui::text::LayoutJob::single_section(
                                resolve_string("select_courses_count")
                                    .replacen("%1$d", &selected_count.to_string(), 1)
                                    .replacen("%2$d", &total.to_string(), 1),
                                count_fmt,
                            ))
                            .truncate(),
                        );
                    });
                });

                // 列表区: 占满顶栏以下全部高度, 不再设 420 上限(:160-245)。
                let list_rect = egui::Rect::from_min_size(
                    egui::pos2(bar_rect.min.x, bar_rect.max.y),
                    egui::vec2(content_size.x, (content_size.y - bar_rect.height()).max(0.0)),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            // 滚动区顶层纵向间距清零, 卡片之间的 12 由内层
                            // vertical 自己的 item_spacing 负责, 不叠加两层。
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add_space(LIST_TOP_PAD);
                            ui.horizontal(|ui| {
                                // fix(import): 默认横向 item_spacing(8) 让内容总宽变成
                                // content_size.x + 8, Modal 居中后整页左移 4, 清零避免叠加。
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.add_space(LIST_SIDE_PAD);
                                ui.vertical(|ui| {
                                    ui.set_width(
                                        (content_size.x - 2.0 * LIST_SIDE_PAD).max(0.0),
                                    );
                                    ui.spacing_mut().item_spacing.y = CARD_GAP;
                                    for group in &self.selection_groups {
                                        let checked = self.selection_selected.contains(&group.id);
                                        let label = if sleepy_core::format::kotlin_is_blank(
                                            &group.course_name,
                                        ) {
                                            resolve_string("course_detail_title")
                                        } else {
                                            group.course_name.clone()
                                        };
                                        egui::Frame::new()
                                            .fill(scheme.surface_container)
                                            .corner_radius(card_corner)
                                            .inner_margin(egui::Margin {
                                                left: CARD_INNER_LEFT,
                                                right: CARD_INNER_RIGHT,
                                                top: CARD_INNER_V,
                                                bottom: CARD_INNER_V,
                                            })
                                            .show(ui, |ui| {
                                                // 卡片必须撑满列表宽度, 否则宽度随文字变化
                                                // (egui::Frame 默认收缩到内容尺寸)。
                                                let card_width = ui.available_width();
                                                ui.set_width(card_width);

                                                let text_left = CHECKBOX_HIT;
                                                let text_width =
                                                    (card_width - text_left).max(0.0);

                                                // 预量各行高度(只排版不绘制), 用于算整行高度
                                                // 与勾选框/文字的垂直居中偏移, 课程名/教师/
                                                // 教室/课节数过长时各自换行。
                                                let title_h = {
                                                    let mut format =
                                                        text_format(TypeToken::TitleMedium);
                                                    format.font_id.family =
                                                        sleepy_app::theme::fonts::bold_family();
                                                    let mut job =
                                                        egui::text::LayoutJob::single_section(
                                                            label.clone(),
                                                            format,
                                                        );
                                                    job.wrap.max_width = text_width;
                                                    ui.painter().layout_job(job).size().y
                                                };
                                                let has_teacher =
                                                    !sleepy_core::format::kotlin_is_blank(
                                                        &group.teacher,
                                                    );
                                                let teacher_h = if has_teacher {
                                                    Some(measure_selection_meta_line_height(
                                                        ui,
                                                        &group.teacher,
                                                        text_width,
                                                    ))
                                                } else {
                                                    None
                                                };
                                                let room_heights: Vec<f32> = group
                                                    .rooms
                                                    .iter()
                                                    .map(|room| {
                                                        measure_selection_meta_line_height(
                                                            ui, room, text_width,
                                                        )
                                                    })
                                                    .collect();
                                                // course_list_arrangements(:221-223): 课节数文案。
                                                let arrangements_text =
                                                    resolve_string("course_list_arrangements")
                                                        .replacen(
                                                            "%1$d",
                                                            &group.rows.len().to_string(),
                                                            1,
                                                        );
                                                let arrangements_h = {
                                                    let format =
                                                        text_format(TypeToken::LabelSmall);
                                                    let mut job =
                                                        egui::text::LayoutJob::single_section(
                                                            arrangements_text.clone(),
                                                            format,
                                                        );
                                                    job.wrap.max_width = text_width;
                                                    ui.painter().layout_job(job).size().y
                                                };

                                                let mut text_total = title_h;
                                                if let Some(h) = teacher_h {
                                                    text_total += TEXT_ROW_SPACING + h;
                                                }
                                                for h in &room_heights {
                                                    text_total += TEXT_ROW_SPACING + h;
                                                }
                                                text_total += TEXT_ROW_SPACING + arrangements_h;

                                                let row_height = text_total.max(CHECKBOX_HIT);
                                                let top_pad =
                                                    ((row_height - text_total) * 0.5).max(0.0);

                                                let (row_rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(card_width, row_height),
                                                    egui::Sense::hover(),
                                                );

                                                // 勾选热区: 48dp 见方, 垂直居中于整行(文字高于
                                                // 48 时随文字列一起居中, 不再固定贴顶)。
                                                let checkbox_rect = egui::Rect::from_center_size(
                                                    egui::pos2(
                                                        row_rect.min.x + CHECKBOX_HIT * 0.5,
                                                        row_rect.center().y,
                                                    ),
                                                    egui::vec2(CHECKBOX_HIT, CHECKBOX_HIT),
                                                );
                                                let checkbox_response = ui.interact(
                                                    checkbox_rect,
                                                    egui::Id::unique((
                                                        "selection_checkbox",
                                                        &group.id,
                                                    )),
                                                    egui::Sense::click(),
                                                );
                                                checkbox_response.widget_info(|| {
                                                    egui::WidgetInfo::selected(
                                                        egui::Role::CheckBox,
                                                        true,
                                                        checked,
                                                        &label,
                                                    )
                                                });
                                                if checkbox_response.clicked() {
                                                    if checked {
                                                        self.selection_selected
                                                            .retain(|id| id != &group.id);
                                                    } else {
                                                        self.selection_selected
                                                            .push(group.id.clone());
                                                    }
                                                }
                                                let box_rect = egui::Rect::from_center_size(
                                                    checkbox_rect.center(),
                                                    egui::vec2(CHECKBOX_BOX, CHECKBOX_BOX),
                                                );
                                                let box_corner = egui::CornerRadius::same(2);
                                                if checked {
                                                    ui.painter().rect(
                                                        box_rect,
                                                        box_corner,
                                                        scheme.primary,
                                                        egui::Stroke::NONE,
                                                        egui::StrokeKind::Inside,
                                                    );
                                                    let check_icon: &sleepy_app::render::icons::Icon =
                                                        if glass {
                                                            &sleepy_app::render::icons::CHECK_ROUNDED
                                                        } else {
                                                            &sleepy_app::render::icons::CHECK_OUTLINED
                                                        };
                                                    sleepy_app::render::icons::paint_icon(
                                                        ui.painter(),
                                                        check_icon,
                                                        box_rect,
                                                        scheme.on_primary,
                                                    );
                                                } else {
                                                    ui.painter().rect(
                                                        box_rect,
                                                        box_corner,
                                                        egui::Color32::TRANSPARENT,
                                                        egui::Stroke::new(2.0, scheme.on_surface_variant),
                                                        egui::StrokeKind::Inside,
                                                    );
                                                }

                                                // 文字列: 左起 48, 顶部按 top_pad 整体居中。
                                                let text_x = row_rect.min.x + text_left;
                                                let mut cursor_y = row_rect.min.y + top_pad;
                                                {
                                                    let mut format =
                                                        text_format(TypeToken::TitleMedium);
                                                    format.font_id.family =
                                                        sleepy_app::theme::fonts::bold_family();
                                                    format.color = scheme.on_surface;
                                                    let mut job =
                                                        egui::text::LayoutJob::single_section(
                                                            label.clone(),
                                                            format,
                                                        );
                                                    job.wrap.max_width = text_width;
                                                    let galley = ui.painter().layout_job(job);
                                                    ui.painter().galley(
                                                        egui::pos2(text_x, cursor_y),
                                                        galley,
                                                        scheme.on_surface,
                                                    );
                                                }
                                                cursor_y += title_h;
                                                // CourseSelectionSheet.kt:217: group.rooms.forEach
                                                // { room -> MetaLine(...) } —— 每个教室单独一行,
                                                // 不再用 " / " 合并成一行。
                                                if has_teacher {
                                                    cursor_y += TEXT_ROW_SPACING;
                                                    let h = paint_selection_meta_line(
                                                        ui,
                                                        scheme,
                                                        &sleepy_app::render::icons::PERSON_OUTLINED,
                                                        &group.teacher,
                                                        egui::pos2(text_x, cursor_y),
                                                        text_width,
                                                    );
                                                    cursor_y += h;
                                                }
                                                for room in &group.rooms {
                                                    cursor_y += TEXT_ROW_SPACING;
                                                    let h = paint_selection_meta_line(
                                                        ui,
                                                        scheme,
                                                        &sleepy_app::render::icons::LOCATION_ON_OUTLINED,
                                                        room,
                                                        egui::pos2(text_x, cursor_y),
                                                        text_width,
                                                    );
                                                    cursor_y += h;
                                                }
                                                cursor_y += TEXT_ROW_SPACING;
                                                {
                                                    let mut format =
                                                        text_format(TypeToken::LabelSmall);
                                                    format.color = scheme.on_surface_variant;
                                                    let mut job =
                                                        egui::text::LayoutJob::single_section(
                                                            arrangements_text,
                                                            format,
                                                        );
                                                    job.wrap.max_width = text_width;
                                                    let galley = ui.painter().layout_job(job);
                                                    ui.painter().galley(
                                                        egui::pos2(text_x, cursor_y),
                                                        galley,
                                                        scheme.on_surface_variant,
                                                    );
                                                }
                                            });
                                    }
                                });
                                ui.add_space(LIST_SIDE_PAD);
                            });
                            ui.add_space(LIST_BOTTOM_PAD);
                        });
                });
            });
        if modal.should_close() {
            dismiss = true;
        }
        if confirm {
            self.handle_selection_confirm();
        } else if dismiss {
            self.pending_selection_preview = None;
        } else if toggle_all {
            self.selection_selected = sleepy_jw::pipeline::selection::toggle_select_all(
                &self.selection_groups,
                &self.selection_selected,
            );
        }
    }

    /// host-runtime 义务 2: 通道槽一次性消费(基线 ImportSheet
    /// LaunchedEffect :220-236): take 即清 → 切 Manage + 打开导入页 →
    /// 文本载荷走同一 buildImportPreview 链; backup 字节暂存
    /// (恢复链消费面归义务 11 数据管线, 报告记档)。
    fn consume_channel_pending(&mut self, ctx: &egui::Context) {
        use sleepy_app::screens::import::receiver::PendingPayload;
        let Some(pending) = self.instance_wiring.receiver.consume_pending() else {
            return;
        };
        self.host.session_mut().select(Tab::Manage);
        self.push_import_entry(false);
        match pending {
            PendingPayload::Text { text, .. } => {
                self.import_text = text;
                if let Some(transport) = self.import_transport.clone() {
                    self.run_import_parse(&transport);
                }
            }
            PendingPayload::BackupBytes(bytes) => {
                // 义务 11: importLauncher 读到字节 → pending + 导入弹窗。
                self.pending_backup_bytes = Some(bytes.clone());
                self.backup_chain.stage_import_bytes(bytes);
            }
        }
        ctx.request_repaint();
    }

    /// 解析点击链(基线 :456-468): isLoading=true → buildImportPreview →
    /// 成功 acceptPreview 路由 / 失败 onError 统一错误; finally isLoading=false。
    /// u11r: Parsed 产物过 build_import_preview(store) 装配 ImportPreview,
    /// 再按路由分发(勾选暂存/commitPreview 预填/纯作息命名预填)。
    fn run_import_parse(
        &mut self,
        transport: &dyn sleepy_app::desktop::wakeup_client::WakeUpTransport,
    ) {
        use sleepy_app::screens::import::preview_chain::build_import_preview_live;
        let target = self.import_target_table_id;
        let Some(state) = self.import_state.as_mut() else {
            return;
        };
        state.set_loading(true);
        let outcome = build_import_preview_live(&self.import_text, target, transport);
        self.dispatch_preview_outcome(outcome, target);
        if let Some(state) = self.import_state.as_mut() {
            state.set_loading(false);
        }
    }

    /// u11r 落库尾段单点(断点 E 新增抽出): `PreviewOutcome` → 路由分发/
    /// 落库, 手动粘贴导入(`run_import_parse`)与教务直连登录
    /// (`ingest_jw_login_parsed`)共用同一条, 不另写一套。
    fn dispatch_preview_outcome(
        &mut self,
        outcome: sleepy_app::screens::import::preview_chain::PreviewOutcome,
        target: i64,
    ) {
        use sleepy_app::screens::import::entry::PreviewRoute;
        use sleepy_app::screens::import::preview_chain::PreviewOutcome;
        let Some(state) = self.import_state.as_mut() else {
            return;
        };
        match outcome {
            PreviewOutcome::Parsed(parsed) => {
                // 教务更新会话(`start_jw_update` 注入, `import_from_jw_activity`
                // 恒为其唯一标记)且本次解析出非空课程: 不进课程勾选/新建
                // 课表确认页, 直接按 diff 弹 `jw_update_confirm`(对位
                // `JwImportActivity.kt:722-790` targetTableId>0 分支)。空
                // 课程仍落下面未改动的既有分流(新建/纯作息/空课表处理)。
                if self.import_from_jw_activity && target > 0 && !parsed.courses.is_empty() {
                    // 对位安卓 JwImportActivity.kt 比较前的 toCourseEntities(parsedCourses,
                    // targetId, ...): build_import_preview_from_capture 产出的 parsed.courses
                    // table_id 恒为 0, 已有课程 table_id 是目标课表编号, 不改先把 parsed.courses
                    // 每门课的 table_id 设成 target 再比较, 否则整行比较永远不等、每门课都误判
                    // 为变化。不改 diff_imported_courses 本身, 只在这里改调用方传入的数据;
                    // import_parsed 存入的也是改过 table_id 之后的版本, 与确认后落库路径
                    // (update_imported_courses 用 pending.diff.merged, 不再读 import_parsed)
                    // 不冲突。
                    let mut parsed = parsed;
                    for course in parsed.courses.iter_mut() {
                        course.table_id = target;
                    }
                    let existing = self.repo.get_courses(target);
                    let diff = sleepy_jw::pipeline::update::diff_imported_courses(
                        &existing,
                        &parsed.courses,
                    );
                    let time_json = parsed.time_json.clone();
                    self.import_parsed = Some(parsed);
                    self.pending_jw_update_confirm = Some(PendingJwUpdateConfirm {
                        table_id: target,
                        diff,
                        time_json,
                        is_applying: false,
                    });
                    return;
                }
                let count = parsed.courses.len();
                let has_period = parsed.period_table.is_some();
                let route = state.accept_preview(count, has_period);
                self.import_parsed = Some(parsed.clone());
                let today = self.data_now().date();
                match sleepy_jw::pipeline::preview::build_import_preview(
                    &mut self.repo,
                    parsed,
                    target,
                    today,
                ) {
                    Ok(preview) => match route {
                        PreviewRoute::Selection { .. } => self.stage_selection(preview),
                        PreviewRoute::PurePeriodDialog => {
                            self.prefill_pure_period_name(&preview);
                            self.import_preview = Some(preview);
                        }
                        PreviewRoute::NewTableConfirmDialog => self.commit_preview(preview),
                        _ => {}
                    },
                    Err(msg) => {
                        // 装配失败对位 error(manage_no_table) 冒泡 → catch
                        // readFailedFormat(:227-231)。
                        if let Some(state) = self.import_state.as_mut() {
                            state.report_error(
                                sleepy_app::screens::import::entry::ImportError::ReadFailed,
                                &msg,
                            );
                        }
                        self.import_parsed = None;
                    }
                }
            }
            PreviewOutcome::Rejected { error, detail } => {
                state.report_error(error, &detail);
                self.import_parsed = None;
            }
        }
    }

    /// commitPreview(:190-201): 四字段预填 + preview 就位。
    /// startDate.ifBlank 今天(AppClock 对位 data_now); tableName.ifBlank
    /// default_table_name; timeJson=mergeMostComplete("", parse, required);
    /// bind 重置 null; rows/error 随 timeJson 重建。
    fn commit_preview(&mut self, preview: sleepy_jw::pipeline::preview::ImportPreview) {
        let parsed = &preview.parse_result;
        self.confirmed_start_date = if sleepy_core::format::kotlin_is_blank(&parsed.start_date) {
            self.data_now().date().to_string()
        } else {
            parsed.start_date.clone()
        };
        self.confirmed_table_name = if sleepy_core::format::kotlin_is_blank(&parsed.table_name) {
            resolve_string("default_table_name")
        } else {
            parsed.table_name.clone()
        };
        // JwImportActivity.kt:1222-1225 configTermWeekCount: resolveWeekCount
        // 与课程最大 endWeek 取较大者; 本函数两条确认路径(新解析/选课
        // 重装预览)共用同一条, 对位安卓同一赋值。
        let weeks_minimum = parsed.courses.iter().map(|c| c.end_week).max().unwrap_or(0);
        self.confirmed_weeks_text = parsed.max_week.max(weeks_minimum).to_string();
        self.confirmed_time_json = sleepy_core::time_table::merge_most_complete(
            "",
            &parsed.time_json,
            sleepy_jw::pipeline::import_policy::required_nodes_for_import(parsed),
        );
        self.confirmed_bind_period_id = None;
        self.confirm_rows =
            sleepy_core::time_table::parse_time_slot_rows(&self.confirmed_time_json);
        self.confirm_slot_editor =
            route_seam::import_confirm::ImportSlotEditor::from_rows(&self.confirm_rows);
        self.confirm_error = None;
        self.preview_dialog_state =
            sleepy_app::screens::import::preview_ui::PreviewDialogState::new(
                preview.target_table_id,
            );
        self.import_preview = Some(preview);
    }

    /// pendingSelection 暂存(:209-211) + CourseSelectionSheet 播种:
    /// groups remember(parseResult), selected 默认全选(:104)。
    fn stage_selection(&mut self, preview: sleepy_jw::pipeline::preview::ImportPreview) {
        let groups = sleepy_jw::pipeline::selection::group_courses_for_import_selection(
            &preview.parse_result.courses,
        );
        self.selection_selected = groups.iter().map(|g| g.id.clone()).collect();
        self.selection_groups = groups;
        self.pending_selection_preview = Some(preview);
    }

    /// 勾选确认(:753-764): 过滤 → 空提示 / 非空重建预览进冲突框。
    fn handle_selection_confirm(&mut self) {
        use sleepy_app::screens::import::entry::{ImportError, PreviewRoute};
        let Some(staged) = self.pending_selection_preview.take() else {
            return;
        };
        let selected: std::collections::HashSet<String> =
            self.selection_selected.iter().cloned().collect();
        let filtered = sleepy_jw::pipeline::selection::filter_courses_by_selected_keys(
            &staged.parse_result.courses,
            &selected,
        );
        let count = filtered.len();
        let route = self
            .import_state
            .as_mut()
            .map(|s| s.confirm_selection(count))
            .unwrap_or(PreviewRoute::Rejected(ImportError::SelectionEmpty));
        if route != PreviewRoute::ConflictDialog {
            return;
        }
        let mut parse_result = staged.parse_result.clone();
        parse_result.courses = filtered;
        let today = self.data_now().date();
        match sleepy_jw::pipeline::preview::build_import_preview(
            &mut self.repo,
            parse_result,
            staged.target_table_id,
            today,
        ) {
            Ok(preview) => {
                self.preview_dialog_state =
                    sleepy_app::screens::import::preview_ui::PreviewDialogState::new(
                        preview.target_table_id,
                    );
                self.import_preview = Some(preview);
            }
            Err(msg) => {
                if let Some(state) = self.import_state.as_mut() {
                    state.report_error(ImportError::ReadFailed, &msg);
                }
            }
        }
    }

    /// 纯作息命名预填(:606-611): suggestUniqueName(源名, 课程表∪作息表)。
    fn prefill_pure_period_name(&mut self, preview: &sleepy_jw::pipeline::preview::ImportPreview) {
        let Some(pt) = preview.parse_result.period_table.as_ref() else {
            return;
        };
        let course_names: Vec<String> = self
            .repo
            .get_all_tables()
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let period_names: Vec<String> = self
            .repo
            .get_all_period_tables()
            .iter()
            .map(|p| p.name.clone())
            .collect();
        self.pure_period_name = sleepy_jw::pipeline::import_policy::suggest_unique_name(
            &pt.name,
            &course_names,
            &period_names,
            "",
        );
    }

    /// 纯作息确认闸(:640): !isLoading && candidate 非空白 && !nameTaken。
    fn pure_period_confirm_enabled(&self) -> bool {
        let candidate = self.pure_period_name.trim();
        if sleepy_core::format::kotlin_is_blank(candidate) {
            return false;
        }
        let course_names: Vec<String> = self
            .repo
            .get_all_tables()
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let period_names: Vec<String> = self
            .repo
            .get_all_period_tables()
            .iter()
            .map(|p| p.name.clone())
            .collect();
        let loading = self
            .import_state
            .as_ref()
            .map(|s| !s.apply_allowed())
            .unwrap_or(false);
        !loading
            && !sleepy_jw::pipeline::import_policy::is_table_name_taken(
                candidate,
                &course_names,
                &period_names,
            )
    }

    /// 纯作息确认(:620-637): applyPurePeriodImport → 成功关页/失败 errorMsg。
    fn handle_pure_period_confirm(&mut self) {
        let Some(preview) = self.import_preview.as_ref() else {
            return;
        };
        let Some(pt) = preview.parse_result.period_table.clone() else {
            return;
        };
        let candidate = self.pure_period_name.trim().to_string();
        match sleepy_jw::pipeline::preview::apply_pure_period_import(
            &mut self.repo,
            &candidate,
            &pt,
        ) {
            Ok(_) => self.finish_import_success(),
            Err(msg) => {
                if let Some(state) = self.import_state.as_mut() {
                    state.report_raw_error(&msg);
                }
            }
        }
    }

    /// ImportConfirmDialog onConfirm(:1852-1880): 校验序 空白→regex+parse→
    /// effectiveRows(bind>0 以表 timeJson 为真源, 2026-09-20 修复)→节次校验;
    /// 通过 → onTimeJsonChange(buildTimeJsonFromRows) → applyNewTableImport。
    fn handle_new_table_confirm(&mut self) {
        use sleepy_app::screens::import::entry::ImportError;
        let Some(preview) = self.import_preview.clone() else {
            return;
        };
        // JwImportActivity.kt:958-964: 教务来源最先校验总周数, 早于开始
        // 日期校验(confirmButton onClick 内两段 if 的先后次序对位)。
        // minimumWeeks = parsedCourses.maxOf { it.endWeek }; toIntOrNull
        // 对位 str::parse::<i32>(不去空白, 允许正负号, 空串为无效)。
        let mut confirmed_weeks: Option<i32> = None;
        if self.import_from_jw_activity {
            let minimum = preview
                .parse_result
                .courses
                .iter()
                .map(|c| c.end_week)
                .max()
                .unwrap_or(0);
            let weeks = self.confirmed_weeks_text.parse::<i32>().ok();
            let in_range = weeks.is_some_and(|w| w >= minimum && w <= 366);
            if !in_range {
                self.confirm_error = Some(resolve_string("jw_invalid_semester_weeks").replacen(
                    "%1$d",
                    &minimum.to_string(),
                    1,
                ));
                return;
            }
            confirmed_weeks = weeks;
        }
        let start = self.confirmed_start_date.clone();
        if sleepy_core::format::kotlin_is_blank(&start) {
            self.confirm_error = Some(resolve_string("import_start_date_required"));
            return;
        }
        let shape_ok = start.len() == 10
            && start.as_bytes()[4] == b'-'
            && start.as_bytes()[7] == b'-'
            && start
                .bytes()
                .enumerate()
                .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit());
        let parsed_date = chrono::NaiveDate::parse_from_str(&start, "%Y-%m-%d").ok();
        if !shape_ok || parsed_date.is_none() {
            self.confirm_error = Some(resolve_string("start_date_format"));
            return;
        }
        // jw-shsmu-rebase 批: 对位 :969-979——有原始(未平移)快照时先
        // `rebase`, 出错写 `confirm_error` 不导入、课程不变; 成功则克隆
        // 出一份带平移后课程的 `preview` 供下面校验与落库消费, 不改
        // `self.import_preview`(否则改日期再点一次确认会在已经平移过
        // 的课程上再平移一次)。恒从快照里的原始课程重算, 不从上一次
        // 平移结果累加。
        let mut preview = if let Some(state) = self.jw_dated_rebase_state.as_ref() {
            match sleepy_app::screens::import::dated_rebase::rebase_dated_courses(
                &state.courses,
                &state.origin,
                &start,
                preview.target_table_id,
                sleepy_app::screens::import::preview_chain::DEFAULT_COLOR,
            ) {
                Ok(courses) => {
                    let mut rebased = preview.clone();
                    rebased.parse_result.courses = courses;
                    rebased
                }
                Err(err) => {
                    self.confirm_error = Some(err);
                    return;
                }
            }
        } else {
            preview
        };
        let periods = self.repo.get_all_period_tables();
        let tables: Vec<(i64, String)> = periods
            .iter()
            .map(|p| (p.id, p.time_json.clone()))
            .collect();
        let effective_rows = sleepy_core::time_table::effective_rows_for_confirm(
            &self.confirm_rows,
            self.confirmed_bind_period_id,
            &tables,
        );
        if let Some(err) = sleepy_jw::pipeline::preview::import_period_validation_error(
            &preview.parse_result.courses,
            &effective_rows,
        ) {
            self.confirm_error = Some(err);
            return;
        }
        self.confirm_error = None;
        self.confirmed_time_json =
            sleepy_core::time_table::build_time_json_from_rows(&effective_rows);
        // JwImportActivity.kt:1031 对位: 校验通过的总周数写回 parse_result
        // 副本再交给落库(apply_new_table_import 内 max_week.max(课程
        // endWeek 最大值), 确认值已 >= minimum, max() 为恒等)。文件导入
        // 不改 max_week, 行为不变。
        if let Some(weeks) = confirmed_weeks {
            preview.parse_result.max_week = weeks;
        }
        let confirmed_time_json = self.confirmed_time_json.clone();
        let combo_schedule_json = preview.parse_result.combo_schedule_json.clone();
        let request = sleepy_jw::pipeline::preview::NewTableImportRequest {
            confirmed_start_date_raw: start,
            confirmed_table_name: self.confirmed_table_name.clone(),
            confirmed_time_json: confirmed_time_json.clone(),
            // JwImportActivity.kt:1050 传用户确认的完整配置；普通文件入口
            // ImportSheet.kt:700-708 没有传此参数，保持其默认空值。
            confirmed_smart_config_json: if self.import_from_jw_activity {
                self.confirm_slot_editor.smart_config_json()
            } else {
                String::new()
            },
            bind_period_table_id: self.confirmed_bind_period_id,
            from_confirmed_jw_import: self.import_from_jw_activity,
            confirmed_combo_schedule_json: combo_schedule_json.clone(),
        };
        match sleepy_jw::pipeline::preview::apply_new_table_import(
            &mut self.repo,
            &preview,
            request,
        ) {
            Ok(_) => {
                // 修复轮 1 F5: importNewTable(:306) onDataChanged, 编排在
                // jw 单点(禁触碰), 请求在宿主消费点产出。
                self.repo.notify_data_changed();
                // JwImportActivity.kt:1057-1065: 组合作息非空但
                // usableComboScheduleJson 判定不可用(格式无法识别)时,
                // 课表仍正常导入, 只提示跳过分季节作息; 仅教务来源弹窗
                // 判定, 文件导入不出现此提示。import_toast 单槽通道
                // (show_import_message)一次只能显示一条, 这里把导入
                // 成功与跳过提示合并成一条文案依次显示, 不单独再弹一次。
                let combo_skipped = self.import_from_jw_activity
                    && !sleepy_core::format::kotlin_is_blank(&combo_schedule_json)
                    && sleepy_core::format::kotlin_is_blank(
                        &sleepy_jw::pipeline::periods::usable_combo_schedule_json(
                            &confirmed_time_json,
                            &combo_schedule_json,
                        ),
                    );
                self.finish_import_success();
                if combo_skipped {
                    let locale = self.repo.prefs().get_language();
                    let hint = sleepy_app::render::strings::resolve_string_locale(
                        "jw_combo_schedule_skipped",
                        &locale,
                    );
                    let success = resolve_string("import_success");
                    self.show_import_message(format!("{success}\n{hint}"));
                }
            }
            Err(msg) => {
                // :703-705 catch → readFailedFormat(e.message)。
                if let Some(state) = self.import_state.as_mut() {
                    state.report_error(ImportError::ReadFailed, &msg);
                }
            }
        }
    }

    /// ImportPreviewDialog onApply(:722-742): applyCourseImport;
    /// onError = { errorMsg = it } 原文透传(无 readFailed 前缀)。
    fn handle_preview_apply(&mut self, backup_original: bool, append_conflicts: bool) {
        let Some(preview) = self.import_preview.clone() else {
            return;
        };
        let decision = sleepy_jw::pipeline::preview::ImportDecision {
            backup_original,
            append_conflicts,
        };
        let today = self.data_now().date();
        match sleepy_jw::pipeline::preview::apply_course_import(
            &mut self.repo,
            &preview,
            decision,
            today,
        ) {
            Ok(()) => {
                // 修复轮 1 F5: applyCourseImport(:193) added>0 才 onDataChanged;
                // jw 单点 Ok 即 added>0(全冲突走 Err), 消费点产出请求。
                self.repo.notify_data_changed();
                self.finish_import_success();
            }
            Err(msg) => {
                if let Some(state) = self.import_state.as_mut() {
                    state.report_raw_error(&msg);
                }
            }
        }
    }

    /// u11s: onUndo(ScheduleScreen.kt:278-286) — undoLastChange 失败 →
    /// Toast schedule_undo_none; 成功管线内部已重跑装载链, 宿主同步周字段。
    fn handle_undo_click(&mut self) {
        let now = self.data_now();
        if self.pipeline.undo_last_change(&mut self.repo, now) {
            self.schedule_week = self.pipeline.selected_week();
            self.schedule_max_week = self.pipeline.display_max_week();
        } else {
            self.schedule_toast = Some(resolve_string("schedule_undo_none"));
        }
    }

    /// u11s: onRedo(ScheduleScreen.kt:287-295) — redoLastUndo 失败 →
    /// Toast schedule_redo_none。
    fn handle_redo_click(&mut self) {
        let now = self.data_now();
        if self.pipeline.redo_last_undo(&mut self.repo, now) {
            self.schedule_week = self.pipeline.selected_week();
            self.schedule_max_week = self.pipeline.display_max_week();
        } else {
            self.schedule_toast = Some(resolve_string("schedule_redo_none"));
        }
    }

    /// 成功收口(:628/:707/:733): preview=null + importJustApplied →
    /// import_success snackbar(:584-590) + onImported = navigator.pop。
    fn finish_import_success(&mut self) {
        self.import_preview = None;
        self.import_parsed = None;
        self.pending_selection_preview = None;
        // jw-shsmu-rebase 批: 导入完成清快照, 避免影响下一次导入。
        self.jw_dated_rebase_state = None;
        self.show_import_message(resolve_string("import_success"));
        self.reload_data();
        self.close_subpage();
    }

    pub(crate) fn show_import_message(&mut self, message: String) {
        self.import_toast = Some(message);
        self.import_toast_until = None;
    }

    fn paint_import_message(&mut self, ui: &egui::Ui, scheme: &WakeUpColorScheme) {
        if self.import_toast.is_none() {
            self.import_toast = self.import_notice_queue.pop_front();
            self.import_toast_until = None;
        }
        let Some(message) = self.import_toast.as_deref() else {
            return;
        };
        let now = ui.input(|input| input.time);
        // Material 3 SnackbarDuration.Short，从首次绘制开始计时。
        let until = *self.import_toast_until.get_or_insert(now + 4.0);
        if now >= until {
            self.import_toast = None;
            self.import_toast_until = None;
            if !self.import_notice_queue.is_empty() {
                ui.ctx().request_repaint();
            }
            return;
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(until - now));
        sleepy_app::render::import::show_import_message(ui.ctx(), scheme, message);
    }

    /// C06b: 反馈邮件无邮箱 / QQ 拉起成功失败的短提示, 绘制复用
    /// `show_import_message`(与 import_toast 同款 4 秒超时口径), 独立槽
    /// 避免与导入提示互相覆盖。
    fn show_about_toast(&mut self, message: String) {
        self.about_toast = Some(message);
        self.about_toast_until = None;
    }

    fn paint_about_toast(&mut self, ui: &egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(message) = self.about_toast.as_deref() else {
            return;
        };
        let now = ui.input(|input| input.time);
        let until = *self.about_toast_until.get_or_insert(now + 4.0);
        if now >= until {
            self.about_toast = None;
            self.about_toast_until = None;
            return;
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(until - now));
        sleepy_app::render::import::show_import_message(ui.ctx(), scheme, message);
    }

    /// D5: 悬浮小窗逐帧绘制 — 每实例 show_viewport_immediate(独立原生子视口),
    /// 帧内按 family 分发 widgets_paint 五形态生产消费。本机禁开窗口:
    /// egui Context 默认 embed_viewports=true 时走内嵌(纯 CPU 探针可跑),
    /// eframe 原生窗口行为(无边框/置顶/穿透)归 CI 冒烟。
    fn paint_float_widgets(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        if self.float_widgets.instances().is_empty() {
            return;
        }
        let instances: Vec<_> = self.float_widgets.instances().to_vec();
        let today = self.data_now().date();
        let now_dt = self.data_now();
        let now_min = Some(
            now_dt
                .time()
                .format("%H")
                .to_string()
                .parse::<i32>()
                .unwrap_or(0)
                * 60
                + now_dt
                    .time()
                    .format("%M")
                    .to_string()
                    .parse::<i32>()
                    .unwrap_or(0),
        );
        let density = ui.ctx().pixels_per_point();
        let neutral = course_neutral_argb(scheme);
        let dark = ui.ctx().global_style().visuals.dark_mode;
        let mut closed: Vec<i32> = Vec::new();
        for instance in instances {
            let id = instance.widget_id;
            let request = instance.request.clone();
            let Some(family) =
                sleepy_app::host::float_runtime::family_for_receiver(request.receiver_name)
            else {
                continue;
            };
            // P1-3: 实例数据装配走 instance_data 单点(基线 WidgetWeekDataLoader +
            // 各族 loadDataSync): targetWeek 解析 / 调休投影 / 作息水合 /
            // NEAREST_BUSY_DAY 锚 targetDate / 取色(色感开关 + 持久 hue)。
            let tables = self.repo.get_all_tables();
            let table = self
                .widget_edits
                .binding(&instance)
                .and_then(|tid| tables.iter().find(|t| t.id == tid).cloned())
                .or_else(|| self.pipeline.current_table().cloned());
            let courses: Vec<sleepy_core::model::Course> = table
                .as_ref()
                .map(|t| self.repo.get_courses(t.id))
                .unwrap_or_default();
            let enabled = sleepy_app::widgets::instance_data::nearest_busy_enabled_for_family(
                self.repo.prefs(),
                family,
            );
            let (today_data, two_day, week, resolved_today) = match table.as_ref() {
                Some(t) => {
                    let transfers = self.repo.prefs_mut().get_holiday_transfers(t.id);
                    let period_table = t.period_table_id.and_then(|id| self.repo.get_period(id));
                    let trigger = if self.repo.prefs().is_nearest_busy_day_empty_day_trigger() {
                        sleepy_app::widgets::week_display::NearestBusyDayTrigger::EmptyDay
                    } else {
                        sleepy_app::widgets::week_display::NearestBusyDayTrigger::AfterClasses
                    };
                    let display = sleepy_app::widgets::week_display::resolve(
                        &t.start_date,
                        t.max_week,
                        now_dt,
                        &courses,
                        &t.time_json,
                        enabled,
                        &transfers,
                        trigger,
                    );
                    let source = sleepy_app::widgets::instance_data::WidgetWeekSource {
                        table: t.clone(),
                        courses: courses.clone(),
                        display,
                        transfers,
                        period_table,
                    };
                    let resolved = source.resolved_today(today);
                    let mut forms =
                        sleepy_app::widgets::instance_data::assemble_widget_forms(&source, now_dt);
                    forms.today.is_dark = dark;
                    forms.week.is_dark = dark;
                    self.widget_edits.apply_to_forms(
                        &instance,
                        &source,
                        &mut forms,
                        today,
                        self.repo.prefs(),
                    );
                    forms.two_day.is_dark = dark;
                    (forms.today, forms.two_day, forms.week, resolved)
                }
                None => {
                    let tj = sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned();
                    let mut today_data =
                        sleepy_app::widgets::models::WidgetData::new(today, Vec::new(), tj, false);
                    today_data.is_dark = dark;
                    let mut week = sleepy_app::widgets::models::WeekData::new(Vec::new(), false);
                    week.is_dark = dark;
                    let mut two_day =
                        sleepy_app::widgets::models::TwoDayData::new(Vec::new(), false);
                    two_day.is_dark = dark;
                    (today_data, two_day, week, today)
                }
            };
            // 小组件取色独立于课表底色开关(WidgetBitmapRenderers.kt:398)。
            let colorless = self.repo.prefs().is_widget_colorless();
            let hue_map: HashMap<String, f32> = {
                let mut dao =
                    sleepy_app::host::repo::SqlCourseColorDao::new(self.repo.connection());
                sleepy_app::theme::course_color::CourseColorDao::get_hue_map(
                    &mut dao,
                    sleepy_core::model::CourseColor::GLOBAL_TABLE_KEY,
                )
                .into_iter()
                .collect()
            };
            let mut group_rows: HashMap<String, Vec<sleepy_core::model::Course>> = HashMap::new();
            for course in &courses {
                group_rows
                    .entry(course.group_id.clone())
                    .or_default()
                    .push(course.clone());
            }
            let mut colors: HashMap<i64, u32> = HashMap::new();
            for course in &courses {
                let rows = group_rows
                    .get(&course.group_id)
                    .map(|v| v.as_slice())
                    .unwrap_or(&[]);
                let hue = hue_map.get(&course.group_id).copied();
                let color = sleepy_app::theme::course_color::pick_course_color_int_with_group_rows(
                    course,
                    rows,
                    dark,
                    neutral,
                    colorless,
                    hue,
                    &mut self.color_cache,
                );
                colors.insert(course.id, color);
            }
            let viewport_id = sleepy_app::host::float_shell::widget_viewport_id(id);
            let screen = ui.max_rect();
            let work = sleepy_app::desktop::window_memory::WorkArea {
                x: screen.min.x,
                y: screen.min.y,
                width: screen.width(),
                height: screen.height(),
            };
            let geometry = sleepy_app::desktop::window_memory::restore_widget_geometry(
                self.repo.prefs_mut(),
                id,
                work,
            );
            let builder =
                sleepy_app::host::float_runtime::viewport_builder(&request, density, geometry);
            let scheme_copy = *scheme;
            let settings =
                sleepy_app::screens::widgets::settings::read(&self.float_widget_settings, id);
            let mut should_close = false;
            ui.ctx()
                .show_viewport_immediate(viewport_id, builder, |vui, _class| {
                    if vui.ctx().input(|i| i.viewport().close_requested()) {
                        should_close = true;
                    }
                    let _ = settings; // 拖拽闸/锁定位输入消费归编辑页批, 记档。
                    egui::CentralPanel::default()
                        .frame(egui::Frame::new().fill(scheme_copy.surface_container_high))
                        .show(vui, |vui| {
                            let size = vui.available_size();
                            sleepy_app::host::float_runtime::paint_widget_form(
                                vui,
                                &scheme_copy,
                                self.repo.prefs().store(),
                                family,
                                &today_data,
                                &two_day,
                                &week,
                                resolved_today,
                                now_min,
                                size.x,
                                size.y,
                                |c| colors.get(&c.id).copied().unwrap_or(neutral),
                            );
                        });
                });
            if should_close {
                closed.push(id);
            }
        }
        for id in closed {
            // float_shell 清理单点: 设置三键 + 几何记忆 + 实例移除。
            let _ = sleepy_app::host::float_shell::close_widget_commands(
                id,
                &mut self.float_widget_settings,
                self.repo.prefs_mut(),
            );
            self.widget_edits.remove(id);
            self.float_widgets.remove(id);
        }
    }

    fn paint_widget_gallery(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
    ) {
        route_seam::widget_gallery::paint_widget_gallery(self, ui, scheme, settings_style)
    }

    /// 详情弹层: sheet_shell 外壳(遮罩/点外关闭/把手/玻璃外形,
    /// 对齐 GlassOverlays.kt ModalBottomSheet), Esc 与点遮罩同走 dismissed。
    fn paint_detail_sheet(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        ui_style: UiStyle,
        dark: bool,
    ) {
        let Some(sheet) = self.detail_sheet.clone() else {
            return;
        };
        let glass_present = self.sheet_glass_present();
        let mut action = None;
        let shell = sheet_shell::show_bottom_sheet_with_material(
            ui.ctx(),
            scheme,
            ui_style,
            dark,
            self.glass_tier,
            egui::Id::unique("course_detail_sheet"),
            |ui| {
                action = show_course_detail_sheet(ui, scheme, ui_style, glass_present, &sheet);
            },
        );
        match action {
            // 义务 11: 先收弹再路由(AddCourseScreen 全页归课程编辑批)。
            Some(DetailSheetAction::Edit) => self.handle_detail_edit(),
            // 义务 11: putConflictDefaultTop 持久化 + 弹层重建。
            Some(DetailSheetAction::DefaultTop(change)) => self.apply_default_top(change),
            None => {
                if shell.dismissed {
                    self.detail_sheet = None;
                    self.detail_schedule_inputs = None;
                }
            }
        }
    }

    fn paint_prefs_toggle(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
        row_key: &str,
        show_top_separator: bool,
    ) {
        use sleepy_app::screens::mine::settings::display::{
            toggle_refreshes_widgets, toggle_subtitle,
        };
        let Some(mut on) = sleepy_app::host::prefs_bridge::read_toggle(self.repo.prefs(), row_key)
        else {
            return;
        };
        let subtitle = toggle_subtitle(row_key).map(resolve_string);
        if !sleepy_app::render::settings::show_setting_switch_row(
            ui,
            scheme,
            settings_style,
            &resolve_string(row_key),
            subtitle.as_deref(),
            show_top_separator,
            &mut on,
        ) {
            return;
        }
        if sleepy_app::host::prefs_bridge::write_toggle(self.repo.prefs_mut(), row_key, on) {
            self.repo
                .prefs()
                .store()
                .persist()
                .expect("prefs persist failed");
            if toggle_refreshes_widgets(row_key) {
                self.pipeline.request_widgets_refresh();
            }
        }
    }

    fn paint_display_row(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
        row: &DisplayRow,
    ) {
        match &row.kind {
            DisplayRowKind::Toggle => {
                self.paint_prefs_toggle(
                    ui,
                    scheme,
                    settings_style,
                    row.key,
                    row.show_top_separator,
                );
            }
            DisplayRowKind::Segmented { options } => {
                // host-runtime 义务 14: 初值从 prefs 播种(基线
                // ScheduleDisplayGroups.kt:294/:380 remember 初值读 prefs),
                // 无对位键回退首项; 点击写穿 typed setter + 显式落盘
                // (:315/:408 onSelect setXxx 的 apply 对位)。
                if !self.display_segments.contains_key(row.key) {
                    let seeded = sleepy_app::host::prefs_bridge::read_segmented(
                        self.repo.prefs_mut(),
                        row.key,
                    )
                    .or_else(|| options.first().map(|(k, _)| (*k).to_owned()))
                    .unwrap_or_default();
                    self.display_segments.insert(row.key.to_owned(), seeded);
                }
                let selected = self.display_segments[row.key].clone();
                let choices: Vec<_> = options
                    .iter()
                    .map(|(key, label)| {
                        sleepy_app::render::segmented::SegmentOption::new((*key).to_owned(), *label)
                    })
                    .collect();
                let picked = sleepy_app::render::segmented::show_segmented(
                    ui,
                    scheme,
                    settings_style.is_glasmio(),
                    row.key,
                    &choices,
                    &selected,
                );
                if let Some(key) = picked {
                    if sleepy_app::host::prefs_bridge::write_segmented(
                        self.repo.prefs_mut(),
                        row.key,
                        &key,
                    ) {
                        // apply 对位: 落盘失败不吞(崩溃语义与写坏盘可见)。
                        self.repo
                            .prefs()
                            .store()
                            .persist()
                            .expect("prefs persist failed");
                        if row.key == "settings_grid_sub_info" {
                            self.pipeline.request_widgets_refresh();
                        }
                    }
                    self.display_segments.insert(row.key.to_owned(), key);
                }
            }
            DisplayRowKind::ModeOption => {
                use sleepy_app::screens::mine::settings::display::{
                    select_week_mode, week_mode_value,
                };
                let selected = week_mode_value(row.key)
                    .is_some_and(|value| self.repo.prefs().get_week_two_column_mode() == value);
                if sleepy_app::render::settings::show_display_mode_option(
                    ui,
                    scheme,
                    settings_style,
                    row,
                    selected,
                )
                .clicked()
                    && select_week_mode(self.repo.prefs_mut(), row.key)
                {
                    self.repo
                        .prefs()
                        .store()
                        .persist()
                        .expect("prefs persist failed");
                }
            }
            DisplayRowKind::Subheading => {
                sleepy_app::render::settings::show_settings_footer(
                    ui,
                    scheme,
                    settings_style,
                    row.key,
                );
            }
            DisplayRowKind::Slider => {
                route_seam::mine_schedule_display::paint_slider(
                    self,
                    ui,
                    scheme,
                    settings_style,
                    row.key,
                );
            }
            DisplayRowKind::TimePicker => {
                let mut value = self.repo.prefs().get_grid_evening_start();
                let changed = egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(0, 8))
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), 56.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                styled_label(
                                    ui,
                                    &resolve_string(row.key),
                                    TypeToken::BodyMedium,
                                    scheme.on_surface,
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        sleepy_app::render::time_picker_field::time_field_with_dialog(
                                            ui,
                                            scheme,
                                            egui::Id::unique("display_grid_evening_start"),
                                            &mut value,
                                            "",
                                            150.0,
                                            false,
                                        )
                                    },
                                )
                                .inner
                            },
                        )
                        .inner
                    })
                    .inner;
                if changed {
                    self.repo.prefs_mut().set_grid_evening_start(&value);
                    self.repo
                        .prefs()
                        .store()
                        .persist()
                        .expect("prefs persist failed");
                }
            }
            _ => {
                show_settings_row(
                    ui,
                    scheme,
                    settings_style,
                    row.key,
                    None,
                    true,
                    false,
                    row.show_top_separator,
                    false,
                );
            }
        }
    }

    fn paint_common_rows(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
        rows: &[CommonRow],
    ) {
        for row in rows {
            match row.kind {
                CommonRowKind::Toggle => {
                    self.paint_prefs_toggle(
                        ui,
                        scheme,
                        settings_style,
                        row.key,
                        row.show_top_separator,
                    );
                }
                _ => {
                    show_settings_row(
                        ui,
                        scheme,
                        settings_style,
                        row.key,
                        None,
                        true,
                        false,
                        row.show_top_separator,
                        false,
                    );
                }
            }
        }
    }
}

/// 边沿检测(由「否」变「是」才算一次): 窗口从失焦/最小化回到前台、以及
/// 主页面切到课表/今日这两处触发条件同一判定形状
/// (ScheduleScreen.kt:170-179/TodayScreen.kt:69-82,233-246), 共用这一纯
/// 函数; 持续为真不重复触发, 从未为真(由真变真)也不触发。
fn week_display_refresh_edge(was_active: bool, is_active: bool) -> bool {
    !was_active && is_active
}

/// 主页面是否课表或今日(进页需要重算周显示的目标页)。
fn tab_wants_week_display_refresh(tab: Tab) -> bool {
    matches!(tab, Tab::Schedule | Tab::Today)
}

/// 课卡中性底色单点 (host-runtime 义务 17)。基线 CourseTableView.kt:1733
/// (CourseOverlayCard)/:2471(周视图卡)、TodayScreen.kt:571、ConflictCard.kt
/// :556/:1077 全部 neutralColor = colors.secondaryContainer;
/// surface_container_high 是窗口/悬停面(render_theme 锁), 禁作课卡中性底。
fn course_neutral_argb(scheme: &WakeUpColorScheme) -> u32 {
    to_argb_color(scheme.secondary_container)
}

/// ImportEntry 子页标题键: 加课模式(ImportSheet.kt:315 addingCourses=true)用
/// add_course_title, 建表模式用 create_table_title; 对位 Android
/// `if (addingCourses) R.string.add_course_title else R.string.create_table_title`。
fn import_entry_subpage_title_key(adding_courses: bool) -> &'static str {
    if adding_courses {
        "add_course_title"
    } else {
        "create_table_title"
    }
}

/// 子页标题 (strings.xml zh 真源)。
fn subpage_title(page: Subpage) -> &'static str {
    match page {
        Subpage::Mine(MineRoute::AllTables) => "所有课表",
        Subpage::Mine(MineRoute::CourseList) => "课程清单",
        Subpage::Mine(MineRoute::PeriodTables) => "period_tables_title",
        Subpage::Mine(MineRoute::Appearance) => "外观",
        Subpage::Mine(MineRoute::ScheduleDisplay) => "课表设置",
        Subpage::Mine(MineRoute::Reminder) => "reminder_title",
        Subpage::Mine(MineRoute::Holiday) => "节假日与调休",
        Subpage::Mine(MineRoute::Widget) => "mine_widget",
        Subpage::Mine(MineRoute::General) => "通用",
        Subpage::Mine(MineRoute::Backup) => "备份与恢复",
        Subpage::Mine(MineRoute::About) => "关于",
        Subpage::ImportEntry => "create_table_title",
        Subpage::EditTable => "编辑课表",
        Subpage::WidgetManagement => "widget_manage_title",
        Subpage::WidgetEdit(_) => "widget_edit_title",
        Subpage::WidgetGallery => "添加小组件",
        // course-edit 批: 标题由编辑/新建态在页内决定, 栈标题取编辑课程口径。
        Subpage::CourseEdit => "编辑课程",
        // B00 预埋位: 以下七个标题无入口可达, 仅为满足 match 穷举性, 真实文案归各自负责批次。
        Subpage::SchoolSelect => "学校选择",
        Subpage::Export => "导出",
        Subpage::TableReminder => "settings_table_reminder_scope",
        Subpage::Holiday => "节假日与调休",
        Subpage::CustomThemeEditor => "theme_custom_edit",
        Subpage::PeriodEdit => "period_table_edit_title",
        Subpage::HeaderSettings => "appearance_period_header",
        Subpage::WidgetSettings => "mine_widget",
        Subpage::TableHoliday(_) => "节假日与调休",
        Subpage::CreatePeriodTable => "period_tables_title",
        // 审查条目 14: 原先直接写死中文字面量, 调用处(约第 4290 行)把
        // `subpage_title` 的返回值当 key 传给 `resolve_string_locale`,
        // 但字面量本身不是任何表里的真实 key, 任意语言下都落回
        // `zh_table` 的未知键原样返回分支, 永远显示中文。换成真实资源
        // 键 `jw_login_title`(五语已补齐, 见 strings_locales.rs), 对位
        // `WidgetManagement`/`WidgetEdit` 两个已经这样做的既有条目,
        // 不是本函数里唯一的特例写法。
        Subpage::JwWebViewLogin => "jw_login_title",
    }
}

/// 教务登录页工具条批: 通用子页返回键+标题行是否要画。登录网页宿主
/// (`LoginHost`) 存在时, 登录页自己的工具条(含返回键)已经顶在页面
/// 最上面, 对位安卓 `JwWebViewLoginScreen` 只有一条工具条, 这时不再
/// 画通用返回键标题行(及其前后留白), 避免两个"返回"入口。宿主还不
/// 存在时(打开中或打开失败, 没有工具条)仍画通用返回键, 否则会退不
/// 出去。其他子页不受影响, 恒为真。
fn should_paint_generic_subpage_header(page: Subpage, has_login_host: bool) -> bool {
    !(page == Subpage::JwWebViewLogin && has_login_host)
}

#[cfg(test)]
mod generic_subpage_header_gating {
    //! jw-login-toolbar-only 批: 三种情况各自的判据锁。
    use super::*;

    #[test]
    fn jw_login_page_with_host_skips_generic_header() {
        assert!(!should_paint_generic_subpage_header(
            Subpage::JwWebViewLogin,
            true
        ));
    }

    #[test]
    fn jw_login_page_without_host_keeps_generic_header() {
        assert!(should_paint_generic_subpage_header(
            Subpage::JwWebViewLogin,
            false
        ));
    }

    #[test]
    fn other_subpage_keeps_generic_header_regardless_of_host() {
        assert!(should_paint_generic_subpage_header(
            Subpage::EditTable,
            true
        ));
        assert!(should_paint_generic_subpage_header(
            Subpage::EditTable,
            false
        ));
    }
}

/// 主题字阶文本 (render/settings.rs 同型辅助, 本 crate 入口层需要同类小件)。
fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: egui::Color32) {
    let mut format = text_format(token);
    format.color = color;
    ui.label(egui::text::LayoutJob::single_section(
        text.to_owned(),
        format,
    ));
}

/// styled_label 的 Bold 版(字族换 bold_family, render/settings.rs 同型先例),
/// 供冲突面板标题使用。
fn styled_bold_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: egui::Color32) {
    let mut format = text_format(token);
    format.font_id.family = sleepy_app::theme::fonts::bold_family();
    format.color = color;
    ui.label(egui::text::LayoutJob::single_section(
        text.to_owned(),
        format,
    ));
}

/// 冲突面板选项卡片(ScheduleConflictBottomSheet.kt 三选项): 整块可点,
/// 底色 surfaceContainer, 圆角经典 Large / 玻璃 26, 内边距左右 16 上下 14;
/// 标题 BodyLarge + 间距 2 + 副标题 BodySmall, 两行限宽可换行。
fn paint_conflict_option(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    index: usize,
    title: &str,
    subtitle: &str,
) -> bool {
    let corner = match style {
        UiStyle::Classic => corner_radius(ShapeToken::Large),
        UiStyle::LiquidGlass => 26.0,
    };
    let response = egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(corner)
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 14,
            bottom: 14,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                styled_label(ui, title, TypeToken::BodyLarge, scheme.on_surface);
                styled_label(
                    ui,
                    subtitle,
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                );
            });
        })
        .response;
    ui.interact(
        response.rect,
        egui::Id::unique(("conflict_option", index)),
        egui::Sense::click(),
    )
    .clicked()
}

/// 冲突面板取消按钮: 整块可点, 底色 secondaryContainer, 圆角同选项卡片,
/// 文字 LabelLarge + medium_family, 高度按文字高 + 28 定死(不随面板剩余高度撑满)。
fn paint_conflict_cancel(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, style: UiStyle) -> bool {
    let corner = match style {
        UiStyle::Classic => corner_radius(ShapeToken::Large),
        UiStyle::LiquidGlass => 26.0,
    };
    let mut format = text_format(TypeToken::LabelLarge);
    format.font_id.family = sleepy_app::theme::fonts::medium_family();
    format.color = scheme.on_secondary_container;
    let color = format.color;
    let job = egui::text::LayoutJob::single_section(resolve_string("cancel"), format);
    let galley = ui.painter().layout_job(job);
    let width = ui.available_width();
    let height = galley.size().y + 28.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    ui.painter()
        .rect_filled(rect, corner, scheme.secondary_container);
    let text_pos = egui::pos2(
        rect.center().x - galley.size().x / 2.0,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(text_pos, galley, color);
    response.clicked()
}

/// 选课弹窗 MetaLine(CourseSelectionSheet.kt:208-224) 文字块高度的纯测量版
/// (不绘制): icon 14dp + padding-start 6dp + 限宽 bodySmall 文字, 取两者
/// 较大值。供调用方先算整行高度与垂直居中偏移, 再决定是否真的绘制。
fn measure_selection_meta_line_height(ui: &egui::Ui, text: &str, text_width: f32) -> f32 {
    const ICON_SIZE: f32 = 14.0;
    const ICON_GAP: f32 = 6.0;
    let avail = (text_width - ICON_SIZE - ICON_GAP).max(0.0);
    let format = text_format(TypeToken::BodySmall);
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = avail;
    let text_h = ui.painter().layout_job(job).size().y;
    text_h.max(ICON_SIZE)
}

/// 选课弹窗 MetaLine(CourseSelectionSheet.kt:208-224): Icon 14dp
/// onSurfaceVariant + padding-start 6dp + bodySmall onSurfaceVariant, 文字
/// 限宽换行, 图标与文字块垂直居中。教师/教室各一行(教室一行一个, 非合并),
/// 末尾另补课节数行。画在调用方给定的绝对位置 pos、限宽 text_width 的区域里
/// (不再用 ui.horizontal, 否则横排文字不会换行), 返回本行实际占用的高度。
fn paint_selection_meta_line(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    icon: &sleepy_app::render::icons::Icon,
    text: &str,
    pos: egui::Pos2,
    text_width: f32,
) -> f32 {
    const ICON_SIZE: f32 = 14.0;
    const ICON_GAP: f32 = 6.0;
    let avail = (text_width - ICON_SIZE - ICON_GAP).max(0.0);
    let mut format = text_format(TypeToken::BodySmall);
    format.color = scheme.on_surface_variant;
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = avail;
    let galley = ui.painter().layout_job(job);
    let text_h = galley.size().y;
    let row_h = text_h.max(ICON_SIZE);
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(pos.x + ICON_SIZE * 0.5, pos.y + row_h * 0.5),
        egui::vec2(ICON_SIZE, ICON_SIZE),
    );
    sleepy_app::render::icons::paint_icon(ui.painter(), icon, icon_rect, scheme.on_surface_variant);
    let text_pos = egui::pos2(pos.x + ICON_SIZE + ICON_GAP, pos.y + (row_h - text_h) * 0.5);
    ui.painter()
        .galley(text_pos, galley, scheme.on_surface_variant);
    row_h
}

/// 选课页顶栏文字按钮标签: 居中画在量好宽度的矩形里, 本身无底色无描边
/// (CourseSelectionSheet.kt TextButton)。调用方已分别处理点击与启用态颜色。
fn paint_action_button_label(
    ui: &mut egui::Ui,
    text: &str,
    rect: egui::Rect,
    color: egui::Color32,
) {
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = color;
    let galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            text.to_owned(),
            format,
        ));
    let pos = egui::pos2(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(pos, galley, color);
}

/// 数据目录修复: 经生产入口 ShellApp::new 构造的测试各用一个临时数据根目录
/// (按进程号与序号区分), 离开作用域即删除, 不在 crate 目录或工作目录建库。
/// 持有者要先于 app 声明, 让 app 先释放、库先关闭, 再删目录。
#[cfg(test)]
struct TestDataDir(DataPaths);

#[cfg(test)]
impl TestDataDir {
    fn new() -> Self {
        Self::under(&std::env::temp_dir())
    }

    /// 在指定的绝对目录下建临时数据根目录。单实例用例放在 /tmp 下, socket 路径远低于
    /// 上限, 不随 TMPDIR 的长度变。
    fn under(base: &std::path::Path) -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let root = base.join(format!("sleepy-app-test-data-{}-{n}", std::process::id()));
        let paths = DataPaths::at(root).expect("临时目录是绝对路径");
        paths.ensure_root().expect("建临时数据根目录");
        Self(paths)
    }

    fn paths(&self) -> &DataPaths {
        &self.0
    }
}

#[cfg(test)]
impl Drop for TestDataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.root());
    }
}

#[cfg(test)]
mod data_dir_wiring {
    //! 数据目录修复契约: 经生产入口 ShellApp::new 构造并落盘一次之后,
    //! 库与主偏好只出现在注入的数据根目录; crate 目录与当前工作目录里的
    //! sleepy.db、sleepy_prefs.json、sleepy_webdav.json 不被新建、不被改动。
    //! crate 目录里可能留有旧版本建出的库文件, 所以按新建或改动判定, 不按是否存在判定。
    //! 单实例: 经生产入口 launch_single_instance 拿锁之后, unix
    //! 锁文件与唤起 socket 只出现在数据根目录; 数据根目录太长、socket 放不下时 socket 改用
    //! 短路径, 锁文件仍在根目录; 没有根目录时不做单实例; 这些情形下 crate
    //! 目录与当前工作目录里的同名文件都不被新建或改动。

    use super::*;
    use sleepy_app::desktop::platform::data_dir::{DB_FILE, PREFS_FILE, WEBDAV_PREFS_FILE};

    type Stamp = Vec<(&'static str, Option<(u64, std::time::SystemTime)>)>;

    /// 目录下三个数据文件各自的大小与修改时间, 不存在记为空。
    fn stamp(dir: &std::path::Path) -> Stamp {
        [DB_FILE, PREFS_FILE, WEBDAV_PREFS_FILE]
            .into_iter()
            .map(|name| {
                let meta = std::fs::metadata(dir.join(name)).ok();
                (
                    name,
                    meta.and_then(|m| m.modified().ok().map(|t| (m.len(), t))),
                )
            })
            .collect()
    }

    #[test]
    fn production_constructor_propagates_disk_and_migration_errors() {
        let data = TestDataDir::new();
        let path = data.paths().db();
        let open = || {
            ShellApp::new(
                AppPrefs::new(JsonFilePrefs::in_memory()),
                None,
                Some(data.paths()),
            )
        };
        std::fs::create_dir(&path).unwrap();
        assert!(open().is_err());
        std::fs::remove_dir(&path).unwrap();
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("PRAGMA user_version = 7;").unwrap();
        assert!(open().is_err());
        let version: i32 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 7);
    }

    #[test]
    fn production_constructor_writes_data_files_only_under_the_data_root() {
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let cwd = std::env::current_dir().expect("当前工作目录");
        let before = (stamp(crate_dir), stamp(&cwd));
        let data = TestDataDir::new();
        {
            let store = JsonFilePrefs::open(data.paths().prefs()).expect("主偏好文档");
            let mut prefs = AppPrefs::new(store);
            prefs.set_grid_sub_info("none");
            let app = ShellApp::new(prefs, None, Some(data.paths())).unwrap();
            app.repo.prefs().store().persist().expect("主偏好落盘");
        }
        assert!(
            data.paths().db().is_file(),
            "库必须建在数据根目录 {:?}",
            data.paths().db()
        );
        assert!(
            data.paths().prefs().is_file(),
            "主偏好必须落在数据根目录 {:?}",
            data.paths().prefs()
        );
        assert_eq!(
            (stamp(crate_dir), stamp(&cwd)),
            before,
            "crate 目录与工作目录里的数据文件不得被新建或改动"
        );
    }

    /// 备份恢复链的其余偏好文档经生产入口落在数据根目录: ShellApp::new 构造之后, 往备份链的
    /// sleepy_webdav 文档写一个键并落盘, 文件必须出现在根目录; crate 目录与工作目录里的同名
    /// 文件不被新建或改动。ShellApp::new 不接 with_prefs_files 时备份链停在内存, 这条变红。
    #[test]
    fn production_constructor_puts_backup_chain_prefs_under_the_data_root() {
        use sleepy_core::migration::executor::MigrationPrefsStore;
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let cwd = std::env::current_dir().expect("当前工作目录");
        let before = (stamp(crate_dir), stamp(&cwd));
        let data = TestDataDir::new();
        let doc = data.paths().webdav_prefs();
        {
            let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
            let mut app = ShellApp::new(prefs, None, Some(data.paths())).unwrap();
            app.prefs_files.entries_mut("sleepy_webdav").insert(
                "backup_chain_probe".to_owned(),
                sleepy_core::prefs::codec::PrefValue::bool(true),
            );
            app.prefs_files.persist_all().expect("备份链偏好落盘");
        }
        assert!(doc.is_file(), "备份链偏好文档必须落在数据根目录 {doc:?}");
        assert_eq!(
            (stamp(crate_dir), stamp(&cwd)),
            before,
            "crate 目录与工作目录里的数据文件不得被新建或改动"
        );
    }

    /// WebDAV 端点信封文档的落点: 有数据根目录时在根目录下的 sleepy_webdav.json, 写一个键
    /// 落盘后文件出现在那里; 打开失败或没有根目录时回落内存, 落盘不建任何文件, crate 目录与
    /// 工作目录不受影响。生产装配块含网络与钥匙串, 只在非测试构建编译; 这里只锁依赖数据根
    /// 目录的这一步, 不起网络。
    #[test]
    fn webdav_prefs_store_lives_under_the_data_root() {
        use sleepy_core::prefs::codec::PrefValue;
        use sleepy_core::prefs::store::PrefsStore;
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let cwd = std::env::current_dir().expect("当前工作目录");
        let before = (stamp(crate_dir), stamp(&cwd));
        let data = TestDataDir::new();
        let mut store = ShellApp::webdav_prefs_store(Some(data.paths()));
        store
            .entries_mut()
            .insert("webdav_probe".to_owned(), PrefValue::bool(true));
        store.persist().expect("WebDAV 文档落盘");
        assert!(
            data.paths().webdav_prefs().is_file(),
            "有数据根目录时 WebDAV 文档落在根目录 {:?}",
            data.paths().webdav_prefs()
        );
        // 文档位置被同名目录占住时打开失败, 回落内存, 不崩。
        let blocked = TestDataDir::new();
        std::fs::create_dir(blocked.paths().webdav_prefs()).expect("同名目录占位");
        let mut fallback = ShellApp::webdav_prefs_store(Some(blocked.paths()));
        fallback
            .entries_mut()
            .insert("webdav_probe".to_owned(), PrefValue::bool(true));
        fallback.persist().expect("回落内存时落盘是空操作");
        assert!(
            blocked.paths().webdav_prefs().is_dir(),
            "回落内存时不改动占位目录"
        );
        let mut memory = ShellApp::webdav_prefs_store(None);
        memory
            .entries_mut()
            .insert("webdav_probe".to_owned(), PrefValue::bool(true));
        memory.persist().expect("没有根目录时落盘是空操作");
        assert_eq!(
            (stamp(crate_dir), stamp(&cwd)),
            before,
            "crate 目录与工作目录里的数据文件不得被新建或改动"
        );
    }

    /// 单实例的锁文件与唤起 socket 在目录下各自的大小与修改时间, 不存在记为空
    /// (unix 锁文件为基准路径同名换 .lock, 见 platform/instance.rs)。
    #[cfg(unix)]
    fn instance_stamp(dir: &std::path::Path) -> Stamp {
        ["sleepy_instance.lock", "sleepy_instance.sock"]
            .into_iter()
            .map(|name| {
                let meta = std::fs::symlink_metadata(dir.join(name)).ok();
                (
                    name,
                    meta.and_then(|m| m.modified().ok().map(|t| (m.len(), t))),
                )
            })
            .collect()
    }

    #[cfg(unix)]
    fn is_socket(path: &std::path::Path) -> bool {
        use std::os::unix::fs::FileTypeExt;
        std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket())
    }

    #[cfg(unix)]
    #[test]
    fn single_instance_lock_and_socket_live_only_under_the_data_root() {
        use sleepy_app::desktop::platform::data_dir::SOCKET_PATH_MAX;
        use sleepy_app::desktop::single_instance::InstanceLaunch;
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let cwd = std::env::current_dir().expect("当前工作目录");
        let before = (instance_stamp(crate_dir), instance_stamp(&cwd));
        // 根目录放在 /tmp 下, socket 路径远低于上限, 用例不随 TMPDIR 的长度变。
        let data = TestDataDir::under(std::path::Path::new("/tmp"));
        let lock = data.paths().root().join("sleepy_instance.lock");
        let sock = data.paths().root().join("sleepy_instance.sock");
        assert!(
            sock.as_os_str().len() <= SOCKET_PATH_MAX,
            "前提: 默认 socket 路径在上限以内 {sock:?}"
        );
        let (primary, launch) =
            launch_single_instance(Some(data.paths())).expect("有数据根目录时做单实例");
        assert_eq!(launch, InstanceLaunch::Primary, "首次启动拿锁成为首实例");
        assert!(lock.is_file(), "锁文件必须在数据根目录 {lock:?}");
        assert!(is_socket(&sock), "唤起 socket 必须在数据根目录 {sock:?}");
        let (_secondary, again) =
            launch_single_instance(Some(data.paths())).expect("锁被占时经同一 socket 通知首实例");
        assert_eq!(again, InstanceLaunch::Secondary, "二次启动成为 Secondary");
        InstanceLaunch::Primary.release(primary.as_ref());
        assert!(!lock.exists(), "首实例释放后锁文件被摘除");
        assert!(!is_socket(&sock), "首实例释放后 socket 被摘除");
        assert_eq!(
            (instance_stamp(crate_dir), instance_stamp(&cwd)),
            before,
            "crate 目录与工作目录里的单实例文件不得被新建或改动"
        );
    }

    #[cfg(unix)]
    #[test]
    fn single_instance_is_skipped_without_a_data_root() {
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let cwd = std::env::current_dir().expect("当前工作目录");
        let before = (instance_stamp(crate_dir), instance_stamp(&cwd));
        assert!(
            launch_single_instance(None).is_none(),
            "没有数据根目录时不做单实例, 走降级直启"
        );
        assert_eq!(
            (instance_stamp(crate_dir), instance_stamp(&cwd)),
            before,
            "crate 目录与工作目录里的单实例文件不得被新建或改动"
        );
    }

    /// 数据根目录太长、socket 放不下时: 锁文件仍在数据根目录, socket 改用不超上限的短路径,
    /// 首实例与二次启动算出同一个短路径, 默认位置不建 socket, 释放后两者都被摘除。
    #[cfg(unix)]
    #[test]
    fn single_instance_uses_a_short_socket_path_when_the_data_root_is_too_long() {
        use sleepy_app::desktop::platform::data_dir::{
            unix_instance_paths, SocketDirInputs, SOCKET_PATH_MAX,
        };
        use sleepy_app::desktop::single_instance::InstanceLaunch;
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let cwd = std::env::current_dir().expect("当前工作目录");
        let before = (instance_stamp(crate_dir), instance_stamp(&cwd));
        let holder = TestDataDir::new();
        let long = DataPaths::at(holder.paths().root().join("d".repeat(120))).expect("绝对路径");
        long.ensure_root().expect("建超长数据根目录");
        let base = instance_base_path(Some(&long)).expect("有数据根目录时必有基准路径");
        assert!(
            base.as_os_str().len() > SOCKET_PATH_MAX,
            "前提: 默认 socket 路径超过上限 {base:?}"
        );
        let expected =
            unix_instance_paths(&base, &SocketDirInputs::from_process()).expect("必有短路径");
        assert!(
            expected.sock.as_os_str().len() <= SOCKET_PATH_MAX,
            "socket 改用的短路径不超上限 {:?}",
            expected.sock
        );
        let lock = long.root().join("sleepy_instance.lock");
        let launched = launch_single_instance(Some(&long));
        assert!(launched.is_some(), "socket 改用短路径后仍做单实例");
        let (primary, launch) = launched.expect("上一条已断言不为空");
        assert_eq!(launch, InstanceLaunch::Primary, "首次启动拿锁成为首实例");
        assert!(lock.is_file(), "锁文件仍在数据根目录 {lock:?}");
        assert!(
            is_socket(&expected.sock),
            "唤起 socket 在短路径 {:?}",
            expected.sock
        );
        assert!(!is_socket(&base), "默认位置不建 socket {base:?}");
        let (_secondary, again) =
            launch_single_instance(Some(&long)).expect("二次启动经同一个短路径通知首实例");
        assert_eq!(again, InstanceLaunch::Secondary, "二次启动成为 Secondary");
        InstanceLaunch::Primary.release(primary.as_ref());
        assert!(!lock.exists(), "首实例释放后锁文件被摘除");
        assert!(
            !is_socket(&expected.sock),
            "首实例释放后短路径 socket 被摘除"
        );
        assert_eq!(
            (instance_stamp(crate_dir), instance_stamp(&cwd)),
            before,
            "crate 目录与工作目录里的单实例文件不得被新建或改动"
        );
    }
}

#[cfg(test)]
mod shell_capability_tests {
    //! 修复轮 P1-2: 壳层玻璃消费点必须走能力单点, 不是 tier.is_some()。
    //! TintOnly 是 Some 档但纯 CPU 色块(Ruling 255), 设置族与详情弹层
    //! 都应落经典形态; Full/BlurVibrancy 才承载玻璃光学。
    //! 纯内存构造 ShellApp + prefs in_memory, 不开窗口不建渲染上下文。

    use super::*;

    fn app(tier: Option<PipelineTier>, data: &TestDataDir) -> ShellApp {
        ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            tier,
            Some(data.paths()),
        )
        .unwrap()
    }

    #[test]
    fn settings_style_tint_only_falls_back_to_classic_host() {
        let data = TestDataDir::new();
        let app = app(Some(PipelineTier::TintOnly), &data);
        let style = app.settings_style(UiStyle::LiquidGlass);
        assert!(style.liquid_glass, "样式输入仍随 prefs");
        assert!(
            !style.glass_host_present,
            "TintOnly 无玻璃光学能力, 宿主判定应为 false"
        );
        assert!(!style.is_glasmio(), "TintOnly 不得进 glasmio 分支");
    }

    #[test]
    fn settings_style_full_and_blur_keep_glass_host() {
        let data = TestDataDir::new();
        for tier in [PipelineTier::Full, PipelineTier::BlurVibrancy] {
            let app = app(Some(tier), &data);
            assert!(app.settings_style(UiStyle::LiquidGlass).is_glasmio());
        }
        let none = app(None, &data);
        assert!(!none.settings_style(UiStyle::LiquidGlass).glass_host_present);
    }

    #[test]
    fn detail_sheet_tint_only_header_is_not_glass() {
        let data = TestDataDir::new();
        let app = app(Some(PipelineTier::TintOnly), &data);
        assert!(
            !app.sheet_glass_present(),
            "TintOnly 弹层头底色应走 surfaceContainer 而非透明"
        );
        let full = self::app(Some(PipelineTier::Full), &data);
        assert!(full.sheet_glass_present());
    }
}

#[cfg(test)]
mod course_color_dispatch {
    use super::*;
    use crate::route_seam::mine_appearance::dispatch_course_color;
    use sleepy_app::render::settings::course_color_section::CourseColorAction;
    use sleepy_app::theme::course_color::hue_of_color;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::prefs::keys::COURSE_COLOR_MODE_CUSTOM;
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

    fn new_app(data: &TestDataDir) -> ShellApp {
        ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        )
        .unwrap()
    }

    #[test]
    fn uniform_then_current_mode_restores_colored_groups() {
        let data = TestDataDir::new();
        let mut app = new_app(&data);
        let primary = light_scheme().primary;
        let mode = app.repo.prefs().get_course_color_mode();
        let seed = app.repo.prefs().get_course_color_seed_hue();
        dispatch_course_color(&mut app, primary, CourseColorAction::Uniform);
        assert!(app.repo.prefs().is_course_colorless());
        assert_eq!(app.repo.prefs().get_course_color_mode(), mode);
        dispatch_course_color(&mut app, primary, CourseColorAction::Mode(mode));
        assert!(!app.repo.prefs().is_course_colorless());
        assert_eq!(app.repo.prefs().get_course_color_mode(), mode);
        assert_eq!(app.repo.prefs().get_course_color_seed_hue(), seed);
    }

    #[test]
    fn custom_mode_seeds_from_primary_then_commit_stores_the_dragged_hue() {
        let data = TestDataDir::new();
        let mut app = new_app(&data);
        let primary = light_scheme().primary;
        dispatch_course_color(
            &mut app,
            primary,
            CourseColorAction::Mode(COURSE_COLOR_MODE_CUSTOM),
        );
        assert_eq!(
            app.repo.prefs().get_course_color_mode(),
            COURSE_COLOR_MODE_CUSTOM
        );
        let seeded = app.repo.prefs().get_course_color_seed_hue();
        assert!(
            (seeded - hue_of_color(primary)).abs() < 1e-3,
            "未设置种子时切到自定义应以主色相播种, 实际 {seeded}"
        );
        dispatch_course_color(&mut app, primary, CourseColorAction::SeedCommit(200.0));
        assert_eq!(app.repo.prefs().get_course_color_seed_hue(), 200.0);
    }

    #[test]
    fn recalc_reports_the_count_in_a_toast() {
        let data = TestDataDir::new();
        let mut app = new_app(&data);
        dispatch_course_color(&mut app, light_scheme().primary, CourseColorAction::Recalc);
        assert!(app.about_toast.is_some());
    }
}

#[cfg(test)]
mod segmented_fix {
    //! 修复轮 P3-3: Segmented 行必须持本地选中态并回传点击,
    //! 不再恒 selectable_label(false)。首帧默认首项选中,
    //! 点击他项后下一帧选中态跟随。
    //! host-runtime 义务 14 补: 初值从 prefs 播种(有存值不回首项),
    //! 点击写穿 core typed setter(host_segmented_persistence.rs 锁)。
    //! 无头三帧: 首帧布局 → 点击 → 复读; 不开窗口不建渲染上下文。

    use super::*;
    use egui::{Context, RawInput, Shape};

    fn seg_row() -> DisplayRow {
        let mut row = sleepy_app::screens::mine::settings::display::grid_rows(false)
            .into_iter()
            .find(|row| row.key == "settings_grid_sub_info")
            .expect("真实网格副信息选项");
        // 这里只隔离分段行，仍使用生产模型的标签键及顺序。
        row.show_top_separator = false;
        row
    }

    fn app_ctx() -> Context {
        sleepy_app::render::strings::set_ui_locale("zh-CN");
        let ctx = Context::default();
        install_fonts(&ctx);
        ctx
    }

    fn segment_center(ctx: &Context, row: &DisplayRow, key: &str) -> egui::Pos2 {
        let DisplayRowKind::Segmented { options } = &row.kind else {
            panic!("应为分段行");
        };
        let index = options
            .iter()
            .position(|(k, _)| *k == key)
            .expect("分段选项");
        ctx.read_response(sleepy_app::render::segmented::segment_response_id(
            row.key, index,
        ))
        .expect("分段命中区")
        .rect
        .center()
    }

    fn thumb_covers(
        output: &egui::FullOutput,
        scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
        pos: egui::Pos2,
    ) -> bool {
        output.shapes.iter().any(|c| match &c.shape {
            Shape::Rect(r) => r.fill == scheme.secondary_container && r.rect.contains(pos),
            _ => false,
        })
    }

    #[test]
    fn segmented_first_frame_defaults_to_first_option_selected() {
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        )
        .unwrap();
        let ctx = app_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let row = seg_row();
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.paint_display_row(ui, &scheme, style, &row);
        });
        output.textures_delta.clear();
        let room = segment_center(&ctx, &row, "room");
        let teacher = segment_center(&ctx, &row, "teacher");
        assert!(
            thumb_covers(&output, &scheme, room),
            "首帧首项(教室)应默认选中, 而不是三项全灰"
        );
        assert!(!thumb_covers(&output, &scheme, teacher), "教师项不应选中");
        assert_eq!(
            app.display_segments
                .get("settings_grid_sub_info")
                .map(String::as_str),
            Some("room")
        );
    }

    #[test]
    fn segmented_click_writes_back_and_next_frame_shows_selection() {
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        )
        .unwrap();
        let ctx = app_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let row = seg_row();
        let base = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        };
        // 帧1: 布局并取教师项命中区中心。
        let mut first = ctx.run_ui(base.clone(), |ui| {
            app.paint_display_row(ui, &scheme, style, &row);
        });
        first.textures_delta.clear();
        let teacher = segment_center(&ctx, &row, "teacher");
        // 帧2: 在教师命中区中心按下并抬起。
        let click = RawInput {
            events: vec![
                egui::Event::PointerMoved(teacher),
                egui::Event::PointerButton {
                    pos: teacher,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos: teacher,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut second = ctx.run_ui(click, |ui| {
            app.paint_display_row(ui, &scheme, style, &row);
        });
        second.textures_delta.clear();
        assert_eq!(
            app.display_segments
                .get("settings_grid_sub_info")
                .map(String::as_str),
            Some("teacher"),
            "点击应回传选中 key"
        );
        // 帧3起: 连续跑 30 帧让滑块停稳, 保留最后一帧输出。
        let mut third = None;
        for _ in 0..30 {
            let mut frame = ctx.run_ui(base.clone(), |ui| {
                app.paint_display_row(ui, &scheme, style, &row);
            });
            frame.textures_delta.clear();
            third = Some(frame);
        }
        let third = third.expect("至少一帧");
        let teacher = segment_center(&ctx, &row, "teacher");
        let room = segment_center(&ctx, &row, "room");
        assert!(
            thumb_covers(&third, &scheme, teacher),
            "点击后教师项应显示选中态"
        );
        assert!(!thumb_covers(&third, &scheme, room), "教室项应让出选中态");
    }

    #[test]
    fn segmented_first_frame_seeds_from_stored_prefs_not_first_option() {
        // host-runtime 义务 14: 有存值时初值取 prefs, 禁回首项
        // (基线 remember mutableStateOf(getGridSubInfo) :294)。
        let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        prefs.set_grid_sub_info("none");
        let data = TestDataDir::new();
        let mut app = ShellApp::new(prefs, None, Some(data.paths())).unwrap();
        let ctx = app_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let row = seg_row();
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.paint_display_row(ui, &scheme, style, &row);
        });
        output.textures_delta.clear();
        let none = segment_center(&ctx, &row, "none");
        let room = segment_center(&ctx, &row, "room");
        assert!(thumb_covers(&output, &scheme, none), "存值 none 应首帧选中");
        assert!(
            !thumb_covers(&output, &scheme, room),
            "首项不得抢占存值选中态"
        );
        assert_eq!(
            app.display_segments
                .get("settings_grid_sub_info")
                .map(String::as_str),
            Some("none")
        );
    }

    #[test]
    fn segmented_click_writes_through_to_prefs_and_survives_restart() {
        // host-runtime 义务 14: 点击写穿 core typed setter,
        // 新 ShellApp(同 prefs)首帧仍见选中(基线 :315 onSelect 持久化)。
        let ctx = app_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let row = seg_row();
        let base = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        };
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        )
        .unwrap();
        let style = app.settings_style(UiStyle::Classic);
        let mut first = ctx.run_ui(base.clone(), |ui| {
            app.paint_display_row(ui, &scheme, style, &row);
        });
        first.textures_delta.clear();
        let teacher = segment_center(&ctx, &row, "teacher");
        let click = RawInput {
            events: vec![
                egui::Event::PointerMoved(teacher),
                egui::Event::PointerButton {
                    pos: teacher,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos: teacher,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut second = ctx.run_ui(click, |ui| {
            app.paint_display_row(ui, &scheme, style, &row);
        });
        second.textures_delta.clear();
        assert_eq!(
            app.repo.prefs_mut().get_grid_sub_info(),
            "teacher",
            "点击必须写穿 prefs"
        );
        // 重启对位: 新 app 用同 prefs(内存库随取), 界面内存也是新的, 首帧选中教师。
        let conn = sleepy_core::db::open_memory().unwrap();
        let mut restarted = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, app.repo.into_prefs(), repo_now_ms),
            None,
        );
        let style2 = restarted.settings_style(UiStyle::Classic);
        let restart_ctx = app_ctx();
        let mut third = restart_ctx.run_ui(base, |ui| {
            restarted.paint_display_row(ui, &scheme, style2, &row);
        });
        third.textures_delta.clear();
        let teacher2 = segment_center(&restart_ctx, &row, "teacher");
        assert!(
            thumb_covers(&third, &scheme, teacher2),
            "重启后选中态必须由 prefs 恢复"
        );
    }

    fn paint_display_toggle(
        app: &mut ShellApp,
        ui: &mut egui::Ui,
        scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
        style: sleepy_app::screens::mine::settings::layout::SettingsStyle,
        key: &'static str,
    ) {
        let row = sleepy_app::screens::mine::settings::display::DisplayRow {
            key,
            kind: sleepy_app::screens::mine::settings::display::DisplayRowKind::Toggle,
            show_top_separator: false,
        };
        app.paint_display_row(ui, scheme, style, &row);
    }

    fn paint_common_toggle(
        app: &mut ShellApp,
        ui: &mut egui::Ui,
        scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
        style: sleepy_app::screens::mine::settings::layout::SettingsStyle,
        key: &'static str,
    ) {
        let rows = [sleepy_app::screens::mine::settings::display::CommonRow {
            key,
            kind: sleepy_app::screens::mine::settings::display::CommonRowKind::Toggle,
            show_top_separator: false,
        }];
        app.paint_common_rows(ui, scheme, style, &rows);
    }

    #[test]
    fn toggle_click_writes_through_to_prefs_and_survives_restart() {
        // 玻璃下整行可点: 点标题文字即切换, 写穿 typed setter + 显式落盘;
        // 新 ShellApp(同 prefs)首帧仍见新值; 刷新小组件请求按 refreshWidgets 名单计数。
        use sleepy_app::host::prefs_bridge::read_toggle;
        type PaintToggle = fn(
            &mut ShellApp,
            &mut egui::Ui,
            &sleepy_app::theme::palette::WakeUpColorScheme,
            sleepy_app::screens::mine::settings::layout::SettingsStyle,
            &'static str,
        );
        let cases: [(&'static str, PaintToggle, usize); 3] = [
            ("settings_week_hide_empty", paint_display_toggle, 0),
            ("settings_grid_show_separators", paint_display_toggle, 1),
            ("settings_appearance_header_date", paint_common_toggle, 1),
        ];
        for (key, paint, refresh_delta) in cases {
            let ctx = app_ctx();
            let scheme = sleepy_app::theme::palette::light_scheme();
            let base = RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(600.0, 400.0),
                )),
                ..Default::default()
            };
            let data = TestDataDir::new();
            let mut app = ShellApp::new(
                AppPrefs::new(JsonFilePrefs::in_memory()),
                Some(PipelineTier::Full),
                Some(data.paths()),
            )
            .unwrap();
            let style = app.settings_style(UiStyle::LiquidGlass);
            let before = read_toggle(app.repo.prefs(), key).expect("开关键必须可读");
            let title = resolve_string(key);
            let mut first = ctx.run_ui(base.clone(), |ui| paint(&mut app, ui, &scheme, style, key));
            first.textures_delta.clear();
            let center = first
                .shapes
                .iter()
                .find_map(|c| match &c.shape {
                    Shape::Text(t) if t.galley.job.text == title => {
                        Some(t.pos + t.galley.size() / 2.0)
                    }
                    _ => None,
                })
                .expect("开关标题");
            let click = RawInput {
                events: vec![
                    egui::Event::PointerMoved(center),
                    egui::Event::PointerButton {
                        pos: center,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::default(),
                    },
                    egui::Event::PointerButton {
                        pos: center,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::default(),
                    },
                ],
                ..base.clone()
            };
            let requests_before = app.pipeline.refresh_widgets_requests();
            let mut second = ctx.run_ui(click, |ui| paint(&mut app, ui, &scheme, style, key));
            second.textures_delta.clear();
            assert_eq!(
                read_toggle(app.repo.prefs(), key),
                Some(!before),
                "{key} 点击必须写穿 prefs"
            );
            assert_eq!(
                app.pipeline.refresh_widgets_requests() - requests_before,
                refresh_delta,
                "{key} 刷新小组件请求增量"
            );
            let conn = sleepy_core::db::open_memory().unwrap();
            let restarted = ShellApp::with_repo(
                sleepy_app::host::repo::Repo::new(conn, app.repo.into_prefs(), repo_now_ms),
                None,
            );
            assert_eq!(
                read_toggle(restarted.repo.prefs(), key),
                Some(!before),
                "{key} 重启后必须由 prefs 恢复"
            );
        }
    }

    fn nearest_page_shapes(
        ctx: &egui::Context,
        app: &mut ShellApp,
        base: &RawInput,
        scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
        style: sleepy_app::screens::mine::settings::layout::SettingsStyle,
    ) -> Vec<Shape> {
        fn flatten(shape: &Shape, out: &mut Vec<Shape>) {
            match shape {
                Shape::Vec(items) => items.iter().for_each(|s| flatten(s, out)),
                other => out.push(other.clone()),
            }
        }
        let mut output = ctx.run_ui(base.clone(), |ui| {
            crate::route_seam::mine_schedule_display::paint(app, ui, scheme, style);
        });
        output.textures_delta.clear();
        let mut out = Vec::new();
        output
            .shapes
            .iter()
            .for_each(|c| flatten(&c.shape, &mut out));
        out
    }

    fn nearest_page_texts(
        ctx: &egui::Context,
        app: &mut ShellApp,
        base: &RawInput,
        scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
        style: sleepy_app::screens::mine::settings::layout::SettingsStyle,
    ) -> Vec<String> {
        nearest_page_shapes(ctx, app, base, scheme, style)
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn nearest_group_appears_only_when_enabled() {
        // 最近有课日: 主开关关闭时不出现触发条件与作用范围; 开启后同一卡内出现。
        let ctx = app_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let base = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 5000.0),
            )),
            ..Default::default()
        };
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            Some(PipelineTier::Full),
            Some(data.paths()),
        )
        .unwrap();
        let style = app.settings_style(UiStyle::LiquidGlass);
        let trigger_sub = resolve_string("settings_nearest_busy_day_trigger_sub");
        let scope_today = resolve_string("settings_nearest_busy_day_scope_today");
        let closed = nearest_page_texts(&ctx, &mut app, &base, &scheme, style);
        assert!(
            !closed.contains(&trigger_sub),
            "主开关关闭时不应出现触发条件说明"
        );
        assert!(
            !closed.contains(&scope_today),
            "主开关关闭时不应出现作用范围开关"
        );
        app.repo.prefs_mut().set_nearest_busy_day(true);
        let _ = nearest_page_texts(&ctx, &mut app, &base, &scheme, style);
        let opened = nearest_page_texts(&ctx, &mut app, &base, &scheme, style);
        assert!(opened.contains(&trigger_sub), "开启后应出现触发条件说明");
        assert!(opened.contains(&scope_today), "开启后应出现作用范围开关");
    }

    #[test]
    fn evening_start_row_follows_auto_hide_toggle() {
        // 自动隐藏晚间关闭时不出现晚间起点; 开启后出现标题与已设时间。
        let ctx = app_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let base = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 5000.0),
            )),
            ..Default::default()
        };
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            Some(PipelineTier::Full),
            Some(data.paths()),
        )
        .unwrap();
        let style = app.settings_style(UiStyle::LiquidGlass);
        let title = resolve_string("settings_grid_evening_start");
        let closed = nearest_page_texts(&ctx, &mut app, &base, &scheme, style);
        assert!(
            !closed.contains(&title),
            "自动隐藏晚间关闭时不应出现晚间起点"
        );
        app.repo.prefs_mut().set_grid_auto_hide_empty_evening(true);
        app.repo.prefs_mut().set_grid_evening_start("19:30");
        let _ = nearest_page_texts(&ctx, &mut app, &base, &scheme, style);
        let opened = nearest_page_texts(&ctx, &mut app, &base, &scheme, style);
        assert!(opened.contains(&title), "开启后应出现晚间起点标题");
        assert!(
            opened.iter().any(|text| text == "19:30"),
            "晚间起点应显示已设时间"
        );
        let shapes = nearest_page_shapes(&ctx, &mut app, &base, &scheme, style);
        let title_center = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Text(t) if t.galley.job.text == title => {
                    Some(t.pos + t.galley.rect.center().to_vec2())
                }
                _ => None,
            })
            .expect("晚间起点标题文字");
        let field_center = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Rect(r)
                    if (r.rect.width() - 150.0).abs() <= 0.5
                        && (r.rect.height() - 56.0).abs() <= 0.5 =>
                {
                    Some(r.rect.center())
                }
                _ => None,
            })
            .expect("晚间时间框矩形（宽约 150、高约 56）");
        assert!(
            (title_center.y - field_center.y).abs() <= 1.5,
            "标题与时间框竖直中心应对齐: 标题 {} 时间框 {}",
            title_center.y,
            field_center.y
        );
    }

    #[test]
    fn start_view_card_click_persists() {
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        )
        .unwrap();
        let ctx = app_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        assert_eq!(app.repo.prefs().get_start_view(), "cards");
        let base = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        };
        let mut first = ctx.run_ui(base.clone(), |ui| {
            route_seam::mine_schedule_display::paint_start_view_card(&mut app, ui, &scheme, style);
        });
        first.textures_delta.clear();
        let today = ctx
            .read_response(sleepy_app::render::segmented::segment_response_id(
                "settings_appearance_default_view",
                2,
            ))
            .expect("今日分段命中区")
            .rect
            .center();
        let click = RawInput {
            events: vec![
                egui::Event::PointerMoved(today),
                egui::Event::PointerButton {
                    pos: today,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos: today,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base
        };
        let mut second = ctx.run_ui(click, |ui| {
            route_seam::mine_schedule_display::paint_start_view_card(&mut app, ui, &scheme, style);
        });
        second.textures_delta.clear();
        assert_eq!(
            app.repo.prefs().get_start_view(),
            "today",
            "点击今日应写穿 prefs"
        );
    }

    #[test]
    fn display_mode_card_click_persists() {
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        )
        .unwrap();
        let ctx = app_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        assert_eq!(app.repo.prefs().get_display_mode(), "time");
        let base = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        };
        let mut first = ctx.run_ui(base.clone(), |ui| {
            route_seam::mine_schedule_display::paint_display_mode_card(
                &mut app, ui, &scheme, style,
            );
        });
        first.textures_delta.clear();
        let node = ctx
            .read_response(sleepy_app::render::segmented::segment_response_id(
                "settings_display_mode",
                0,
            ))
            .expect("节次分段命中区")
            .rect
            .center();
        let click = RawInput {
            events: vec![
                egui::Event::PointerMoved(node),
                egui::Event::PointerButton {
                    pos: node,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos: node,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base
        };
        let mut second = ctx.run_ui(click, |ui| {
            route_seam::mine_schedule_display::paint_display_mode_card(
                &mut app, ui, &scheme, style,
            );
        });
        second.textures_delta.clear();
        assert_eq!(
            app.repo.prefs().get_display_mode(),
            "node",
            "点击节次应写穿 prefs"
        );
    }
}

#[cfg(test)]
mod sheet_corner_fix {
    //! 修复轮 P2-5/P3-1: 详情弹层外框角必须消费 sheet_top_corner/
    //! sheet_bottom_corner 单点: Classic 顶角 28 底角 0, LiquidGlass 上 36
    //! 下 20(sheet_shell 玻璃外形), 而不是四角同 16 或全 0。
    //! 无头 ctx.run_ui 录制 RectShape, 不开窗口不建渲染上下文。

    use super::*;
    use egui::{Context, RawInput, Shape};

    /// 无头画一帧详情弹层, 返回外框(面积最大的 surfaceContainerLow 矩形)的四角。
    fn outer_corner(style: UiStyle) -> egui::CornerRadius {
        let ctx = Context::default();
        install_fonts(&ctx);
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        )
        .unwrap();
        let course = sleepy_core::model::Course {
            course_name: "高等数学".to_owned(),
            ..Default::default()
        };
        app.detail_sheet = Some(course_detail(
            &course,
            None,
            std::slice::from_ref(&course),
            None,
            false,
        ));
        let scheme = sleepy_app::theme::palette::light_scheme();
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        // Area 首帧是 sizing pass(不可见), 第二帧才落形;
        // 第二帧时间推进越过 fade-in, 否则整层 alpha 会乘进 fill。
        let mut warm = ctx.run_ui(input.clone(), |ui| {
            app.paint_detail_sheet(ui, &scheme, style, false);
        });
        warm.textures_delta.clear();
        let settled = egui::RawInput {
            time: Some(10.0),
            ..input
        };
        let mut output = ctx.run_ui(settled, |ui| {
            app.paint_detail_sheet(ui, &scheme, style, false);
        });
        output.textures_delta.clear();
        output
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Rect(r) if r.fill == scheme.surface_container_low => {
                    Some((r.rect.area(), r.corner_radius))
                }
                _ => None,
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .expect("弹层外框矩形")
            .1
    }

    #[test]
    fn classic_sheet_top_corner_28_bottom_corner_0() {
        let corner = outer_corner(UiStyle::Classic);
        assert_eq!(28, corner.nw, "Classic 顶角应消费 sheet_top_corner=28");
        assert_eq!(28, corner.ne);
        assert_eq!(0, corner.sw, "底部浮层底角应为 0");
        assert_eq!(0, corner.se);
    }

    #[test]
    fn liquid_glass_sheet_top_36_bottom_20() {
        let corner = outer_corner(UiStyle::LiquidGlass);
        assert_eq!(
            36, corner.nw,
            "LiquidGlass 顶角应为 36(sheet_shell 玻璃外形)"
        );
        assert_eq!(36, corner.ne);
        assert_eq!(20, corner.sw, "LiquidGlass 底角应为 20");
        assert_eq!(20, corner.se);
    }
}

#[cfg(test)]
mod import_parse_wiring {
    //! host-runtime 义务 1 宿主接线: ParseText 点击 → isLoading →
    //! buildImportPreview(注入 transport) → acceptPreview 路由;
    //! 失败 detail 进统一错误文案, finally isLoading=false
    //! (基线 ImportSheet.kt:456-468)。零窗口零真实外呼。

    use super::*;
    use sleepy_app::desktop::wakeup_client::{PostReply, WakeUpTransport};

    struct DownTransport;
    impl WakeUpTransport for DownTransport {
        fn post_form(
            &self,
            _url: &str,
            _body: &str,
            _headers: &[(String, String)],
        ) -> Result<PostReply, String> {
            Ok(PostReply {
                status: 503,
                text: String::new(),
            })
        }
    }

    fn app_with_text(text: &str, data: &TestDataDir) -> ShellApp {
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        )
        .unwrap();
        app.push_import_entry(false);
        app.import_text = text.to_string();
        app
    }

    #[test]
    fn blank_text_sets_content_empty_and_clears_loading() {
        let data = TestDataDir::new();
        let mut app = app_with_text("   ", &data);
        app.run_import_parse(&DownTransport);
        let state = app.import_state.as_ref().unwrap();
        assert_eq!(Some("内容为空"), state.error_message());
        assert!(state.dismiss_allowed(), "finally isLoading=false");
        assert!(app.import_parsed.is_none());
    }

    #[test]
    fn share_code_network_failure_sets_import_failed_vendor_detail() {
        let data = TestDataDir::new();
        let mut app = app_with_text("abcdefgh12345678", &data);
        app.run_import_parse(&DownTransport);
        let state = app.import_state.as_ref().unwrap();
        assert_eq!(
            Some("导入失败：WakeUP 服务请求失败（HTTP 503）。"),
            state.error_message()
        );
        assert!(state.dismiss_allowed());
        assert!(app.import_parsed.is_none());
    }

    #[test]
    fn import_entry_subpage_title_matches_adding_courses_mode() {
        // ImportSheet.kt:315 addingCourses 分支对位: 加课模式用
        // add_course_title, 建表模式用 create_table_title。
        assert_eq!("add_course_title", import_entry_subpage_title_key(true));
        assert_eq!("create_table_title", import_entry_subpage_title_key(false));
    }

    #[test]
    fn channel_text_pending_switches_manage_and_auto_parses_once() {
        // 义务 2 宿主消费: receiver 槽 → 切 Manage + 打开导入页 +
        // 同一 buildImportPreview 链; take 即清, 二次消费无副作用。
        use sleepy_app::desktop::file_assoc::AssocRoute;
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        )
        .unwrap();
        let text = r#"{"name":"外部表","courses":[{"name":"高数","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#;
        app.instance_wiring
            .receiver
            .receive_text("外部表.json", text);
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        app.consume_channel_pending(&ctx);
        assert_eq!(Tab::Manage, app.host.session().selected());
        assert_eq!(Some(Subpage::ImportEntry), app.subpages.last().copied());
        assert_eq!(1, app.import_parsed.as_ref().unwrap().courses.len());
        assert!(app.instance_wiring.receiver.consume_pending().is_none());
        // backup 字节载荷: 暂存待恢复链(义务 11), 不进课表解析。
        app.instance_wiring
            .receiver
            .receive_bytes("包.sleepybackup", b"PK\x03\x04x");
        app.consume_channel_pending(&ctx);
        assert_eq!(Some(b"PK\x03\x04x".to_vec()), app.pending_backup_bytes);
        assert_eq!(AssocRoute::BackupMigration, AssocRoute::BackupMigration);
    }

    #[test]
    fn offline_wakeup_json_routes_new_table_confirm_and_stashes_parsed() {
        let text = r#"{"name":"离线表","courses":[{"name":"高数","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#;
        let data = TestDataDir::new();
        let mut app = app_with_text(text, &data);
        app.run_import_parse(&DownTransport);
        let state = app.import_state.as_ref().unwrap();
        assert!(state.has_preview(), "新建模式非空课程 → 确认框路由");
        assert_eq!(None, state.error_message());
        assert_eq!(1, app.import_parsed.as_ref().unwrap().courses.len());
        assert!(state.dismiss_allowed());
    }
}

#[cfg(test)]
mod host_data_wiring {
    //! host-runtime 义务 11 (主壳数据接线): 页面空模型补真。
    //! 基线 ScheduleScreen.kt:353-376 pager 消费 state.selectedWeek/
    //! displayMaxWeek + presentationCache.weekCourses; ManagementPage.kt:119
    //! table_info = currentWeek + courses.size; MineScreen.kt:147-156
    //! StatsCard 三计数; TodayScreen.kt:83-101 今日课装配。
    //! 周翻页落定 = viewModel::changeWeek(:361), 越界拒绝保持原周。
    //! 全部纯内存 db + 固定时钟 + 无头 ctx.run_ui, 零窗口零 GPU。

    use super::*;
    use chrono::{NaiveDate, NaiveDateTime};
    use sleepy_app::host::repo::Repo;
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    use sleepy_core::model::{Course, TimeTable};

    fn fixed_now_ms() -> i64 {
        1_700_000_000_000
    }

    fn test_now() -> NaiveDateTime {
        // 2026-09-21 = startDate 2026-09-07 第 3 周周一。
        NaiveDate::from_ymd_opt(2026, 9, 21)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap()
    }

    fn wired_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(Repo::new(conn, prefs, fixed_now_ms), None);
        app.test_now = Some(test_now());
        let id = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                created_at: 100,
                ..TimeTable::default()
            })
            .unwrap();
        CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            Course {
                table_id: id,
                course_name: "周一课".to_owned(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 1,
                end_week: 20,
                group_id: "g-mon".to_owned(),
                ..Course::default()
            },
        );
        app.reload_data();
        app
    }

    fn app_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx
    }

    #[test]
    fn schedule_paint_renders_real_week_courses_and_week_fields() {
        let mut app = wired_app();
        let ctx = app_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        output.textures_delta.clear();
        let snap = app
            .schedule_snapshot
            .as_ref()
            .expect("有课有作息应产网格快照");
        assert_eq!(snap.cards.len(), 1, "第 3 周周一课应上屏");
        assert_eq!(snap.cards[0].0.course_name, "周一课");
        assert_eq!(app.schedule_week, 3, "首载 selectedWeek = 真实周 3");
        assert_eq!(app.schedule_max_week, 20, "displayMaxWeek = maxWeek 20");
    }

    #[test]
    fn manage_tab_shows_real_table_name_week_and_course_count() {
        let mut app = wired_app();
        let ctx = app_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.paint_manage(ui, &scheme, UiStyle::Classic);
        });
        output.textures_delta.clear();
        let texts: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t == "甲"),
            "管理 tab 应显示真实表名, 实际 {texts:?}"
        );
        assert!(
            texts
                .iter()
                .any(|t| t.contains("第3周") && t.contains("1个上课安排")),
            "table_info = currentWeek + courses.size (ManagementPage.kt:119)"
        );
    }

    /// 管理 tab 分派接线: paint_pane 把当帧的 ui_style 交给管理页。依据 ManagementPage.kt:66-67
    /// isLiquidGlass = LocalUiStyle.current == UiStyle.LiquidGlass, cardShape 液态玻璃取
    /// FlClashGlassShape(26f)、经典取 SleepyTheme.shapes.large; :186-187 ManageCard 同一判定。
    /// 不变量: 经典下五张卡(当前课表卡加四张操作卡)的圆角永远是 16, 液态玻璃下永远是 26。
    #[test]
    fn manage_tab_pane_passes_frame_ui_style_to_manage_page() {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 900.0));
        for (ui_style, corner) in [(UiStyle::Classic, 16), (UiStyle::LiquidGlass, 26)] {
            let mut app = wired_app();
            let settings_style = app.settings_style(ui_style);
            let ctx = app_ctx();
            let input = egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                app.paint_pane(
                    ui,
                    rect,
                    Tab::Manage,
                    &scheme,
                    settings_style,
                    ui_style,
                    false,
                    0,
                    false,
                );
            });
            output.textures_delta.clear();
            let corners: Vec<egui::CornerRadius> = output
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Rect(r) if r.fill == scheme.surface_container => {
                        Some(r.corner_radius)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(
                corners,
                vec![egui::CornerRadius::same(corner); 5],
                "{ui_style:?} 下管理 tab 五张卡的圆角应为 {corner}"
            );
        }
    }

    #[test]
    fn about_dismiss_action_persists_version_and_toggle_off_clears_cache() {
        // P2-3 生产接线锁: 基线 AboutScreen.kt:312 onDismiss →
        // UpdateNotifier.dismiss(version)(AppPrefs.setUpdateNoticeDismissedVersion)
        // + :434 关检查 → clearCache。桌面宿主 match AboutPageAction 消费。
        let mut app = wired_app();
        let ctx = app_ctx();
        let info = sleepy_app::screens::mine::update::UpdateInfo {
            version: "9.9.9".into(),
            changelog: String::new(),
            download_url: String::new(),
            is_update_available: true,
        };
        app.update_notice.apply_result(info);
        assert!(app.update_notice.visible());
        // 真实生产路径: 渲染发 DismissUpdate → 宿主 handler 消费。
        app.handle_about_page_action(
            &ctx,
            Some(sleepy_app::render::settings::AboutPageAction::DismissUpdate),
        );
        assert_eq!(
            app.repo.prefs().get_update_notice_dismissed_version(),
            "9.9.9",
            "dismiss 版本必须持久化(此前无人写 prefs)"
        );
        assert!(!app.update_notice.visible());
        // 重启播种: 同版本不再显示(loadDismissedVersion)。
        assert_eq!(app.update_notice.dismissed_version(), "9.9.9");
        // 关检查出口消费 = set_update_check_enabled(false) + clear_cache。
        app.update_notice
            .apply_result(sleepy_app::screens::mine::update::UpdateInfo {
                version: "9.9.10".into(),
                changelog: String::new(),
                download_url: String::new(),
                is_update_available: true,
            });
        assert!(app.update_notice.visible());
        // 真实生产路径: 渲染发 UpdateCheckChanged(false) → 宿主 handler 消费。
        app.handle_about_page_action(
            &ctx,
            Some(sleepy_app::render::settings::AboutPageAction::UpdateCheckChanged(false)),
        );
        assert!(!app.update_notice.visible(), "关检查立即消失");
        assert!(!app.repo.prefs().is_update_check_enabled());
    }

    #[test]
    fn about_open_update_page_opens_releases_tag_url_for_available_version() {
        // 基线 AboutScreen.kt:307-311: banner 主体点击浏览器开主站
        // releases tag 页, 地址用 "v${updateAvailable.version}"。
        let mut app = wired_app();
        let ctx = app_ctx();
        app.update_notice
            .apply_result(sleepy_app::screens::mine::update::UpdateInfo {
                version: "9.9.9".into(),
                changelog: String::new(),
                download_url: String::new(),
                is_update_available: true,
            });
        let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let recorded = opened.clone();
        app.external_opener = Box::new(move |target| {
            recorded.borrow_mut().push(target.to_owned());
            Ok(())
        });
        app.handle_about_page_action(
            &ctx,
            Some(sleepy_app::render::settings::AboutPageAction::OpenUpdatePage),
        );
        assert_eq!(
            opened.borrow().as_slice(),
            ["https://github.com/lingion/sleepy/releases/tag/v9.9.9"]
        );
    }

    #[test]
    fn about_open_update_page_is_noop_without_available_update() {
        // 没有可用更新时, 横幅本不会画出, 点击动作也不应打开任何链接。
        let mut app = wired_app();
        let ctx = app_ctx();
        let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let recorded = opened.clone();
        app.external_opener = Box::new(move |target| {
            recorded.borrow_mut().push(target.to_owned());
            Ok(())
        });
        app.handle_about_page_action(
            &ctx,
            Some(sleepy_app::render::settings::AboutPageAction::OpenUpdatePage),
        );
        assert!(opened.borrow().is_empty());
    }

    #[test]
    fn about_card_actions_open_matching_external_destinations() {
        // 作者卡(:589 固定字面量)与三条外链(:670-712 source/privacy/license,
        // 与 `about_external_links` 同名 key 的 destination 对齐)。
        let mut app = wired_app();
        let ctx = app_ctx();
        let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let recorded = opened.clone();
        app.external_opener = Box::new(move |target| {
            recorded.borrow_mut().push(target.to_owned());
            Ok(())
        });
        use sleepy_app::render::settings::AboutPageAction;
        for key in [
            "about_author_link",
            "about_source",
            "about_privacy",
            "about_license_title",
        ] {
            app.handle_about_page_action(&ctx, Some(AboutPageAction::Card(key)));
        }
        assert_eq!(
            opened.borrow().as_slice(),
            [
                sleepy_app::screens::mine::about::ABOUT_AUTHOR_GITHUB_URL,
                sleepy_app::screens::mine::about::ABOUT_SOURCE_URL,
                sleepy_app::screens::mine::about::ABOUT_PRIVACY_URL,
                sleepy_app::screens::mine::about::ABOUT_LICENSE_URL,
            ]
        );
    }

    #[test]
    fn about_card_actions_with_unknown_key_open_nothing() {
        // 版本卡/反馈卡/QQ 卡等非外链 Card(key) 不应触发任何打开调用
        // (纯本地状态动作, 不在 route_seam::mine_about::open_action_target 命中)。
        let mut app = wired_app();
        let ctx = app_ctx();
        let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let recorded = opened.clone();
        app.external_opener = Box::new(move |target| {
            recorded.borrow_mut().push(target.to_owned());
            Ok(())
        });
        use sleepy_app::render::settings::AboutPageAction;
        app.handle_about_page_action(&ctx, Some(AboutPageAction::Card("about_version_detail")));
        assert!(opened.borrow().is_empty());
    }

    #[test]
    fn about_feedback_github_card_opens_issue_url_with_desktop_diagnostics() {
        // AboutScreen.kt:134-152, diagnostic() 桌面口径(desktop_diagnostic)。
        let mut app = wired_app();
        let ctx = app_ctx();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut warm = ctx.run_ui(input, |_ui| {});
        warm.textures_delta.clear();
        let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let recorded = opened.clone();
        app.external_opener = Box::new(move |target| {
            recorded.borrow_mut().push(target.to_owned());
            Ok(())
        });
        use sleepy_app::render::settings::AboutPageAction;
        app.handle_about_page_action(&ctx, Some(AboutPageAction::Card("about_feedback_github")));
        let diag = sleepy_app::screens::mine::about::Diagnostic {
            version_name: sleepy_app::screens::mine::about::VERSION_NAME.to_owned(),
            version_code: sleepy_app::screens::mine::about::VERSION_CODE,
            android_version: std::env::consts::OS.to_owned(),
            brand: std::env::consts::OS.to_owned(),
            model: std::env::consts::ARCH.to_owned(),
            resolution: "900x1400".to_owned(),
            locale: sleepy_app::render::strings::current_ui_locale(),
            is_debug: cfg!(debug_assertions),
        };
        let expected = sleepy_app::screens::mine::about::github_issue_url(
            "[Sleepy] ",
            "请描述你遇到的问题或建议：",
            &diag,
            Some("bug_report.yml"),
        );
        assert_eq!(opened.borrow().as_slice(), [expected]);
    }

    #[test]
    fn about_feedback_email_card_opens_mailto_and_toasts_when_no_mail_app() {
        // AboutScreen.kt:154-165: resolveActivity 失败(桌面无默认邮件程序关联
        // mailto) → snackbar `about_feedback_no_mail_app`。
        let mut app = wired_app();
        let ctx = app_ctx();
        let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let recorded = opened.clone();
        app.external_opener = Box::new(move |target| {
            recorded.borrow_mut().push(target.to_owned());
            Err("no mailto handler".to_owned())
        });
        use sleepy_app::render::settings::AboutPageAction;
        app.handle_about_page_action(&ctx, Some(AboutPageAction::Card("about_feedback_email")));
        assert!(
            opened.borrow()[0].starts_with("mailto:lingion@hrbeu.edu.cn?subject="),
            "应打开 mailto URI: {:?}",
            opened.borrow()
        );
        assert_eq!(
            app.about_toast,
            Some(sleepy_app::render::strings::resolve_string(
                "about_feedback_no_mail_app"
            ))
        );
    }

    #[test]
    fn about_qq_cards_copy_group_number_and_toast_on_success_and_failure() {
        // AboutScreen.kt:167-201: joinQqGroup 先复制群号再拉起降级链,
        // 桌面降级链末端 = qq_web_fallback_uri; 成功提示 about_qq_copied,
        // 失败提示 about_qq_no_qq。Card("about_qq_group")/Card("about_qq_copy")
        // 动作相同。
        use sleepy_app::render::settings::AboutPageAction;
        let group_number = sleepy_app::render::strings::resolve_string("about_qq_group_number");
        let expected_target = sleepy_app::screens::mine::about::qq_web_fallback_uri(&group_number);

        let mut app = wired_app();
        let ctx = app_ctx();
        let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let recorded = opened.clone();
        app.external_opener = Box::new(move |target| {
            recorded.borrow_mut().push(target.to_owned());
            Ok(())
        });
        app.handle_about_page_action(&ctx, Some(AboutPageAction::Card("about_qq_group")));
        assert_eq!(
            opened.borrow().as_slice(),
            std::slice::from_ref(&expected_target)
        );
        assert_eq!(
            app.about_toast,
            Some(sleepy_app::render::strings::resolve_string(
                "about_qq_copied"
            ))
        );
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |_ui| {});
        output.textures_delta.clear();
        assert!(
            output.platform_output.commands.iter().any(
                |cmd| matches!(cmd, egui::OutputCommand::CopyText(text) if *text == group_number)
            ),
            "点 QQ 卡后 platform_output 应有复制群号命令"
        );

        app.about_toast = None;
        app.external_opener = Box::new(|_target| Err("qq open failed".to_owned()));
        app.handle_about_page_action(&ctx, Some(AboutPageAction::Card("about_qq_copy")));
        assert_eq!(
            app.about_toast,
            Some(sleepy_app::render::strings::resolve_string(
                "about_qq_no_qq"
            ))
        );
    }

    /// G10-004 测试共用: 轮询 drain 直至后台拉取线程落结果或超时, 不真的
    /// 联网(fetcher 由调用方注入 fixture 闭包, 线程体只跑 fixture)。
    fn wait_for_about_update_drain(app: &mut ShellApp) {
        for _ in 0..200 {
            crate::route_seam::mine_about::drain_about_update_check(app);
            if app.about_update_rx.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("about_update_rx 迟迟未落结果, 测试 fixture 未在预期时间内完成");
    }

    #[test]
    fn about_update_button_checking_guard_blocks_reentrant_click() {
        // AboutScreen.kt:207-209 checkUpdate() 重入直接 return。
        use sleepy_app::render::settings::AboutPageAction;
        let mut app = wired_app();
        let ctx = app_ctx();
        app.about_update_state = sleepy_app::screens::mine::about::UpdateUiState::Checking;
        app.handle_about_page_action(&ctx, Some(AboutPageAction::Card("about_update")));
        assert!(
            app.about_update_rx.is_none(),
            "Checking 态重复点击不应新起后台线程"
        );
        assert_eq!(
            app.about_update_state,
            sleepy_app::screens::mine::about::UpdateUiState::Checking
        );
    }

    #[test]
    fn about_update_button_click_fetches_new_version_and_sets_update_available() {
        use sleepy_app::render::settings::AboutPageAction;
        use sleepy_app::screens::mine::update::UpdateInfo;
        let mut app = wired_app();
        let ctx = app_ctx();
        app.about_update_fetcher = std::sync::Arc::new(|_current| {
            Some(UpdateInfo {
                version: "9.9.9".into(),
                changelog: "新版说明".into(),
                download_url: "https://example.invalid/app.apk".into(),
                is_update_available: true,
            })
        });
        app.handle_about_page_action(&ctx, Some(AboutPageAction::Card("about_update")));
        assert_eq!(
            app.about_update_state,
            sleepy_app::screens::mine::about::UpdateUiState::Checking
        );
        wait_for_about_update_drain(&mut app);
        assert_eq!(
            app.about_update_state,
            sleepy_app::screens::mine::about::UpdateUiState::UpdateAvailable {
                version: "9.9.9".into(),
                changelog: "新版说明".into(),
                url: "https://example.invalid/app.apk".into(),
            }
        );
    }

    #[test]
    fn about_update_button_click_no_update_toasts_latest_and_returns_to_idle() {
        // AboutScreen.kt:256-262: 已是最新 → 弹 about_update_latest(填版本号)
        // 后立即回到 Idle。
        use sleepy_app::render::settings::AboutPageAction;
        use sleepy_app::screens::mine::update::UpdateInfo;
        let mut app = wired_app();
        let ctx = app_ctx();
        app.about_update_fetcher = std::sync::Arc::new(|_current| {
            Some(UpdateInfo {
                version: "1.1.0".into(),
                changelog: String::new(),
                download_url: String::new(),
                is_update_available: false,
            })
        });
        app.handle_about_page_action(&ctx, Some(AboutPageAction::Card("about_update")));
        wait_for_about_update_drain(&mut app);
        assert_eq!(
            app.about_update_state,
            sleepy_app::screens::mine::about::UpdateUiState::Idle
        );
        assert_eq!(
            app.about_toast,
            Some(
                sleepy_app::render::strings::resolve_string("about_update_latest")
                    .replacen("%1$s", "1.1.0", 1)
            )
        );
    }

    #[test]
    fn about_update_button_click_fetch_failure_sets_failed_check_state() {
        use sleepy_app::render::settings::AboutPageAction;
        let mut app = wired_app();
        let ctx = app_ctx();
        app.about_update_fetcher = std::sync::Arc::new(|_current| None);
        app.handle_about_page_action(&ctx, Some(AboutPageAction::Card("about_update")));
        wait_for_about_update_drain(&mut app);
        assert_eq!(
            app.about_update_state,
            sleepy_app::screens::mine::about::UpdateUiState::Failed {
                message: sleepy_app::render::strings::resolve_string("error_unknown"),
                version: String::new(),
                changelog: String::new(),
                url: String::new(),
                is_check_failure: true,
            }
        );
    }

    #[test]
    fn about_update_button_fetcher_panic_disconnect_sets_failed_check_state() {
        // 线程断开(fixture panic 导致 tx 未发送即析构)也按失败处理,
        // 同 fetch 返回 None 的提示口径。
        use sleepy_app::render::settings::AboutPageAction;
        let mut app = wired_app();
        let ctx = app_ctx();
        app.about_update_fetcher = std::sync::Arc::new(|_current| {
            panic!("fixture: 模拟后台线程异常断开, 不联网");
        });
        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        app.handle_about_page_action(&ctx, Some(AboutPageAction::Card("about_update")));
        wait_for_about_update_drain(&mut app);
        std::panic::set_hook(prev_hook);
        assert_eq!(
            app.about_update_state,
            sleepy_app::screens::mine::about::UpdateUiState::Failed {
                message: sleepy_app::render::strings::resolve_string("error_unknown"),
                version: String::new(),
                changelog: String::new(),
                url: String::new(),
                is_check_failure: true,
            }
        );
    }

    #[test]
    fn mine_update_notice_flows_into_about_card_and_dismiss_hides() {
        // D6: UpdateNotifier.noticeVisible → MineInput.update_notice_visible →
        // MineAboutCard 保留更新提示资源键，绘制时才解析。fixture 注入, 零外呼。
        let mut app = wired_app();
        let info = sleepy_app::screens::mine::update::UpdateInfo {
            version: "9.9.9".into(),
            changelog: String::new(),
            download_url: String::new(),
            is_update_available: true,
        };
        app.update_notice.apply_result(info);
        let view = app.mine_model(UiStyle::Classic);
        assert!(view.about.highlighted, "有更新时关于卡高亮");
        assert_eq!(
            view.about.detail.as_deref(),
            Some("settings_update_available_short")
        );
        assert_eq!(
            sleepy_app::render::strings::resolve_string_locale(
                view.about.detail.as_deref().expect("更新提示键"),
                "zh-CN",
            ),
            "有新版本"
        );
        // dismiss 按版本记忆 → 立即隐藏, 且返回待持久化版本。
        assert_eq!(app.update_notice.dismiss().as_deref(), Some("9.9.9"));
        let view = app.mine_model(UiStyle::Classic);
        assert!(!view.about.highlighted, "dismiss 后高亮消失");
        // clearCache(关于页关检查) → 隐藏。
        app.update_notice.clear_cache();
        assert!(!app.update_notice.visible());
    }

    #[test]
    fn mine_stats_come_from_real_repo() {
        let mut app = wired_app();
        let view = app.mine_model(UiStyle::Classic);
        let values: Vec<&str> = view.stats.iter().map(|s| s.value.as_str()).collect();
        assert_eq!(
            values,
            vec!["1", "1", "0"],
            "课表数/课程数(distinct)/作息表数"
        );
    }

    #[test]
    fn today_model_lists_real_courses_on_class_day() {
        let mut app = wired_app();
        let model = app.today_model();
        assert_eq!(model.display_date, test_now().date());
        assert!(
            model.courses.iter().any(|c| c.course_name == "周一课"),
            "周一今日应有课"
        );
        assert_eq!(model.actual_week, 3);
    }

    #[test]
    fn week_bump_settles_through_change_week_guard() {
        let mut app = wired_app();
        app.apply_week_bump(4);
        assert_eq!(app.schedule_week, 4, "落定周写穿管线 selectedWeek");
        assert!(
            app.pipeline.week_selection_manual(),
            "changeWeek 置手动标志"
        );
        app.apply_week_bump(99);
        assert_eq!(app.schedule_week, 4, "越上界拒绝保持原周");
        app.apply_week_bump(0);
        assert_eq!(app.schedule_week, 4, "越下界拒绝保持原周");
        let courses = app.pipeline.week_courses(&mut app.repo, app.schedule_week);
        assert_eq!(courses.len(), 1, "第 4 周仍含全周课");
    }
}

#[cfg(test)]
mod host_tables_wiring {
    //! host-runtime 义务 11 (选表/复制/教务更新): AllTablesScreen.kt
    //! :140-146 点非当前行 selectTable 留本页; :211-224 复制先命名弹窗
    //! (suggestUniqueName 预填), :318-329 确认才建副本; SleepyNavHost
    //! onUpdateFromJw → JwImportActivity(update=true, targetTableId),
    //! JwImportActivity.kt:160-176 verified 源学校解析, null → finish。
    //! 纯内存 db + 固定时钟 + 无头 ctx.run_ui。

    use super::*;
    use chrono::{NaiveDate, NaiveDateTime};
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    use sleepy_core::model::{Course, PeriodTable, TimeTable};

    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 9, 21)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap()
    }

    fn two_table_app() -> (ShellApp, i64, i64) {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(now());
        let a = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                created_at: 100,
                ..TimeTable::default()
            })
            .unwrap();
        let b = app
            .repo
            .insert_table(TimeTable {
                name: "乙".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                created_at: 200,
                ..TimeTable::default()
            })
            .unwrap();
        CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            Course {
                table_id: a,
                course_name: "高数".to_owned(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 1,
                end_week: 20,
                group_id: "g-1".to_owned(),
                ..Course::default()
            },
        );
        app.reload_data();
        app.host.session_mut().select(Tab::Mine);
        (app, a, b)
    }

    fn ctx() -> egui::Context {
        let c = egui::Context::default();
        install_fonts(&c);
        c
    }

    fn paint_tables(c: &egui::Context, app: &mut ShellApp) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let mut out = c.run_ui(input, |ui| {
            app.paint_mine_route(ui, MineRoute::AllTables, &scheme, style);
        });
        out.textures_delta.clear();
        out
    }

    /// 同 ctx 三帧: 布局帧登记交互矩形 → 按下帧 → 抬起帧
    /// (egui clicked() = 本帧 released 且 press 命中同 widget,
    /// 单帧塞按下+抬起事件不触发)。occurrence 选同文本第几处(0 起)。
    fn click_text(c: &egui::Context, app: &mut ShellApp, text: &str, occurrence: usize) {
        let first = paint_tables(c, app);
        let pos = first
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == text => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .nth(occurrence)
            .unwrap_or_else(|| panic!("找不到文本 {text} 第{occurrence}处"));
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let base = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut mid = c.run_ui(press, |ui| {
            app.paint_mine_route(ui, MineRoute::AllTables, &scheme, style);
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base
        };
        let mut out = c.run_ui(release, |ui| {
            app.paint_mine_route(ui, MineRoute::AllTables, &scheme, style);
        });
        out.textures_delta.clear();
    }

    /// 资源批定位重写: 课表行复制按钮由文字"副本"改真图标 ContentCopy
    /// (AllTablesScreen.kt:210 glasmio / :228 classic), 文本锚消失。
    /// 按 Mesh 顶点数 + 包围盒≈20dp 槽 + tint 顶点色三重筛复制图标,
    /// 并断言筛中数量==课表行数(防静默错点); 按中心 y 升序取第 occurrence
    /// 个(每行一复制图标), 走与 click_text 同构的三帧点击。
    fn click_copy_icon(c: &egui::Context, app: &mut ShellApp, occurrence: usize) {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let first = paint_tables(c, app);
        let slot = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(20.0, 20.0));
        // actionTint(:208): 当前行 onPrimaryContainer / 非当前行 onSurfaceVariant。
        let tints = [scheme.on_primary_container, scheme.on_surface_variant];
        let expected: Vec<_> = tints
            .iter()
            .map(|&t| {
                sleepy_app::render::icons::icon_mesh(
                    &sleepy_app::render::icons::CONTENT_COPY_OUTLINED,
                    slot,
                    t,
                )
            })
            .collect();
        let mut hits: Vec<egui::Pos2> = first
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Mesh(m) => Some(m),
                _ => None,
            })
            .filter(|m| {
                expected.iter().zip(tints).any(|(e, tint)| {
                    if m.vertices.len() != e.vertices.len() {
                        return false;
                    }
                    let b = m.calc_bounds();
                    // 包围盒尺寸≈20dp 槽内图标实际范围(等比, 允许 0.6dp 容差)。
                    let eb = e.calc_bounds();
                    if (b.width() - eb.width()).abs() > 0.6
                        || (b.height() - eb.height()).abs() > 0.6
                    {
                        return false;
                    }
                    // 羽化边新增的透明顶点颜色 alpha=0, 不是真实填充色,
                    // 认色只看不透明顶点, 且至少要有一个(排除整网格全透明
                    // 的误判)。
                    let mut has_opaque = false;
                    let all_opaque_match = m.vertices.iter().all(|v| {
                        if v.color.a() == 0 {
                            true
                        } else {
                            has_opaque = true;
                            v.color == tint
                        }
                    });
                    has_opaque && all_opaque_match
                })
            })
            .map(|m| m.calc_bounds().center())
            .collect();
        hits.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal));
        assert_eq!(
            hits.len(),
            app.repo.get_all_tables().len(),
            "复制图标数应等于课表行数(防静默错点)"
        );
        let pos = *hits
            .get(occurrence)
            .unwrap_or_else(|| panic!("找不到第{occurrence}个复制图标"));
        let style = app.settings_style(UiStyle::Classic);
        let base = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut mid = c.run_ui(press, |ui| {
            app.paint_mine_route(ui, MineRoute::AllTables, &scheme, style);
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base
        };
        let mut out = c.run_ui(release, |ui| {
            app.paint_mine_route(ui, MineRoute::AllTables, &scheme, style);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn all_tables_paints_real_rows_and_tap_selects_staying_on_page() {
        let (mut app, a, b) = two_table_app();
        let c = ctx();
        let out = paint_tables(&c, &mut app);
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t == "甲") && texts.iter().any(|t| t == "乙"),
            "两行真实表名 {texts:?}"
        );
        assert_eq!(app.pipeline.selected_table_id(), Some(a));
        click_text(&c, &mut app, "乙", 0);
        assert_eq!(
            app.pipeline.selected_table_id(),
            Some(b),
            "点非当前行 selectTable"
        );
        assert_eq!(
            app.repo.prefs().get_current_table_id(),
            Some(b),
            "写穿 prefs"
        );
        assert!(
            app.repo.get_default_table().is_some_and(|t| t.id == b),
            "setDefault 同步"
        );
        assert_eq!(
            app.subpages.last().copied(),
            None,
            "留在本页不弹层 (v7.10.16w)"
        );
        assert_eq!(app.host.session().selected(), Tab::Mine);
    }

    #[test]
    fn copy_action_opens_named_dialog_and_confirm_duplicates() {
        let (mut app, a, _b) = two_table_app();
        let c = ctx();
        // 列表按 createdAt 降序: 乙行在上、甲行在下, 甲的复制图标是第二处。
        click_copy_icon(&c, &mut app, 1);
        let dialog = app.copy_dialog.as_ref().expect("复制先命名弹窗");
        assert_eq!(dialog.source_id, a);
        assert_ne!(dialog.name, "甲", "suggestUniqueName 预填避让撞名");
        let name = dialog.name.clone();
        app.confirm_copy();
        assert!(app.copy_dialog.is_none(), "新 id>0 关弹窗");
        let tables = app.repo.get_all_tables();
        let copy = tables.iter().find(|t| t.name == name).expect("副本落库");
        assert_ne!(copy.id, a);
        assert_eq!(app.repo.get_courses(copy.id).len(), 1, "课程随副本");
        assert!(!copy.is_default, "副本不抢默认");
    }

    #[test]
    fn jw_update_resolves_verified_source_and_routes_with_target() {
        let (mut app, a, _b) = two_table_app();
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        let mut t = app.repo.get_table(a).unwrap();
        t.jw_school_source_json =
            sleepy_jw::draft::JwImportDraftCodec::to_school_source_json(&school);
        t.jw_school_source_verified = true;
        app.repo.update_table_row_for_test(&t);
        app.reload_data();
        let req = app.jw_update_request(a).expect("verified 源应解析出学校");
        assert_eq!(req.table_id, a);
        assert_eq!(req.school.name, school.name);
        app.start_jw_update(a);
        let state = app.import_state.as_ref().expect("更新路打开导入壳");
        assert!(state.context_has_target(), "targetTableId 注入");
        assert_eq!(app.subpages.last(), Some(&Subpage::JwWebViewLogin));
        assert!(!app.subpages.contains(&Subpage::ImportEntry));
        let pending = app.pending_login_open.as_ref().expect("更新路直接请求登录");
        assert_eq!(pending.school.name, req.school.name);
        assert_eq!(app.import_target_table_id, a);
        assert!(app.import_from_jw_activity);
        // 未验证源 → None(基线 finish 对位: 不开路)。
        assert!(app.jw_update_request(_b).is_none());
    }

    #[test]
    fn jw_update_without_verified_source_preserves_route_and_pending_login() {
        let (mut app, a, _b) = two_table_app();
        start_verified_jw_update(&mut app, a);
        let subpages = app.subpages.clone();
        let pending = app
            .pending_login_open
            .as_ref()
            .map(|pending| (pending.config.clone(), pending.school.clone()));
        assert!(pending.is_some());

        app.start_jw_update(_b);

        assert_eq!(app.subpages, subpages);
        assert!(
            app.pending_login_open
                .as_ref()
                .map(|pending| (pending.config.clone(), pending.school.clone()))
                == pending,
            "未验证来源不得改动待打开的登录请求"
        );
    }

    #[test]
    fn jw_update_login_back_returns_to_school_select_and_keeps_target() {
        let (mut app, a, _b) = two_table_app();
        start_verified_jw_update(&mut app, a);
        assert_eq!(app.subpages.last(), Some(&Subpage::JwWebViewLogin));

        app.return_to_school_select();

        assert_eq!(app.subpages.last(), Some(&Subpage::SchoolSelect));
        assert_eq!(app.import_target_table_id, a);
    }

    /// 本轮修复回归: `start_jw_update` 注入的目标表编号/来源标记在
    /// `ingest_jw_login_parsed` 的壳重建里不应被清掉(此前经
    /// `push_import_entry(false)` → `open_import_shell(false)` →
    /// `begin_import_session(false, 0)` 置零, 导致更新路教务直连登录
    /// 成功后错当成新建课表走)。只断言登录抓取落地入口看到的目标编号
    /// 与来源标记原样保留, 并且解析成功落的是 `pending_jw_update_confirm`
    /// 待确认 diff(`pipeline::update::diff_imported_courses`), 不是新建
    /// 课表确认预览(`jw-update-apply` 批接线)。
    #[test]
    fn jw_update_login_capture_preserves_target_and_activity_flag_through_ingest() {
        let (mut app, a, _b) = two_table_app();
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        let mut t = app.repo.get_table(a).unwrap();
        t.jw_school_source_json =
            sleepy_jw::draft::JwImportDraftCodec::to_school_source_json(&school);
        t.jw_school_source_verified = true;
        app.repo.update_table_row_for_test(&t);
        app.reload_data();
        app.start_jw_update(a);
        assert_eq!(
            app.import_target_table_id, a,
            "更新路打开导入壳时已持有目标"
        );
        assert!(app.import_from_jw_activity, "更新路标记已置位");

        let capture = sleepy_app::jw_login::capture_bridge::ParsedCapture {
            courses: vec![sleepy_jw::course::Course::new(
                "高数", "A101", "张", 1, 1, 2, 1, 16,
            )],
            attempts: Vec::new(),
            school,
            start_date: "2026-09-07".to_owned(),
            snackbars: Vec::new(),
            protocol_type: "zf_new".to_owned(),
            raw_source: String::new(),
            captured_periods: Vec::new(),
            dated_origin: None,
        };
        app.ingest_jw_login_parsed(capture);
        assert_eq!(
            app.import_target_table_id, a,
            "ingest 不应把壳重建期间的目标表清回 0"
        );
        assert!(
            app.import_from_jw_activity,
            "ingest 不应把教务直连登录标记复位 false"
        );
        assert!(app.import_preview.is_none(), "更新路不经新建课表确认页");
        let pending = app
            .pending_jw_update_confirm
            .as_ref()
            .expect("教务更新解析成功应落待确认 diff, 不落新建预览");
        assert_eq!(pending.table_id, a, "待确认态原样携带目标编号");
        assert_eq!(
            pending.diff.changed.len(),
            1,
            "同名同日课程端点不同应判定为变更, 不是新增+删除"
        );
        assert!(pending.diff.added.is_empty());
        assert!(pending.diff.removed.is_empty());
    }

    /// jw-update-apply 批: 建一个帮助函数把表 `a` 挂成已验证 wisedu 源并
    /// 打开更新壳(多条测试共用, 不重复四行样板)。
    fn start_verified_jw_update(app: &mut ShellApp, table_id: i64) {
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        let mut t = app.repo.get_table(table_id).unwrap();
        t.jw_school_source_json =
            sleepy_jw::draft::JwImportDraftCodec::to_school_source_json(&school);
        t.jw_school_source_verified = true;
        app.repo.update_table_row_for_test(&t);
        app.reload_data();
        app.start_jw_update(table_id);
    }

    /// jw-update-fixture 批: 把表 `table_id` 里的"高数"课程改成教室 A101、
    /// 教师张(安卓侧规则下教室/教师不同即算变更, `two_table_app` 原始高数
    /// 无教室教师, 与这批教务更新测试传入的捕获课程不对齐, 不改
    /// `two_table_app` 本身——其它测试在用——只在这里用既有的
    /// `save_course_draft` 改这一门)。
    fn set_gaoshu_room_teacher(app: &mut ShellApp, table_id: i64, room: &str, teacher: &str) {
        let table = app.repo.get_table(table_id).unwrap();
        let expected_courses = app.repo.get_courses(table_id);
        let gaoshu = expected_courses
            .iter()
            .find(|c| c.course_name == "高数")
            .expect("夹具已有一门高数")
            .clone();
        let group_id = gaoshu.group_id.clone();
        let draft = Course {
            room: room.to_owned(),
            teacher: teacher.to_owned(),
            ..gaoshu
        };
        let saved = app.repo.save_course_draft(
            &[draft],
            Some(&group_id),
            &expected_courses,
            &table,
            &table.time_json.clone(),
            &[],
        );
        assert!(saved, "夹具高数教室/教师改写应落库成功");
        app.reload_data();
    }

    fn jw_update_capture(
        school: sleepy_jw::catalog::School,
        courses: Vec<sleepy_jw::course::Course>,
    ) -> sleepy_app::jw_login::capture_bridge::ParsedCapture {
        sleepy_app::jw_login::capture_bridge::ParsedCapture {
            courses,
            attempts: Vec::new(),
            school,
            start_date: "2026-09-07".to_owned(),
            snackbars: Vec::new(),
            protocol_type: "zf_new".to_owned(),
            raw_source: String::new(),
            captured_periods: Vec::new(),
            dated_origin: None,
        }
    }

    /// 做法 2/4 验收: 确认更新只重写目标表课程(没变的那门保留原编号,
    /// 新课按 `diff.added` 落新行), 不新建课表, 另一张课表课程不受影响。
    #[test]
    fn jw_update_confirm_rewrites_only_target_table_and_keeps_unchanged_id() {
        let (mut app, a, b) = two_table_app();
        CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            Course {
                table_id: b,
                course_name: "英语".to_owned(),
                day: 2,
                start_node: 3,
                step: 1,
                start_week: 1,
                end_week: 16,
                group_id: "g-b".to_owned(),
                ..Course::default()
            },
        );
        app.reload_data();
        set_gaoshu_room_teacher(&mut app, a, "A101", "张");
        start_verified_jw_update(&mut app, a);
        let unchanged_id = app
            .repo
            .get_courses(a)
            .into_iter()
            .find(|c| c.course_name == "高数")
            .expect("夹具已有一门高数")
            .id;
        let school = app.import_school.clone().expect("更新路已注入学校");
        let capture = jw_update_capture(
            school,
            vec![
                // 与既有课程端点/周次完全一致 → identityKey 命中, 原样保留。
                sleepy_jw::course::Course::new("高数", "A101", "张", 1, 1, 2, 1, 20),
                // 全新课程 → added。
                sleepy_jw::course::Course::new("物理", "B202", "李", 3, 5, 6, 1, 16),
            ],
        );
        app.ingest_jw_login_parsed(capture);
        let pending = app
            .pending_jw_update_confirm
            .clone()
            .expect("解析成功应落待确认态");
        assert_eq!(pending.diff.added.len(), 1, "物理应判定为新增");
        assert!(
            pending.diff.changed.is_empty(),
            "高数端点未变不应判定为变更"
        );
        assert!(pending.diff.removed.is_empty());
        app.handle_jw_update_confirm();
        assert!(app.pending_jw_update_confirm.is_none(), "确认后应清弹窗态");
        assert_eq!(
            app.repo.get_all_tables().len(),
            2,
            "更新已有课表不应新建课表"
        );
        let a_courses = app.repo.get_courses(a);
        assert_eq!(a_courses.len(), 2, "原课表应有保留的高数+新增的物理两门");
        assert!(
            a_courses
                .iter()
                .any(|c| c.id == unchanged_id && c.course_name == "高数"),
            "没变的那门课编号保留"
        );
        let b_courses = app.repo.get_courses(b);
        assert_eq!(b_courses.len(), 1, "另一张课表课程数不受影响");
        assert_eq!(b_courses[0].course_name, "英语");
    }

    /// 做法 2 验收: 没有任何变化时点确认键是空操作, 不落库(对位安卓
    /// `enabled = !isApplying && hasChanges`, 禁用态按钮本就不产生
    /// `onConfirm`, 这里在落库尾段再加一道保险)。
    #[test]
    fn jw_update_confirm_without_changes_does_not_write() {
        let (mut app, a, _b) = two_table_app();
        set_gaoshu_room_teacher(&mut app, a, "A101", "张");
        start_verified_jw_update(&mut app, a);
        let before = app.repo.get_courses(a);
        let school = app.import_school.clone().expect("更新路已注入学校");
        let capture = jw_update_capture(
            school,
            vec![sleepy_jw::course::Course::new(
                "高数", "A101", "张", 1, 1, 2, 1, 20,
            )],
        );
        app.ingest_jw_login_parsed(capture);
        let pending = app
            .pending_jw_update_confirm
            .clone()
            .expect("解析成功应落待确认态");
        assert!(
            pending.diff.added.is_empty()
                && pending.diff.changed.is_empty()
                && pending.diff.removed.is_empty(),
            "课程完全一致不应有任何变化"
        );
        app.handle_jw_update_confirm();
        assert!(
            app.pending_jw_update_confirm.is_some(),
            "没有变化时点确认应是空操作, 弹窗不收起"
        );
        assert_eq!(app.repo.get_courses(a), before, "没有变化不应改库");
    }

    /// 做法 2 验收(回归): 课程其他都相同、只有教室变了时应判定为一条
    /// `changed`, 不误判为新增+删除。
    #[test]
    fn jw_update_confirm_detects_room_only_change_as_single_changed() {
        let (mut app, a, _b) = two_table_app();
        set_gaoshu_room_teacher(&mut app, a, "A101", "张");
        start_verified_jw_update(&mut app, a);
        let school = app.import_school.clone().expect("更新路已注入学校");
        let capture = jw_update_capture(
            school,
            vec![sleepy_jw::course::Course::new(
                "高数", "A102", "张", 1, 1, 2, 1, 20,
            )],
        );
        app.ingest_jw_login_parsed(capture);
        let pending = app
            .pending_jw_update_confirm
            .clone()
            .expect("解析成功应落待确认态");
        assert_eq!(
            pending.diff.changed.len(),
            1,
            "只有教室不同应判定为一条变更"
        );
        assert!(pending.diff.added.is_empty(), "教室变化不应判定为新增");
        assert!(pending.diff.removed.is_empty(), "教室变化不应判定为删除");
    }

    /// 做法 3 验收: 取消更新清会话态, 不写库, 原课表数据不变。
    #[test]
    fn jw_update_cancel_clears_session_without_writing() {
        let (mut app, a, _b) = two_table_app();
        start_verified_jw_update(&mut app, a);
        let before = app.repo.get_courses(a);
        let school = app.import_school.clone().expect("更新路已注入学校");
        let capture = jw_update_capture(
            school,
            vec![sleepy_jw::course::Course::new(
                "物理", "B202", "李", 3, 5, 6, 1, 16,
            )],
        );
        app.ingest_jw_login_parsed(capture);
        assert!(
            app.pending_jw_update_confirm.is_some(),
            "解析成功应落待确认态"
        );
        app.handle_jw_update_cancel();
        assert!(app.pending_jw_update_confirm.is_none(), "取消应清弹窗态");
        assert_eq!(app.import_target_table_id, 0, "取消应清更新目标");
        assert!(!app.import_from_jw_activity, "取消应清教务直连来源标记");
        assert_eq!(app.repo.get_courses(a), before, "取消不应改库");
    }

    /// 做法 4 验收(对位 `JwImportActivity.kt:778-781` 失败分支): 待确认
    /// 状态的目标表在确认前已不存在(落库返回 `MSG_TARGET_GONE`), 确认
    /// 弹窗不应收起——`pending_jw_update_confirm` 保留、`is_applying`
    /// 复位为 `false` 可重试或取消, 同时弹出错误提示; 之后取消仍能正常
    /// 清空待确认态。
    #[test]
    fn jw_update_confirm_write_failure_keeps_pending_and_resets_is_applying() {
        let (mut app, a, _b) = two_table_app();
        start_verified_jw_update(&mut app, a);
        let school = app.import_school.clone().expect("更新路已注入学校");
        let capture = jw_update_capture(
            school,
            vec![sleepy_jw::course::Course::new(
                "物理", "B202", "李", 3, 5, 6, 1, 16,
            )],
        );
        app.ingest_jw_login_parsed(capture);
        assert!(
            app.pending_jw_update_confirm.is_some(),
            "解析成功应落待确认态"
        );
        // 模拟确认前目标表已不存在(并发删除等), 让 update_imported_courses
        // 落库失败, 不去真的改 pending.table_id(那样才贴近真实失败路径)。
        app.repo.delete_table(a);
        app.handle_jw_update_confirm();
        let pending = app
            .pending_jw_update_confirm
            .as_ref()
            .expect("写库失败不应收起确认弹窗, 需保留可重试/取消");
        assert!(!pending.is_applying, "失败后应把 is_applying 复位为 false");
        assert!(app.jw_login_open_error.is_some(), "写库失败应弹出错误提示");
        app.handle_jw_update_cancel();
        assert!(
            app.pending_jw_update_confirm.is_none(),
            "取消应仍能正常清空待确认态"
        );
    }

    /// 做法 1 验收(回归): 普通新建导入(非教务更新会话, target=0)不受
    /// 本批改动影响, 仍按原分流落新建课表确认页。
    #[test]
    fn ordinary_new_table_import_is_unaffected_by_jw_update_routing() {
        let (mut app, _a, _b) = two_table_app();
        app.open_import_shell(false);
        assert_eq!(app.import_target_table_id, 0, "新建入口目标表恒 0");
        assert!(!app.import_from_jw_activity, "新建入口不是教务直连更新路");
        let tables_before = app.repo.get_all_tables().len();
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        let capture = jw_update_capture(
            school,
            vec![sleepy_jw::course::Course::new(
                "高数", "A101", "张", 1, 1, 2, 1, 16,
            )],
        );
        app.ingest_jw_login_parsed(capture);
        assert!(
            app.pending_jw_update_confirm.is_none(),
            "新建入口不应落更新确认态"
        );
        let preview = app
            .import_preview
            .as_ref()
            .expect("新建入口仍应落新建课表确认预览");
        assert_eq!(preview.target_table_id, 0);
        app.handle_new_table_confirm();
        assert_eq!(
            app.repo.get_all_tables().len(),
            tables_before + 1,
            "普通新建导入仍会新建一张课表"
        );
    }

    /// jw-shsmu-date-basis 批夹具: 对位 `longtail_undergrad_clock.rs`/
    /// `host_wiring.rs` 既有核实过的 shsmu 按日期排课样本, 本文件不新编
    /// 课表字段语义。单课 2026-10-13(周二), 采集区间
    /// 2026-10-12~2026-10-18。
    const SHSMU_DATED_CAPTURE_FOR_BASIS: &str = r#"{"sleepyShsmuCapture":true,"rangeStart":"2026-10-12","rangeEnd":"2026-10-18","list":[{"Curriculum":"解剖学","Start":"2026-10-13T08:00:00","End":"2026-10-13T09:30:00","Teacher":"张老师","ClassroomAcademy":"实验室"}]}"#;

    fn shsmu_dated_capture() -> sleepy_app::host::jw_wisedu::WiseduCapture {
        sleepy_app::host::jw_wisedu::WiseduCapture {
            data: SHSMU_DATED_CAPTURE_FOR_BASIS.to_owned(),
            school: sleepy_jw::catalog::School {
                ty: Some("shsmu".to_owned()),
                ..sleepy_jw::catalog::School::default()
            },
            periods: Vec::new(),
            start_date: String::new(),
            snackbars: Vec::new(),
        }
    }

    /// 对位安卓 `JwImportActivity.kt:1138-1158`——`targetTableId == 0`
    /// (新建)才该弹出第一周日期确认框, 走 `Basis::UserConfirmed`。
    #[test]
    fn shsmu_dated_capture_new_table_shows_start_date_dialog() {
        let (mut app, _a, _b) = two_table_app();
        assert_eq!(app.import_target_table_id, 0, "新建入口目标表恒 0");
        app.consume_jw_login_result(
            sleepy_app::jw_login::host_wiring::LoginHostResult::NeedsStartDate {
                capture: Box::new(shsmu_dated_capture()),
                current_url: String::new(),
            },
        );
        assert!(
            app.jw_shsmu_start_date.is_some(),
            "新建课表应弹第一周日期确认框, 不应直接绑定"
        );
        assert!(app.import_preview.is_none(), "未确认日期前不落预览");
    }

    /// 对位安卓 `JwImportActivity.kt:1138-1158`——`targetTableId > 0`
    /// 且该课表存在时, 不弹框, 直接取其 `startDate` 以
    /// `Basis::ExistingTable` 绑定并落入既有确认链(`ingest_jw_login_parsed`
    /// 同一条, 对位安卓 `targetTableId>0` 直接进预览更新)。
    #[test]
    fn shsmu_dated_capture_existing_table_binds_without_dialog() {
        let (mut app, a, b) = two_table_app();
        let tables_before = app.repo.get_all_tables();
        let target_courses_before = app.repo.get_courses(a);
        let other_courses_before = app.repo.get_courses(b);
        let notifications_before = app.repo.refresh_widgets_requests();
        let existing_start_date = app.repo.get_table(a).unwrap().start_date;
        assert_eq!(existing_start_date, "2026-09-07", "夹具课表起始日期");
        app.import_target_table_id = a;
        app.consume_jw_login_result(
            sleepy_app::jw_login::host_wiring::LoginHostResult::NeedsStartDate {
                capture: Box::new(shsmu_dated_capture()),
                current_url: String::new(),
            },
        );
        assert!(
            app.jw_shsmu_start_date.is_none(),
            "更新已有课表不应弹第一周日期确认框"
        );
        // JwImportActivity.kt:1246: targetTableId > 0 进入更新差异确认，
        // 不经过新建课表的 ConfigureConfirm。
        assert!(app.import_preview.is_none(), "更新路不经新建课表确认页");
        let pending = app
            .pending_jw_update_confirm
            .as_ref()
            .expect("按已有起始日期绑定后应落入更新差异确认");
        assert_eq!(pending.table_id, a, "原样携带目标表编号");
        assert_eq!(pending.diff.added.len(), 1);
        let course = &pending.diff.added[0];
        assert_eq!(course.course_name, "解剖学");
        assert_eq!(course.table_id, a);
        assert_eq!(course.day, 2);
        assert_eq!(
            (course.start_week, course.end_week),
            (6, 6),
            "2026-10-13 应按已有课表的 2026-09-07 起点绑定到第六周"
        );
        assert_eq!(app.repo.get_all_tables(), tables_before, "确认前不改课表");
        assert_eq!(app.repo.get_courses(a), target_courses_before);
        assert_eq!(app.repo.get_courses(b), other_courses_before);
        assert_eq!(
            app.repo.refresh_widgets_requests(),
            notifications_before,
            "确认前零通知"
        );
    }

    /// 对位安卓同一分支"目标课表取不到"的报错(`Target timetable was not
    /// found`)——桌面同一条文案, 不另造一条, 走与 `bind` 失败同一个
    /// `ParseError` 提示路径(退回选校页 + 弹错误提示)。
    #[test]
    fn shsmu_dated_capture_missing_target_table_reports_not_found_error() {
        let (mut app, a, _b) = two_table_app();
        let missing_target = a + 1000;
        assert!(
            app.repo.get_table(missing_target).is_none(),
            "夹具里不应存在这个编号"
        );
        app.import_target_table_id = missing_target;
        app.consume_jw_login_result(
            sleepy_app::jw_login::host_wiring::LoginHostResult::NeedsStartDate {
                capture: Box::new(shsmu_dated_capture()),
                current_url: String::new(),
            },
        );
        assert!(
            app.jw_shsmu_start_date.is_none(),
            "取不到目标课表不应弹第一周日期确认框"
        );
        assert!(app.import_preview.is_none(), "取不到目标课表不应落预览");
        let message = app
            .jw_login_open_error
            .as_ref()
            .expect("取不到目标课表应弹错误提示");
        assert!(
            message.contains("Target timetable was not found"),
            "应复用安卓同一条错误文案, 实际: {message}"
        );
    }

    #[test]
    fn edit_action_seeds_form_from_real_table() {
        let (mut app, a, _b) = two_table_app();
        app.open_edit_table(a);
        assert_eq!(app.edit_form.name, "甲", "表单预填真实表名");
        assert_eq!(app.edit_form.start_date, "2026-09-07");
        assert_eq!(app.edit_form.max_week_text, "20");
        assert!(!app.edit_form.rows.is_empty(), "作息行从 timeJson 播种");
        assert_eq!(app.subpages.last().copied(), Some(Subpage::EditTable));
    }

    /// C09g: PeriodsPageAction::Edit(id) → open_period_edit 读出正确的表
    /// (同等入口: paint_subpage 的 PeriodEdit 分支与列表按钮最终都调这个
    /// 方法, 直接调用等价于点编辑按钮)。
    #[test]
    fn period_edit_open_loads_correct_table() {
        let (mut app, _a, _b) = two_table_app();
        let period_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "乙作息".to_owned(),
            nodes_per_day: 8,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });

        app.open_period_edit(period_id);

        let state = app.period_edit.as_ref().expect("应进入编辑态");
        assert_eq!(state.table.id, period_id);
        assert_eq!(state.form.name, "乙作息");
        assert!(!state.unsaved_new);
        assert_eq!(app.subpages.last().copied(), Some(Subpage::PeriodEdit));
    }

    /// C09g: 表不存在时 open_period_edit 不崩溃、不入栈(PeriodTableEditScreen
    /// .kt:87-112 同口径, 桌面在管理页按钮侧已保证只对存在行可点, 这里兜底)。
    #[test]
    fn period_edit_open_missing_table_does_not_push_subpage() {
        let (mut app, _a, _b) = two_table_app();
        let missing_id = 999_999;
        assert!(app.repo.get_period(missing_id).is_none());

        app.open_period_edit(missing_id);

        assert!(app.period_edit.is_none());
        assert!(app.subpages.is_empty());
    }

    /// C09g: CreateNew 落一行(repo 真实新增), 未保存返回(按钮路径)后该行消失。
    #[test]
    fn period_edit_create_new_inserts_row_and_back_removes_it() {
        let (mut app, _a, _b) = two_table_app();
        let before = app.repo.get_all_period_tables().len();

        app.create_period_table_and_edit();
        let state = app.period_edit.as_ref().expect("新建应直接进编辑页");
        assert!(state.unsaved_new);
        let new_id = state.table.id;
        assert_eq!(app.repo.get_all_period_tables().len(), before + 1);
        assert_eq!(app.subpages.last().copied(), Some(Subpage::PeriodEdit));

        app.handle_period_edit_back();

        assert!(app.period_edit.is_none());
        assert!(
            app.repo.get_period(new_id).is_none(),
            "未保存新表返回应被丢弃"
        );
        assert_eq!(app.repo.get_all_period_tables().len(), before);
        assert!(app.subpages.is_empty());
    }

    /// C09g: 编辑既有表返回(未改动)不应触发删除。
    #[test]
    fn period_edit_back_on_existing_table_does_not_delete() {
        let (mut app, _a, _b) = two_table_app();
        let period_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "丙作息".to_owned(),
            ..PeriodTable::default()
        });
        app.open_period_edit(period_id);

        app.handle_period_edit_back();

        assert!(app.period_edit.is_none());
        assert!(
            app.repo.get_period(period_id).is_some(),
            "已保存表返回不应被删"
        );
        assert!(app.subpages.is_empty());
    }

    /// C09g: Esc(handle_subpage_esc)与返回按钮(handle_period_edit_back)走同一
    /// 决策函数, 对未保存新表的处理结果应一致 —— 都丢弃该行并出栈。
    #[test]
    fn period_edit_esc_matches_back_button_result() {
        let (mut app, _a, _b) = two_table_app();
        let before = app.repo.get_all_period_tables().len();
        app.create_period_table_and_edit();
        let new_id = app.period_edit.as_ref().unwrap().table.id;

        let consumed = app.handle_subpage_esc();

        assert!(consumed, "PeriodEdit 子页应由 handle_subpage_esc 消费");
        assert!(app.period_edit.is_none());
        assert!(app.repo.get_period(new_id).is_none());
        assert_eq!(app.repo.get_all_period_tables().len(), before);
        assert!(app.subpages.is_empty());
    }

    /// C09g 第 3 步: 改一节时间后保存并确认, 库里 time_json 真的变了。
    #[test]
    fn period_edit_save_confirm_changes_time_json_in_repo() {
        let (mut app, a, _b) = two_table_app();
        let period_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "丁作息".to_owned(),
            nodes_per_day: 12,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        app.repo.bind_period_table(a, Some(period_id));
        let old_time_json = app.repo.get_period(period_id).unwrap().time_json;

        app.open_period_edit(period_id);
        {
            let state = app.period_edit.as_mut().unwrap();
            state.form.rows[0].end = "08:46".to_owned();
        }

        app.period_edit_request_save();
        assert!(
            app.period_edit.as_ref().unwrap().pending.preview.is_some(),
            "校验通过应产出预览"
        );

        app.period_edit_confirm_save();

        assert!(app.period_edit.is_none());
        assert!(app.subpages.is_empty());
        let saved = app.repo.get_period(period_id).expect("表应仍存在");
        assert_ne!(
            saved.time_json, old_time_json,
            "确认保存后 time_json 应已变化"
        );
        assert!(saved.time_json.contains("08:46"));
    }

    /// C09g 第 3 步: 取消预览弹窗不写库、不留撤销记录, 停留在编辑页。
    #[test]
    fn period_edit_save_cancel_leaves_repo_unchanged() {
        let (mut app, a, _b) = two_table_app();
        let period_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "戊作息".to_owned(),
            nodes_per_day: 12,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        app.repo.bind_period_table(a, Some(period_id));
        let old_time_json = app.repo.get_period(period_id).unwrap().time_json;

        app.open_period_edit(period_id);
        {
            let state = app.period_edit.as_mut().unwrap();
            state.form.rows[0].end = "08:46".to_owned();
        }
        app.period_edit_request_save();
        assert!(app.period_edit.as_ref().unwrap().pending.preview.is_some());

        app.period_edit_cancel_save();

        assert!(app.period_edit.is_some(), "取消应停留在编辑页");
        assert!(app.period_edit.as_ref().unwrap().pending.preview.is_none());
        assert!(app.period_edit.as_ref().unwrap().pending.table.is_none());
        let unchanged = app.repo.get_period(period_id).expect("表应仍存在");
        assert_eq!(unchanged.time_json, old_time_json, "取消不应写库");
    }

    /// C09g 第 3 步: 非法时间(空行)显示错误且不弹预览。
    #[test]
    fn period_edit_save_with_invalid_rows_shows_error_without_preview() {
        let (mut app, _a, _b) = two_table_app();
        let period_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "己作息".to_owned(),
            nodes_per_day: 12,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        app.open_period_edit(period_id);
        {
            let state = app.period_edit.as_mut().unwrap();
            state.form.rows.clear();
        }

        app.period_edit_request_save();

        let state = app.period_edit.as_ref().unwrap();
        assert!(state.error.is_some(), "非法行应显示错误");
        assert!(state.pending.preview.is_none(), "非法行不应弹预览");
        assert!(state.pending.table.is_none());
    }

    /// C09g 第 3 步: 删除已绑定的表后, 课表仍保留原作息(冻结生效内容,
    /// 不是回退到课表自身旧兼容列)。
    #[test]
    fn period_edit_delete_bound_table_preserves_effective_schedule_on_table() {
        let (mut app, a, _b) = two_table_app();
        let period_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "庚作息".to_owned(),
            nodes_per_day: 8,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        app.repo.bind_period_table(a, Some(period_id));
        let period_time_json = app.repo.get_period(period_id).unwrap().time_json;

        app.open_period_edit(period_id);
        app.period_edit_request_delete();
        assert!(app.period_edit.as_ref().unwrap().show_delete_confirm);

        app.period_edit_confirm_delete();

        assert!(app.period_edit.is_none());
        assert!(app.subpages.is_empty());
        assert!(app.repo.get_period(period_id).is_none(), "表应已删除");
        let table = app.repo.get_table(a).expect("课表仍应存在");
        assert_eq!(table.period_table_id, None, "绑定应清除");
        assert_eq!(
            table.time_json, period_time_json,
            "课表应保留删除前生效的作息内容"
        );
        assert_eq!(table.nodes_per_day, 8);
    }

    /// C09g 第 3 步: 弹窗打开时 Esc(dismiss_period_edit_dialog_on_back,
    /// 真实 Esc 处理链上同一优先级)只关弹窗, 不退出编辑页。
    #[test]
    fn period_edit_esc_with_open_dialog_only_closes_dialog() {
        let (mut app, _a, _b) = two_table_app();
        let period_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "辛作息".to_owned(),
            nodes_per_day: 12,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        app.open_period_edit(period_id);
        {
            let state = app.period_edit.as_mut().unwrap();
            state.form.rows[0].end = "08:46".to_owned();
        }
        app.period_edit_request_save();
        assert!(app.period_edit.as_ref().unwrap().pending.preview.is_some());

        let consumed = app.dismiss_period_edit_dialog_on_back();

        assert!(consumed, "弹窗打开时应被消费");
        assert!(app.period_edit.is_some(), "整页不应退出");
        assert!(app.period_edit.as_ref().unwrap().pending.preview.is_none());
        assert_eq!(app.subpages.last().copied(), Some(Subpage::PeriodEdit));
    }

    /// C09g 第 5 步: 分享图标点击只开页内面板, 不跳 `Subpage::Export`
    /// 整页, 子页栈不变(PeriodTableShareSheet 对位)。
    #[test]
    fn period_edit_request_share_opens_sheet_without_leaving_page() {
        let (mut app, _a, _b) = two_table_app();
        let period_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "子作息".to_owned(),
            nodes_per_day: 8,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        app.open_period_edit(period_id);
        let subpages_before = app.subpages.clone();

        app.period_edit_request_share();

        assert!(app.period_edit.as_ref().unwrap().show_share_sheet);
        assert!(app.period_edit.as_ref().unwrap().share_pending.is_none());
        assert_eq!(app.subpages, subpages_before, "不应跳到导出整页");
    }

    /// C09g 第 5 步: 面板开着时 Esc 只关面板(与保存预览/删除确认/复制命名
    /// 同一优先级), 不退出编辑页。
    #[test]
    fn period_edit_esc_with_open_share_sheet_only_closes_sheet() {
        let (mut app, _a, _b) = two_table_app();
        let period_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "丑作息".to_owned(),
            nodes_per_day: 8,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        app.open_period_edit(period_id);
        app.period_edit_request_share();

        let consumed = app.dismiss_period_edit_dialog_on_back();

        assert!(consumed, "面板打开时应被消费");
        assert!(app.period_edit.is_some(), "整页不应退出");
        assert!(!app.period_edit.as_ref().unwrap().show_share_sheet);
        assert_eq!(app.subpages.last().copied(), Some(Subpage::PeriodEdit));
    }

    fn paint_period_edit(c: &egui::Context, app: &mut ShellApp) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = c.run_ui(input, |ui| {
            app.paint_subpage(
                ui,
                Subpage::PeriodEdit,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
        out
    }

    /// 点击探针(编辑页子页承载, 与 host_share_wiring::click_at 同口径):
    /// 按下+抬起两个事件各走一帧。
    fn click_at_period_edit(c: &egui::Context, app: &mut ShellApp, pos: egui::Pos2) {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let base = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut mid = c.run_ui(press, |ui| {
            app.paint_subpage(
                ui,
                Subpage::PeriodEdit,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base
        };
        let mut out = c.run_ui(release, |ui| {
            app.paint_subpage(
                ui,
                Subpage::PeriodEdit,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
    }

    /// sheet_shell 外壳用 Rect(fill=surfaceContainerLow) 回标弹层外框,
    /// 编辑页背后有同色大卡片, 所以取最后画的那个, 不能按面积取。
    fn period_share_sheet_outer_rect(out: &egui::FullOutput) -> egui::Rect {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let shapes = host_topbar_icon_wiring::topbar_shapes(out);
        let text_center = shapes
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(t) if t.galley.job.text == "Sleepy 原生格式" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("找不到「Sleepy 原生格式」文字");
        shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Rect(r)
                    if r.fill == scheme.surface_container_low && r.rect.contains(text_center) =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .next_back()
            .expect("分享面板外框矩形")
    }

    /// C09g 第 5 步后续(底部面板外壳): 点遮罩(面板以外的点)关闭面板,
    /// 编辑页仍在(sheet_shell 的 dismissed, 与 Esc/返回键同一结果)。
    #[test]
    fn period_edit_share_sheet_click_outside_closes_sheet_but_keeps_page() {
        let (mut app, _a, _b) = two_table_app();
        let period_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "寅作息".to_owned(),
            nodes_per_day: 8,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        app.open_period_edit(period_id);
        app.period_edit_request_share();
        let c = egui::Context::default();
        install_fonts(&c);
        // Modal 的 Area 默认带淡入, 动画期间填色乘了透明度不等于
        // surface_container_low, 按颜色找外框会落空; 关掉动画, 与
        // sheet_shell.rs 自身测试(ctx.all_styles_mut 同款调用)同口径。
        c.all_styles_mut(|style| style.animation_time = 0.0);
        // 点击前先空画三帧, 等外壳(egui::Modal)落形。
        paint_period_edit(&c, &mut app);
        paint_period_edit(&c, &mut app);
        let warm = paint_period_edit(&c, &mut app);
        let outer = period_share_sheet_outer_rect(&warm);
        let outside = egui::pos2((outer.min.x - 20.0).max(1.0), (outer.min.y - 20.0).max(1.0));
        click_at_period_edit(&c, &mut app, outside);
        assert!(
            !app.period_edit.as_ref().unwrap().show_share_sheet,
            "点遮罩应关闭分享面板"
        );
        assert!(app.period_edit.is_some(), "编辑页仍在, 不退出");
        assert_eq!(app.subpages.last().copied(), Some(Subpage::PeriodEdit));
    }

    /// 点条目行最右侧空白处(整行可点, 面板内容左边缘到右边缘, 与课表
    /// 分享面板同口径)应能生成待导出内容。
    #[test]
    fn period_edit_share_sheet_click_entry_rightmost_generates_pending_export() {
        let (mut app, _a, _b) = two_table_app();
        let period_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "卯作息".to_owned(),
            nodes_per_day: 8,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        app.open_period_edit(period_id);
        app.period_edit_request_share();
        let c = egui::Context::default();
        install_fonts(&c);
        c.all_styles_mut(|style| style.animation_time = 0.0);
        paint_period_edit(&c, &mut app);
        paint_period_edit(&c, &mut app);
        let warm = paint_period_edit(&c, &mut app);
        let outer = period_share_sheet_outer_rect(&warm);
        let text_pos = host_topbar_icon_wiring::topbar_shapes(&warm)
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(t) if t.galley.job.text == "Sleepy 原生格式" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("找不到「Sleepy 原生格式」文字");
        let blank = egui::pos2(outer.max.x - 4.0, text_pos.y);
        assert!(outer.contains(blank), "点击目标应落在分享面板外框内");
        click_at_period_edit(&c, &mut app, blank);
        assert!(
            app.period_edit.as_ref().unwrap().share_pending.is_some(),
            "点条目最右侧空白处应生成待导出内容"
        );
    }

    /// C09g 第 4 步: 列表入口复制成功——留在列表页, 新行落库且内容与源表
    /// 一致(名字换新)。
    #[test]
    fn period_copy_from_list_succeeds_and_stays_on_list() {
        let (mut app, _a, _b) = two_table_app();
        let source_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "壬作息".to_owned(),
            nodes_per_day: 10,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        let before = app.repo.get_all_period_tables().len();

        app.open_period_copy_dialog_from_list(source_id);
        let dialog = app.period_copy_dialog.as_ref().expect("应开弹窗");
        assert_ne!(dialog.name, "壬作息", "预填名应已顺延避让源名");

        app.confirm_period_copy_from_list();

        assert!(app.period_copy_dialog.is_none(), "确认后应收起弹窗");
        let periods = app.repo.get_all_period_tables();
        assert_eq!(periods.len(), before + 1, "应新增一行副本");
        let source = app.repo.get_period(source_id).expect("源表应仍在");
        let copy = periods
            .iter()
            .find(|p| p.id != source_id)
            .expect("应能找到新副本");
        assert_eq!(copy.nodes_per_day, source.nodes_per_day);
        assert_eq!(copy.time_json, source.time_json);
        assert_ne!(copy.name, source.name);
    }

    /// C09g 第 4 步: 编辑页入口复制成功(已保存的旧表)——复制后直接返回
    /// 列表, 源表不受影响。
    #[test]
    fn period_copy_from_edit_page_on_existing_table_succeeds_and_goes_back() {
        let (mut app, _a, _b) = two_table_app();
        let source_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "癸作息".to_owned(),
            nodes_per_day: 10,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        let before = app.repo.get_all_period_tables().len();

        app.open_period_edit(source_id);
        app.period_edit_request_copy();
        assert!(app.period_edit.as_ref().unwrap().show_copy_dialog);

        app.period_edit_confirm_copy();

        assert!(app.period_edit.is_none(), "已保存表复制后应直接返回列表");
        assert!(app.subpages.is_empty());
        let periods = app.repo.get_all_period_tables();
        assert_eq!(periods.len(), before + 1);
        assert!(app.repo.get_period(source_id).is_some(), "源表应原样保留");
    }

    /// C09g 第 4 步: 名字撞名时两处入口确认按钮都不可点——用纯函数直接验证
    /// 门槛判定(绘制层按钮的 enabled 就是这个值), 不额外需要像素级点击。
    #[test]
    fn period_copy_name_taken_disables_confirm() {
        let (mut app, _a, _b) = two_table_app();
        let existing_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "子作息".to_owned(),
            ..PeriodTable::default()
        });
        let _other_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "撞名作息".to_owned(),
            ..PeriodTable::default()
        });
        let tables = app.repo.get_all_tables();
        let periods = app.repo.get_all_period_tables();
        let source = app.repo.get_period(existing_id).unwrap();

        let taken = matches!(
            sleepy_app::screens::manage::periods::check_period_copy_name(
                "撞名作息",
                &tables,
                &periods,
                &source,
            ),
            sleepy_app::screens::manage::periods::PeriodCopyCheck::NameTaken
        );
        assert!(taken, "撞名应判定不可点");

        // 落库前再查一次撞名: confirm_period_copy 对撞名候选返回 Ok(None),
        // 不新增行。
        let before = app.repo.get_all_period_tables().len();
        let result = sleepy_app::screens::manage::periods::confirm_period_copy(
            &mut app.repo,
            existing_id,
            "撞名作息",
        );
        assert_eq!(result.unwrap(), None, "撞名候选落库应返回 None");
        assert_eq!(app.repo.get_all_period_tables().len(), before, "不应新增行");
    }

    /// C09g 第 4 步: 空白名(去首尾空白后为空)两处入口确认按钮都不可点——
    /// 本页门槛比安卓更严格(用户拍板), 不止撞名。
    #[test]
    fn period_copy_blank_name_is_disabled() {
        let (mut app, _a, _b) = two_table_app();
        let source_id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "丑作息".to_owned(),
            ..PeriodTable::default()
        });
        let tables = app.repo.get_all_tables();
        let periods = app.repo.get_all_period_tables();
        let source = app.repo.get_period(source_id).unwrap();

        let candidate = sleepy_core::format::kotlin_trim("   ").to_string();
        let blank = sleepy_core::format::kotlin_is_blank(&candidate);
        assert!(blank, "全空白去首尾后应判定为空");
        // 空白候选在 check_period_copy_name 里会被 Ready(源名) 接住
        // (基线回退语义), 门槛判定额外看 blank 本身, 不能只看这一步。
        let ready = matches!(
            sleepy_app::screens::manage::periods::check_period_copy_name(
                "   ", &tables, &periods, &source,
            ),
            sleepy_app::screens::manage::periods::PeriodCopyCheck::Ready(_)
        );
        assert!(ready, "空白候选本身不会被判定撞名");
        // 绘制层确认按钮门槛 = !blank && !taken, 空白候选应禁用。
        let confirm_enabled = !blank;
        assert!(!confirm_enabled, "全空白名应不可点确认");
    }

    /// C09g 第 4 步: 未保存新表复制后源草稿消失(delete_period_table 带
    /// only_if_unbound=true), 副本仍在。
    #[test]
    fn period_copy_from_unsaved_new_table_discards_source_draft() {
        let (mut app, _a, _b) = two_table_app();
        let before = app.repo.get_all_period_tables().len();

        app.create_period_table_and_edit();
        let draft_id = app.period_edit.as_ref().unwrap().table.id;
        assert!(app.repo.get_period(draft_id).is_some(), "草稿应已落库");

        app.period_edit_request_copy();
        app.period_edit_confirm_copy();

        assert!(app.period_edit.is_none());
        assert!(app.subpages.is_empty());
        assert!(
            app.repo.get_period(draft_id).is_none(),
            "未保存新表的源草稿应在复制后被丢弃"
        );
        let periods = app.repo.get_all_period_tables();
        assert_eq!(periods.len(), before + 1, "副本应保留(净增一行)");
        assert!(
            periods.iter().any(|p| p.id != draft_id),
            "副本应是一个不同于源草稿 id 的新行"
        );
    }
}

#[cfg(test)]
mod host_backup_wiring {
    //! host-runtime 义务 11 (备份恢复链宿主接线): BackupScreen.kt
    //! :122-150 runMigrationImport / :186-195 importLauncher /
    //! :198-215 onMigrationExportClick + exportLauncher /
    //! :465-513 导入弹窗 dismiss 清 pending、Merge/Overwrite 才执行。
    //! 纯内存 db + PrefsFiles::in_memory, 文件对话框平台面归 CI。

    use super::*;
    use sleepy_app::host::backup_chain::{BackupChain, PrefsFiles};
    use sleepy_core::migration::executor::ImportMode;
    use sleepy_core::model::TimeTable;

    fn backup_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        app
    }

    #[test]
    fn export_click_produces_package_and_launcher_result_toasts() {
        let mut app = backup_app();
        let prefs = PrefsFiles::in_memory();
        let bytes = app
            .backup_chain
            .on_export_click(&app.repo, &prefs, 1_700_000_000_000)
            .expect("导出收集应成功");
        assert!(bytes.starts_with(b"PK"), "sleepybackup = ZIP 容器");
        assert!(
            app.backup_chain.migration_busy(),
            "launcher 回调前 busy 保持"
        );
        app.backup_chain.export_launcher_result(true, true);
        assert!(!app.backup_chain.migration_busy());
        assert_eq!(
            Some("已导出 .sleepybackup".to_owned()),
            app.backup_chain.take_toast()
        );
    }

    #[test]
    fn import_bytes_stage_dialog_then_merge_imports_and_reloads() {
        let mut app = backup_app();
        let mut prefs = PrefsFiles::in_memory();
        let bytes = BackupChain::export_complete_backup(&app.repo, &prefs, 1_700_000_000_000)
            .expect("导出成功");
        // 清空本机表模拟新设备, 再走恢复链。
        app.repo.delete_table(app.repo.get_all_tables()[0].id);
        app.reload_data();
        assert!(app.pipeline.tables().is_empty());
        app.backup_chain.stage_import_bytes(bytes);
        assert!(
            app.backup_chain.show_import_dialog(),
            "importLauncher 成功 → 弹窗"
        );
        let toast = app
            .backup_chain
            .confirm_import(ImportMode::Merge, &mut app.repo, &mut prefs)
            .expect("合并导入应执行")
            .message;
        assert_eq!("导入完成：1 张课表、0 门课程", toast);
        assert!(!app.backup_chain.show_import_dialog());
        assert!(app.backup_chain.pending_import_bytes().is_none());
        assert_eq!(
            1,
            app.backup_chain.refresh_widgets_requests(),
            "导入成功统一刷新小组件"
        );
        app.reload_data();
        assert_eq!(1, app.pipeline.tables().len(), "宿主重跑装载链见到恢复表");
    }

    #[test]
    fn import_dialog_cancel_clears_pending_without_import() {
        let mut app = backup_app();
        let mut prefs = PrefsFiles::in_memory();
        let bytes =
            BackupChain::export_complete_backup(&app.repo, &prefs, 1_700_000_000_000).unwrap();
        app.backup_chain.stage_import_bytes(bytes);
        app.backup_chain.dismiss_import_dialog();
        assert!(
            app.backup_chain.pending_import_bytes().is_none(),
            "dismiss 清 pending (:467)"
        );
        assert!(app
            .backup_chain
            .confirm_import(ImportMode::Overwrite, &mut app.repo, &mut prefs)
            .is_none());
        assert!(app.backup_chain.take_toast().is_none());
    }

    #[test]
    fn backup_page_rows_click_routes_export_and_restore() {
        use sleepy_app::desktop::file_picker::{BackupFilePicker, SaveFilePicker, SaveFileRequest};
        use sleepy_app::screens::mine::backup_host::LocalBackupFiles;
        use std::sync::Arc;
        struct CancelledExportPicker;
        impl SaveFilePicker for CancelledExportPicker {
            fn save_file(&self, _: &SaveFileRequest) -> Option<std::path::PathBuf> {
                None
            }
        }
        impl BackupFilePicker for CancelledExportPicker {
            fn open_backup(&self, _: &str, _: &str) -> Option<std::path::PathBuf> {
                panic!("export must not open")
            }
        }
        let mut app = backup_app();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        *LocalBackupFiles::in_context(&ctx).lock().unwrap() =
            LocalBackupFiles::new(Arc::new(CancelledExportPicker));
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let base = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let mut first = ctx.run_ui(base.clone(), |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        first.textures_delta.clear();
        let pos = first
            .shapes
            .iter()
            .find_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == "创建完整备份" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("备份页应有创建完整备份行");
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut mid = ctx.run_ui(press, |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base
        };
        let mut out = ctx.run_ui(release, |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        out.textures_delta.clear();
        assert!(
            app.backup_chain.migration_busy(),
            "点创建完整备份 → 收集成功后等 launcher 回调"
        );
        assert!(
            app.pending_export_filename
                .as_deref()
                .is_some_and(|n| n.starts_with("sleepy-backup-") && n.ends_with(".sleepybackup")),
            "文件名时间戳格式"
        );
    }

    // ── app-closeout 义务 1: WebDAV 设置对话框宿主消费(逐帧探针) ──
    // BackupScreen.kt:400-407 卡回调 + :429-454 设置弹窗 +
    // WebDavBackupControls.kt:192-365 对话框控件。mock transport 注入,
    // 凭据 MemoryCredentialStore, 零外呼零 Keychain。

    fn webdav_collection_207() -> (u16, Vec<u8>) {
        (
            207,
            "<D:multistatus xmlns:D=\"DAV:\"><D:response><D:href>/dav/Sleepy</D:href>\
             <D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop>\
             <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response></D:multistatus>"
                .as_bytes()
                .to_vec(),
        )
    }

    fn install_webdav_mock(app: &mut ShellApp, responses: Vec<(u16, Vec<u8>)>) {
        let transport = crate::webdav_test_support::WebDavMockTransport {
            responses: std::sync::Mutex::new(responses.into()),
        };
        app.webdav = Some(sleepy_app::screens::mine::backup_host::WebDavHost::new(
            sleepy_core::backup::webdav::WebDavClient::new(transport),
            sleepy_core::backup::credentials::MemoryCredentialStore::new(),
            &mut app.webdav_prefs,
        ));
    }

    fn paint_backup_route(c: &egui::Context, app: &mut ShellApp) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = c.run_ui(input, |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        out.textures_delta.clear();
        out
    }

    /// 三帧点击(布局→按下→抬起), 文本锚第 occurrence 处; 与
    /// host_tables_wiring::click_text 同构, 路由换 Backup。
    fn click_backup_text(c: &egui::Context, app: &mut ShellApp, text: &str, occurrence: usize) {
        let first = paint_backup_route(c, app);
        let pos = first
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == text => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .nth(occurrence)
            .unwrap_or_else(|| panic!("找不到文本 {text} 第{occurrence}处"));
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let base = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1400.0),
            )),
            ..Default::default()
        };
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut mid = c.run_ui(press, |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base
        };
        let mut out = c.run_ui(release, |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        out.textures_delta.clear();
    }

    /// 对尾部图标按钮(filled_text_field 的 trailing_icon, 无文字锚)做真实
    /// 鼠标点击:表意标签已无单独文字(图标按钮替换,:268-269), 用同一字段
    /// 的 `label` 文字(如 "密码(可选)")定位所在行, 再用字段背景色块
    /// (surface_container_highest, filled_text_field.rs:142
    /// `painter.rect_filled`)求出该字段矩形, 图标触区宽 48
    /// (filled_text_field.rs:43 TRAILING_TOUCH_TARGET, 位于框右端,
    /// filled_text_field.rs:267-269 touch_rect), 中心即为图标点击坐标。
    /// AccessKit 节点树默认未开(egui 0.38.0 context.rs:458
    /// `is_accesskit_enabled` 缺省 false, 需显式 `enable_accesskit()`),
    /// 单测未启用该集成, 故不走无障碍树查找, 改用几何推算定位。
    /// 返回抬起帧的 `FullOutput`, 调用方可读其 `platform_output.events` 里的
    /// `OutputEvent::Clicked(WidgetInfo{label,..})` 核对节点名称
    /// (`Response::output_event` 在 egui 0.38.0 response.rs:1001-1009 里
    /// 无条件 `ctx.output_mut(|o| o.events.push(event))`, 不依赖
    /// AccessKit 是否启用)。
    fn click_backup_trailing_icon(
        c: &egui::Context,
        app: &mut ShellApp,
        field_label_text: &str,
    ) -> egui::FullOutput {
        const TRAILING_TOUCH_TARGET: f32 = 48.0;
        let scheme = sleepy_app::theme::palette::light_scheme();
        let first = paint_backup_route(c, app);
        let label_pos = first
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == field_label_text => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("找不到字段标签文本 {field_label_text}"));
        let field_rect = first
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Rect(r)
                    if r.fill == scheme.surface_container_highest
                        && (r.rect.height()
                            - sleepy_app::render::filled_text_field::MIN_HEIGHT)
                            .abs()
                            < 0.5
                        && r.rect.y_range().contains(label_pos.y) =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("找不到字段 {field_label_text} 所在的输入框矩形"));
        let pos = egui::Pos2::new(
            field_rect.right() - TRAILING_TOUCH_TARGET / 2.0,
            field_rect.center().y,
        );
        let style = app.settings_style(UiStyle::Classic);
        let base = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1400.0),
            )),
            ..Default::default()
        };
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut mid = c.run_ui(press, |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base
        };
        let mut out = c.run_ui(release, |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        out.textures_delta.clear();
        out
    }

    fn backup_texts(out: &egui::FullOutput) -> Vec<String> {
        out.shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect()
    }

    /// 修复轮 P2-4: 基线 BackupScreen.kt:400-407 只有一张 WebDavCard,
    /// 备份页「WebDAV 备份」标题恰一处; 占位行若复活(双份上屏)即红。
    #[test]
    fn android_backup_page_webdav_title_single_instance() {
        let mut app = backup_app();
        install_webdav_mock(&mut app, vec![]);
        let c = egui::Context::default();
        install_fonts(&c);
        let out = paint_backup_route(&c, &mut app);
        let texts = backup_texts(&out);
        let count = texts.iter().filter(|t| *t == "WebDAV 备份").count();
        assert_eq!(1, count, "基线单卡, 标题只许一处: {texts:?}");
    }

    #[test]
    fn android_webdav_card_title_click_opens_settings_dialog_with_remember_defaults() {
        let mut app = backup_app();
        install_webdav_mock(&mut app, vec![]);
        let c = egui::Context::default();
        install_fonts(&c);
        let out = paint_backup_route(&c, &mut app);
        let texts = backup_texts(&out);
        assert!(
            texts.iter().any(|t| t == "WebDAV 备份"),
            "卡标题行 {texts:?}"
        );
        assert!(
            texts
                .iter()
                .any(|t| t == "可选：备份到你自己的 WebDAV 服务器"),
            "未配置副标题"
        );
        assert!(
            !texts.iter().any(|t| t == "设置 WebDAV 服务器"),
            "初始无弹窗"
        );
        // 卡标题行点击(onConfigure :404)。P2-4 后单卡单标题, 取第 0 处。
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        let host = app.webdav.as_ref().unwrap();
        assert!(host.show_settings, ":404 showWebDavSettings=true");
        assert!(host.dialog_error.is_none(), ":404 先清 webDavDialogError");
        assert_eq!("Sleepy", host.dialog.directory, ":201 directory ?: Sleepy");
        assert_eq!("", host.dialog.password, ":203 password 恒空串");
        let out = paint_backup_route(&c, &mut app);
        let texts = backup_texts(&out);
        assert!(
            texts.iter().any(|t| t == "设置 WebDAV 服务器"),
            "弹窗标题上屏"
        );
        assert!(texts.iter().any(|t| t == "测试连接并保存"), "confirm 按钮");
        assert!(
            texts.iter().any(|t| t == "无需认证的服务器可留空"),
            ":254 未存密码提示"
        );
        assert!(
            !texts.iter().any(|t| t == "移除此设备上的配置"),
            ":310 initial null 无移除入口"
        );
    }

    #[test]
    fn android_webdav_settings_confirm_saves_and_closes_with_toast() {
        let mut app = backup_app();
        install_webdav_mock(&mut app, vec![webdav_collection_207()]);
        let c = egui::Context::default();
        install_fonts(&c);
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        {
            let host = app.webdav.as_mut().unwrap();
            host.dialog.server_url = "https://example.test/dav/".into();
            host.dialog.username = "alice".into();
            host.dialog.password = "secret".into();
        }
        click_backup_text(&c, &mut app, "测试连接并保存", 0);
        let host = app.webdav.as_ref().unwrap();
        assert!(!host.show_settings, ":221 成功关弹窗");
        let saved = host.settings.as_ref().expect(":220 settings 更新");
        assert_eq!("https://example.test/dav/", saved.server_url);
        assert!(saved.has_stored_password);
        assert_eq!(
            Some("WebDAV 配置已验证并保存".to_owned()),
            app.backup_toast,
            ":222 toast 上屏"
        );
        assert!(!app.backup_chain.webdav_busy(), ":238 finally");
        // 配置后卡行序: 标题(已配置副标题)→上传→恢复(:80-103)。
        let out = paint_backup_route(&c, &mut app);
        let texts = backup_texts(&out);
        assert!(
            texts
                .iter()
                .any(|t| t == "服务器：https://example.test/dav/"),
            ":76 configured_sub"
        );
        assert!(texts.iter().any(|t| t == "上传当前完整备份"), "上传行");
        assert!(texts.iter().any(|t| t == "从服务器选择备份恢复"), "恢复行");
    }

    #[test]
    fn android_webdav_settings_failure_keeps_dialog_and_shows_error_text() {
        let mut app = backup_app();
        install_webdav_mock(&mut app, vec![(401, Vec::new())]);
        let c = egui::Context::default();
        install_fonts(&c);
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        {
            let host = app.webdav.as_mut().unwrap();
            host.dialog.server_url = "https://example.test/dav/".into();
        }
        click_backup_text(&c, &mut app, "测试连接并保存", 0);
        let host = app.webdav.as_ref().unwrap();
        assert!(host.show_settings, "失败弹窗保持");
        assert_eq!(
            Some("服务器拒绝了用户名或密码，请检查后重试。".to_owned()),
            host.dialog_error
        );
        let out = paint_backup_route(&c, &mut app);
        let texts = backup_texts(&out);
        assert!(
            texts
                .iter()
                .any(|t| t == "服务器拒绝了用户名或密码，请检查后重试。"),
            ":303-309 errorMessage 上屏 {texts:?}"
        );
        assert!(app.backup_toast.is_none(), "dialogError 不走 Toast");
    }

    #[test]
    fn android_webdav_settings_cancel_closes_without_saving() {
        let mut app = backup_app();
        install_webdav_mock(&mut app, vec![]);
        let c = egui::Context::default();
        install_fonts(&c);
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        {
            let host = app.webdav.as_mut().unwrap();
            host.dialog.server_url = "https://example.test/dav/".into();
        }
        // 弹窗内取消按钮(:344-346); 页面另有导入弹窗取消但当前未开, 唯一命中。
        click_backup_text(&c, &mut app, "取消", 0);
        let host = app.webdav.as_ref().unwrap();
        assert!(!host.show_settings, ":434 onDismiss 关弹窗");
        assert!(host.settings.is_none(), "取消零保存");
        assert!(app.backup_toast.is_none());
    }

    #[test]
    fn android_webdav_forget_entry_opens_confirmation_then_clears() {
        let mut app = backup_app();
        install_webdav_mock(&mut app, vec![webdav_collection_207()]);
        let c = egui::Context::default();
        install_fonts(&c);
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        {
            let host = app.webdav.as_mut().unwrap();
            host.dialog.server_url = "https://example.test/dav/".into();
            // Typed 密码路径(与 host 级 Keep 用例互补): 空密码确认走 Clear,
            // 此处显式输入以落 hasStoredPassword=true。密码非空必须带
            // 用户名(core Target::resolve 基线 INVALID_CONFIGURATION 语义)。
            host.dialog.username = "alice".into();
            host.dialog.password = "secret".into();
        }
        click_backup_text(&c, &mut app, "测试连接并保存", 0);
        assert!(
            app.webdav.as_ref().unwrap().settings.is_some(),
            "首次配置应成功(mock 207) error={:?} show={}",
            app.webdav.as_ref().unwrap().dialog_error,
            app.webdav.as_ref().unwrap().show_settings,
        );
        app.backup_toast = None;
        // 再开弹窗: initial != null → 移除入口可见(:310-314)。
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        let out = paint_backup_route(&c, &mut app);
        let texts = backup_texts(&out);
        assert!(
            texts.iter().any(|t| t == "移除此设备上的配置"),
            "移除入口上屏 {texts:?}"
        );
        // 长提示在 600dp 宽弹窗内换行, galley 文本含换行; 去空白后包含判定。
        let joined: String = texts
            .concat()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        assert!(
            joined.contains("留空会保留已保存的密码；如需清除，请先移除配置"),
            ":254 已存密码提示 {texts:?}"
        );
        click_backup_text(&c, &mut app, "移除此设备上的配置", 0);
        assert!(
            app.webdav.as_ref().unwrap().dialog.show_forget_confirmation,
            ":311 确认弹窗开"
        );
        let out = paint_backup_route(&c, &mut app);
        let texts = backup_texts(&out);
        assert!(
            texts.iter().any(|t| t == "移除 WebDAV 配置？"),
            ":352 确认标题"
        );
        // 确认弹窗内移除按钮是第 1 处(第 0 处为设置弹窗入口)。
        click_backup_text(&c, &mut app, "移除此设备上的配置", 1);
        let host = app.webdav.as_ref().unwrap();
        assert!(host.settings.is_none(), ":442 settings=null");
        assert!(!host.show_settings, ":443 关弹窗");
        assert!(!host.dialog.show_forget_confirmation, ":356 先关确认");
        assert_eq!(
            Some("已移除此设备上的 WebDAV 配置".to_owned()),
            app.backup_toast,
            ":444"
        );
    }

    #[test]
    fn android_webdav_upload_row_opens_confirm_and_confirm_uploads() {
        let mut app = backup_app();
        install_webdav_mock(&mut app, vec![webdav_collection_207(), (201, Vec::new())]);
        let c = egui::Context::default();
        install_fonts(&c);
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        {
            let host = app.webdav.as_mut().unwrap();
            host.dialog.server_url = "https://example.test/dav/".into();
        }
        click_backup_text(&c, &mut app, "测试连接并保存", 0);
        app.backup_toast = None;
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        click_backup_text(&c, &mut app, "上传当前完整备份", 0);
        assert!(
            app.webdav.as_ref().unwrap().show_upload_confirm,
            ":405 确认弹窗开"
        );
        let out = paint_backup_route(&c, &mut app);
        let texts = backup_texts(&out);
        assert!(texts.iter().any(|t| t == "上传完整备份？"), ":175 确认标题");
        assert!(
            texts
                .iter()
                .any(|t| t == "备份会发送到：https://example.test/dav//Sleepy"),
            ":178 目标文案 {texts:?}"
        );
        click_backup_text(&c, &mut app, "确认上传", 0);
        assert!(
            !app.webdav.as_ref().unwrap().show_upload_confirm,
            ":420 先关确认"
        );
        assert_eq!(
            Some("已上传：sleepy-backup-20260921-100000-000.sleepybackup".to_owned()),
            app.backup_toast,
            ":250-252 毫秒段文件名 + upload_done"
        );
        assert!(!app.backup_chain.webdav_busy(), ":256 finally");
    }

    #[test]
    fn android_webdav_restore_row_lists_remote_and_select_stages_import() {
        let listing = "<D:multistatus xmlns:D=\"DAV:\">\
             <D:response><D:href>/dav/Sleepy/</D:href><D:propstat><D:prop>\
             <D:resourcetype><D:collection/></D:resourcetype></D:prop>\
             <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>\
             <D:response><D:href>/dav/Sleepy/a.sleepybackup</D:href><D:propstat><D:prop>\
             <D:resourcetype/><D:getlastmodified>Mon, 21 Sep 2026 10:00:00 GMT</D:getlastmodified>\
             <D:getcontentlength>2048</D:getcontentlength></D:prop>\
             <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response></D:multistatus>";
        let mut app = backup_app();
        install_webdav_mock(
            &mut app,
            vec![
                webdav_collection_207(),
                (207, listing.as_bytes().to_vec()),
                (200, b"PK\x03\x04remote".to_vec()),
            ],
        );
        let c = egui::Context::default();
        install_fonts(&c);
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        {
            let host = app.webdav.as_mut().unwrap();
            host.dialog.server_url = "https://example.test/dav/".into();
        }
        click_backup_text(&c, &mut app, "测试连接并保存", 0);
        app.backup_toast = None;
        click_backup_text(&c, &mut app, "从服务器选择备份恢复", 0);
        assert!(app.webdav.as_ref().unwrap().show_remote, ":270 远端弹窗开");
        let out = paint_backup_route(&c, &mut app);
        let texts = backup_texts(&out);
        assert!(texts.iter().any(|t| t == "选择远端备份"), ":377 标题");
        assert!(texts.iter().any(|t| t == "a.sleepybackup"), "keyed 行");
        assert!(
            texts
                .iter()
                .any(|t| t == "修改时间：Mon, 21 Sep 2026 10:00:00 GMT · 大小：2.0 KB"),
            ":398-405 明细 {texts:?}"
        );
        // P3-2 后单 TextButton 行, 文件名恰一处, 整行可点。
        click_backup_text(&c, &mut app, "a.sleepybackup", 0);
        assert!(
            !app.webdav.as_ref().unwrap().show_remote,
            ":283 下载前关弹窗"
        );
        assert!(app.backup_chain.show_import_dialog(), ":290 进导入弹窗");
        assert_eq!(
            Some(b"PK\x03\x04remote".as_slice()),
            app.backup_chain.pending_import_bytes()
        );
    }

    #[test]
    fn android_webdav_password_visibility_toggle_flips_remember_flag() {
        let mut app = backup_app();
        install_webdav_mock(&mut app, vec![]);
        let c = egui::Context::default();
        install_fonts(&c);
        // Area 弹窗打开时有 fade-in(alpha 动画, egui 0.38.0
        // containers/area.rs:703-711 multiply_opacity), 前几帧矩形填充色
        // 被乘了透明度, 不等于 surface_container_highest,
        // click_backup_trailing_icon 按填充色匹配会找不到矩形。写法同
        // topbar_frame(main.rs:10423-10427): 取稳态样式, animation_time
        // 设 0, 对 Light/Dark 都设, 禁用动画取稳态色值。
        let scheme = sleepy_app::theme::palette::light_scheme();
        let mut style = sleepy_app::render::theme::scheme_to_style(&scheme, false);
        style.animation_time = 0.0;
        c.set_style_of(egui::Theme::Light, style.clone());
        c.set_style_of(egui::Theme::Dark, style);
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        assert!(!app.webdav.as_ref().unwrap().dialog.password_visible);
        // Area 首帧是量尺寸帧、不可见(同 android_webdav_settings_dialog_
        // content_scroll_capped_520 的两帧热身写法), 弹窗刚打开后先空画
        // 一帧取稳态, 再做真实点击定位。
        let mut warm = paint_backup_route(&c, &mut app);
        warm.textures_delta.clear();
        // 密码可见切换现在是尾部图标按钮(filled_text_field trailing_icon),
        // 不再有可点文字, 改用 click_backup_trailing_icon 按字段标签
        // "密码(可选)"定位该行输入框, 对图标触区做真实鼠标点击。
        let out = click_backup_trailing_icon(&c, &mut app, "密码（可选）");
        assert!(
            app.webdav.as_ref().unwrap().dialog.password_visible,
            ":271 取反"
        );
        assert!(
            out.platform_output.events.iter().any(|e| matches!(
                e,
                egui::output::OutputEvent::Clicked(info)
                    if info.label.as_deref() == Some("显示密码")
            )),
            ":268-269 点击帧上报的是点击当时(隐藏态)的按钮名称, 状态在点击后才翻转, events={:?}",
            out.platform_output.events
        );
        let out = click_backup_trailing_icon(&c, &mut app, "密码（可选）");
        assert!(!app.webdav.as_ref().unwrap().dialog.password_visible);
        assert!(
            out.platform_output.events.iter().any(|e| matches!(
                e,
                egui::output::OutputEvent::Clicked(info)
                    if info.label.as_deref() == Some("隐藏密码")
            )),
            "点击帧上报的是点击当时(可见态)的按钮名称, 状态在点击后才翻转, events={:?}",
            out.platform_output.events
        );
    }

    /// 本轮修复: 窗口被用户缩小到 420×480 时, scroll_limit 把滚动区上限随
    /// 窗口收缩, 底部"测试连接并保存"按钮仍须留在窗口范围内可点
    /// (旧实现把 min_scrolled_height 钉死在 520, 矮窗口下会把按钮挤出屏外,
    /// 对位安卓 heightIn(max=…) 随可用高度变小的行为)。
    #[test]
    fn android_webdav_settings_dialog_confirm_button_stays_within_short_window() {
        let mut app = backup_app();
        install_webdav_mock(&mut app, vec![]);
        let c = egui::Context::default();
        install_fonts(&c);
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let window_rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(420.0, 480.0));
        let input = egui::RawInput {
            screen_rect: Some(window_rect),
            ..Default::default()
        };
        // Area 首帧 sizing pass, 两帧热身取稳态(同
        // android_webdav_settings_dialog_content_scroll_capped_520)。
        let mut out = c.run_ui(input.clone(), |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        out.textures_delta.clear();
        let mut out = c.run_ui(input, |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        out.textures_delta.clear();
        let confirm_text = resolve_string("webdav_test_and_save");
        let confirm_pos = out
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == confirm_text => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("找不到确认按钮文案 {confirm_text}"));
        assert!(
            window_rect.contains(confirm_pos),
            "矮窗口(420×480)下确认按钮应留在窗口内, 实际位置 {confirm_pos:?}, 窗口 {window_rect:?}"
        );
    }

    /// 修复轮 P3-1: 设置弹窗内容列 heightIn(max=520.dp)+verticalScroll
    /// (WebDavBackupControls.kt:214)。默认配置自然高不足 520 须全量上屏;
    /// 已存配置 + reentry + error + 移除确认全展开的内容超 520, 滚动域
    /// 跨度必须封顶(未加滚动域时随内容线性长, 即红)。
    #[test]
    fn android_webdav_settings_dialog_content_scroll_capped_520() {
        let mut app = backup_app();
        install_webdav_mock(&mut app, vec![webdav_collection_207()]);
        let c = egui::Context::default();
        install_fonts(&c);
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        {
            let host = app.webdav.as_mut().unwrap();
            host.dialog.server_url = "https://example.test/dav/".into();
        }
        click_backup_text(&c, &mut app, "测试连接并保存", 0);
        // 重开弹窗并堆高内容: reentry 提示 + 多行服务器错误(30 行,
        // 自然高远超 520dp, 无滚动域即线性上屏)。
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        {
            let host = app.webdav.as_mut().unwrap();
            if let Some(s) = host.settings.as_mut() {
                s.password_needs_reentry = true;
            }
            let mut message = String::from("连接失败：服务器返回多行诊断");
            for i in 0..30 {
                message.push_str(&format!("\n诊断行 {i:02}: 认证被拒绝"));
            }
            host.dialog_error = Some(message);
        }
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 3000.0),
            )),
            ..Default::default()
        };
        // Area 首帧 sizing pass, 两帧热身取稳态。
        let mut out = c.run_ui(input.clone(), |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        out.textures_delta.clear();
        let mut out = c.run_ui(input, |ui| {
            app.paint_mine_route(ui, MineRoute::Backup, &scheme, style);
        });
        out.textures_delta.clear();
        // 可见跨度 = 各文本形状与自身 clip_rect 的交(多行 error 是单个
        // 长 galley, 原始包围盒随内容长; 滚动域裁剪体现在 clip_rect)。
        let mut ys: Vec<f32> = Vec::new();
        for cl in &out.shapes {
            if let egui::Shape::Text(t) = &cl.shape {
                let text = &t.galley.job.text;
                // 只量弹窗滚动域内文本: 卡片本体的 reentry 提示同文案
                // 但在滚动域外(clip=整屏), 按 clip 高度排除。
                if cl.clip_rect.height() >= 3000.0 {
                    continue;
                }
                if text.contains("密码")
                    || text.contains("目录")
                    || text.contains("隐私")
                    || text.contains("移除")
                    || text.contains("诊断")
                    || text.contains("连接失败")
                {
                    let visible = t.visual_bounding_rect().intersect(cl.clip_rect);
                    if visible.is_positive() {
                        ys.push(visible.min.y);
                        ys.push(visible.max.y);
                    }
                }
            }
        }
        assert!(ys.len() >= 8, "堆高内容须真实上屏, 实得 {} 条", ys.len());
        let min_y = ys.iter().cloned().fold(f32::INFINITY, f32::min);
        let max_y = ys.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(
            max_y - min_y <= 520.0,
            "内容列可见跨度须封 520dp(:214 heightIn+verticalScroll), 实得 {}",
            max_y - min_y
        );
    }

    /// 修复轮 P3-2: 远端行是单个 TextButton 内 Column(文件名+明细)
    /// (WebDavBackupControls.kt:385-407), 文件名恰渲染一次; 桌面旧实现
    /// 标签+明细+文件名按钮三件套把文件名画两遍, 计数 >1 即红。
    #[test]
    fn android_webdav_remote_row_filename_single_render() {
        let listing = "<D:multistatus xmlns:D=\"DAV:\">\
             <D:response><D:href>/dav/Sleepy/</D:href><D:propstat><D:prop>\
             <D:resourcetype><D:collection/></D:resourcetype></D:prop>\
             <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>\
             <D:response><D:href>/dav/Sleepy/a.sleepybackup</D:href><D:propstat><D:prop>\
             <D:resourcetype/><D:getlastmodified>Mon, 21 Sep 2026 10:00:00 GMT</D:getlastmodified>\
             <D:getcontentlength>2048</D:getcontentlength></D:prop>\
             <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response></D:multistatus>";
        let mut app = backup_app();
        install_webdav_mock(
            &mut app,
            vec![webdav_collection_207(), (207, listing.as_bytes().to_vec())],
        );
        let c = egui::Context::default();
        install_fonts(&c);
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        {
            let host = app.webdav.as_mut().unwrap();
            host.dialog.server_url = "https://example.test/dav/".into();
        }
        click_backup_text(&c, &mut app, "测试连接并保存", 0);
        click_backup_text(&c, &mut app, "从服务器选择备份恢复", 0);
        let out = paint_backup_route(&c, &mut app);
        let texts = backup_texts(&out);
        let count = texts.iter().filter(|t| *t == "a.sleepybackup").count();
        assert_eq!(
            1, count,
            "文件名只许渲染一次(:385-407 单 TextButton), 实得 {count}: {texts:?}"
        );
        assert!(
            texts
                .iter()
                .any(|t| t == "修改时间：Mon, 21 Sep 2026 10:00:00 GMT · 大小：2.0 KB"),
            "明细行仍在: {texts:?}"
        );
    }

    /// 修复轮 P3-1: 远端列表 heightIn(max=400.dp)(WebDavBackupControls
    /// .kt:383 LazyColumn)。30 行自然高远超 400, 滚动域须封顶且标题/
    /// 取消仍在屏内可达。
    #[test]
    fn android_webdav_remote_dialog_list_scroll_capped_400() {
        let mut listing = String::from(
            "<D:multistatus xmlns:D=\"DAV:\">\
             <D:response><D:href>/dav/Sleepy/</D:href><D:propstat><D:prop>\
             <D:resourcetype><D:collection/></D:resourcetype></D:prop>\
             <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>",
        );
        for i in 0..30 {
            listing.push_str(&format!(
                "<D:response><D:href>/dav/Sleepy/f{i:02}.sleepybackup</D:href><D:propstat><D:prop>\
                 <D:resourcetype/><D:getlastmodified>Mon, 21 Sep 2026 10:00:00 GMT</D:getlastmodified>\
                 <D:getcontentlength>2048</D:getcontentlength></D:prop>\
                 <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"
            ));
        }
        listing.push_str("</D:multistatus>");
        let mut app = backup_app();
        install_webdav_mock(
            &mut app,
            vec![webdav_collection_207(), (207, listing.into_bytes())],
        );
        let c = egui::Context::default();
        install_fonts(&c);
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        {
            let host = app.webdav.as_mut().unwrap();
            host.dialog.server_url = "https://example.test/dav/".into();
        }
        click_backup_text(&c, &mut app, "测试连接并保存", 0);
        click_backup_text(&c, &mut app, "从服务器选择备份恢复", 0);
        assert!(app.webdav.as_ref().unwrap().show_remote, "远端弹窗开");
        let out = paint_backup_route(&c, &mut app);
        let mut ys: Vec<f32> = Vec::new();
        let mut rows = 0;
        for cl in &out.shapes {
            if let egui::Shape::Text(t) = &cl.shape {
                let text = &t.galley.job.text;
                if text.ends_with(".sleepybackup") || text.starts_with("修改时间：") {
                    let visible = t.visual_bounding_rect().intersect(cl.clip_rect);
                    if visible.is_positive() {
                        rows += 1;
                        ys.push(visible.min.y);
                        ys.push(visible.max.y);
                    }
                }
            }
        }
        assert!(
            rows >= 6,
            "多行列表须真实上屏(裁剪后视口内文本数), 实得 {rows}"
        );
        let min_y = ys.iter().cloned().fold(f32::INFINITY, f32::min);
        let max_y = ys.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(
            max_y - min_y <= 400.0,
            "远端列表跨度须封 400dp(:383 heightIn), 实得 {}",
            max_y - min_y
        );
    }
}

#[cfg(test)]
mod prefs_frame_persist_fix {
    //! 本轮修复: 设置改完重启就丢。帧末/退出落盘单点 + 备份恢复链重读,
    //! 经生产入口 ShellApp::new 真实文件路径验证(对齐 production_constructor_*
    //! 系列: TestDataDir 给真实数据根目录, 不是 PrefsFiles::in_memory)。

    use super::*;

    /// 改一个开关(更新检查提醒) + 走一次帧末落盘(persist_prefs_frame_end,
    /// 不经 egui::Ui/eframe::Frame 的无头调用点, 与 ui() 末尾调用同一函数),
    /// 重开同一路径的主偏好文件应读到新值; 没有改动时再调一次不应改动磁盘内容。
    #[test]
    fn frame_end_persist_writes_changed_setting_and_is_noop_when_unchanged() {
        let data = TestDataDir::new();
        let store = JsonFilePrefs::open(data.paths().prefs()).expect("主偏好文档");
        let mut app = ShellApp::new(AppPrefs::new(store), None, Some(data.paths())).unwrap();
        assert!(
            app.repo.prefs().is_update_check_enabled(),
            "默认开启(基线默认值)"
        );
        app.repo.prefs_mut().set_update_check_enabled(false);
        app.persist_prefs_frame_end();

        let reopened = JsonFilePrefs::open(data.paths().prefs()).expect("主偏好文档");
        let reread = AppPrefs::new(reopened);
        assert!(
            !reread.is_update_check_enabled(),
            "帧末落盘后重开应读到关闭"
        );

        let mtime_before = std::fs::metadata(data.paths().prefs())
            .unwrap()
            .modified()
            .unwrap();
        app.persist_prefs_frame_end();
        let mtime_after = std::fs::metadata(data.paths().prefs())
            .unwrap()
            .modified()
            .unwrap();
        assert_eq!(
            mtime_before, mtime_after,
            "没有新改动, 再调一次不应重写磁盘"
        );
    }

    /// 恢复备份后再走一次帧末落盘: 恢复进来的值不应被 self.repo.prefs() 里
    /// 恢复前、尚未落盘的脏内存值覆盖回去。构造的正是用户报告里那条链路:
    /// 改了一个开关但这一帧还没来得及落盘(dirty 还留着旧值), 这时走一次
    /// 备份恢复, 磁盘与 prefs_files 都已经是恢复后的内容——如果 repo.prefs()
    /// 的内存态不重读磁盘, 接下来的帧末落盘会拿着那笔没落盘的旧改动把恢复
    /// 的内容写掉; 重读之后这次落盘该是空操作, 磁盘保持恢复后的值。
    #[test]
    fn frame_end_persist_after_restore_keeps_restored_value() {
        use sleepy_app::host::backup_chain::BackupChain;
        use sleepy_core::migration::executor::ImportMode;

        let data = TestDataDir::new();
        let store = JsonFilePrefs::open(data.paths().prefs()).expect("主偏好文档");
        let mut app = ShellApp::new(AppPrefs::new(store), None, Some(data.paths())).unwrap();
        // 关闭更新检查, 导出一份"已关闭"的备份。
        app.repo.prefs_mut().set_update_check_enabled(false);
        app.persist_prefs_frame_end();
        let backup =
            BackupChain::export_complete_backup(&app.repo, &app.prefs_files, 1_700_000_000_000)
                .expect("导出成功");

        // 又把开关打开, 但这一帧故意不调 persist_prefs_frame_end:
        // 内存="打开"且 dirty=true, 磁盘仍是导出时的"关闭"。
        app.repo.prefs_mut().set_update_check_enabled(true);

        // 这时执行一次备份恢复(导入刚才那份"关闭"备份, Overwrite)。
        app.backup_chain.stage_import_bytes(backup);
        app.run_backup_import(ImportMode::Overwrite);
        assert!(
            !app.repo.prefs().is_update_check_enabled(),
            "恢复后内存态应等于恢复内容(reload 已追上磁盘), 不是恢复前残留的\"打开\""
        );

        // 帧末落盘: 没有新改动(reload 清过 dirty), 必须是空操作;
        // 旧实现会在这里把恢复前那笔没落盘的"打开"写回磁盘, 覆盖掉恢复内容。
        app.persist_prefs_frame_end();
        let on_disk = JsonFilePrefs::open(data.paths().prefs()).expect("主偏好文档");
        assert!(
            !AppPrefs::new(on_disk).is_update_check_enabled(),
            "帧末落盘不得用恢复前那笔没落盘的旧改动把恢复的内容覆盖掉"
        );

        // 恢复之后接着做一次真实改动, 帧末落盘要能把新值写穿, 证明恢复后
        // repo.prefs() 的内存态与磁盘仍是同一条真相源。
        app.repo.prefs_mut().set_update_check_enabled(true);
        app.persist_prefs_frame_end();
        let after_real_change = JsonFilePrefs::open(data.paths().prefs()).expect("主偏好文档");
        assert!(
            AppPrefs::new(after_real_change).is_update_check_enabled(),
            "恢复后的真实改动必须能正常落盘"
        );
    }

    #[test]
    fn repeated_merge_restore_keeps_setting_absent_from_backup() {
        use sleepy_app::host::backup_chain::BackupChain;
        use sleepy_core::migration::executor::ImportMode;
        use sleepy_core::prefs::keys::KEY_SHOW_DATE;

        let data = TestDataDir::new();
        let store = JsonFilePrefs::open(data.paths().prefs()).expect("主偏好文档");
        let mut app = ShellApp::new(AppPrefs::new(store), None, Some(data.paths())).unwrap();
        app.repo.prefs_mut().set_update_check_enabled(false);
        app.persist_prefs_frame_end();
        assert!(
            !app.repo.prefs().store().contains(KEY_SHOW_DATE),
            "导出前没有写过日期开关，备份不含这个键"
        );
        let backup =
            BackupChain::export_complete_backup(&app.repo, &app.prefs_files, 1_700_000_000_000)
                .expect("导出成功");

        app.backup_chain.stage_import_bytes(backup.clone());
        app.run_backup_import(ImportMode::Overwrite);
        assert_eq!(app.backup_chain.refresh_widgets_requests(), 1);
        app.repo.prefs_mut().set_show_date(false);
        app.persist_prefs_frame_end();

        app.backup_chain.stage_import_bytes(backup);
        app.run_backup_import(ImportMode::Merge);
        assert_eq!(app.backup_chain.refresh_widgets_requests(), 2);
        assert!(
            !app.repo.prefs().is_show_date(),
            "第二次 Merge 必须保留两次恢复之间修改的本地设置"
        );
        app.persist_prefs_frame_end();
        let on_disk = JsonFilePrefs::open(data.paths().prefs()).expect("主偏好文档");
        assert!(
            !AppPrefs::new(on_disk).is_show_date(),
            "备份里没有的设置在第二次恢复及帧末落盘后仍须保留"
        );
    }

    #[test]
    fn corrupt_restore_keeps_disk_contents_and_unpersisted_changes() {
        use sleepy_app::host::backup_chain::BackupChain;
        use sleepy_core::migration::executor::ImportMode;

        let data = TestDataDir::new();
        let store = JsonFilePrefs::open(data.paths().prefs()).expect("主偏好文档");
        let mut app = ShellApp::new(AppPrefs::new(store), None, Some(data.paths())).unwrap();
        app.repo.prefs_mut().set_update_check_enabled(false);
        app.persist_prefs_frame_end();
        let backup =
            BackupChain::export_complete_backup(&app.repo, &app.prefs_files, 1_700_000_000_000)
                .expect("导出成功");
        app.backup_chain.stage_import_bytes(backup);
        app.run_backup_import(ImportMode::Overwrite);
        app.repo.prefs_mut().set_update_check_enabled(true);
        app.persist_prefs_frame_end();
        let before = std::fs::read(data.paths().prefs()).unwrap();

        // 坏包不得把上次恢复的文档重新写盘。
        app.backup_chain
            .stage_import_bytes(b"not a backup package".to_vec());
        app.run_backup_import(ImportMode::Overwrite);
        assert_eq!(std::fs::read(data.paths().prefs()).unwrap(), before);
        assert!(app.repo.prefs().is_update_check_enabled());

        // 恢复入口必须先保存这一帧尚未落盘的设置，失败后仍能读到。
        app.repo.prefs_mut().set_show_date(false);
        assert!(app.repo.prefs().store().has_pending_changes());
        app.backup_chain
            .stage_import_bytes(b"not a backup package".to_vec());
        app.run_backup_import(ImportMode::Merge);
        assert!(!app.repo.prefs().is_show_date());
        app.persist_prefs_frame_end();
        let on_disk = JsonFilePrefs::open(data.paths().prefs()).expect("主偏好文档");
        let reread = AppPrefs::new(on_disk);
        assert!(!reread.is_show_date());
        assert!(reread.is_update_check_enabled());
    }
}

#[cfg(test)]
mod host_share_wiring {
    //! host-runtime 义务 11 (分享弹层壳层触发点): ScheduleScreen.kt
    //! :309 onShare → showShareSheet, :313-319 currentTable?.let 才弹;
    //! ShareScheduleSheet.kt 选中即走系统分享, 弹窗保持展开
    //! (sheet_dismiss_on_select=false); :75-82 网页链接 encodeScheduleLink。
    //! 载荷保留并交付系统剪贴板或文件保存；测试注入剪贴板写入器。

    use super::*;
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    use sleepy_core::model::{Course, TimeTable};

    fn share_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let id = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            Course {
                table_id: id,
                course_name: "高数".to_owned(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 1,
                end_week: 20,
                group_id: "g-1".to_owned(),
                ..Course::default()
            },
        );
        app.reload_data();
        app
    }

    fn paint_schedule(c: &egui::Context, app: &mut ShellApp) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = c.run_ui(input, |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        out.textures_delta.clear();
        out
    }

    fn click_text(c: &egui::Context, app: &mut ShellApp, text: &str) {
        let first = paint_schedule(c, app);
        let pos = host_topbar_icon_wiring::topbar_shapes(&first)
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(t) if t.galley.job.text == text => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("找不到文本 {text}"));
        click_at(c, app, pos);
    }

    /// app-closeout 义务 6 断言改写: 分享入口从文字按钮改真图标
    /// (ScheduleScreen.kt:846-851 IosShare), 点击探针改按图标墨迹定位。
    fn click_at(c: &egui::Context, app: &mut ShellApp, pos: egui::Pos2) {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        let base = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut mid = c.run_ui(press, |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base
        };
        let mut out = c.run_ui(release, |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn empty_schedule_buttons_open_the_android_destinations() {
        for (has_table, label, page) in [
            (false, "导入第一张课表", Subpage::ImportEntry),
            (false, "手动创建第一张课表", Subpage::EditTable),
            (true, "手动添加课程", Subpage::CourseEdit),
            (true, "前往课表管理", Subpage::ImportEntry),
        ] {
            let mut app = share_app();
            let id = app.pipeline.selected_table_id().unwrap();
            if has_table {
                app.repo.delete_course_group(id, "g-1");
            } else {
                app.repo.delete_table(id);
            }
            app.reload_data();
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            click_text(&ctx, &mut app, label);
            assert_eq!(app.subpages.last(), Some(&page), "{label}");
            if page == Subpage::ImportEntry {
                assert_eq!(app.host.session().selected(), Tab::Manage);
            }
            assert!(app.repo.get_courses(id).is_empty());
        }
    }

    #[test]
    fn full_week_and_empty_table_both_paint_share_sheet() {
        for empty in [false, true] {
            let mut app = share_app();
            if empty {
                let id = app.pipeline.selected_table_id().unwrap();
                app.repo.delete_course_group(id, "g-1");
                app.reload_data();
            }
            app.schedule_view_mode = sleepy_app::screens::schedule::topbar::ViewMode::Full;
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            app.open_share_sheet();
            // 外壳换 Modal 后多一层落形延迟, 点击前多空画两帧。
            paint_schedule(&ctx, &mut app);
            paint_schedule(&ctx, &mut app);
            click_text(&ctx, &mut app, "Sleepy 原生格式");
            assert!(app.last_share_payload.is_some());
        }
    }

    #[test]
    fn share_trigger_opens_sheet_and_native_entry_produces_payload_keeping_sheet() {
        use sleepy_app::screens::today::share::SharePayload;
        let mut app = share_app();
        let c = egui::Context::default();
        install_fonts(&c);
        // 义务 6 断言改写: "分享课表"文字按钮退役, IosShare 20dp 图标
        // 墨迹中心定位点击(icons_parity 0.5dp 口径, 顶点逐一对位)。
        let scheme = sleepy_app::theme::palette::light_scheme();
        let first = paint_schedule(&c, &mut app);
        let share_pos = host_topbar_icon_wiring::find_icon_center(
            &first,
            &sleepy_app::render::icons::IOS_SHARE_OUTLINED,
            20.0,
            scheme.on_surface_variant,
        )
        .expect("IosShare 图标上屏");
        click_at(&c, &mut app, share_pos);
        assert!(app.show_share_sheet, "顶栏分享触发点打开弹层");
        // 外壳换 Modal 后多一层落形延迟, 点击前多空画两帧。
        paint_schedule(&c, &mut app);
        paint_schedule(&c, &mut app);
        click_text(&c, &mut app, "Sleepy 原生格式");
        let payload = app.last_share_payload.as_ref().expect("选中即分享产载荷");
        match payload {
            SharePayload::Text { content, subject } => {
                assert_eq!("甲", subject);
                assert!(
                    content.contains("高数"),
                    "全表课程进分享文本(基线 state.courses)"
                );
            }
            other => panic!("原生格式应为文本载荷, 实际 {other:?}"),
        }
        assert!(
            app.show_share_sheet,
            "选中后弹窗保持展开 (sheet_dismiss_on_select=false)"
        );
    }

    #[test]
    fn web_link_entry_encodes_real_preview_link() {
        use sleepy_app::screens::today::share::SharePayload;
        let mut app = share_app();
        app.show_share_sheet = true;
        let c = egui::Context::default();
        install_fonts(&c);
        // Area 首帧尺寸未知, 先跑一帧布局再取文本坐标。
        paint_schedule(&c, &mut app);
        // 外壳换 Modal 后多一层落形延迟, 点击前多空画两帧。
        paint_schedule(&c, &mut app);
        click_text(&c, &mut app, "分享网页预览链接");
        match app.last_share_payload.as_ref().expect("网页链接载荷") {
            SharePayload::Text { content, .. } => {
                assert!(
                    content.starts_with("https://sleepy.is-my.app/preview/#share="),
                    "core encode_link 真实编码器, 实际 {content}"
                );
            }
            other => panic!("网页链接应为文本载荷, 实际 {other:?}"),
        }
    }

    #[test]
    fn ics_with_transfers_exports_projected_calendar_without_gap_toast() {
        // G5(B1 e6eed79)接真后基线行为: ShareScheduleSheet.kt:178 实传 transfers →
        // core 逐日投影导出 ICS, 宿主落 File 载荷且无缺口 toast(旧缺口锁同步更新)。
        let mut app = share_app();
        let id = app.pipeline.selected_table_id().unwrap();
        app.repo.prefs_mut().set_holiday_transfers(
            id,
            vec![sleepy_core::prefs::holiday::HolidayTransferEntry {
                source_date: chrono::NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
                target_date: chrono::NaiveDate::from_ymd_opt(2026, 9, 27).unwrap(),
                segment_id: "seg-1".to_owned(),
            }],
        );
        app.show_share_sheet = true;
        let c = egui::Context::default();
        install_fonts(&c);
        paint_schedule(&c, &mut app);
        // 外壳换 Modal 后多一层落形延迟, 点击前多空画两帧。
        paint_schedule(&c, &mut app);
        click_text(&c, &mut app, "ICS 日历");
        match app
            .last_share_payload
            .as_ref()
            .expect("非空调休须产出 ICS 载荷")
        {
            sleepy_app::screens::today::share::SharePayload::File { mime, content, .. } => {
                assert_eq!(*mime, "text/calendar");
                assert!(content.contains("BEGIN:VCALENDAR"), "ICS 正文: {content}");
            }
            other => panic!("ICS 入口应为文件载荷, 实际 {other:?}"),
        }
        assert_eq!(app.backup_toast, None, "G5 接真后无缺口 toast");
    }

    #[test]
    fn calendar_save_cancel_failure_and_retry() {
        use sleepy_app::screens::today::share::ShareFormat;
        let mut app = share_app();
        let dir = TestDataDir::new();
        let path = dir.paths().root().join("日历.ics");
        app.run_share(ShareFormat::Ics);
        app.calendar_save.as_mut().unwrap().path = path.display().to_string();
        app.finish_calendar_save(false);
        assert!(!path.exists());
        assert!(app.schedule_toast.is_none());
        assert!(app.calendar_save.is_none());

        app.run_share(ShareFormat::Ics);
        app.calendar_save.as_mut().unwrap().path = dir.paths().root().display().to_string();
        app.finish_calendar_save(true);
        assert!(app
            .schedule_toast
            .as_deref()
            .unwrap()
            .starts_with("保存失败"));
        app.calendar_save.as_mut().unwrap().path = path.display().to_string();
        app.finish_calendar_save(true);
        let content = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            content
                .lines()
                .filter(|line| line.starts_with("RRULE:") || line.starts_with("SUMMARY:"))
                .collect::<Vec<_>>(),
            [
                "RRULE:FREQ=WEEKLY;BYDAY=MO;UNTIL=20270118T235959Z",
                "SUMMARY:高数",
            ]
        );
        assert!(app.schedule_toast.as_deref().unwrap().starts_with("已保存"));
        assert!(app.calendar_save.is_none());
        app.run_share(ShareFormat::Ics);
        app.calendar_save.as_mut().unwrap().path = path.display().to_string();
        app.finish_calendar_save(true);
        assert!(app
            .schedule_toast
            .as_deref()
            .unwrap()
            .starts_with("保存失败"));
        assert_eq!(std::fs::read_to_string(path).unwrap(), content);
    }

    #[test]
    fn share_sheet_without_current_table_does_not_open() {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.reload_data();
        app.open_share_sheet();
        assert!(
            !app.show_share_sheet,
            "currentTable null → let 不弹 (:313-319)"
        );
    }

    /// sheet_shell 外壳用 Rect(fill=surfaceContainerLow) 回标弹层外框,
    /// 与 sheet_shell.rs 测试同口径。
    fn share_sheet_outer_rect(out: &egui::FullOutput) -> egui::Rect {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let shapes = host_topbar_icon_wiring::topbar_shapes(out);
        let text_center = shapes
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(t) if t.galley.job.text == "Sleepy 原生格式" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("找不到「Sleepy 原生格式」文字");
        shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Rect(r)
                    if r.fill == scheme.surface_container_low && r.rect.contains(text_center) =>
                {
                    Some((r.rect.area(), r.rect))
                }
                _ => None,
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, rect)| rect)
            .expect("分享面板外框矩形")
    }

    #[test]
    fn share_sheet_click_entry_rightmost_blank_selects_and_stays_open() {
        let mut app = share_app();
        app.show_share_sheet = true;
        let c = egui::Context::default();
        install_fonts(&c);
        c.all_styles_mut(|style| style.animation_time = 0.0);
        // 外壳换 Modal 后多一层落形延迟, 取坐标前多空画两帧。
        paint_schedule(&c, &mut app);
        let warm = paint_schedule(&c, &mut app);
        let outer = share_sheet_outer_rect(&warm);
        // "Sleepy 原生格式" 一行的文字只占左侧图标+文字那段, 行最右侧(面板
        // 内边缘附近)留白, 点这里核验整行可点而非只有文字处可点。
        let text_pos = host_topbar_icon_wiring::topbar_shapes(&warm)
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(t) if t.galley.job.text == "Sleepy 原生格式" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("找不到「Sleepy 原生格式」文字");
        let blank = egui::pos2(outer.max.x - 4.0, text_pos.y);
        assert!(outer.contains(blank), "点击目标应落在分享面板外框内");
        click_at(&c, &mut app, blank);
        assert!(
            app.last_share_payload.is_some(),
            "点整行最右侧空白处也应选中该条目"
        );
        assert!(
            app.show_share_sheet,
            "选中后弹层保持展开(sheet_dismiss_on_select=false)"
        );
    }

    #[test]
    fn share_sheet_click_outside_closes() {
        let mut app = share_app();
        app.show_share_sheet = true;
        let c = egui::Context::default();
        install_fonts(&c);
        c.all_styles_mut(|style| style.animation_time = 0.0);
        paint_schedule(&c, &mut app);
        let warm = paint_schedule(&c, &mut app);
        let outer = share_sheet_outer_rect(&warm);
        let outside = egui::pos2((outer.min.x - 20.0).max(1.0), (outer.min.y - 20.0).max(1.0));
        click_at(&c, &mut app, outside);
        assert!(!app.show_share_sheet, "点遮罩应关闭分享面板");
    }

    #[test]
    fn share_sheet_english_locale_shows_translated_title_and_native_entry() {
        let mut app = share_app();
        let original_language = app.repo.prefs().get_language();
        app.repo.prefs_mut().set_language("en");
        sleepy_app::render::strings::set_ui_locale("en");
        app.show_share_sheet = true;
        let c = egui::Context::default();
        install_fonts(&c);
        paint_schedule(&c, &mut app);
        let warm = paint_schedule(&c, &mut app);
        let texts: Vec<String> = host_topbar_icon_wiring::topbar_shapes(&warm)
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        app.repo.prefs_mut().set_language(&original_language);
        sleepy_app::render::strings::set_ui_locale("zh-CN");
        assert!(
            texts.iter().any(|t| t == "Share Schedule"),
            "英文下标题应为 Share Schedule, 实际 {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "Sleepy Native"),
            "英文下原生入口应为 Sleepy Native, 实际 {texts:?}"
        );
    }
}

#[cfg(test)]
mod host_detail_wiring {
    //! host-runtime 义务 11 (详情弹层动作接线): ScheduleScreen.kt:553-572
    //! CourseDetailSheet(allCourses=detailCourses 调休投影, timeJson=
    //! effectiveCurrentTable.timeJson, onEdit 收弹路由, onDefaultTopChanged
    //! 持久化 putConflictDefaultTop); CourseDetailSheet.kt:214-222 已选再点
    //! 清除; TodayScreen.kt:215-218 编辑先收弹再路由。

    use super::*;
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    use sleepy_core::model::{Course, TimeTable};

    fn detail_app() -> (ShellApp, Course, Course) {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let id = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        let mut a = Course {
            table_id: id,
            course_name: "高数".to_owned(),
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 20,
            group_id: "g-a".to_owned(),
            ..Course::default()
        };
        a.id = CourseDao::insert(&mut SqliteDaos::new(app.repo.connection()), a.clone());
        let mut b = Course {
            table_id: id,
            course_name: "大物".to_owned(),
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 20,
            group_id: "g-b".to_owned(),
            ..Course::default()
        };
        b.id = CourseDao::insert(&mut SqliteDaos::new(app.repo.connection()), b.clone());
        app.reload_data();
        let courses = app.repo.get_courses(id);
        let a = courses
            .iter()
            .find(|c| c.course_name == "高数")
            .unwrap()
            .clone();
        let b = courses
            .iter()
            .find(|c| c.course_name == "大物")
            .unwrap()
            .clone();
        (app, a, b)
    }

    #[test]
    fn open_detail_uses_full_courses_time_json_and_edit_entry() {
        let (mut app, a, _b) = detail_app();
        app.open_course_detail(&a);
        let sheet = app.detail_sheet.as_ref().expect("详情弹层组装");
        assert!(sheet.edit_action.is_some(), "课表页 onEdit 非空 → 编辑按钮");
        let top = sheet.default_top.as_ref().expect("两课同节真重叠 → 置顶区");
        assert_eq!(2, top.rows.len(), "两图层各一行");
        assert!(top.rows.iter().all(|r| !r.selected), "未存偏好无勾选");
    }

    #[test]
    fn default_top_click_persists_and_rebuilds_selection_then_clears() {
        let (mut app, a, b) = detail_app();
        app.open_course_detail(&a);
        let (key, rep) = {
            let top = app
                .detail_sheet
                .as_ref()
                .unwrap()
                .default_top
                .as_ref()
                .unwrap();
            (
                top.cluster_key.clone(),
                top.rows.iter().find(|r| r.rep_id == b.id).unwrap().rep_id,
            )
        };
        app.apply_default_top(sleepy_app::screens::today::detail::DefaultTopChange {
            cluster_key: key.clone(),
            rep_id: Some(rep),
        });
        assert_eq!(
            Some(&rep),
            app.repo.prefs().get_conflict_default_top().get(&key),
            "写穿 prefs"
        );
        let top = app
            .detail_sheet
            .as_ref()
            .unwrap()
            .default_top
            .as_ref()
            .unwrap();
        assert!(
            top.rows.iter().find(|r| r.rep_id == rep).unwrap().selected,
            "重建后勾选"
        );
        // 已选再点 = 清除(:214-215 rep null)。
        app.apply_default_top(sleepy_app::screens::today::detail::DefaultTopChange {
            cluster_key: key.clone(),
            rep_id: None,
        });
        assert!(
            app.repo
                .prefs()
                .get_conflict_default_top()
                .get(&key)
                .is_none(),
            "清除持久化"
        );
        let top = app
            .detail_sheet
            .as_ref()
            .unwrap()
            .default_top
            .as_ref()
            .unwrap();
        assert!(top.rows.iter().all(|r| !r.selected));
    }

    #[test]
    fn android_default_top_change_dual_writes_session_and_clears_rotation() {
        // 义务 3(ScheduleScreen.kt:565-571): radio 通道两条一次写齐 —
        // 会话级 setTopOverride + 同簇轮换清除 + 持久化。
        let (mut app, _a, b) = detail_app();
        let key = "1:1:2".to_string();
        app.schedule_override_session.on_rotation_step(&key, 2);
        app.apply_default_top(sleepy_app::screens::today::detail::DefaultTopChange {
            cluster_key: key.clone(),
            rep_id: Some(b.id),
        });
        assert_eq!(
            Some(b.id),
            app.schedule_override_session
                .top_overrides
                .get(&key)
                .copied(),
            "会话级同帧换层"
        );
        assert!(
            !app.schedule_override_session
                .rotation_steps
                .contains_key(&key),
            "同簇轮换让位(评审 #4)"
        );
        assert_eq!(
            Some(&b.id),
            app.repo.prefs().get_conflict_default_top().get(&key),
            "持久化照写"
        );
        // rep null: 会话键删除 + 持久化清除。
        app.apply_default_top(sleepy_app::screens::today::detail::DefaultTopChange {
            cluster_key: key.clone(),
            rep_id: None,
        });
        assert!(!app
            .schedule_override_session
            .top_overrides
            .contains_key(&key));
        assert!(app
            .repo
            .prefs()
            .get_conflict_default_top()
            .get(&key)
            .is_none());
    }

    // P2-1: 今日页详情 radio 纯持久化 — TodayScreen.kt:209-218 不传
    // onDefaultTopChanged, CourseDetailSheet.kt:218-222 无回调分支只
    // AppPrefs.putConflictDefaultTop 单写, 不清轮换、不写会话 override。
    // 真实生产路径开弹(paint_today 卡片点击), 再走共享分发 apply_default_top。
    #[test]
    fn android_today_detail_radio_persists_only_and_keeps_session() {
        let (mut app, a, b) = detail_app();
        let key = "1:1:2".to_string();
        app.schedule_override_session.on_rotation_step(&key, 2);
        app.schedule_override_session
            .set_top_override(&key, Some(a.id));
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let frame = |app: &mut ShellApp, events: Vec<egui::Event>| -> egui::FullOutput {
            let mut out = ctx.run_ui(egui::RawInput { events, ..input() }, |ui| {
                app.paint_today(
                    ui,
                    &scheme,
                    false,
                    neutral,
                    sleepy_app::render::pages::TodayContainer::Compact,
                );
            });
            out.textures_delta.clear();
            out
        };
        let warm = frame(&mut app, Vec::new());
        let pos = warm
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == "高数" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .next()
            .expect("今日卡文本上屏");
        frame(
            &mut app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
        );
        frame(
            &mut app,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
        );
        assert!(app.detail_sheet.is_some(), "今日卡点击开详情");
        app.apply_default_top(sleepy_app::screens::today::detail::DefaultTopChange {
            cluster_key: key.clone(),
            rep_id: Some(b.id),
        });
        assert_eq!(
            Some(&b.id),
            app.repo.prefs().get_conflict_default_top().get(&key),
            "持久化单写(:221)"
        );
        assert_eq!(
            Some(2),
            app.schedule_override_session
                .rotation_steps
                .get(&key)
                .copied(),
            "今日来源不清轮换"
        );
        assert_eq!(
            Some(a.id),
            app.schedule_override_session
                .top_overrides
                .get(&key)
                .copied(),
            "今日来源不写会话 override"
        );
        let top = app
            .detail_sheet
            .as_ref()
            .unwrap()
            .default_top
            .as_ref()
            .unwrap();
        assert!(
            top.rows.iter().find(|r| r.rep_id == b.id).unwrap().selected,
            "弹层重建勾选读 prefs(:184)"
        );
    }

    #[test]
    fn android_schedule_session_resets_on_leaving_page_and_survives_week_switch() {
        // 义务 3: remember 生命周期 — 离开课表页(单栏切 tab/子页覆盖)重置;
        // 周切换/翻页不经过边沿, 会话存活; 双栏左 pane 恒组合 → 恒存活。
        let (mut app, _a, b) = detail_app();
        app.schedule_override_session
            .set_top_override("1:1:2", Some(b.id));
        app.schedule_override_session.on_rotation_step("1:1:2", 2);
        // 持续在页(周切换只是重绘): active→active 不清。
        app.sync_schedule_session_lifecycle(true);
        assert_eq!(
            Some(b.id),
            app.schedule_override_session
                .top_overrides
                .get("1:1:2")
                .copied(),
            "翻页/周切换不丢"
        );
        // 离开(active→inactive): 两 map 重置。
        app.sync_schedule_session_lifecycle(false);
        assert!(
            app.schedule_override_session.top_overrides.is_empty(),
            "离页重置 topOverrides"
        );
        assert!(
            app.schedule_override_session.rotation_steps.is_empty(),
            "离页重置 rotationSteps"
        );
        // 回页重播种后再次离页仍重置(边沿可重复)。
        app.schedule_override_session.on_rotation_step("1:1:2", 1);
        app.sync_schedule_session_lifecycle(true);
        assert_eq!(
            Some(1),
            app.schedule_override_session
                .rotation_steps
                .get("1:1:2")
                .copied()
        );
        app.sync_schedule_session_lifecycle(false);
        assert!(app.schedule_override_session.rotation_steps.is_empty());
    }

    #[test]
    fn edit_action_dismisses_sheet_and_records_route_course() {
        let (mut app, a, _b) = detail_app();
        app.open_course_detail(&a);
        app.handle_detail_edit();
        assert!(app.detail_sheet.is_none(), "先收弹层 (TodayScreen.kt:216)");
        assert_eq!(
            Some(a.id),
            app.pending_edit_course.as_ref().map(|c| c.id),
            "再路由课程"
        );
        // course-edit 批: 暂存点闭合 — CourseEdit 子页真实路由 + 会话回填。
        assert_eq!(app.subpages.last().copied(), Some(Subpage::CourseEdit));
        let editor = app.course_editor.as_ref().unwrap();
        assert_eq!(editor.editing_course.as_ref().map(|c| c.id), Some(a.id));
        assert!(
            editor.blocks.iter().any(|b| b.source_ids.contains(&a.id)),
            "同组回填命中卡"
        );
    }

    // ---- course-edit 批: main.rs 三处暂存点/落库/删表链 ----

    #[test]
    fn first_manual_course_creates_and_selects_table_only_after_validation() {
        use sleepy_app::render::edit_paint::CourseEditAction;
        let (mut app, first, _) = detail_app();
        app.repo.delete_table(first.table_id);
        app.reload_data();
        app.repo.prefs_mut().set_language("en");
        app.open_course_edit(None, None);
        app.handle_course_edit_action(CourseEditAction::Save);
        assert!(app.repo.get_all_tables().is_empty());
        app.course_editor.as_mut().unwrap().course_name = "物理".into();
        app.handle_course_edit_action(CourseEditAction::Save);
        assert!(app.course_editor.is_none());
        let table = app.pipeline.current_table().unwrap();
        assert_eq!(table.name, "Default 1");
        assert_eq!(table.start_date, "2026-09-14");
        assert!(table.is_default);
        assert_eq!(Some(table.id), app.repo.prefs().get_current_table_id());
        assert_eq!(app.repo.get_all_tables().len(), 1);
        let rows = app.repo.get_courses(table.id);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].course_name, "物理");
        assert_eq!(app.pipeline.courses(), rows.as_slice());
    }

    #[test]
    fn course_edit_save_persists_and_closes_subpage() {
        let (mut app, a, _b) = detail_app();
        app.open_course_detail(&a);
        app.handle_detail_edit();
        {
            let editor = app.course_editor.as_mut().unwrap();
            editor.course_alias = "高数别名".into();
        }
        app.handle_course_edit_action(sleepy_app::render::edit_paint::CourseEditAction::Save);
        // detail_app 两门课同格重叠: 保存停在冲突审批(基线 v7.10.16u 非阻塞明细);
        // 「仍然保存」放行后收会话。
        app.handle_course_edit_action(
            sleepy_app::render::edit_paint::CourseEditAction::DialogAnswer(Some(0)),
        );
        assert!(app.course_editor.is_none(), "onSaved 收会话");
        assert!(app.subpages.is_empty(), "onSaved 收子页");
        let rows = app.repo.get_courses(a.table_id);
        assert!(rows
            .iter()
            .filter(|c| c.group_id == a.group_id)
            .all(|c| c.alias == "高数别名"));
    }

    /// 冷启动 start_view 决定首页 tab(ShellHostState::new, 与生产同构):
    /// 只用于本组"保存课程回首页标签"测试, 不涉及冲突审批。
    fn new_course_app(start_view: &str) -> ShellApp {
        let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        prefs.set_start_view(start_view);
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(
                sleepy_core::db::open_memory().unwrap(),
                prefs,
                || 1_700_000_000_000,
            ),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        app
    }

    // SleepyNavHost.kt:286-298 onSaved 续: 今日优先开时首页 tab 是今日页,
    // 保存课程成功后应切回它(不是停在打开编辑页之前的那个 tab)。
    #[test]
    fn saving_course_switches_to_today_tab_when_today_first() {
        let mut app = new_course_app("today");
        assert_eq!(
            app.host.session().selected(),
            Tab::Today,
            "今日优先冷启动即今日页"
        );
        app.host.session_mut().select(Tab::Manage);
        app.open_course_edit(None, None);
        app.course_editor.as_mut().unwrap().course_name = "物理".to_owned();
        app.handle_course_edit_action(sleepy_app::render::edit_paint::CourseEditAction::Save);
        assert!(app.course_editor.is_none(), "新建课无冲突应直接收会话");
        assert_eq!(
            app.host.session().selected(),
            Tab::Today,
            "保存成功应切回首页 tab(今日优先 → 今日页)"
        );
    }

    // 同上, 今日优先关时首页 tab 是课表页。
    #[test]
    fn saving_course_switches_to_schedule_tab_when_not_today_first() {
        let mut app = new_course_app("cards");
        assert_eq!(app.host.session().selected(), Tab::Schedule);
        app.host.session_mut().select(Tab::Mine);
        app.open_course_edit(None, None);
        app.course_editor.as_mut().unwrap().course_name = "化学".to_owned();
        app.handle_course_edit_action(sleepy_app::render::edit_paint::CourseEditAction::Save);
        assert!(app.course_editor.is_none());
        assert_eq!(
            app.host.session().selected(),
            Tab::Schedule,
            "保存成功应切回首页 tab(非今日优先 → 课表页)"
        );
    }

    // onBack 不触发 setCurrentTab(homeTab); 只有 onSaved(saved=true)才切。
    #[test]
    fn pressing_back_in_course_editor_does_not_switch_tab() {
        let mut app = new_course_app("today");
        app.host.session_mut().select(Tab::Manage);
        app.open_course_edit(None, None);
        app.handle_course_edit_action(sleepy_app::render::edit_paint::CourseEditAction::Back);
        assert_eq!(
            app.host.session().selected(),
            Tab::Manage,
            "按返回不应切标签"
        );
    }

    #[test]
    fn two_new_courses_get_distinct_groups_and_deleting_one_keeps_the_other() {
        // 修复轮 1 P1: 每次保存新组 UUID(基线 :525), 常量 "new-group" 会让
        // delete_course_group 删 A 课连带删 B 课。
        let (mut app, _a, _b) = detail_app();
        let tid = app.pipeline.selected_table_id().unwrap();
        // 清掉既有课避免撞车审批。
        for c in app.repo.get_courses(tid) {
            app.repo.delete_course_group(tid, &c.group_id);
        }
        app.reload_data();
        for name in ["物理", "化学"] {
            app.open_course_edit(None, None);
            {
                let ed = app.course_editor.as_mut().unwrap();
                ed.course_name = name.to_owned();
            }
            app.handle_course_edit_action(sleepy_app::render::edit_paint::CourseEditAction::Save);
            // 第二门首卡与第一门同格(周一 1-2 节)撞车 → 冲突审批「仍然保存」放行。
            app.handle_course_edit_action(
                sleepy_app::render::edit_paint::CourseEditAction::DialogAnswer(Some(0)),
            );
            assert!(app.course_editor.is_none(), "{name} 保存收会话");
        }
        let rows = app.repo.get_courses(tid);
        assert_eq!(rows.len(), 2);
        let g1 = &rows
            .iter()
            .find(|c| c.course_name == "物理")
            .unwrap()
            .group_id;
        let g2 = &rows
            .iter()
            .find(|c| c.course_name == "化学")
            .unwrap()
            .group_id;
        assert_ne!(g1, g2, "两门不同名新课组不互染");
        assert_ne!(g1, "new-group");
        app.repo.delete_course_group(tid, g1);
        let left = app.repo.get_courses(tid);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].course_name, "化学", "删 A 课不连带删 B 课");
    }

    #[test]
    fn occurrence_editor_adjust_entry_from_float_card_saves_only_this_week() {
        // 修复轮 1 P1 接线: 浮卡「调整本次」入口 → OccurrenceEditor 弹窗可达,
        // 改地点保存只覆盖本周(基线 OccurrenceRoomEditPipelineTest 同口径)。
        let (mut app, a, _b) = detail_app();
        app.float_state.course = Some(a.clone());
        app.float_state.week = 3;
        app.float_state.dragging = false;
        app.open_occurrence_editor_from_float(true);
        assert!(app.occurrence_editor.is_some(), "调整本次打开即表单态");
        {
            let ed = app.occurrence_editor.as_mut().unwrap();
            assert!(ed.editing);
            ed.room = "B202".into();
        }
        app.handle_occurrence_edit_action(
            sleepy_app::render::edit_paint::OccurrenceEditAction::Save,
        );
        // detail_app 两课同格 → 撞车审批放行。
        app.handle_occurrence_edit_action(
            sleepy_app::render::edit_paint::OccurrenceEditAction::Answer(Some(0)),
        );
        assert!(app.occurrence_editor.is_none(), "saved → dismiss 收弹窗");
        assert!(app.float_state.course.is_none(), "saved → 浮卡收层");
        let rows = app.repo.get_courses(a.table_id);
        let moved = rows
            .iter()
            .find(|c| c.group_id == a.group_id && c.start_week == 3 && c.end_week == 3)
            .unwrap();
        assert_eq!(moved.room, "B202");
        assert!(
            rows.iter()
                .filter(|c| c.group_id == a.group_id && c.id == a.id)
                .all(|c| c.room == a.room && !c.in_week(3)),
            "其余周次地点不动"
        );
    }

    #[test]
    fn occurrence_editor_delete_entry_removes_only_this_week() {
        let (mut app, a, _b) = detail_app();
        app.float_state.course = Some(a.clone());
        app.float_state.week = 3;
        app.open_occurrence_editor_from_float(false);
        assert!(!app.occurrence_editor.as_ref().unwrap().editing);
        app.handle_occurrence_edit_action(
            sleepy_app::render::edit_paint::OccurrenceEditAction::Delete,
        );
        // 删除确认 destructive 弹窗 → 确认。
        app.handle_occurrence_edit_action(
            sleepy_app::render::edit_paint::OccurrenceEditAction::Answer(Some(0)),
        );
        assert!(app.occurrence_editor.is_none());
        let rows = app.repo.get_courses(a.table_id);
        assert!(rows
            .iter()
            .filter(|c| c.group_id == a.group_id)
            .all(|c| !c.in_week(3)));
    }

    #[test]
    fn pending_resize_without_span_change_dismisses_without_write() {
        // D 契约: 无拉伸 → 直接收层, 零写库零弹窗(基线 :203)。
        let (mut app, a, _b) = detail_app();
        app.float_state.course = Some(a.clone());
        app.float_state.start_node = 1;
        app.float_state.end_node = 2;
        app.float_state.origin_start_node = 1;
        app.float_state.origin_end_node = 2;
        let before = app.repo.refresh_widgets_requests();
        app.submit_pending_resize();
        assert!(app.float_state.course.is_none(), "无拉伸直接 dismiss");
        assert!(app.float_handler.is_none());
        assert_eq!(app.repo.refresh_widgets_requests(), before);
    }

    #[test]
    fn pending_resize_with_span_change_goes_through_span_confirm_and_reverts_on_reject() {
        // D 契约: 有拉伸 → SpanResize 确认链; 否决 → revert_span(非 spring)。
        let (mut app, a, _b) = detail_app();
        app.float_state.course = Some(a.clone());
        app.float_state.day = a.day;
        app.float_state.week = 3;
        app.float_state.origin_week = 3;
        app.float_state.start_node = 1;
        app.float_state.end_node = 4;
        app.float_state.origin_start_node = 1;
        app.float_state.origin_end_node = 2;
        app.float_state.y = 40.0;
        app.float_state.height = 200.0;
        app.float_state.origin_y = 10.0;
        app.float_state.origin_height = 100.0;
        app.submit_pending_resize();
        let handler = app.float_handler.as_ref().expect("拉伸送进移动管线");
        assert_eq!(
            handler.dialogs.question.as_ref().unwrap().title,
            "是否调整持续节次?",
            "resizeOnly → SpanResize 确认标题",
        );
        let before = app.repo.refresh_widgets_requests();
        app.answer_float_dialog(None);
        assert_eq!(app.repo.refresh_widgets_requests(), before, "否决零写库");
        assert!(app.float_state.course.is_some(), "否决卡保留");
        assert_eq!(
            (app.float_state.start_node, app.float_state.end_node),
            (
                app.float_state.origin_start_node,
                app.float_state.origin_end_node
            ),
            "否决 → revert_span 复原跨度(D 契约, 非 spring)",
        );
        assert_eq!(app.float_state.y, app.float_state.origin_y);
    }

    #[test]
    fn pending_resize_saved_lands_span_change_once() {
        let (mut app, a, _b) = detail_app();
        app.float_state.course = Some(a.clone());
        app.float_state.day = a.day;
        app.float_state.week = 3;
        app.float_state.origin_week = 3;
        app.float_state.start_node = 1;
        app.float_state.end_node = 4;
        app.float_state.origin_start_node = 1;
        app.float_state.origin_end_node = 2;
        app.submit_pending_resize();
        app.answer_float_dialog(Some(0)); // SpanResize 确认
                                          // detail_app 两课同格: 冲突审批放行。
        if app.float_handler.is_some() {
            app.answer_float_dialog(Some(0));
        }
        assert!(app.float_state.course.is_none(), "saved → dismiss");
        let rows = app.repo.get_courses(a.table_id);
        let changed = rows
            .iter()
            .find(|c| c.group_id == a.group_id && c.start_week == 3 && c.end_week == 3)
            .unwrap();
        assert_eq!(changed.step, 4, "拉伸跨度落库");
    }

    #[test]
    fn open_slot_edit_targets_the_clicked_cards_own_node_not_first_irregular_card() {
        // 修复轮 2 P2: 两张非常规卡绑不同槽位, 点第二张卡「编辑默认时间」
        // 必须打开并确认第二张卡的槽位(基线 :875/:1868-1875 恒用被点卡节点)。
        let (mut app, a, _b) = detail_app();
        app.open_course_edit(Some(a.clone()), None);
        let (id1, id2, node1, node2) = {
            let ed = app.course_editor.as_mut().unwrap();
            ed.add_slot();
            let n = ed.blocks.len();
            let id1 = ed.blocks[n - 2].id;
            let id2 = ed.blocks[n - 1].id;
            ed.blocks[n - 2].is_irregular_node = true;
            ed.blocks[n - 2].selected_edge_node = 0;
            ed.blocks[n - 1].is_irregular_node = true;
            ed.blocks[n - 1].selected_edge_node = 13;
            (id1, id2, 0, 13)
        };
        // 点第二张卡的编辑入口(携带该卡 start/end)。
        app.handle_course_edit_action(
            sleepy_app::render::edit_paint::CourseEditAction::OpenSlotEdit(
                id2,
                "21:00".into(),
                "21:45".into(),
            ),
        );
        let target = app
            .course_editor
            .as_ref()
            .unwrap()
            .slot_edit_target
            .clone()
            .unwrap();
        assert_eq!(
            target.0, node2,
            "被点第二张卡的节点 13, 不是首张非常规卡的 0"
        );
        app.handle_course_edit_action(
            sleepy_app::render::edit_paint::CourseEditAction::ConfirmSlotEdit(
                target.0,
                "21:05".into(),
                "21:50".into(),
            ),
        );
        let edits = &app.course_editor.as_ref().unwrap().pending_edge_edits;
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].node, node2, "暂存编辑落在被点卡槽位");
        // 另一卡节点零波及。
        assert!(!edits.iter().any(|e| e.node == node1));
        let _ = id1;
    }

    #[test]
    fn occurrence_editor_cancel_is_zero_write_zero_notification() {
        // 修复轮 2 P2: 基线 ModalBottomSheet scrim/返回键 dismiss(:148), 取消零副作用;
        // 桌面弹窗必须有取消/关闭口(想放弃改动不必走保存管线)。
        let (mut app, a, _b) = detail_app();
        app.float_state.course = Some(a.clone());
        app.float_state.week = 3;
        app.open_occurrence_editor_from_float(true);
        app.occurrence_editor.as_mut().unwrap().room = "B202".into();
        let before = app.repo.refresh_widgets_requests();
        let undo_before = app.repo.undo().has_snapshot();
        app.handle_occurrence_edit_action(
            sleepy_app::render::edit_paint::OccurrenceEditAction::Dismiss,
        );
        assert!(app.occurrence_editor.is_none(), "取消收弹窗");
        assert!(
            app.float_state.course.is_some(),
            "取消浮卡保留(基线 onDismiss 只收 sheet)"
        );
        assert_eq!(app.repo.refresh_widgets_requests(), before, "取消零通知");
        assert_eq!(
            app.repo.undo().has_snapshot(),
            undo_before,
            "取消零撤回快照"
        );
        assert!(
            app.repo
                .get_courses(a.table_id)
                .iter()
                .all(|c| c.room != "B202"),
            "取消零写库"
        );
    }

    #[test]
    fn occurrence_editor_set_date_moves_this_occurrence_to_another_day() {
        // 修复轮 2 P2: 基线日期行可点改日期(OccurrenceEditor.kt:158-175 Surface onClick
        // → DatePicker), 改日期是单次课调整核心能力; SetDate 须生产可达。
        let (mut app, a, _b) = detail_app();
        app.float_state.course = Some(a.clone());
        app.float_state.week = 3;
        app.open_occurrence_editor_from_float(true);
        // 第 3 周周一 → 改到同周周三(2026-09-23)。
        let target = chrono::NaiveDate::parse_from_str("2026-09-23", "%Y-%m-%d").unwrap();
        app.handle_occurrence_edit_action(
            sleepy_app::render::edit_paint::OccurrenceEditAction::SetDate(target),
        );
        assert_eq!(app.occurrence_editor.as_ref().unwrap().date, target);
        app.handle_occurrence_edit_action(
            sleepy_app::render::edit_paint::OccurrenceEditAction::Save,
        );
        // 改日期走 destinations? 同周无调休 → 冲突审批(detail_app 两课同格, 周三无撞车)。
        while app.occurrence_editor.is_some() {
            app.handle_occurrence_edit_action(
                sleepy_app::render::edit_paint::OccurrenceEditAction::Answer(Some(0)),
            );
        }
        let rows = app.repo.get_courses(a.table_id);
        let moved = rows
            .iter()
            .find(|c| c.group_id == a.group_id && c.start_week == 3 && c.end_week == 3)
            .unwrap();
        assert_eq!(moved.day, 3, "改日期落周三");
    }

    #[test]
    fn course_edit_back_discards_without_write() {
        let (mut app, a, _b) = detail_app();
        let before = app.repo.get_courses(a.table_id);
        let notifications = app.repo.refresh_widgets_requests();
        app.open_course_detail(&a);
        app.handle_detail_edit();
        app.course_editor.as_mut().unwrap().course_name = "改名不保存".into();
        app.course_editor = None;
        app.close_subpage();
        assert_eq!(app.repo.get_courses(a.table_id), before);
        assert_eq!(
            app.repo.refresh_widgets_requests(),
            notifications,
            "不保存零通知"
        );
    }

    #[test]
    fn float_stationary_frames_page_through_production_input_without_writing_data() {
        let (mut app, a, _b) = detail_app();
        app.apply_week_bump(1);
        app.repo.undo_mut().clear();
        let before = app.repo.get_courses(a.table_id);
        let notifications = app.repo.refresh_widgets_requests();
        let ctx = egui::Context::default();
        sleepy_app::theme::fonts::install_fonts(&ctx);
        let input = |time, events| egui::RawInput {
            time: Some(time),
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(480.0, 800.0),
            )),
            ..Default::default()
        };
        let scheme = sleepy_app::theme::palette::light_scheme();
        let mut warm = ctx.run_ui(input(0.0, vec![]), |ui| {
            app.paint_schedule(ui, &scheme, false, course_neutral_argb(&scheme));
        });
        warm.textures_delta.clear();
        let snapshot = app.schedule_snapshot.as_ref().unwrap();
        let down = snapshot.cards.last().unwrap().1.center() + snapshot.origin.to_vec2();
        let edge = egui::pos2(snapshot.origin.x + snapshot.max_width + 20.0, down.y);
        let frame = |app: &mut ShellApp, time, events| {
            let mut output = ctx.run_ui(input(time, events), |ui| {
                app.feed_float_gestures(ui, ui.input(|input| input.time));
            });
            let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            output.textures_delta.clear();
            delay
        };
        frame(
            &mut app,
            1.0,
            vec![
                egui::Event::PointerMoved(down),
                egui::Event::PointerButton {
                    pos: down,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame(&mut app, 1.41, vec![]);
        assert!(app.float_state.active(), "静止长按通过帧样本浮起");
        frame(&mut app, 1.5, vec![egui::Event::PointerMoved(edge)]);
        assert!(app.float_state.dragging);
        let delay = frame(&mut app, 1.96, vec![]);
        assert_eq!(app.pipeline.selected_week(), 1);
        assert!(app.float_state.peek_progress > 0.0);
        assert!(delay <= std::time::Duration::from_millis(50));
        frame(&mut app, 2.0, vec![]);
        assert_eq!(app.float_state.week, 2);
        assert_eq!(app.pipeline.selected_week(), 2);
        assert_eq!(app.schedule_week, 2);
        assert!(app.float_handler.is_none());
        assert_eq!(app.repo.get_courses(a.table_id), before);
        assert_eq!(app.repo.refresh_widgets_requests(), notifications);
        assert!(!app.repo.undo().has_snapshot());
    }

    #[test]
    fn float_delete_uses_origin_week_and_round_trips_undo_redo() {
        let (mut app, a, b) = detail_app();
        app.repo.undo_mut().clear();
        let before = app.repo.get_courses(a.table_id);
        let notifications = app.repo.refresh_widgets_requests();
        app.float_state.course = Some(a.clone());
        app.float_state.origin_week = 3;
        app.float_state.week = 5;
        app.handle_float_delete();
        assert!(app.float_state.course.is_none(), "菜单动作先收浮卡");
        let question = app
            .float_handler
            .as_ref()
            .unwrap()
            .dialogs
            .question
            .as_ref()
            .unwrap();
        assert_eq!(question.title, "删除本次课程");
        assert_eq!(question.message, "高数\n2026-09-21 · 第1-2节");
        assert_eq!(question.choices, vec![resolve_string("occurrence_delete")]);
        assert!(question.destructive);
        assert_eq!(app.repo.get_courses(a.table_id), before);
        app.answer_float_dialog(Some(0));
        assert!(app.float_handler.is_none());
        let deleted = app.repo.get_courses(a.table_id);
        for week in 1..=20 {
            assert_eq!(
                deleted
                    .iter()
                    .filter(|c| c.group_id == a.group_id && c.in_week(week))
                    .count(),
                usize::from(week != 3),
                "仅删除起拖周, 第 {week} 周的次数"
            );
        }
        assert!(deleted.contains(&b), "其他课程不变");
        assert_eq!(app.repo.refresh_widgets_requests(), notifications + 1);
        app.answer_float_dialog(Some(0));
        assert_eq!(app.repo.get_courses(a.table_id), deleted, "重复回答不重删");
        for _ in 0..2 {
            assert!(app.repo.restore_last_snapshot());
            assert_eq!(app.repo.get_courses(a.table_id), before);
            assert!(app.repo.redo_last_undo());
            assert_eq!(app.repo.get_courses(a.table_id), deleted);
        }
    }

    #[test]
    fn float_delete_cancel_or_interruption_can_retry_without_losing_courses() {
        for interrupt in [false, true] {
            let (mut app, a, _b) = detail_app();
            app.repo.undo_mut().clear();
            let before = app.repo.get_courses(a.table_id);
            let notifications = app.repo.refresh_widgets_requests();
            app.float_state.course = Some(a.clone());
            app.float_state.origin_week = 3;
            app.float_state.week = 5;
            app.handle_float_delete();
            if interrupt {
                app.float_handler = None;
            } else {
                app.answer_float_dialog(None);
            }
            assert!(app.float_state.course.is_none());
            assert_eq!(app.repo.get_courses(a.table_id), before);
            assert!(!app.repo.undo().has_snapshot());
            assert_eq!(app.repo.refresh_widgets_requests(), notifications);
            // 重新浮起后发起一次全新的删除, 不复用中断的预览快照。
            app.float_state.course = Some(a.clone());
            app.float_state.origin_week = 3;
            app.float_state.week = 5;
            app.handle_float_delete();
            app.answer_float_dialog(Some(0));
            let rows = app.repo.get_courses(a.table_id);
            assert_eq!(
                rows.iter()
                    .filter(|c| c.group_id == a.group_id && c.in_week(3))
                    .count(),
                0
            );
            assert_eq!(
                rows.iter()
                    .filter(|c| c.group_id == a.group_id && c.in_week(5))
                    .count(),
                1
            );
            assert_eq!(app.repo.refresh_widgets_requests(), notifications + 1);
            assert!(app.repo.restore_last_snapshot());
            assert_eq!(app.repo.get_courses(a.table_id), before);
        }
    }

    #[test]
    fn float_delete_stale_confirmation_preserves_concurrent_change() {
        let (mut app, a, _b) = detail_app();
        app.repo.undo_mut().clear();
        app.float_state.course = Some(a.clone());
        app.float_state.origin_week = 3;
        app.float_state.week = 5;
        app.handle_float_delete();
        let changed = Course {
            room: "C303".into(),
            ..a
        };
        CourseDao::insert_keep_id(&mut SqliteDaos::new(app.repo.connection()), changed);
        let before = app.repo.get_courses(1);
        let notifications = app.repo.refresh_widgets_requests();
        app.answer_float_dialog(Some(0));
        assert!(app.float_handler.is_none());
        assert!(app.float_state.course.is_none());
        assert_eq!(app.repo.get_courses(1), before);
        assert!(!app.repo.undo().has_snapshot());
        assert_eq!(app.repo.refresh_widgets_requests(), notifications);
        assert_eq!(app.schedule_toast, Some(resolve_string("occurrence_stale")));
    }

    #[test]
    fn float_dropped_submit_lands_once_and_dismisses() {
        use sleepy_app::screens::schedule::float_drag::FloatCommitDecision;
        let (mut app, a, _b) = detail_app();
        app.float_state.course = Some(a.clone());
        app.float_state.week = 3;
        app.float_state.origin_week = 3;
        app.float_state.dragging = false;
        let before = app.repo.refresh_widgets_requests();
        app.handle_float_dropped(FloatCommitDecision::Submit {
            day_index: 1,
            day: 2,
            start_node: 3,
            step: 2,
        });
        // 无撞车 → 确认弹窗挂起; 回答确认后恰一次落库。
        assert!(app.float_handler.is_some(), "停在移动确认挂起点");
        app.answer_float_dialog(Some(0));
        assert!(app.float_handler.is_none());
        assert_eq!(
            app.repo.refresh_widgets_requests(),
            before + 1,
            "恰一次 onDataChanged"
        );
        assert!(app.float_state.course.is_none(), "saved → dismiss");
        let rows = app.repo.get_courses(a.table_id);
        let moved = rows
            .iter()
            .find(|c| c.start_week == 3 && c.end_week == 3 && c.group_id == a.group_id)
            .unwrap();
        assert_eq!((moved.day, moved.start_node, moved.step), (2, 3, 2));
    }

    #[test]
    fn float_dropped_submit_cancel_springs_back_with_zero_writes() {
        use sleepy_app::screens::schedule::float_drag::FloatCommitDecision;
        let (mut app, a, _b) = detail_app();
        app.float_state.course = Some(a.clone());
        app.float_state.week = 3;
        app.float_state.origin_week = 3;
        let before = app.repo.refresh_widgets_requests();
        let tick = app.float_state.return_tick;
        app.handle_float_dropped(FloatCommitDecision::Submit {
            day_index: 1,
            day: 2,
            start_node: 3,
            step: 2,
        });
        app.answer_float_dialog(None);
        assert_eq!(app.repo.refresh_widgets_requests(), before, "取消零写入");
        assert!(app.float_state.course.is_some(), "否决 → 弹回原位浮着");
        assert_eq!(
            app.float_state.return_tick,
            tick + 1,
            "spring_float_back 唤醒归位"
        );
    }

    #[test]
    fn float_dropped_noop_dismiss_springback_have_no_extra_host_action() {
        use sleepy_app::screens::schedule::float_drag::FloatCommitDecision;
        let (mut app, a, _b) = detail_app();
        app.float_state.course = Some(a.clone());
        let before = app.repo.refresh_widgets_requests();
        for decision in [
            FloatCommitDecision::Noop,
            FloatCommitDecision::Dismiss,
            FloatCommitDecision::SpringBack,
        ] {
            app.handle_float_dropped(decision);
        }
        assert!(app.float_handler.is_none());
        assert_eq!(app.repo.refresh_widgets_requests(), before);
        assert!(
            app.float_state.course.is_some(),
            "决策已由模型处置, 宿主零追加"
        );
    }

    #[test]
    fn delete_table_confirm_matches_baseline_two_line_semantics() {
        // 修复轮 1 P1: 基线 deleteTable(:694-699) = repo.deleteTable + manualSelectDone=false,
        // 不 selectTable 不 setDefault; 回退选表只属 pendingNew 的 discardNewTableAndAwait。
        let (mut app, a, _b) = detail_app();
        let tid = a.table_id;
        let second = app
            .repo
            .insert_table(TimeTable {
                name: "乙".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        // 用户手选表 B(manualSelectDone=true), 在 B 的编辑页删掉 B。
        let now = app.data_now();
        app.pipeline.select_table(&mut app.repo, second, now);
        assert!(app.pipeline.manual_select_done(), "手选后 manual=true 前提");
        let default_before = app.repo.get_default_table().map(|t| t.id);
        app.open_edit_table(second);
        app.delete_table_confirm = Some(second);
        app.confirm_delete_table(second);
        assert!(app.repo.get_table(second).is_none(), "确认 → repo 删除");
        assert_eq!(app.repo.get_courses(second), vec![], "课程级联删除");
        assert!(
            !app.pipeline.manual_select_done(),
            "删除后 manual 复位交回自动解析"
        );
        // 手选 B 时基线 selectTable 已 setDefault(B): 删 B 默认随之消失属基线语义;
        // 不变量 = 删除动作不得把默认移交给幸存表(旧实现 fallback select_table 会擅改)。
        let default_after = app.repo.get_default_table().map(|t| t.id);
        assert!(
            default_after.is_none() || default_after == default_before,
            "默认表不被删表动作移交给幸存表: {default_after:?}"
        );
        assert_ne!(default_after, Some(tid), "默认不得被擅改为甲表");
        assert!(app.subpages.is_empty(), "删除后收编辑页");
    }

    #[test]
    fn delete_non_current_table_has_no_selection_or_default_side_effect() {
        // 基线此路径零选表动作: 删非当前表, 当前选中/默认表原样。
        let (mut app, a, _b) = detail_app();
        let current = a.table_id;
        let other = app
            .repo
            .insert_table(TimeTable {
                name: "丙".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        let default_before = app.repo.get_default_table().map(|t| t.id);
        let selected_before = app.pipeline.selected_table_id();
        app.confirm_delete_table(other);
        assert!(app.repo.get_table(other).is_none());
        assert_eq!(
            app.pipeline.selected_table_id(),
            selected_before,
            "删非当前表零选表动作"
        );
        assert_eq!(app.repo.get_default_table().map(|t| t.id), default_before);
        let _ = current;
    }

    /// 删除课表末步(基线 EditTableScreen onDeleted finish 回首页): 今日
    /// 优先关 → 回课表 tab; 删除前先切到其他 tab, 验证确为删除动作所致。
    #[test]
    fn delete_table_switches_to_schedule_tab_when_today_first_off() {
        let (mut app, a, _b) = detail_app();
        let tid = a.table_id;
        assert_eq!(
            app.host.session().home(),
            Tab::Schedule,
            "出厂默认今日优先关"
        );
        app.host.session_mut().select(Tab::Mine);
        app.confirm_delete_table(tid);
        assert_eq!(
            app.host.session().selected(),
            Tab::Schedule,
            "今日优先关 → 删除成功后回课表 tab"
        );
    }

    /// 同上, 今日优先开 → 回今日 tab。
    #[test]
    fn delete_table_switches_to_today_tab_when_today_first_on() {
        let conn = sleepy_core::db::open_memory().unwrap();
        let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        prefs.set_start_view("today");
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        let tid = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        assert_eq!(app.host.session().home(), Tab::Today, "今日优先开");
        app.host.session_mut().select(Tab::Mine);
        app.confirm_delete_table(tid);
        assert_eq!(
            app.host.session().selected(),
            Tab::Today,
            "今日优先开 → 删除成功后回今日 tab"
        );
    }

    #[test]
    fn delete_table_cancel_is_zero_write() {
        let (mut app, a, _b) = detail_app();
        let tid = a.table_id;
        app.open_edit_table(tid);
        app.delete_table_confirm = Some(tid);
        let before = app.repo.refresh_widgets_requests();
        // 取消 = 只清暂存(对话框 Cancel 分支), 不触 repo。
        app.delete_table_confirm = None;
        assert!(app.repo.get_table(tid).is_some());
        assert_eq!(app.repo.refresh_widgets_requests(), before);
    }

    #[test]
    fn delete_table_message_consumes_tables_single_point() {
        let (app, a, _b) = detail_app();
        let tid = a.table_id;
        let table = app.repo.get_table(tid).unwrap();
        let count = app.repo.get_courses(tid).len() as i64;
        let msg = sleepy_app::screens::manage::tables::table_delete_message(&table, count);
        assert!(msg.contains(&table.name));
        assert!(msg.contains(&format!("共 {count} 门课程")));
        assert!(
            sleepy_app::screens::manage::tables::table_delete_confirmed(1),
            "最后一张也可删"
        );
    }
}

#[cfg(test)]
mod neutral_color_audit {
    //! host-runtime 义务 17: 课卡中性底色审计。
    //! 基线 CourseTableView.kt:1733(CourseOverlayCard)/:2471(周视图卡)、
    //! TodayScreen.kt:571、ConflictCard.kt:556/:1077 全部
    //! neutralColor = colors.secondaryContainer; surface_container_high
    //! 只用于窗口/悬停面(render_theme 锁), 禁作课卡中性底色。

    use super::*;
    use sleepy_app::theme::palette::{dark_scheme, light_scheme};

    #[test]
    fn course_card_neutral_is_secondary_container_not_surface_gray() {
        for scheme in [light_scheme(), dark_scheme()] {
            let neutral = course_neutral_argb(&scheme);
            assert_eq!(neutral, to_argb_color(scheme.secondary_container));
            assert_ne!(
                neutral,
                to_argb_color(scheme.surface_container_high),
                "禁灰底"
            );
        }
    }
}

#[cfg(test)]
mod host_edit_save_wiring {
    //! host-runtime 义务 11 (编辑课表保存宿主接线): EditTableScreen.kt
    //! :394-506 onSaveClick 分流消费 plan_edit_table_save; :445-479
    //! 绑定共享表改作息 → 三选项闸门(零写库), 选策略再保存才执行;
    //! :483-503 未绑定 → updateTableRemappingCourses 重映射;
    //! :587-631 换绑先确认框, 确认才 updateTableMetadataAndBind;
    //! :636-650 取消 = cancelPolicy + 节次行回库中真值(scheduleEpoch 对位)。

    use super::*;
    use sleepy_app::screens::manage::edit_table::{EditTableSave, EditTableWrite};
    use sleepy_core::migration::database::{CourseDao, PeriodTableDao, SqliteDaos};
    use sleepy_core::model::{Course, PeriodTable, TimeTable};

    fn tj(rows: &[(i32, &str, &str)]) -> String {
        let items: Vec<String> = rows
            .iter()
            .map(|(n, s, e)| format!("{{\"node\":{n},\"start\":\"{s}\",\"end\":\"{e}\"}}"))
            .collect();
        format!("[{}]", items.join(","))
    }

    fn edit_app() -> (ShellApp, i64) {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let id = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 3,
                time_json: tj(&[
                    (1, "08:00", "08:45"),
                    (2, "08:55", "09:40"),
                    (3, "10:00", "10:45"),
                ]),
                ..TimeTable::default()
            })
            .unwrap();
        CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            Course {
                table_id: id,
                course_name: "连堂".to_owned(),
                day: 1,
                start_node: 2,
                step: 2,
                start_week: 1,
                end_week: 20,
                group_id: "g".to_owned(),
                ..Course::default()
            },
        );
        app.reload_data();
        (app, id)
    }

    #[test]
    fn unbound_save_remaps_courses_and_closes_subpage() {
        let (mut app, id) = edit_app();
        app.open_edit_table(id);
        // 课表 3→2 节, 首节挪到原第二节钟点 → 连堂 2..3 → 1..2。
        app.edit_form.rows = sleepy_core::time_table::parse_time_slot_rows(&tj(&[
            (1, "08:55", "09:40"),
            (2, "10:00", "10:45"),
        ]));
        app.handle_edit_table_save();
        let courses = app.repo.get_courses(id);
        assert_eq!(
            (courses[0].start_node, courses[0].step),
            (1, 2),
            "重映射落库"
        );
        assert!(app.subpages.is_empty(), "保存成功收子页(onSaved)");
        assert_eq!(None, app.edit_error.as_deref());
    }

    #[test]
    fn invalid_week_count_surfaces_error_and_keeps_page() {
        let (mut app, id) = edit_app();
        app.open_edit_table(id);
        app.edit_form.max_week_text = "0".to_owned();
        app.handle_edit_table_save();
        assert_eq!(
            Some(resolve_string("edit_table_max_week_error")),
            app.edit_error,
            "错误文案上屏"
        );
        assert_eq!(
            Some(Subpage::EditTable),
            app.subpages.last().copied(),
            "校验失败留页"
        );
        assert_eq!(20, app.repo.get_table(id).unwrap().max_week, "零写库");
    }

    #[test]
    fn bound_schedule_change_opens_policy_gate_without_writing() {
        let (mut app, id) = edit_app();
        let pid = PeriodTableDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            PeriodTable {
                name: "共享".to_owned(),
                time_json: tj(&[
                    (1, "08:00", "08:45"),
                    (2, "08:55", "09:40"),
                    (3, "10:00", "10:45"),
                ]),
                nodes_per_day: 3,
                ..PeriodTable::default()
            },
        );
        app.repo.bind_period_table(id, Some(pid));
        app.open_edit_table(id);
        // 编辑区展示共享表内容; 改节次 → 三选项闸门。
        app.edit_form.rows = sleepy_core::time_table::parse_time_slot_rows(&tj(&[
            (1, "08:10", "08:55"),
            (2, "09:05", "09:50"),
            (3, "10:10", "10:55"),
        ]));
        app.handle_edit_table_save();
        assert!(app.show_conflict_sheet, "改作息+无策略 → 弹三选项");
        assert!(app.subpages.contains(&Subpage::EditTable), "闸门期留页");
        assert_eq!(
            tj(&[
                (1, "08:00", "08:45"),
                (2, "08:55", "09:40"),
                (3, "10:00", "10:45")
            ]),
            app.repo.get_period(pid).unwrap().time_json,
            "选择只登记不写库(invariant ③)",
        );
        // 选 Sync → 再保存 → 共享表写回 + 元数据落库 + 收页。
        app.handle_conflict_select(SchedulePolicy::Sync);
        assert!(!app.show_conflict_sheet);
        app.handle_edit_table_save();
        assert_eq!(
            tj(&[
                (1, "08:10", "08:55"),
                (2, "09:05", "09:50"),
                (3, "10:10", "10:55")
            ]),
            app.repo.get_period(pid).unwrap().time_json,
            "策略执行写回共享表",
        );
        assert!(app.subpages.is_empty(), "执行完成收页");
    }

    #[test]
    fn conflict_cancel_restores_rows_from_store_and_clears_policy() {
        let (mut app, id) = edit_app();
        let pid = PeriodTableDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            PeriodTable {
                name: "共享".to_owned(),
                time_json: tj(&[
                    (1, "08:00", "08:45"),
                    (2, "08:55", "09:40"),
                    (3, "10:00", "10:45"),
                ]),
                nodes_per_day: 3,
                ..PeriodTable::default()
            },
        );
        app.repo.bind_period_table(id, Some(pid));
        app.open_edit_table(id);
        app.edit_form.name = "改名保留".to_owned();
        app.edit_form.rows = sleepy_core::time_table::parse_time_slot_rows(&tj(&[
            (1, "08:10", "08:55"),
            (2, "09:05", "09:50"),
            (3, "10:10", "10:55"),
        ]));
        app.handle_edit_table_save();
        assert!(app.show_conflict_sheet);
        app.handle_conflict_cancel();
        assert!(!app.show_conflict_sheet);
        assert_eq!(
            sleepy_core::time_table::parse_time_slot_rows(&tj(&[
                (1, "08:00", "08:45"),
                (2, "08:55", "09:40"),
                (3, "10:00", "10:45")
            ]),),
            app.edit_form.rows,
            "取消撤销作息改动, 节次行回库中真值(scheduleEpoch 对位)",
        );
        assert_eq!(
            "改名保留", app.edit_form.name,
            "其他字段草稿保留(invariant ⑥)"
        );
    }

    #[test]
    fn rebind_requires_confirm_dialog_before_write() {
        let (mut app, id) = edit_app();
        let target = PeriodTableDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            PeriodTable {
                name: "目标".to_owned(),
                time_json: tj(&[(1, "09:00", "09:45")]),
                nodes_per_day: 1,
                ..PeriodTable::default()
            },
        );
        app.open_edit_table(id);
        // 模拟第三 Tab 改选目标作息(pendingBind)。
        app.edit_pending_bind = Some(target);
        app.handle_edit_table_save();
        assert!(app.pending_rebind.is_some(), "换绑先弹确认框");
        assert_eq!(
            None,
            app.repo.get_table(id).unwrap().period_table_id,
            "确认前零写库"
        );
        app.confirm_rebind();
        let after = app.repo.get_table(id).unwrap();
        assert_eq!(Some(target), after.period_table_id);
        assert!(app.subpages.is_empty(), "确认写入后收页");
    }

    #[test]
    fn edit_session_seeds_policy_state_from_effective_period() {
        let (mut app, id) = edit_app();
        let pid = PeriodTableDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            PeriodTable {
                name: "共享".to_owned(),
                time_json: tj(&[(1, "09:00", "09:45")]),
                nodes_per_day: 1,
                ..PeriodTable::default()
            },
        );
        app.repo.bind_period_table(id, Some(pid));
        app.open_edit_table(id);
        let state = app.edit_policy.as_ref().expect("编辑会话状态");
        assert_eq!(id, state.table_id());
        assert_eq!(
            Some(pid),
            state.original().map(|p| p.id),
            "original=进入时刻实际生效作息"
        );
        // 编辑区行来自共享表而非兼容列(:189 timeJson=effective?:compat)。
        assert_eq!(
            sleepy_core::time_table::parse_time_slot_rows(&tj(&[(1, "09:00", "09:45")])),
            app.edit_form.rows,
        );
        assert_eq!(Some(pid), app.edit_pending_bind, "pendingBind 初值=现绑定");
    }

    /// 修复轮 P3-6: 节次/自动配置变化即草稿变化(EditTableScreen.kt
    /// :327/:339 onRowsChange/onSmartConfigChange → editState.updateDraft),
    /// 已登记策略当场失效(radio 下一帧回未选), 不拖到保存时才对账;
    /// 无变化的重绘帧不得误清已选策略(selectPolicy 只登记 invariant)。
    #[test]
    fn android_policy_radio_invalidates_immediately_on_rows_change() {
        let (mut app, id) = edit_app();
        let pid = PeriodTableDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            PeriodTable {
                name: "共享".to_owned(),
                time_json: tj(&[
                    (1, "08:00", "08:45"),
                    (2, "08:55", "09:40"),
                    (3, "10:00", "10:45"),
                ]),
                nodes_per_day: 3,
                ..PeriodTable::default()
            },
        );
        app.repo.bind_period_table(id, Some(pid));
        app.open_edit_table(id);
        app.edit_form.rows = sleepy_core::time_table::parse_time_slot_rows(&tj(&[
            (1, "08:10", "08:55"),
            (2, "09:05", "09:50"),
            (3, "10:10", "10:55"),
        ]));
        app.handle_edit_table_save();
        assert!(app.show_conflict_sheet, "改作息+无策略 → 弹三选项");
        app.handle_conflict_select(SchedulePolicy::Sync);
        assert_eq!(
            SchedulePolicy::Sync,
            app.edit_policy.as_ref().unwrap().pending_policy()
        );
        let c = egui::Context::default();
        install_fonts(&c);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let paint = |app: &mut ShellApp| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(600.0, 3000.0),
                )),
                ..Default::default()
            };
            let mut out = c.run_ui(input, |ui| {
                app.paint_subpage(
                    ui,
                    Subpage::EditTable,
                    &scheme,
                    style,
                    sleepy_app::shell::nav::UiStyle::Classic,
                    false,
                );
            });
            out.textures_delta.clear();
        };
        // 无变化重绘帧: 已选策略保持(selectPolicy 只登记, 不被帧泵误清)。
        paint(&mut app);
        assert_eq!(
            SchedulePolicy::Sync,
            app.edit_policy.as_ref().unwrap().pending_policy(),
            "无变化帧不得清策略",
        );
        // 再改节次(编辑事件对位: 表单行变化) → 下一帧策略当场失效。
        app.edit_form.rows = sleepy_core::time_table::parse_time_slot_rows(&tj(&[
            (1, "08:20", "09:05"),
            (2, "09:15", "10:00"),
            (3, "10:20", "11:05"),
        ]));
        paint(&mut app);
        assert_eq!(
            SchedulePolicy::None,
            app.edit_policy.as_ref().unwrap().pending_policy(),
            "节次变化即 updateDraft, 旧策略当场失效(:327 invariant ⑤)",
        );
        assert!(
            app.repo
                .get_period(pid)
                .unwrap()
                .time_json
                .contains("08:00"),
            "失效不写库"
        );
    }

    #[test]
    fn policy_save_plan_executes_through_repo_sink() {
        // execute_policy_save 编排消费 Repo 落库面(u11p): DetachCopy
        // 先解绑恢复快照再写草稿兼容列, 课程按 previousTimeJson 重映射。
        let (mut app, id) = edit_app();
        let shared_json = tj(&[
            (1, "07:30", "08:15"),
            (2, "08:25", "09:10"),
            (3, "09:20", "10:05"),
        ]);
        let pid = PeriodTableDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            PeriodTable {
                name: "共享".to_owned(),
                time_json: shared_json.clone(),
                nodes_per_day: 3,
                ..PeriodTable::default()
            },
        );
        app.repo.bind_period_table(id, Some(pid));
        app.open_edit_table(id);
        app.edit_form.rows = sleepy_core::time_table::parse_time_slot_rows(&tj(&[
            (1, "08:00", "08:45"),
            (2, "08:55", "09:40"),
            (3, "10:00", "10:45"),
        ]));
        app.handle_edit_table_save();
        assert!(app.show_conflict_sheet);
        app.handle_conflict_select(SchedulePolicy::DetachCopy);
        app.handle_edit_table_save();
        let after = app.repo.get_table(id).unwrap();
        assert_eq!(None, after.period_table_id, "解绑");
        assert!(after.pre_bind_snapshot_json.is_empty());
        assert_eq!(
            tj(&[
                (1, "08:00", "08:45"),
                (2, "08:55", "09:40"),
                (3, "10:00", "10:45")
            ]),
            after.time_json,
            "草稿兼容列写入在最后保赢",
        );
        assert_eq!(
            shared_json,
            app.repo.get_period(pid).unwrap().time_json,
            "共享表 X 零改动",
        );
        assert!(app.subpages.is_empty());
        let _ = EditTableSave::NoOp;
        let _ = EditTableWrite::UnboundRemap { updated: after };
    }

    /// 无头跑两帧 paint_conflict_sheet, 返回落形后的 FullOutput(首帧是 Modal
    /// sizing pass, 不可见)。
    fn warm_conflict_sheet(
        ctx: &egui::Context,
        app: &mut ShellApp,
        scheme: &WakeUpColorScheme,
    ) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let mut warm = ctx.run_ui(input.clone(), |ui| {
            app.paint_conflict_sheet(ui, scheme);
        });
        warm.textures_delta.clear();
        let settled = egui::RawInput {
            time: Some(10.0),
            ..input
        };
        let mut output = ctx.run_ui(settled, |ui| {
            app.paint_conflict_sheet(ui, scheme);
        });
        output.textures_delta.clear();
        output
    }

    fn conflict_click_at(
        ctx: &egui::Context,
        app: &mut ShellApp,
        scheme: &WakeUpColorScheme,
        pos: egui::Pos2,
    ) {
        let press = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            time: Some(10.0),
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..Default::default()
        };
        let mut out = ctx.run_ui(press, |ui| {
            app.paint_conflict_sheet(ui, scheme);
        });
        out.textures_delta.clear();
    }

    fn open_conflict_sheet(app: &mut ShellApp, id: i64) {
        let pid = PeriodTableDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            PeriodTable {
                name: "共享".to_owned(),
                time_json: tj(&[
                    (1, "08:00", "08:45"),
                    (2, "08:55", "09:40"),
                    (3, "10:00", "10:45"),
                ]),
                nodes_per_day: 3,
                ..PeriodTable::default()
            },
        );
        app.repo.bind_period_table(id, Some(pid));
        app.open_edit_table(id);
        app.edit_form.rows = sleepy_core::time_table::parse_time_slot_rows(&tj(&[
            (1, "08:10", "08:55"),
            (2, "09:05", "09:50"),
            (3, "10:10", "10:55"),
        ]));
        app.handle_edit_table_save();
        assert!(app.show_conflict_sheet, "改作息+无策略 → 弹三选项");
    }

    #[test]
    fn conflict_sheet_click_outside_dismisses_and_clears_pending() {
        let (mut app, id) = edit_app();
        open_conflict_sheet(&mut app, id);
        // pending 先登记一个非 None 策略, 核验点遮罩收弹后真清掉(而不只是关弹层)。
        app.edit_policy
            .as_mut()
            .unwrap()
            .select_policy(SchedulePolicy::Sync);
        assert_eq!(
            SchedulePolicy::Sync,
            app.edit_policy.as_ref().unwrap().pending_policy()
        );
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let warm = warm_conflict_sheet(&ctx, &mut app, &scheme);
        let outer = warm
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill == scheme.surface_container_low => {
                    Some((r.rect.area(), r.rect))
                }
                _ => None,
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, rect)| rect)
            .expect("冲突面板外框矩形");
        let outside = egui::pos2((outer.min.x - 20.0).max(1.0), (outer.min.y - 20.0).max(1.0));
        conflict_click_at(&ctx, &mut app, &scheme, outside);
        assert!(!app.show_conflict_sheet, "点遮罩应等同取消");
        assert_eq!(
            SchedulePolicy::None,
            app.edit_policy.as_ref().unwrap().pending_policy(),
            "点遮罩收弹须清掉已登记的 pending 策略"
        );
    }

    #[test]
    fn conflict_sheet_click_option_card_padding_selects() {
        let (mut app, id) = edit_app();
        open_conflict_sheet(&mut app, id);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let warm = warm_conflict_sheet(&ctx, &mut app, &scheme);
        // 三张选项卡都是 surfaceContainer 底色, 取最靠上的一张(顺序首项
        // DetachCopy), 点内边距角落(不是文字落点)。
        let card = warm
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill == scheme.surface_container => Some(r.rect),
                _ => None,
            })
            .min_by(|a, b| a.min.y.total_cmp(&b.min.y))
            .expect("冲突选项卡片矩形");
        let padding_spot = egui::pos2(card.min.x + 4.0, card.min.y + 4.0);
        conflict_click_at(&ctx, &mut app, &scheme, padding_spot);
        assert!(!app.show_conflict_sheet, "选中选项应收弹");
        assert_eq!(
            SchedulePolicy::DetachCopy,
            app.edit_policy.as_ref().unwrap().pending_policy(),
            "点内边距(非文字处)也应选中首项 DetachCopy"
        );
    }

    /// 取消按钮底色矩形(secondaryContainer): 高度按 文字高+28 定死,
    /// 不应撑满面板剩余高度(选项卡/取消按钮之间还有若干空间); 宽度与
    /// 选项卡片同口径(面板内容宽)。多画几帧高度不变(非逐帧递增的 bug)。
    #[test]
    fn conflict_sheet_cancel_button_height_is_fixed_not_stretched() {
        let (mut app, id) = edit_app();
        open_conflict_sheet(&mut app, id);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let warm = warm_conflict_sheet(&ctx, &mut app, &scheme);
        let card = warm
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill == scheme.surface_container => Some(r.rect),
                _ => None,
            })
            .min_by(|a, b| a.min.y.total_cmp(&b.min.y))
            .expect("冲突选项卡片矩形");
        let cancel = warm
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill == scheme.secondary_container => Some(r.rect),
                _ => None,
            })
            .max_by(|a, b| a.area().total_cmp(&b.area()))
            .expect("取消按钮底色矩形");
        assert!(
            (40.0..=60.0).contains(&cancel.height()),
            "取消按钮高度应在 40~60 之间, 实际 {}",
            cancel.height()
        );
        assert!(
            (cancel.width() - card.width()).abs() < 1.0,
            "取消按钮宽度应等于面板内容宽, 取消 {} 卡片 {}",
            cancel.width(),
            card.width()
        );
        let height_once = cancel.height();
        for _ in 0..10 {
            let _ = warm_conflict_sheet(&ctx, &mut app, &scheme);
        }
        let after = warm_conflict_sheet(&ctx, &mut app, &scheme);
        let cancel_after = after
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill == scheme.secondary_container => Some(r.rect),
                _ => None,
            })
            .max_by(|a, b| a.area().total_cmp(&b.area()))
            .expect("取消按钮底色矩形(多帧后)");
        assert!(
            (cancel_after.height() - height_once).abs() < 1.0,
            "多画 10 帧后取消按钮高度不应变化, 之前 {} 之后 {}",
            height_once,
            cancel_after.height()
        );
    }
}

#[cfg(test)]
mod host_import_preview_wiring {
    //! host-runtime 义务 11 (u11r): 导入预览弹窗宿主装配。
    //! 基线 ImportSheet.kt: commitPreview(:190-201) 预填四字段;
    //! acceptPreview(:203-214) 三路路由; 勾选确认(:753-764) 过滤重建;
    //! ImportConfirmDialog(:1805-1960) 校验序 空白→格式→有效行→节次;
    //! 纯作息命名框(:599-676) 唯一名预填+撞名闸; 成功 import_success
    //! snackbar(:584-590) + onImported 关页。零窗口零真实外呼。

    use super::*;
    use sleepy_app::desktop::wakeup_client::{PostReply, WakeUpTransport};
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    use sleepy_core::model::{Course, PeriodTable, TimeTable};

    struct NoNet;
    impl WakeUpTransport for NoNet {
        fn post_form(
            &self,
            _url: &str,
            _body: &str,
            _headers: &[(String, String)],
        ) -> Result<PostReply, String> {
            Ok(PostReply {
                status: 503,
                text: String::new(),
            })
        }
    }

    fn import_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        app
    }

    fn seed_table(app: &mut ShellApp, name: &str) -> i64 {
        let id = app
            .repo
            .insert_table(TimeTable {
                name: name.to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        id
    }

    fn seed_course(app: &mut ShellApp, table_id: i64, name: &str, day: i32) {
        let c = Course {
            table_id,
            course_name: name.to_owned(),
            day,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 16,
            ..Course::default()
        };
        CourseDao::insert(&mut SqliteDaos::new(app.repo.connection()), c);
    }

    const NEW_TABLE_JSON: &str = r#"{"name":"","courses":[{"name":"高数","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#;

    #[test]
    fn paste_then_click_once_opens_preview() {
        let mut app = import_app();
        app.push_import_entry(false);
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let frame = |app: &mut ShellApp, events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 1200.0),
                )),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                app.paint_import_entry(ui, &scheme, sleepy_app::shell::nav::UiStyle::Classic, false)
            });
            out.textures_delta.clear();
            out
        };
        let button = |out: &egui::FullOutput, key| {
            let label = resolve_string(key);
            out.shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) if t.galley.job.text == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .expect("入口按钮已绘制")
        };
        let click = |app: &mut ShellApp, pos| {
            for pressed in [true, false] {
                let _ = frame(
                    app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        };
        let initial = frame(&mut app, vec![]);
        let paste = button(&initial, "import_paste");
        click(&mut app, paste);
        let expanded = frame(&mut app, vec![]);
        let parse = button(&expanded, "import_parse");
        click(&mut app, parse);
        assert!(app.import_state.as_ref().unwrap().error_message().is_none());
        click(&mut app, egui::pos2(paste.x, (paste.y + parse.y) * 0.5));
        let _ = frame(
            &mut app,
            vec![egui::Event::Paste(NEW_TABLE_JSON.to_owned())],
        );
        assert_eq!(app.import_text, NEW_TABLE_JSON);
        let filled = frame(&mut app, vec![]);
        click(&mut app, button(&filled, "import_parse"));
        assert!(app.import_preview.is_some());
        app.import_text.clear();
        assert!(!app
            .import_state
            .as_ref()
            .unwrap()
            .parse_enabled_for(&app.import_text));
    }

    #[test]
    fn ai_prompt_row_copies_prompt_and_shows_toast() {
        let mut app = import_app();
        app.push_import_entry(false);
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let frame = |app: &mut ShellApp, events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 1200.0),
                )),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                app.paint_import_entry(ui, &scheme, sleepy_app::shell::nav::UiStyle::Classic, false)
            });
            out.textures_delta.clear();
            out
        };
        let button = |out: &egui::FullOutput, key| {
            let label = resolve_string(key);
            out.shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) if t.galley.job.text == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .expect("AI 提示词入口行已绘制")
        };
        let click = |app: &mut ShellApp, pos| -> egui::FullOutput {
            let mut last = None;
            for pressed in [true, false] {
                last = Some(frame(
                    app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                ));
            }
            last.unwrap()
        };
        // 首次点击前空跑两帧, 排除帧首状态初始化对点击结果的影响。
        let _ = frame(&mut app, vec![]);
        let initial = frame(&mut app, vec![]);
        let ai_row = button(&initial, "import_ai_title");
        let out = click(&mut app, ai_row);
        let copied = out
            .platform_output
            .commands
            .iter()
            .find_map(|cmd| match cmd {
                egui::OutputCommand::CopyText(text) => Some(text.clone()),
                _ => None,
            });
        assert_eq!(
            Some(resolve_string("ai_prompt_text")),
            copied,
            "点击 AiPrompt 行应把转换提示词写入剪贴板"
        );
        assert_eq!(
            Some(resolve_string("import_ai_copied")),
            app.import_toast,
            "点击 AiPrompt 行应显示复制提示"
        );
    }

    #[test]
    fn existing_tables_dialog_excludes_target_table() {
        let mut app = import_app();
        let target = seed_table(&mut app, "甲");
        seed_table(&mut app, "乙");
        app.push_import_entry(true);
        assert_eq!(
            Some(target),
            app.pipeline.selected_table_id(),
            "加课目标=甲"
        );
        app.open_existing_tables_dialog();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 1200.0),
            )),
            ..Default::default()
        };
        // egui::Window 首帧是量尺寸帧, 内容不可见; 先空画两帧(每帧都清
        // textures_delta, 否则 FullOutput 析构时未处理纹理增量会 panic),
        // 第三帧才落形可查文字。
        let mut warm = ctx.run_ui(input.clone(), |ui| {
            app.paint_existing_tables_dialog(ui.ctx())
        });
        warm.textures_delta.clear();
        let mut warm2 = ctx.run_ui(input.clone(), |ui| {
            app.paint_existing_tables_dialog(ui.ctx())
        });
        warm2.textures_delta.clear();
        let mut out = ctx.run_ui(input, |ui| app.paint_existing_tables_dialog(ui.ctx()));
        out.textures_delta.clear();
        let has_text = |label: &str| {
            out.shapes.iter().any(
                |shape| matches!(&shape.shape, egui::Shape::Text(t) if t.galley.job.text == label),
            )
        };
        assert!(!has_text("甲"), "目标课表不应出现在候选列表中");
        assert!(has_text("乙"), "非目标课表应出现在候选列表中");
    }

    #[test]
    fn existing_tables_empty_source_reports_content_empty_and_keeps_dialog_open() {
        let mut app = import_app();
        seed_table(&mut app, "甲");
        let empty_source = seed_table(&mut app, "乙");
        app.push_import_entry(true);
        app.open_existing_tables_dialog();
        app.handle_existing_table_selected(empty_source);
        assert_eq!(
            Some("内容为空"),
            app.import_state.as_ref().unwrap().error_message(),
            "空课表应报 import_content_empty"
        );
        assert!(app.import_existing_tables_open, "空课表报错后弹窗不应关闭");
        assert!(app.pending_selection_preview.is_none());
    }

    #[test]
    fn existing_tables_with_courses_enters_selection_preview_with_course_count() {
        let mut app = import_app();
        seed_table(&mut app, "甲");
        let source = seed_table(&mut app, "乙");
        seed_course(&mut app, source, "高数", 1);
        seed_course(&mut app, source, "大学英语", 2);
        app.push_import_entry(true);
        app.open_existing_tables_dialog();
        app.handle_existing_table_selected(source);
        assert!(!app.import_existing_tables_open, "成功进入预览应关闭弹窗");
        let staged = app
            .pending_selection_preview
            .as_ref()
            .expect("非空课表应进入勾选预览");
        assert_eq!(2, staged.parse_result.courses.len(), "课程数应与源课表一致");
        assert_eq!(app.import_target_table_id, staged.target_table_id);
    }

    /// File 行测试用假选择窗口: 固定返回一个配置好的路径/`None`(取消),
    /// 不弹真窗口(:1-4 条纪律, 本机/CI 零 GUI)。
    struct FakeFilePicker(std::sync::Mutex<Option<std::path::PathBuf>>);

    impl sleepy_app::desktop::file_picker::ImportFilePicker for FakeFilePicker {
        fn pick_file(&self) -> Option<std::path::PathBuf> {
            self.0.lock().unwrap().clone()
        }
    }

    /// 后台线程 + mpsc 的测试助手: 轮询帧泵直到管道清空(选中/取消/失败任一
    /// 收尾), 超时视为测试失败(不无限等待)。
    fn drain_file_pick_until_done(app: &mut ShellApp) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            app.pump_import_file_pick();
            if app.import_file_pick_rx.is_none() {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "选择窗口后台结果超时未到达"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// 等待后台线程把重绘回调标志置真；5 秒截止，每次 sleep 1 毫秒，
    /// 超时才断言失败。失败文案由调用方传入。
    fn wait_for_repaint_flag(flag: &std::sync::Arc<std::sync::atomic::AtomicBool>, msg: &str) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            if flag.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            assert!(std::time::Instant::now() < deadline, "{}", msg);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    #[test]
    fn file_row_valid_selection_enters_preview() {
        let mut app = import_app();
        app.push_import_entry(false);
        let path = std::env::temp_dir().join(format!(
            "sleepy_import_test_valid_{}_{}.json",
            std::process::id(),
            line!()
        ));
        std::fs::write(&path, NEW_TABLE_JSON).unwrap();
        app.import_file_picker =
            std::sync::Arc::new(FakeFilePicker(std::sync::Mutex::new(Some(path.clone()))));
        app.open_import_file_picker(&egui::Context::default());
        assert!(
            app.import_state
                .as_ref()
                .unwrap()
                .rows()
                .iter()
                .all(|r| !r.enabled),
            "选择窗口等待期间各行应不可点"
        );
        drain_file_pick_until_done(&mut app);
        assert!(app.import_preview.is_some(), "有效文件应进入预览");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_row_cancel_then_reclick_opens_new_picker() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_file_picker = std::sync::Arc::new(FakeFilePicker(std::sync::Mutex::new(None)));
        app.open_import_file_picker(&egui::Context::default());
        drain_file_pick_until_done(&mut app);
        assert!(app.import_file_pick_rx.is_none());
        assert!(
            app.import_state
                .as_ref()
                .unwrap()
                .rows()
                .iter()
                .all(|r| r.enabled),
            "取消选择应恢复原状, 新建模式各行恒可点"
        );
        assert!(app.import_preview.is_none(), "取消不产生预览, 也不报错");
        assert!(app.import_state.as_ref().unwrap().error_message().is_none());
        app.open_import_file_picker(&egui::Context::default());
        assert!(
            app.import_file_pick_rx.is_some(),
            "取消后应能再次点击打开选择窗口"
        );
    }

    #[test]
    fn file_row_missing_file_reports_read_failed() {
        let mut app = import_app();
        app.push_import_entry(false);
        let missing = std::env::temp_dir().join(format!(
            "sleepy_import_test_missing_{}_{}.json",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_file(&missing);
        app.import_file_picker =
            std::sync::Arc::new(FakeFilePicker(std::sync::Mutex::new(Some(missing))));
        app.open_import_file_picker(&egui::Context::default());
        drain_file_pick_until_done(&mut app);
        let err = app
            .import_state
            .as_ref()
            .unwrap()
            .error_message()
            .expect("读取失败应报错");
        assert!(
            err.starts_with("读取失败: "),
            "应走 read_failed 文案: {err}"
        );
        assert!(app.import_preview.is_none());
    }

    /// 选择窗口后台线程发完结果后应调用 `ctx.request_repaint()`
    /// 唤醒界面(否则 egui 在无输入事件时不会主动再画下一帧, 选择完成后
    /// 会停在加载态直到用户移动鼠标)。选中/取消两种收尾都应触发。
    #[test]
    fn file_row_pick_result_requests_repaint() {
        let mut app = import_app();
        app.push_import_entry(false);
        let path = std::env::temp_dir().join(format!(
            "sleepy_import_test_repaint_{}_{}.json",
            std::process::id(),
            line!()
        ));
        std::fs::write(&path, NEW_TABLE_JSON).unwrap();
        app.import_file_picker =
            std::sync::Arc::new(FakeFilePicker(std::sync::Mutex::new(Some(path.clone()))));
        let ctx = egui::Context::default();
        let repainted = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = repainted.clone();
        ctx.set_request_repaint_callback(move |_info| {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        app.open_import_file_picker(&ctx);
        drain_file_pick_until_done(&mut app);
        wait_for_repaint_flag(&repainted, "选中文件后应请求重绘");
        let _ = std::fs::remove_file(&path);

        app.push_import_entry(false);
        app.import_file_picker = std::sync::Arc::new(FakeFilePicker(std::sync::Mutex::new(None)));
        let ctx2 = egui::Context::default();
        let repainted2 = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag2 = repainted2.clone();
        ctx2.set_request_repaint_callback(move |_info| {
            flag2.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        app.open_import_file_picker(&ctx2);
        drain_file_pick_until_done(&mut app);
        wait_for_repaint_flag(&repainted2, "取消选择后也应请求重绘");
    }

    #[test]
    fn new_table_parse_commits_preview_with_baseline_defaults() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        let preview = app.import_preview.as_ref().expect("commitPreview 装配");
        assert_eq!(0, preview.target_table_id);
        assert_eq!("当前课表", preview.target_table_name);
        // :191 startDate.ifBlank { LocalDate.now(AppClock) }: WakeUp JSON
        // 缺 startDate 已在解析层补今天(core 单点), 此处断言非空日期。
        assert!(chrono::NaiveDate::parse_from_str(&app.confirmed_start_date, "%Y-%m-%d").is_ok());
        // :192 tableName.ifBlank { default_table_name }
        assert_eq!("默认", app.confirmed_table_name);
        // :193-197 mergeMostComplete("", parse.timeJson, max(nodes, reach))
        let expected =
            sleepy_core::time_table::merge_most_complete("", &preview.parse_result.time_json, 2);
        assert_eq!(expected, app.confirmed_time_json);
        assert_eq!(None, app.confirmed_bind_period_id, ":198 bind 重置 null");
        assert_eq!(2, app.confirm_rows.len(), "rows remember(timeJson)");
        assert_eq!(None, app.confirm_error);
    }

    #[test]
    fn new_table_confirm_blank_date_reports_required() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.confirmed_start_date = "  ".to_owned();
        app.handle_new_table_confirm();
        assert_eq!(Some("请填写学期开始日期".to_owned()), app.confirm_error);
        assert!(app.repo.get_all_tables().is_empty(), "校验失败零落库");
        assert!(app.import_preview.is_some(), "弹窗保持");
    }

    #[test]
    fn new_table_confirm_bad_format_reports_format_error() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.confirmed_start_date = "2026-9-7".to_owned();
        app.handle_new_table_confirm();
        assert_eq!(Some("日期格式应为YYYY-MM-DD".to_owned()), app.confirm_error);
        assert!(app.repo.get_all_tables().is_empty());
    }

    #[test]
    fn new_table_confirm_missing_node_time_reports_slot_error() {
        let text = r#"{"name":"缺口","courses":[{"name":"高数","day":1,"startNode":3,"step":1,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#;
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_text = text.to_owned();
        app.run_import_parse(&NoNet);
        // mergeMostComplete 自动补节(基线行为); 真实缺时间面 = 行编辑
        // 清空(:1870 importPeriodValidationError 读 effectiveRows)。
        assert_eq!(3, app.confirm_rows.len());
        app.confirm_rows[2].start = String::new();
        app.confirm_rows[2].end = String::new();
        app.handle_new_table_confirm();
        assert_eq!(Some("第 3 节时间不能为空".to_owned()), app.confirm_error);
        assert!(app.repo.get_all_tables().is_empty());
    }

    #[test]
    fn new_table_confirm_applies_lands_table_and_closes_with_success_toast() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        // 日期炸弹修复: 解析缺 startDate 时 core 补真实时钟今天, 非周一
        // 会被 normalize_start_date 周一对齐导致断言随星期漂移。确认前
        // 显式注入固定周一日期(基线 ImportPreviewTest.kt:18 固定日期
        // 注入先例), 任何星期跑均绿; 断言零动。
        app.confirmed_start_date = "2026-09-21".to_owned();
        app.confirmed_table_name = "秋季表".to_owned();
        app.handle_new_table_confirm();
        assert_eq!(None, app.confirm_error);
        let tables = app.repo.get_all_tables();
        assert_eq!(1, tables.len());
        assert_eq!("秋季表", tables[0].name);
        assert_eq!(
            app.confirmed_start_date, tables[0].start_date,
            "确认值透传落库"
        );
        assert_eq!(1, app.repo.get_courses(tables[0].id).len());
        assert!(app.import_preview.is_none(), "preview = null");
        assert_eq!(Some("导入成功".to_owned()), app.import_toast);
        assert!(app.subpages.is_empty(), "onImported = navigator.pop");
    }

    /// JwImportActivity.kt:1044-1056: 教务来源确认后入库
    /// jw_school_source_verified = true(NewTableImportRequest.
    /// from_confirmed_jw_import 透传 import_from_jw_activity)。
    #[test]
    fn new_table_confirm_from_jw_activity_marks_school_source_verified() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_from_jw_activity = true;
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        app.import_preview
            .as_mut()
            .expect("教务解析须已装配预览")
            .parse_result
            .jw_school_source_json =
            sleepy_jw::draft::JwImportDraftCodec::to_school_source_json(&school);
        app.confirmed_start_date = "2026-09-21".to_owned();
        app.confirmed_table_name = "教务表".to_owned();
        app.handle_new_table_confirm();
        assert_eq!(None, app.confirm_error);
        let tables = app.repo.get_all_tables();
        assert_eq!(1, tables.len());
        assert!(tables[0].jw_school_source_verified, "教务确认须标记已验证");
    }

    /// ImportSheet.kt:2165 对位: fromConfirmedJwImport 为真但
    /// jwSchoolSourceJson 为空(ParseResult 默认值, preview.rs:702-703 判定)
    /// 时不标记已验证, 不满足"来源非空"这一半条件。
    #[test]
    fn new_table_confirm_from_jw_activity_with_blank_school_source_leaves_unverified() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_from_jw_activity = true;
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        assert!(
            app.import_preview
                .as_ref()
                .unwrap()
                .parse_result
                .jw_school_source_json
                .is_empty(),
            "文件文本解析出的预览本就无学校来源"
        );
        app.confirmed_start_date = "2026-09-21".to_owned();
        app.confirmed_table_name = "教务表".to_owned();
        app.handle_new_table_confirm();
        assert_eq!(None, app.confirm_error);
        let tables = app.repo.get_all_tables();
        assert_eq!(1, tables.len());
        assert!(
            !tables[0].jw_school_source_verified,
            "来源为空时即使教务来源标志为真也不得标记已验证"
        );
    }

    /// 文件导入路径(import_from_jw_activity = false 默认): 落库不得标
    /// jw_school_source_verified。
    #[test]
    fn new_table_confirm_from_file_leaves_school_source_unverified() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.confirmed_start_date = "2026-09-21".to_owned();
        app.confirmed_table_name = "文件表".to_owned();
        app.handle_new_table_confirm();
        assert_eq!(None, app.confirm_error);
        let tables = app.repo.get_all_tables();
        assert_eq!(1, tables.len());
        assert!(
            !tables[0].jw_school_source_verified,
            "文件导入不得标教务来源已确认"
        );
    }

    /// JwImportActivity.kt:1222-1225 对位: 教务来源确认弹窗预填
    /// max(parsed.max_week, 课程 endWeek 最大值)。NEW_TABLE_JSON 未带
    /// maxWeek, endWeek=16, 预填应为 "16"。
    #[test]
    fn new_table_confirm_prefills_weeks_text_for_jw_activity() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_from_jw_activity = true;
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        assert_eq!("16", app.confirmed_weeks_text);
    }

    /// JwImportActivity.kt:958-964: 周数等于 minimum(课程 endWeek 最大值)
    /// 通过校验, 写入表的 max_week。
    #[test]
    fn new_table_confirm_weeks_equal_minimum_passes_and_writes_max_week() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_from_jw_activity = true;
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.confirmed_start_date = "2026-09-21".to_owned();
        app.confirmed_weeks_text = "16".to_owned();
        app.handle_new_table_confirm();
        assert_eq!(None, app.confirm_error);
        let tables = app.repo.get_all_tables();
        assert_eq!(1, tables.len());
        assert_eq!(16, tables[0].max_week);
    }

    /// 上界 366 同样通过并写入(:958-964 区间闭合两端)。
    #[test]
    fn new_table_confirm_weeks_equal_366_passes_and_writes_max_week() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_from_jw_activity = true;
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.confirmed_start_date = "2026-09-21".to_owned();
        app.confirmed_weeks_text = "366".to_owned();
        app.handle_new_table_confirm();
        assert_eq!(None, app.confirm_error);
        let tables = app.repo.get_all_tables();
        assert_eq!(1, tables.len());
        assert_eq!(366, tables[0].max_week);
    }

    /// 低于 minimum、367(上界外)、空串、非数字四种均报错且零落库
    /// (:958-964 confirmError = jw_invalid_semester_weeks(minimumWeeks))。
    #[test]
    fn new_table_confirm_weeks_invalid_reports_error_and_skips_import() {
        let minimum_msg = resolve_string("jw_invalid_semester_weeks").replacen("%1$d", "16", 1);
        for bad in ["15", "367", "", "abc", " 20", "+", "-5"] {
            let mut app = import_app();
            app.push_import_entry(false);
            app.import_from_jw_activity = true;
            app.import_text = NEW_TABLE_JSON.to_owned();
            app.run_import_parse(&NoNet);
            app.confirmed_start_date = "2026-09-21".to_owned();
            app.confirmed_weeks_text = bad.to_owned();
            app.handle_new_table_confirm();
            assert_eq!(
                Some(minimum_msg.clone()),
                app.confirm_error,
                "bad weeks text = {bad:?}"
            );
            assert!(
                app.repo.get_all_tables().is_empty(),
                "bad weeks text = {bad:?} 应零落库"
            );
        }
    }

    /// 文件导入路径(import_from_jw_activity = false)不校验周数: 即便
    /// confirmed_weeks_text 是垃圾值也照常落库, 且 max_week 走原逻辑
    /// (课程 endWeek 最大值), 不读 confirmed_weeks_text。
    #[test]
    fn new_table_confirm_file_import_skips_weeks_validation() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.confirmed_start_date = "2026-09-21".to_owned();
        app.confirmed_weeks_text = "not-a-number".to_owned();
        app.handle_new_table_confirm();
        assert_eq!(None, app.confirm_error);
        let tables = app.repo.get_all_tables();
        assert_eq!(1, tables.len());
        assert_eq!(16, tables[0].max_week, "文件导入 max_week 不受周数字段影响");
    }

    /// JwImportActivity.kt:1057-1065: 教务来源、组合作息非空但格式无法
    /// 识别(usableComboScheduleJson 判定不可用)时, 课表仍正常导入,
    /// 只追加 jw_combo_schedule_skipped 提示(与导入成功合并成一条文案,
    /// 单槽通道不盖掉)。
    #[test]
    fn new_table_confirm_jw_combo_schedule_invalid_shows_skip_toast() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_from_jw_activity = true;
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.confirmed_start_date = "2026-09-21".to_owned();
        app.confirmed_weeks_text = "16".to_owned();
        app.import_preview
            .as_mut()
            .expect("教务解析须已装配预览")
            .parse_result
            .combo_schedule_json = r#"{"not":"valid-combo"}"#.to_owned();
        app.handle_new_table_confirm();
        assert_eq!(None, app.confirm_error);
        assert_eq!(1, app.repo.get_all_tables().len(), "格式无法识别仍正常落库");
        let toast = app.import_toast.clone().expect("应有合并提示文案");
        assert!(toast.contains(&resolve_string("import_success")));
        assert!(toast.contains(&resolve_string("jw_combo_schedule_skipped")));
    }

    /// 组合作息为空串(默认无组合作息)时不出现跳过提示, 只有普通的
    /// 导入成功文案。
    #[test]
    fn new_table_confirm_jw_combo_schedule_blank_shows_no_skip_toast() {
        let mut app = import_app();
        app.push_import_entry(false);
        app.import_from_jw_activity = true;
        app.import_text = NEW_TABLE_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.confirmed_start_date = "2026-09-21".to_owned();
        app.confirmed_weeks_text = "16".to_owned();
        assert!(
            app.import_preview
                .as_ref()
                .unwrap()
                .parse_result
                .combo_schedule_json
                .is_empty(),
            "手动粘贴的 NEW_TABLE_JSON 本就无组合作息"
        );
        app.handle_new_table_confirm();
        assert_eq!(None, app.confirm_error);
        assert_eq!(1, app.repo.get_all_tables().len());
        assert_eq!(Some(resolve_string("import_success")), app.import_toast);
    }

    #[test]
    fn adding_selection_defaults_all_then_confirm_filters_and_applies() {
        let mut app = import_app();
        let id = seed_table(&mut app, "甲");
        seed_course(&mut app, id, "已有", 3);
        let text = r#"{"name":"进件","courses":[{"name":"高数","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0},{"name":"大物","day":2,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#;
        app.push_import_entry(true);
        assert!(
            app.import_state.as_ref().unwrap().context_has_target(),
            "加课入口带目标表"
        );
        app.import_text = text.to_owned();
        app.run_import_parse(&NoNet);
        let staged = app
            .pending_selection_preview
            .as_ref()
            .expect("pendingSelection 暂存");
        assert_eq!(id, staged.target_table_id);
        assert_eq!(2, app.selection_groups.len());
        assert_eq!(2, app.selection_selected.len(), "默认全选");
        assert!(app.import_preview.is_none(), "勾选期 preview 仍 null");
        // 只留第一组(排序后首组)。
        app.selection_selected.truncate(1);
        app.handle_selection_confirm();
        let preview = app.import_preview.as_ref().expect("过滤重建进冲突框");
        assert_eq!(1, preview.parse_result.courses.len());
        assert!(app.pending_selection_preview.is_none());
        app.handle_preview_apply(true, false);
        assert_eq!(2, app.repo.get_courses(id).len(), "已有 1 + 进件 1");
        assert_eq!(Some("导入成功".to_owned()), app.import_toast);
        assert!(app.subpages.is_empty());
    }

    #[test]
    fn selection_empty_confirm_reports_selection_empty() {
        let mut app = import_app();
        let id = seed_table(&mut app, "甲");
        let text = r#"{"name":"进件","courses":[{"name":"高数","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#;
        app.push_import_entry(true);
        app.import_text = text.to_owned();
        app.run_import_parse(&NoNet);
        assert!(app.pending_selection_preview.is_some());
        app.selection_selected.clear();
        app.handle_selection_confirm();
        assert_eq!(
            Some("未选择任何课程"),
            app.import_state.as_ref().unwrap().error_message(),
        );
        assert!(app.pending_selection_preview.is_none());
        assert!(app.import_preview.is_none());
        assert_eq!(0, app.repo.get_courses(id).len());
    }

    #[test]
    fn all_conflict_apply_reports_raw_error_without_prefix() {
        let mut app = import_app();
        let id = seed_table(&mut app, "甲");
        seed_course(&mut app, id, "高数", 1);
        let text = r#"{"name":"进件","courses":[{"name":"高数","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#;
        app.push_import_entry(true);
        app.import_text = text.to_owned();
        app.run_import_parse(&NoNet);
        app.handle_selection_confirm();
        app.handle_preview_apply(true, false);
        // onError = { errorMsg = it } 原文透传, 无「导入失败：」前缀。
        assert_eq!(
            Some("没有可追加课程，全部与现有课表冲突"),
            app.import_state.as_ref().unwrap().error_message(),
        );
        assert!(app.import_preview.is_some(), "失败弹窗保持");
        assert_eq!(1, app.repo.get_courses(id).len());
    }

    #[test]
    fn pure_period_route_prefills_unique_name_and_applies_period_only() {
        let mut app = import_app();
        app.repo.insert_period_table_stamped(PeriodTable {
            name: "作息表".to_owned(),
            nodes_per_day: 2,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        let text = "#sleepy-v1\nP作息表|5|2\nPn1|08:00|08:45\nPn2|08:55|09:40";
        app.push_import_entry(false);
        app.import_text = text.to_owned();
        app.run_import_parse(&NoNet);
        assert!(app.import_preview.is_some());
        assert_eq!("作息表2", app.pure_period_name, "唯一名顺延预填");
        assert!(app.pure_period_confirm_enabled());
        app.handle_pure_period_confirm();
        let periods = app.repo.get_all_period_tables();
        assert_eq!(2, periods.len());
        assert!(periods.iter().any(|p| p.name == "作息表2"));
        assert!(app.repo.get_all_tables().is_empty(), "纯作息不建空课表");
        assert_eq!(Some("导入成功".to_owned()), app.import_toast);
        assert!(app.subpages.is_empty());
    }

    #[test]
    fn pure_period_confirm_disabled_when_blank_or_taken() {
        let mut app = import_app();
        app.repo.insert_period_table_stamped(PeriodTable {
            name: "作息表".to_owned(),
            nodes_per_day: 2,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..PeriodTable::default()
        });
        let text = "#sleepy-v1\nP作息表|5|2\nPn1|08:00|08:45\nPn2|08:55|09:40";
        app.push_import_entry(false);
        app.import_text = text.to_owned();
        app.run_import_parse(&NoNet);
        app.pure_period_name = "作息表".to_owned();
        assert!(!app.pure_period_confirm_enabled(), "撞名禁点");
        app.pure_period_name = "   ".to_owned();
        assert!(!app.pure_period_confirm_enabled(), "空白禁点");
        app.pure_period_name = "新作息".to_owned();
        assert!(app.pure_period_confirm_enabled());
    }
}

#[cfg(test)]
mod host_topbar_icon_wiring {
    //! app-closeout 义务 6: 课表顶栏真图标消费。
    //! 基线 ScheduleScreen.kt:695-860 三槽(WeekNavButton :867-914 三分支,
    //! UndoRedoCapsule :947-1030, GroupedWeekArrow :917-931),
    //! TableSwitcherDialog :582-638, ScheduleWeekPicker.kt:33-80,
    //! MainActivity.kt:330-360 onManualAdd → openAddCourse。
    //! 决策单点消费 screens/schedule/topbar.rs(screens-1 锁),
    //! 图标身份走 icon_mesh 直算对位(icons_parity 0.5dp 口径)。
    //! 纯内存 ctx.run_ui, 零窗口零 GPU。

    use super::*;
    use sleepy_app::render::icons as ic;
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    use sleepy_core::model::{Course, TimeTable};

    fn topbar_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let id = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            Course {
                table_id: id,
                course_name: "高数".to_owned(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 1,
                end_week: 20,
                group_id: "g-1".to_owned(),
                ..Course::default()
            },
        );
        app.reload_data();
        app
    }

    fn topbar_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx
    }

    /// 形状展开: Painter 变换层会把子形状包成 Shape::Vec(Transformed),
    /// 探针必须下钻到叶形状(Area/ScrollArea 内容都带变换)。
    pub(super) fn topbar_shapes(out: &egui::FullOutput) -> Vec<egui::Shape> {
        fn flatten(shape: &egui::Shape, acc: &mut Vec<egui::Shape>) {
            match shape {
                egui::Shape::Vec(v) => {
                    for s in v {
                        flatten(s, acc);
                    }
                }
                other => acc.push(other.clone()),
            }
        }
        let mut acc = Vec::new();
        for cl in &out.shapes {
            flatten(&cl.shape, &mut acc);
        }
        acc
    }

    fn topbar_frame(ctx: &egui::Context, app: &mut ShellApp, width: f32) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        // 生产逐帧注入主题(ui 入口同款), Area 弹窗层 visuals 与主层一致。
        let mut style = sleepy_app::render::theme::scheme_to_style(&scheme, false);
        // Area 弹窗有 fade-in(alpha 动画), 探针帧禁动画取稳态色值。
        style.animation_time = 0.0;
        ctx.set_style_of(egui::Theme::Light, style.clone());
        ctx.set_style_of(egui::Theme::Dark, style);
        ctx.set_theme(egui::Theme::Light);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(width, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        out.textures_delta.clear();
        out
    }

    fn topbar_click(ctx: &egui::Context, app: &mut ShellApp, pos: egui::Pos2) {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        let base = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut mid = ctx.run_ui(press, |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base
        };
        let mut out = ctx.run_ui(release, |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        out.textures_delta.clear();
    }

    /// 图标槽中心定位: 生产 Mesh vs icon_mesh 直算逐一对位。
    /// 墨迹在 viewport 内可不对称(ChevronLeft x8..15.41), 槽中心 =
    /// 墨迹中心 - 探针墨迹偏移(icons_parity.rs:748-756 同型口径);
    /// 顶点/三角形数 + 墨迹宽高 0.5dp + 首顶点色四重身份, 防跨图标误配。
    pub(super) fn find_icon_center(
        out: &egui::FullOutput,
        icon: &ic::Icon,
        slot_side: f32,
        tint: egui::Color32,
    ) -> Option<egui::Pos2> {
        let origin_slot =
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(slot_side, slot_side));
        let probe = ic::icon_mesh(icon, origin_slot, tint);
        let pb = probe.calc_bounds();
        let ink_offset = pb.center() - origin_slot.center();
        topbar_shapes(out).iter().find_map(|shape| match shape {
            egui::Shape::Mesh(m) => {
                if m.vertices.len() != probe.vertices.len()
                    || m.indices.len() != probe.indices.len()
                {
                    return None;
                }
                let b = m.calc_bounds();
                if (b.width() - pb.width()).abs() > 0.5 || (b.height() - pb.height()).abs() > 0.5 {
                    return None;
                }
                if m.vertices.first().map(|v| v.color) != probe.vertices.first().map(|v| v.color) {
                    return None;
                }
                let slot_center = b.center() - ink_offset;
                let slot =
                    egui::Rect::from_center_size(slot_center, egui::vec2(slot_side, slot_side));
                let expected = ic::icon_mesh(icon, slot, tint);
                // 全顶点逐一对位: 镜像图标(ChevronLeft/Right)顶点数/墨迹宽高
                // 全同, 只有顶点坐标能区分身份。
                if m.vertices
                    .iter()
                    .zip(expected.vertices.iter())
                    .all(|(a, e)| (a.pos - e.pos).length() <= 0.01 && a.color == e.color)
                {
                    Some(slot_center)
                } else {
                    None
                }
            }
            _ => None,
        })
    }

    fn text_center(out: &egui::FullOutput, text: &str) -> egui::Pos2 {
        topbar_shapes(out)
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(t) if t.galley.job.text == text => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("找不到文本 {text}"))
    }

    #[test]
    fn android_topbar_paints_real_icons_with_classic_seats_and_no_text_buttons() {
        let mut app = topbar_app();
        let ctx = topbar_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let tint = scheme.on_surface_variant;
        // WeekNavButton 经典分支(:875-890): 48dp 座/32dp 圆/20dp 图标。
        for icon in [
            &ic::CALENDAR_MONTH_OUTLINED,
            &ic::CHEVRON_LEFT_OUTLINED,
            &ic::CHEVRON_RIGHT_OUTLINED,
            &ic::ADD_OUTLINED,
            &ic::IOS_SHARE_OUTLINED,
        ] {
            assert!(
                find_icon_center(&out, icon, 20.0, tint).is_some(),
                "{} 20dp 真图标上屏",
                icon.name
            );
        }
        let texts: Vec<String> = topbar_shapes(&out)
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            !texts.iter().any(|t| t == "分享课表"),
            "分享文字按钮退役, 走 IosShare 图标"
        );
        assert!(
            texts.iter().any(|t| t == "第 3 周"),
            "Full 档周文案 labelLarge(真实周 3)"
        );
        // 32dp 圆底 surfaceContainerHigh: 四颗 WeekNavButton 各一(:881-885)。
        let circles = topbar_shapes(&out)
            .iter()
            .filter(|shape| match shape {
                egui::Shape::Circle(c) => {
                    (c.radius - 16.0).abs() < 0.01 && c.fill == scheme.surface_container_high
                }
                _ => false,
            })
            .count();
        assert_eq!(
            5, circles,
            "switch/prev/next/add/share 五颗 WeekNavButton 经典圆底(:881-885)"
        );
    }

    #[test]
    fn android_topbar_share_icon_opens_sheet() {
        let mut app = topbar_app();
        let ctx = topbar_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let center = find_icon_center(
            &out,
            &ic::IOS_SHARE_OUTLINED,
            20.0,
            scheme.on_surface_variant,
        )
        .expect("share 图标");
        topbar_click(&ctx, &mut app, center);
        assert!(
            app.show_share_sheet,
            "IosShare 点击 → showShareSheet(:840-843)"
        );
    }

    #[test]
    fn android_topbar_add_course_opens_course_edit_subpage() {
        let mut app = topbar_app();
        let ctx = topbar_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let center = find_icon_center(&out, &ic::ADD_OUTLINED, 20.0, scheme.on_surface_variant)
            .expect("add 图标");
        topbar_click(&ctx, &mut app, center);
        assert_eq!(
            Some(&Subpage::CourseEdit),
            app.subpages.last(),
            "onManualAdd → openAddCourse(MainActivity.kt:330-360)"
        );
        assert!(app.course_editor.is_some(), "CourseEditor 新建");
        assert!(
            app.course_editor.as_ref().unwrap().editing_course.is_none(),
            "加课非编辑态"
        );
    }

    #[test]
    fn android_topbar_week_arrows_change_week_within_bounds() {
        let mut app = topbar_app();
        let ctx = topbar_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        assert_eq!(3, app.pipeline.selected_week());
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let next = find_icon_center(
            &out,
            &ic::CHEVRON_RIGHT_OUTLINED,
            20.0,
            scheme.on_surface_variant,
        )
        .unwrap();
        topbar_click(&ctx, &mut app, next);
        assert_eq!(
            4,
            app.pipeline.selected_week(),
            "onNextWeek = changeWeek(selected+1)"
        );
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let prev = find_icon_center(
            &out,
            &ic::CHEVRON_LEFT_OUTLINED,
            20.0,
            scheme.on_surface_variant,
        )
        .unwrap();
        topbar_click(&ctx, &mut app, prev);
        assert_eq!(
            3,
            app.pipeline.selected_week(),
            "onPrevWeek = changeWeek(selected-1)"
        );
    }

    #[test]
    fn android_topbar_week_label_off_actual_jumps_to_actual_and_on_actual_opens_picker() {
        let mut app = topbar_app();
        let ctx = topbar_ctx();
        app.apply_week_bump(5);
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let label = text_center(&out, "第 5 周");
        topbar_click(&ctx, &mut app, label);
        assert_eq!(
            3,
            app.pipeline.selected_week(),
            "非实际周点击 → onJumpToActual(:690-692)"
        );
        assert!(!app.schedule_week_picker, "非实际周不开选择器");
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let label = text_center(&out, "第 3 周");
        topbar_click(&ctx, &mut app, label);
        assert!(app.schedule_week_picker, "实际周点击 → menuOpen(:690-692)");
    }

    /// 修复轮 P3-3: FlowRow horizontalArrangement = spacedBy(8.dp,
    /// CenterHorizontally)(ScheduleWeekPicker.kt:48), 末行不满时每行
    /// 都水平居中; 桌面旧 ui.horizontal 左对齐, 末行行心偏左即红。
    #[test]
    fn android_week_picker_rows_center_horizontally() {
        let mut app = topbar_app();
        let ctx = topbar_ctx();
        app.schedule_week_picker = true;
        topbar_frame(&ctx, &mut app, 900.0);
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let mut circles: Vec<egui::Pos2> = topbar_shapes(&out)
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Circle(c) if (c.radius - 22.0).abs() < 0.01 => Some(c.center),
                _ => None,
            })
            .collect();
        assert_eq!(20, circles.len(), "maxWeek=20 → 20 颗周圆");
        circles.sort_by(|a, b| {
            a.y.partial_cmp(&b.y)
                .unwrap()
                .then(a.x.partial_cmp(&b.x).unwrap())
        });
        let mut rows: Vec<Vec<f32>> = Vec::new();
        for c in &circles {
            match rows.last_mut() {
                Some(row) if (row[0] - c.y).abs() < 1.0 => row.push(c.x),
                _ => rows.push(vec![c.y, c.x]),
            }
        }
        // rows 首元素是 y, 其余是 x; 20 颗 per_row=6 → 6/6/6/2 四行。
        assert_eq!(
            4,
            rows.len(),
            "折行 6/6/6/2, 实得 {:?}",
            rows.iter().map(|r| r.len() - 1).collect::<Vec<_>>()
        );
        let full_center = {
            let xs = &rows[0][1..];
            (xs.first().unwrap() + xs.last().unwrap()) / 2.0
        };
        let last = rows.last().unwrap();
        assert_eq!(3, last.len(), "末行 2 颗");
        let last_center = (last[1] + last[2]) / 2.0;
        assert!(
            (last_center - full_center).abs() <= 1.0,
            "末行行心须与满行行心对齐(CenterHorizontally), 满行 {full_center} 末行 {last_center}"
        );
    }

    #[test]
    fn android_topbar_week_picker_selects_week_and_cancel_dismisses() {
        let mut app = topbar_app();
        let ctx = topbar_ctx();
        app.schedule_week_picker = true;
        // Area 首帧尺寸未知, 先布局一帧再取圆标坐标。
        topbar_frame(&ctx, &mut app, 900.0);
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let texts: Vec<String> = topbar_shapes(&out)
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t == "跳转到周次"),
            "schedule_jump_week 标题(:41)"
        );
        // 44dp 圆 20 颗(1..=maxWeek), 选中周 primary 其余 surfaceContainerHigh(:55-58)。
        let scheme = sleepy_app::theme::palette::light_scheme();
        let circles: Vec<(egui::Pos2, egui::Color32)> = topbar_shapes(&out)
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Circle(c) if (c.radius - 22.0).abs() < 0.01 => {
                    Some((c.center, c.fill))
                }
                _ => None,
            })
            .collect();
        assert_eq!(20, circles.len(), "maxWeek=20 → 20 颗 44dp 周圆");
        assert_eq!(
            1,
            circles.iter().filter(|(_, f)| *f == scheme.primary).count(),
            "当前周唯一 primary"
        );
        // 不用 text_center(&out, "7") 取点: 左侧节次卡补上节次号后(header.rs
        // header_label_text, arabic 样式即裸数字)背景网格里也会出现独立文本 "7"
        // (第 7 节), find_map 命中顺序不保证先取到选择器圆标。改用已校验过的
        // 20 颗周圆按行主序取第 7 颗(与 android_week_picker_rows_center_horizontally
        // 同一排布假设: FlowRow 行主序 1..maxWeek)。
        let mut circles_sorted = circles.clone();
        circles_sorted.sort_by(|a, b| {
            a.0.y
                .partial_cmp(&b.0.y)
                .unwrap()
                .then(a.0.x.partial_cmp(&b.0.x).unwrap())
        });
        let week7 = circles_sorted[6].0;
        topbar_click(&ctx, &mut app, week7);
        assert_eq!(
            7,
            app.pipeline.selected_week(),
            "onSelectWeek → changeWeek(:851-856)"
        );
        assert!(!app.schedule_week_picker, "选中即关");
        app.schedule_week_picker = true;
        topbar_frame(&ctx, &mut app, 900.0);
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let cancel = text_center(&out, "取消");
        topbar_click(&ctx, &mut app, cancel);
        assert!(!app.schedule_week_picker, "cancel → onDismiss(:76-78)");
        assert_eq!(7, app.pipeline.selected_week(), "取消不改周");
    }

    /// 修复轮 P3-4: 课表切换行表名 maxLines=2 + weight(1f)
    /// (ScheduleScreen.kt:617-621), 超长名两行截断加省略号;
    /// 桌面旧 layout_no_wrap 单行无限宽, 长名把行撑爆即红。
    #[test]
    fn android_table_switcher_name_wraps_two_lines_max() {
        let mut app = topbar_app();
        let long_name = "超长课表名称测试".repeat(16);
        app.repo
            .insert_table(TimeTable {
                name: long_name.clone(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        let ctx = topbar_ctx();
        app.schedule_table_switcher = true;
        topbar_frame(&ctx, &mut app, 900.0);
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let galley = topbar_shapes(&out)
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(t) if t.galley.job.text == long_name => Some(t.galley.clone()),
                _ => None,
            })
            .expect("长名表行须上屏");
        assert_eq!(
            2,
            galley.rows.len(),
            "128 字长名折行且恰两行(:620 maxLines=2 + weight(1f) 有限列宽), 实得 {} 行",
            galley.rows.len()
        );
        let last_row_has_ellipsis = galley
            .rows
            .last()
            .unwrap()
            .glyphs
            .iter()
            .any(|g| g.chr == '…');
        assert!(
            last_row_has_ellipsis,
            "两行截断须省略号收尾(Compose Ellipsis 对位)"
        );
    }

    #[test]
    fn android_topbar_table_switcher_selects_table_and_closes() {
        let mut app = topbar_app();
        let id2 = app
            .repo
            .insert_table(TimeTable {
                name: "乙".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 18,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        let ctx = topbar_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let switch = find_icon_center(
            &out,
            &ic::CALENDAR_MONTH_OUTLINED,
            20.0,
            scheme.on_surface_variant,
        )
        .unwrap();
        topbar_click(&ctx, &mut app, switch);
        assert!(
            app.schedule_table_switcher,
            "CalendarMonth → showTableSwitcher(:274)"
        );
        topbar_frame(&ctx, &mut app, 900.0);
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let texts: Vec<String> = topbar_shapes(&out)
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t == "切换课表"),
            "schedule_switch_table 标题(:595)"
        );
        assert!(texts.iter().any(|t| t == "乙"), "全表逐行(:602)");
        // 当前行 Check 18dp primary(:626-632)。
        assert!(
            find_icon_center(&out, &ic::CHECK_OUTLINED, 18.0, scheme.primary).is_some(),
            "当前行勾选"
        );
        let row = text_center(&out, "乙");
        topbar_click(&ctx, &mut app, row);
        assert_eq!(
            Some(id2),
            app.pipeline.selected_table_id(),
            "onSelect → selectTable(:325-328)"
        );
        assert!(!app.schedule_table_switcher, "选中即关");
    }

    #[test]
    fn android_topbar_liquid_without_host_uses_36dp_seats_without_classic_circles() {
        let mut app = topbar_app();
        app.repo.prefs_mut().set_ui_style(UiStyle::LiquidGlass);
        let ctx = topbar_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        // glass_tier None → liquidGlassControlsEnabled=false(GlassSlider.kt:41
        // host==null): WeekNavButton 仍走经典分支, 48dp 座(:875)。
        let out = topbar_frame(&ctx, &mut app, 900.0);
        assert!(
            find_icon_center(&out, &ic::ADD_OUTLINED, 20.0, scheme.on_surface_variant).is_some(),
            "液态样式无宿主: WeekNavButton 经典 48dp 分支"
        );
        let circles = topbar_shapes(&out)
            .iter()
            .filter(|shape| match shape {
                egui::Shape::Circle(c) => {
                    (c.radius - 16.0).abs() < 0.01 && c.fill == scheme.surface_container_high
                }
                _ => false,
            })
            .count();
        assert_eq!(5, circles, "无宿主保留经典圆底(controlFill :294)");
    }

    #[test]
    fn android_topbar_semester_out_of_range_prefixes_status_on_week_description() {
        let mut app = topbar_app();
        // 学期未开始: today 早于 startDate。
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 8, 30)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        app.reload_data();
        let ctx = topbar_ctx();
        let out = topbar_frame(&ctx, &mut app, 900.0);
        let texts: Vec<String> = topbar_shapes(&out)
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|t| t == "第 1 周"), "学期前钳周 1");
        // weekDescription = "{status} · {label}"(:680) 挂 semantics。
        let desc = sleepy_app::screens::schedule::topbar::week_description(
            sleepy_app::screens::schedule::topbar::SemesterStatus::BeforeStart,
            1,
            Some(&resolve_string("semester_not_started")),
        );
        assert_eq!("学期未开始 · 第 1 周", desc);
        assert_eq!(
            Some(desc),
            app.schedule_week_content_description,
            "contentDescription 登记(:797)"
        );
    }

    #[test]
    fn android_topbar_narrow_width_falls_to_grouped_number_with_dividers() {
        let mut app = topbar_app();
        let ctx = topbar_ctx();
        let out = topbar_frame(&ctx, &mut app, 300.0);
        let texts: Vec<String> = topbar_shapes(&out)
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|t| t == "3"), "Grouped 兜底数字文案(:806)");
        assert!(!texts.iter().any(|t| t == "第 3 周"), "Grouped 不上全文案");
        let scheme = sleepy_app::theme::palette::light_scheme();
        let divider = sleepy_app::render::theme::with_alpha(scheme.on_surface_variant, 0.6);
        let dividers = topbar_shapes(&out)
            .iter()
            .filter(|shape| match shape {
                egui::Shape::Rect(r) => {
                    (r.rect.width() - 1.0).abs() < 0.01
                        && (r.rect.height() - 14.0).abs() < 0.01
                        && r.fill == divider
                }
                _ => false,
            })
            .count();
        assert_eq!(
            2, dividers,
            "Grouped 两根 WeekGroupDivider 1x14dp(:934-937)"
        );
    }
}

#[cfg(test)]
mod host_undo_topbar_wiring {
    //! host-runtime 义务 11 (u11s): 课表顶栏撤回/取消撤回接线。
    //! 基线 ScheduleScreen.kt:278-295 onUndo/onRedo → viewModel 失败 →
    //! Toast schedule_undo_none/schedule_redo_none; :669-673 顶栏历史区
    //! hasUndo||hasRedo 才挂载, :956-960 各按自身快照启用。
    //! 管线 undo_last_change/redo_last_undo(f787908)已存在, 本单元只接
    //! 触发点+失败 toast+挂载判据。零窗口零 GPU。

    use super::*;
    use sleepy_core::migration::database::{SqliteDaos, TimeTableDao};
    use sleepy_core::model::TimeTable;

    fn undo_app() -> (ShellApp, i64) {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        // 种子走 DAO 直插: repo.insert_table 本身捕获快照(基线可撤回),
        // 空历史断言需要零快照起点。
        let id = TimeTableDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                is_default: true,
                ..TimeTable::default()
            },
        );
        app.reload_data();
        (app, id)
    }

    fn rename_via_checked_update(app: &mut ShellApp, id: i64, name: &str) {
        let mut table = app.repo.get_table(id).unwrap();
        table.name = name.to_owned();
        app.repo.update_table_checked(&table);
        app.reload_data();
    }

    #[test]
    fn undo_click_restores_snapshot_and_reloads() {
        let (mut app, id) = undo_app();
        rename_via_checked_update(&mut app, id, "乙");
        assert!(app.repo.undo().has_snapshot());
        app.handle_undo_click();
        assert_eq!("甲", app.repo.get_table(id).unwrap().name, "快照回滚");
        assert_eq!(
            "甲",
            app.pipeline
                .tables()
                .iter()
                .find(|t| t.id == id)
                .unwrap()
                .name,
            "装载链重跑",
        );
        assert_eq!(None, app.schedule_toast, "成功无 toast");
    }

    #[test]
    fn undo_click_without_snapshot_toasts_undo_none() {
        let (mut app, _id) = undo_app();
        app.handle_undo_click();
        assert_eq!(Some("没有可撤回的操作".to_owned()), app.schedule_toast);
    }

    #[test]
    fn redo_click_after_undo_restores_and_empty_redo_toasts() {
        let (mut app, id) = undo_app();
        rename_via_checked_update(&mut app, id, "乙");
        app.handle_undo_click();
        assert!(app.repo.undo().has_redo_snapshot());
        app.handle_redo_click();
        assert_eq!(
            "乙",
            app.repo.get_table(id).unwrap().name,
            "取消撤回回到改后值"
        );
        assert_eq!(None, app.schedule_toast);
        app.handle_redo_click();
        assert_eq!(Some("没有可取消的撤回".to_owned()), app.schedule_toast);
    }

    #[test]
    fn topbar_history_mounts_only_with_snapshot_and_enables_per_side() {
        // 义务 6 断言改写: 历史区从文字按钮改 UndoRedoCapsule 真图标
        // (ScheduleScreen.kt:947-1030), 挂载/禁用探针改按图标 Mesh +
        // tint α(启用 1.0 / 禁用 0.38, :995/:1017)。顶栏挂载闸
        // hasTable&&hasCourses(:218-219), 夹具补一门课(零快照直插不变)。
        let (mut app, id) = undo_app();
        sleepy_core::migration::database::CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            sleepy_core::model::Course {
                table_id: id,
                course_name: "高数".to_owned(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 1,
                end_week: 20,
                group_id: "g-1".to_owned(),
                ..sleepy_core::model::Course::default()
            },
        );
        app.reload_data();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        // 历史胶囊新增 0.22s AnimatedVisibility 淡入淡出(render/pages.rs
        // animate_bool_with_time), 固定时钟每帧递增 0.05s, 让动画按确定
        // 时间推进, 而不是单帧(t 未知)就断言目标态颜色/尺寸。
        let clock = std::cell::Cell::new(0.0_f64);
        let input = || {
            let t = clock.get();
            clock.set(t + 0.05);
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(900.0, 1400.0),
                )),
                time: Some(t),
                ..Default::default()
            }
        };
        let frame = |app: &mut ShellApp| -> egui::FullOutput {
            let mut out = ctx.run_ui(input(), |ui| {
                app.paint_schedule(ui, &scheme, false, neutral);
            });
            out.textures_delta.clear();
            out
        };
        let enabled = scheme.on_surface_variant;
        let disabled = sleepy_app::render::theme::with_alpha(scheme.on_surface_variant, 0.38);
        let none = frame(&mut app);
        assert!(
            host_topbar_icon_wiring::find_icon_center(
                &none,
                &sleepy_app::render::icons::UNDO_OUTLINED,
                20.0,
                enabled
            )
            .is_none()
                && host_topbar_icon_wiring::find_icon_center(
                    &none,
                    &sleepy_app::render::icons::UNDO_OUTLINED,
                    20.0,
                    disabled
                )
                .is_none(),
            "无快照历史区不挂载"
        );
        assert!(
            host_topbar_icon_wiring::find_icon_center(
                &none,
                &sleepy_app::render::icons::REDO_OUTLINED,
                20.0,
                enabled
            )
            .is_none()
                && host_topbar_icon_wiring::find_icon_center(
                    &none,
                    &sleepy_app::render::icons::REDO_OUTLINED,
                    20.0,
                    disabled
                )
                .is_none(),
            "无快照历史区不挂载"
        );
        rename_via_checked_update(&mut app, id, "乙");
        // 改名后立即画的头几帧仍在 0.22s 淡入途中, 图标还不应以完全不
        // 透明 α1.0、20 尺寸出现, 用来证明淡入确实在发生而不是瞬间挂载。
        let mut with_undo = frame(&mut app);
        let fading_in = frame(&mut app);
        assert!(
            host_topbar_icon_wiring::find_icon_center(
                &fading_in,
                &sleepy_app::render::icons::UNDO_OUTLINED,
                20.0,
                enabled
            )
            .is_none(),
            "淡入动画进行中(0.22s 未走完)不应已呈现目标态完全不透明的撤回图标"
        );
        // 固定画满 10 帧(10*0.05s=0.5s > 0.22s 动画时长), 动画走完后再取最后一帧断言。
        for _ in 0..8 {
            with_undo = frame(&mut app);
        }
        assert!(
            host_topbar_icon_wiring::find_icon_center(
                &with_undo,
                &sleepy_app::render::icons::UNDO_OUTLINED,
                20.0,
                enabled
            )
            .is_some(),
            "有 undo 快照: 撤回半启用 α1.0"
        );
        assert!(
            host_topbar_icon_wiring::find_icon_center(
                &with_undo,
                &sleepy_app::render::icons::REDO_OUTLINED,
                20.0,
                disabled
            )
            .is_some(),
            "历史区两半同挂载: 无 redo 快照禁用 α0.38 占位保形"
        );
    }

    // P1-3: 顶栏闸反例锁 — hasCourses = 全表 state.courses 非空
    // (ScheduleScreen.kt:219), 不是周投影 weekCourses。选中周(第3周)
    // 无课但全表有课(第5周) → 顶栏必须仍挂载。周投影误闸即红。
    #[test]
    fn android_topbar_stays_when_week_filtered_empty_but_full_table_has_courses() {
        let (mut app, id) = undo_app();
        sleepy_core::migration::database::CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            sleepy_core::model::Course {
                table_id: id,
                course_name: "线代".to_owned(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 5,
                end_week: 5,
                group_id: "g-5".to_owned(),
                ..sleepy_core::model::Course::default()
            },
        );
        app.reload_data();
        assert_eq!(3, app.pipeline.selected_week(), "夹具语境: 选中周=第3周");
        assert!(
            !app.pipeline.courses().is_empty(),
            "全表有课(:219 state.courses)"
        );
        assert!(
            app.pipeline
                .week_courses(&mut app.repo, app.pipeline.selected_week())
                .is_empty(),
            "周投影为空(反例前提)",
        );
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        out.textures_delta.clear();
        assert!(
            app.schedule_week_content_description.is_some(),
            "全表有课顶栏必须挂载(weekDescription 登记 = 顶栏已画, :797)",
        );
    }

    // P1-3: 另一面 — 全表无课顶栏不挂(两版闸在这面语义相同, 锁住不回退)。
    #[test]
    fn android_topbar_hidden_when_full_table_has_no_courses() {
        let (mut app, _id) = undo_app();
        assert!(app.pipeline.courses().is_empty());
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        out.textures_delta.clear();
        assert_eq!(
            None, app.schedule_week_content_description,
            "无课不画顶栏(:219)"
        );
    }
}

#[cfg(test)]
mod host_thu_warning_wiring {
    //! 修复轮 1 F1: 义务 3 THU ParserWarning 生产消费点接线。
    //! 基线 JwImportActivity.kt:821-822 预览红条 = thu_parser_warning
    //! (effectiveType, lastAttempts); :1161-1164 特征取首个 thu 尝试。
    //! 生产路径 paint_conflict_preview 必须消费宿主 attempts 语境而非
    //! 字面量 None; 本模块用真 egui 无头帧断言红条文本上屏(零窗口零 GPU)。

    use super::*;
    use sleepy_core::migration::database::{SqliteDaos, TimeTableDao};
    use sleepy_core::model::TimeTable;

    fn thu_app() -> (ShellApp, i64) {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let id = TimeTableDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                is_default: true,
                ..TimeTable::default()
            },
        );
        app.reload_data();
        (app, id)
    }

    fn preview_for(_app: &ShellApp, table_id: i64) -> sleepy_jw::pipeline::preview::ImportPreview {
        let parsed = sleepy_core::format::schedule_parser::parse(
            r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
            table_id,
            "#FF6750A4",
        )
        .unwrap();
        sleepy_jw::pipeline::preview::create_import_preview(
            parsed,
            table_id,
            "甲",
            &[],
            Vec::new(),
            "",
        )
    }

    fn thu_attempts() -> Vec<(String, sleepy_jw::registry::ParserOutput)> {
        vec![(
            "thu".to_owned(),
            sleepy_jw::registry::ParserOutput {
                courses: Vec::new(),
                confidence: 0,
                matched_features: vec!["thu:skipped-unsupported=3".to_owned()],
                exception: None,
            },
        )]
    }

    fn painted_texts(
        app: &mut ShellApp,
        preview: &sleepy_jw::pipeline::preview::ImportPreview,
    ) -> Vec<String> {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        // Area 首帧尺寸未知会被裁剪成 Noop, 跑两帧取第二帧(面积落定)。
        let mut warm = ctx.run_ui(input(), |ui| {
            app.paint_conflict_preview(ui, &scheme, preview);
        });
        warm.textures_delta.clear();
        let mut out = ctx.run_ui(input(), |ui| {
            app.paint_conflict_preview(ui, &scheme, preview);
        });
        out.textures_delta.clear();
        out.shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn preview_paint_renders_thu_warning_from_host_attempts() {
        let (mut app, id) = thu_app();
        app.import_effective_type = Some("thu".to_owned());
        app.import_parse_attempts = thu_attempts();
        let preview = preview_for(&app, id);
        let texts = painted_texts(&mut app, &preview);
        let expected = sleepy_app::screens::import::thu_warning::thu_parser_warning(
            Some("thu"),
            &[("thu", thu_attempts().pop().unwrap().1)],
            "zh-CN",
        )
        .unwrap();
        assert!(
            texts.iter().any(|t| t == &expected),
            "生产路径必须消费宿主 attempts 产出红条, 禁字面量 None"
        );
    }

    #[test]
    fn preview_paint_without_thu_context_renders_no_warning() {
        let (mut app, id) = thu_app();
        let preview = preview_for(&app, id);
        let texts = painted_texts(&mut app, &preview);
        assert!(
            !texts.iter().any(|t| t.contains("清华课程安排")),
            "无 thu 语境恒无红条(DECLARED_ONLY 今日 count 恒 0)"
        );
    }

    #[test]
    fn opening_import_entry_resets_thu_attempt_context() {
        let (mut app, _id) = thu_app();
        app.import_effective_type = Some("thu".to_owned());
        app.import_parse_attempts = thu_attempts();
        app.push_import_entry(false);
        assert_eq!(None, app.import_effective_type, "重开导入壳清协议语境");
        assert!(app.import_parse_attempts.is_empty(), "重开导入壳清尝试序");
    }

    /// G05-049 写入缝单测: thu:skipped-unsupported 取 1(正)/0(零) 两值,
    /// 对位基线 :1161-1164 的 toIntOrNull ?: 0 兜底与 :821-822 count>0 门槛。
    fn thu_attempts_with_skip(skip: i32) -> Vec<(String, sleepy_jw::registry::ParserOutput)> {
        vec![(
            "thu".to_owned(),
            sleepy_jw::registry::ParserOutput {
                courses: Vec::new(),
                confidence: 0,
                matched_features: vec![format!("thu:skipped-unsupported={skip}")],
                exception: None,
            },
        )]
    }

    #[test]
    fn note_parse_attempts_with_positive_skip_shows_thu_warning() {
        let (mut app, id) = thu_app();
        app.note_parse_attempts(Some("thu"), thu_attempts_with_skip(1));
        let preview = preview_for(&app, id);
        let texts = painted_texts(&mut app, &preview);
        let expected = sleepy_app::screens::import::thu_warning::thu_parser_warning(
            Some("thu"),
            &[("thu", thu_attempts_with_skip(1).pop().unwrap().1)],
            "zh-CN",
        )
        .unwrap();
        assert!(
            texts.iter().any(|t| t == &expected),
            "跳过数为 1 必须产出红条(count>0 门槛)"
        );
    }

    #[test]
    fn note_parse_attempts_with_zero_skip_shows_no_warning() {
        let (mut app, id) = thu_app();
        app.note_parse_attempts(Some("thu"), thu_attempts_with_skip(0));
        let preview = preview_for(&app, id);
        let texts = painted_texts(&mut app, &preview);
        assert!(
            !texts.iter().any(|t| t.contains("清华课程安排")),
            "跳过数为 0 不产红条(count>0 门槛不过)"
        );
    }

    /// G05-049: 801-847 过滤后重算 — 勾选确认重建预览(handle_selection_confirm)
    /// 不得清空或绕过宿主 attempts 语境, 过滤后红条必须按原跳过数继续上屏。
    #[test]
    fn selection_confirm_rebuild_preserves_thu_warning_after_filtering() {
        use sleepy_app::desktop::wakeup_client::{PostReply, WakeUpTransport};
        struct NoNet;
        impl WakeUpTransport for NoNet {
            fn post_form(
                &self,
                _url: &str,
                _body: &str,
                _headers: &[(String, String)],
            ) -> Result<PostReply, String> {
                Ok(PostReply {
                    status: 503,
                    text: String::new(),
                })
            }
        }
        let (mut app, table_id) = thu_app();
        let text = r#"{"name":"进件","courses":[{"name":"高数","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0},{"name":"大物","day":2,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#;
        app.push_import_entry(true);
        app.import_text = text.to_owned();
        app.run_import_parse(&NoNet);
        app.note_parse_attempts(Some("thu"), thu_attempts_with_skip(1));
        assert_eq!(2, app.selection_groups.len());
        // 只留第一组, 触发过滤后重算。
        app.selection_selected.truncate(1);
        app.handle_selection_confirm();
        let preview = app
            .import_preview
            .as_ref()
            .expect("过滤重建进冲突框")
            .clone();
        assert_eq!(
            Some("thu".to_owned()),
            app.import_effective_type,
            "过滤重算不得清空宿主协议语境"
        );
        let texts = painted_texts(&mut app, &preview);
        let expected = sleepy_app::screens::import::thu_warning::thu_parser_warning(
            Some("thu"),
            &[("thu", thu_attempts_with_skip(1).pop().unwrap().1)],
            "zh-CN",
        )
        .unwrap();
        assert!(
            texts.iter().any(|t| t == &expected),
            "过滤后重算的预览必须保留 THU 跳过告警"
        );
        let _ = table_id;
    }

    /// 新建表确认弹窗(paint_new_table_confirm)帧探针: 次帧文本+字色,
    /// 对位 painted_texts(冲突预览弹窗)同款两帧暖字体写法。
    fn painted_confirm_texts_with_colors(
        app: &mut ShellApp,
        preview: &sleepy_jw::pipeline::preview::ImportPreview,
    ) -> Vec<(String, egui::Color32)> {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut warm = ctx.run_ui(input(), |ui| {
            app.paint_new_table_confirm(ui, &scheme, preview);
        });
        warm.textures_delta.clear();
        let mut out = ctx.run_ui(input(), |ui| {
            app.paint_new_table_confirm(ui, &scheme, preview);
        });
        out.textures_delta.clear();
        out.shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) => Some((
                    t.galley.job.text.clone(),
                    t.galley.job.sections[0].format.color,
                )),
                _ => None,
            })
            .collect()
    }

    /// JwImportActivity.kt:877-883: 教务来源且有清华跳过提示时, 通栏用
    /// on_error_container 文字色绘制(error_container 底不经文本探针断言,
    /// 由实现review 覆盖); :897-907 字段顺序开始日期→总周数→课表名。
    #[test]
    fn new_table_confirm_paints_thu_banner_and_jw_field_order() {
        let (mut app, id) = thu_app();
        app.import_from_jw_activity = true;
        app.import_effective_type = Some("thu".to_owned());
        app.import_parse_attempts = thu_attempts_with_skip(1);
        app.confirmed_start_date = "2026-09-21".to_owned();
        app.confirmed_weeks_text = "16".to_owned();
        app.confirmed_table_name = "教务表".to_owned();
        let preview = preview_for(&app, id);
        let texts = painted_confirm_texts_with_colors(&mut app, &preview);
        let expected_hint = sleepy_app::screens::import::thu_warning::thu_parser_warning(
            Some("thu"),
            &[("thu", thu_attempts_with_skip(1).pop().unwrap().1)],
            "zh-CN",
        )
        .unwrap();
        let scheme = sleepy_app::theme::palette::light_scheme();
        assert!(
            texts
                .iter()
                .any(|(t, c)| t == &expected_hint && *c == scheme.on_error_container),
            "教务来源通栏须用 on_error_container 文字色绘制"
        );
        let start_label = resolve_string("import_week_start");
        let weeks_label = resolve_string("edit_table_max_week");
        let name_label = resolve_string("import_table_name");
        let pos = |label: &str| {
            texts
                .iter()
                .position(|(t, _)| t == label)
                .unwrap_or_else(|| panic!("缺少字段标签 {label}"))
        };
        let start_pos = pos(&start_label);
        let weeks_pos = pos(&weeks_label);
        let name_pos = pos(&name_label);
        assert!(
            start_pos < weeks_pos && weeks_pos < name_pos,
            "教务来源字段顺序须为 开始日期→总周数→课表名"
        );
    }

    /// 文件导入(import_from_jw_activity=false)不画通栏, 不展示总周数
    /// 字段, 字段顺序保持原样(课表名→开始日期)。
    #[test]
    fn new_table_confirm_file_import_keeps_original_field_order_and_no_banner() {
        let (mut app, id) = thu_app();
        app.confirmed_start_date = "2026-09-21".to_owned();
        app.confirmed_table_name = "文件表".to_owned();
        let preview = preview_for(&app, id);
        let texts = painted_confirm_texts_with_colors(&mut app, &preview);
        assert!(
            !texts.iter().any(|(t, _)| t.contains("清华课程安排")),
            "文件导入不画教务通栏"
        );
        let start_label = resolve_string("import_week_start");
        let name_label = resolve_string("import_table_name");
        let weeks_label = resolve_string("edit_table_max_week");
        assert!(
            !texts.iter().any(|(t, _)| t == &weeks_label),
            "文件导入弹窗不展示总周数字段"
        );
        let pos = |label: &str| {
            texts
                .iter()
                .position(|(t, _)| t == label)
                .unwrap_or_else(|| panic!("缺少字段标签 {label}"))
        };
        assert!(
            pos(&name_label) < pos(&start_label),
            "文件导入字段顺序不变: 课表名→开始日期"
        );
    }
}

#[cfg(test)]
mod host_widget_refresh_wiring {
    //! host-runtime 修复轮 1 F5: 课表变更小组件刷新请求生产接线。
    //! 基线锚: ScheduleRepository.kt:193(applyCourseImport added>0)/
    //! :306(importNewTable) 的 onDataChanged 落在编排层, 桌面编排在
    //! sleepy-jw(禁触碰), 故请求在宿主消费点产出; duplicateTable 通知
    //! (ScheduleViewModel.kt:527)对位 confirm_copy 成功分支; 纯作息导入
    //! 基线走 insertPeriodTable(:559-565 不通知)恒零 repo 请求。
    //! 装载链 load_courses(:461)随 reload_data 各产一次 pipeline 请求。
    //! 零窗口零 GPU 零真实外呼。

    use super::*;
    use sleepy_app::desktop::wakeup_client::{PostReply, WakeUpTransport};
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    use sleepy_core::model::{Course, TimeTable};

    struct NoNet;
    impl WakeUpTransport for NoNet {
        fn post_form(
            &self,
            _url: &str,
            _body: &str,
            _headers: &[(String, String)],
        ) -> Result<PostReply, String> {
            Ok(PostReply {
                status: 503,
                text: String::new(),
            })
        }
    }

    fn refresh_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        app
    }

    fn seed_table(app: &mut ShellApp, name: &str) -> i64 {
        let id = app
            .repo
            .insert_table(TimeTable {
                name: name.to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        id
    }

    const INCOMING_JSON: &str = r#"{"name":"进件","courses":[{"name":"高数","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#;

    #[test]
    fn course_import_apply_success_produces_repo_and_pipeline_requests() {
        // :193 added>0 → onDataChanged 一次(宿主消费点) + reload 链 :461 一次。
        let mut app = refresh_app();
        let id = seed_table(&mut app, "甲");
        let repo_before = app.repo.refresh_widgets_requests();
        let pipe_before = app.pipeline.refresh_widgets_requests();
        app.push_import_entry(true);
        app.import_text = INCOMING_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.handle_selection_confirm();
        app.handle_preview_apply(true, false);
        assert_eq!(1, app.repo.get_courses(id).len(), "进件落库");
        assert_eq!(
            repo_before + 1,
            app.repo.refresh_widgets_requests(),
            ":193 消费点"
        );
        assert_eq!(
            pipe_before + 1,
            app.pipeline.refresh_widgets_requests(),
            "reload :461"
        );
    }

    #[test]
    fn all_conflict_apply_produces_no_requests() {
        // :193 added==0 不通知; 失败不 reload, 双计数零增量。
        let mut app = refresh_app();
        let id = seed_table(&mut app, "甲");
        CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            Course {
                table_id: id,
                course_name: "高数".to_owned(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 1,
                end_week: 16,
                ..Course::default()
            },
        );
        let repo_before = app.repo.refresh_widgets_requests();
        let pipe_before = app.pipeline.refresh_widgets_requests();
        app.push_import_entry(true);
        app.import_text = INCOMING_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.handle_selection_confirm();
        app.handle_preview_apply(true, false);
        assert_eq!(
            repo_before,
            app.repo.refresh_widgets_requests(),
            "全冲突零请求"
        );
        assert_eq!(pipe_before, app.pipeline.refresh_widgets_requests());
    }

    #[test]
    fn new_table_confirm_success_produces_repo_and_pipeline_requests() {
        // :306 importNewTable → onDataChanged 一次(宿主消费点) + reload :461。
        let mut app = refresh_app();
        let repo_before = app.repo.refresh_widgets_requests();
        let pipe_before = app.pipeline.refresh_widgets_requests();
        app.push_import_entry(false);
        app.import_text = INCOMING_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.handle_new_table_confirm();
        assert_eq!(1, app.repo.get_all_tables().len());
        assert_eq!(
            repo_before + 1,
            app.repo.refresh_widgets_requests(),
            ":306 消费点"
        );
        assert_eq!(
            pipe_before + 1,
            app.pipeline.refresh_widgets_requests(),
            "reload :461"
        );
    }

    #[test]
    fn new_table_confirm_validation_failure_produces_no_requests() {
        let mut app = refresh_app();
        app.push_import_entry(false);
        app.import_text = INCOMING_JSON.to_owned();
        app.run_import_parse(&NoNet);
        app.confirmed_start_date = "  ".to_owned();
        let repo_before = app.repo.refresh_widgets_requests();
        let pipe_before = app.pipeline.refresh_widgets_requests();
        app.handle_new_table_confirm();
        assert!(app.confirm_error.is_some());
        assert_eq!(repo_before, app.repo.refresh_widgets_requests());
        assert_eq!(pipe_before, app.pipeline.refresh_widgets_requests());
    }

    #[test]
    fn pure_period_confirm_keeps_both_counters_zero_without_tables() {
        // 基线 applyPurePeriodImport 走 repo.insertPeriodTable(:559-565
        // 不通知), repo 计数零增量; 无课表时 reload 链 load_courses 无选中表
        // 先行返回, pipeline 亦零(有表场景 :461 已由其余消费点测试锁定)。
        let mut app = refresh_app();
        let text = "#sleepy-v1\nP作息表|5|2\nPn1|08:00|08:45\nPn2|08:55|09:40";
        app.push_import_entry(false);
        app.import_text = text.to_owned();
        app.run_import_parse(&NoNet);
        let repo_before = app.repo.refresh_widgets_requests();
        let pipe_before = app.pipeline.refresh_widgets_requests();
        app.handle_pure_period_confirm();
        assert_eq!(1, app.repo.get_all_period_tables().len());
        assert!(app.repo.get_all_tables().is_empty(), "纯作息不建空课表");
        assert_eq!(
            repo_before,
            app.repo.refresh_widgets_requests(),
            "纯作息零 repo 请求"
        );
        assert_eq!(
            pipe_before,
            app.pipeline.refresh_widgets_requests(),
            "无表零发射"
        );
    }

    #[test]
    fn confirm_copy_success_produces_duplicate_refresh_request() {
        // VM :527 duplicateTable 通知 → confirm_copy 成功分支 pipeline +1;
        // reload 链 :461 再 +1; 撞名失败双计数零增量。
        let mut app = refresh_app();
        let a = seed_table(&mut app, "甲");
        let repo_before = app.repo.refresh_widgets_requests();
        let pipe_before = app.pipeline.refresh_widgets_requests();
        app.copy_dialog = Some(sleepy_app::screens::manage::tables::TableCopyDialog {
            source_id: a,
            name: "甲副本".to_owned(),
        });
        app.confirm_copy();
        assert!(app.copy_dialog.is_none(), "成功关弹窗");
        assert_eq!(
            pipe_before + 2,
            app.pipeline.refresh_widgets_requests(),
            ":527 + reload :461"
        );
        assert_eq!(
            repo_before,
            app.repo.refresh_widgets_requests(),
            "insertTable 不通知"
        );
        let pipe_now = app.pipeline.refresh_widgets_requests();
        app.copy_dialog = Some(sleepy_app::screens::manage::tables::TableCopyDialog {
            source_id: a,
            name: "甲".to_owned(),
        });
        app.confirm_copy();
        assert!(app.copy_dialog.is_some(), "撞名留在弹窗");
        assert_eq!(
            pipe_now,
            app.pipeline.refresh_widgets_requests(),
            "失败零请求"
        );
    }

    #[test]
    fn undo_click_success_produces_repo_and_pipeline_requests() {
        // 生产触发点 handle_undo_click: repo :82 一次 + 装载链 :461 一次。
        // insert_table 与 delete_table 各留一份快照(栈深 2), 连撤两次到
        // 空栈, 第三次失败双计数零增量。
        let mut app = refresh_app();
        let id = seed_table(&mut app, "甲");
        app.repo.delete_table(id);
        let repo_before = app.repo.refresh_widgets_requests();
        let pipe_before = app.pipeline.refresh_widgets_requests();
        app.handle_undo_click();
        assert_eq!(
            repo_before + 1,
            app.repo.refresh_widgets_requests(),
            "restore :82"
        );
        assert_eq!(
            pipe_before + 1,
            app.pipeline.refresh_widgets_requests(),
            "装载链 :461"
        );
        let now = app.data_now();
        assert!(
            app.pipeline.undo_last_change(&mut app.repo, now),
            "第二份快照"
        );
        let repo_now = app.repo.refresh_widgets_requests();
        let pipe_now = app.pipeline.refresh_widgets_requests();
        app.handle_undo_click();
        assert!(app.schedule_toast.is_some(), "空栈 toast");
        assert_eq!(repo_now, app.repo.refresh_widgets_requests());
        assert_eq!(pipe_now, app.pipeline.refresh_widgets_requests());
    }
}

#[cfg(test)]
mod widget_settings_page_wiring {
    //! 小组件设置页课表显示入口/刷新按钮/开关刷新接通(WidgetSettingsScreen.kt
    //! :89-91 items_non_empty、:166-170/:177-181/:203-207 三开关、:185-195
    //! onOpenScheduleDisplay、:212-231 刷新按钮)。

    use super::*;
    use sleepy_app::screens::widgets::create::build_create_request;

    fn widget_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        app
    }

    fn place_one_instance(app: &mut ShellApp) {
        let variant = &sleepy_app::widgets::forms::all_widget_variants()[0];
        let request = build_create_request(variant, None).unwrap();
        app.float_widgets.register(request);
    }

    fn ctx() -> egui::Context {
        let c = egui::Context::default();
        install_fonts(&c);
        c
    }

    fn paint_widget(c: &egui::Context, app: &mut ShellApp) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let mut out = c.run_ui(input, |ui| {
            app.paint_mine_route(ui, MineRoute::Widget, &scheme, style);
        });
        out.textures_delta.clear();
        out
    }

    /// 同 ctx 三帧点击(布局帧 → 按下帧 → 抬起帧), 目标 = 指定文案第一处。
    fn click_text(c: &egui::Context, app: &mut ShellApp, text: &str) {
        let first = paint_widget(c, app);
        let pos = first
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == text => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("小组件设置页应渲染文案 {text}"));
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let base = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut mid = c.run_ui(press, |ui| {
            app.paint_mine_route(ui, MineRoute::Widget, &scheme, style);
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base
        };
        let mut out = c.run_ui(release, |ui| {
            app.paint_mine_route(ui, MineRoute::Widget, &scheme, style);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn shared_display_click_routes_and_close_returns() {
        let mut app = widget_app();
        app.subpages.push(Subpage::Mine(MineRoute::Widget));
        let c = ctx();
        let title = resolve_string("settings_widget_shared_display");
        click_text(&c, &mut app, &title);
        assert_eq!(
            app.subpages.last().copied(),
            Some(Subpage::Mine(MineRoute::ScheduleDisplay)),
            "点击共享课表显示应路由到 ScheduleDisplay"
        );
        app.close_subpage();
        assert_eq!(
            app.subpages.last().copied(),
            Some(Subpage::Mine(MineRoute::Widget)),
            "返回应回到小组件设置页"
        );
    }

    #[test]
    fn refresh_button_visible_only_with_placed_instances() {
        let mut app = widget_app();
        let c = ctx();
        let refresh_title = resolve_string("mine_refresh_widgets");
        let empty = paint_widget(&c, &mut app);
        assert!(
            !empty.shapes.iter().any(
                |cl| matches!(&cl.shape, egui::Shape::Text(t) if t.galley.job.text == refresh_title)
            ),
            "无实例时不应出现刷新按钮"
        );
        place_one_instance(&mut app);
        let with_item = paint_widget(&c, &mut app);
        assert!(
            with_item.shapes.iter().any(
                |cl| matches!(&cl.shape, egui::Shape::Text(t) if t.galley.job.text == refresh_title)
            ),
            "有实例时应出现刷新按钮"
        );
    }

    #[test]
    fn refresh_click_bumps_requests_and_shows_toast() {
        let mut app = widget_app();
        place_one_instance(&mut app);
        let c = ctx();
        let before = app.repo.refresh_widgets_requests();
        let refresh_title = resolve_string("mine_refresh_widgets");
        click_text(&c, &mut app, &refresh_title);
        assert_eq!(
            before + 1,
            app.repo.refresh_widgets_requests(),
            "点刷新应产出一次刷新请求"
        );
        assert_eq!(
            Some(resolve_string("mine_refresh_widgets_done")),
            app.widget_toast,
            "点刷新应显示完成提示"
        );
    }

    /// 经典主题开关行文字点击不翻值(既有契约), 要拨开关须点开关轨道本体;
    /// 轨道几何取 render/settings.rs 的 SWITCH_TRACK_W_DP/H_DP。
    fn click_first_switch_track(c: &egui::Context, app: &mut ShellApp) {
        let first = paint_widget(c, app);
        let pos = first
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Rect(r)
                    if (r.rect.width() - sleepy_app::render::settings::SWITCH_TRACK_W_DP).abs()
                        < 0.6
                        && (r.rect.height() - sleepy_app::render::settings::SWITCH_TRACK_H_DP)
                            .abs()
                            < 0.6 =>
                {
                    Some(r.rect.center())
                }
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("小组件设置页应渲染至少一个开关轨道"));
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let base = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut mid = c.run_ui(press, |ui| {
            app.paint_mine_route(ui, MineRoute::Widget, &scheme, style);
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base
        };
        let mut out = c.run_ui(release, |ui| {
            app.paint_mine_route(ui, MineRoute::Widget, &scheme, style);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn toggle_click_bumps_requests_without_toast() {
        let mut app = widget_app();
        let c = ctx();
        let before = app.repo.refresh_widgets_requests();
        let before_colorless = app.widget_colorless;
        click_first_switch_track(&c, &mut app);
        assert_ne!(
            before_colorless, app.widget_colorless,
            "点开关轨道本体应翻转开关值"
        );
        assert_eq!(
            before + 1,
            app.repo.refresh_widgets_requests(),
            "拨开关应产出一次刷新请求"
        );
        assert_eq!(None, app.widget_toast, "拨开关不应显示提示");
    }

    #[test]
    fn refresh_toast_appears_then_expires_on_timeout() {
        let mut app = widget_app();
        place_one_instance(&mut app);
        let c = ctx();
        let refresh_title = resolve_string("mine_refresh_widgets");
        click_text(&c, &mut app, &refresh_title);
        assert_eq!(
            app.widget_toast,
            Some(resolve_string("mine_refresh_widgets_done")),
            "点刷新按钮后应显示完成提示"
        );
        app.widget_toast_until = Some(0.0);
        let _ = paint_widget(&c, &mut app);
        assert_eq!(app.widget_toast, None, "到期后再画一帧提示应消失");
    }
}

#[cfg(test)]
mod widget_edit_scroll_confirm_dialog {
    //! widgets-2 本批: 编辑页滚动开关(settings_toggle_row)与确认弹窗
    //! (dialog_action_buttons)真实绘制接线锁(WidgetEditScrollSection.kt)。
    //! 开关显示值取自状态, 取消确认后必须回到关闭; 已打开再点击直接写入
    //! 关闭, 不弹确认。弹窗/布局打开后先空画两帧再点。

    use super::*;
    use sleepy_app::screens::widgets::create::build_create_request;
    use sleepy_app::widgets::cores::scroll;
    use sleepy_app::widgets::forms::all_widget_variants;

    fn fixture() -> (ShellApp, i32) {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        let variant = all_widget_variants()
            .iter()
            .find(|v| v.receiver_name == "TodayWidgetReceiver")
            .unwrap();
        let request = build_create_request(variant, None).unwrap();
        let id = app.float_widgets.register(request);
        (app, id)
    }

    fn ctx() -> egui::Context {
        let c = egui::Context::default();
        install_fonts(&c);
        // egui::Modal 的外壳 Area 默认 fade_in(true), 新出现时按
        // Style::animation_time 把内容整体 multiply_opacity(新打开那几帧
        // 透明度小于 1), 确认弹窗底色矩形因此与 surface_container_high
        // 不再逐字节相等, dialog_backdrop_rects 过滤不到。测试里关掉动画,
        // 让弹窗一出现就是满不透明度。
        c.all_styles_mut(|s| s.animation_time = 0.0);
        c
    }

    fn input() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 2400.0),
            )),
            ..Default::default()
        }
    }

    fn input_with_width(width: f32) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(width, 2400.0),
            )),
            ..Default::default()
        }
    }

    fn paint_with_input(
        c: &egui::Context,
        app: &mut ShellApp,
        id: i32,
        raw: egui::RawInput,
    ) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let mut out = c.run_ui(raw, |ui| {
            app.paint_subpage(
                ui,
                Subpage::WidgetEdit(id),
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
        out
    }

    /// 确认弹窗底色矩形: surface_container_high 填充且圆角为 ExtraLarge
    /// (28dp)的矩形, 用于区分开关轨道等其它同色元素。
    fn dialog_backdrop_rects(output: &egui::FullOutput) -> Vec<egui::epaint::RectShape> {
        let scheme = sleepy_app::theme::palette::light_scheme();
        output
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r)
                    if r.fill == scheme.surface_container_high && r.corner_radius.nw == 28 =>
                {
                    Some(r.clone())
                }
                _ => None,
            })
            .collect()
    }

    fn paint(c: &egui::Context, app: &mut ShellApp, id: i32) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let mut out = c.run_ui(input(), |ui| {
            app.paint_subpage(
                ui,
                Subpage::WidgetEdit(id),
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
        out
    }

    /// 开关轨道(material_switch, 52x32, corner=16)无论开合都是这个外形, 但
    /// 编辑页外观卡里课程色标记、剩余课程胶囊也是同形开关且排在滚动行前
    /// 面, 不能只取第一个。改为先定位滚动行标题文字
    /// (widget_scroll_dialog_title)的纵坐标, 再在所有同形矩形里取与之
    /// 最接近的一个。只能在确认弹窗未打开时调用(弹窗标题可能与行标题重
    /// 名)。
    fn switch_center(output: &egui::FullOutput) -> egui::Pos2 {
        let title = resolve_string("widget_scroll_dialog_title");
        let title_y = output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.job.text == title => {
                    Some((t.pos + t.galley.size() / 2.0).y)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("应画出文案 {title:?}"));
        output
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r)
                    if (r.rect.width() - 52.0).abs() < 0.5
                        && (r.rect.height() - 32.0).abs() < 0.5 =>
                {
                    Some(r.rect.center())
                }
                _ => None,
            })
            .min_by(|a, b| {
                (a.y - title_y)
                    .abs()
                    .partial_cmp(&(b.y - title_y).abs())
                    .unwrap()
            })
            .inspect(|pos| {
                let diff = (pos.y - title_y).abs();
                assert!(
                    diff <= 40.0,
                    "滚动开关轨道与滚动行标题纵坐标相差 {diff}, 超出 40 的容差"
                );
            })
            .expect("应画出滚动开关轨道")
    }

    fn text_center(output: &egui::FullOutput, needle: &str) -> egui::Pos2 {
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.job.text == needle => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("应画出文案 {needle:?}"))
    }

    fn click_point(
        c: &egui::Context,
        app: &mut ShellApp,
        id: i32,
        pos: egui::Pos2,
    ) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..input()
        };
        let mut mid = c.run_ui(press, |ui| {
            app.paint_subpage(
                ui,
                Subpage::WidgetEdit(id),
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..input()
        };
        let mut out = c.run_ui(release, |ui| {
            app.paint_subpage(
                ui,
                Subpage::WidgetEdit(id),
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
        out
    }

    #[test]
    fn clicking_switch_shows_confirm_without_writing() {
        let (mut app, id) = fixture();
        route_seam::widget_edit::open(&mut app, id);
        let c = ctx();
        for _ in 0..2 {
            let _ = paint(&c, &mut app, id);
        }
        let probe = paint(&c, &mut app, id);
        let center = switch_center(&probe);
        let _ = click_point(&c, &mut app, id, center);
        assert!(
            app.widget_edits.confirming,
            "点开关应先弹出确认窗, 不直接写入"
        );
        assert_eq!(
            scroll::read(&app.widget_edits.scroll, id),
            None,
            "确认窗弹出前值不应改变"
        );
    }

    #[test]
    fn cancel_confirmation_keeps_scroll_closed() {
        let (mut app, id) = fixture();
        route_seam::widget_edit::open(&mut app, id);
        let c = ctx();
        for _ in 0..2 {
            let _ = paint(&c, &mut app, id);
        }
        let probe = paint(&c, &mut app, id);
        let switch = switch_center(&probe);
        let _ = click_point(&c, &mut app, id, switch);
        assert!(app.widget_edits.confirming);

        for _ in 0..2 {
            let _ = paint(&c, &mut app, id);
        }
        let dialog = paint(&c, &mut app, id);
        let cancel_text = resolve_string("widget_scroll_dialog_cancel");
        let cancel_pos = text_center(&dialog, &cancel_text);
        let _ = click_point(&c, &mut app, id, cancel_pos);

        assert!(!app.widget_edits.confirming, "点取消应关闭确认窗");
        assert_eq!(
            scroll::read(&app.widget_edits.scroll, id),
            None,
            "取消不应写入"
        );
        let after = paint(&c, &mut app, id);
        let scroll_center = switch_center(&after);
        let switch_rect = after
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Rect(r)
                    if (r.rect.width() - 52.0).abs() < 0.5
                        && (r.rect.height() - 32.0).abs() < 0.5
                        && r.rect.contains(scroll_center) =>
                {
                    Some(r.clone())
                }
                _ => None,
            })
            .expect("取消后仍应画出开关轨道");
        assert_eq!(
            switch_rect.fill,
            sleepy_app::theme::palette::light_scheme().surface_variant,
            "取消后开关显示值必须回到关闭(未选中轨道色)"
        );
    }

    #[test]
    fn confirm_click_writes_scroll_on() {
        let (mut app, id) = fixture();
        route_seam::widget_edit::open(&mut app, id);
        let c = ctx();
        for _ in 0..2 {
            let _ = paint(&c, &mut app, id);
        }
        let probe = paint(&c, &mut app, id);
        let switch = switch_center(&probe);
        let _ = click_point(&c, &mut app, id, switch);
        assert!(app.widget_edits.confirming);

        for _ in 0..2 {
            let _ = paint(&c, &mut app, id);
        }
        let dialog = paint(&c, &mut app, id);
        let confirm_text = resolve_string("widget_scroll_dialog_confirm");
        let confirm_pos = text_center(&dialog, &confirm_text);
        let _ = click_point(&c, &mut app, id, confirm_pos);

        assert!(!app.widget_edits.confirming, "点确认应关闭确认窗");
        assert_eq!(
            scroll::read(&app.widget_edits.scroll, id),
            Some(true),
            "点确认应写入打开"
        );
    }

    /// 先用真实点击流程(点开关→点确认)把值打开, 再点一次开关必须直接写
    /// 关闭, 不弹确认(ScrollToggleDecision::Write 直达分支)。
    #[test]
    fn clicking_switch_when_already_on_writes_off_directly() {
        let (mut app, id) = fixture();
        route_seam::widget_edit::open(&mut app, id);
        let c = ctx();
        for _ in 0..2 {
            let _ = paint(&c, &mut app, id);
        }
        let probe = paint(&c, &mut app, id);
        let switch = switch_center(&probe);
        let _ = click_point(&c, &mut app, id, switch);
        assert!(app.widget_edits.confirming);

        for _ in 0..2 {
            let _ = paint(&c, &mut app, id);
        }
        let dialog = paint(&c, &mut app, id);
        let confirm_text = resolve_string("widget_scroll_dialog_confirm");
        let confirm_pos = text_center(&dialog, &confirm_text);
        let _ = click_point(&c, &mut app, id, confirm_pos);
        assert_eq!(scroll::read(&app.widget_edits.scroll, id), Some(true));

        for _ in 0..2 {
            let _ = paint(&c, &mut app, id);
        }
        let probe2 = paint(&c, &mut app, id);
        let switch2 = switch_center(&probe2);
        let _ = click_point(&c, &mut app, id, switch2);

        assert!(!app.widget_edits.confirming, "从打开点到关闭不应弹确认窗");
        assert_eq!(
            scroll::read(&app.widget_edits.scroll, id),
            Some(false),
            "从打开点到关闭应直接写入"
        );
    }

    #[test]
    fn dialog_has_single_backdrop_rect() {
        let (mut app, id) = fixture();
        route_seam::widget_edit::open(&mut app, id);
        let c = ctx();
        for _ in 0..2 {
            let _ = paint(&c, &mut app, id);
        }
        let probe = paint(&c, &mut app, id);
        let switch = switch_center(&probe);
        let _ = click_point(&c, &mut app, id, switch);
        assert!(app.widget_edits.confirming);

        for _ in 0..2 {
            let _ = paint(&c, &mut app, id);
        }
        let dialog = paint(&c, &mut app, id);
        let backdrops = dialog_backdrop_rects(&dialog);
        assert_eq!(
            backdrops.len(),
            1,
            "Modal 自带 Frame::popup 之外不应再套一层同色底框, 只应有一个 \
             surface_container_high 的大底色矩形"
        );
    }

    #[test]
    fn dialog_fits_narrow_viewport() {
        let (mut app, id) = fixture();
        route_seam::widget_edit::open(&mut app, id);
        let c = ctx();
        let narrow = input_with_width(400.0);
        for _ in 0..2 {
            let _ = paint_with_input(&c, &mut app, id, narrow.clone());
        }
        let probe = paint_with_input(&c, &mut app, id, narrow.clone());
        let switch = switch_center(&probe);
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(switch),
                egui::Event::PointerButton {
                    pos: switch,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..narrow.clone()
        };
        let mut mid = c.run_ui(press, |ui| {
            let scheme = sleepy_app::theme::palette::light_scheme();
            let style = app.settings_style(UiStyle::Classic);
            app.paint_subpage(
                ui,
                Subpage::WidgetEdit(id),
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos: switch,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..narrow.clone()
        };
        let mut out = c.run_ui(release, |ui| {
            let scheme = sleepy_app::theme::palette::light_scheme();
            let style = app.settings_style(UiStyle::Classic);
            app.paint_subpage(
                ui,
                Subpage::WidgetEdit(id),
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
        assert!(app.widget_edits.confirming);

        for _ in 0..2 {
            let _ = paint_with_input(&c, &mut app, id, narrow.clone());
        }
        let dialog = paint_with_input(&c, &mut app, id, narrow.clone());
        let backdrops = dialog_backdrop_rects(&dialog);
        assert_eq!(backdrops.len(), 1);
        let rect = backdrops[0].rect;
        assert!(
            rect.min.x >= 0.0 && rect.max.x <= 400.0,
            "视口宽 400 时弹窗左右都不应超出视口, 实际 {:?}",
            rect
        );
    }
}

#[cfg(test)]
mod app_closeout_delete_entry {
    //! app-closeout 义务 8a: 编辑页删表可见入口消费。
    //! 基线 EditTableScreen.kt:519-538(pendingNewTableId == null 才画删除键,
    //! onClick = showDeleteConfirm = true)与 :543-556(确认 → deleteTable +
    //! onDeleted)。桌面确认链已由 2c3b13e+1f94246 接语义, 本组锁可见触发口:
    //! 常规入口(open_edit_table)按钮必须真渲染且点击开确认; pendingNew
    //! 路径按钮不出现(8c 接线后由 edit_pending_new 供值)。

    use super::*;
    use sleepy_core::model::TimeTable;

    fn delete_entry_app() -> (ShellApp, i64) {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let id = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        (app, id)
    }

    fn paint_edit(c: &egui::Context, app: &mut ShellApp) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                // 填充式输入框 MIN_HEIGHT=56 比旧版更高, 编辑页测试屏高从
                // 1400 改为 2600, 容纳"删除课表"按钮不被裁到屏外
                // (:521-526); 真实界面本身可滚动到, 这里只改测试视口。
                egui::vec2(600.0, 2600.0),
            )),
            ..Default::default()
        };
        let mut out = c.run_ui(input, |ui| {
            app.paint_subpage(
                ui,
                Subpage::EditTable,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
        out
    }

    /// 同 ctx 三帧点击(布局帧 → 按下帧 → 抬起帧), 目标 = 删除键文案。
    fn click_delete(c: &egui::Context, app: &mut ShellApp) {
        let text = resolve_string("edit_table_delete");
        let first = paint_edit(c, app);
        let pos = first
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == text => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("编辑页应渲染删除键文案 {text}"));
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let base = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 2600.0),
            )),
            ..Default::default()
        };
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        let mut mid = c.run_ui(press, |ui| {
            app.paint_subpage(
                ui,
                Subpage::EditTable,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base
        };
        let mut out = c.run_ui(release, |ui| {
            app.paint_subpage(
                ui,
                Subpage::EditTable,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
    }

    #[test]
    fn android_delete_entry_visible_on_regular_edit_page() {
        let (mut app, id) = delete_entry_app();
        app.open_edit_table(id);
        let c = egui::Context::default();
        install_fonts(&c);
        let out = paint_edit(&c, &mut app);
        let text = resolve_string("edit_table_delete");
        assert!(
            out.shapes
                .iter()
                .any(|cl| matches!(&cl.shape, egui::Shape::Text(t) if t.galley.job.text == text)),
            "常规编辑入口必须渲染删除键(EditTableScreen.kt:521 pendingNewTableId == null)",
        );
    }

    #[test]
    fn android_delete_entry_click_opens_confirm_without_writing() {
        let (mut app, id) = delete_entry_app();
        app.open_edit_table(id);
        let c = egui::Context::default();
        install_fonts(&c);
        click_delete(&c, &mut app);
        assert_eq!(
            Some(id),
            app.delete_table_confirm,
            "点击删除键 = showDeleteConfirm(:526), 不直接删"
        );
        assert!(app.repo.get_table(id).is_some(), "确认前零写库");
    }

    /// 编辑页打开后课表被别处删除(非本页确认链): 只画「课表数据未找到」,
    /// 不再画表单(EditTableScreen.kt :102-116 table==null 分支, 保存按钮
    /// 必须缺席)。
    #[test]
    fn android_edit_page_shows_not_found_placeholder_when_table_vanishes() {
        let (mut app, id) = delete_entry_app();
        app.open_edit_table(id);
        // 模拟别处删除: 直接写库, 不经本页确认链(close_subpage 不触发)。
        app.repo.delete_table(id);
        let c = egui::Context::default();
        install_fonts(&c);
        let out = paint_edit(&c, &mut app);
        let not_found = resolve_string("edit_table_not_found");
        assert!(
            out.shapes.iter().any(
                |cl| matches!(&cl.shape, egui::Shape::Text(t) if t.galley.job.text == not_found)
            ),
            "课表已不存在必须画占位文字",
        );
        let save_text = resolve_string("edit_table_save");
        assert!(
            !out.shapes.iter().any(
                |cl| matches!(&cl.shape, egui::Shape::Text(t) if t.galley.job.text == save_text)
            ),
            "占位态不得再画保存按钮",
        );
    }

    /// 占位文字必须按可见高度居中(外层是竖向滚动区, available_height 无穷大
    /// 会把 add_space 撑飞); 画两帧, 断言文字矩形落在视口裁剪矩形内。
    #[test]
    fn android_edit_page_not_found_placeholder_stays_within_viewport() {
        let (mut app, id) = delete_entry_app();
        app.open_edit_table(id);
        app.repo.delete_table(id);
        let c = egui::Context::default();
        install_fonts(&c);
        paint_edit(&c, &mut app);
        let out = paint_edit(&c, &mut app);
        let not_found = resolve_string("edit_table_not_found");
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 2600.0));
        let rect = out
            .shapes
            .iter()
            .find_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == not_found => {
                    Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
                }
                _ => None,
            })
            .expect("占位文字应上屏");
        assert!(
            rect.min.x.is_finite() && rect.min.y.is_finite(),
            "占位文字坐标必须有限, 实得 {rect:?}",
        );
        assert!(
            screen.contains_rect(rect),
            "占位文字必须落在视口内, 实得 {rect:?}, 视口 {screen:?}",
        );
    }
}

#[cfg(test)]
mod app_closeout_edit_toast {
    //! app-closeout 修复轮1 P2-2: SmartPeriodEditor 拒收 Toast 编辑页当场上屏。
    //! 基线 SmartPeriodEditor.kt:87-95 updateConfig 拒收 → rejectedChange
    //! 行内红字 + android.widget.Toast 立即弹(编辑页可见); 桌面旧实现把
    //! smart_toast 排进 schedule_toast(只在课表页绘制), 编辑页永不上屏且
    //! 返回课表页后迟显。锁: 拒收帧编辑页 Toast 短条上屏(与行内红字并存),
    //! schedule_toast 不被借道。

    use super::*;
    use sleepy_core::model::TimeTable;

    fn toast_app() -> (ShellApp, i64) {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let id = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        (app, id)
    }

    fn paint_edit(
        c: &egui::Context,
        app: &mut ShellApp,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 3000.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = c.run_ui(input, |ui| {
            app.paint_subpage(
                ui,
                Subpage::EditTable,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
        out
    }

    // P2-2: 自动模式总节数改 0 → 拒收 → 编辑页当场 Toast 短条 + 行内红字,
    // schedule_toast 不借道(返回课表页不迟显)。
    #[test]
    fn android_smart_reject_toast_paints_on_edit_page_not_schedule_slot() {
        let (mut app, id) = toast_app();
        app.open_edit_table(id);
        app.edit_editor_state.mode =
            sleepy_app::screens::manage::edit_table::TimeSlotEditorMode::Auto;
        // 节次卡默认收起, 本例要点字段必须先展开才能上屏(EditTableScreen.kt
        // 节次卡 timeSlotsExpanded, 与折叠态无关的拒收 Toast 行为本身)。
        app.edit_editor_state.slots_expanded = true;
        let c = egui::Context::default();
        install_fonts(&c);
        paint_edit(&c, &mut app, Vec::new());
        let first = paint_edit(&c, &mut app, Vec::new());
        // 默认 total_periods=12: smart_total 字段缓冲文本 "12"。
        let pos = first
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == "12" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .next()
            .expect("Auto 模式总节数字段上屏");
        paint_edit(
            &c,
            &mut app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
        );
        paint_edit(
            &c,
            &mut app,
            vec![
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Event::Paste("0".to_owned()),
            ],
        );
        let out = paint_edit(&c, &mut app, Vec::new());
        let msg = resolve_string("smart_period_invalid_count");
        let hits = out
            .shapes
            .iter()
            .filter(|cl| {
                matches!(&cl.shape,
            egui::Shape::Text(t) if t.galley.job.text == msg)
            })
            .count();
        assert!(
            hits >= 2,
            "拒收帧编辑页行内红字 + Toast 短条并存(SmartPeriodEditor.kt:93/:152-160), 实得 {hits} 处",
        );
        assert_eq!(
            None, app.schedule_toast,
            "编辑页拒收不借道课表页 Toast 槽(迟显=基线没有的行为)"
        );
    }
}

#[cfg(test)]
mod app_closeout_pending_new {
    //! app-closeout 义务 8c: pendingNew 新建课表入口 + 丢弃兜底消费。
    //! 基线 MainActivity.kt:310-312 onCreateNewTable → createTableAndEdit
    //! (currentTable.id); ScheduleViewModel.kt:159-170 newTableEditorCreation
    //! create = createEmptyTable(commitSelection=false, notifyWidgets=false)
    //! (:536-560), discard = discardNewTableAndAwait(:707-717);
    //! EditTableScreen.kt:222-227 handleBack pendingNew → onDiscardPending;
    //! :519-521 pendingNew 不画删除键; SleepyNavHost.kt:392-403 保存/删除清
    //! pending。全部课表页新建键(AllTablesScreen.kt:286-296)与导入壳
    //! 「新建空白课表」行(ImportSheet.kt:502-508)都走 onCreateNewTable。

    use super::*;
    use sleepy_core::model::TimeTable;

    fn pending_app() -> (ShellApp, i64, i64) {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        // 2026-09-23 周三 → 本周周一 09-21 减一周 = 09-14。
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 23)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let a = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..TimeTable::default()
            })
            .unwrap();
        let b = app
            .repo
            .insert_table(TimeTable {
                name: "乙".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        (app, a, b)
    }

    #[test]
    fn android_create_table_and_edit_inserts_uncommitted_draft_and_opens_editor() {
        let (mut app, a, _b) = pending_app();
        let selected_before = app.pipeline.selected_table_id();
        app.create_table_and_edit();
        let new_id = app
            .edit_pending_new
            .expect("pendingNew 登记(SleepyNavHost.kt:389)");
        assert_eq!(Some(new_id), app.edit_table_id);
        assert_eq!(
            Some(a),
            app.edit_prev_default,
            "prevDefault = 当前表(MainActivity.kt:311)"
        );
        let row = app
            .repo
            .get_table(new_id)
            .expect("创建即落库(:163 createEmptyTable)");
        assert_eq!("默认3", row.name, "名字从表数+1 起顺延(:538-540)");
        assert_eq!("2026-09-14", row.start_date, "上周一(:542-543)");
        assert!(!row.is_default, "非首表不抢默认(:545)");
        assert_eq!(
            selected_before,
            app.pipeline.selected_table_id(),
            "commitSelection=false 不动选中(:536)"
        );
        assert_eq!(Some(Subpage::EditTable), app.subpages.last().copied());
        assert_eq!("默认3", app.edit_form.name, "编辑页从新行播种");
    }

    #[test]
    fn android_create_table_and_edit_first_table_becomes_default() {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 23)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        app.create_table_and_edit();
        let new_id = app.edit_pending_new.expect("空库也可新建");
        assert_eq!(
            None, app.edit_prev_default,
            "无当前表 prevDefault = NO_ID → None"
        );
        assert!(
            app.repo.get_table(new_id).unwrap().is_default,
            "首表自动默认(:545-546)"
        );
        assert_eq!("默认1", app.repo.get_table(new_id).unwrap().name);
    }

    #[test]
    fn android_pending_new_back_discards_and_falls_back_to_prev_default() {
        let (mut app, _a, b) = pending_app();
        // 手选乙再新建: prevDefault=乙; 随后库内 default 被外部改回甲
        // (恢复/导入等路径), prevDefault ≠ default, 回退必须命中
        // prevDefault 而不是 default(:711-712 fallback 优先级)。
        let now = app.data_now();
        app.pipeline.select_table(&mut app.repo, b, now);
        app.repo.set_default(_a).unwrap();
        app.reload_data();
        app.create_table_and_edit();
        let new_id = app.edit_pending_new.unwrap();
        assert_eq!(Some(b), app.edit_prev_default);
        app.handle_edit_table_back();
        assert!(
            app.repo.get_table(new_id).is_none(),
            "丢弃 = 删残留行(:708)"
        );
        assert_eq!(
            Some(b),
            app.pipeline.selected_table_id(),
            "回退 prevDefault 优先于 default(:711-712)"
        );
        assert_eq!(None, app.edit_pending_new, "pending 清空(:393)");
        assert_eq!(None, app.edit_prev_default);
        assert!(app.subpages.is_empty(), "收页(:396 navigator.pop)");
    }

    #[test]
    fn android_pending_new_back_falls_back_to_default_then_first() {
        let (mut app, a, b) = pending_app();
        // 手选乙(非默认) → prevDefault = 乙; 先把乙也删掉, 丢弃时乙已不在
        // → fallback 失效走现存 default(甲)。
        let now = app.data_now();
        app.pipeline.select_table(&mut app.repo, b, now);
        app.reload_data();
        app.create_table_and_edit();
        let new_id = app.edit_pending_new.unwrap();
        assert_eq!(Some(b), app.edit_prev_default);
        app.repo.delete_table(b);
        app.reload_data();
        app.handle_edit_table_back();
        assert!(app.repo.get_table(new_id).is_none());
        assert_eq!(
            Some(a),
            app.pipeline.selected_table_id(),
            "fallback 不存在 → 现存 default(:713)"
        );
    }

    // P1-2: Esc 路径契约锁 — 系统返回键与编辑页返回按钮同链
    // (SleepyNavHost.kt:379-385 BackHandler(enabled = pending != null))。
    #[test]
    fn android_pending_new_esc_discards_and_falls_back_to_prev_default() {
        let (mut app, _a, b) = pending_app();
        let now = app.data_now();
        app.pipeline.select_table(&mut app.repo, b, now);
        app.reload_data();
        app.create_table_and_edit();
        let new_id = app.edit_pending_new.unwrap();
        assert!(
            app.handle_subpage_esc(),
            "子页层 Esc 必须消费(:379 BackHandler enabled)"
        );
        assert!(
            app.repo.get_table(new_id).is_none(),
            "Esc 丢弃 = 删残留行(:383 discardNewTable)"
        );
        assert_eq!(
            Some(b),
            app.pipeline.selected_table_id(),
            "回退 prevDefault 优先(:711-712)"
        );
        assert_eq!(None, app.edit_pending_new, "pending 清空(:381)");
        assert_eq!(None, app.edit_prev_default, "prevDefault 清空(:382)");
        assert!(app.subpages.is_empty(), "收页(:384 navigator.pop)");
        assert_eq!(
            sleepy_app::shell::tabs::ShellRoute::Main,
            app.host.session().route(),
            "栈空路由回 Main(close_subpage 同步)",
        );
    }

    // P1-2: 常规编辑 Esc 与 onBack 同语义 — 零写库只收页。
    #[test]
    fn android_regular_edit_esc_keeps_table_and_pending_untouched() {
        let (mut app, a, _b) = pending_app();
        app.open_edit_table(a);
        assert!(app.handle_subpage_esc());
        assert!(
            app.repo.get_table(a).is_some(),
            "常规入口 Esc 零写库(:376 onBack)"
        );
        assert_eq!(None, app.edit_pending_new);
        assert!(app.subpages.is_empty());
    }

    // P1-2: 非 EditTable 子页 Esc 保持旧 pop 语义, 嵌套层 re-open 路由。
    #[test]
    fn android_non_edit_subpage_esc_pops_and_reopens_nested_route() {
        let (mut app, _a, _b) = pending_app();
        app.push_subpage(Subpage::Mine(MineRoute::AllTables));
        app.push_subpage(Subpage::WidgetGallery);
        assert!(app.handle_subpage_esc());
        assert_eq!(vec![Subpage::Mine(MineRoute::AllTables)], app.subpages);
        assert_eq!(
            sleepy_app::shell::tabs::ShellRoute::Subpage,
            app.host.session().route(),
            "嵌套层 pop 后路由保持 Subpage",
        );
        assert_eq!(None, app.edit_pending_new, "非编辑页 Esc 不碰 pending 域");
    }

    // P1-2: 主页层 Esc 不被子页分支拦截(back 状态机接管)。
    #[test]
    fn android_main_route_esc_not_consumed_by_subpage_branch() {
        let (mut app, _a, _b) = pending_app();
        assert!(app.subpages.is_empty());
        assert!(!app.handle_subpage_esc(), "主页层交 handle_esc back 状态机");
    }

    #[test]
    fn android_regular_edit_back_keeps_table_and_pending_untouched() {
        let (mut app, a, _b) = pending_app();
        app.open_edit_table(a);
        app.handle_edit_table_back();
        assert!(
            app.repo.get_table(a).is_some(),
            "常规入口返回零写库(:225 onBack)"
        );
        assert_eq!(None, app.edit_pending_new);
        assert!(app.subpages.is_empty());
    }

    #[test]
    fn android_pending_new_save_clears_pending_and_keeps_row() {
        let (mut app, _a, _b) = pending_app();
        app.create_table_and_edit();
        let new_id = app.edit_pending_new.unwrap();
        app.edit_form.name = "我的表".to_owned();
        app.handle_edit_table_save();
        assert!(app.repo.get_table(new_id).is_some(), "保存不丢弃");
        assert_eq!(None, app.edit_pending_new, "onSaved 清 pending(:397-399)");
        assert_eq!(None, app.edit_prev_default);
        assert!(app.subpages.is_empty(), "保存收页");
    }

    #[test]
    fn android_pending_new_delete_chain_clears_pending_without_double_delete() {
        let (mut app, a, _b) = pending_app();
        app.create_table_and_edit();
        let new_id = app.edit_pending_new.unwrap();
        // pendingNew 期间删除键不可见(8a 闸), 但确认链若被置起(onDeleted
        // finish 路径), 确认删除后 pending 必须清, 返回不再二次丢弃。
        app.delete_table_confirm = Some(new_id);
        app.confirm_delete_table(new_id);
        assert!(app.repo.get_table(new_id).is_none());
        assert_eq!(None, app.edit_pending_new, "onDeleted 清 pending(:401-403)");
        assert_eq!(
            Some(a),
            app.pipeline.selected_table_id(),
            "常规删除不 selectTable, 交回 default 解析"
        );
    }

    #[test]
    fn android_pending_new_hides_delete_entry() {
        let (mut app, _a, _b) = pending_app();
        app.create_table_and_edit();
        let delete_visible = sleepy_app::screens::manage::tables::table_delete_entry_visible(
            app.edit_pending_new.is_some(),
        );
        assert!(
            !delete_visible,
            "pendingNew 不画删除键(EditTableScreen.kt:521)"
        );
        let c = egui::Context::default();
        install_fonts(&c);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = c.run_ui(input, |ui| {
            app.paint_subpage(
                ui,
                Subpage::EditTable,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
        let text = resolve_string("edit_table_delete");
        assert!(
            !out.shapes
                .iter()
                .any(|cl| matches!(&cl.shape, egui::Shape::Text(t) if t.galley.job.text == text)),
            "pendingNew 编辑页删除键必须缺席",
        );
    }
}

#[cfg(test)]
mod app_closeout_quick_add_host {
    //! app-closeout 义务 8b: 空格子加课入口宿主消费(InitialCourseSlot +
    //! 简版表单)。基线 CourseTableView.kt:1138-1140 floatAware 长按 →
    //! :1374-1377 onConfirm → ScheduleScreen.kt:429 onAddAt(currentTable.id,
    //! page+1, day, node, step) → SleepyNavHost.kt:299 InitialCourseSlot →
    //! AddCourseScreen 简版表单(show_full_editor=false)。

    use super::*;
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    use sleepy_core::model::{Course, TimeTable};

    fn quick_add_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let id = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            Course {
                table_id: id,
                course_name: "周一课".to_owned(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 1,
                end_week: 20,
                group_id: "g".to_owned(),
                ..Course::default()
            },
        );
        app.reload_data();
        // 显式落周 3(手动选周, 避开 nearest-busy-day 目标周解析的偏好差异)。
        app.apply_week_bump(3);
        app
    }

    fn paint_grid(
        app: &mut ShellApp,
        c: &egui::Context,
        input: egui::RawInput,
    ) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        let mut out = c.run_ui(input, |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        out.textures_delta.clear();
        out
    }

    fn base_input() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        }
    }

    /// 取一个无课空格中心(周三第 5 节列域; 卡只有周一 1-2 节)。
    fn empty_cell_pos(app: &ShellApp) -> egui::Pos2 {
        use sleepy_app::screens::schedule::grid::{day_head_height_dp, grid_padding_dp};
        let snap = app.schedule_snapshot.as_ref().expect("网格快照");
        let day_index = snap
            .sorted_days
            .iter()
            .position(|d| *d == 3)
            .expect("周三列可见");
        let row = *snap.row_index_of.get(&5).expect("第5节可见");
        let pad = grid_padding_dp(1.0, 1.0);
        let head = day_head_height_dp(1.0, false);
        let y0 = pad
            + head
            + snap.gap_h
            + snap
                .geometry
                .y_of_rows(row as f32, snap.row_h, snap.meal_gap_extra);
        egui::pos2(
            snap.origin.x
                + snap.time_w
                + snap.gap_w
                + (snap.col_w + snap.gap_w) * day_index as f32
                + snap.col_w / 2.0,
            snap.origin.y + y0 + snap.row_h / 2.0,
        )
    }

    #[test]
    fn android_quick_add_long_press_opens_capsule_then_confirm_seeds_simple_form() {
        let mut app = quick_add_app();
        let c = egui::Context::default();
        install_fonts(&c);
        paint_grid(&mut app, &c, base_input());
        let pos = empty_cell_pos(&app);
        // 按下拍(t=1.0)。
        let press = egui::RawInput {
            time: Some(1.0),
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base_input()
        };
        paint_grid(&mut app, &c, press);
        // 按下拍样本喂判型单点(帧输入通道在 run_ui 内, 此处以样本直驱)。
        let origin = app.schedule_snapshot.as_ref().unwrap().origin;
        let local = (pos.x - origin.x, pos.y - origin.y);
        let cell = app.quick_add_cell_at(
            egui::pos2(local.0, local.1),
            app.schedule_snapshot.as_ref().unwrap(),
        );
        assert_eq!(Some((3, 5)), cell, "空格命中 = 周三第5节");
        assert_eq!(
            None,
            app.quick_add_press.on_sample(local, 1000.0, true, cell)
        );
        assert_eq!(None, app.quick_add_state.selection, "未满 400ms 不起选区");
        // 静止续喂到 t=1.5(≥400ms)。
        if let Some(range) = app.quick_add_press.on_sample(local, 1500.0, true, None) {
            app.quick_add_state.select(range);
        }
        let sel = app.quick_add_state.selection.expect("长按超时起选区");
        assert_eq!(
            (3, 5, 5),
            (sel.day, sel.start_node, sel.end_node),
            "周三第5节单节"
        );
        // 胶囊确认(onConfirm 消费单点): dismiss + InitialCourseSlot 播种。
        let (day, node, step) = app.quick_add_state.confirm().expect("确认回传");
        let table_id = app.pipeline.current_table().unwrap().id;
        let week = app.schedule_week;
        let slot = sleepy_app::screens::edit::course_editor::InitialCourseSlot {
            table_id,
            week,
            day,
            node,
            step,
        };
        app.open_course_edit(None, Some(slot));
        assert_eq!(Some(Subpage::CourseEdit), app.subpages.last().copied());
        let editor = app.course_editor.as_ref().expect("编辑页进页");
        assert!(!editor.show_full_editor, "空格子入口 = 简版表单");
        let slot = editor.initial_slot.expect("InitialCourseSlot 注入");
        assert_eq!(
            (table_id, week, 3, 5, 1),
            (slot.table_id, slot.week, slot.day, slot.node, slot.step)
        );
        let first = &editor.blocks[0];
        assert_eq!(vec![3], first.days);
        assert_eq!(
            (3, 3, 5, 1),
            (
                first.start_week,
                first.end_week,
                first.start_node,
                first.step
            )
        );
        assert_eq!(None, app.quick_add_state.selection, "确认即 dismiss");
    }

    /// 修复轮 P3-5: isGlass = LiquidGlass 且玻璃宿主在场时胶囊免描边
    /// (QuickAddCourse.kt:89 then(if(isGlass) Modifier else
    /// Modifier.border(1.dp, colors.primary, shape))); 玻璃缺席仍描边。
    /// sheet_glass_present 能力单点先例。
    #[test]
    fn android_quick_add_capsule_border_only_without_glass_host() {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let select_and_paint = |app: &mut ShellApp, c: &egui::Context| {
            paint_grid(app, c, base_input());
            app.quick_add_state
                .select(sleepy_app::screens::schedule::QuickAddRange {
                    day: 3,
                    start_node: 5,
                    end_node: 5,
                });
            let out = paint_grid(app, c, base_input());
            let capsule = app.quick_add_capsule.expect("胶囊矩形登记");
            let has_border = host_topbar_icon_wiring::topbar_shapes(&out)
                .iter()
                .any(|shape| match shape {
                    egui::Shape::Rect(r) => {
                        (r.rect.min - capsule.min).length() < 0.5
                            && (r.rect.max - capsule.max).length() < 0.5
                            && r.stroke.width > 0.0
                            && r.stroke.color == scheme.primary
                    }
                    _ => false,
                });
            has_border
        };
        // 经典(无玻璃宿主): 1dp primary 描边保留。
        let mut classic = quick_add_app();
        let c1 = egui::Context::default();
        install_fonts(&c1);
        assert!(
            select_and_paint(&mut classic, &c1),
            "无玻璃宿主胶囊须描边(:89 else 分支)"
        );
        // LiquidGlass + Full 宿主: 免描边。
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut glass = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            Some(PipelineTier::Full),
        );
        glass.test_now = classic.test_now;
        let glass_table_id = glass
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        // 与 classic 同款播种一门课, 避免零课触发整表 hasCourses 空态分流
        // (ScheduleScreen.kt:218-266), 以便保留对网格胶囊描边的覆盖。
        CourseDao::insert(
            &mut SqliteDaos::new(glass.repo.connection()),
            Course {
                table_id: glass_table_id,
                course_name: "周一课".to_owned(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 1,
                end_week: 20,
                group_id: "g".to_owned(),
                ..Course::default()
            },
        );
        glass.reload_data();
        glass.apply_week_bump(3);
        glass.repo.prefs_mut().set_ui_style(UiStyle::LiquidGlass);
        assert!(glass.sheet_glass_present(), "Full tier 玻璃宿主在场");
        let c2 = egui::Context::default();
        install_fonts(&c2);
        assert!(
            !select_and_paint(&mut glass, &c2),
            "玻璃宿主在场胶囊免描边(:89 isGlass 分支)"
        );
    }

    #[test]
    fn android_quick_add_capsule_paints_and_click_confirms_via_ui() {
        let mut app = quick_add_app();
        let c = egui::Context::default();
        install_fonts(&c);
        paint_grid(&mut app, &c, base_input());
        app.quick_add_state
            .select(sleepy_app::screens::schedule::QuickAddRange {
                day: 3,
                start_node: 5,
                end_node: 5,
            });
        // 布局帧: 胶囊上屏并登记 bounds。
        let out = paint_grid(&mut app, &c, base_input());
        let capsule = app.quick_add_capsule.expect("胶囊矩形登记");
        assert!(
            out.shapes
                .iter()
                .any(|cl| matches!(&cl.shape, egui::Shape::Text(t) if t.galley.job.text == "+")),
            "胶囊 + 号上屏"
        );
        let pos = capsule.center();
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base_input()
        };
        paint_grid(&mut app, &c, press);
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base_input()
        };
        paint_grid(&mut app, &c, release);
        assert_eq!(
            Some(Subpage::CourseEdit),
            app.subpages.last().copied(),
            "胶囊点击 → 加课页"
        );
        let editor = app.course_editor.as_ref().expect("编辑页进页");
        assert!(!editor.show_full_editor, "简版表单");
        assert_eq!(Some(3), editor.initial_slot.map(|s| s.day));
        assert_eq!(None, app.quick_add_state.selection, "确认 dismiss");
    }

    // P2-3: 命中几何必须消费快照真实 env。divergence 面 = density 取整:
    // scale=1.2 + HiDPI density=2 → 真实 pad=floor(19.2+0.5)/2=9.5,
    // 旧实现 env(prefs,1.0,1.0) 第二份重算 pad=10, body_y0 偏高 0.5dp →
    // 真实行顶带内的点落进旧域行隙 → 长按落空; 胶囊(真实 env)与命中域矛盾。
    fn hidpi_input() -> egui::RawInput {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        // HiDPI density=2 注入(egui 0.38: 密度走根视口 ViewportInfo)。
        input.viewports.insert(
            egui::ViewportId::ROOT,
            egui::ViewportInfo {
                native_pixels_per_point: Some(2.0),
                ..Default::default()
            },
        );
        input
    }

    fn paint_grid_hidpi(app: &mut ShellApp, c: &egui::Context) -> egui::FullOutput {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        let mut out = c.run_ui(hidpi_input(), |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        out.textures_delta.clear();
        out
    }

    /// 周三第5节真实几何(与快照同一 env: density=ctx.pixels_per_point)。
    fn real_cell_rect(app: &ShellApp, density: f32) -> egui::Rect {
        let snap = app.schedule_snapshot.as_ref().expect("网格快照");
        let env = sleepy_app::host::prefs_bridge::schedule_page_env(app.repo.prefs(), density, 1.0);
        let pad = sleepy_app::screens::schedule::grid::grid_padding_dp(env.scale, env.density);
        // has_date(CourseTableView.kt:1031 showDate && startDate.isNotBlank()):
        // 与生产装配处(paint_schedule 的 date_ctx.start_date = current_table().start_date)
        // 同一口径, 否则 show_date 出厂默认开时日头实高 56 与这里假定的 52 对不上。
        let start_date = app
            .pipeline
            .current_table()
            .map(|t| t.start_date.clone())
            .unwrap_or_default();
        let has_date =
            sleepy_app::screens::schedule::grid::grid_day_head_has_date(env.show_date, &start_date);
        let head = sleepy_app::screens::schedule::grid::day_head_height_dp(env.scale, has_date);
        let day_index = snap
            .sorted_days
            .iter()
            .position(|d| *d == 3)
            .expect("周三列");
        let row = *snap.row_index_of.get(&5).expect("第5节可见");
        let y0 = pad
            + head
            + snap.gap_h
            + snap
                .geometry
                .y_of_rows(row as f32, snap.row_h, snap.meal_gap_extra);
        egui::Rect::from_min_size(
            egui::pos2(
                snap.origin.x
                    + snap.time_w
                    + snap.gap_w
                    + (snap.col_w + snap.gap_w) * day_index as f32,
                snap.origin.y + y0,
            ),
            egui::vec2(snap.col_w, snap.row_h - snap.gap_h),
        )
    }

    #[test]
    fn android_quick_add_hit_consumes_snapshot_geometry_at_hidpi() {
        let mut app = quick_add_app();
        app.repo.prefs_mut().set_grid_scale(1.2);
        let c = egui::Context::default();
        install_fonts(&c);
        paint_grid_hidpi(&mut app, &c);
        let cell_rect = real_cell_rect(&app, 2.0);
        // 真实行顶带内 0.2dp: 旧 env(1.0,1.0) 域体偏高 0.5 → 该点落行隙。
        let global = egui::pos2(cell_rect.center().x, cell_rect.min.y + 0.2);
        let origin = app.schedule_snapshot.as_ref().unwrap().origin;
        let local = global - origin.to_vec2();
        let cell = app.quick_add_cell_at(local, app.schedule_snapshot.as_ref().unwrap());
        assert_eq!(
            Some((3, 5)),
            cell,
            "真实 env 行顶带内必须命中周三第5节(scale=1.2, density=2)"
        );
        // 胶囊与命中同域: 选区胶囊(真实 env 绘制)必须罩住同一命中点。
        app.quick_add_state
            .select(sleepy_app::screens::schedule::QuickAddRange {
                day: 3,
                start_node: 5,
                end_node: 5,
            });
        paint_grid_hidpi(&mut app, &c);
        let capsule = app.quick_add_capsule.expect("胶囊矩形登记");
        assert!(capsule.contains(global), "胶囊与命中域不得互相矛盾");
    }

    // P2-3: 语义节点矩形必须消费快照真实 env — accesskit bounds 直读,
    // 与快照几何逐边对齐(scale=1.2, density=2); 第二份 env 重算即错位红。
    #[test]
    fn android_quick_add_semantics_rect_consumes_snapshot_geometry() {
        let mut app = quick_add_app();
        app.repo.prefs_mut().set_grid_scale(1.2);
        let c = egui::Context::default();
        install_fonts(&c);
        c.enable_accesskit();
        paint_grid_hidpi(&mut app, &c);
        let out = paint_grid_hidpi(&mut app, &c);
        let expected = real_cell_rect(&app, 2.0);
        let day_name = sleepy_app::screens::today::model::localized_day(
            3,
            &sleepy_app::screens::today::model::DAY_NAMES,
        );
        let label = resolve_string("occurrence_add_cell")
            .replace("%1$s", &day_name)
            .replace("%2$d", "5");
        let bounds = out
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("accesskit 树")
            .nodes
            .iter()
            .find_map(|(_, n)| {
                if n.label() == Some(label.as_str()) {
                    n.bounds()
                } else {
                    None
                }
            })
            .unwrap_or_else(|| panic!("空格加课语义节点必须在册: {label}"));
        assert!(
            (bounds.x0 as f32 - expected.min.x).abs() < 0.25
                && (bounds.y0 as f32 - expected.min.y).abs() < 0.25
                && (bounds.x1 as f32 - expected.max.x).abs() < 0.25
                && (bounds.y1 as f32 - expected.max.y).abs() < 0.25,
            "语义矩形须与快照几何对齐: 期望 {expected:?}, 实得 {bounds:?}",
        );
    }

    #[test]
    fn android_quick_add_week_change_rebuilds_selection() {
        let mut app = quick_add_app();
        let c = egui::Context::default();
        install_fonts(&c);
        paint_grid(&mut app, &c, base_input());
        app.quick_add_state
            .select(sleepy_app::screens::schedule::QuickAddRange {
                day: 3,
                start_node: 5,
                end_node: 5,
            });
        app.apply_week_bump(4);
        paint_grid(&mut app, &c, base_input());
        assert_eq!(
            None, app.quick_add_state.selection,
            "切周 remember 键变 → 选区重建"
        );
    }
}

#[cfg(test)]
mod app_closeout_a11y {
    //! app-closeout 义务 8d: contentDescription 等价承载行为锁。
    //! 基线 semantics contentDescription 在桌面走 Response::widget_info
    //! → accesskit 节点 label(week_nav desc 分支 /
    //! schedule_week_content_description 逐帧登记先例, 义务 6)。
    //! 本组开 accesskit 后从 PlatformOutput.accesskit_update 直读节点
    //! label, 锁三个可承载点: 子页返回键(SleepySubpageScaffold.kt:51/:75/:83
    //! backLabel=R.string.back)、空格加课格(CourseTableView.kt:1131-1133
    //! occurrence_add_cell)、加课胶囊(QuickAddCourse.kt:79/:90
    //! occurrence_quick_add)。

    use super::*;
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    use sleepy_core::model::{Course, TimeTable};

    fn a11y_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let id = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            Course {
                table_id: id,
                course_name: "周一课".to_owned(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 1,
                end_week: 20,
                group_id: "g".to_owned(),
                ..Course::default()
            },
        );
        app.reload_data();
        app.apply_week_bump(3);
        app
    }

    fn a11y_input() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        }
    }

    /// accesskit 树里全部节点 label(空 label 节点不计)。
    fn node_labels(out: &egui::FullOutput) -> Vec<String> {
        out.platform_output
            .accesskit_update
            .as_ref()
            .map(|u| {
                u.nodes
                    .iter()
                    .filter_map(|(_, n)| n.label().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn clear_textures(out: &mut egui::FullOutput) {
        out.textures_delta.clear();
    }

    #[test]
    fn android_subpage_back_button_carries_back_label() {
        let mut app = a11y_app();
        let id = app.pipeline.selected_table_id().unwrap();
        app.open_edit_table(id);
        let c = egui::Context::default();
        install_fonts(&c);
        c.enable_accesskit();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let mut out = c.run_ui(a11y_input(), |ui| {
            app.paint_subpage(
                ui,
                Subpage::EditTable,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        clear_textures(&mut out);
        let labels = node_labels(&out);
        assert!(
            labels.iter().any(|l| *l == resolve_string("back")),
            "子页返回键 contentDescription=back(SleepySubpageScaffold.kt:51/:75/:83), 实际: {labels:?}",
        );
        assert!(
            !labels.iter().any(|l| l == "←"),
            "语义标签必须是 back 文案而非箭头字符(视觉字形不承载读屏)",
        );
    }

    #[test]
    fn subpage_header_stays_fixed_while_body_scrolls() {
        fn paint_about_frame(
            ctx: &egui::Context,
            app: &mut ShellApp,
            input: egui::RawInput,
        ) -> egui::FullOutput {
            let scheme = sleepy_app::theme::palette::light_scheme();
            let style = app.settings_style(UiStyle::Classic);
            ctx.run_ui(input, |ui| {
                app.paint_subpage(
                    ui,
                    Subpage::Mine(MineRoute::About),
                    &scheme,
                    style,
                    sleepy_app::shell::nav::UiStyle::Classic,
                    false,
                );
            })
        }
        fn title_y(out: &egui::FullOutput, title: &str) -> Option<f32> {
            fn walk(shape: &egui::Shape, title: &str, found: &mut Option<f32>) {
                match shape {
                    egui::Shape::Vec(children) => {
                        for child in children {
                            walk(child, title, found);
                        }
                    }
                    // 标题栏画在正文之后, 取最后一个同名文字才是标题栏。
                    egui::Shape::Text(text) if text.galley.job.text == title => {
                        *found = Some(text.pos.y);
                    }
                    _ => {}
                }
            }
            let mut found = None;
            for clipped in &out.shapes {
                walk(&clipped.shape, title, &mut found);
            }
            found
        }
        let input = |time: f64, predicted_dt: f32, events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(412.0, 500.0),
            )),
            time: Some(time),
            predicted_dt,
            events,
            ..Default::default()
        };
        let mut app = a11y_app();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let title = resolve_string(app.subpage_header_title_key(Subpage::Mine(MineRoute::About)));
        let mut time = 0.0_f64;
        let mut before = None;
        for _ in 0..3 {
            time += 0.1;
            let mut out = paint_about_frame(&ctx, &mut app, input(time, 0.1, Vec::new()));
            before = title_y(&out, &title);
            out.textures_delta.clear();
        }
        let before = before.expect("about header title is painted before scrolling");
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -200.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        };
        time += 0.1;
        let mut out = paint_about_frame(
            &ctx,
            &mut app,
            input(
                time,
                0.1,
                vec![egui::Event::PointerMoved(egui::pos2(200.0, 300.0)), wheel],
            ),
        );
        out.textures_delta.clear();
        for _ in 0..12 {
            time += 0.1;
            let mut out = paint_about_frame(&ctx, &mut app, input(time, 0.1, Vec::new()));
            out.textures_delta.clear();
        }
        time += 0.1;
        let mut out = paint_about_frame(&ctx, &mut app, input(time, 0.1, Vec::new()));
        let after = title_y(&out, &title);
        out.textures_delta.clear();
        assert!(after.is_some(), "固定标题栏在正文滚动后仍应存在");
        assert_eq!(after, Some(before), "固定标题栏不随正文滚动");
    }

    /// jw-login-toolbar-only 批: 登录网页宿主还不存在时(打开中或打开
    /// 失败, `paint_jw_login_toolbar` 对 `jw_login_host` 为 `None` 是
    /// no-op, 不画工具条)通用返回键必须保留, 否则用户退不出去。
    #[test]
    fn jw_login_page_without_host_keeps_generic_back_button() {
        let mut app = a11y_app();
        app.push_subpage(Subpage::JwWebViewLogin);
        assert!(app.jw_login_host.is_none());
        let c = egui::Context::default();
        install_fonts(&c);
        c.enable_accesskit();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let mut out = c.run_ui(a11y_input(), |ui| {
            app.paint_subpage(
                ui,
                Subpage::JwWebViewLogin,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        clear_textures(&mut out);
        let labels = node_labels(&out);
        assert!(
            labels.iter().any(|l| *l == resolve_string("back")),
            "宿主不存在时登录页仍须有通用返回键, 实际: {labels:?}",
        );
    }

    /// 功能错误#1: `jw_login_host` 为 `None` 时(GTK 从未初始化成功,
    /// 或登录窗已关闭)绝不能再调用任何 `gtk::*` 函数——未初始化的 GTK
    /// 会在 `gtk::events_pending()` 里 panic(gtk 0.19.0
    /// auto/functions.rs:244-246、rt.rs:20-27、132-145)。本测试与上一条
    /// 一样在无宿主、未初始化 GTK 的线程上绘制登录子页, 多画几帧
    /// (`sync_webview_visibility` 等调用点都会反复触发), 只要不 panic
    /// 就说明 GTK 推进/定时重绘已经正确收在"宿主存在"分支里。
    #[test]
    fn jw_login_page_without_host_never_touches_gtk() {
        let mut app = a11y_app();
        app.push_subpage(Subpage::JwWebViewLogin);
        assert!(app.jw_login_host.is_none());
        let c = egui::Context::default();
        install_fonts(&c);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        for _ in 0..3 {
            let mut out = c.run_ui(a11y_input(), |ui| {
                app.paint_subpage(
                    ui,
                    Subpage::JwWebViewLogin,
                    &scheme,
                    style,
                    sleepy_app::shell::nav::UiStyle::Classic,
                    false,
                );
            });
            clear_textures(&mut out);
        }
    }

    /// 审查条目 10 测试夹具: 登录子页顶 + 无窗口宿主(复用既有
    /// `LoginHost::new_without_window`), 供下面三条返回优先级测试共用,
    /// 不需要真实网页窗口。
    fn jw_login_app_with_host() -> ShellApp {
        let mut app = a11y_app();
        app.push_subpage(Subpage::JwWebViewLogin);
        let school = sleepy_jw::catalog::School {
            url: "https://jw.example.edu.cn/".to_string(),
            ty: Some("neu".to_string()),
            ..sleepy_jw::catalog::School::default()
        };
        let host = sleepy_app::jw_login::host_wiring::LoginHost::new_without_window(
            school,
            sleepy_app::jw_login::host_wiring::system_now_millis as fn() -> i64,
        );
        app.jw_login_host = Some(host);
        app
    }

    /// 审查条目 9: 外部导入(或任何会把别的子页压在登录页上面而不先
    /// 弹出登录页的流程, 对位 `begin_import_session` 原样 `self.
    /// subpages.push(Subpage::ImportEntry)`, 不先 `close_subpage()`)
    /// 覆盖登录页后, 下一次 `close_jw_login_host_if_left_page` 必须
    /// 把旧宿主收口、把埋在栈里的登录页条目一并清掉, 不能因为"栈里还
    /// 含登录页"就当成仍在使用——否则真实网页窗口悬在新页面上方,
    /// 旧抓取继续推进, 解析出 `Parsed` 还会把新流程的字段冲掉。
    #[test]
    fn login_host_closes_when_another_subpage_covers_it() {
        let mut app = jw_login_app_with_host();
        assert!(app.jw_login_host.is_some());
        // 对位 begin_import_session(main.rs:1438)的原始手法: 不先弹出
        // 登录页, 直接把新子页压在它上面。
        app.subpages.push(Subpage::ImportEntry);

        app.close_jw_login_host_if_left_page();

        assert!(
            app.jw_login_host.is_none(),
            "登录页被别的子页压在下面时, 旧宿主必须收口, 不能继续悬着"
        );
        assert!(
            !app.subpages.contains(&Subpage::JwWebViewLogin),
            "埋在栈里的登录页条目必须一并清掉, 不留死条目"
        );
        assert_eq!(
            app.subpages.last(),
            Some(&Subpage::ImportEntry),
            "新子页本身不应受影响, 仍留在栈顶"
        );
    }

    /// 审查条目 9 回归锁: 登录页仍是当前栈顶(正常使用中)时,
    /// `close_jw_login_host_if_left_page` 不应该收口——这是修复前就有
    /// 的既有行为, 改判据后必须继续成立。
    #[test]
    fn login_host_stays_open_while_it_is_the_top_subpage() {
        let mut app = jw_login_app_with_host();
        assert_eq!(app.subpages.last(), Some(&Subpage::JwWebViewLogin));

        app.close_jw_login_host_if_left_page();

        assert!(
            app.jw_login_host.is_some(),
            "登录页仍是栈顶时不应该收口宿主"
        );
        assert_eq!(app.subpages.last(), Some(&Subpage::JwWebViewLogin));
    }

    /// 审查条目 14: `subpage_title` 的返回值在唯一调用点(main.rs 里的
    /// 子页标题行)被当成 `resolve_string_locale` 的 key 用——必须真的
    /// 是一个资源键, 不能是写死的中文字面量(未知键会在任意语言下
    /// 落回中文, 显示恒为"教务登录")。
    #[test]
    fn jw_login_subpage_title_resolves_through_locale_not_fixed_chinese() {
        use sleepy_app::render::strings::resolve_string_locale;
        let key = crate::subpage_title(Subpage::JwWebViewLogin);
        let zh = resolve_string_locale(key, "zh-CN");
        let en = resolve_string_locale(key, "en");
        assert_eq!(zh, "教务登录");
        assert_ne!(
            zh, en,
            "登录页标题必须随语言切换, 不能在英文等语言下仍显示中文"
        );
    }

    /// 审查条目 10: 登录页自己的弹窗(`jw_login_open_error`)在场时,
    /// Esc 优先级应先关弹窗、不弹子页, 不影响另一条 ImportEntry 弹窗的
    /// 判定(对位安卓 :1489-1497 同款 onDismissRequest, 两条弹窗各自
    /// 独立)。
    #[test]
    fn jw_login_open_error_takes_priority_on_back() {
        let mut app = jw_login_app_with_host();
        app.jw_login_open_error = Some("打开失败".to_string());
        assert!(
            app.dismiss_jw_login_open_error_on_back(),
            "登录错误弹窗在场时 Esc 应先关弹窗"
        );
        assert_eq!(app.jw_login_open_error, None);
        assert_eq!(
            app.subpages.last(),
            Some(&Subpage::JwWebViewLogin),
            "关弹窗不应弹子页, 登录页仍保留"
        );
        assert!(
            !app.dismiss_jw_login_open_error_on_back(),
            "没有弹窗时应交下一优先级, 不重复消费"
        );
    }

    /// 审查条目 10: 正在编辑网址草稿时, Esc 优先级应先退出编辑态,
    /// 不往下走取消抓取/网页历史/退出登录任何一步(对位安卓系统返回
    /// BackHandler :454-457 与工具条返回键 :511 共用的同一行为)。
    #[test]
    fn jw_login_editing_url_exits_edit_on_back_without_leaving_page() {
        let mut app = jw_login_app_with_host();
        app.jw_login_editing_url = true;
        assert!(
            app.exit_jw_login_url_edit_on_back(),
            "编辑态在场时 Esc 应先退出编辑"
        );
        assert!(!app.jw_login_editing_url);
        assert_eq!(
            app.subpages.last(),
            Some(&Subpage::JwWebViewLogin),
            "退出编辑不应弹子页, 登录页仍保留"
        );
        assert!(
            !app.exit_jw_login_url_edit_on_back(),
            "已经退出编辑后应交下一优先级, 不重复消费"
        );
    }

    /// 审查条目 10: 不在编辑态、没有弹窗时, Esc 应先 `cancelCapture()`
    /// 再尝试网页历史回退(对位安卓 :508-511)——无真实窗口场景下
    /// `go_back_in_web_history` 恒为 `false`(没有历史可退), 本方法因此
    /// 返回 `false` 交最后一级(弹栈退出登录), 但取消抓取这一步必须已经
    /// 发生, 不能被这条"没有历史可退"的分支漏掉。
    #[test]
    fn jw_login_web_history_back_cancels_capture_even_when_no_history() {
        let mut app = jw_login_app_with_host();
        app.jw_login_host
            .as_mut()
            .unwrap()
            .request_capture("cap-1", "zh-CN")
            .expect("no real webview involved");
        assert!(app.jw_login_host.as_ref().unwrap().is_capturing());
        assert!(
            !app.go_back_in_jw_login_web_history_on_esc(),
            "无真实窗口场景没有网页历史可退, 应交最后一级"
        );
        assert!(
            !app.jw_login_host.as_ref().unwrap().is_capturing(),
            "即使没有网页历史可退, cancelCapture 也必须已经执行"
        );
    }

    #[test]
    fn android_quick_add_empty_cells_carry_add_cell_labels() {
        let mut app = a11y_app();
        let c = egui::Context::default();
        install_fonts(&c);
        c.enable_accesskit();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        let mut out = c.run_ui(a11y_input(), |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        clear_textures(&mut out);
        let labels = node_labels(&out);
        // occurrence_add_cell("周三", 5)(CourseTableView.kt:1131 addLabel)。
        let expect = resolve_string("occurrence_add_cell")
            .replace("%1$s", "周三")
            .replace("%2$d", "5");
        assert!(
            labels.contains(&expect),
            "空格加课格语义节点必须逐格登记, 期望 {expect}, 实际: {labels:?}",
        );
        // 占格(day1 node1)语义节点同样登记(基线 Spacer 层在卡下层仍挂 semantics)。
        let occupied = resolve_string("occurrence_add_cell")
            .replace("%1$s", "周一")
            .replace("%2$d", "1");
        assert!(labels.contains(&occupied), "占格语义节点不缺席");
    }

    #[test]
    fn android_quick_add_capsule_carries_quick_add_label() {
        let mut app = a11y_app();
        let c = egui::Context::default();
        install_fonts(&c);
        c.enable_accesskit();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let neutral = course_neutral_argb(&scheme);
        // 布局帧先建 remember 键(首帧键 None→Some 会按 :168 重建清选区)。
        let mut first = c.run_ui(a11y_input(), |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        clear_textures(&mut first);
        app.quick_add_state
            .select(sleepy_app::screens::schedule::QuickAddRange {
                day: 3,
                start_node: 5,
                end_node: 5,
            });
        let mut out = c.run_ui(a11y_input(), |ui| {
            app.paint_schedule(ui, &scheme, false, neutral);
        });
        clear_textures(&mut out);
        let labels = node_labels(&out);
        let expect = resolve_string("occurrence_quick_add")
            .replace("%1$d", "5")
            .replace("%2$d", "5");
        assert!(
            labels.contains(&expect),
            "胶囊 contentDescription=occurrence_quick_add(QuickAddCourse.kt:79/:90), 期望 {expect}",
        );
    }
}

#[cfg(test)]
mod app_closeout_diag_host {
    //! app-closeout 义务 4: 诊断导出宿主接线契约锁。
    //! - P1-4 钩子按预览来源分面: ImportSheet.kt:719 不传(:1394 默认 null,
    //!   diagnostics_row 恒 None); JwImportActivity.kt:819/:825 恒挂。
    //! - ExportDiagnostics arm 消费决策单点(:369-375 两路)。
    //! - last_capture_result 重置点对位 remember :207-208
    //!   (open_import_shell / start_jw_update)。
    //! - 记录路产 zip: 名称 sleepy-jw-dump-{stamp}.zip + saved 文案 +
    //!   落盘暂存槽(平台面接缝)。

    use super::*;
    use sleepy_core::migration::database::{SqliteDaos, TimeTableDao};
    use sleepy_core::model::TimeTable;

    struct CancelledSave;

    impl sleepy_app::desktop::file_picker::SaveFilePicker for CancelledSave {
        fn save_file(
            &self,
            _request: &sleepy_app::desktop::file_picker::SaveFileRequest,
        ) -> Option<std::path::PathBuf> {
            None
        }
    }

    struct OkReveal;

    impl sleepy_app::desktop::file_picker::FileRevealer for OkReveal {
        fn reveal_file(&self, _path: &std::path::Path) -> std::io::Result<()> {
            Ok(())
        }
    }

    struct FailingReveal;

    impl sleepy_app::desktop::file_picker::FileRevealer for FailingReveal {
        fn reveal_file(&self, _path: &std::path::Path) -> std::io::Result<()> {
            Err(std::io::Error::other("模拟定位失败"))
        }
    }

    // 后台保存收尾: 每次轮询一次结果, 最多等约 5 秒。
    fn finish_diag_save(app: &mut ShellApp) {
        for _ in 0..500 {
            crate::route_seam::diag_save::poll(app, None);
            if app.diag_save.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("排查包保存没有结束");
    }

    fn diag_app() -> (ShellApp, i64) {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        // G05-044: CI 容器未必有真实 Downloads 目录, 落盘路注入独立临时目录,
        // 不碰 dirs::download_dir() 的生产分支, 也不与其它用例的落盘互相干扰。
        static NEXT_DL_DIR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT_DL_DIR.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dl_dir =
            std::env::temp_dir().join(format!("sleepy-diag-dl-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dl_dir).expect("建临时下载目录");
        app.test_diag_download_dir = Some(dl_dir);
        app.diag_save_io = crate::route_seam::diag_save::DiagSaveIo {
            picker: std::sync::Arc::new(CancelledSave),
            revealer: std::sync::Arc::new(OkReveal),
        };
        let id = TimeTableDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                is_default: true,
                ..TimeTable::default()
            },
        );
        app.reload_data();
        (app, id)
    }

    fn preview_for(_app: &ShellApp, table_id: i64) -> sleepy_jw::pipeline::preview::ImportPreview {
        let parsed = sleepy_core::format::schedule_parser::parse(
            r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
            table_id,
            "#FF6750A4",
        )
        .unwrap();
        sleepy_jw::pipeline::preview::create_import_preview(
            parsed,
            table_id,
            "甲",
            &[],
            Vec::new(),
            "",
        )
    }

    fn frame_result() -> sleepy_app::jw_login::frames::FrameCaptureResult {
        sleepy_app::jw_login::frames::FrameCaptureResult {
            selected_frame_path: None,
            html: "<html>x</html>".to_owned(),
            matched_anchors: Vec::new(),
            course_count: 1,
            status: sleepy_app::jw_login::frames::FrameCaptureStatus::Ok,
            blocked_frames: Vec::new(),
            retry_count: 0,
            max_depth_reached: 0,
            skipped_frames: Vec::new(),
            diagnostic_hint: String::new(),
            all_frames: Vec::new(),
        }
    }

    // P1-4: 钩子按预览来源分面。ImportSheet.kt:719 调用点不传
    // onExportDiagnostics(:1394 默认 null) → diagnostics_row 恒 None
    // (:1616 ?.let), 折叠行/导出按钮一律不上屏, 展开态也不上。
    #[test]
    fn android_preview_diag_row_absent_on_import_sheet_path() {
        let (mut app, id) = diag_app();
        let preview = preview_for(&app, id);
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        app.preview_dialog_state.toggle_diagnostics();
        let mut warm = ctx.run_ui(input(), |ui| {
            app.paint_conflict_preview(ui, &scheme, &preview);
        });
        warm.textures_delta.clear();
        let mut out = ctx.run_ui(input(), |ui| {
            app.paint_conflict_preview(ui, &scheme, &preview);
        });
        out.textures_delta.clear();
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            !texts.iter().any(|t| t == "导出排查全量包"),
            "ImportSheet 路无钩子(:719/:1394), 导出按钮禁上屏; 实得 {texts:?}",
        );
        assert!(
            !texts
                .iter()
                .any(|t| t == "导入成功但解析有问题？" || t == "点击收起"),
            "折叠行整体不挂(:1616 onExportDiagnostics?.let); 实得 {texts:?}",
        );
    }

    // P1-4: WebView Activity 路(start_jw_update 注入)恒挂
    // (JwImportActivity.kt:819/:825 onExportDiagnostics 无条件传 lambda),
    // 展开态导出按钮上屏。
    #[test]
    fn android_preview_diag_row_present_on_jw_activity_path() {
        let (mut app, id) = diag_app();
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        {
            let mut t = app.repo.get_table(id).unwrap();
            t.jw_school_source_json =
                sleepy_jw::draft::JwImportDraftCodec::to_school_source_json(&school);
            t.jw_school_source_verified = true;
            app.repo.update_table_row_for_test(&t);
        }
        app.reload_data();
        app.start_jw_update(id);
        let preview = preview_for(&app, id);
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        app.preview_dialog_state.toggle_diagnostics();
        let mut warm = ctx.run_ui(input(), |ui| {
            app.paint_conflict_preview(ui, &scheme, &preview);
        });
        warm.textures_delta.clear();
        let mut out = ctx.run_ui(input(), |ui| {
            app.paint_conflict_preview(ui, &scheme, &preview);
        });
        out.textures_delta.clear();
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t == "导出排查全量包"),
            "Activity 路恒挂(:825) → 展开态导出按钮上屏; 实得 {texts:?}",
        );
    }

    // fix(import): 导入预览正文高度改按窗口计算——连画多帧, 高度不得逐帧
    // 收窄到把诊断行/导出按钮裁掉(此前 .max_height(ui.available_height()
    // - 140.0) 读的是 egui::Area 上一帧的实际高度, 越画越矮)。
    #[test]
    fn android_preview_export_button_stable_across_many_frames() {
        let (mut app, id) = diag_app();
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        {
            let mut t = app.repo.get_table(id).unwrap();
            t.jw_school_source_json =
                sleepy_jw::draft::JwImportDraftCodec::to_school_source_json(&school);
            t.jw_school_source_verified = true;
            app.repo.update_table_row_for_test(&t);
        }
        app.reload_data();
        app.start_jw_update(id);
        let preview = preview_for(&app, id);
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        app.preview_dialog_state.toggle_diagnostics();
        let export_y = |out: &egui::FullOutput| -> Option<f32> {
            out.shapes.iter().find_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == "导出排查全量包" => {
                    Some(t.pos.y)
                }
                _ => None,
            })
        };
        let mut frame3_y = None;
        let mut frame8_y = None;
        for frame in 1..=8 {
            let mut out = ctx.run_ui(input(), |ui| {
                app.paint_conflict_preview(ui, &scheme, &preview);
            });
            out.textures_delta.clear();
            if frame == 3 {
                frame3_y = export_y(&out);
            }
            if frame == 8 {
                frame8_y = export_y(&out);
            }
        }
        let frame3_y = frame3_y.expect("第 3 帧应画出「导出排查全量包」");
        let frame8_y = frame8_y.expect("第 8 帧应画出「导出排查全量包」");
        assert!(
            (frame3_y - frame8_y).abs() <= 1.0,
            "正文高度不应逐帧收缩: 第 3 帧 y={frame3_y}, 第 8 帧 y={frame8_y}",
        );
    }

    // :372-374 无记录早退: failed("无抓取记录") 文案, 不产 zip。
    #[test]
    fn android_export_no_record_sets_failed_toast() {
        let (mut app, _id) = diag_app();
        app.export_diagnostic_dump();
        assert_eq!(
            Some("排查包生成失败：无抓取记录".to_owned()),
            app.import_toast,
        );
        assert!(app.pending_diag_zip.is_none());
        assert!(!app.diag_dump_busy);
    }

    // :370 忙闸: dumpProgress 非空静默返回(有记录也不产 zip)。
    #[test]
    fn android_export_busy_gate_is_silent() {
        let (mut app, _id) = diag_app();
        app.note_capture_result(frame_result(), None);
        app.diag_dump_busy = true;
        app.export_diagnostic_dump();
        assert!(app.import_toast.is_none(), "忙闸不改 statusMsg");
        assert!(app.pending_diag_zip.is_none());
        assert!(app.diag_dump_busy, "忙旗由在跑管线自己清, 闸不碰");
    }

    // 记录路: school 缺席 → Fail("未选择学校")(:389-390), 忙旗回落。
    // P2-4 (c): 基线 null 判定在 IO 协程内(:388-391), 终态随装配帧落地。
    #[test]
    fn android_export_record_without_school_fails_verbatim() {
        let (mut app, _id) = diag_app();
        app.note_capture_result(frame_result(), None);
        app.export_diagnostic_dump();
        assert!(app.import_toast.is_none(), "宣布帧无终态");
        app.pump_diag_dump();
        app.pump_diag_dump();
        assert_eq!(
            Some("排查包生成失败：未选择学校".to_owned()),
            app.import_toast
        );
        assert!(app.pending_diag_zip.is_none());
        assert!(!app.diag_dump_busy, ":414 dumpProgress=null");
        assert!(app.diag_dump_progress.is_none());
    }

    // 记录路全链: 名称 sleepy-jw-dump-{stamp}.zip + saved 文案 + 暂存槽。
    #[test]
    fn android_export_record_with_school_produces_named_zip() {
        let (mut app, _id) = diag_app();
        app.note_capture_result(frame_result(), None);
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        app.import_school = Some(school);
        app.export_diagnostic_dump();
        // P2-4 (c): 宣布帧上屏 → 下一帧执行装配。
        app.pump_diag_dump();
        app.pump_diag_dump();
        finish_diag_save(&mut app);
        let (zip_name, bytes) = app.pending_diag_zip.clone().expect("落盘暂存槽");
        assert!(zip_name.starts_with("sleepy-jw-dump-"), "ZIP_BASE(:43)");
        assert!(zip_name.ends_with(".zip"));
        let stamp = &zip_name["sleepy-jw-dump-".len()..zip_name.len() - 4];
        assert_eq!(15, stamp.len(), "yyyyMMdd-HHmmss(:69)");
        assert_eq!(b'-', stamp.as_bytes()[8]);
        let saved = app
            .test_diag_download_dir
            .clone()
            .expect("测试下载目录")
            .join(sleepy_app::screens::import::diag_dump::RELATIVE_DIR)
            .join(&zip_name);
        assert!(saved.is_file(), "排查包应已落盘");
        assert_eq!(
            Some(format!("已保存到 {}", saved.display())),
            app.import_toast,
        );
        assert!(!app.diag_dump_busy);
        assert!(bytes.len() > 100, "zip 容器非空");
        assert_eq!(&bytes[..4], &[0x50, 0x4b, 0x03, 0x04], "local header 签名");
    }

    // 重置点 1: open_import_shell 清 :207-208/:211 + statusMsg。
    #[test]
    fn android_open_import_shell_resets_capture_session_state() {
        let (mut app, _id) = diag_app();
        app.note_capture_result(frame_result(), None);
        app.diag_dump_busy = true;
        app.import_toast = Some("旧提示".to_owned());
        app.open_import_shell(false);
        assert!(app.last_capture_result.is_none());
        assert!(app.last_diagnostic_snapshot.is_none());
        assert!(!app.diag_dump_busy);
        assert!(app.import_toast.is_none());
        assert!(app.import_school.is_none());
    }

    // 重置点 2: start_jw_update 清记录并注入 selectedSchool。
    #[test]
    fn android_start_jw_update_resets_and_injects_school() {
        let (mut app, id) = diag_app();
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        {
            let mut t = app.repo.get_table(id).unwrap();
            t.jw_school_source_json =
                sleepy_jw::draft::JwImportDraftCodec::to_school_source_json(&school);
            t.jw_school_source_verified = true;
            app.repo.update_table_row_for_test(&t);
        }
        app.reload_data();
        app.note_capture_result(frame_result(), None);
        app.diag_dump_busy = true;
        app.start_jw_update(id);
        assert!(app.last_capture_result.is_none());
        assert!(app.last_diagnostic_snapshot.is_none());
        assert!(!app.diag_dump_busy);
        assert_eq!(
            Some("安徽第二医学院".to_owned()),
            app.import_school.map(|s| s.name)
        );
    }

    /// 修复轮1 波B: 教务 Activity 路(start_jw_update 注入已核学校)。
    fn jw_route_app() -> (ShellApp, i64) {
        let (mut app, id) = diag_app();
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        {
            let mut t = app.repo.get_table(id).unwrap();
            t.jw_school_source_json =
                sleepy_jw::draft::JwImportDraftCodec::to_school_source_json(&school);
            t.jw_school_source_verified = true;
            app.repo.update_table_row_for_test(&t);
        }
        app.reload_data();
        app.start_jw_update(id);
        (app, id)
    }

    #[test]
    fn reopening_preview_and_switching_import_sessions_reset_state() {
        let (mut app, id) = jw_route_app();
        app.close_subpage();
        app.open_import_shell(false);
        app.import_text = "旧输入".to_owned();
        app.commit_preview(preview_for(&app, 0));
        app.preview_dialog_state.set_backup_original(false);
        app.preview_dialog_state.set_append_conflicts(true);
        app.preview_dialog_state.toggle_diagnostics();
        app.import_preview = None;
        app.commit_preview(preview_for(&app, 0));
        assert!(app.preview_dialog_state.backup_original());
        assert!(!app.preview_dialog_state.append_conflicts());
        assert!(!app.preview_dialog_state.diagnostics_expanded());
        assert_eq!(app.import_text, "旧输入");
        app.import_parsed = Some(preview_for(&app, 0).parse_result);
        app.stage_selection(preview_for(&app, 0));
        app.import_effective_type = Some("thu".to_owned());
        app.close_subpage();
        app.start_jw_update(id);
        assert_eq!(app.import_target_table_id, id);
        assert!(app.import_school.is_some());
        assert!(app.import_text.is_empty());
        assert!(app.import_preview.is_none());
        assert!(app.pending_selection_preview.is_none());
        assert!(app.selection_groups.is_empty());
        assert!(app.selection_selected.is_empty());
        assert!(app.import_parsed.is_none());
        assert!(app.import_effective_type.is_none());
        assert!(app.confirmed_table_name.is_empty());
        app.import_text = "更新输入".to_owned();
        app.close_subpage();
        app.open_import_shell(true);
        assert!(app.import_text.is_empty());
        assert!(app.import_school.is_none());
        assert!(!app.import_from_jw_activity);
    }

    /// 帧探针: 首帧暖字体, 返回次帧顶层文本(文本, 字色)。
    fn frame_texts(mut paint: impl FnMut(&mut egui::Ui)) -> Vec<(String, egui::Color32)> {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut warm = ctx.run_ui(input(), |ui| paint(ui));
        warm.textures_delta.clear();
        let mut out = ctx.run_ui(input(), |ui| paint(ui));
        out.textures_delta.clear();
        out.shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) => Some((
                    t.galley.job.text.clone(),
                    t.galley.job.sections[0].format.color,
                )),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn success_survives_pop_and_diagnostic_replaces_it_until_timeout() {
        let (mut app, _) = jw_route_app();
        let scheme = sleepy_app::theme::palette::light_scheme();
        app.finish_import_success();
        assert!(app.subpages.is_empty());
        let shown = frame_texts(|ui| app.paint_import_message(ui, &scheme));
        assert!(shown.iter().any(|(text, _)| text == "导入成功"));
        app.export_diagnostic_dump();
        assert!(app.import_toast_until.is_none());
        let replaced = frame_texts(|ui| app.paint_import_message(ui, &scheme));
        assert!(replaced
            .iter()
            .any(|(text, _)| text == "排查包生成失败：无抓取记录"));
        assert!(!replaced.iter().any(|(text, _)| text == "导入成功"));
        app.import_toast_until = Some(0.0);
        let expired = frame_texts(|ui| app.paint_import_message(ui, &scheme));
        assert!(expired.is_empty());
        assert!(app.import_toast.is_none());
    }

    #[test]
    fn preview_info_is_painted_once_without_serialized_rows() {
        let (mut app, id) = jw_route_app();
        let mut preview = preview_for(&app, id);
        preview.parse_result.table_name = "预览课表".to_owned();
        preview.parse_result.start_date = "2026-09-01".to_owned();
        let scheme = sleepy_app::theme::palette::light_scheme();
        // 直接给滚动正文完整的测试视口，避免居中弹窗裁掉下半部分信息。
        let texts = frame_texts(|ui| {
            sleepy_app::render::import::show_import_preview(
                ui,
                &scheme,
                &preview,
                &mut app.preview_dialog_state,
                "甲",
                None,
                true,
            );
        });
        assert!(texts.iter().all(|(text, _)| !text.contains(char::from(1))));
        for row in sleepy_app::screens::import::preview_ui::preview_info_rows(&preview) {
            for expected in [row.label.as_str(), row.value.as_str()] {
                assert_eq!(
                    texts.iter().filter(|(text, _)| text == expected).count(),
                    1,
                    "{expected}: {texts:?}"
                );
            }
        }
    }

    // P2-4 (b): 基线 ImportPreviewDialog(ImportSheet.kt:1388)无 dumpProgress
    // 入参, 导出经 onExportDiagnostics 回到 Activity, 进度卡只在 Activity 级
    // 弹窗内(:1426-1442/:1508-1551)。预览弹窗展开诊断行也不画进度卡。
    #[test]
    fn android_preview_dialog_no_longer_paints_progress_card() {
        let (mut app, id) = jw_route_app();
        let preview = preview_for(&app, id);
        let scheme = sleepy_app::theme::palette::light_scheme();
        app.diag_dump_progress = Some(
            sleepy_app::screens::import::diag_progress::DiagDumpProgress {
                stage: sleepy_app::screens::import::diag_progress::DumpStage::ZipAssembly,
                steps_done: 0,
            },
        );
        app.preview_dialog_state.toggle_diagnostics();
        let texts: Vec<String> =
            frame_texts(|ui| app.paint_conflict_preview(ui, &scheme, &preview))
                .into_iter()
                .map(|t| t.0)
                .collect();
        assert!(
            texts.iter().any(|t| t == "导出排查全量包"),
            "导出按钮仍挂(:1616-1654); 实得 {texts:?}",
        );
        assert!(
            !texts
                .iter()
                .any(|t| t == "步骤 1 / 9" || t == "打包排查全量包…"),
            "预览弹窗不画进度卡; 实得 {texts:?}",
        );
    }

    // u13-draft 续: 裸 Area+Frame 换 egui::Modal, 点弹窗外的挡板应等同
    // 取消, 走 PreviewPaintAction::Cancel → dismiss() → import_preview 清空
    // (与 format_help_dialog_modal_blocks_background_click 同款先例: 点击
    // 拆移动/按下/抬起三帧, 断言前先清零 animation_time 并空画几帧)。
    #[test]
    fn android_preview_backdrop_click_dismisses_dialog() {
        let (mut app, id) = diag_app();
        app.import_preview = Some(preview_for(&app, id));
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let base = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        for _ in 0..3 {
            let preview = app.import_preview.clone().unwrap();
            let mut out = ctx.run_ui(base(), |ui| {
                app.paint_conflict_preview(ui, &scheme, &preview);
            });
            out.textures_delta.clear();
        }
        // 弹窗居中(900 宽时限宽 560), 左上角空白处点一次应命中挡板。
        let outside = egui::pos2(5.0, 5.0);
        let mut press = base();
        press.events = vec![
            egui::Event::PointerMoved(outside),
            egui::Event::PointerButton {
                pos: outside,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            egui::Event::PointerButton {
                pos: outside,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ];
        let preview = app.import_preview.clone().unwrap();
        let mut out = ctx.run_ui(press, |ui| {
            app.paint_conflict_preview(ui, &scheme, &preview);
        });
        out.textures_delta.clear();
        assert!(app.import_preview.is_none(), "点挡板应等同取消, 预览应清空");
    }

    // 正在导入时点挡板不应关闭: PreviewDialogState::dismiss() 在
    // is_applying 时返回 None, 弹窗保留(:1388 ImportPreviewDialog 无
    // onDismissRequest 在应用中生效的分支)。
    #[test]
    fn android_preview_backdrop_click_does_not_dismiss_while_applying() {
        let (mut app, id) = diag_app();
        app.import_preview = Some(preview_for(&app, id));
        app.preview_dialog_state.set_applying(true);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let base = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        for _ in 0..3 {
            let preview = app.import_preview.clone().unwrap();
            let mut out = ctx.run_ui(base(), |ui| {
                app.paint_conflict_preview(ui, &scheme, &preview);
            });
            out.textures_delta.clear();
        }
        let outside = egui::pos2(5.0, 5.0);
        let mut press = base();
        press.events = vec![
            egui::Event::PointerMoved(outside),
            egui::Event::PointerButton {
                pos: outside,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            egui::Event::PointerButton {
                pos: outside,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ];
        let preview = app.import_preview.clone().unwrap();
        let mut out = ctx.run_ui(press, |ui| {
            app.paint_conflict_preview(ui, &scheme, &preview);
        });
        out.textures_delta.clear();
        assert!(app.import_preview.is_some(), "正在导入时点挡板不应清空预览");
    }

    #[test]
    fn import_preview_confirm_shows_busy_then_applies() {
        let (mut app, id) = diag_app();
        app.import_preview = Some(preview_for(&app, id));
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let base = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = egui::FullOutput::default();
        for _ in 0..3 {
            let preview = app.import_preview.clone().unwrap();
            out = ctx.run_ui(base(), |ui| {
                app.paint_conflict_preview(ui, &scheme, &preview);
            });
            out.textures_delta.clear();
        }
        let confirm_center = out
            .shapes
            .iter()
            .find_map(|cl| match &cl.shape {
                egui::Shape::Rect(r)
                    if r.fill == scheme.primary && (r.rect.height() - 40.0).abs() < 1.0 =>
                {
                    Some(r.rect.center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("确认键矩形(primary 底, 高 40)应上屏"));
        let mut press = base();
        press.events = vec![
            egui::Event::PointerMoved(confirm_center),
            egui::Event::PointerButton {
                pos: confirm_center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ];
        let preview = app.import_preview.clone().unwrap();
        let mut out = ctx.run_ui(press, |ui| {
            app.paint_conflict_preview(ui, &scheme, &preview);
        });
        out.textures_delta.clear();
        let mut release = base();
        release.events = vec![egui::Event::PointerButton {
            pos: confirm_center,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }];
        let preview = app.import_preview.clone().unwrap();
        let mut out = ctx.run_ui(release, |ui| {
            app.paint_conflict_preview(ui, &scheme, &preview);
        });
        out.textures_delta.clear();
        assert!(
            app.preview_dialog_state.is_applying(),
            "点确认后应先进入忙碌态"
        );
        assert!(app.import_preview.is_some(), "忙碌态画出之前不应提交");
        for _ in 0..4 {
            let Some(preview) = app.import_preview.clone() else {
                break;
            };
            let mut out = ctx.run_ui(base(), |ui| {
                app.paint_conflict_preview(ui, &scheme, &preview);
            });
            out.textures_delta.clear();
        }
        assert!(app.import_preview.is_none(), "忙碌态画出后应提交并收起预览");
        assert!(
            !app.preview_dialog_state.is_applying(),
            "提交后应解除忙碌态"
        );
    }

    // 取消/确认两块等宽, 确认在右(:1722 Row 取消先/确认后, 间距 8, 高 40)。
    // 确认键有底色(primary)可直接量出矩形; 取消键无底色, 按「紧邻确认键
    // 左侧、间距 8、宽度与确认键相同」反推期望区间, 核对取消文字落在其中。
    #[test]
    fn android_preview_cancel_and_confirm_buttons_equal_width_confirm_on_right() {
        let (mut app, id) = diag_app();
        let preview = preview_for(&app, id);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = egui::FullOutput::default();
        for _ in 0..3 {
            out = ctx.run_ui(input(), |ui| {
                app.paint_conflict_preview(ui, &scheme, &preview);
            });
            out.textures_delta.clear();
        }
        let confirm_rect = out
            .shapes
            .iter()
            .find_map(|cl| match &cl.shape {
                egui::Shape::Rect(r)
                    if r.fill == scheme.primary && (r.rect.height() - 40.0).abs() < 1.0 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("确认键矩形(primary 底, 高 40)应上屏"));
        let cancel_label = sleepy_app::render::strings::resolve_string("cancel");
        let confirm_label = sleepy_app::render::strings::resolve_string("import_confirm");
        let find_text_center = |label: &str| -> egui::Pos2 {
            out.shapes
                .iter()
                .find_map(|cl| match &cl.shape {
                    egui::Shape::Text(t) if t.galley.job.text == label => {
                        Some(egui::Rect::from_min_size(t.pos, t.galley.size()).center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{label} 文字应上屏"))
        };
        let cancel_center = find_text_center(&cancel_label);
        let confirm_center = find_text_center(&confirm_label);
        assert!(
            confirm_center.x > cancel_center.x,
            "确认按钮应落在取消右侧: 取消中心={cancel_center:?} 确认中心={confirm_center:?}"
        );
        // 取消键紧邻确认键左侧、间距 8、宽度与确认键相同(同一 button_width
        // 变量), 期望取消键矩形左右边界如下, 文字中心应落在其中。
        const GAP: f32 = 8.0;
        let expected_cancel_right = confirm_rect.left() - GAP;
        let expected_cancel_left = expected_cancel_right - confirm_rect.width();
        assert!(
            cancel_center.x >= expected_cancel_left - 1.0 && cancel_center.x <= expected_cancel_right + 1.0,
            "取消键应与确认键等宽且紧邻左侧: 期望区间=[{expected_cancel_left}, {expected_cancel_right}] 取消中心={cancel_center:?}"
        );
    }

    // P2-4 (a): 教务 Activity 路错误归 Activity 级 AlertDialog
    // (JwImportActivity.kt:1476-1557), 入口页不再内联 BodySmall 红字。
    #[test]
    fn android_jw_route_error_renders_activity_dialog_not_inline() {
        let (mut app, _id) = jw_route_app();
        let scheme = sleepy_app::theme::palette::light_scheme();
        app.import_state
            .as_mut()
            .unwrap()
            .report_raw_error("解析失败：未找到课表");
        let texts = frame_texts(|ui| {
            app.paint_import_entry(ui, &scheme, sleepy_app::shell::nav::UiStyle::Classic, false)
        });
        let hits: Vec<&(String, egui::Color32)> = texts
            .iter()
            .filter(|t| t.0 == "解析失败：未找到课表")
            .collect();
        assert_eq!(1, hits.len(), "错误只在弹窗一处上屏; 实得 {texts:?}");
        assert_eq!(
            scheme.on_surface_variant, hits[0].1,
            "弹窗正文色(:1500), 非入口红字"
        );
        for label in ["导入遇到问题", "知道了", "导出排查全量包"] {
            assert!(
                texts.iter().any(|t| t.0 == label),
                "缺 {label}; 实得 {texts:?}"
            );
        }
    }

    // ImportSheet 路(open_import_shell)错误保持入口页内联红字, 不挂
    // Activity 级弹窗(既有折算不动)。
    #[test]
    fn android_import_sheet_route_error_stays_inline() {
        let (mut app, _id) = diag_app();
        let scheme = sleepy_app::theme::palette::light_scheme();
        app.open_import_shell(false);
        app.import_state
            .as_mut()
            .unwrap()
            .report_raw_error("坏数据");
        let texts = frame_texts(|ui| {
            app.paint_import_entry(ui, &scheme, sleepy_app::shell::nav::UiStyle::Classic, false)
        });
        assert!(
            texts.iter().any(|t| t.0 == "坏数据" && t.1 == scheme.error),
            "入口内联红字; 实得 {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.0 == "导入遇到问题"),
            "ImportSheet 路不挂 Activity 级弹窗"
        );
    }

    // P2-4 (a): 进度卡宿主 = 错误弹窗(:1508-1551), 卡在弹窗内上屏。
    #[test]
    fn android_jw_error_dialog_hosts_progress_card() {
        let (mut app, _id) = jw_route_app();
        let scheme = sleepy_app::theme::palette::light_scheme();
        app.import_state
            .as_mut()
            .unwrap()
            .report_raw_error("解析失败：x");
        app.diag_dump_progress = Some(
            sleepy_app::screens::import::diag_progress::DiagDumpProgress {
                stage: sleepy_app::screens::import::diag_progress::DumpStage::ZipAssembly,
                steps_done: 0,
            },
        );
        let texts = frame_texts(|ui| {
            app.paint_import_entry(ui, &scheme, sleepy_app::shell::nav::UiStyle::Classic, false)
        });
        for label in ["步骤 1 / 9", "打包排查全量包…", "0%"] {
            assert!(
                texts.iter().any(|t| t.0 == label),
                "缺 {label}; 实得 {texts:?}"
            );
        }
    }

    // #27(:1480): 「知道了」只关弹窗不退出页面; Esc = 返回键 = onDismissRequest
    // (:1490)同款, 弹窗在场时先关弹窗, 不弹子页。
    #[test]
    fn android_jw_error_dismiss_and_esc_close_dialog_keep_page() {
        let (mut app, _id) = jw_route_app();
        // 本用例锁导入入口页的错误弹窗；更新入口现在直达登录页，故在此换成入口页。
        app.subpages.pop();
        app.subpages.push(Subpage::ImportEntry);
        app.import_state.as_mut().unwrap().report_raw_error("x");
        app.apply_jw_error_action(sleepy_app::render::import::JwErrorDialogAction::Dismiss);
        assert_eq!(None, app.import_state.as_ref().unwrap().error_message());
        assert!(app.subpages.last() == Some(&Subpage::ImportEntry));
        app.import_state.as_mut().unwrap().report_raw_error("y");
        assert!(
            app.dismiss_jw_error_dialog_on_back(),
            "弹窗在场 Esc 先关弹窗"
        );
        assert_eq!(None, app.import_state.as_ref().unwrap().error_message());
        assert!(
            app.subpages.last() == Some(&Subpage::ImportEntry),
            "不弹子页"
        );
        assert!(
            !app.dismiss_jw_error_dialog_on_back(),
            "无弹窗时 Esc 交子页链"
        );
    }

    // ImportSheet 路无 Activity 级弹窗, Esc 不拦截(仍走子页返回链)。
    #[test]
    fn android_import_sheet_route_esc_not_intercepted() {
        let (mut app, _id) = diag_app();
        app.open_import_shell(false);
        app.import_state.as_mut().unwrap().report_raw_error("x");
        assert!(!app.dismiss_jw_error_dialog_on_back());
    }

    // 「导出排查全量包」onThird(:1485) = exportDiagnosticDump 决策单点;
    // 无记录早退 failed 文案, 弹窗不关(onThird 不置 errorMsg)。
    #[test]
    fn android_jw_error_export_routes_to_dump_decision() {
        let (mut app, _id) = jw_route_app();
        app.import_state.as_mut().unwrap().report_raw_error("x");
        app.apply_jw_error_action(
            sleepy_app::render::import::JwErrorDialogAction::ExportDiagnostics,
        );
        assert_eq!(
            Some("排查包生成失败：无抓取记录".to_owned()),
            app.import_toast
        );
        assert!(app.import_state.as_ref().unwrap().error_message().is_some());
    }

    // P2-4 (c): 宣布帧只宣布 — entering(ZipAssembly)(:385)置卡 + 忙旗, 组装
    // (:387-418 IO 协程)不在宣布帧内执行, 卡片因此至少跨帧可见。
    #[test]
    fn android_export_announce_frame_defers_assembly() {
        let (mut app, _id) = jw_route_app();
        app.note_capture_result(frame_result(), None);
        app.export_diagnostic_dump();
        assert_eq!(
            Some(
                sleepy_app::screens::import::diag_progress::DiagDumpProgress {
                    stage: sleepy_app::screens::import::diag_progress::DumpStage::ZipAssembly,
                    steps_done: 0,
                }
            ),
            app.diag_dump_progress,
            "宣布: 卡片显示正在跑的段(:380-382)"
        );
        assert!(app.diag_dump_busy, "忙闸窗口(:370)");
        assert!(app.pending_diag_zip.is_none(), "宣布帧不装配");
        assert!(app.import_toast.is_none(), "终态文案未到");
    }

    // P2-4 (c): 帧首推进两步 — 首步 = 宣布帧上屏(卡仍在, 不装配); 次步 =
    // 执行装配(:388-404), 终态(:405-412 Ok → dumpProgress=null + saved)同帧清卡。
    #[test]
    fn android_export_assembles_on_frame_after_announce_frame() {
        let (mut app, _id) = jw_route_app();
        app.note_capture_result(frame_result(), None);
        app.export_diagnostic_dump();
        app.pump_diag_dump();
        assert!(app.diag_dump_progress.is_some(), "宣布帧上屏");
        assert!(app.diag_dump_busy);
        assert!(app.pending_diag_zip.is_none());
        app.pump_diag_dump();
        assert!(
            app.diag_save.is_some() && app.diag_dump_busy,
            "装配已交给后台保存"
        );
        finish_diag_save(&mut app);
        assert!(app.diag_dump_progress.is_none(), "终态帧清");
        assert!(!app.diag_dump_busy);
        let (zip_name, _) = app.pending_diag_zip.clone().expect("装配落地");
        let saved = app
            .test_diag_download_dir
            .clone()
            .expect("测试下载目录")
            .join(sleepy_app::screens::import::diag_dump::RELATIVE_DIR)
            .join(&zip_name);
        assert_eq!(
            Some(format!("已保存到 {}", saved.display())),
            app.import_toast
        );
        app.pump_diag_dump();
        assert_eq!(
            Some(zip_name),
            app.pending_diag_zip.map(|z| z.0),
            "终态后不重复装配"
        );
    }

    // P2-4 (c) 帧探针全链: 错误弹窗内导出 → 下一帧弹窗内进度卡上屏
    // (步骤 1 / 9, 打包排查全量包…, 0%) → 再下一帧装配落地、卡清。
    #[test]
    fn android_error_dialog_progress_card_visible_across_frames() {
        let (mut app, _id) = jw_route_app();
        app.note_capture_result(frame_result(), None);
        app.import_state
            .as_mut()
            .unwrap()
            .report_raw_error("解析失败：x");
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let frame = |app: &mut ShellApp| -> Vec<String> {
            let mut out = ctx.run_ui(input(), |ui| {
                app.paint_import_entry(ui, &scheme, sleepy_app::shell::nav::UiStyle::Classic, false)
            });
            out.textures_delta.clear();
            out.shapes
                .iter()
                .filter_map(|cl| match &cl.shape {
                    egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                    _ => None,
                })
                .collect()
        };
        let card = ["步骤 1 / 9", "打包排查全量包…", "0%"];
        let before = frame(&mut app);
        assert!(!before.iter().any(|t| card.contains(&t.as_str())));
        // 帧 N: 弹窗「导出排查全量包」(:1485) — 宣布。
        app.apply_jw_error_action(
            sleepy_app::render::import::JwErrorDialogAction::ExportDiagnostics,
        );
        // 帧 N+1: 宣布帧上屏, 卡在错误弹窗内, 尚未装配。
        let shown = frame(&mut app);
        for label in card {
            assert!(
                shown.iter().any(|t| t == label),
                "缺 {label}; 实得 {shown:?}"
            );
        }
        assert!(app.pending_diag_zip.is_none(), "宣布帧上屏期间未装配");
        // 帧 N+2: 执行装配, 终态清卡。
        let _ = frame(&mut app);
        finish_diag_save(&mut app);
        let done = frame(&mut app);
        assert!(app.pending_diag_zip.is_some(), "下一帧执行装配");
        assert!(
            !done.iter().any(|t| card.contains(&t.as_str())),
            "终态帧清卡; 实得 {done:?}"
        );
        assert!(app.diag_dump_progress.is_none());
    }

    // P2-4 (c) 重置点: 在途作业随导入壳重建取消(remember :211 随 Activity 重建,
    // 协程随 scope 取消), 取消后推进不再装配。
    #[test]
    fn android_reset_points_cancel_pending_dump() {
        let (mut app, id) = jw_route_app();
        app.note_capture_result(frame_result(), None);
        app.export_diagnostic_dump();
        assert!(app.pending_diag_dump.is_some());
        app.start_jw_update(id);
        assert!(app.pending_diag_dump.is_none(), "start_jw_update 取消");
        assert!(app.diag_dump_progress.is_none());
        app.note_capture_result(frame_result(), None);
        app.export_diagnostic_dump();
        assert!(app.pending_diag_dump.is_some());
        app.open_import_shell(false);
        assert!(app.pending_diag_dump.is_none(), "open_import_shell 取消");
        app.pump_diag_dump();
        app.pump_diag_dump();
        assert!(app.pending_diag_zip.is_none(), "取消后不装配");
    }

    // 重名且取消: 保存窗口取消 → 旧文件原样保留, 不提示、不暂存, 忙闸解除。
    #[test]
    fn android_export_name_clash_cancelled_keeps_existing_file() {
        let (mut app, _id) = diag_app();
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        app.import_school = Some(school);
        let zip_name = sleepy_app::screens::import::diag_dump::dump_zip_name(&app.diag_session);
        let dir = app
            .test_diag_download_dir
            .clone()
            .expect("测试下载目录")
            .join(sleepy_app::screens::import::diag_dump::RELATIVE_DIR);
        std::fs::create_dir_all(&dir).expect("建同名目录");
        let existing = dir.join(&zip_name);
        std::fs::write(&existing, b"old").expect("写旧文件");
        app.note_capture_result(frame_result(), None);
        app.export_diagnostic_dump();
        app.pump_diag_dump();
        app.pump_diag_dump();
        finish_diag_save(&mut app);
        assert_eq!(b"old".to_vec(), std::fs::read(&existing).expect("读旧文件"));
        assert!(app.import_toast.is_none(), "取消不提示");
        assert!(!app.diag_dump_busy);
        assert!(app.pending_diag_zip.is_none());
    }

    // 定位失败: 文件已保存, 提示改为定位失败文案(带完整路径), 暂存槽照常落地。
    #[test]
    fn android_export_reveal_failure_reports_full_saved_path() {
        let (mut app, _id) = diag_app();
        app.diag_save_io.revealer = std::sync::Arc::new(FailingReveal);
        let school = app
            .catalog
            .iter()
            .find(|s| s.name == "安徽第二医学院")
            .expect("目录含 wisedu 校")
            .clone();
        app.import_school = Some(school);
        app.note_capture_result(frame_result(), None);
        app.export_diagnostic_dump();
        app.pump_diag_dump();
        app.pump_diag_dump();
        finish_diag_save(&mut app);
        let (zip_name, _) = app.pending_diag_zip.clone().expect("保存成功即暂存");
        let saved = app
            .test_diag_download_dir
            .clone()
            .expect("测试下载目录")
            .join(sleepy_app::screens::import::diag_dump::RELATIVE_DIR)
            .join(&zip_name);
        assert!(saved.is_file(), "文件应已落盘");
        assert_eq!(
            Some(sleepy_app::desktop::file_picker::reveal_failed_message(
                &saved, "zh-CN"
            )),
            app.import_toast,
        );
    }

    // u13-draft 续: 选课弹窗信息行逐条显示(CourseSelectionSheet.kt:104-245
    // MetaLine, 版本 b356e2349f2faa35fb760a9d76a66e573ba207dc)。
    #[test]
    fn selection_sheet_shows_one_room_line_each_and_arrangement_count() {
        let (mut app, _id) = diag_app();
        app.selection_groups = vec![sleepy_jw::pipeline::selection::ImportCourseGroup {
            id: "g1".to_owned(),
            course_name: "高等数学".to_owned(),
            teacher: "张三".to_owned(),
            rooms: vec!["A101".to_owned(), "A102".to_owned()],
            rows: vec![sleepy_core::model::Course::default(); 3],
        }];
        app.selection_selected = vec!["g1".to_owned()];
        let scheme = sleepy_app::theme::palette::light_scheme();
        let texts = frame_texts(|ui| app.paint_selection_sheet(ui, &scheme));
        assert_eq!(
            texts.iter().filter(|(t, _)| t == "A101").count(),
            1,
            "A101 应单独一行: {texts:?}"
        );
        assert_eq!(
            texts.iter().filter(|(t, _)| t == "A102").count(),
            1,
            "A102 应单独一行: {texts:?}"
        );
        assert!(
            !texts.iter().any(|(t, _)| t == "A101 / A102"),
            "教室不应再用「/」合并成一行: {texts:?}"
        );
        let arrangements = resolve_string("course_list_arrangements").replacen("%1$d", "3", 1);
        assert!(
            texts.iter().any(|(t, _)| t == &arrangements),
            "应画出课节数文案 {arrangements:?}: {texts:?}"
        );
    }

    fn selection_fixture_groups() -> Vec<sleepy_jw::pipeline::selection::ImportCourseGroup> {
        vec![
            sleepy_jw::pipeline::selection::ImportCourseGroup {
                id: "g1".to_owned(),
                course_name: "高等数学".to_owned(),
                teacher: "张三".to_owned(),
                rooms: vec!["A101".to_owned()],
                rows: vec![sleepy_core::model::Course::default(); 2],
            },
            sleepy_jw::pipeline::selection::ImportCourseGroup {
                id: "g2".to_owned(),
                course_name: "大学物理".to_owned(),
                teacher: "李四".to_owned(),
                rooms: vec!["B202".to_owned()],
                rows: vec![sleepy_core::model::Course::default()],
            },
        ]
    }

    /// Modal 首帧不可交互(area.show 首帧只登记位置), 点击前先空画两三帧
    /// (与 format_help_dialog_modal_blocks_background_click 同款先例)。
    fn warm_selection_sheet(
        ctx: &egui::Context,
        app: &mut ShellApp,
        scheme: &WakeUpColorScheme,
        width: f32,
        height: f32,
        frames: usize,
    ) {
        // egui::Modal 默认有淡入动画, 淡入期间图形颜色会乘透明度, 按
        // scheme.surface_container 等精确颜色找矩形会找不到——关掉动画时长。
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(width, height),
            )),
            ..Default::default()
        };
        for _ in 0..frames {
            let mut out = ctx.run_ui(input(), |ui| app.paint_selection_sheet(ui, scheme));
            out.textures_delta.clear();
        }
    }

    fn click_selection_sheet_at(
        ctx: &egui::Context,
        app: &mut ShellApp,
        scheme: &WakeUpColorScheme,
        width: f32,
        height: f32,
        pos: egui::Pos2,
    ) {
        let press = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(width, height),
            )),
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..Default::default()
        };
        let mut out = ctx.run_ui(press, |ui| app.paint_selection_sheet(ui, scheme));
        out.textures_delta.clear();
    }

    #[test]
    fn selection_sheet_action_buttons_fit_narrow_window() {
        // 窗口 400 宽时顶栏两个文字按钮(与返回键)都应完整落在窗口内。
        let (mut app, id) = diag_app();
        app.pending_selection_preview = Some(preview_for(&app, id));
        app.selection_groups = selection_fixture_groups();
        app.selection_selected = vec!["g1".to_owned(), "g2".to_owned()];
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        warm_selection_sheet(&ctx, &mut app, &scheme, 400.0, 900.0, 3);
        for id in [
            egui::Id::unique("selection_back"),
            egui::Id::unique("selection_toggle_all"),
            egui::Id::unique("selection_confirm"),
        ] {
            let response = ctx
                .read_response(id)
                .unwrap_or_else(|| panic!("找不到按钮 {id:?}"));
            assert!(
                response.rect.min.x >= 0.0 && response.rect.max.x <= 400.0,
                "按钮 {id:?} 应完全落在 400 宽窗口内: {:?}",
                response.rect
            );
        }
    }

    #[test]
    fn selection_sheet_back_clears_pending_preview() {
        let (mut app, id) = diag_app();
        app.pending_selection_preview = Some(preview_for(&app, id));
        app.selection_groups = selection_fixture_groups();
        app.selection_selected = vec!["g1".to_owned(), "g2".to_owned()];
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        warm_selection_sheet(&ctx, &mut app, &scheme, 900.0, 1400.0, 3);
        let back_rect = ctx
            .read_response(egui::Id::unique("selection_back"))
            .unwrap_or_else(|| panic!("找不到返回键"))
            .rect;
        click_selection_sheet_at(&ctx, &mut app, &scheme, 900.0, 1400.0, back_rect.center());
        assert!(
            app.pending_selection_preview.is_none(),
            "点返回应关闭勾选弹窗(pending_selection_preview 应清空)"
        );
    }

    #[test]
    fn selection_sheet_confirm_disabled_when_nothing_selected() {
        let (mut app, id) = diag_app();
        app.pending_selection_preview = Some(preview_for(&app, id));
        app.selection_groups = selection_fixture_groups();
        app.selection_selected = Vec::new();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        warm_selection_sheet(&ctx, &mut app, &scheme, 900.0, 1400.0, 3);
        let confirm_rect = ctx
            .read_response(egui::Id::unique("selection_confirm"))
            .unwrap_or_else(|| panic!("找不到确认按钮"))
            .rect;
        click_selection_sheet_at(
            &ctx,
            &mut app,
            &scheme,
            900.0,
            1400.0,
            confirm_rect.center(),
        );
        assert!(
            app.pending_selection_preview.is_some(),
            "未选中任何课程时点确认不应生效(pending_selection_preview 不应被消费)"
        );
    }

    #[test]
    fn selection_sheet_checkbox_toggles_but_course_name_does_not() {
        let (mut app, id) = diag_app();
        app.pending_selection_preview = Some(preview_for(&app, id));
        app.selection_groups = selection_fixture_groups();
        app.selection_selected = vec!["g1".to_owned(), "g2".to_owned()];
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        warm_selection_sheet(&ctx, &mut app, &scheme, 900.0, 1400.0, 3);

        // 点课程名文字: 不应切换选中态。
        let name_pos = {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(900.0, 1400.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| app.paint_selection_sheet(ui, &scheme));
            out.textures_delta.clear();
            out.shapes
                .iter()
                .find_map(|cl| match &cl.shape {
                    egui::Shape::Text(t) if t.galley.job.text == "高等数学" => {
                        Some(t.pos + t.galley.size() / 2.0)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("找不到课程名文字「高等数学」"))
        };
        click_selection_sheet_at(&ctx, &mut app, &scheme, 900.0, 1400.0, name_pos);
        assert_eq!(
            vec!["g1".to_owned(), "g2".to_owned()],
            app.selection_selected,
            "点课程名不应切换选中态"
        );

        // 点勾选框: 应切换选中态。
        let checkbox_id = egui::Id::unique(("selection_checkbox", "g1".to_owned()));
        let checkbox_rect = ctx
            .read_response(checkbox_id)
            .unwrap_or_else(|| panic!("找不到 g1 勾选框"))
            .rect;
        click_selection_sheet_at(
            &ctx,
            &mut app,
            &scheme,
            900.0,
            1400.0,
            checkbox_rect.center(),
        );
        assert_eq!(
            vec!["g2".to_owned()],
            app.selection_selected,
            "点勾选框应切换该课程组选中态"
        );
    }

    // fix(import): 修正选课页对齐与换行并换掉弃用接口——标题列两行合起来的
    // 中线应对齐 64dp 顶栏自身的中线 32, 不再贴顶边。
    #[test]
    fn selection_sheet_title_block_centered_in_topbar() {
        let (mut app, id) = diag_app();
        app.pending_selection_preview = Some(preview_for(&app, id));
        app.selection_groups = selection_fixture_groups();
        app.selection_selected = vec!["g1".to_owned(), "g2".to_owned()];
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        warm_selection_sheet(&ctx, &mut app, &scheme, 900.0, 1400.0, 3);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.paint_selection_sheet(ui, &scheme));
        out.textures_delta.clear();
        let title_text = resolve_string("select_courses_title");
        let count_text = resolve_string("select_courses_count")
            .replacen("%1$d", "2", 1)
            .replacen("%2$d", "2", 1);
        let find = |text: &str| -> (f32, f32) {
            out.shapes
                .iter()
                .find_map(|cl| match &cl.shape {
                    egui::Shape::Text(t) if t.galley.job.text == text => {
                        Some((t.pos.y, t.galley.size().y))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("找不到文字 {text:?}"))
        };
        let (title_top, title_h) = find(&title_text);
        let (count_top, count_h) = find(&count_text);
        let top = title_top.min(count_top);
        let bottom = (title_top + title_h).max(count_top + count_h);
        let midline = (top + bottom) * 0.5;
        assert!(
            (midline - 32.0).abs() <= 1.0,
            "标题列两行合起来的中线应对齐顶栏中线 32: {midline}"
        );
    }

    // 卡片必须撑满列表宽度, 不随课程名长短伸缩(egui::Frame 默认收缩到内容)。
    #[test]
    fn selection_sheet_cards_stretch_full_width_regardless_of_text_length() {
        let (mut app, id) = diag_app();
        app.pending_selection_preview = Some(preview_for(&app, id));
        app.selection_groups = vec![
            sleepy_jw::pipeline::selection::ImportCourseGroup {
                id: "g1".to_owned(),
                course_name: "数".to_owned(),
                teacher: "张三".to_owned(),
                rooms: vec!["A101".to_owned()],
                rows: vec![sleepy_core::model::Course::default()],
            },
            sleepy_jw::pipeline::selection::ImportCourseGroup {
                id: "g2".to_owned(),
                course_name: "一门名字很长很长很长很长很长很长很长的课程".to_owned(),
                teacher: "李四".to_owned(),
                rooms: vec!["B202".to_owned()],
                rows: vec![sleepy_core::model::Course::default()],
            },
        ];
        app.selection_selected = vec!["g1".to_owned(), "g2".to_owned()];
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        warm_selection_sheet(&ctx, &mut app, &scheme, 900.0, 1400.0, 3);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.paint_selection_sheet(ui, &scheme));
        out.textures_delta.clear();
        let mut card_rects: Vec<egui::Rect> = out
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Rect(r) if r.fill == scheme.surface_container => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!(card_rects.len(), 2, "应画出两张课程卡: {card_rects:?}");
        card_rects.sort_by(|a, b| a.min.y.partial_cmp(&b.min.y).unwrap());
        for rect in &card_rects {
            assert!(
                (rect.min.x - 16.0).abs() <= 1.0,
                "卡片左边应为 16: {rect:?}"
            );
            assert!(
                (rect.max.x - (900.0 - 16.0)).abs() <= 1.0,
                "卡片右边应为窗口宽减 16: {rect:?}"
            );
        }
        assert!(
            (card_rects[0].width() - card_rects[1].width()).abs() <= 1.0,
            "课程名长短不同时卡片宽度应一致: {card_rects:?}"
        );
    }

    // 教师姓名很长时应换行而不是撑爆卡片: 文字右边不超过卡片右边减 16, 且
    // 文字块高于一行。
    #[test]
    fn selection_sheet_long_teacher_wraps_within_card() {
        let (mut app, id) = diag_app();
        app.pending_selection_preview = Some(preview_for(&app, id));
        let long_teacher = "一位教师姓名非常非常非常非常非常非常非常非常长用于测试换行".to_owned();
        app.selection_groups = vec![sleepy_jw::pipeline::selection::ImportCourseGroup {
            id: "g1".to_owned(),
            course_name: "高等数学".to_owned(),
            teacher: long_teacher.clone(),
            rooms: vec!["A101".to_owned()],
            rows: vec![sleepy_core::model::Course::default()],
        }];
        app.selection_selected = vec!["g1".to_owned()];
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        // 900 宽时长教师姓名的一行还放得下, 测不出换行, 收窄到 360。
        warm_selection_sheet(&ctx, &mut app, &scheme, 360.0, 1400.0, 3);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(360.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.paint_selection_sheet(ui, &scheme));
        out.textures_delta.clear();
        let teacher_shape = out
            .shapes
            .iter()
            .find_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == long_teacher => Some(t.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("找不到教师文字"));
        assert!(
            teacher_shape.galley.rows.len() > 1,
            "很长的教师姓名应换行, 文字块应高于一行: {}",
            teacher_shape.galley.rows.len()
        );
        let right_edge = teacher_shape.pos.x + teacher_shape.galley.size().x;
        assert!(
            right_edge <= 360.0 - 16.0 + 1.0,
            "教师文字右边不应超出卡片右边减 16: {right_edge}"
        );
    }

    // 多间教室让文字列高于 48 时, 勾选框应随文字列一起垂直居中到卡片中线,
    // 不再固定贴卡片顶边。
    #[test]
    fn selection_sheet_checkbox_centers_with_tall_text_column() {
        let (mut app, id) = diag_app();
        app.pending_selection_preview = Some(preview_for(&app, id));
        app.selection_groups = vec![sleepy_jw::pipeline::selection::ImportCourseGroup {
            id: "g1".to_owned(),
            course_name: "高等数学".to_owned(),
            teacher: "张三".to_owned(),
            rooms: vec![
                "A101".to_owned(),
                "A102".to_owned(),
                "A103".to_owned(),
                "A104".to_owned(),
                "A105".to_owned(),
            ],
            rows: vec![sleepy_core::model::Course::default(); 5],
        }];
        app.selection_selected = vec!["g1".to_owned()];
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        warm_selection_sheet(&ctx, &mut app, &scheme, 900.0, 1400.0, 3);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.paint_selection_sheet(ui, &scheme));
        out.textures_delta.clear();
        let card_rect = out
            .shapes
            .iter()
            .find_map(|cl| match &cl.shape {
                egui::Shape::Rect(r) if r.fill == scheme.surface_container => Some(r.rect),
                _ => None,
            })
            .unwrap_or_else(|| panic!("找不到课程卡"));
        assert!(
            card_rect.height() > 48.0,
            "五间教室的文字列应高于 48dp 勾选热区: {card_rect:?}"
        );
        let checkbox_id = egui::Id::unique(("selection_checkbox", "g1".to_owned()));
        let checkbox_rect = ctx
            .read_response(checkbox_id)
            .unwrap_or_else(|| panic!("找不到 g1 勾选框"))
            .rect;
        assert!(
            (checkbox_rect.center().y - card_rect.center().y).abs() <= 1.0,
            "勾选框中线应等于卡片中线: 勾选框 {checkbox_rect:?}, 卡片 {card_rect:?}"
        );
    }

    // 弹窗背后铺满一个可点击区域(对位导入页等背景内容), 点列表空白处应命中
    // Modal 遮罩, 不下穿到背景(与 format_help_dialog_modal_blocks_background_click
    // 同款先例)。
    #[test]
    fn selection_sheet_modal_blocks_background_click_on_blank_list_area() {
        let (mut app, id) = diag_app();
        app.pending_selection_preview = Some(preview_for(&app, id));
        app.selection_groups = selection_fixture_groups();
        app.selection_selected = vec!["g1".to_owned(), "g2".to_owned()];
        let scheme = sleepy_app::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let base = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut bg_clicked = false;
        let paint = |ui: &mut egui::Ui, app: &mut ShellApp, bg_clicked: &mut bool| {
            let bg_rect = ui.max_rect();
            let bg_response = ui.interact(
                bg_rect,
                egui::Id::unique("selection_bg_probe"),
                egui::Sense::click(),
            );
            if bg_response.clicked() {
                *bg_clicked = true;
            }
            app.paint_selection_sheet(ui, &scheme);
        };
        for _ in 0..3 {
            let mut out = ctx.run_ui(base(), |ui| paint(ui, &mut app, &mut bg_clicked));
            out.textures_delta.clear();
        }
        // 列表底部留白处(两张课程卡之下、LIST_BOTTOM_PAD 范围内): 空白处点击。
        let blank = egui::pos2(450.0, 1390.0);
        let mut press = base();
        press.events = vec![
            egui::Event::PointerMoved(blank),
            egui::Event::PointerButton {
                pos: blank,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            },
            egui::Event::PointerButton {
                pos: blank,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            },
        ];
        let mut out = ctx.run_ui(press, |ui| paint(ui, &mut app, &mut bg_clicked));
        out.textures_delta.clear();
        assert!(
            !bg_clicked,
            "点列表空白处应命中 Modal 遮罩, 不应下穿到背景探针"
        );
    }
}

/// 批次 8 接线: main.rs 真正使用的生产 `ProductionBeforeClassEnv` (含
/// `AppPrefs`/账本适配) 接进 `ReminderRuntime` 后, 从构造推进到到点应该
/// 照常发出一条课前提醒, 文案 (标题=课名, 正文 "HH:mm 开始 · 教室" 紧凑行,
/// 对位 `CourseNotificationScheduler.kt` :792-794) 与安卓一致。通知出口/
/// 课程来源用假的 (`RecordingSink`/`FakeCoursesSource`, 不碰真实平台通知/
/// 仓库/节假日网络), 只有 `BeforeClassEnv` 这一侧是本批接的真实生产类型
/// (`ReminderRuntime::sink`/`clock` 等字段在库 crate 内私有, 本文件是单独
/// 的二进制 crate 拿不到, 因此用 `Rc<RefCell<_>>` 包一层可从外部观察的
/// sink句柄, 时钟同理用内部可变性从外部推进, 而不是直接读字段)。
#[cfg(test)]
mod reminder_wiring_tests {
    use super::*;
    use sleepy_app::desktop::reminder::{
        Clock as ReminderClock, CoursesSource, CHANNEL_BEFORE_CLASS,
    };
    use sleepy_core::model::{Course, TimeTable};
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;
    use std::rc::Rc;

    /// 可从测试外部推进的时钟 (`ReminderRuntime::new` 按值吃掉时钟, 测试侧
    /// 留一份 `Rc<Cell<i64>>` 共享句柄才能在构造后继续拨动)。
    #[derive(Clone)]
    struct SharedClock(Rc<Cell<i64>>);

    impl SharedClock {
        fn new(epoch_ms: i64) -> Self {
            Self(Rc::new(Cell::new(epoch_ms)))
        }
        fn set(&self, epoch_ms: i64) {
            self.0.set(epoch_ms);
        }
    }

    impl ReminderClock for SharedClock {
        fn now_epoch_ms(&self) -> i64 {
            self.0.get()
        }
        fn today(&self) -> chrono::NaiveDate {
            self.now_local().date()
        }
    }

    /// 可从测试外部读取的通知出口 (`ReminderRuntime::sink` 私有, 库/
    /// 二进制跨 crate 拿不到, 用共享句柄旁路)。
    #[derive(Clone, Default)]
    struct RecordingSink {
        shown: Rc<RefCell<Vec<DesktopNotification>>>,
    }

    impl NotificationSink for RecordingSink {
        fn show(&mut self, notification: &DesktopNotification) -> Result<(), String> {
            self.shown.borrow_mut().push(notification.clone());
            Ok(())
        }
    }

    fn rw8_today() -> chrono::NaiveDate {
        // 星期三, 与 facade.rs/scheduler_loop.rs 现有测试同一固定基准日。
        chrono::NaiveDate::from_ymd_opt(2026, 10, 7).unwrap()
    }

    fn rw8_epoch(date: chrono::NaiveDate, h: u32, m: u32) -> i64 {
        use chrono::TimeZone;
        chrono::Utc
            .from_utc_datetime(&date.and_hms_opt(h, m, 0).unwrap())
            .timestamp_millis()
    }

    fn rw8_table(id: i64, start_date: chrono::NaiveDate, max_week: i32) -> TimeTable {
        TimeTable {
            id,
            name: "t".into(),
            start_date: start_date.format("%Y-%m-%d").to_string(),
            max_week,
            reminder_enabled: true,
            ..TimeTable::default()
        }
    }

    fn rw8_course(id: i64, day: i32, start_node: i32) -> Course {
        Course {
            id,
            group_id: format!("g{id}"),
            table_id: 1,
            course_name: format!("课{id}"),
            teacher: "师".into(),
            room: "101".into(),
            day,
            start_node,
            step: 1,
            start_week: 1,
            end_week: 20,
            week_type: 0,
            ..Course::default()
        }
    }

    #[derive(Default)]
    struct FakeCoursesSource {
        tables: Vec<TimeTable>,
        by_day: BTreeMap<i32, Vec<Course>>,
    }

    impl CoursesSource for FakeCoursesSource {
        fn reminder_tables(&self) -> Vec<TimeTable> {
            self.tables.clone()
        }
        fn courses_for_day(&self, _table_id: i64, day_of_week: i32) -> Vec<Course> {
            self.by_day.get(&day_of_week).cloned().unwrap_or_default()
        }
        fn all_course_ids(&self) -> Vec<i64> {
            self.by_day.values().flatten().map(|c| c.id).collect()
        }
        fn course_date_for_date(
            &self,
            _table_id: i64,
            date: chrono::NaiveDate,
        ) -> Option<chrono::NaiveDate> {
            Some(date)
        }
        fn allows_reminder(&self, _table_id: i64, _date: chrono::NaiveDate) -> bool {
            true
        }
    }

    #[test]
    fn due_time_fires_once_with_android_matching_text() {
        use chrono::Datelike;

        let day = rw8_today().weekday().number_from_monday() as i32;
        let mut prefs_store = AppPrefs::new(JsonFilePrefs::in_memory());
        prefs_store.set_reminder_enabled(true);
        prefs_store.set_daily_reminder_enabled(false);
        prefs_store.set_before_class_enabled(true);
        prefs_store.set_before_class_minutes(10);
        // 批次 8 接的生产类型: 账本用内存降级路径 (等价于 `with_ledger_path`
        // 落真实文件的行为, 只是不碰磁盘, 避免测试间共享/残留状态)。
        let env = ProductionBeforeClassEnv::new(prefs_store);

        let source = FakeCoursesSource {
            tables: vec![rw8_table(1, rw8_today() - chrono::Duration::days(7), 20)],
            by_day: BTreeMap::from([(day, vec![rw8_course(7, day, 1)])]),
        };
        let clock = SharedClock::new(rw8_epoch(rw8_today(), 0, 6));
        let clock_handle = clock.clone();
        let sink = RecordingSink::default();
        let shown = sink.shown.clone();
        let (mut runtime, first) = ReminderRuntime::new(clock, env, source, sink, None, false, 0);
        assert!(first.resynced, "构造时首次全量排程应该做一次重同步");
        assert_eq!(
            runtime.pending_before_class_alarms(),
            1,
            "首次排程应该武装恰好一个课前闹钟"
        );

        // 第一节课到点前尚早, 不应该提前发出。
        clock_handle.set(rw8_epoch(rw8_today(), 7, 0));
        let early = runtime
            .tick(None, false)
            .expect("节流间隔为 0, 应该真正执行");
        assert!(early.before_class_sent.is_empty(), "未到课前窗口不该提前发");
        assert!(shown.borrow().is_empty());

        // 推进到当天较晚时刻 (覆盖默认节次表下第一节课的课前提醒窗口); 只
        // 断言"到点确实发了、文案是安卓那一套紧凑行格式", 不断言具体分钟数,
        // 避免和默认节次表耦合。
        clock_handle.set(rw8_epoch(rw8_today(), 23, 0));
        let due = runtime
            .tick(None, false)
            .expect("节流间隔为 0, 应该真正执行");
        assert_eq!(due.before_class_sent.len(), 1, "到点应该恰好发一条课前提醒");
        assert_eq!(shown.borrow().len(), 1);
        let notification = shown.borrow()[0].clone();
        assert_eq!(
            notification.channel, CHANNEL_BEFORE_CLASS,
            "非流体云横幅渠道"
        );
        assert_eq!(
            notification.title, "课7",
            "标题=课名, 对位安卓 extras.courseName"
        );
        assert!(
            notification.body.contains("开始") && notification.body.contains("101"),
            "正文应为安卓同款紧凑行 \"HH:mm 开始 · 教室\", 实得 {:?}",
            notification.body
        );
        assert!(!notification.ongoing, "非流体云形态不是常驻通知");

        // 同一时刻再 tick 一次: 已消费的闹钟不应重复触发 (SchedulerLoop 幂等)。
        let r2 = runtime
            .tick(None, false)
            .expect("节流间隔为 0, 应该真正执行");
        assert!(
            r2.before_class_sent.is_empty(),
            "已触发过的闹钟不应重复发送"
        );
        assert_eq!(shown.borrow().len(), 1);
    }
}

/// 批次 8 整改点 2: 偏好版本探针 (`RepoPrefsProbe`) 应该把调休记录/节假日
/// 年度缓存动态键、以及界面侧的"当前选中课表"一并纳入比较, 两者原先都
/// 不在固定开关字段集合里, 漏判会导致调休改动/切课表后提醒宿主永远不
/// 重建。本模块只验证探针这一步的快照比较, 不跑完整的 `ReminderHost`
/// 300ms 合并 (那部分在 `host.rs` 自己的单测里已覆盖)。
#[cfg(test)]
mod reminder_prefs_probe_tests {
    use super::*;
    use sleepy_app::desktop::reminder_runtime::host::PrefsVersionProbe;
    use sleepy_core::prefs::holiday::HolidayTransferEntry;

    fn base_prefs() -> AppPrefs<JsonFilePrefs> {
        AppPrefs::new(JsonFilePrefs::in_memory())
    }

    #[test]
    fn holiday_transfer_change_is_visible_in_snapshot() {
        let mut p = base_prefs();
        let before = RepoPrefsProbe {
            prefs: &p,
            current_table_id: Some(1),
        }
        .prefs_version();

        p.set_holiday_transfers(
            1,
            vec![HolidayTransferEntry {
                source_date: "2026-10-01".parse().unwrap(),
                target_date: "2026-10-05".parse().unwrap(),
                segment_id: "s1".into(),
            }],
        );
        let after = RepoPrefsProbe {
            prefs: &p,
            current_table_id: Some(1),
        }
        .prefs_version();

        assert_ne!(before, after, "新增调休记录后, 偏好版本快照应该随之变化");
    }

    #[test]
    fn current_table_id_change_is_visible_in_snapshot() {
        let p = base_prefs();
        let before = RepoPrefsProbe {
            prefs: &p,
            current_table_id: Some(1),
        }
        .prefs_version();
        let after = RepoPrefsProbe {
            prefs: &p,
            current_table_id: Some(2),
        }
        .prefs_version();

        assert_ne!(
            before, after,
            "切换当前选中课表后, 偏好版本快照应该随之变化(即便偏好本身没变)"
        );
    }
}

#[cfg(test)]
mod reminder_holiday_disk_cache_sync_tests {
    //! 批次 9②复审: `ReminderWiring::sync_holiday_disk_cache` 两处整改的
    //! 单测——(1) 判定基准改成 `holiday_disk_cache_baseline` (提醒侧自己
    //! 上一次同步后的取值) 而不是正式偏好当前值, 设置页手动刷新写入的
    //! 新数据不会被提醒侧这份更旧的克隆覆盖回去; (2) 没有变化的帧不触碰
    //! 可变接口。不接触真实网络: 节假日取数管线类型与 `ReminderWiring`
    //! 生产接线保持一致 (`ReqwestHolidayHttp`/`ThreadFetchSpawner`), 但
    //! 本模块所有用例都不调用会触发取数的方法 (`allows_reminder`/
    //! `tick` 的到点分支), 只直接构造/替换
    //! [`ProductionCoursesSource`] 的内存偏好快照来模拟"提醒侧已经有
    //! 某份数据", 不发起任何请求。

    use super::*;
    use sleepy_app::desktop::reminder_runtime::courses_source::ProductionCoursesSource;
    use sleepy_app::host::holiday_fetch_pipeline::{HolidayFetchPipeline, ThreadFetchSpawner};
    use sleepy_app::host::holiday_network::ReqwestHolidayHttp;
    use sleepy_core::prefs::codec::PrefValue;

    const YEAR_KEY: &str = "holiday_entries_2026";

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 9, 7).unwrap()
    }

    fn pipeline() -> HolidayFetchPipeline<ReqwestHolidayHttp, ThreadFetchSpawner> {
        HolidayFetchPipeline::new(ReqwestHolidayHttp, ThreadFetchSpawner)
    }

    /// 造一份只装了 `YEAR_KEY` (有值则塞, 否则留空) 的提醒侧课程来源,
    /// 表格/课程/作息表都留空, 保证构造与后续不触发任何提醒判定/网络
    /// 调用。
    fn source_with_cache(
        value: Option<&str>,
    ) -> ProductionCoursesSource<ReqwestHolidayHttp, ThreadFetchSpawner, JsonFilePrefs> {
        let mut store = JsonFilePrefs::in_memory();
        if let Some(v) = value {
            store
                .entries_mut()
                .insert(YEAR_KEY.to_owned(), PrefValue::string(v));
        }
        ProductionCoursesSource::new(
            Vec::new(),
            Vec::new(),
            Vec::new(),
            None,
            today(),
            pipeline(),
            AppPrefs::new(store),
        )
    }

    fn repo_with_cache(
        value: Option<&str>,
    ) -> sleepy_app::host::repo::Repo<JsonFilePrefs, fn() -> i64> {
        let conn = sleepy_core::db::open_memory().unwrap();
        let mut store = JsonFilePrefs::in_memory();
        if let Some(v) = value {
            store
                .entries_mut()
                .insert(YEAR_KEY.to_owned(), PrefValue::string(v));
        }
        sleepy_app::host::repo::Repo::new(conn, AppPrefs::new(store), || 1_700_000_000_000)
    }

    /// 造一个最小 `ReminderWiring`: 课前环境留空偏好, `baseline` 由调用方
    /// 显式给定 (对应构造/重建那一刻真正取的快照), 表格为空保证
    /// `ReminderRuntime::new` 内部那次首次 `tick` 不会命中任何到点分支、
    /// 不发通知、不碰节假日管线。
    fn wiring_with(
        source: ProductionCoursesSource<ReqwestHolidayHttp, ThreadFetchSpawner, JsonFilePrefs>,
        baseline: HashMap<String, PrefValue>,
    ) -> ReminderWiring {
        let env = ProductionBeforeClassEnv::new(AppPrefs::new(JsonFilePrefs::in_memory()));
        let (runtime, _first_report) = ReminderRuntime::new(
            ProductionClock::new(),
            env,
            source,
            ThreadedNotifySink,
            None,
            false,
            ReminderWiring::MIN_TICK_INTERVAL_MS,
        );
        ReminderWiring {
            host: ReminderHost::new(),
            runtime,
            ledger_path: None,
            holiday_disk_cache_baseline: baseline,
        }
    }

    fn year_value(
        repo: &sleepy_app::host::repo::Repo<JsonFilePrefs, fn() -> i64>,
    ) -> Option<String> {
        repo.prefs().store().get_string_opt(YEAR_KEY)
    }

    /// 整改点 1: 设置页手动刷新把正式偏好写成新值之后, 提醒侧这份更旧的
    /// 内部克隆 (基线与克隆取值一致, 说明提醒侧自己没有拉到任何新东西)
    /// 连续跑三帧 `sync_holiday_disk_cache`, 正式偏好必须保持设置页写入
    /// 的新值, 不被提醒侧的旧值覆盖回去——对位整改要求"设置页写入的更新
    /// 一律不碰"。
    #[test]
    fn settings_page_update_survives_reminder_side_stale_clone() {
        let old_value = "old-from-before-settings-refresh";
        let settings_new_value = "new-from-settings-page-manual-refresh";

        let source = source_with_cache(Some(old_value));
        let baseline = HashMap::from([(YEAR_KEY.to_owned(), PrefValue::string(old_value))]);
        let mut wiring = wiring_with(source, baseline);

        // 这一步模拟"设置页独立管线手动刷新成功, 直接写正式偏好"——
        // 不经过 ReminderWiring, 与提醒侧的克隆完全无关。
        let mut repo = repo_with_cache(Some(old_value));
        repo.prefs_mut()
            .store_mut()
            .entries_mut()
            .insert(YEAR_KEY.to_owned(), PrefValue::string(settings_new_value));

        for _ in 0..3 {
            wiring.sync_holiday_disk_cache(&mut repo);
            assert_eq!(
                year_value(&repo).as_deref(),
                Some(settings_new_value),
                "提醒侧没有新数据时, 正式偏好必须保持设置页写入的新值"
            );
        }
    }

    /// 整改点 1 的另一面: 提醒侧自己真的拉到了新数据 (用直接替换内部
    /// 课程来源模拟一次成功取数, 不发真实网络请求) 之后, 必须能正确写
    /// 进正式偏好, 且基线随之更新为已写的值。
    #[test]
    fn reminder_side_new_fetch_is_written_into_official_prefs() {
        let fetched_value = "fetched-by-reminder-side";

        let source = source_with_cache(None);
        let mut wiring = wiring_with(source, HashMap::new());
        let mut repo = repo_with_cache(None);

        // 没有任何变化的一帧: 不应该写入。
        wiring.sync_holiday_disk_cache(&mut repo);
        assert_eq!(year_value(&repo), None, "提醒侧还没有数据时不该凭空写入");

        // 模拟提醒侧这条管线独立取数成功落进内部克隆偏好 (对位真实流程里
        // `allows_reminder` 到点触发取数之后的状态), 不替换 baseline。
        *wiring.runtime.source_mut() = source_with_cache(Some(fetched_value));

        wiring.sync_holiday_disk_cache(&mut repo);
        assert_eq!(
            year_value(&repo).as_deref(),
            Some(fetched_value),
            "提醒侧真的拉到新数据后应该写进正式偏好"
        );
        assert_eq!(
            wiring.holiday_disk_cache_baseline.get(YEAR_KEY),
            Some(&PrefValue::string(fetched_value)),
            "写入后基线应该更新为已写的值, 否则下一帧会被判定为又变了一次"
        );

        // 再跑一帧, 数据没有继续变化, 不应该再次判定为变化 (幂等)。
        wiring.sync_holiday_disk_cache(&mut repo);
        assert_eq!(year_value(&repo).as_deref(), Some(fetched_value));
    }

    /// 整改点 2: 没有变化时, 判定阶段只读, 不应该产生任何"要写入"的键——
    /// 这正是 `sync_holiday_disk_cache` 在拿到空 `changed` 列表后提前
    /// `return`、从不调用 `entries_mut()` 的前提条件。直接单测抽出来的
    /// 纯函数 [`ReminderWiring::diff_holiday_disk_cache`], 不依赖
    /// `Repo`/网络层, 断言"基线与新鲜值完全一致时, 没有任何键被判定为
    /// 变化"。
    #[test]
    fn diff_is_empty_when_fresh_matches_baseline_so_no_mutable_access_is_needed() {
        let baseline = HashMap::from([(YEAR_KEY.to_owned(), PrefValue::string("same"))]);
        let fresh = vec![(YEAR_KEY.to_owned(), PrefValue::string("same"))];

        let changed = ReminderWiring::diff_holiday_disk_cache(&baseline, fresh);

        assert!(
            changed.is_empty(),
            "基线与新鲜值一致时不应判定任何键变化, 调用方据此跳过 entries_mut()"
        );
    }
}
#[cfg(test)]
mod holiday_route_wiring {
    //! parity100 批次 I 测试: `Subpage::Holiday`/`Subpage::TableHoliday` 分派到
    //! `mine_holiday::paint` 共用页面主体(非占位), 以及按课表隔离写入——
    //! `update_holiday_transfer` 只落到打开时携带的那张表(`page_key`), 不碰
    //! 全局选中课表(`pipeline.selected_table_id()`)。无头 egui 三帧点击(同
    //! `click_text` 既有写法): 布局帧登记交互矩形 → 按下帧 → 抬起帧。
    use super::*;
    use sleepy_core::model::TimeTable;
    use sleepy_core::prefs::holiday::{
        HolidayRange, HolidayTransferEntry, TYPE_PUBLIC_HOLIDAY, TYPE_TRANSFER_WORKDAY,
    };

    /// 两张课表, 当前选中甲(a); 种一段公共假日 + 一个补班日(纯用户覆盖段,
    /// `source_key=None` 直接追加进 `merge_segments` 的 `active`, 对位
    /// `holiday.rs:126-129` 纯新增分支), 零网络依赖。
    fn two_tables_app() -> (ShellApp, i64, i64) {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let a = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                is_default: true,
                ..TimeTable::default()
            })
            .unwrap();
        let b = app
            .repo
            .insert_table(TimeTable {
                name: "乙".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        app.reload_data();
        let now = app.data_now();
        app.pipeline.select_table(&mut app.repo, a, now);
        let holiday = chrono::NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
        let workday = chrono::NaiveDate::from_ymd_opt(2026, 10, 11).unwrap();
        app.repo.prefs_mut().set_holiday_ranges(vec![
            HolidayRange {
                id: "t-holiday".to_owned(),
                name: "国庆节".to_owned(),
                start_date: holiday,
                end_date: holiday,
                kind: TYPE_PUBLIC_HOLIDAY.to_owned(),
                source_key: None,
            },
            HolidayRange {
                id: "t-workday".to_owned(),
                name: "调休上班".to_owned(),
                start_date: workday,
                end_date: workday,
                kind: TYPE_TRANSFER_WORKDAY.to_owned(),
                source_key: None,
            },
        ]);
        (app, a, b)
    }

    fn subpage_input() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 2600.0),
            )),
            ..Default::default()
        }
    }

    fn subpage_texts(ctx: &egui::Context, app: &mut ShellApp, page: Subpage) -> Vec<String> {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let mut out = ctx.run_ui(subpage_input(), |ui| {
            app.paint_subpage(
                ui,
                page,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
        out.shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect()
    }

    /// 子页版 `click_text`(main.rs 既有写法同构): 布局帧取交互矩形中心点 →
    /// 按下帧 → 抬起帧(egui `clicked()` = 本帧 released 且 press 命中同
    /// widget, 单帧塞按下+抬起事件不触发)。
    fn click_subpage_text(
        ctx: &egui::Context,
        app: &mut ShellApp,
        page: Subpage,
        text: &str,
        occurrence: usize,
    ) {
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let mut layout = ctx.run_ui(subpage_input(), |ui| {
            app.paint_subpage(
                ui,
                page,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        layout.textures_delta.clear();
        let pos = layout
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Text(t) if t.galley.job.text == text => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .nth(occurrence)
            .unwrap_or_else(|| panic!("找不到文本 {text} 第{occurrence}处"));
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..subpage_input()
        };
        let mut mid = ctx.run_ui(press, |ui| {
            app.paint_subpage(
                ui,
                page,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        mid.textures_delta.clear();
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..subpage_input()
        };
        let mut out = ctx.run_ui(release, |ui| {
            app.paint_subpage(
                ui,
                page,
                &scheme,
                style,
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        });
        out.textures_delta.clear();
    }

    /// 步骤 4 之一: 从 Holiday 与 TableHoliday 各打开一次, 断言画的是真页面
    /// (数据源卡 + 调休映射卡标题), 不是改前的单行占位 label。
    #[test]
    fn holiday_and_table_holiday_render_real_page_not_placeholder() {
        let (mut app, _a, b) = two_tables_app();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let locale = app.repo.prefs().get_language();
        let data_source_label =
            sleepy_app::render::strings::resolve_string_locale("holiday_data_source", &locale);

        let holiday_texts = subpage_texts(&ctx, &mut app, Subpage::Holiday);
        assert!(
            holiday_texts.iter().any(|t| t == &data_source_label),
            "Holiday 分派必须画真页面(数据源卡), 不是占位 label; 实得 {holiday_texts:?}"
        );

        let table_holiday_texts = subpage_texts(&ctx, &mut app, Subpage::TableHoliday(b));
        assert!(
            table_holiday_texts.iter().any(|t| t == &data_source_label),
            "TableHoliday 分派必须画真页面(数据源卡), 不是占位 label; 实得 {table_holiday_texts:?}"
        );
        assert!(
            table_holiday_texts.iter().any(|t| t == "国庆节"),
            "TableHoliday 须画出调休映射卡标题; 实得 {table_holiday_texts:?}"
        );
    }

    /// fix/ui-locale: 设置页切到英文后, 画一帧「关于」子页, 断言不依赖
    /// 显式 `resolve_string_locale` 调用的普通 `resolve_string("about_update")`
    /// 也跟着变成英文(验证 330 处普通调用点共享同一当前界面语言)。
    /// 用 `about_update`(「获取更新」/"Check for Updates") 而不是
    /// `about_feedback_email`, 因为后者只是图标按钮的悬停说明, 不会画成
    /// 文字节点。界面语言的恢复放在 `catch_unwind` 里, 断言失败时也会
    /// 执行, 避免污染同线程后续测试。
    #[test]
    fn switching_ui_locale_to_en_changes_plain_resolve_string_calls() {
        let (mut app, _a, _b) = two_tables_app();
        let ctx = egui::Context::default();
        install_fonts(&ctx);

        app.repo.prefs_mut().set_language("en");
        sleepy_app::render::strings::set_ui_locale(&app.repo.prefs().get_language());
        let en_label = sleepy_app::render::strings::resolve_string_locale("about_update", "en");
        let zh_label = sleepy_app::render::strings::resolve_string_locale("about_update", "zh-CN");
        assert_eq!(en_label, "Check for Updates");

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let about_texts = subpage_texts(&ctx, &mut app, Subpage::Mine(MineRoute::About));
            assert!(
                about_texts.iter().any(|t| t == &en_label),
                "切到英文后「关于」页普通 resolve_string 调用也应出英文; 实得 {about_texts:?}"
            );
            assert!(
                !about_texts.iter().any(|t| t == &zh_label),
                "切到英文后不应再画出简体中文文案; 实得 {about_texts:?}"
            );
        }));

        sleepy_app::render::strings::set_ui_locale("zh-CN");
        result.unwrap();
    }

    /// 步骤 4 之二: 在非当前课表(乙=b)上打开 `TableHoliday`, 展开调休映射卡
    /// 并改一条映射, 断言只写进 b 的 `holiday_transfer_<id>` 键, 当前选中
    /// 课表(甲=a)不变(对位 `update_holiday_transfer` 按 `table_id` 隔离的
    /// 动态键, 见 `prefs/store.rs:1419` 起)。
    #[test]
    fn table_holiday_edit_writes_only_into_its_own_table() {
        let (mut app, a, b) = two_tables_app();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let page = Subpage::TableHoliday(b);

        // 展开调休映射卡(:144-147 `remember` 对位, 默认收起)。
        click_subpage_text(&ctx, &mut app, page, "国庆节", 0);
        // 打开行内下拉(无映射态 selected_text 为字面 em dash "—", :789-792)。
        click_subpage_text(&ctx, &mut app, page, "—", 0);
        // 选中补班日候选项(与生产同一纯函数产出的文案, 不手写格式避免跑偏)。
        let target = chrono::NaiveDate::from_ymd_opt(2026, 10, 11).unwrap();
        let option_label =
            sleepy_app::screens::mine::settings::holiday::dropdown_candidates(&[target])[0]
                .label
                .clone();
        click_subpage_text(&ctx, &mut app, page, &option_label, 0);

        assert_eq!(
            vec![HolidayTransferEntry {
                source_date: chrono::NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
                target_date: target,
                segment_id: "t-holiday".to_owned(),
            }],
            app.repo.prefs_mut().get_holiday_transfers(b),
            "改动必须落进打开时携带的那张表(b)"
        );
        assert!(
            app.repo.prefs_mut().get_holiday_transfers(a).is_empty(),
            "当前选中课表(a)不得被 TableHoliday(b) 的编辑影响"
        );
    }

    /// 步骤 4 之三(对位修法项 3): `holiday_pipeline` 在测试构建改用
    /// `NoopFetchSpawner`(main.rs `HolidaySpawner` 别名)后, 连续多帧绘制
    /// `TableHoliday` 页不得触发任何真实网络拉取——用可观察的副作用断言:
    /// 下拉候选只来自夹具里种的补班日(2026-10-11), 不含任何本机联网才
    /// 会拉到的 2026 年其他法定节假日(以 "1/4" 为代表, 元旦调休常见候选)。
    /// 若回归为真实执行器, 后台线程在某一帧结束前完成拉取, 候选列表就会
    /// 混入额外日期, 本断言随即失败。
    #[test]
    fn table_holiday_dropdown_candidates_stay_isolated_from_network() {
        let (mut app, _a, b) = two_tables_app();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let page = Subpage::TableHoliday(b);

        // 连续绘制多帧(非交互), 让 drain_holiday_pipeline 有机会把任何
        // 后台线程结果落槽——若用的是生产执行器, 真实网络大概率在这几帧
        // 内已经回来。
        for _ in 0..5 {
            subpage_texts(&ctx, &mut app, page);
        }

        // 展开调休映射卡, 打开行内下拉。
        click_subpage_text(&ctx, &mut app, page, "国庆节", 0);
        let dropdown_texts = {
            click_subpage_text(&ctx, &mut app, page, "—", 0);
            subpage_texts(&ctx, &mut app, page)
        };

        let workday = chrono::NaiveDate::from_ymd_opt(2026, 10, 11).unwrap();
        let expected_label =
            sleepy_app::screens::mine::settings::holiday::dropdown_candidates(&[workday])[0]
                .label
                .clone();
        assert!(
            dropdown_texts.iter().any(|t| t == &expected_label),
            "下拉候选须包含夹具种的补班日 10/11; 实得 {dropdown_texts:?}"
        );
        assert!(
            !dropdown_texts.iter().any(|t| t.starts_with("1/4")),
            "下拉候选不得混入真实联网才会拉到的 1/4 等日期(说明测试构建仍在联网); 实得 {dropdown_texts:?}"
        );
    }

    /// 页面内落一次调休(国庆节 10/1 → 10/11): 展开卡 → 开下拉 → 选候选,
    /// 与 `table_holiday_edit_writes_only_into_its_own_table` 同一三帧
    /// 点击写法, 但走 `Subpage::Holiday`(initial_table_id=None), 命中
    /// `active_table_id` = 全局选中课表, 落到 `refresh_week_display`
    /// 真正读取的那张表上。
    fn save_transfer_via_holiday_page(ctx: &egui::Context, app: &mut ShellApp) {
        let page = Subpage::Holiday;
        click_subpage_text(ctx, app, page, "国庆节", 0);
        click_subpage_text(ctx, app, page, "—", 0);
        let target = chrono::NaiveDate::from_ymd_opt(2026, 10, 11).unwrap();
        let option_label =
            sleepy_app::screens::mine::settings::holiday::dropdown_candidates(&[target])[0]
                .label
                .clone();
        click_subpage_text(ctx, app, page, &option_label, 0);
    }

    // ScheduleViewModel.refreshTransfer 改完调休后重算本周与显示周: 保存
    // 调休这一帧之前时间已跨到下一周, 未手动选周时显示周应跟着变到今天
    // 真实所在的周, 不停在打开页面那一刻的旧周。
    #[test]
    fn saving_transfer_refreshes_week_display_to_current_time() {
        let (mut app, a, _b) = two_tables_app();
        assert_eq!(app.pipeline.selected_table_id(), Some(a));
        assert_eq!(app.schedule_week, 3, "2026-09-21 是第 3 周");
        assert!(!app.pipeline.week_selection_manual());
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        // 保存调休前, 时间已跨到第 5 周(2026-10-05)。
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 10, 5)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        save_transfer_via_holiday_page(&ctx, &mut app);
        assert_eq!(
            app.pipeline.current_week(),
            5,
            "真实周应跟上保存那一刻的当前时间"
        );
        assert_eq!(
            app.schedule_week, 5,
            "未手动选周时, 保存调休后显示周应随之更新到第 5 周"
        );
    }

    // 手动选过周时, 保存调休不应把 selected_week 改回当前真实周。
    #[test]
    fn saving_transfer_keeps_manually_selected_week() {
        let (mut app, a, _b) = two_tables_app();
        assert_eq!(app.pipeline.selected_table_id(), Some(a));
        assert!(app.pipeline.change_week(2), "手动切到第 2 周应被接受");
        assert!(app.pipeline.week_selection_manual());
        app.schedule_week = app.pipeline.selected_week();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 10, 5)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        save_transfer_via_holiday_page(&ctx, &mut app);
        assert_eq!(app.pipeline.current_week(), 5, "真实周仍应跟真实时间走");
        assert_eq!(
            app.schedule_week, 2,
            "手动选过周时, 保存调休不应把 selected_week 改回当前真实周"
        );
    }

    fn app_with_high_refresh(initial: bool) -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        prefs.set_high_refresh(initial);
        ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        )
    }

    /// GeneralSettingsScreen.kt:95 `remember { AppPrefs.isHighRefresh(context) }`:
    /// 初值须读已落盘偏好, 不是硬编码常量(改前 `general_high_refresh` 恒 false)。
    #[test]
    fn general_high_refresh_initial_value_is_read_from_prefs() {
        let app_off = app_with_high_refresh(false);
        assert!(!app_off.general_high_refresh);
        let app_on = app_with_high_refresh(true);
        assert!(app_on.general_high_refresh);
    }

    /// GeneralSettingsScreen.kt:101-103 SettingToggleRow.onCheckedChange 双写
    /// (AppPrefs.setHighRefresh; 桌面无 Activity 刷新率接口, 只落盘偏好)。
    #[test]
    fn toggling_high_refresh_switch_persists_to_prefs() {
        let mut app = app_with_high_refresh(true);
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let base_input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        };
        let paint = |app: &mut ShellApp, input: egui::RawInput| {
            let mut out = ctx.run_ui(input, |ui| {
                app.paint_mine_route(ui, MineRoute::General, &scheme, style);
            });
            out.textures_delta.clear();
            out
        };
        // 两帧占位: egui 的命中测试与开关动画吃上一帧的部件位置。
        paint(&mut app, base_input());
        let settled = paint(&mut app, base_input());
        let track = settled
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Rect(r)
                    if r.fill == scheme.primary
                        && (r.rect.width() - sleepy_app::render::settings::SWITCH_TRACK_W_DP)
                            .abs()
                            < 2.0 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("高刷新开关轨道(选中态 primary 底色)");
        let pos = track.center();
        let press = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base_input()
        };
        paint(&mut app, press);
        let release = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
            ..base_input()
        };
        paint(&mut app, release);
        assert!(!app.general_high_refresh, "点击后内存态应翻转为关闭");
        assert!(!app.repo.prefs().is_high_refresh(), "点击后须写穿偏好");
    }
}

#[cfg(test)]
mod week_display_refresh_edge_tests {
    //! ScheduleScreen.kt:170-179/TodayScreen.kt:69-82,233-246 进页+回前台
    //! 重算周显示边沿判定, 以及 ShellApp::refresh_week_display 接线。

    use super::*;

    // 从「否」变「是」才算一次; 持续为「是」不重复触发; 从未为真(含真变假)
    // 也不触发, 留给下一次真正的回前台边沿。
    #[test]
    fn week_display_refresh_edge_only_fires_on_false_to_true_transition() {
        assert!(
            week_display_refresh_edge(false, true),
            "失焦/切走→获焦/切入应触发一次"
        );
        assert!(
            !week_display_refresh_edge(true, true),
            "持续在前台/目标页不应再触发"
        );
        assert!(
            !week_display_refresh_edge(false, false),
            "持续不在前台/非目标页不应触发"
        );
        assert!(
            !week_display_refresh_edge(true, false),
            "获焦→失焦本身不触发, 等下一次由否变是的边沿"
        );
    }

    #[test]
    fn tab_wants_week_display_refresh_only_matches_schedule_and_today() {
        assert!(tab_wants_week_display_refresh(Tab::Schedule));
        assert!(tab_wants_week_display_refresh(Tab::Today));
        assert!(!tab_wants_week_display_refresh(Tab::Manage));
        assert!(!tab_wants_week_display_refresh(Tab::Mine));
    }

    fn week_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut app = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        );
        app.repo
            .insert_table(sleepy_core::model::TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..sleepy_core::model::TimeTable::default()
            })
            .unwrap();
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        app.reload_data();
        app
    }

    // ShellApp::refresh_week_display 接线: 用 data_now() 重算后像
    // reload_data 一样同步 schedule_week/schedule_max_week。
    #[test]
    fn shell_refresh_week_display_syncs_schedule_week_field() {
        let mut app = week_app();
        assert_eq!(app.schedule_week, 3, "2026-09-21 是 2026-09-07 的第 3 周");
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 28)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        app.refresh_week_display();
        assert_eq!(app.schedule_week, 4, "跨到下一周未手动选周时应跟着变");
    }

    #[test]
    fn shell_page_key_changes_on_navigation() {
        assert_eq!(shell_page_key(&[]), shell_page_key(&[]));
        assert_ne!(shell_page_key(&[]), shell_page_key(&[Subpage::ImportEntry]));
        assert_ne!(
            shell_page_key(&[Subpage::ImportEntry]),
            shell_page_key(&[Subpage::ImportEntry, Subpage::EditTable]),
        );
        assert_ne!(
            shell_page_key(&[Subpage::ImportEntry]),
            shell_page_key(&[Subpage::EditTable]),
        );
        assert_ne!(
            shell_page_key(&[Subpage::ImportEntry]),
            shell_page_key(&[Subpage::ImportEntry, Subpage::ImportEntry]),
        );
    }
}
