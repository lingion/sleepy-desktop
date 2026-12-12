//! 提醒调度 1:1 语义移植 (基线 b356e2349)。
//!
//! 权威源:
//! - widget/notification/CourseNotificationScheduler.kt:
//!   scheduleAll :117-148 / scheduleDailyAlarm :207-226 / scheduleBeforeClassDaily :230-241 /
//!   resyncBeforeClassLocked :259-282 / collectTableSlots :285-351 /
//!   BeforeClassEnv/DataSource/AlarmPort :457-493 / coursesOn :474-481。
//! - data/repository/ReminderTableScope.kt:6-19。
//! - widget/notification/DailyScheduleSummary.kt、DailyAgenda.kt、DailyAgendaLoader.kt。
//! - util/HolidayReminderPolicy.kt 五规则 (:22-64; core-5 尚未开工, 真源暂落本文件,
//!   core-5 派单以本文件为迁移源, 禁双实现)。
//! - util/DateUtils.kt semesterStatus/currentWeek/mondayOf (:21-58)。
//! - util/HolidayRange.kt HolidayTransferOps.courseDateForDate (:151-156) last-wins。
//!
//! 时间源注入: 全部纯函数无 `now()`; 测试假时钟 (FixedClock) 可复现红绿。
//! 闹钟落地/账本/数据源走 trait, 测试 Fake; 桌面平台端口 (notify-rust) 见
//! `NotificationSink` 注释, 真实平台行为归 CI。本文件不发真通知、不建 GUI。

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike, Utc};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};
use sleepy_core::time_table::parse_nodes;
use std::collections::BTreeSet;

// ==================== 常量 (CourseNotificationScheduler.kt:74-115) ====================

pub const RC_DAILY: i32 = 1;
pub const RC_TOMORROW_DAILY: i32 = 3;
pub const RC_BEFORE_CLASS_SCHEDULER: i32 = 2;
pub const RC_BEFORE_CLASS_BASE: i32 = 100;
pub const BEFORE_CLASS_WINDOW_DAYS: usize = 7;
pub const NOTIFY_DAILY: i32 = 1001;
pub const NOTIFY_TOMORROW_DAILY: i32 = 1002;
pub const NOTIFY_BEFORE_CLASS_BASE: i32 = 2000;
pub const CHANNEL_DAILY: &str = "sleepy_daily";
pub const CHANNEL_BEFORE_CLASS: &str = "sleepy_before_class";
pub const CHANNEL_FLUID: &str = "sleepy_fluid_v2";
/// 每日重同步闹钟时刻 (:235 LocalTime.of(0, 5))。
pub const RESYNC_HOUR: u32 = 0;
pub const RESYNC_MINUTE: u32 = 5;

// ==================== 注入端口 ====================

/// 业务时钟。默认 `now_local` 由 epoch 按 UTC 反推, 仅供假时钟; 桌面生产实现
/// 必须覆写为本地时区 (对位 Android AppClock business zone Asia/Shanghai)。
pub trait Clock {
    fn now_epoch_ms(&self) -> i64;
    fn today(&self) -> NaiveDate;
    fn now_local(&self) -> NaiveDateTime {
        chrono::DateTime::from_timestamp_millis(self.now_epoch_ms())
            .expect("injected epoch out of range")
            .naive_utc()
    }
    fn epoch_ms_of(&self, local: NaiveDateTime) -> i64 {
        Utc.from_utc_datetime(&local).timestamp_millis()
    }
}

/// 课前提醒环境值 (BeforeClassEnv :457-465)。
pub trait BeforeClassEnv {
    fn is_before_class_enabled(&self) -> bool;
    fn before_class_minutes(&self) -> i32;
    fn load_armed_codes(&self) -> BTreeSet<i32>;
    fn save_armed_codes(&mut self, codes: BTreeSet<i32>);
}

