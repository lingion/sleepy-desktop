//! 今日页纯逻辑(screens-2)。直译冻结基线 b356e2349:
//! - TodayScreen.kt:83-109 展示日解析(最近有课日上下文 takeIf / override / courseDateFor)
//! - TodayScreen.kt:369-477 头卡文案(学期外周次 chip 换状态) / :493-548 空态决策
//! - TodayScreen.kt:552-637 卡片字段组装(时间槽/meta 拼接)
//! - SchedulePresentationCache.kt:81-95 buildToday(筛选/normalizeNode/sortedBy startNode/groupBy)
//! - WeekDisplayResolver.kt:162-184 courseEndMinutes/parseMinutesOfDay(时刻比较)
//! - CourseEntity.kt:152-172 nodeString/shortNodeString
//! - DateUtils.kt:106-109 localizedDay; strings.xml 文案逐字(行号见各函数注释)。
//!
//! 上游单点(禁改禁复制): 取课/周次/学期状态走 widgets::week_display 与 desktop::reminder;
//! 冲突分栏走 screens::schedule::conflict::week_lane_rows; 时间解析走 core::time_table;
//! Kotlin trim 一律 core::wakeup::compat::grammar::kotlin_trim。
//! 时钟一律注入(desktop::reminder::Clock), 本层不实现平台钟。
//! 缓存(SchedulePresentationCache 的 LRU/输入指纹)属状态容器优化, 非决策逻辑, 不在本层移植;
//! 行为契约(排序/分组/调休/失效)由 buildToday 纯函数直译覆盖。

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use sleepy_core::time_table::{course_time_string, effective_course_time};
use sleepy_core::wakeup::compat::grammar::{java_parse_int, kotlin_trim};

use crate::desktop::reminder::{
    course_date_for_date, current_week, semester_status, Clock, SemesterStatus,
};
use crate::render::strings::{format_string, resolve_string};
use crate::screens::schedule::conflict::{week_lane_rows, WeekLaneRow};
use crate::widgets::models::WeekDisplayStatus;
use crate::widgets::week_display::{courses_for_date, NearestBusyDayTrigger, WeekDisplayContext};

/// TodayScreen.kt:61-109 的决策输入快照。渲染层每帧组装; 时钟注入后取 today。
#[derive(Debug, Clone)]
pub struct TodayInput {
    /// 注入时钟的今天(TodayScreen.kt:67 today 参数)。
    pub today: NaiveDate,
    /// state.currentTable(:92); None = 无当前课表。
    pub current_table: Option<TimeTable>,
    /// state.currentWeek(:92 兜底)。
    pub current_week: i32,
    /// state.courses 全量(筛选在本层)。
    pub courses: Vec<Course>,
    /// state.transfers(调休映射)。
    pub transfers: Vec<HolidayTransferEntry>,
    /// renderTj(:99-101): effectiveTableFor(displayDate).timeJson 经 sanitize,
    /// 回退 effectiveCurrentTable.timeJson(未 sanitize, 按实码)。None = 无作息。
    pub time_json: Option<String>,
    /// state.todayDisplayContext(:83); None = 未解析。
    pub week_display: Option<WeekDisplayContext>,
    /// showTodayOverride(:86): 用户已点「回到今天」。
    pub show_today_override: bool,
    /// 最近有课日触发档(resolve 用, 默认 AFTER_CLASSES)。
    pub trigger: NearestBusyDayTrigger,
}

impl Default for TodayInput {
    fn default() -> Self {
        Self {
            today: NaiveDate::from_ymd_opt(1970, 1, 1).unwrap(),
            current_table: None,
            current_week: 1,
            courses: Vec::new(),
            transfers: Vec::new(),
            time_json: None,
            week_display: None,
            show_today_override: false,
            trigger: NearestBusyDayTrigger::AfterClasses,
        }
    }
}

impl TodayInput {
    /// 便捷入口: 从注入时钟取今天, 其余字段照传。
    pub fn from_clock<C: Clock>(clock: &C, mut base: TodayInput) -> TodayInput {
        base.today = clock.today();
        base
    }
}

/// A notification opens its absolute date, bypassing the automatic nearest busy day.
/// The caller must also build time_json for this date before applying the pin.
pub fn pin_notification_agenda(mut input: TodayInput, target: Option<NaiveDate>) -> TodayInput {
    if let Some(date) = target {
        input.today = date;
        input.show_today_override = true;
        input.week_display = None;
    }
    input
}

