//! desktop-1 课前闹钟预排契约 (CourseNotificationSchedulerTest.kt 逐条移植)
//! + 每日/明日循环闹钟时刻契约 (CourseNotificationScheduler.kt:207-241)
//! + ReminderTableScope.kt 三态开关解析。
//!   时间源注入 (FixedClock), 闹钟落地/账本走 FakeAlarmPort, 全内存零 GUI。

use chrono::{Datelike, NaiveDate, TimeZone, Utc};
use sleepy_app::desktop::reminder::{
    course_date_for_date, courses_on, resolve_reminder_table_scope, resync_before_class,
    semester_status, AlarmExtras, AlarmPort, BeforeClassEnv, Clock, CoursesSource,
    ReminderSchedule, SemesterStatus, BEFORE_CLASS_WINDOW_DAYS, RC_BEFORE_CLASS_BASE,
};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
use std::collections::{BTreeMap, BTreeSet};

const FIXED_TODAY: (i32, u32, u32) = (2026, 10, 7); // 星期三, 与安卓测试同锚

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(FIXED_TODAY.0, FIXED_TODAY.1, FIXED_TODAY.2).unwrap()
}

fn epoch(date: NaiveDate, h: u32, m: u32) -> i64 {
    Utc.from_utc_datetime(&date.and_hms_opt(h, m, 0).unwrap())
        .timestamp_millis()
}

#[derive(Clone)]
struct FixedClock(i64);

impl Clock for FixedClock {
    fn now_epoch_ms(&self) -> i64 {
        self.0
    }
    fn today(&self) -> NaiveDate {
        today()
    }
}

/// PendingIntent 语义替身: 同 requestCode 重复 set 原地覆盖; cancel 记痕。
#[derive(Default)]
struct FakeAlarmPort {
    armed: BTreeMap<i32, i64>,
    extras: BTreeMap<i32, AlarmExtras>,
    cancels: Vec<i32>,
    set_count: usize,
}

impl AlarmPort for FakeAlarmPort {
    fn set_exact(&mut self, request_code: i32, epoch_ms: i64, extras: &AlarmExtras) {
        self.set_count += 1;
        self.armed.insert(request_code, epoch_ms);
        self.extras.insert(request_code, extras.clone());
    }
    fn cancel(&mut self, request_code: i32) {
        self.cancels.push(request_code);
        self.armed.remove(&request_code);
    }
}

fn prefs_with_before_class(enabled: bool, minutes: i32) -> AppPrefs<JsonFilePrefs> {
    let mut p = AppPrefs::new(JsonFilePrefs::in_memory());
    p.set_reminder_enabled(true);
    p.set_before_class_enabled(enabled);
    p.set_before_class_minutes(minutes);
    p
}

fn table(id: i64, start_date: NaiveDate, max_week: i32) -> TimeTable {
    TimeTable {
        id,
        name: "t".into(),
        start_date: start_date.format("%Y-%m-%d").to_string(),
        max_week,
        ..TimeTable::default()
    }
}

fn course(id: i64, day: i32, start_node: i32) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: format!("课{id}"),
        teacher: "师".into(),
        room: "101".into(),
        day,
        start_node,
        step: 1,
        start_week: 1,
        end_week: 20,
        week_type: 0,
        ..Course::default()
    }
}

/// 与安卓 FakeDataSource 同构: byDay + dayMapping 覆写 + holidayDates + transfers。
struct FakeSource {
    tables: Vec<TimeTable>,
    by_day: BTreeMap<i32, Vec<Course>>,
    day_mapping: Option<Box<dyn Fn(NaiveDate) -> i32>>,
    holiday_dates: BTreeSet<NaiveDate>,
    transfers: Vec<HolidayTransferEntry>,
    rules_enabled: bool,
}

impl FakeSource {
    fn new(tables: Vec<TimeTable>, by_day: BTreeMap<i32, Vec<Course>>) -> Self {
        Self {
            tables,
            by_day,
            day_mapping: None,
            holiday_dates: BTreeSet::new(),
            transfers: Vec::new(),
            rules_enabled: false,
        }
    }
}