/// 课前提醒数据源 (BeforeClassDataSource :468-487)。
/// `reminder_tables` 语义 = ReminderTableScope 解析后的列表 (仅 reminder_enabled)。
pub trait CoursesSource {
    fn reminder_tables(&self) -> Vec<TimeTable>;
    fn courses_for_day(&self, table_id: i64, day_of_week: i32) -> Vec<Course>;
    fn all_course_ids(&self) -> Vec<i64>;
    /// 取课语义: 补班日→sourceDate; 放假日→None; 未映射=自然日。
    fn course_date_for_date(&self, table_id: i64, date: NaiveDate) -> Option<NaiveDate>;
    /// 节假日策略允许提醒 (HolidayReminderPolicyAdapter.decide(...).allowReminder)。
    fn allows_reminder(&self, table_id: i64, date: NaiveDate) -> bool;
    /// 作息表按日期水合 (TimeTableEntity.hydratedWith, :89-94)。core-5 落地前默认原样。
    fn effective_time_json(&self, table: &TimeTable, _date: NaiveDate) -> String {
        table.time_json.clone()
    }
}

/// 课前闹钟 extras (:330-346)。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AlarmExtras {
    pub course_name: String,
    pub room: String,
    pub teacher: String,
    pub start_time: String,
    pub end_time: String,
    pub start_node: i32,
    pub notify_epoch: i64,
    pub class_epoch: i64,
    pub table_id: i64,
    pub reminder_date: String,
}

/// 闹钟落地端口 (BeforeClassAlarmPort :490-493)。requestCode 同码 set 原地覆盖。
pub trait AlarmPort {
    fn set_exact(&mut self, request_code: i32, epoch_ms: i64, extras: &AlarmExtras);
    fn cancel(&mut self, request_code: i32);
}

// ==================== 日期/周次 (DateUtils.kt:19-58 逐字) ====================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemesterStatus {
    BeforeStart,
    InRange,
    AfterEnd,
}

/// 归一到所在周周一 (:57-58 previousOrSame(MONDAY))。
fn monday_of(date: NaiveDate) -> NaiveDate {
    date - Duration::days(date.weekday().num_days_from_monday() as i64)
}

/// DateUtils.semesterStatus :21-33。坏日期 → IN_RANGE (catch 兜底)。
pub fn semester_status(start_date: &str, max_week: i32, today: NaiveDate) -> SemesterStatus {
    match NaiveDate::parse_from_str(start_date, "%Y-%m-%d") {
        Ok(raw) => {
            let start = monday_of(raw);
            if today < start {
                SemesterStatus::BeforeStart
            } else if (today - start).num_days() / 7 + 1 > max_week as i64 {
                SemesterStatus::AfterEnd
            } else {
                SemesterStatus::InRange
            }
        }
        Err(_) => SemesterStatus::InRange,
    }
}

/// DateUtils.currentWeek :36-44, 1-based, 学期外钳到 1。
pub fn current_week(start_date: &str, today: NaiveDate) -> i32 {
    match NaiveDate::parse_from_str(start_date, "%Y-%m-%d") {
        Ok(raw) => {
            let start = monday_of(raw);
            let days = (today - start).num_days();
            (days / 7 + 1).max(1) as i32
        }
        Err(_) => 1,
    }
}

// ==================== 调休取课 (HolidayTransferOps :151-156, last-wins) ====================

/// 某天实际按谁的课取 (courseDateForDate):
/// targetDate 命中 (补班日) → 最后一条 sourceDate; sourceDate 命中 (放假日) → None;
/// 未映射 → Some(date)。
pub fn course_date_for_date(date: NaiveDate, transfers: &[HolidayTransferEntry]) -> Option<NaiveDate> {
    if let Some(entry) = transfers.iter().rev().find(|t| t.target_date == date) {
        return Some(entry.source_date);
    }
    if transfers.iter().any(|t| t.source_date == date) {
        return None;
    }
    Some(date)
}

