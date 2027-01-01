//! wry 0.58.2 接线 — 教务 WebView 登录壳的窗口/UA 重建/cookie 提取/下载监听/
//! viewport 注入/多帧捕获桥。
//!
//! 本机 GUI 禁跑 (固件 panic): 本文件只做编译验证, `open_login_webview` 存在
//! 但任何测试都不调用它; Linux GTK 与 egui/eframe 事件循环共存验证归 CI
//! (desktop-2 矩阵)。窗口创建路径全部收在 open_login_webview 一个函数里。
//!
//! 基线对位 (b356e2349):
//! - JwWebViewLoginScreen.kt:971-974 UA 切换销毁重建 (userAgentString 仅创建期
//!   可靠) → wry with_user_agent 仅创建期生效, 同 WebContext 重建保 cookie。
//! - :995-1012 settings → wry WebViewBuilder 默认 JS 开启; zoom 对位 hotkeys_zoom。
//! - :1014-1051 DownloadListener → with_download_started_handler +
//!   with_download_completed_handler; 实体字节走 cookies::download_fetch_plan。
//! - JwWebViewClientBuilder.kt:149-154 onPageFinished 双注入 →
//!   with_on_page_load_handler(PageLoadEvent::Finished) 立即注入 + 300ms 重注入
//!   (shell-4 实接: 两路都经命令通道, 宿主主循环 drain 执行; wry handler 拿不到
//!   WebView 引用, "立即"= handler 内同步入队, 通道 FIFO+延迟保证次序)。
//! - :2946-2970 captureOnce → evaluate_script_with_callback (结果已是 JSON 字符串,
//!   wry 不再套一层引号 — unwrap_capture_response 对两种形态都兼容)。
//! - cookie 提取: WebView::cookies_for_url → reqwest cookie jar (shell-3 接线)。
//!
//! 平台差异 (进报告折算表): wry 无 shouldInterceptRequest 逐请求拦截 → SEP XRW
//! 剥离改走 with_asynchronous_custom_protocol 或平台层代理 (shell-3 裁决);
//! onProgressChanged 无对位 API → 进度条降级为 PageLoadEvent 二态。

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use wry::{PageLoadEvent, WebContext, WebView, WebViewBuilder};

use crate::jw_login::bridge_script::{
    parse_bridge_ipc_message, BridgeIpcMessage, SLEEPY_BRIDGE_INIT_JS,
};
use crate::jw_login::config::{
    should_inject_viewport, DESKTOP_USER_AGENT, DESKTOP_VIEWPORT_JS, MOBILE_USER_AGENT,
    VIEWPORT_REINJECT_DELAY_MS,
};
use crate::jw_login::diag_network::DIAG_NETWORK_INSTALL_JS;
use crate::jw_login::runtime::{
    dispatch_page_load, prepare_rebuild_url, toggle_desktop_ua_and_rebuild, CaptureControl,
    NavigationUrlState, ShellWebView, UaRebuild, ViewportScheduler, ViewportTimer,
    WebContextIdentity,
};
use crate::jw_login::sep_protocol::{attach_sep_protocol, sep_initial_url, ReqwestSepTransport};

/// 登录壳会话配置 (纯数据, 可测)。
#[derive(Clone, PartialEq, Eq)]
pub struct LoginShellConfig {
    /// 初始 URL — 必须已过 config::normalize_submitted_url 校验。
    pub url: String,
    /// 桌面 UA 模式 (初值 = config::initial_desktop_ua)。
    pub desktop_ua: bool,
    /// UA 切换重建代次 (基线 recreateKey: key(recreateKey) 销毁重建)。
    pub recreate_key: u32,
    /// 声明协议型 (抓取 JS 的 THU 特例路由)。
    pub declared_type: Option<String>,
}

impl std::fmt::Debug for LoginShellConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginShellConfig")
            .field("desktop_ua", &self.desktop_ua)
            .field("recreate_key", &self.recreate_key)
            .finish_non_exhaustive()
    }
}

/// WebViewBuilder 的纯装配决策: UA 选择 (基线 :1006-1011: 桌面模式换
/// Chrome 桌面 UA)。
///
/// 审查条目 12: 非桌面模式原先返回 `None`(不覆盖, 交给平台内核默认
/// UA), 但三端桌面内核(WebView2/WebKitGTK/WKWebView)的默认 UA 都是
/// 各自平台的桌面浏览器标识, 不会自然长成手机版——按 UA 分流的门户
/// 因此在"手机版"下仍被当桌面版对待, 即使工具条图标/文案已经切到了
/// 手机版(`render/jw_login_toolbar.rs` 的显示与这里的实际取值脱节)。
/// 现在非桌面模式显式返回 `MOBILE_USER_AGENT`, 与安卓"手机版 = 真的
/// 看起来像手机"同一语义; 默认模式(多数学校 `desktop_ua` 初值为
/// `false`, 判据见 `config.rs` 模块头 :165 引用)因此也跟着自然获得
/// 这条手机 UA, 不需要额外改默认值选择逻辑本身。
pub fn user_agent_for(desktop_ua: bool) -> Option<&'static str> {
    if desktop_ua {
        Some(DESKTOP_USER_AGENT)
    } else {
        Some(MOBILE_USER_AGENT)
    }
}

