//! 批次 5 门控聚合契约 (plan_REMINDER_RUNTIME.md 批次 5)。
//! 对位安卓出处: `DailyNotifyReceiver`/`TomorrowNotifyReceiver`/
//! `BeforeClassNotifyReceiver.handle` 的门控与分发顺序
//! (`widget/notification/CourseNotificationScheduler.kt`:590-625, :763-831,
//! 基线 b356e2349e2faa35fb760a9d76a66e573ba207dc)。
//! 用 Fake `NotificationSink` 断言是否调用 `show` 及其内容, 不接任何真实
//! 平台通知 (本机固件禁真通知)。

use chrono::NaiveDate;
use sleepy_app::desktop::agenda::DailyAgenda;
use sleepy_app::desktop::notify::{DesktopNotification, NotificationSink};
use sleepy_app::desktop::reminder::{AlarmExtras, CHANNEL_BEFORE_CLASS, CHANNEL_FLUID};
use sleepy_app::desktop::reminder_runtime::dispatch::{dispatch, DispatchTrigger};
use sleepy_core::model::TimeTable;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 7).unwrap()
}

/// 替身出口: 记录每次 `show` 调用, 断言用; 不弹任何真实系统通知。
#[derive(Default)]
struct FakeSink {
    shown: Vec<DesktopNotification>,
    /// 批次 7: 单独记录经 `show_muted` 落地的通知, 与经 `show` 落地的区分
    /// 开来, 断言 DND 期间走的是"静音展示"而不是"整条丢弃" (任务点名第 4 项)。
    muted_shown: Vec<DesktopNotification>,
}

impl NotificationSink for FakeSink {
    fn show(&mut self, notification: &DesktopNotification) -> Result<(), String> {
        self.shown.push(notification.clone());
        Ok(())
    }

    fn show_muted(&mut self, notification: &DesktopNotification) -> Result<(), String> {
        self.muted_shown.push(notification.clone());
        Ok(())
    }
}

fn empty_agenda() -> DailyAgenda {
    DailyAgenda {
        date: today(),
        items: Vec::new(),
        source_tables: Vec::new(),
    }
}

fn extras() -> AlarmExtras {
    AlarmExtras {
        course_name: "高等数学".into(),
        room: "101".into(),
        teacher: "张三".into(),
        start_time: "08:00".into(),
        end_time: "09:40".into(),
        start_node: 1,
        notify_epoch: 0,
        class_epoch: 0,
        table_id: 1,
        reminder_date: "2026-10-07".into(),
    }
}

fn owner() -> TimeTable {
    TimeTable {
        id: 1,
        name: "主课表".into(),
        reminder_enabled: true,
        ..TimeTable::default()
    }
}

fn prefs_daily_all_on() -> AppPrefs<JsonFilePrefs> {
    let mut p = AppPrefs::new(JsonFilePrefs::in_memory());
    p.set_reminder_enabled(true);
    p.set_daily_reminder_enabled(true);
    p.set_today_reminder_enabled(true);
    p.set_tomorrow_reminder_enabled(true);
    p
}

fn prefs_before_class(mode: &str) -> AppPrefs<JsonFilePrefs> {
    let mut p = AppPrefs::new(JsonFilePrefs::in_memory());
    p.set_reminder_enabled(true);
    p.set_before_class_enabled(true);
    p.set_before_class_mode(mode);
    p
}

fn daily_trigger(agenda: &DailyAgenda) -> DispatchTrigger<'_> {
    DispatchTrigger::Daily {
        is_tomorrow: false,
        agenda,
        enabled_table_count: 0,
        active_table_count: 0,
        notification_date: today(),
    }
}

#[test]
fn daily_dispatch_preserves_the_absolute_agenda_date_including_muted_delivery() {
    let prefs = prefs_daily_all_on();
    let agenda = DailyAgenda {
        date: NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
        items: vec![],
        source_tables: vec![],
    };
    for muted in [false, true] {
        let trigger = DispatchTrigger::Daily {
            is_tomorrow: true,
            agenda: &agenda,
            enabled_table_count: 0,
            active_table_count: 0,
            notification_date: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
        };
        let mut sink = FakeSink::default();
        assert_eq!(dispatch(&mut sink, &prefs, &trigger, muted), Ok(true));
        let notifications = if muted {
            &sink.muted_shown
        } else {
            &sink.shown
        };
        assert_eq!(notifications.len(), 1);
        assert_eq!(notifications[0].agenda_date, Some(agenda.date));
    }
}

