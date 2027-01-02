//! 教务抓取触发接线: 把 `sleepy_jw::jw_capture_router::route` 的判定结果
//! 映射到桌面已落地的脚本模板, 决定该走 `JwFetchRuntime::evaluate_fetch_with_timeout`
//! 还是落回既有 Frame 抓取(T7 DFS, `jw_login::shell::request_frame_capture`)。
//!
//! 对应总台账 jw-router-wire 批次, 补 `jw_capture_router.rs` 模块头注记的
//! 主程序接线缺口: 触发抓取的调用点先取 school.ty/当前 WebView 地址/
//! school.enable_fetch/school.url 传入 `route()`, 按返回路由取脚本模板。
//!
//! 桌面当前已落地六个与会话态无关、可直接 evaluate 的静态脚本模板:
//! `JwChaoxingShareCapture.FETCH_JS`(分享链接)、`NEU_FETCH_JS`(东北大学
//! 新版金智)、`parsers::chaoxing::FETCH_JS`(超星综合教务)、
//! `parsers::classic_eams::FETCH_JS`(经典正方, 仅 enable_fetch 为真时)、
//! `parsers::wisedu::FETCH_JS`(金智 jwapp)、`parsers::cf_new::FETCH_JS`
//! (新青果 NTSS, 逐周按页面 `#zc` 下拉动态取周并行请求, 非固定 1..22 周)、
//! `parsers::seu_capture::FETCH_JS`(东南大学, WISEDU_FETCH_JS 两处替换,
//! 单独走下方 `CaptureRoute::Seu` 分支, 不在本表里)。
//! nuit/kust/yethan/whut/boya_pp/qz_app/bjtu 七个单类型固定脚本分支
//! 已在本批(jw-tail-scripts 第二、三步)接上, 见下方对应段落。
//! `CaptureRoute::SchoolApi`(sues/ccibe/cppu/jlu_post)与 `ZfNew`(T5 新版
//! 正方兜底)桌面也已分别接上脚本模板(SchoolApi 见下方 `dispatch_capture`
//! 里的单独分支, sues 独立脚本/ccibe、cppu、jlu_post 共享模板按类型替换;
//! zf_new 见 `script_template_for_route` 表), 不再落回 Frame。sg_asset
//! 分支安卓侧另依赖候选适配器/已选适配器/文档是否已用过三项会话态
//! (jw_capture_router.rs 模块头已记的已知缺口, 拾光适配器的二次选择与
//! 刷新提示不在本批), 仍不得编造脚本, 同样按安卓"该分支不可用"同等地
//! 落到既有 Frame 抓取路径, 不产生比安卓多的行为。
//!
//! `CaptureRoute::TreewiseJson` 对应安卓 `JwTreewiseJsonCapture`,
//! 命中 shuwei_new/jmu/nwpu/cumtb/ahnu/hfu 六个类型共用同一模板按
//! `__TREEWISE_TYPE__` 替换。总台账 jw-shuwei-new 批次落地 `shuwei_new`
//! 这一支, 本批(jw-treewise-5)补齐其余五校(jmu/nwpu/cumtb/ahnu/hfu)的
//! 替换结果, 六个类型均由 `parsers::shuwei_new::script_for` 统一返回
//! 对应脚本常量, 命中 `TreewiseJson` 时不再落回 Frame。
//!
//! `CaptureRoute::Cqu`(重庆大学)/`Fdu`(复旦)各自单类型固定脚本, 脚本
//! 来自 `parsers::cqu_capture::script_for`/`parsers::fdu_capture::script_for`。
//! `CaptureRoute::Paged` 对应安卓 `JwPagedSchoolCapture`, 命中
//! fstvc/gdbh 两校共用同一模板按 `__SCHOOL_TYPE__` 替换, 脚本来自
//! `parsers::paged_school_capture::script_for`。以上三支为总台账第五批
//! H(jw-scripts-h)落地, 命中时不再落回 Frame。
//!
//! `CaptureRoute::JsonSchool` 对应安卓 `JwJsonSchoolCapture`, 命中
//! sustech/shsmu/ygu/zju_post 四校共用同一模板按 `__SCHOOL_TYPE__` 替换,
//! 脚本来自 `parsers::json_school_capture::script_for`, 与 `Paged` 同一
//! 做法(非编译期 `'static` 常量, `Box::leak` 提升)。`CaptureRoute::Ustc`
//! 对应安卓 `JwUstcCapture`, ustc 单类型固定脚本, 脚本来自
//! `parsers::ustc_capture::script_for`(本身已是 `'static`, 与
//! `Buaa`/`Fdu`/`Cqu` 同一做法)。本批(jw-tail-scripts)落地, 命中时不再
//! 落回 Frame。shsmu 分支回传数据缺 `semesterStartDate`/
//! `semesterStartBasis` 的已知缺口见 `parsers::json_school_capture`
//! 模块头, 不在本接线范围内补齐。
//!
//! `CaptureRoute::Nuit`/`Kust`/`Yethan`/`Whut` 各自单类型固定脚本(对应
//! 安卓 `JwWebViewLoginScreen.kt` 内 `NUIT_FETCH_JS`/`KUST_FETCH_JS`/
//! `YETHAN_FETCH_JS`/`WHUT_FETCH_JS`), 脚本来自 `parsers::nuit_capture`/
//! `parsers::kust_capture`/`parsers::yethan_capture`/`parsers::whut_capture`
//! 的 `script_for`, 均已是 `'static` 常量, 直接进 `script_template_for_route`
//! 的表(与 `ChaoxingShare`/`Neu` 等六个路由同一做法)。本批
//! (jw-tail-scripts 第二步)落地, 命中时不再落回 Frame。四校脚本回传的
//! `data` 均可直接喂给既有解析器, 无需宿主另外补数据(yethan 的
//! `ytoken` 在 WebView JS 上下文内读 `document.cookie`/`localStorage`,
//! whut 的 `sleepyWhutSectionMap` 就地写进同一个回传对象, 均不涉及额外
//! 桥接方法)。
//!
//! `CaptureRoute::BoyaPp`/`QzApp`/`Bjtu` 各自单类型固定脚本(对应安卓
//! `JwWebViewLoginScreen.kt` 内 `BOYA_PP_FETCH_JS`/`QZ_APP_FETCH_JS`/
//! `BJTU_FETCH_JS`), 脚本来自 `parsers::boya_pp_capture`/
//! `parsers::qz_app_capture`/`parsers::bjtu_capture` 的 `script_for`,
//! 均已是 `'static` 常量, 与 `Nuit`/`Kust`/`Yethan`/`Whut` 一样直接进
//! `script_template_for_route` 的表。本批(jw-tail-scripts 第三步)落地,
//! 命中时不再落回 Frame。三校脚本回传的 `data` 均可直接喂给既有解析
//! 器, 无需宿主另外补数据(boya_pp/qz_app 的令牌分别在 `document.cookie`/
//! `sessionStorage`/`sessionStorage` 内读取, bjtu 的组合源标记
//! `<!--sleepy-bjtu-doc:...-->` 由脚本自身拼接, 均不涉及额外桥接方法)。
//!
//! 至此 `JwWebViewLoginScreen.kt` 判定链里按类型固定/模板的分支已全部
//! 接完(sg_asset 仍按已知缺口落回 Frame, 见模块顶部说明); zf_new/其余
//! `jw_capture_router.rs` 未命名的兜底分支本身即落 `Frame`(T7 DFS),
//! 不是"缺脚本", 是安卓同款行为, 不在本模块范围内补。