/// 页面加载事件处理决策 (纯函数, 可测): Finished 的非 null URL（含空串）→
/// 立即注入 viewport JS (桌面模式) + 300ms 重注入; Started → 无注入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageLoadAction {
    /// (JS, 重注入延迟) — 桌面 viewport 双注入。
    InjectViewportTwice {
        js: &'static str,
        reinject_delay: Duration,
    },
    /// 只更新导航 URL, 无注入。
    TrackUrlOnly,
}

pub fn page_load_action(finished: bool, url: &str, desktop_ua: bool) -> PageLoadAction {
    if finished && should_inject_viewport(desktop_ua, Some(url)) {
        PageLoadAction::InjectViewportTwice {
            js: DESKTOP_VIEWPORT_JS,
            reinject_delay: Duration::from_millis(VIEWPORT_REINJECT_DELAY_MS),
        }
    } else {
        PageLoadAction::TrackUrlOnly
    }
}

/// 宿主主循环命令 (shell-4): wry handler 与定时器线程都拿不到 WebView 引用
/// (wry WebView 非 Send, 且 on_page_load handler 是 Fn 闭包), 所有跨线程
/// WebView 动作经本通道排队, 宿主主循环 drain 后在真实 WebView 上执行。
/// 立即注入路 = handler 内同步入队 (队首), 300ms 回投路 = 定时器线程到点入队;
/// 通道 FIFO + 300ms 延迟保证双路次序 (契约测试锁)。
#[derive(Clone, PartialEq, Eq)]
pub enum LoginShellCommand {
    /// 在 WebView 上 evaluate 一段 JS (viewport 注入 / sg 会话取消)。
    EvaluateScript(String),
    /// 把一条 Set-Cookie 回写进 WebView cookie store (SEP 代理逐跳回写)。
    SetCookie { url: String, value: String },
}

impl std::fmt::Debug for LoginShellCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::EvaluateScript(_) => "LoginShellCommand::EvaluateScript",
            Self::SetCookie { .. } => "LoginShellCommand::SetCookie",
        })
    }
}

/// 排队版 WebView 句柄: handler 内的"立即 evaluate"= 同步入队,
/// 宿主 drain 时真正 evaluate (wry 架构边界, 见 LoginShellCommand 文档)。
pub struct QueuedWebView {
    pub commands: Sender<LoginShellCommand>,
}

impl ShellWebView for QueuedWebView {
    fn evaluate_script(&self, js: &str) -> Result<(), String> {
        self.commands
            .send(LoginShellCommand::EvaluateScript(js.to_string()))
            .map_err(|e| e.to_string())
    }
}

/// 生产 viewport 定时器: 到点把重注入命令投回宿主通道 (定时器线程不触 WebView)。
pub struct ChannelViewportScheduler {
    pub commands: Sender<LoginShellCommand>,
    pub timer: Arc<dyn ViewportTimer + Send + Sync>,
}

impl ViewportScheduler for ChannelViewportScheduler {
    fn schedule(&self, delay: Duration, js: &'static str) {
        let commands = self.commands.clone();
        self.timer.spawn_after(
            delay,
            Box::new(move || {
                let _ = commands.send(LoginShellCommand::EvaluateScript(js.to_string()));
            }),
        );
    }
}

/// host-runtime 义务 10 (shell-4 M2): 代次门控 viewport 回投调度器。
/// 登记时记当前代次; 到点代次已变(UA 重建发生)则丢弃不投 —
/// 旧代 300ms 定时器穿不过重建, 不会注入新 WebView。
/// 立即路仍走 QueuedWebView 同步入队(重建前 flush 保证在旧页执行)。
pub struct GatedChannelViewportScheduler {
    pub commands: Sender<LoginShellCommand>,
    pub timer: Arc<dyn ViewportTimer + Send + Sync>,
    pub generation: Arc<AtomicU32>,
}

impl ViewportScheduler for GatedChannelViewportScheduler {
    fn schedule(&self, delay: Duration, js: &'static str) {
        let commands = self.commands.clone();
        let generation = self.generation.clone();
        let scheduled_at = generation.load(Ordering::SeqCst);
        self.timer.spawn_after(
            delay,
            Box::new(move || {
                if generation.load(Ordering::SeqCst) != scheduled_at {
                    return; // 旧代命令: 重建已发生, 丢弃。
                }
                let _ = commands.send(LoginShellCommand::EvaluateScript(js.to_string()));
            }),
        );
    }
}

