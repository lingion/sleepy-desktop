//! desktop-1 单实例契约 (本地 socket/文件锁, DESIGN.md:141 桌面新增能力)。
//! 平台锁/Ipc 抽 InstanceBackend trait, 测试内存替身; 语义:
//! 首实例 → Primary(持锁); 二次启动 → Secondary 通知首实例唤起主窗后退出。

use sleepy_app::desktop::single_instance::{
    launch_instance, InstanceBackend, InstanceLaunch, SecondaryAction,
};
use std::cell::RefCell;

struct FakeBackend {
    acquired: RefCell<bool>,
    notified: RefCell<u32>,
    lock_available: bool,
    notify_ok: bool,
}

impl FakeBackend {
    fn new() -> Self {
        Self {
            acquired: RefCell::new(false),
            notified: RefCell::new(0),
            lock_available: true,
            notify_ok: true,
        }
    }
}

impl InstanceBackend for FakeBackend {
    fn try_acquire(&self) -> Result<(), String> {
        if *self.acquired.borrow() || !self.lock_available {
            Err("already locked".into())
        } else {
            *self.acquired.borrow_mut() = true;
            Ok(())
        }
    }
    fn notify_primary(&self) -> Result<(), String> {
        *self.notified.borrow_mut() += 1;
        if self.notify_ok {
            Ok(())
        } else {
            Err("primary socket unreachable".into())
        }
    }
    fn release(&self) {
        *self.acquired.borrow_mut() = false;
    }
}

#[test]
fn first_launch_becomes_primary_and_holds_the_lock() {
    let b = FakeBackend::new();
    let launch = launch_instance(&b).unwrap();
    assert_eq!(InstanceLaunch::Primary, launch);
    assert!(*b.acquired.borrow());
    assert_eq!(0, *b.notified.borrow());
}

#[test]
fn second_launch_notifies_primary_then_requests_show_main_and_exit() {
    let b = FakeBackend::new();
    let _first = launch_instance(&b).unwrap();
    let launch = launch_instance(&b).unwrap();
    assert_eq!(InstanceLaunch::Secondary, launch);
    assert_eq!(
        SecondaryAction::ShowMainWindowThenExit,
        launch.secondary_action().unwrap()
    );
    assert_eq!(1, *b.notified.borrow());
}

#[test]
fn primary_release_reenables_a_new_primary() {
    let b = FakeBackend::new();
    let first = launch_instance(&b).unwrap();
    first.release(&b);
    let again = launch_instance(&b).unwrap();
    assert_eq!(InstanceLaunch::Primary, again);
}

#[test]
fn secondary_notification_failure_stays_secondary_but_reports_the_error() {
    let b = FakeBackend {
        notify_ok: false,
        ..FakeBackend::new()
    };
    let _first = launch_instance(&b).unwrap();
    let err = launch_instance(&b).unwrap_err();
    assert!(err.contains("primary socket unreachable"), "error = {err}");
    assert_eq!(1, *b.notified.borrow());
}
