//! shell-4 登录壳宿主运行时契约。
//! 全部通过假 WebView / 假定时器 / 假 WebContext 运行，不创建窗口、GUI 或 GPU。
//! 基线 b356e2349: JwWebViewClientBuilder.kt:149-154 与
//! JwWebViewLoginScreen.kt:559-563, 971-974。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sleepy_app::jw_login::config::DESKTOP_VIEWPORT_JS;
use sleepy_app::jw_login::runtime::{
    dispatch_page_load, toggle_desktop_ua_and_rebuild, CaptureControl, ShellWebView,
    ViewportScheduler, ViewportTimer, WebContextIdentity,
};
use sleepy_app::jw_login::shell::{
    cookie_with_url_defaults, drain_login_shell_commands, ChannelViewportScheduler,
    LoginCaptureState, LoginShellCommand, LoginShellConfig, PageLoadAction,
    QueuedWebView, ShellCommandSink,
};

#[derive(Default)]
struct FakeWebView {
    log: Rc<RefCell<Vec<String>>>,
}

impl ShellWebView for FakeWebView {
    fn evaluate_script(&self, js: &str) -> Result<(), String> {
        self.log.borrow_mut().push(format!("evaluate:{js}"));
        Ok(())
    }
}

struct FakeScheduler {
    log: Rc<RefCell<Vec<String>>>,
    due: RefCell<Option<(Duration, &'static str)>>,
}

impl ViewportScheduler for FakeScheduler {
    fn schedule(&self, delay: Duration, js: &'static str) {
        self.log.borrow_mut().push(format!("schedule:{}:{js}", delay.as_millis()));
        *self.due.borrow_mut() = Some((delay, js));
    }
}

impl FakeScheduler {
    /// 模拟宿主到点回投 (生产 = shell.rs 定时线程, 此处纯内存单次触发)。
    fn fire_due<W: ShellWebView>(&self, webview: &W) -> bool {
        let Some((_, js)) = self.due.borrow_mut().take() else { return false };
        let _ = webview.evaluate_script(js);
        true
    }
}

fn scheduler(log: Rc<RefCell<Vec<String>>>) -> FakeScheduler {
    FakeScheduler { log, due: RefCell::new(None) }
}

#[test]
fn page_finished_evaluates_immediately_then_schedules_the_same_js_for_300ms() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let view = FakeWebView { log: log.clone() };
    let mut timers = scheduler(log.clone());

    let action = dispatch_page_load(&view, &mut timers, true, "https://sep.ucas.ac.cn/", true);

    let immediate = format!("evaluate:{DESKTOP_VIEWPORT_JS}");
    let schedule = format!("schedule:300:{DESKTOP_VIEWPORT_JS}");
    assert_eq!(
        action,
        PageLoadAction::InjectViewportTwice {
            js: DESKTOP_VIEWPORT_JS,
            reinject_delay: Duration::from_millis(300),
        }
    );
    assert_eq!(log.borrow().as_slice(), [immediate.clone(), schedule.clone()]);
    assert!(timers.fire_due(&view));
    assert_eq!(
        log.borrow().as_slice(),
        [immediate.clone(), schedule, immediate.clone()]
    );
    assert!(!timers.fire_due(&view), "定时回投必须单次触发");
}

#[test]
fn non_finished_mobile_and_empty_url_neither_evaluate_nor_schedule() {
    for (finished, url, desktop) in [
        (false, "https://example.edu/", true),
        (true, "https://example.edu/", false),
        (true, "", true),
    ] {
        let log = Rc::new(RefCell::new(Vec::new()));
        let view = FakeWebView { log: log.clone() };
        let mut timers = scheduler(log.clone());
        assert_eq!(
            dispatch_page_load(&view, &mut timers, finished, url, desktop),
            PageLoadAction::TrackUrlOnly
        );
        assert!(log.borrow().is_empty());
        assert!(!timers.fire_due(&view));
    }
}

