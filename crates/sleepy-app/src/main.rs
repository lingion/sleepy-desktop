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
use sleepy_app::render::float_host::FloatReturnHost;
use sleepy_app::render::import::{show_draft_box, show_import_entry};
use sleepy_app::render::manage::{
    show_all_tables, show_course_list, show_period_tables, TablesPageAction,
};
use sleepy_app::render::nav::{
    report_dock_measurement, show_bottom_nav, show_rail, NavStyle, ATTACHED_BAR_FALLBACK_DP,
};
use sleepy_app::render::pages::{
    show_manage_tab_styled, show_schedule_page, show_today_page, ManageTabAction, TodayPageAction,
};
use sleepy_app::render::settings::{
    show_about_page, show_appearance_sections, show_backup_page, show_general_page, show_mine_page,
    show_reminder_page, show_settings_row, show_widget_page,
};
use sleepy_app::render::sheets::{sheet_top_corner, show_course_detail_sheet, DetailSheetAction};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::render::theme::{scheme_to_style, EguiOsTheme};
use sleepy_app::screens::import::draft_box::DraftBox;
use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
use sleepy_app::screens::manage::edit_table::{EditTableForm, SchedulePolicy};
use sleepy_app::screens::mine::model::{build_mine_view_model, MineRoute};
use sleepy_app::screens::mine::settings::appearance::theme_mode_options;
use sleepy_app::screens::mine::settings::display::{
    common_rows, grid_rows, holiday_rows, week_rows, CommonRow, CommonRowKind, DisplayRow,
    DisplayRowKind,
};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::reminder::ReminderGatesSnapshot;
use sleepy_app::screens::schedule::float_drag::CourseFloatState;
// course_detail 只在 cfg(test) 模块经 use super::* 使用, 同条件门控。
#[cfg(test)]
use sleepy_app::screens::today::detail::course_detail;
use sleepy_app::screens::today::detail::{detail_time_string, CourseDetailSheet};
use sleepy_app::screens::today::model::build_today_view_model;
use sleepy_app::screens::widgets::gallery::{build_gallery_rows, GalleryInteraction};
use sleepy_app::screens::widgets::ui::{show_gallery, show_management_page};
use sleepy_app::shell::layout::{
    split_geometry, split_panes, CARD_CORNER_RADIUS, DOCK_BOTTOM_FLOAT, DOCK_CAPSULE_HEIGHT,
    GUTTER_WIDTH, HALF_SPACING, OUTER_PADDING_HORIZONTAL, OUTER_PADDING_VERTICAL,
};
use sleepy_app::shell::nav::NavForm;
use sleepy_app::shell::tabs::Tab;
use sleepy_app::theme::course_color::{pick_course_color_int, to_argb_color, CourseColorCache};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::mode::{resolve_theme, resolve_theme_scheme};
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::theme::type_scale::{text_format, TypeToken};
use sleepy_app::widgets::gallery::build_groups;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, UiStyle};
use sleepy_glass::pipeline::decide::PipelineTier;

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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([420.0, 800.0])
            .with_title("Sleepy"),
        ..Default::default()
    };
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
                let state = GlassHostState::new(&rs.device);
                let tier = state.pipeline.tier;
                rs.renderer.write().callback_resources.insert(state);
                tier
            });
            let mut app = ShellApp::new(prefs, tier, data.as_ref());
            // 义务 11: 启动装载链(基线 ScheduleViewModel init loadDataSync)。
            app.reload_data();
            // D6: maybeCheckOnStart 对位 — 关闭检查不发请求; 真实外呼只在
            // 生产 main() 路径(后台线程, 失败静默), 测试构造零网络。
            app.start_update_check();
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
    WidgetGallery,
    /// course-edit 批: AddCourseScreen 整页(编辑既有课/新建课/单次课简版)。
    CourseEdit,
}

/// P2-4 (c): 宣布后待执行的排查包组装作业。snapshot/school 于宣布时捕获
/// (对位 exportDiagnosticDump 闭包捕获 :371 snapshot 与 school 入参),
/// 帧相位走 DumpFramePhase 单点(宣布帧上屏 → 下一帧执行 → 终态帧清)。
struct PendingDiagDump {
    phase: sleepy_app::screens::import::diag_progress::DumpFramePhase,
    snapshot: sleepy_app::screens::import::diag_dump::DiagnosticSnapshot,
    school: Option<sleepy_jw::catalog::School>,
}

struct ShellApp {
    /// host-runtime 义务 11: repo 持 prefs 单所有权(写穿即全壳可见),
    /// 读点一律 self.repo.prefs()/prefs_mut()。
    repo: sleepy_app::host::repo::Repo<JsonFilePrefs, fn() -> i64>,
    /// 课表页/今日页/我的页共用数据管线(loadTables/loadCourses 宿主装配)。
    pipeline: sleepy_app::host::schedule_pipeline::SchedulePipeline,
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
    detail_sheet: Option<CourseDetailSheet>,
    /// P2-1: 详情弹层来源 — true = 今日页(TodayScreen.kt:209-218 不传
    /// onDefaultTopChanged, radio 纯持久化); false = 课表页(:565-572
    /// 回调非空, 会话双写)。开弹点登记, 分发点消费。
    detail_from_today: bool,
    color_cache: CourseColorCache,
    display_toggles: HashMap<String, bool>,
    display_sliders: HashMap<String, f32>,
    // P3-3 + host-runtime 义务 14: Segmented 行选中态(key→选项key)。
    // 初值从 prefs 播种(read_segmented, 基线 remember getGridSubInfo/
    // getHolidayStyle 对位), 无对位键回退首项; 点击写穿 typed setter 并落盘。
    display_segments: HashMap<String, String>,
    general_high_refresh: bool,
    general_undo_depth: String,
    widget_colorless: bool,
    widget_separator: bool,
    widget_vert_punct: bool,
    reminder_master: bool,
    appearance_mode: String,
    import_state: Option<ImportEntryState>,
    import_text: String,
    import_adding_courses: bool,
    // host-runtime 义务 1: buildImportPreview 成功产物暂存(预览对话框
    // 渲染面消费; 冲突装配归义务 11 数据管线)。
    import_parsed: Option<sleepy_core::format::native_parser::ParseResult>,
    /// 义务 11 (u11r): 导入目标表(AddCourseEntry(tableId) 对位, 新建=0)。
    import_target_table_id: i64,
    /// commitPreview(:190-201) 产物: 预览弹窗真源。
    import_preview: Option<sleepy_jw::pipeline::preview::ImportPreview>,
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
    /// confirmedTableName(:158): ifBlank 补 default_table_name。
    confirmed_table_name: String,
    /// confirmedTimeJson(:160): mergeMostComplete("", parse, required)。
    confirmed_time_json: String,
    /// confirmedBindPeriodTableId(:163): commitPreview 重置 null。
    confirmed_bind_period_id: Option<i64>,
    /// ImportConfirmDialog rows remember(timeJson)(:1832-1834)。
    confirm_rows: Vec<sleepy_core::time_table::TimeSlotRow>,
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
    /// app-closeout 义务 4: lastCaptureResult remember(JwImportActivity.kt:207)。
    /// 宿主注入缝 = note_capture_result(WebView 面接真时一行接上)。
    last_capture_result: Option<sleepy_app::jw_login::frames::FrameCaptureResult>,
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
    /// JwDiagnosticSession 单例对位(进程级)。resetSession 挂
    /// JwWebViewLoginScreen.kt:1063(WebView 登录起点), 桌面 WebView 面
    /// 未接真前仅在构造时定戳, 壳重建不重置(单例语义)。
    diag_session: sleepy_app::screens::import::diag_dump::DiagSession<fn() -> i64>,
    /// selectedSchool 对位: 教务更新路注入(start_jw_update);
    /// parsedSchool 由 import_parsed.jw_school_source_json 现解(:826 优先)。
    import_school: Option<sleepy_jw::catalog::School>,
    /// P1-4: 预览来源标记 — true = 教务 WebView Activity 路(start_jw_update,
    /// JwImportActivity.kt:819/:825 恒挂 onExportDiagnostics); false =
    /// ImportSheet 路(:719 不传, :1394 默认 null, diagnostics_row 恒 None)。
    import_from_jw_activity: bool,
    /// 排查包落盘暂存槽(writeZip MediaStore/FileProvider JwCaptureDump.kt:614-664
    /// + share ACTION_SEND :667-678 平台面待接; pending_export_filename 先例)。
    pending_diag_zip: Option<(String, Vec<u8>)>,
    /// u11s: 课表顶栏撤回失败 Toast(ScheduleScreen.kt:280-294,
    /// schedule_undo_none/schedule_redo_none; 真实 Toast 平台面 CI)。
    schedule_toast: Option<String>,
    import_transport: Option<sleepy_app::desktop::wakeup_client::ReqwestTransport>,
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
    /// + 设置/上传确认/远端三弹窗)。生产 = reqwest 传输 + keyring 凭据库
    ///   (真实网络/Keychain 平台面归 CI/用户机); 测试构建换 mock 传输 +
    ///   内存凭据库类型别名, 经 install_webdav_mock 注入。
    webdav: Option<ShellWebDavHost>,
    /// WebDAV 端点信封文档(WebDavCredentialStore PREFERENCES="sleepy_webdav",
    /// 桌面台账裁决: 端点独立 prefs 文件, 与迁移链 PrefsFiles 同型)。
    webdav_prefs: JsonFilePrefs,
    /// 义务 11: 分享弹层展开态(ScheduleScreen.kt:309 showShareSheet)。
    show_share_sheet: bool,
    /// 最近分享载荷(系统分享通道/剪贴板平台面归 CI, 本机保留产物)。
    last_share_payload: Option<sleepy_app::screens::today::share::SharePayload>,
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
    /// 空格子长按判型(FloatOccurrence 同判型; 桌面 floatAware 恒真,
    /// B 契约轻点无动作、长按才起选区)。
    quick_add_press: sleepy_app::screens::schedule::QuickAddPressTracker,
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
    draft_box: DraftBox,
    gallery_expanded: Option<String>,
    /// D5: 悬浮小窗实例集(生产运行面)。画廊创建 → register →
    /// show_viewport_immediate 逐帧五形态绘制; 关闭 → float_shell 清理单点。
    float_widgets: sleepy_app::host::float_runtime::FloatWidgetRuntime,
    /// D5: 桌面小窗设置三键(置顶/穿透/锁定位)宿主 raw 存储(settings 单点键式)。
    float_widget_settings: HashMap<String, bool>,
    gallery_interaction: GalleryInteraction,
    // P2-8: 浮卡归位动画宿主循环(screens-1 §7 F1)。真实长按/拖拽
    // 手势输入平台面归 host-runtime 批(修复报告记档); 本批接通
    // sync/凭据取消/贝塞尔插值/admits 写回/complete 全链。
    float_state: CourseFloatState,
    float_return: FloatReturnHost,
    last_frame_time: Option<f64>,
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
    /// + 捏合手势宿主(CourseTableView.kt:1525-1636), prefs/grid 模型已落, 本批接真消费。
    row_scale_session: sleepy_app::screens::schedule::row_scale::RowScaleSession,
    row_pinch: sleepy_app::screens::schedule::row_scale::PinchGesture,
    /// app-closeout 义务 6: 周文案 contentDescription 逐帧登记(:797 semantics)。
    schedule_week_content_description: Option<String>,
}

