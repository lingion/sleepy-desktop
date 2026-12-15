//! desktop-1 托盘菜单模型契约 (桌面新增能力, DESIGN.md:141:
//! 托盘三动作 = 显示主窗/今日速览/退出)。纯逻辑, tray-icon 接线归平台壳。

use sleepy_app::desktop::tray::{menu_items, TrayAction, TrayMenuItem, TrayOutcome, TrayState};

#[test]
fn menu_order_is_always_show_main_today_overview_quit() {
    let items = menu_items();
    assert_eq!(
        vec![
            TrayAction::ShowMainWindow,
            TrayAction::TodayOverview,
            TrayAction::Quit
        ],
        items.iter().map(|i| i.action).collect::<Vec<_>>()
    );
}

#[test]
fn menu_labels_are_the_design_chinese_wording() {
    let items: Vec<TrayMenuItem> = menu_items().to_vec();
    assert_eq!(
        vec!["显示主窗", "今日速览", "退出"],
        items.iter().map(|i| i.label).collect::<Vec<_>>()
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
fn today_overview_requests_overview_and_keeps_running() {
    let mut state = TrayState::new();
    let outcome = state.activate(TrayAction::TodayOverview);
    assert_eq!(TrayOutcome::OpenTodayOverview, outcome);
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
fn closing_main_window_hides_to_tray_instead_of_quitting() {
    // 桌面托盘语义: 关窗 = 隐藏驻留 (只有托盘退出才结束进程)。
    let mut state = TrayState::new();
    let outcome = state.main_window_close_requested();
    assert_eq!(TrayOutcome::HideToTray, outcome);
    assert!(!state.main_window_visible());
    assert!(!state.quit_requested());
}
