//! `JwWebViewLoginScreen.kt:2342-2453` `CLASSIC_EAMS_FETCH_JS` 逐字节移植
//! 锁: 断言脚本内与安卓常量来源一一对应的特征标记(南开动线/候选参数构造/
//! 回调名), 字节原样落地由 `include_str!` 保证, 本测试只验证没有在移植
//! 中遗漏或误改关键常量名/端点。

use sleepy_jw::parsers::classic_eams::FETCH_JS;

#[test]
fn classic_eams_fetch_js_matches_android_endpoints_and_callback() {
    assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
    assert!(FETCH_JS.contains("coursetableforstd"));
    assert!(FETCH_JS.contains("eamis.nankai.edu.cn"));
    assert!(FETCH_JS.contains("courseTableForStd.action"));
    assert!(FETCH_JS.contains("courseTableForStd!courseTable.action"));
    assert!(FETCH_JS.contains("ignoreHead=1&setting.kind=std&startWeek="));
    assert!(FETCH_JS.contains("new TaskActivity("));
    assert!(FETCH_JS.contains("登录态已失效,请在 WebView 内重新登录后再试"));
}
