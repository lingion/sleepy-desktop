//! shell-3 交付 6: spike 占位退役后的宿主接线决策契约锁。
//! 纯决策 (输入窗口逻辑尺寸/会话态/底栏与材质快照/玻璃可用性/实测遮挡)
//! 本机可测; egui 渲染正确性归 CI 金像轨, 本机验证 = cargo check。

use sleepy_app::host::session::ShellHostState;
use sleepy_app::host::wiring::{decide_shell_frame, handle_esc, EscOutcome, ShellFrameDecision};
use sleepy_app::shell::layout::{split_geometry, SPLIT_MIN_WIDTH};
use sleepy_app::shell::nav::{NavForm, UiStyle};
use sleepy_app::shell::tabs::{ShellRoute, Tab, TabSessionState};

#[test]
fn wide_window_decides_split_with_locked_geometry() {
    let session = TabSessionState::new("cards");
    let decision = decide_shell_frame(1280.0, 800.0, &session, false, UiStyle::Classic, false, 0.0);
    let ShellFrameDecision::Main {
        split,
        geometry,
        nav_form,
        ..
    } = decision
    else {
        panic!("主页路由必须出 Main 决策");
    };
    assert!(split);
    assert_eq!(geometry, Some(split_geometry(1280.0, 800.0)));
    assert_eq!(nav_form, NavForm::Rail);
}

#[test]
fn narrow_window_decides_single_with_nav_branch_from_prefs() {
    let session = TabSessionState::new("cards");
    // nav_dock=false + Classic → 官方 NavigationBar 等价。
    let decision = decide_shell_frame(420.0, 800.0, &session, false, UiStyle::Classic, false, 0.0);
    let ShellFrameDecision::Main {
        split,
        geometry,
        nav_form,
        dock_bottom_inset,
        ..
    } = decision
    else {
        panic!("主页路由必须出 Main 决策");
    };
    assert!(!split);
    assert_eq!(geometry, None);
    assert_eq!(nav_form, NavForm::NavigationBar);
    assert_eq!(dock_bottom_inset.to_bits(), 76.0_f32.to_bits());
}

#[test]
fn nav_dock_pref_selects_floating_forms() {
    let session = TabSessionState::new("cards");
    let pill = decide_shell_frame(420.0, 800.0, &session, true, UiStyle::Classic, false, 0.0);
    let ShellFrameDecision::Main { nav_form, .. } = pill else {
        panic!()
    };
    assert_eq!(nav_form, NavForm::PillNavigationBar);
    let glass = decide_shell_frame(
        420.0,
        800.0,
        &session,
        true,
        UiStyle::LiquidGlass,
        true,
        0.0,
    );
    let ShellFrameDecision::Main { nav_form, .. } = glass else {
        panic!()
    };
    assert_eq!(nav_form, NavForm::GlassDock);
    // 贴底路径: nav_dock=false + LiquidGlass + 管线可用。
    let attached = decide_shell_frame(
        420.0,
        800.0,
        &session,
        false,
        UiStyle::LiquidGlass,
        true,
        0.0,
    );
    let ShellFrameDecision::Main { nav_form, .. } = attached else {
        panic!()
    };
    assert_eq!(nav_form, NavForm::GlassAttachedNavigationBar);
}

#[test]
fn glass_pipeline_failure_degrades_to_classic_form_not_black() {
    let session = TabSessionState::new("cards");
    let decision = decide_shell_frame(
        420.0,
        800.0,
        &session,
        true,
        UiStyle::LiquidGlass,
        false,
        0.0,
    );
    let ShellFrameDecision::Main { nav_form, .. } = decision else {
        panic!()
    };
    assert_eq!(nav_form, NavForm::PillNavigationBar);
}

#[test]
fn subpage_route_covers_main_shell_regardless_of_geometry() {
    let mut session = TabSessionState::new("cards");
    session.open_subpage();
    for (w, h) in [(1280.0, 800.0), (420.0, 800.0)] {
        let decision = decide_shell_frame(w, h, &session, false, UiStyle::Classic, false, 0.0);
        assert!(
            matches!(decision, ShellFrameDecision::Subpage),
            "子页全屏覆盖与窗口类别无关"
        );
    }
}

#[test]
fn measured_dock_overlay_flows_into_decision() {
    let session = TabSessionState::new("cards");
    let decision = decide_shell_frame(420.0, 800.0, &session, false, UiStyle::Classic, false, 88.5);
    let ShellFrameDecision::Main {
        dock_bottom_inset, ..
    } = decision
    else {
        panic!()
    };
    assert_eq!(dock_bottom_inset.to_bits(), 88.5_f32.to_bits());
}

#[test]
fn split_boundary_matches_locked_600dp() {
    let session = TabSessionState::new("cards");
    let below = decide_shell_frame(
        SPLIT_MIN_WIDTH - 0.1,
        400.0,
        &session,
        false,
        UiStyle::Classic,
        false,
        0.0,
    );
    let at = decide_shell_frame(
        SPLIT_MIN_WIDTH,
        400.0,
        &session,
        false,
        UiStyle::Classic,
        false,
        0.0,
    );
    assert!(matches!(
        below,
        ShellFrameDecision::Main { split: false, .. }
    ));
    assert!(matches!(at, ShellFrameDecision::Main { split: true, .. }));
}

#[test]
fn esc_on_subpage_pops_without_back_contract() {
    let mut host = ShellHostState::new("cards");
    host.session_mut().open_subpage();
    let outcome = handle_esc(&mut host, 100_000);
    assert_eq!(outcome, EscOutcome::PoppedSubpage);
    assert_eq!(host.session().route(), ShellRoute::Main);
}

#[test]
fn esc_on_non_home_tab_returns_home() {
    let mut host = ShellHostState::new("cards");
    host.session_mut().select(Tab::Mine);
    let outcome = handle_esc(&mut host, 100_000);
    assert_eq!(outcome, EscOutcome::ReturnedHome(Tab::Schedule));
}

#[test]
fn esc_double_on_home_exits_only_within_boot_clock_window() {
    let mut host = ShellHostState::new("cards");
    assert_eq!(handle_esc(&mut host, 100_000), EscOutcome::PressAgainToExit);
    assert_eq!(handle_esc(&mut host, 100_100), EscOutcome::Exit);
}
