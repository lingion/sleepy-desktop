//! 教务抓取路由(纯函数): 对位安卓基线(b356e2349) JwWebViewLoginScreen.kt
//! onCapturePage 内 CaptureBar 点击处理的整条判定链(:601-833), 决定点击
//! "导入此页"后应走哪条抓取路径与超时。只做路由判定, 不含任何脚本内容
//! (各 *_FETCH_JS 仍由宿主/各 Capture 模块持有), 也不发起任何 I/O。
//!
//! 对应总台账 G05-081(:601-653 分页/JSON/65s 判定骨架)、G05-083(:688-800
//! 各校定制协议顺序)、G05-084(:798-843 EAMS5/AHU/正方终判)。顺序即安卓行
//! 为的一部分, 严禁重排、严禁新增安卓没有的分支。
//!
//! 第一提交落 G05-081 骨架(分享链接、拾光树状 JSON、分页、JSON、
//! buaa/ustc/fdu、school_api)。本提交接入 G05-083: 拾光通用适配脚本
//! (sg_asset)与 14 个分校定制单类型分支(wisedu/neu/seu/nuit/kust/
//! yethan/cqu/cf_new/whut/chaoxing/boya_pp/qz_app/bjtu), 插在上一批与
//! 末尾 `Frame` 兜底之间, 顺序与安卓逐项对齐。G05-084(classic_eams/
//! eams5/AHU/正方终判)留给下一提交。
//!
//! 本提交落 G05-084: classic_eams(仅 school.enableFetch 为真时启用)、
//! eams5(含 AHU 专用脚本切换)、T5 新版正方兜底(shouldUseZfNewFetch, 已
//! 排除强智 ieas)。至此末尾一律落 `Frame` 帧抓取(T7 DFS, 已有调用点实
//! 现, 本模块不重复)。三批合计覆盖 :601-833 整条判定链。
//!
//! 已知缺口: sg_asset 分支安卓侧依赖会话态(候选适配器列表 sgAdapters、
//! 已选适配器 sgAdapterChoice、文档是否已用过 sgDocumentUsed), 这些状态
//! 桌面仍未落地到本模块可读的纯输入里; 本模块只产出"应走 sg_asset 分
//! 支"这一判定与其 120s 超时, 具体二次选择/刷新重试提示不在本模块范
//! 围, 由接线方处理。
//!
//! 主程序接线缺口(本批不做, 仅在此注明): crates/sleepy-app/src/host/
//! jw_fetch_runtime.rs 的 `evaluate_fetch_with_timeout` 目前只接收"已选脚
//! 本+已选超时", 没有调用本模块的 `route()` 做选择; 真正接线需在触发抓取
//! 的调用点先取 `school.ty.as_deref()`、当前页面地址(JwFetchRuntime::
//! current_url)、`school.enable_fetch`、`school.url` 四项传入
//! `jw_capture_router::route(..)`, 按返回的 `CaptureRoute` 取出对应脚本模
//! 板字符串后再调用 `evaluate_fetch_with_timeout(script, decision.timeout_ms, ...)`。

use fancy_regex::Regex;
use std::sync::OnceLock;

use crate::parsers::chaoxing_share::is_share_url;

/// FETCH_TIMEOUT_MS(JwWebViewLoginScreen.kt:93)。未命中分页/JSON/拾光分支
/// 时的默认超时。
pub const DEFAULT_TIMEOUT_MS: i64 = 20_000;

/// JwPagedSchoolCapture / JwJsonSchoolCapture 命中时, evaluateFetchWithTimeout
/// 均显式传 65_000L(:626、630), 覆盖默认超时。
pub const PAGED_OR_JSON_TIMEOUT_MS: i64 = 65_000;

/// SG_ASSET_TIMEOUT_MS(JwWebViewLoginScreen.kt:96): 拾光适配脚本逐周请求
/// 可达 60s+, 独立于默认超时与分页/JSON 超时。
pub const SG_ASSET_TIMEOUT_MS: i64 = 120_000;

