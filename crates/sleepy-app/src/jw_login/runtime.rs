//! shell-4 登录壳宿主运行时接缝 — viewport 双路注入与 UA 切换重建。
//! 本模块不持有任何真实 GUI 对象: WebView / 定时器 / WebContext / capture
//! 控制器全部以 trait 注入, 生产适配器在 shell.rs, 测试用纯内存 fake。
//!
//! 基线 b356e2349:
//! - JwWebViewClientBuilder.kt:149-154 onPageFinished 立即 evaluateJavascript
//!   + postDelayed(300) 再 evaluate 同一 DESKTOP_VIEWPORT_JS。
//! - JwWebViewLoginScreen.kt:559-563 cancelCapture → desktopUa 取反 →
//!   uaSwitchReload++; :971-974 key(recreateKey) 销毁重建, CookieManager
//!   全局共享 (桌面 = 同一 WebContext)。

use std::time::Duration;

use super::shell::{page_load_action, LoginShellConfig, PageLoadAction};

/// 宿主 WebView 句柄的最小能力面 (wry WebView / 测试 fake 都实现)。
pub trait ShellWebView {
    fn evaluate_script(&self, js: &str) -> Result<(), String>;
}

/// 宿主定时器 (wry handler 内拿不到 WebView 引用, 300ms 回投只能走宿主
/// 事件循环/定时器; 生产 = shell.rs 定时线程回投任务通道, 测试 = 假定时器)。
/// &self: wry on_page_load handler 是 Fn 闭包, 登记口必须可共享调用。
pub trait ViewportScheduler {
    fn schedule(&self, delay: Duration, js: &'static str);
}

/// 延时执行接缝: 生产 = 单发 sleep 线程 (对位 shell-3 TimerAlarmPort 形态),
/// 测试 = 手动收集任务后确定性触发, 不真实等待。
pub trait ViewportTimer {
    fn spawn_after(&self, delay: Duration, task: Box<dyn FnOnce() + Send + 'static>);
}

/// 生产定时器: 到点执行一次 (viewport 重注入低频, 每页加载至多一条线程)。
pub struct ThreadViewportTimer;

impl ViewportTimer for ThreadViewportTimer {
    fn spawn_after(&self, delay: Duration, task: Box<dyn FnOnce() + Send + 'static>) {
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            task();
        });
    }
}

/// 立即注入 + 定时器登记的统一入口: page_load_action 算出的 js 串不再丢弃,
/// 两路消费的都是 action 里同一份 DESKTOP_VIEWPORT_JS, 且立即路严格先于
/// 定时器登记路 (基线 :151-153 顺序)。
pub fn dispatch_page_load<W: ShellWebView, S: ViewportScheduler>(
    webview: &W,
    scheduler: &S,
    finished: bool,
    url: &str,
    desktop_ua: bool,
) -> PageLoadAction {
    let action = page_load_action(finished, url, desktop_ua);
    if let PageLoadAction::InjectViewportTwice { js, reinject_delay } = &action {
        // 基线 view?.evaluateJavascript 的 nullable 容忍: evaluate 失败时
        // postDelayed 兜底路仍须挂上, 不因立即路错误而吞掉第二路。
        let _ = webview.evaluate_script(js);
        scheduler.schedule(*reinject_delay, js);
    }
    action
}

/// 进行中的多帧抓取/fetch 会话取消口 (基线 cancelCapture)。
pub trait CaptureControl {
    fn cancel_capture(&mut self);
}

/// WebContext 恒等证明口 (生产 = 引用地址; 测试 = 固定标签)。
/// 重建必须复用调用方持有的同一 WebContext, 否则 cookie jar 数据目录换实例,
/// 登录态丢失 (基线 CookieManager 全局共享语义)。
pub trait WebContextIdentity {
    fn context_id(&self) -> usize;
}

/// 一次 UA 切换的产物: 重建出的 WebView 句柄 + 上下文恒等证据 + 字段序轨迹。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UaRebuild<W> {
    pub webview: W,
    pub context_id: usize,
    pub steps: Vec<String>,
}

/// UA 切换转移函数 (基线 :559-563 + :971-974 的唯一承载点):
/// cancelCapture → desktop_ua = !desktop_ua → recreate_key += 1 →
/// 同一 WebContext 调重建闭包。url / declared_type 原样保留。
/// 重建闭包收到的是变更完成后的 config (desktop_ua 与 recreate_key 均已更新)。
pub fn toggle_desktop_ua_and_rebuild<W, C, X, F>(
    config: &mut LoginShellConfig,
    capture: &mut C,
    context: &mut X,
    rebuild: F,
) -> UaRebuild<W>
where
    C: CaptureControl,
    X: WebContextIdentity,
    F: FnOnce(&mut X, &LoginShellConfig) -> W,
{
    capture.cancel_capture();
    config.desktop_ua = !config.desktop_ua;
    config.recreate_key = config.recreate_key.wrapping_add(1);
    let webview = rebuild(context, config);
    let context_id = context.context_id();
    let steps = vec![
        "cancelCapture".to_string(),
        format!("desktopUa={}", config.desktop_ua),
        format!("recreateKey={}", config.recreate_key),
        "rebuild:sameWebContext".to_string(),
    ];
    UaRebuild { webview, context_id, steps }
}

