//! `JwWebViewLoginScreen.kt`(b356e2349:2479)`BJTU_FETCH_JS` 逐字节移植
//! 锁: bjtu(北京交通大学 AA 平台)单类型固定脚本, 不含占位符替换(与
//! `parsers::buaa_capture`/`parsers::fdu_capture` 同一先例)。先校验当前
//! 域名含 `bjtu.edu.cn`, 再同源并行 `GET
//! /course_selection/courseselect/stuschedule/` 与 `GET
//! /course_selection/courseselecttask/schedule/` 两个端点(均无学期/周次
//! 参数, 服务端按会话返回), 两端点都疑似登录过期才失败, 否则拼成
//! `<!--sleepy-bjtu-doc:stuschedule-->` + 第一段 HTML +
//! `<!--sleepy-bjtu-doc:schedule-->` + 第二段 HTML 的组合源, 节次时间从
//! 行首格 `第N节 [HH:MM-HH:MM]` 文本抽出, 回调
//! `{ok:true, data:<组合源>, periods}`。`data` 原样即
//! `parsers::bjtu::generate` 的输入形状(该函数自行按
//! `DOC_MARKER_PREFIX` 切段裁决, 不需要先剥外层); `periods` 是节次时间
//! 的旁路字段, 不进 `generate` 的消费路径, 本批不单独接线(没有对应的
//! 桌面消费点, 不编造)。
//!
//! 字节来源: `BJTU_FETCH_JS` 三引号字符串原样抽取, 锁进夹具
//! `bjtu_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin 三引号本身)。

/// 逐字节锁进夹具的安卓原文。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/bjtu_fetch.js");

/// 仅 `bjtu` 命中, 其余类型 `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    (school_type == Some("bjtu")).then_some(FETCH_JS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::bjtu;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/../../tests/fixtures/android/jw/fixtures/bjtu/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .expect("bjtu fixture")
    }

    #[test]
    fn script_for_bjtu_returns_fetch_js() {
        assert_eq!(script_for(Some("bjtu")), Some(FETCH_JS));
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
        assert!(FETCH_JS.contains("bjtu.edu.cn"));
        assert!(FETCH_JS.contains("/course_selection/courseselect/stuschedule/"));
        assert!(FETCH_JS.contains("/course_selection/courseselecttask/schedule/"));
        assert!(FETCH_JS.contains("sleepy-bjtu-doc:"));
    }

    /// 脚本把两段端点 HTML 拼成 `<!--sleepy-bjtu-doc:stuschedule-->` +
    /// `<!--sleepy-bjtu-doc:schedule-->` 的组合源, 与
    /// `parsers::bjtu::generate` 的输入形状一致(复用既有
    /// `bjtu-stuschedule.sample.html`/`bjtu-schedule.sample.html` 夹具)。
    #[test]
    fn bjtu_capture_payload_parses_into_course() {
        let combined = format!(
            "<!--sleepy-bjtu-doc:stuschedule-->{}<!--sleepy-bjtu-doc:schedule-->{}",
            fixture("bjtu-stuschedule.sample.html"),
            fixture("bjtu-schedule.sample.html")
        );
        let courses = bjtu::generate(&combined);
        assert!(!courses.is_empty());
        let course = courses
            .iter()
            .find(|c| c.name.contains("高等数学"))
            .expect("应解析出高等数学A(上)");
        assert_eq!(course.day, 1);
        assert_eq!((course.start_node, course.end_node), (1, 2));
        assert_eq!((course.start_week, course.end_week), (1, 16));
    }
}