/// 今日视图模型(buildToday :81-95 + 头卡输入)。
#[derive(Debug, Clone)]
pub struct TodayViewModel {
    /// 实际展示日(今天或最近有课日)。
    pub display_date: NaiveDate,
    /// nearestTarget(:83-85): status=NEAREST_BUSY_DAY 且 context.today==today 才有。
    pub nearest_target: Option<NaiveDate>,
    /// showingNearestBusyDay(:87)。
    pub showing_nearest_busy_day: bool,
    /// canJumpToNearestBusyDay(:131): nearestTarget 存在且已 override。
    pub can_jump_to_nearest_busy_day: bool,
    /// 今日课程(已 normalizeNode + sortedBy startNode 稳定)。
    pub courses: Vec<Course>,
    /// 冲突分栏行(weekLaneRows 同引擎)。
    pub rows: Vec<WeekLaneRow>,
    /// groups(:93 groupBy groupId)。
    pub groups: HashMap<String, Vec<Course>>,
    /// groupBy 键首见序(Kotlin LinkedHashMap 不变量)。
    pub group_order: Vec<String>,
    /// actualWeek(:92): currentTable 存在按 courseDate?:displayDate 算, 否则 state.currentWeek。
    pub actual_week: i32,
    /// semesterStatus(:94-96): 无表 → IN_RANGE。
    pub semester_status: SemesterStatus,
    /// courseDateFor(displayDate) 的星期(:91), 放假日 0(基线 dayOfWeek null 时不显示星期)。
    pub day_of_week: i32,
    /// renderTj 作息串(进行中/下一节时刻比较用), None = 无作息。
    pub time_json: Option<String>,
}

/// TodayScreen.kt:83-103 + SchedulePresentationCache.buildToday(:81-95) 决策直译。
pub fn build_today_view_model(input: &TodayInput) -> TodayViewModel {
    let nearest_target = input
        .week_display
        .as_ref()
        .filter(|ctx| ctx.status == WeekDisplayStatus::NearestBusyDay && ctx.today == input.today)
        .map(|ctx| ctx.target_date);
    let showing_nearest_busy_day = nearest_target.is_some() && !input.show_today_override;
    let display_date = if showing_nearest_busy_day {
        nearest_target.unwrap()
    } else {
        input.today
    };
    let course_date = course_date_for_date(display_date, &input.transfers);
    let effective_date = course_date.unwrap_or(display_date);
    let (actual_week, semester) = match &input.current_table {
        Some(table) => (
            current_week(&table.start_date, effective_date),
            semester_status(&table.start_date, table.max_week, effective_date),
        ),
        None => (input.current_week, SemesterStatus::InRange),
    };

    let raw_courses = match &input.current_table {
        Some(table) => courses_for_date(
            display_date,
            &table.start_date,
            table.max_week,
            &input.courses,
            &input.transfers,
        ),
        None => Vec::new(),
    };
    let mut courses: Vec<Course> = raw_courses
        .into_iter()
        .map(|course| match &input.time_json {
            Some(tj) => course.normalize_node(tj),
            None => course,
        })
        .collect();
    courses.sort_by_key(|c| c.start_node); // Kotlin sortedBy 稳定

    let rows = week_lane_rows(&courses, input.time_json.as_deref());

    let mut groups: HashMap<String, Vec<Course>> = HashMap::new();
    let mut group_order: Vec<String> = Vec::new();
    for course in &courses {
        if !groups.contains_key(&course.group_id) {
            group_order.push(course.group_id.clone());
        }
        groups
            .entry(course.group_id.clone())
            .or_default()
            .push(course.clone());
    }

    TodayViewModel {
        display_date,
        nearest_target,
        showing_nearest_busy_day,
        can_jump_to_nearest_busy_day: nearest_target.is_some() && input.show_today_override,
        courses,
        rows,
        groups,
        group_order,
        actual_week,
        semester_status: semester,
        day_of_week: course_date
            .map(|d| d.weekday().number_from_monday() as i32)
            .unwrap_or(0),
        time_json: input.time_json.clone(),
    }
}

// ==================== 时刻比较(进行中/下一节) ====================

