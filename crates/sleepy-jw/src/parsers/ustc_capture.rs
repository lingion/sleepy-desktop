//! `JwUstcCapture.kt`(b356e2349)`FETCH_JS` 逐字节移植锁: ustc 单类型固
//! 定脚本(与 `parsers::cqu_capture`/`parsers::fdu_capture` 同一先例,
//! 不含占位符替换)。登录页同源内先读页面 `<select>` 学期控件取学期 id,
//! 再 `GET /for-std/course-table` 跟随重定向拿到学号, 最后
//! `GET /for-std/course-table/semester/{id}/print-data/{studentId}` 取
//! `studentTableVm.activities`, 回调 `{ok:true, format:'ustc',
//! data:<原始 JSON 文本>, semesterId, studentId}`, `data` 整段原样即
//! `parsers::ustc::generate` 的输入形状(该函数自行 `studentTableVm`
//! 对象解析, 不需要先剥外层)。
//!
//! 字节来源: `FETCH_JS` 三引号字符串原样抽取, 锁进夹具
//! `ustc_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin 三引号本身),
//! 单类型固定脚本, 无占位符替换。

/// 逐字节锁进夹具的安卓原文。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/ustc_fetch.js");

/// `JwUstcCapture.scriptFor`(:9)直译: 仅 `ustc` 命中, 其余类型 `None`
/// (调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    (school_type == Some("ustc")).then_some(FETCH_JS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::ustc;

    #[test]
    fn script_for_ustc_returns_fetch_js() {
        assert_eq!(script_for(Some("ustc")), Some(FETCH_JS));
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
        assert!(FETCH_JS.contains("jw.ustc.edu.cn"));
        assert!(FETCH_JS.contains("/for-std/course-table"));
        assert!(FETCH_JS.contains("studentTableVm"));
    }

    /// 脚本 `data:data.text` 整段原始响应文本与
    /// `parsers::ustc::generate` 的输入形状一致(该函数自行从
    /// `studentTableVm.activities` 读取, 不需要外层再剥一层)。
    #[test]
    fn ustc_capture_payload_parses_into_course() {
        let data = r#"{"studentTableVm":{"activities":[
            {"courseName":"操作系统","weekday":"1","startUnit":"3","endUnit":"4",
             "weeksStr":"1-16","teachers":["教师B"],"room":"东区3101",
             "lessonCode":"CS101","credits":"3"}
        ]}}"#;
        let courses = ustc::generate(data);
        assert_eq!(courses.len(), 1);
        let course = &courses[0];
        assert_eq!(course.name, "操作系统");
        assert_eq!(course.day, 1);
        assert_eq!((course.start_node, course.end_node), (3, 4));
        assert_eq!((course.start_week, course.end_week), (1, 16));
    }
}
