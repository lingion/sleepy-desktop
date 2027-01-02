//! shell-3 交付 2: back 双击时间源契约锁。
//! 锁的不变量: 时钟源 = 开机起点单调毫秒 (对位 SystemClock.elapsedRealtime);
//! 「启动 2 秒内主页首击不退出」在开机起点时钟下成立;
//! 进程起点时钟判别用例证明该场景确实能区分两种时钟 (会误退出)。
//! back.rs 公式本身 shell-1 已锁, 本批只钉时间源, 不改公式。

use sleepy_app::host::boot_clock::{BootClock, FakeBootClock, SystemBootClock};
use sleepy_app::shell::back::{BackContract, BackOutcome, EXIT_DOUBLE_BACK_WINDOW_MS};
use sleepy_app::shell::tabs::TabSessionState;

#[test]
fn first_back_press_within_two_seconds_of_launch_does_not_exit_with_boot_clock() {
    // 开机 1 小时后启动应用, 启动后 500ms 主页首击: 不得退出。
    let clock = FakeBootClock::new(3_600_000);
    let mut session = TabSessionState::new("cards");
    let mut back = BackContract::new();
    clock.advance(500); // 应用启动后 0.5 秒
    let outcome = back.press(&mut session, clock.now_ms());
    assert_eq!(outcome, BackOutcome::PressAgainToExit);
    // 启动瞬间 (0ms) 首击同样不退出。
    let clock_at_launch = FakeBootClock::new(3_600_000);
    let mut back2 = BackContract::new();
    assert_eq!(
        back2.press(&mut session, clock_at_launch.now_ms()),
        BackOutcome::PressAgainToExit
    );
}

#[test]
fn process_origin_clock_would_wrongly_exit_discriminator() {
    // 判别用例: 同一场景若注入进程起点时钟 (启动后 500ms → now=500),
    // last_back_at_ms 初值 0 的基线缺陷使 500-0 < 2000 直接 Exit。
    // 该断言证明上面的契约测试对时钟原点敏感, 不是恒真。
    let mut session = TabSessionState::new("cards");
    let mut back = BackContract::new();
    let process_origin_ms = 500_u64;
    assert_eq!(
        back.press(&mut session, process_origin_ms),
        BackOutcome::Exit
    );
}

#[test]
fn second_press_inside_window_exits_and_boundary_is_strict() {
    let clock = FakeBootClock::new(3_600_000);
    let mut session = TabSessionState::new("cards");
    let mut back = BackContract::new();
    assert_eq!(
        back.press(&mut session, clock.now_ms()),
        BackOutcome::PressAgainToExit
    );
    clock.advance(EXIT_DOUBLE_BACK_WINDOW_MS - 1);
    assert_eq!(back.press(&mut session, clock.now_ms()), BackOutcome::Exit);

    // 恰好 2000ms: 严格小于, 不退出重新记时。
    let clock2 = FakeBootClock::new(3_600_000);
    let mut back2 = BackContract::new();
    assert_eq!(
        back2.press(&mut session, clock2.now_ms()),
        BackOutcome::PressAgainToExit
    );
    clock2.advance(EXIT_DOUBLE_BACK_WINDOW_MS);
    assert_eq!(
        back2.press(&mut session, clock2.now_ms()),
        BackOutcome::PressAgainToExit
    );
}

#[test]
fn system_boot_clock_is_monotonic_nondecreasing() {
    // 真实平台时钟 (macOS mach_continuous_time / Linux CLOCK_BOOTTIME /
    // Windows GetTickCount64)。纯系统调用, 不触 GUI/GPU。
    let clock = SystemBootClock;
    let a = clock.now_ms();
    let b = clock.now_ms();
    assert!(b >= a, "开机起点时钟必须单调不减: {a} -> {b}");
}

#[test]
fn system_boot_clock_origin_is_boot_not_process_start() {
    // 真实宿主机开机早已超过双击窗口; 若实现误用进程起点时钟,
    // 进程刚起 now < 2000 此断言必红。CI 冷启动 runner 开机到跑测试
    // 也远超 2 秒, 判别在 CI 同样成立。
    let now = SystemBootClock.now_ms();
    assert!(
        now > EXIT_DOUBLE_BACK_WINDOW_MS,
        "开机起点毫秒应远超 2000 (实测 {now}); 进程起点时钟会落窗口内"
    );
    // 与真实 back 状态机集成: 进程启动后立即首击不退出。
    let mut session = TabSessionState::new("cards");
    let mut back = BackContract::new();
    assert_eq!(back.press(&mut session, now), BackOutcome::PressAgainToExit);
}

#[test]
fn fake_boot_clock_advances_only_by_injection() {
    let clock = FakeBootClock::new(10_000);
    assert_eq!(clock.now_ms(), 10_000);
    clock.advance(250);
    assert_eq!(clock.now_ms(), 10_250);
    clock.set(999);
    assert_eq!(clock.now_ms(), 999);
}
