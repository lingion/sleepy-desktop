//! 提醒设置页纯逻辑: 行序/master 联动真值表/分钟输入/形态互斥/时间选择器/预览文案。
//! 基线证据 (冻结 b356e2349) — ReminderScreen.kt:
//! - :540-565 onMasterToggle: 开且有权限→写 true+重排; 无权限→系统授权回调
//!   (:370-378 granted→写+重排); 关→只写 reminder_master=false+cancelAll,
//!   不覆写子开关 (:556-557 注释即契约)。
//! - :582-636 页行序: master 卡 → attention(仅降级) → TableReminderCard(恒在,
//!   带实时 masterEnabled) → if(masterEnabled) 起 beforeClass;
//!   :1003-1084 daily 卡; :1087-1190 dateRules 卡恒在; :1192-1217 master 门控
//!   classDnd; :1222-1229 reliability 恒在。页面无 onOpenTableReminder 导航。
//! - :620 attention 条件 = snapshot 存在且 (!notif || !exactAlarm)。
//! - :693-700 分钟输入: 逐 char.isDigit 过滤; 空→""; toIntOrNull?:0; <=999 才收。
//! - :341-348 debounce 500ms: isBlank 早退; toIntOrNull?.coerceIn(1,999)。
//! - :735-751 形态互斥 banner/fluid; mode 变化才写, 恒 FluidCloudService.requestStop。
//! - :787 fluid 块由 fluidEnabled 偏好驱动 (:744 随 mode 联动)。
//! - :796-813 fluid 主字段下拉 name/time/room/countdown; :1453-1463 label else→room。
//! - :1120-1187 dateRules: off→inactive 文案; on→四子开关(enabled=dateRulesEnabled)
//!   +advanced 按钮(→holiday)。
//! - :1199-1215 classDnd: on 且未授权→系统策略页; :352-365 回跳按实际授权落定。
//! - :1288-1301 时间选择器: split(":") 逐段 toIntOrNull 回退 7/22 与 0; %02d 格式化。
//! - :110-244 预览: 排序 startTime?:LocalTime.MAX 再 startNode; 下节课搜索窗
//!   maxWeek.coerceAtLeast(1)*7+7 且 offset==0 要求 start>now;
//!   courseName.ifBlank→default_course_name 键, room.ifBlank→notif_room_unknown 键,
//!   teacher.trim 空则省略。
//!   上游单点: trim/isBlank 走 sleepy_core::format (JDK 28 码点);
//!   toIntOrNull/isDigit 走 wakeup::compat::grammar; 门控读消费 desktop::reminder::ReminderGates
//!   (desktop-1); 日期/星期文案全走 render::strings::resolve_string_locale 资源键(
//!   reminder_preview_today_date/tomorrow_date/date, reminder_preview_weekday_1..7,
//!   对位 DateUtils.localizedDay + R.array.day_names), build_daily_preview_text/
//!   build_before_class_preview_text 固定传 zh-CN(行为不变), _locale 版本供按语言
//!   调用(同 nav::tab_label/tab_label_localized 既有分裂先例), 不再消费
//!   screens::today::model::{localized_day, DAY_NAMES}(那是写死中文的数组, 只给
//!   不随语言切换的场景用)。短日期 M/d 仍是 DateUtils.kt:118 的 short_date_slash。

use crate::render::strings::format_string_locale as format_resource;

use crate::render::strings::resolve_string_locale;
use chrono::{Datelike, NaiveDate, NaiveTime};
use sleepy_core::format::{kotlin_is_blank, kotlin_trim};
use sleepy_core::prefs::keys::{BEFORE_CLASS_MODE_BANNER, BEFORE_CLASS_MODE_FLUID};
use sleepy_core::time_table::NodeTime;
use sleepy_core::wakeup::compat::grammar::{char_is_java_digit, java_parse_int};

