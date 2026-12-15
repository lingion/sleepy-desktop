//! boa_engine 0.22 执行面 — 基线 WebView evaluateJavascript 等价物。
//!
//! 基线合同(JwWebViewLoginScreen.kt :415-428, :2558-2575, :654-683):
//! 1. `__sleepyBridge` 以 JavascriptInterface 注入, 三个回调各自 main.post
//!    延迟投递(执行线程与回调线程解耦, 本测试以事件队列对位);
//! 2. sg_asset 整段 = bridgeJs(shim + install + vendor + finish)一次 evaluate;
//! 3. 结果只经 `__sleepyBridge.onWiseduResult(json)` 回收;
//! 4. 交互 answer 经 `window.SleepySgShim.respond(session,id,attempt,value)`
//!    二次 evaluate 回灌, ack 经 __sleepyBridge 回传;
//! 5. 超时闸 SG_ASSET_TIMEOUT_MS=120_000 属宿主调度面(见报告归属)。

use sleepy_jw::parsers::sg_bridge::eval::{BridgeEvent, RespondValue, SgBridgeSession};

const VENDOR_OK: &str = r#"
(function(){
  window.shiguangBridgePromise.saveImportedCourses('{"courses":[{"name":"高数"}]}')
    .then(function(){ window.shiguangBridge.notifyTaskCompletion(); });
})();
"#;

fn events_of(session: &mut SgBridgeSession) -> Vec<BridgeEvent> {
    session.drain_events()
}

#[test]
fn evaluate_contract_collects_result_and_marks_sg_asset() {
    let mut session = SgBridgeSession::start("sess", VENDOR_OK);
    session.run_until_idle();
    let events = events_of(&mut session);
    assert_eq!(1, events.len());
    match &events[0] {
        BridgeEvent::WiseduResult(u) => {
            let json = String::from_utf16_lossy(u);
            assert!(json.contains("\"ok\":true"), "payload={json}");
            assert!(json.contains("\"captureId\":\"sess\""));
            assert!(json.contains("\"sgAsset\":\"saveImportedCourses\""));
            assert!(json.contains("\"data\":\"{\\\"courses\\\":[{\\\"name\\\":\\\"高数\\\"}]}\""));
        }
        other => panic!("期望 WiseduResult, 实际 {other:?}"),
    }
}

#[test]
fn shim_rejects_second_install_like_reloaded_document() {
    let js = r#"
(function(){
  window.shiguangBridgePromise.saveImportedCourses('{"a":1}');
  window.SleepySgShim.install('again');
})();
"#;
    // 基线 evaluateJavascript 对脚本同步异常表现为 console 报错且无回调,
    // 调用方无异常路径: start 吞掉异常记日志, 返回可用会话。
    let mut session = SgBridgeSession::start("sess", js);
    session.run_until_idle();
    assert!(
        session
            .error_log()
            .iter()
            .any(|e| e.contains("再次导入前请重新加载页面")),
        "同步异常必须记日志, log={:?}",
        session.error_log()
    );
    // 抛错前已入队的回调仍按 main.post 语义送达; 抛错后无新回调。
    let events = session.drain_events();
    assert!(events.is_empty(), "saveImportedCourses 只暂存, 无回调事件");
}

#[test]
fn interaction_request_round_trips_through_respond_ack_and_resolution() {
    let vendor = r#"
(function(){
  window.shiguangBridgePromise.showAlert('导入', '确认？', '开始').then(function(value){
    window.__alertValue = value;
  });
})();
"#;
    let mut session = SgBridgeSession::start("sess", vendor);
    session.run_until_idle();
    let events = events_of(&mut session);
    assert_eq!(1, events.len());
    let request = match &events[0] {
        BridgeEvent::SgInteraction(u) => String::from_utf16_lossy(u),
        other => panic!("期望 SgInteraction, 实际 {other:?}"),
    };
    assert!(request.contains("\"kind\":\"alert\""));
    assert!(request.contains("\"sessionId\":\"sess\""));
    assert!(request.contains("\"requestId\":1"));

    // 用户确认: answer=true → shim 先回 ack, 无 error 才 resolve。
    session
        .respond("sess", 1, 1, RespondValue::Bool(true))
        .expect("respond 执行");
    let events = events_of(&mut session);
    assert_eq!(1, events.len(), "至少一条 ack");
    match &events[0] {
        BridgeEvent::SgInteractionAcknowledged(u) => {
            let json = String::from_utf16_lossy(u);
            assert!(json.contains("\"accepted\":true"));
            assert!(json.contains("\"attemptId\":1"));
        }
        other => panic!("期望 ack, 实际 {other:?}"),
    }
    let value = session
        .eval_global("window.__alertValue")
        .expect("读取 promise 结果");
    assert_eq!("true", value);
}

