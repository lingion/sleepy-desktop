//! `JwWebViewLoginScreen.kt`(b356e2349:1486)`YETHAN_FETCH_JS` 逐字节
//! 移植锁: yethan(西南交大逐专平台)单类型固定脚本, 不含占位符替换
//! (与 `parsers::buaa_capture`/`parsers::fdu_capture` 同一先例)。先校验
//! `location.hostname === 'yhxt.swjtu.edu.cn'`, 令牌优先取
//! `document.cookie` 的 `ytoken`(HttpOnly 时取不到也照发请求, 不提前
//! return, 靠接口返回码判登录态), `localStorage.getItem('ytoken')` 仅作
//! 兜底; 并行 `GET /yethan/common/course-schedule/student-course-schedule`
//! 与 `/yethan/common-config`, 回调
//! `{ok:true, data:<课表原始响应文本>, yethanConfig, yethanConfigCode}`。
//! `data` 原样即 `parsers::yethan::generate` 的输入形状(该函数自行解析
//! 顶层 `data` 数组, 不需要先剥外层); `yethanConfig`/`yethanConfigCode`
//! 是节次时间兜底提示用的旁路字段, 不进 `generate` 的消费路径, 本批不
//! 单独接线(没有对应的桌面消费点, 不编造)。
//!
//! 字节来源: `YETHAN_FETCH_JS` 三引号字符串原样抽取, 锁进夹具
//! `yethan_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin 三引号本身)。
//! 令牌读取(`document.cookie`/`localStorage`)全部发生在 WebView JS
//! 上下文内, 不依赖额外的宿主桥接方法, 无已知接线缺口。

/// 逐字节锁进夹具的安卓原文。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/yethan_fetch.js");

/// 仅 `yethan` 命中, 其余类型 `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    (school_type == Some("yethan")).then_some(FETCH_JS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::yethan;

    #[test]
    fn script_for_yethan_returns_fetch_js() {
        assert_eq!(script_for(Some("yethan")), Some(FETCH_JS));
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
        assert!(FETCH_JS.contains("yhxt.swjtu.edu.cn"));
        assert!(FETCH_JS.contains("ytoken="));
        assert!(FETCH_JS.contains("/yethan/common/course-schedule/student-course-schedule"));
        assert!(FETCH_JS.contains("/yethan/common-config"));
    }

    /// 脚本 `data:values[0]`(student-course-schedule 原始响应文本)与
    /// `parsers::yethan::generate` 的输入形状一致。
    #[test]
    fn yethan_capture_payload_parses_into_course() {
        let data = r#"{"code":"00000","data":[{"courseName":"程序设计","staffName":"老师乙",
            "classTime1":"1-16周星期一1-2节","classPlace1":"X楼101"}]}"#;
        let courses = yethan::generate(data);
        assert_eq!(courses.len(), 1);
        let course = &courses[0];
        assert_eq!(course.name, "程序设计");
        assert_eq!(course.day, 1);
        assert_eq!((course.start_node, course.end_node), (1, 2));
        assert_eq!((course.start_week, course.end_week), (1, 16));
    }
}
