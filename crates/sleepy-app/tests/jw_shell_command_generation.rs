//! host-runtime 义务 10: shell-4 M2 命令代次接线。
//! 递延台账原文 (task-shell-4-report.md §8 concern 7): LoginShellCommand
//! 无代次标记, UA 重建不冲刷旧代命令 — 旧代 viewport/cancelSession/SetCookie
//! 重建后被 drain 到新 WebView。处置 = 重建前 flush + 契约:
//! 1. flush_before_rebuild: 重建前把通道积压命令在旧 WebView 上执行清空
//!    (SetCookie 落共享 WebContext store 不丢; viewport/cancel JS 在旧页执行),
//!    随后代次 +1;
//! 2. GatedChannelViewportScheduler: 300ms 回投路登记时记代次, 到点代次
//!    已变(重建发生)则丢弃不投 — 旧代定时器穿不过重建;
//! 3. open/rebuild 生产接线换用上述两件(源扫描锁, GUI 禁跑)。
//!    锁定契约的裸通道生产件与 drain_login_shell_commands 语义零改动。

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sleepy_app::jw_login::config::DESKTOP_VIEWPORT_JS;
use sleepy_app::jw_login::runtime::ViewportTimer;
use sleepy_app::jw_login::runtime::{ShellWebView, ViewportScheduler};
use sleepy_app::jw_login::shell::{
    flush_before_rebuild, GatedChannelViewportScheduler, LoginShellCommand, ShellCommandSink,
};