use sleepy_jw::jw_capture_router::CaptureRoute;

/// 桌面已落地、与会话态无关的静态抓取脚本模板(纯函数, 对位安卓
/// onCapturePage 判定链里能直接 `evaluateFetchWithTimeout(wv, 常量)` 的
/// 两个分支)。`None` = 桌面尚无对应脚本, 调用方须落回既有 Frame 抓取。
pub fn script_template_for_route(route: CaptureRoute) -> Option<&'static str> {
    match route {
        CaptureRoute::ChaoxingShare => Some(sleepy_jw::parsers::chaoxing_share::FETCH_JS),
        CaptureRoute::Neu => Some(sleepy_jw::draft::NEU_FETCH_JS),
        CaptureRoute::Chaoxing => Some(sleepy_jw::parsers::chaoxing::FETCH_JS),
        CaptureRoute::ClassicEams => Some(sleepy_jw::parsers::classic_eams::FETCH_JS),
        CaptureRoute::Wisedu => Some(sleepy_jw::parsers::wisedu::FETCH_JS),
        CaptureRoute::CfNew => Some(sleepy_jw::parsers::cf_new::FETCH_JS),
        CaptureRoute::Ustc => sleepy_jw::parsers::ustc_capture::script_for(Some("ustc")),
        CaptureRoute::Nuit => sleepy_jw::parsers::nuit_capture::script_for(Some("nuit")),
        CaptureRoute::Kust => sleepy_jw::parsers::kust_capture::script_for(Some("kust")),
        CaptureRoute::Yethan => sleepy_jw::parsers::yethan_capture::script_for(Some("yethan")),
        CaptureRoute::Whut => sleepy_jw::parsers::whut_capture::script_for(Some("whut")),
        CaptureRoute::BoyaPp => sleepy_jw::parsers::boya_pp_capture::script_for(Some("boya_pp")),
        CaptureRoute::QzApp => sleepy_jw::parsers::qz_app_capture::script_for(Some("qz_app")),
        CaptureRoute::Bjtu => sleepy_jw::parsers::bjtu_capture::script_for(Some("bjtu")),
        CaptureRoute::ZfNew => Some(sleepy_jw::parsers::zf_new::FETCH_JS),
        _ => None,
    }
}