/// 页行种类 (:582-1229)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderPageRowKind {
    MasterCard,
    AttentionBanner,
    /// TableReminderCard 恒在, 携带实时 master 开关。
    TableReminderCard {
        master_enabled: bool,
    },
    Navigate,
    BeforeClassCard,
    DateRulesCard,
    DailyCard,
    /// 上课免打扰卡(:1192-1217, 仅 master 开时出现)。
    ClassDndCard,
    /// 权限与后台运行卡(ReminderReliabilityCard :1509-1562, 恒在)。
    PermissionsCard,
}

/// 页行 (顶层 LazyColumn item 序)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReminderPageRow {
    pub key: &'static str,
    pub kind: ReminderPageRowKind,
}

/// 页门控快照: ReminderGates(desktop-1) + 页内附加开关。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReminderGatesSnapshot {
    pub master_enabled: bool,
    pub before_class_enabled: bool,
    pub fluid_enabled: bool,
    pub daily_enabled: bool,
    pub date_rules_enabled: bool,
    pub class_dnd_enabled: bool,
}

/// 日期规则关闭时也保留四项选择。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateRuleChoices {
    pub public_holiday: bool,
    pub transfer_holiday: bool,
    pub makeup_workday: bool,
    pub ordinary_weekend: bool,
}

/// 每日提醒卡子开关与时间 (ReminderScreen.kt:1038-1073)。总开关关时也保留子值,
/// 不随总开关清零 (:1035 dailyEnabled 为 false 时卡内子行不渲染, 子状态照常持有)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyReminderChoices {
    pub today_enabled: bool,
    pub tomorrow_enabled: bool,
    pub today_time: String,
    pub tomorrow_time: String,
}

/// 顶层行序: master → attention(条件) → TableReminderCard → master 门控双卡
/// → dateRules(恒在) → master 门控 classDnd → reliability(恒在)。
pub fn reminder_page_rows(gates: &ReminderGatesSnapshot, attention: bool) -> Vec<ReminderPageRow> {
    let mut rows = vec![ReminderPageRow {
        key: "reminder_master",
        kind: ReminderPageRowKind::MasterCard,
    }];
    if attention {
        rows.push(ReminderPageRow {
            key: "settings_reminder_permissions_attention",
            kind: ReminderPageRowKind::AttentionBanner,
        });
    }
    rows.push(ReminderPageRow {
        key: "settings_table_reminder_scope",
        kind: ReminderPageRowKind::TableReminderCard {
            master_enabled: gates.master_enabled,
        },
    });
    if gates.master_enabled {
        rows.push(ReminderPageRow {
            key: "reminder_before_class",
            kind: ReminderPageRowKind::BeforeClassCard,
        });
        rows.push(ReminderPageRow {
            key: "reminder_daily",
            kind: ReminderPageRowKind::DailyCard,
        });
    }
    rows.push(ReminderPageRow {
        key: "reminder_date_rules",
        kind: ReminderPageRowKind::DateRulesCard,
    });
    if gates.master_enabled {
        rows.push(ReminderPageRow {
            key: "reminder_class_dnd",
            kind: ReminderPageRowKind::ClassDndCard,
        });
    }
    rows.push(ReminderPageRow {
        key: "reminder_permissions",
        kind: ReminderPageRowKind::PermissionsCard,
    });
    rows
}

/// attention 横幅 (:620): snapshot 为 None(未探测完) 不显示。
pub fn attention_visible(snapshot: Option<(bool, bool)>) -> bool {
    matches!(snapshot, Some((notif, exact)) if !notif || !exact)
}

/// master 关迁移 (:555-564): 只写 master=false + cancelAll; 子开关零写入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterOffEffect {
    pub persist_master: bool,
    pub cancel_all: bool,
    pub request_reschedule: bool,
    pub child_writes: Vec<&'static str>,
}

pub fn master_toggle_off() -> MasterOffEffect {
    MasterOffEffect {
        persist_master: false,
        cancel_all: true,
        request_reschedule: false,
        child_writes: Vec::new(),
    }
}

/// master 开结果 (:540-554)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasterOnOutcome {
    PersistAndReschedule,
    RequestPermission,
}

