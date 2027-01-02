//! desktop-1 托盘菜单模型契约 (桌面新增能力, DESIGN.md:141:
//! 托盘动作 = 显示/隐藏主窗/今日速览/退出)。纯逻辑, tray-icon 接线归平台壳。

use std::ffi::OsStr;
use std::path::Path;

use sleepy_app::desktop::platform::autostart::autostart_app_path;
use sleepy_app::desktop::tray::{menu_items, TrayAction, TrayMenuItem, TrayOutcome, TrayState};
use sleepy_app::desktop::tray_labels::tray_label;

const LANGUAGES: [&str; 5] = ["zh-CN", "zh-TW", "en", "ja", "es"];
const LABEL_KEYS: [&str; 3] = ["tray_toggle_window", "tray_today", "tray_quit"];

#[test]
fn menu_order_is_always_toggle_main_today_overview_quit() {
    let items = menu_items();
    assert_eq!(
        vec![
            TrayAction::ToggleMainWindow,
            TrayAction::TodayOverview,
            TrayAction::Quit
        ],
        items.iter().map(|i| i.action).collect::<Vec<_>>()
    );
}

#[test]
fn menu_label_keys_are_the_three_tray_keys() {
    let items: Vec<TrayMenuItem> = menu_items().to_vec();
    assert_eq!(
        vec!["tray_toggle_window", "tray_today", "tray_quit"],
        items.iter().map(|i| i.label_key).collect::<Vec<_>>()
    );
}

#[test]
fn show_main_window_unhides_and_focuses_without_quitting() {
    let mut state = TrayState::new();
    state.set_main_window_visible(false);
    let outcome = state.activate(TrayAction::ShowMainWindow);
    assert_eq!(TrayOutcome::ShowAndFocusMainWindow, outcome);
    assert!(state.main_window_visible());
}

#[test]
fn toggle_hides_when_visible_then_shows_and_focuses_again() {
    let mut state = TrayState::new();
    assert_eq!(
        TrayOutcome::HideMainWindow,
        state.activate(TrayAction::ToggleMainWindow)
    );
    assert!(!state.main_window_visible());
    assert_eq!(
        TrayOutcome::ShowAndFocusMainWindow,
        state.activate(TrayAction::ToggleMainWindow)
    );
    assert!(state.main_window_visible());
    assert!(!state.quit_requested());
}

#[test]
fn today_overview_shows_window_and_requests_overview_without_quitting() {
    let mut state = TrayState::new();
    state.set_main_window_visible(false);
    let outcome = state.activate(TrayAction::TodayOverview);
    assert_eq!(TrayOutcome::OpenTodayOverview, outcome);
    assert!(state.main_window_visible());
    assert!(!state.quit_requested());
}

#[test]
fn quit_marks_quit_requested_exactly_once() {
    let mut state = TrayState::new();
    assert_eq!(TrayOutcome::Quit, state.activate(TrayAction::Quit));
    assert!(state.quit_requested());
    // 再点退出幂等, 不翻转状态
    assert_eq!(TrayOutcome::Quit, state.activate(TrayAction::Quit));
    assert!(state.quit_requested());
}

#[test]
fn closing_main_window_hides_to_tray_when_kept_in_tray() {
    // 桌面托盘语义: 关窗 = 隐藏驻留 (只有托盘退出才结束进程)。
    let mut state = TrayState::new();
    let outcome = state.main_window_close_requested(true);
    assert_eq!(TrayOutcome::HideToTray, outcome);
    assert!(!state.main_window_visible());
    assert!(!state.quit_requested());
}

#[test]
fn closing_main_window_quits_when_not_kept_in_tray_and_stays_visible() {
    let mut state = TrayState::new();
    assert_eq!(TrayOutcome::Quit, state.main_window_close_requested(false));
    assert!(state.main_window_visible());
}

#[test]
fn quit_from_tray_then_close_quits_even_when_kept_in_tray() {
    let mut state = TrayState::new();
    assert_eq!(TrayOutcome::Quit, state.activate(TrayAction::Quit));
    assert_eq!(TrayOutcome::Quit, state.main_window_close_requested(true));
    assert!(state.quit_requested());
}

#[test]
fn tray_labels_are_non_empty_for_all_five_languages() {
    for lang in LANGUAGES {
        for key in LABEL_KEYS {
            assert!(!tray_label(lang, key).is_empty(), "{lang} {key} 为空");
        }
    }
}

#[test]
fn tray_labels_match_the_agreed_wording() {
    assert_eq!("退出", tray_label("zh-CN", "tray_quit"));
    assert_eq!("結束", tray_label("zh-TW", "tray_quit"));
    assert_eq!("Quit", tray_label("en", "tray_quit"));
    assert_eq!("終了", tray_label("ja", "tray_quit"));
    assert_eq!("Salir", tray_label("es", "tray_quit"));
}

#[test]
fn unknown_language_falls_back_to_chinese_and_unknown_key_is_empty() {
    for key in LABEL_KEYS {
        assert_eq!(tray_label("xx", key), tray_label("zh-CN", key));
    }
    assert_eq!("", tray_label("zh-CN", "no_such_key"));
}

#[test]
fn autostart_path_prefers_appimage_and_falls_back_to_current_exe() {
    let exe = Path::new("/usr/bin/sleepy");
    assert_eq!(
        "/home/u/Sleepy.AppImage",
        autostart_app_path(Some(OsStr::new("/home/u/Sleepy.AppImage")), exe)
    );
    assert_eq!("/usr/bin/sleepy", autostart_app_path(None, exe));
    assert_eq!(
        "/usr/bin/sleepy",
        autostart_app_path(Some(OsStr::new("")), exe)
    );
}
