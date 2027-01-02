//! shell-3 交付 7②: AlarmPort 真实定时器契约锁。
//! 决策核心 AlarmRegistry 与 FakeAlarmPort 契约一致 (同码 set 原地覆盖/
//! cancel 撤账/单次触发消费); 线程定时器只做 sleep-until 单发不轮询。

use sleepy_app::desktop::platform::alarm::{AlarmRegistry, TimerAlarmPort, WakeDecision};
use sleepy_app::desktop::reminder::{AlarmExtras, AlarmPort};

fn extras(name: &str, epoch: i64) -> AlarmExtras {
    AlarmExtras {
        course_name: name.to_string(),
        notify_epoch: epoch,
        ..Default::default()
    }
}

#[test]
fn same_code_set_overwrites_in_place_single_slot() {
    let mut reg = AlarmRegistry::new();
    let g1 = reg.set_exact(107, 1_000, &extras("旧", 1_000));
    let g2 = reg.set_exact(107, 2_000, &extras("新", 2_000));
    assert_ne!(g1, g2, "覆盖换代, 旧定时器醒来必须失效");
    assert_eq!(reg.len(), 1, "同码只占一槽");
    // 旧代到点不触发。
    assert!(reg.take_due(107, g1, 1_500).is_none());
    // 新代未到点不触发。
    assert!(reg.take_due(107, g2, 1_500).is_none());
    // 新代到点触发并消费 (setExact 单次语义)。
    let fired = reg.take_due(107, g2, 2_000).expect("到点必须触发");
    assert_eq!(fired.course_name, "新");
    assert!(reg.take_due(107, g2, 3_000).is_none(), "单次触发后槽空");
    assert!(reg.is_empty());
}

#[test]
fn cancel_removes_slot_and_stale_generation_never_fires() {
    let mut reg = AlarmRegistry::new();
    let g = reg.set_exact(107, 1_000, &extras("课", 1_000));
    assert!(reg.cancel(107));
    assert!(!reg.cancel(107), "重复 cancel 幂等");
    assert!(reg.take_due(107, g, 5_000).is_none());
}

#[test]
fn distinct_codes_are_independent_slots() {
    let mut reg = AlarmRegistry::new();
    let a = reg.set_exact(101, 1_000, &extras("A", 1_000));
    let b = reg.set_exact(102, 1_000, &extras("B", 1_000));
    assert_eq!(reg.len(), 2);
    assert!(reg.take_due(101, a, 1_000).is_some());
    assert!(reg.take_due(102, b, 1_000).is_some());
}

#[test]
fn timer_port_fires_once_at_deadline_via_real_thread() {
    // 真实定时器冒烟 (纯内存线程, 无 GUI): 30ms 后单发, 回调送达 extras。
    let (tx, rx) = std::sync::mpsc::channel();
    let mut port = TimerAlarmPort::new(move |rc, extras| {
        let _ = tx.send((rc, extras));
    });
    let now = chrono::Local::now().timestamp_millis();
    port.set_exact(107, now + 30, &extras("线程课", now + 30));
    let (rc, fired) = rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("定时器必须触发");
    assert_eq!(rc, 107);
    assert_eq!(fired.course_name, "线程课");
}

#[test]
fn timer_port_cancel_before_deadline_prevents_fire() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut port = TimerAlarmPort::new(move |rc, extras| {
        let _ = tx.send((rc, extras));
    });
    let now = chrono::Local::now().timestamp_millis();
    port.set_exact(107, now + 60, &extras("被撤", now + 60));
    port.cancel(107);
    // 等过触发点: 撤账后不得送达 (recv_timeout 到期 = 无消息, 即预期)。
    assert!(rx
        .recv_timeout(std::time::Duration::from_millis(200))
        .is_err());
}

#[test]
fn timer_port_overwrite_fires_only_latest_generation() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut port = TimerAlarmPort::new(move |rc, extras| {
        let _ = tx.send((rc, extras));
    });
    let now = chrono::Local::now().timestamp_millis();
    port.set_exact(107, now + 40, &extras("旧代", now + 40));
    port.set_exact(107, now + 80, &extras("新代", now + 80));
    let (_, first) = rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("新代必须触发");
    assert_eq!(first.course_name, "新代", "旧代到点必须静默");
    assert!(
        rx.recv_timeout(std::time::Duration::from_millis(150))
            .is_err(),
        "只发一次"
    );
}

