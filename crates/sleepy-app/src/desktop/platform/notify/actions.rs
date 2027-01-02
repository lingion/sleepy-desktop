//! Daily notification actions, with bounded, cancellable Linux observation.

use chrono::NaiveDate;
use std::sync::{Mutex, OnceLock};

use crate::screens::today::model::agenda_route_identity;

/// The date stays absolute even if the user opens a tomorrow preview later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgendaNotificationAction {
    pub date: NaiveDate,
    pub expires_at_epoch_ms: i64,
}

impl AgendaNotificationAction {
    pub fn key(self) -> String {
        agenda_route_identity(self.date)
    }

    /// None is the native Windows body click; XDG uses the default action key.
    pub fn date_for_action(self, key: Option<&str>, now_epoch_ms: i64) -> Option<NaiveDate> {
        if now_epoch_ms >= self.expires_at_epoch_ms {
            return None;
        }
        match key {
            None | Some("default") => Some(self.date),
            Some(key) if key == self.key() => Some(self.date),
            _ => None,
        }
    }
}

#[derive(Default)]
struct ClickInbox {
    // Coalesce rapid clicks to the latest one instead of growing an unbounded queue.
    pending: Option<AgendaNotificationAction>,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    repaint: Option<egui::Context>,
}

impl ClickInbox {
    fn take_action(&mut self, now_epoch_ms: i64) -> Option<AgendaNotificationAction> {
        let action = self.pending.take()?;
        action.date_for_action(None, now_epoch_ms)?;
        Some(action)
    }

    fn take(&mut self, now_epoch_ms: i64) -> Option<NaiveDate> {
        self.take_action(now_epoch_ms).map(|action| action.date)
    }
}

fn inbox() -> &'static Mutex<ClickInbox> {
    static INBOX: OnceLock<Mutex<ClickInbox>> = OnceLock::new();
    INBOX.get_or_init(Mutex::default)
}

/// Nonblocking UI receiver. Installing the repaint context also wakes a hidden window.
pub fn take_agenda_notification_date(ctx: &egui::Context) -> Option<NaiveDate> {
    let mut inbox = inbox().lock().unwrap();
    inbox.repaint = Some(ctx.clone());
    inbox.take(chrono::Local::now().timestamp_millis())
}

/// Keep the original expiry when navigation has to wait for an editor to close.
pub fn take_agenda_notification_action(ctx: &egui::Context) -> Option<AgendaNotificationAction> {
    let mut inbox = inbox().lock().unwrap();
    inbox.repaint = Some(ctx.clone());
    inbox.take_action(chrono::Local::now().timestamp_millis())
}