/// host-runtime 义务 10 (shell-4 M2): 重建前冲刷。
/// 把通道积压命令全部在旧 WebView(sink)上执行清空 — SetCookie 落共享
/// WebContext store 不丢, viewport/cancel JS 在旧页执行(幂等);
/// 执行完代次 +1, 在飞的旧代定时器到点被门控丢弃。
/// 返回冲刷条数。必须在 UA 转移与重建之前调用(生产接线锁)。
pub fn flush_before_rebuild<S: ShellCommandSink>(
    commands: &Receiver<LoginShellCommand>,
    old_sink: &S,
    generation: &AtomicU32,
) -> usize {
    let n = drain_login_shell_commands(commands, old_sink);
    generation.fetch_add(1, Ordering::SeqCst);
    n
}

/// cookie 回写 sink (drain 消费 SetCookie 命令的能力面)。
pub trait ShellCommandSink: ShellWebView {
    fn set_cookie(&self, url: &str, value: &str) -> Result<(), String>;
}

/// 宿主主循环消费命令 (返回处理条数)。测试用 fake sink; 生产传真实 WebView。
pub fn drain_login_shell_commands<S: ShellCommandSink>(
    commands: &Receiver<LoginShellCommand>,
    sink: &S,
) -> usize {
    let mut n = 0;
    while let Ok(cmd) = commands.try_recv() {
        match cmd {
            LoginShellCommand::EvaluateScript(js) => {
                let _ = sink.evaluate_script(&js);
            }
            LoginShellCommand::SetCookie { url, value } => {
                let _ = sink.set_cookie(&url, &value);
            }
        }
        n += 1;
    }
    n
}

/// Set-Cookie 值 → 带 URL 派生 domain/path 缺省的 cookie (纯函数, 可测)。
/// CookieManager.setCookie(url, value) 对位 = Chromium 网络栈 RFC 6265 语义
/// (审查 I2 裁决: reqwest cookie_store 侧即此口径, WebView 侧向其对齐):
/// - domain 缺省取 URL host, **无前缀点** — NSHTTPCookie 语义下裸 host 即
///   host-only (不带子域), 与 cookie_store 一致; 显式 Domain 保留原值。
/// - path 缺省按 RFC 6265 §5.1.4 default-path: 取请求 uri-path 最右 "/" 前
///   的目录 ("/portal/x" → "/portal"; "/x"/"/"/空路径 → "/"), **非恒 "/"**。
///   双 store 分歧裁决: 本函数为 WebView 侧唯一缺省注入点, 与 reqwest jar
///   (add_cookie_str 自算) 同口径 → 同一条无属性 Set-Cookie 两侧可见域/
///   路径一致 (dual_store_defaults_agree 契约锁)。
///   解析失败或 URL 无 host → None (回写丢弃, 对位 runCatching 容忍)。
pub fn cookie_with_url_defaults(url: &str, value: &str) -> Option<wry::cookie::Cookie<'static>> {
    let mut cookie = wry::cookie::Cookie::parse(value.to_string())
        .ok()?
        .into_owned();
    if cookie.domain().is_none() {
        cookie.set_domain(crate::jw_login::config::uri_host(url)?);
    }
    if cookie.path().is_none() {
        cookie.set_path(rfc6265_default_path(url));
    }
    Some(cookie)
}

/// RFC 6265 §5.1.4 default-path: uri-path 为空/非 "/" 开头/最右 "/" 在首位
/// → "/"; 否则取最右 "/" 前子串。query/fragment 不参与 (按 uri-path)。
fn rfc6265_default_path(url: &str) -> String {
    // 剥 scheme://authority 后的 uri-path (到 ? 或 # 止)。
    let path = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let path = match path.find('/') {
        Some(i) => &path[i..],
        None => "",
    };
    let path = path.split(['?', '#']).next().unwrap_or("");
    if path.is_empty() || !path.starts_with('/') {
        return "/".to_string();
    }
    match path.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(i) => path[..i].to_string(),
    }
}

impl ShellWebView for WebView {
    fn evaluate_script(&self, js: &str) -> Result<(), String> {
        WebView::evaluate_script(self, js).map_err(|e| e.to_string())
    }
}

impl ShellCommandSink for WebView {
    fn set_cookie(&self, url: &str, value: &str) -> Result<(), String> {
        let cookie = cookie_with_url_defaults(url, value)
            .ok_or_else(|| format!("cookie 无法解析或 URL 无 host: {url}"))?;
        WebView::set_cookie(self, &cookie).map_err(|e| e.to_string())
    }
}