impl CoursesSource for FakeSource {
    fn reminder_tables(&self) -> Vec<TimeTable> {
        self.tables.clone()
    }
    fn courses_for_day(&self, _table_id: i64, day_of_week: i32) -> Vec<Course> {
        self.by_day.get(&day_of_week).cloned().unwrap_or_default()
    }
    fn all_course_ids(&self) -> Vec<i64> {
        self.by_day.values().flatten().map(|c| c.id).collect()
    }
    fn course_date_for_date(&self, table_id: i64, date: NaiveDate) -> Option<NaiveDate> {
        if !self.transfers.is_empty() {
            return course_date_for_date(date, &self.transfers);
        }
        match &self.day_mapping {
            Some(f) => {
                let dow = f(date);
                Some(
                    date + chrono::Duration::days(
                        (dow - date.weekday().number_from_monday() as i32) as i64,
                    ),
                )
            }
            None => Some(date),
        }
        .map(|d| {
            let _ = table_id;
            d
        })
    }
    fn allows_reminder(&self, table_id: i64, date: NaiveDate) -> bool {
        let _ = table_id;
        if !self.rules_enabled {
            return true;
        }
        !self.holiday_dates.contains(&date)
    }
}

struct Harness {
    prefs: AppPrefs<JsonFilePrefs>,
    ledger: BTreeSet<i32>,
}

impl BeforeClassEnv for Harness {
    fn is_before_class_enabled(&self) -> bool {
        self.prefs.is_before_class_enabled()
    }
    fn before_class_minutes(&self) -> i32 {
        self.prefs.get_before_class_minutes()
    }
    fn load_armed_codes(&self) -> BTreeSet<i32> {
        self.ledger.clone()
    }
    fn save_armed_codes(&mut self, codes: BTreeSet<i32>) {
        self.ledger = codes;
    }
}

fn nine_am() -> i64 {
    epoch(today(), 9, 0)
}

// ==================== 7 天窗口预排 (CourseNotificationSchedulerTest 14 条) ====================

#[test]
fn source_week_course_is_scheduled_on_destination_date() {
    // 安卓 :100-114: 10-07(周三)的每周课调到 10-18 补班日; 双周课(type=2)该周不上。
    let source_date = NaiveDate::from_ymd_opt(2026, 10, 7).unwrap();
    let target = NaiveDate::from_ymd_opt(2026, 10, 18).unwrap();
    let mut source_course = course(91, 3, 1);
    source_course.week_type = 1; // type=1 单周: source 第 5 周命中
    let mut wrong_even = source_course.clone();
    wrong_even.id = 92;
    wrong_even.course_name = "wrongEven".into();
    wrong_even.week_type = 2;
    let mut src = FakeSource::new(
        vec![table(1, NaiveDate::from_ymd_opt(2026, 9, 7).unwrap(), 20)],
        BTreeMap::from([(3, vec![source_course.clone(), wrong_even.clone()])]),
    );
    src.transfers = vec![HolidayTransferEntry {
        source_date,
        target_date: target,
        segment_id: "test".into(),
    }];
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    // 测试替身 today 覆写为 target 日
    struct TargetClock;
    impl Clock for TargetClock {
        fn now_epoch_ms(&self) -> i64 {
            epoch(NaiveDate::from_ymd_opt(2026, 10, 18).unwrap(), 0, 0)
        }
        fn today(&self) -> NaiveDate {
            NaiveDate::from_ymd_opt(2026, 10, 18).unwrap()
        }
    }
    resync_before_class(&TargetClock, &mut env, &src, &mut port);
    let expected = epoch(target, 7, 50);
    assert!(port
        .armed
        .iter()
        .any(|(rc, e)| *e == expected && port.extras[rc].course_name == source_course.course_name));
    assert!(port
        .armed
        .iter()
        .all(|(rc, e)| !(*e == expected && port.extras[rc].course_name == wrong_even.course_name)));
}

#[test]
fn future_course_in_window_arms_one_exact_alarm_at_start_minus_minutes() {
    // 安卓 :117-126: 周三今天, 周五第 1 节 08:00 → 10-09 07:50 一颗。
    let src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(5, vec![course(7, 5, 1)])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    resync_before_class(&FixedClock(nine_am()), &mut env, &src, &mut port);
    let expected = epoch(today() + chrono::Duration::days(2), 7, 50);
    assert_eq!(
        port.armed,
        BTreeMap::from([(RC_BEFORE_CLASS_BASE + 7, expected)])
    );
}

