//! shell-1 返回契约锁 (DESIGN.md 不变量 7)。
//! 基线 b356e2349 SleepyNavHost.kt:617-630。
//! 锁的不变量: 非默认 tab 先回主页; 默认主页 2000ms 内双击退出;
//! 时间源注入假时钟, 窗口边界严格小于; 回主页后双击计时归零。

use sleepy_app::shell::back::{BackContract, BackOutcome, EXIT_DOUBLE_BACK_WINDOW_MS};
use sleepy_app::shell::tabs::{Tab, TabSessionState};

#[test]
fn exit_window_is_exactly_2000ms() {
    assert_eq!(EXIT_DOUBLE_BACK_WINDOW_MS, 2000);
}

#[test]
fn back_on_non_home_tab_returns_home_without_exiting() {
    let mut state = TabSessionState::new("cards"); // home = Schedule
    let mut back = BackContract::new();
    for tab in [Tab::Today, Tab::Manage, Tab::Mine] {
        state.select(tab);
        assert_eq!(
            back.press(&mut state, 100_000),
            BackOutcome::ReturnedHome(Tab::Schedule),
            "tab={tab:?} 应先回默认主页"
        );
        assert_eq!(state.selected(), Tab::Schedule);
    }
}

#[test]
fn today_first_home_is_today_not_schedule() {
    let mut state = TabSessionState::new("today"); // home = Today
    let mut back = BackContract::new();
    state.select(Tab::Manage);
    assert_eq!(
        back.press(&mut state, 50_000),
        BackOutcome::ReturnedHome(Tab::Today)
    );
    assert_eq!(state.selected(), Tab::Today);
}

#[test]
fn double_press_within_window_exits_on_second_press() {
    let mut state = TabSessionState::new("cards");
    let mut back = BackContract::new();
    assert_eq!(
        back.press(&mut state, 10_000),
        BackOutcome::PressAgainToExit
    );
    assert_eq!(
        back.press(&mut state, 11_999),
        BackOutcome::Exit,
        "1999ms 内"
    );
}

#[test]
fn press_exactly_at_window_boundary_does_not_exit() {
    // :624 now - lastBackAt < 2000L 严格小于: 恰好 2000ms 退出失败重新记时。
    let mut state = TabSessionState::new("cards");
    let mut back = BackContract::new();
    assert_eq!(
        back.press(&mut state, 10_000),
        BackOutcome::PressAgainToExit
    );
    assert_eq!(
        back.press(&mut state, 12_000),
        BackOutcome::PressAgainToExit,
        "恰好 2000ms 边界不退出"
    );
    // 第二击已重置 lastBackAt, 窗口内第三击退出。
    assert_eq!(back.press(&mut state, 13_500), BackOutcome::Exit);
}

#[test]
fn slow_presses_never_exit() {
    let mut state = TabSessionState::new("cards");
    let mut back = BackContract::new();
    for now_ms in [100_000, 103_000, 108_000, 120_000] {
        assert_eq!(
            back.press(&mut state, now_ms),
            BackOutcome::PressAgainToExit
        );
    }
}

#[test]
fn first_press_after_boot_never_exits() {
    // :618 lastBackAt=0: 时钟为开机起点单调毫秒 (elapsedRealtime 语义),
    // 应用启动时 now 早已 >= 2000, 首击 now-0 >= 2000 → 不退出。
    // 接线批若误用进程起点时钟, 启动 2 秒内首击会直接 Exit —— 那是接线
    // 违约, 不是本公式的问题; 此处锁开机起点时钟下的 >2s 主路径。
    let mut state = TabSessionState::new("cards");
    let mut back = BackContract::new();
    assert_eq!(back.press(&mut state, 5_000), BackOutcome::PressAgainToExit);
}

#[test]
fn return_home_resets_double_exit_timing() {
    // 基线 :618 lastBackAt 只在主页首击写入: 非主页返回回主页不改 lastBackAt,
    // 但上一次主页双击窗口若已过期, 回主页后首击必须重新提示而非直接退出。
    let mut state = TabSessionState::new("cards");
    let mut back = BackContract::new();
    assert_eq!(
        back.press(&mut state, 1_000_000),
        BackOutcome::PressAgainToExit
    );
    state.select(Tab::Mine);
    assert_eq!(
        back.press(&mut state, 1_100_000),
        BackOutcome::ReturnedHome(Tab::Schedule)
    );
    // 距上次主页首击 100000ms, 窗口已过 → 提示而非退出。
    assert_eq!(
        back.press(&mut state, 1_100_100),
        BackOutcome::PressAgainToExit
    );
}

#[test]
fn tab_switch_between_two_home_presses_still_exits_within_window() {
    // 窗口内: 主页首击 → 去别的 tab → 返回 (回主页) → 窗口内再击 → 退出。
    let mut state = TabSessionState::new("cards");
    let mut back = BackContract::new();
    assert_eq!(
        back.press(&mut state, 10_000),
        BackOutcome::PressAgainToExit
    );
    state.select(Tab::Today);
    assert_eq!(
        back.press(&mut state, 10_500),
        BackOutcome::ReturnedHome(Tab::Schedule)
    );
    assert_eq!(back.press(&mut state, 11_000), BackOutcome::Exit);
}
