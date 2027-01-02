//! `JwWebViewLoginScreen.kt:798-823` `TYPE_EAMS5` 分支(b356e2349)逐字节
//! 移植锁: 常规形态 `EAMS5_FETCH_JS`(:2140 起)与安大专用形态
//! `JwAhuCapture.FETCH_JS` 二选一, 按 `school.url.contains("ahu.edu.cn",
//! ignoreCase=true) || (wv.url ?: "").contains("ahu.edu.cn",
//! ignoreCase=true)` 判定(该判定已在 `jw_capture_router::is_ahu` 落地,
//! 对应 `CaptureRoute::Eams5Ahu` / `CaptureRoute::Eams5` 两个路由分支,
//! 本模块只管"按路由结果取哪个模板 + 替换占位符", 不重复判定)。
//!
//! 两个模板都含占位符 `__EAMS5_PREFIX__`(`EAMS5_PREFIX_PLACEHOLDER`,
//! 与 `parsers::eams5::EAMS5_PREFIX_PLACEHOLDER` 同一字面量), 安卓用
//! `.replace(EAMS5_PREFIX_PLACEHOLDER, prefix)`(Kotlin `String.replace`
//! 全量替换, 非仅替换一次), `prefix` 来自 `eams5PathPrefixFor(school.url)`
//! (对位 `parsers::eams5::path_prefix_for`, 本批前已落地, 不重算)。
//!
//! 字节来源: `EAMS5_FETCH_JS`/`JwAhuCapture.FETCH_JS` 的三引号字符串
//! 原样抽取, 分别锁进夹具 `eams5_fetch.js`/`eams5_ahu_fetch.js`。

use super::eams5::{path_prefix_for, EAMS5_PREFIX_PLACEHOLDER};

/// 逐字节锁进夹具的常规 EAMS5 安卓原文(占位符替换前)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/eams5_fetch.js");

/// 逐字节锁进夹具的 AHU 专用安卓原文(占位符替换前)。
pub const AHU_FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/eams5_ahu_fetch.js");

/// `TYPE_EAMS5` 分支脚本选择: `school_type` 必须是 `eams5`(非此类型
/// 返回 `None`, 调用方落回既有 Frame 抓取); `is_ahu` 由调用方按
/// `jw_capture_router::route` 的返回路由(`Eams5Ahu`/`Eams5`)传入,
/// 本函数不重复 school_url/current_url 的 AHU 判定。`school_url`
/// 用于推断前缀(`eams5PathPrefixFor`), 对位安卓同一行取值。
///
/// 返回 `String` 而非 `&'static str`: 占位符替换后的脚本随学校地址
/// 变化, 不是编译期常量(与 `seu_capture`/`shuwei_new` 的"单类型固定
/// 映射表"形状不同, 调用方需按 `jw_capture_dispatch` 模块内约定把
/// 结果转成供 `CaptureDispatch::Script` 消费的 `'static` 引用)。
pub fn script_for(school_type: Option<&str>, is_ahu: bool, school_url: &str) -> Option<String> {
    if school_type != Some("eams5") {
        return None;
    }
    let prefix = path_prefix_for(school_url);
    let template = if is_ahu { AHU_FETCH_JS } else { FETCH_JS };
    Some(template.replace(EAMS5_PREFIX_PLACEHOLDER, prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::eams5::{DEFAULT_PREFIX, STUDENT_PREFIX};

    #[test]
    fn script_for_non_eams5_returns_none() {
        assert_eq!(script_for(Some("wisedu"), false, ""), None);
        assert_eq!(script_for(None, false, ""), None);
    }

    #[test]
    fn script_for_plain_eams5_substitutes_default_prefix() {
        let js = script_for(
            Some("eams5"),
            false,
            "https://jxglstu.hfut.edu.cn/eams5-student",
        )
        .expect("eams5 命中应返回脚本");
        assert!(!js.contains(EAMS5_PREFIX_PLACEHOLDER), "占位符必须已被替换");
        // 用整体字符串相等核对替换结果, 不用 DEFAULT_PREFIX 子串计数:
        // FETCH_JS 注释原文里本就含两处字面 "/eams5-student"(与占位符
        // 无关, :36/:64 的中文说明), 子串计数会把它们也算进去导致误判。
        assert_eq!(
            js,
            FETCH_JS.replace(EAMS5_PREFIX_PLACEHOLDER, DEFAULT_PREFIX)
        );
    }

    #[test]
    fn script_for_plain_eams5_substitutes_student_prefix() {
        let js = script_for(
            Some("eams5"),
            false,
            "https://jw.cumtb.edu.cn/student/for-std/x",
        )
        .expect("eams5 命中应返回脚本");
        assert!(js.contains(STUDENT_PREFIX));
        assert!(!js.contains(EAMS5_PREFIX_PLACEHOLDER));
    }

    #[test]
    fn script_for_ahu_uses_ahu_template_not_plain() {
        let js = script_for(
            Some("eams5"),
            true,
            "https://jw.ahu.edu.cn/student/for-std/x",
        )
        .expect("ahu 命中应返回脚本");
        assert!(!js.contains(EAMS5_PREFIX_PLACEHOLDER));
        assert_eq!(
            js,
            AHU_FETCH_JS.replace(EAMS5_PREFIX_PLACEHOLDER, STUDENT_PREFIX)
        );
        assert_ne!(
            js,
            FETCH_JS.replace(EAMS5_PREFIX_PLACEHOLDER, STUDENT_PREFIX)
        );
    }

    #[test]
    fn plain_and_ahu_templates_differ() {
        assert_ne!(FETCH_JS, AHU_FETCH_JS);
    }

    #[test]
    fn fetch_js_callback_and_endpoint_match_android() {
        assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
        assert!(FETCH_JS.contains(EAMS5_PREFIX_PLACEHOLDER));
        assert!(FETCH_JS.contains("/for-std/course-table"));
        assert!(FETCH_JS.contains("/ws/schedule-table/datum"));
        assert!(FETCH_JS.contains("one.hfut.edu.cn"));
    }

    #[test]
    fn ahu_fetch_js_callback_and_endpoint_match_android() {
        assert!(AHU_FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
        assert!(AHU_FETCH_JS.contains(EAMS5_PREFIX_PLACEHOLDER));
        assert!(AHU_FETCH_JS.contains("/for-std/course-table/semester/"));
        assert!(AHU_FETCH_JS.contains("print-data"));
        assert!(AHU_FETCH_JS.contains("studentTableVms"));
    }
}
