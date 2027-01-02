//! host-runtime 义务 11 (sg-bridge 宿主装配面之二): 抓取运行时装配 —
//! evaluateFetchWithTimeout / cancelCapture / scheduleFetchTimeout /
//! onWaitingChanged 预算恢复钩子。
//! 基线(b356e2349) JwWebViewLoginScreen.kt:
//! - :417-427 evaluateFetchWithTimeout: 先 cancelCapture, budget.begin,
//!   sgAsset 时 sgSessionId=captureId + beginSession, 非 sg 走词法包装,
//!   evaluate 后立刻 scheduleFetchTimeout。
//! - :223-238 scheduleFetchTimeout: remainingMs null 即停; postDelayed
//!   max(remaining,1); 到点 left==0 → cancelCapture + CONTAINER_EMPTY_AFTER_DELAY
//!   超时报错; left>0 → 重排; left null → 链静默终止。
//! - :196-212 cancelCapture: budget.cancel + sgInteraction.cancelSession +
//!   shim cancelSession(quote(sessionId)) 注入。
//! - :877-881 onWaitingChanged: setWaiting(id, waiting); !waiting 重排超时。
//!   桌面缝: postDelayed → 宿主帧 tick 驱动的多定时器到期表(基线可叠定时器,
//!   每个到期回调独立判预算, 语义逐条对位); 真实 WebView evaluate 归 CI。

use std::cell::Cell;
use std::rc::Rc;

use sleepy_app::host::jw_fetch::scope_jw_fetch_script;
use sleepy_app::host::jw_fetch_runtime::JwFetchRuntime;
use sleepy_app::jw_login::frames::FrameCaptureStatus;
use sleepy_app::render::strings::{resolve_string, resolve_string_locale};
use sleepy_jw::catalog::School;

fn clock() -> (Rc<Cell<i64>>, impl Fn() -> i64 + Clone) {
    let cell = Rc::new(Cell::new(0_i64));
    let c = cell.clone();
    (cell, move || c.get())
}

fn school(ty: &str) -> School {
    School {
        name: "测试大学".to_owned(),
        url: "https://jw.example.edu.cn/login".to_owned(),
        ty: Some(ty.to_owned()),
        ..School::default()
    }
}

#[test]
fn fetch_timeout_string_matches_baseline_zh_and_en() {
    assert_eq!(
        resolve_string("jw_fetch_timeout"),
        "抓取超时：教务服务器长时间无响应，请检查网络后重试"
    );
    assert_eq!(
        resolve_string_locale("jw_fetch_timeout", "en"),
        "Fetch timed out: the server did not respond for a long time. Check your network and retry"
    );
}

#[test]
fn evaluate_non_sg_scopes_script_and_arms_timeout() {
    let (t, now) = clock();
    let mut rt = JwFetchRuntime::new(now, school("wisedu"));
    let js = "window.__sleepyBridge.onWiseduResult('{}')";
    let script = rt.evaluate_fetch_with_timeout(js, 20_000, "cap-1", false);
    assert_eq!(script, scope_jw_fetch_script(js, "cap-1"));
    assert_eq!(rt.budget().remaining_ms("cap-1"), Some(20_000));
    assert_eq!(rt.sg_session_id(), None, "非 sg 不开交互会话");
    // 到点前一拍不报错。
    t.set(19_999);
    assert!(rt.tick().is_none());
    t.set(20_000);
    let err = rt.tick().expect("20s 到点必报超时");
    assert_eq!(
        err.result.status,
        FrameCaptureStatus::ContainerEmptyAfterDelay
    );
    assert_eq!(err.hint, resolve_string("jw_fetch_timeout"));
    assert_eq!(rt.budget().capture_id(), None, "报错前 cancelCapture");
}

