//! `JwWebViewLoginScreen.kt:1143-1299` `WISEDU_FETCH_JS` 逐字节移植锁:
//! 断言脚本内与安卓常量来源一一对应的特征标记(端点名/回调名/学期识别
//! 兜底顺序), 字节原样落地由 `include_str!` 保证, 本测试只验证没有在
//! 移植中遗漏或误改关键常量名/端点。

use sleepy_jw::parsers::wisedu::FETCH_JS;

#[test]
fn wisedu_fetch_js_matches_android_endpoints_and_callback() {
    assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
    assert!(FETCH_JS.contains("/jwapp/sys/wdkb/*default/index.do"));
    assert!(FETCH_JS.contains("/jwapp/sys/wdkb/modules/jshkcb/dqxnxq.do"));
    assert!(FETCH_JS.contains("/jwapp/sys/wdkb/modules/xskcb/xskcb.do"));
    assert!(FETCH_JS.contains("data-elem=\"XNXQMC\""));
    assert!(FETCH_JS.contains("SFDQ === '1'"));
    assert!(FETCH_JS.contains("XNXQDM="));
    assert!(FETCH_JS.contains("请先登录并进入教务系统后再点导入"));
}