#[test]
fn prompt_rejection_keeps_request_pending_until_new_attempt() {
    let vendor = r#"
(function(){
  window.shiguangBridgePromise.showPrompt('年份', '起始学年', 'bad', 'validateYearInput').then(
    function(v){ window.__promptValue = v; },
    function(e){ window.__promptError = String(e); });
  // d.ts :26-27: 返回 false 表示通过, 返回字符串表示错误信息。
  window.validateYearInput = function(v){ return v === '2026' ? false : '请输入正确学年'; };
})();
"#;
    let mut session = SgBridgeSession::start("sess", vendor);
    session.run_until_idle();
    assert_eq!(1, events_of(&mut session).len());
    session
        .respond("sess", 1, 1, RespondValue::Text("bad".into()))
        .expect("respond");
    let events = events_of(&mut session);
    assert_eq!(1, events.len());
    match &events[0] {
        BridgeEvent::SgInteractionAcknowledged(u) => {
            let json = String::from_utf16_lossy(u);
            assert!(json.contains("\"accepted\":false"), "json={json}");
            assert!(json.contains("请输入正确学年"));
        }
        other => panic!("期望 ack, 实际 {other:?}"),
    }
    // 拒绝后请求仍挂起, 新 attempt 再答正确值才 resolve。
    session
        .respond("sess", 1, 2, RespondValue::Text("2026".into()))
        .expect("respond");
    let value = session
        .eval_global("window.__promptValue")
        .expect("promise 已 resolve");
    assert_eq!("\"2026\"", value);
}

#[test]
fn cancel_session_resolves_typed_values_and_suppresses_later_result() {
    let vendor = r#"
(function(){
  window.shiguangBridgePromise.showAlert('a', 'b', 'c').then(function(v){ window.__alert = v; });
  window.shiguangBridgePromise.showPrompt('p', 't', 'd', '').then(function(v){ window.__prompt = v; });
})();
"#;
    let mut session = SgBridgeSession::start("sess", vendor);
    session.run_until_idle();
    assert_eq!(2, events_of(&mut session).len(), "两条交互请求");
    session.cancel_session();
    session.run_until_idle();
    // 基线 cancelSession 只 resolve 挂起项(shim :186-193),
    // 不发 ack、不产生结果事件; 挂起项按 kind 回放 typed 值。
    assert!(
        events_of(&mut session).is_empty(),
        "cancel 不产生任何回调事件"
    );
    assert_eq!("false", session.eval_global("window.__alert").unwrap());
    assert_eq!("null", session.eval_global("window.__prompt").unwrap());
    assert_eq!("null", session.eval_global("window.__promptError").unwrap());
    // 会话结束后提交课表返回 rejected promise(shim :60), 不是同步抛错;
    // 拒绝被捕获后不产生任何结果事件。
    session
        .eval_statement(
            "window.shiguangBridgePromise.saveImportedCourses('{}').catch(function(){})",
        )
        .expect("脚本本身可执行");
    session.run_until_idle();
    assert!(events_of(&mut session).is_empty());
}

#[test]
fn session_mismatch_and_stale_attempt_are_ignored() {
    let vendor = r#"
(function(){
  window.shiguangBridgePromise.showAlert('a', 'b', 'c').then(function(v){ window.__v = v; });
})();
"#;
    let mut session = SgBridgeSession::start("sess", vendor);
    session.run_until_idle();
    let _ = events_of(&mut session);
    session
        .respond("other", 1, 1, RespondValue::Bool(true))
        .expect("执行但不生效");
    let events = events_of(&mut session);
    assert!(events.is_empty(), "外会话 respond 必须被 shim 忽略");
    session
        .respond("sess", 1, 1, RespondValue::Bool(true))
        .expect("respond");
    let _ = events_of(&mut session);
    session
        .respond("sess", 1, 1, RespondValue::Bool(true))
        .expect("重复 attempt");
    let events = events_of(&mut session);
    assert!(events.is_empty(), "重复 attemptId 必须被忽略");
}

#[test]
fn session_id_and_text_are_embedded_as_values_not_program() {
    let session_id = "s\"\n);unexpected();//";
    let vendor = r#"
(function(){
  window.shiguangBridgePromise.showPrompt('p', 't', 'd', '').then(function(v){ window.__v = v; });
})();
"#;
    let mut session = SgBridgeSession::start(session_id, vendor);
    session.run_until_idle();
    let events = events_of(&mut session);
    match &events[0] {
        BridgeEvent::SgInteraction(u) => assert!(String::from_utf16_lossy(u).contains("sessionId")),
        other => panic!("期望 SgInteraction, 实际 {other:?}"),
    }
    session
        .respond(session_id, 1, 1, RespondValue::Text("2026".into()))
        .expect("respond");
    assert_eq!("\"2026\"", session.eval_global("window.__v").unwrap());
}