/// JwTreewiseJsonCapture.scriptFor(:5-7) 命中类型集合, 插入序与安卓
/// setOf(...) 字面量一致(集合本身无序, 但取值逐字核对)。
const TREEWISE_TYPES: [&str; 6] = ["shuwei_new", "jmu", "nwpu", "cumtb", "ahnu", "hfu"];

/// JwPagedSchoolCapture.scriptFor(:7-9) 命中类型。
const PAGED_TYPES: [&str; 2] = ["fstvc", "gdbh"];

/// JwJsonSchoolCapture.scriptFor(:5-7) 命中类型。
const JSON_SCHOOL_TYPES: [&str; 4] = ["sustech", "shsmu", "ygu", "zju_post"];

/// JwSchoolApiCapture.scriptFor(:7-10): sues 走独立脚本(JwSuesCaptureScript),
/// 其余三校共享 SCHOOL_API_FETCH_JS 模板, 路由判定上二者同归一个分支。
const SCHOOL_API_TYPES: [&str; 4] = ["sues", "ccibe", "cppu", "jlu_post"];

/// WEBVPN_HTTP_HEX(JwFetchRouting.kt:5): `/http/<4-8 位十六进制>/`。
fn webvpn_http_hex_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"/http/[0-9a-f]{4,8}/").expect("webvpn hex 正则逐字固定"))
}

fn regex_contains(re: &Regex, haystack: &str) -> bool {
    re.is_match(haystack).unwrap_or(false)
}

/// Kotlin `String.contains(other, ignoreCase = true)` 对位 — 安卓侧大小
/// 写不敏感匹配, 不假定输入已归一化。
fn current_url_contains_ci(haystack: &str, needle: &str) -> bool {
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

/// shouldUseZfNewFetch(JwFetchRouting.kt:7-14) 直译。T5: 新版正方兜底,
/// 仅在排除强智 ieas 后判定。
fn should_use_zf_new_fetch(school_type: Option<&str>, current_url: &str) -> bool {
    let is_ieas =
        school_type == Some("qz_ieas") || current_url_contains_ci(current_url, "/ieas2.1/");
    if is_ieas {
        return false;
    }
    school_type == Some("zf_new")
        || current_url_contains_ci(current_url, "/jwglxt/")
        || current_url_contains_ci(current_url, "/kbcx/")
        || regex_contains(webvpn_http_hex_regex(), current_url)
}

/// 安卓 `school.url.contains("ahu.edu.cn", ignoreCase = true) ||
/// (wv.url ?: "").contains("ahu.edu.cn", ignoreCase = true)` (:798-800)
/// 直译。
fn is_ahu(school_url: &str, current_url: &str) -> bool {
    current_url_contains_ci(school_url, "ahu.edu.cn")
        || current_url_contains_ci(current_url, "ahu.edu.cn")
}

/// 路由判定结果应走的抓取路径(不含脚本内容)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureRoute {
    /// JwChaoxingShareCapture: type == chaoxing_share, 或当前地址命中分享链
    /// 接 URL 正则(不看 type, 可覆盖任意已选学校)。
    ChaoxingShare,
    /// JwTreewiseJsonCapture: shuwei_new/jmu/nwpu/cumtb/ahnu/hfu。
    TreewiseJson,
    /// JwPagedSchoolCapture: fstvc/gdbh, 65s。
    Paged,
    /// JwJsonSchoolCapture: sustech/shsmu/ygu/zju_post, 65s。
    JsonSchool,
    /// JwBuaaCapture: buaa。
    Buaa,
    /// JwUstcCapture: ustc。
    Ustc,
    /// type == fdu, JwFduCapture.FETCH_JS。
    Fdu,
    /// JwSchoolApiCapture: sues(独立脚本)/ccibe/cppu/jlu_post(共享模板)。
    SchoolApi,
    /// type == sg_asset。桌面缺候选适配器等会话态, 见模块顶部说明。
    SgAsset,
    Wisedu,
    Neu,
    Seu,
    Nuit,
    Kust,
    Yethan,
    Cqu,
    CfNew,
    Whut,
    Chaoxing,
    BoyaPp,
    QzApp,
    Bjtu,
    /// type == classic_eams 且 school.enableFetch 为真(48 校默认关闭)。
    ClassicEams,
    /// type == eams5 且学校地址或当前地址命中 ahu.edu.cn — 切安徽大学专
    /// 用脚本(JwAhuCapture), 模板前缀仍按 eamsPathPrefixFor 推断替换。
    Eams5Ahu,
    /// type == eams5 且非 AHU — 常规 EAMS5(合工大等)。
    Eams5,
    /// T5 新版正方兜底(:826 shouldUseZfNewFetch), 已排除强智 ieas。
    ZfNew,
    /// T7: 其余一律落到帧抓取(JwWebViewFrameCapture, 已由现有调用点实
    /// 现, 本模块不重复)。
    Frame,
}