pub fn master_toggle_on(notification_permission_granted: bool) -> MasterOnOutcome {
    if notification_permission_granted {
        MasterOnOutcome::PersistAndReschedule
    } else {
        MasterOnOutcome::RequestPermission
    }
}

/// 授权回调 (:371-375)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterOnEffect {
    pub persist_master: bool,
    pub request_reschedule: bool,
}

pub fn permission_result(granted: bool) -> MasterOnEffect {
    MasterOnEffect {
        persist_master: granted,
        request_reschedule: granted,
    }
}

/// 分钟输入过滤结果 (:693-700)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MinutesAccept {
    Accepted(String),
    Rejected,
}

/// onValueChange: 逐 UTF-16 char.isDigit 过滤 (BMP Nd); 空→""; 数值<=999 才收。
pub fn filter_minutes_input(input: &str, _current: &str) -> MinutesAccept {
    let digits: String = input
        .encode_utf16()
        .filter(|u| char_is_java_digit(*u))
        .map(|u| char::from_u32(u as u32).unwrap())
        .collect();
    if digits.is_empty() {
        return MinutesAccept::Accepted(String::new());
    }
    let v = java_parse_int(&digits).unwrap_or(0);
    if v <= 999 {
        MinutesAccept::Accepted(digits)
    } else {
        MinutesAccept::Rejected
    }
}

/// debounce 500ms 后 (:341-348): 空/空白早退; 溢出 toIntOrNull=null 早退。
pub fn debounce_minutes(input: &str) -> Option<i32> {
    if kotlin_is_blank(input) {
        return None;
    }
    java_parse_int(input).map(|v| v.clamp(1, 999))
}

/// 形态选项 (:736-739)。
pub fn mode_options() -> [(&'static str, &'static str); 2] {
    [
        (BEFORE_CLASS_MODE_BANNER, "reminder_mode_banner"),
        (BEFORE_CLASS_MODE_FLUID, "reminder_mode_fluid"),
    ]
}

/// 形态互斥迁移 (:741-750): 同值零动作; 异值写 mode+fluidEnabled 并 requestStop。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeSelection {
    Unchanged,
    Changed {
        persist_mode: &'static str,
        fluid_enabled: bool,
        request_stop: bool,
    },
}

pub fn select_mode(current: &'static str, next: &'static str) -> ModeSelection {
    if next == current {
        return ModeSelection::Unchanged;
    }
    ModeSelection::Changed {
        persist_mode: next,
        fluid_enabled: next == BEFORE_CLASS_MODE_FLUID,
        request_stop: true,
    }
}

/// fluid 主字段下拉序 (:799-804)。
pub const FLUID_FIELD_OPTIONS: [(&str, &str); 4] = [
    ("name", "reminder_fluid_field_name"),
    ("time", "reminder_fluid_field_time"),
    ("room", "reminder_fluid_field_room"),
    ("countdown", "reminder_fluid_field_countdown"),
];

/// fluidPrimaryLabel (:1453-1463): 未知值回落 room (缺陷保留)。
pub fn fluid_primary_label(primary: &str) -> &'static str {
    match primary {
        "name" => "reminder_fluid_field_name",
        "time" => "reminder_fluid_field_time",
        "countdown" => "reminder_fluid_field_countdown",
        _ => "reminder_fluid_field_room",
    }
}

/// 卡内子行种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderSubRowKind {
    Toggle,
    Text,
    TimePicker,
    Segmented,
    AdvancedButton,
    FluidFields,
    FluidTest,
}

/// 卡内子行; enabled=None 表示该行无可禁用控件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReminderSubRow {
    pub key: &'static str,
    pub kind: ReminderSubRowKind,
    pub enabled: Option<bool>,
}

fn sub(key: &'static str, kind: ReminderSubRowKind) -> ReminderSubRow {
    ReminderSubRow {
        key,
        kind,
        enabled: None,
    }
}

