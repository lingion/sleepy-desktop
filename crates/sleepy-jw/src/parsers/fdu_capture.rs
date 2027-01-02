//! `JwFduCapture.kt`(207 行, b356e2349) `FETCH_JS` 逐字节移植锁: 复旦
//! 本科 `fdjwgl.fudan.edu.cn` 与研究生 `yjsxk(test).fudan(.sh).cn` 共用
//! 一份脚本, 依学期控件/脚本内 `semesters` 字面量确定学期号与开学日
//! (周日起周回退为周一), 本科走 `course-table` 后
//! `print-data/<semesterId>`, 研究生直接 `loadKbxx.do`。回调
//! `{ok:true, data:text, variant, semesterId, sourceStartDate, startDate,
//! periods:[]}` 的 `data` 即课表 JSON/HTML 原文, 与
//! `parsers::fdu::generate` 期望的 `studentTableVms`/`results` 信封或
//! HTML 表格一致。
//!
//! 字节来源: `JwFduCapture.FETCH_JS` 三引号字符串原样抽取, 锁进夹具
//! `fdu_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin 三引号本身)。

/// 逐字节锁进夹具的安卓原文(未做任何替换, `fdu` 无占位符)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/fdu_fetch.js");

/// `onCapturePage` 对 `TYPE_FDU`(:641-642)命中时的脚本选择, 其余类型
/// `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    if school_type == Some("fdu") {
        Some(FETCH_JS)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_for_fdu_returns_fetch_js() {
        assert_eq!(script_for(Some("fdu")), Some(FETCH_JS));
    }

    #[test]
    fn script_for_other_types_returns_none() {
        for ty in ["wisedu", "cqu", "fstvc", "gdbh", "other"] {
            assert_eq!(script_for(Some(ty)), None, "type={ty}");
        }
        assert_eq!(script_for(None), None);
    }

    #[test]
    fn fetch_js_callback_and_endpoints_match_android() {
        assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
        assert!(FETCH_JS.contains("result.format = 'fdu'"));
        assert!(FETCH_JS.contains("fdjwgl.fudan.edu.cn"));
        assert!(FETCH_JS.contains("yjsxk.fudan.edu.cn"));
        assert!(FETCH_JS.contains("yjsxktest.fudan.sh.cn"));
        assert!(FETCH_JS.contains("/student/for-std/course-table"));
        assert!(FETCH_JS.contains("/yjsxkapp/sys/xsxkappfudan/xsxkCourse/loadKbxx.do"));
        assert!(FETCH_JS.contains("#allSemesters"));
    }
}
