//! 通知内容层 (基线 b356e2349):
//! - BeforeClassNotifyReceiver.onReceive :728-761 + handle :763-841 (门控重查/形态互斥/流体字段)。
//! - DailyNotifyReceiver :590-606 / TomorrowNotifyReceiver :609-625 (触发时重查开关)。
//! - sendScheduleSummary :627-703 (标题/首课行/展开预览/来源计数)。
//! - DailyAgendaLoader.kt:24 抑制语义 (enabled 非空而 active 全空 → 整体静默)。
//!   文案逐字来自 strings.xml :900-910 :1223-1233。
//!   平台落地抽 NotificationSink; TODO(平台壳/CI): notify-rust 4.19 Notification::new
//!   接线归 shell-3, 本机禁真通知 (固件禁令), CI 冒烟。

use super::agenda::DailyAgenda;
use super::dnd::is_currently_in_class;
use super::reminder::{
    AlarmExtras, CHANNEL_BEFORE_CLASS, CHANNEL_DAILY, CHANNEL_FLUID, NOTIFY_BEFORE_CLASS_BASE,
    NOTIFY_DAILY, NOTIFY_TOMORROW_DAILY,
};
use chrono::{NaiveDate, NaiveDateTime};
use sleepy_core::model::TimeTable;
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

/// 未知教室兜底 (strings.xml:910 notif_room_unknown)。
pub const UNKNOWN_ROOM: &str = "未知教室";
/// 时间待定兜底 (strings.xml:1225 agenda_time_unknown)。
pub const UNKNOWN_TIME: &str = "时间待定";
/// 未命名课表兜底 (strings.xml:1229 agenda_table_unknown)。
pub const UNKNOWN_TABLE: &str = "未命名课表";

/// 桌面通知模型 (平台壳转 notify-rust; ongoing 对位流体云常驻通知)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopNotification {
    pub id: i32,
    pub channel: &'static str,
    pub title: String,
    pub body: String,
    pub expanded: String,
    pub ongoing: bool,
}

/// 通知落地接缝。Err 携带可诊断消息; 测试 Fake, 真实平台归 CI。
pub trait NotificationSink {
    fn show(&mut self, notification: &DesktopNotification) -> Result<(), String>;
}

/// DailyNotifyReceiver/TomorrowNotifyReceiver 触发时开关重查 (:593-596/:612-615):
/// master && daily 组开关 && 对应子开关。
pub fn daily_fire_allowed<S: PrefsStore>(prefs: &AppPrefs<S>, is_tomorrow: bool) -> bool {
    if !prefs.is_reminder_enabled() || !prefs.is_daily_reminder_enabled() {
        return false;
    }
    if is_tomorrow {
        prefs.is_tomorrow_reminder_enabled()
    } else {
        prefs.is_today_reminder_enabled()
    }
}

/// 课前闹钟触发的完整门控 + 内容 (onReceive :732-756 + handle :763-831)。
/// owner = 闹钟所属课表 (已按 ReminderTableScope 解析); current_table_id = 首页当前课表;
/// allow_reminder = 节假日策略对该 reminder_date 的判定; source_label = 多表来源标注。
/// None = 静默 (任一闸不过)。
pub fn before_class_notification<S: PrefsStore>(
    prefs: &AppPrefs<S>,
    extras: &AlarmExtras,
    owner: Option<&TimeTable>,
    current_table_id: Option<i64>,
    allow_reminder: bool,
    source_label: Option<&str>,
    _fallback_date: NaiveDate,
) -> Option<DesktopNotification> {
    // :742-747 owner 存在且开启提醒 + 节假日策略放行。
    let owner = owner?;
    if !owner.reminder_enabled || !allow_reminder {
        return None;
    }
    // :751-753 流体云严格跟随当前课表; 当前未知不拦。
    let fluid = prefs.is_before_class_fluid_enabled();
    if fluid {
        if let Some(current) = current_table_id {
            if owner.id != current {
                return None;
            }
        }
    }
    // :768-771 master/课前开关重查。
    if !prefs.is_reminder_enabled() || !prefs.is_before_class_enabled() {
        return None;
    }
    // :780 形态互斥: 非流体且非横幅 → 静默。
    if !fluid && !prefs.is_before_class_banner_enabled() {
        return None;
    }
    let room_str = if crate::theme::course_color::kotlin_is_blank(&extras.room) {
        UNKNOWN_ROOM.to_string()
    } else {
        extras.room.clone()
    };
    if fluid {
        // :781-787 字段集过滤 + 固定顺序 name→time→room→teacher; 空集回退课名。
        let fields = prefs.get_before_class_fluid_fields();
        let mut parts: Vec<String> = Vec::new();
        if fields.contains("name") {
            parts.push(extras.course_name.clone());
        }
        if fields.contains("time") {
            parts.push(extras.start_time.clone());
        }
        if fields.contains("room") && !crate::theme::course_color::kotlin_is_blank(&extras.room) {
            parts.push(room_str.clone());
        }
        if fields.contains("teacher")
            && !crate::theme::course_color::kotlin_is_blank(&extras.teacher)
        {
            parts.push(extras.teacher.clone());
        }
        if parts.is_empty() {
            parts.push(extras.course_name.clone());
        }
        let text = parts.join("  ·  ");
        return Some(DesktopNotification {
            id: NOTIFY_BEFORE_CLASS_BASE,
            channel: CHANNEL_FLUID,
            title: extras.course_name.clone(),
            body: text.clone(),
            expanded: text,
            ongoing: true, // :826 setOngoing(fluid); 桌面流体对位常驻通知
        });
    }
    // :792-794 横幅紧凑行: "HH:mm 开始 · 教室" + 〔来源〕。
    let start = if crate::theme::course_color::kotlin_is_blank(&extras.start_time) {
        UNKNOWN_TIME
    } else {
        &extras.start_time
    };
    let text = format!(
        "{start} 开始 · {room_str}{}",
        source_label.map(|s| format!("〔{s}〕")).unwrap_or_default()
    );
    Some(DesktopNotification {
        id: NOTIFY_BEFORE_CLASS_BASE,
        channel: CHANNEL_BEFORE_CLASS,
        title: extras.course_name.clone(),
        body: text.clone(),
        expanded: text,
        ongoing: false,
    })
}

