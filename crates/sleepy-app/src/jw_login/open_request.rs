//! C05a 续批: 选校 → 登录窗口打开请求的产生/消费纯逻辑 (断点 A/B 接线)。
//! 对位 `JwImportActivity.kt:1089-1098` `onSchoolSelected` 准入判定
//! (`school.canImport` + `school.isUnverified`) 与 :1327 文案分流
//! (`mayTry = isUnverified && canImport`); 数据源同一份 `schools.json`
//! 目录(`School::can_import`/`is_unverified`, 已在 `sleepy_jw::catalog`
//! 落地, 不需要新增字段)。
//!
//! 安卓侧未通过准入时并非直接拦死: `mayTry` 学校的提示弹窗里还有一个
//! 「仍要尝试」二次确认按钮, 点击后照样进入 `WebViewLogin`(:1340-1346)。
//! 该二次确认通道由 jw-outcomes 批在 `render::jw_catalog_notice`/`main.rs`
//! 接通: 点击后复用本文件的 `login_shell_config_for` 直接装配登录窗口配置,
//! 不重新跑一遍 `decide_school_select_outcome` 的准入判定(否则又会判回
//! `Blocked`)——与准入通过走同一条开窗路径, 不产生比安卓多的行为。
//!
//! 全部函数都是不依赖真实窗口的纯函数, 真正创建 `wry::WebView` 的那一步
//! 在 `host_wiring::LoginHost::open`, 由 `main.rs` 每帧用这里产出的
//! `LoginShellConfig` + `School` 驱动。

use sleepy_jw::catalog::School;
use sleepy_jw::parsers::sg_bridge;

use super::config::initial_desktop_ua;
use super::host_wiring::SG_ASSET_DATA_DIR;
use super::shell::LoginShellConfig;

/// 选校后的准入结果。
#[derive(Debug, Clone, PartialEq)]
pub enum SchoolSelectOutcome {
    /// 通过准入 (对位 :1098 `stage = Stage.WebViewLogin`), 登录窗口配置
    /// 已就绪, 等 `main.rs` 下一帧经 `LoginHost::open` 消费。
    Open(LoginShellConfig),
    /// 未通过准入 (对位 :1095 `catalogNotice = school`)。`message_key`
    /// 对位 :1330 文案选择(`jw_catalog_unverified_message`/
    /// `jw_catalog_pending_message`); `may_try` 对位 :1327 `mayTry`,
    /// 由 `render::jw_catalog_notice` 据此决定是否画出「仍要尝试」按钮
    /// (jw-outcomes 批接通)。
    Blocked {
        message_key: &'static str,
        may_try: bool,
    },
}

/// 产生阶段 (对位 `onSchoolSelected` 判定体, :1091-1098)。
pub fn decide_school_select_outcome(school: &School) -> SchoolSelectOutcome {
    let can_import = school.can_import();
    let is_unverified = school.is_unverified();
    if !can_import || is_unverified {
        let may_try = is_unverified && can_import;
        let message_key = if may_try {
            "jw_catalog_unverified_message"
        } else {
            "jw_catalog_pending_message"
        };
        return SchoolSelectOutcome::Blocked {
            message_key,
            may_try,
        };
    }
    SchoolSelectOutcome::Open(login_shell_config_for(school))
}

/// 消费阶段的配置装配: `LoginShellConfig` 字段来源 —— `url` 一般情形 =
/// 目录原值(选校产出的入口网址未经地址栏规范化, 对位
/// `JwWebViewLoginScreen` 初始 `loadUrl(school.url)`; 规范化只发生在
/// 用户后续在地址栏提交时, :434-452, 不在本步); `sg_asset` 协议改走
/// `sg_bridge::decide_sg_adapter`(对位 :862-864 `JwWebView` 的 `url`
/// 计算 —— 候选恰一个直接其 `importUrl`, 候选多个且未选中时
/// `about:blank` 等用户在选择框里选定, 候选为零仍是学校原网址)。
/// `declared_type` = `school.ty`, `desktop_ua` 初值 =
/// `config::initial_desktop_ua(school)`, `recreate_key` 初值 0
/// (对位 `recreateKey` remember 初态)。
pub fn login_shell_config_for(school: &School) -> LoginShellConfig {
    let url = if school.ty.as_deref() == Some("sg_asset") {
        let read_asset =
            |path: &str| sg_bridge::embedded_assets::read_embedded_asset(path).map(str::to_owned);
        let candidates = sg_bridge::entries(SG_ASSET_DATA_DIR, &school.name, &read_asset);
        sg_bridge::decide_sg_adapter(&candidates, &school.url).initial_url
    } else {
        school.url.clone()
    };
    LoginShellConfig {
        url,
        desktop_ua: initial_desktop_ua(school),
        recreate_key: 0,
        declared_type: school.ty.clone(),
    }
}