/// beforeClass 卡行序 (:641-999): toggle → [minutes, preview, mode, fluid...]。
pub fn before_class_card_rows(
    before_class_enabled: bool,
    _mode: &str,
    fluid_enabled: bool,
) -> Vec<ReminderSubRow> {
    let mut rows = vec![sub(
        "reminder_before_class_toggle",
        ReminderSubRowKind::Toggle,
    )];
    if before_class_enabled {
        rows.push(sub("reminder_before_minutes", ReminderSubRowKind::Text));
        rows.push(sub(
            "reminder_before_class_preview",
            ReminderSubRowKind::Text,
        ));
        rows.push(sub("reminder_mode", ReminderSubRowKind::Segmented));
        if fluid_enabled {
            rows.push(sub(
                "reminder_fluid_fields",
                ReminderSubRowKind::FluidFields,
            ));
            rows.push(sub("reminder_fluid_test", ReminderSubRowKind::FluidTest));
        }
    }
    rows
}

/// daily 卡行序 (:1005-1082): toggle → [today, time, preview, tomorrow, time, preview]。
pub fn daily_card_rows(daily_enabled: bool) -> Vec<ReminderSubRow> {
    let mut rows = vec![sub("reminder_daily_toggle", ReminderSubRowKind::Toggle)];
    if daily_enabled {
        rows.push(sub(
            "reminder_daily_today_toggle",
            ReminderSubRowKind::Toggle,
        ));
        rows.push(sub(
            "reminder_daily_today_time",
            ReminderSubRowKind::TimePicker,
        ));
        rows.push(sub(
            "reminder_daily_today_preview",
            ReminderSubRowKind::Text,
        ));
        rows.push(sub("reminder_tomorrow_toggle", ReminderSubRowKind::Toggle));
        rows.push(sub(
            "reminder_tomorrow_time",
            ReminderSubRowKind::TimePicker,
        ));
        rows.push(sub("reminder_tomorrow_preview", ReminderSubRowKind::Text));
    }
    rows
}

/// dateRules 卡行序 (:1090-1187): 恒在; off→inactive; on→四子开关+advanced。
pub fn date_rules_card_rows(date_rules_enabled: bool) -> Vec<ReminderSubRow> {
    let mut rows = vec![sub(
        "reminder_date_rules_toggle",
        ReminderSubRowKind::Toggle,
    )];
    if !date_rules_enabled {
        rows.push(sub(
            "reminder_date_rules_inactive",
            ReminderSubRowKind::Text,
        ));
    } else {
        rows.push(sub(
            "reminder_date_rules_advanced_subtitle",
            ReminderSubRowKind::Text,
        ));
        for key in [
            "reminder_date_rules_public_holiday",
            "reminder_date_rules_transfer_holiday",
            "reminder_date_rules_makeup_workday",
            "reminder_date_rules_ordinary_weekend",
        ] {
            rows.push(ReminderSubRow {
                key,
                kind: ReminderSubRowKind::Toggle,
                enabled: Some(date_rules_enabled),
            });
        }
        rows.push(sub(
            "reminder_date_rules_advanced_button",
            ReminderSubRowKind::AdvancedButton,
        ));
    }
    rows
}

/// classDnd 开关迁移 (:1199-1215)。桌面没有系统勿扰授权页, 调用方恒传
/// policy_access_granted=true, 直接写真实设置(desktop::reminder_runtime::dnd_runtime::
/// should_suppress_now 消费同一个 class_dnd_enabled 值), 只影响本应用通知静音。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassDndOutcome {
    LaunchPolicySettings,
    Persist(bool),
}

pub fn class_dnd_toggle(on: bool, policy_access_granted: bool) -> ClassDndOutcome {
    if on && !policy_access_granted {
        ClassDndOutcome::LaunchPolicySettings
    } else {
        ClassDndOutcome::Persist(on)
    }
}

/// 系统页回跳按实际授权落定 (:356-363)。
pub fn policy_access_result(granted: bool) -> ClassDndOutcome {
    ClassDndOutcome::Persist(granted)
}

