//! `JwWebViewLoginScreen.kt`(b356e2349:1896)`BOYA_PP_FETCH_JS` 逐字节
//! 移植锁: boya_pp(博雅研究生平台 `/pp/` 前端, 首校燕山大学研究生)单
//! 类型固定脚本, 不含占位符替换(与 `parsers::buaa_capture`/
//! `parsers::fdu_capture` 同一先例)。先校验 `yjsxt.ysu.edu.cn` 或路径
//! 含 `/pp/`, 令牌优先 `document.cookie` 的 `token`, 兜底
//! `sessionStorage.getItem('ROOT:APPSTORE')` 内嵌 JSON 的 `token` 字段;
//! `/api/login/currentUser` 取当前学期名 → `/api/microForm/term` 按学期
//! 名/`currentTerm` 筛出当前学期(连带开学日/周数) →
//! `/api/schedule/class/setting/current` 取节次时间(失败不阻断) →
//! 按周数逐周并行 `/api/schedule/table/byStudent` 取排课行, 合并后回调
//! `{ok:true, data:JSON.stringify({term, rows}), periods, startDate}`。
//! `data` 原样即 `parsers::boya_pp::generate` 的输入形状(该函数自行
//! `extract_rows` 顶层 `rows` 数组, 不需要先剥外层); `periods`/
//! `startDate` 是节次时间/开学日的旁路字段, 不进 `generate` 的消费路径,
//! 本批不单独接线(没有对应的桌面消费点, 不编造)。
//!
//! 字节来源: `BOYA_PP_FETCH_JS` 三引号字符串原样抽取, 锁进夹具
//! `boya_pp_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin 三引号本身)。
//! 令牌读取(`document.cookie`/`sessionStorage`)全部发生在 WebView JS
//! 上下文内, 不依赖额外的宿主桥接方法, 无已知接线缺口。

/// 逐字节锁进夹具的安卓原文。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/boya_pp_fetch.js");

/// 仅 `boya_pp` 命中, 其余类型 `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    (school_type == Some("boya_pp")).then_some(FETCH_JS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::boya_pp;

    #[test]
    fn script_for_boya_pp_returns_fetch_js() {
        assert_eq!(script_for(Some("boya_pp")), Some(FETCH_JS));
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
        assert!(FETCH_JS.contains("yjsxt.ysu.edu.cn"));
        assert!(FETCH_JS.contains("/api/login/currentUser"));
        assert!(FETCH_JS.contains("/api/microForm/term"));
        assert!(FETCH_JS.contains("/api/schedule/class/setting/current"));
        assert!(FETCH_JS.contains("/api/schedule/table/byStudent"));
        assert!(FETCH_JS.contains("ROOT:APPSTORE"));
    }

    /// 脚本 `data:JSON.stringify({term, rows})` 的顶层 `rows` 数组与
    /// `parsers::boya_pp::generate` 的输入形状一致。
    #[test]
    fn boya_pp_capture_payload_parses_into_course() {
        let data = r#"{"term":"2026-1","rows":[{"courseName":"高等数学","week":"2",
            "lessonNumber":"3","whichWeek":"5","classroomName":"3-101",
            "courseTeacher":[{"name":"老师戊"}]}]}"#;
        let courses = boya_pp::generate(data);
        assert_eq!(courses.len(), 1);
        let course = &courses[0];
        assert_eq!(course.name, "高等数学");
        assert_eq!(course.day, 2);
        assert_eq!((course.start_node, course.end_node), (3, 3));
        assert_eq!((course.start_week, course.end_week), (5, 5));
    }
}