/// 打开失败分支的用户可见文案落位 (对位 `host_wiring::LoginHost::open`
/// 返回 `wry::Error` 之后的宿主侧反馈——安卓同一入口不会失败, 这是桌面
/// `wry` 建窗可能失败的平台特有分支, 不是安卓行为的对位点, 只保证不
/// panic、有反馈)。调用方也用它给 `toggle_desktop_ua` 重建失败落同一
/// 槽位(`main.rs` 三处调用点均传同一 `err`/`locale` 两个参数, 不分
/// 打开/重建两套文案——两者在用户眼里都是"登录网页窗口用不了",
/// 现状本就不区分, 本批不额外拆分)。
///
/// 审查条目 14: 原先直接拼中文字面量, 不随语言设置切换(main.rs 三个
/// 调用点原样把拼好的中文串塞进 `jw_login_open_error`, 任何语言下都是
/// 中文)。现在走 `jw_login_open_failed` 字符串资源(五语皆有), 按
/// `locale` 解析模板后用 `%1$s` 占位符拼回 `err` 的真实文本——底层
/// 错误详情(`wry::Error` 的 `Display`)原样保留, 不翻译、不丢弃, 只有
/// 外层那句提示语跟着语言切换。
pub fn open_failure_message(err: &wry::Error, locale: &str) -> String {
    crate::render::strings::resolve_string_locale("jw_login_open_failed", locale)
        .replace("%1$s", &err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleepy_jw::catalog::{STATUS_PENDING, STATUS_SUPPORTED, STATUS_UNVERIFIED};

    fn supported_school() -> School {
        School {
            status: STATUS_SUPPORTED.to_string(),
            url: "https://jw.example.edu.cn/".to_string(),
            ty: Some("jw_home".to_string()),
            ..School::default()
        }
    }

    #[test]
    fn supported_school_opens_with_matching_config() {
        let school = supported_school();
        match decide_school_select_outcome(&school) {
            SchoolSelectOutcome::Open(config) => {
                assert_eq!(config.url, school.url);
                assert_eq!(config.declared_type, school.ty);
                assert_eq!(config.recreate_key, 0);
            }
            other => panic!("expected Open, got {other:?}"),
        }
    }

    /// sg_asset 协议, manifest 内不存在该校名(候选为空)时, 初始网址仍
    /// 回落学校目录原值, 不产出 about:blank(对位 `decide_sg_adapter`
    /// 候选为空分支, :862-864 `else school.url.ifBlank { ... }`)。
    #[test]
    fn sg_asset_school_without_manifest_entry_keeps_school_url() {
        let school = School {
            status: STATUS_SUPPORTED.to_string(),
            url: "https://jw.example.edu.cn/".to_string(),
            ty: Some("sg_asset".to_string()),
            name: "本测试不存在的学校名称占位".to_string(),
            ..School::default()
        };
        match decide_school_select_outcome(&school) {
            SchoolSelectOutcome::Open(config) => {
                assert_eq!(config.url, school.url);
            }
            other => panic!("expected Open, got {other:?}"),
        }
    }

    /// sg_asset 协议, 候选恰一个(三峡大学/CTGU)时初始网址直接取其
    /// importUrl, 不是学校目录原网址(对位 :862-864)。
    #[test]
    fn sg_asset_single_candidate_school_opens_with_import_url() {
        let school = School {
            status: STATUS_SUPPORTED.to_string(),
            url: "https://ctgu.example.edu.cn/".to_string(),
            ty: Some("sg_asset".to_string()),
            name: "三峡大学".to_string(),
            ..School::default()
        };
        match decide_school_select_outcome(&school) {
            SchoolSelectOutcome::Open(config) => {
                assert_ne!(config.url, school.url);
                assert!(config.url.starts_with("http"));
            }
            other => panic!("expected Open, got {other:?}"),
        }
    }

    /// sg_asset 协议, 候选多于一个(东北大学: 本科/研究生两个适配器)且
    /// 未选中时初始网址为 `about:blank`, 等用户在选择框选定(对位
    /// :862-864 `sgAdapterChoice?.importUrl ?: "about:blank"`)。
    #[test]
    fn sg_asset_multiple_candidates_school_opens_about_blank() {
        let school = School {
            status: STATUS_SUPPORTED.to_string(),
            url: "https://neu.example.edu.cn/".to_string(),
            ty: Some("sg_asset".to_string()),
            name: "东北大学".to_string(),
            ..School::default()
        };
        match decide_school_select_outcome(&school) {
            SchoolSelectOutcome::Open(config) => {
                assert_eq!(config.url, "about:blank");
            }
            other => panic!("expected Open, got {other:?}"),
        }
    }

    #[test]
    fn pending_school_is_blocked_without_try_hint() {
        let school = School {
            status: STATUS_PENDING.to_string(),
            url: "https://jw.example.edu.cn/".to_string(),
            ..School::default()
        };
        assert_eq!(
            decide_school_select_outcome(&school),
            SchoolSelectOutcome::Blocked {
                message_key: "jw_catalog_pending_message",
                may_try: false,
            }
        );
    }

    #[test]
    fn unverified_importable_school_is_blocked_with_try_hint() {
        // ty = "cityu" 在 FACTORY_KEYS 内 → supports() true → canImport true,
        // status = unverified → isUnverified true → mayTry true。
        let school = School {
            status: STATUS_UNVERIFIED.to_string(),
            url: "https://jw.example.edu.cn/".to_string(),
            ty: Some("cityu".to_string()),
            ..School::default()
        };
        assert_eq!(
            decide_school_select_outcome(&school),
            SchoolSelectOutcome::Blocked {
                message_key: "jw_catalog_unverified_message",
                may_try: true,
            }
        );
    }

    #[test]
    fn unverified_school_with_unknown_type_is_blocked_without_try_hint() {
        // ty 未在 FACTORY_KEYS 内 → supports() false → canImport false,
        // 即便 isUnverified true, mayTry 仍 false (canImport 是 && 的另一半)。
        let school = School {
            status: STATUS_UNVERIFIED.to_string(),
            url: "https://jw.example.edu.cn/".to_string(),
            ty: Some("not_a_real_adapter".to_string()),
            ..School::default()
        };
        assert_eq!(
            decide_school_select_outcome(&school),
            SchoolSelectOutcome::Blocked {
                message_key: "jw_catalog_pending_message",
                may_try: false,
            }
        );
    }

    #[test]
    fn school_without_url_is_blocked() {
        let school = School::default();
        assert!(matches!(
            decide_school_select_outcome(&school),
            SchoolSelectOutcome::Blocked { may_try: false, .. }
        ));
    }

    #[test]
    fn login_shell_config_carries_declared_type_through() {
        let school = supported_school();
        let config = login_shell_config_for(&school);
        assert_eq!(config.declared_type, Some("jw_home".to_string()));
        assert_eq!(config.desktop_ua, initial_desktop_ua(&school));
    }

    /// 审查条目 14: 打开失败提示必须随 `locale` 切换外层文案, 但底层
    /// 错误详情(`wry::Error` 的 `Display`)必须原样保留、不被翻译或
    /// 丢弃——构造一个无需真实窗口的 `wry::Error::Io` 变体即可驱动,
    /// 不依赖任何平台 WebView API。
    #[test]
    fn open_failure_message_localizes_template_but_keeps_raw_error_detail() {
        let err: wry::Error = std::io::Error::other("boom-detail").into();
        let detail = err.to_string();

        let zh = open_failure_message(&err, "zh-CN");
        let en = open_failure_message(&err, "en");

        assert_ne!(zh, en, "两种语言的提示文案必须不同, 不能恒为同一份中文");
        assert!(
            zh.contains(&detail),
            "中文提示必须保留底层错误详情, 实际: {zh}"
        );
        assert!(
            en.contains(&detail),
            "英文提示同样必须保留底层错误详情, 实际: {en}"
        );
    }
}
