//! `JwWebViewLoginScreen.kt:4-...` `JwBuaaCapture.FETCH_JS`(b356e2349)
//! 逐字节移植锁: 北航 homeapp 课表页同源 fetch POST
//! `getMyScheduleDetail.do`, 响应交 `parsers::buaa::generate` 解码
//! (容器形状 `datas.arrangedList`, 与本脚本 `finish({...,
//! data:JSON.stringify(result), format:'buaa'})` 的 `result` 一致)。
//! `evaluateFetchWithTimeout(wv, script)`(:627-629)未显式传超时, 走
//! `jw_capture_router::DEFAULT_TIMEOUT_MS`(20s), 本模块不重复超时判定
//! (由 `jw_capture_router::route` 的 `Buaa` 分支持有)。
//!
//! 字节来源: `JwBuaaCapture.kt` 的 `FETCH_JS` 三引号字符串原样抽取,
//! 锁进夹具 `buaa_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin
//! 三引号本身)。

/// 逐字节锁进夹具的安卓原文(未做任何替换, `buaa` 无占位符)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/buaa_fetch.js");

/// `onCapturePage` 对 `TYPE_BUAA`(:627)命中时的脚本选择, 其余类型
/// `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    if school_type == Some("buaa") {
        Some(FETCH_JS)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_for_buaa_returns_fetch_js() {
        assert_eq!(script_for(Some("buaa")), Some(FETCH_JS));
    }

    #[test]
    fn script_for_other_types_returns_none() {
        for ty in ["wisedu", "eams5", "other"] {
            assert_eq!(script_for(Some(ty)), None, "type={ty}");
        }
        assert_eq!(script_for(None), None);
    }

    #[test]
    fn fetch_js_callback_and_endpoint_match_android() {
        assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
        assert!(FETCH_JS.contains("sys/homeapp/api/home/student/getMyScheduleDetail.do"));
        assert!(FETCH_JS.contains("format:'buaa'"));
        assert!(FETCH_JS.contains("arrangedList"));
    }
}
