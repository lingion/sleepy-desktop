//! 批次 5：`NotificationSink` 生产接线封装 + 门控聚合
//! (plan_REMINDER_RUNTIME.md 批次 5, 第 245 行起)。
//!
//! 对位安卓出处 (基线 b356e2349e2faa35fb760a9d76a66e573ba207dc):
//! `DailyNotifyReceiver`/`TomorrowNotifyReceiver`/`BeforeClassNotifyReceiver.handle`
//! 的门控与分发顺序, `widget/notification/CourseNotificationScheduler.kt`
//! :590-625 (两个 Receiver 的 `onReceive` 触发时开关重查) 与 :763-831
//! (`BeforeClassNotifyReceiver.handle` 的 owner/节假日/流体云/形态互斥门控 +
//! 文案组装)。
//!
//! 本文件只新增一层"把已对位的纯函数 (`daily_fire_allowed`/
//! `agenda_suppressed`/`daily_summary_notification`/`before_class_notification`/
//! `suppress_notification`, 均在 `desktop::notify`/`desktop::dnd`) 按安卓同款
//! 顺序串起来, 产出这一刻该发哪些通知"的调度层, 不重复实现任何门控/文案逻辑,
//! 不接 main.rs、不接真实 tick 驱动器 (留给批次 6)。
//!
//! 与计划不符之处 (按任务要求写入, 另在最终回复重申): 计划称本批"若需要"
//! 改 `crates/sleepy-app/src/desktop/platform/notify.rs` 补 `Default`/错误
//! 日志包装; 核实现状后, `NotifyRustSink` 已有 `Default` 实现 (随批次 7③
//! 落地时一并补齐), 本批不再改动该文件——计划"极小改动"项已由现状满足,
//! 不是遗漏。
//!
//! DND 抑制范围 (批次 7 复核并改为静音展示, 任务点名第 4 项): 安卓
//! `ClassDndScheduler` 走系统 `setInterruptionFilter(INTERRUPTION_FILTER_PRIORITY)`,
//! 对系统级通知全局生效, 且两个 Receiver 本身并不在 `onReceive`/`handle`
//! 里重查 DND (系统钩子在通知真正展示那一层拦截, 与业务门控是两条独立路径);
//! 已核实课前提醒/每日摘要两个渠道都没有 `setBypassDnd(true)`
//! (CourseNotificationScheduler.kt:79-92), 所以安卓对这两类通知在免打扰期间
//! 一视同仁——通知仍然展示进通知栏, 只是不响铃/不弹横幅, 不是整条丢弃
//! (`desktop::notify::NotificationSink::show_muted` 文档记录同一结论)。
//! 批次 1/5 曾把 `dnd_suppressed` 实现成"整条静默不发", 现核实这与安卓语义
//! 不符 (安卓是静音展示, 不是丢弃), 本批改正: 门控/文案判定 (`decide_content`)
//! 完全不读 `dnd_suppressed`, 只负责业务门控是否放行; `dnd_suppressed` 只决定
//! 调 `sink.show` 还是 `sink.show_muted` 这一步落地方式。桌面没有系统级
//! `INTERRUPTION_FILTER` 钩子 (三节平台差异结论), 用"同一条通知内容, 只是
//! 换一种展示方式"对齐, 不是比安卓多做、也不再是比安卓少做 (原先的整条丢弃
//! 才是比安卓多拦了一层, 已改正)。

use chrono::NaiveDate;
use sleepy_core::model::TimeTable;
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

use super::super::agenda::DailyAgenda;
use super::super::notify::{
    agenda_suppressed, before_class_notification, daily_fire_allowed,
    daily_summary_notification_locale, DesktopNotification, NotificationSink,
};
use super::super::reminder::AlarmExtras;

