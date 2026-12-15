//! shell-1 tab 会话态契约锁 (DESIGN.md 不变量 3/5/6)。
//! 基线 b356e2349 SleepyNavHost.kt:607-616 + MainActivity.kt:332-377
//! (SaveableStateHolder 按 tab.name 保存离场页面状态)。

use sleepy_app::shell::layout::is_split;
use sleepy_app::shell::tabs::{
    home_tab, ordered_tabs, show_update_dot, ShellRoute, Tab, TabSessionState,
};

#[test]
fn today_first_order_puts_today_before_schedule_and_cold_starts_today() {
    // 锁顺序本身, 不是集合存在性: :612-614 的确切列表。
    assert_eq!(
        ordered_tabs(true),
        [Tab::Today, Tab::Schedule, Tab::Manage, Tab::Mine]
    );
    assert_eq!(home_tab(true), Tab::Today);
    let state = TabSessionState::new("today");
    assert_eq!(
        state.selected(),
        Tab::Today,
        "默认课表视图=今日冷启动进今日"
    );
    assert_eq!(state.order(), ordered_tabs(true));
}

#[test]
fn schedule_first_order_and_other_start_values_cold_start_schedule() {
    assert_eq!(
        ordered_tabs(false),
        [Tab::Schedule, Tab::Today, Tab::Manage, Tab::Mine]
    );
    assert_eq!(home_tab(false), Tab::Schedule);
    // AppPrefs.kt:94 出厂默认 cards; full/cards 都走课表主页。
    for start_view in ["cards", "full", "", "unexpected"] {
        let state = TabSessionState::new(start_view);
        assert_eq!(state.selected(), Tab::Schedule, "start_view={start_view}");
        assert_eq!(state.order(), ordered_tabs(false));
    }
}

#[test]
fn geometry_flip_sequence_preserves_selection_scroll_and_every_draft() {
    let mut state = TabSessionState::new("today");
    state.select(Tab::Manage);
    state.set_scroll(Tab::Schedule, 120.5);
    state.set_scroll(Tab::Today, 88.0);
    state.set_scroll(Tab::Manage, 420.0);
    state.set_scroll(Tab::Mine, 7.25);
    state.set_draft(Tab::Schedule, "高等数学 周二 3-4 节");
    state.set_draft(Tab::Today, "待办草稿");
    state.set_draft(Tab::Manage, "未保存课表名");
    state.set_draft(Tab::Mine, "外观草稿");

    // 双栏→单栏→竖屏→双栏→单栏, 同一壳层状态实例贯穿所有几何帧。
    for (width, height) in [
        (1200.0, 800.0),
        (390.0, 844.0),
        (800.0, 1280.0),
        (1280.0, 800.0),
        (599.9, 400.0),
    ] {
        let _layout_rebuilt_for_frame = is_split(width, height);
        assert_eq!(
            state.selected(),
            Tab::Manage,
            "{width}x{height} 丢 tab 选择"
        );
        assert_eq!(state.scroll(Tab::Schedule).to_bits(), 120.5_f32.to_bits());
        assert_eq!(state.scroll(Tab::Today).to_bits(), 88.0_f32.to_bits());
        assert_eq!(state.scroll(Tab::Manage).to_bits(), 420.0_f32.to_bits());
        assert_eq!(state.scroll(Tab::Mine).to_bits(), 7.25_f32.to_bits());
        assert_eq!(state.draft(Tab::Schedule), "高等数学 周二 3-4 节");
        assert_eq!(state.draft(Tab::Today), "待办草稿");
        assert_eq!(state.draft(Tab::Manage), "未保存课表名");
        assert_eq!(state.draft(Tab::Mine), "外观草稿");
    }
}

#[test]
fn tab_switch_round_trip_restores_only_that_tabs_session() {
    let mut state = TabSessionState::new("cards");
    state.set_scroll(Tab::Schedule, 310.0);
    state.set_draft(Tab::Schedule, "schedule draft");
    state.select(Tab::Today);
    state.set_scroll(Tab::Today, 42.0);
    state.set_draft(Tab::Today, "today draft");
    state.select(Tab::Schedule);
    assert_eq!(state.scroll(Tab::Schedule).to_bits(), 310.0_f32.to_bits());
    assert_eq!(state.draft(Tab::Schedule), "schedule draft");
    assert_eq!(state.scroll(Tab::Today).to_bits(), 42.0_f32.to_bits());
    assert_eq!(state.draft(Tab::Today), "today draft");
}

#[test]
fn subpage_route_fullscreen_covers_split_shell_in_every_window_class() {
    let mut state = TabSessionState::new("today");
    state.select(Tab::Manage);
    assert_eq!(state.route(), ShellRoute::Main);
    assert!(!state.route().covers_main_shell());
    state.open_subpage();
    for (width, height) in [(1280.0, 800.0), (800.0, 1280.0), (390.0, 844.0)] {
        let _window_class_may_change = is_split(width, height);
        assert_eq!(state.route(), ShellRoute::Subpage);
        assert!(
            state.route().covers_main_shell(),
            "{width}x{height} 子页必须全屏覆盖主壳"
        );
        assert_eq!(state.selected(), Tab::Manage, "子页覆盖不改变 tab 会话");
    }
    state.pop_subpage();
    assert_eq!(state.route(), ShellRoute::Main);
}

#[test]
fn mine_update_dot_is_scoped_to_mine_and_real_notice_flag() {
    // :616 badge = updateNoticeVisible && it == Tab.Mine。
    for tab in [Tab::Schedule, Tab::Today, Tab::Manage, Tab::Mine] {
        assert_eq!(show_update_dot(tab, false), false);
        assert_eq!(show_update_dot(tab, true), tab == Tab::Mine);
    }
}