/// 定时器登记的一项延时任务: (延时, 到期执行的闭包)。
type DelayedTask = (Duration, Box<dyn FnOnce() + Send + 'static>);

#[derive(Default)]
struct ManualTimer {
    tasks: Mutex<Vec<DelayedTask>>,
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
struct RecordingSink {
    evaluated: Mutex<Vec<String>>,
    cookies: Mutex<Vec<(String, String)>>,
}

impl ShellWebView for RecordingSink {
    fn evaluate_script(&self, js: &str) -> Result<(), String> {
        self.evaluated.lock().unwrap().push(js.to_string());
        Ok(())
    }
}

impl ShellCommandSink for RecordingSink {
    fn set_cookie(&self, url: &str, value: &str) -> Result<(), String> {
        self.cookies
            .lock()
            .unwrap()
            .push((url.to_string(), value.to_string()));
        Ok(())
    }
}

#[test]
fn gated_scheduler_suppresses_reinject_when_generation_changed_before_fire() {
    let (tx, rx) = channel();
    let timer = Arc::new(ManualTimer::default());
    let generation = Arc::new(AtomicU32::new(7));
    let sched = GatedChannelViewportScheduler {
        commands: tx,
        timer: timer.clone(),
        generation: generation.clone(),
    };
    sched.schedule(Duration::from_millis(300), DESKTOP_VIEWPORT_JS);
    // 定时器到点前发生 UA 重建 → 代次递增。
    generation.fetch_add(1, Ordering::SeqCst);
    timer.fire_all();
    assert!(rx.try_recv().is_err(), "旧代 viewport 回投必须被代次门丢弃");
}

#[test]
fn gated_scheduler_delivers_reinject_when_generation_unchanged() {
    let (tx, rx) = channel();
    let timer = Arc::new(ManualTimer::default());
    let generation = Arc::new(AtomicU32::new(7));
    let sched = GatedChannelViewportScheduler {
        commands: tx,
        timer: timer.clone(),
        generation: generation.clone(),
    };
    sched.schedule(Duration::from_millis(300), DESKTOP_VIEWPORT_JS);
    timer.fire_all();
    assert_eq!(
        rx.try_recv(),
        Ok(LoginShellCommand::EvaluateScript(
            DESKTOP_VIEWPORT_JS.to_string()
        ))
    );
}

#[test]
fn flush_before_rebuild_executes_pending_on_old_sink_then_bumps_generation() {
    let (tx, rx) = channel();
    tx.send(LoginShellCommand::EvaluateScript("stale-viewport".into()))
        .unwrap();
    tx.send(LoginShellCommand::SetCookie {
        url: "https://sep.ucas.ac.cn/a".into(),
        value: "JSESSIONID=x; Path=/".into(),
    })
    .unwrap();
    let old_sink = RecordingSink::default();
    let generation = Arc::new(AtomicU32::new(3));
    let n = flush_before_rebuild(&rx, &old_sink, &generation);
    assert_eq!(n, 2, "积压两条全部在旧 WebView 执行");
    assert_eq!(*old_sink.evaluated.lock().unwrap(), ["stale-viewport"]);
    assert_eq!(
        *old_sink.cookies.lock().unwrap(),
        [(
            "https://sep.ucas.ac.cn/a".to_string(),
            "JSESSIONID=x; Path=/".to_string()
        )]
    );
    assert_eq!(generation.load(Ordering::SeqCst), 4, "flush 后代次 +1");
    assert!(
        rx.try_recv().is_err(),
        "通道已清空, 旧命令不会 drain 到新 WebView"
    );
}

#[test]
fn m2_end_to_end_flush_plus_gate_keeps_old_generation_off_new_webview() {
    // 场景: 旧代页面 Finished 双注入(立即路已 drain, 300ms 回投在飞),
    // 通道里还压着一条旧代 SetCookie; 此刻 UA 重建。
    let (tx, rx) = channel();
    let timer = Arc::new(ManualTimer::default());
    let generation = Arc::new(AtomicU32::new(0));
    let sched = GatedChannelViewportScheduler {
        commands: tx.clone(),
        timer: timer.clone(),
        generation: generation.clone(),
    };
    sched.schedule(Duration::from_millis(300), DESKTOP_VIEWPORT_JS);
    tx.send(LoginShellCommand::SetCookie {
        url: "https://sep.ucas.ac.cn/b".into(),
        value: "a=1".into(),
    })
    .unwrap();
    let old_sink = RecordingSink::default();
    assert_eq!(flush_before_rebuild(&rx, &old_sink, &generation), 1);
    // 重建后旧代 300ms 定时器到点 → 门控丢弃。
    timer.fire_all();
    assert!(rx.try_recv().is_err(), "重建后新 WebView 通道必须干净");
    // 新代页面的回投正常投递。
    sched.schedule(Duration::from_millis(300), DESKTOP_VIEWPORT_JS);
    timer.fire_all();
    assert_eq!(
        rx.try_recv(),
        Ok(LoginShellCommand::EvaluateScript(
            DESKTOP_VIEWPORT_JS.to_string()
        ))
    );
}

#[test]
fn production_open_and_rebuild_wire_flush_and_gated_scheduler() {
    // GUI 禁跑 → 源扫描锁接线 (对位 jw_shell_sep_protocol_contract 手法)。
    let src = include_str!("../src/jw_login/shell.rs");
    let open_start = src.find("pub fn open_login_webview").expect("open 存在");
    let rebuild_start = src
        .find("\npub fn rebuild_login_webview")
        .expect("rebuild 存在");
    let open_body = &src[open_start..rebuild_start];
    let rebuild_body = &src[rebuild_start..];
    assert!(
        open_body.contains("GatedChannelViewportScheduler"),
        "open 的 viewport 回投必须走代次门控调度器"
    );
    let flush_pos = rebuild_body
        .find("flush_before_rebuild(")
        .expect("rebuild 必须先 flush 旧代积压");
    let toggle_pos = rebuild_body
        .find("toggle_desktop_ua_and_rebuild(")
        .expect("rebuild 走转移函数");
    assert!(flush_pos < toggle_pos, "flush 必须先于 UA 转移与重建");
    assert!(
        rebuild_body.contains("open_login_webview("),
        "rebuild 必须复用 open_login_webview 唯一创建点"
    );
}
