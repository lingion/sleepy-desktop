//! `JwWebViewLoginScreen.kt`(b356e2349:2010)`WHUT_FETCH_JS` 逐字节移植
//! 锁: whut(武汉理工大学)单类型固定脚本, 不含占位符替换(与
//! `parsers::buaa_capture`/`parsers::fdu_capture` 同一先例)。先探 legacy
//! `#xqkb .table-class-even` 帧, 命中直接回传该帧 HTML; 否则三段 fetch
//! (`changeAppRole.do` 切本科生角色, 失败不阻断 → `currentUser.do` 取学
//! 号/学期 → `wdkbby/modules/dzkz/jcjcx.do` 取节次 DM 映射(失败 fallback
//! 固定表) → 主通道 `wdkbby/modules/xskcb/cxxszhxqkb.do`, 空则兜底
//! `kcbcxby/modules/xskcb/cxxskcb.do`), 把算出的 `sleepyWhutSectionMap`
//! 写回结果对象后回调 `{ok:true, data:JSON.stringify(k), periods:[]}`。
//! `data` 原样即 `parsers::whut::generate` 的输入形状: legacy 分支是纯
//! HTML(`Html::parse_document` 直接可解), wisedu 分支是内嵌
//! `sleepyWhutSectionMap` 的同一个 JSON 对象, `dynamic_sections` 就地
//! 从该字段取映射表, 不需要宿主另外提供数据。
//!
//! 字节来源: `WHUT_FETCH_JS` 三引号字符串原样抽取, 锁进夹具
//! `whut_fetch.js`(与安卓常量定义边界一致, 不含 Kotlin 三引号本身)。

/// 逐字节锁进夹具的安卓原文。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/whut_fetch.js");

/// 仅 `whut` 命中, 其余类型 `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    (school_type == Some("whut")).then_some(FETCH_JS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::whut;

    #[test]
    fn script_for_whut_returns_fetch_js() {
        assert_eq!(script_for(Some("whut")), Some(FETCH_JS));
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
        assert!(FETCH_JS.contains("#xqkb .table-class-even"));
        assert!(FETCH_JS.contains("/jwapp/sys/homeapp/api/home/changeAppRole.do"));
        assert!(FETCH_JS.contains("/jwapp/sys/homeapp/api/home/currentUser.do"));
        assert!(FETCH_JS.contains("/jwapp/sys/wdkbby/modules/dzkz/jcjcx.do"));
        assert!(FETCH_JS.contains("/jwapp/sys/wdkbby/modules/xskcb/cxxszhxqkb.do"));
        assert!(FETCH_JS.contains("/jwapp/sys/kcbcxby/modules/xskcb/cxxskcb.do"));
        assert!(FETCH_JS.contains("sleepyWhutSectionMap"));
    }

    /// 脚本主通道 `data:JSON.stringify(k)`(内嵌 `sleepyWhutSectionMap`)
    /// 与 `parsers::whut::generate` 的 wisedu 分支输入形状一致。
    #[test]
    fn whut_capture_wisedu_payload_parses_into_course() {
        let data = r#"{"datas":{"cxxszhxqkb":{"rows":[
            {"KCM":"英语","SKJS":"老师丙","JASMC":"B201","SKXQ":"3","KSJC":"1","JSJC":"2","SKZC":"1111111111111111"}
        ]}}, "sleepyWhutSectionMap":{"1":1,"2":2}}"#;
        let courses = whut::generate(data);
        assert_eq!(courses.len(), 1);
        let course = &courses[0];
        assert_eq!(course.name, "英语");
        assert_eq!(course.day, 3);
        assert_eq!((course.start_node, course.end_node), (1, 2));
        assert_eq!((course.start_week, course.end_week), (1, 16));
    }

    /// 脚本 legacy 分支 `data:legacy.document.documentElement.outerHTML`
    /// 与 `parsers::whut::generate` 的 legacy HTML 分支输入形状一致(表
    /// 结构本身留给既有 `parsers::whut` 测试覆盖, 此处只验证路由不 panic)。
    #[test]
    fn whut_capture_legacy_html_payload_does_not_panic() {
        let data = r#"<html><body><div id="xqkb"><table class="table-class-even"></table></div></body></html>"#;
        let _ = whut::generate(data);
    }
}