/// 路由判定结果: 该走哪条路径 + 对应超时。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureRouteDecision {
    pub route: CaptureRoute,
    pub timeout_ms: i64,
}

impl CaptureRouteDecision {
    fn new(route: CaptureRoute, timeout_ms: i64) -> Self {
        Self { route, timeout_ms }
    }
}

/// onCapturePage(:601-833) 判定链直译(本提交覆盖 :613-683 段)。
///
/// - `school_type`: school.type(即 `School.ty`)。
/// - `current_url`: 当前 WebView 地址(wv.url), 对位
///   `JwFetchRuntime::current_url`, 非学校目录里登记的 `school.url`。
/// - `enable_fetch`: school.enableFetch, 仅 classic_eams 分支消费。
/// - `school_url`: 学校目录登记地址(School.url), 仅 EAMS5/AHU 分支消费
///   (安卓对该分支同时看 school.url 与 wv.url 两处, 其余分支只看 type 或
///   当前地址, 不看 school.url)。
pub fn route(
    school_type: Option<&str>,
    current_url: &str,
    enable_fetch: bool,
    school_url: &str,
) -> CaptureRouteDecision {
    use CaptureRoute::*;

    // :613-614 — type 或 URL 正则任一命中即走分享接口, 优先级最高(可覆盖
    // 任意已选学校, 因为分享链接本就与当前选校无关)。
    if school_type == Some("chaoxing_share") || is_share_url(current_url) {
        return CaptureRouteDecision::new(ChaoxingShare, DEFAULT_TIMEOUT_MS);
    }
    if let Some(ty) = school_type {
        if TREEWISE_TYPES.contains(&ty) {
            return CaptureRouteDecision::new(TreewiseJson, DEFAULT_TIMEOUT_MS);
        }
        if PAGED_TYPES.contains(&ty) {
            return CaptureRouteDecision::new(Paged, PAGED_OR_JSON_TIMEOUT_MS);
        }
        if JSON_SCHOOL_TYPES.contains(&ty) {
            return CaptureRouteDecision::new(JsonSchool, PAGED_OR_JSON_TIMEOUT_MS);
        }
        if ty == "buaa" {
            return CaptureRouteDecision::new(Buaa, DEFAULT_TIMEOUT_MS);
        }
        if ty == "ustc" {
            return CaptureRouteDecision::new(Ustc, DEFAULT_TIMEOUT_MS);
        }
        if ty == "fdu" {
            return CaptureRouteDecision::new(Fdu, DEFAULT_TIMEOUT_MS);
        }
        if SCHOOL_API_TYPES.contains(&ty) {
            return CaptureRouteDecision::new(SchoolApi, DEFAULT_TIMEOUT_MS);
        }
        if ty == "sg_asset" {
            return CaptureRouteDecision::new(SgAsset, SG_ASSET_TIMEOUT_MS);
        }
        if ty == "wisedu" {
            return CaptureRouteDecision::new(Wisedu, DEFAULT_TIMEOUT_MS);
        }
        if ty == "neu" {
            return CaptureRouteDecision::new(Neu, DEFAULT_TIMEOUT_MS);
        }
        if ty == "seu" {
            return CaptureRouteDecision::new(Seu, DEFAULT_TIMEOUT_MS);
        }
        if ty == "nuit" {
            return CaptureRouteDecision::new(Nuit, DEFAULT_TIMEOUT_MS);
        }
        if ty == "kust" {
            return CaptureRouteDecision::new(Kust, DEFAULT_TIMEOUT_MS);
        }
        if ty == "yethan" {
            return CaptureRouteDecision::new(Yethan, DEFAULT_TIMEOUT_MS);
        }
        if ty == "cqu" {
            return CaptureRouteDecision::new(Cqu, DEFAULT_TIMEOUT_MS);
        }
        if ty == "cf_new" {
            return CaptureRouteDecision::new(CfNew, DEFAULT_TIMEOUT_MS);
        }
        if ty == "whut" {
            return CaptureRouteDecision::new(Whut, DEFAULT_TIMEOUT_MS);
        }
        if ty == "chaoxing" {
            return CaptureRouteDecision::new(Chaoxing, DEFAULT_TIMEOUT_MS);
        }
        if ty == "boya_pp" {
            return CaptureRouteDecision::new(BoyaPp, DEFAULT_TIMEOUT_MS);
        }
        if ty == "qz_app" {
            return CaptureRouteDecision::new(QzApp, DEFAULT_TIMEOUT_MS);
        }
        if ty == "bjtu" {
            return CaptureRouteDecision::new(Bjtu, DEFAULT_TIMEOUT_MS);
        }
        if ty == "classic_eams" && enable_fetch {
            return CaptureRouteDecision::new(ClassicEams, DEFAULT_TIMEOUT_MS);
        }
        if ty == "eams5" {
            return if is_ahu(school_url, current_url) {
                CaptureRouteDecision::new(Eams5Ahu, DEFAULT_TIMEOUT_MS)
            } else {
                CaptureRouteDecision::new(Eams5, DEFAULT_TIMEOUT_MS)
            };
        }
    }
    if should_use_zf_new_fetch(school_type, current_url) {
        return CaptureRouteDecision::new(ZfNew, DEFAULT_TIMEOUT_MS);
    }
    CaptureRouteDecision::new(Frame, DEFAULT_TIMEOUT_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(route: &CaptureRoute, timeout_ms: i64) -> CaptureRouteDecision {
        CaptureRouteDecision::new(*route, timeout_ms)
    }

    #[test]
    fn chaoxing_share_by_type() {
        assert_eq!(
            route(Some("chaoxing_share"), "https://x.example", false, ""),
            d(&CaptureRoute::ChaoxingShare, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn chaoxing_share_by_url_overrides_other_type() {
        // :613-614 的 URL 正则分支优先于后续所有 type 分支, 即使选校是
        // 已实现的其他协议, 只要当前地址是分享链接就先走分享接口。
        let url = "https://kb.chaoxing.com/curriculum/share.html?a=1";
        assert_eq!(
            route(Some("fdu"), url, false, ""),
            d(&CaptureRoute::ChaoxingShare, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn treewise_types() {
        for ty in TREEWISE_TYPES {
            assert_eq!(
                route(Some(ty), "https://x.example", false, ""),
                d(&CaptureRoute::TreewiseJson, DEFAULT_TIMEOUT_MS),
                "type={ty}",
            );
        }
    }

    #[test]
    fn paged_types_use_65s() {
        for ty in PAGED_TYPES {
            assert_eq!(
                route(Some(ty), "https://x.example", false, ""),
                d(&CaptureRoute::Paged, PAGED_OR_JSON_TIMEOUT_MS),
                "type={ty}",
            );
        }
    }

    #[test]
    fn json_school_types_use_65s() {
        for ty in JSON_SCHOOL_TYPES {
            assert_eq!(
                route(Some(ty), "https://x.example", false, ""),
                d(&CaptureRoute::JsonSchool, PAGED_OR_JSON_TIMEOUT_MS),
                "type={ty}",
            );
        }
    }

    #[test]
    fn buaa_ustc_fdu() {
        assert_eq!(
            route(Some("buaa"), "https://x.example", false, ""),
            d(&CaptureRoute::Buaa, DEFAULT_TIMEOUT_MS),
        );
        assert_eq!(
            route(Some("ustc"), "https://x.example", false, ""),
            d(&CaptureRoute::Ustc, DEFAULT_TIMEOUT_MS),
        );
        assert_eq!(
            route(Some("fdu"), "https://x.example", false, ""),
            d(&CaptureRoute::Fdu, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn school_api_types() {
        for ty in SCHOOL_API_TYPES {
            assert_eq!(
                route(Some(ty), "https://x.example", false, ""),
                d(&CaptureRoute::SchoolApi, DEFAULT_TIMEOUT_MS),
                "type={ty}",
            );
        }
    }

    #[test]
    fn sg_asset_uses_120s() {
        assert_eq!(
            route(Some("sg_asset"), "https://x.example", false, ""),
            d(&CaptureRoute::SgAsset, SG_ASSET_TIMEOUT_MS),
        );
    }

    #[test]
    fn dedicated_single_type_branches() {
        let cases: [(&str, CaptureRoute); 13] = [
            ("wisedu", CaptureRoute::Wisedu),
            ("neu", CaptureRoute::Neu),
            ("seu", CaptureRoute::Seu),
            ("nuit", CaptureRoute::Nuit),
            ("kust", CaptureRoute::Kust),
            ("yethan", CaptureRoute::Yethan),
            ("cqu", CaptureRoute::Cqu),
            ("cf_new", CaptureRoute::CfNew),
            ("whut", CaptureRoute::Whut),
            ("chaoxing", CaptureRoute::Chaoxing),
            ("boya_pp", CaptureRoute::BoyaPp),
            ("qz_app", CaptureRoute::QzApp),
            ("bjtu", CaptureRoute::Bjtu),
        ];
        for (ty, expect) in cases {
            assert_eq!(
                route(Some(ty), "https://x.example", false, ""),
                d(&expect, DEFAULT_TIMEOUT_MS),
                "type={ty}",
            );
        }
    }

    #[test]
    fn classic_eams_requires_enable_fetch() {
        // 48 校 enableFetch 恒 false → 零影响, 不进入 ClassicEams 分支,
        // 落到末尾帧抓取 fallback。
        assert_eq!(
            route(Some("classic_eams"), "https://x.example", false, ""),
            d(&CaptureRoute::Frame, DEFAULT_TIMEOUT_MS),
        );
        assert_eq!(
            route(Some("classic_eams"), "https://x.example", true, ""),
            d(&CaptureRoute::ClassicEams, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn eams5_ahu_by_school_url() {
        assert_eq!(
            route(
                Some("eams5"),
                "https://portal.example/x",
                false,
                "https://jw.ahu.edu.cn/eams5-student",
            ),
            d(&CaptureRoute::Eams5Ahu, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn eams5_ahu_by_current_url_case_insensitive() {
        // :798-800 两处 contains 均 ignoreCase=true, school.url 可为空
        // (比如直接从登录页跳转到 AHU 域名)。
        assert_eq!(
            route(
                Some("eams5"),
                "https://JW.AHU.EDU.CN/eams5-student",
                false,
                ""
            ),
            d(&CaptureRoute::Eams5Ahu, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn eams5_plain_when_not_ahu() {
        assert_eq!(
            route(
                Some("eams5"),
                "https://portal.example/x",
                false,
                "https://portal.example",
            ),
            d(&CaptureRoute::Eams5, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn zf_new_by_type_or_url_patterns() {
        assert_eq!(
            route(Some("zf_new"), "https://x.example", false, ""),
            d(&CaptureRoute::ZfNew, DEFAULT_TIMEOUT_MS),
        );
        assert_eq!(
            route(
                None,
                "https://portal.example/jwglxt/xskbcx/xskbcx_cxxskbcxIndex.html",
                false,
                "",
            ),
            d(&CaptureRoute::ZfNew, DEFAULT_TIMEOUT_MS),
        );
        assert_eq!(
            route(None, "https://portal.example/kbcx/student", false, ""),
            d(&CaptureRoute::ZfNew, DEFAULT_TIMEOUT_MS),
        );
        assert_eq!(
            route(
                None,
                "https://webvpn.example/http/77ab12cd/jw.example.edu.cn/",
                false,
                "",
            ),
            d(&CaptureRoute::ZfNew, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn zf_new_excludes_qz_ieas_even_with_matching_url() {
        // shouldUseZfNewFetch(:7-14): isIeas 为真时整体短路返回 false,
        // 即使 URL 同时命中 /jwglxt/ 等正方特征, 强智 ieas 仍不得落到
        // zf_new, 必须落到帧抓取 fallback(强智自身走其专属解析器, 不在
        // 本批抓取路由范围内新增分支)。
        assert_eq!(
            route(
                Some("qz_ieas"),
                "https://portal.example/jwglxt/x",
                false,
                ""
            ),
            d(&CaptureRoute::Frame, DEFAULT_TIMEOUT_MS),
        );
        assert_eq!(
            route(None, "https://portal.example/ieas2.1/jwglxt/x", false, ""),
            d(&CaptureRoute::Frame, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn frame_fallback_when_nothing_matches() {
        assert_eq!(
            route(Some("urp"), "https://portal.example/urp/x", false, ""),
            d(&CaptureRoute::Frame, DEFAULT_TIMEOUT_MS),
        );
        assert_eq!(
            route(None, "https://portal.example/login", false, ""),
            d(&CaptureRoute::Frame, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn priority_order_locked_protocol_types_are_disjoint() {
        // 顺序测试: 各协议类型字符串集合两两不相交, 锁定判定顺序本身不
        // 会因为集合重叠而产生歧义 — 任何一个类型字符串最多落在一个分
        // 支判定里。
        let mut all: Vec<&str> = Vec::new();
        all.extend(TREEWISE_TYPES);
        all.extend(PAGED_TYPES);
        all.extend(JSON_SCHOOL_TYPES);
        all.extend(SCHOOL_API_TYPES);
        all.extend([
            "chaoxing_share",
            "buaa",
            "ustc",
            "fdu",
            "sg_asset",
            "wisedu",
            "neu",
            "seu",
            "nuit",
            "kust",
            "yethan",
            "cqu",
            "cf_new",
            "whut",
            "chaoxing",
            "boya_pp",
            "qz_app",
            "bjtu",
            "classic_eams",
            "eams5",
            "zf_new",
            "qz_ieas",
        ]);
        let unique: std::collections::HashSet<&str> = all.iter().copied().collect();
        assert_eq!(all.len(), unique.len(), "协议类型集合必须两两不相交");
    }

    #[test]
    fn priority_order_locked_share_url_beats_zf_new_pattern() {
        // 顺序测试: :613-614 的分享链接 URL 正则在判定链最前, 即使当前地
        // 址同时命中 zf_new 的 /jwglxt/ 特征(理论上不会真实出现, 但用来
        // 锁定"先判分享、再判新版正方"的先后关系不因巧合 URL 而反转)。
        let url = "https://kb.chaoxing.com/jwglxt/share.html?a=1";
        assert_eq!(
            route(None, url, false, ""),
            d(&CaptureRoute::ChaoxingShare, DEFAULT_TIMEOUT_MS),
        );
    }
}
