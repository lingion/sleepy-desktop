//! `JwWebViewLoginScreen.kt:1660-1803` `CHAOXING_FETCH_JS` 逐字节移植锁。
//!
//! `android_src` 固定在安卓 `b356e2349f2faa35fb760a9d76a66e573ba207dc`,
//! 下方 `chaoxing_fetch_js_matches_android_byte_for_byte` 把
//! `tests/fixtures/android/jw/kotlin/JwWebViewLoginScreen.kt` 内嵌的安卓
//! Kotlin 原文, 按 Kotlin 三引号字符串规则(见 `support::extract_kotlin_triple_quoted`)
//! 还原成运行时字符串, 与桌面 `FETCH_JS` 做 `assert_eq!` 整段比较——差一个
//! 字符都会在 CI 失败, 不依赖人工逐字符核对。
//! 旧的特征标记断言保留作为可读性强的早期失败信号。

#[path = "support/mod.rs"]
mod support;

use sleepy_jw::parsers::chaoxing::FETCH_JS;

const ANDROID_JW_WEBVIEW_LOGIN_SCREEN_KT: &str =
    include_str!("../../../tests/fixtures/android/jw/kotlin/JwWebViewLoginScreen.kt");

#[test]
fn chaoxing_fetch_js_matches_android_byte_for_byte() {
    let android = support::extract_kotlin_triple_quoted(
        ANDROID_JW_WEBVIEW_LOGIN_SCREEN_KT,
        "CHAOXING_FETCH_JS",
    );
    assert_eq!(
        FETCH_JS, android,
        "桌面 chaoxing FETCH_JS 与安卓 b356e2349 的 CHAOXING_FETCH_JS 原文不完全一致"
    );
}

#[test]
fn chaoxing_fetch_js_matches_android_endpoints_and_callback() {
    assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
    assert!(FETCH_JS.contains("/api/getMenuList"));
    assert!(FETCH_JS.contains("/pkgl/xskb/queryKbForGrdb?sf_request_type=ajax"));
    assert!(FETCH_JS.contains("/pkgl/xskb/queryKbForXsd"));
    assert!(FETCH_JS.contains("/pkgl/xskb/sdpkkbList"));
    assert!(FETCH_JS.contains("/xsd/pkgl/xskb/sdpkkbList"));
    assert!(FETCH_JS.contains("/api/getZclistByXnxq?xnxq="));
    assert!(FETCH_JS.contains("jcsjszList"));
    assert!(FETCH_JS.contains("casloginform|统一身份认证|会话已过期|session timeout"));
    assert!(FETCH_JS.contains("采集期间页面或学期已改变，请重新导入"));
}