/// 权限与后台运行卡逐项状态(ReminderReliabilityCard :1509-1562 只消费
/// notification/exactAlarm/battery/widget 四项; vendor/promoted 两项属于另一处
/// 厂商实时卡片 UI, :895-930, 不在本卡)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReliabilityStatus {
    Ready,
    Missing,
    /// 桌面没有对应探测代码, 真实状态未知, 不假装已验证。
    Unknown,
    /// 安卓专有概念(系统精确闹钟/电池优化/主屏小组件), 桌面结构性不适用。
    NotApplicable,
}

impl ReliabilityStatus {
    pub fn string_key(self) -> &'static str {
        match self {
            ReliabilityStatus::Ready => "reminder_reliability_ready",
            ReliabilityStatus::Missing => "reminder_reliability_missing",
            ReliabilityStatus::Unknown => "reminder_reliability_unknown",
            ReliabilityStatus::NotApplicable => "reminder_reliability_not_applicable",
        }
    }
}

/// 权限与后台运行卡快照(:1509-1562 四行)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReliabilitySnapshot {
    pub notification: ReliabilityStatus,
    pub exact_alarm: ReliabilityStatus,
    pub battery: ReliabilityStatus,
    pub widget: ReliabilityStatus,
}

/// 桌面权限卡快照: 当前没有任何平台探测实现(通知权限查询、系统精确闹钟/电池优化/
/// 小组件在桌面均不存在或未接线), 如实回报而不是编造一个已验证的结论——
/// 通知权限标记未知; 其余三项是安卓专有概念, 桌面结构性不适用。
pub fn desktop_reliability_snapshot() -> ReliabilitySnapshot {
    ReliabilitySnapshot {
        notification: ReliabilityStatus::Unknown,
        exact_alarm: ReliabilityStatus::NotApplicable,
        battery: ReliabilityStatus::NotApplicable,
        widget: ReliabilityStatus::NotApplicable,
    }
}

/// 时间选择器目标 (:107)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DailyTimeTarget {
    Today,
    Tomorrow,
}

/// 选择器初值 (:1288-1296): split(":") 逐段 toIntOrNull, 回退 7/22 与 0。
pub fn picker_initial(selected_time: &str, target: DailyTimeTarget) -> (i32, i32) {
    let parts: Vec<&str> = selected_time.split(':').collect();
    let hour = parts.first().and_then(|p| java_parse_int(p)).unwrap_or(
        if target == DailyTimeTarget::Today {
            7
        } else {
            22
        },
    );
    let minute = parts.get(1).and_then(|p| java_parse_int(p)).unwrap_or(0);
    (hour, minute)
}

/// 确认格式化 "$h:$m" %02d (:1299-1301)。
pub fn picker_confirm_text(hour: i32, minute: i32) -> String {
    format!("{hour:02}:{minute:02}")
}

/// 预览用最小课程投影 (CourseEntity 子集)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderCourseInput {
    pub course_name: String,
    pub room: String,
    pub teacher: String,
    pub start_node: i32,
    pub own_time: bool,
    pub start_time: String,
}

/// 单课预览 (:122-126)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderCoursePreview {
    pub date: NaiveDate,
    pub course: ReminderCourseInput,
    pub start_time: String,
}

/// 单日预览 (:116-120)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderDayPreview {
    pub date: NaiveDate,
    pub courses: Vec<ReminderCourseInput>,
    pub first_course: Option<ReminderCoursePreview>,
}

/// 全量预览 (:110-114)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderSchedulePreview {
    pub today: ReminderDayPreview,
    pub tomorrow: ReminderDayPreview,
    pub next_class: Option<ReminderCoursePreview>,
}

/// H:mm 解析 (:181-184): 宽松时分, 非法即 null (runCatching getOrNull)。
pub fn parse_hhmm_own_time(raw: &str) -> Option<NaiveTime> {
    let mut parts = raw.splitn(3, ':');
    let hour: u32 = java_parse_int(parts.next()?).and_then(|h| u32::try_from(h).ok())?;
    let minute: u32 = java_parse_int(parts.next()?).and_then(|m| u32::try_from(m).ok())?;
    if parts.next().is_some() {
        return None;
    }
    NaiveTime::from_hms_opt(hour, minute, 0)
}