fn before_class_trigger<'a>(extras: &'a AlarmExtras, owner: &'a TimeTable) -> DispatchTrigger<'a> {
    DispatchTrigger::BeforeClass {
        extras,
        owner: Some(owner),
        current_table_id: Some(owner.id),
        allow_reminder: true,
        source_label: None,
        fallback_date: today(),
    }
}

// ==================== 场景一: 门控全过 ====================

#[test]
fn daily_fires_when_every_gate_passes() {
    let prefs = prefs_daily_all_on();
    let agenda = empty_agenda();
    let mut sink = FakeSink::default();
    let sent = dispatch(&mut sink, &prefs, &daily_trigger(&agenda), false).unwrap();
    assert!(sent);
    assert_eq!(sink.shown.len(), 1);
    assert_eq!(sink.shown[0].title, "今天没有课");
}

#[test]
fn before_class_fires_when_every_gate_passes() {
    let prefs = prefs_before_class("banner");
    let extras = extras();
    let owner_table = owner();
    let mut sink = FakeSink::default();
    let sent = dispatch(
        &mut sink,
        &prefs,
        &before_class_trigger(&extras, &owner_table),
        false,
    )
    .unwrap();
    assert!(sent);
    assert_eq!(sink.shown.len(), 1);
    assert_eq!(sink.shown[0].channel, CHANNEL_BEFORE_CLASS);
}

// ==================== 场景二: 任一门控拦截即整体静默 ====================

#[test]
fn daily_master_switch_off_blocks_dispatch() {
    let mut prefs = prefs_daily_all_on();
    prefs.set_reminder_enabled(false);
    let agenda = empty_agenda();
    let mut sink = FakeSink::default();
    let sent = dispatch(&mut sink, &prefs, &daily_trigger(&agenda), false).unwrap();
    assert!(!sent);
    assert!(sink.shown.is_empty());
}

#[test]
fn before_class_owner_reminder_disabled_blocks_dispatch() {
    let prefs = prefs_before_class("banner");
    let extras = extras();
    let mut disabled_owner = owner();
    disabled_owner.reminder_enabled = false;
    let mut sink = FakeSink::default();
    let sent = dispatch(
        &mut sink,
        &prefs,
        &before_class_trigger(&extras, &disabled_owner),
        false,
    )
    .unwrap();
    assert!(!sent);
    assert!(sink.shown.is_empty());
}

#[test]
fn before_class_holiday_policy_disallow_blocks_dispatch() {
    let prefs = prefs_before_class("banner");
    let extras = extras();
    let owner_table = owner();
    let trigger = DispatchTrigger::BeforeClass {
        extras: &extras,
        owner: Some(&owner_table),
        current_table_id: Some(owner_table.id),
        allow_reminder: false,
        source_label: None,
        fallback_date: today(),
    };
    let mut sink = FakeSink::default();
    let sent = dispatch(&mut sink, &prefs, &trigger, false).unwrap();
    assert!(!sent);
    assert!(sink.shown.is_empty());
}

// ==================== 场景三: 流体云与横幅互斥 ====================