// ==================== 修复轮 1 F1: 墙钟回拨/休眠跳变契约 ====================

#[test]
fn wake_decision_fires_at_deadline_and_sleeps_before() {
    let slot = Some((7_u64, 2_000_i64));
    assert_eq!(
        sleepy_app::desktop::platform::alarm::wake_decision(1_500, slot, 7),
        WakeDecision::Sleep(500)
    );
    assert_eq!(
        sleepy_app::desktop::platform::alarm::wake_decision(2_000, slot, 7),
        WakeDecision::Fire
    );
    assert_eq!(
        sleepy_app::desktop::platform::alarm::wake_decision(9_000, slot, 7),
        WakeDecision::Fire,
        "休眠后跳变晚醒仍必须触发"
    );
}

#[test]
fn wake_decision_exits_only_on_cancel_or_generation_change() {
    assert_eq!(
        sleepy_app::desktop::platform::alarm::wake_decision(1_000, None, 7),
        WakeDecision::Exit,
        "撤账退出"
    );
    assert_eq!(
        sleepy_app::desktop::platform::alarm::wake_decision(1_000, Some((8, 2_000)), 7),
        WakeDecision::Exit,
        "覆盖换代旧线程退出"
    );
}

#[test]
fn wall_clock_rollback_keeps_alarm_alive_and_reschedules() {
    // 假时钟模拟: 到点判定 Fire 后墙钟回拨 (take_due 落空),
    // 槽必须仍在账上, 决策重排 Sleep, 回拨恢复后照常触发 — 闹钟不丢。
    let mut reg = AlarmRegistry::new();
    let g = reg.set_exact(107, 2_000, &extras("回拨课", 2_000));
    // 第一次醒来: 墙钟 2000 判 Fire。
    assert_eq!(
        sleepy_app::desktop::platform::alarm::wake_decision(2_000, reg.peek(107), g),
        WakeDecision::Fire
    );
    // take_due 瞬间墙钟已回拨到 1500: 落空。
    assert!(reg.take_due(107, g, 1_500).is_none());
    assert_eq!(reg.len(), 1, "落空不得丢槽");
    // 循环存活: 重判得 Sleep(500) 重排, 不是 Exit。
    assert_eq!(
        sleepy_app::desktop::platform::alarm::wake_decision(1_500, reg.peek(107), g),
        WakeDecision::Sleep(500)
    );
    // 墙钟恢复到 2000: 触发成功。
    let fired = reg.take_due(107, g, 2_000).expect("回拨恢复后必须触发");
    assert_eq!(fired.course_name, "回拨课");
}

#[test]
fn hibernation_jump_fires_late_but_never_drops() {
    // 假时钟模拟休眠: 线程按 500ms 睡, 醒来墙钟已跳到 60_000 (休眠 58s)。
    let mut reg = AlarmRegistry::new();
    let g = reg.set_exact(107, 2_000, &extras("休眠课", 2_000));
    assert_eq!(
        sleepy_app::desktop::platform::alarm::wake_decision(1_500, reg.peek(107), g),
        WakeDecision::Sleep(500)
    );
    let woke_at = 60_000_i64;
    assert_eq!(
        sleepy_app::desktop::platform::alarm::wake_decision(woke_at, reg.peek(107), g),
        WakeDecision::Fire
    );
    let fired = reg.take_due(107, g, woke_at).expect("晚醒必须补触发");
    assert_eq!(fired.course_name, "休眠课");
}

#[test]
fn repeated_rollback_never_exits_scheduler_loop() {
    // 连续三次回拨: 每次落空后决策都是 Sleep 重排, 循环永不因落空退出。
    let mut reg = AlarmRegistry::new();
    let g = reg.set_exact(107, 5_000, &extras("反复回拨", 5_000));
    for now_after_rollback in [4_000_i64, 3_000, 4_500] {
        assert!(reg.take_due(107, g, now_after_rollback).is_none());
        assert_eq!(
            sleepy_app::desktop::platform::alarm::wake_decision(
                now_after_rollback,
                reg.peek(107),
                g
            ),
            WakeDecision::Sleep((5_000 - now_after_rollback) as u64)
        );
    }
    assert!(reg.take_due(107, g, 5_000).is_some());
}