/// WeekDisplayResolver.parseMinutesOfDay(:175-184): Kotlin trim + split(':') 至少两段,
/// toIntOrNull = grammar::java_parse_int(BMP Nd, 可选 +/- 前缀, 内部不 trim);
/// H:mm/HH:mm/HH:mm:ss 兼容(秒段忽略), 越界 None。
fn parse_minutes_of_day(raw: &str) -> Option<i32> {
    let trimmed = kotlin_trim(raw);
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() < 2 {
        return None;
    }
    let hour = java_parse_int(parts[0])?;
    let minute = java_parse_int(parts[1])?;
    if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) {
        return None;
    }
    Some(hour * 60 + minute)
}

/// TimeTableUtils.parseFlexibleLocalTime(:1030-1040) 的分钟域等价:
/// Kotlin trim + split(':') 至少两段 + toIntOrNull(BMP Nd); 秒段可缺省(默认 0),
/// 秒段存在但解析失败也归 0(基线 `?: 0` 怪癖); 任一段越界 → None。
fn parse_flexible_minutes_of_day(raw: &str) -> Option<i32> {
    let trimmed = kotlin_trim(raw);
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() < 2 {
        return None;
    }
    let hour = java_parse_int(parts[0])?;
    let minute = java_parse_int(parts[1])?;
    let second = parts.get(2).and_then(|s| java_parse_int(s)).unwrap_or(0);
    if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) || !(0..=59).contains(&second) {
        return None;
    }
    Some(hour * 60 + minute)
}

/// 课程起止分钟(FixedWindowCore.courseStartEndMin :48-58 同链); 任一端不可解析 → None;
/// e<=s(跨午夜/零长/负长)整课排除(:56 `if (e <= s) return null`)。
/// ownTime/isIrregularTime 直接走 Kotlin trim 口径(与基线 parseFlexibleLocalTime 一致);
/// 节次课走 core::time_table::effective_course_time 的节次反查单点。
fn course_start_end_minutes(course: &Course, time_json: &str) -> Option<(i32, i32)> {
    let (s, e) = if course.is_irregular_time() || course.own_time {
        (
            parse_flexible_minutes_of_day(&course.start_time)?,
            parse_flexible_minutes_of_day(&course.end_time)?,
        )
    } else {
        let (start, end) = effective_course_time(
            false,
            &course.start_time,
            &course.end_time,
            course.start_node,
            course.step,
            time_json,
        )?;
        (parse_minutes_of_day(&start)?, parse_minutes_of_day(&end)?)
    };
    if e <= s {
        return None;
    }
    Some((s, e))
}

fn now_minutes(now: NaiveDateTime) -> i32 {
    (now.hour() * 60 + now.minute()) as i32
}

/// 进行中课程 id 列表(按展示序): start <= now < end, 双边可解析才算。
/// 恰好上课瞬间进行中; 恰好下课瞬间结束(与 remaining 的 end>now 同口径)。
pub fn ongoing_course_ids(model: &TodayViewModel, now: NaiveDateTime) -> Vec<i64> {
    let Some(tj) = model.time_json.as_deref() else {
        return Vec::new();
    };
    let now_min = now_minutes(now);
    model
        .courses
        .iter()
        .filter(|c| {
            course_start_end_minutes(c, tj)
                .map(|(s, e)| s <= now_min && now_min < e)
                .unwrap_or(false)
        })
        .map(|c| c.id)
        .collect()
}

/// 下一节: start > now 的可解析课程中真实开始分钟最小者
/// (FixedWindowCore.kt:103-104 upcoming.minByOrNull { it.startMin!! };
/// 边缘槽位课节次序与分钟序倒挂时展示序首个不等于分钟最小)。
/// Kotlin minByOrNull 平局取首个 → 展示序遍历下 min_by_key 同语义。无则 None。
pub fn next_course(model: &TodayViewModel, now: NaiveDateTime) -> Option<&Course> {
    let tj = model.time_json.as_deref()?;
    let now_min = now_minutes(now);
    model
        .courses
        .iter()
        .filter_map(|c| {
            course_start_end_minutes(c, tj)
                .filter(|(s, _)| *s > now_min)
                .map(|(s, _)| (s, c))
        })
        .min_by_key(|(s, _)| *s)
        .map(|(_, c)| c)
}

/// 单课起止分钟窗口(渲染层高亮/倒计时用; 与进行中判定同一解析链)。
pub fn course_window(course: &Course, time_json: &str) -> Option<(i32, i32)> {
    course_start_end_minutes(course, time_json)
}