impl WebContextIdentity for WebContext {
    fn context_id(&self) -> usize {
        self as *const WebContext as usize
    }
}

/// 登录壳 capture 会话态 (基线 cancelCapture :199-212 的桌面现状承载):
/// sg 会话取消 JS + 会话清空。fetchBudget / sgAdapterDialog / sgInteraction
/// 属 fetch 协议批与渲染批, 未落地部分记报告缺口, 本结构不吞已有语义。
pub struct LoginCaptureState {
    sg_session_id: Option<String>,
    commands: Sender<LoginShellCommand>,
}

impl LoginCaptureState {
    pub fn new(commands: Sender<LoginShellCommand>) -> Self {
        Self {
            sg_session_id: None,
            commands,
        }
    }

    pub fn set_sg_session(&mut self, session_id: String) {
        self.sg_session_id = Some(session_id);
    }

    pub fn sg_session_id(&self) -> Option<&str> {
        self.sg_session_id.as_deref()
    }
}

impl CaptureControl for LoginCaptureState {
    fn cancel_capture(&mut self) {
        if let Some(id) = self.sg_session_id.take() {
            // JSONObject.quote 对位 (JSON 字符串字面量转义)。
            let quoted = serde_json::Value::String(id).to_string();
            let _ = self
                .commands
                .send(LoginShellCommand::EvaluateScript(format!(
                    "window.SleepySgShim && window.SleepySgShim.cancelSession({quoted});"
                )));
        }
    }
}

/// 登录壳事件出口 (宿主 egui 侧消费; 全部 Send, 不触 GUI)。
#[derive(Clone)]
pub enum LoginShellEvent {
    DiagnosticSnapshot(u64, String),
    DiagnosticReplay(super::live_diagnostics::ReplayResult),
    PassiveNetwork(super::diag_network::NetworkEvent),
    /// 导航 URL 变化 (doUpdateVisitedHistory / onPageFinished 对位)。
    UrlChanged(String),
    /// 页面开始加载 (onPageStarted 对位, 基线 JwWebViewLoginScreen.kt
    /// :872; 宿主据此 `cancelCapture(dismissAdapter = false)` 并清零
    /// `sgDocumentUsed`, 不关闭适配脚本选择框, 不碰整帧抓取重试状态机)。
    PageStarted(String),
    /// 页面加载完成。
    PageFinished(String),
    /// 下载开始 (url, 建议保存路径)。
    DownloadStarted(String, PathBuf),
    /// 已取得下载页 UA 的原生计划；Debug 不展开 Cookie 或 URL。
    NativeDownloadReady(super::cookies::DownloadFetchPlan),
    /// 下载完成 (url, 实际路径, 是否成功)。
    DownloadCompleted(String, Option<PathBuf>, bool),
    /// 多帧捕获 JSON 回传 (evaluate_script_with_callback 原文) + 发起时的
    /// 代次号 (jw-login-retry 批次续作任务 2 新增: 迟到的旧代回调必须能
    /// 被宿主识别并丢弃, 不能被当成当前代的结果——`request_frame_capture`
    /// 调用方在每次全新"导入此页"点击时递增代次, 组内重试沿用同一代次)。
    FrameSnapshot(String, u32),
    /// 公共日历完成后的二次采样；两代次与原采集窗口一起核对。
    ThuVerification(String, u32, u32),
    /// `__sleepyBridge.onWiseduResult(json)` 常驻桥回传 (M-071 批次 A;
    /// 对位安卓 `WiseduBridge.onWiseduResult`, 任意时刻可达, 宿主状态机消费
    /// 留给批次 C/D)。
    WiseduResult(String),
    /// `__sleepyBridge.onSgInteraction(json)` 常驻桥回传 (对位安卓
    /// `WiseduBridge.onSgInteraction`)。
    SgInteraction(String),
    /// `__sleepyBridge.onSgInteractionAcknowledged(json)` 常驻桥回传 (对位安卓
    /// `WiseduBridge.onSgInteractionAcknowledged`)。
    SgInteractionAcknowledged(String),
}

impl std::fmt::Debug for LoginShellEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("LoginShellEvent")
            .field(&std::mem::discriminant(self))
            .finish()
    }
}

