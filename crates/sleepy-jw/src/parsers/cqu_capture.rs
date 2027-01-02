//! `JwWebViewLoginScreen.kt:1575-1642`(b356e2349) `CQU_FETCH_JS` 逐字节
//! 移植锁: 重庆大学门户(my.cqu.edu.cn) 同源 fetch, [REDACTED_TOKEN] 取自
//! `localStorage['cqu_edu_ACCESS_TOKEN']`, 学号从页面 `.trigger-user-name`
//! 文本里的 `[学号]` 提取, 依次 GET `info-detail` 取 curSessionId、POST
//! `my-table-detail?sessionId=` 取课表、GET `session-time-pattern` 取节次
//! 时间, 三者均走同一 `Authorization: Bearer <token>` 头。回调
//! `window.__sleepyBridge.onWiseduResult({ok:true, data:txt, periods:[...]})`
//! 的 `data` 即 `my-table-detail` 响应原文, 与 `parsers::cqu::generate`
//! 期望的 `classTimetableVOList` JSON 容器一致(:117-121 confidence 判定
//! 同一字段)。
//!
//! [REDACTED_TOKEN]只在页面脚本内读取与携带, 不经桌面侧任何日志或落盘路径
//! (桌面侧收到的只是脚本执行完毕后的课表 JSON 文本, 从不接触
//! `cqu_edu_ACCESS_TOKEN` 本身), 故本模块与其测试均不涉及真实令牌。
//!
//! 字节来源: `JwWebViewLoginScreen.kt` 的 `CQU_FETCH_JS` 三引号字符串原
//! 样抽取, 锁进夹具 `cqu_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin
//! 三引号本身)。

/// 逐字节锁进夹具的安卓原文(未做任何替换, `cqu` 无占位符)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/cqu_fetch.js");

/// `onCapturePage` 对 `TYPE_CQU`(:736-738)命中时的脚本选择, 其余类型
/// `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    if school_type == Some("cqu") {
        Some(FETCH_JS)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_for_cqu_returns_fetch_js() {
        assert_eq!(script_for(Some("cqu")), Some(FETCH_JS));
    }

    #[test]
    fn script_for_other_types_returns_none() {
        for ty in ["wisedu", "fdu", "fstvc", "gdbh", "other"] {
            assert_eq!(script_for(Some(ty)), None, "type={ty}");
        }
        assert_eq!(script_for(None), None);
    }

    #[test]
    fn fetch_js_callback_and_endpoints_match_android() {
        assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
        assert!(FETCH_JS.contains("cqu_edu_ACCESS_TOKEN"));
        assert!(FETCH_JS.contains("/api/resourceapi/session/info-detail"));
        assert!(FETCH_JS.contains("/api/timetable/class/timetable/student/my-table-detail"));
        assert!(FETCH_JS.contains("/api/workspace/time-pattern/session-time-pattern"));
        assert!(FETCH_JS.contains(".trigger-user-name"));
    }

    #[test]
    fn fetch_js_never_contains_a_literal_hardcoded_token() {
        // 令牌只在页面脚本内从 localStorage 读取, 脚本源文本本身不得
        // 出现任何疑似真实令牌字面量(只应出现取值用的 key 名)。
        assert!(!FETCH_JS.contains("Bearer ey"));
    }
}