#[cfg(any(windows, all(unix, not(target_os = "macos"))))]
mod delivery {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Weak,
    };
    use std::time::{Duration, Instant};

    pub(super) struct Delivery {
        pub action: AgendaNotificationAction,
        cancelled: Arc<AtomicBool>,
        deadline: Instant,
    }

    impl Delivery {
        pub fn register(id: u32, action: AgendaNotificationAction) -> Self {
            static ACTIVE: OnceLock<Mutex<BTreeMap<u32, Weak<AtomicBool>>>> = OnceLock::new();
            let cancelled = Arc::new(AtomicBool::new(false));
            let mut active = ACTIVE.get_or_init(Mutex::default).lock().unwrap();
            if let Some(previous) = active
                .insert(id, Arc::downgrade(&cancelled))
                .and_then(|p| p.upgrade())
            {
                previous.store(true, Ordering::Release);
            }
            let lifetime = action
                .expires_at_epoch_ms
                .saturating_sub(chrono::Local::now().timestamp_millis())
                .clamp(0, i64::from(i32::MAX)) as u64;
            Self {
                action,
                cancelled,
                deadline: Instant::now() + Duration::from_millis(lifetime),
            }
        }

        pub fn stopped(&self) -> bool {
            self.cancelled.load(Ordering::Acquire)
                || Instant::now() >= self.deadline
                || chrono::Local::now().timestamp_millis() >= self.action.expires_at_epoch_ms
        }

        pub fn publish(&self, key: Option<&str>) {
            if self.stopped()
                || self
                    .action
                    .date_for_action(key, chrono::Local::now().timestamp_millis())
                    .is_none()
            {
                return;
            }
            let repaint = {
                let mut inbox = inbox().lock().unwrap();
                inbox.pending = Some(self.action);
                inbox.repaint.clone()
            };
            if let Some(ctx) = repaint {
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(windows)]
pub(super) fn show_windows_agenda(
    payload: &super::NotificationPayload,
    action: AgendaNotificationAction,
) -> Result<(), String> {
    // notify-rust's synchronous wait cannot be cancelled and treats body clicks as
    // closed. Its existing backend exposes the native callback without a waiter.
    let delivery = delivery::Delivery::register(payload.id, action);
    winrt_notification::Toast::new(winrt_notification::Toast::POWERSHELL_APP_ID)
        .title(&payload.summary)
        .text2(&payload.body)
        .duration(winrt_notification::Duration::Short)
        // Toast::new defaults to Sound::Default; notify-rust used sound(None).
        .sound(None)
        .add_button(&payload.summary, &action.key())
        .on_activated(move |key| {
            delivery.publish(key.as_deref());
            Ok(())
        })
        .show()
        .map_err(|e| e.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(super) fn observe_linux_agenda(
    handle: notify_rust::NotificationHandle,
    id: u32,
    action: AgendaNotificationAction,
) -> Result<(), String> {
    let delivery = delivery::Delivery::register(id, action);
    std::thread::Builder::new()
        .name("sleepy-agenda-action".into())
        .spawn(move || {
            let _ = poll_until(
                handle.wait_for_action_async(|response| match response {
                    notify_rust::NotificationResponse::Default => delivery.publish(None),
                    notify_rust::NotificationResponse::Action(key) => delivery.publish(Some(key)),
                    _ => {}
                }),
                || delivery.stopped(),
            );
            // Dropping the wait future cancels even if the daemon never sends Closed.
            // Close our distinct server id on click, expiry or replacement; bound IPC too.
            let close_deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            let _ = poll_until(handle.close_async(), || {
                std::time::Instant::now() >= close_deadline
            });
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn poll_until<F: std::future::Future>(
    future: F,
    mut stopped: impl FnMut() -> bool,
) -> Option<F::Output> {
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};
    struct WorkerWake(std::thread::Thread);
    impl Wake for WorkerWake {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(WorkerWake(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        if stopped() {
            return None;
        }
        if let Poll::Ready(output) = std::future::Future::poll(future.as_mut(), &mut cx) {
            return Some(output);
        }
        std::thread::park_timeout(std::time::Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receiver_keeps_absolute_date_and_discards_expired_clicks() {
        let date = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        let action = AgendaNotificationAction {
            date,
            expires_at_epoch_ms: 1000,
        };
        assert_eq!(action.key(), "sleepy://daily-agenda/2027-01-01");
        let key = action.key();
        for key in [None, Some("default"), Some(key.as_str())] {
            assert_eq!(action.date_for_action(key, 999), Some(date));
        }
        assert_eq!(action.date_for_action(Some("__closed"), 999), None);
        assert_eq!(
            action.date_for_action(Some("sleepy://daily-agenda/2026-12-31"), 999),
            None
        );
        let mut inbox = ClickInbox {
            pending: Some(action),
            ..Default::default()
        };
        assert_eq!(inbox.take(999), Some(date));
        assert_eq!(inbox.take(999), None);
        inbox.pending = Some(action);
        assert_eq!(inbox.take(1000), None);
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn action_wait_is_cancellable_even_when_no_close_signal_arrives() {
        use std::{
            cell::Cell,
            future::{pending, poll_fn, ready},
            task::Poll,
        };
        assert_eq!(poll_until(ready(7), || false), Some(7));
        assert_eq!(poll_until(pending::<()>(), || true), None);
        let polls = Cell::new(0);
        let never_completes = poll_fn(|cx| {
            polls.set(polls.get() + 1);
            cx.waker().wake_by_ref();
            Poll::<()>::Pending
        });
        assert_eq!(poll_until(never_completes, || polls.get() > 0), None);
        assert_eq!(polls.get(), 1);
    }

    #[test]
    fn receiver_preserves_the_original_deadline_for_deferred_navigation() {
        let action = AgendaNotificationAction {
            date: NaiveDate::from_ymd_opt(2027, 1, 2).unwrap(),
            expires_at_epoch_ms: 2000,
        };
        let mut inbox = ClickInbox {
            pending: Some(action),
            ..Default::default()
        };
        assert_eq!(inbox.take_action(1000), Some(action));
        assert_eq!(inbox.take_action(1001), None);
        inbox.pending = Some(action);
        assert_eq!(inbox.take_action(2000), None);
    }
}