/// BeforeClassDataSource.coursesOn :474-481。
pub fn courses_on<S: CoursesSource + ?Sized>(
    source: &S,
    table: &TimeTable,
    date: NaiveDate,
) -> Vec<Course> {
    let day = date.weekday().number_from_monday() as i32;
    let mut result: Vec<Course> = source
        .courses_for_day(table.id, day)
        .into_iter()
        .filter(|c| c.fixed_date.as_deref() == Some(date.to_string().as_str()))
        .collect();
    let Some(source_date) = source.course_date_for_date(table.id, date) else {
        return result;
    };
    if semester_status(&table.start_date, table.max_week, source_date) != SemesterStatus::InRange {
        return result;
    }
    let week = current_week(&table.start_date, source_date);
    let source_day = source_date.weekday().number_from_monday() as i32;
    result.extend(
        source
            .courses_for_day(table.id, source_day)
            .into_iter()
            .filter(|c| c.fixed_date.is_none() && c.in_week(week)),
    );
    result
}

/// ReminderTableScope.resolveReminderTableScope :6-19 逐字。
pub fn resolve_reminder_table_scope(tables: &[TimeTable], selected_table_id: Option<i64>) -> Vec<TimeTable> {
    let customized = tables.iter().any(|t| t.reminder_override.is_some());
    let selected = tables
        .iter()
        .find(|t| Some(t.id) == selected_table_id)
        .or_else(|| tables.iter().find(|t| t.is_default))
        .or_else(|| tables.first());
    tables
        .iter()
        .map(|t| {
            let enabled = if customized {
                t.reminder_override == Some(true)
            } else {
                Some(t.id) == selected.map(|s| s.id) && t.reminder_enabled
            };
            let mut copy = t.clone();
            copy.reminder_enabled = enabled;
            copy
        })
        .collect()
}

// ==================== 课前 7 天精确闹钟 (resync :257-282) ====================

/// 未来 7 个日历天 (含今天) 全窗口重同步, 幂等; 返回本次账本。
/// 前置: env.is_before_class_enabled() 为真 (与安卓调用方 :141/:262 一致)。
pub fn resync_before_class<C: Clock, E: BeforeClassEnv, S: CoursesSource, P: AlarmPort>(
    clock: &C,
    env: &mut E,
    source: &S,
    port: &mut P,
) -> BTreeSet<i32> {
    let previous = env.load_armed_codes();
    let tables: Vec<TimeTable> = if env.is_before_class_enabled() {
        source
            .reminder_tables()
            .into_iter()
            .filter(|t| t.reminder_enabled)
            .collect()
    } else {
        Vec::new()
    };
    if tables.is_empty() {
        for rc in &previous {
            port.cancel(*rc);
        }
        env.save_armed_codes(BTreeSet::new());
        return BTreeSet::new();
    }

    let minutes = env.before_class_minutes();
    let now_epoch = clock.now_epoch_ms();
    let today = clock.today();

    // 每表独立提醒; courseId 全局唯一, 跨表 RC 不冲突 (:271)。
    let mut desired: Vec<(i32, i64, AlarmExtras)> = Vec::new();
    let mut desired_codes: BTreeSet<i32> = BTreeSet::new();
    let mut window_course_rcs: Vec<i32> = Vec::new();

    for table in &tables {
        collect_table_slots(
            clock,
            source,
            table,
            today,
            minutes,
            now_epoch,
            &mut desired,
            &mut desired_codes,
            &mut window_course_rcs,
        );
    }

    // 撤销不再需要的: 账本里的 + 窗口内出现过的 (:276-279)。
    let mut cancel_codes: BTreeSet<i32> = previous.iter().copied().collect();
    cancel_codes.extend(window_course_rcs);
    for rc in cancel_codes {
        if !desired_codes.contains(&rc) {
            port.cancel(rc);
        }
    }
    // 仍需要的原地覆盖, 不先撤 (:280)。
    for (rc, epoch, extras) in &desired {
        port.set_exact(*rc, *epoch, extras);
    }
    let ledger: BTreeSet<i32> = desired_codes;
    env.save_armed_codes(ledger.clone());
    ledger
}