/// clippy 参数数量上限收口: `open_login_webview`/`rebuild_login_webview`
/// 原来各自把"这个 context 是否已挂过 sleepy-sep 协议"
/// (`&mut bool`)与"协议处理器现读的当前标识"(`Arc<Mutex<Option<String>>>`)
/// 当成两个独立形参, `rebuild_login_webview` 因此累计到 14 个参数,
/// 超出仓库 `clippy.toml` 的 `too-many-arguments-threshold = 13`。这两
/// 个字段本就是同一件事(sleepy-sep 协议的注册态)的两面, 合并成一个
/// 小结构体按值传递, 调用方原样构造、被调方原样解构字段, 不改变任何
/// 判定逻辑或字段本身的语义(字段文档见 `host_wiring.rs` 的
/// `LoginHost::sep_protocol_registered`/`sep_current_identifier`)。
pub struct SepProtocolState<'a> {
    pub registered: &'a mut bool,
    pub current_identifier: Arc<Mutex<Option<String>>>,
}

/// wry 登录窗装配 + 创建。**唯一窗口创建点; 测试禁调用** (本机固件 panic,
/// CI desktop-2 矩阵冒烟)。WebContext 由调用方持有并跨重建复用 —
/// CookieManager 全局共享语义的对位 (基线 :553,971-972)。
///
/// CI 冒烟标注: linux (WebKit2GTK 4.1 + egui/GLFW 循环共存) / windows (WebView2) /
/// macOS (WKWebView) 三平台各开一次本函数并 evaluate capture_script。
/// 命令通道由宿主创建并持有 Receiver (主循环 drain_login_shell_commands);
/// Sender 交 handler/定时器/capture 控制器共享。
pub fn open_login_webview<W: wry::raw_window_handle::HasWindowHandle>(
    parent: &W,
    context: &mut WebContext,
    config: &LoginShellConfig,
    events: Arc<Mutex<Vec<LoginShellEvent>>>,
    commands: Sender<LoginShellCommand>,
    timer: Arc<dyn ViewportTimer + Send + Sync>,
    sep_jar: Arc<Mutex<dyn crate::jw_login::cookies::CookieJar + Send>>,
    navigation: Arc<Mutex<NavigationUrlState>>,
    generation: Arc<AtomicU32>,
    sep_protocol: SepProtocolState<'_>,
) -> wry::Result<WebView> {
    // SEP XRW 装配门 (基线 JwWebViewClientBuilder.kt:82,90):
    // school.url.contains("ucas.ac.cn") 才挂剥离处理器; 初始 SEP URL 改写
    // 自定义 scheme 走 with_asynchronous_custom_protocol (wry 缺口对位,
    // 见 sep_protocol 模块头)。非 SEP 学校零改动。transport 构建失败
    // (TLS 后端等) → 降级原生 https 直连不改写不挂处理器 (基线异常兜底对位)。
    let sep_transport = if crate::jw_login::config::assemble_sep_xrw(&config.url) {
        ReqwestSepTransport::new().ok()
    } else {
        None
    };
    let sep_enabled = sep_transport.is_some();
    let initial_url = if sep_enabled {
        sep_initial_url(&config.url)
    } else {
        config.url.clone()
    };
    let mut builder = WebViewBuilder::new_with_web_context(context)
        .with_url(initial_url)
        .with_hotkeys_zoom(true)
        .with_navigation_handler({
            let events = events.clone();
            move |url| {
                if let Ok(mut sink) = events.lock() {
                    sink.push(LoginShellEvent::UrlChanged(url));
                }
                true
            }
        })
        .with_on_page_load_handler({
            let events = events.clone();
            let desktop = config.desktop_ua;
            // 义务 10 (M2): 回投路走代次门控 — 重建后旧代定时器到点丢弃。
            let scheduler = GatedChannelViewportScheduler {
                commands: commands.clone(),
                timer,
                generation: generation.clone(),
            };
            let view = QueuedWebView {
                commands: commands.clone(),
            };
            let navigation = navigation.clone();
            move |event, url| {
                let finished = matches!(event, PageLoadEvent::Finished);
                if matches!(event, PageLoadEvent::Started) {
                    if let Ok(mut sink) = events.lock() {
                        sink.push(LoginShellEvent::PageStarted(url.clone()));
                    }
                }
                if finished {
                    if let Ok(mut sink) = events.lock() {
                        sink.push(LoginShellEvent::PageFinished(url.clone()));
                    }
                    // I3: onPageFinished 更新 lastUrl (基线 :1071), UA 重建
                    // 前经 prepare_rebuild_url 消费 — 登录中途切 UA 停在
                    // 当前页, 不回退入口页。
                    if let Ok(mut nav) = navigation.lock() {
                        nav.on_page_finished(Some(&url));
                    }
                }
                // 双路真实接线 (shell-4): 立即路同步入队, 300ms 回投路由
                // ChannelViewportScheduler 定时线程到点入队; 宿主主循环 drain
                // 后在真实 WebView evaluate。js 串只来自 page_load_action。
                let _ = dispatch_page_load(&view, &scheduler, finished, &url, desktop);
            }
        })
        .with_download_started_handler({
            let events = events.clone();
            move |url, path| {
                if let Ok(mut sink) = events.lock() {
                    sink.push(LoginShellEvent::DownloadStarted(url, path.clone()));
                }
                // 由 LoginHost 提取目标 URL 的 WebView Cookie，交原生预算执行。
                // 取消内核默认保存，避免绕过预算及写入建议路径。
                false
            }
        })
        // M-071 批次 A: __sleepyBridge 常驻桥 — 安卓 addJavascriptInterface 的对位。
        // 初始化脚本在 document_start 挂 window.__sleepyBridge, 页面任意时刻调用
        // 其三个方法时经 window.ipc.postMessage 回投, with_ipc_handler 接住后只做
        // 纯解析 + push 事件, 不碰 JwFetchRuntime (留给批次 C/D)。
        .with_initialization_script(SLEEPY_BRIDGE_INIT_JS)
        // 总台账 jw-zf-new-script 缺口 4: window.__sleepyDiagNetworkRecords
        // 被动网络记录器(对位安卓 DIAGNOSTIC_NETWORK_INSTALL_JS), zf_new
        // 拒绝重放 fetch 的学校(jwgl.qdc.edu.cn 等)靠它拿真实 XHR 响应。
        // document_start 挂载, 早于任何页面自身脚本, 每次导航 wry 都会
        // 重新执行一次, 不需要额外的 onPageFinished 重注入分支。
        .with_initialization_script(DIAG_NETWORK_INSTALL_JS)
        .with_ipc_handler({
            let events = events.clone();
            let generation = generation.clone();
            let created_generation = generation.load(Ordering::SeqCst);
            move |request: wry::http::Request<String>| {
                if generation.load(Ordering::SeqCst) != created_generation {
                    return;
                }
                let raw = request.into_body();
                if let Some(network) = super::diag_network::parse_network_ipc(&raw) {
                    if let Ok(mut sink) = events.lock() {
                        sink.push(LoginShellEvent::PassiveNetwork(network));
                    }
                    return;
                }
                if let Some(replay) = super::live_diagnostics::parse_replay_ipc(&raw) {
                    if let Ok(mut sink) = events.lock() {
                        sink.push(LoginShellEvent::DiagnosticReplay(replay));
                    }
                    return;
                }
                if let Some(message) = parse_bridge_ipc_message(&raw) {
                    if let Ok(mut sink) = events.lock() {
                        let event = match message {
                            BridgeIpcMessage::WiseduResult(json) => {
                                LoginShellEvent::WiseduResult(json)
                            }
                            BridgeIpcMessage::SgInteraction(json) => {
                                LoginShellEvent::SgInteraction(json)
                            }
                            BridgeIpcMessage::SgInteractionAcknowledged(json) => {
                                LoginShellEvent::SgInteractionAcknowledged(json)
                            }
                        };
                        sink.push(event);
                    }
                }
            }
        });
    if let Some(ua) = user_agent_for(config.desktop_ua) {
        builder = builder.with_user_agent(ua);
    }
    if sep_enabled {
        // 功能错误#4: 当前标识(UA)不论这次要不要重新挂协议都要更新,
        // 否则已经注册好的处理器会一直用上一次捕获的旧 UA——UA 会随
        // `toggle_desktop_ua` 变化。这一步两个平台都要做: Linux 协议
        // 跟着 `context` 存续、不一定每次重建都重新挂, 更依赖这个共享
        // 单元格带来最新值; Windows 每次重建都重新挂, 但挂的时间点在
        // `builder.build()` 之前, 这里先写好共享单元格同样能保证新
        // 处理器拿到最新 UA, 两个平台写法统一, 不必分支。
        let ua = user_agent_for(config.desktop_ua).map(str::to_string);
        if let Ok(mut slot) = sep_protocol.current_identifier.lock() {
            *slot = ua;
        }
        // Linux WebKitGTK 的自定义协议注册在 `WebContext` 上, 同一个
        // `context` 第二次调用会返回 `DuplicateCustomProtocol`(wry
        // 0.58.2 webkitgtk/web_context.rs:130-134、lib.rs:1152-1157)。
        // 这个 context 已经注册过就跳过, 不重复调用; 第一次(或者换了
        // 一个全新 context)才真的挂。
        //
        // 这条"同一注册只挂一次"的约束只在 Linux 成立: WebKitGTK 把
        // 自定义协议注册在 `WebContext` 上(wry 0.58.2 webkitgtk/mod.rs:
        // 384-385、web_context.rs:130), `toggle_desktop_ua` 重建复用同一个
        // `context` 时, 第二次挂同一个协议名会报
        // `DuplicateCustomProtocol`。Windows 的 WebView2 后端把协议表挂在
        // 每次 `WebViewBuilder::build` 产出的网页窗口自身上, 不经过
        // `WebContext`(webview2/mod.rs:531-536、1055、1082, 协议表取自
        // 本次 builder 的 attributes), 重建出的新窗口是一个全新的注册面,
        // 跳过注册就会让新窗口完全没有 `sleepy-sep` 处理器。`cfg!(target_os
        // = "linux")` 传给 `protocol_shared_with_context` 把这条平台差异
        // 显式标出来, 不再靠函数名暗示"只注册一次"这个只在 Linux 成立的
        // 前提。
        if should_register_sep_protocol(
            sep_enabled,
            *sep_protocol.registered,
            cfg!(target_os = "linux"),
        ) {
            if let Some(transport) = sep_transport {
                builder = attach_sep_protocol(
                    builder,
                    sep_jar,
                    Arc::new(transport),
                    sep_protocol.current_identifier,
                );
                *sep_protocol.registered = true;
            }
        }
    }
    // fix/jw-login-webview: 建窗先隐藏, `LoginHost` 第一次下发真实区域
    // (`set_bounds`)并确认后才显示, 避免 wry 默认 200x200 边界先在左上角
    // 闪现一下。
    builder.with_visible(false).build_as_child(parent)
}