#[test]
fn repeat_resync_is_idempotent_and_never_cancels_still_needed_slots() {
    // 安卓 :129-143: 仍需要的 code 不先撤再排 (中间窗口会丢闹钟)。
    let src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(5, vec![course(7, 5, 1)])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    let clock = FixedClock(nine_am());
    resync_before_class(&clock, &mut env, &src, &mut port);
    let first_armed = port.armed.clone();
    port.cancels.clear();
    port.set_count = 0;
    resync_before_class(&clock, &mut env, &src, &mut port);
    assert!(port.cancels.is_empty(), "仍需要的 code 不能先撤再排");
    assert_eq!(first_armed, port.armed);
    assert_eq!(1, port.set_count);
    assert_eq!(BTreeSet::from([RC_BEFORE_CLASS_BASE + 7]), env.ledger);
}

#[test]
fn table_switch_cancels_old_table_alarms_via_ledger() {
    // 安卓 :146-160。
    let mut src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(5, vec![course(7, 5, 1)])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    let clock = FixedClock(nine_am());
    resync_before_class(&clock, &mut env, &src, &mut port);
    src.tables = vec![table(2, today() - chrono::Duration::days(7), 20)];
    src.by_day = BTreeMap::from([(4, vec![course(8, 4, 1)])]);
    resync_before_class(&clock, &mut env, &src, &mut port);
    assert_eq!(
        port.armed.keys().copied().collect::<BTreeSet<_>>(),
        BTreeSet::from([RC_BEFORE_CLASS_BASE + 8])
    );
    assert!(port.cancels.contains(&(RC_BEFORE_CLASS_BASE + 7)));
    assert_eq!(BTreeSet::from([RC_BEFORE_CLASS_BASE + 8]), env.ledger);
}

#[test]
fn deleted_course_alarm_is_cancelled_via_ledger() {
    // 安卓 :163-178。
    let mut src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(4, vec![course(5, 4, 1)]), (5, vec![course(7, 5, 1)])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    let clock = FixedClock(nine_am());
    resync_before_class(&clock, &mut env, &src, &mut port);
    assert_eq!(
        port.armed.keys().copied().collect::<BTreeSet<_>>(),
        BTreeSet::from([RC_BEFORE_CLASS_BASE + 5, RC_BEFORE_CLASS_BASE + 7])
    );
    src.by_day = BTreeMap::from([(5, vec![course(7, 5, 1)])]);
    resync_before_class(&clock, &mut env, &src, &mut port);
    assert_eq!(
        port.armed.keys().copied().collect::<BTreeSet<_>>(),
        BTreeSet::from([RC_BEFORE_CLASS_BASE + 7])
    );
    assert_eq!(vec![RC_BEFORE_CLASS_BASE + 5], port.cancels);
}

#[test]
fn disabling_before_class_cancels_all_ledger_alarms() {
    // 安卓 :181-192。
    let src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(5, vec![course(7, 5, 1)])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    let clock = FixedClock(nine_am());
    resync_before_class(&clock, &mut env, &src, &mut port);
    env.prefs.set_before_class_enabled(false);
    resync_before_class(&clock, &mut env, &src, &mut port);
    assert!(port.armed.is_empty());
    assert!(env.ledger.is_empty());
}

#[test]
fn vanishing_current_table_cancels_all_ledger_alarms() {
    // 安卓 :195-206。
    let mut src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(5, vec![course(7, 5, 1)])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    let clock = FixedClock(nine_am());
    resync_before_class(&clock, &mut env, &src, &mut port);
    src.tables.clear();
    resync_before_class(&clock, &mut env, &src, &mut port);
    assert!(port.armed.is_empty());
    assert!(env.ledger.is_empty());
}

#[test]
fn transfer_duplicate_occurrence_keeps_only_the_earliest_future_slot() {
    // 安卓 :209-220: 周六(10-10)补周五的课 → 课 7 出现两次只排最早。
    let mut src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(5, vec![course(7, 5, 1)])]),
    );
    let sat = today() + chrono::Duration::days(3);
    src.day_mapping = Some(Box::new(move |d| {
        if d == sat {
            5
        } else {
            d.weekday().number_from_monday() as i32
        }
    }));
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    resync_before_class(&FixedClock(nine_am()), &mut env, &src, &mut port);
    let expected = epoch(today() + chrono::Duration::days(2), 7, 50);
    assert_eq!(
        port.armed,
        BTreeMap::from([(RC_BEFORE_CLASS_BASE + 7, expected)])
    );
}

