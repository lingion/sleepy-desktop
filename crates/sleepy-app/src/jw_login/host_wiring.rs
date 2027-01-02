//! M-071 批次 3 — jw_login 目录下的宿主登录接线壳 `LoginHost`(断点 C)。
//!
//! 归集登录网页窗口句柄(wry `WebView`/`WebContext`)、事件队列(`shell.rs`
//! 的 `LoginShellEvent` sink)、命令通道(`LoginShellCommand`)、会话对象
//! (`host::jw_fetch_session::JwFetchSession`, 批次 C 产物)到一个结构里,
//! 对外只暴露三个驱动入口(`open`/`pump`/`close`)与一个结果查询
//! (`result`)。`main.rs` 只新增 `Option<LoginHost<...>>` 一个字段, 每帧
//! 调用一次 `pump`, 在已有教务登录入口处调用 `open`——入口本身的接线
//! (选校页 → 本结构) 留给后续批次(断点 A/B 尚未落地), `open` 先以公开
//! 方法形式存在, 本批不新增任何调用点。
//!
//! 测试策略: `open`(真实窗口创建)与 `shell.rs::open_login_webview` 同样
//! "测试禁调用"(本机 GUI 固件 panic, 真机/CI desktop-2 矩阵冒烟); 其余全部
//! 编排(事件分流 → 会话 → 断点 D 胶水 → 结果落位 → 关闭收口)经
//! `new_without_window` + 假事件 + 假时钟单测, 不依赖任何真实 WebView。
//!
//! 各结束分支对位安卓 `JwImportActivity`:
//! - 成功(`WiseduOutcome::Captured` 经批次 4 `capture_bridge` 判定+解析
//!   均通过且课程非空): 对位 :1152 `parseHtml` 成功 → 产物挂 `Parsed`, 落库
//!   尾段(断点 E) 未接线, 调用方从 `result()` 读取即可, 本结构不再往下走。
//! - 抓取失败(`WiseduOutcome::Error`, 含超时/页面错误/`ok=false`)、抓取成功
//!   但协议判定/解析失败(批次 4 `CaptureBridgeError`)、解析成功但课程数为零
//!   (对位 :1150 `courses.isEmpty()` 分支): 三者统一对位安卓 :291-295
//!   `catch` 分支与 :1150-1163 空学期分支——`errorMsg` 赋值、`stage` 不跳转,
//!   登录网页与会话原样保留, 用户关闭错误提示后按钮恢复可点、能再次发起
//!   抓取(jw-login-retry 批次订正: 此前 `main.rs` 一拿到终态就 `into_result`
//!   整体丢弃 `host`, 销毁了登录窗, 与安卓"停在原地重试"不符——现由调用方
//!   经 `LoginHost::take_retryable_error` 只取走错误文案并把内部结果重置回
//!   `Pending`, `webview`/`session` 全须保留)。落 `FetchError`/`ParseError`/
//!   `EmptyCourses` 三个终态变体供该方法识别, 变体本身仍不关闭窗口。
//! - 用户关闭登录窗口(对位 `requestExit`/用户划走 Activity): `close()`
//!   在会话仍 `Pending` 时落 `Closed`; 若此刻已经拿到终态结果(`Parsed`/
//!   `FetchError`/`ParseError`), 保留不覆盖——用户在看到结果后关闭窗口
//!   不应丢弃刚产出的数据, 这是安卓侧不存在的桌面特有收尾, 但不产生
//!   "比安卓多的行为": 安卓侧结果产出后由状态机驱动的后续 UI 本来就不再
//!   依赖 Activity 是否关闭。

use std::collections::VecDeque;
use std::sync::atomic::AtomicU32;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
use super::capture_bridge::bridge_capture;

#[cfg(test)]
#[path = "capture_feedback_tests.rs"]
mod capture_feedback_tests;

#[cfg(test)]
#[path = "thu_semester_host_tests.rs"]
mod thu_semester_host_tests;

#[cfg(test)]
#[path = "diagnostic_lifecycle_tests.rs"]
mod diagnostic_lifecycle_tests;

use wry::raw_window_handle::HasWindowHandle;
use wry::{WebContext, WebView};

use super::thu_semester::{ThuCaptureError, ThuCaptureGuard, ThuPageIdentity};
use crate::host::jw_capture_dispatch;
use crate::host::jw_fetch_runtime::JwFetchRuntime;
use crate::host::jw_fetch_session::{JwFetchSession, JwFetchSessionAction};
use crate::host::jw_frame_host::{route_capture_result, FrameHostOutcome, JwFrameHost};
use crate::host::jw_wisedu::WiseduCapture;
use crate::jw_login::capture_bridge::{resolve_protocol_type, CaptureBridgeError, ParsedCapture};
use crate::jw_login::capture_feedback::{parse_capture, CaptureDelivery};
use crate::jw_login::frames::FrameCaptureResult;
use crate::jw_login::outcome::retryable_error_message;
use crate::jw_login::parsers_wiring::RegistryFrameParsers;
use crate::jw_login::runtime::{NavigationUrlState, ViewportTimer};
use crate::jw_login::shell::{
    drain_login_shell_commands, open_login_webview, rebuild_login_webview, request_frame_capture,
    LoginCaptureState, LoginShellCommand, LoginShellConfig, LoginShellEvent, SepProtocolState,
};
use crate::render::sg_interaction_dialog::{
    show_sg_interaction_dialog, SgDialogAction, SgDialogEditState,
};
use crate::render::strings::{resolve_string, resolve_string_locale};
use sleepy_jw::catalog::School;
use sleepy_jw::parsers::sg_bridge;
use sleepy_jw::parsers::sg_bridge::interaction::{InteractionRequest, Kind as SgInteractionKind};

struct ThuCaptureJob {
    guard: ThuCaptureGuard,
    capture: WiseduCapture,
    calendar: Option<Receiver<Result<String, ThuCaptureError>>>,
    payload: Option<String>,
    capture_generation: u32,
    window_generation: u32,
    deadline_ms: i64,
}

/// sg_bridge::manifest 的缓存键(对位安卓 `context.applicationInfo.dataDir
/// ?: "app"`): 桌面内嵌资源不随用户数据目录变化, 用固定字符串即可, 仅
/// 影响 `manifest_cache` 的键身份, 不影响内嵌内容本身。
pub(crate) const SG_ASSET_DATA_DIR: &str = "desktop";

/// fix/jw-login-webview 纯函数: egui 点坐标矩形(随当前 `pixels_per_point`
/// 缩放)换算成 wry 子窗口要用的物理像素 `Rect`。宽或高换算后不足 1 物理
/// 像素时返回 `None`, 调用方据此跳过这次下发, 不传负数或零尺寸的 bounds
/// 给 `set_bounds`(wry 0.58.2 对零/负尺寸的行为未定义)。
pub fn egui_rect_to_webview_bounds(rect: egui::Rect, pixels_per_point: f32) -> Option<wry::Rect> {
    let width_px = rect.width().max(0.0) * pixels_per_point;
    let height_px = rect.height().max(0.0) * pixels_per_point;
    if width_px < 1.0 || height_px < 1.0 {
        return None;
    }
    let x_px = rect.min.x * pixels_per_point;
    let y_px = rect.min.y * pixels_per_point;
    Some(wry::Rect {
        position: wry::dpi::PhysicalPosition::new(x_px as i32, y_px as i32).into(),
        size: wry::dpi::PhysicalSize::new(width_px as u32, height_px as u32).into(),
    })
}

/// 生产时钟: 系统时间毫秒 (测试一律传假时钟, 本函数只服务 `open` 生产路径)。
pub fn system_now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 结果查询槽位 (对位安卓 `onHtmlCaptured` 之后"已取得结果"这一步——断点
/// E 落库尾段未接线前, 调用方从这里读结果, 回复里写明差哪一环)。
#[derive(Clone, PartialEq)]
pub enum LoginHostResult {
    /// 会话仍在进行 (未登录完成/未超时/未关闭)。
    Pending,
    /// 抓取 + 协议判定 + 解析均成功 (断点 D 落地产物)。
    Parsed(Box<ParsedCapture>),
    /// 抓取失败 (超时/页面错误/桥回传 `ok=false`, 对位安卓 :291-295 `catch`
    /// 的抓取子因)。
    FetchError(String),
    /// 抓取成功但协议判定或解析失败 (同上 `catch` 分支, 解析子因)。
    ParseError(CaptureBridgeError),
    /// 通用空课后备；实际抓取由 capture_feedback 返回本地化的细分提示。
    EmptyCourses,
    /// 上海交大医学院(shsmu)按日期排课、尚无可确认开学日期的抓取(对位
    /// 安卓 :1288 `isDatedCapture` 为真分支的弹框前置): 调用方(main.rs)
    /// 收到后应弹 `jw_shsmu_start_date` 对话, 确认后把绑定产物经
    /// `bridge_capture` 走同一条成功路径, 本结构不自行弹框(断点
    /// C/D 不碰任何 GUI)。
    NeedsStartDate {
        capture: Box<WiseduCapture>,
        current_url: String,
    },
    /// 用户关闭登录窗口 (断点 F 用户返回对位), 且会话尚未产出任何终态结果。
    Closed,
}

impl std::fmt::Debug for LoginHostResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Pending => "LoginHostResult::Pending",
            Self::Parsed(_) => "LoginHostResult::Parsed",
            Self::FetchError(_) => "LoginHostResult::FetchError",
            Self::ParseError(_) => "LoginHostResult::ParseError",
            Self::EmptyCourses => "LoginHostResult::EmptyCourses",
            Self::NeedsStartDate { .. } => "LoginHostResult::NeedsStartDate",
            Self::Closed => "LoginHostResult::Closed",
        })
    }
}

/// fix/jw-login-webview 纯函数: 离开登录页(用户返回/切到别的底部页面/
/// 子页栈里不再有 `JwWebViewLogin`)收尾时, 判定这次已经拿到的
/// `LoginHostResult` 是否仍要经 `consume_jw_login_result` 往下走——
/// 只有解析成功(`Parsed`)需要放行, 继续走既有落库预览流程;
/// `Closed`/`FetchError`/`ParseError`/`EmptyCourses`/`Pending` 均已对位
/// "用户已经主动离开, 不必再额外导航"(`consume_jw_login_result` 对
/// `Closed` 分支本会退回选校页, 但那是给"用户点击登录窗内返回"这条
/// 未来才接线的入口用的, 不该在"切到别的页面"这种已经发生过页面切换
/// 的收尾路径上再叠加一次)。
pub fn should_consume_result_on_leaving_page(result: &LoginHostResult) -> bool {
    matches!(result, LoginHostResult::Parsed(_))
}

/// jw_login 宿主登录接线壳。`F` = `JwFetchSession` 时钟, 生产固定传
/// `system_now_millis`(函数指针, 使 `LoginHost<fn() -> i64>` 可作为
/// `main.rs` 字段的具体类型), 测试传假时钟闭包。
pub struct LoginHost<F: Fn() -> i64 + Clone> {
    diagnostic_session_id: String,
    live_diagnostics: super::live_diagnostics::LiveDiagnostics,
    passive_network: super::diag_network::PassiveNetwork,
    page_load: super::page_load::PageLoadState,
    web_area_points: Option<egui::Rect>,
    native_downloads: super::cookies::NativeDownloadQueue,
    native_download_capture: VecDeque<super::cookies::NativeDownloadCapture>,
    download_stages: VecDeque<&'static str>,
    pending_downloads: usize,
    capture_record: Option<FrameCaptureResult>,
    capture_parse_rx: Option<Receiver<CaptureDelivery>>,
    thu_capture: Option<ThuCaptureJob>,
    ucas_transport: Arc<dyn super::sep_protocol::SepTransport + Send + Sync>,
    events: Arc<Mutex<Vec<LoginShellEvent>>>,
    commands_tx: Sender<LoginShellCommand>,
    commands_rx: Receiver<LoginShellCommand>,
    navigation: Arc<Mutex<NavigationUrlState>>,
    generation: Arc<AtomicU32>,
    /// `cancelCapture` 取消脚本的发射口 (同一命令通道); jw-login-toolbar
    /// 批起在 `toggle_desktop_ua` 的重建转移函数(`toggle_desktop_ua_and_
    /// rebuild`)里真正调用到(该函数自己的第一步就是 `cancel_capture`)。
    capture: LoginCaptureState,
    /// jw-login-toolbar 批新增: `open()` 时收到的壳配置快照, 供
    /// `toggle_desktop_ua` 重建网页时复用(`desktop_ua`/`recreate_key`
    /// 翻转、`url`/`declared_type` 原样保留)。无真实窗口(测试/未打开)
    /// 时为 `None`。
    config: Option<LoginShellConfig>,
    /// jw-login-toolbar 批新增: `open()` 时收到的 SEP cookie jar, 随
    /// `toggle_desktop_ua` 重建一并复用(UCAS SEP 协议改写只认这一把,
    /// 重建换新实例会丢失其内部已缓存的 cookie)。无真实窗口时为 `None`。
    sep_jar: Option<Arc<Mutex<dyn crate::jw_login::cookies::CookieJar + Send>>>,
    /// jw-login-toolbar 批新增: `open()` 时收到的 viewport 定时器, 随
    /// `toggle_desktop_ua` 重建一并复用(`ThreadViewportTimer` 本身无状态,
    /// 复用只是避免重复构造, 不影响正确性)。无真实窗口时为 `None`。
    timer: Option<Arc<dyn ViewportTimer + Send + Sync>>,
    session: JwFetchSession<F>,
    /// jw-login-retry 批次续作任务 1/2 新增: 帧抓取(T7 DFS)自己的时钟副本
    /// (与 `session` 内部 `JwFetchRuntime` 同一把, 仅供本结构判定
    /// `frame_host` 的到期重试, 不改变 `session` 既有时间语义)。
    now: F,
    /// 整帧抓取(T7)进行中的一轮状态机, `None` = 未发起/已收口。`is_capturing`
    /// 据此与 Script 分支的 `budget().capture_id()` 共同判定"进行中"——
    /// jw-capture-behavior 批已对齐安卓按钮 `enabled = webViewRef != null`
    /// (:848): 按钮不再因这个查询结果置灰, 这里只保留查询面本身(绘制层/
    /// 其他诊断仍可能读它), `request_capture` 顶部原有的并发重入早退闸
    /// 已按本批移除, 再次点击一律真实发起新一代(旧一代经本结构既有的
    /// 代次/budget 失效机制自然失效, 见下方 `request_capture` 文档)。
    frame_host: Option<JwFrameHost<F>>,
    /// 当前/最近一次整帧抓取的代次号, 每次全新发起("导入此页"点击)递增,
    /// 组内重试沿用同一代次。`LoginShellEvent::FrameSnapshot` 携带发起时
    /// 的代次, 与本字段不符即判定为迟到的旧代回调, 原样丢弃。
    frame_generation: u32,
    /// 整帧抓取发起时的声明协议型与界面语言, `tick()` 到期重发脚本/
    /// `handle_frame_snapshot` 产出错误文案时取用。
    frame_declared_type: Option<String>,
    /// 当前界面语言 (`request_capture` 发起整帧抓取时的入参快照, 供
    /// `JwFrameHost` 的 WRONG_PAGE/THU/UCAS 覆盖文案与 `finalize_frame_
    /// delivery` 的零课程兜底文案一致使用, 不跟随 `pump` 期间的语言切换
    /// 重新取值——与基线同一帧内文案不中途变语言的语义一致)。
    locale: String,
    webview: Option<WebView>,
    context: Option<WebContext>,
    result: LoginHostResult,
    /// 功能错误#4: 当前 `context` 是否已经挂过 `sleepy-sep` 自定义协议。
    /// 这个标志在两个平台上的含义不同, 消费它的 `should_register_sep_
    /// protocol` 另按 `cfg!(target_os = "linux")` 传入的
    /// `protocol_shared_with_context` 区分对待:
    ///
    /// - Linux WebKitGTK 的协议注册按 `WebContext` 生效, 同一个 `context`
    ///   第二次调用 `with_asynchronous_custom_protocol` 会返回
    ///   `DuplicateCustomProtocol`(wry 0.58.2 webkitgtk/web_context.rs:
    ///   130-134、lib.rs:1152-1157)——这个 `context` 已经挂过协议后,
    ///   必须跳过重复注册, 本字段为 `true` 时就对应这一跳过判断。
    /// - Windows WebView2 的协议表挂在每个网页窗口自身上, 不经过
    ///   `WebContext`(webview2/mod.rs:531-536、1055、1082)。`toggle_
    ///   desktop_ua` 重建出的新窗口是全新的注册面, 即使本字段已是
    ///   `true`(上一个窗口注册过), 仍必须重新调用 `attach_sep_protocol`
    ///   ——`protocol_shared_with_context = false` 使 `should_register_
    ///   sep_protocol` 忽略本字段, 每次都重新注册。
    ///
    /// `open()` 之前恒为 `false`, 一旦真的挂过一次就是 `true`, 随
    /// `context` 一起存续——`toggle_desktop_ua` 重建复用同一个
    /// `context`, 不会把它重置回 `false`(两个平台都不重置, 区别只在
    /// 这个值被不被用来跳过)。
    sep_protocol_registered: bool,
    /// 功能错误#4: 已注册的 `sleepy-sep` 协议处理器现读的"当前标识"
    /// (当前生效的 User-Agent), 不是注册时捕获的固定值。UA 会随
    /// `toggle_desktop_ua` 变化, `open_login_webview` 每次重建(不论
    /// 这次要不要重新调用 `attach_sep_protocol`)都会把最新值写进这个
    /// 共享单元格——Linux 上协议处理器可能跨好几次重建都不重新注册,
    /// 全靠这个单元格才能跟上最新 UA; Windows 上虽然每次重建都重新
    /// 注册、新闭包本可以直接捕获当时的 UA, 但同样经共享单元格现读,
    /// 两个平台的 `attach_sep_protocol` 调用点不必按平台分叉两套取值
    /// 写法。
    sep_current_identifier: Arc<Mutex<Option<String>>>,
    /// jw-sg-asset 第 3 步: 跨帧持有的弹窗编辑态(输入框文本/选中项/
    /// 错误文案), 键身份按当前待答请求的 `id` 换新(`paint_sg_interaction_
    /// dialog` 内部据 `active_request_id` 判定, 本字段只存值不存键)。
    sg_dialog_state: Option<SgDialogEditState>,
    sg_dialog_request: Option<(String, i64)>,
    /// jw-sg-asset 第 4 步: 当前学校的候选适配器清单(`open`/`new_without_
    /// window` 时算一次, 内嵌资源编译期固定, 不随帧变化, 候选判断与
    /// 弹窗渲染都读这份缓存而非每次重新解析 manifest)。
    sg_adapter_candidates: Vec<sg_bridge::SchoolEntry>,
    /// 对位 `sgAdapterDialog`(:172): 选择框当前是否应显示。
    sg_adapter_dialog_open: bool,
    /// 选择框跨帧编辑态(与 `sg_dialog_state` 分离持有, 两个弹窗互斥
    /// 显示但键身份与生命周期彼此独立, 不共用一个字段)。
    sg_adapter_dialog_state: Option<SgDialogEditState>,
    /// 对位 `chooseSgAdapter` 回调里的 `wv.loadUrl(choice.importUrl)`:
    /// 确认选择后产生的导航请求。测试环境无真实 `WebView` 时只落在这个
    /// 字段供断言; 生产环境 `open` 之后每帧一并消费并真正调用
    /// `WebView::load_url`。
    pending_sg_navigation: Option<String>,
    /// sgDocumentUsed(:662-666): 页面是否已经注入过一次拾光脚本。
    /// PageStarted 到来时清零, 不在确认选择导航后另外手动清零。
    sg_document_used: bool,
    /// wv.reload()(:664): 同一页面重复点导入时的重新加载请求, 测试
    /// 环境无真实 WebView 时只落在这个字段供断言。
    pending_sg_reload: bool,
    /// 安卓 SnackbarHost 的顺序队列；每条提示由 take_notice 取走一次。
    notices: VecDeque<String>,
    /// 审查条目 3: 对位安卓 `editingUrl`(:869-871
    /// `onNavigationUrlChanged = { url -> if (!editingUrl && !url.
    /// isNullOrBlank()) currentUrl = url }`)——地址栏正在编辑草稿时,
    /// 导航回调不得用页面实际跳转地址覆盖 `JwFetchRuntime::current_url`
    /// (草稿本身由调用方 `main.rs` 的 `jw_login_url_draft` 单独持有,
    /// 本字段只是编辑态开关的只读镜像, 供 `pump` 内部判定用)。由
    /// `set_editing_url` 在调用方(工具条"编辑"/"提交"/"返回"三个动作)
    /// 切换编辑态的同一时刻同步写入, `open`/`new_without_window` 之前
    /// 恒为 `false`。
    editing_url: bool,
    /// fix/jw-login-webview: 最近一次成功下发给 `set_bounds` 的物理像素
    /// 矩形, 与下一次换算结果相同时跳过重复调用(wry 后端每次 `set_bounds`
    /// 都触发一次真实平台调用, 同值不重复下发避免无谓抖动)。`None` =
    /// 尚未成功下发过任何区域。
    web_bounds: Option<wry::Rect>,
    /// fix/jw-login-webview: 原生网页当前的真实可见状态缓存, 与统一
    /// 显隐判定(`sync_webview_visibility`)结果相同时跳过重复
    /// `set_visible` 调用。建窗时 `with_visible(false)`, 故初始为
    /// `false`, 与之保持一致。
    webview_visible: bool,
    /// 测试专用记录槽: 每次真正(非去重跳过)要下发的 `set_bounds`
    /// 矩形依次追加在这里, 供测试断言"相同区域不重复下发", 不影响生产
    /// 行为(仅 `cfg(test)` 编译)。
    #[cfg(test)]
    dispatched_bounds: Vec<wry::Rect>,
    /// 测试专用记录槽: 每次真正(非去重跳过)要下发的 `set_visible` 目标
    /// 可见状态依次追加在这里, 供测试断言四种遮挡条件各自隐藏/恢复,
    /// 不影响生产行为。
    #[cfg(test)]
    dispatched_visible: Vec<bool>,
}

impl<F: Fn() -> i64 + Clone> LoginHost<F> {
    /// 装配会话对象 + 事件/命令通道 + capture 状态, 不创建任何真实窗口。
    /// 测试与 `open` 共用本构造, `open` 在此基础上再接真实 WebView。
    pub fn new_without_window(school: School, now: F) -> Self {
        let events = Arc::new(Mutex::new(Vec::new()));
        let (commands_tx, commands_rx) = channel();
        let sg_adapter_candidates = if school.ty.as_deref() == Some("sg_asset") {
            let read_asset = |path: &str| {
                sg_bridge::embedded_assets::read_embedded_asset(path).map(str::to_owned)
            };
            sg_bridge::entries(SG_ASSET_DATA_DIR, &school.name, &read_asset)
        } else {
            Vec::new()
        };
        let decision = sg_bridge::decide_sg_adapter(&sg_adapter_candidates, &school.url);
        let mut runtime = JwFetchRuntime::new(now.clone(), school);
        runtime.set_sg_adapter_choice(decision.selected);
        Self {
            diagnostic_session_id: format!(
                "{}-{}",
                chrono::Local::now().format("%Y%m%d-%H%M%S"),
                uuid::Uuid::new_v4()
            ),
            live_diagnostics: super::live_diagnostics::LiveDiagnostics::default(),
            passive_network: super::diag_network::PassiveNetwork::default(),
            page_load: super::page_load::PageLoadState::default(),
            web_area_points: None,
            native_downloads: super::cookies::NativeDownloadQueue::default(),
            native_download_capture: VecDeque::new(),
            download_stages: VecDeque::new(),
            pending_downloads: 0,
            capture_record: None,
            capture_parse_rx: None,
            thu_capture: None,
            ucas_transport: Arc::new(super::ucas_details::ReqwestUcasDetailTransport),
            events,
            capture: LoginCaptureState::new(commands_tx.clone()),
            commands_tx,
            commands_rx,
            navigation: Arc::new(Mutex::new(NavigationUrlState::new(""))),
            generation: Arc::new(AtomicU32::new(0)),
            session: JwFetchSession::new(runtime),
            now,
            frame_host: None,
            frame_generation: 0,
            frame_declared_type: None,
            locale: "zh-CN".to_string(),
            webview: None,
            context: None,
            result: LoginHostResult::Pending,
            sep_protocol_registered: false,
            sep_current_identifier: Arc::new(Mutex::new(None)),
            config: None,
            sep_jar: None,
            timer: None,
            sg_dialog_state: None,
            sg_dialog_request: None,
            sg_adapter_dialog_open: decision.open_dialog,
            sg_adapter_candidates,
            sg_adapter_dialog_state: None,
            pending_sg_navigation: None,
            sg_document_used: false,
            pending_sg_reload: false,
            notices: VecDeque::new(),
            editing_url: false,
            web_bounds: None,
            webview_visible: false,
            #[cfg(test)]
            dispatched_bounds: Vec::new(),
            #[cfg(test)]
            dispatched_visible: Vec::new(),
        }
    }

