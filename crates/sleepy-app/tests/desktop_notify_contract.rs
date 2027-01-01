//! desktop-1 通知内容层契约 (BeforeClassNotifyReceiver.handle :763-841 +
//! sendScheduleSummary :627-703 + DailyNotifyReceiver/TomorrowNotifyReceiver 门控重查)。
//! 文案逐字来自基线 strings.xml; 平台落地抽 NotificationSink, 测试 Fake, 零真通知。

use chrono::{NaiveDate, NaiveDateTime};
use sleepy_app::desktop::agenda::{
    build_daily_agenda, build_daily_schedule_summary, DailyTableCourses,
};
use sleepy_app::desktop::notify::{
    before_class_notification, daily_fire_allowed, daily_summary_notification,
    suppress_notification, DesktopNotification, NotificationSink,
};
use sleepy_app::desktop::reminder::{
    AlarmExtras, CHANNEL_BEFORE_CLASS, CHANNEL_DAILY, CHANNEL_FLUID, NOTIFY_BEFORE_CLASS_BASE,
    NOTIFY_DAILY, NOTIFY_TOMORROW_DAILY,
};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore};

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 7).unwrap()
}

fn prefs_before_class(mode: &str) -> AppPrefs<JsonFilePrefs> {
    let mut p = AppPrefs::new(JsonFilePrefs::in_memory());
    p.set_reminder_enabled(true);
    p.set_before_class_enabled(true);
    p.set_before_class_mode(mode);
    p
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

fn owner(enabled: bool) -> TimeTable {
    TimeTable {
        id: 1,
        name: "主课表".into(),
        reminder_enabled: enabled,
        ..TimeTable::default()
    }
}

fn fire(
    p: &AppPrefs<JsonFilePrefs>,
    e: &AlarmExtras,
    owner: Option<&TimeTable>,
    current: Option<i64>,
    allow: bool,
    label: Option<&str>,
) -> Option<DesktopNotification> {
    before_class_notification(p, e, owner, current, allow, label, today())
}

// ==================== 课前通知门控 (BeforeClassNotifyReceiver.onReceive/handle) ====================

#[test]
fn master_or_before_class_off_silences_before_class_notification() {
    let tbl = owner(true);
    let mut p = prefs_before_class("banner");
    p.set_reminder_enabled(false);
    assert!(fire(&p, &extras(), Some(&tbl), Some(1), true, None).is_none());
    let mut p2 = prefs_before_class("banner");
    p2.set_before_class_enabled(false);
    assert!(fire(&p2, &extras(), Some(&tbl), Some(1), true, None).is_none());
}

#[test]
fn missing_or_disabled_owner_table_silences_notification() {
    let p = prefs_before_class("banner");
    assert!(fire(&p, &extras(), None, Some(1), true, None).is_none());
    let off = owner(false);
    assert!(fire(&p, &extras(), Some(&off), Some(1), true, None).is_none());
}

#[test]
fn holiday_policy_denial_silences_notification() {
    let p = prefs_before_class("banner");
    let tbl = owner(true);
    assert!(fire(&p, &extras(), Some(&tbl), Some(1), false, None).is_none());
}

#[test]
fn neither_banner_nor_fluid_mode_silences_notification() {
    // 形态互斥单一 mode 真值: 第三值 (非法/空) 两形态皆关 → 静默 (:780)。
    let p = prefs_before_class("neither");
    let tbl = owner(true);
    assert!(fire(&p, &extras(), Some(&tbl), Some(1), true, None).is_none());
}

#[test]
fn fluid_alarm_from_non_current_table_is_skipped() {
    // 流体云严格跟随当前课表 (:751-753): 闹钟表 != 当前表 → 跳过。
    let p = prefs_before_class("fluid");
    let tbl = owner(true);
    assert!(fire(&p, &extras(), Some(&tbl), Some(2), true, None).is_none());
    // 当前表未知 (None) 不拦 (:751 currentTableId != null 才拦)。
    assert!(fire(&p, &extras(), Some(&tbl), None, true, None).is_some());
}

// ==================== 课前通知内容 ====================

#[test]
fn banner_body_is_compact_time_room_with_source_suffix() {
    let p = prefs_before_class("banner");
    let tbl = owner(true);
    let n = fire(&p, &extras(), Some(&tbl), Some(1), true, Some("辅修")).unwrap();
    assert_eq!(NOTIFY_BEFORE_CLASS_BASE, n.id);
    assert_eq!(CHANNEL_BEFORE_CLASS, n.channel);
    assert_eq!("高等数学", n.title);
    assert_eq!("08:00 开始 · 101〔辅修〕", n.body);
    assert!(!n.ongoing);
}

#[test]
fn banner_blank_room_and_time_use_visible_fallbacks() {
    let p = prefs_before_class("banner");
    let tbl = owner(true);
    let mut e = extras();
    e.room = "".into();
    e.start_time = "".into();
    let n = fire(&p, &e, Some(&tbl), Some(1), true, None).unwrap();
    assert_eq!("时间待定 开始 · 未知教室", n.body);
}

#[test]
fn fluid_body_joins_selected_fields_in_fixed_order() {
    let mut p = prefs_before_class("fluid");
    let tbl = owner(true);
    let n = fire(&p, &extras(), Some(&tbl), Some(1), true, None).unwrap();
    assert_eq!(CHANNEL_FLUID, n.channel);
    assert!(!n.ongoing);
    // 默认字段集 name,time,room,teacher; 顺序恒 name→time→room→teacher (:782-787)。
    assert_eq!("高等数学  ·  08:00  ·  101  ·  张三", n.body);
    p.store_mut()
        .put_string("before_class_fluid_fields", "time,name");
    let n2 = fire(&p, &extras(), Some(&tbl), Some(1), true, None).unwrap();
    assert_eq!("高等数学  ·  08:00", n2.body);
}

#[test]
fn fluid_blank_room_and_teacher_are_dropped_and_empty_fields_fall_back_to_name() {
    let mut p = prefs_before_class("fluid");
    let tbl = owner(true);
    let mut e = extras();
    e.room = "".into();
    e.teacher = "".into();
    let n = fire(&p, &e, Some(&tbl), Some(1), true, None).unwrap();
    assert_eq!("高等数学  ·  08:00", n.body);
    p.store_mut()
        .put_string("before_class_fluid_fields", "room,teacher");
    let n2 = fire(&p, &e, Some(&tbl), Some(1), true, None).unwrap();
    assert_eq!("高等数学", n2.body);
}

// ==================== Fix round 1 M2: ifBlank/isNotBlank 走 Kotlin 口径 (JDK oracle 实证) ====================

#[test]
fn figure_space_only_room_falls_back_to_unknown_room() {
    // handle :777 room.ifBlank; JDK oracle isBlank(U+2007)=true → 未知教室。
    let p = prefs_before_class("banner");
    let tbl = owner(true);
    let mut e = extras();
    e.room = "\u{2007}".into();
    let n = fire(&p, &e, Some(&tbl), Some(1), true, None).unwrap();
    assert_eq!("08:00 开始 · 未知教室", n.body);
}

#[test]
fn nel_only_room_is_non_blank_and_kept_in_fluid_body() {
    // JDK oracle isBlank(U+0085)=false → 流体 room 字段保留原串。
    // Rust trim 误剥 NEL → 曾误丢字段。
    let p = prefs_before_class("fluid");
    let tbl = owner(true);
    let mut e = extras();
    e.room = "\u{0085}".into();
    let n = fire(&p, &e, Some(&tbl), Some(1), true, None).unwrap();
    assert_eq!("高等数学  ·  08:00  ·  \u{0085}  ·  张三", n.body);
}

// ==================== 每日/明日摘要 (sendScheduleSummary) ====================

fn agenda_with(
    courses: Vec<Course>,
    tables: Vec<TimeTable>,
    date: NaiveDate,
) -> sleepy_app::desktop::agenda::DailyAgenda {
    let inputs: Vec<DailyTableCourses> = tables
        .iter()
        .map(|t| DailyTableCourses {
            table: t.clone(),
            courses: courses
                .iter()
                .filter(|c| c.table_id == t.id)
                .cloned()
                .collect(),
        })
        .collect();
    let summary = build_daily_schedule_summary(&inputs);
    build_daily_agenda(date, &summary, &tables)
}

fn math_course(id: i64, table_id: i64, start: &str) -> Course {
    Course {
        id,
        table_id,
        group_id: format!("g{id}"),
        course_name: "Math".into(),
        day: 3,
        start_node: 1,
        step: 1,
        start_week: 1,
        end_week: 20,
        week_type: 0,
        room: "101".into(),
        teacher: "A".into(),
        own_time: true,
        start_time: start.into(),
        end_time: "09:00".into(),
        ..Course::default()
    }
}

#[test]
fn suppressed_agenda_sends_nothing() {
    let a = agenda_with(vec![], vec![owner(true)], today());
    assert!(daily_summary_notification(&a, true, false, today()).is_none());
}

#[test]
fn no_course_today_and_tomorrow_use_their_own_titles() {
    let a = agenda_with(vec![], vec![owner(true)], today());
    let n = daily_summary_notification(&a, false, false, today()).unwrap();
    assert_eq!(NOTIFY_DAILY, n.id);
    assert_eq!(CHANNEL_DAILY, n.channel);
    assert_eq!("今天没有课", n.title);
    assert_eq!("好好休息，享受一天！", n.body);
    let tomorrow = today() + chrono::Duration::days(1);
    let a2 = agenda_with(vec![], vec![owner(true)], tomorrow);
    let n2 = daily_summary_notification(&a2, false, true, today()).unwrap();
    assert_eq!(NOTIFY_TOMORROW_DAILY, n2.id);
    assert_eq!("明天没有课", n2.title);
    assert_eq!(n.agenda_date, Some(today()));
    assert_eq!(n2.agenda_date, Some(tomorrow));
}

#[test]
fn other_relative_day_uses_date_wording() {
    let far = today() + chrono::Duration::days(3);
    let a = agenda_with(vec![], vec![owner(true)], far);
    let n = daily_summary_notification(&a, false, false, today()).unwrap();
    assert_eq!(format!("{} 没有课", far.format("%Y-%m-%d")), n.title);
}

#[test]
fn with_courses_title_counts_items_and_body_previews_first_line() {
    let a = agenda_with(
        vec![math_course(1, 1, "08:00"), math_course(2, 1, "10:00")],
        vec![owner(true)],
        today(),
    );
    let n = daily_summary_notification(&a, false, false, today()).unwrap();
    assert_eq!("今天有 2 次课", n.title);
    assert_eq!("首课 08:00 · Math · 101", n.body);
    // 单表无来源标注; expanded 只有可见行。
    assert_eq!("08:00 · Math · 101\n10:00 · Math · 101", n.expanded);
    let tomorrow = today() + chrono::Duration::days(1);
    let a2 = agenda_with(
        vec![math_course(1, 1, "08:00")],
        vec![owner(true)],
        tomorrow,
    );
    let n2 = daily_summary_notification(&a2, false, true, today()).unwrap();
    assert_eq!("明天有 1 次课", n2.title);
}

#[test]
fn daily_body_and_expanded_lines_preserve_nonzero_seconds() {
    for (start, expected_start) in [
        ("08:00:30", "08:00:30"),
        ("08:00:00", "08:00"),
        ("08:00:00.1", "08:00:00.100"),
    ] {
        let a = agenda_with(vec![math_course(1, 1, start)], vec![owner(true)], today());
        for locale in ["zh-CN", "en"] {
            let n = sleepy_app::desktop::notify::daily_summary_notification_locale(
                &a,
                false,
                false,
                today(),
                locale,
            )
            .unwrap();
            let line = format!("{expected_start} · Math · 101");
            assert!(n.body.ends_with(&line), "{}", n.body);
            assert_eq!(n.expanded, line);
        }
    }
}

#[test]
fn daily_click_payload_carries_agenda_date_for_populated_and_empty_summaries() {
    for (target, tomorrow) in [(today(), false), (today().succ_opt().unwrap(), true)] {
        for courses in [vec![], vec![math_course(1, 1, "08:00:30")]] {
            let agenda = agenda_with(courses, vec![owner(true)], target);
            let n = daily_summary_notification(&agenda, false, tomorrow, today()).unwrap();
            let payload = sleepy_app::desktop::platform::notify::notification_payload(&n);
            let action = payload.agenda_action.unwrap();
            assert_eq!(n.agenda_date, Some(target));
            assert_eq!(action.date, target);
            assert_eq!(
                action.key(),
                sleepy_app::screens::today::model::agenda_route_identity(target)
            );
            let builder =
                sleepy_app::desktop::platform::notify::notification_builder(&payload, false);
            assert_eq!(
                builder.actions,
                vec![
                    "default".to_string(),
                    n.title.clone(),
                    action.key(),
                    n.title
                ]
            );
        }
    }
    let before = fire(
        &prefs_before_class("banner"),
        &extras(),
        Some(&owner(true)),
        Some(1),
        true,
        None,
    )
    .unwrap();
    assert_eq!(before.agenda_date, None);
    assert_eq!(
        sleepy_app::desktop::platform::notify::notification_payload(&before).agenda_action,
        None
    );
}

#[test]
fn multi_table_expanded_prepends_source_count_and_caps_preview_at_six() {
    let t2 = TimeTable {
        id: 2,
        name: "辅修".into(),
        reminder_enabled: true,
        ..TimeTable::default()
    };
    let courses: Vec<Course> = (1..=9)
        .map(|i| math_course(i, 1, &format!("{:02}:00", 7 + i)))
        .collect();
    let a = agenda_with(courses, vec![owner(true), t2], today());
    let n = daily_summary_notification(&a, false, false, today()).unwrap();
    // :694 来源计数行用 agenda.tableCount (参与条目的表数=1), 不是 enabled 表总数 (2);
    // 空表保留归属标注但不膨胀计数 (DailyAgendaTest enabledEmptyTable 同语义)。
    assert!(
        n.expanded.starts_with("1 张课表\n"),
        "expanded = {}",
        n.expanded
    );
    assert!(
        n.expanded.ends_with("\n另有 3 次课"),
        "expanded = {}",
        n.expanded
    );
    // 可见 6 行 + 来源行 + 更多行 = 8 行。
    assert_eq!(8, n.expanded.lines().count());
}

#[test]
fn receiver_gate_recheck_matches_android_receiver_conditions() {
    // DailyNotifyReceiver :593-596: master && daily && today;
    // TomorrowNotifyReceiver :612-615: master && daily && tomorrow。
    let mut p = AppPrefs::new(JsonFilePrefs::in_memory());
    assert!(!daily_fire_allowed(&p, false));
    p.set_reminder_enabled(true);
    assert!(daily_fire_allowed(&p, false)); // today 默认 true
    assert!(!daily_fire_allowed(&p, true)); // tomorrow 默认 false
    p.set_tomorrow_reminder_enabled(true);
    assert!(daily_fire_allowed(&p, true));
    p.set_daily_reminder_enabled(false);
    assert!(!daily_fire_allowed(&p, false));
    assert!(!daily_fire_allowed(&p, true));
}

// ==================== DND 抑制 (桌面对位) ====================

fn interval() -> (NaiveDateTime, NaiveDateTime) {
    (
        today().and_hms_opt(8, 0, 0).unwrap(),
        today().and_hms_opt(9, 40, 0).unwrap(),
    )
}

#[test]
fn class_dnd_suppresses_only_inside_class_intervals() {
    let iv = vec![interval()];
    let inside = today().and_hms_opt(8, 30, 0).unwrap();
    let outside = today().and_hms_opt(10, 0, 0).unwrap();
    assert!(suppress_notification(true, &iv, inside));
    assert!(!suppress_notification(true, &iv, outside));
    assert!(!suppress_notification(false, &iv, inside));
    // 边界: 起点含, 终点不含。
    assert!(suppress_notification(
        true,
        &iv,
        today().and_hms_opt(8, 0, 0).unwrap()
    ));
    assert!(!suppress_notification(
        true,
        &iv,
        today().and_hms_opt(9, 40, 0).unwrap()
    ));
}

// ==================== Sink 接缝 ====================

#[derive(Default)]
struct FakeSink {
    shown: Vec<DesktopNotification>,
}

impl NotificationSink for FakeSink {
    fn show(&mut self, notification: &DesktopNotification) -> Result<(), String> {
        self.shown.push(notification.clone());
        Ok(())
    }
}

#[test]
fn sink_receives_the_exact_notification_model() {
    let p = prefs_before_class("banner");
    let tbl = owner(true);
    let n = fire(&p, &extras(), Some(&tbl), Some(1), true, None).unwrap();
    let mut sink = FakeSink::default();
    sink.show(&n).unwrap();
    assert_eq!(vec![n], sink.shown);
}