#[test]
fn days_outside_semester_arm_nothing() {
    // 安卓 :223-230: 学期 30 天后才开始 → 窗口全在学期外。
    let src = FakeSource::new(
        vec![table(1, today() + chrono::Duration::days(30), 20)],
        BTreeMap::from([(5, vec![course(7, 5, 1)])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    resync_before_class(&FixedClock(nine_am()), &mut env, &src, &mut port);
    assert!(port.armed.is_empty());
}

#[test]
fn past_trigger_today_is_skipped_future_week_course_unaffected() {
    // 安卓 :233-244: 今日 08:00 课现在 09:00 已过点跳过; 周五同结构另一门课仍排。
    let src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(3, vec![course(3, 3, 1)]), (5, vec![course(5, 5, 1)])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    resync_before_class(&FixedClock(nine_am()), &mut env, &src, &mut port);
    assert_eq!(
        port.armed.keys().copied().collect::<Vec<_>>(),
        vec![RC_BEFORE_CLASS_BASE + 5]
    );
}

#[test]
fn disabled_switch_arms_nothing() {
    // 安卓 :247-252。
    let src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(5, vec![course(7, 5, 1)])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(false, 10),
        ledger: BTreeSet::new(),
    };
    resync_before_class(&FixedClock(nine_am()), &mut env, &src, &mut port);
    assert!(port.armed.is_empty());
}

#[test]
fn public_holiday_skips_that_day_but_keeps_later_courses() {
    // 安卓 :255-269: 周五法定假跳过, 周六的课保留。
    let holiday = today() + chrono::Duration::days(2);
    let mut src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(5, vec![course(7, 5, 1)]), (6, vec![course(8, 6, 1)])]),
    );
    src.rules_enabled = true;
    src.holiday_dates.insert(holiday);
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    resync_before_class(&FixedClock(nine_am()), &mut env, &src, &mut port);
    let expected = epoch(today() + chrono::Duration::days(3), 7, 50);
    assert_eq!(
        port.armed,
        BTreeMap::from([(RC_BEFORE_CLASS_BASE + 8, expected)])
    );
}

#[test]
fn own_time_course_uses_custom_start_time() {
    // 安卓 :272-279: 15:30 自定义 → 15:20 闹钟。
    let mut c = course(9, 5, 1);
    c.own_time = true;
    c.start_time = "15:30".into();
    let src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(5, vec![c])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    resync_before_class(&FixedClock(nine_am()), &mut env, &src, &mut port);
    let expected = epoch(today() + chrono::Duration::days(2), 15, 20);
    assert_eq!(port.armed.get(&(RC_BEFORE_CLASS_BASE + 9)), Some(&expected));
}

#[test]
fn broken_own_time_is_skipped_without_crash() {
    // 安卓 :282-288: "25:99" 跳过不崩。
    let mut c = course(9, 5, 1);
    c.own_time = true;
    c.start_time = "25:99".into();
    let src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(5, vec![c])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    resync_before_class(&FixedClock(nine_am()), &mut env, &src, &mut port);
    assert!(port.armed.is_empty());
}

// ==================== Fix round 1 F1: split+toIntOrNull 逐字语义 (JDK oracle 实证) ====================
// oracle: kotlin-stdlib 2.4.21 StringsKt.split + toIntOrNull (JDK 直跑):
// "08:00:30"→ok(8,0) 第三段忽略; "+8:+30"→ok(8,30); "99999999999:00"→null 跳过;
// "８:００" 全角数字→ok(8,0) (Character.digit); "8 : 00" 分量内空白→null 跳过
// (审查修法描述中该形态"可排闹钟"与实测相反, 以 oracle 为准, 见报告 Fix round 1)。

fn resync_single_own_time_course(start: &str) -> FakeAlarmPort {
    let mut c = course(9, 5, 1);
    c.own_time = true;
    c.start_time = start.into();
    let src = FakeSource::new(
        vec![table(1, today() - chrono::Duration::days(7), 20)],
        BTreeMap::from([(5, vec![c])]),
    );
    let mut port = FakeAlarmPort::default();
    let mut env = Harness {
        prefs: prefs_with_before_class(true, 10),
        ledger: BTreeSet::new(),
    };
    resync_before_class(&FixedClock(nine_am()), &mut env, &src, &mut port);
    port
}