/// sendScheduleSummary :627-703。suppressed = DailyAgendaLoader 整体静默 (:636);
/// notification_date = 触发时业务今天 (relativeDay 用日历日差, :639)。
pub fn daily_summary_notification(
    agenda: &DailyAgenda,
    suppressed: bool,
    is_tomorrow_preview: bool,
    notification_date: NaiveDate,
) -> Option<DesktopNotification> {
    if suppressed {
        return None;
    }
    let id = if is_tomorrow_preview {
        NOTIFY_TOMORROW_DAILY
    } else {
        NOTIFY_DAILY
    };
    let relative_day = (agenda.date - notification_date).num_days();
    if agenda.items.is_empty() {
        let title = match relative_day {
            0 => "今天没有课".to_string(),
            1 => "明天没有课".to_string(),
            _ => format!("{} 没有课", agenda.date.format("%Y-%m-%d")),
        };
        // 今日/明日无课文案同串 (strings.xml:903/:906)。
        let text = "好好休息，享受一天！".to_string();
        return Some(DesktopNotification {
            id,
            channel: CHANNEL_DAILY,
            title,
            body: text.clone(),
            expanded: text,
            ongoing: false,
        });
    }
    let count = agenda.items.len();
    let title = match relative_day {
        0 => format!("今天有 {count} 次课"),
        1 => format!("明天有 {count} 次课"),
        _ => format!("{} · {count} 次课", agenda.date.format("%Y-%m-%d")),
    };
    let sources = agenda.notification_sources(UNKNOWN_TABLE);
    let first_line = agenda.items[0].notification_line(UNKNOWN_TIME, UNKNOWN_ROOM, &sources);
    let text = format!("首课 {first_line}");
    let (visible, remaining) = agenda.preview(6);
    let mut lines: Vec<String> = Vec::new();
    if !sources.is_empty() {
        lines.push(format!("{} 张课表", agenda.table_count()));
    }
    lines.extend(
        visible
            .iter()
            .map(|item| item.notification_line(UNKNOWN_TIME, UNKNOWN_ROOM, &sources)),
    );
    if remaining > 0 {
        lines.push(format!("另有 {remaining} 次课"));
    }
    Some(DesktopNotification {
        id,
        channel: CHANNEL_DAILY,
        title,
        body: text,
        expanded: lines.join("\n"),
        ongoing: false,
    })
}

/// DailyAgendaLoader.kt:24: enabled 非空而 active 全空 → suppressed。
pub fn agenda_suppressed(enabled_table_count: usize, active_table_count: usize) -> bool {
    enabled_table_count > 0 && active_table_count == 0
}

/// 桌面对位 DND: class_dnd_enabled 且现在处于任一上课区间 [start, end) → 抑制通知。
/// 安卓走系统 INTERRUPTION_FILTER (需通知策略权限); 桌面只抑制自身通知, 不接平台 API。
pub fn suppress_notification(
    class_dnd_enabled: bool,
    intervals: &[(NaiveDateTime, NaiveDateTime)],
    now: NaiveDateTime,
) -> bool {
    class_dnd_enabled && is_currently_in_class(intervals, now)
}

// Datelike 供 num_days 派生链使用 (chrono Duration 减法已含), 保留显式引入避免误删。
#[allow(unused_imports)]
use chrono::Datelike as _Datelike;