    /// 断点 C 落地的生产入口: 装配(同 `new_without_window`)之后立即创建
    /// 真实登录网页窗口 (`shell::open_login_webview`)。**测试禁调用**
    /// (本机 GUI 固件 panic, 与 `open_login_webview` 自身同一限制)。
    pub fn open<W: HasWindowHandle>(
        parent: &W,
        mut context: WebContext,
        config: LoginShellConfig,
        school: School,
        now: F,
        timer: Arc<dyn ViewportTimer + Send + Sync>,
        sep_jar: Arc<Mutex<dyn crate::jw_login::cookies::CookieJar + Send>>,
    ) -> wry::Result<Self> {
        let mut host = Self::new_without_window(school, now);
        let webview = open_login_webview(
            parent,
            &mut context,
            &config,
            host.events.clone(),
            host.commands_tx.clone(),
            timer.clone(),
            sep_jar.clone(),
            host.navigation.clone(),
            host.generation.clone(),
            SepProtocolState {
                registered: &mut host.sep_protocol_registered,
                current_identifier: host.sep_current_identifier.clone(),
            },
        )?;
        host.context = Some(context);
        host.webview = Some(webview);
        // jw-login-toolbar 批: 留一份配置/cookie jar/定时器快照, 供
        // `toggle_desktop_ua` 重建时复用, 不重新构造新实例。
        host.config = Some(config);
        host.sep_jar = Some(sep_jar);
        host.timer = Some(timer);
        Ok(host)
    }

    /// 切换电脑版/手机版网页(对位安卓 :559-563 `onToggleUa`——按钮点击后
    /// `cancelCapture()` + `desktopUa = !desktopUa` + `uaSwitchReload++`
    /// 触发销毁重建, UA 只在创建期生效): 复用既有转移函数
    /// `runtime::toggle_desktop_ua_and_rebuild`(内部先 `cancel_capture`,
    /// 再翻转 `desktop_ua`/`recreate_key`, 用调用方传入的闭包在同一个
    /// `WebContext` 上重建), 重建前先 `flush_before_rebuild` 冲刷旧代
    /// 积压命令(义务 10, 对位 `rebuild_login_webview` 自身的前置步骤)、
    /// `prepare_rebuild_url` 写回当前导航地址(:1079 `loadUrl(lastUrl)`,
    /// 不回退入口页)。保留当前地址与登录态是因为重建复用同一个
    /// `WebContext`(cookie 全局共享, wry 语义)且写回了 `lastUrl`。
    ///
    /// 重建后把 `web_bounds`/`webview_visible` 缓存清空——新 `WebView`
    /// 句柄视为"尚未下发过任何区域/可见状态", 调用方下一帧的
    /// `set_web_area`/`sync_webview_visibility` 会对新句柄重新下发一次
    /// (不会被"相同区域不重复下发"的去重误判成跳过)。
    ///
    /// 没有真实窗口时(测试环境、`open` 失败后留在 `Pending`/错误态,
    /// 或登录窗已经 `close()`)直接返回 `Ok(())`, 不做任何事——此时
    /// `config`/`context`/`webview`/`sep_jar`/`timer` 理应同为 `None`
    /// (`open()`/`close()` 成对维护这五者的在场性), 任一缺失都按"当前
    /// 不具备重建条件"处理, 不 panic。
    ///
    /// 审查条目 7: 对位安卓 :559-563 `onToggleUa`——`cancelCapture()`
    /// 恒在最前面调用, 不等重建结果。原先本方法完全没有调用取消, 导致
    /// 脚本抓取后点切换、旧结果在点击后/新页面开始前排队时, `main.rs`
    /// 仍先重建再消费事件, 实际抓取编号(`host/jw_fetch_runtime.rs` 的
    /// `JwFetchBudget`)未取消, 旧结果仍能通过校验。经统一的
    /// `cancel_capture` 同时清空整帧抓取的 `frame_host` 并自增
    /// `frame_generation`, 按窗口代次过滤旧事件(审查条目 8 的同一防线)。
    /// 取消动作与是否存在真实窗口无关, 故放在五元组解构之前——与安卓
    /// 按钮点击时序一致(按钮本身 `enabled = webViewRef != null`, 无
    /// 真实窗口时这条分支本就不会被触发, 这里提前执行不改变无窗口场景
    /// 下的后续 `Ok(())` 早退行为)。
    pub fn toggle_desktop_ua<W: HasWindowHandle>(&mut self, parent: &W) -> wry::Result<()> {
        self.cancel_capture();
        let (Some(mut config), Some(mut context), Some(old_webview), Some(sep_jar), Some(timer)) = (
            self.config.take(),
            self.context.take(),
            self.webview.take(),
            self.sep_jar.clone(),
            self.timer.clone(),
        ) else {
            return Ok(());
        };
        let rebuilt = rebuild_login_webview(
            parent,
            &mut context,
            &mut config,
            &mut self.capture,
            self.events.clone(),
            self.commands_tx.clone(),
            &self.commands_rx,
            timer.clone(),
            sep_jar.clone(),
            self.navigation.clone(),
            self.generation.clone(),
            &old_webview,
            SepProtocolState {
                registered: &mut self.sep_protocol_registered,
                current_identifier: self.sep_current_identifier.clone(),
            },
        );
        // 功能错误#5 抽出的纯决策(`resolve_toggle_ua_outcome`): 只有
        // 重建成功才该丢弃旧窗口, 失败时旧 WebView 与 `context` 都必须
        // 原样放回——抽成纯函数是为了不用真实窗口也能把两条分支各写
        // 一条穷举测试, 不止靠读代码判断。
        let (restored_webview, context, rebuilt) =
            resolve_toggle_ua_outcome(old_webview, context, rebuilt);
        match rebuilt {
            Ok(rebuilt) => {
                self.webview = Some(rebuilt.webview);
                self.context = Some(context);
                self.config = Some(config);
                self.sep_jar = Some(sep_jar);
                self.timer = Some(timer);
                self.web_bounds = None;
                self.webview_visible = false;
                Ok(())
            }
            Err(err) => {
                // 重建失败: `restored_webview` 是 `Some(old_webview)`,
                // 连同 `context`/`config`/`sep_jar`/`timer` 一起原样
                // 放回——登录页仍然可用(保留原网页/上下文/配置), 用户
                // 可以再点刷新或再次切换重试, 不会像修复前那样丢失
                // `context` 导致下一次切换因为取不全这五者而静默
                // `return Ok(())`、实际什么都没做却回报成功。调用方
                // (main.rs)仍按既有的 `jw_login_open_error` 槽位把这次
                // 失败呈现给用户。
                self.webview = restored_webview;
                self.context = Some(context);
                self.config = Some(config);
                self.sep_jar = Some(sep_jar);
                self.timer = Some(timer);
                Err(err)
            }
        }
    }

    /// 每帧调用一次: 取事件交给会话层(`JwFetchSession::on_shell_event`),
    /// 推进计时(`tick`), 把待注入脚本经命令通道回灌(真实 WebView 场景经
    /// `drain_login_shell_commands` 消化), 会话产出终态动作时落
    /// `result` 并停止继续消费(会话层自身在终态后 `tick`/`on_shell_event`
    /// 天然不再产出脚本, 见 `JwFetchSession` 文档)。jw-login-retry 批次
    /// 续作任务 1/2: 同一帧内额外消费 `FrameSnapshot` 事件(`handle_frame_
    /// snapshot`, 按代次去重)并推进整帧抓取的 1500ms 到期重试
    /// (`tick_frame_retry`, 对位基线 `wv.postDelayed`)——两者只在
    /// `frame_host` 在场时才做事, 与 Script 分支互不干扰。
    pub fn pump(&mut self) {
        self.pump_native_downloads();
        let navigating = self.events.lock().is_ok_and(|events| {
            events
                .iter()
                .any(|event| matches!(event, LoginShellEvent::PageStarted(_)))
        });
        if navigating {
            self.cancel_diagnostics();
            if self.thu_capture.is_some() {
                self.fail_thu_capture(ThuCaptureError::PageChanged);
                self.start_terminal_diagnostics();
            }
        }
        let was_pending = self.live_diagnostics.is_pending();
        self.live_diagnostics.tick((self.now)());
        if was_pending && !self.live_diagnostics.is_pending() {
            if let Some(webview) = self.webview.as_ref() {
                let _ = webview.evaluate_script(super::live_diagnostics::CANCEL_REPLAY_JS);
            }
        }
        // 终态暂缓交付期间仍要消费诊断回调，避免主循环提前销毁 WebView。
        let mut diagnostic_events = Vec::new();
        if let Ok(mut events) = self.events.lock() {
            let mut keep = Vec::new();
            for event in events.drain(..) {
                match event {
                    LoginShellEvent::DiagnosticSnapshot(token, raw) => {
                        diagnostic_events.push(LoginShellEvent::DiagnosticSnapshot(token, raw))
                    }
                    LoginShellEvent::DiagnosticReplay(replay) => {
                        diagnostic_events.push(LoginShellEvent::DiagnosticReplay(replay))
                    }
                    other => keep.push(other),
                }
            }
            *events = keep;
        }
        for event in diagnostic_events {
            match event {
                LoginShellEvent::DiagnosticSnapshot(token, raw) => {
                    self.live_diagnostics.accept(token, &raw);
                }
                LoginShellEvent::DiagnosticReplay(replay)
                    if replay.session == self.diagnostic_session_id =>
                {
                    self.live_diagnostics.accept_replay(
                        replay.token,
                        &replay.network,
                        &replay.resources,
                    );
                }
                _ => {}
            }
        }
        if !matches!(self.result, LoginHostResult::Pending) {
            return;
        }
        self.pump_capture_parse();
        self.start_terminal_diagnostics();
        if !matches!(self.result, LoginHostResult::Pending) {
            return;
        }
        let drained: Vec<LoginShellEvent> = {
            let mut sink = self.events.lock().unwrap();
            sink.drain(..).collect()
        };
        let mut scripts = Vec::new();
        for event in &drained {
            match event {
                LoginShellEvent::PageStarted(url) => self.page_load.started(url),
                LoginShellEvent::UrlChanged(url) => self.page_load.navigated(url),
                LoginShellEvent::PageFinished(url) => self.page_load.finished(url),
                _ => {}
            }
            if let LoginShellEvent::PassiveNetwork(network) = event {
                self.passive_network.accept(network.clone());
            }
            if let LoginShellEvent::DownloadStarted(url, _) = event {
                self.start_native_download(url);
            }
            if let LoginShellEvent::NativeDownloadReady(plan) = event {
                self.enqueue_native_download(plan.clone());
            }
            if let LoginShellEvent::UrlChanged(url) | LoginShellEvent::PageFinished(url) = event {
                if let Ok(mut nav) = self.navigation.lock() {
                    nav.on_page_finished(Some(url.as_str()));
                }
                // 审查条目 3: 对位安卓 :869-871 `onNavigationUrlChanged =
                // { url -> if (!editingUrl && !url.isNullOrBlank())
                // currentUrl = url }`——`current_url()` 原先只在构造时
                // 用学校入口初始化一次, 导航事件只更新了上面那份
                // `navigation`(仅供 `prepare_rebuild_url` 重建时回填
                // 地址用), 从未跟着实际跳转更新, 导致编辑草稿回填、
                // 按地址选脚本(`request_capture` 里的
                // `jw_capture_dispatch::dispatch_capture`)都一直用学校
                // 入口地址而不是真实当前页。编辑中的草稿不受影响
                // (`editing_url` 为真时跳过, 草稿本身在 `main.rs` 的
                // `jw_login_url_draft` 单独持有, 不经这个字段)。
                if !self.editing_url && !url.is_empty() {
                    self.session.runtime_mut().set_current_url(url);
                }
            }
            if let LoginShellEvent::PageStarted(url) = event {
                self.handle_page_started();
                self.passive_network.record_navigation(url);
            }
            if let LoginShellEvent::FrameSnapshot(raw, generation) = event {
                self.handle_frame_snapshot(raw, *generation);
                if !matches!(self.result, LoginHostResult::Pending) {
                    // 已在本轮内收口(Deliver/Error), 其余待处理事件仍按
                    // 既有语义继续过(与 Script 分支终态后行为一致), 但
                    // 不必再喂 frame_host。
                    continue;
                }
            }
            if let LoginShellEvent::ThuVerification(raw, capture, window) = event {
                self.handle_thu_verification(raw, *capture, *window);
            }
            let effect = self.session.on_shell_event(event);
            scripts.extend(effect.scripts);
            self.apply_action(effect.action);
        }
        let tick_effect = self.session.tick();
        scripts.extend(tick_effect.scripts);
        self.apply_action(tick_effect.action);
        if matches!(self.result, LoginHostResult::Pending) {
            self.tick_frame_retry();
        }
        for js in &scripts {
            let _ = self
                .commands_tx
                .send(LoginShellCommand::EvaluateScript(js.clone()));
        }
        if let Some(webview) = &self.webview {
            let _ = drain_login_shell_commands(&self.commands_rx, webview);
        }
        self.pump_thu_capture();
        self.start_terminal_diagnostics();
    }

    fn start_terminal_diagnostics(&mut self) {
        if !matches!(
            self.result,
            LoginHostResult::Pending | LoginHostResult::Closed
        ) && !self.live_diagnostics.has_snapshot()
        {
            if let Some(record) = self.capture_record.clone() {
                self.request_diagnostic_snapshot(record);
            }
        }
    }

    pub fn request_diagnostic_snapshot(&mut self, record: FrameCaptureResult) {
        self.start_diagnostic_snapshot(record, false);
    }

    pub fn request_diagnostic_export(&mut self, record: FrameCaptureResult) {
        self.start_diagnostic_snapshot(record, true);
    }

    fn start_diagnostic_snapshot(&mut self, record: FrameCaptureResult, replay: bool) {
        let Some(webview) = self.webview.as_ref() else {
            return;
        };
        let mut snapshot =
            crate::screens::import::diag_dump::DiagnosticSnapshot::from_result(record);
        snapshot.cookies_full = webview
            .cookies_for_url(&self.capture_url())
            .ok()
            .map(|cookies| {
                cookies
                    .iter()
                    .map(|cookie| format!("{}={}", cookie.name(), cookie.value()))
                    .collect::<Vec<_>>()
                    .join("; ")
            });
        let _ = webview.evaluate_script(super::live_diagnostics::CANCEL_REPLAY_JS);
        let token = if replay {
            self.live_diagnostics.begin_export(snapshot, (self.now)())
        } else {
            self.live_diagnostics.begin(snapshot, (self.now)())
        };
        if replay {
            let js = super::live_diagnostics::replay_script(&self.diagnostic_session_id, token);
            let _ = webview.evaluate_script(&js);
        }
        let events = self.events.clone();
        let _ = webview.evaluate_script_with_callback(
            super::live_diagnostics::DOM_SNAPSHOT_JS,
            move |raw| {
                if let Ok(mut sink) = events.lock() {
                    sink.push(LoginShellEvent::DiagnosticSnapshot(token, raw));
                }
            },
        );
    }

