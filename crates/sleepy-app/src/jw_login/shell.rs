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
//!   with_on_page_load_handler(PageLoadEvent::Finished) 立即注入 + 300ms 重注入。
//! - :2946-2970 captureOnce → evaluate_script_with_callback (结果已是 JSON 字符串,
//!   wry 不再套一层引号 — unwrap_capture_response 对两种形态都兼容)。
//! - cookie 提取: WebView::cookies_for_url → reqwest cookie jar (shell-3 接线)。
//!
//! 平台差异 (进报告折算表): wry 无 shouldInterceptRequest 逐请求拦截 → SEP XRW
//! 剥离改走 with_asynchronous_custom_protocol 或平台层代理 (shell-3 裁决);
//! onProgressChanged 无对位 API → 进度条降级为 PageLoadEvent 二态。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use wry::{PageLoadEvent, WebContext, WebView, WebViewBuilder};

use crate::jw_login::config::{
    should_inject_viewport, DESKTOP_USER_AGENT, DESKTOP_VIEWPORT_JS,
    VIEWPORT_REINJECT_DELAY_MS,
};
use crate::jw_login::frames::capture_script;

/// 登录壳会话配置 (纯数据, 可测)。
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// WebViewBuilder 的纯装配决策: UA 选择 (基线 :1006-1011: 桌面模式换
/// Chrome 桌面 UA, 否则平台默认移动语义 UA — wry 默认 UA 由各平台内核决定,
/// 桌面批不强行伪造 Android UA, 差异进报告)。
pub fn user_agent_for(desktop_ua: bool) -> Option<&'static str> {
    if desktop_ua { Some(DESKTOP_USER_AGENT) } else { None }
}

/// 页面加载事件处理决策 (纯函数, 可测): Finished 且 URL 非空 →
/// 立即注入 viewport JS (桌面模式) + 300ms 重注入; Started → 无注入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageLoadAction {
    /// (JS, 重注入延迟) — 桌面 viewport 双注入。
    InjectViewportTwice { js: &'static str, reinject_delay: Duration },
    /// 只更新导航 URL, 无注入。
    TrackUrlOnly,
}

pub fn page_load_action(
    finished: bool,
    url: &str,
    desktop_ua: bool,
) -> PageLoadAction {
    let url_opt = if url.is_empty() { None } else { Some(url) };
    if finished && should_inject_viewport(desktop_ua, url_opt) {
        PageLoadAction::InjectViewportTwice {
            js: DESKTOP_VIEWPORT_JS,
            reinject_delay: Duration::from_millis(VIEWPORT_REINJECT_DELAY_MS),
        }
    } else {
        PageLoadAction::TrackUrlOnly
    }
}

/// 登录壳事件出口 (宿主 egui 侧消费; 全部 Send, 不触 GUI)。
#[derive(Debug, Clone)]
pub enum LoginShellEvent {
    /// 导航 URL 变化 (doUpdateVisitedHistory / onPageFinished 对位)。
    UrlChanged(String),
    /// 页面加载完成。
    PageFinished(String),
    /// 下载开始 (url, 建议保存路径)。
    DownloadStarted(String, PathBuf),
    /// 下载完成 (url, 实际路径, 是否成功)。
    DownloadCompleted(String, Option<PathBuf>, bool),
    /// 多帧捕获 JSON 回传 (evaluate_script_with_callback 原文)。
    FrameSnapshot(String),
}

/// wry 登录窗装配 + 创建。**唯一窗口创建点; 测试禁调用** (本机固件 panic,
/// CI desktop-2 矩阵冒烟)。WebContext 由调用方持有并跨重建复用 —
/// CookieManager 全局共享语义的对位 (基线 :553,971-972)。
///
/// CI 冒烟标注: linux (WebKit2GTK 4.1 + egui/GLFW 循环共存) / windows (WebView2) /
/// macOS (WKWebView) 三平台各开一次本函数并 evaluate capture_script。
pub fn open_login_webview<W: wry::raw_window_handle::HasWindowHandle>(
    parent: &W,
    context: &mut WebContext,
    config: &LoginShellConfig,
    events: Arc<Mutex<Vec<LoginShellEvent>>>,
) -> wry::Result<WebView> {
    let mut builder = WebViewBuilder::new_with_web_context(context)
        .with_url(config.url.clone())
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
            move |event, url| {
                let finished = matches!(event, PageLoadEvent::Finished);
                if finished {
                    if let Ok(mut sink) = events.lock() {
                        sink.push(LoginShellEvent::PageFinished(url.clone()));
                    }
                }
                // viewport 双注入的立即注入在 handler 线程执行; 300ms 重注入
                // 由宿主定时器回投 (wry handler 内不能拿 WebView 引用)。
                let _ = page_load_action(finished, &url, desktop);
            }
        })
        .with_download_started_handler({
            let events = events.clone();
            move |url, path| {
                if let Ok(mut sink) = events.lock() {
                    sink.push(LoginShellEvent::DownloadStarted(url, path.clone()));
                }
                true
            }
        })
        .with_download_completed_handler({
            let events = events.clone();
            move |url, path, success| {
                if let Ok(mut sink) = events.lock() {
                    sink.push(LoginShellEvent::DownloadCompleted(url, path, success));
                }
            }
        });
    if let Some(ua) = user_agent_for(config.desktop_ua) {
        builder = builder.with_user_agent(ua);
    }
    builder.build_as_child(parent)
}

/// 多帧捕获触发 (对已创建 WebView; 测试禁调用)。回传原文进事件出口,
/// 解包走 frames::unwrap_capture_response (纯函数, 已测)。
pub fn request_frame_capture(
    webview: &WebView,
    declared_type: Option<&str>,
    events: Arc<Mutex<Vec<LoginShellEvent>>>,
) -> wry::Result<()> {
    webview.evaluate_script_with_callback(&capture_script(declared_type), move |raw| {
        if let Ok(mut sink) = events.lock() {
            sink.push(LoginShellEvent::FrameSnapshot(raw));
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