/// courseStartTime (:180-187): ownTime && !isBlank → H:mm; 否则节点查找。
pub fn preview_course_start_time(
    course: &ReminderCourseInput,
    nodes: &[NodeTime],
) -> Option<NaiveTime> {
    if course.own_time && !kotlin_is_blank(&course.start_time) {
        return parse_hhmm_own_time(&course.start_time);
    }
    nodes
        .iter()
        .find(|n| n.node == course.start_node)
        .map(|n| n.start)
}

/// 排序 (:141): startTime?:LocalTime.MAX 升序, 再 startNode 升序。
pub fn sort_preview_courses(
    mut courses: Vec<ReminderCourseInput>,
    nodes: &[NodeTime],
) -> Vec<ReminderCourseInput> {
    let max = NaiveTime::from_hms_opt(23, 59, 59).unwrap();
    courses.sort_by_key(|c| {
        (
            preview_course_start_time(c, nodes).unwrap_or(max),
            c.start_node,
        )
    });
    courses
}

impl ReminderDayPreview {
    /// dayPreview (:144-154): 先排序, 首课格式化 HH:mm, 无时间 "--:--"。
    pub fn from_courses(
        date: NaiveDate,
        courses: Vec<ReminderCourseInput>,
        nodes: &[NodeTime],
    ) -> Self {
        let courses = sort_preview_courses(courses, nodes);
        let first_course = courses.first().map(|course| ReminderCoursePreview {
            date,
            course: course.clone(),
            start_time: preview_course_start_time(course, nodes)
                .map(|t| t.format("%H:%M").to_string())
                .unwrap_or_else(|| "--:--".to_string()),
        });
        Self {
            date,
            courses,
            first_course,
        }
    }
}

/// 下节课搜索窗 (:157): maxWeek.coerceAtLeast(1)*7+7。
pub fn preview_search_days(max_week: i32) -> i64 {
    (i64::from(max_week.max(1))) * 7 + 7
}

/// 下节课搜索 (:156-171): 逐日窗口内首课; 今日候选须 start>now;
/// 无 start 时间的课滤掉; 当日起止含首尾 (0..=searchDays)。
pub fn find_next_class<F>(
    today: NaiveDate,
    now: NaiveTime,
    max_week: i32,
    mut courses_on: F,
    nodes: &[NodeTime],
) -> Option<ReminderCoursePreview>
where
    F: FnMut(NaiveDate) -> Vec<ReminderCourseInput>,
{
    let search_days = preview_search_days(max_week);
    for offset in 0..=search_days {
        let date = today.checked_add_days(chrono::Days::new(offset as u64))?;
        let candidates = courses_on(date);
        let mut best: Option<(NaiveTime, ReminderCourseInput)> = None;
        for course in candidates {
            let Some(start) = preview_course_start_time(&course, nodes) else {
                continue;
            };
            if offset == 0 && start <= now {
                continue;
            }
            let replace = match &best {
                // minByOrNull 取 startTime 字符串字典序最小; HH:mm 零填充即时间序。
                None => true,
                Some((best_start, _)) => start < *best_start,
            };
            if replace {
                best = Some((start, course));
            }
        }
        if let Some((start, course)) = best {
            return Some(ReminderCoursePreview {
                date,
                course,
                start_time: start.format("%H:%M").to_string(),
            });
        }
    }
    None
}

/// 短日期 M/d 无前导零 (DateUtils.kt:118)。
pub fn short_date_slash(date: NaiveDate) -> String {
    format!("{}/{}", date.month(), date.day())
}

/// 本地化星期(安卓 `DateUtils.localizedDay` + `R.array.day_names`, 桌面落点改成
/// 逐语言字符串键 `reminder_preview_weekday_1..7`, 不写死中文数组)。
fn localized_weekday(weekday_number: i32, locale: &str) -> String {
    let key = match weekday_number {
        1 => "reminder_preview_weekday_1",
        2 => "reminder_preview_weekday_2",
        3 => "reminder_preview_weekday_3",
        4 => "reminder_preview_weekday_4",
        5 => "reminder_preview_weekday_5",
        6 => "reminder_preview_weekday_6",
        _ => "reminder_preview_weekday_7",
    };
    resolve_string_locale(key, locale)
}

