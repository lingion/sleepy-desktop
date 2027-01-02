//! `JwSuesCaptureScript.kt`(39 行, b356e2349)逐字节移植锁: 读取
//! `performance.getEntriesByType('resource')` 里最近一次同源
//! `/print-data` 请求, 不自行猜测学期, 直接按该请求地址重放 fetch。
//! 命中多个候选时取 `startTime` 最大(最近)的一条; 无候选、重定向到
//! 登录页、或响应体缺少 `studentTableVm(s)[].activities` 数组时整体
//! 失败, 不回传半截数据。回调 `{ok:true, data:raw, periods:[]}` 的
//! `data` 即课表 JSON 原文, 与 `parsers::sues::generate` 期望的
//! `studentTableVms`/`studentTableVm` 信封一致。
//!
//! 字节来源: `JwSuesCaptureScript.script` 三引号字符串原样抽取,
//! Kotlin 原始字符串里的 `${'$'}` 转义折回字面 `$`(脚本内两处
//! `(?:\/|$)` 正则锚), 并应用 Kotlin `trimIndent()` 对缩进的处理
//! (按非空行最小公共缩进整体左移, 并去掉首尾空行), 锁进夹具
//! `sues_fetch.js`。本脚本无需按类型替换占位符, 与
//! `JwSchoolApiCapture.scriptFor` 对 sues 单独走 `JwSuesCaptureScript`
//! (不复用 `SCHOOL_API_FETCH_JS` 模板)一致。

/// 逐字节锁进夹具的安卓原文。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/sues_fetch.js");

/// `JwSchoolApiCapture.scriptFor`(:7)直译: 仅 `sues` 命中, 其余类型
/// `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    if school_type == Some("sues") {
        Some(FETCH_JS)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_for_sues_returns_fetch_js() {
        assert_eq!(script_for(Some("sues")), Some(FETCH_JS));
    }

    #[test]
    fn script_for_other_types_returns_none() {
        for ty in ["ccibe", "cppu", "jlu_post", "wisedu", "other"] {
            assert_eq!(script_for(Some(ty)), None, "type={ty}");
        }
        assert_eq!(script_for(None), None);
    }

    #[test]
    fn fetch_js_callback_and_dollar_escapes_match_android() {
        assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
        assert!(FETCH_JS.contains("/\\/print-data(?:\\/|$)/"));
        assert!(FETCH_JS.contains("/\\/(?:login|cas)(?:\\/|$)/i"));
        assert!(FETCH_JS.contains("data:raw, periods:[]"));
        assert!(!FETCH_JS.contains("${'$'}"));
        assert!(!FETCH_JS.contains("__SCHOOL_TYPE__"));
    }
}
