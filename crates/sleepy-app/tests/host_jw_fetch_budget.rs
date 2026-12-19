//! host-runtime 义务 11 (sg-bridge 宿主装配面之一): JwFetchBudget 执行预算
//! + scopeJwFetchScript 词法捕获包装。
//!   基线(b356e2349) JwFetchBudget.kt 全文(:7-45 预算类, :48-62 包装函数):
//!   预算只由协议结果终结, 绝不由 evaluateJavascript 返回值终结;
//!   remainingMs 仅当 id 匹配且在跑时给值, elapsed 与结果双侧钳 0;
//!   setWaiting 暂停折算剩余/恢复重新起表; complete 仅匹配 id 才 cancel;
//!   包装以 IIFE 词法捕获原生桥, 迟到结果无法冒领他次捕获的 captureId,
//!   JSON.parse 失败/非对象/数组一律回 {ok:false,err:'教务响应格式无效'},
//!   captureId 经 JSONObject.quote 注入(安卓生产面: '/' 恒转义)。

use std::cell::Cell;
use std::rc::Rc;

use sleepy_app::host::jw_fetch::{
    scope_jw_fetch_script, JwFetchBudget, FETCH_TIMEOUT_MS, SG_ASSET_TIMEOUT_MS,
};

fn clock() -> (Rc<Cell<i64>>, impl Fn() -> i64) {
    let cell = Rc::new(Cell::new(0_i64));
    let c = cell.clone();
    (cell, move || c.get())
}

#[test]
fn timeout_constants_match_baseline() {
    // JwWebViewLoginScreen.kt:93 FETCH_TIMEOUT_MS=20_000, :96 SG_ASSET_TIMEOUT_MS=120_000。
    assert_eq!(FETCH_TIMEOUT_MS, 20_000);
    assert_eq!(SG_ASSET_TIMEOUT_MS, 120_000);
}

#[test]
fn begin_sets_capture_id_and_full_remaining() {
    let (_t, now) = clock();
    let mut b = JwFetchBudget::new(now);
    assert_eq!(b.capture_id(), None);
    b.begin("cap-1", 1_000);
    assert_eq!(b.capture_id(), Some("cap-1"));
    assert_eq!(b.remaining_ms("cap-1"), Some(1_000));
}

#[test]
fn begin_requires_positive_timeout() {
    let (_t, now) = clock();
    let mut b = JwFetchBudget::new(now);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| b.begin("x", 0)));
    assert!(r.is_err(), "require(timeoutMs > 0) 崩溃语义保留");
}

#[test]
fn remaining_counts_down_and_clamps_at_zero() {
    let (t, now) = clock();
    let mut b = JwFetchBudget::new(now);
    b.begin("cap", 1_000);
    t.set(400);
    assert_eq!(b.remaining_ms("cap"), Some(600));
    t.set(5_000);
    assert_eq!(b.remaining_ms("cap"), Some(0), "超时后钳 0 不出负数");
}

#[test]
fn remaining_none_for_wrong_id_or_not_running() {
    let (t, now) = clock();
    let mut b = JwFetchBudget::new(now);
    assert_eq!(b.remaining_ms("cap"), None, "未 begin 一律 null");
    b.begin("cap", 1_000);
    assert_eq!(b.remaining_ms("other"), None, "id 不匹配一律 null");
    b.set_waiting("cap", true);
    t.set(100);
    assert_eq!(b.remaining_ms("cap"), None, "暂停中不在跑 → null");
}

#[test]
fn backwards_clock_elapsed_clamps_to_zero() {
    let (t, now) = clock();
    let mut b = JwFetchBudget::new(now);
    t.set(1_000);
    b.begin("cap", 800);
    t.set(500);
    // (now - runningSince).coerceAtLeast(0): 时钟回拨不放大预算。
    assert_eq!(b.remaining_ms("cap"), Some(800));
}

