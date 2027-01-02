//! `JwSchoolApiCapture.kt`(123 行, b356e2349)`SCHOOL_API_FETCH_JS`
//! 逐字节移植锁: `ccibe`/`cppu`/`jlu_post` 共用同一模板, 按类型字面量
//! 替换 `__SCHOOL_TYPE__`(与 `parsers::paged_school_capture` 同一先例)。
//! sues 单独走 `parsers::sues_capture`(不复用本模板, 见
//! `JwSchoolApiCapture.scriptFor` 对 sues 的分支)。
//!
//! 脚本在已登录的课表帧内递归寻找命中特征选择器(ccibe:
//! `#rc_select_0_list [aria-selected="true"]`、jlu_post: `#myXnxqSelect`、
//! cppu: `.je-grid-btnbar-queryStrategy`)且同源主机名/路径匹配的唯一
//! 候选帧, 记录初始控件/选中态快照, 每次请求前后复核帧未变、控件未
//! 变、同源同路径(重定向即失败), 变了整体失败, 不回传半截数据。三校
//! 各自按 `ccibe()`/`cppu()`/`jlu()` 发起不同的教务接口请求序列后
//! 回调 `{ok:true, format:type, data:JSON.stringify(...)}`:
//! - ccibe: `data` 为 `{calendar, time, weeks:[{week, data:{wdkb,...}}]}`,
//!   与 `parsers::ccibe::generate`(`weeks`/`wdkb` 逐周信封)一致;
//! - cppu: `data` 即 `/je/load` 原始响应对象(补 `startDate` 字段),
//!   与 `parsers::cppu::generate_result`(`startDate`+`rows`)一致;
//! - jlu_post: `data` 即 `xsjxrwcx.do` 原始响应对象, 与
//!   `parsers::jlu_post::generate`(`datas.xsjxrwcx.rows`)一致。
//!
//! 字节来源: `SCHOOL_API_FETCH_JS` 三引号字符串原样抽取(未应用
//! `trimIndent()`, 与 `paged_school_capture`/`fdu_capture` 同一口径),
//! 锁进夹具 `school_api_fetch.js`, 仅在运行时按类型替换
//! `__SCHOOL_TYPE__` 这一个占位符。

/// 逐字节锁进夹具的安卓原文(含未替换的 `__SCHOOL_TYPE__` 占位符)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/school_api_fetch.js");

/// `JwSchoolApiCapture.scriptFor`(:7-9)直译: `ccibe`/`cppu`/`jlu_post`
/// 命中时按类型替换占位符, 其余类型(含 `sues`, 其走
/// `parsers::sues_capture`)`None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<String> {
    match school_type {
        Some(ty @ ("ccibe" | "cppu" | "jlu_post")) => Some(FETCH_JS.replace("__SCHOOL_TYPE__", ty)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_for_ccibe_substitutes_type() {
        let js = script_for(Some("ccibe")).expect("ccibe 应命中共享模板");
        assert!(!js.contains("__SCHOOL_TYPE__"));
        assert!(js.contains("var type = 'ccibe'"));
    }

    #[test]
    fn script_for_cppu_substitutes_type() {
        let js = script_for(Some("cppu")).expect("cppu 应命中共享模板");
        assert!(!js.contains("__SCHOOL_TYPE__"));
        assert!(js.contains("var type = 'cppu'"));
    }

    #[test]
    fn script_for_jlu_post_substitutes_type() {
        let js = script_for(Some("jlu_post")).expect("jlu_post 应命中共享模板");
        assert!(!js.contains("__SCHOOL_TYPE__"));
        assert!(js.contains("var type = 'jlu_post'"));
    }

    #[test]
    fn script_for_other_types_returns_none() {
        for ty in ["sues", "wisedu", "cqu", "fdu", "other"] {
            assert_eq!(script_for(Some(ty)), None, "type={ty}");
        }
        assert_eq!(script_for(None), None);
    }

    #[test]
    fn fetch_js_callback_and_selectors_match_android() {
        assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
        assert!(FETCH_JS.contains("#rc_select_0_list [aria-selected=\"true\"]"));
        assert!(FETCH_JS.contains("#myXnxqSelect"));
        assert!(FETCH_JS.contains(".je-grid-btnbar-queryStrategy"));
        assert!(FETCH_JS.contains("my.vpn.ccibe.edu.cn"));
        assert!(FETCH_JS.contains("jw.cppu.edu.cn"));
        assert!(FETCH_JS.contains("/api/manager/synchronize/synchronizestudent/curriculumNew"));
        assert!(FETCH_JS.contains("/edumis_je/pkgl/pksz/xlsj/getClassFormDefault.action"));
        assert!(FETCH_JS.contains("xsjxrwcx.do"));
    }
}