/// UA 切换生产入口 (测试禁调用 — 重建闭包创建真实 WebView):
/// 转移函数保证 cancelCapture→取反→key++ 后, 用调用方持有的同一 WebContext
/// 走唯一窗口创建点重建。旧 WebView 由宿主 drop (wry 析构即销毁, 对位安卓
/// onRelease destroy)。返回新 WebView + 上下文恒等证据 + 字段序轨迹。
/// I3: 转移函数前先 prepare_rebuild_url — 重建加载当前导航 URL (基线
/// :1079 loadUrl(lastUrl)), 不回退入口页。navigation 由宿主创建并以
/// Arc 共享给 page-load handler (Finished 自动更新)。
pub fn rebuild_login_webview<W: wry::raw_window_handle::HasWindowHandle>(
    parent: &W,
    context: &mut WebContext,
    config: &mut LoginShellConfig,
    capture: &mut LoginCaptureState,
    events: Arc<Mutex<Vec<LoginShellEvent>>>,
    commands: Sender<LoginShellCommand>,
    pending: &Receiver<LoginShellCommand>,
    timer: Arc<dyn ViewportTimer + Send + Sync>,
    sep_jar: Arc<Mutex<dyn crate::jw_login::cookies::CookieJar + Send>>,
    navigation: Arc<Mutex<NavigationUrlState>>,
    generation: Arc<AtomicU32>,
    old_webview: &WebView,
    sep_protocol: SepProtocolState<'_>,
) -> wry::Result<UaRebuild<WebView>> {
    // I3: 先消费 lastUrl 再转移 (闭包经 config.url 传给 with_url)。
    if let Ok(nav) = navigation.lock() {
        prepare_rebuild_url(config, &nav);
    }
    // 义务 10 (M2): 重建前冲刷 — 旧代积压命令全部在旧 WebView 执行清空,
    // 代次 +1 使在飞旧代定时器到点被门控丢弃。必须先于 UA 转移与重建。
    flush_before_rebuild(pending, old_webview, &generation);
    let rebuilt = toggle_desktop_ua_and_rebuild(config, capture, context, |ctx, cfg| {
        open_login_webview(
            parent,
            ctx,
            cfg,
            events.clone(),
            commands.clone(),
            timer.clone(),
            sep_jar.clone(),
            navigation.clone(),
            generation.clone(),
            SepProtocolState {
                registered: sep_protocol.registered,
                current_identifier: sep_protocol.current_identifier.clone(),
            },
        )
    });
    Ok(UaRebuild {
        webview: rebuilt.webview?,
        context_id: rebuilt.context_id,
        steps: rebuilt.steps,
    })
}