#[test]
fn fluid_and_banner_are_mutually_exclusive() {
    let extras = extras();
    let owner_table = owner();

    // 流体云开启: 走 CHANNEL_FLUID, 即便横幅开关同时关闭也不受影响。
    let mut fluid_prefs = prefs_before_class("fluid");
    let mut fluid_sink = FakeSink::default();
    let fluid_sent = dispatch(
        &mut fluid_sink,
        &fluid_prefs,
        &before_class_trigger(&extras, &owner_table),
        false,
    )
    .unwrap();
    assert!(fluid_sent);
    assert_eq!(fluid_sink.shown[0].channel, CHANNEL_FLUID);
    assert!(!fluid_sink.shown[0].ongoing, "桌面流体云使用普通通知");

    // 横幅开启 (非流体) 且流体 fields 开关被显式关掉也不影响横幅路径:
    // 两种形态二选一, 不会同时产出两条通知。
    let banner_prefs = prefs_before_class("banner");
    let mut banner_sink = FakeSink::default();
    let banner_sent = dispatch(
        &mut banner_sink,
        &banner_prefs,
        &before_class_trigger(&extras, &owner_table),
        false,
    )
    .unwrap();
    assert!(banner_sent);
    assert_eq!(banner_sink.shown.len(), 1);
    assert_eq!(banner_sink.shown[0].channel, CHANNEL_BEFORE_CLASS);
    assert!(!banner_sink.shown[0].ongoing);

    // 非流体且横幅也关闭 (形态互斥双关): 整体静默, 不会回退成任何一种。
    fluid_prefs = prefs_before_class("off");
    let mut none_sink = FakeSink::default();
    let none_sent = dispatch(
        &mut none_sink,
        &fluid_prefs,
        &before_class_trigger(&extras, &owner_table),
        false,
    )
    .unwrap();
    assert!(!none_sent);
    assert!(none_sink.shown.is_empty());
}

// ==================== 场景四: 免打扰抑制 (仅自身通知) ====================

#[test]
fn dnd_suppression_shows_muted_for_both_daily_and_before_class() {
    // 批次 7 核实并改正 (任务点名第 4 项): 安卓免打扰对课前提醒/每日摘要都是
    // "仍展示, 不响铃", 不是整条丢弃; 本测试断言 DND 期间 `dispatch` 仍然
    // 调用了 sink, 只是经 `show_muted` 而不是 `show`。
    let daily_prefs = prefs_daily_all_on();
    let agenda = empty_agenda();
    let mut daily_sink = FakeSink::default();
    let daily_sent =
        dispatch(&mut daily_sink, &daily_prefs, &daily_trigger(&agenda), true).unwrap();
    assert!(daily_sent, "DND 期间仍然算「已发送」, 只是静音展示");
    assert!(daily_sink.shown.is_empty(), "不应该经非静音的 show 落地");
    assert_eq!(
        daily_sink.muted_shown.len(),
        1,
        "必须经 show_muted 落地一条"
    );

    let before_prefs = prefs_before_class("banner");
    let extras = extras();
    let owner_table = owner();
    let mut before_sink = FakeSink::default();
    let before_sent = dispatch(
        &mut before_sink,
        &before_prefs,
        &before_class_trigger(&extras, &owner_table),
        true,
    )
    .unwrap();
    assert!(before_sent, "DND 期间仍然算「已发送」, 只是静音展示");
    assert!(before_sink.shown.is_empty(), "不应该经非静音的 show 落地");
    assert_eq!(
        before_sink.muted_shown.len(),
        1,
        "必须经 show_muted 落地一条"
    );
}

#[test]
fn dnd_not_suppressing_still_allows_dispatch() {
    let prefs = prefs_daily_all_on();
    let agenda = empty_agenda();
    let mut sink = FakeSink::default();
    let sent = dispatch(&mut sink, &prefs, &daily_trigger(&agenda), false).unwrap();
    assert!(sent);
    assert_eq!(sink.shown.len(), 1, "非 DND 时必须经正常 show 落地");
    assert!(sink.muted_shown.is_empty());
}

#[test]
fn dnd_suppression_still_blocked_by_business_gate_before_dnd_matters() {
    // 业务门控 (总开关/子开关/节假日策略等) 与 DND 完全正交: 业务门控拦截时,
    // 不管 dnd_suppressed 是 true 还是 false, 都不应该调用 sink 的任何方法。
    let mut prefs = prefs_daily_all_on();
    prefs.set_reminder_enabled(false);
    let agenda = empty_agenda();
    let mut sink = FakeSink::default();
    let sent = dispatch(&mut sink, &prefs, &daily_trigger(&agenda), true).unwrap();
    assert!(!sent);
    assert!(sink.shown.is_empty());
    assert!(sink.muted_shown.is_empty());
}
