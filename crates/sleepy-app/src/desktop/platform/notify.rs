//! 交付 7③: NotificationSink 接 notify-rust 4.19。
//! 决策映射 notification_payload 纯函数可测 (title/body/id/resident);
//! NotifyRustSink.show 是平台调用面, 真实通知归 CI 冒烟, 本机禁真通知。
//! expanded 展开预览在 XDG body 直传 (桌面通知无 Android 展开区, 记报告)。

use crate::desktop::notify::{DesktopNotification, NotificationSink};
use crate::desktop::platform::clock::ProductionClock;
use crate::desktop::reminder::{Clock, CHANNEL_DAILY};

mod actions;
pub use actions::{
    take_agenda_notification_action, take_agenda_notification_date, AgendaNotificationAction,
};

/// 平台通知参数 (纯决策映射, 与 notify-rust builder 一一对应)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationPayload {
    pub appname: &'static str,
    pub summary: String,
    pub body: String,
    pub id: u32,
    /// ongoing 流体云 → XDG resident hint (不自动消失)。
    pub resident: bool,
    /// Absolute instant of the next local day, not now + 24 hours.
    pub expires_at_epoch_ms: Option<i64>,
    /// notify-rust takes u32, but serializes it to the signed D-Bus timeout.
    pub timeout_ms: Option<u32>,
    pub agenda_action: Option<AgendaNotificationAction>,
}

/// DesktopNotification → 平台参数。Android id 恒正, 负值防御钳 0。
pub fn notification_payload(notification: &DesktopNotification) -> NotificationPayload {
    notification_payload_at(notification, &ProductionClock)
}

/// Resolve both local midnight and now through the same injected timezone clock.
pub fn notification_payload_at(
    notification: &DesktopNotification,
    clock: &impl Clock,
) -> NotificationPayload {
    let expires_at_epoch_ms = (notification.channel == CHANNEL_DAILY).then(|| {
        let tomorrow = clock.now_local().date().succ_opt().expect("date overflow");
        clock.epoch_ms_of(tomorrow.and_hms_opt(0, 0, 0).unwrap())
    });
    let timeout_ms = expires_at_epoch_ms.map(|end| {
        // Timeout::Milliseconds casts directly to i32 on the wire. Both zero
        // (never expire) and -1 (server default) have special meanings.
        end.saturating_sub(clock.now_epoch_ms())
            .clamp(1, i64::from(i32::MAX)) as u32
    });
    let agenda_action =
        notification
            .agenda_date
            .zip(expires_at_epoch_ms)
            .map(|(date, expires_at_epoch_ms)| AgendaNotificationAction {
                date,
                expires_at_epoch_ms,
            });
    NotificationPayload {
        appname: "Sleepy",
        summary: notification.title.clone(),
        body: notification.body.clone(),
        id: notification.id.max(0) as u32,
        resident: notification.ongoing,
        expires_at_epoch_ms,
        timeout_ms,
        agenda_action,
    }
}

/// notify-rust 落地 sink。构造零平台调用; show/show_muted 每次 Notification::new。
///
/// 批次 7 免打扰静音展示核查 (任务点名第 4 项, 另见 `desktop::notify::
/// NotificationSink::show_muted` 文档的安卓结论): 本文件原先就没有在任何路径
/// 调过 `sound_name`/`.sound(...)`, 核实 notify-rust 4.19 三端源码后发现——
/// Linux/XDG (`src/xdg.rs` 经 dbus 发送 hints): 没有 `SoundName`/`SuppressSound`
/// 这两个 hint 时, 是桌面环境自己的通知守护进程按主题决定要不要配一声提示音,
/// 这里才是真正需要显式补 `Hint::SuppressSound(true)` 才能让守护进程闭嘴的
/// 平台, 已在 `show_muted` 里补上。
/// Windows (`src/windows.rs` → `tauri-winrt-notification`): `Toast::sound`
/// 永远按 `notification.sound_name` 计算 (本文件至今没调用过 `sound_name`,
/// 恒为 `None`), 而 `Toast` 把 `audio: None` 渲染成 `<audio silent="true"/>`——
/// 也就是说当前落地下 Windows toast 本来就一直是静音的, 没有"正常会响、
/// 免打扰时才静音"这一对立状态可做区分, `show_muted` 与 `show` 在 Windows
/// 上产出完全相同的 toast, 如实记录于此, 不假装新增了可感知的静音能力
/// (要让 Windows 真的"平时响、免打扰时不响", 需要先给 `show` 补
/// `sound_name("Default")`, 那是一个会改变现状所有通知声音行为的改动,
/// 超出本批"只给 DND 加静音展示"的范围, 不在本批顺带做)。
/// macOS 同理 (`notification.sound_name` 同一个 `None`, macOS 后端
/// `maybe_sound(None)` 同样不播放系统声音), 一并如实记录, 不在本批修改。
pub struct NotifyRustSink;