#[test]
fn own_time_with_seconds_third_segment_is_ignored() {
    // :316-320 split 后只取前两段, "08:00:30" 安卓正常排闹钟。
    let port = resync_single_own_time_course("08:00:30");
    let expected = epoch(today() + chrono::Duration::days(2), 7, 50);
    assert_eq!(port.armed.get(&(RC_BEFORE_CLASS_BASE + 9)), Some(&expected));
}

#[test]
fn own_time_plus_sign_components_parse_like_kotlin() {
    let port = resync_single_own_time_course("+8:+30");
    let expected = epoch(today() + chrono::Duration::days(2), 8, 20);
    assert_eq!(port.armed.get(&(RC_BEFORE_CLASS_BASE + 9)), Some(&expected));
}

#[test]
fn own_time_fullwidth_digits_parse_like_character_digit() {
    // toIntOrNull 走 Character.digit, 全角数字合法 (oracle 实证 ok=true)。
    let port = resync_single_own_time_course("８:００");
    let expected = epoch(today() + chrono::Duration::days(2), 7, 50);
    assert_eq!(port.armed.get(&(RC_BEFORE_CLASS_BASE + 9)), Some(&expected));
}

#[test]
fn own_time_inner_whitespace_is_not_trimmed_and_skips_course() {
    // toIntOrNull 不剥分量内空白: "8 : 00" h=null → 跳课 (oracle 实证 ok=false)。
    assert!(resync_single_own_time_course("8 : 00").armed.is_empty());
}

#[test]
fn own_time_supplementary_plane_digits_are_skipped_like_kotlin_char_iteration() {
    // Kotlin toIntOrNull 按 UTF-16 Char 迭代, Character.digit(char,10) 只及 BMP;
    // 增补平面 Nd (数学双线数字 U+1D7E0/U+1D7D8) 在安卓 null 跳课
    // (JDK oracle SuppOracle: toIntOrNull(supp8)=null; digit(codePoint)=8 但 char 代理项=-1)。
    // 单位数分钟形态 "𝟠:𝟘": 旧实现块首回退算法在相邻增补 Nd 块间永不遇非 Nd,
    // 全部增补数字误映射 9 → 误排 09:09 闹钟 (方向与 F1 相反: 收了安卓拒的课)。
    // 复审原例 "𝟠:𝟘𝟘" 因 m=99 越界被范围检查偶然拒绝, 不构成红证, 故用单位数分钟。
    assert!(resync_single_own_time_course("\u{1D7E0}:\u{1D7D8}")
        .armed
        .is_empty());
    // 双位数分钟形态一并锁定 (修复后两形态皆跳)。
    assert!(
        resync_single_own_time_course("\u{1D7E0}:\u{1D7D8}\u{1D7D8}")
            .armed
            .is_empty()
    );
}

#[test]
fn own_time_overflow_component_is_skipped_not_wrapped() {
    assert!(resync_single_own_time_course("99999999999:00")
        .armed
        .is_empty());
}

#[test]
fn window_is_seven_calendar_days_from_today() {
    assert_eq!(7, BEFORE_CLASS_WINDOW_DAYS);
}

// ==================== 每日/明日/重同步循环闹钟时刻 (scheduleDailyAlarm/scheduleBeforeClassDaily) ====================

fn reminder_prefs() -> AppPrefs<JsonFilePrefs> {
    let mut p = AppPrefs::new(JsonFilePrefs::in_memory());
    p.set_reminder_enabled(true);
    p
}

#[test]
fn master_off_disables_all_three_paths() {
    let p = AppPrefs::new(JsonFilePrefs::in_memory()); // master 默认 false
    let s = ReminderSchedule::compute(&FixedClock(epoch(today(), 6, 0)), &p);
    assert!(s.daily_next_epoch_ms.is_none());
    assert!(s.tomorrow_next_epoch_ms.is_none());
    assert!(s.resync_next_epoch_ms.is_none());
}

#[test]
fn daily_default_time_is_seven_am_and_sub_switches_are_independent() {
    // today 默认 true; tomorrow 默认 false; before_class 默认 false。
    let p = reminder_prefs();
    let s = ReminderSchedule::compute(&FixedClock(epoch(today(), 6, 0)), &p);
    assert_eq!(s.daily_next_epoch_ms, Some(epoch(today(), 7, 0)));
    assert!(s.tomorrow_next_epoch_ms.is_none());
    assert!(s.resync_next_epoch_ms.is_none());
}