/// 多帧捕获触发 (对已创建 WebView; 测试禁调用)。回传原文进事件出口,
/// 解包走 frames::unwrap_capture_response (纯函数, 已测)。`script` 由
/// 调用方传入(`host::jw_frame_host::JwFrameHost::request_capture`/`tick`
/// 产出, 首轮与各重试轮用同一份模板, 本函数不重新决定脚本内容);
/// `generation` 原样打在回传事件上, 供宿主辨认迟到的旧代回调。
pub fn request_frame_capture(
    webview: &WebView,
    script: &str,
    generation: u32,
    events: Arc<Mutex<Vec<LoginShellEvent>>>,
) -> wry::Result<()> {
    webview.evaluate_script_with_callback(script, move |raw| {
        if let Ok(mut sink) = events.lock() {
            sink.push(LoginShellEvent::FrameSnapshot(raw, generation));
        }
    })
}

/// cookie 提取 → "Cookie" 请求头值 (CookieManager.getCookie 对位)。
/// wry cookies_for_url 已按域/路径/安全过滤, join "; " 与安卓格式一致。
/// 真实 reqwest jar 回写归 shell-3; 本函数只在已创建 WebView 上调用。
pub fn cookie_header_from_webview(webview: &WebView, url: &str) -> wry::Result<Option<String>> {
    let cookies = webview.cookies_for_url(url)?;
    if cookies.is_empty() {
        return Ok(None);
    }
    Ok(Some(
        cookies
            .iter()
            .map(|c| format!("{}={}", c.name(), c.value()))
            .collect::<Vec<_>>()
            .join("; "),
    ))
}