/// collectTableSlots :285-351。
fn collect_table_slots<C: Clock, S: CoursesSource>(
    clock: &C,
    source: &S,
    table: &TimeTable,
    today: NaiveDate,
    minutes: i32,
    now_epoch: i64,
    desired: &mut Vec<(i32, i64, AlarmExtras)>,
    desired_codes: &mut BTreeSet<i32>,
    window_course_rcs: &mut Vec<i32>,
) {
    for offset in 0..BEFORE_CLASS_WINDOW_DAYS {
        let date = today + Duration::days(offset as i64);
        let courses: Vec<Course> = if source.allows_reminder(table.id, date) {
            courses_on(source, table, date)
        } else {
            Vec::new()
        };
        // 作息每天按 date 水合 (:301-304)。
        let nodes = parse_nodes(&source.effective_time_json(table, date));
        for course in &courses {
            let rc = RC_BEFORE_CLASS_BASE.wrapping_add(course.id as i32);
            window_course_rcs.push(rc);
            let Some(start_time) = course_start_time(course, &nodes) else {
                continue;
            };
            let class_start = date.and_time(start_time);
            let notify_at = class_start - Duration::minutes(minutes as i64);
            let epoch = clock.epoch_ms_of(notify_at);
            // 已过触发点 (或恰好到点) 跳过, 由当日接收器兜底 (:325)。
            if epoch <= now_epoch {
                continue;
            }
            if desired_codes.contains(&rc) {
                continue; // 同 courseId 保留最早未来触发 (:328)。
            }
            let end_time = course_end_time(course, &nodes);
            let extras = AlarmExtras {
                course_name: course.course_name.clone(),
                room: course.room.clone(),
                teacher: course.teacher.clone(),
                start_time: format_hm(start_time),
                end_time,
                start_node: course.start_node,
                notify_epoch: epoch,
                class_epoch: clock.epoch_ms_of(class_start),
                table_id: table.id,
                reminder_date: date.format("%Y-%m-%d").to_string(),
            };
            desired_codes.insert(rc);
            desired.push((rc, epoch, extras));
        }
    }
}

/// 单课开始时间: ownTime 自定义优先, 否则按 startNode 查作息 (:310-315)。
/// isNotBlank 走 theme course_color kotlin_is_blank 单点 (Kotlin 口径, JDK oracle 已核验)。
fn course_start_time(course: &Course, nodes: &[sleepy_core::time_table::NodeTime]) -> Option<NaiveTime> {
    let raw = if course.own_time && !crate::theme::course_color::kotlin_is_blank(&course.start_time) {
        course.start_time.clone()
    } else {
        nodes
            .iter()
            .find(|n| n.node == course.start_node)
            .map(|n| format_hm(n.start))?
    };
    parse_clock(&raw)
}

/// 单课结束时间 (:335-340)。
fn course_end_time(course: &Course, nodes: &[sleepy_core::time_table::NodeTime]) -> String {
    if course.own_time && !crate::theme::course_color::kotlin_is_blank(&course.end_time) {
        return course.end_time.clone();
    }
    nodes
        .iter()
        .find(|n| n.node == course.start_node + course.step - 1)
        .map(|n| format_hm(n.end))
        .unwrap_or_default()
}

/// `HH:mm[:...]` 解析 (CourseNotificationScheduler.kt:316-320 / ClassDndScheduler.kt:101-105):
/// split(':') → getOrNull(0/1) → toIntOrNull → 范围检查 0..23 / 0..59, 非法跳过。
/// toIntOrNull 语义 (JDK oracle kotlin-stdlib 2.4.21 实证): 可选 +/- 前缀; 逐字符
/// Character.digit(ch,10) (Unicode Nd, 含全角/阿拉伯-印度数字); 不剥分量内空白
/// ("8 : 00" → null); 溢出 → null; 第三段及以后忽略 ("08:00:30" 合法)。
pub(crate) fn parse_clock(raw: &str) -> Option<NaiveTime> {
    let mut parts = raw.split(':');
    let h = kotlin_to_int_or_null(parts.next()?)?;
    let m = kotlin_to_int_or_null(parts.next()?)?;
    if !(0..=23).contains(&h) || !(0..=59).contains(&m) {
        return None;
    }
    NaiveTime::from_hms_opt(h as u32, m as u32, 0)
}