// ==================== 空态/头卡决策 ====================

/// EmptyToday(:510-547) 三态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyState {
    SemesterNotStarted,
    SemesterEnded,
    NoCourseToday,
}

/// 空态决策: 课程空时按 semesterStatus 分流; 非空返回 None(渲染层不画空态)。
pub fn empty_state(model: &TodayViewModel) -> EmptyState {
    match model.semester_status {
        SemesterStatus::BeforeStart => EmptyState::SemesterNotStarted,
        SemesterStatus::AfterEnd => EmptyState::SemesterEnded,
        SemesterStatus::InRange => EmptyState::NoCourseToday,
    }
}

/// 学期状态文案(strings.xml:927-928); IN_RANGE 无状态文案。
pub fn semester_status_label(status: SemesterStatus) -> &'static str {
    match status {
        SemesterStatus::BeforeStart => "学期未开始",
        SemesterStatus::AfterEnd => "学期已结束",
        SemesterStatus::InRange => "",
    }
}

/// 头卡可见内容(TodayHeader :393-475)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodayHeader {
    /// :394-398 顶行文案(今天 / 最近有课的一天 · M月d日)。
    pub title: String,
    /// :444 date_long_format。
    pub date_text: String,
    /// :450 localizedDay。
    pub day_name: String,
    /// :462-468 周次 chip 或学期状态。
    pub week_chip: String,
    /// :471 课程数 chip。
    pub count_chip: String,
    /// :403 显示「回到今天」。
    pub show_back_to_today: bool,
    /// :420 显示「最近有课的一天」跳转。
    pub show_jump_to_nearest: bool,
}

/// strings.xml:538 today_back_to_today。
pub const BACK_TO_TODAY: &str = "回到今天";
/// strings.xml:58 schedule_nearest_busy_day。
pub const NEAREST_BUSY_DAY: &str = "最近有课的一天";
/// 写死的简体星期名, 只供测试与不随语言切换的场景; 界面文字一律用 [`current_day_name`]。
pub const DAY_NAMES: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];

/// DateUtils.localizedDay(:106-109): 越界 → 空串。
pub fn localized_day(day_of_week: i32, day_names: &[&str]) -> String {
    let idx = day_of_week - 1;
    if idx >= 0 && (idx as usize) < day_names.len() {
        day_names[idx as usize].to_string()
    } else {
        String::new()
    }
}

/// 安卓 R.array.day_names；只在展示时读取，不写入课程或备份数据。
pub fn current_day_names() -> Vec<String> {
    let locale = crate::render::strings::current_ui_locale();
    crate::render::strings_arrays::resolve_array(
        "day_names",
        crate::render::strings::ui_locale_tag(&locale),
    )
    .unwrap_or_default()
}

/// 安卓 DateUtils.localizedDay 的数组资源；每次绘制取当前语言。
pub fn current_day_name(day: i32) -> String {
    if !(1..=7).contains(&day) {
        return String::new();
    }
    current_day_names()
        .get((day - 1) as usize)
        .cloned()
        .unwrap_or_default()
}

/// CourseListScreen 的短星期资源，与 day_names 的 Mon/周一不同。
/// 越界回退 day_short_1，与安卓 ArrangementRow 一致。
pub fn current_short_day_name(day: i32) -> String {
    let key = match day {
        2 => "day_short_2",
        3 => "day_short_3",
        4 => "day_short_4",
        5 => "day_short_5",
        6 => "day_short_6",
        7 => "day_short_7",
        _ => "day_short_1",
    };
    resolve_string(key)
}

/// TodayHeader(:393-475) 文案组装, strings.xml 逐字。
pub fn today_header(model: &TodayViewModel) -> TodayHeader {
    let d = model.display_date;
    let title = if model.showing_nearest_busy_day {
        format_string(
            "today_nearest_busy_day_banner",
            &[&d.month().to_string(), &d.day().to_string()],
        )
    } else {
        resolve_string("today_today") // strings.xml:611 today_today
    };
    let week_chip = match model.semester_status {
        SemesterStatus::InRange => {
            format_string("schedule_current_week", &[&model.actual_week.to_string()])
        } // :57 schedule_current_week
        other => semester_status_label(other).to_string(),
    };
    let count_chip = if model.courses.is_empty() {
        resolve_string("no_course") // strings.xml:631 no_course
    } else {
        format_string("n_course_periods", &[&model.courses.len().to_string()]) // :659 n_course_periods
    };
    TodayHeader {
        title,
        date_text: format_string(
            "date_long_format",
            &[&d.month().to_string(), &d.day().to_string()],
        ), // :799 date_long_format
        day_name: current_day_name(d.weekday().number_from_monday() as i32),
        week_chip,
        count_chip,
        show_back_to_today: model.showing_nearest_busy_day,
        show_jump_to_nearest: model.can_jump_to_nearest_busy_day,
    }
}

