//! desktop-1 自启契约 (auto-launch 封装, DESIGN.md:141 桌面新增能力)。
//! 平台注册表/桌面文件操作抽 AutostartBackend trait, 测试 Fake; 真实平台行为归 CI。

use sleepy_app::desktop::autostart::{sync_autostart, AutostartBackend, AutostartOutcome};
use std::cell::RefCell;

#[derive(Default)]
struct FakeBackend {
    enabled: RefCell<bool>,
    enable_calls: RefCell<usize>,
    disable_calls: RefCell<usize>,
    fail_enable: bool,
    fail_is_enabled: bool,
}

impl AutostartBackend for FakeBackend {
    fn is_enabled(&self) -> Result<bool, String> {
        if self.fail_is_enabled {
            Err("registry unreadable".into())
        } else {
            Ok(*self.enabled.borrow())
        }
    }
    fn enable(&self) -> Result<(), String> {
        *self.enable_calls.borrow_mut() += 1;
        if self.fail_enable {
            return Err("access denied".into());
        }
        *self.enabled.borrow_mut() = true;
        Ok(())
    }
    fn disable(&self) -> Result<(), String> {
        *self.disable_calls.borrow_mut() += 1;
        *self.enabled.borrow_mut() = false;
        Ok(())
    }
}

#[test]
fn enabling_when_already_enabled_is_a_noop() {
    let b = FakeBackend::default();
    *b.enabled.borrow_mut() = true;
    assert_eq!(
        AutostartOutcome::AlreadyEnabled,
        sync_autostart(&b, true).unwrap()
    );
    assert_eq!(0, *b.enable_calls.borrow());
}

#[test]
fn enabling_when_disabled_calls_enable_once() {
    let b = FakeBackend::default();
    assert_eq!(AutostartOutcome::Enabled, sync_autostart(&b, true).unwrap());
    assert_eq!(1, *b.enable_calls.borrow());
    assert!(*b.enabled.borrow());
}

#[test]
fn disabling_when_enabled_calls_disable_once() {
    let b = FakeBackend::default();
    *b.enabled.borrow_mut() = true;
    assert_eq!(
        AutostartOutcome::Disabled,
        sync_autostart(&b, false).unwrap()
    );
    assert_eq!(1, *b.disable_calls.borrow());
    assert!(!*b.enabled.borrow());
}

#[test]
fn disabling_when_already_disabled_is_a_noop() {
    let b = FakeBackend::default();
    assert_eq!(
        AutostartOutcome::AlreadyDisabled,
        sync_autostart(&b, false).unwrap()
    );
    assert_eq!(0, *b.disable_calls.borrow());
}

#[test]
fn backend_errors_surface_unchanged() {
    let b = FakeBackend {
        fail_enable: true,
        ..Default::default()
    };
    assert_eq!(Err("access denied".to_string()), sync_autostart(&b, true));
    let c = FakeBackend {
        fail_is_enabled: true,
        ..Default::default()
    };
    assert_eq!(
        Err("registry unreadable".to_string()),
        sync_autostart(&c, true)
    );
}