#[test]
fn finish_is_noop_and_completion_without_submission_reports_error() {
    let vendor = "window.shiguangBridge.notifyTaskCompletion();";
    let mut session = SgBridgeSession::start("sess", vendor);
    session.run_until_idle();
    let events = events_of(&mut session);
    assert_eq!(1, events.len());
    match &events[0] {
        BridgeEvent::WiseduResult(u) => {
            let json = String::from_utf16_lossy(u);
            assert!(json.contains("\"ok\":false"));
            assert!(json.contains("未提交课表"));
        }
        other => panic!("期望 WiseduResult, 实际 {other:?}"),
    }
}
#[test]
fn wisedu_result_data_string_feeds_sg_asset_parser_seam_unchanged() {
    // 桥执行面出口 → jw-4 已落地解析面的字符串接缝:
    // WiseduResult 载荷的 data 字段(saveImportedCourses 暂存原文)
    // 逐字节喂 sg_asset::generate, 与直接调用解析面结果一致。
    let courses_json = r#"[{"name":"高等数学","teacher":"张","position":"A101","day":1,"startSection":1,"endSection":2,"weeks":[1,2,3,4,5,6,7,8],"credit":4}]"#;
    let vendor = format!(
        "(function(){{ window.shiguangBridgePromise.saveImportedCourses('{}').then(function(){{ window.shiguangBridge.notifyTaskCompletion(); }}); }})();",
        courses_json.replace('\\', "\\\\").replace('\'', "\\'")
    );
    let mut session = SgBridgeSession::start("sess", &vendor);
    session.run_until_idle();
    let events = session.drain_events();
    assert_eq!(1, events.len());
    let payload = match &events[0] {
        BridgeEvent::WiseduResult(u) => String::from_utf16_lossy(u),
        other => panic!("期望 WiseduResult, 实际 {other:?}"),
    };
    let root = sleepy_jw::orgjson::next_value(&payload).expect("载荷是 JSON 对象");
    let data = root
        .get("data")
        .and_then(|v| v.as_str())
        .expect("data 是字符串");
    assert_eq!(courses_json, data, "暂存原文逐字节回收");
    let via_bridge = sleepy_jw::parsers::sg_asset::generate(data);
    let direct = sleepy_jw::parsers::sg_asset::generate(courses_json);
    assert_eq!(direct, via_bridge);
    assert_eq!(1, via_bridge.len());
    assert_eq!("高等数学", via_bridge[0].name);
    assert_eq!(
        (1, 1, 2, 1, 8),
        (
            via_bridge[0].day,
            via_bridge[0].start_node,
            via_bridge[0].end_node,
            via_bridge[0].start_week,
            via_bridge[0].end_week
        )
    );
}

#[test]
fn callback_payload_preserves_lone_surrogates_as_utf16() {
    // 基线 @JavascriptInterface String 形参 = Java String(UTF-16),
    // 孤立代理对原样送达(JwWebViewLoginScreen.kt :2558-2575);
    // 回收面禁转义文本替换/禁 U+FFFD 有损。
    let vendor = "window.__sleepyBridge.onWiseduResult(\"\\ud83d\");";
    let mut session = SgBridgeSession::start("sess", vendor);
    session.run_until_idle();
    let events = session.drain_events();
    assert_eq!(1, events.len());
    assert_eq!(
        &[0xd83du16],
        events[0].payload_utf16(),
        "孤立高代理必须原样"
    );
    let vendor = "window.__sleepyBridge.onWiseduResult(\"\\ude00\\ud83d\");";
    let mut session = SgBridgeSession::start("sess", vendor);
    session.run_until_idle();
    let events = session.drain_events();
    assert_eq!(
        &[0xde00u16, 0xd83d],
        events[0].payload_utf16(),
        "逆序代理对逐单元保真"
    );
}

#[test]
fn callback_non_string_args_go_through_js_tostring() {
    // Java bridge 对 String 形参做 JS ToString 强转(数字/对象/布尔),
    // boa arg.to_string 同语义; 回收后 UTF-16 面一致。
    let vendor = r#"
window.__sleepyBridge.onWiseduResult(123);
window.__sleepyBridge.onSgInteraction({a:1});
window.__sleepyBridge.onSgInteractionAcknowledged(true);
"#;
    let mut session = SgBridgeSession::start("sess", vendor);
    session.run_until_idle();
    let events = session.drain_events();
    assert_eq!(3, events.len());
    assert_eq!(Some("123".to_string()), events[0].payload_text());
    assert_eq!(
        Some("[object Object]".to_string()),
        events[1].payload_text()
    );
    assert_eq!(Some("true".to_string()), events[2].payload_text());
}