#[test]
fn delayed_injection_is_ordered_after_immediate_even_when_timer_fires_late() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let view = FakeWebView { log: log.clone() };
    let mut timers = scheduler(log.clone());
    let _ = dispatch_page_load(&view, &mut timers, true, "https://example.edu/", true);
    log.borrow_mut().push("spa-late-meta".to_string());
    assert!(timers.fire_due(&view));
    let immediate = format!("evaluate:{DESKTOP_VIEWPORT_JS}");
    assert_eq!(log.borrow().as_slice(), [
        immediate.clone(),
        format!("schedule:300:{DESKTOP_VIEWPORT_JS}"),
        "spa-late-meta".to_string(),
        immediate,
    ]);
}

struct FakeCapture {
    log: Rc<RefCell<Vec<String>>>,
}

impl CaptureControl for FakeCapture {
    fn cancel_capture(&mut self) {
        self.log.borrow_mut().push("cancelCapture".to_string());
    }
}

struct FakeContext {
    id: usize,
}

impl WebContextIdentity for FakeContext {
    fn context_id(&self) -> usize {
        self.id
    }
}

fn config() -> LoginShellConfig {
    LoginShellConfig {
        url: "https://webvpn.nbcc.edu.cn/login?next=%2Fjwgl".to_string(),
        desktop_ua: true,
        recreate_key: 7,
        declared_type: Some("classic_eams".to_string()),
    }
}

#[test]
fn ua_toggle_runs_cancel_flip_key_increment_then_rebuild_with_identical_context() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut capture = FakeCapture { log: log.clone() };
    let mut context = FakeContext { id: 0xC001E };
    let mut config = config();
    let original_url = config.url.clone();
    let original_type = config.declared_type.clone();

    let rebuilt = toggle_desktop_ua_and_rebuild(
        &mut config,
        &mut capture,
        &mut context,
        |received_context, received_config| {
            assert_eq!(received_context.id, 0xC001E);
            log.borrow_mut().push(format!(
                "rebuild:context={}:desktop={}:key={}",
                received_context.context_id(), received_config.desktop_ua, received_config.recreate_key
            ));
            "new-webview"
        },
    );

    assert_eq!(rebuilt.webview, "new-webview");
    assert_eq!(rebuilt.context_id, 0xC001E);
    assert!(!config.desktop_ua);
    assert_eq!(config.recreate_key, 8);
    assert_eq!(config.url, original_url);
    assert_eq!(config.declared_type, original_type);
    assert_eq!(
        log.borrow().as_slice(),
        [
            "cancelCapture".to_string(),
            format!("rebuild:context={}:desktop=false:key=8", 0xC001E),
        ]
    );
    assert_eq!(
        rebuilt.steps,
        ["cancelCapture", "desktopUa=false", "recreateKey=8", "rebuild:sameWebContext"]
            .map(str::to_string)
    );
}

#[test]
fn repeated_toggles_increment_generation_and_never_replace_context() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut capture = FakeCapture { log };
    let mut context = FakeContext { id: 42 };
    let mut config = config();
    for (expected_desktop, expected_key) in [(false, 8), (true, 9)] {
        let rebuilt = toggle_desktop_ua_and_rebuild(
            &mut config,
            &mut capture,
            &mut context,
            |ctx, _| ctx.id,
        );
        assert_eq!(rebuilt.webview, 42);
        assert_eq!(config.desktop_ua, expected_desktop);
        assert_eq!(config.recreate_key, expected_key);
    }
}

// ══ shell.rs 生产适配器契约 (通道/定时器/capture/cookie 缺省; 零真实 WebView) ══