/// `date_key` 是日期标签模板的资源键(`reminder_preview_today_date` /
/// `reminder_preview_tomorrow_date` / `reminder_preview_date`), 模板自带
/// 「今日/明日」前缀与括号, 这里只负责填入短日期与星期两个位置参数。
fn date_label(date_key: &str, locale: &str, date: NaiveDate) -> String {
    let short = short_date_slash(date);
    let weekday = localized_weekday(date.weekday().number_from_monday() as i32, locale);
    format_resource(date_key, locale, &[&short, &weekday])
}

fn course_name_or_default(name: &str, locale: &str) -> String {
    if kotlin_is_blank(name) {
        resolve_string_locale("default_course_name", locale)
    } else {
        name.to_string()
    }
}

fn room_or_default(room: &str, locale: &str) -> String {
    if kotlin_is_blank(room) {
        resolve_string_locale("notif_room_unknown", locale)
    } else {
        room.to_string()
    }
}

fn teacher_suffix(teacher: &str, locale: &str) -> String {
    let trimmed = kotlin_trim(teacher);
    if trimmed.is_empty() {
        String::new()
    } else {
        format_resource("reminder_preview_teacher", locale, &[trimmed])
    }
}

/// 每日预览文案 (:191-219)。`date_key` 由调用处传资源键
/// (`reminder_preview_today_date`/`reminder_preview_tomorrow_date`), 不再是
/// 中文字面量「今日」「明日」。固定走简体中文(`zh-CN`), 行为与改动前逐字相同;
/// 需要按语言切换时用 `build_daily_preview_text_locale`(同
/// `nav::tab_label`/`tab_label_localized` 的既有分裂先例)。
pub fn build_daily_preview_text(day: &ReminderDayPreview, date_key: &str) -> String {
    build_daily_preview_text_locale(day, date_key, "zh-CN")
}

/// `build_daily_preview_text` 的按语言版本, 见其说明。
pub fn build_daily_preview_text_locale(
    day: &ReminderDayPreview,
    date_key: &str,
    locale: &str,
) -> String {
    let label = date_label(date_key, locale, day.date);
    let Some(first) = &day.first_course else {
        return format_resource(
            "reminder_daily_preview_dynamic_no_course",
            locale,
            &[&label],
        );
    };
    let course_count = day.courses.len().to_string();
    let course_name = course_name_or_default(&first.course.course_name, locale);
    let room = room_or_default(&first.course.room, locale);
    let teacher = teacher_suffix(&first.course.teacher, locale);
    format_resource(
        "reminder_daily_preview_dynamic",
        locale,
        &[
            &label,
            &course_count,
            &course_name,
            &first.start_time,
            &room,
            &teacher,
        ],
    )
}

/// 课前预览文案 (:221-244)。固定走简体中文, 按语言版本见
/// `build_before_class_preview_text_locale`。
pub fn build_before_class_preview_text(preview: &ReminderSchedulePreview) -> String {
    build_before_class_preview_text_locale(preview, "zh-CN")
}

/// `build_before_class_preview_text` 的按语言版本, 见其说明。
pub fn build_before_class_preview_text_locale(
    preview: &ReminderSchedulePreview,
    locale: &str,
) -> String {
    let Some(next) = &preview.next_class else {
        return resolve_string_locale("reminder_before_class_preview_dynamic_no_course", locale);
    };
    let label = date_label("reminder_preview_date", locale, next.date);
    let course_name = course_name_or_default(&next.course.course_name, locale);
    let room = room_or_default(&next.course.room, locale);
    let teacher = teacher_suffix(&next.course.teacher, locale);
    format_resource(
        "reminder_before_class_preview_dynamic",
        locale,
        &[&label, &course_name, &next.start_time, &room, &teacher],
    )
}
