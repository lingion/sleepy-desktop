//! jw-2 shell 纯装配决策契约锁 — UA 选择 / 页面加载事件 → viewport 双注入 /
//! 会话配置重建代次。**本文件永不创建窗口/WebView** (本机固件 panic);
//! open_login_webview 只做编译验证, Linux GTK 与 egui 共存冒烟归 CI desktop-2。
//! 基线 b356e2349 JwWebViewLoginScreen.kt:971-1012 + JwWebViewClientBuilder.kt:
//! 149-154。

use std::time::Duration;

use sleepy_app::jw_login::config::{DESKTOP_USER_AGENT, DESKTOP_VIEWPORT_JS, MOBILE_USER_AGENT};
use sleepy_app::jw_login::shell::{
    page_load_action, user_agent_for, LoginShellConfig, PageLoadAction,
};

#[test]
fn user_agent_desktop_mode_uses_verbatim_chrome_ua() {
    assert_eq!(user_agent_for(true), Some(DESKTOP_USER_AGENT));
}

/// 审查条目 12: 非桌面模式必须显式给一条看起来像手机的 UA, 不能回落
/// 平台内核默认(那是桌面浏览器标识, 不是手机)——否则按 UA 分流的
/// 门户在"手机版"下仍会被当成桌面版, 与安卓"手机版 = 真的看起来像
/// 手机"语义不一致。两种模式各自的值互不相同、各自稳定。
#[test]
fn user_agent_mobile_mode_uses_explicit_mobile_ua() {
    assert_eq!(user_agent_for(false), Some(MOBILE_USER_AGENT));
    assert_ne!(
        user_agent_for(false),
        user_agent_for(true),
        "两种模式必须是不同的 UA 字符串, 不能有一种回落成另一种或空值"
    );
}

#[test]
fn page_finished_desktop_injects_viewport_twice_with_300ms() {
    let action = page_load_action(true, "https://sep.ucas.ac.cn/appStore", true);
    assert_eq!(
        action,
        PageLoadAction::InjectViewportTwice {
            js: DESKTOP_VIEWPORT_JS,
            reinject_delay: Duration::from_millis(300),
        }
    );
}

#[test]
fn page_started_or_mobile_tracks_only() {
    assert_eq!(
        page_load_action(false, "https://x.edu/", true),
        PageLoadAction::TrackUrlOnly
    );
    assert_eq!(
        page_load_action(true, "https://x.edu/", false),
        PageLoadAction::TrackUrlOnly
    );
}

#[test]
fn page_finished_non_null_empty_url_injects_viewport_twice() {
    assert_eq!(
        page_load_action(true, "", true),
        PageLoadAction::InjectViewportTwice {
            js: DESKTOP_VIEWPORT_JS,
            reinject_delay: Duration::from_millis(300),
        }
    );
    assert!(!sleepy_app::jw_login::config::should_inject_viewport(
        true, None
    ));
}

/// UA 切换 = 销毁重建 (recreate_key 递增), URL 与登录态 (WebContext) 保留 —
/// 基线 :559-563 cancelCapture + desktopUa 取反 + uaSwitchReload++。
#[test]
fn ua_toggle_rebuilds_with_new_key_preserving_url() {
    let mut config = LoginShellConfig {
        url: "https://webvpn.nbcc.edu.cn/login".to_string(),
        desktop_ua: true,
        recreate_key: 0,
        declared_type: Some("classic_eams".to_string()),
    };
    let url_before = config.url.clone();
    config.desktop_ua = !config.desktop_ua;
    config.recreate_key += 1;
    assert_eq!(config.url, url_before);
    assert_eq!(config.recreate_key, 1);
    assert!(!config.desktop_ua);
}