/// 一次调度触发所需的输入 (对位两类 Receiver 的 intent extras / 调用参数)。
/// 纯数据, 不持有任何平台句柄; `dispatch`/`decide_content` 的调用方
/// (批次 6 tick 驱动器) 负责按安卓同款时机 (每日固定时刻 / 课前闹钟到点)
/// 构造出对应取值。
pub enum DispatchTrigger<'a> {
    /// `DailyNotifyReceiver` (:590-606) / `TomorrowNotifyReceiver` (:609-625)。
    Daily {
        is_tomorrow: bool,
        agenda: &'a DailyAgenda,
        /// `DailyAgendaLoader.kt:24` 抑制语义输入; 调用方 (批次 6) 负责按
        /// 当前已启用提醒的课表数/取数后仍有有效议程的课表数填入。
        enabled_table_count: usize,
        active_table_count: usize,
        /// `sendScheduleSummary` 里的触发时业务今天 (:639 `relativeDay` 的
        /// 基准日), 与 `agenda.date` 分开传入 (对位安卓 `targetDate`/
        /// `notificationNow.toLocalDate()` 两个独立取值)。
        notification_date: NaiveDate,
    },
    /// `BeforeClassNotifyReceiver.handle` (:763-831)。
    BeforeClass {
        extras: &'a AlarmExtras,
        /// 闹钟所属课表 (已按 `ReminderTableScope` 解析, :774-776); `None`
        /// 对位安卓 `owner == null` 提前 `return` (:775)。
        owner: Option<&'a TimeTable>,
        current_table_id: Option<i64>,
        /// 节假日策略对该 `reminder_date` 的判定 (:777-779)。
        allow_reminder: bool,
        source_label: Option<&'a str>,
        fallback_date: NaiveDate,
    },
}

/// 门控聚合: 按安卓同款顺序重查开关 → 算内容, 任一步拦截即返回 `None`。本函数
/// (批次 7 改名自 `decide_notification`, 去掉 DND 判定, 只做业务门控与文案)
/// 不读、也不接收 `dnd_suppressed`——DND 只影响落地方式 (响/不响), 不影响
/// "该不该有这条通知"这一业务判断, 两者是正交的两件事, 不应该共用一个
/// "任一步失败就返回 None"的短路径。纯函数, 不做任何 I/O。
pub fn decide_content<S: PrefsStore>(
    prefs: &AppPrefs<S>,
    trigger: &DispatchTrigger<'_>,
) -> Option<DesktopNotification> {
    match trigger {
        DispatchTrigger::Daily {
            is_tomorrow,
            agenda,
            enabled_table_count,
            active_table_count,
            notification_date,
        } => {
            // :593-596 / :612-615 触发时开关重查。
            if !daily_fire_allowed(prefs, *is_tomorrow) {
                return None;
            }
            // DailyAgendaLoader.kt:24 抑制语义。
            let suppressed = agenda_suppressed(*enabled_table_count, *active_table_count);
            daily_summary_notification_locale(
                agenda,
                suppressed,
                *is_tomorrow,
                *notification_date,
                &prefs.get_language(),
            )
        }
        DispatchTrigger::BeforeClass {
            extras,
            owner,
            current_table_id,
            allow_reminder,
            source_label,
            fallback_date,
        } => before_class_notification(
            prefs,
            extras,
            *owner,
            *current_table_id,
            *allow_reminder,
            *source_label,
            *fallback_date,
        ),
    }
}

/// 把 [`decide_content`] 的结果真正送进 [`NotificationSink`]; 调用方
/// (批次 6 tick 驱动器) 每次触发调用一次本函数, 不直接调用 sink。
/// 返回值: `Ok(false)` = 本次业务门控拦截, 未调用 `sink.show`/`show_muted`;
/// `Ok(true)` = 已调用 `sink.show` (`dnd_suppressed=false`) 或
/// `sink.show_muted` (`dnd_suppressed=true`, 批次 7 由"整条丢弃"改为"静音
/// 展示", 见本文件头) 且成功; `Err(_)` = sink 报错 (平台落地失败, 例如通知
/// 守护进程不可用), 原样上抛给调用方处理。
pub fn dispatch<S: PrefsStore>(
    sink: &mut dyn NotificationSink,
    prefs: &AppPrefs<S>,
    trigger: &DispatchTrigger<'_>,
    dnd_suppressed: bool,
) -> Result<bool, String> {
    match decide_content(prefs, trigger) {
        Some(notification) => {
            if dnd_suppressed {
                sink.show_muted(&notification)?;
            } else {
                sink.show(&notification)?;
            }
            Ok(true)
        }
        None => Ok(false),
    }
}
