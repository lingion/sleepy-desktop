//! `JwWebViewLoginScreen.kt`(b356e2349:1307)`NUIT_FETCH_JS` 逐字节移植
//! 锁: nuit(南京信息工程大学)单类型固定脚本, 不含占位符替换(与
//! `parsers::buaa_capture`/`parsers::fdu_capture` 同一先例)。
//! `currentUser.do` 取当前学期 `xnxqdm`, 再 `student/courses.do?termCode=`
//! 取课表, 回调 `{ok:true, data:<原始响应文本>}`, `data` 原样即
//! `parsers::nuit::generate` 的输入形状(该函数自行解析顶层 `datas` 数组,
//! 不需要先剥外层)。
//!
//! 字节来源: `NUIT_FETCH_JS` 三引号字符串原样抽取, 锁进夹具
//! `nuit_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin 三引号本身)。

/// 逐字节锁进夹具的安卓原文。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/nuit_fetch.js");

/// 仅 `nuit` 命中, 其余类型 `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    (school_type == Some("nuit")).then_some(FETCH_JS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::nuit;

    #[test]
    fn script_for_nuit_returns_fetch_js() {
        assert_eq!(script_for(Some("nuit")), Some(FETCH_JS));
    }

    #[test]
    fn script_for_other_types_returns_none() {
        for ty in ["wisedu", "cqu", "fdu", "other"] {
            assert_eq!(script_for(Some(ty)), None, "type={ty}");
        }
        assert_eq!(script_for(None), None);
    }

    #[test]
    fn fetch_js_endpoints_and_callback_match_android() {
        assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
        assert!(FETCH_JS.contains("/jwapp/sys/homeapp/api/home/currentUser.do"));
        assert!(FETCH_JS.contains("/jwapp/sys/homeapp/api/home/student/courses.do?termCode="));
    }

    /// 脚本 `data:data`(courses.do 原始响应文本)与
    /// `parsers::nuit::generate` 的输入形状一致。
    #[test]
    fn nuit_capture_payload_parses_into_course() {
        let data = r#"{"datas":[{"courseName":"高等数学",
            "classDateAndPlace":"1-16/星期一/第1节-第2节/教师甲[主讲]/A101"}]}"#;
        let courses = nuit::generate(data);
        assert_eq!(courses.len(), 16);
        let course = &courses[0];
        assert_eq!(course.name, "高等数学");
        assert_eq!(course.day, 1);
        assert_eq!((course.start_node, course.end_node), (1, 2));
    }
}