/// 功能错误#4 抽出的纯决策, 供 `open_login_webview` 消费。"已注册过就
/// 跳过"这条约束本身是平台相关的, 不是两个平台共有的规则:
///
/// - Linux WebKitGTK 把自定义协议注册在 `WebContext` 上(wry 0.58.2
///   webkitgtk/mod.rs:384-385、web_context.rs:130), 同一个 `context` 第二次
///   调用 `with_asynchronous_custom_protocol` 会返回
///   `DuplicateCustomProtocol`(web_context.rs:130-134、lib.rs:1152-1157)。
///   `toggle_desktop_ua` 重建复用同一个 `context`, 所以这个 context 已经
///   注册过就必须跳过, 不能重复调用。
/// - Windows WebView2 把协议表挂在每次 `WebViewBuilder::build` 产出的
///   网页窗口自身上, 不经过 `WebContext`(webview2/mod.rs:531-536、1055、
///   1082, 协议表取自本次 builder 的 attributes)。重建出的新窗口是一个
///   全新的注册面, 跳过注册会让新窗口完全没有 `sleepy-sep` 处理器, 必须
///   每次重建都重新调用 `attach_sep_protocol`。
///
/// `protocol_shared_with_context` 由调用方传入(生产面传
/// `cfg!(target_os = "linux")`), 显式标出"这次注册是否跟着 context 走,
/// 还是跟着单个网页窗口走"——只有共享 context 且已经注册过才跳过;
/// 不共享时, 不论是否注册过都该再注册一次。抽成纯函数、取值直接传参
/// 是为了不建真实窗口、不依赖运行平台也能把"启用/未启用 ×
/// 共享/不共享 × 已注册/未注册"八种组合穷举测到。
fn should_register_sep_protocol(
    sep_enabled: bool,
    already_registered: bool,
    protocol_shared_with_context: bool,
) -> bool {
    sep_enabled && !(protocol_shared_with_context && already_registered)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能错误#4: 第一次遇到需要 SEP 协议的页面(这个 context 还没
    /// 挂过)应该真的注册——不论协议是否随 context 共享, 还没注册过
    /// 就该注册。
    #[test]
    fn should_register_sep_protocol_registers_first_time() {
        assert!(should_register_sep_protocol(true, false, true));
        assert!(should_register_sep_protocol(true, false, false));
    }

    /// 功能错误#4(Linux): 协议随 context 共享(WebKitGTK, 传
    /// `protocol_shared_with_context = true`)且这个 context 已经挂过
    /// 一次之后, 即使后续重建(切换标识/UA)仍然命中 SEP 门, 也不能
    /// 再调用一次 `attach_sep_protocol`——否则就是修复前的
    /// `DuplicateCustomProtocol`。
    #[test]
    fn should_register_sep_protocol_skips_when_shared_and_already_registered() {
        assert!(!should_register_sep_protocol(true, true, true));
    }

    /// Windows 重建修复: 协议不随 context 共享(WebView2, 传
    /// `protocol_shared_with_context = false`)时, 即使上一个网页窗口
    /// 已经注册过, 重建出的新窗口是全新的注册面, 仍然必须再注册一次
    /// ——否则新窗口里的 `sleepy-sep` 请求没有处理器, 对应修复前
    /// Windows 切换标识后白屏/请求落空的缺陷。
    #[test]
    fn should_register_sep_protocol_registers_again_when_not_shared() {
        assert!(should_register_sep_protocol(true, true, false));
    }

    /// 不是 SEP 学校时无论是否注册过、是否共享 context, 都不该触发
    /// (本来就不会构造 `transport`, 这里只确认守卫本身不会被绕过去
    /// 误触发)。
    #[test]
    fn should_register_sep_protocol_never_fires_when_not_sep_enabled() {
        assert!(!should_register_sep_protocol(false, false, false));
        assert!(!should_register_sep_protocol(false, false, true));
        assert!(!should_register_sep_protocol(false, true, false));
        assert!(!should_register_sep_protocol(false, true, true));
    }
}