#[test]
fn set_waiting_pauses_accrual_then_resumes_from_folded_remaining() {
    let (t, now) = clock();
    let mut b = JwFetchBudget::new(now);
    b.begin("cap", 1_000);
    t.set(300);
    b.set_waiting("cap", true);
    // 暂停折算 remaining=700, 挂钟继续走不消耗预算。
    t.set(5_000);
    assert_eq!(b.remaining_ms("cap"), None);
    b.set_waiting("cap", true); // 已暂停再暂停: no-op
    b.set_waiting("cap", false);
    t.set(5_200);
    assert_eq!(b.remaining_ms("cap"), Some(500));
    b.set_waiting("cap", false); // 在跑再恢复: no-op, 不重起表
    t.set(5_400);
    assert_eq!(b.remaining_ms("cap"), Some(300));
}

#[test]
fn set_waiting_ignores_mismatched_id() {
    let (t, now) = clock();
    let mut b = JwFetchBudget::new(now);
    b.begin("cap", 1_000);
    t.set(100);
    b.set_waiting("other", true);
    assert_eq!(b.remaining_ms("cap"), Some(900), "他 id 不得暂停本预算");
}

#[test]
fn complete_only_matching_id_cancels_and_reports() {
    let (_t, now) = clock();
    let mut b = JwFetchBudget::new(now);
    b.begin("cap", 1_000);
    assert!(!b.complete("stale"), "迟到旧 id 不得终结新捕获");
    assert_eq!(b.capture_id(), Some("cap"));
    assert!(b.complete("cap"));
    assert_eq!(b.capture_id(), None);
    assert_eq!(b.remaining_ms("cap"), None);
}

#[test]
fn cancel_clears_everything() {
    let (_t, now) = clock();
    let mut b = JwFetchBudget::new(now);
    b.begin("cap", 1_000);
    b.cancel();
    assert_eq!(b.capture_id(), None);
    assert_eq!(b.remaining_ms("cap"), None);
}

#[test]
fn scoped_script_is_byte_exact_iife_wrapper() {
    let script = "window.__sleepyBridge.onWiseduResult('{}')";
    let got = scope_jw_fetch_script(script, "cap-1");
    let expected = "(function(__sleepyNativeBridge){\n  \
var __sleepyCaptureBridge = {onWiseduResult:function(json){\n    \
var payload;\n    \
try { payload = JSON.parse(json); }\n    \
catch(e) { payload = {ok:false,err:'教务响应格式无效'}; }\n    \
if (!payload || typeof payload !== 'object' || Array.isArray(payload)) {\n      \
payload = {ok:false,err:'教务响应格式无效'};\n    \
}\n    \
payload.captureId = \"cap-1\";\n    \
__sleepyNativeBridge.onWiseduResult(JSON.stringify(payload));\n  \
}};\n  \
__sleepyCaptureBridge.onWiseduResult('{}')\n\
})(window.__sleepyBridge);";
    assert_eq!(got, expected);
}

#[test]
fn scoped_script_quotes_capture_id_android_style() {
    // JSONObject.quote 安卓生产面: '/' 恒转义, 引号转义。
    let got = scope_jw_fetch_script("x", "a\"b/c");
    assert!(
        got.contains("payload.captureId = \"a\\\"b\\/c\";"),
        "实际: {got}"
    );
}

#[test]
fn scoped_script_replaces_every_bridge_occurrence() {
    let script = "window.__sleepyBridge.a();window.__sleepyBridge.b();";
    let got = scope_jw_fetch_script(script, "id");
    assert!(!got.contains("window.__sleepyBridge.a"));
    assert!(!got.contains("window.__sleepyBridge.b"));
    assert!(got.contains("__sleepyCaptureBridge.a();__sleepyCaptureBridge.b();"));
    // IIFE 实参处的原生桥引用保留。
    assert!(got.ends_with("})(window.__sleepyBridge);"));
}