impl NotifyRustSink {
    pub fn new() -> Self {
        #[cfg(target_os = "macos")]
        {
            // 通知中心按应用标识归类; 未从 Sleepy.app 启动时系统查不到该标识, 沿用默认归类。
            let _ = notify_rust::set_application("com.lingion.sleepy.desktop");
        }
        Self
    }
}

impl Default for NotifyRustSink {
    fn default() -> Self {
        Self::new()
    }
}

impl NotifyRustSink {
    /// `muted` = true 时在支持的平台上额外补抑制提示音的 hint; 两个公开方法
    /// (`show`/`show_muted`) 都转发到这里, 避免两份几乎一样的 builder 代码。
    fn build_and_show(
        &self,
        notification: &DesktopNotification,
        muted: bool,
    ) -> Result<(), String> {
        let payload = notification_payload(notification);
        #[cfg(windows)]
        if let Some(action) = payload.agenda_action {
            return actions::show_windows_agenda(&payload, action);
        }
        let handle = notification_builder(&payload, muted)
            .show()
            .map_err(|e| e.to_string())?;
        #[cfg(all(unix, not(target_os = "macos")))]
        if let Some(action) = payload.agenda_action {
            return actions::observe_linux_agenda(handle, payload.id, action);
        }
        let _ = handle;
        Ok(())
    }
}

/// Build the actual platform request without sending it, so policy can be tested.
pub fn notification_builder(
    payload: &NotificationPayload,
    muted: bool,
) -> notify_rust::Notification {
    let mut builder = notify_rust::Notification::new();
    builder
        .appname(payload.appname)
        .summary(&payload.summary)
        .body(&payload.body)
        .id(payload.id);
    if let Some(action) = payload.agenda_action {
        builder
            .action("default", &payload.summary)
            .action(&action.key(), &payload.summary);
        // Each XDG handle owns a distinct server notification, so cancelling an old
        // observer cannot close the replacement notification with the same logical id.
        #[cfg(all(unix, not(target_os = "macos")))]
        builder.id(0);
    }
    // resident hint 仅 XDG (Linux); Windows toast/macOS 无对位, 平台差异归 CI。
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(timeout_ms) = payload.timeout_ms {
            builder.timeout(notify_rust::Timeout::Milliseconds(timeout_ms));
        }
        if payload.resident {
            builder.hint(notify_rust::Hint::Resident(true));
        }
        // 免打扰静音展示: 只有 XDG/dbus 通知守护进程会在 hint 缺失时自己配
        // 提示音, 显式声明 SuppressSound 让它照常展示、只是不出声 (见本文件
        // 头核查结论; Windows/macOS 现状本就不播放系统声音, 无需、也不在
        // 这两个平台补任何 hint, 保持 `let _ = muted;` 之外零额外调用)。
        if muted {
            builder.hint(notify_rust::Hint::SuppressSound(true));
        }
    }
    let _ = muted; // 非 "unix 且非 macos" 的平台 (Windows) 不读取 muted, 避免未用告警。
    builder
}

impl NotificationSink for NotifyRustSink {
    fn show(&mut self, notification: &DesktopNotification) -> Result<(), String> {
        self.build_and_show(notification, false)
    }

    fn show_muted(&mut self, notification: &DesktopNotification) -> Result<(), String> {
        self.build_and_show(notification, true)
    }
}