    fn cancel_diagnostics(&mut self) {
        self.live_diagnostics.cancel();
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.evaluate_script(super::live_diagnostics::CANCEL_REPLAY_JS);
        }
    }

    pub fn diagnostic_pending(&self) -> bool {
        self.live_diagnostics.is_pending()
    }

    /// 原生下载工作线程和 JS 回调不能直接唤醒 egui，等待期间继续驱动帧泵。
    pub fn needs_pump(&self) -> bool {
        self.diagnostic_pending() || self.is_capturing() || self.pending_downloads > 0
    }

    pub fn take_diagnostic_snapshot(
        &mut self,
    ) -> Option<crate::screens::import::diag_dump::DiagnosticSnapshot> {
        self.live_diagnostics.take_ready()
    }

    pub fn page_loading_rect(&self) -> Option<egui::Rect> {
        if !self.page_load.is_loading() {
            return None;
        }
        let area = self.web_area_points?;
        Some(egui::Rect::from_min_max(
            egui::pos2(area.left(), area.top() - 3.0),
            egui::pos2(area.right(), area.top()),
        ))
    }

    pub fn diagnostic_session_id(&self) -> &str {
        &self.diagnostic_session_id
    }

    fn start_native_download(&mut self, url: &str) {
        self.pending_downloads = self.pending_downloads.saturating_add(1);
        self.download_stages.push_back("download started");
        let plan = self.native_download_plan(url);
        if let Some(webview) = self.webview.as_ref() {
            let events = self.events.clone();
            let callback_plan = plan.clone();
            // wry 下载回调没有 UA 参数，读取同一 WebView 的实际 UA，保留内核默认标识。
            if webview
                .evaluate_script_with_callback("navigator.userAgent", move |raw| {
                    if let Ok(mut sink) = events.lock() {
                        sink.push(LoginShellEvent::NativeDownloadReady(
                            download_plan_with_user_agent(callback_plan.clone(), &raw),
                        ));
                    }
                })
                .is_ok()
            {
                return;
            }
        }
        self.enqueue_native_download(plan);
    }

    fn enqueue_native_download(&mut self, plan: super::cookies::DownloadFetchPlan) {
        if self.native_downloads.enqueue(plan.clone()).is_err() {
            self.native_download_capture
                .push_back(super::cookies::NativeDownloadCapture {
                    url: plan.url,
                    user_agent: plan.user_agent.unwrap_or_default(),
                    content_disposition: String::new(),
                    mime: String::new(),
                    content_length: -1,
                    body: Err("Download queue unavailable".into()),
                });
            self.download_stages.push_back("download failed");
        }
    }

    fn native_download_plan(&self, url: &str) -> super::cookies::DownloadFetchPlan {
        let url = super::sep_protocol::sep_url_to_https(url).unwrap_or_else(|| url.to_string());
        let jar = Arc::new(reqwest::cookie::Jar::default());
        if let Some(cookies) = self
            .webview
            .as_ref()
            .and_then(|webview| webview.cookies_for_url(&url).ok())
        {
            // cookies_for_url 的域、路径、Secure 过滤与 CookieManager.getCookie 对位。
            super::cookie_bridge::seed_jar(&jar, &url, &cookies);
        }
        let jar = super::cookie_bridge::ReqwestCookieJar::new(jar);
        let desktop = self.config.as_ref().is_some_and(|config| config.desktop_ua);
        let mut plan =
            super::cookies::download_fetch_plan(&jar, &url, super::shell::user_agent_for(desktop));
        if plan.cookie_header.is_none() && self.webview.is_none() {
            plan.cookie_header = self
                .sep_jar
                .as_ref()
                .and_then(|jar| jar.lock().ok()?.cookie_header(&url))
                .filter(|value| !value.is_empty());
        }
        plan
    }

    fn pump_native_downloads(&mut self) {
        while let Some(capture) = self.native_downloads.take_capture() {
            if let Ok(mut sink) = self.events.lock() {
                sink.push(LoginShellEvent::DownloadCompleted(
                    capture.url.clone(),
                    None,
                    capture.body.is_ok(),
                ));
            }
            self.download_stages.push_back(if capture.body.is_ok() {
                "download succeeded"
            } else {
                "download failed"
            });
            self.native_download_capture.push_back(capture);
        }
    }

    /// 后续诊断包接线的有界内存出口；不自动保存文件或输出正文。
    pub fn take_download_capture(&mut self) -> Option<super::cookies::NativeDownloadCapture> {
        let capture = self.native_download_capture.pop_front()?;
        self.pending_downloads = self.pending_downloads.saturating_sub(1);
        Some(capture)
    }

    pub fn drain_network_diagnostics<G: Fn() -> i64>(
        &mut self,
        session: &mut crate::screens::import::diag_dump::DiagSession<G>,
    ) {
        self.passive_network.drain_to(session);
    }

    pub fn drain_download_diagnostics<G: Fn() -> i64>(
        &mut self,
        session: &mut crate::screens::import::diag_dump::DiagSession<G>,
    ) {
        for stage in self.download_stages.drain(..) {
            session.record_console("INFO", stage, None);
        }
        while let Some(capture) = self.take_download_capture() {
            session.record_download(
                &capture.url,
                &capture.user_agent,
                &capture.content_disposition,
                &capture.mime,
                capture.content_length,
                capture.body.ok(),
            );
        }
    }

    /// jw-sg-asset 第 3 步接线: `pump` 之后每帧调用一次。对位
    /// `JwSgAssetInteraction` 的原生 `AlertDialog`——安卓侧弹窗与
    /// `WebView` 同一个 Activity 窗口原生叠加, 系统层级天然盖住网页;
    /// 桌面的登录网页是独立原生 wry 子 WebView(`build_as_child`, 整窗
    /// 覆盖), 弹窗若只画在 egui 层会被网页原生层盖住、点不到, 这里借
    /// `WebView::set_visible` 在弹窗占用期间临时隐藏网页、无请求时恢复
    /// 显示——这一处平台差异只换了"盖住"的载体, 不改变用户可见的
    /// 弹窗/网页互斥语义, 记档为桌面特有处理。
    ///
    /// 确认/取消按钮走 `SgInteraction` 已有回答接口
    /// (`click_positive`/`click_negative`), 回灌脚本经下一次 `pump` 里的
    /// `drain_scripts`(读 `sg_interaction().scripts()` 未读尾段)自然带
    /// 出、经已有命令通道 `EvaluateScript` 回灌网页——本方法不直接碰
    /// `commands_tx`。输入框/单选的编辑态每帧先用 `SgInteraction` 当前
    /// 值初始化, 绘制内发生的改动(打字/选项点击)随即写回
    /// `set_input_text`/`click_item`, 确保确认时 `submit` 用到的是帧内
    /// 最新值(对位安卓同一个 `EditText`/`RadioGroup` 控件本身就是单一
    /// 数据源, 没有这一步的必要, 桌面因绘制态与状态机分离而补上)。
    ///
    /// 页面跳转/取消抓取/关闭登录页三种收尾(基线 JwWebViewLoginScreen.kt
    /// :170-230、:290-310、:860-935 对应新会话/新抓取发起或窗口销毁)
    /// 都已经落在"换会话即重置 `SgInteraction`"或"`LoginHost` 整体销毁"
    /// 这两条既有路径上——`active_request()` 下一帧自然读到 `None`,
    /// 本方法据此自动收起弹窗并恢复网页可见, 不需要为这三种收尾单独
    /// 补收口代码。
    pub fn paint_sg_interaction_dialog(
        &mut self,
        ctx: &egui::Context,
        scheme: &crate::theme::palette::WakeUpColorScheme,
        locale: &str,
    ) {
        let Some(request) = self.sync_sg_dialog_state(locale) else {
            return;
        };
        let mut state = self
            .sg_dialog_state
            .take()
            .unwrap_or_else(|| SgDialogEditState::initial(&request));
        let action = show_sg_interaction_dialog(ctx, scheme, &request, &mut state, locale);
        let interaction = self.session.runtime_mut().sg_interaction_mut();
        if request.kind == SgInteractionKind::Prompt
            && interaction.input_text().as_deref() != Some(state.input_text.as_str())
        {
            interaction.set_input_text(&state.input_text);
        }
        if request.kind == SgInteractionKind::Selection
            && Some(interaction.checked_item()) != state.selected_index
        {
            if let Some(index) = state.selected_index {
                interaction.click_item(index);
            }
        }
        match action {
            SgDialogAction::Confirmed(_) => interaction.click_positive(),
            SgDialogAction::Cancelled => interaction.click_negative(),
            SgDialogAction::None => {}
        }
        self.sg_dialog_state = Some(state);
    }

    /// 在绘制之前同步状态机，拒绝回执才会在同一个请求上显示错误。
    /// sessionId 和 requestId 共同隔离下一请求，避免复用旧输入和旧错误。
    fn sync_sg_dialog_state(&mut self, locale: &str) -> Option<InteractionRequest> {
        let runtime = self.session.runtime();
        let interaction = runtime.sg_interaction();
        let Some(request) = interaction.active_request().cloned() else {
            self.sg_dialog_request = None;
            self.sg_dialog_state = None;
            return None;
        };
        let key = (request.session_id.clone(), request.id);
        if self.sg_dialog_request.as_ref() != Some(&key) {
            self.sg_dialog_state = Some(SgDialogEditState::initial(&request));
            self.sg_dialog_request = Some(key);
        }
        let state = self.sg_dialog_state.as_mut()?;
        if let Some(input) = interaction.input_text() {
            state.input_text = input;
        }
        state.selected_index =
            (interaction.checked_item() >= 0).then(|| interaction.checked_item());
        state.error_text = runtime.sg_interaction_error_text_for_locale(locale);
        state.error_visible = interaction.error_visible();
        state.submitting = !interaction.positive_enabled()
            && (request.kind != SgInteractionKind::Selection || state.selected_index.is_some());
        Some(request)
    }

    /// jw-sg-asset 第 4 步: 适配器选择框(基线 `showJwSgAdapterChooser` +
    /// `chooseSgAdapter`/:214-221)。渲染外观直接复用 `show_sg_interaction_
    /// dialog` 的单选列表分支(`Kind::Selection`, 行高 48dp、整行可点),
    /// 不另写一套——每个候选拼成"适配器名称\n导入网址"两行塞进一个
    /// `items` 条目, 对位 `entries.map { "${adapterName}\n${importUrl}" }`
    /// (:18)。初始不选中任何项(`default_selected_index = None`), 选中
    /// 前确认键不可点、取消键只关闭不改选择, 两条都由
    /// `show_sg_interaction_dialog` 既有的 `positive_enabled`/
    /// `Cancelled` 语义天然覆盖, 本方法不重复判定。
    ///
    /// 与 `paint_sg_interaction_dialog` 同样临时隐藏原生 WebView 层
    /// (统一显隐判定收在 `sync_webview_visibility`, 本方法不直接调用
    /// `set_visible`), 两弹窗按会话状态互斥, 不会同帧都要求显示。
    /// jw-login-toolbar 批新增: 工具条"切换教务入口"按钮的显示判据——
    /// 对位安卓 JwWebViewLoginScreen.kt:542 `sgAdapters.size > 1`, 候选
    /// 不足两个时按钮本身不出现(用户没有可切换的对象)。
    pub fn has_multiple_sg_adapters(&self) -> bool {
        self.sg_adapter_candidates.len() > 1
    }

    /// jw-login-toolbar 批新增: 工具条"切换教务入口"按钮点击入口(对位
    /// 安卓 :545 `webViewRef?.let(::chooseSgAdapter)`——用户手动点击,
    /// 与 `new_without_window` 里按 `decide_sg_adapter` 的自动首次弹框
    /// 是两条独立触发路径, 共用同一个 `sg_adapter_dialog_open` 槽位与
    /// 下方 `paint_sg_adapter_dialog` 绘制逻辑)。候选不足两个时忽略
    /// (按钮本身按 `has_multiple_sg_adapters` 不会显示, 这里再保险一层
    /// 不弹出一个没有候选可选的空框)。
    ///
    /// 审查条目 6: 对位安卓 :214-220 `chooseSgAdapter` 开头就是
    /// `cancelCapture()`——多入口学校正在抓取时点"切换教务入口", 必须
    /// 先收口旧会话(脚本抓取的 `JwFetchBudget`/`sgSessionId` 以及整帧
    /// 抓取的 `frame_host`), 否则旧抓取仍可能在选择框停留期间送达结果。
    /// 候选不足两个(按钮不出现)时不弹框, 也不取消——与安卓同口径, 没有
    /// 对应点击动作就没有取消动作。
    pub fn open_adapter_dialog(&mut self) {
        if self.sg_adapter_candidates.len() > 1 {
            self.cancel_capture();
            self.sg_adapter_dialog_open = true;
        }
    }

    pub fn paint_sg_adapter_dialog(
        &mut self,
        ctx: &egui::Context,
        scheme: &crate::theme::palette::WakeUpColorScheme,
        locale: &str,
    ) {
        if !self.sg_adapter_dialog_open {
            self.sg_adapter_dialog_state = None;
            return;
        }
        let request = InteractionRequest {
            session_id: String::new(),
            id: 0,
            kind: SgInteractionKind::Selection,
            title: resolve_string_locale("jw_select_academic_adapter", locale),
            content: String::new(),
            confirm_text: String::new(),
            tip: String::new(),
            default_text: String::new(),
            items: self
                .sg_adapter_candidates
                .iter()
                .map(|entry| format!("{}\n{}", entry.adapter_name, entry.import_url))
                .collect(),
            default_selected_index: None,
        };
        let mut state = self
            .sg_adapter_dialog_state
            .take()
            .unwrap_or_else(|| SgDialogEditState::initial(&request));
        let action = show_sg_interaction_dialog(ctx, scheme, &request, &mut state, locale);
        match action {
            SgDialogAction::Confirmed(_) => {
                if let Some(index) = state.selected_index {
                    self.confirm_sg_adapter_selection(index);
                }
                self.sg_adapter_dialog_open = false;
                self.sg_adapter_dialog_state = None;
            }
            SgDialogAction::Cancelled => {
                // :19 `setNegativeButton(... , null)`: 只关闭, 不改选择。
                self.sg_adapter_dialog_open = false;
                self.sg_adapter_dialog_state = None;
            }
            SgDialogAction::None => {
                self.sg_adapter_dialog_state = Some(state);
            }
        }
    }

    /// 对位 :215-218 `chooseSgAdapter` 回调体, 抽成独立方法供
    /// `paint_sg_adapter_dialog` 与测试共用(测试不必经真实 egui 绘制/
    /// 点击就能驱动同一条确认路径, 与文件里其它 sg_asset 测试直接调用
    /// `SgInteraction` 方法同一写法)。先取消正在进行的抓取会话, 再记下
    /// 选择, 再让登录视图打开所选项的 importUrl; `index` 越界(理论上
    /// 不会发生, `can_confirm` 已核验已选中且选项数不变)时静默不做
    /// 任何事, 不 panic。
    ///
    /// 审查条目 6: 对位安卓 :215-218 第二次 `cancelCapture()`(确认切换
    /// 时再收口一次, 与打开对话框前那次各自独立, 均不可少)。经统一的
    /// `cancel_capture` 调用, 同时清空整帧抓取的 `frame_host` 并自增
    /// `frame_generation`(原先只取消 `JwFetchRuntime` 的脚本/sg 会话)。
    fn confirm_sg_adapter_selection(&mut self, index: i32) {
        let Some(entry) = self.sg_adapter_candidates.get(index as usize).cloned() else {
            return;
        };
        self.cancel_capture();
        self.session
            .runtime_mut()
            .set_sg_adapter_choice(Some(entry.clone()));
        self.navigate_to(&entry.import_url);
    }

    /// 对位 `wv.loadUrl(...)`: 记一条导航请求供断言/消费, 真实 `WebView`
    /// 在场时直接调用(桌面同一主线程句柄, 与既有 `set_visible` 用法
    /// 同口径, 不经命令通道排队)。无窗口的测试环境只落在
    /// `pending_sg_navigation` 字段。
    fn navigate_to(&mut self, url: &str) {
        self.pending_sg_navigation = Some(url.to_string());
        if let Some(webview) = &self.webview {
            let _ = webview.load_url(url);
        }
    }

    /// 对位 `onPageStarted`(:872): `cancelCapture(dismissAdapter = false)`
    /// 同时执行 `sgDocumentUsed = false`。只取消抓取与清零标记, 不碰
    /// `sg_adapter_dialog_open`(安卓此处传 `dismissAdapter = false`,
    /// 选择框打开时收到 `PageStarted` 仍保持打开), 也不碰 `frame_host`
    /// 整帧抓取重试状态机——安卓 `cancelCapture` 本就不涉及它。
    fn handle_page_started(&mut self) {
        if self.thu_capture.is_some() {
            self.fail_thu_capture(ThuCaptureError::PageChanged);
        }
        self.passive_network.navigate();
        self.cancel_diagnostics();
        self.session.runtime_mut().cancel_capture();
        self.sg_document_used = false;
    }

    /// 对位 `wv.reload()`(:664)。有真实 `WebView` 时优先调用其
    /// `reload()`(wry 0.58.2 三平台后端均已实现, 见 `wry::WebView::
    /// reload` 源码); 没有真实窗口的测试环境只落在 `pending_sg_reload`
    /// 字段供断言, 写法同 `navigate_to`/`pending_sg_navigation`。
    fn reload_webview(&mut self) {
        self.pending_sg_reload = true;
        if let Some(webview) = &self.webview {
            let _ = webview.reload();
        }
    }

    /// jw-login-toolbar 批新增公开口: 对位安卓 :199-212 `cancelCapture`
    /// 子集(脚本抓取会话态), 供顶部工具条"返回"/"刷新"两个按钮复用——
    /// 两者在安卓侧点击时都先 `cancelCapture()` 再各自收尾(:511 返回/
    /// :578 刷新), 桌面没有理由各自重写一遍同样的取消逻辑。
    ///
    /// 审查条目 6/7/8 落地统一面: 不只取消 `JwFetchRuntime` 的脚本/sg
    /// 会话抓取(原有行为), 还一并清空整帧抓取状态机 `frame_host` 并把
    /// `frame_generation` 自增一代——打开切换入口对话框、确认切换、
    /// 切换标识、刷新、提交网址这五个动作都经由本方法或下方
    /// `confirm_sg_adapter_selection`/`open_adapter_dialog`/
    /// `toggle_desktop_ua` 调用它, 不各自重写一遍。`frame_host` 置空后
    /// `handle_frame_snapshot`/`tick_frame_retry` 两处既有的"`frame_
    /// host.as_mut()` 为空即原样返回"分支天然拦下旧代整帧快照与到期
    /// 重试; 额外自增代次是按审查建议再加一层防线, 即使日后 `frame_
    /// host` 重新在场也不会被旧代次号误认。
    pub fn cancel_capture(&mut self) {
        self.cancel_diagnostics();
        self.thu_capture = None;
        self.capture_parse_rx = None;
        self.session.runtime_mut().cancel_capture();
        self.frame_host = None;
        self.frame_generation = self.frame_generation.wrapping_add(1);
    }

    /// jw-login-toolbar 批新增: 工具条切换 UA 按钮读取当前是桌面版还是
    /// 手机版网页, 决定显示哪个图标/文案方向(对位安卓 `desktopUa` 状态
    /// 读取, JwImportGlassChrome.kt:510-511)。无真实窗口(测试/未打开)
    /// 时回落到 `false`(与手机版 UA 的默认外观一致), 不 panic。
    pub fn desktop_ua(&self) -> bool {
        self.config.as_ref().map(|c| c.desktop_ua).unwrap_or(false)
    }

    /// jw-login-toolbar 批新增: 工具条非编辑态显示用的当前网页地址
    /// (对位安卓 `currentUrl`, JwWebViewLoginScreen.kt:498), 导航回调
    /// (`on_shell_event`/`pump`)已经把它维护在 `session.runtime().
    /// current_url()` 里, 这里只是开放一个只读访问口。
    pub fn current_url(&self) -> &str {
        self.session.runtime().current_url()
    }

    /// jw-login-toolbar 批补注: 工具条非编辑态第一行显示用的学校名
    /// (对位安卓 `school.name`, JwWebViewLoginScreen.kt:491-495)——学校
    /// 本身在整个登录会话期间不变(不随导航/编辑态变化), 这里只是开放
    /// 一个只读访问口, 与 `current_url()` 同一惯例。
    pub fn school_name(&self) -> &str {
        &self.session.runtime().school().name
    }

    /// 刷新按钮生产入口(对位安卓 :576-579: `cancelCapture()` 之后
    /// `wv.reload()`)。顺序与安卓一致——先收口旧抓取, 再重新加载页面,
    /// 避免旧抓取的回调在新页面加载后迟到触发。
    pub fn refresh(&mut self) {
        self.cancel_capture();
        self.reload_webview();
    }

    /// 地址栏提交生产入口(对位安卓 :434-451 `submitUrl`, 校验部分已拆成
    /// 纯函数 `validate_submitted_url`, 本方法只负责"校验通过后的导航"
    /// 这一半——对位 :449-451 `editingUrl = false`(由调用方/绘制层负责
    /// 退出编辑态, 本结构不持有编辑态)、`cancelCapture()`、
    /// `webViewRef?.loadUrl(normalized)`)。入参须已是
    /// `validate_submitted_url` 返回 `Ok` 的规范化地址, 本方法不重复
    /// 校验。
    pub fn submit_url(&mut self, normalized_url: &str) {
        self.cancel_capture();
        self.navigate_to(normalized_url);
    }

    /// 审查条目 3: 对位安卓 `editingUrl` 状态——调用方(`main.rs` 工具条
    /// "编辑"/"提交"/"返回"三个动作, 以及 Esc 优先级链的"退出编辑"一级)
    /// 在切换地址栏编辑态的同一时刻同步调用, 让 `pump` 据此决定导航
    /// 回调要不要覆盖 `current_url()`。本结构不持有编辑草稿本身(草稿
    /// 仍在 `main.rs` 的 `jw_login_url_draft`), 只持有这一个开关。
    pub fn set_editing_url(&mut self, editing: bool) {
        self.editing_url = editing;
    }

    /// 审查条目 10: 对位安卓系统返回 BackHandler(:504-513)的网页历史
    /// 回退一步——`wv.canGoBack()` 为真时 `wv.goBack()` 并留在登录页
    /// (返回 `true`), 否则交调用方走"退出登录回选校页"这一级(返回
    /// `false`)。工具条返回键没有这一步(对位 :508-511 一行只有
    /// `editingUrl`/`onBack` 两级, 不检查 `canGoBack`——见
    /// `JwLoginToolbarAction::Back` 对位同一行), 因此本方法只供
    /// Esc/系统返回路径调用, 不接在工具条返回按钮上。没有真实
    /// `WebView` 的测试/未打开场景恒为 `false`, 不 panic。
    pub fn go_back_in_web_history(&mut self) -> bool {
        let Some(webview) = &self.webview else {
            return false;
        };
        if webview.can_go_back().unwrap_or(false) {
            let _ = webview.go_back();
            true
        } else {
            false
        }
    }

    /// 按顺序取走一条本地化提示。异步抓取也会产生提示，调用方须在
    /// pump 后、消费终态并丢弃 host 之前读取，再交给界面提示队列。
    /// 当前 main.rs 只在点击时读取，异步消费者留给该文件的后续接线。
    pub fn take_notice(&mut self) -> Option<String> {
        self.notices.pop_front()
    }

    /// fix/jw-login-webview: `main.rs` 每帧把中间给网页的 egui 区域(点,
    /// 随当前 `pixels_per_point`)传进来, 换算成物理像素后下发
    /// `webview.set_bounds`——窗口缩放、显示比例变化时区域自然跟着变
    /// (每帧都传, 换算用纯函数 `egui_rect_to_webview_bounds`)。换算结果
    /// 与上一次成功下发的相同时跳过调用; 宽或高换算后不足 1 物理像素时
    /// (子页刚进入布局未稳定等)原样跳过, 不下发。无真实 `WebView`(测试
    /// 环境)时只更新内部记账, 不触及平台调用。
    pub fn set_web_area(&mut self, rect: egui::Rect, pixels_per_point: f32) {
        self.web_area_points = Some(rect);
        let Some(bounds) = egui_rect_to_webview_bounds(rect, pixels_per_point) else {
            // 功能错误#11: 区域换算后无效(宽或高不足 1 物理像素, 例如
            // 窗口被缩到比工具条+导入条还矮)时, 不能留着旧 `web_bounds`
            // 不管——`sync_webview_visibility` 只看"区域是否下发过"
            // (`web_bounds.is_some()`), 留着旧值会让它继续判定"区域
            // 已就绪"而显示网页, 原生网页因此会盖住被挤占空间后上移的
            // 导入条。这里清空缓存, 调用方紧随其后的
            // `sync_webview_visibility`(main.rs 同一帧调用, 测试里也要
            // 紧跟着调)会据此算出"未下发"从而隐藏——显隐判定统一留在
            // 那一处, 这里不直接调用 `set_visible`。区域恢复有效后
            // `web_bounds` 从 `None` 重新变化, 上面的"相同则跳过"判断
            // 不会再把"曾经有效"误当成"现在仍有效", 会重新下发。
            self.web_bounds = None;
            self.web_area_points = None;
            return;
        };
        if self.web_bounds == Some(bounds) {
            return;
        }
        if let Some(webview) = &self.webview {
            let _ = webview.set_bounds(bounds);
        }
        self.web_bounds = Some(bounds);
        #[cfg(test)]
        self.dispatched_bounds.push(bounds);
    }

    /// fix/jw-login-webview: 原生登录网页的统一显隐判定——区域已成功
    /// 下发过至少一次(`web_bounds` 非空, 对位"建窗先隐藏, 首次定好区域
    /// 再显示", 避免 200x200 默认边界先闪一下)、没有脚本弹窗
    /// (`SgInteraction::active_request`)、没有适配器选择框
    /// (`sg_adapter_dialog_open`)、也没有登录出错弹窗(`login_error_
    /// present`, 由 `main.rs` 的 `jw_login_open_error` 字段传入, 本结构
    /// 不持有该字段)时才显示, 其余四种任一条件成立都隐藏——四处遮挡
    /// 来源统一在本方法一处决定, 不再各自直接调用 `set_visible` 互相
    /// 覆盖。与上一次已下发的可见状态相同时跳过调用。
    pub fn sync_webview_visibility(&mut self, login_error_present: bool) {
        let desired = self.web_bounds.is_some()
            && self
                .session
                .runtime()
                .sg_interaction()
                .active_request()
                .is_none()
            && !self.sg_adapter_dialog_open
            && !login_error_present;
        if self.webview_visible == desired {
            return;
        }
        if let Some(webview) = &self.webview {
            let _ = webview.set_visible(desired);
        }
        self.webview_visible = desired;
        #[cfg(test)]
        self.dispatched_visible.push(desired);
    }

    /// 测试专用: 只读访问每次真正下发(未被去重跳过)的 `set_bounds`
    /// 矩形序列。
    #[cfg(test)]
    pub(crate) fn test_dispatched_bounds(&self) -> &[wry::Rect] {
        &self.dispatched_bounds
    }

    /// 测试专用: 只读访问每次真正下发(未被去重跳过)的 `set_visible`
    /// 目标可见状态序列。
    #[cfg(test)]
    pub(crate) fn test_dispatched_visible(&self) -> &[bool] {
        &self.dispatched_visible
    }

    /// `LoginShellEvent::FrameSnapshot` 消费点 (基线 captureOnce 回调
    /// :2951-2969 + captureWithRetry 决策 :2975-2997, 经 `JwFrameHost`
    /// 纯状态机)。`generation` 与当前代不符即为迟到的旧代回调
    /// (jw-login-retry 批次续作任务 2: 重新点击已发起新代, 旧代回调
    /// 不得被当成新代结果), 原样丢弃, 不碰 `frame_host`/`result`。
    fn handle_frame_snapshot(&mut self, raw: &str, generation: u32) {
        if generation != self.frame_generation {
            return;
        }
        let Some(frame_host) = self.frame_host.as_mut() else {
            return;
        };
        let parsers = RegistryFrameParsers::new();
        let outcome = frame_host.on_frame_snapshot(Some(raw), &parsers);
        let capture_record = frame_host.take_capture_result();
        match outcome {
            FrameHostOutcome::RetryScheduled(_ms) => {
                // 仍在等 1500ms 到期重试, frame_host 保留在场, 不收口。
            }
            FrameHostOutcome::Deliver { html } => {
                self.frame_host = None;
                self.capture_record = capture_record;
                self.finalize_frame_delivery(html);
            }
            FrameHostOutcome::Error { result, hint } => {
                self.frame_host = None;
                self.capture_record = Some(result);
                self.result = LoginHostResult::FetchError(hint);
            }
        }
    }

    /// 整帧和脚本交付共用同一份空课反馈、日期前置与 UCAS 补全逻辑。
    fn finalize_frame_delivery(&mut self, html: String) {
        let school = self.session.runtime().school().clone();
        let capture = WiseduCapture {
            data: html,
            school: school.clone(),
            periods: Vec::new(),
            start_date: String::new(),
            snackbars: Vec::new(),
        };
        let current_url = self.capture_url();
        self.finalize_capture(capture, current_url);
    }

    fn capture_url(&self) -> String {
        self.navigation
            .lock()
            .map(|navigation| navigation.last_url().to_string())
            .unwrap_or_default()
    }

    fn finalize_capture(&mut self, capture: WiseduCapture, current_url: String) {
        // Android LoginScreen:330/381：提示先于 onHtmlCaptured，不依赖解析成功。
        self.notices.extend(capture.snackbars.iter().cloned());
        // Android :1133-1134：先记原始抓取，补全请求或解析失败也可主动导出。
        if self.capture_record.is_none() {
            self.capture_record = Some(super::capture_feedback::capture_record(
                &capture.data,
                0,
                super::frames::FrameCaptureStatus::Ok,
            ));
        }
        let protocol = resolve_protocol_type(&capture, &current_url);
        if protocol.as_deref() == Some("shsmu")
            && sleepy_jw::calendar::shsmu::is_dated_capture(&capture.data)
        {
            self.result = LoginHostResult::NeedsStartDate {
                capture: Box::new(capture),
                current_url,
            };
        } else if capture.school.ty.as_deref() == Some("thu") && self.webview.is_some() {
            self.start_thu_capture(capture);
        } else if protocol.as_deref() == Some("ucas") {
            // Android JwImportActivity.kt:1135-1139：先请求详情，再解析。
            // 保留抓取原文用于反馈；阻塞 HTTP 不在 egui 帧线程运行。
            let (tx, rx) = channel();
            let transport = self.ucas_transport.clone();
            let locale = self.locale.clone();
            match std::thread::Builder::new()
                .name("ucas-capture-details".to_string())
                .spawn(move || {
                    let delivery = match super::ucas_details::enrich_with_transport(
                        &capture.data,
                        transport.as_ref(),
                    ) {
                        Ok(enriched) => {
                            parse_capture(&capture, Some(&enriched), &current_url, &locale)
                        }
                        Err(message) => CaptureDelivery::parse_error(message),
                    };
                    // 取消或新一轮抓取已丢弃接收端时，不交付旧结果。
                    let _ = tx.send(delivery);
                }) {
                Ok(_) => self.capture_parse_rx = Some(rx),
                Err(error) => {
                    self.apply_capture_delivery(CaptureDelivery::parse_error(error.to_string()))
                }
            }
        } else {
            let delivery = parse_capture(&capture, None, &current_url, &self.locale);
            self.apply_capture_delivery(delivery);
        }
    }

    fn apply_capture_delivery(&mut self, delivery: CaptureDelivery) {
        if let Some(record) = delivery.record {
            if let Some(captured_frame) = self.capture_record.as_mut() {
                captured_frame.status = record.status;
                captured_frame.course_count = record.course_count;
            } else {
                self.capture_record = Some(record);
            }
        }
        self.result = delivery.result;
    }

    fn thu_page_identity(&self) -> Option<ThuPageIdentity> {
        Some(ThuPageIdentity {
            window_generation: self.generation.load(std::sync::atomic::Ordering::SeqCst),
            capture_generation: self.frame_generation,
            url: self.webview.as_ref()?.url().ok()?,
        })
    }

    fn start_thu_capture(&mut self, capture: WiseduCapture) {
        let Some(identity) = self.thu_page_identity() else {
            self.fail_thu_capture(ThuCaptureError::PageChanged);
            return;
        };
        let guard = ThuCaptureGuard::new(
            identity.clone(),
            capture.data.clone(),
            self.capture_record
                .as_ref()
                .and_then(|record| record.selected_frame_path.clone()),
        );
        let (tx, rx) = channel();
        let html = capture.data.clone();
        let spawned = std::thread::Builder::new()
            .name("thu-public-calendar".into())
            .spawn(move || {
                let _ = tx.send(super::thu_semester::capture(&html));
            });
        if spawned.is_err() {
            self.fail_thu_capture(ThuCaptureError::CalendarFailed);
            return;
        }
        self.thu_capture = Some(ThuCaptureJob {
            guard,
            capture,
            calendar: Some(rx),
            payload: None,
            capture_generation: identity.capture_generation,
            window_generation: identity.window_generation,
            deadline_ms: (self.now)().saturating_add(super::thu_semester::CALENDAR_TASK_TIMEOUT_MS),
        });
    }

    fn pump_thu_capture(&mut self) {
        let Some(mut job) = self.thu_capture.take() else {
            return;
        };
        if !self
            .thu_page_identity()
            .is_some_and(|current| job.guard.matches_page(&current))
        {
            self.fail_thu_capture(ThuCaptureError::PageChanged);
            return;
        }
        if (self.now)() >= job.deadline_ms {
            self.fail_thu_capture(ThuCaptureError::Timeout);
            return;
        }
        let Some(receiver) = job.calendar.as_ref() else {
            self.thu_capture = Some(job);
            return;
        };
        let payload = match receiver.try_recv() {
            Ok(Ok(payload)) => payload,
            Err(TryRecvError::Empty) => {
                self.thu_capture = Some(job);
                return;
            }
            Ok(Err(error)) => {
                self.fail_thu_capture(error);
                return;
            }
            Err(TryRecvError::Disconnected) => {
                self.fail_thu_capture(ThuCaptureError::CalendarFailed);
                return;
            }
        };
        job.calendar = None;
        job.payload = Some(payload);
        job.deadline_ms = (self.now)().saturating_add(super::thu_semester::VERIFICATION_TIMEOUT_MS);
        let capture_generation = job.capture_generation;
        let window_generation = job.window_generation;
        self.thu_capture = Some(job);
        let events = self.events.clone();
        let script = super::frames::capture_script(Some("thu"));
        let requested = self.webview.as_ref().is_some_and(|webview| {
            webview
                .evaluate_script_with_callback(&script, move |raw| {
                    if let Ok(mut sink) = events.lock() {
                        sink.push(LoginShellEvent::ThuVerification(
                            raw,
                            capture_generation,
                            window_generation,
                        ));
                    }
                })
                .is_ok()
        });
        if !requested {
            self.fail_thu_capture(ThuCaptureError::PageChanged);
        }
    }

    fn handle_thu_verification(&mut self, raw: &str, capture: u32, window: u32) {
        let Some(job) = self.thu_capture.as_ref() else {
            return;
        };
        if capture != job.capture_generation || window != job.window_generation {
            return;
        }
        let job = self
            .thu_capture
            .take()
            .expect("checked pending THU capture");
        let Some(identity) = self.thu_page_identity() else {
            self.fail_thu_capture(ThuCaptureError::PageChanged);
            return;
        };
        let Some(snapshot) = super::frames::unwrap_capture_response(Some(raw)) else {
            self.fail_thu_capture(ThuCaptureError::PageChanged);
            return;
        };
        let current = super::frames::select_best_frame(
            &snapshot,
            super::frames::CAPTURE_MAX_DEPTH,
            Some("thu"),
            &RegistryFrameParsers::new(),
        );
        if (self.now)() >= job.deadline_ms {
            self.fail_thu_capture(ThuCaptureError::Timeout);
            return;
        }
        if !job.guard.verify(&identity, &snapshot.url, &current) {
            self.fail_thu_capture(ThuCaptureError::PageChanged);
            return;
        }
        let Some(payload) = job.payload else {
            self.fail_thu_capture(ThuCaptureError::CalendarFailed);
            return;
        };
        let delivery = parse_capture(&job.capture, Some(&payload), &identity.url, &self.locale);
        self.apply_capture_delivery(delivery);
    }

    fn fail_thu_capture(&mut self, error: ThuCaptureError) {
        self.thu_capture = None;
        let message = resolve_string_locale(error.resource_key(), &self.locale);
        if let Some(record) = self.capture_record.as_mut() {
            record.status = super::frames::FrameCaptureStatus::Unknown;
            record.course_count = 0;
            record.diagnostic_hint = message.clone();
        }
        self.result = LoginHostResult::FetchError(message);
    }

    fn pump_capture_parse(&mut self) {
        let Some(rx) = self.capture_parse_rx.as_ref() else {
            return;
        };
        let delivery = match rx.try_recv() {
            Ok(delivery) => delivery,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                CaptureDelivery::parse_error("UCAS detail task ended without a result".to_string())
            }
        };
        self.capture_parse_rx = None;
        self.apply_capture_delivery(delivery);
    }

    /// 与安卓 lastCaptureResult/lastDiagnosticSnapshot 一样，仅供内存与主动导出。
    pub fn take_capture_record(&mut self) -> Option<FrameCaptureResult> {
        if self.capture_parse_rx.is_some()
            || self.thu_capture.is_some()
            || self.live_diagnostics.is_pending()
        {
            return None;
        }
        self.capture_record.take()
    }

    /// 基线 `captureWithRetry` 的 `wv.postDelayed(1500ms)` 对位: 到期把
    /// `JwFrameHost::tick()` 产出的同一份脚本重发给真实 WebView(无窗口
    /// 测试场景原样跳过, 与真实窗口依赖一致)。脚本 evaluate 失败视为
    /// 无法继续等待(避免卡死——基线从不会在这一步失败, WebView 回调
    /// 必达, 桌面这里只是兜底: evaluate 本身同步报错时直接收口为
    /// `FetchError`, 不让 `is_capturing()` 永远卡住按钮)。
    fn tick_frame_retry(&mut self) {
        let Some(frame_host) = self.frame_host.as_mut() else {
            return;
        };
        let Some(script) = frame_host.tick() else {
            return;
        };
        let generation = self.frame_generation;
        let Some(webview) = &self.webview else {
            return;
        };
        if let Err(e) = request_frame_capture(webview, &script, generation, self.events.clone()) {
            self.frame_host = None;
            self.result = LoginHostResult::FetchError(format!("抓取脚本执行失败: {e}"));
        }
    }

    fn apply_action(&mut self, action: JwFetchSessionAction) {
        match action {
            JwFetchSessionAction::None => {}
            JwFetchSessionAction::Captured(capture) => {
                let current_url = self.capture_url();
                self.finalize_capture(capture, current_url);
            }
            JwFetchSessionAction::Error(err) => {
                // 与 Frame 回调共用 Activity 的最终映射；UNKNOWN 不能透传脚本内部提示。
                let message = match route_capture_result(
                    err.result,
                    self.session.runtime().school().ty.as_deref(),
                    &self.capture_url(),
                    &self.locale,
                ) {
                    FrameHostOutcome::Error { hint, .. } => hint,
                    _ => resolve_string_locale("jw_parse_empty", &self.locale),
                };
                self.result = LoginHostResult::FetchError(message);
            }
        }
    }

    /// onCapturePage(:601-833) 判定链入口对位("导入此页"点击接线落点)。
    /// 先经 `jw_capture_dispatch::dispatch_capture` 路由(`jw_capture_router`
    /// 的纯判定 + 桌面脚本落地情况二次过滤), 桌面已有静态脚本模板的分支
    /// (ChaoxingShare/Neu)走 `JwFetchRuntime::evaluate_fetch_with_timeout`
    /// 注入脚本, 经既有命令通道排队 evaluate; 其余分支(含 sg_asset, 见
    /// `jw_capture_dispatch` 模块头注记的已知缺口)落回既有 Frame 抓取
    /// (`shell::request_frame_capture`), 不编造脚本、不产生比安卓多的
    /// 行为。`capture_id` 由调用方生成(对位安卓 `UUID.randomUUID()`,
    /// 仅 sg_asset 分支消费, 本批两个已接线分支均不走该参数)。
    ///
    /// Script 分支不碰真实 WebView, 可在 `new_without_window` 场景下
    /// 单测; Frame 分支内部调用 `request_frame_capture`, 无窗口时原样
    /// 跳过(与 `pump` 对真实窗口的依赖一致, 测试不应触发该分支)。
    ///
    /// jw-login-retry 批次续作任务 1/2 新增 `locale` 入参(界面语言,
    /// Frame 分支文案需要)。jw-capture-behavior 批移除了上一批在方法顶部
    /// 加的 `is_capturing()` 并发重入早退闸——那一闸会让"抓取中再次点击"
    /// 整次被吞掉, 与安卓 `onCapturePage`(:601-833, 按钮恒
    /// `enabled = webViewRef != null`, 每次点击都重新判定分支)不符, 已
    /// 按本批台账改为与安卓一致: 不做早退, 两个分支各自已有的失效机制
    /// 接住"旧一代"——Script 分支 `evaluate_fetch_with_timeout` 内部先
    /// `cancel_capture` 再 `budget.begin`(新 `capture_id` 覆盖旧的, 旧
    /// id 的到期表/桥回调经 `JwFetchBudget::remaining_ms`/`complete` 的
    /// id 匹配天然失效, 见 `host::jw_fetch` 模块文档), Frame 分支每次都
    /// `frame_generation` 自增并重建 `JwFrameHost`(旧代次的
    /// `FrameSnapshot` 经 `LoginShellEvent` 携带的代次号比对天然丢弃,
    /// 见 `frame_branch_discards_stale_generation_snapshot` 测试)。Frame
    /// 分支发起新一代整帧抓取: 代次 +1、`JwFrameHost` 重新构造(内部 retry_count
    /// 归零), 首轮脚本经 `request_frame_capture` 评估; 评估本身同步报错
    /// (真实窗口场景几乎不会发生)时立即收口为 `FetchError`, 不让
    /// `frame_host` 悬空导致按钮永久置灰(基线无此并发点, 属桌面侧防卡死
    /// 的专门处理, 在回复里说明)。
    pub fn request_capture(&mut self, capture_id: &str, locale: &str) -> wry::Result<()> {
        self.cancel_diagnostics();
        self.thu_capture = None;
        self.capture_parse_rx = None;
        self.capture_record = None;
        self.locale = locale.to_string();
        // new_without_window 的命令通道是显式无窗口接缝；open 的真实窗口
        // 由 config 标记。真实窗口缺失时不能继续排队脚本并等待无效超时。
        if self.config.is_some() && self.webview.is_none() {
            self.reject_unready_capture();
            return Ok(());
        }
        let school = self.session.runtime().school().clone();
        // sg_asset(JwWebViewLoginScreen.kt :649-682)在安卓侧先于通用路由判定,
        // 依赖 sgAdapters/sgAdapterChoice 两项会话态; jw_capture_dispatch 本身
        // 不碰这两项(模块头已记的已知缺口), 本批在此处单独接住, 不改
        // jw_capture_dispatch 的既有分派表与测试。
        if school.ty.as_deref() == Some("sg_asset") {
            return self.request_sg_asset_capture(capture_id, &school);
        }
        let current_url = self.session.runtime().current_url().to_string();
        match jw_capture_dispatch::dispatch_capture(
            school.ty.as_deref(),
            &current_url,
            school.enable_fetch,
            &school.url,
        ) {
            jw_capture_dispatch::CaptureDispatch::Script { js, timeout_ms } => {
                let script = self
                    .session
                    .runtime_mut()
                    .evaluate_fetch_with_timeout(js, timeout_ms, capture_id, false);
                let _ = self
                    .commands_tx
                    .send(LoginShellCommand::EvaluateScript(script));
                Ok(())
            }
            jw_capture_dispatch::CaptureDispatch::Frame => {
                let Some(webview) = &self.webview else {
                    self.reject_unready_capture();
                    return Ok(());
                };
                self.frame_generation = self.frame_generation.wrapping_add(1);
                let generation = self.frame_generation;
                self.frame_declared_type = school.ty.clone();
                let mut frame_host = JwFrameHost::new(self.now.clone(), &self.locale);
                let script = frame_host.request_capture(school.ty.as_deref(), &current_url);
                self.frame_host = Some(frame_host);
                let result =
                    request_frame_capture(webview, &script, generation, self.events.clone());
                if result.is_err() {
                    // 评估同步失败(真实窗口场景极罕见): 不留悬空状态,
                    // 立即收口, 按钮随之恢复可点(见方法文档"防卡死")。
                    self.frame_host = None;
                }
                result
            }
        }
    }

    fn reject_unready_capture(&mut self) {
        self.session.runtime_mut().cancel_capture();
        self.frame_host = None;
        self.notices
            .push_back(resolve_string_locale("jw_webview_not_ready", &self.locale));
        // Android LoginScreen:603-610 以 UNKNOWN 通知 Activity，后者使用 jw_parse_empty。
        self.result =
            LoginHostResult::FetchError(resolve_string_locale("jw_parse_empty", &self.locale));
    }

    /// sg_asset 分支(:649-682)本批落地面: 候选恰好一个(`restore_choice`
    /// 对位 `JwSgAssetBridge.restoreChoice(entries, "")`, 桌面本批无已存
    /// 适配器偏好, savedId 恒空白)时直接装配 + evaluate; 候选为零时按安卓
    /// :671 文案报错(`该校暂无拾光适配脚本`); 候选多于一个需要
    /// `chooseSgAdapter` 选择弹窗(:655-657), 弹窗与文档已用标记
    /// (`sgDocumentUsed`, :662-666)留给第二批, 本批落回既有 Frame 抓取,
    /// 不编造选择、不产生比安卓多的行为。
    fn request_sg_asset_capture(&mut self, capture_id: &str, school: &School) -> wry::Result<()> {
        let selected = self.session.runtime().sg_adapter_choice().cloned();
        if selected.is_none() && !self.sg_adapter_candidates.is_empty() {
            // 基线 :655-658: 候选存在但尚未选定, 点导入重新弹选择框,
            // 本次不抓取、不编造选择。
            self.sg_adapter_dialog_open = true;
            return Ok(());
        }
        if self.sg_document_used {
            // 基线 :662-666: 同一登录页已经注入过一次拾光脚本, 再点
            // 导入不在旧文档上重复注入——先取消抓取、重新加载页面,
            // 弹出提示, 本次不组装/不注入任何脚本。`sg_document_used`
            // 清零留给下一次 `PageStarted`(`handle_page_started`),
            // 这里不手动清零。
            self.session.runtime_mut().cancel_capture();
            self.reload_webview();
            self.notices
                .push_back("正在重新加载页面，请加载完成后再次导入".to_string());
            return Ok(());
        }
        let read_asset =
            |path: &str| sg_bridge::embedded_assets::read_embedded_asset(path).map(str::to_owned);
        match sg_bridge::bridge_js(
            SG_ASSET_DATA_DIR,
            &school.name,
            capture_id,
            selected.as_ref(),
            &read_asset,
        ) {
            Some(js) => {
                // 组装成功先置位再注入(基线 :680-681 `sgDocumentUsed = true`
                // 先于 `evaluateFetchWithTimeout`); 组装失败(`None` 分支)
                // 不置位。
                self.sg_document_used = true;
                let script = self.session.runtime_mut().evaluate_fetch_with_timeout(
                    &js,
                    sleepy_jw::jw_capture_router::SG_ASSET_TIMEOUT_MS,
                    capture_id,
                    true,
                );
                let _ = self
                    .commands_tx
                    .send(LoginShellCommand::EvaluateScript(script));
                Ok(())
            }
            None => {
                self.result = LoginHostResult::FetchError(
                    resolve_string("jw_fetch_failed").replace("%1$s", "该校暂无拾光适配脚本"),
                );
                Ok(())
            }
        }
    }

    /// 关闭登录窗口 (对位用户返回/划走登录页)。真实 `WebView` 交给 drop
    /// 析构销毁 (wry 语义); 仍 `Pending` 时落 `Closed`, 已有终态结果保留
    /// 不覆盖 (见模块文档末段)。
    pub fn close(&mut self) {
        self.thu_capture = None;
        self.cancel_diagnostics();
        self.native_downloads.cancel();
        self.pending_downloads = 0;
        self.capture_parse_rx = None;
        if matches!(self.result, LoginHostResult::Pending) {
            self.result = LoginHostResult::Closed;
        }
        // fix/jw-login-webview: 离开登录页时取消正在进行的抓取(Script
        // 分支的会话态与整帧抓取的 `frame_host` 状态机均收口), 与
        // 窗口句柄一并释放, 不留下一个仍在等结果的半截抓取。
        self.session.runtime_mut().cancel_capture();
        self.frame_host = None;
        self.webview = None;
        self.context = None;
    }

    pub fn result(&self) -> &LoginHostResult {
        if self.live_diagnostics.is_pending() {
            return &LoginHostResult::Pending;
        }
        &self.result
    }

    /// jw-login-retry 批次新增: 把 `FetchError`/`ParseError`/`EmptyCourses`
    /// 三类可重试终态的错误文案取走, 并把内部结果重置回 `Pending`——
    /// `webview`/`session`/事件与命令通道全部原样保留, 不消费 `self`,
    /// 调用方据此保持登录窗继续打开, 弹错误提示后允许用户再次点击发起
    /// 抓取(对位安卓 :291-295 `catch`/:1150 空学期分支只设 `errorMsg`、
    /// `stage` 原地不跳转的行为)。`Pending`/`Parsed`/`Closed` 三者不在本
    /// 方法职责内, 原样返回 `None`、不改动 `self.result`(`Parsed`/`Closed`
    /// 仍由调用方经 `into_result` 整体取走收口)。
    pub fn take_retryable_error(&mut self) -> Option<String> {
        if self.live_diagnostics.is_pending() {
            return None;
        }
        let message = retryable_error_message(&self.result)?;
        self.result = LoginHostResult::Pending;
        Some(message)
    }

    /// M-071 批次 0: 「导入此页」按钮去重闸查询面——对位
    /// `JwFetchBudget.captureId`(安卓侧同一字段, 非空即“仍在等一次抓取
    /// 结果”), 取自 `JwFetchRuntime::budget().capture_id()`, 不新增状态,
    /// 只是把已有字段暴露成布尔查询给绘制层用。
    pub fn is_capturing(&self) -> bool {
        self.session.runtime().budget().capture_id().is_some()
            || self.frame_host.is_some()
            || self.capture_parse_rx.is_some()
            || self.thu_capture.is_some()
    }

    /// jw-capture-behavior 批: 对位 JwWebViewLoginScreen.kt:464-470 第二行
    /// 导航提示按协议类型选字符串键的纯判定面——按 `school.type`(声明类型,
    /// 非识别出的协议类型)选, 供调用方(main.rs 唯一生产调用点)取参传给
    /// 绘制层, 本结构不持有任何字符串资源。
    pub fn capture_nav_hint_key(&self) -> &'static str {
        crate::render::jw_import_capture_bar::capture_nav_hint_key(
            self.session.runtime().school().ty.as_deref(),
        )
    }

    /// jw-capture-behavior 批: 对位 JwWebViewLoginScreen.kt:601-620——
    /// `onCapturePage` 在 `webViewRef == null` 与分享链接(`ChaoxingShare`,
    /// 该分支在拿到 fetchingMsg snackbar 之前已 return)两种情况下不弹
    /// "正在抓取"提示, 其余分支点击后一律弹一次。桌面只有已有登录窗才会
    /// 画出这条底栏(对位 webViewRef != null 的前提已满足), 本方法只复核
    /// 分享链接这一支, 与真实点击同一路由单源(`jw_capture_router::route`,
    /// 不重复实现判定)。返回真值时调用方应把这条提示推进桌面已有的提示条
    /// 通道(`ShellApp::show_import_message`)。
    pub fn should_announce_fetching(&self) -> bool {
        if self.config.is_some() && self.webview.is_none() {
            return false;
        }
        let school = self.session.runtime().school();
        let current_url = self.session.runtime().current_url();
        let decision = sleepy_jw::jw_capture_router::route(
            school.ty.as_deref(),
            current_url,
            school.enable_fetch,
            &school.url,
        );
        decision.route != sleepy_jw::jw_capture_router::CaptureRoute::ChaoxingShare
    }

    /// 断点 E: 取走终态结果, 宿主随之整体丢弃(登录 `WebView` 随 Drop 关闭,
    /// 对位安卓解析成功/失败/超时后关掉 `JwWebViewLoginScreen`)。调用方应先
    /// 用 `result()` 判定非 `Pending` 再调用本方法, 本方法不做该判定。
    pub fn into_result(mut self) -> LoginHostResult {
        self.cancel_diagnostics();
        self.result
    }

    /// 测试专用事件注入口: 模拟真实 WebView 的 handler/ipc 把一条
    /// `LoginShellEvent` push 进事件 sink, 供下一次 `pump` 消费——假窗口
    /// 场景下没有真实 `with_ipc_handler` 等回调, 测试借本方法等价驱动。
    #[cfg(test)]
    fn push_event_for_test(&self, event: LoginShellEvent) {
        self.events.lock().unwrap().push(event);
    }

    /// 测试专用: 等价于 `request_capture` 的 Frame 分支在"有真实 WebView"
    /// 时会做的事(代次 +1、构造 `frame_host`), 但跳过真实 `evaluate_
    /// script_with_callback` 调用——`new_without_window` 场景没有真实
    /// WebView, `request_capture` 本身在 Frame 分支会提前返回(见该方法
    /// 文档), 无法单测整帧抓取状态机本身; 本方法只补这一条无窗口缝,
    /// 不改变 `request_capture` 的生产语义。返回本轮代次号, 供测试构造
    /// `LoginShellEvent::FrameSnapshot(raw, generation)`。
    #[cfg(test)]
    fn begin_frame_capture_for_test(
        &mut self,
        declared_type: Option<&str>,
        current_url: &str,
    ) -> u32 {
        self.frame_generation = self.frame_generation.wrapping_add(1);
        let generation = self.frame_generation;
        self.frame_declared_type = declared_type.map(str::to_owned);
        let mut frame_host = JwFrameHost::new(self.now.clone(), &self.locale);
        let _ = frame_host.request_capture(declared_type, current_url);
        self.frame_host = Some(frame_host);
        generation
    }
}

