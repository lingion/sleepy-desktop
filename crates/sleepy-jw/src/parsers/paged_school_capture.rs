//! `JwPagedSchoolCapture.kt`(146 行, b356e2349) `PAGED_SCHOOL_FETCH_JS`
//! 逐字节移植锁: `fstvc`/`gdbh` 共用同一模板, 按类型字面量替换
//! `__SCHOOL_TYPE__`(与 `JwTreewiseJsonCapture`/`parsers::shuwei_new` 同
//! 一先例)。fstvc 先在 `studentportal.php/Jxxx/xxjdxx` 页面 HTML 里找
//! `table#mainlist` 的 `data-options` 里的课表接口地址, 再以
//! `page/rows=30/zc=0/sort=skrq/order=asc` 分页拉取, 拼出的是课程数组;
//! gdbh 先 `student/StuInfo` 取当前学期, 再 `student/getstutable` 按
//! `start=(page-1)*50&limit=50` 分页, 拼出的是 `{data:[...]}` 容器。两校
//! 均在分页循环结束后复核页面/接口地址与控件状态未变, 变了就整体失败,
//! 不回传半截数据。回调 `{ok:true, format:type, data:JSON.stringify(...)}`
//! 与 `parsers::fstvc::generate`(期望顶层数组)、`parsers::gdbh::generate`
//! (期望 `{data:[...]}` 对象)的输入形状一致。
//!
//! 字节来源: `PAGED_SCHOOL_FETCH_JS` 三引号字符串原样抽取, 锁进夹具
//! `paged_school_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin 三引号
//! 本身), 仅在运行时按类型替换 `__SCHOOL_TYPE__` 这一个占位符。

/// 逐字节锁进夹具的安卓原文(含未替换的 `__SCHOOL_TYPE__` 占位符)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/paged_school_fetch.js");

/// `JwPagedSchoolCapture.scriptFor`(:7-9)直译: `fstvc`/`gdbh` 命中时按
/// 类型替换占位符, 其余类型 `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<String> {
    match school_type {
        Some(ty @ ("fstvc" | "gdbh")) => Some(FETCH_JS.replace("__SCHOOL_TYPE__", ty)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_for_fstvc_substitutes_type() {
        let js = script_for(Some("fstvc")).expect("fstvc 应命中分页模板");
        assert!(!js.contains("__SCHOOL_TYPE__"));
        assert!(js.contains("var type='fstvc'"));
    }

    #[test]
    fn script_for_gdbh_substitutes_type() {
        let js = script_for(Some("gdbh")).expect("gdbh 应命中分页模板");
        assert!(!js.contains("__SCHOOL_TYPE__"));
        assert!(js.contains("var type='gdbh'"));
    }

    #[test]
    fn script_for_other_types_returns_none() {
        for ty in ["wisedu", "cqu", "fdu", "other"] {
            assert_eq!(script_for(Some(ty)), None, "type={ty}");
        }
        assert_eq!(script_for(None), None);
    }

    #[test]
    fn fetch_js_callback_and_endpoints_match_android() {
        assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
        assert!(FETCH_JS.contains("studentportal.php/Jxxx/xxjdxx"));
        assert!(FETCH_JS.contains("table#mainlist"));
        assert!(FETCH_JS.contains("student/StuInfo"));
        assert!(FETCH_JS.contains("student/getstutable"));
        assert!(FETCH_JS.contains("rows:'30'"));
        assert!(FETCH_JS.contains("limit=50"));
    }
}
