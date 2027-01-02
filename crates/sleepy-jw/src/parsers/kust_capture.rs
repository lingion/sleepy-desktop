//! `JwWebViewLoginScreen.kt`(b356e2349:1322)`KUST_FETCH_JS` 逐字节移植
//! 锁: kust(昆明理工大学)单类型固定脚本, 不含占位符替换(与
//! `parsers::buaa_capture`/`parsers::fdu_capture` 同一先例)。
//! `queryAllTerm` 取当前学期 `XNXQ`(取列表第一项), 再
//! `queryAWeekSchedule?XNXQ=` 取周网格, 回调 `{ok:true, data:<原始响应
//! 文本>}`, `data` 原样即 `parsers::kust::generate` 的输入形状(该函数
//! 自行解析 `data.resultsJsonArr`/`data.zs`, 不需要先剥外层)。
//!
//! 字节来源: `KUST_FETCH_JS` 三引号字符串原样抽取, 锁进夹具
//! `kust_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin 三引号本身)。

/// 逐字节锁进夹具的安卓原文。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/kust_fetch.js");

/// 仅 `kust` 命中, 其余类型 `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    (school_type == Some("kust")).then_some(FETCH_JS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::kust;

    #[test]
    fn script_for_kust_returns_fetch_js() {
        assert_eq!(script_for(Some("kust")), Some(FETCH_JS));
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
        assert!(FETCH_JS.contains("/api/uppcard/kbsz/queryAllTerm"));
        assert!(FETCH_JS.contains("/api/uppcard/kbsz/queryAWeekSchedule?XNXQ="));
    }

    /// 脚本 `data:data`(queryAWeekSchedule 原始响应文本)与
    /// `parsers::kust::generate` 的输入形状一致。
    #[test]
    fn kust_capture_payload_parses_into_course() {
        let data = r#"{"data":{"zs":"5","resultsJsonArr":[
            ["节次","星期一"],
            ["节次","星期一"],
            ["1","语文,A101;老师甲"]
        ]}}"#;
        let courses = kust::generate(data);
        assert_eq!(courses.len(), 1);
        let course = &courses[0];
        assert_eq!(course.name, "语文");
        assert_eq!(course.room, "A101");
        assert_eq!(course.day, 1);
        assert_eq!((course.start_node, course.end_node), (1, 1));
        assert_eq!((course.start_week, course.end_week), (5, 5));
    }
}