/// 触发抓取的分派结果: 该 evaluate 哪段脚本(含超时), 或落回既有 Frame
/// 抓取(调用方走 `jw_login::shell::request_frame_capture`, 本模块不重复
/// 该路径的实现)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureDispatch {
    Script { js: &'static str, timeout_ms: i64 },
    Frame,
}

/// onCapturePage 判定链入口的纯函数对位: 先路由, 再按桌面脚本落地情况
/// 分派。`school_type`/`current_url`/`enable_fetch`/`school_url` 四项与
/// `jw_capture_router::route` 完全一致转发, 本函数只加一层"桌面有没有
/// 这个脚本"的判断, 不改变路由本身的判定顺序。
pub fn dispatch_capture(
    school_type: Option<&str>,
    current_url: &str,
    enable_fetch: bool,
    school_url: &str,
) -> CaptureDispatch {
    let decision =
        sleepy_jw::jw_capture_router::route(school_type, current_url, enable_fetch, school_url);
    // TreewiseJson 覆盖六个类型, 六校共用一份脚本按类型替换字面量
    // (parsers::shuwei_new::script_for 已落地全部六个类型), 不走
    // script_template_for_route 的单类型固定映射(那张表假设路由分支
    // 与脚本模板一一对应, TreewiseJson 不满足这个假设)。
    if decision.route == sleepy_jw::jw_capture_router::CaptureRoute::TreewiseJson {
        return match sleepy_jw::parsers::shuwei_new::script_for(school_type) {
            Some(js) => CaptureDispatch::Script {
                js,
                timeout_ms: decision.timeout_ms,
            },
            None => CaptureDispatch::Frame,
        };
    }
    // seu(东南大学 ehall.seu.edu.cn/jwapp 网关): 安卓在 WISEDU_FETCH_JS 上
    // 做两处字符串替换(JwWebViewLoginScreen.kt:698-721), 不是单类型固定
    // 映射表里"一个路由对一个静态常量"的形状, 与 TreewiseJson 分支一样
    // 单独处理, 脚本来自 `parsers::seu_capture::script_for`(替换结果锁
    // 进夹具 seu_fetch.js, 本身与 script_template_for_route 的表无关)。
    if decision.route == sleepy_jw::jw_capture_router::CaptureRoute::Seu {
        return match sleepy_jw::parsers::seu_capture::script_for(school_type) {
            Some(js) => CaptureDispatch::Script {
                js,
                timeout_ms: decision.timeout_ms,
            },
            None => CaptureDispatch::Frame,
        };
    }
    // buaa(北航 homeapp 网关): 单类型固定脚本, 其脚本常量不在
    // script_template_for_route 的表里(该表目前只收 ChaoxingShare/Neu/
    // Chaoxing/ClassicEams/Wisedu/CfNew 六个路由), 本批(总台账
    // jw-buaa-eams5)补 buaa 的单独分派, 脚本来自
    // `parsers::buaa_capture::script_for`, 不改表本身的形状假设。
    if decision.route == sleepy_jw::jw_capture_router::CaptureRoute::Buaa {
        return match sleepy_jw::parsers::buaa_capture::script_for(school_type) {
            Some(js) => CaptureDispatch::Script {
                js,
                timeout_ms: decision.timeout_ms,
            },
            None => CaptureDispatch::Frame,
        };
    }
    // cqu(重庆大学 my.cqu.edu.cn 门户): 单类型固定脚本, 令牌只在页面
    // 脚本内从 localStorage 读取, 桌面侧不接触、不记录(见
    // parsers::cqu_capture 模块头)。脚本常量不在 script_template_for_route
    // 的表里, 本批(总台账第五批 H)补 cqu 的单独分派, 来自
    // `parsers::cqu_capture::script_for`。
    if decision.route == sleepy_jw::jw_capture_router::CaptureRoute::Cqu {
        return match sleepy_jw::parsers::cqu_capture::script_for(school_type) {
            Some(js) => CaptureDispatch::Script {
                js,
                timeout_ms: decision.timeout_ms,
            },
            None => CaptureDispatch::Frame,
        };
    }
    // fdu(复旦本科/研究生教务门户): 单类型固定脚本, 本科/研究生两条
    // 入口共用同一常量(脚本内部按页面控件判定), 脚本常量不在
    // script_template_for_route 的表里, 本批补 fdu 的单独分派, 来自
    // `parsers::fdu_capture::script_for`。
    if decision.route == sleepy_jw::jw_capture_router::CaptureRoute::Fdu {
        return match sleepy_jw::parsers::fdu_capture::script_for(school_type) {
            Some(js) => CaptureDispatch::Script {
                js,
                timeout_ms: decision.timeout_ms,
            },
            None => CaptureDispatch::Frame,
        };
    }
    // Paged(fstvc/gdbh): 两校共用同一模板按 __SCHOOL_TYPE__ 替换字面量
    // (parsers::paged_school_capture::script_for), 与 TreewiseJson/Seu 一样
    // 单独处理, 结果非编译期 'static 常量, 用 Box::leak 提升到 'static
    // (与 eams5 分支同一做法, 不改公开类型签名)。
    if decision.route == sleepy_jw::jw_capture_router::CaptureRoute::Paged {
        return match sleepy_jw::parsers::paged_school_capture::script_for(school_type) {
            Some(js) => CaptureDispatch::Script {
                js: Box::leak(js.into_boxed_str()),
                timeout_ms: decision.timeout_ms,
            },
            None => CaptureDispatch::Frame,
        };
    }
    // JsonSchool(sustech/shsmu/ygu/zju_post): 四校共用同一模板按
    // __SCHOOL_TYPE__ 替换字面量(parsers::json_school_capture::script_for),
    // 与 Paged 一样单独处理, 结果非编译期 'static 常量, 用 Box::leak 提升。
    if decision.route == sleepy_jw::jw_capture_router::CaptureRoute::JsonSchool {
        return match sleepy_jw::parsers::json_school_capture::script_for(school_type) {
            Some(js) => CaptureDispatch::Script {
                js: Box::leak(js.into_boxed_str()),
                timeout_ms: decision.timeout_ms,
            },
            None => CaptureDispatch::Frame,
        };
    }
    // SchoolApi(sues/ccibe/cppu/jlu_post): sues 单独走
    // `parsers::sues_capture::script_for`(固定脚本, 无占位符替换,
    // `&'static str` 直接可用); ccibe/cppu/jlu_post 三校共用同一模板
    // 按 `__SCHOOL_TYPE__` 替换字面量(`parsers::school_api_capture::
    // script_for`), 结果非编译期 `'static` 常量, 与 Paged/Eams5 分支
    // 同一做法用 `Box::leak` 提升到 `'static`(本函数公开签名不变)。
    if decision.route == sleepy_jw::jw_capture_router::CaptureRoute::SchoolApi {
        if let Some(js) = sleepy_jw::parsers::sues_capture::script_for(school_type) {
            return CaptureDispatch::Script {
                js,
                timeout_ms: decision.timeout_ms,
            };
        }
        return match sleepy_jw::parsers::school_api_capture::script_for(school_type) {
            Some(js) => CaptureDispatch::Script {
                js: Box::leak(js.into_boxed_str()),
                timeout_ms: decision.timeout_ms,
            },
            None => CaptureDispatch::Frame,
        };
    }
    // eams5 / eams5(AHU): 占位符 __EAMS5_PREFIX__ 按 school_url 推断的
    // 前缀替换(parsers::eams5_capture::script_for), 结果随学校地址变化,
    // 不是编译期 'static 常量, 与本函数其余分支(脚本本身仍是固定常量)
    // 不同。CaptureDispatch::Script 的 js 字段类型是 &'static str(本批
    // 不改这个公开类型, 也不改消费方 host_wiring.rs), 用 Box::leak 把
    // 现算结果提升到 'static —— 每次用户点"导入此页"只泄漏一份脚本
    // 字符串(数十 KB 量级), 不是高频热路径, 与改公开类型签名相比是
    // 本批范围内的最小改动。
    if decision.route == sleepy_jw::jw_capture_router::CaptureRoute::Eams5
        || decision.route == sleepy_jw::jw_capture_router::CaptureRoute::Eams5Ahu
    {
        let is_ahu = decision.route == sleepy_jw::jw_capture_router::CaptureRoute::Eams5Ahu;
        return match sleepy_jw::parsers::eams5_capture::script_for(school_type, is_ahu, school_url)
        {
            Some(js) => CaptureDispatch::Script {
                js: Box::leak(js.into_boxed_str()),
                timeout_ms: decision.timeout_ms,
            },
            None => CaptureDispatch::Frame,
        };
    }
    match script_template_for_route(decision.route) {
        Some(js) => CaptureDispatch::Script {
            js,
            timeout_ms: decision.timeout_ms,
        },
        None => CaptureDispatch::Frame,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaoxing_share_by_type_dispatches_script() {
        let d = dispatch_capture(Some("chaoxing_share"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::chaoxing_share::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn chaoxing_share_by_url_overrides_other_type() {
        // :613-614 的分享链接 URL 正则优先级最高, 即使选校是 Neu(已有桌面
        // 脚本)也应先走分享接口, 与 jw_capture_router 本身的顺序测试一致。
        let url = "https://kb.chaoxing.com/curriculum/share.html?a=1";
        let d = dispatch_capture(Some("neu"), url, false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::chaoxing_share::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn neu_dispatches_script() {
        let d = dispatch_capture(Some("neu"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::draft::NEU_FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn sg_asset_has_no_desktop_script_falls_back_to_frame() {
        // 安卓侧 sg_asset 分支依赖候选适配器/已选适配器/文档使用标记三项
        // 会话态(jw_capture_router.rs 模块头已知缺口), 桌面本批不落地,
        // 不得编造脚本, 一律落回既有 Frame 抓取。
        let d = dispatch_capture(Some("sg_asset"), "https://x.example", false, "");
        assert_eq!(d, CaptureDispatch::Frame);
    }

    #[test]
    fn boya_pp_dispatches_script() {
        let d = dispatch_capture(Some("boya_pp"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::boya_pp_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn sues_dispatches_fixed_script() {
        let d = dispatch_capture(Some("sues"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::sues_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn qz_app_dispatches_script() {
        let d = dispatch_capture(Some("qz_app"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::qz_app_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn bjtu_dispatches_script() {
        let d = dispatch_capture(Some("bjtu"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::bjtu_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn nuit_dispatches_script() {
        let d = dispatch_capture(Some("nuit"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::nuit_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn kust_dispatches_script() {
        let d = dispatch_capture(Some("kust"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::kust_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn yethan_dispatches_script() {
        let d = dispatch_capture(Some("yethan"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::yethan_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn whut_dispatches_script() {
        let d = dispatch_capture(Some("whut"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::whut_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn json_school_types_dispatch_type_substituted_script() {
        for ty in ["sustech", "shsmu", "ygu", "zju_post"] {
            let d = dispatch_capture(Some(ty), "https://x.example", false, "");
            match d {
                CaptureDispatch::Script { js, timeout_ms } => {
                    assert!(!js.contains("__SCHOOL_TYPE__"), "type={ty}");
                    assert!(js.contains(&format!("var type = '{ty}'")), "type={ty}");
                    assert_eq!(
                        js,
                        sleepy_jw::parsers::json_school_capture::script_for(Some(ty)).unwrap(),
                        "type={ty}"
                    );
                    assert_eq!(
                        timeout_ms,
                        sleepy_jw::jw_capture_router::PAGED_OR_JSON_TIMEOUT_MS,
                        "type={ty}"
                    );
                }
                other => panic!("{ty} 应走 Script 分支, 实际 {other:?}"),
            }
        }
    }

    #[test]
    fn ccibe_cppu_jlu_post_dispatch_type_substituted_script() {
        for ty in ["ccibe", "cppu", "jlu_post"] {
            let d = dispatch_capture(Some(ty), "https://x.example", false, "");
            match d {
                CaptureDispatch::Script { js, timeout_ms } => {
                    assert!(!js.contains("__SCHOOL_TYPE__"), "type={ty}");
                    assert!(js.contains(&format!("var type = '{ty}'")), "type={ty}");
                    assert_eq!(
                        js,
                        sleepy_jw::parsers::school_api_capture::script_for(Some(ty)).unwrap(),
                        "type={ty}"
                    );
                    assert_eq!(
                        timeout_ms,
                        sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
                        "type={ty}"
                    );
                }
                other => panic!("{ty} 应走 Script 分支, 实际 {other:?}"),
            }
        }
    }

    #[test]
    fn ustc_dispatches_script() {
        let d = dispatch_capture(Some("ustc"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::ustc_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn cqu_dispatches_script() {
        let d = dispatch_capture(Some("cqu"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::cqu_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn fdu_dispatches_script() {
        let d = dispatch_capture(Some("fdu"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::fdu_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn fstvc_dispatches_type_substituted_script() {
        let d = dispatch_capture(Some("fstvc"), "https://x.example", false, "");
        match d {
            CaptureDispatch::Script { js, timeout_ms } => {
                assert!(!js.contains("__SCHOOL_TYPE__"));
                assert!(js.contains("var type='fstvc'"));
                assert_eq!(
                    js,
                    sleepy_jw::parsers::paged_school_capture::script_for(Some("fstvc")).unwrap()
                );
                assert_eq!(
                    timeout_ms,
                    sleepy_jw::jw_capture_router::PAGED_OR_JSON_TIMEOUT_MS
                );
            }
            other => panic!("fstvc 应走 Script 分支, 实际 {other:?}"),
        }
    }

    #[test]
    fn gdbh_dispatches_type_substituted_script() {
        let d = dispatch_capture(Some("gdbh"), "https://x.example", false, "");
        match d {
            CaptureDispatch::Script { js, timeout_ms } => {
                assert!(!js.contains("__SCHOOL_TYPE__"));
                assert!(js.contains("var type='gdbh'"));
                assert_eq!(
                    timeout_ms,
                    sleepy_jw::jw_capture_router::PAGED_OR_JSON_TIMEOUT_MS
                );
            }
            other => panic!("gdbh 应走 Script 分支, 实际 {other:?}"),
        }
    }

    #[test]
    fn buaa_dispatches_script() {
        let d = dispatch_capture(Some("buaa"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::buaa_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn eams5_dispatches_prefix_substituted_script() {
        let d = dispatch_capture(
            Some("eams5"),
            "https://portal.example/x",
            false,
            "https://jxglstu.hfut.edu.cn/eams5-student",
        );
        match d {
            CaptureDispatch::Script { js, timeout_ms } => {
                assert_eq!(timeout_ms, sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS);
                assert!(!js.contains(sleepy_jw::parsers::eams5::EAMS5_PREFIX_PLACEHOLDER));
                assert_eq!(
                    js,
                    sleepy_jw::parsers::eams5_capture::FETCH_JS.replace(
                        sleepy_jw::parsers::eams5::EAMS5_PREFIX_PLACEHOLDER,
                        sleepy_jw::parsers::eams5::DEFAULT_PREFIX,
                    )
                );
            }
            other => panic!("eams5 应走 Script 分支, 实际 {other:?}"),
        }
    }

    #[test]
    fn eams5_ahu_dispatches_ahu_template_not_plain() {
        // :798-800 两处 contains(ignoreCase=true) 任一命中 ahu.edu.cn 都
        // 走 JwAhuCapture.FETCH_JS, 不是常规 EAMS5_FETCH_JS。前缀取自
        // school.url(:793 eams5PathPrefixFor(school.url)), 与 AHU 判定
        // (:798-800, school.url 或 wv.url 任一命中即可)各走各的取值
        // 来源, 这里 school_url 同时命中两者以贴近真实安大场景。
        let d = dispatch_capture(
            Some("eams5"),
            "https://jw.ahu.edu.cn/student/for-std/x",
            false,
            "https://jw.ahu.edu.cn/student/for-std/x",
        );
        match d {
            CaptureDispatch::Script { js, timeout_ms } => {
                assert_eq!(timeout_ms, sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS);
                assert_eq!(
                    js,
                    sleepy_jw::parsers::eams5_capture::AHU_FETCH_JS.replace(
                        sleepy_jw::parsers::eams5::EAMS5_PREFIX_PLACEHOLDER,
                        sleepy_jw::parsers::eams5::STUDENT_PREFIX,
                    )
                );
                assert_ne!(js, sleepy_jw::parsers::eams5_capture::FETCH_JS);
            }
            other => panic!("eams5(AHU) 应走 Script 分支, 实际 {other:?}"),
        }
    }

    #[test]
    fn cf_new_dispatches_script() {
        let d = dispatch_capture(Some("cf_new"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::cf_new::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn wisedu_dispatches_script() {
        let d = dispatch_capture(Some("wisedu"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::wisedu::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn seu_dispatches_script() {
        // TYPE_SEU 分支(JwWebViewLoginScreen.kt:698-721)复用
        // WISEDU_FETCH_JS 做两处替换, 与 wisedu 本身不是同一个常量。
        let d = dispatch_capture(Some("seu"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::seu_capture::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
        assert_ne!(
            sleepy_jw::parsers::seu_capture::FETCH_JS,
            sleepy_jw::parsers::wisedu::FETCH_JS
        );
    }

    #[test]
    fn chaoxing_dispatches_script() {
        let d = dispatch_capture(Some("chaoxing"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::chaoxing::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn zf_new_dispatches_script() {
        // 总台账 jw-zf-new-script: zf_new(T5 新版正方兜底)本批接上桌面
        // 脚本模板, 不再落回 Frame。旧测试把"桌面尚无脚本"的回落当预期
        // 锁死, 随脚本接入已失效, 删除, 改为按类型与按 URL 两条命中各
        // 验一次 Script 分支, 与 jw_capture_router 的
        // zf_new_by_type_or_url_patterns 顺序测试呼应。
        let by_type = dispatch_capture(Some("zf_new"), "https://x.example", false, "");
        assert_eq!(
            by_type,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::zf_new::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
        let by_url = dispatch_capture(
            None,
            "https://portal.example/jwglxt/xskbcx/xskbcx_cxxskbcxIndex.html",
            false,
            "",
        );
        assert_eq!(
            by_url,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::zf_new::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn qz_ieas_still_falls_back_to_frame_even_with_zf_new_url_pattern() {
        // shouldUseZfNewFetch 对强智 ieas 短路排除(jw_capture_router 已
        // 锁顺序), zf_new 脚本接入后复核 dispatch 层同样不得误吞 ieas。
        assert_eq!(
            dispatch_capture(
                Some("qz_ieas"),
                "https://portal.example/jwglxt/x",
                false,
                ""
            ),
            CaptureDispatch::Frame,
        );
    }

    #[test]
    fn classic_eams_without_enable_fetch_falls_back_to_frame() {
        // 48 校 enableFetch 恒 false → 零影响, 路由本身落 Frame(非
        // ClassicEams), dispatch 维持一致, 不编造脚本触发。
        assert_eq!(
            dispatch_capture(Some("classic_eams"), "https://x.example", false, ""),
            CaptureDispatch::Frame,
        );
    }

    #[test]
    fn classic_eams_with_enable_fetch_dispatches_script() {
        let d = dispatch_capture(Some("classic_eams"), "https://x.example", true, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::classic_eams::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn no_match_falls_back_to_frame() {
        assert_eq!(
            dispatch_capture(None, "https://portal.example/login", false, ""),
            CaptureDispatch::Frame,
        );
    }

    #[test]
    fn shuwei_new_dispatches_script() {
        let d = dispatch_capture(Some("shuwei_new"), "https://x.example", false, "");
        assert_eq!(
            d,
            CaptureDispatch::Script {
                js: sleepy_jw::parsers::shuwei_new::FETCH_JS,
                timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
            }
        );
    }

    #[test]
    fn other_treewise_types_dispatch_their_own_script() {
        // jmu/nwpu/cumtb/ahnu/hfu 同样命中 jw_capture_router 的
        // TreewiseJson 路由, 本批(jw-treewise-5)补齐桌面脚本常量后应逐
        // 一分派对应脚本, 不再落回 Frame。
        let cases: [(&str, &str); 5] = [
            ("jmu", sleepy_jw::parsers::shuwei_new::JMU_FETCH_JS),
            ("nwpu", sleepy_jw::parsers::shuwei_new::NWPU_FETCH_JS),
            ("cumtb", sleepy_jw::parsers::shuwei_new::CUMTB_FETCH_JS),
            ("ahnu", sleepy_jw::parsers::shuwei_new::AHNU_FETCH_JS),
            ("hfu", sleepy_jw::parsers::shuwei_new::HFU_FETCH_JS),
        ];
        for (ty, expected) in cases {
            let d = dispatch_capture(Some(ty), "https://x.example", false, "");
            assert_eq!(
                d,
                CaptureDispatch::Script {
                    js: expected,
                    timeout_ms: sleepy_jw::jw_capture_router::DEFAULT_TIMEOUT_MS,
                },
                "type={ty}"
            );
        }
    }
}

#[cfg(test)]
mod context_identity_tests {
    use super::*;
    use sleepy_jw::parsers::sg_bridge::eval::{BridgeEvent, SgBridgeSession};

    // DOM、网络和 URL 只提供本用例所需的平台边界；被执行的采集算法来自真实分派。
    const ENVIRONMENT: &str = r#"
var location = {href:'https://jw.example.edu.cn/kb',origin:'https://jw.example.edu.cn',pathname:'/kb'};
function URL(raw, base) {
  var href = /^[a-z]+:/i.test(raw) ? raw : location.origin + raw;
  var match = href.match(/^([a-z]+:\/\/[^/?#]+)([^?#]*)(?:\?([^#]*))?/i);
  this.href = href; this.origin = match ? match[1] : 'null';
  this.pathname = match ? match[2] : href;
  this.searchParams = {get:function(key) {
    var found = href.match(new RegExp('[?&]' + key + '=([^&#]*)'));
    return found ? decodeURIComponent(found[1]) : null;
  }};
}
function makeDocument(student, campus, term) {
  var fields = {'#xhid':{value:student},'#xqdm':{value:campus},'#xnxq1':{value:term,options:[]}};
  return {fields:fields,body:{innerHTML:'<div>timetable</div>'},
    querySelector:function(key){return this.fields[key] || null;},
    querySelectorAll:function(){return testFrames;}};
}
function makeFrame(doc, url) {
  return {contentDocument:doc,contentWindow:{location:{href:url || location.href}}};
}
var document = makeDocument('student','north','term1');
var testFrames = [makeFrame(makeDocument('student','north','term1')),
                  makeFrame(makeDocument('student','north','term1'))];
var sample = __COURSE_SAMPLE__;
var fetchCount = 0, mutationStage = '', mutate = function(){};
function setTimeout(){return 1;}
function clearTimeout(){}
function fetch(url) {
  fetchCount++;
  var stage = url.indexOf('getMenuList') >= 0 ? 'menu' :
    url.indexOf('getZclistByXnxq') >= 0 ? 'clock' : 'rows';
  var data = stage === 'menu' ? {jsxq:{dataXnxq:'term1',xqid:'north'}} :
    stage === 'clock' ? {data:{dqzc:1,jcsjszList:sample.periods.map(function(slot){
      return {jc:slot.node,kssj:slot.start,jssj:slot.end};
    })}} : {rows:sample.rows};
  return Promise.resolve({status:200,ok:true,url:url,text:function(){
    if (stage === mutationStage) mutate();
    return Promise.resolve(JSON.stringify(data));
  }});
}
"#;

    fn capture(before: &str, mutation: &str, stage: &str) -> (serde_json::Value, usize) {
        let mut vm = SgBridgeSession::start("context-test", "");
        vm.drain_events();
        let fixture =
            include_str!("../../../../tests/fixtures/android/jw/fixtures/chaoxing/jlbtc-grdb.json");
        vm.eval_statement(&ENVIRONMENT.replace("__COURSE_SAMPLE__", fixture))
            .unwrap();
        vm.eval_statement(before).unwrap();
        vm.eval_statement(&format!(
            "mutationStage={};mutate=function(){{{mutation}}};",
            serde_json::json!(stage)
        ))
        .unwrap();
        let CaptureDispatch::Script { js, .. } = dispatch_capture(
            Some("chaoxing"),
            "https://jw.example.edu.cn/kb",
            false,
            "https://jw.example.edu.cn/",
        ) else {
            panic!("chaoxing must use its production script");
        };
        vm.eval_statement(js).unwrap();
        vm.run_until_idle();
        let results: Vec<_> = vm
            .drain_events()
            .into_iter()
            .filter_map(|event| match event {
                BridgeEvent::WiseduResult(value) => Some(
                    serde_json::from_str::<serde_json::Value>(&String::from_utf16_lossy(&value))
                        .unwrap(),
                ),
                _ => None,
            })
            .collect();
        assert_eq!(
            results.len(),
            1,
            "capture must have exactly one terminal result"
        );
        let requests = vm.eval_global("fetchCount").unwrap().parse().unwrap();
        (results.into_iter().next().unwrap(), requests)
    }

    #[test]
    fn chaoxing_stable_top_iframe_and_inherited_blank_contexts_succeed() {
        for before in [
            "",
            "document=makeDocument('','','');testFrames[0].contentWindow.location.href='about:blank';",
            "testFrames.push(Object.defineProperty({},'contentDocument',{get:function(){throw Error('cross origin');}}));",
        ] {
            let (result, requests) = capture(before, "", "");
            assert_eq!(result["ok"], true);
            assert_eq!(requests, 3);
            let data: serde_json::Value = serde_json::from_str(result["data"].as_str().unwrap()).unwrap();
            assert_eq!(data["xnxq"], "term1");
            assert!(!data["rows"].as_array().unwrap().is_empty());
        }
    }

    #[test]
    fn chaoxing_response_reads_resample_frame_document_url_and_all_identity_fields() {
        for stage in ["rows", "clock"] {
            for mutation in [
                "document.fields['#xhid'].value='other';",
                "document.fields['#xqdm'].value='south';",
                "document.fields['#xnxq1'].value='term2';",
                "testFrames[0].contentDocument.fields['#xhid'].value='other';",
                "testFrames[0].contentDocument.fields['#xqdm'].value='south';",
                "testFrames[0].contentDocument.fields['#xnxq1'].value='term2';",
                "testFrames.forEach(function(f){f.contentDocument.fields['#xnxq1'].value='term2';});document.fields['#xnxq1'].value='term2';",
                "location.href+='?changed=1';",
                "document=makeDocument('student','north','term1');",
                "testFrames[0]=makeFrame(testFrames[0].contentDocument);",
                "testFrames[0].contentDocument=makeDocument('student','north','term1');",
                "testFrames[0].contentWindow.location.href+='?changed=1';",
                "testFrames[0].contentDocument.body.innerHTML='<input type=password>';",
                "Object.defineProperty(testFrames[0],'contentDocument',{get:function(){throw Error('cross origin');}});",
                "testFrames.pop();",
                "testFrames.push(makeFrame(makeDocument('student','north','term1')));",
                "testFrames.reverse();",
            ] {
                let (result, _) = capture("", mutation, stage);
                assert_eq!(result["ok"], false, "identity mutation must reject stale success");
                assert!(result.get("data").is_none());
            }
        }
    }

    #[test]
    fn chaoxing_conflicting_or_expired_accessible_frame_rejects_before_fetch() {
        for before in [
            "testFrames[0].contentDocument.fields['#xhid'].value='other';",
            "testFrames[0].contentDocument.fields['#xqdm'].value='south';",
            "testFrames[0].contentDocument.fields['#xnxq1'].value='term2';",
            "testFrames[0].contentDocument.body.innerHTML='<input type=password>';",
        ] {
            let (result, requests) = capture(before, "", "");
            assert_eq!(requests, 0);
            assert_eq!(result["ok"], false);
            assert!(result.get("data").is_none());
        }
    }
}