#[derive(Default)]
struct ManualTimer {
    tasks: Mutex<Vec<(Duration, Box<dyn FnOnce() + Send + 'static>)>>,
}

impl ViewportTimer for ManualTimer {
    fn spawn_after(&self, delay: Duration, task: Box<dyn FnOnce() + Send + 'static>) {
        self.tasks.lock().unwrap().push((delay, task));
    }
}

impl ManualTimer {
    fn fire_all(&self) {
        let tasks: Vec<_> = self.tasks.lock().unwrap().drain(..).collect();
        for (_, task) in tasks {
            task();
        }
    }
}

#[derive(Default)]
struct FakeSink {
    evaluated: Mutex<Vec<String>>,
    cookies: Mutex<Vec<(String, String)>>,
}

impl ShellWebView for FakeSink {
    fn evaluate_script(&self, js: &str) -> Result<(), String> {
        self.evaluated.lock().unwrap().push(js.to_string());
        Ok(())
    }
}

impl ShellCommandSink for FakeSink {
    fn set_cookie(&self, url: &str, value: &str) -> Result<(), String> {
        self.cookies.lock().unwrap().push((url.to_string(), value.to_string()));
        Ok(())
    }
}

#[test]
fn channel_scheduler_queues_immediate_first_then_reinject_on_timer_fire() {
    let (tx, rx) = channel();
    let timer = Arc::new(ManualTimer::default());
    let sched = ChannelViewportScheduler {
        commands: tx.clone(),
        timer: timer.clone(),
    };
    let view = QueuedWebView { commands: tx };
    let action = dispatch_page_load(&view, &sched, true, "https://sep.ucas.ac.cn/", true);
    assert!(matches!(action, PageLoadAction::InjectViewportTwice { .. }));
    // 立即路已同步入队; 定时器未触发前通道只有一条。
    assert_eq!(
        rx.try_recv(),
        Ok(LoginShellCommand::EvaluateScript(DESKTOP_VIEWPORT_JS.to_string()))
    );
    assert!(rx.try_recv().is_err());
    timer.fire_all();
    assert_eq!(
        rx.try_recv(),
        Ok(LoginShellCommand::EvaluateScript(DESKTOP_VIEWPORT_JS.to_string()))
    );
    let tasks = timer.tasks.lock().unwrap();
    assert!(tasks.is_empty());
}

#[test]
fn drain_executes_evaluate_and_set_cookie_in_fifo_order() {
    let (tx, rx) = channel();
    tx.send(LoginShellCommand::EvaluateScript("first".into())).unwrap();
    tx.send(LoginShellCommand::SetCookie {
        url: "https://sep.ucas.ac.cn/a".into(),
        value: "JSESSIONID=x; Path=/".into(),
    })
    .unwrap();
    tx.send(LoginShellCommand::EvaluateScript("second".into())).unwrap();
    let sink = FakeSink::default();
    assert_eq!(drain_login_shell_commands(&rx, &sink), 3);
    assert_eq!(*sink.evaluated.lock().unwrap(), ["first", "second"]);
    assert_eq!(
        *sink.cookies.lock().unwrap(),
        [("https://sep.ucas.ac.cn/a".to_string(), "JSESSIONID=x; Path=/".to_string())]
    );
}

#[test]
fn cancel_capture_quotes_sg_session_js_and_clears_session_once() {
    let (tx, rx) = channel();
    let mut capture = LoginCaptureState::new(tx);
    capture.set_sg_session("s\"1\n".to_string());
    capture.cancel_capture();
    assert_eq!(capture.sg_session_id(), None);
    assert_eq!(
        rx.try_recv(),
        Ok(LoginShellCommand::EvaluateScript(
            "window.SleepySgShim && window.SleepySgShim.cancelSession(\"s\\\"1\\n\");".to_string()
        ))
    );
    capture.cancel_capture();
    assert!(rx.try_recv().is_err(), "无会话时不发 JS (基线 sgSessionId?.let)");
}

#[test]
fn ua_rebuild_with_production_capture_enqueues_cancel_before_rebuild_command() {
    let (tx, rx) = channel();
    let mut capture = LoginCaptureState::new(tx.clone());
    capture.set_sg_session("sess-1".to_string());
    let mut context = FakeContext { id: 9 };
    let mut config = config();
    let rebuilt = toggle_desktop_ua_and_rebuild(
        &mut config,
        &mut capture,
        &mut context,
        |_, cfg| {
            let _ = tx.send(LoginShellCommand::EvaluateScript(format!(
                "rebuild-marker:{}",
                cfg.recreate_key
            )));
            cfg.recreate_key
        },
    );
    assert_eq!(rebuilt.webview, 8);
    // cancelCapture 的 JS 必须先于重建标记入队 (字段序的通道级证据)。
    assert!(matches!(
        rx.try_recv(),
        Ok(LoginShellCommand::EvaluateScript(js)) if js.contains("cancelSession(\"sess-1\")")
    ));
    assert_eq!(
        rx.try_recv(),
        Ok(LoginShellCommand::EvaluateScript("rebuild-marker:8".to_string()))
    );
}

/// 修复轮 I2: RFC 6265 缺省口径 — 无 Domain → host-only (裸 host, 无前缀点,
/// NSHTTPCookie 语义下即 host-only), 无 Path → default-path = 请求 URI 目录
/// (最右 "/" 前), 非恒 "/"。原放宽值断言 (path 恒 "/") 已废, 改锁正确口径。
#[test]
fn cookie_defaults_follow_rfc6265_host_only_and_default_path() {
    // /appStore 的 default-path: 最右 '/' 在 index 0 → "/"。
    let c = cookie_with_url_defaults("https://sep.ucas.ac.cn/appStore", "a=1").unwrap();
    assert_eq!(c.name(), "a");
    assert_eq!(c.value(), "1");
    assert_eq!(c.domain(), Some("sep.ucas.ac.cn"));
    assert!(!c.domain().unwrap().starts_with('.'), "host-only 禁前缀点");
    assert_eq!(c.path(), Some("/"));
    // /portal/appStore 的 default-path = "/portal" (RFC 6265 §5.1.4)。
    let c = cookie_with_url_defaults("https://sep.ucas.ac.cn/portal/appStore", "a=1").unwrap();
    assert_eq!(c.path(), Some("/portal"));
    // 根路径 "/" 自身 → default-path "/"。
    let c = cookie_with_url_defaults("https://sep.ucas.ac.cn/", "a=1").unwrap();
    assert_eq!(c.path(), Some("/"));
    // 无路径 → default-path "/"。
    let c = cookie_with_url_defaults("https://sep.ucas.ac.cn", "a=1").unwrap();
    assert_eq!(c.path(), Some("/"));
    // 深层路径取最右 '/' 前目录, 不取首段。
    let c = cookie_with_url_defaults("https://sep.ucas.ac.cn/a/b/c.html", "a=1").unwrap();
    assert_eq!(c.path(), Some("/a/b"));
    // query 不参与 default-path (RFC 按 uri-path)。
    let c = cookie_with_url_defaults("https://sep.ucas.ac.cn/portal/x?q=1", "a=1").unwrap();
    assert_eq!(c.path(), Some("/portal"));
    // 显式属性原样保留 (Domain 前缀点归一为裸域, cookie crate parse 行为)。
    let c = cookie_with_url_defaults(
        "https://sep.ucas.ac.cn/appStore",
        "b=2; Domain=ucas.ac.cn; Path=/portal; Secure",
    )
    .unwrap();
    assert_eq!(c.domain(), Some("ucas.ac.cn"));
    assert_eq!(c.path(), Some("/portal"));
    assert_eq!(c.secure(), Some(true));
    assert!(cookie_with_url_defaults("not a url", "a=1").is_none());
}

/// 双 store 分歧裁决契约 (I2): 同一条无属性 Set-Cookie, reqwest jar 侧
/// (RFC 权威口径) 的可见域/路径 = WebView 侧 cookie 的 domain/path。
/// host-only: 子域不可见; default-path: 目录外不可见。两侧同口径。
#[test]
fn dual_store_defaults_agree_on_host_only_and_default_path() {
    use std::sync::Arc;
    let jar = Arc::new(reqwest::cookie::Jar::default());
    let mut bridge = sleepy_app::jw_login::cookie_bridge::ReqwestCookieJar::new(jar.clone());
    use sleepy_app::jw_login::cookies::CookieJar;
    bridge.set_cookie("https://sep.ucas.ac.cn/portal/appStore", "sid=9");
    let webview_cookie = cookie_with_url_defaults("https://sep.ucas.ac.cn/portal/appStore", "sid=9").unwrap();

    // host-only: 裸 host 一致, 子域两侧都不可见。
    assert_eq!(webview_cookie.domain(), Some("sep.ucas.ac.cn"));
    assert!(bridge.cookie_header("https://sub.sep.ucas.ac.cn/portal/x").is_none());
    // default-path: 两侧同为 /portal; 目录内可见, 目录外不可见。
    assert_eq!(webview_cookie.path(), Some("/portal"));
    assert_eq!(
        bridge.cookie_header("https://sep.ucas.ac.cn/portal/other"),
        Some("sid=9".to_string())
    );
    assert!(bridge.cookie_header("https://sep.ucas.ac.cn/elsewhere").is_none());
}