#[test]
fn evaluate_sg_uses_raw_js_and_begins_interaction_session() {
    let (_t, now) = clock();
    let mut rt = JwFetchRuntime::new(now, school("sg_asset"));
    let js = "fetch('/api').then(x=>window.__sleepyBridge.onWiseduResult(x))";
    let script = rt.evaluate_fetch_with_timeout(js, 120_000, "cap-sg", true);
    assert_eq!(script, js, "sg 脚本原样 evaluate, 不做词法包装");
    assert_eq!(rt.sg_session_id(), Some("cap-sg"));
    // 会话已开: 匹配 sessionId 的交互请求可入队展示。
    rt.sg_interaction_mut()
        .handle_request(r#"{"sessionId":"cap-sg","requestId":1,"kind":"alert","message":"hi"}"#);
    assert!(
        rt.sg_interaction().dialog_showing(),
        "beginSession 必须已生效"
    );
}

#[test]
fn evaluate_cancels_previous_capture_and_emits_shim_cancel() {
    let (_t, now) = clock();
    let mut rt = JwFetchRuntime::new(now, school("sg_asset"));
    rt.evaluate_fetch_with_timeout("a", 120_000, "old", true);
    rt.take_pending_scripts();
    rt.evaluate_fetch_with_timeout("b", 120_000, "new", true);
    let scripts = rt.take_pending_scripts();
    assert!(
        scripts
            .iter()
            .any(|s| s
                .contains("window.SleepySgShim && window.SleepySgShim.cancelSession(\"old\");")),
        "旧会话必须经 shim 取消, 实际: {scripts:?}"
    );
    assert_eq!(rt.sg_session_id(), Some("new"));
    assert_eq!(rt.budget().remaining_ms("old"), None);
}

#[test]
fn cancel_capture_clears_budget_session_and_queues_shim_script() {
    let (_t, now) = clock();
    let mut rt = JwFetchRuntime::new(now, school("sg_asset"));
    rt.evaluate_fetch_with_timeout("a", 120_000, "cap", true);
    rt.take_pending_scripts();
    rt.cancel_capture();
    assert_eq!(rt.budget().capture_id(), None);
    assert_eq!(rt.sg_session_id(), None);
    let scripts = rt.take_pending_scripts();
    assert_eq!(scripts.len(), 1);
    assert!(scripts[0].contains("cancelSession(\"cap\");"));
    // 再取消: 无会话不产脚本。
    rt.cancel_capture();
    assert!(rt.take_pending_scripts().is_empty());
}

#[test]
fn waiting_pauses_budget_and_timeout_chain_dies_silently() {
    let (t, now) = clock();
    let mut rt = JwFetchRuntime::new(now, school("wisedu"));
    rt.evaluate_fetch_with_timeout("js", 1_000, "cap", false);
    t.set(900);
    rt.set_waiting(true); // 暂停: remaining=100
    t.set(5_000); // 远超原到期点
    assert!(
        rt.tick().is_none(),
        "暂停中到点 left=null → 链静默终止, 禁误杀"
    );
    assert_eq!(rt.budget().capture_id(), Some("cap"), "预算保留");
    // 恢复: 重起表 + 重排超时(remaining=100)。
    rt.set_waiting(false);
    t.set(5_050);
    assert!(rt.tick().is_none());
    t.set(5_100);
    let err = rt.tick().expect("恢复后 100ms 到点报超时");
    assert_eq!(
        err.result.status,
        FrameCaptureStatus::ContainerEmptyAfterDelay
    );
}

#[test]
fn stale_timer_with_positive_remaining_reschedules_instead_of_erroring() {
    let (t, now) = clock();
    let mut rt = JwFetchRuntime::new(now, school("wisedu"));
    rt.evaluate_fetch_with_timeout("js", 1_000, "cap", false); // due=1000
    t.set(100);
    rt.set_waiting(true); // remaining=900
    t.set(200);
    rt.set_waiting(false); // 重排 due=1100, 旧 due=1000 仍在(基线定时器可叠)
    t.set(1_000);
    assert!(rt.tick().is_none(), "旧到期点 left=100>0 → 重排不报错");
    t.set(1_100);
    assert!(rt.tick().is_some(), "新到期点 left=0 → 报错");
}

#[test]
fn completed_capture_stops_timeout_chain() {
    let (t, now) = clock();
    let mut rt = JwFetchRuntime::new(now, school("wisedu"));
    rt.evaluate_fetch_with_timeout("js", 1_000, "cap", false);
    assert!(rt.budget_mut().complete("cap"));
    t.set(10_000);
    assert!(rt.tick().is_none(), "协议结果已终结预算, 定时器不得再报错");
}

#[test]
fn waiting_log_drain_applies_budget_and_rearms_on_resume() {
    let (t, now) = clock();
    let mut rt = JwFetchRuntime::new(now, school("sg_asset"));
    rt.evaluate_fetch_with_timeout("js", 1_000, "cap", true);
    // 交互层进入等待(弹窗展示) → waiting_log 追加 true。
    rt.sg_interaction_mut()
        .handle_request(r#"{"sessionId":"cap","requestId":1,"kind":"alert","message":"hi"}"#);
    t.set(400);
    rt.drain_waiting_changes();
    assert_eq!(rt.budget().remaining_ms("cap"), None, "等待中预算暂停");
    // 用户点掉弹窗 → waiting false → 恢复并重排。
    rt.sg_interaction_mut().click_positive();
    t.set(5_000);
    rt.drain_waiting_changes();
    assert_eq!(
        rt.budget().remaining_ms("cap"),
        Some(600),
        "暂停折算 600 恢复起表"
    );
    t.set(5_599);
    assert!(rt.tick().is_none());
    t.set(5_600);
    assert!(rt.tick().is_some(), "恢复后重排的超时到点生效");
}

/// G06-18d: sleepy-jw interaction.rs 的 ack.error 空白缺省兜底写死中文
/// 字面量, 未走字符串资源; 宿主层 sg_interaction_error_text 必须替换为
/// 按语言环境解析的字符串资源取值, 而真实脚本错误文案原样透传。
#[test]
fn sg_interaction_error_text_resolves_blank_ack_fallback_via_string_resource() {
    let (_t, now) = clock();
    let mut rt = JwFetchRuntime::new(now, school("sg_asset"));
    rt.evaluate_fetch_with_timeout("js", 1_000, "cap-sg", true);
    rt.sg_interaction_mut()
        .handle_request(r#"{"sessionId":"cap-sg","requestId":1,"kind":"alert"}"#);
    rt.sg_interaction_mut().click_positive();
    rt.sg_interaction_mut().handle_acknowledged(
        r#"{"sessionId":"cap-sg","requestId":1,"attemptId":1,"accepted":false,"error":""}"#,
    );
    assert_eq!(rt.sg_interaction().error_text(), "抓取返回格式异常");
    assert_eq!(
        rt.sg_interaction_error_text(),
        resolve_string("jw_fetch_format_error"),
        "空白 ack.error 必须换成字符串资源, 不是裸写死中文"
    );
}

#[test]
fn sg_interaction_error_text_passes_through_real_script_error_unchanged() {
    let (_t, now) = clock();
    let mut rt = JwFetchRuntime::new(now, school("sg_asset"));
    rt.evaluate_fetch_with_timeout("js", 1_000, "cap-sg", true);
    rt.sg_interaction_mut()
        .handle_request(r#"{"sessionId":"cap-sg","requestId":1,"kind":"alert"}"#);
    rt.sg_interaction_mut().click_positive();
    rt.sg_interaction_mut().handle_acknowledged(
        r#"{"sessionId":"cap-sg","requestId":1,"attemptId":1,"accepted":false,"error":"network down"}"#,
    );
    assert_eq!(rt.sg_interaction_error_text(), "network down");
}
