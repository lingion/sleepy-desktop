//! shell-4 登录壳宿主运行时契约。
//! 全部通过假 WebView / 假定时器 / 假 WebContext 运行，不创建窗口、GUI 或 GPU。
//! 基线 b356e2349: JwWebViewClientBuilder.kt:149-154 与
//! JwWebViewLoginScreen.kt:559-563, 971-974。

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use sleepy_app::jw_login::config::DESKTOP_VIEWPORT_JS;
use sleepy_app::jw_login::runtime::{
    dispatch_page_load, toggle_desktop_ua_and_rebuild, CaptureControl, ShellWebView,
    ViewportScheduler, WebContextIdentity,
};
use sleepy_app::jw_login::shell::{LoginShellConfig, PageLoadAction};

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