/// Kotlin String.toIntOrNull 逐字语义 (基线 :317-318 消费口径)。
/// core format/mod.rs kotlin_to_int 是 pub(crate) 不可消费, 且其 ASCII 判定对
/// Character.digit 的 Unicode Nd 口径有偏差 (见报告 concern), 此处按 JDK oracle 实现。
pub(crate) fn kotlin_to_int_or_null(s: &str) -> Option<i32> {
    let (negative, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if digits.is_empty() {
        return None;
    }
    // Java Integer.parseInt 口径: 逐位累加负值域避免 i32::MIN 边界特判。
    let mut acc: i32 = 0;
    for c in digits.chars() {
        let d = character_digit_10(c)? as i32;
        acc = acc.checked_mul(10)?.checked_sub(d)?;
    }
    if negative {
        Some(acc)
    } else {
        acc.checked_neg() // i32::MIN 取反溢出 → None (parseInt 同语义)
    }
}

/// Java Character.digit(ch, 10): Unicode Nd 类别按块内偏移取值, 其他 → None。
/// Kotlin toIntOrNull 按 UTF-16 Char 迭代, char 重载只及 BMP: 增补平面 Nd
/// (如数学双线数字 U+1D7D8..) 在安卓 null 跳课 (JDK oracle SuppOracle 实证),
/// 入口收窄 >0xFFFF 一律 None; BMP 内 Nd 块自 Unicode 13 无增删, 同时消除
/// JDK Unicode 版本漂移。Rust char::to_digit(10) 只认 ASCII 不能替代;
/// Nd 判定用 fancy-regex \p{Nd} (对位 core format/native.rs java_is_digit 先例)。
/// Nd 恒为 10 连续码点一块, 自块首向后走 ≤9 步命中块首即得偏移; 非 Nd 字符
/// ≤9 步内必遇非 Nd 提前退出, 常见路径 O(1), 免全码点扫描。
fn character_digit_10(c: char) -> Option<u32> {
    if c as u32 > 0xFFFF {
        return None;
    }
    if c.is_ascii_digit() {
        return Some(c as u32 - '0' as u32);
    }
    use fancy_regex::Regex;
    use std::sync::LazyLock;
    static ND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{Nd}$").unwrap());
    let is_nd = |ch: char| {
        let mut buf = [0u8; 4];
        ND.is_match(ch.encode_utf8(&mut buf)).unwrap_or(false)
    };
    if !is_nd(c) {
        return None;
    }
    let mut cp = c as u32;
    for offset in 0..9u32 {
        match cp.checked_sub(1).and_then(char::from_u32) {
            Some(prev) if is_nd(prev) => cp -= 1,
            _ => return Some(offset), // 前一码点非 Nd (或不存在) → c 距块首 offset
        }
    }
    Some(9) // 连退 9 步皆 Nd, Nd 块恒 10 码点 → c 必为块内第 9 位
}

pub(crate) fn format_hm(time: NaiveTime) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

// ==================== 每日/明日/重同步循环闹钟 (scheduleAll :117-226) ====================

/// scheduleAll 的循环闹钟部分: 三个路径各自下次触发 (epoch ms)。
/// 语义: master 关全灭; daily_reminder 组开关管 today/tomorrow; 课前独立。
/// 边界缺陷保留: daily `!now.isBefore(target)` (恰等于目标顺延次日 :222);
/// 重同步 `now.isAfter(target)` (恰等于 00:05 仍排今天 :237)。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReminderSchedule {
    pub daily_next_epoch_ms: Option<i64>,
    pub tomorrow_next_epoch_ms: Option<i64>,
    pub resync_next_epoch_ms: Option<i64>,
}

