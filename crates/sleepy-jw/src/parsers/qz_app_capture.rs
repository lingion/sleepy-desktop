//! `JwWebViewLoginScreen.kt`(b356e2349:1815)`QZ_APP_FETCH_JS` 逐字节
//! 移植锁: qz_app(强智移动教务 SPA)单类型固定脚本, 不含占位符替换
//! (与 `parsers::buaa_capture`/`parsers::fdu_capture` 同一先例)。令牌取
//! `sessionStorage.getItem('Token')`, 取不到直接失败; 先 `GET
//! serverconfig.json`(相对路径, 失败兜底 `/dist/serverconfig.json`)取
//! `ApiUrl` 前缀(各校部署可不同, 不硬编码), 再带 `token` 头 `POST
//! {ApiUrl}/teachingWeek` 取教学周列表, 逐周并行 `POST
//! {ApiUrl}/student/curriculum?week=` 取课表, 回调
//! `{ok:true, data:JSON.stringify({weeks: weeks})}`。`data` 原样即
//! `parsers::qz_app::generate` 的输入形状(该函数 `extract_grids` 优先
//! 识别顶层 `weeks` 数组, 不需要先剥外层)。
//!
//! 字节来源: `QZ_APP_FETCH_JS` 三引号字符串原样抽取, 锁进夹具
//! `qz_app_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin 三引号本身)。
//! 令牌读取(`sessionStorage`)发生在 WebView JS 上下文内, 不依赖额外的
//! 宿主桥接方法, 无已知接线缺口。

/// 逐字节锁进夹具的安卓原文。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/qz_app_fetch.js");

/// 仅 `qz_app` 命中, 其余类型 `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    (school_type == Some("qz_app")).then_some(FETCH_JS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::qz_app;

    #[test]
    fn script_for_qz_app_returns_fetch_js() {
        assert_eq!(script_for(Some("qz_app")), Some(FETCH_JS));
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
        assert!(FETCH_JS.contains("serverconfig.json"));
        assert!(FETCH_JS.contains("/dist/serverconfig.json"));
        assert!(FETCH_JS.contains("/teachingWeek"));
        assert!(FETCH_JS.contains("/student/curriculum?week="));
        assert!(FETCH_JS.contains("sessionStorage.getItem('Token')"));
    }

    /// 脚本 `data:JSON.stringify({weeks: weeks})` 与
    /// `parsers::qz_app::generate` 的输入形状一致(`extract_grids` 优先
    /// 识别顶层 `weeks` 数组)。
    #[test]
    fn qz_app_capture_payload_parses_into_course() {
        let data = r#"{"weeks":[{"data":[{"courses":[
            {"courseName":"数据结构","teacherName":"老师丁","classroomName":"C301",
             "classTime":"10102","classWeek":"1-16"}
        ]}]}]}"#;
        let courses = qz_app::generate(data).expect("夹具应解析成功");
        assert_eq!(courses.len(), 1);
        let course = &courses[0];
        assert_eq!(course.name, "数据结构");
        assert_eq!(course.day, 1);
        assert_eq!((course.start_node, course.end_node), (1, 2));
        assert_eq!((course.start_week, course.end_week), (1, 16));
    }
}