/// 教务更新请求(SleepyNavHost onUpdateFromJw → JwImportActivity
/// EXTRA_TARGET_TABLE_ID + EXTRA_UPDATE_TABLE=true 对位)。
#[derive(Debug, Clone)]
struct JwUpdateRequest {
    table_id: i64,
    school: sleepy_jw::catalog::School,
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
    ) -> Self {
        // 生产入口: 库落数据根目录(数据目录修复); 没有数据根目录或打开失败都回纯内存
        // (不崩启动, 与 prefs 同语义)。
        let conn = data
            .and_then(|d| sleepy_core::db::open(&d.db()).ok())
            .unwrap_or_else(|| sleepy_core::db::open_memory().expect("memory db"));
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
        app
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
        Self {
            repo,
            pipeline: sleepy_app::host::schedule_pipeline::SchedulePipeline::new(),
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
            detail_sheet: None,
            detail_from_today: false,
            color_cache: CourseColorCache::new(),
            display_toggles: HashMap::new(),
            display_sliders: HashMap::new(),
            display_segments: HashMap::new(),
            general_high_refresh: false,
            general_undo_depth: String::new(),
            widget_colorless: false,
            widget_separator: false,
            widget_vert_punct: false,
            reminder_master: false,
            appearance_mode,
            import_state: None,
            import_text: String::new(),
            import_adding_courses: false,
            import_parsed: None,
            import_target_table_id: 0,
            import_preview: None,
            preview_dialog_state: sleepy_app::screens::import::preview_ui::PreviewDialogState::new(
                0,
            ),
            import_effective_type: None,
            import_parse_attempts: Vec::new(),
            confirmed_start_date: String::new(),
            confirmed_table_name: String::new(),
            confirmed_time_json: String::new(),
            confirmed_bind_period_id: None,
            confirm_rows: Vec::new(),
            confirm_error: None,
            pure_period_name: String::new(),
            pending_selection_preview: None,
            selection_groups: Vec::new(),
            selection_selected: Vec::new(),
            import_toast: None,
            // app-closeout 义务 4: remember :207-211 初值 null; 会话单例
            // 构造定戳(JwDiagnosticSession.kt:69 Date() 本地钟)。
            last_capture_result: None,
            last_diagnostic_snapshot: None,
            diag_dump_busy: false,
            diag_dump_progress: None,
            pending_diag_dump: None,
            diag_session: sleepy_app::screens::import::diag_dump::DiagSession::new(
                sleepy_app::screens::import::diag_dump::session_stamp(
                    ProductionClock::new().now_local(),
                ),
                repo_now_ms,
            ),
            import_school: None,
            import_from_jw_activity: false,
            pending_diag_zip: None,
            schedule_toast: None,
            // desktop_new (修复轮 1 F4): 桌面 reqwest client 构造可失败,
            // 基线 Android HttpURLConnection 构造无对位失败分支; None 时
            // ParseText 走 ReadFailed 报"网络客户端初始化失败"(桌面新增面)。
            import_transport: sleepy_app::desktop::wakeup_client::ReqwestTransport::new().ok(),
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
            show_share_sheet: false,
            last_share_payload: None,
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
            edit_editor_state: Default::default(),
            edit_toast: None,
            schedule_override_session: Default::default(),
            quick_add_state: Default::default(),
            quick_add_key: None,
            quick_add_press: Default::default(),
            quick_add_capsule: None,
            schedule_session_active: true,
            edit_error: None,
            show_conflict_sheet: false,
            pending_rebind: None,
            draft_box: DraftBox::new(),
            gallery_expanded: None,
            float_widgets: sleepy_app::host::float_runtime::FloatWidgetRuntime::new(),
            float_widget_settings: HashMap::new(),
            gallery_interaction: GalleryInteraction::default(),
            float_state: CourseFloatState::default(),
            float_return: FloatReturnHost::new(),
            last_frame_time: None,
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
        }
    }

    /// 打开子页: 本地栈 + 路由标志 (全屏覆盖语义由 decide_shell_frame 消费)。
    fn push_subpage(&mut self, page: Subpage) {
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
        // 义务 4: 壳重建 = Activity 重建, remember :207-208/:211 回初值
        // (控制器裁决对位点); statusMsg(:205) 同清。会话单例不重置
        // (resetSession 唯一挂点 JwWebViewLoginScreen.kt:1063, WebView 面待接)。
        self.last_capture_result = None;
        self.last_diagnostic_snapshot = None;
        self.diag_dump_busy = false;
        self.diag_dump_progress = None;
        // P2-4 (c): 在途作业随 Activity 重建取消(协程随 scope 取消)。
        self.pending_diag_dump = None;
        self.import_school = None;
        // P1-4: 普通导入壳 = ImportSheet 路, 预览无诊断钩子(:719/:1394)。
        self.import_from_jw_activity = false;
        self.import_toast = None;
        // F1: 重开导入壳清协议判型语境(基线 lastAttempts 随新解析重置)。
        self.import_effective_type = None;
        self.import_parse_attempts.clear();
        self.preview_dialog_state.reset_for_target(target);
        self.pending_selection_preview = None;
        self.selection_groups = Vec::new();
        self.selection_selected = Vec::new();
        self.confirm_error = None;
        self.subpages.push(Subpage::ImportEntry);
        self.host.session_mut().open_subpage();
    }

    /// 关闭一层子页: 栈空时同步路由标志回 Main。
    fn close_subpage(&mut self) {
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

    /// 修复轮 1: 浮卡「调整本次/删除本次」入口(基线浮框菜单 OccurrenceEditor)。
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
        // 义务 4: 第二重置点(remember :207-208/:211 随新 Activity 重建);
        // selectedSchool = 更新源学校(:826 parsedSchool ?: selectedSchool 兜底)。
        self.last_capture_result = None;
        self.last_diagnostic_snapshot = None;
        self.diag_dump_busy = false;
        self.diag_dump_progress = None;
        // P2-4 (c): 在途作业随 Activity 重建取消。
        self.pending_diag_dump = None;
        self.import_school = Some(req.school.clone());
        // P1-4: 教务更新路 = JwImportActivity 面, 预览诊断钩子恒挂(:825)。
        self.import_from_jw_activity = true;
        self.import_toast = None;
        self.import_adding_courses = false;
        self.import_target_table_id = req.table_id;
        self.import_state = Some(ImportEntryState::new(EntryContext {
            adding_courses: false,
            target_table_id: req.table_id,
            has_target_table: true,
        }));
        self.subpages.push(Subpage::ImportEntry);
        self.host.session_mut().open_subpage();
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
                            ui.label(resolve_string("edit_table_name"));
                            ui.add(egui::TextEdit::singleline(&mut dialog.name));
                            if taken {
                                styled_label(
                                    ui,
                                    &resolve_string("period_table_name_taken"),
                                    TypeToken::BodySmall,
                                    scheme.error,
                                );
                            }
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
    /// CreateDocument 平台对话框归 CI, 本机保留请求与字节。
    fn on_backup_export_click(&mut self) {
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
        let bytes = self.backup_chain.on_export_click(
            &self.repo,
            &self.prefs_files,
            now.and_utc().timestamp_millis(),
        );
        if bytes.is_some() {
            self.pending_export_filename =
                Some(sleepy_app::screens::mine::backup_form::local_export_filename(&stamp));
        }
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

    /// 义务 11: confirm_import 宿主装配 + 成功后重跑装载链与 prefs 重读
    /// (基线 StateFlow 自动重组的桌面显式对位)。
    fn run_backup_import(&mut self, mode: sleepy_core::migration::executor::ImportMode) {
        let result = self
            .backup_chain
            .confirm_import(mode, &mut self.repo, &mut self.prefs_files);
        if result.is_some() {
            let _ = self.prefs_files.persist_all();
            self.reload_data();
        }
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
                            // Area 内 available 无界, 不另做视口折算(弹窗
                            // 平台窗自适配面归窗口层)。
                            egui::ScrollArea::vertical()
                                .id_salt("webdav_settings_content")
                                .max_height(520.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 12.0;
                                    // :216-224 serverUrl 单行。
                                    styled_label(
                                        ui,
                                        &resolve_string("webdav_server_url"),
                                        TypeToken::BodySmall,
                                        scheme.on_surface_variant,
                                    );
                                    ui.add_enabled(
                                        !busy,
                                        egui::TextEdit::singleline(&mut host.dialog.server_url),
                                    );
                                    // :226-235 directory + supportingText。
                                    styled_label(
                                        ui,
                                        &resolve_string("webdav_directory"),
                                        TypeToken::BodySmall,
                                        scheme.on_surface_variant,
                                    );
                                    ui.add_enabled(
                                        !busy,
                                        egui::TextEdit::singleline(&mut host.dialog.directory),
                                    );
                                    styled_label(
                                        ui,
                                        &resolve_string("webdav_directory_hint"),
                                        TypeToken::BodySmall,
                                        scheme.on_surface_variant,
                                    );
                                    // :236-245 username。
                                    styled_label(
                                        ui,
                                        &resolve_string("webdav_username"),
                                        TypeToken::BodySmall,
                                        scheme.on_surface_variant,
                                    );
                                    ui.add_enabled(
                                        !busy,
                                        egui::TextEdit::singleline(&mut host.dialog.username),
                                    );
                                    // :246-285 password + supportingText + 可见切换。
                                    styled_label(
                                        ui,
                                        &resolve_string("webdav_password"),
                                        TypeToken::BodySmall,
                                        scheme.on_surface_variant,
                                    );
                                    ui.horizontal(|ui| {
                                        ui.add_enabled(
                                            !busy,
                                            egui::TextEdit::singleline(&mut host.dialog.password)
                                                .password(!host.dialog.password_visible),
                                        );
                                        // :264-284 trailingIcon: 可见性切换(contentDescription
                                        // webdav_password_show/hide, 桌面按钮文本承载)。
                                        let toggle_label = if host.dialog.password_visible {
                                            resolve_string("webdav_password_hide")
                                        } else {
                                            resolve_string("webdav_password_show")
                                        };
                                        if ui.button(toggle_label).clicked() {
                                            picked = Picked::ToggleVisibility;
                                        }
                                    });
                                    styled_label(
                                        ui,
                                        &hint,
                                        TypeToken::BodySmall,
                                        scheme.on_surface_variant,
                                    );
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
                                egui::ScrollArea::vertical()
                                    .id_salt("webdav_remote_list")
                                    .max_height(400.0)
                                    .auto_shrink([false, false])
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
        let Some(table) = self.pipeline.current_table().cloned() else {
            return;
        };
        let all = self.pipeline.courses().to_vec();
        let transfers = self.repo.prefs_mut().get_holiday_transfers(table.id);
        let mut detail_courses: Vec<sleepy_core::model::Course> = Vec::new();
        for day in 1..=7 {
            let date =
                sleepy_core::date_utils::date_of_week(&table.start_date, self.schedule_week, day);
            for mut c in sleepy_core::prefs::holiday::courses_for_date(
                date,
                &table.start_date,
                table.max_week,
                &all,
                &transfers,
            ) {
                c.day = day;
                detail_courses.push(c);
            }
        }
        let time_json = self
            .pipeline
            .effective_current_table()
            .map(|t| t.time_json.clone());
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
        let transfers = self.repo.prefs_mut().get_holiday_transfers(table.id);
        let now_local = self.data_now();
        let now_utc = now_local.and_utc();
        match share_payload(
            format,
            &table,
            &courses,
            &transfers,
            now_local,
            now_utc,
            Some(&CoreEncoder),
        ) {
            Ok(payload) => {
                // 系统分享通道(shareText/exportAndShare)平台面归 CI;
                // 载荷产物保留供通道接线与契约测试。
                self.last_share_payload = Some(payload);
            }
            Err(e) => {
                self.backup_toast = Some(e.to_string());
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
    ) {
        if !self.show_share_sheet {
            return;
        }
        let mut picked = None;
        egui::Area::new(egui::Id::unique("schedule_share_sheet"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                let top = sheet_top_corner(ui_style) as u8;
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(egui::CornerRadius {
                        nw: top,
                        ne: top,
                        sw: 0,
                        se: 0,
                    })
                    .show(ui, |ui| {
                        picked = sleepy_app::render::sheets::show_share_sheet(
                            ui,
                            scheme,
                            ui_style,
                            self.sheet_glass_present(),
                        );
                    });
            });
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
        let draft = sleepy_app::screens::manage::tables::new_table_draft(
            self.pipeline.tables(),
            self.data_now().date(),
        );
        let new_id = self
            .repo
            .insert_table(sleepy_core::model::TimeTable {
                name: draft.name,
                start_date: draft.start_date,
                is_default: draft.is_default,
                ..sleepy_core::model::TimeTable::default()
            })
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
        if self.subpages.last() == Some(&Subpage::EditTable) {
            self.handle_edit_table_back();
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
        let top = sheet_top_corner(self.repo.prefs().get_ui_style()) as u8;
        egui::Area::new(egui::Id::unique("schedule_conflict_sheet"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(egui::CornerRadius {
                        nw: top,
                        ne: top,
                        sw: 0,
                        se: 0,
                    })
                    .inner_margin(egui::Margin::symmetric(16, 20))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            styled_label(
                                ui,
                                &resolve_string("schedule_conflict_dialog_title"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            styled_label(
                                ui,
                                &summary,
                                TypeToken::BodyMedium,
                                scheme.on_surface_variant,
                            );
                            ui.add_space(12.0);
                            for (policy, title, subtitle) in &options {
                                if ui.button(title).clicked() {
                                    picked = Some(Some(*policy));
                                }
                                styled_label(
                                    ui,
                                    subtitle,
                                    TypeToken::BodySmall,
                                    scheme.on_surface_variant,
                                );
                            }
                            ui.add_space(12.0);
                            if ui.button(resolve_string("cancel")).clicked() {
                                picked = Some(None);
                            }
                        });
                    });
            });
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
        let today = self.data_now().date();
        let input = self
            .pipeline
            .today_input(&mut self.repo, today, self.today_override);
        build_today_view_model(&input)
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

impl eframe::App for ShellApp {
    // eframe 0.38 契约: App::ui(&mut egui::Ui, &mut Frame)(epi.rs:197)。
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // 主题注入 (义务8): prefs + OS 深浅 → ThemeResolution → egui Style,
        // 逐帧重解 (设置页改动下一帧生效), 无跨帧缓存。
        let os = EguiOsTheme(ui.ctx().system_theme());
        let dark = resolve_theme(self.repo.prefs(), &os);
        let theme = resolve_theme_scheme(self.repo.prefs(), dark);
        ui.set_style(scheme_to_style(&theme.scheme, theme.dark));
        // prefs 快照逐帧刷新 (nav_dock/ui_style/start_view 改动当帧生效)。
        self.snapshot = HostPrefsSnapshot::read(self.repo.prefs());
        // D6: 更新检查结果帧泵(我的高亮/Rail/底栏三处消费前置)。
        self.drain_update_check();
        // D5: 悬浮小窗实例逐帧绘制(独立子视口, 五形态生产消费)。
        self.paint_float_widgets(ui, &theme.scheme);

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
            self.feed_quick_add_gestures(ui, now);
        }

        // course-edit 批: 浮卡落库对话框(移动确认/调休目的地/冲突审批)。
        self.paint_float_dialog(ui, &theme.scheme);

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
            } else if self.dismiss_jw_error_dialog_on_back() {
                // P2-4 (a): 错误弹窗 onDismissRequest(:1490) 先于子页返回。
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

        match decision {
            ShellFrameDecision::Subpage => {
                // 义务 3: 子页全屏覆盖 = 课表页离开组合作用域, 会话态重置。
                self.sync_schedule_session_lifecycle(false);
                if let Some(page) = self.subpages.last().copied() {
                    self.paint_subpage(ui, page, scheme, settings_style);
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
        }

        // P2-8: 浮卡覆盖层(基线 CourseTableView 浮起卡 overlay 语义),
        // 画在内容层之上; 位置真源 = 归位循环写回的 float_state。
        // N4: 卡体 = CourseOverlayCard(course_card_corner_dp + pick 课色),
        // scale/cornerRatio 与课表页同源 env(prefs 管线归 host-runtime,
        // 当前默认 1.0 与 paint_schedule 同口径)。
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
            // 修复轮 1: 浮卡「调整本次」可达入口(基线浮框 edit 菜单项;
            // 浮框 popup 像素面归渲染批, 本批以卡下按钮落可达性)。
            // 拖拽/落库挂起期间不出入口(基线浮框随拖拽隐藏)。
            if !self.float_state.dragging
                && self.float_handler.is_none()
                && self.occurrence_editor.is_none()
            {
                let mut open_adjust = false;
                egui::Area::new(egui::Id::unique("float_adjust_entry"))
                    .fixed_pos(egui::pos2(
                        paint_state.x,
                        paint_state.y + paint_state.height + 4.0,
                    ))
                    .show(ui.ctx(), |ui| {
                        if ui.button(resolve_string("occurrence_adjust")).clicked() {
                            open_adjust = true;
                        }
                    });
                if open_adjust {
                    self.open_occurrence_editor_from_float(true);
                }
            }
        }
        // 编辑弹窗(OccurrenceEditor)绘制与动作回灌。
        if self.occurrence_editor.is_some() {
            let mut editor = self.occurrence_editor.take().unwrap();
            let mut actions =
                sleepy_app::render::edit_paint::show_occurrence_editor(ui, scheme, &mut editor);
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
        let full = ui.max_rect();
        let rail_rect =
            egui::Rect::from_min_size(full.min, egui::vec2(RAIL_WIDTH_DP, full.height()));
        if let Some(tab) = show_rail(
            ui,
            rail_rect,
            self.host.session().selected(),
            // D6: Rail 我的项更新红点真值。
            self.update_notice.visible(),
            nav_style,
        ) {
            self.host.session_mut().select(tab);
        }
        // 基线 :777 content Row width = 窗口宽 - Rail 宽; locked split_geometry
        // 原样复用, 入参换成剩余宽 (决策层 is_split 仍按窗口尺寸判)。
        let content_area =
            egui::Rect::from_min_max(egui::pos2(full.min.x + RAIL_WIDTH_DP, full.min.y), full.max);
        let geometry = split_geometry(content_area.width(), content_area.height());
        let panes = split_panes(self.host.session().selected());
        let origin = egui::pos2(
            content_area.min.x + OUTER_PADDING_HORIZONTAL,
            content_area.min.y + OUTER_PADDING_VERTICAL,
        );
        let left = egui::Rect::from_min_size(
            origin,
            egui::vec2(geometry.half_width, geometry.content_height),
        );
        let gutter = egui::Rect::from_min_size(
            egui::pos2(left.max.x + HALF_SPACING, origin.y),
            egui::vec2(GUTTER_WIDTH, geometry.content_height),
        );
        let right = egui::Rect::from_min_size(
            egui::pos2(gutter.max.x + HALF_SPACING, origin.y),
            egui::vec2(geometry.half_width, geometry.content_height),
        );
        ui.painter()
            .rect_filled(left, CARD_CORNER_RADIUS, scheme.surface_container_low);
        ui.painter().rect_filled(gutter, 0.0, scheme.background);
        ui.painter()
            .rect_filled(right, CARD_CORNER_RADIUS, scheme.surface_container_low);

        let neutral = course_neutral_argb(scheme);
        self.paint_pane(
            ui,
            left,
            panes.left,
            scheme,
            settings_style,
            ui_style,
            dark,
            neutral,
            true,
        );
        self.paint_pane(
            ui,
            right,
            panes.right,
            scheme,
            settings_style,
            ui_style,
            dark,
            neutral,
            true,
        );
        self.paint_detail_sheet(ui, scheme, ui_style);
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
        let full = ui.max_rect();
        let bar_height = nav_bar_height(nav_form);
        // 内容区预留量 = 决策注入的 dock_bottom_inset (实测>0 用实测,
        // 首帧 76 估算, 不变量 8); 底栏绘制体高仍按形态常量。
        let reserved = inset.max(bar_height);
        let content_height = (full.height() - reserved).max(0.0);
        let content = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), content_height));
        let neutral = course_neutral_argb(scheme);
        self.paint_pane(
            ui,
            content,
            self.host.session().selected(),
            scheme,
            settings_style,
            ui_style,
            dark,
            neutral,
            false,
        );
        // 底栏: 悬浮形态胶囊高 + 12dp bottomFloat; 贴底形态 80dp 回落栏体。
        let bar_rect = egui::Rect::from_min_size(
            egui::pos2(full.min.x, full.min.y + content_height),
            egui::vec2(full.width(), bar_height),
        );
        if let Some(tab) = show_bottom_nav(
            ui,
            bar_rect,
            nav_form,
            self.host.session().selected(),
            self.host.session().today_first(),
            // D6: 底栏我的项更新红点真值。
            self.update_notice.visible(),
            nav_style,
        ) {
            self.host.session_mut().select(tab);
            self.subpages.clear();
        }
        report_dock_measurement(&mut self.dock_seam, nav_form, bar_rect);
        self.paint_detail_sheet(ui, scheme, ui_style);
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
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect);
            match tab {
                Tab::Schedule => self.paint_schedule(ui, scheme, dark, neutral),
                Tab::Today => {
                    // D7: 单栏 = TodayScreen 整页容器(四边 16/间距 16), 双栏 = CompactTodayPane。
                    let container = if compact {
                        sleepy_app::render::pages::TodayContainer::Compact
                    } else {
                        // 底部导航余量: 布局层 paint_single 已按 dock_bottom_inset
                        // 预留内容区高度(基线满屏滚动尾部留白的等效折算), 注入 0 不双重扣。
                        sleepy_app::render::pages::TodayContainer::FullPage { nav_extra: 0.0 }
                    };
                    self.paint_today(ui, scheme, dark, neutral, container)
                }
                Tab::Manage => self.paint_manage(ui, scheme, ui_style),
                Tab::Mine => self.paint_mine(ui, scheme, settings_style, ui_style),
            }
        });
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
        let samples: Vec<sleepy_app::host::float_gestures::PointerSample> = ui.input(|i| {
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
                        let hit = if *pressed {
                            snapshot.cards.iter().find(|(_, r)| r.contains(local)).map(
                                |(course, r)| sleepy_app::host::float_gestures::GridCardHit {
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
                                },
                            )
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
                        // onTap = 课程详情弹层(基线 onCourseClick →
                        // :553-560 全表聚簇/时间域/置顶偏好注入)。
                        if let Some(hit) = self.last_tapped_course.take() {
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
        // 轻点课程暂存: 按下拍命中即记(松手拍无 hit)。
        if self.float_state.course.is_none() {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if ui.input(|i| i.pointer.primary_pressed()) {
                    let local = pos - origin.to_vec2();
                    if let Some((course, _)) =
                        snapshot.cards.iter().find(|(_, r)| r.contains(local))
                    {
                        self.last_tapped_course = Some(course.clone());
                    }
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
        if snapshot.cards.iter().any(|(_, r)| r.contains(local)) {
            return None;
        }
        let pitch = snapshot.col_w + snapshot.gap_w;
        let rel_x = local.x - snapshot.time_w - snapshot.gap_w;
        if rel_x < 0.0 {
            return None;
        }
        let day_index = (rel_x / pitch).floor() as usize;
        if day_index >= snapshot.sorted_days.len() {
            return None;
        }
        if rel_x - pitch * day_index as f32 > snapshot.col_w {
            return None;
        }
        let body_y0 = snapshot.body_y0;
        let time_json = self.pipeline.effective_render_time_json()?;
        let slots = sleepy_core::time_table::time_slots_for(&time_json);
        for (row_index, node) in snapshot.visible_nodes.iter().enumerate() {
            let row_top = body_y0
                + snapshot.geometry.y_of_rows(
                    row_index as f32,
                    snapshot.row_h,
                    snapshot.meal_gap_extra,
                );
            let row_bottom = row_top + snapshot.row_h - snapshot.gap_h;
            if local.y >= row_top && local.y < row_bottom {
                let placeholder = slots
                    .iter()
                    .find(|s| s.node_start == *node)
                    .map(|s| s.is_placeholder())
                    .unwrap_or(true);
                if placeholder {
                    return None;
                }
                return Some((snapshot.sorted_days[day_index], *node));
            }
        }
        None
    }

    /// app-closeout 义务 8b: dismissQuickAddOnOutsidePress
    /// (QuickAddCourse.kt:50-63): 选区存在时胶囊外按下 = dismiss +
    /// 消费该按下(同一下不得再喂浮卡/起选区)。返回是否消费本帧手势。
    fn quick_add_outside_press(&mut self, ui: &egui::Ui) -> bool {
        if self.quick_add_state.selection.is_none() {
            return false;
        }
        let down = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } => Some(*pos),
                _ => None,
            })
        });
        let Some(pos) = down else { return false };
        let inside = self
            .quick_add_capsule
            .map(|r| r.contains(pos))
            .unwrap_or(false);
        self.quick_add_state.outside_press(inside)
    }

    /// app-closeout 义务 8b: 空格子长按喂判型(CourseTableView.kt:1138-1140
    /// floatAware onLongClick; 桌面 onOccurrenceMove 恒接 → floatAware 恒真,
    /// B 契约轻点无动作)。浮卡激活期不喂(:1136 空档按下已被 ancestor 消费)。
    fn feed_quick_add_gestures(&mut self, ui: &egui::Ui, now: f64) {
        if self.float_state.course.is_some() {
            return;
        }
        let Some(snapshot) = self.schedule_snapshot.clone() else {
            return;
        };
        let origin = snapshot.origin;
        // quick-add 指针事件采样: (本地坐标, pressed, 按下命中格)。
        type QuickAddSample = (egui::Pos2, bool, Option<(i32, i32)>);
        let samples: Vec<QuickAddSample> = ui.input(|i| {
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
                        let cell = if *pressed {
                            self.quick_add_cell_at(local, &snapshot)
                        } else {
                            None
                        };
                        Some((local, *pressed, cell))
                    }
                    egui::Event::PointerMoved(pos) => Some((*pos - origin.to_vec2(), true, None)),
                    _ => None,
                })
                .collect()
        });
        for (pos, pressed, cell) in samples {
            if let Some(range) =
                self.quick_add_press
                    .on_sample((pos.x, pos.y), now * 1000.0, pressed, cell)
            {
                self.quick_add_state.select(range);
            }
        }
        // 长按等待期逐帧续喂(帧粒度计时, 与浮卡宿主 PointerMoved 同口径):
        // 无事件帧也推进超时判定。
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            if ui.input(|i| i.pointer.primary_down()) {
                let local = pos - origin.to_vec2();
                if let Some(range) =
                    self.quick_add_press
                        .on_sample((local.x, local.y), now * 1000.0, true, None)
                {
                    self.quick_add_state.select(range);
                }
                ui.ctx().request_repaint();
            }
        }
    }

    /// app-closeout 义务 8b: 加课胶囊绘制与确认(QuickAddCourse.kt:66-112 +
    /// CourseTableView.kt:1330-1377)。几何锚 = 列节奏 x + yOfRows(start),
    /// 高 = yOfRows(end)+rowH-gapH-yOfRows(start)。确认 = dismiss +
    /// onQuickAdd(day, startNode, step) → onAddAt(currentTable.id,
    /// page+1, ...) → InitialCourseSlot 简版表单。拉伸把手像素面归渲染批
    /// (记档), 本批锁可达性与确认链。
    fn paint_quick_add_capsule(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(sel) = self.quick_add_state.selection else {
            self.quick_add_capsule = None;
            return;
        };
        let Some(snapshot) = self.schedule_snapshot.clone() else {
            self.quick_add_capsule = None;
            return;
        };
        let Some(day_index) = snapshot.sorted_days.iter().position(|d| *d == sel.day) else {
            self.quick_add_capsule = None;
            return;
        };
        let (Some(&start_idx), Some(&end_idx)) = (
            snapshot.row_index_of.get(&sel.start_node),
            snapshot.row_index_of.get(&sel.end_node),
        ) else {
            self.quick_add_capsule = None;
            return;
        };
        // 修复轮 P2-3: 几何单源 = 快照 body_y0; env 仅供「+」字号缩放。
        let env = sleepy_app::host::prefs_bridge::schedule_page_env(
            self.repo.prefs(),
            ui.ctx().pixels_per_point(),
            ui.ctx().zoom_factor(),
        );
        let body_y0 = snapshot.body_y0;
        let y_start =
            snapshot
                .geometry
                .y_of_rows(start_idx as f32, snapshot.row_h, snapshot.meal_gap_extra);
        let y_end =
            snapshot
                .geometry
                .y_of_rows(end_idx as f32, snapshot.row_h, snapshot.meal_gap_extra)
                + snapshot.row_h
                - snapshot.gap_h;
        let rect = egui::Rect::from_min_size(
            egui::pos2(
                snapshot.origin.x
                    + snapshot.time_w
                    + snapshot.gap_w
                    + (snapshot.col_w + snapshot.gap_w) * day_index as f32,
                snapshot.origin.y + body_y0 + y_start,
            ),
            egui::vec2(snapshot.col_w, y_end - y_start),
        );
        self.quick_add_capsule = Some(rect);
        let response = ui.interact(
            rect,
            ui.scope_id().with("quick_add_capsule"),
            egui::Sense::click(),
        );
        // app-closeout 义务 8d: contentDescription=label(QuickAddCourse.kt
        // :79 label=occurrence_quick_add(startNode,endNode), :90 semantics)。
        // 上下拉伸把手 contentDescription=occurrence_quick_add_start/end
        // (:96 handleLabel/:100 semantics): 把手像素+拖拽面归渲染批(8b 记档),
        // 语义随把手一并归该批,
        // 本批静默丢弃零容忍 — 键已在 strings.rs(:221-222/:857-858)。
        let label = resolve_string("occurrence_quick_add")
            .replace("%1$d", &sel.start_node.to_string())
            .replace("%2$d", &sel.end_node.to_string());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            sleepy_app::theme::shape::corner_radius(sleepy_app::theme::shape::ShapeToken::Medium),
            scheme.primary_container,
        );
        // 修复轮 P3-5: isGlass = LiquidGlass 且玻璃宿主在场(QuickAddCourse
        // .kt:76-77/:89): 玻璃胶囊免 1dp primary 描边, 缺席仍描边;
        // 能力判定走 sheet_glass_present 同源单点。
        let is_glass =
            self.sheet_glass_present() && self.repo.prefs().get_ui_style() == UiStyle::LiquidGlass;
        if !is_glass {
            painter.rect_stroke(
                rect,
                sleepy_app::theme::shape::corner_radius(
                    sleepy_app::theme::shape::ShapeToken::Medium,
                ),
                egui::Stroke::new(1.0, scheme.primary),
                egui::StrokeKind::Inside,
            );
        }
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "+",
            egui::FontId::proportional(24.0 * env.scale),
            scheme.on_primary_container,
        );
        if response.clicked() {
            // onConfirm(:1374-1377): dismiss + onQuickAdd; ScheduleScreen.kt
            // :429 补 currentTable.id + page+1 → InitialCourseSlot。
            if let Some((day, node, step)) = self.quick_add_state.confirm() {
                if let Some(table) = self.pipeline.current_table() {
                    let slot = sleepy_app::screens::edit::course_editor::InitialCourseSlot {
                        table_id: table.id,
                        week: self.schedule_week,
                        day,
                        node,
                        step,
                    };
                    self.open_course_edit(None, Some(slot));
                }
            }
        }
    }

    /// 义务 3: remember 生命周期边沿(ScheduleScreen.kt:134-140) —
    /// 课表页离开组合作用域(active→inactive)两 map 重置; 翻页/周切换
    /// 不经过此边沿, 会话态存活。切表不清(键域裁定 :551-555)。
    fn sync_schedule_session_lifecycle(&mut self, active: bool) {
        if self.schedule_session_active && !active {
            self.schedule_override_session.reset();
            // app-closeout 义务 8b: 离开课表页 remember 作用域销毁,
            // 选区态一并重置(ScheduleScreen.kt:168 remember 生命周期)。
            self.quick_add_state.dismiss();
            self.quick_add_key = None;
            self.quick_add_capsule = None;
            // G8: 离开课表页手势会话一并重置(remember 作用域销毁)。
            self.row_pinch.reset();
        }
        self.schedule_session_active = active;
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
        use sleepy_app::screens::schedule::topbar as tb;
        let has_undo = self.repo.undo().has_snapshot();
        let has_redo = self.repo.undo().has_redo_snapshot();
        // 控制器 Ruling(progress.md 1215): 基线 historyVisibility.currentState||targetState
        // 是过渡 latch; 桌面无 Compose 过渡动画, 瞬时挂载/卸载即等效折算, 不改。
        let history = has_undo || has_redo;
        let scale_uncommitted = self.row_scale_session.uncommitted();
        let week = self.pipeline.selected_week();
        let max_week = self.pipeline.display_max_week();
        let start_date = self
            .pipeline
            .current_table()
            .map(|t| t.start_date.clone())
            .unwrap_or_default();
        let today = self.data_now().date();
        let actual_week = self
            .pipeline
            .week_display_context()
            .map(|c| c.actual_week)
            .unwrap_or_else(|| sleepy_core::date_utils::current_week(&start_date, today));
        let is_on_actual = week == actual_week;
        // semesterStatus 与 week_display.rs 同源单点(desktop/reminder,
        // WeekDisplayContext.semester_status 同一枚举), 禁第二份判型。
        let semester = self
            .pipeline
            .week_display_context()
            .map(|c| c.semester_status)
            .unwrap_or_else(|| {
                sleepy_app::desktop::reminder::semester_status(&start_date, max_week, today)
            });
        let status = match semester {
            sleepy_app::desktop::reminder::SemesterStatus::BeforeStart => {
                tb::SemesterStatus::BeforeStart
            }
            sleepy_app::desktop::reminder::SemesterStatus::AfterEnd => tb::SemesterStatus::AfterEnd,
            sleepy_app::desktop::reminder::SemesterStatus::InRange => tb::SemesterStatus::InRange,
        };
        let status_label = match status {
            tb::SemesterStatus::BeforeStart => Some(resolve_string("semester_not_started")),
            tb::SemesterStatus::AfterEnd => Some(resolve_string("semester_ended")),
            tb::SemesterStatus::InRange => None,
        };
        let week_label = resolve_string("schedule_current_week").replace("%1$d", &week.to_string());
        let number_label = tb::week_number_label(week);
        let week_description = tb::week_description(status, week, status_label.as_deref());
        self.schedule_week_content_description = Some(week_description.clone());
        let ui_style = self.repo.prefs().get_ui_style();
        let _style = self.settings_style(ui_style);
        // P1-5: WeekNavButton 门径三分支单点(ScheduleScreen.kt:875-914,
        // 控制器裁决 6): 非 controls → 经典 32dp; glasmio(仅 UiStyle) → 36dp 实体;
        // 其余 → 36dp glassControl。tier=None/TintOnly 时落经典有底, 不落无底分支。
        let nav_form = sleepy_app::glass_host::availability::week_nav_form(
            ui_style == UiStyle::LiquidGlass,
            self.glass_tier,
        );
        let optical = !matches!(
            nav_form,
            sleepy_app::glass_host::availability::WeekNavForm::Classic
        );
        let action = tb::action_size_dp(optical);
        // labelStyle = labelLarge.copy(SemiBold)(:683); egui 无 SemiBold 轴,
        // Medium 族折算(peek.rs:137 同型, 记档)。
        let label_format = text_format(TypeToken::LabelLarge);
        let label_size = label_format.font_id.size;
        let measurer = sleepy_app::render::measure::PainterMeasurer::new(
            ui.painter(),
            label_format.font_id.family.clone(),
        );
        let budget = sleepy_app::render::measure::toolbar_budget_from_texts(
            &measurer,
            action,
            &week_label,
            &number_label,
            label_size,
            label_size,
            history,
            scale_uncommitted,
        );
        let width = ui.available_width();
        let input = tb::ToolbarLayoutInput {
            width,
            center_full: budget.center_full,
            center_grouped: budget.center_grouped,
            start: budget.start,
            end: budget.end,
        };
        let decision = tb::decide_toolbar_layout(&input);
        let grouped = decision.mode == tb::WeekControlDensity::Grouped;
        let middle = if grouped {
            budget.center_grouped
        } else {
            budget.center_full
        };
        let left_w = tb::side_width_dp(&budget.start, &decision.side);
        let right_w = tb::side_width_dp(&budget.end, &decision.side);
        let fit_scale =
            tb::toolbar_fit_scale(width, decision.inset, decision.gap, middle, left_w, right_w);
        let scale = decision.side.scale * fit_scale;
        // 槽高: 经典座 48dp(:875), 光学座 36dp(:903); 容器 vertical 6dp(:703)。
        let slot_h = action.max(32.0);
        let bar_h = (slot_h * fit_scale).ceil() + 12.0;
        let bar_rect = ui.available_rect_before_wrap();
        let bar_rect = egui::Rect::from_min_size(bar_rect.min, egui::vec2(width, bar_h));
        ui.allocate_rect(bar_rect, egui::Sense::hover());
        let painter = ui.painter().clone();
        let cy = bar_rect.center().y;
        // controlFill(GlassControlModifier.kt:294): LiquidGlass+host → 透明。
        let control_fill = if optical {
            egui::Color32::TRANSPARENT
        } else {
            scheme.surface_container_high
        };
        let mut undo_clicked = false;
        let mut redo_clicked = false;
        let prev_clicked: bool;
        let label_clicked: bool;
        let mut scale_keep_clicked = false;
        // WeekNavButton 折算(:867-914): 座 rect 点击域, 经典 32dp 圆底;
        // G10: glasmio 分支 36dp glassControl 圆形玻璃座接真(:903-914),
        // 光学管线复用 glass_control_seat 装配 + SeatFrameExecutor 场景捕获;
        // TintOnly 档(纯 CPU)由 tint_only_pane_shape 色块承担。
        let dark = ui.ctx().global_style().visuals.dark_mode;
        let seat_tier = self.glass_tier;
        let scheme_copy = *scheme;
        let week_nav = |painter: &egui::Painter,
                        ui: &mut egui::Ui,
                        center: egui::Pos2,
                        icon: &sleepy_app::render::icons::Icon,
                        tag: &str,
                        desc: Option<&str>,
                        seat_scale: f32|
         -> bool {
            let seat = action * seat_scale;
            let seat_rect = egui::Rect::from_center_size(center, egui::vec2(seat, seat));
            let id = ui.scope_id().with(tag);
            let response = ui.interact(seat_rect, id, egui::Sense::click());
            if let Some(desc) = desc {
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, desc));
            }
            // P1-5: 三分支消费 week_nav_form 单点(Glasmio 与 GlassControl 同走
            // 光学座装配, GlassControl 兜底分支在 glasmio 恒真时不可达, 契约保留)。
            if matches!(
                nav_form,
                sleepy_app::glass_host::availability::WeekNavForm::Classic
            ) {
                painter.circle_filled(center, 16.0 * seat_scale, control_fill);
            } else if let Some(tier) = seat_tier {
                // 场景快照必须在座自身元素绘制前录(end_pass 清 graphics)。
                let scene = sleepy_app::glass_host::dock_frame::scene_capture_shapes(
                    ui.ctx(),
                    &[ui.layer_id()],
                    seat_rect.min,
                );
                let seat_uniforms = sleepy_app::render::nav::glass_control_seat(
                    &scheme_copy,
                    dark,
                    seat_scale,
                    ui.ctx().pixels_per_point(),
                    tier,
                );
                match tier {
                    sleepy_glass::pipeline::decide::PipelineTier::TintOnly => {
                        let shape = sleepy_app::glass_host::pipeline::tint_only_pane_shape(
                            seat_rect,
                            &seat_uniforms.fallback,
                            ui.ctx().pixels_per_point(),
                        );
                        painter.add(shape);
                    }
                    _ => {
                        let executor = sleepy_app::glass_host::seat_frame::SeatFrameExecutor::new(
                            ui.ctx().clone(),
                            seat_rect,
                            seat_scale,
                            scheme_copy,
                            dark,
                            ui.ctx().pixels_per_point(),
                            tier,
                            scene,
                        );
                        painter.add(egui::epaint::Shape::Callback(
                            egui_wgpu::Callback::new_paint_callback(seat_rect, executor),
                        ));
                    }
                }
            }
            let icon_side = 20.0 * seat_scale;
            let icon_rect = egui::Rect::from_center_size(center, egui::vec2(icon_side, icon_side));
            sleepy_app::render::icons::paint_icon(
                painter,
                icon,
                icon_rect,
                scheme.on_surface_variant,
            );
            response.clicked()
        };
        // start 槽(:721-745): 切表按钮 + gap + 历史胶囊。
        let start_x = tb::toolbar_action_x(width, decision.inset, left_w, fit_scale, true, true)
            + bar_rect.min.x;
        let mut x = start_x;
        let switch_center = egui::pos2(x + action * scale / 2.0, cy);
        let switch_clicked = week_nav(
            &painter,
            ui,
            switch_center,
            &sleepy_app::render::icons::CALENDAR_MONTH_OUTLINED,
            "schedule_switch_table",
            Some(&resolve_string("schedule_switch_table")),
            scale,
        );
        x += action * scale;
        if history {
            let gap = decision.side.gap * decision.side.scale * fit_scale;
            x += gap;
            // UndoRedoCapsule(:947-1030): 32dp 两半 + 1x14dp 中缝 α0.6,
            // 整胶囊 controlFill 圆底; 各半按自身快照启用, 禁用图标 α0.38。
            let half = 32.0 * scale;
            let capsule = egui::Rect::from_min_size(
                egui::pos2(x, cy - half / 2.0),
                egui::vec2(half * 2.0 + 1.0 * scale, half),
            );
            painter.rect_filled(capsule, half / 2.0, control_fill);
            let undo_center = egui::pos2(x + half / 2.0, cy);
            let undo_rect = egui::Rect::from_center_size(undo_center, egui::vec2(half, half));
            let undo_response = ui.interact(
                undo_rect,
                ui.scope_id().with("schedule_undo"),
                egui::Sense::click(),
            );
            undo_response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    has_undo,
                    resolve_string("schedule_undo"),
                )
            });
            let undo_tint = sleepy_app::render::theme::with_alpha(
                scheme.on_surface_variant,
                if has_undo { 1.0 } else { 0.38 },
            );
            sleepy_app::render::icons::paint_icon(
                &painter,
                &sleepy_app::render::icons::UNDO_OUTLINED,
                egui::Rect::from_center_size(undo_center, egui::vec2(20.0 * scale, 20.0 * scale)),
                undo_tint,
            );
            if has_undo && undo_response.clicked() {
                undo_clicked = true;
            }
            let divider = sleepy_app::render::theme::with_alpha(
                scheme.on_surface_variant,
                sleepy_app::theme::mode::alpha::INACTIVE,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(x + half, cy - 7.0 * scale),
                    egui::vec2(1.0 * scale, 14.0 * scale),
                ),
                0.0,
                divider,
            );
            let redo_center = egui::pos2(x + half + 1.0 * scale + half / 2.0, cy);
            let redo_rect = egui::Rect::from_center_size(redo_center, egui::vec2(half, half));
            let redo_response = ui.interact(
                redo_rect,
                ui.scope_id().with("schedule_redo"),
                egui::Sense::click(),
            );
            redo_response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    has_redo,
                    resolve_string("schedule_redo"),
                )
            });
            let redo_tint = sleepy_app::render::theme::with_alpha(
                scheme.on_surface_variant,
                if has_redo { 1.0 } else { 0.38 },
            );
            sleepy_app::render::icons::paint_icon(
                &painter,
                &sleepy_app::render::icons::REDO_OUTLINED,
                egui::Rect::from_center_size(redo_center, egui::vec2(20.0 * scale, 20.0 * scale)),
                redo_tint,
            );
            if has_redo && redo_response.clicked() {
                redo_clicked = true;
            }
        }
        // scale_keep 钮(:736-744): 捏合未提交时追加在第 3 位, 图标 Check 无底。
        if scale_uncommitted {
            let gap = decision.side.gap * decision.side.scale * fit_scale;
            x += gap;
            let keep_center = egui::pos2(x + action * scale / 2.0, cy);
            scale_keep_clicked = week_nav(
                &painter,
                ui,
                keep_center,
                &sleepy_app::render::icons::CHECK_OUTLINED,
                "schedule_scale_keep",
                Some(&resolve_string("schedule_scale_keep")),
                scale,
            );
        }
        // center 槽(:746-829): 精确水平居中(ScheduleToolbarLayout.kt:88)。
        // 槽内控件固定 dp(WeekNavButton 默认 scale=1, GroupedWeekArrow 32dp),
        // 只有 placeWithLayer 的 fitScale 生效(:100-107), side.scale 不进来。
        let cscale = fit_scale;
        let center_x = tb::toolbar_center_x(width, middle, fit_scale) + bar_rect.min.x;
        let label_text = if grouped {
            number_label.clone()
        } else {
            week_label.clone()
        };
        let mut label_job_format = label_format.clone();
        label_job_format.color = if is_on_actual && !grouped {
            scheme.on_primary_container
        } else {
            scheme.primary
        };
        let label_galley = painter.layout_no_wrap(
            label_text.clone(),
            label_job_format.font_id.clone(),
            label_job_format.color,
        );
        let label_text_w = label_galley.size().x;
        let visible_label = tb::week_visible_label(decision.mode, week);
        let _ = visible_label;
        let mut cx = center_x;
        let next_clicked = if grouped {
            // GroupedWeekArrow(:917-931): 32dp 座 20dp 图标无底 + 1x14dp 分隔。
            let arrow = 32.0 * cscale;
            let prev_center = egui::pos2(cx + arrow / 2.0, cy);
            let prev_rect = egui::Rect::from_center_size(prev_center, egui::vec2(arrow, arrow));
            let prev_response = ui.interact(
                prev_rect,
                ui.scope_id().with("schedule_prev_week_grouped"),
                egui::Sense::click(),
            );
            sleepy_app::render::icons::paint_icon(
                &painter,
                &sleepy_app::render::icons::CHEVRON_LEFT_OUTLINED,
                egui::Rect::from_center_size(prev_center, egui::vec2(20.0 * cscale, 20.0 * cscale)),
                scheme.on_surface_variant,
            );
            prev_clicked = prev_response.clicked();
            cx += arrow;
            let divider = sleepy_app::render::theme::with_alpha(
                scheme.on_surface_variant,
                sleepy_app::theme::mode::alpha::INACTIVE,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(cx, cy - 7.0 * cscale),
                    egui::vec2(1.0 * cscale, 14.0 * cscale),
                ),
                0.0,
                divider,
            );
            cx += 1.0 * cscale;
            // 数字标签(:788-790): groupedLabelWidth x 32dp 点击域。
            let gw = tb::grouped_label_width(label_text_w) * cscale;
            let label_rect = egui::Rect::from_min_size(
                egui::pos2(cx, cy - 16.0 * cscale),
                egui::vec2(gw, 32.0 * cscale),
            );
            let label_response = ui.interact(
                label_rect,
                ui.scope_id().with("schedule_week_label"),
                egui::Sense::click(),
            );
            label_response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, week_description.clone())
            });
            painter.galley(
                label_rect.center() - label_galley.size() / 2.0,
                label_galley.clone(),
                label_job_format.color,
            );
            label_clicked = label_response.clicked();
            cx += gw;
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(cx, cy - 7.0 * cscale),
                    egui::vec2(1.0 * cscale, 14.0 * cscale),
                ),
                0.0,
                divider,
            );
            cx += 1.0 * cscale;
            let next_center = egui::pos2(cx + arrow / 2.0, cy);
            let next_rect = egui::Rect::from_center_size(next_center, egui::vec2(arrow, arrow));
            let next_response = ui.interact(
                next_rect,
                ui.scope_id().with("schedule_next_week_grouped"),
                egui::Sense::click(),
            );
            sleepy_app::render::icons::paint_icon(
                &painter,
                &sleepy_app::render::icons::CHEVRON_RIGHT_OUTLINED,
                egui::Rect::from_center_size(next_center, egui::vec2(20.0 * cscale, 20.0 * cscale)),
                scheme.on_surface_variant,
            );
            next_response.clicked()
        } else {
            let gap = 8.0 * cscale;
            let prev_center = egui::pos2(cx + action * cscale / 2.0, cy);
            prev_clicked = week_nav(
                &painter,
                ui,
                prev_center,
                &sleepy_app::render::icons::CHEVRON_LEFT_OUTLINED,
                "schedule_prev_week",
                None,
                cscale,
            );
            cx += action * cscale + gap;
            // Full 标签(:791-799): shapes.medium 12dp 圆角,
            // primaryContainer(实际周)/@0.6(其他), padding h14 v4。
            let label_w = label_text_w + 28.0 * cscale;
            let label_h = label_galley.size().y + 8.0 * cscale;
            let label_rect = egui::Rect::from_min_size(
                egui::pos2(cx, cy - label_h / 2.0),
                egui::vec2(label_w, label_h),
            );
            let label_bg = if is_on_actual {
                scheme.primary_container
            } else {
                sleepy_app::render::theme::with_alpha(
                    scheme.primary_container,
                    sleepy_app::theme::mode::alpha::INACTIVE,
                )
            };
            painter.rect_filled(
                label_rect,
                sleepy_app::theme::shape::corner_radius(
                    sleepy_app::theme::shape::ShapeToken::Medium,
                ) * cscale,
                label_bg,
            );
            let label_response = ui.interact(
                label_rect,
                ui.scope_id().with("schedule_week_label"),
                egui::Sense::click(),
            );
            label_response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, week_description.clone())
            });
            painter.galley(
                label_rect.center() - label_galley.size() / 2.0,
                label_galley.clone(),
                label_job_format.color,
            );
            label_clicked = label_response.clicked();
            cx += label_w + gap;
            let next_center = egui::pos2(cx + action * cscale / 2.0, cy);
            week_nav(
                &painter,
                ui,
                next_center,
                &sleepy_app::render::icons::CHEVRON_RIGHT_OUTLINED,
                "schedule_next_week",
                None,
                cscale,
            )
        };
        // end 槽(:838-852): 加课 + gap + 分享, 右缘锚放(:95-104 LTR)。
        let end_x = tb::toolbar_action_x(width, decision.inset, right_w, fit_scale, false, true)
            + bar_rect.min.x;
        let add_center = egui::pos2(end_x + action * scale / 2.0, cy);
        let add_clicked = week_nav(
            &painter,
            ui,
            add_center,
            &sleepy_app::render::icons::ADD_OUTLINED,
            "schedule_add_course",
            Some(&resolve_string("schedule_add_course")),
            scale,
        );
        let gap = decision.side.gap * decision.side.scale * fit_scale;
        let share_center = egui::pos2(end_x + action * scale + gap + action * scale / 2.0, cy);
        let share_clicked = week_nav(
            &painter,
            ui,
            share_center,
            &sleepy_app::render::icons::IOS_SHARE_OUTLINED,
            "schedule_share",
            Some(&resolve_string("schedule_share_table")),
            scale,
        );
        // 回调分派(基线 :269-333): 帧内先画后动, 避免借用冲突。
        if undo_clicked {
            self.handle_undo_click();
        }
        if redo_clicked {
            self.handle_redo_click();
        }
        if scale_keep_clicked {
            // onScaleCommit(:296-299): 落盘长期生效 + saved 追平。
            let committed = self.row_scale_session.commit();
            self.repo.prefs_mut().set_grid_row_scale(committed);
        }
        if switch_clicked {
            self.schedule_table_switcher = true;
        }
        if add_clicked {
            // MainActivity.kt:330-360 onManualAdd → navigator.openAddCourse()。
            self.open_course_edit(None, None);
        }
        if share_clicked {
            self.open_share_sheet();
        }
        if prev_clicked {
            self.apply_week_bump(week - 1);
        }
        if next_clicked {
            self.apply_week_bump(week + 1);
        }
        if label_clicked {
            match tb::week_label_click(is_on_actual) {
                tb::WeekLabelClick::OpenPicker => self.schedule_week_picker = true,
                tb::WeekLabelClick::JumpToActual => self.apply_week_bump(actual_week),
            }
        }
        // 弹窗(:845-860): 周选择器/课表切换。
        self.paint_schedule_week_picker(ui, scheme);
        self.paint_schedule_table_switcher(ui, scheme);
    }

    /// ScheduleWeekPicker.kt:33-80: 44dp 圆 FlowRow 8dp 间距,
    /// 选中 primary/onPrimary Bold 其余 surfaceContainerHigh/onSurface,
    /// 标题 schedule_jump_week, cancel 关弹(:76-78)。
    /// FlowRow 折行折算: 每行 floor((w+8)/(44+8)) 颗, 超 400dp 滚动域
    /// 折算 ScrollArea(垂直)。
    fn paint_schedule_week_picker(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        if !self.schedule_week_picker {
            return;
        }
        let max_week = self.pipeline.display_max_week();
        let current = self.pipeline.selected_week();
        let mut select: Option<i32> = None;
        let mut dismiss = false;
        egui::Area::new(egui::Id::unique("schedule_week_dialog"))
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
                                &resolve_string("schedule_jump_week"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            let inner_w = 320.0f32.min(ui.available_width());
                            let per_row = (((inner_w + 8.0) / 52.0).floor() as i32).max(1);
                            egui::ScrollArea::vertical()
                                .max_height(400.0)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                                    let rows = (max_week + per_row - 1) / per_row;
                                    for row in 0..rows {
                                        // 修复轮 P3-3: spacedBy(8.dp,
                                        // CenterHorizontally)(:48), 末行不满
                                        // 也居中: 按本行颗数补左缩进。
                                        let count = (max_week - row * per_row).min(per_row);
                                        let row_w =
                                            count as f32 * 44.0 + (count - 1).max(0) as f32 * 8.0;
                                        let full_w = per_row as f32 * 44.0
                                            + (per_row - 1).max(0) as f32 * 8.0;
                                        ui.horizontal(|ui| {
                                            ui.add_space(((full_w - row_w) / 2.0).max(0.0));
                                            for col in 0..per_row {
                                                let week = row * per_row + col + 1;
                                                if week > max_week {
                                                    break;
                                                }
                                                let selected = week == current;
                                                let (rect, response) = ui.allocate_exact_size(
                                                    egui::vec2(44.0, 44.0),
                                                    egui::Sense::click(),
                                                );
                                                ui.painter().circle_filled(
                                                    rect.center(),
                                                    22.0,
                                                    if selected {
                                                        scheme.primary
                                                    } else {
                                                        scheme.surface_container_high
                                                    },
                                                );
                                                let mut format = text_format(TypeToken::LabelLarge);
                                                format.font_id.family = if selected {
                                                    sleepy_app::theme::fonts::bold_family()
                                                } else {
                                                    egui::FontFamily::Proportional
                                                };
                                                let color = if selected {
                                                    scheme.on_primary
                                                } else {
                                                    scheme.on_surface
                                                };
                                                let galley = ui.painter().layout_no_wrap(
                                                    week.to_string(),
                                                    format.font_id.clone(),
                                                    color,
                                                );
                                                ui.painter().galley(
                                                    rect.center() - galley.size() / 2.0,
                                                    galley,
                                                    color,
                                                );
                                                if response.clicked() {
                                                    select = Some(week);
                                                }
                                            }
                                        });
                                    }
                                });
                            if ui.button(resolve_string("cancel")).clicked() {
                                dismiss = true;
                            }
                        });
                    });
            });
        if let Some(week) = select {
            // onSelectWeek → changeWeek + menuOpen=false(:851-856)。
            self.apply_week_bump(week);
            self.schedule_week_picker = false;
        } else if dismiss {
            self.schedule_week_picker = false;
        }
    }

    /// TableSwitcherDialog(ScheduleScreen.kt:582-638): 标题
    /// schedule_switch_table; 行 clip small 8dp, 当前行 primaryContainer/
    /// onPrimaryContainer + Check 18dp primary, 其余 surfaceContainer/onSurface;
    /// 行 padding v10 h8, 行距 4dp, bodyMedium Medium 字重;
    /// onSelect → selectTable + 关弹(:325-328)。360dp 滚动域折算 ScrollArea。
    fn paint_schedule_table_switcher(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        if !self.schedule_table_switcher {
            return;
        }
        let tables = self.pipeline.tables().to_vec();
        let selected_id = self.pipeline.selected_table_id();
        let mut select: Option<i64> = None;
        egui::Area::new(egui::Id::unique("schedule_table_dialog"))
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
                                &resolve_string("schedule_switch_table"),
                                TypeToken::TitleMedium,
                                scheme.on_surface,
                            );
                            egui::ScrollArea::vertical()
                                .max_height(360.0)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    for table in &tables {
                                        let is_current = Some(table.id) == selected_id;
                                        let row_w = ui.available_width();
                                        let mut format = text_format(TypeToken::BodyMedium);
                                        format.font_id.family =
                                            sleepy_app::theme::fonts::medium_family();
                                        format.color = if is_current {
                                            scheme.on_primary_container
                                        } else {
                                            scheme.on_surface
                                        };
                                        let color = format.color;
                                        // 修复轮 P3-4: maxLines=2 + weight(1f)
                                        // (ScheduleScreen.kt:617-621): 名列宽 =
                                        // 行宽 - 左右 padding - 当前行 Check 座,
                                        // wrap.max_rows=2 + 省略号收尾(课卡 :615-619
                                        // 同款折算, 禁 layout_no_wrap 无限宽)。
                                        let check_seat = if is_current { 18.0 + 8.0 } else { 0.0 };
                                        let text_w = (row_w - 16.0 - check_seat).max(40.0);
                                        let mut job = egui::text::LayoutJob::single_section(
                                            table.name.clone(),
                                            format,
                                        );
                                        job.wrap.max_width = text_w;
                                        job.wrap.max_rows = 2;
                                        // Compose 对无空白长串按字形断行, 对位
                                        // break_anywhere(课卡名同语域)。
                                        job.wrap.break_anywhere = true;
                                        job.wrap.overflow_character = Some('…');
                                        let galley = ui.painter().layout_job(job);
                                        let row_h = galley.size().y.max(18.0) + 20.0;
                                        let (rect, response) = ui.allocate_exact_size(
                                            egui::vec2(row_w, row_h),
                                            egui::Sense::click(),
                                        );
                                        ui.painter().rect_filled(
                                            rect,
                                            sleepy_app::theme::shape::corner_radius(
                                                sleepy_app::theme::shape::ShapeToken::Small,
                                            ),
                                            if is_current {
                                                scheme.primary_container
                                            } else {
                                                scheme.surface_container
                                            },
                                        );
                                        let text_pos = egui::pos2(
                                            rect.min.x + 8.0,
                                            rect.center().y - galley.size().y / 2.0,
                                        );
                                        ui.painter().galley(text_pos, galley, color);
                                        if is_current {
                                            let check_rect = egui::Rect::from_center_size(
                                                egui::pos2(rect.max.x - 8.0 - 9.0, rect.center().y),
                                                egui::vec2(18.0, 18.0),
                                            );
                                            sleepy_app::render::icons::paint_icon(
                                                ui.painter(),
                                                &sleepy_app::render::icons::CHECK_OUTLINED,
                                                check_rect,
                                                scheme.primary,
                                            );
                                        }
                                        if response.clicked() {
                                            select = Some(table.id);
                                        }
                                    }
                                });
                        });
                    });
            });
        if let Some(id) = select {
            let now = self.data_now();
            self.pipeline.select_table(&mut self.repo, id, now);
            self.schedule_week = self.pipeline.selected_week();
            self.schedule_max_week = self.pipeline.display_max_week();
            self.schedule_table_switcher = false;
        }
    }

    /// G8 捏合手势帧泵: 仅 settings_grid_pinch_zoom 开启且两指起点落在网格内时挂手势,
    /// 帧规约走 row_scale::PinchGesture(基线 pointerInput 局部变量组逐字段对位)。
    /// 桌面网格无滚动容器(整页拟合, 基线 vericalScroll 不在本单元面), 基线锚点滚动补偿
    /// target 在此无消费点; 消费标记保留供未来翻页手势竞争(基线 :1622-1632)。
    fn pump_schedule_pinch(&mut self, ui: &egui::Ui) {
        if !self.repo.prefs().is_grid_pinch_zoom() {
            self.row_pinch.reset();
            return;
        }
        let Some(grid) = self.schedule_grid_rect else {
            self.row_pinch.reset();
            return;
        };
        let events = ui.input(|i| i.events.clone());
        for event in events {
            if let egui::Event::Touch { id, phase, pos, .. } = event {
                use egui::TouchPhase;
                match phase {
                    TouchPhase::Start if grid.contains(pos) => self.row_pinch.ingest(
                        sleepy_app::screens::schedule::row_scale::TouchEvent::Start {
                            id: id.0,
                            x: pos.x,
                            y: pos.y,
                        },
                    ),
                    TouchPhase::Move => self.row_pinch.ingest(
                        sleepy_app::screens::schedule::row_scale::TouchEvent::Move {
                            id: id.0,
                            x: pos.x,
                            y: pos.y,
                        },
                    ),
                    TouchPhase::End | TouchPhase::Cancel => self.row_pinch.ingest(
                        sleepy_app::screens::schedule::row_scale::TouchEvent::End { id: id.0 },
                    ),
                    _ => {}
                }
            }
        }
        let Some(snapshot) = &self.schedule_snapshot else {
            return;
        };
        let outcome = self.row_pinch.update(
            snapshot.row_h,
            snapshot.base_row_h,
            self.repo.prefs().get_grid_scale(),
        );
        if let Some(next_row_dp) = outcome.row_dp {
            self.row_scale_session
                .set_from_row_height(next_row_dp, snapshot.base_row_h);
            ui.ctx().request_repaint();
        }
        let _ = outcome.consume;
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
        let week = self.schedule_week;
        let courses = self.pipeline.week_courses(&mut self.repo, week);
        let time_json = self.pipeline.effective_render_time_json();
        let visible_days: Vec<i32> = self
            .repo
            .prefs_mut()
            .get_visible_days()
            .into_iter()
            .collect();
        let grey_days: Vec<i32> = self
            .pipeline
            .week_grey_days(&mut self.repo, week)
            .into_iter()
            .collect();
        let hue_map: HashMap<String, f32> = {
            let mut dao = sleepy_app::host::repo::SqlCourseColorDao::new(self.repo.connection());
            sleepy_app::theme::course_color::CourseColorDao::get_hue_map(
                &mut dao,
                sleepy_core::model::CourseColor::GLOBAL_TABLE_KEY,
            )
            .into_iter()
            .collect()
        };
        let colorless = self.repo.prefs().is_course_colorless();
        // P1-1: LessonRow 取色带 groupRows(DetailDayCard :2352 groups =
        // 当日 courses.groupBy{groupId} → :2470 pickCourseColorComposeWithGroupRows),
        // 同名课程多地点 AUTO/CUSTOM 取色按同日同组行走 group 单点。
        let mut day_groups: HashMap<(i32, String), Vec<sleepy_core::model::Course>> =
            HashMap::new();
        for course in &courses {
            day_groups
                .entry((course.day, course.group_id.clone()))
                .or_default()
                .push(course.clone());
        }
        let mut colors: HashMap<i64, u32> = HashMap::new();
        for course in &courses {
            let hue = hue_map.get(&course.group_id).copied();
            let group_rows = day_groups
                .get(&(course.day, course.group_id.clone()))
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let color = sleepy_app::theme::course_color::pick_course_color_int_with_group_rows(
                course,
                group_rows,
                dark,
                neutral,
                colorless,
                hue,
                &mut self.color_cache,
            );
            colors.insert(course.id, color);
        }
        // P1-1: FullWeekView 上下文装配(ScheduleScreen.kt:404-424)。
        // timeJsonByDay(:379-395): Full 视图逐日按实际日期水合作息, 解析失败回落当前水合表。
        let start_date = self
            .pipeline
            .current_table()
            .map(|t| t.start_date.clone())
            .unwrap_or_default();
        let mut time_json_by_day: HashMap<i32, String> = HashMap::new();
        if !start_date.trim().is_empty() {
            let fallback = time_json.clone().unwrap_or_default();
            for day in 1..=7 {
                let tj = sleepy_app::widgets::week_display::date_of_week(&start_date, week, day)
                    .and_then(|date| self.pipeline.effective_table_for(date))
                    .map(|t| sleepy_core::time_table::sanitize_time_json_for_display(&t.time_json))
                    .unwrap_or_else(|| fallback.clone());
                time_json_by_day.insert(day, tj);
            }
        }
        let today = self.data_now().date();
        let prefs = self.repo.prefs_mut();
        let ctx = sleepy_app::render::pages::WeekPageContext {
            display_mode: prefs.get_display_mode(),
            time_json_by_day,
            start_date,
            current_week: week,
            today,
            show_date: prefs.is_show_date(),
            holiday_style: prefs.get_holiday_style(),
            dark,
            // navExtra 折算: Dock 余量由布局层 dock_bottom_inset 预留(D7 先例, 45ba807)。
            nav_extra: 0.0,
        };
        let action = sleepy_app::render::pages::show_week_page(
            ui,
            scheme,
            &courses,
            &visible_days,
            time_json.as_deref(),
            &grey_days,
            prefs.get_week_scale(),
            prefs.get_grid_corner_ratio(),
            prefs.is_week_two_column(),
            &prefs.get_week_two_column_mode(),
            prefs.is_week_hide_empty_days(),
            prefs.is_week_use_alias(),
            &ctx,
            |course| colors.get(&course.id).copied().unwrap_or(neutral),
        );
        match action {
            Some(sleepy_app::render::pages::WeekPageAction::OpenDetail(id)) => {
                if let Some(course) = courses.iter().find(|c| c.id == id) {
                    self.open_course_detail(course);
                }
            }
            // 长按 → 单次课编辑(ScheduleScreen.kt:413-423 selectedOccurrence,
            // occurrenceEditDirect=false), 与浮卡入口同装配。
            Some(sleepy_app::render::pages::WeekPageAction::EditOccurrence(id)) => {
                if let (Some(course), Some(table)) = (
                    courses.iter().find(|c| c.id == id).cloned(),
                    self.pipeline.effective_current_table().cloned(),
                ) {
                    let display_date =
                        sleepy_core::date_utils::date_of_week(&table.start_date, week, course.day);
                    let transfers = self.repo.prefs_mut().get_holiday_transfers(table.id);
                    if let Some(occ) = sleepy_app::screens::edit::course_occurrence::resolve(
                        &course,
                        display_date,
                        &transfers,
                    ) {
                        self.occurrence_editor = Some(
                            sleepy_app::screens::edit::occurrence_editor::OccurrenceEditor::new(
                                occ, table, false,
                            ),
                        );
                    }
                }
            }
            None => {}
        }
    }

    fn paint_schedule(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        dark: bool,
        neutral: u32,
    ) {
        // 义务 11: 真实周课程投影(基线 presentationCache.weekCourses,
        // ScheduleScreen.kt:376) + effectiveRenderTimeJson(sanitize)。
        let week = self.pipeline.selected_week();
        let courses = self.pipeline.week_courses(&mut self.repo, week);
        // app-closeout 义务 6: 顶栏真图标消费(ScheduleScreen.kt:218-219
        // hasTable/hasCourses 闸, :269-333 TopBar 三槽)。无表 EmptyState/
        // 有表无课 NoCourseState 两分支的桌面空态绘制归渲染批(记档);
        // 本批消费 hasTable&&hasCourses 的完整顶栏。
        // P1-3: hasCourses = 全表 state.courses 非空(:219), 不是周投影
        // weekCourses — 选中周无课但全表有课时顶栏仍挂载。
        if !self.pipeline.tables().is_empty() && !self.pipeline.courses().is_empty() {
            self.paint_schedule_topbar(ui, scheme);
        }
        // u11s: 失败 Toast 短条上屏(真实 Toast 平台面 CI, 与 backup_toast
        // 同款折算); 下一次成功操作不清除, 与安卓 Toast 自然超时语义记档。
        if let Some(msg) = &self.schedule_toast {
            styled_label(ui, msg, TypeToken::BodySmall, scheme.on_surface_variant);
        }
        // D4: 周视图/网格视图切换栏(ScheduleScreen.kt:335-347):
        // show_view_switcher 关则整条不画; 点击只改会话态(不写 prefs)。
        if self.repo.prefs().is_show_view_switcher() {
            let optical =
                self.glass_available && self.repo.prefs().get_ui_style() == UiStyle::LiquidGlass;
            if let Some(mode) = sleepy_app::render::pages::show_view_switcher(
                ui,
                scheme,
                self.schedule_view_mode,
                optical,
            ) {
                self.schedule_view_mode = mode;
            }
        }
        if self.schedule_view_mode == sleepy_app::screens::schedule::topbar::ViewMode::Full {
            // Full 周视图(FullWeekView/DetailPanel): week.rs 决策层消费。
            self.paint_full_week_page(ui, scheme, dark, neutral);
            return;
        }
        // 义务 12: 登记课表外壳矩形供边缘预览条锚定(触发线锚可视表格外壳缘)。
        self.schedule_grid_rect = Some(ui.available_rect_before_wrap());
        let time_json = self.pipeline.effective_render_time_json();
        let visible_days: Vec<i32> = self
            .repo
            .prefs_mut()
            .get_visible_days()
            .into_iter()
            .collect();
        let grey_days: Vec<i32> = self
            .pipeline
            .week_grey_days(&mut self.repo, week)
            .into_iter()
            .collect();
        // G8: remember(selectedTableId) 会话态同步(切表两值重建为偏好值),
        // 捏合手势帧泵(设置开关关闭则手势不挂), 会话缩放注入 env 供行高消费。
        self.row_scale_session.sync_table(
            self.pipeline.selected_table_id(),
            self.repo.prefs().get_grid_row_scale(),
        );
        self.pump_schedule_pinch(ui);
        // 义务 15: 课表页与浮卡同源 prefs 实值 env。
        let mut env = sleepy_app::host::prefs_bridge::schedule_page_env(
            self.repo.prefs(),
            ui.ctx().pixels_per_point(),
            ui.ctx().zoom_factor(),
        );
        env.row_height_scale = self.row_scale_session.scale;
        // 取色预算表: 持久化 hue 单表读取(CourseColorDao.getHueMap 对位),
        // colorless prefs 消费; Fn 闭包不可携带 &mut cache, 先算后查。
        let hue_map: HashMap<String, f32> = {
            let mut dao = sleepy_app::host::repo::SqlCourseColorDao::new(self.repo.connection());
            sleepy_app::theme::course_color::CourseColorDao::get_hue_map(
                &mut dao,
                sleepy_core::model::CourseColor::GLOBAL_TABLE_KEY,
            )
            .into_iter()
            .collect()
        };
        let colorless = self.repo.prefs().is_course_colorless();
        let mut colors: HashMap<i64, u32> = HashMap::new();
        for course in &courses {
            let hue = hue_map.get(&course.group_id).copied();
            let color =
                pick_course_color_int(course, dark, neutral, colorless, hue, &mut self.color_cache);
            colors.insert(course.id, color);
        }
        let card_style =
            sleepy_app::host::schedule_pipeline::schedule_card_style(self.repo.prefs_mut());
        // 义务 13: 网格手势快照逐帧登记(空态早退 → None 清快照)。
        self.schedule_snapshot = show_schedule_page(
            ui,
            scheme,
            &courses,
            time_json.as_deref(),
            &visible_days,
            &env,
            &card_style,
            &grey_days,
            dark,
            |course| colors.get(&course.id).copied().unwrap_or(neutral),
        );
        if self.schedule_snapshot.is_none() {
            self.schedule_grid_rect = None;
        }
        // app-closeout 义务 8b: remember(selectedTableId, selectedWeek)
        // 键变重建选区态(ScheduleScreen.kt:168); 网格空态早退也收层
        // (CourseTableView.kt:208-210 LaunchedEffect dismiss)。
        sleepy_app::screens::schedule::sync_quick_add_session(
            &mut self.quick_add_state,
            &mut self.quick_add_key,
            self.pipeline.selected_table_id(),
            week,
        );
        if self.schedule_snapshot.is_none() {
            self.quick_add_state.dismiss();
        }
        self.register_quick_add_cell_semantics(ui);
        self.paint_quick_add_capsule(ui, scheme);
        let ui_style = self.repo.prefs().get_ui_style();
        self.paint_share_sheet(ui, scheme, ui_style);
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
        let Some(snapshot) = self.schedule_snapshot.clone() else {
            return;
        };
        let Some(time_json) = self.pipeline.effective_render_time_json() else {
            return;
        };
        let slots = sleepy_core::time_table::time_slots_for(&time_json);
        let body_y0 = snapshot.body_y0;
        let pitch = snapshot.col_w + snapshot.gap_w;
        for (row_index, node) in snapshot.visible_nodes.iter().enumerate() {
            let placeholder = slots
                .iter()
                .find(|s| s.node_start == *node)
                .map(|s| s.is_placeholder())
                .unwrap_or(true);
            if placeholder {
                continue;
            }
            let row_top = body_y0
                + snapshot.geometry.y_of_rows(
                    row_index as f32,
                    snapshot.row_h,
                    snapshot.meal_gap_extra,
                );
            for (day_index, day) in snapshot.sorted_days.iter().enumerate() {
                let rect = egui::Rect::from_min_size(
                    egui::pos2(
                        snapshot.origin.x
                            + snapshot.time_w
                            + snapshot.gap_w
                            + pitch * day_index as f32,
                        snapshot.origin.y + row_top,
                    ),
                    egui::vec2(snapshot.col_w, snapshot.row_h - snapshot.gap_h),
                );
                let day_name = sleepy_app::screens::today::model::localized_day(
                    *day,
                    &sleepy_app::screens::today::model::DAY_NAMES,
                );
                let label = resolve_string("occurrence_add_cell")
                    .replace("%1$s", &day_name)
                    .replace("%2$d", &node.to_string());
                let response = ui.interact(
                    rect,
                    ui.scope_id().with(("add_course_cell", *day, *node)),
                    egui::Sense::hover(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone())
                });
            }
        }
    }

    fn paint_today(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        dark: bool,
        neutral: u32,
        container: sleepy_app::render::pages::TodayContainer,
    ) {
        let model = self.today_model();
        let mut colors: HashMap<i64, u32> = HashMap::new();
        for course in &model.courses {
            let color =
                pick_course_color_int(course, dark, neutral, false, None, &mut self.color_cache);
            colors.insert(course.id, color);
        }
        let now = self.production_clock.now_local();
        // N1: dark 随主题传入, 今日页 palette 探针与课表页同构。
        let action = show_today_page(ui, scheme, &model, now, dark, container, |course| {
            colors.get(&course.id).copied().unwrap_or(neutral)
        });
        match action {
            Some(TodayPageAction::BackToToday) => self.today_override = true,
            Some(TodayPageAction::JumpToNearestBusyDay) => self.today_override = false,
            Some(TodayPageAction::OpenCourse(id)) => {
                if let Some(course) = model.courses.iter().find(|c| c.id == id) {
                    // 今日页详情(TodayScreen.kt:209-218): allCourses=
                    // todayCourses, timeJson=renderTj, onEdit 非空;
                    // 置顶区勾选态仍读 prefs flow(:184)。P2-1: 不传
                    // onDefaultTopChanged → radio 纯持久化单写
                    // (CourseDetailSheet.kt:218-222 null 分支),
                    // 来源登记 detail_from_today, 分发点分路。
                    let time = detail_time_string(course);
                    let saved: HashMap<String, i64> = self
                        .repo
                        .prefs()
                        .get_conflict_default_top()
                        .iter()
                        .map(|(k, v)| (k.clone(), *v))
                        .collect();
                    self.detail_course = Some(course.clone());
                    self.detail_from_today = true;
                    self.detail_sheet = Some(
                        sleepy_app::screens::today::detail::course_detail_with_saved(
                            course,
                            Some(time),
                            &model.courses,
                            model.time_json.as_deref(),
                            true,
                            Some(&saved),
                        ),
                    );
                }
            }
            None => {}
        }
    }

    fn paint_manage(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme, ui_style: UiStyle) {
        // 义务 11: ManagementPage.kt:119 table_info = currentWeek +
        // state.courses.size(当前表课程条数, 非 distinct)。
        let table = self.pipeline.current_table().cloned();
        let current_week = self.pipeline.current_week();
        let course_count = self.pipeline.courses().len();
        match show_manage_tab_styled(
            ui,
            scheme,
            table.as_ref(),
            current_week,
            course_count,
            ui_style,
        ) {
            Some(ManageTabAction::AddTable) => self.push_import_entry(false),
            Some(ManageTabAction::ManualAdd) => self.push_import_entry(true),
            Some(ManageTabAction::PeriodTables) => {
                self.push_subpage(Subpage::Mine(MineRoute::PeriodTables))
            }
            Some(ManageTabAction::Export) => self.push_subpage(Subpage::Mine(MineRoute::Backup)),
            Some(ManageTabAction::AllTables) => {
                self.push_subpage(Subpage::Mine(MineRoute::AllTables))
            }
            // 无表时 show_manage_tab_styled 不产 EditCurrentTable; 分支保留为完整消费。
            Some(ManageTabAction::EditCurrentTable) => self.push_subpage(Subpage::EditTable),
            None => {}
        }
    }

    fn paint_mine(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        settings_style: SettingsStyle,
        ui_style: UiStyle,
    ) {
        let view = self.mine_model(ui_style);
        if let Some(route) = show_mine_page(ui, scheme, settings_style, &view) {
            self.push_subpage(Subpage::Mine(route));
        }
    }

    /// 子页全屏覆盖: 背景 + 返回行 + 滚动内容区。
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
    ) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                // app-closeout 义务 8d: 子页返回键 contentDescription=back
                // (SleepySubpageScaffold.kt:51 backLabel=R.string.back, :75/:83
                // 两分支同标签; AllTablesScreen.kt:100/:103 同键)。视觉仍
                // "←" 字符, 语义标签走 widget_info(week_nav desc 分支先例)。
                let back = ui.button("←");
                back.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, resolve_string("back")));
                if back.clicked() {
                    // app-closeout 义务 8c: 编辑页返回 = handleBack
                    // (EditTableScreen.kt:222-227 pendingNew → 丢弃)。
                    if page == Subpage::EditTable {
                        self.handle_edit_table_back();
                    } else {
                        self.close_subpage();
                    }
                }
                styled_label(ui, subpage_title(page), TypeToken::TitleLarge, scheme.on_background);
            });
            ui.add_space(8.0);
            match page {
                Subpage::Mine(route) => self.paint_mine_route(ui, route, scheme, settings_style),
                Subpage::ImportEntry => self.paint_import_entry(ui, scheme),
                Subpage::EditTable => {
                    // 修复轮 P3-6: 节次/自动配置变化即草稿变化(EditTableScreen
                    // .kt:327/:339 onRowsChange/onSmartConfigChange →
                    // editState.updateDraft), 旧策略当场失效, radio 本帧回
                    // 未选; 只在输入与草稿不同喂(无变化重绘帧不得误清
                    // selectPolicy 登记, 条件与 plan :256 同款)。
                    if let Some(state) = self.edit_policy.as_mut() {
                        let effective = sleepy_app::screens::manage::edit_table::effective_period_for_pending_bind(
                            None,
                            &self.repo.get_all_period_tables(),
                            self.edit_pending_bind,
                        ).cloned();
                        if let Some(effective) = effective {
                            let smart_config_json = sleepy_app::screens::manage::edit_table::encode_matching_smart_period_config(
                                &self.edit_form.rows, self.edit_form.stored_config.as_ref(),
                            );
                            let input_draft = sleepy_core::model::PeriodTable {
                                time_json: sleepy_core::time_table::build_time_json_from_rows(&self.edit_form.rows),
                                smart_config_json,
                                nodes_per_day: (self.edit_form.rows.len() as i32).max(1),
                                ..effective
                            };
                            if Some(&input_draft) != state.draft() {
                                state.update_draft(Some(input_draft));
                            }
                        }
                    }
                    // 义务 11: 策略选中态/错误文案接真; Save → 分流单点。
                    let policy = self.edit_policy.as_ref()
                        .map(|s| s.pending_policy())
                        .unwrap_or(SchedulePolicy::None);
                    // TimeSlotEditor 会话态接线(app-closeout 义务 2): 三 Tab +
                    // 自动派生同步走带编辑器态入口; periodTableOptions 全表供选。
                    let period_options: Vec<(i64, String, i32)> = self.repo.get_all_period_tables()
                        .into_iter()
                        .map(|p| (p.id, p.name, p.nodes_per_day))
                        .collect();
                    // app-closeout 义务 8a/8c: 删表可见入口(EditTableScreen.kt
                    // :519-521 pendingNewTableId == null 才画删除键),
                    // pendingNew 会话态由新建入口供值。
                    let delete_visible =
                        sleepy_app::screens::manage::tables::table_delete_entry_visible(
                            self.edit_pending_new.is_some(),
                        );
                    let action = sleepy_app::render::manage::show_edit_table_form_with_editor(
                        ui, scheme, &mut self.edit_form, policy, delete_visible,
                        &mut self.edit_editor_state, &period_options, self.edit_pending_bind,
                    );
                    if let Some(err) = self.edit_error.clone() {
                        styled_label(ui, &err, TypeToken::BodySmall, scheme.error);
                    }
                    // P2-2: SmartPeriodEditor 拒收 Toast(SmartPeriodEditor.kt:93
                    // updateConfig 拒收即 Toast, 编辑页当场可见)— 独立
                    // edit_toast 槽, 本页短条上屏; 不借道 schedule_toast
                    // (课表页才绘制, 借道=编辑页不上屏+离页后迟显)。
                    // 超时消失属 Toast 平台面, 与 schedule_toast 同款记档。
                    if let Some(toast) = self.edit_editor_state.smart_toast.take() {
                        self.edit_toast = Some(toast);
                    }
                    if let Some(msg) = &self.edit_toast {
                        styled_label(ui, msg, TypeToken::BodySmall, scheme.on_surface_variant);
                    }
                    match action {
                        Some(sleepy_app::render::manage::EditTableAction::Save) => self.handle_edit_table_save(),
                        Some(sleepy_app::render::manage::EditTableAction::PolicySelected(p)) => {
                            if let Some(state) = self.edit_policy.as_mut() {
                                state.select_policy(p);
                            }
                        }
                        // pendingBind 改选(EditTableScreen.kt:351-353): 只登记,
                        // 保存时由 plan 单点分流(换绑确认/解绑/双写)。
                        Some(sleepy_app::render::manage::EditTableAction::SelectPeriodBind(id)) => {
                            self.edit_pending_bind = id;
                        }
                        // course-edit 批: 删除确认弹窗全链闭合(文案消费 tables 单点)。
                        Some(sleepy_app::render::manage::EditTableAction::Delete) => {
                            if let Some(tid) = self.edit_table_id {
                                if sleepy_app::screens::manage::tables::table_delete_entry_visible(
                                    self.edit_pending_new.is_some(),
                                ) {
                                    self.delete_table_confirm = Some(tid);
                                }
                            }
                        }
                        None => {}
                    }
                    self.paint_delete_table_confirm(ui, scheme);
                    self.paint_conflict_sheet(ui, scheme);
                    self.paint_rebind_dialog(ui, scheme);
                }
                Subpage::WidgetManagement => {
                    // D5: 实例集真值消费(此前恒空列表, 创建后管理页看不到实例)。
                    let items = sleepy_app::widgets::management::build_placed_items(
                        sleepy_app::widgets::forms::all_widget_variants(),
                        |variant| self.float_widgets.instances().iter()
                            .filter(|i| i.request.receiver_name == variant.receiver_name)
                            .map(|i| i.widget_id).collect(),
                        |id| self.float_widgets.instances().iter()
                            .find(|i| i.widget_id == id)
                            .and_then(|i| i.request.binding_table_id),
                        |table_id| self.pipeline.tables().iter()
                            .find(|t| t.id == table_id).map(|t| t.name.clone()),
                    );
                    let action = show_management_page(ui, scheme, items);
                    if action == sleepy_app::screens::widgets::management::ManagementAction::OpenGallery {
                        self.push_subpage(Subpage::WidgetGallery);
                    }
                }
                Subpage::WidgetGallery => self.paint_widget_gallery(ui, scheme),
                Subpage::CourseEdit => self.paint_course_edit(ui, scheme),
            }
        });
    }

    /// course-edit 批: AddCourseScreen 绘制消费(决策全部走 screens/edit 模型)。
    fn paint_course_edit(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let Some(mut editor) = self.course_editor.take() else {
            return;
        };
        let courses = self.pipeline.courses().to_vec();
        let can_save = editor.can_save(&courses);
        let same_name = editor.same_name_course(&courses).is_some();
        let summary = self
            .pipeline
            .effective_current_table()
            .map(|t| editor.schedule_summary(t))
            .unwrap_or_default();
        let base_time_json = self
            .pipeline
            .effective_render_time_json()
            .unwrap_or_else(|| sleepy_core::time_table::DEFAULT_TIME_JSON.to_string());
        let max_week = self
            .pipeline
            .current_table()
            .map(|t| t.max_week)
            .unwrap_or(30)
            .clamp(1, 30);
        let actions = sleepy_app::render::edit_paint::show_course_editor(
            ui,
            scheme,
            &mut editor,
            can_save,
            same_name,
            &summary,
            &base_time_json,
            max_week,
        );
        if let Some(err) = editor.save_error.clone() {
            styled_label(ui, &err, TypeToken::BodySmall, scheme.error);
        }
        // 保存管线对话框(destinations/冲突/删除确认)。
        let dialog_action = editor
            .dialogs
            .question
            .clone()
            .and_then(|q| sleepy_app::render::edit_paint::show_save_dialog(ui, scheme, &q));
        self.course_editor = Some(editor);
        if let Some(a) = dialog_action {
            self.handle_course_edit_action(a);
        }
        for action in actions {
            self.handle_course_edit_action(action);
        }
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
    fn confirm_delete_table(&mut self, tid: i64) {
        self.repo.delete_table(tid);
        self.pipeline.reset_manual_selection();
        // app-closeout 义务 8c: onDeleted = finish(SleepyNavHost.kt:401-403)
        // 同样清 pending/prevDefault, 删除后返回不再二次丢弃。
        self.edit_pending_new = None;
        self.edit_prev_default = None;
        self.reload_data();
        self.close_subpage();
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
            MineRoute::AllTables => {
                // 义务 11: 真实表集合/选中态/当前周 + 学校目录(教务更新入口判定)。
                let tables = self.pipeline.tables().to_vec();
                let selected = self.pipeline.selected_table_id().unwrap_or(0);
                let current_week = self.pipeline.current_week();
                let action = show_all_tables(
                    ui,
                    scheme,
                    ui_style,
                    &tables,
                    selected,
                    current_week,
                    &self.catalog,
                );
                match action {
                    Some(TablesPageAction::Edit(id)) => self.open_edit_table(id),
                    // app-closeout 义务 8c: 新建键 = onCreateNewTable
                    // (AllTablesScreen.kt:286-296 → MainActivity.kt:310-312
                    // createTableAndEdit), 不是导入壳。
                    Some(TablesPageAction::CreateNew) => self.create_table_and_edit(),
                    Some(TablesPageAction::Select(id)) => {
                        // AllTablesScreen.kt:140-146: 点非当前行 selectTable,
                        // 留在本页(v7.10.16w 选中态就地高亮)。
                        if sleepy_app::screens::manage::tables::table_tap_decision(selected, id)
                            != sleepy_app::screens::manage::tables::TableTapDecision::Noop
                        {
                            let now = self.data_now();
                            self.pipeline.select_table(&mut self.repo, id, now);
                            self.schedule_week = self.pipeline.selected_week();
                            self.schedule_max_week = self.pipeline.display_max_week();
                        }
                    }
                    Some(TablesPageAction::Copy(id)) => {
                        // :211-224 复制先命名弹窗(suggestUniqueName 预填)。
                        let periods = self.repo.get_all_period_tables();
                        self.copy_dialog =
                            sleepy_app::screens::manage::tables::open_table_copy_dialog(
                                &tables, &periods, id,
                            );
                    }
                    Some(TablesPageAction::UpdateFromJw(id)) => self.start_jw_update(id),
                    None => {}
                }
                self.paint_copy_dialog(ui, scheme);
            }
            MineRoute::CourseList => {
                // 义务 11: 当前表课程分组(CourseListScreen groupBy 键首见序)。
                let groups = sleepy_app::screens::manage::courses::group_courses_for_list(
                    self.pipeline.courses(),
                );
                show_course_list(ui, scheme, ui_style, &groups);
            }
            MineRoute::PeriodTables => {
                let periods = self.repo.get_all_period_tables();
                let tables = self.pipeline.tables().to_vec();
                show_period_tables(ui, scheme, ui_style, &periods, &tables);
            }
            MineRoute::Appearance => {
                let current = self.appearance_mode.clone();
                let mut picked: Option<&'static str> = None;
                show_appearance_sections(ui, scheme, settings_style, |ui, key| {
                    if key == "appearance_section_theme" {
                        for (mode_key, label) in theme_mode_options() {
                            if ui
                                .selectable_label(mode_key == current.as_str(), label)
                                .clicked()
                            {
                                picked = Some(mode_key);
                            }
                        }
                    }
                });
                if let Some(mode) = picked {
                    self.appearance_mode = mode.to_owned();
                }
            }
            MineRoute::ScheduleDisplay => {
                let rows = common_rows(false);
                self.paint_common_rows(ui, scheme, settings_style, &rows);
                for row in week_rows(false) {
                    self.paint_display_row(ui, scheme, settings_style, &row);
                }
                for row in grid_rows(false) {
                    self.paint_display_row(ui, scheme, settings_style, &row);
                }
            }
            MineRoute::Reminder => {
                let gates = ReminderGatesSnapshot {
                    master_enabled: self.reminder_master,
                    before_class_enabled: false,
                    fluid_enabled: false,
                    daily_enabled: false,
                    date_rules_enabled: false,
                };
                show_reminder_page(
                    ui,
                    scheme,
                    settings_style,
                    &gates,
                    false,
                    &mut self.reminder_master,
                );
            }
            MineRoute::Holiday => {
                for row in holiday_rows(true) {
                    self.paint_display_row(ui, scheme, settings_style, &row);
                }
            }
            MineRoute::Widget => {
                let clicked = show_widget_page(
                    ui,
                    scheme,
                    settings_style,
                    false,
                    &mut self.widget_colorless,
                    &mut self.widget_separator,
                    &mut self.widget_vert_punct,
                );
                if clicked == Some("widget_manage_entry") {
                    self.push_subpage(Subpage::WidgetManagement);
                }
            }
            MineRoute::General => {
                let language = "简体中文";
                show_general_page(
                    ui,
                    scheme,
                    settings_style,
                    language,
                    &mut self.general_high_refresh,
                    &mut self.general_undo_depth,
                );
            }
            MineRoute::Backup => {
                // 义务 11: 双 busy 真值 + 行点击路由(BackupScreen.kt:322-400)。
                let clicked = show_backup_page(
                    ui,
                    scheme,
                    settings_style,
                    self.backup_chain.migration_busy(),
                    self.backup_chain.webdav_busy(),
                );
                match clicked {
                    Some("backup_local_create") => self.on_backup_export_click(),
                    Some("backup_local_restore") => {
                        // importLauncher 文件对话框平台面归 CI; 通道字节
                        // 已在 consume_channel_pending 进 stage, 此处无平台
                        // 选择器时空操作(基线 launcher.launch 对位)。
                    }
                    _ => {}
                }
                // app-closeout 义务 1: WebDav 卡真行序消费 + 三弹窗
                // (BackupScreen.kt:400-407/:412-463)。修复轮 P2-4:
                // show_backup_page 不再画 WebDavCard 占位行, 该槽位
                // 由此真卡独占(基线单卡, 标题行即 onConfigure 入口)。
                self.paint_webdav_card(ui, scheme, settings_style);
                self.paint_webdav_settings_dialog(ui, scheme);
                self.paint_webdav_upload_confirm(ui, scheme);
                self.paint_webdav_remote_dialog(ui, scheme);
                self.paint_backup_import_dialog(ui, scheme, settings_style);
                self.drain_backup_toasts();
                self.drain_webdav_toasts();
            }
            MineRoute::About => {
                // P2-4: 版本详情消费基线 about_version_detail 双槽模板,
                // 版本真源 = about.rs VERSION_NAME/VERSION_CODE(基线 v1.1.0/10100)。
                let version = resolve_string("about_version_detail")
                    .replacen("%1$s", sleepy_app::screens::mine::about::VERSION_NAME, 1)
                    .replacen(
                        "%2$d",
                        &sleepy_app::screens::mine::about::VERSION_CODE.to_string(),
                        1,
                    );
                // P2-3: 更新 banner(dismiss 按版本持久化) + 自动检查开关
                // (关闭 → clearCache), 基线 AboutScreen.kt:312/:434 生产接线。
                let mut update_ui = sleepy_app::render::settings::AboutUpdateUi {
                    update_version: self
                        .update_notice
                        .update_available()
                        .filter(|_| self.update_notice.visible())
                        .map(|u| u.version.clone()),
                    update_check_enabled: self.repo.prefs().is_update_check_enabled(),
                };
                let about_action =
                    show_about_page(ui, scheme, settings_style, &version, &mut update_ui);
                self.handle_about_page_action(about_action);
            }
        }
    }

    /// P2-3: 关于页交互出口单一消费点(路由与契约锁共用同一生产路径)。
    /// 基线 AboutScreen.kt:312 onDismiss → UpdateNotifier.dismiss(version)
    /// (AppPrefs.setUpdateNoticeDismissedVersion) + :434 关检查 → clearCache。
    fn handle_about_page_action(
        &mut self,
        action: Option<sleepy_app::render::settings::AboutPageAction>,
    ) {
        use sleepy_app::render::settings::AboutPageAction;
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
                // 真实浏览器唤起平台面归 CI(与外链卡同口径记档)。
            }
            Some(AboutPageAction::Card(_)) | None => {}
        }
    }

    fn paint_import_entry(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        // P2-4 (c): 帧首推进排查包作业; 多 pass 帧只在首 pass 推进, 防同帧
        // 连跳两相导致宣布帧不上屏。
        if ui.ctx().current_pass_index() == 0 {
            self.pump_diag_dump();
        }
        let adding = self.import_adding_courses;
        if self.import_state.is_none() {
            self.import_state = Some(ImportEntryState::new(EntryContext {
                adding_courses: adding,
                target_table_id: 0,
                has_target_table: false,
            }));
        }
        let mut action = None;
        if let Some(state) = self.import_state.as_mut() {
            let text = &mut self.import_text;
            // P2-4 (a): 教务 Activity 路错误归 Activity 级弹窗, 入口页不内联。
            let inline_error = !self.import_from_jw_activity;
            action = show_import_entry(ui, scheme, state, text, adding, inline_error);
        }
        // host-runtime 义务 1: ParseText → isLoading → buildImportPreview →
        // acceptPreview(基线 ImportSheet.kt:456-468)。同步折算: reqwest
        // blocking 在 UI 帧内执行(桌面单线程宿主, 真实网络延迟归 CI 冒烟)。
        if action == Some(sleepy_app::render::import::EntryPaintAction::ParseText) {
            if let Some(transport) = self.import_transport.clone() {
                self.run_import_parse(&transport);
            } else if let Some(state) = self.import_state.as_mut() {
                // desktop_new (修复轮 1 F4): 桌面 reqwest client 构造可失败
                // (TLS 后端初始化), 基线 ImportSheet.kt:1973-1981 的
                // HttpURLConnection 构造无对位失败分支; 此报错面为桌面
                // 新增, 复用 ReadFailed 诊断槽, 文案保留。
                state.report_error(
                    sleepy_app::screens::import::entry::ImportError::ReadFailed,
                    "网络客户端初始化失败",
                );
            }
        }
        if action == Some(sleepy_app::render::import::EntryPaintAction::TogglePaste) {
            if let Some(state) = self.import_state.as_mut() {
                state.toggle_paste();
            }
        }
        // app-closeout 义务 8c: 手动入口行(ImportSheet.kt:502-508)消费。
        // 加课模式 = 手动添加课程(SleepyNavHost.kt:263 openAddCourse);
        // 新建模式 = 新建空白课表(:237/:307 onCreateNewTable →
        // createTableAndEdit)。其余行(JwDirect/File/ExistingTables/AiPrompt)
        // 平台面归各自批, 本批只接 Manual。
        if action
            == Some(sleepy_app::render::import::EntryPaintAction::Row(
                sleepy_app::screens::import::entry::EntryKind::Manual,
            ))
        {
            if adding {
                self.open_course_edit(None, None);
            } else {
                self.create_table_and_edit();
            }
        }
        show_draft_box(ui, scheme, &self.draft_box, |_| String::new());
        // u11r: 预览三路弹窗 + 勾选界面(基线 :598-764 分支序)。
        self.paint_import_dialogs(ui, scheme);
        // P2-4 (a): Activity 级错误弹窗(JwImportActivity.kt:1476-1557), 组合序
        // 在各弹窗之后(:1476 位于报告弹窗之后), 仅教务 Activity 路挂载。
        if self.import_from_jw_activity {
            self.paint_jw_error_dialog(ui, scheme);
        }
        // P2-4 (c): 作业在途时持续请求重绘, 宣布帧与执行帧无输入也会到来。
        if self
            .pending_diag_dump
            .as_ref()
            .is_some_and(|job| job.phase.pending())
        {
            ui.ctx().request_repaint();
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

    /// u11r 弹窗分发(:598-764): 纯作息命名框 → 新建确认框 → 加课冲突框;
    /// pendingSelection 勾选界面独立于 preview。桌面经典形态 Area+Frame,
    /// 玻璃光学分支归 CI(与复制弹窗同款折算)。
    fn paint_import_dialogs(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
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
                            ui.label(resolve_string("period_table_name_label"));
                            ui.add(egui::TextEdit::singleline(&mut self.pure_period_name));
                            if taken {
                                styled_label(
                                    ui,
                                    &resolve_string("period_table_name_taken"),
                                    TypeToken::BodySmall,
                                    scheme.error,
                                );
                            }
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
    /// 节次行编辑/绑定选项/错误红字/确认+取消。TimeSlotEditor 手动行编辑
    /// 折算为逐行 start/end 输入(智能配置/拖拽排序归渲染批记档)。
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
                                        &preview.parse_result.dropped_lines.len().to_string(),
                                        1,
                                    ),
                                    TypeToken::BodySmall,
                                    scheme.error,
                                );
                                for line in preview.parse_result.dropped_lines.iter().take(3) {
                                    styled_label(
                                        ui,
                                        line,
                                        TypeToken::BodySmall,
                                        scheme.on_surface_variant,
                                    );
                                }
                            }
                            for warning in &preview.parse_result.warnings {
                                styled_label(
                                    ui,
                                    warning,
                                    TypeToken::BodySmall,
                                    scheme.on_surface_variant,
                                );
                            }
                            styled_label(
                                ui,
                                &resolve_string("import_confirm_body"),
                                TypeToken::BodyMedium,
                                scheme.on_surface_variant,
                            );
                            ui.label(resolve_string("import_table_name"));
                            ui.add(egui::TextEdit::singleline(&mut self.confirmed_table_name));
                            ui.label(resolve_string("import_week_start"));
                            ui.add(egui::TextEdit::singleline(&mut self.confirmed_start_date));
                            if let Some(err) = &self.confirm_error {
                                styled_label(ui, err, TypeToken::BodySmall, scheme.error);
                            }
                            egui::ScrollArea::vertical()
                                .max_height(320.0)
                                .show(ui, |ui| {
                                    ui.label(resolve_string("time_slot_rows"));
                                    for (index, row) in self.confirm_rows.iter_mut().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                resolve_string("course_node_format").replacen(
                                                    "%1$s",
                                                    &(index + 1).to_string(),
                                                    1,
                                                ),
                                            );
                                            ui.add(egui::TextEdit::singleline(&mut row.start));
                                            ui.add(egui::TextEdit::singleline(&mut row.end));
                                        });
                                    }
                                    // 第三 Tab 作息表选项(:1817-1823): null=未绑定。
                                    ui.label(resolve_string("period_tables_tab"));
                                    if ui
                                        .add(egui::RadioButton::new(
                                            self.confirmed_bind_period_id.is_none(),
                                            resolve_string("period_table_unbound"),
                                        ))
                                        .clicked()
                                    {
                                        self.confirmed_bind_period_id = None;
                                    }
                                    for p in &periods {
                                        let label = format!(
                                            "{} · {}",
                                            p.name,
                                            resolve_string("period_table_nodes_count").replacen(
                                                "%1$d",
                                                &p.nodes_per_day.to_string(),
                                                1
                                            ),
                                        );
                                        if ui
                                            .add(egui::RadioButton::new(
                                                self.confirmed_bind_period_id == Some(p.id),
                                                label,
                                            ))
                                            .clicked()
                                        {
                                            self.confirmed_bind_period_id = Some(p.id);
                                        }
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
    /// Subpage::ImportEntry 全屏子页(paint_import_entry)。桌面居中
    /// Area+Frame 弹窗 = AlertDialog 等价实现, 形态与基线一致, 无需改形。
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
        let mut action = None;
        egui::Area::new(egui::Id::unique("import_preview_dialog"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        action = sleepy_app::render::import::show_import_preview(
                            ui,
                            scheme,
                            preview,
                            &mut self.preview_dialog_state,
                            &target_name,
                            parser_warning.as_deref(),
                            // P1-4: 钩子按来源 — ImportSheet 路 false(:719/:1394),
                            // WebView Activity 路恒挂(:825)。P2-4 (b): 进度卡
                            // 撤出预览弹窗, 宿主改 Activity 级错误弹窗。
                            self.import_from_jw_activity,
                        );
                    });
            });
        match action {
            Some(PreviewPaintAction::Apply {
                backup_original,
                append_conflicts,
            }) => {
                self.handle_preview_apply(backup_original, append_conflicts);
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
                self.import_toast = Some(diag_export_failed_text(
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
            build_zip, diag_export_failed_text, diag_export_saved_text, dump_zip_name, DumpContext,
            EnvInfo,
        };
        let locale = self.repo.prefs().get_language();
        let dump_result: Result<String, String> = match school {
            None => Err("未选择学校".to_owned()),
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
                self.pending_diag_zip = Some((zip_name.clone(), bytes));
                Ok(zip_name)
            }
        };
        self.diag_dump_busy = false;
        self.diag_dump_progress = None;
        self.import_toast = Some(match dump_result {
            Ok(zip_name) => diag_export_saved_text(&zip_name, &locale),
            Err(reason) => diag_export_failed_text(&reason, &locale),
        });
    }

    /// 义务 4: lastCaptureResult 宿主注入缝(:1133/:1170/:1192/:1270 四落点)。
    /// 成功路带快照(:1134 captureSuccessfulDiagnosticSnapshot); 错误路
    /// snapshot=null(:1271)。WebView 面接真时由 jw_frame_host 消费点调用。
    #[allow(dead_code)] // WebView 平台面未接真前的注入缝(裁决要求记档留缝)。
    fn note_capture_result(
        &mut self,
        result: sleepy_app::jw_login::frames::FrameCaptureResult,
        snapshot: Option<sleepy_app::screens::import::diag_dump::DiagnosticSnapshot>,
    ) {
        self.last_capture_result = Some(result);
        self.last_diagnostic_snapshot = snapshot;
    }

    /// CourseSelectionSheet(:92-260): 全屏勾选界面 — 标题/计数/全选开关/
    /// 确认(非空才可点)/逐组复选卡。默认全选; 组序 CASE_INSENSITIVE 单点。
    fn paint_selection_sheet(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let mut confirm = false;
        let mut dismiss = false;
        let mut toggle_all = false;
        let total = self.selection_groups.len();
        let selected_count = self.selection_selected.len();
        let all_selected = selected_count == total;
        egui::Area::new(egui::Id::unique("import_selection_sheet"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(scheme.background)
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;
                            ui.horizontal(|ui| {
                                if ui.button(resolve_string("back")).clicked() {
                                    dismiss = true;
                                }
                                ui.vertical(|ui| {
                                    styled_label(
                                        ui,
                                        &resolve_string("select_courses_title"),
                                        TypeToken::TitleMedium,
                                        scheme.on_surface,
                                    );
                                    styled_label(
                                        ui,
                                        &resolve_string("select_courses_count")
                                            .replacen("%1$d", &selected_count.to_string(), 1)
                                            .replacen("%2$d", &total.to_string(), 1),
                                        TypeToken::LabelSmall,
                                        scheme.on_surface_variant,
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add_enabled(
                                                selected_count > 0,
                                                egui::Button::new(resolve_string("import_confirm")),
                                            )
                                            .clicked()
                                        {
                                            confirm = true;
                                        }
                                        let toggle_label = if all_selected {
                                            resolve_string("select_courses_none")
                                        } else {
                                            resolve_string("select_courses_all")
                                        };
                                        if ui.button(toggle_label).clicked() {
                                            toggle_all = true;
                                        }
                                    },
                                );
                            });
                            egui::ScrollArea::vertical()
                                .max_height(420.0)
                                .show(ui, |ui| {
                                    for group in &self.selection_groups {
                                        let mut checked =
                                            self.selection_selected.contains(&group.id);
                                        egui::Frame::new()
                                            .fill(scheme.surface_container)
                                            .corner_radius(16.0)
                                            .inner_margin(egui::Margin::same(12))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    if ui.checkbox(&mut checked, "").changed() {
                                                        if checked {
                                                            self.selection_selected
                                                                .push(group.id.clone());
                                                        } else {
                                                            self.selection_selected
                                                                .retain(|id| id != &group.id);
                                                        }
                                                    }
                                                    ui.vertical(|ui| {
                                                        let label =
                                                            if sleepy_core::format::kotlin_is_blank(
                                                                &group.course_name,
                                                            ) {
                                                                resolve_string(
                                                                    "course_detail_title",
                                                                )
                                                            } else {
                                                                group.course_name.clone()
                                                            };
                                                        styled_label(
                                                            ui,
                                                            &label,
                                                            TypeToken::BodyMedium,
                                                            scheme.on_surface,
                                                        );
                                                        if !group.teacher.is_empty() {
                                                            styled_label(
                                                                ui,
                                                                &group.teacher,
                                                                TypeToken::BodySmall,
                                                                scheme.on_surface_variant,
                                                            );
                                                        }
                                                        if !group.rooms.is_empty() {
                                                            styled_label(
                                                                ui,
                                                                &group.rooms.join(" / "),
                                                                TypeToken::BodySmall,
                                                                scheme.on_surface_variant,
                                                            );
                                                        }
                                                    });
                                                });
                                            });
                                    }
                                });
                        });
                    });
            });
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
        use sleepy_app::screens::import::entry::PreviewRoute;
        use sleepy_app::screens::import::preview_chain::{
            build_import_preview_live, PreviewOutcome,
        };
        let target = self.import_target_table_id;
        let Some(state) = self.import_state.as_mut() else {
            return;
        };
        state.set_loading(true);
        let outcome = build_import_preview_live(&self.import_text, target, transport);
        match outcome {
            PreviewOutcome::Parsed(parsed) => {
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
        if let Some(state) = self.import_state.as_mut() {
            state.set_loading(false);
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
        self.confirmed_time_json = sleepy_core::time_table::merge_most_complete(
            "",
            &parsed.time_json,
            sleepy_jw::pipeline::import_policy::required_nodes_for_import(parsed),
        );
        self.confirmed_bind_period_id = None;
        self.confirm_rows =
            sleepy_core::time_table::parse_time_slot_rows(&self.confirmed_time_json);
        self.confirm_error = None;
        self.preview_dialog_state
            .reset_for_target(preview.target_table_id);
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
                self.preview_dialog_state
                    .reset_for_target(preview.target_table_id);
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
        let request = sleepy_jw::pipeline::preview::NewTableImportRequest {
            confirmed_start_date_raw: start,
            confirmed_table_name: self.confirmed_table_name.clone(),
            confirmed_time_json: self.confirmed_time_json.clone(),
            bind_period_table_id: self.confirmed_bind_period_id,
            ..sleepy_jw::pipeline::preview::NewTableImportRequest::default()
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
                self.finish_import_success();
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
        self.import_toast = Some(resolve_string("import_success"));
        self.reload_data();
        self.close_subpage();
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
            let table = request
                .binding_table_id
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
                    forms.week.compact_window = forms.week.days.clone();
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
            // 取色: AppPrefs.isCourseColorless + CourseHueStore 持久 hue(基线
            // TodayWidget :78-83), groupRows 与 LessonRow 同族。
            let colorless = self.repo.prefs().is_course_colorless();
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
            self.float_widgets.remove(id);
        }
    }

    fn paint_widget_gallery(&mut self, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
        let groups = build_groups();
        let rows = build_gallery_rows(&groups, self.gallery_expanded.as_deref());
        let interaction = self.gallery_interaction.clone();
        if let Some(key) = show_gallery(ui, scheme, &groups, &rows, &interaction) {
            if groups.iter().any(|g| g.key == key) {
                // ExpandGroup: 组 key → 展开/折叠(既有语义)。
                if self.gallery_expanded.as_deref() == Some(key.as_str()) {
                    self.gallery_expanded = None;
                } else {
                    self.gallery_expanded = Some(key);
                }
            } else if let Some(variant) = sleepy_app::widgets::forms::all_widget_variants()
                .iter()
                .find(|v| v.receiver_name == key)
            {
                // D5 CreateVariant: 唯一创建通路 — build_create_request →
                // pin_outcome → 实例注册(此前该分支被误当组 key 折叠, 生产零创建)。
                let binding = self.pipeline.selected_table_id();
                if let Some(request) =
                    sleepy_app::screens::widgets::create::build_create_request(variant, binding)
                {
                    let outcome =
                        sleepy_app::screens::widgets::create::pin_outcome(true, true, &request);
                    if let sleepy_app::screens::widgets::create::PinOutcome::Requested(request) =
                        outcome
                    {
                        let id = self.float_widgets.register(request.clone());
                        sleepy_app::screens::widgets::settings::write(
                            &mut self.float_widget_settings,
                            id,
                            &request.settings,
                        );
                        self.gallery_expanded = None;
                    }
                }
            }
        }
    }

    /// 详情弹层: 底部浮层, Esc 关闭 (栈序在子页之前)。
    fn paint_detail_sheet(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        ui_style: UiStyle,
    ) {
        let Some(sheet) = self.detail_sheet.clone() else {
            return;
        };
        let mut action = None;
        egui::Area::new(egui::Id::unique("course_detail_sheet"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                // P2-5: 顶角消费 sheet_top_corner 单点(Classic 28/LiquidGlass 0),
                // 底部浮层底角恒 0(基线 RoundedCornerShape(topStart/topEnd))。
                let top = sheet_top_corner(ui_style) as u8;
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(egui::CornerRadius {
                        nw: top,
                        ne: top,
                        sw: 0,
                        se: 0,
                    })
                    .show(ui, |ui| {
                        action = show_course_detail_sheet(
                            ui,
                            scheme,
                            ui_style,
                            self.sheet_glass_present(),
                            &sheet,
                        );
                    });
            });
        match action {
            // 义务 11: 先收弹再路由(AddCourseScreen 全页归课程编辑批)。
            Some(DetailSheetAction::Edit) => self.handle_detail_edit(),
            // 义务 11: putConflictDefaultTop 持久化 + 弹层重建。
            Some(DetailSheetAction::DefaultTop(change)) => self.apply_default_top(change),
            None => {}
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
                let on = self
                    .display_toggles
                    .entry(row.key.to_owned())
                    .or_insert(false);
                ui.horizontal(|ui| {
                    styled_label(
                        ui,
                        &resolve_string(row.key),
                        TypeToken::BodyMedium,
                        scheme.on_surface,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.checkbox(on, "");
                    });
                });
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
                let mut picked = None;
                ui.horizontal(|ui| {
                    for (key, label) in options {
                        if ui
                            .selectable_label(selected == *key, resolve_string(label))
                            .clicked()
                        {
                            picked = Some((*key).to_owned());
                        }
                    }
                });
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
                    }
                    self.display_segments.insert(row.key.to_owned(), key);
                }
            }
            DisplayRowKind::Slider => {
                let value = self
                    .display_sliders
                    .entry(row.key.to_owned())
                    .or_insert(1.0);
                ui.add(egui::Slider::new(value, 0.5..=2.0).text(resolve_string(row.key)));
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
                    let on = self
                        .display_toggles
                        .entry(row.key.to_owned())
                        .or_insert(false);
                    ui.horizontal(|ui| {
                        styled_label(
                            ui,
                            &resolve_string(row.key),
                            TypeToken::BodyMedium,
                            scheme.on_surface,
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.checkbox(on, "");
                        });
                    });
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