#[test]
fn daily_alarm_at_exact_target_rolls_to_tomorrow_but_resync_stays_today() {
    // 缺陷保留: daily 用 !isBefore (等于目标也顺延次日, :222);
    // resync 用 isAfter (等于 00:05 仍排今天, :237)。两路边界语义不同, 1:1 照搬。
    let mut p = reminder_prefs();
    p.set_before_class_enabled(true);
    let s = ReminderSchedule::compute(&FixedClock(epoch(today(), 7, 0)), &p);
    assert_eq!(
        s.daily_next_epoch_ms,
        Some(epoch(today() + chrono::Duration::days(1), 7, 0))
    );
    let s005 = ReminderSchedule::compute(&FixedClock(epoch(today(), 0, 5)), &p);
    assert_eq!(s005.resync_next_epoch_ms, Some(epoch(today(), 0, 5)));
    let s006 = ReminderSchedule::compute(&FixedClock(epoch(today(), 0, 6)), &p);
    assert_eq!(
        s006.resync_next_epoch_ms,
        Some(epoch(today() + chrono::Duration::days(1), 0, 5))
    );
}

#[test]
fn tomorrow_reminder_default_time_is_ten_pm() {
    let mut p = reminder_prefs();
    p.set_tomorrow_reminder_enabled(true);
    let s = ReminderSchedule::compute(&FixedClock(epoch(today(), 21, 0)), &p);
    assert_eq!(s.tomorrow_next_epoch_ms, Some(epoch(today(), 22, 0)));
    let s2 = ReminderSchedule::compute(&FixedClock(epoch(today(), 23, 0)), &p);
    assert_eq!(
        s2.tomorrow_next_epoch_ms,
        Some(epoch(today() + chrono::Duration::days(1), 22, 0))
    );
}

#[test]
fn daily_sub_switch_off_silences_today_but_not_tomorrow() {
    let mut p = reminder_prefs();
    p.set_today_reminder_enabled(false);
    p.set_tomorrow_reminder_enabled(true);
    let s = ReminderSchedule::compute(&FixedClock(epoch(today(), 6, 0)), &p);
    assert!(s.daily_next_epoch_ms.is_none());
    assert_eq!(s.tomorrow_next_epoch_ms, Some(epoch(today(), 22, 0)));
}

#[test]
fn daily_group_switch_off_silences_both_recurring_paths_but_not_before_class() {
    // scheduleAll :129-136: daily_reminder 是 today/tomorrow 的组开关; 课前独立。
    let mut p = reminder_prefs();
    p.set_daily_reminder_enabled(false);
    p.set_tomorrow_reminder_enabled(true);
    p.set_before_class_enabled(true);
    let s = ReminderSchedule::compute(&FixedClock(epoch(today(), 6, 0)), &p);
    assert!(s.daily_next_epoch_ms.is_none());
    assert!(s.tomorrow_next_epoch_ms.is_none());
    assert!(s.resync_next_epoch_ms.is_some());
}

#[test]
fn broken_time_prefs_clamp_instead_of_crash() {
    // :214-216 钳制语义: "07:60"→07:59; 小时破损→fallback; 空串→fallback 全量。
    let mut p = reminder_prefs();
    p.set_daily_reminder_time("07:60");
    let s = ReminderSchedule::compute(&FixedClock(epoch(today(), 6, 0)), &p);
    assert_eq!(s.daily_next_epoch_ms, Some(epoch(today(), 7, 59)));
    p.set_daily_reminder_time("xx:30");
    let s = ReminderSchedule::compute(&FixedClock(epoch(today(), 6, 0)), &p);
    assert_eq!(s.daily_next_epoch_ms, Some(epoch(today(), 7, 30)));
    p.set_daily_reminder_time("");
    let s = ReminderSchedule::compute(&FixedClock(epoch(today(), 6, 0)), &p);
    assert_eq!(s.daily_next_epoch_ms, Some(epoch(today(), 7, 0)));
    p.set_daily_reminder_time("25:99");
    let s = ReminderSchedule::compute(&FixedClock(epoch(today(), 6, 0)), &p);
    assert_eq!(s.daily_next_epoch_ms, Some(epoch(today(), 23, 59)));
    p.set_daily_reminder_time("-1:-5");
    let s = ReminderSchedule::compute(&FixedClock(epoch(today(), 6, 0)), &p);
    // 钳到 00:00, 当前 06:00 已过点 → 次日 00:00
    assert_eq!(
        s.daily_next_epoch_ms,
        Some(epoch(today() + chrono::Duration::days(1), 0, 0))
    );
}