/// SectionHead 标题(TodayScreen.kt:149-150, 双栏右栏 CompactTodayPane :298-299):
/// stringResource(if (showingNearestBusyDay) R.string.schedule_nearest_busy_day
/// else R.string.widget_today_label)。经 render::strings 单点按 zh-CN 解析
/// (values-zh-rCN/strings.xml:3 今日课程, :52 最近有课的一天), 不取 values 默认目录的回退文案。
pub fn section_title(model: &TodayViewModel) -> String {
    let key = if model.showing_nearest_busy_day {
        "schedule_nearest_busy_day"
    } else {
        "widget_today_label"
    };
    resolve_string(key)
}

/// SectionHead action(:151): strings.xml:263 n_periods。
pub fn section_action(count: usize) -> String {
    format_string("n_periods", &[&count.to_string()])
}

/// PeriodConflictBanner(:659): strings.xml:1244 period_conflict_detected_banner。
pub fn period_conflict_banner(message: &str) -> String {
    format_string("period_conflict_detected_banner", &[message])
}

// ==================== 卡片字段(TodayCourseCard :577-635) ====================

/// CourseEntity.shortNodeString(:163-172): ownTime 双非空白 → 原串拼接; 否则 "a-b节"。
pub fn short_node_string(course: &Course) -> String {
    if course.own_time
        && !kotlin_trim(&course.start_time).is_empty()
        && !kotlin_trim(&course.end_time).is_empty()
    {
        format!("{}-{}", course.start_time, course.end_time)
    } else {
        format_string(
            "course_period_range",
            &[
                &course.start_node.to_string(),
                &(course.start_node + course.step - 1).to_string(),
            ],
        ) // :661 course_period_range
    }
}

/// CourseEntity.nodeString(:152-160): 同上但节次形 "第a-b节"(:660 course_node_format)。
pub fn node_string(course: &Course) -> String {
    if course.own_time
        && !kotlin_trim(&course.start_time).is_empty()
        && !kotlin_trim(&course.end_time).is_empty()
    {
        format!("{}-{}", course.start_time, course.end_time)
    } else {
        format_string(
            "course_node_format",
            &[&format!(
                "{}-{}",
                course.start_node,
                course.start_node + course.step - 1
            )],
        )
    }
}

/// 今日课程卡可见字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodayCourseCard {
    /// :599 shortNodeString。
    pub node_text: String,
    /// :577-581 时间槽(ownTime 原串 / courseTimeString); 不可得 None 不画。
    pub time_text: Option<String>,
    /// :616 课程名。
    pub name: String,
    /// :623-629 teacher/room 拼接; 双空白 None 不画。
    pub meta_text: Option<String>,
}

fn kotlin_is_blank(s: &str) -> bool {
    kotlin_trim(s).is_empty()
}

/// TodayCourseCard(:577-635) 字段组装。
pub fn course_card(course: &Course, time_json: Option<&str>) -> TodayCourseCard {
    let time_text = if course.own_time
        && !kotlin_is_blank(&course.start_time)
        && !kotlin_is_blank(&course.end_time)
    {
        Some(format!("{}-{}", course.start_time, course.end_time))
    } else {
        time_json.and_then(|tj| {
            course_time_string(
                course.start_node,
                course.step,
                tj,
                course.own_time,
                &course.start_time,
                &course.end_time,
            )
        })
    };
    let teacher_blank = kotlin_is_blank(&course.teacher);
    let room_blank = kotlin_is_blank(&course.room);
    let meta_text = if teacher_blank && room_blank {
        None
    } else {
        let mut meta = String::new();
        if !teacher_blank {
            meta.push_str(&course.teacher);
        }
        if !room_blank {
            if !meta.is_empty() {
                meta.push_str(" · ");
            }
            meta.push_str(&course.room);
        }
        Some(meta)
    };
    TodayCourseCard {
        node_text: short_node_string(course),
        time_text,
        name: course.course_name.clone(),
        meta_text,
    }
}