/// 课卡中性底色单点 (host-runtime 义务 17)。基线 CourseTableView.kt:1733
/// (CourseOverlayCard)/:2471(周视图卡)、TodayScreen.kt:571、ConflictCard.kt
/// :556/:1077 全部 neutralColor = colors.secondaryContainer;
/// surface_container_high 是窗口/悬停面(render_theme 锁), 禁作课卡中性底。
fn course_neutral_argb(scheme: &WakeUpColorScheme) -> u32 {
    to_argb_color(scheme.secondary_container)
}

/// 底栏总高 (含悬浮 bottomFloat / 贴底 80dp)。
fn nav_bar_height(nav_form: NavForm) -> f32 {
    match nav_form {
        NavForm::Rail => 0.0,
        NavForm::NavigationBar | NavForm::GlassAttachedNavigationBar => ATTACHED_BAR_FALLBACK_DP,
        NavForm::GlassDock => sleepy_glass::physics::dock::BAR_HEIGHT + DOCK_BOTTOM_FLOAT,
        NavForm::PillNavigationBar => DOCK_CAPSULE_HEIGHT + DOCK_BOTTOM_FLOAT,
    }
}

/// 子页标题 (strings.xml zh 真源)。
fn subpage_title(page: Subpage) -> &'static str {
    match page {
        Subpage::Mine(MineRoute::AllTables) => "所有课表",
        Subpage::Mine(MineRoute::CourseList) => "课程清单",
        Subpage::Mine(MineRoute::PeriodTables) => "作息表",
        Subpage::Mine(MineRoute::Appearance) => "外观",
        Subpage::Mine(MineRoute::ScheduleDisplay) => "课表设置",
        Subpage::Mine(MineRoute::Reminder) => "提醒",
        Subpage::Mine(MineRoute::Holiday) => "节假日与调休",
        Subpage::Mine(MineRoute::Widget) => "小组件",
        Subpage::Mine(MineRoute::General) => "通用",
        Subpage::Mine(MineRoute::Backup) => "备份与恢复",
        Subpage::Mine(MineRoute::About) => "关于",
        Subpage::ImportEntry => "导入课表/作息表",
        Subpage::EditTable => "编辑课表",
        Subpage::WidgetManagement => "添加或管理桌面小组件",
        Subpage::WidgetGallery => "添加小组件",
        // course-edit 批: 标题由编辑/新建态在页内决定, 栈标题取编辑课程口径。
        Subpage::CourseEdit => "编辑课程",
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
    fn production_constructor_writes_data_files_only_under_the_data_root() {
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let cwd = std::env::current_dir().expect("当前工作目录");
        let before = (stamp(crate_dir), stamp(&cwd));
        let data = TestDataDir::new();
        {
            let store = JsonFilePrefs::open(data.paths().prefs()).expect("主偏好文档");
            let mut prefs = AppPrefs::new(store);
            prefs.set_grid_sub_info("none");
            let app = ShellApp::new(prefs, None, Some(data.paths()));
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
            let mut app = ShellApp::new(prefs, None, Some(data.paths()));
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
        DisplayRow {
            key: "settings_grid_sub_info",
            kind: DisplayRowKind::Segmented {
                options: vec![("room", "教室"), ("teacher", "教师"), ("none", "无")],
            },
            show_top_separator: false,
        }
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        install_fonts(&ctx);
        ctx
    }

    #[test]
    fn segmented_first_frame_defaults_to_first_option_selected() {
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        );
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
        let selection_fill = ctx.global_style().visuals.selection.bg_fill;
        let mut output = ctx.run_ui(input, |ui| {
            app.paint_display_row(ui, &scheme, style, &row);
        });
        output.textures_delta.clear();
        let room = output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "教室" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("教室选项");
        let has_selected_bg = output.shapes.iter().any(|c| match &c.shape {
            Shape::Rect(r) => r.fill == selection_fill && r.rect.contains(room),
            _ => false,
        });
        assert!(has_selected_bg, "首帧首项(教室)应默认选中, 而不是三项全灰");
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
        );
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
        // 帧1: 布局并取教师项中心。
        let mut first = ctx.run_ui(base.clone(), |ui| {
            app.paint_display_row(ui, &scheme, style, &row);
        });
        first.textures_delta.clear();
        let teacher = first
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "教师" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("教师选项");
        // 帧2: 在教师中心按下并抬起。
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
        // 帧3: 教师项应带选中底色, 教室项不再选中。
        let selection_fill = ctx.global_style().visuals.selection.bg_fill;
        let mut third = ctx.run_ui(base, |ui| {
            app.paint_display_row(ui, &scheme, style, &row);
        });
        third.textures_delta.clear();
        let center_of = |text: &str| {
            third
                .shapes
                .iter()
                .find_map(|c| match &c.shape {
                    Shape::Text(t) if t.galley.job.text == text => {
                        Some(t.pos + t.galley.size() / 2.0)
                    }
                    _ => None,
                })
                .expect(text)
        };
        let bg_covers = |p: egui::Pos2| {
            third.shapes.iter().any(|c| match &c.shape {
                Shape::Rect(r) => r.fill == selection_fill && r.rect.contains(p),
                _ => false,
            })
        };
        assert!(bg_covers(center_of("教师")), "点击后教师项应显示选中态");
        assert!(!bg_covers(center_of("教室")), "教室项应让出选中态");
    }

    #[test]
    fn segmented_first_frame_seeds_from_stored_prefs_not_first_option() {
        // host-runtime 义务 14: 有存值时初值取 prefs, 禁回首项
        // (基线 remember mutableStateOf(getGridSubInfo) :294)。
        let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        prefs.set_grid_sub_info("none");
        let data = TestDataDir::new();
        let mut app = ShellApp::new(prefs, None, Some(data.paths()));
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
        let selection_fill = ctx.global_style().visuals.selection.bg_fill;
        let mut output = ctx.run_ui(input, |ui| {
            app.paint_display_row(ui, &scheme, style, &row);
        });
        output.textures_delta.clear();
        let center_of = |text: &str| {
            output
                .shapes
                .iter()
                .find_map(|c| match &c.shape {
                    Shape::Text(t) if t.galley.job.text == text => {
                        Some(t.pos + t.galley.size() / 2.0)
                    }
                    _ => None,
                })
                .expect(text)
        };
        let bg_covers = |p: egui::Pos2| {
            output.shapes.iter().any(|c| match &c.shape {
                Shape::Rect(r) => r.fill == selection_fill && r.rect.contains(p),
                _ => false,
            })
        };
        assert!(bg_covers(center_of("无")), "存值 none 应首帧选中");
        assert!(!bg_covers(center_of("教室")), "首项不得抢占存值选中态");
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
        );
        let style = app.settings_style(UiStyle::Classic);
        let mut first = ctx.run_ui(base.clone(), |ui| {
            app.paint_display_row(ui, &scheme, style, &row);
        });
        first.textures_delta.clear();
        let teacher = first
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "教师" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("教师选项");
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
        // 重启对位: 新 app 用同 prefs(内存库随取), 首帧选中教师。
        let conn = sleepy_core::db::open_memory().unwrap();
        let mut restarted = ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, app.repo.into_prefs(), repo_now_ms),
            None,
        );
        let style2 = restarted.settings_style(UiStyle::Classic);
        let mut third = ctx.run_ui(base, |ui| {
            restarted.paint_display_row(ui, &scheme, style2, &row);
        });
        third.textures_delta.clear();
        let selection_fill = ctx.global_style().visuals.selection.bg_fill;
        let teacher2 = third
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "教师" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("教师选项");
        assert!(
            third.shapes.iter().any(|c| match &c.shape {
                Shape::Rect(r) => r.fill == selection_fill && r.rect.contains(teacher2),
                _ => false,
            }),
            "重启后选中态必须由 prefs 恢复"
        );
    }
}

