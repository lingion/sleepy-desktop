//! `JwTreewiseJsonCapture.kt`(b356e2349)对位: `scriptFor(type)` 命中
//! `shuwei_new`/`jmu`/`nwpu`/`cumtb`/`ahnu`/`hfu` 六个类型, 模板按
//! `__TREEWISE_TYPE__` 替换成实际类型字符串。本文件落地全部六个类型的
//! 替换结果(总台账 jw-shuwei-new 批次落 shuwei_new, 本批 jw-treewise-5
//! 补齐 jmu/nwpu/cumtb/ahnu/hfu, FIX_PLAN_v3 批次 5 的其余子集)。
//!
//! 六个类型共用同一份脚本体, 仅 `var type = '__TREEWISE_TYPE__'` 处的
//! 字面量不同(核对 JwTreewiseJsonCapture.kt:9-157 全文, 该字面量只在该
//! 行出现, 其余 `type===` 比较均引用变量, 不含第二处需替换的位置)。
//! 回传后桌面侧解析分派(对位 JwParserRegistry.kt / JwEams5Parser.kt /
//! JwWakeUpCompatParsers.kt:1396-1397 的 JwCumtbParser):
//!   - shuwei_new/nwpu/jmu → `JwEams5Parser`(桌面 `parsers::eams5::generate`,
//!     三形态优先序含 studentTableVms[].activities print-data 形态, 本批
//!     三校回传的都是这一形态), registry.rs:467 已路由, 本批不改解析。
//!   - cumtb/ahnu/hfu → `JwCumtbParser`(`WakeUpCompat.parseCumtb`, 桌面
//!     `parsers::cumtb::generate` 对位 `core::wakeup::compat::cumtb`,
//!     消费 `result.lessonList`+`result.scheduleList`, 与脚本回传形态
//!     (kind='hfu' 分支, `selected.dataId`/`weekIndex` 占位)一致),
//!     registry.rs:580 已路由, 本批同样不改解析本体, 只补脚本与派发。

/// `JwTreewiseJsonCapture.FETCH_JS` 把 `__TREEWISE_TYPE__` 替换成字面量
/// `'shuwei_new'` 后的结果, 逐字节移植(夹具锁, 与下方独立转录测试互为
/// 校核)。`onCapturePage` 对 `shuwei_new` 命中时直接
/// `evaluateFetchWithTimeout(wv, FETCH_JS, FETCH_TIMEOUT_MS)`(默认 20s,
/// 对位 `jw_capture_router::DEFAULT_TIMEOUT_MS`), 不含会话态参数(与
/// `cf_new`/`wisedu` 等静态脚本同类)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/shuwei_new_fetch.js");

/// jmu 替换结果, 其余逐字节与 FETCH_JS 相同, 仅字面量不同。
pub const JMU_FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/treewise_jmu_fetch.js");

/// nwpu 替换结果。
pub const NWPU_FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/treewise_nwpu_fetch.js");

/// cumtb 替换结果。
pub const CUMTB_FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/treewise_cumtb_fetch.js");

/// ahnu 替换结果。
pub const AHNU_FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/treewise_ahnu_fetch.js");

/// hfu 替换结果。
pub const HFU_FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/treewise_hfu_fetch.js");

/// `JwTreewiseJsonCapture.scriptFor(type)` 直译: 六个类型全部接, 其余
/// 类型返回 `None`(调用方落回既有 Frame 抓取, 不编造脚本, 不产生比
/// 安卓多的行为)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    match school_type {
        Some("shuwei_new") => Some(FETCH_JS),
        Some("jmu") => Some(JMU_FETCH_JS),
        Some("nwpu") => Some(NWPU_FETCH_JS),
        Some("cumtb") => Some(CUMTB_FETCH_JS),
        Some("ahnu") => Some(AHNU_FETCH_JS),
        Some("hfu") => Some(HFU_FETCH_JS),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_for_all_six_treewise_types_returns_script() {
        let cases: [(&str, &str); 6] = [
            ("shuwei_new", FETCH_JS),
            ("jmu", JMU_FETCH_JS),
            ("nwpu", NWPU_FETCH_JS),
            ("cumtb", CUMTB_FETCH_JS),
            ("ahnu", AHNU_FETCH_JS),
            ("hfu", HFU_FETCH_JS),
        ];
        for (ty, expected) in cases {
            assert_eq!(script_for(Some(ty)), Some(expected), "type={ty}");
        }
    }

    #[test]
    fn script_for_other_types_returns_none() {
        assert_eq!(script_for(Some("other")), None);
        assert_eq!(script_for(None), None);
    }

    #[test]
    fn fetch_js_carries_substituted_type_literal() {
        assert!(FETCH_JS.contains("var type = 'shuwei_new', finished = false;"));
        assert!(!FETCH_JS.contains("__TREEWISE_TYPE__"));
    }

    #[test]
    fn other_five_fetch_js_carry_substituted_type_literal_and_no_placeholder() {
        let cases: [(&str, &str); 5] = [
            ("jmu", JMU_FETCH_JS),
            ("nwpu", NWPU_FETCH_JS),
            ("cumtb", CUMTB_FETCH_JS),
            ("ahnu", AHNU_FETCH_JS),
            ("hfu", HFU_FETCH_JS),
        ];
        for (ty, js) in cases {
            assert!(
                js.contains(&format!("var type = '{ty}', finished = false;")),
                "type={ty}"
            );
            assert!(!js.contains("__TREEWISE_TYPE__"), "type={ty}");
        }
    }

    #[test]
    fn other_five_fetch_js_bodies_are_byte_identical_to_shuwei_new_aside_from_type_literal() {
        // 六个类型共用同一份脚本体, 只替换一处字面量(JwTreewiseJsonCapture.kt:5-7);
        // 逐字节比对, 确认没有在移植时遗漏或改写任何一行。
        let cases: [(&str, &str); 5] = [
            ("jmu", JMU_FETCH_JS),
            ("nwpu", NWPU_FETCH_JS),
            ("cumtb", CUMTB_FETCH_JS),
            ("ahnu", AHNU_FETCH_JS),
            ("hfu", HFU_FETCH_JS),
        ];
        for (ty, js) in cases {
            let rewritten = js.replacen(&format!("'{ty}'"), "'shuwei_new'", 1);
            assert_eq!(rewritten, FETCH_JS, "type={ty}");
        }
    }
}
