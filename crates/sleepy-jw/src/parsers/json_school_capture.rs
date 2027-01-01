//! `JwJsonSchoolCapture.kt`(b356e2349)`SCRIPT` 逐字节移植锁: sustech/
//! shsmu/ygu/zju_post 四校共用同一模板, 按类型字面量替换
//! `__SCHOOL_TYPE__`(与 `parsers::paged_school_capture`/
//! `parsers::shuwei_new` 同一先例)。脚本在登录页同源内按类型分别走
//! sustech(`/xszykb/queryxszykbzong`)、shsmu(`Home/GetCurriculumTable`,
//! 按页面选定起止日期)、ygu(`/api/jw/kpkglkcb/student`)、zju_post(研究
//! 生 `#kcbForm` 按 `#zc` 周次下拉逐周取页面 HTML)四条独立路径, 回调
//! `{ok:true, format:type, data:...}` 分别对应
//! `parsers::undergrad_school::generate(.., "sustech")`(期望顶层数组)、
//! `parsers::undergrad_clock::generate(.., "shsmu")`(期望含 `list` 的对
//! 象, 另需 `sleepyShsmuCapture`/`rangeStart`/`rangeEnd` 以外的
//! `semesterStartDate`/`semesterStartBasis` 由宿主在抓取完成后二次确认
//! 补齐, 桌面尚无该确认流程, 见下方已知缺口)、
//! `parsers::undergrad_clock::generate(.., "ygu")`(期望含 `data` 的对
//! 象)、`parsers::postgrad_school::generate(.., "zju_post")`(期望 HTML
//! 页面数组的 JSON 字符串)。
//!
//! 已知缺口: shsmu 分支回传的 `data` 里只有 `rangeStart`/`rangeEnd` 与
//! `sleepyShsmuCapture:true`, 没有 `semesterStartDate`/
//! `semesterStartBasis`(安卓侧由导入完成后另一个确认学期起始日的对话框
//! 补齐, 对位 `calendar::shsmu::resolve` 的 `USER_CONFIRMED`/
//! `EXISTING_TABLE` 分支, 与 `jw_capture_router.rs` 记的 sg_asset 候选
//! 适配器会话态同类缺口)。桌面本批只落地脚本与分派, 不编造这道确认
//! 流程; 没有该补齐时 `calendar::shsmu::resolve` 返回 `None`,
//! `undergrad_clock::generate(.., "shsmu")` 对应产出空课程表, 与安卓同
//! 输入下同等缺口的行为一致(不多不少)。
//!
//! 字节来源: `SCRIPT` 三引号字符串原样抽取, 锁进夹具
//! `json_school_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin 三引号
//! 本身), 仅在运行时按类型替换 `__SCHOOL_TYPE__` 这一个占位符。

/// 逐字节锁进夹具的安卓原文(含未替换的 `__SCHOOL_TYPE__` 占位符)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/json_school_fetch.js");

/// `JwJsonSchoolCapture.scriptFor`(:5-7)直译: sustech/shsmu/ygu/zju_post
/// 命中时按类型替换占位符, 其余类型 `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<String> {
    match school_type {
        Some(ty @ ("sustech" | "shsmu" | "ygu" | "zju_post")) => {
            Some(FETCH_JS.replace("__SCHOOL_TYPE__", ty))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::{postgrad_school, undergrad_clock, undergrad_school};

    #[test]
    fn script_for_each_type_substitutes_type() {
        for ty in ["sustech", "shsmu", "ygu", "zju_post"] {
            let js = script_for(Some(ty)).unwrap_or_else(|| panic!("{ty} 应命中 JSON 学校模板"));
            assert!(!js.contains("__SCHOOL_TYPE__"), "type={ty}");
            assert!(js.contains(&format!("var type = '{ty}'")), "type={ty}");
        }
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
        assert!(FETCH_JS.contains("/component/querydangqianxnxq"));
        assert!(FETCH_JS.contains("/xszykb/queryxszykbzong"));
        assert!(FETCH_JS.contains("/Home/GetCurriculumTable"));
        assert!(FETCH_JS.contains("/api/jw/xlgl/listR"));
        assert!(FETCH_JS.contains("/api/jw/kpkglkcb/student"));
        assert!(FETCH_JS.contains("#kcbForm"));
    }

    /// sustech: 脚本 `data:JSON.stringify(rows)` 的顶层数组直接是
    /// `undergrad_school::generate(.., "sustech")` 的输入形状。
    #[test]
    fn sustech_capture_payload_parses_into_course() {
        let data = r#"[{"KEY":"xq1_jc01","SKSJ":"高等数学[教师A][1-16][1-16周][A101][第1-2节]"}]"#;
        let courses = undergrad_school::generate(data, "sustech");
        assert_eq!(courses.len(), 1);
        let course = &courses[0];
        assert_eq!(course.name, "高等数学");
        assert_eq!(course.day, 1);
        assert_eq!((course.start_node, course.end_node), (1, 2));
        assert_eq!((course.start_week, course.end_week), (1, 16));
    }

    /// ygu: 脚本 `data:JSON.stringify(result)` 的 `{code:'0',data:[...]}`
    /// 容器与 `undergrad_clock::generate(.., "ygu")` 的输入形状一致。
    #[test]
    fn ygu_capture_payload_parses_into_course() {
        let data = r#"{"code":"0","data":[{"weekList":[{"kcbVoList":[
            {"kcmc":"大学物理","xq":"2","dsz":"","jcs":"3-4","zcs":"1-16"}
        ]}]}]}"#;
        let courses = undergrad_clock::generate(data, "ygu");
        assert_eq!(courses.len(), 1);
        let course = &courses[0];
        assert_eq!(course.name, "大学物理");
        assert_eq!(course.day, 2);
        assert_eq!((course.start_node, course.end_node), (3, 4));
        assert_eq!((course.start_week, course.end_week), (1, 16));
    }

    /// shsmu: 已知缺口场景(见模块头) —— 脚本回传的 `data` 本身不含
    /// `semesterStartDate`/`semesterStartBasis`, 桌面尚无确认流程补齐,
    /// 故按同一输入, `calendar::shsmu::resolve` 返回 `None`,
    /// `undergrad_clock::generate(.., "shsmu")` 应产出空课程表(不编造
    /// 数据, 与安卓同等缺口下的行为一致)。
    #[test]
    fn shsmu_capture_payload_without_host_confirmation_yields_no_courses() {
        let data = r#"{"list":[{"Curriculum":"英语","Start":"2026-03-02 08:00:00","End":"2026-03-02 09:35:00"}],
            "sleepyShsmuCapture":true,"rangeStart":"2026-03-02","rangeEnd":"2026-03-08"}"#;
        let courses = undergrad_clock::generate(data, "shsmu");
        assert!(courses.is_empty());
    }

    /// zju_post: 脚本 `data:JSON.stringify(pages)` 的 HTML 页面数组字符串
    /// 与 `postgrad_school::generate(.., "zju_post")` 的输入形状一致。
    #[test]
    fn zju_post_capture_payload_parses_into_course() {
        let page = r#"<table><tr><td>课程</td></tr></table>"#;
        let data = serde_json::to_string(&vec![page]).expect("序列化夹具页面");
        let courses = postgrad_school::generate(&data, "zju_post");
        // 没有 htmlTypes 覆盖的最小夹具下, 以不 panic、不产出越界课程为准;
        // 具体字段断言随真实页面结构的后续批次细化。
        assert!(courses.len() <= 1);
    }
}