impl ReminderSchedule {
    pub fn compute<C: Clock, S: PrefsStore>(clock: &C, prefs: &AppPrefs<S>) -> Self {
        if !prefs.is_reminder_enabled() {
            return Self::default();
        }
        let now = clock.now_local();
        let today = clock.today();
        let (daily, tomorrow) = if prefs.is_daily_reminder_enabled() {
            let daily = if prefs.is_today_reminder_enabled() {
                next_recurring(&prefs.get_daily_reminder_time(), (7, 0), today, now)
                    .map(|at| clock.epoch_ms_of(at))
            } else {
                None
            };
            let tomorrow = if prefs.is_tomorrow_reminder_enabled() {
                next_recurring(
                    &prefs.get_tomorrow_reminder_time(),
                    (22, 0),
                    today,
                    now,
                )
                .map(|at| clock.epoch_ms_of(at))
            } else {
                None
            };
            (daily, tomorrow)
        } else {
            (None, None)
        };
        let resync = if prefs.is_before_class_enabled() {
            Some(clock.epoch_ms_of(next_resync(today, now)))
        } else {
            None
        };
        Self {
            daily_next_epoch_ms: daily,
            tomorrow_next_epoch_ms: tomorrow,
            resync_next_epoch_ms: resync,
        }
    }
}

/// scheduleDailyAlarm :213-225: split(':') → getOrNull(0/1) → toIntOrNull → fallback →
/// coerceIn(0,23)/(0,59); 目标 <= 当前时刻 (含相等) → 次日。
/// toIntOrNull 走 kotlin_to_int_or_null 单点 (不剥分量内空白, 第三段忽略)。
fn next_recurring(time_str: &str, fallback: (u32, u32), today: NaiveDate, now: NaiveDateTime) -> Option<NaiveDateTime> {
    let mut parts = time_str.split(':');
    let hour = parts
        .next()
        .and_then(kotlin_to_int_or_null)
        .unwrap_or(fallback.0 as i32)
        .clamp(0, 23) as u32;
    let minute = parts
        .next()
        .and_then(kotlin_to_int_or_null)
        .unwrap_or(fallback.1 as i32)
        .clamp(0, 59) as u32;
    let target = NaiveTime::from_hms_opt(hour, minute, 0)?;
    let mut date = today;
    if now.time() >= target {
        date += Duration::days(1);
    }
    Some(date.and_time(target))
}

/// scheduleBeforeClassDaily :235-238: 严格晚于 00:05 才顺延次日 (等于目标仍今天)。
fn next_resync(today: NaiveDate, now: NaiveDateTime) -> NaiveDateTime {
    let target = NaiveTime::from_hms_opt(RESYNC_HOUR, RESYNC_MINUTE, 0).expect("valid resync time");
    let mut date = today;
    if now.time() > target {
        date += Duration::days(1);
    }
    date.and_time(target)
}

/// scheduleAll 完整门控所需的键快照 (宿主接线消费; 平台落地归 desktop 平台壳)。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReminderGates {
    pub master_enabled: bool,
    pub daily_group_enabled: bool,
    pub today_enabled: bool,
    pub tomorrow_enabled: bool,
    pub before_class_enabled: bool,
}

impl ReminderGates {
    pub fn read<S: PrefsStore>(prefs: &AppPrefs<S>) -> Self {
        Self {
            master_enabled: prefs.is_reminder_enabled(),
            daily_group_enabled: prefs.is_daily_reminder_enabled(),
            today_enabled: prefs.is_today_reminder_enabled(),
            tomorrow_enabled: prefs.is_tomorrow_reminder_enabled(),
            before_class_enabled: prefs.is_before_class_enabled(),
        }
    }
}