// ==================== 议程路由/屏幕状态机(DailyAgendaRoute/Activity) ====================

/// DailyAgendaRoute.kt:7 EXTRA_DATE。
pub const AGENDA_EXTRA_DATE: &str = "agenda_date";

/// DailyAgendaRoute.identity(:8): 绝对日期 URI, 旧通知跨月/跨年不漂移。
pub fn agenda_route_identity(date: NaiveDate) -> String {
    format!("sleepy://daily-agenda/{}", date.format("%Y-%m-%d"))
}

/// DailyAgendaRoute.parse(:9-11): LocalDate.parse 严格 ISO(yyyy-MM-dd, 零填充),
/// 缺失/畸形/不存在的日期 → None(入口关闭, 绝不静默回落今天)。
pub fn agenda_route_parse(raw: Option<&str>) -> Option<NaiveDate> {
    let text = raw?;
    // LocalDate.parse = ISO_LOCAL_DATE 严格形: 4-2-2 零填充; chrono %m/%d 容忍非零填充, 先钉形。
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    if !bytes
        .iter()
        .enumerate()
        .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return None;
    }
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

/// DailyAgendaScreen when 链(:117-124) 的分支序: failed 最优先(压过陈旧 agenda)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgendaScreenState {
    LoadError,
    Loading,
    Empty,
    Items,
}

pub fn agenda_screen_state(
    failed: bool,
    agenda: Option<&crate::desktop::agenda::DailyAgenda>,
) -> AgendaScreenState {
    if failed {
        AgendaScreenState::LoadError
    } else {
        match agenda {
            None => AgendaScreenState::Loading,
            Some(a) if a.items.is_empty() => AgendaScreenState::Empty,
            Some(_) => AgendaScreenState::Items,
        }
    }
}

/// refresh() 入口(:71-72): failed 复位 false, 旧 agenda 保留(重载期间旧条目继续可见)。
pub fn begin_agenda_refresh(_failed: bool) -> bool {
    false
}

/// strings.xml:1222 agenda_title。
pub const AGENDA_TITLE: &str = "agenda_title";
/// :1228 agenda_load_error。
pub const AGENDA_LOAD_ERROR: &str = "agenda_load_error";
/// :565 holiday_data_retry。
pub const AGENDA_RETRY: &str = "holiday_data_retry";
/// :757 loading。
pub const AGENDA_LOADING: &str = "loading";
/// :1227 agenda_empty。
pub const AGENDA_EMPTY: &str = "agenda_empty";
/// :1225 agenda_time_unknown。
pub const AGENDA_TIME_UNKNOWN: &str = "agenda_time_unknown";
/// :1229 agenda_table_unknown。
pub const AGENDA_TABLE_UNKNOWN: &str = "agenda_table_unknown";
/// :910 notif_room_unknown。
pub const NOTIF_ROOM_UNKNOWN: &str = "notif_room_unknown";

/// strings.xml:1226 agenda_count "%1$d 次课程 · %2$d 张课表"。
pub fn agenda_count_text(items: usize, tables: usize) -> String {
    format_string("agenda_count", &[&items.to_string(), &tables.to_string()])
}

/// 议程条目行(:126-140) 四字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgendaItemRow {
    pub time_text: String,
    pub course_name: String,
    pub room_text: String,
    /// sourceNames(:12): 各源表名空白→未命名课表, joinToString(" · ")。
    pub source_text: String,
}

pub fn agenda_item_row(item: &crate::desktop::agenda::DailyAgendaItem) -> AgendaItemRow {
    let first = item.first();
    let room_text = if kotlin_is_blank(&first.course.room) {
        resolve_string(NOTIF_ROOM_UNKNOWN)
    } else {
        first.course.room.clone()
    };
    let source_text = item
        .sources
        .iter()
        .map(|s| {
            if kotlin_is_blank(&s.table.name) {
                resolve_string(AGENDA_TABLE_UNKNOWN)
            } else {
                s.table.name.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" · ");
    AgendaItemRow {
        time_text: item.time_text(&resolve_string(AGENDA_TIME_UNKNOWN)),
        course_name: first.course.course_name.clone(),
        room_text,
        source_text,
    }
}
