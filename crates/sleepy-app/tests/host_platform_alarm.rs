//! shell-3 交付 7②: AlarmPort 真实定时器契约锁。
//! 决策核心 AlarmRegistry 与 FakeAlarmPort 契约一致 (同码 set 原地覆盖/
//! cancel 撤账/单次触发消费); 线程定时器只做 sleep-until 单发不轮询。

use sleepy_app::desktop::platform::alarm::{AlarmRegistry, TimerAlarmPort};
use sleepy_app::desktop::reminder::{AlarmExtras, AlarmPort};

fn extras(name: &str, epoch: i64) -> AlarmExtras {
    AlarmExtras { course_name: name.to_string(), notify_epoch: epoch, ..Default::default() }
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
    let (rc, fired) = rx.recv_timeout(std::time::Duration::from_secs(2)).expect("定时器必须触发");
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
    assert!(rx.recv_timeout(std::time::Duration::from_millis(200)).is_err());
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
    let (_, first) = rx.recv_timeout(std::time::Duration::from_secs(2)).expect("新代必须触发");
    assert_eq!(first.course_name, "新代", "旧代到点必须静默");
    assert!(rx.recv_timeout(std::time::Duration::from_millis(150)).is_err(), "只发一次");
}