// ==================== ReminderTableScope (三态开关解析) ====================

#[test]
fn reminder_scope_without_override_only_selected_table_reminds() {
    let mut a = table(1, today(), 20);
    a.is_default = true;
    let b = table(2, today(), 20);
    let resolved = resolve_reminder_table_scope(&[a.clone(), b.clone()], Some(2));
    assert!(!resolved[0].reminder_enabled);
    assert!(resolved[1].reminder_enabled);
    // 选中 id 不存在 → isDefault 兜底
    let resolved = resolve_reminder_table_scope(&[a.clone(), b.clone()], Some(99));
    assert!(resolved[0].reminder_enabled);
    assert!(!resolved[1].reminder_enabled);
}

#[test]
fn reminder_scope_with_any_override_switches_to_per_table_mode() {
    let mut a = table(1, today(), 20);
    a.is_default = true;
    let mut b = table(2, today(), 20);
    b.reminder_override = Some(true);
    let resolved = resolve_reminder_table_scope(&[a.clone(), b.clone()], Some(1));
    // 有任一 override → 全部按 override==true 判定, 选中/默认不再兜底
    assert!(!resolved[0].reminder_enabled);
    assert!(resolved[1].reminder_enabled);
    // override=false 显式关
    a.reminder_override = Some(false);
    let resolved = resolve_reminder_table_scope(&[a, b], Some(1));
    assert!(!resolved[0].reminder_enabled);
    assert!(resolved[1].reminder_enabled);
}

// ==================== courses_on / semester 边界 (coursesOn 默认实现) ====================

#[test]
fn semester_status_normalizes_non_monday_start_to_week_monday() {
    // issue#5 口径: startDate=2026-09-01(周二) 归一到 08-31 周一。
    let t = NaiveDate::from_ymd_opt(2026, 9, 1).unwrap();
    assert_eq!(
        semester_status("2026-09-01", 20, t),
        SemesterStatus::InRange
    );
    // 坏日期 → IN_RANGE (安卓 catch 兜底)
    assert_eq!(semester_status("bad", 20, t), SemesterStatus::InRange);
    // 学期前 / 学期后
    assert_eq!(
        semester_status(
            "2026-09-07",
            20,
            NaiveDate::from_ymd_opt(2026, 9, 6).unwrap()
        ),
        SemesterStatus::BeforeStart
    );
    assert_eq!(
        semester_status(
            "2026-09-07",
            1,
            NaiveDate::from_ymd_opt(2026, 9, 14).unwrap()
        ),
        SemesterStatus::AfterEnd
    );
}

#[test]
fn courses_on_merges_week_courses_from_source_day_and_fixed_courses() {
    let tbl = table(1, NaiveDate::from_ymd_opt(2026, 9, 7).unwrap(), 20);
    let mut fixed = course(50, 7, 1);
    fixed.fixed_date = Some("2026-10-18".into());
    let weekly = course(91, 3, 1);
    let src = FakeSource::new(
        vec![tbl.clone()],
        BTreeMap::from([(3, vec![weekly.clone()]), (7, vec![fixed.clone()])]),
    );
    let target = NaiveDate::from_ymd_opt(2026, 10, 18).unwrap(); // 周日
    let got = courses_on(&src, &tbl, target);
    // 周日自然无周课; fixed 恒在; 调休映射后 source=周三的周课并入
    assert!(got.iter().any(|c| c.id == 50));
    let mut src2 = FakeSource::new(
        vec![tbl.clone()],
        BTreeMap::from([(3, vec![weekly.clone()]), (7, vec![fixed.clone()])]),
    );
    src2.transfers = vec![HolidayTransferEntry {
        source_date: NaiveDate::from_ymd_opt(2026, 10, 14).unwrap(),
        target_date: target,
        segment_id: "s".into(),
    }];
    let got2 = courses_on(&src2, &tbl, target);
    assert!(
        got2.iter().any(|c| c.id == 91),
        "补班日按 source 星期取周课"
    );
    assert!(got2.iter().any(|c| c.id == 50));
    // 放假日 (source 命中) → 无周课, fixed 保留
    let holiday = NaiveDate::from_ymd_opt(2026, 10, 14).unwrap();
    let got3 = courses_on(&src2, &tbl, holiday);
    assert!(got3.iter().all(|c| c.id != 91));
}