/// UA 读取失败或空白时保留已知标识；不修改下载事件发生时的 Cookie 快照。
fn download_plan_with_user_agent(
    mut plan: super::cookies::DownloadFetchPlan,
    encoded_user_agent: &str,
) -> super::cookies::DownloadFetchPlan {
    if let Some(ua) = serde_json::from_str::<String>(encoded_user_agent)
        .ok()
        .filter(|ua| !ua.trim().is_empty())
    {
        plan.user_agent = Some(ua);
    }
    plan
}

/// 功能错误#5 抽出的纯决策, 供 `LoginHost::toggle_desktop_ua` 消费:
/// 重建成功时旧窗口该被丢弃、换上新句柄, 这里返回 `None` 让调用方
/// 不再持有它; 重建失败时旧窗口不能被丢弃, 返回 `Some(old_webview)`
/// 原样交还调用方。`context` 不参与成功/失败判断, 两条分支都原样
/// 放回——修复前的缺陷正是失败分支漏放了 `context`, 下一次切换因为
/// `LoginHost::context` 变成 `None` 就会在 `toggle_desktop_ua` 开头的
/// 五元组 `let...else` 直接短路 `return Ok(())`, 静默假装成功, 实际
/// 什么都没做。抽成泛型纯函数是为了不建真实窗口也能把两条分支都
/// 测到, 不止靠读代码判断这条规则有没有被改歪。
fn resolve_toggle_ua_outcome<Wv, Ctx, T, E>(
    old_webview: Wv,
    context: Ctx,
    rebuilt: Result<T, E>,
) -> (Option<Wv>, Ctx, Result<T, E>) {
    match rebuilt {
        Ok(ok) => (None, context, Ok(ok)),
        Err(err) => (Some(old_webview), context, Err(err)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_download_plan_uses_target_cookie_scope() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        let jar = Arc::new(reqwest::cookie::Jar::default());
        jar.add_cookie_str(
            "session=target; Path=/export; Secure",
            &reqwest::Url::parse("https://download.example.edu.cn/export/").unwrap(),
        );
        host.sep_jar = Some(Arc::new(Mutex::new(
            super::super::cookie_bridge::ReqwestCookieJar::new(jar),
        )));
        assert_eq!(
            host.native_download_plan("https://download.example.edu.cn/export/file")
                .cookie_header
                .as_deref(),
            Some("session=target")
        );
        assert!(host
            .native_download_plan("https://elsewhere.example.edu.cn/export/file")
            .cookie_header
            .is_none());
        assert!(host
            .native_download_plan("https://download.example.edu.cn/other/file")
            .cookie_header
            .is_none());
        assert!(host
            .native_download_plan("http://download.example.edu.cn/export/file")
            .cookie_header
            .is_none());
    }

    #[test]
    fn native_download_uses_webview_user_agent_without_changing_cookie_snapshot() {
        let host = LoginHost::new_without_window(fake_school(), || 0);
        let mut plan = host.native_download_plan("https://download.example.edu.cn/");
        plan.cookie_header = Some("session=snapshot".into());
        let plan = download_plan_with_user_agent(plan, r#""WebView default agent""#);
        assert_eq!(plan.user_agent.as_deref(), Some("WebView default agent"));
        assert_eq!(plan.cookie_header.as_deref(), Some("session=snapshot"));
        for raw in [r#"" ""#, "null", "invalid"] {
            assert_eq!(download_plan_with_user_agent(plan.clone(), raw), plan);
        }
    }

    #[test]
    fn download_started_event_reaches_native_budgeted_body_capture() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/export", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(3)))
                .unwrap();
            let mut request = [0; 4096];
            assert!(stream.read(&mut request).unwrap() > 0);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nfile")
                .unwrap();
        });
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.push_event_for_test(LoginShellEvent::DownloadStarted(
            url.clone(),
            "unused-download-path".into(),
        ));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let captured = loop {
            host.pump();
            if let Some(capture) = host.take_download_capture() {
                break capture;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "native download did not complete"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        server.join().unwrap();
        assert_eq!(captured.url, url);
        assert_eq!(captured.body.unwrap(), b"file");
        assert!(matches!(host.result(), LoginHostResult::Pending));
    }
    use crate::jw_login::shell::LoginShellEvent;
    use crate::render::strings::resolve_string;
    use std::cell::Cell;
    use std::collections::BTreeSet;
    use std::rc::Rc;

    /// clippy `type_complexity` 收口: 下面
    /// `refresh_submit_and_toggle_ua_all_clear_stale_frame_capture` 测试
    /// 要把 `refresh`/`submit_url`/`toggle_desktop_ua` 三个动作塞进同一个
    /// `Vec` 轮着跑, 动作类型本身(`fn(&mut LoginHost<fn() -> i64>)`)
    /// 和外面一层 `fn() -> i64` 时钟类型参数嵌在一起导致类型表达式过长。
    /// 这两个别名只是把同一个类型拆成两段命名, 不改变任何类型或行为。
    type TestHost = LoginHost<fn() -> i64>;
    type HostAction = fn(&mut TestHost);

    fn fake_school() -> School {
        School {
            url: "https://jw.example.edu.cn/".to_string(),
            ..School::default()
        }
    }

    fn fake_clock(now: Rc<Cell<i64>>) -> impl Fn() -> i64 + Clone {
        move || now.get()
    }

    fn wisedu_captured_json(capture_id: &str, ty_hint: &str) -> String {
        let _ = ty_hint;
        format!(
            r#"{{"ok":true,"captureId":"{capture_id}","data":"<html><body>jsxsd</body></html>","periods":[]}}"#
        )
    }

    #[test]
    fn host_starts_pending_with_no_window() {
        let host = LoginHost::new_without_window(fake_school(), || 0);
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    /// request_capture Script 分支(ChaoxingShare/Neu 桌面已有静态脚本)
    /// 不碰真实 WebView: 分派结果经命令通道排队为 EvaluateScript, `pump`
    /// 无真实 WebView 时原样 drain 丢弃(本测试只断言排队不 panic、不误
    /// 落终态结果——该分支不产出 `WiseduResult`/`Error`, 结果仍是
    /// `Pending`, 直到桥回传)。
    #[test]
    fn request_capture_neu_queues_script_without_window() {
        let mut school = fake_school();
        school.ty = Some("neu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1", "zh-CN")
            .expect("no real webview involved");
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    /// request_capture Frame 分支(桌面无对应脚本, 例如 nuit)
    /// 在无真实窗口场景下原样跳过, 不 panic、不误落终态结果。
    #[test]
    fn request_capture_falls_back_to_frame_without_window() {
        let mut school = fake_school();
        school.ty = Some("nuit".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1", "zh-CN")
            .expect("no-window frame fallback is a no-op");
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    /// sg_asset 分支(:671 `fetchFailedFmt.format("该校暂无拾光适配脚本")`)
    /// manifest 里没有该校任何条目时直接落 `FetchError`, 不落回 Frame
    /// (对位安卓"不悄悄落 outerHTML 抓取"的注释原意, 见
    /// `JwWebViewLoginScreen.kt:651-654`)。
    #[test]
    fn sg_asset_without_manifest_entry_reports_fetch_failed() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "一所清单里不存在的学校".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1", "zh-CN")
            .expect("sg_asset no-asset error path does not touch any real webview");
        assert_eq!(
            *host.result(),
            LoginHostResult::FetchError("抓取失败：该校暂无拾光适配脚本".to_string())
        );
    }

    /// sg_asset 分支候选恰好一个时直接装配 evaluate 脚本(不经 Frame),
    /// `CTGU`(三峡大学)在内嵌 manifest 里只有一个适配器。
    #[test]
    fn sg_asset_with_single_candidate_queues_assembled_script_without_window() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1", "zh-CN")
            .expect("sg_asset single-candidate path does not touch any real webview");
        assert_eq!(*host.result(), LoginHostResult::Pending);
        assert!(host.session.runtime().sg_session_id().is_some());
    }

    /// jw-sg-asset 第 4 步: 候选单一时构造即自动选中, 不开选择框
    /// (对位 :178-179 `restoreChoice` 单候选分支 + :882-884 判定体)。
    #[test]
    fn sg_asset_single_candidate_auto_selected_without_dialog() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let host = LoginHost::new_without_window(school, || 0);
        assert!(!host.sg_adapter_dialog_open);
        assert_eq!(host.sg_adapter_candidates.len(), 1);
        assert_eq!(
            host.session
                .runtime()
                .sg_adapter_choice()
                .map(|entry| entry.adapter_id.as_str()),
            Some("CTGU")
        );
    }

    /// jw-sg-asset 第 4 步: 候选多于一个且没有已存偏好时, 构造阶段即
    /// 判定需要立即弹选择框, 且未产生任何自动选择(对位 :882-884
    /// `sgAdapters.isNotEmpty() && sgAdapterChoice == null` 判定体,
    /// `东北大学`/NEU 在内嵌 manifest 里有本科/研究生两个适配器)。
    #[test]
    fn sg_asset_multiple_candidates_open_dialog_with_no_initial_choice() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "东北大学".to_string();
        let host = LoginHost::new_without_window(school, || 0);
        assert!(host.sg_adapter_dialog_open);
        assert_eq!(host.sg_adapter_candidates.len(), 2);
        assert_eq!(host.session.runtime().sg_adapter_choice(), None);
    }

    /// jw-sg-asset 第 4 步: 点导入时仍未选择, 重新弹出选择框, 本次不
    /// 抓取(对位 :655-658) —— `sg_session_id` 应保持未置位, 不产生任何
    /// 待注入脚本。
    #[test]
    fn sg_asset_capture_without_choice_reopens_dialog_and_skips_fetch() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "东北大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        // 先人工关闭构造阶段自动弹出的选择框, 模拟用户已把它划走的场景,
        // 核验"点导入"本身也会重新弹出, 不依赖构造阶段那一次。
        host.sg_adapter_dialog_open = false;
        host.request_capture("cap-1", "zh-CN")
            .expect("未选择分支不应触碰真实 webview");
        assert!(
            host.sg_adapter_dialog_open,
            "点导入时未选择应重新弹出选择框"
        );
        assert_eq!(*host.result(), LoginHostResult::Pending);
        assert!(
            host.session.runtime().sg_session_id().is_none(),
            "未选择分支不应发起任何抓取会话"
        );
    }

    /// jw-sg-asset 第 4 步: 确认选择后 —— 取消正在进行的抓取会话、
    /// 记下选择、产生导航请求(对位 :215-218 `chooseSgAdapter` 回调三步)。
    #[test]
    fn confirming_sg_adapter_selection_cancels_records_and_navigates() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "东北大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        assert!(host.sg_adapter_dialog_open);

        // 模拟一轮已在进行的(非 sg_asset)抓取会话, 核验确认选择时会
        // 先行取消它(对位 `cancelCapture`), 而不是留着旧会话不管。
        host.session.runtime_mut().evaluate_fetch_with_timeout(
            "void 0;",
            5_000,
            "stale-cap",
            false,
        );
        assert!(host.session.runtime().budget().capture_id().is_some());

        host.confirm_sg_adapter_selection(1); // 第二项: 研究生适配。

        assert!(
            host.session.runtime().budget().capture_id().is_none(),
            "确认选择应先取消正在进行的抓取会话"
        );
        let choice = host
            .session
            .runtime()
            .sg_adapter_choice()
            .expect("确认选择后应记下选中的适配器");
        assert_eq!(choice.adapter_id, "NEU_2");
        assert_eq!(
            host.pending_sg_navigation.as_deref(),
            Some("https://yjs.neu.edu.cn/"),
            "确认选择应产生导航请求, 打开所选项的 importUrl"
        );
    }

    /// jw-sg-asset 第 4 步: 确认后再次点导入应直接用选中的脚本抓取,
    /// 不再重新弹框(对位 :655-658 `selected` 非空分支)。
    #[test]
    fn sg_asset_capture_after_choice_uses_selected_script() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "东北大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        host.confirm_sg_adapter_selection(0); // 第一项: 本科适配。
        host.sg_adapter_dialog_open = false;

        host.request_capture("cap-2", "zh-CN")
            .expect("已选择分支不应触碰真实 webview");
        assert!(!host.sg_adapter_dialog_open, "已选择不应再重新弹框");
        assert_eq!(host.session.runtime().sg_session_id(), Some("cap-2"));
    }

    /// jw-sg-asset 第 5 步: 单候选学校(三峡大学, 构造阶段已自动选定),
    /// 第一次点导入应正常组装注入并置位 `sg_document_used`(对位
    /// :680-681)。
    #[test]
    fn sg_asset_first_capture_injects_script_and_marks_document_used() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        assert!(!host.sg_document_used);

        host.request_capture("cap-1", "zh-CN")
            .expect("单候选分支不应触碰真实 webview");
        assert!(host.sg_document_used, "组装成功应置位 sg_document_used");
        assert_eq!(host.session.runtime().sg_session_id(), Some("cap-1"));
    }

    /// jw-sg-asset 第 5 步: 同一页面第二次点导入不应再注入脚本, 而是
    /// 取消抓取、记一次重新加载、落一条提示——提示只能取一次(对位
    /// :662-666)。
    #[test]
    fn sg_asset_second_capture_on_same_page_reloads_instead_of_reinjecting() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);

        host.request_capture("cap-1", "zh-CN")
            .expect("第一次点导入不应触碰真实 webview");
        assert!(host.sg_document_used);

        host.request_capture("cap-2", "zh-CN")
            .expect("第二次点导入不应触碰真实 webview");
        assert_eq!(
            host.session.runtime().sg_session_id(),
            None,
            "第二次点导入不应再注入任何脚本"
        );
        assert!(host.pending_sg_reload, "第二次点导入应记一次重新加载");
        let notice = host.take_notice();
        assert!(notice.is_some(), "第二次点导入应落一条提示");
        assert!(host.take_notice().is_none(), "提示只能取一次, 再取应为空");
    }

    /// jw-sg-asset 第 5 步: 收到 `PageStarted` 后 `sg_document_used`
    /// 清零, 再点导入可以重新注入脚本(对位 :872 之后允许再次导入)。
    #[test]
    fn page_started_clears_document_used_and_allows_reinjection() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);

        host.request_capture("cap-1", "zh-CN")
            .expect("第一次点导入不应触碰真实 webview");
        assert!(host.sg_document_used);

        host.push_event_for_test(LoginShellEvent::PageStarted(
            "https://jw.example.edu.cn/reloaded".to_string(),
        ));
        host.pump();
        assert!(
            !host.sg_document_used,
            "PageStarted 应清零 sg_document_used"
        );

        host.request_capture("cap-2", "zh-CN")
            .expect("清零后再次点导入不应触碰真实 webview");
        assert_eq!(
            host.session.runtime().sg_session_id(),
            Some("cap-2"),
            "清零后应能重新注入脚本"
        );
    }

    /// jw-sg-asset 第 5 步: `PageStarted` 应取消正在进行的抓取
    /// (对位 `cancelCapture`), 不论抓取是否为 sg_asset 分支。
    #[test]
    fn page_started_cancels_in_progress_capture() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("void 0;", 5_000, "cap-1", false);
        assert!(host.session.runtime().budget().capture_id().is_some());

        host.push_event_for_test(LoginShellEvent::PageStarted(
            "https://jw.example.edu.cn/next".to_string(),
        ));
        host.pump();
        assert!(
            host.session.runtime().budget().capture_id().is_none(),
            "PageStarted 应取消正在进行的抓取"
        );
    }

    /// jw-sg-asset 第 5 步: 适配脚本选择框打开时收到 `PageStarted` 仍
    /// 应保持打开(安卓此处 `cancelCapture(dismissAdapter = false)`,
    /// 不关闭选择框)。
    #[test]
    fn page_started_keeps_adapter_dialog_open() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "东北大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        assert!(host.sg_adapter_dialog_open);

        host.push_event_for_test(LoginShellEvent::PageStarted(
            "https://jw.example.edu.cn/next".to_string(),
        ));
        host.pump();
        assert!(
            host.sg_adapter_dialog_open,
            "PageStarted 不应关闭适配脚本选择框"
        );
    }

    /// jw-sg-asset 第 5 步: 组装脚本失败(该校无拾光适配脚本)时不应
    /// 置位 `sg_document_used`。
    #[test]
    fn sg_asset_capture_assembly_failure_does_not_mark_document_used() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "不存在的学校".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        assert!(host.sg_adapter_candidates.is_empty());

        host.request_capture("cap-1", "zh-CN")
            .expect("无候选分支不应触碰真实 webview");
        assert!(matches!(host.result(), LoginHostResult::FetchError(_)));
        assert!(!host.sg_document_used, "组装失败不应置位 sg_document_used");
    }

    #[test]
    fn pump_before_any_fetch_request_is_noop() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.pump();
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    #[test]
    fn captured_wisedu_result_flows_through_capture_bridge_into_parsed_or_parse_error() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_captured_json(
            "cap-1", "qz",
        )));
        host.pump();
        // school.ty 未设置, HTML 也不含任何已知特征 → 协议判定失败,
        // 落 ParseError, 不是本文件瞎猜出来的 Parsed (断点 D 的"不做比
        // 安卓多的行为"锁)。
        assert!(matches!(host.result(), LoginHostResult::ParseError(_)));
    }

    #[test]
    fn captured_wisedu_result_with_known_protocol_hint_produces_parsed_or_parse_error_not_pending()
    {
        let mut host = LoginHost::new_without_window(
            School {
                url: "https://jw.example.edu.cn/jsxsd/".to_string(),
                ty: Some("qz".to_string()),
                ..School::default()
            },
            || 0,
        );
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_captured_json(
            "cap-1", "qz",
        )));
        host.pump();
        // 协议已判定为 qz, 但最小 HTML 没有真实课表结构 → parse_html_static
        // 自身应报错 (ParseError), 不会停在 Pending 上一步不前。
        assert!(!matches!(host.result(), LoginHostResult::Pending));
    }

    #[test]
    fn fetch_error_from_session_surfaces_as_fetch_error_result() {
        let now = Rc::new(Cell::new(0_i64));
        let clock = fake_clock(now.clone());
        let mut host = LoginHost::new_without_window(fake_school(), clock);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 1000, "cap-1", false);
        now.set(5000);
        host.pump();
        assert!(matches!(host.result(), LoginHostResult::FetchError(_)));
    }

    #[test]
    fn close_without_result_marks_closed() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.close();
        assert_eq!(*host.result(), LoginHostResult::Closed);
    }

    #[test]
    fn close_after_fetch_error_keeps_the_error_not_closed() {
        let now = Rc::new(Cell::new(0_i64));
        let clock = fake_clock(now.clone());
        let mut host = LoginHost::new_without_window(fake_school(), clock);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 1000, "cap-1", false);
        now.set(5000);
        host.pump();
        host.close();
        assert!(matches!(host.result(), LoginHostResult::FetchError(_)));
    }

    /// M-071 批次 0 契约(要做三): 用一份整帧抓取结果样本, 从「点击式」
    /// `WiseduResult` 桥事件一路走到"课程入库"前一步——`ParseResult.courses`
    /// 是 `dispatch_preview_outcome` 落库前直接消费的字段, 非空即证明链路
    /// 从桥事件到可入库课程全程打通(不新造测试基础设施, 复用既有
    /// `push_event_for_test`/`pump` 无窗口路径, 解析样本沿用
    /// `jw_login_parse_html_static.rs` 已核实的 `cnu` 声明式最小样本, 非
    /// 本文件新编)。
    #[test]
    fn capture_id_dedup_gate_matches_button_disabled_state() {
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        assert!(!host.is_capturing(), "未发起抓取前不应处于抓取中");
        host.request_capture("cap-dedup", "zh-CN")
            .expect("无窗口 Frame 兜底分支不应报错");
        // cnu 协议桌面无专用脚本模板, 落 Frame 分支; 本测试用
        // `new_without_window` 不带真实 WebView, `request_capture` 在
        // `self.webview` 为 `None` 时提前返回且不构造 `frame_host`(与
        // `pump` 对真实窗口的依赖一致), 故这里仍应是"未发起"。真实窗口
        // 场景下 Frame 分支现已由 `frame_host`(jw-login-retry 批次续作
        // 任务 1/2 新增)覆盖 `is_capturing()`, 见
        // `frame_dispatch_marks_is_capturing_until_result_arrives` 等
        // 下方新增测试, 不再是未接线的缺口。
        assert!(!host.is_capturing());
    }

    #[test]
    fn script_dispatch_marks_is_capturing_until_result_arrives() {
        let mut school = fake_school();
        school.ty = Some("neu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        assert!(!host.is_capturing());
        host.request_capture("cap-neu", "zh-CN")
            .expect("neu 桌面已有静态脚本, Script 分支无窗口不报错");
        assert!(
            host.is_capturing(),
            "Script 分支已 begin budget, 绘制层应据此置灰按钮"
        );
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_captured_json(
            "cap-neu", "neu",
        )));
        host.pump();
        assert!(
            !host.is_capturing(),
            "桥回传过门后预算应终结, 按钮应恢复可点"
        );
    }

    /// jw-capture-behavior 批: `capture_nav_hint_key` 三支选择与
    /// `jw_import_capture_bar::capture_nav_hint_key` 单源, 这里只核验接
    /// 线正确(读到 `school.ty`), 具体三支判据已在该模块自身测过。
    #[test]
    fn capture_nav_hint_key_reads_declared_school_type() {
        let mut thu_school = fake_school();
        thu_school.ty = Some("thu".to_string());
        let thu_host = LoginHost::new_without_window(thu_school, || 0);
        assert_eq!(thu_host.capture_nav_hint_key(), "jw_nav_hint_thu");

        let mut kingo_school = fake_school();
        kingo_school.ty = Some("kingo_new".to_string());
        let kingo_host = LoginHost::new_without_window(kingo_school, || 0);
        assert_eq!(kingo_host.capture_nav_hint_key(), "jw_nav_hint_kingo_new");

        let other_host = LoginHost::new_without_window(fake_school(), || 0);
        assert_eq!(other_host.capture_nav_hint_key(), "jw_nav_hint");
    }

    /// jw-capture-behavior 批: 分享链接分支不应弹"正在抓取"提示
    /// (对位 :601-620, `ChaoxingShare` 在拿到 fetchingMsg 之前已 return),
    /// 其余分支应弹。
    #[test]
    fn should_announce_fetching_is_false_only_for_chaoxing_share() {
        let mut share_school = fake_school();
        share_school.ty = Some("chaoxing_share".to_string());
        let share_host = LoginHost::new_without_window(share_school, || 0);
        assert!(!share_host.should_announce_fetching());

        let mut neu_school = fake_school();
        neu_school.ty = Some("neu".to_string());
        let neu_host = LoginHost::new_without_window(neu_school, || 0);
        assert!(neu_host.should_announce_fetching());

        // 按当前地址命中分享链接正则时同样不弹(路由判定不看选校 type)。
        let mut url_school = fake_school();
        url_school.ty = Some("neu".to_string());
        let mut url_host = LoginHost::new_without_window(url_school, || 0);
        url_host
            .session
            .runtime_mut()
            .set_current_url("https://kb.chaoxing.com/curriculum/share.html?a=1");
        assert!(!url_host.should_announce_fetching());
    }

    #[test]
    fn wisedu_result_bridge_reaches_insertable_courses() {
        let html = r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-cnu", false);
        let wisedu_json = serde_json::json!({
            "ok": true,
            "captureId": "cap-cnu",
            "data": html,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_json));
        host.pump();
        let capture = match host.into_result() {
            LoginHostResult::Parsed(capture) => *capture,
            other => panic!("应解析成功, 实际 {other:?}"),
        };
        let outcome =
            crate::screens::import::preview_chain::build_import_preview_from_capture(capture);
        match outcome {
            crate::screens::import::preview_chain::PreviewOutcome::Parsed(result) => {
                assert!(!result.courses.is_empty(), "样本应解析出至少一门课");
            }
            other => panic!("应产出 Parsed 预览(可入库), 实际 {other:?}"),
        }
    }

    #[test]
    fn pump_after_terminal_result_does_not_reset_to_pending() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_captured_json(
            "cap-1", "qz",
        )));
        host.pump();
        let after_first = host.result().clone();
        assert!(!matches!(after_first, LoginHostResult::Pending));
        // 再 pump 一次(没有新事件), 结果不应回退或变化。
        host.pump();
        assert_eq!(*host.result(), after_first);
    }

    /// 本批点名 classic_eams 端到端: 从生产入口 `request_capture`(经
    /// `jw_capture_dispatch` 路由, 与真实"导入此页"点击同一调用链)开始,
    /// 模拟 WebView 桥回传真实 `courseTableForStd!courseTable.action`
    /// 响应页(南开 b356e2349 同族骨架夹具, 夹具头注记标明数值来源及
    /// 合成说明), 一路走到 `capture_bridge` 解析落地, 断言具体课程的
    /// 名称、星期(day, 1=周一)、节次(start/end_node)、周次(week)。
    ///
    /// 核实 PR 104 疑点(总台账 jw-wisedu-seu 第 3 条): 安卓
    /// `JwClassicEamsParser.kt:83-96`(`generateCourseList`)对同一块
    /// `TaskActivity` 先 `mergeConsecutiveNodes` 合并连堂节次, 再对
    /// `task.weeks`(`bitmapToWeeks`, :250-252, 位图逐位展开, 不合段)
    /// 逐周 `for` 循环各自 `out += JwCourse(...)`, 单周一条; 代码里未见
    /// 任何按周合并/去重步骤(`JwImportActivity.kt` 入库段同样逐条
    /// `CourseEntity` 插入, 未见合并), 高等代数 B 第 1-10 周样本在安卓
    /// 侧最终是 10 行, 不是合并成一行——与下方 `gdds.len() == 10` 一致,
    /// 桌面解析/预览/入库三阶段均未发现合并逻辑, 本条结论: 一致, 无需改。
    #[test]
    fn classic_eams_production_entry_reaches_parsed_course_fields() {
        let fixture_html = std::fs::read_to_string(format!(
            "{}/../../tests/fixtures/android/jw/fixtures/classic_eams/nankai-course-table-action.html",
            env!("CARGO_MANIFEST_DIR")
        ))
        .expect("fixture nankai-course-table-action.html 必须存在");
        // 该页本身就是"new TaskActivity(" 成功判据命中的响应体, 对位
        // CLASSIC_EAMS_FETCH_JS §④ POST 成功分支直接把 res.text 整页原样
        // 塞进 data 字段回传, 本测试同样原样整页塞入, 不额外加工。
        assert!(fixture_html.contains("new TaskActivity("));
        let school = School {
            name: "南开大学".to_string(),
            url: "https://eamis.nankai.edu.cn/eams/courseTableForStd.action".to_string(),
            ty: Some("classic_eams".to_string()),
            enable_fetch: true,
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        // 生产入口: 与真实"导入此页"点击同一调用链, 路由判定
        // classic_eams && enable_fetch → Script 分支, 落地 budget(capture_id)。
        host.request_capture("cap-ke", "zh-CN")
            .expect("classic_eams script 分支不碰真实 WebView");
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-ke",
            "data": fixture_html,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "classic_eams");
        // 夹具头注记: block3 index=42, unitCount=12 → day=(42/12)+1=4(周四),
        // node=(42%12)+1=7, 位图(index 0 占位跳过, 第 i 位为第 i 周)单周 20。
        let zxyzc = parsed
            .courses
            .iter()
            .find(|c| c.name == "形势与政策(100303G3)")
            .expect("形势与政策(100303G3) 必须解析出");
        assert_eq!(zxyzc.day, 4, "周四");
        assert_eq!((zxyzc.start_node, zxyzc.end_node), (7, 7), "单节");
        assert_eq!((zxyzc.start_week, zxyzc.end_week), (20, 20), "单周 20");
        assert_eq!(zxyzc.room, "主楼-报告厅");
        assert_eq!(zxyzc.teacher, "陈老师");
        // 夹具头注记: block2 index=1*12+4=16 → day=2(周二), node=5,
        // 位图连续周 1..=10(10 周)。
        let gdds: Vec<_> = parsed
            .courses
            .iter()
            .filter(|c| c.name == "高等代数B(100202G2)")
            .collect();
        assert_eq!(gdds.len(), 10, "位图 10 个 1 → 10 行, 一行一周");
        assert!(gdds
            .iter()
            .all(|c| c.day == 2 && c.start_node == 5 && c.end_node == 5));
        let weeks: BTreeSet<i32> = gdds.iter().map(|c| c.start_week).collect();
        assert_eq!(weeks, (1..=10).collect::<BTreeSet<i32>>());
    }

    /// 总台账 jw-wisedu-seu: wisedu 端到端, 生产入口 `request_capture`
    /// (TYPE_WISEDU 分支直接 evaluate `WISEDU_FETCH_JS` 原文)。合成样本
    /// (当前未找到真实 wisedu 抓包存档, 字段名/容器取自
    /// `JwWiseduParser.kt`/`parsers::wisedu::generate_with` 已核实逻辑,
    /// 非凭空编造, 下方注明合成)。SKZC 经 `parsers::chaoxing::week_runs`
    /// 合段: 连续周合并成一条(type=0); 恒差 2 的稀疏位图合并成一条
    /// 单/双周区间(type=1/2), 不是逐周展开。
    #[test]
    fn wisedu_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "测试大学".to_string(),
            url: "https://jw.example.edu.cn/login".to_string(),
            ty: Some("wisedu".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-wisedu", "zh-CN")
            .expect("wisedu Script 分支不碰真实 WebView");
        let data = r#"{
          "datas": { "xskcb": { "rows": [
            {"KCM":"高等数学","SKJS":"张老师","JASMC":"一教101","SKXQ":"2","KSJC":"3","JSJC":"4","SKZC":"1111111111111111"},
            {"KCM":"大学英语","SKJS":"李老师","JASMC":"二教205","SKXQ":"5","KSJC":"1","JSJC":"2","SKZC":"1010101010"}
          ] } }
        }"#;
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-wisedu",
            "data": data,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "wisedu");
        assert_eq!(
            parsed.courses.len(),
            2,
            "week_runs 合段: 每门课的位图各自合并成一条记录"
        );

        let math = parsed
            .courses
            .iter()
            .find(|c| c.name == "高等数学")
            .expect("高等数学 必须解析出");
        assert_eq!(math.day, 2, "星期二");
        assert_eq!((math.start_node, math.end_node), (3, 4));
        assert_eq!((math.start_week, math.end_week), (1, 16));
        assert_eq!(math.course_type, 0, "连续区间无单双周标记");
        assert_eq!(math.room, "一教101");
        assert_eq!(math.teacher, "张老师");

        let eng = parsed
            .courses
            .iter()
            .find(|c| c.name == "大学英语")
            .expect("大学英语 必须解析出");
        assert_eq!(eng.day, 5, "星期五");
        assert_eq!((eng.start_node, eng.end_node), (1, 2));
        assert_eq!((eng.start_week, eng.end_week), (1, 9));
        assert_eq!(eng.course_type, 1, "首周为 1(奇) → 单周标记");
    }

    /// 总台账 jw-wisedu-seu: seu 端到端, 生产入口 `request_capture`
    /// (TYPE_SEU 分支对 `WISEDU_FETCH_JS` 做两处替换, 脚本来自
    /// `parsers::seu_capture::script_for`)。解析侧走 `JwSeuParser`
    /// (`parsers::seu`, 与 wisedu 不同解析器), 合成样本(未找到真实 seu
    /// 抓包存档, 字段名取自 `JwSeuParser.kt`/`parsers::seu::generate`
    /// 已核实逻辑)。SKZC 全 0/1 非空才当位图, 连续周经
    /// `parse_week_bitmap` 合并成一条记录。
    #[test]
    fn seu_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "测试大学".to_string(),
            url: "https://jw.example.edu.cn/login".to_string(),
            ty: Some("seu".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-seu", "zh-CN")
            .expect("seu Script 分支不碰真实 WebView");
        // 与 wisedu 用同一脚本常量族但不是同一字节序列(两处替换已生效)。
        let data = r#"{
          "datas": { "xskcb": { "rows": [
            {"KCM":"信号与系统","SKJS":"王老师","JASMC":"九龙湖E1-101","SKXQ":"3","KSJC":"5","JSJC":"6","SKZC":"0111111111000000000000","ZCMC":"2-10周"}
          ] } }
        }"#;
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-seu",
            "data": data,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "seu");
        assert_eq!(
            parsed.courses.len(),
            1,
            "parse_week_bitmap 连续周合并成一条记录"
        );
        let course = &parsed.courses[0];
        assert_eq!(course.name, "信号与系统");
        assert_eq!(course.day, 3, "星期三");
        assert_eq!((course.start_node, course.end_node), (5, 6));
        assert_eq!((course.start_week, course.end_week), (2, 10));
        assert_eq!(course.course_type, 0, "连续区间无单双周标记");
        assert_eq!(course.room, "九龙湖E1-101");
        assert_eq!(course.teacher, "王老师");
    }

    /// seu 与 wisedu 走不同脚本常量: request_capture 内部按
    /// jw_capture_dispatch 路由分派, 不应混用同一脚本字节序列(两分支
    /// 逐一单测见 jw_capture_dispatch, 这里在 LoginHost 生产入口层面复核)。
    #[test]
    fn seu_and_wisedu_dispatch_different_scripts_from_production_entry() {
        assert_ne!(
            sleepy_jw::parsers::wisedu::FETCH_JS,
            sleepy_jw::parsers::seu_capture::FETCH_JS
        );
    }

    /// jw-login-retry 批次(要做一): 抓取超时(`FetchError`)对位安卓
    /// :291-295 `catch` 分支——`take_retryable_error` 只取文案, 内部结果
    /// 回退 `Pending`, 预算早已随 `cancel_capture` 清空
    /// (`jw_fetch_runtime::tick` 既有行为), 用户应能立即发起新一轮抓取,
    /// 而不是像订正前那样被 `main.rs` 的 `into_result` 整体丢弃宿主。
    #[test]
    fn fetch_error_can_be_retried_without_dropping_the_host() {
        let now = Rc::new(Cell::new(0_i64));
        let clock = fake_clock(now.clone());
        let mut school = fake_school();
        school.ty = Some("neu".to_string());
        let mut host = LoginHost::new_without_window(school, clock);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 1000, "cap-1", false);
        now.set(5000);
        host.pump();
        assert!(matches!(host.result(), LoginHostResult::FetchError(_)));
        let message = host.take_retryable_error();
        assert!(message.is_some(), "超时文案应被取走供绘制层弹窗");
        assert_eq!(
            *host.result(),
            LoginHostResult::Pending,
            "内部结果应回退 Pending 以便继续 pump"
        );
        assert!(!host.is_capturing(), "超时已清预算, 按钮应早已恢复可点");
        host.request_capture("cap-2", "zh-CN")
            .expect("neu 桌面已有静态脚本, 重试请求不应报错");
        assert!(host.is_capturing(), "重新点击应能发起新一轮抓取");
    }

    /// jw-login-retry 批次(要做一, 协议/解析失败支线): `ParseError`
    /// 同样走 `take_retryable_error`, 文案沿用既有 `jw_parse_failed` +
    /// `jw_parse_failed_hint` 两段拼接(对位 :1251), 不比安卓多退回选校页。
    #[test]
    fn parse_error_can_be_retried_without_dropping_the_host() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        // school.ty 未设置, html 不含任何已知特征 → 协议判定失败 → ParseError。
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_captured_json(
            "cap-1", "qz",
        )));
        host.pump();
        assert!(matches!(host.result(), LoginHostResult::ParseError(_)));
        let message = host.take_retryable_error().expect("解析失败文案应被取走");
        assert!(
            message.contains(&resolve_string("jw_parse_failed_hint")),
            "文案应包含安卓 :1251 同款提示段"
        );
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    /// Android :1166-1187：零课程显示分类诊断，停在登录页且仍能重试。
    #[test]
    fn empty_courses_is_detected_and_retryable() {
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-empty", false);
        let wisedu_json = serde_json::json!({
            "ok": true,
            "captureId": "cap-empty",
            "data": "<html><body>没有任何课程表格</body></html>",
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_json));
        host.pump();
        // Android DiagMapper + values-zh-rCN:1066：有原文且无容器应给诊断。
        let expected = " 页面未找到课表容器,可能仍在加载或教务系统已升级";
        assert_eq!(
            *host.result(),
            LoginHostResult::FetchError(expected.to_string())
        );
        assert_eq!(host.take_retryable_error(), Some(expected.to_string()));
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    /// jw-login-retry 批次: `Parsed`/`Closed` 两条既有收口路径不受
    /// `take_retryable_error` 影响——不是可重试结局, 原样返回 `None`,
    /// 内部结果不被重置, 仍由 `main.rs` 经 `into_result` 整体取走。
    #[test]
    fn parsed_and_closed_are_not_retryable() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.close();
        assert_eq!(*host.result(), LoginHostResult::Closed);
        assert_eq!(host.take_retryable_error(), None);
        assert_eq!(*host.result(), LoginHostResult::Closed);

        let html = r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-cnu", false);
        let wisedu_json = serde_json::json!({
            "ok": true,
            "captureId": "cap-cnu",
            "data": html,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_json));
        host.pump();
        assert!(matches!(host.result(), LoginHostResult::Parsed(_)));
        assert_eq!(host.take_retryable_error(), None);
        assert!(matches!(host.result(), LoginHostResult::Parsed(_)));
    }

    /// jw-login-retry 批次(要做四): 整条"失败 → 宿主仍在 → 再次抓取 →
    /// 成功入库"链路——订正前 `main.rs` 在拿到第一次的 `FetchError` 后
    /// 立刻 `into_result` 整体丢弃 `host`, 第二次点击已无 `jw_login_host`
    /// 可用(字段为 `None`), 不可能发生 `request_capture` 调用更不可能
    /// 成功入库; 订正后同一个 `host` 实例上先后经历一次超时失败、一次
    /// 成功抓取, 证明 `take_retryable_error` 确实保留了会话可继续推进。
    #[test]
    fn host_survives_one_failure_then_succeeds_on_retry() {
        let now = Rc::new(Cell::new(0_i64));
        let clock = fake_clock(now.clone());
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, clock);

        // 第一次: 超时失败。
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 1000, "cap-1", false);
        now.set(5000);
        host.pump();
        assert!(matches!(host.result(), LoginHostResult::FetchError(_)));
        assert!(host.take_retryable_error().is_some());
        assert_eq!(
            *host.result(),
            LoginHostResult::Pending,
            "宿主应仍可继续推进"
        );

        assert!(!host.is_capturing(), "超时预算应已清理");
        assert!(host.session.runtime().budget().capture_id().is_none());
        assert!(host.frame_host.is_none());
        assert!(host.capture_record.is_none());

        // 第二次仍只启动一次合成 Script 采集，与下方 WiseduResult 对应。
        // 无窗口 CNU 的 request_capture 会走 Frame 并同步拒绝；先调用它
        // 再直接启动 Script 预算会混合两条入口，留下尚未消费的宿主错误。
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-2", false);
        assert_eq!(*host.result(), LoginHostResult::Pending);
        assert_eq!(host.session.runtime().budget().capture_id(), Some("cap-2"));
        assert!(host.frame_host.is_none());

        // 上一轮迟到的空结果不能完成 cap-2，也不能触发空内容错误回退。
        host.push_event_for_test(LoginShellEvent::WiseduResult(
            serde_json::json!({
                "ok": true,
                "captureId": "cap-1",
                "data": "",
                "periods": [],
            })
            .to_string(),
        ));
        host.pump();
        assert_eq!(*host.result(), LoginHostResult::Pending);
        assert_eq!(host.session.runtime().budget().capture_id(), Some("cap-2"));
        assert!(host.capture_record.is_none());
        let html = r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
        let wisedu_json = serde_json::json!({
            "ok": true,
            "captureId": "cap-2",
            "data": html,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_json));
        host.pump();
        let capture = match host.into_result() {
            LoginHostResult::Parsed(capture) => *capture,
            other => panic!("重试后应解析成功, 实际 {other:?}"),
        };
        let outcome =
            crate::screens::import::preview_chain::build_import_preview_from_capture(capture);
        match outcome {
            crate::screens::import::preview_chain::PreviewOutcome::Parsed(result) => {
                assert!(!result.courses.is_empty(), "重试成功应至少入库一门课");
            }
            other => panic!("重试后应产出 Parsed 预览(可入库), 实际 {other:?}"),
        }
    }

    fn frame_snapshot_json(html: &str) -> String {
        serde_json::json!({
            "ok": true,
            "url": "https://jw.example.edu/",
            "depth": 8,
            "frames": [{
                "name": "(top)",
                "src": "https://jw.example.edu/",
                "depth": 0,
                "path": [],
                "html": html,
                "blocked": "",
            }],
        })
        .to_string()
    }

    /// jw-login-retry 批次续作任务 1: Frame 分支现在覆盖 `is_capturing()`
    /// (对位整帧抓取"进行中"), 到达终局(无论成功还是协议/解析失败)后
    /// 收口回 `false`——按钮不会在抓到 html 之后仍然卡在置灰态。含锚点
    /// (`id="Table1"`)的页面足以让 `select_best_frame` 判 OK/立刻交付
    /// (不进入重试), 协议判定/解析本身是否成功不是本测试要锁的东西
    /// (那是 `capture_bridge`/`parsers_wiring` 的职责, 与既有
    /// `captured_wisedu_result_with_known_protocol_hint_produces_parsed_or_parse_error_not_pending`
    /// 同一口径: 只断言"不再是 Pending"、不猜具体终态变体)。
    #[test]
    fn frame_branch_marks_is_capturing_and_clears_on_delivery() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        assert!(!host.is_capturing());
        let generation = host.begin_frame_capture_for_test(None, "https://jw.example.edu/");
        assert!(host.is_capturing(), "发起整帧抓取后应处于抓取中");
        let html = "<table><tr><td id=\"Table1\">高等数学</td></tr></table>";
        host.push_event_for_test(LoginShellEvent::FrameSnapshot(
            frame_snapshot_json(html),
            generation,
        ));
        host.pump();
        assert!(!host.is_capturing(), "交付后不应再处于抓取中");
        assert!(
            !matches!(host.result(), LoginHostResult::Pending),
            "含锚点页面应已判定 OK 并交付, 不应停在 Pending, 实际 {:?}",
            host.result()
        );
    }

    /// jw-login-retry 批次续作任务 1: 空壳帧按基线间隔(1500ms)重试 3 次,
    /// 第 4 次仍空壳才 GIVE_UP——本测试走到底, 确认最终文案已按任务 4
    /// 的六态映射落 `jw_err_iframe_nav_pending`(不是原始"重试 N 次"串),
    /// 且 `is_capturing()` 随之恢复 `false`(按钮不会一直置灰)。
    #[test]
    fn frame_branch_retries_then_gives_up_and_unlocks_button() {
        use crate::jw_login::frames::CAPTURE_RETRY_INTERVAL_MS;
        let now = Rc::new(Cell::new(0_i64));
        let clock = fake_clock(now.clone());
        let mut school = fake_school();
        school.ty = None;
        let mut host = LoginHost::new_without_window(school, clock);
        let generation = host.begin_frame_capture_for_test(None, "https://jw.example.edu/");
        let blank_shell = frame_snapshot_json("");
        for _ in 0..3 {
            host.push_event_for_test(LoginShellEvent::FrameSnapshot(
                blank_shell.clone(),
                generation,
            ));
            host.pump();
            assert!(host.is_capturing(), "仍在重试预算内, 不应提前收口");
            now.set(now.get() + CAPTURE_RETRY_INTERVAL_MS as i64);
            host.pump(); // 到期重发同一脚本 (tick_frame_retry)。
        }
        host.push_event_for_test(LoginShellEvent::FrameSnapshot(blank_shell, generation));
        host.pump();
        assert!(
            !host.is_capturing(),
            "GIVE_UP 后按钮应恢复可点, 不会一直置灰"
        );
        match host.result() {
            LoginHostResult::FetchError(message) => {
                assert_eq!(
                    *message,
                    crate::render::strings::resolve_string_locale(
                        "jw_err_iframe_nav_pending",
                        "zh-CN"
                    )
                );
            }
            other => panic!("GIVE_UP 应落 FetchError, 实际 {other:?}"),
        }
    }

    /// jw-login-retry 批次续作任务 2: 迟到的旧代 `FrameSnapshot` 不应被
    /// 当成新一代抓取的结果——第一代走到 GIVE_UP 收口后, 立即发起第二代;
    /// 随后第一代的迟到回调到达, 必须被原样丢弃, 不得覆盖第二代状态。
    #[test]
    fn frame_branch_discards_stale_generation_snapshot() {
        let mut school = fake_school();
        school.ty = None;
        let mut host = LoginHost::new_without_window(school, || 0);
        let gen1 = host.begin_frame_capture_for_test(None, "https://jw.example.edu/");
        // 直接灌一条 WRONG_PAGE 样本让第一代立刻终态收口(无锚点长页)。
        let portal_html = "<html><body><div>门户应用列表页, 没有任何课表容器锚点, 内容足够长不怕空壳判定</div></body></html>";
        host.push_event_for_test(LoginShellEvent::FrameSnapshot(
            frame_snapshot_json(portal_html),
            gen1,
        ));
        host.pump();
        assert!(!host.is_capturing());
        let first_result = host.result().clone();
        assert!(matches!(first_result, LoginHostResult::FetchError(_)));
        // 用户看到错误提示后关闭弹窗(对位 take_retryable_error), 再次点击
        // 发起第二代。
        assert!(host.take_retryable_error().is_some());
        let gen2 = host.begin_frame_capture_for_test(None, "https://jw.example.edu/");
        assert_ne!(gen1, gen2, "重新发起应是新代次");
        // 第一代的迟到回调(即使携带"看起来能成功交付"的课表 html)到达。
        let success_html = r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
        host.push_event_for_test(LoginShellEvent::FrameSnapshot(
            frame_snapshot_json(success_html),
            gen1,
        ));
        host.pump();
        assert!(
            host.is_capturing(),
            "迟到的旧代结果不应被当成第二代结果, 第二代应仍在等待"
        );
        assert_eq!(
            *host.result(),
            LoginHostResult::Pending,
            "迟到的旧代回调不应把 Pending 的第二代推成终态"
        );
    }

    /// Android :1161-1164/:1179-1181：THU 正跳过计数的提示优先于空课后备。
    #[test]
    fn thu_skipped_count_precedes_generic_empty_semester_fallback() {
        let attempts = vec![(
            "thu",
            sleepy_jw::registry::ParserOutput {
                courses: Vec::new(),
                confidence: 0,
                matched_features: vec!["thu:skipped-unsupported=2".to_owned()],
                exception: None,
            },
        )];
        let message = crate::screens::import::thu_warning::thu_parser_warning(
            Some("thu"),
            &attempts,
            "zh-CN",
        );
        assert_eq!(
            message,
            Some(
                crate::render::strings::resolve_string_locale("jw_thu_skipped_courses", "zh-CN")
                    .replacen("%1$d", "2", 1)
            ),
            "THU 跳过计数非零时应优先于通用空学期兜底文案"
        );
        assert_eq!(
            crate::screens::import::thu_warning::thu_parser_warning(Some("thu"), &[], "zh-CN"),
            None,
            "无跳过计数(或非 THU)时不应产出覆盖文案, 由调用方落通用兜底"
        );
    }

    /// jw-sg-asset 第 4 步点名: 从生产入口 `request_capture`(sg_asset
    /// 单候选分支, 三峡大学在内嵌 manifest 只有一个适配器, 与
    /// `sg_asset_with_single_candidate_queues_assembled_script_without_window`
    /// 同一候选)走完整条单选弹窗路: 收到
    /// `showSingleSelection`(`SgInteraction` 桥事件)请求 → 界面状态
    /// 出现(`active_request()` 现出 `Selection` 与两个候选课表文案,
    /// 对位安卓单选 `AlertDialog` 弹出)→ 用户选中并确认(`click_item`+
    /// `click_positive`, 即 `paint_sg_interaction_dialog` 每帧据用户
    /// 点击回写的同一组接口)→ 待注入脚本(`respond`)里带正确答案索引
    /// → 确认回执(`SgInteractionAcknowledged` accepted=true)弹窗收起 →
    /// 再收到最终课表结果(`WiseduResult`, sg_asset 信封外层直传
    /// `coursesJson` 数组, 不含 `sgConfig` 字段, 即 :320-321 `else`
    /// 分支直传 rawData)并解析成具体课程, 断言名称/星期/节次/周次
    /// (样本为合成夹具, 字段取值对位 `JwSgAssetParser.kt`
    /// `generateCourseList` 单段连续周次收拢成一条记录的既有行为, 本测试
    /// 不新编解析规则)。
    #[test]
    fn sg_asset_single_selection_production_entry_resolves_specific_course() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-sg", "zh-CN")
            .expect("sg_asset 单候选分支无窗口不应报错");
        assert_eq!(host.session.runtime().sg_session_id(), Some("cap-sg"));

        let request = serde_json::json!({
            "sessionId": "cap-sg",
            "requestId": 1,
            "kind": "singleSelection",
            "title": "选择课表",
            "content": "检测到多份课表, 请选择",
            "confirmText": "确定",
            "tip": "",
            "defaultText": "",
            "items": ["高等代数B(1)", "高等代数B(2)"],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::SgInteraction(request));
        host.pump();

        // 界面状态出现: 待答请求现出单选项与两个候选文案。
        let active = host
            .session
            .runtime()
            .sg_interaction()
            .active_request()
            .cloned()
            .expect("单选请求入队后应立即展示");
        assert_eq!(active.kind, SgInteractionKind::Selection);
        assert_eq!(active.items, vec!["高等代数B(1)", "高等代数B(2)"]);
        assert_eq!(*host.result(), LoginHostResult::Pending);

        // 用户选中第 0 项并确认, 对位 paint_sg_interaction_dialog 每帧
        // 回写的同一组接口(click_item/click_positive)。
        {
            let interaction = host.session.runtime_mut().sg_interaction_mut();
            interaction.click_item(0);
            interaction.click_positive();
        }
        let scripts = host.session.runtime().sg_interaction().scripts().to_vec();
        assert_eq!(
            scripts.last().map(String::as_str),
            Some(
                format!(
                    "window.SleepySgShim.respond({},1,1,0);",
                    sleepy_jw::parsers::sg_bridge::quote("cap-sg")
                )
                .as_str()
            ),
            "待注入脚本应带正确答案索引 0"
        );

        // 确认回执(宿主脚本桥真实会回传), 弹窗收起。
        let ack = serde_json::json!({
            "sessionId": "cap-sg",
            "requestId": 1,
            "attemptId": 1,
            "accepted": true,
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::SgInteractionAcknowledged(ack));
        host.pump();
        assert!(
            host.session
                .runtime()
                .sg_interaction()
                .active_request()
                .is_none(),
            "确认回执后弹窗应收起"
        );
        assert_eq!(*host.result(), LoginHostResult::Pending);

        // 最终课表结果: sg_asset 信封在无 sgConfig 时直传 rawData
        // (:320-321), 本样本为合成夹具, 单段连续周次(1-10)收拢成一条
        // 记录对位 JwSgAssetParser.kt generateCourseList 既有行为。
        let courses_json = serde_json::json!([
            {
                "name": "高等代数B",
                "day": 2,
                "startSection": 3,
                "endSection": 4,
                "weeks": [1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
                "teacher": "张三",
                "position": "A101",
            }
        ])
        .to_string();
        let wisedu_json = serde_json::json!({
            "ok": true,
            "captureId": "cap-sg",
            "data": courses_json,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_json));
        host.pump();
        let capture = match host.into_result() {
            LoginHostResult::Parsed(capture) => *capture,
            other => panic!("应解析成功, 实际 {other:?}"),
        };
        let outcome =
            crate::screens::import::preview_chain::build_import_preview_from_capture(capture);
        let result = match outcome {
            crate::screens::import::preview_chain::PreviewOutcome::Parsed(result) => result,
            other => panic!("应产出 Parsed 预览(可入库), 实际 {other:?}"),
        };
        assert_eq!(result.courses.len(), 1, "单段连续周次应收拢成一条记录");
        let course = &result.courses[0];
        assert_eq!(course.course_name, "高等代数B");
        assert_eq!(course.day, 2);
        assert_eq!(course.start_node, 3);
        assert_eq!(course.end_node(), 4);
        assert_eq!(course.start_week, 1);
        assert_eq!(course.end_week, 10);
    }

    /// showAlert 确认: 对位安卓 `AlertDialog` 的单按钮确认, `submit`
    /// 对 `Kind::Alert` 恒回传 `RespondValue::Bool(true)`。
    #[test]
    fn sg_asset_alert_confirm_production_entry_queues_true_reply() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-sg", "zh-CN")
            .expect("sg_asset 单候选分支无窗口不应报错");

        let request = serde_json::json!({
            "sessionId": "cap-sg",
            "requestId": 7,
            "kind": "alert",
            "title": "提示",
            "content": "本校需要额外确认",
            "confirmText": "知道了",
            "tip": "",
            "defaultText": "",
            "items": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::SgInteraction(request));
        host.pump();
        assert_eq!(
            host.session
                .runtime()
                .sg_interaction()
                .active_request()
                .map(|r| r.kind),
            Some(SgInteractionKind::Alert)
        );

        host.session
            .runtime_mut()
            .sg_interaction_mut()
            .click_positive();
        let scripts = host.session.runtime().sg_interaction().scripts().to_vec();
        assert_eq!(
            scripts.last().map(String::as_str),
            Some(
                format!(
                    "window.SleepySgShim.respond({},7,1,true);",
                    sleepy_jw::parsers::sg_bridge::quote("cap-sg")
                )
                .as_str()
            )
        );
    }

    /// showPrompt 输入与校验失败: 用户输入文本后确认, 脚本带上输入原文
    /// (`RespondValue::Text`); 适配脚本里的 validator 在页面侧执行,
    /// 宿主只经既有 `SgInteractionAcknowledged`(accepted=false)通道收到
    /// 校验失败回执, 错误文案落 `error_text`/`error_visible`, 弹窗保留
    /// 等待重新提交(对位基线 :167-178 accepted=false 分支, 不重开新请求)。
    #[test]
    fn sg_asset_prompt_input_and_validation_failure_production_entry() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-sg", "zh-CN")
            .expect("sg_asset 单候选分支无窗口不应报错");

        let request = serde_json::json!({
            "sessionId": "cap-sg",
            "requestId": 3,
            "kind": "prompt",
            "title": "请输入学号",
            "content": "",
            "confirmText": "确定",
            "tip": "学号",
            "defaultText": "",
            "items": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::SgInteraction(request));
        host.pump();
        assert_eq!(
            host.session
                .runtime()
                .sg_interaction()
                .active_request()
                .map(|r| r.kind),
            Some(SgInteractionKind::Prompt)
        );

        {
            let interaction = host.session.runtime_mut().sg_interaction_mut();
            interaction.set_input_text("202012345");
            interaction.click_positive();
        }
        let scripts = host.session.runtime().sg_interaction().scripts().to_vec();
        assert_eq!(
            scripts.last().map(String::as_str),
            Some(
                format!(
                    "window.SleepySgShim.respond({},3,1,{});",
                    sleepy_jw::parsers::sg_bridge::quote("cap-sg"),
                    sleepy_jw::parsers::sg_bridge::quote("202012345"),
                )
                .as_str()
            ),
            "待注入脚本应带用户输入原文"
        );

        // 适配脚本里的 validator 校验失败回执。
        let ack = serde_json::json!({
            "sessionId": "cap-sg",
            "requestId": 3,
            "attemptId": 1,
            "accepted": false,
            "error": "学号格式不正确",
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::SgInteractionAcknowledged(ack));
        host.pump();
        let interaction = host.session.runtime().sg_interaction();
        assert!(
            interaction.active_request().is_some(),
            "校验失败应保留弹窗等待重新提交, 不应收起"
        );
        assert!(interaction.error_visible());
        assert_eq!(interaction.error_text(), "学号格式不正确");
        assert!(
            interaction.positive_enabled(),
            "校验失败回执后应解除 submitting, 确认键恢复可点"
        );
        host.sync_sg_dialog_state("en");
        let visible = host.sg_dialog_state.as_ref().unwrap();
        assert_eq!(visible.error_text, "学号格式不正确");
        assert!(visible.error_visible);
        assert!(!visible.submitting);
        assert_eq!(visible.input_text, "202012345");
    }

    #[test]
    fn sg_rejected_ack_localizes_fallback_and_syncs_retry_state() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 120_000, "session", true);
        host.push_event_for_test(LoginShellEvent::SgInteraction(
            r#"{"sessionId":"session","requestId":1,"kind":"prompt","defaultText":"first"}"#.into(),
        ));
        host.pump();
        host.sync_sg_dialog_state("en");
        host.session
            .runtime_mut()
            .sg_interaction_mut()
            .click_positive();
        host.sync_sg_dialog_state("en");
        assert!(host.sg_dialog_state.as_ref().unwrap().submitting);
        host.push_event_for_test(LoginShellEvent::SgInteractionAcknowledged(
            r#"{"sessionId":"session","requestId":1,"attemptId":1,"accepted":false,"error":" "}"#
                .into(),
        ));
        host.pump();
        host.sync_sg_dialog_state("en");
        let state = host.sg_dialog_state.as_ref().unwrap();
        assert_eq!(
            state.error_text,
            resolve_string_locale("jw_fetch_format_error", "en")
        );
        assert!(state.error_visible);
        assert!(!state.submitting);
        assert_eq!(state.input_text, "first");

        host.session
            .runtime_mut()
            .sg_interaction_mut()
            .click_positive();
        host.push_event_for_test(LoginShellEvent::SgInteraction(
            r#"{"sessionId":"session","requestId":2,"kind":"prompt","defaultText":"second"}"#
                .into(),
        ));
        host.push_event_for_test(LoginShellEvent::SgInteractionAcknowledged(
            r#"{"sessionId":"session","requestId":1,"attemptId":2,"accepted":true}"#.into(),
        ));
        host.pump();
        host.sync_sg_dialog_state("en");
        let state = host.sg_dialog_state.as_ref().unwrap();
        assert_eq!(state.input_text, "second");
        assert!(!state.error_visible);
        assert!(state.error_text.is_empty());
    }

    /// 取消: 用户点取消按钮(对位 `BTN_NEGATIVE`/返回键
    /// `cancelFromDialog`), 单选/输入类回传 `null`, 会话整体取消,
    /// 弹窗收起且不再有待答请求。
    #[test]
    fn sg_asset_cancel_from_dialog_production_entry_replies_null_and_closes_dialog() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-sg", "zh-CN")
            .expect("sg_asset 单候选分支无窗口不应报错");

        let request = serde_json::json!({
            "sessionId": "cap-sg",
            "requestId": 9,
            "kind": "singleSelection",
            "title": "选择课表",
            "content": "",
            "confirmText": "确定",
            "tip": "",
            "defaultText": "",
            "items": ["方案甲", "方案乙"],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::SgInteraction(request));
        host.pump();
        assert!(host.session.runtime().sg_interaction().dialog_showing());

        host.session
            .runtime_mut()
            .sg_interaction_mut()
            .click_negative();
        let interaction = host.session.runtime().sg_interaction();
        assert!(
            !interaction.dialog_showing(),
            "取消后弹窗应收起, 不再有待答请求"
        );
        assert_eq!(interaction.user_cancellations(), 1);
        assert_eq!(
            interaction.scripts().last().map(String::as_str),
            Some(
                format!(
                    "window.SleepySgShim.respond({},9,1,null);",
                    sleepy_jw::parsers::sg_bridge::quote("cap-sg")
                )
                .as_str()
            ),
            "单选取消应回传 null, 不是某个选中项"
        );
    }

    /// 页面跳转收尾: 重新发起抓取(对位页面跳转/重新点击导入触发新一轮
    /// `evaluateFetchWithTimeout`, :417 `cancelCapture` 前置)会先取消
    /// 旧会话——旧弹窗若仍在等待, 应随之收起且不残留在新会话里, 与模块
    /// 文档"换会话即重置 SgInteraction"一致。同一页面第二次点导入不会
    /// 再发起新抓取(:662-666, 见 `sg_asset_second_capture_on_same_page_
    /// reloads_instead_of_reinjecting`), 要跳转到新页面才能再次注入,
    /// 故这里先发一次 `PageStarted` 并 `pump` 清零 `sg_document_used`
    /// (对位 `page_started_clears_document_used_and_allows_reinjection`),
    /// 其间旧弹窗应已随 `PageStarted` 的 `cancel_capture` 收起; 再点导入
    /// 发起新一轮抓取。
    #[test]
    fn sg_asset_new_capture_resets_prior_interaction_on_page_turnaround() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-sg-1", "zh-CN")
            .expect("sg_asset 单候选分支无窗口不应报错");

        let request = serde_json::json!({
            "sessionId": "cap-sg-1",
            "requestId": 1,
            "kind": "alert",
            "title": "提示",
            "content": "",
            "confirmText": "好",
            "tip": "",
            "defaultText": "",
            "items": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::SgInteraction(request));
        host.pump();
        assert!(host.session.runtime().sg_interaction().dialog_showing());

        // 用户在登录页跳转到新页面(`PageStarted`), 随之取消旧抓取/旧弹窗。
        host.push_event_for_test(LoginShellEvent::PageStarted(
            "https://jw.example.edu.cn/reloaded".to_string(),
        ));
        host.pump();
        assert!(
            !host.session.runtime().sg_interaction().dialog_showing(),
            "跳转到新页面后旧弹窗应已收起"
        );

        // 再次点导入, 重新发起抓取(新一代 captureId)。
        host.request_capture("cap-sg-2", "zh-CN")
            .expect("sg_asset 单候选分支无窗口不应报错");
        assert_eq!(host.session.runtime().sg_session_id(), Some("cap-sg-2"));
    }
    /// 总台账 jw-buaa-eams5: buaa 端到端, 生产入口 `request_capture`
    /// (TYPE_BUAA 分支直接 evaluate `JwBuaaCapture.FETCH_JS` 原文,
    /// 脚本来自 `parsers::buaa_capture::script_for`)。样本取自既有仓库
    /// 回归 `longtail_hit_buaa.rs::buaa_source` 同一形状(`datas.
    /// arrangedList`, 字段名核对自 `JwBuaaParser.kt`/`parsers::buaa::
    /// generate` 已落地逻辑), 本测试合成(未找到真实北航抓包存档,
    /// 结构非凭空编造, 复用仓库已核实的样本形状, 明确标注合成)。
    #[test]
    fn buaa_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "测试大学".to_string(),
            url: "https://home.buaa.edu.cn/sys/homeapp/".to_string(),
            ty: Some("buaa".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-buaa", "zh-CN")
            .expect("buaa Script 分支不碰真实 WebView");
        let mut title: Vec<serde_json::Value> = (0..8).map(|_| serde_json::json!("")).collect();
        title.push(serde_json::json!("合成样本"));
        let result = serde_json::json!({
            "datas": {
                "arrangedList": [{
                    "courseName": "高等数学",
                    "dayOfWeek": 2,
                    "beginSection": 3,
                    "endSection": 4,
                    "placeName": "一教101",
                    "credit": "2.5",
                    "beginTime": "09:50",
                    "endTime": "11:25",
                    "titleDetail": title,
                    "cellDetail": [{"text": "1-16周 张老师 一教101"}],
                }]
            }
        });
        let data = result.to_string();
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-buaa",
            "data": data,
            "xnxq": "2024-2025-1",
            "format": "buaa",
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "buaa");
        assert_eq!(parsed.courses.len(), 1);
        let course = &parsed.courses[0];
        assert_eq!(course.name, "高等数学");
        assert_eq!(course.day, 2, "星期二");
        assert_eq!((course.start_node, course.end_node), (3, 4));
        assert_eq!((course.start_week, course.end_week), (1, 16));
        assert_eq!(course.room, "一教101");
        assert_eq!(course.teacher, "张老师");
    }

    /// 总台账 jw-buaa-eams5: 常规 eams5 端到端, 生产入口
    /// `request_capture`(TYPE_EAMS5 非 AHU 分支, `school.url` 不含
    /// ahu.edu.cn, 脚本来自 `parsers::eams5_capture::script_for` 的
    /// `EAMS5_FETCH_JS` 占位符替换)。样本直接复用既有夹具
    /// `schedule-table-datum.sample.json`(`parsers_eams5.rs` 已核实的
    /// 真实响应形状: `result.lessonList` + `result.scheduleList`), 非
    /// 合成。
    #[test]
    fn eams5_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "测试大学".to_string(),
            url: "https://jxglstu.hfut.edu.cn/eams5-student".to_string(),
            ty: Some("eams5".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-eams5", "zh-CN")
            .expect("eams5 Script 分支不碰真实 WebView");
        let fixture_path = format!(
            "{}/../../tests/fixtures/android/jw/fixtures/eams5/schedule-table-datum.sample.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let data = std::fs::read_to_string(&fixture_path)
            .unwrap_or_else(|e| panic!("fixture {fixture_path}: {e}"));
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-eams5",
            "data": data,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "eams5");
        let math = parsed
            .courses
            .iter()
            .find(|c| c.name == "高等数学")
            .expect("高等数学 必须解析出");
        assert_eq!(math.day, 1, "星期一(weekday=1)");
        assert_eq!((math.start_node, math.end_node), (1, 2));
        assert_eq!((math.start_week, math.end_week), (1, 1));
        assert_eq!(math.room, "A楼101");
        assert_eq!(math.teacher, "张三");
    }

    /// 总台账 jw-buaa-eams5: 安大 eams5(AHU)端到端, 生产入口
    /// `request_capture`(TYPE_EAMS5 分支 `school.url` 命中
    /// ahu.edu.cn, 脚本来自 `parsers::eams5_capture::script_for` 的
    /// `JwAhuCapture.FETCH_JS` 占位符替换, 与常规 eams5 走不同模板)。
    /// 样本直接复用既有夹具 `get-data-ahu.sample.json`(`parsers_eams5.
    /// rs` 已核实的真实响应形状: `studentTableVms[].activities`), 非
    /// 合成。
    #[test]
    fn eams5_ahu_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "安徽大学".to_string(),
            url: "https://jw.ahu.edu.cn/student".to_string(),
            ty: Some("eams5".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-ahu", "zh-CN")
            .expect("eams5(AHU) Script 分支不碰真实 WebView");
        let fixture_path = format!(
            "{}/../../tests/fixtures/android/jw/fixtures/eams5/get-data-ahu.sample.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let data = std::fs::read_to_string(&fixture_path)
            .unwrap_or_else(|e| panic!("fixture {fixture_path}: {e}"));
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-ahu",
            "data": data,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "eams5");
        let math = parsed
            .courses
            .iter()
            .find(|c| c.name == "高等数学")
            .expect("高等数学 必须解析出");
        assert_eq!(math.day, 1, "星期一(weekday=1)");
        assert_eq!((math.start_node, math.end_node), (1, 2));
        assert_eq!((math.start_week, math.end_week), (1, 16));
        // JwEams5Parser.kt:254-262 AHU 形态 room 是 campus+building+room 三段
        // 空格拼接(非 HFUT 单字符串 room.nameZh), 夹具 campus=龙河校区/
        // building=博学南楼/room=A101。
        assert_eq!(math.room, "龙河校区 博学南楼 A101");
        assert_eq!(math.teacher, "张教授");
    }

    /// eams5(AHU)与常规 eams5 走不同脚本模板: request_capture 内部按
    /// jw_capture_dispatch 路由分派, 不应混用同一字节序列(两分支逐一
    /// 单测见 jw_capture_dispatch, 这里在 LoginHost 生产入口层面复核)。
    #[test]
    fn eams5_ahu_and_plain_dispatch_different_templates_from_production_entry() {
        assert_ne!(
            sleepy_jw::parsers::eams5_capture::FETCH_JS,
            sleepy_jw::parsers::eams5_capture::AHU_FETCH_JS
        );
    }

    /// jw-shsmu-start-date 批: 上海交大医学院按日期排课样本(沿用
    /// `sleepy-jw` 既有核实夹具 `longtail_undergrad_clock.rs` 的
    /// `CAPTURE` 同款 JSON 形状, 本文件不新编课表字段语义)。
    const SHSMU_DATED_CAPTURE: &str = r#"{"sleepyShsmuCapture":true,"rangeStart":"2026-10-12","rangeEnd":"2026-10-18","list":[{"Curriculum":"解剖学","Start":"2026-10-13T08:00:00","End":"2026-10-13T09:30:00","Teacher":"张老师","ClassroomAcademy":"实验室"}]}"#;

    fn shsmu_wisedu_envelope(capture_id: &str) -> String {
        serde_json::json!({
            "ok": true,
            "captureId": capture_id,
            "data": SHSMU_DATED_CAPTURE,
            "periods": [],
        })
        .to_string()
    }

    /// 对位安卓 :1288 `isDatedCapture` 为真分支的弹框前置: 未绑定的
    /// shsmu 按日期排课抓取不该直接落 `Parsed`(那样会跳过弹框, 等同
    /// "没有问, 解析结果为空课表"的桌面缺口本身), 必须停在
    /// `NeedsStartDate` 上等调用方弹框。
    #[test]
    fn unbound_shsmu_dated_capture_needs_start_date_not_parsed() {
        let mut school = fake_school();
        school.ty = Some("shsmu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-shsmu", false);
        host.push_event_for_test(LoginShellEvent::WiseduResult(shsmu_wisedu_envelope(
            "cap-shsmu",
        )));
        host.pump();
        match host.into_result() {
            LoginHostResult::NeedsStartDate { capture, .. } => {
                assert_eq!(capture.data, SHSMU_DATED_CAPTURE);
            }
            other => panic!("未绑定的 shsmu 按日期排课抓取应落 NeedsStartDate, 实际 {other:?}"),
        }
    }

    /// 确认第一周日期之后(对位 main.rs 消费 `NeedsStartDate` 的接线):
    /// `bind` → `bridge_capture` 应得到非空课程、正确周次、且
    /// `dated_origin` 是所选日期所在周的周一。
    #[test]
    fn bound_shsmu_dated_capture_bridges_into_courses_with_dated_origin() {
        let mut school = fake_school();
        school.ty = Some("shsmu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-shsmu", false);
        host.push_event_for_test(LoginShellEvent::WiseduResult(shsmu_wisedu_envelope(
            "cap-shsmu",
        )));
        host.pump();
        let (mut capture, current_url) = match host.into_result() {
            LoginHostResult::NeedsStartDate {
                capture,
                current_url,
            } => (*capture, current_url),
            other => panic!("应先落 NeedsStartDate, 实际 {other:?}"),
        };
        let first_week_date = "2026-10-13";
        let bound = sleepy_jw::calendar::shsmu::bind(
            &capture.data,
            first_week_date,
            sleepy_jw::calendar::shsmu::Basis::UserConfirmed,
        )
        .expect("范围内日期应可成功绑定");
        capture.data = bound;
        let parsed =
            bridge_capture(&capture, &current_url).expect("绑定后的 JSON 应可正常解析出课程");
        assert!(!parsed.courses.is_empty(), "绑定后课表不应为空");
        assert_eq!(
            parsed.courses[0].start_week, 1,
            "周次应按绑定的第一周重新计算"
        );
        let expected_monday = sleepy_jw::calendar::shsmu::monday(first_week_date)
            .unwrap()
            .to_string();
        assert_eq!(
            parsed.dated_origin.as_deref(),
            Some(expected_monday.as_str())
        );
    }

    /// 非 shsmu 协议不受影响: 同一套 `Captured` 分流逻辑下, cnu 样本
    /// 应继续直接落 `Parsed`(回归锁, 复用上方
    /// `wisedu_result_bridge_reaches_insertable_courses` 同一夹具形状)。
    #[test]
    fn non_shsmu_capture_is_unaffected_by_dated_capture_gate() {
        let html = r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-cnu2", false);
        let wisedu_json = serde_json::json!({
            "ok": true,
            "captureId": "cap-cnu2",
            "data": html,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_json));
        host.pump();
        match host.into_result() {
            LoginHostResult::Parsed(capture) => assert!(!capture.courses.is_empty()),
            other => panic!("非 shsmu 协议应继续直接落 Parsed, 实际 {other:?}"),
        }
    }

    /// 总台账 jw-zf-new-script: zf_new(T5 新版正方兜底)端到端, 生产入口
    /// `request_capture`(`CaptureRoute::ZfNew` 分支直接 evaluate
    /// `JwZfNewFetchJs.kt` 移植脚本原文, 脚本来自
    /// `parsers::zf_new::FETCH_JS`)。样本取自仓库既有真实抓包夹具
    /// `zf-new/kblist_hzcu_issue90.json`(`parsers_zf_new.rs` 已核实的
    /// 浙大城市学院真实形态, 29 条课程), 非合成。脚本回传的 `data`
    /// 字段即该夹具原文(脚本内部 `JSON.stringify({kbList:kbList})`,
    /// 夹具本身已是 `{kbList:[...]}` 顶层信封, 等价透传)。
    #[test]
    fn zf_new_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "浙大城市学院".to_string(),
            url: "https://jwglxt.zucc.edu.cn/jwglxt/xskbcx/xskbcx_cxxskbcxIndex.html".to_string(),
            ty: Some("zf_new".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-zf-new", "zh-CN")
            .expect("zf_new Script 分支不碰真实 WebView");
        let fixture_path = format!(
            "{}/../../tests/fixtures/android/zf-new/kblist_hzcu_issue90.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let data = std::fs::read_to_string(&fixture_path)
            .unwrap_or_else(|e| panic!("fixture {fixture_path}: {e}"));
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-zf-new",
            "data": data,
            "xnm": "2026",
            "xqm": "1",
            "emptySemester": false,
            "format": "zf_new",
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "zf_new");
        assert_eq!(parsed.courses.len(), 29);
        let course = &parsed.courses[0];
        assert_eq!(course.name, "数据结构与算法");
        assert_eq!(course.day, 1);
        assert_eq!((course.start_node, course.end_node), (6, 7));
        assert_eq!((course.start_week, course.end_week), (1, 3));
    }

    /// zf_new 空学期: `emptySemester:true` 对应 `data` 为 `{"kbList":[]}`
    /// 同形(样本取仓库既有 `jw_fixtures` 空学期回归夹具
    /// `zf_new_empty_kblist_canonical.json`), 对位安卓 `JwImportActivity
    /// .kt` :1166 `courses.isEmpty()` 分支——设置错误文案并 `return`,
    /// 停在登录页不进确认页；原文由诊断分类，提示可取走并重试。
    #[test]
    fn zf_new_empty_semester_reports_empty_courses_and_stays_retryable() {
        let school = School {
            name: "测试大学".to_string(),
            ty: Some("zf_new".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-zf-new-empty", "zh-CN")
            .expect("zf_new Script 分支不碰真实 WebView");
        let fixture_path = format!(
            "{}/../../tests/fixtures/android/jw_fixtures/adversarial/empty-semester/zf_new_empty_kblist_canonical.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let data = std::fs::read_to_string(&fixture_path)
            .unwrap_or_else(|e| panic!("fixture {fixture_path}: {e}"));
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-zf-new-empty",
            "data": data,
            "xnm": "2026",
            "xqm": "1",
            "emptySemester": true,
            "format": "zf_new",
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        // JwParseDiagnostics:kbList 容器 + 无课程声明 → UNKNOWN_EMPTY；
        // DiagMapper:1675-1676 保留首五个安全特征，不能退回通用空学期。
        let expected = "测试大学 解析结果为空,请重试或反馈开发者。诊断特征:kbList（kbList）";
        assert_eq!(
            *host.result(),
            LoginHostResult::FetchError(expected.to_string())
        );
        assert_eq!(host.take_retryable_error(), Some(expected.to_string()));
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    /// zf_new 三种脚本内失败(`NOT_ON_TIMETABLE`/`SESSION_EXPIRED`/
    /// `FORMAT_ERROR`)均走通用 `{ok:false,kind,err}` 信封, 桌面通用
    /// `handle_wisedu_result` 的 `!ok` 分支产生 UNKNOWN。宿主按安卓
    /// `JwImportActivity.kt:1267` 的最终映射显示 jw_parse_empty，
    /// 不把中间桥提示误当成 Activity 的最终错误。
    #[test]
    fn zf_new_three_failure_kinds_use_activity_unknown_error_message() {
        for (kind, err_text) in [
            (
                "NOT_ON_TIMETABLE",
                "请先导航到个人课表页(地址应含 /jwglxt/ 或 /kbcx/)",
            ),
            ("SESSION_EXPIRED", "会话已过期,请重新登录"),
            ("FORMAT_ERROR", "TypeError: Failed to fetch"),
        ] {
            let school = School {
                ty: Some("zf_new".to_string()),
                ..School::default()
            };
            let mut host = LoginHost::new_without_window(school, || 0);
            host.request_capture("cap-zf-new-fail", "zh-CN")
                .expect("zf_new Script 分支不碰真实 WebView");
            let envelope = serde_json::json!({
                "ok": false,
                "captureId": "cap-zf-new-fail",
                "kind": kind,
                "err": err_text,
                "format": "zf_new",
            })
            .to_string();
            host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
            host.pump();
            let expected = resolve_string_locale("jw_parse_empty", "zh-CN");
            match host.into_result() {
                LoginHostResult::FetchError(hint) => {
                    assert_eq!(hint, expected, "kind={kind}");
                }
                other => panic!("kind={kind} 应落 FetchError, 实际 {other:?}"),
            }
        }
    }

    // fix/jw-login-webview: 登录网页铺满页面并随窗口变化——换算纯函数、
    // 区域去重、四种遮挡条件统一显隐、离开登录页释放宿主四组测试。

    #[test]
    fn egui_rect_to_webview_bounds_scales_with_pixels_per_point() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(300.0, 150.0));
        for ppp in [1.0_f32, 1.5, 2.0] {
            let bounds = egui_rect_to_webview_bounds(rect, ppp).expect("区域足够大不应为 None");
            let position: wry::dpi::PhysicalPosition<i32> = bounds.position.to_physical(ppp as f64);
            let size: wry::dpi::PhysicalSize<u32> = bounds.size.to_physical(ppp as f64);
            assert_eq!(position.x, (10.0 * ppp) as i32, "ppp={ppp}");
            assert_eq!(position.y, (20.0 * ppp) as i32, "ppp={ppp}");
            assert_eq!(size.width, (300.0 * ppp) as u32, "ppp={ppp}");
            assert_eq!(size.height, (150.0 * ppp) as u32, "ppp={ppp}");
        }
    }

    #[test]
    fn egui_rect_to_webview_bounds_rejects_sub_pixel_regions() {
        let tiny = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(0.4, 0.4));
        assert!(
            egui_rect_to_webview_bounds(tiny, 1.0).is_none(),
            "换算后不足 1 物理像素的宽高不应下发(也不应产出负数/零尺寸)"
        );
        let zero_height = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 0.0));
        assert!(egui_rect_to_webview_bounds(zero_height, 2.0).is_none());
    }

    #[test]
    fn set_web_area_same_region_is_not_redispatched() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 64.0), egui::vec2(800.0, 400.0));
        host.set_web_area(rect, 1.0);
        host.set_web_area(rect, 1.0);
        host.set_web_area(rect, 1.0);
        assert_eq!(
            host.test_dispatched_bounds().len(),
            1,
            "相同区域重复传入不应重复下发 set_bounds"
        );
        // 换算后的区域真的变了(窗口缩放), 才应该再下发一次。
        host.set_web_area(rect, 2.0);
        assert_eq!(host.test_dispatched_bounds().len(), 2);
    }

    #[test]
    fn webview_visibility_stays_hidden_until_area_is_ready() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.sync_webview_visibility(false);
        assert_eq!(
            host.test_dispatched_visible(),
            [] as [bool; 0],
            "窗口本就以隐藏状态创建, 目标状态与初始状态相同时不应重复\
             下发 set_visible"
        );
        assert!(
            !host.webview_visible,
            "区域尚未下发过时, 统一显隐判定不应显示网页"
        );
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 64.0), egui::vec2(800.0, 400.0));
        host.set_web_area(rect, 1.0);
        host.sync_webview_visibility(false);
        assert_eq!(
            host.test_dispatched_visible(),
            [true],
            "区域下发后且没有任何遮挡时应显示"
        );
        // 相同可见状态不重复下发。
        host.sync_webview_visibility(false);
        assert_eq!(host.test_dispatched_visible().len(), 1);
    }

    /// 功能错误#11: 正常显示后区域变得无效(高度归零, 如窗口被缩到比
    /// 工具条+导入条还矮)应立即清空缓存并隐藏, 不能让旧 `web_bounds`
    /// 继续满足"已下发过"而让网页盖住上移后的导入条; 区域恢复有效后
    /// 应重新下发并再次显示——覆盖正常、零高、恢复三个连续帧。
    #[test]
    fn webview_visibility_clears_cache_and_hides_on_invalid_area_then_restores() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);

        // 正常: 区域有效, 显示。
        let normal_rect =
            egui::Rect::from_min_size(egui::pos2(0.0, 64.0), egui::vec2(800.0, 400.0));
        host.set_web_area(normal_rect, 1.0);
        host.sync_webview_visibility(false);
        assert_eq!(host.test_dispatched_visible(), [true]);

        // 零高: `egui_rect_to_webview_bounds` 对零高返回 `None`,
        // `set_web_area` 应清空 `web_bounds`, 紧随其后的显隐判定因此
        // 应隐藏, 而不是继续认为区域已就绪。
        let zero_height_rect =
            egui::Rect::from_min_size(egui::pos2(0.0, 64.0), egui::vec2(800.0, 0.0));
        host.set_web_area(zero_height_rect, 1.0);
        host.sync_webview_visibility(false);
        assert_eq!(
            host.test_dispatched_visible(),
            [true, false],
            "区域失效后旧 web_bounds 不应继续满足显示条件"
        );

        // 恢复: 区域重新有效, `web_bounds` 已经是 `None`, 新 bounds 与
        // 它必然不同, 应重新下发并再次显示。
        host.set_web_area(normal_rect, 1.0);
        host.sync_webview_visibility(false);
        assert_eq!(
            host.test_dispatched_visible(),
            [true, false, true],
            "区域恢复有效后应重新下发并恢复显示"
        );
        assert_eq!(
            host.test_dispatched_bounds().len(),
            2,
            "零高帧不应下发 set_bounds, 恢复帧应重新下发一次"
        );
    }

    #[test]
    fn webview_visibility_hides_for_sg_interaction_dialog_and_restores() {
        // `SgInteraction::handle_request` 只有收到的 `sessionId` 匹配
        // `begin_session` 建立的会话 id 才会入队(interaction.rs:104-108
        // 的既有校验), 而 `begin_session` 只在 `evaluate_fetch_with_timeout`
        // 的 `sg_asset=true` 分支里才会调用(jw_fetch_runtime.rs:163-174)。
        // 普通 Script 分支(如 "neu")不建立这个会话, 事件会被原样丢弃
        // ——借用
        // `sg_asset_single_selection_production_entry_resolves_specific_course`
        // 的既定写法, 走 `ty = "sg_asset"` + 内嵌 manifest 单候选的
        // "三峡大学", 真正建立起会话。
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 64.0), egui::vec2(800.0, 400.0));
        host.set_web_area(rect, 1.0);
        host.sync_webview_visibility(false);
        assert_eq!(host.test_dispatched_visible(), [true]);

        // 弹窗事件带的 `sessionId` 要匹配正在进行的抓取会话, 否则
        // `active_request` 不会入队——先用 `request_capture` 建立
        // 一个 `cap-1` 会话。
        host.request_capture("cap-1", "zh-CN")
            .expect("sg_asset 单候选分支无窗口不应报错");
        let request = serde_json::json!({
            "sessionId": "cap-1",
            "requestId": 1,
            "kind": "alert",
            "title": "提示",
            "content": "示例",
            "confirmText": "确定",
            "tip": "",
            "defaultText": "",
            "items": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::SgInteraction(request));
        host.pump();
        host.sync_webview_visibility(false);
        assert_eq!(
            host.test_dispatched_visible(),
            [true, false],
            "脚本弹窗在场时应隐藏网页"
        );

        // 用户点确认只是把答案写进待注入脚本, 待答请求要等宿主真的收到
        // 脚本桥回传的确认回执(`SgInteractionAcknowledged`)才会清空
        // (对位 `sg_asset_single_selection_production_entry_resolves_specific_course`
        // 同一条回执通道)——回执到达前网页应继续保持隐藏。
        {
            let interaction = host.session.runtime_mut().sg_interaction_mut();
            interaction.click_positive();
        }
        host.sync_webview_visibility(false);
        assert_eq!(
            host.test_dispatched_visible(),
            [true, false],
            "点确认后仍在等待脚本桥回执, 待答请求未清空前网页仍应隐藏"
        );

        let ack = serde_json::json!({
            "sessionId": "cap-1",
            "requestId": 1,
            "attemptId": 1,
            "accepted": true,
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::SgInteractionAcknowledged(ack));
        host.pump();

        // 确认回执抵达 → 待答请求消失 → 解除遮挡应恢复显示。
        host.sync_webview_visibility(false);
        assert_eq!(host.test_dispatched_visible(), [true, false, true]);
    }

    #[test]
    fn webview_visibility_hides_for_sg_adapter_dialog_and_restores() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 64.0), egui::vec2(800.0, 400.0));
        host.set_web_area(rect, 1.0);
        host.sync_webview_visibility(false);
        assert_eq!(host.test_dispatched_visible(), [true]);

        host.sg_adapter_dialog_open = true;
        host.sync_webview_visibility(false);
        assert_eq!(
            host.test_dispatched_visible(),
            [true, false],
            "适配器选择框打开时应隐藏网页"
        );

        host.sg_adapter_dialog_open = false;
        host.sync_webview_visibility(false);
        assert_eq!(host.test_dispatched_visible(), [true, false, true]);
    }

    #[test]
    fn webview_visibility_hides_for_login_open_error_and_restores() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 64.0), egui::vec2(800.0, 400.0));
        host.set_web_area(rect, 1.0);
        host.sync_webview_visibility(false);
        assert_eq!(host.test_dispatched_visible(), [true]);

        host.sync_webview_visibility(true);
        assert_eq!(
            host.test_dispatched_visible(),
            [true, false],
            "main.rs 的 jw_login_open_error 在场时应隐藏网页"
        );

        host.sync_webview_visibility(false);
        assert_eq!(host.test_dispatched_visible(), [true, false, true]);
    }

    #[test]
    fn should_consume_result_on_leaving_page_only_for_parsed() {
        let parsed = LoginHostResult::Parsed(Box::new(ParsedCapture {
            courses: Vec::new(),
            attempts: Vec::new(),
            school: fake_school(),
            start_date: String::new(),
            snackbars: Vec::new(),
            protocol_type: String::new(),
            raw_source: String::new(),
            captured_periods: Vec::new(),
            dated_origin: None,
        }));
        assert!(should_consume_result_on_leaving_page(&parsed));
        assert!(!should_consume_result_on_leaving_page(
            &LoginHostResult::Closed
        ));
        assert!(!should_consume_result_on_leaving_page(
            &LoginHostResult::Pending
        ));
        assert!(!should_consume_result_on_leaving_page(
            &LoginHostResult::FetchError(String::new())
        ));
        assert!(!should_consume_result_on_leaving_page(
            &LoginHostResult::EmptyCourses
        ));
    }

    /// jw-login-toolbar 批: `refresh()` 对位安卓 :576-579
    /// `cancelCapture(); wv.reload()`——无真实窗口时落在
    /// `pending_sg_reload` 字段供断言, 写法同既有 `navigate_to`/
    /// `reload_webview` 的测试惯例, 并确认它真的先取消了抓取(不是只
    /// reload)。
    #[test]
    fn refresh_cancels_capture_and_queues_reload() {
        let mut school = fake_school();
        school.ty = Some("neu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1", "zh-CN")
            .expect("no real webview involved");
        assert!(host.is_capturing());
        host.refresh();
        assert!(host.pending_sg_reload);
        assert!(!host.is_capturing());
    }

    /// `submit_url` 对位安卓 :449-451: 先 `cancelCapture()` 再
    /// `loadUrl(normalized)`——无真实窗口时落在 `pending_sg_navigation`
    /// 字段供断言。
    #[test]
    fn submit_url_cancels_capture_and_queues_navigation() {
        let mut school = fake_school();
        school.ty = Some("neu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1", "zh-CN")
            .expect("no real webview involved");
        assert!(host.is_capturing());
        host.submit_url("https://new.example.edu.cn/");
        assert_eq!(
            host.pending_sg_navigation.as_deref(),
            Some("https://new.example.edu.cn/")
        );
        assert!(!host.is_capturing());
    }

    /// `desktop_ua()` 无真实窗口(`config` 为 `None`)时回落 `false`,
    /// 不 panic——对位手机版 UA 的默认外观。
    #[test]
    fn desktop_ua_defaults_to_false_without_window() {
        let host = LoginHost::new_without_window(fake_school(), || 0);
        assert!(!host.desktop_ua());
    }

    /// `has_multiple_sg_adapters`/`open_adapter_dialog` 对位安卓
    /// `sgAdapters.size > 1`——候选不足两个(非 `sg_asset` 学校天然为空)
    /// 时既不显示按钮, 手动调用也不应弹出选择框。
    #[test]
    fn adapter_dialog_requires_multiple_candidates() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        assert!(!host.has_multiple_sg_adapters());
        host.sg_adapter_dialog_open = false;
        host.open_adapter_dialog();
        assert!(
            !host.sg_adapter_dialog_open,
            "候选不足两个时手动点击不应弹出选择框"
        );
    }

    /// 候选足够两个时(`东北大学` 本科/研究生两个适配器), 工具条按钮应
    /// 显示(`has_multiple_sg_adapters`), 手动点击也应能重新弹出选择框
    /// (即便构造阶段的自动判定已经关闭过它, 对位安卓 :545 手动触发与
    /// :882-884 自动触发是两条独立路径)。
    #[test]
    fn adapter_dialog_reopens_on_manual_click_with_multiple_candidates() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "东北大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        assert!(host.has_multiple_sg_adapters());
        host.sg_adapter_dialog_open = false;
        host.open_adapter_dialog();
        assert!(host.sg_adapter_dialog_open);
    }

    /// 功能错误#5: 重建成功时旧窗口该被丢弃(换上新句柄), 不该继续
    /// 被调用方持有。
    #[test]
    fn resolve_toggle_ua_outcome_discards_old_webview_on_success() {
        let (restored, context, rebuilt) =
            resolve_toggle_ua_outcome("old-webview", "ctx-token", Ok::<&str, &str>("new-webview"));
        assert_eq!(
            restored, None,
            "重建成功应该丢弃旧窗口, 调用方不该继续持有它"
        );
        assert_eq!(context, "ctx-token");
        assert_eq!(rebuilt, Ok("new-webview"));
    }

    /// 功能错误#5: 重建失败时旧窗口与 `context` 都必须原样放回——
    /// 修复前的缺陷正是 `context` 在失败分支里漏放了, 下一次切换因为
    /// 取不全五元组而静默 `return Ok(())`, 这里直接断言 `context` 和
    /// 旧窗口两者都完整交还。
    #[test]
    fn resolve_toggle_ua_outcome_restores_old_webview_and_context_on_failure() {
        let (restored, context, rebuilt) =
            resolve_toggle_ua_outcome("old-webview", "ctx-token", Err::<&str, &str>("boom"));
        assert_eq!(
            restored,
            Some("old-webview"),
            "重建失败不能丢弃旧窗口, 原来的句柄要原样放回让页面继续可用"
        );
        assert_eq!(
            context, "ctx-token",
            "重建失败也必须放回 context, 不能让下一次切换因为五元组里\
             缺一个 Some 就整体短路返回假成功"
        );
        assert_eq!(rebuilt, Err("boom"));
    }

    /// 审查条目 6/7/8 共用的无真实窗口测试桩: `toggle_desktop_ua` 的
    /// 取消动作(新加的 `self.cancel_capture()`)排在五元组解构之前,
    /// 五元组在 `new_without_window` 场景恒为 `None`, 早退分支不会
    /// 碰 `parent.window_handle()`, 因此本桩的方法体允许 `unreachable!`
    /// ——测试只需要满足 `HasWindowHandle` 约束, 不会真的被调用。
    struct NoWindowStub;

    impl wry::raw_window_handle::HasWindowHandle for NoWindowStub {
        fn window_handle(
            &self,
        ) -> Result<wry::raw_window_handle::WindowHandle<'_>, wry::raw_window_handle::HandleError>
        {
            unreachable!("new_without_window 场景下 toggle_desktop_ua 应在取走窗口句柄前早退")
        }
    }

    /// 审查条目 7: 切换标识前应先取消正在进行的脚本抓取(真实抓取编号,
    /// `JwFetchRuntime::budget()`), 不是只取消 `shell.rs` 里那份未接线
    /// 的 `LoginCaptureState`。无真实窗口时 `toggle_desktop_ua` 会在
    /// 取消之后、五元组解构处早退 `Ok(())`, 但取消本身必须已经发生。
    #[test]
    fn toggle_desktop_ua_cancels_running_script_capture_before_rebuild_check() {
        let mut school = fake_school();
        school.ty = Some("neu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1", "zh-CN")
            .expect("no real webview involved");
        assert!(host.is_capturing(), "发起抓取后应处于抓取中");

        let result = host.toggle_desktop_ua(&NoWindowStub);

        assert!(
            result.is_ok(),
            "无真实窗口场景应早退 Ok(()), 不应触碰窗口句柄"
        );
        assert!(
            !host.is_capturing(),
            "切换标识前必须先取消正在进行的抓取, 不能让旧结果在\
             新页面开始前排队时仍通过校验"
        );
    }

    /// 审查条目 8: 整帧抓取在刷新/提交网址/切换标识时必须清空
    /// `frame_host` 并递增 `frame_generation`, 不能只取消脚本分支——
    /// 否则换窗后旧快照、到期重试仍可能跨导航交付旧结果。三个动作
    /// 共用同一条断言体, 分别覆盖审查条目 8 点名的三个入口。
    #[test]
    fn refresh_submit_and_toggle_ua_all_clear_stale_frame_capture() {
        let actions: Vec<(&str, HostAction)> = vec![
            ("refresh", |host| host.refresh()),
            ("submit_url", |host| {
                host.submit_url("https://new.example.edu.cn/")
            }),
            ("toggle_desktop_ua", |host| {
                let _ = host.toggle_desktop_ua(&NoWindowStub);
            }),
        ];
        for (name, action) in actions {
            let mut school = fake_school();
            school.ty = None; // 无静态脚本的学校走 Frame 分支。
            let mut host = LoginHost::new_without_window(school, (|| 0) as fn() -> i64);
            let gen1 = host.begin_frame_capture_for_test(None, "https://jw.example.edu/");
            assert!(host.is_capturing(), "{name}: 发起整帧抓取后应处于抓取中");

            action(&mut host);

            assert!(
                !host.is_capturing(),
                "{name}: 动作后不应再处于抓取中(frame_host 应已清空)"
            );

            // 旧代次的迟到整帧快照(即使带着看起来能成功交付的课表 html)
            // 必须被原样丢弃, 不得被当成新结果误判。
            let success_html = r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
            host.push_event_for_test(LoginShellEvent::FrameSnapshot(
                frame_snapshot_json(success_html),
                gen1,
            ));
            host.pump();
            assert!(
                !host.is_capturing(),
                "{name}: 旧代次迟到快照不应重新触发抓取中状态"
            );
            assert_eq!(
                *host.result(),
                LoginHostResult::Pending,
                "{name}: 旧代次迟到快照不应把结果误判成终态"
            );
        }
    }

    /// 审查条目 6: 多入口学校(东北大学, 两个 sg_asset 适配器候选)已
    /// 选定一个适配器并开始抓取后, 点"切换教务入口"打开选择框必须先
    /// 取消这次正在进行的抓取(对位安卓 :214 `chooseSgAdapter` 开头的
    /// `cancelCapture()`)——不是只到确认切换那一刻才取消(:607-615),
    /// 否则旧抓取仍可能在选择框停留期间送达结果并被当前主循环接住。
    #[test]
    fn open_adapter_dialog_cancels_running_capture_before_reopening() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "东北大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        host.confirm_sg_adapter_selection(0); // 先选定本科适配, 关闭选择框。
        host.sg_adapter_dialog_open = false;
        host.request_capture("cap-1", "zh-CN")
            .expect("sg_asset 已选择分支不触碰真实 webview");
        assert!(host.is_capturing(), "已选定适配器后应已开始抓取");

        host.open_adapter_dialog();

        assert!(
            !host.is_capturing(),
            "打开切换入口对话框必须先取消正在进行的旧抓取, 不能等到\
             确认切换那一刻才取消"
        );
        assert!(host.sg_adapter_dialog_open, "候选足够两个时应重新弹框");
    }

    /// 审查条目 3: 页面跳转后 `current_url()` 必须跟着真实导航更新,
    /// 不能一直停在构造时的学校入口地址(对位安卓 :869-871
    /// `onNavigationUrlChanged`)。`PageFinished`/`UrlChanged` 两种事件
    /// 都要生效, 这里用 `PageFinished` 覆盖(`pump` 内部两者同一分支
    /// 处理, 见 `LoginShellEvent::UrlChanged(url) | LoginShellEvent::
    /// PageFinished(url)` 的或模式)。
    #[test]
    fn page_finished_syncs_runtime_current_url_when_not_editing() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        assert_eq!(host.current_url(), "https://jw.example.edu.cn/");
        host.push_event_for_test(LoginShellEvent::PageFinished(
            "https://jw.example.edu.cn/xk/LoginToXkLB".to_string(),
        ));
        host.pump();
        assert_eq!(
            host.current_url(),
            "https://jw.example.edu.cn/xk/LoginToXkLB",
            "导航完成后运行时地址必须跟着更新为实际页面, 不能停在学校入口"
        );
    }

    /// 审查条目 3: 地址栏正在编辑草稿时, 导航回调不得用页面跳转地址
    /// 覆盖 `current_url()`(对位安卓 `if (!editingUrl && ...)
    /// currentUrl = url`)——草稿由调用方单独持有, 这里只断言编辑态
    /// 开关生效, 不断言草稿本身(草稿不在 `LoginHost` 里)。
    #[test]
    fn page_finished_does_not_sync_current_url_while_editing() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.set_editing_url(true);
        host.push_event_for_test(LoginShellEvent::PageFinished(
            "https://jw.example.edu.cn/xk/LoginToXkLB".to_string(),
        ));
        host.pump();
        assert_eq!(
            host.current_url(),
            "https://jw.example.edu.cn/",
            "编辑地址栏草稿期间, 导航回调不应该覆盖运行时地址"
        );
        // 编辑态结束后恢复同步, 不是永久失效。
        host.set_editing_url(false);
        host.push_event_for_test(LoginShellEvent::PageFinished(
            "https://jw.example.edu.cn/xk/LoginToXkLB".to_string(),
        ));
        host.pump();
        assert_eq!(
            host.current_url(),
            "https://jw.example.edu.cn/xk/LoginToXkLB",
            "退出编辑态后, 导航回调应恢复同步运行时地址"
        );
    }

    /// 审查条目 3: 按地址选脚本的路由(`request_capture` 内
    /// `jw_capture_dispatch::dispatch_capture`)必须用跳转后的实际地址,
    /// 不是学校入口——学校不声明类型(`school.ty = None`, 路由完全靠
    /// 地址特征判定), 入口地址本身不含任何已知特征(落 Frame), 跳转到
    /// 一个带新版正方特征(`/jwglxt/`)的新地址后, 断言发起的抓取确实
    /// 命中了新地址对应的 Script 路由, 证明路由判定用的是跳转后的
    /// 地址而不是学校入口。
    #[test]
    fn request_capture_routes_by_navigated_url_not_school_entry() {
        let mut school = fake_school();
        school.url = "https://old-entry.example.edu.cn/".to_string();
        school.ty = None; // 无声明类型, 路由完全靠地址特征判定。
        let mut host = LoginHost::new_without_window(school, || 0);
        host.push_event_for_test(LoginShellEvent::PageFinished(
            "https://new.example.edu.cn/jwglxt/kbcx/xskbcx_cxXsgrkb.html".to_string(),
        ));
        host.pump();
        assert_eq!(
            host.current_url(),
            "https://new.example.edu.cn/jwglxt/kbcx/xskbcx_cxXsgrkb.html"
        );
        host.request_capture("cap-1", "zh-CN")
            .expect("no real webview involved");
        // 新版正方走 WebView 内 fetch(Script 分支), 命中说明路由判定用的
        // 是跳转后的 `/jwglxt/` 地址, 不是学校入口(入口地址不含这个
        // 路径特征, 不会走这条分支)。
        assert!(
            host.session.runtime().budget().capture_id().is_some(),
            "按跳转后的新地址应命中新版正方脚本分支(走 Script 路由),\
             若仍用学校入口地址会落回无特征的 Frame 分支"
        );
    }

    /// 审查条目 10: 没有真实 `WebView`(测试/未打开场景)时网页历史回退
    /// 恒为 `false`, 不 panic——调用方据此落到"退出登录回选校页"
    /// 这一级。真实窗口下 `can_go_back`/`go_back` 的平台行为(wry 三端
    /// 实现)线上验证, 本机无法建真实窗口核验。
    #[test]
    fn go_back_in_web_history_is_false_without_real_window() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        assert!(!host.go_back_in_web_history());
    }
}
