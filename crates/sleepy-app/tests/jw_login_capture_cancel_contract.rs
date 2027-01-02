//! M-071 批次 B — `LoginCaptureState::cancel_capture` 核对与补测。
//!
//! 基线 (b356e2349) `JwWebViewLoginScreen.kt:196-212` `cancelCapture`:
//! `sgSessionId` 非空才经 shim 发取消脚本并清空; 无会话时是 no-op, 不产出
//! 任何命令。桌面侧 `LoginCaptureState`(`jw_login/shell.rs`) 是该方法的
//! 取消脚本注入半成品的收口: 核对它产出的 `LoginShellCommand::EvaluateScript`
//! 能被批次 A 已有的 `drain_login_shell_commands` 正确 drain 到真实 WebView
//! sink 上, 字符串转义与 `JwFetchRuntime::cancel_capture` 的
//! `sleepy_jw::orgjson::android_quote` 口径一致 (`JSONObject.quote` 对位)。

use std::sync::mpsc::channel;
use std::sync::Mutex;

use sleepy_app::jw_login::runtime::ShellWebView;
use sleepy_app::jw_login::shell::{
    drain_login_shell_commands, LoginCaptureState, LoginShellCommand, ShellCommandSink,
};

#[derive(Default)]
struct RecordingSink {
    evaluated: Mutex<Vec<String>>,
}

impl ShellWebView for RecordingSink {
    fn evaluate_script(&self, js: &str) -> Result<(), String> {
        self.evaluated.lock().unwrap().push(js.to_string());
        Ok(())
    }
}

impl ShellCommandSink for RecordingSink {
    fn set_cookie(&self, _url: &str, _value: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn cancel_capture_with_session_queues_quoted_shim_cancel_script() {
    let (tx, rx) = channel();
    let mut capture = LoginCaptureState::new(tx);
    capture.set_sg_session("cap-1".to_string());
    assert_eq!(capture.sg_session_id(), Some("cap-1"));

    sleepy_app::jw_login::runtime::CaptureControl::cancel_capture(&mut capture);

    assert_eq!(capture.sg_session_id(), None, "取消后会话号必须清空");
    let sink = RecordingSink::default();
    let n = drain_login_shell_commands(&rx, &sink);
    assert_eq!(n, 1, "一次取消只产出一条命令");
    let evaluated = sink.evaluated.lock().unwrap();
    assert_eq!(
        evaluated.as_slice(),
        [r#"window.SleepySgShim && window.SleepySgShim.cancelSession("cap-1");"#]
    );
}

#[test]
fn cancel_capture_without_session_is_noop() {
    let (tx, rx) = channel();
    let mut capture = LoginCaptureState::new(tx);

    sleepy_app::jw_login::runtime::CaptureControl::cancel_capture(&mut capture);

    let sink = RecordingSink::default();
    let n = drain_login_shell_commands(&rx, &sink);
    assert_eq!(n, 0, "无会话取消是 no-op, 基线 :199-200 对位");
}

#[test]
fn cancel_capture_quotes_special_characters_like_android_quote() {
    let (tx, rx) = channel();
    let mut capture = LoginCaptureState::new(tx);
    // JSONObject.quote 对位: 双引号与反斜杠需转义, 校验命令字面量没有破坏
    // JS 字符串边界 (只断言能解析回同一原串, 不绑死具体转义细节)。
    capture.set_sg_session("cap\"with\\quote".to_string());
    sleepy_app::jw_login::runtime::CaptureControl::cancel_capture(&mut capture);

    let sink = RecordingSink::default();
    drain_login_shell_commands(&rx, &sink);
    let evaluated = sink.evaluated.lock().unwrap();
    assert_eq!(evaluated.len(), 1);
    let js = &evaluated[0];
    assert!(js.starts_with("window.SleepySgShim && window.SleepySgShim.cancelSession("));
    let quoted_start = js.find('(').unwrap() + 1;
    let quoted_end = js.rfind(')').unwrap();
    let quoted = &js[quoted_start..quoted_end];
    let round_tripped: String = serde_json::from_str(quoted).expect("必须是合法 JSON 字符串字面量");
    assert_eq!(round_tripped, "cap\"with\\quote");
}

/// 命令类型核对: `LoginCaptureState::cancel_capture` 与
/// `JwFetchRuntime::cancel_capture`(host 侧预算/交互清理) 都产出
/// `LoginShellCommand::EvaluateScript`, 两条半成品经同一个
/// `drain_login_shell_commands` 通道汇合 — 批次 C `JwFetchSession` 的
/// `take_pending_scripts` 取走的脚本字符串与这里的命令变体是同一枚举。
#[test]
fn cancel_capture_command_variant_matches_login_shell_command_evaluate_script() {
    let (tx, rx) = channel();
    let mut capture = LoginCaptureState::new(tx);
    capture.set_sg_session("cap-2".to_string());
    sleepy_app::jw_login::runtime::CaptureControl::cancel_capture(&mut capture);
    let cmd = rx.try_recv().expect("应产出一条命令");
    assert!(matches!(cmd, LoginShellCommand::EvaluateScript(_)));
}
