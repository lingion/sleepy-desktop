//! 交付 7③: NotificationSink 接 notify-rust 4.19。
//! 决策映射 notification_payload 纯函数可测 (title/body/id/resident);
//! NotifyRustSink.show 是平台调用面, 真实通知归 CI 冒烟, 本机禁真通知。
//! expanded 展开预览在 XDG body 直传 (桌面通知无 Android 展开区, 记报告)。

use crate::desktop::notify::{DesktopNotification, NotificationSink};

/// 平台通知参数 (纯决策映射, 与 notify-rust builder 一一对应)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationPayload {
    pub appname: &'static str,
    pub summary: String,
    pub body: String,
    pub id: u32,
    /// ongoing 流体云 → XDG resident hint (不自动消失)。
    pub resident: bool,
}

/// DesktopNotification → 平台参数。Android id 恒正, 负值防御钳 0。
pub fn notification_payload(notification: &DesktopNotification) -> NotificationPayload {
    NotificationPayload {
        appname: "Sleepy",
        summary: notification.title.clone(),
        body: notification.body.clone(),
        id: notification.id.max(0) as u32,
        resident: notification.ongoing,
    }
}

/// notify-rust 落地 sink。构造零平台调用; show 每次 Notification::new。
pub struct NotifyRustSink;

impl NotifyRustSink {
    pub fn new() -> Self {
        Self
    }
}

impl Default for NotifyRustSink {
    fn default() -> Self {
        Self::new()
    }
}

impl NotificationSink for NotifyRustSink {
    fn show(&mut self, notification: &DesktopNotification) -> Result<(), String> {
        let payload = notification_payload(notification);
        let mut builder = notify_rust::Notification::new();
        builder
            .appname(payload.appname)
            .summary(&payload.summary)
            .body(&payload.body)
            .id(payload.id);
        // resident hint 仅 XDG (Linux); Windows toast/macOS 无对位, 平台差异归 CI。
        #[cfg(all(unix, not(target_os = "macos")))]
        if payload.resident {
            builder.hint(notify_rust::Hint::Resident(true));
        }
        builder.show().map(|_| ()).map_err(|e| e.to_string())
    }
}