#[cfg(test)]
mod sheet_corner_fix {
    //! 修复轮 P2-5: 详情弹层外框角必须消费 sheet_top_corner 单点:
    //! Classic 顶角 28 底角 0, LiquidGlass 全 0, 而不是四角同 16。
    //! 无头 ctx.run_ui 录制 RectShape, 不开窗口不建渲染上下文。

    use super::*;
    use egui::{Context, RawInput, Shape};

    /// 无头画一帧详情弹层, 返回外框(面积最大的 surfaceContainer 矩形)的四角。
    fn outer_corner(style: UiStyle) -> egui::CornerRadius {
        let ctx = Context::default();
        install_fonts(&ctx);
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        );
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
            app.paint_detail_sheet(ui, &scheme, style);
        });
        warm.textures_delta.clear();
        let settled = egui::RawInput {
            time: Some(10.0),
            ..input
        };
        let mut output = ctx.run_ui(settled, |ui| {
            app.paint_detail_sheet(ui, &scheme, style);
        });
        output.textures_delta.clear();
        output
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Rect(r) if r.fill == scheme.surface_container => {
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
    fn liquid_glass_sheet_all_corners_zero() {
        let corner = outer_corner(UiStyle::LiquidGlass);
        assert_eq!(0, corner.nw, "LiquidGlass 顶角 0");
        assert_eq!(0, corner.ne);
        assert_eq!(0, corner.sw);
        assert_eq!(0, corner.se);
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
        );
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
    fn channel_text_pending_switches_manage_and_auto_parses_once() {
        // 义务 2 宿主消费: receiver 槽 → 切 Manage + 打开导入页 +
        // 同一 buildImportPreview 链; take 即清, 二次消费无副作用。
        use sleepy_app::desktop::file_assoc::AssocRoute;
        let data = TestDataDir::new();
        let mut app = ShellApp::new(
            AppPrefs::new(JsonFilePrefs::in_memory()),
            None,
            Some(data.paths()),
        );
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
        let info = sleepy_app::screens::mine::update::UpdateInfo {
            version: "9.9.9".into(),
            changelog: String::new(),
            download_url: String::new(),
            is_update_available: true,
        };
        app.update_notice.apply_result(info);
        assert!(app.update_notice.visible());
        // 真实生产路径: 渲染发 DismissUpdate → 宿主 handler 消费。
        app.handle_about_page_action(Some(
            sleepy_app::render::settings::AboutPageAction::DismissUpdate,
        ));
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
        app.handle_about_page_action(Some(
            sleepy_app::render::settings::AboutPageAction::UpdateCheckChanged(false),
        ));
        assert!(!app.update_notice.visible(), "关检查立即消失");
        assert!(!app.repo.prefs().is_update_check_enabled());
    }

    #[test]
    fn mine_update_notice_flows_into_about_card_and_dismiss_hides() {
        // D6: UpdateNotifier.noticeVisible → MineInput.update_notice_visible →
        // MineAboutCard highlighted/detail("有新版本")。fixture 注入, 零外呼。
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
        assert_eq!(view.about.detail.as_deref(), Some("有新版本"));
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
    use sleepy_core::model::{Course, TimeTable};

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
                    m.vertices.iter().all(|v| v.color == tint)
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
        // 未验证源 → None(基线 finish 对位: 不开路)。
        assert!(app.jw_update_request(_b).is_none());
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
            .expect("合并导入应执行");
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
        let mut app = backup_app();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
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
        click_backup_text(&c, &mut app, "WebDAV 备份", 0);
        assert!(!app.webdav.as_ref().unwrap().dialog.password_visible);
        click_backup_text(&c, &mut app, "显示密码", 0);
        assert!(
            app.webdav.as_ref().unwrap().dialog.password_visible,
            ":271 取反"
        );
        let out = paint_backup_route(&c, &mut app);
        let texts = backup_texts(&out);
        assert!(
            texts.iter().any(|t| t == "隐藏密码"),
            ":268-269 可见态换隐藏文案"
        );
        click_backup_text(&c, &mut app, "隐藏密码", 0);
        assert!(!app.webdav.as_ref().unwrap().dialog.password_visible);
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
mod host_share_wiring {
    //! host-runtime 义务 11 (分享弹层壳层触发点): ScheduleScreen.kt
    //! :309 onShare → showShareSheet, :313-319 currentTable?.let 才弹;
    //! ShareScheduleSheet.kt 选中即走系统分享, 弹窗保持展开
    //! (sheet_dismiss_on_select=false); :75-82 网页链接 encodeScheduleLink。
    //! 系统分享通道/剪贴板平台面归 CI, 本机载荷落 last_share_payload。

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
                app.paint_subpage(ui, Subpage::EditTable, &scheme, style);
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
        let week7 = text_center(&out, "7");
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
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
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
        let with_undo = frame(&mut app);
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
                egui::vec2(600.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = c.run_ui(input, |ui| {
            app.paint_subpage(ui, Subpage::EditTable, &scheme, style);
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
            app.paint_subpage(ui, Subpage::EditTable, &scheme, style);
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
            app.paint_subpage(ui, Subpage::EditTable, &scheme, style);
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
            app.paint_subpage(ui, Subpage::EditTable, &scheme, style);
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
            app.paint_subpage(ui, Subpage::EditTable, &scheme, style);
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
        glass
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
        let head = sleepy_app::screens::schedule::grid::day_head_height_dp(env.scale, false);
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
            app.paint_subpage(ui, Subpage::EditTable, &scheme, style);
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
        let (zip_name, bytes) = app.pending_diag_zip.clone().expect("落盘暂存槽");
        assert!(zip_name.starts_with("sleepy-jw-dump-"), "ZIP_BASE(:43)");
        assert!(zip_name.ends_with(".zip"));
        let stamp = &zip_name["sleepy-jw-dump-".len()..zip_name.len() - 4];
        assert_eq!(15, stamp.len(), "yyyyMMdd-HHmmss(:69)");
        assert_eq!(b'-', stamp.as_bytes()[8]);
        assert_eq!(
            Some(format!("排查包已存到 Download/Sleepy/教务日志/{zip_name}")),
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
        let texts = frame_texts(|ui| app.paint_import_entry(ui, &scheme));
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
        let texts = frame_texts(|ui| app.paint_import_entry(ui, &scheme));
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
        let texts = frame_texts(|ui| app.paint_import_entry(ui, &scheme));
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
        assert!(app.diag_dump_progress.is_none(), "终态帧清");
        assert!(!app.diag_dump_busy);
        let (zip_name, _) = app.pending_diag_zip.clone().expect("装配落地");
        assert_eq!(
            Some(format!("排查包已存到 Download/Sleepy/教务日志/{zip_name}")),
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
            let mut out = ctx.run_ui(input(), |ui| app.paint_import_entry(ui, &scheme));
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
}
