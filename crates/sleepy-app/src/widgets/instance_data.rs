//! host-runtime 义务 4: 小组件实例数据管线宿主装配。
//! 基线(b356e2349):
//! - WidgetTableResolver.kt: resolveCurrentTable(选中表 → 默认且有课表 →
//!   课最多表, 遍历序 = TimeTableDao.getAll createdAt DESC), resolveBoundTable
//!   (绑定命中且表仍在, 懒失效不改写绑定), 出口 hydratedWith(issue#40)。
//! - WidgetWeekDataLoader.kt: resolve 单点(hue 快照自刷失败不阻断装载,
//!   绑定表 → current 表 → null; display 经 WeekDisplayResolver)。
//! - TodayWidget.kt:524-592: loadDataSync(now 只取一次, nav target +
//!   hasNavigation → autoNearestBusyDay = !manualNavigation);
//!   loadDataForDate(source null → 诚实空 WidgetData; auto 跳转仅
//!   NEAREST_BUSY_DAY 档; nearestBusyTargetDate 三条件 takeIf;
//!   appearance 恒经 TodayWidgetAppearanceStore.read)。
//! - TodayWidget.kt:149-171: toggleNearestBusyDay(current.date + nearest
//!   三条件 → resolveCenterButtonTarget; null → remove, 否则 select)。
//! - WeekGridWideWidgetProvider.kt:92-140: coursesForDate(学期前注第一周
//!   预览课) + dataForSource(锚点/可见窗/灰显/学期覆盖/appearance)。
//! - WidgetBoundaryScheduler.kt:41-47 + armNext: BOUNDARY_FAMILIES 五族行
//!   边界; 周期边界闹钟仅 WeekGridVerticalWidgetProvider 挂(desktop_new:
//!   桌面以定时器实现, 形态 → 是否挂周期边界的决策在此新立契约)。
//!   数据读取以注入快照(tables/courses/period_tables)对位 repo DAO 读,
//!   真实 SQLite 供给归 wiring 批; 决策零第二份, 全部消费已锁单点。

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use sleepy_core::holiday_manager::should_grey_pure;
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::prefs::holiday::{HolidayEntry, HolidayTransferEntry};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

use crate::desktop::reminder::{course_date_for_date, semester_status, SemesterStatus};
use crate::screens::widgets::edit::appearance_store;
use crate::theme::course_color::{CourseColorDao, CourseHueStore};
use crate::widgets::cores::binding;
use crate::widgets::forms::WidgetFamily;
use crate::widgets::geometry::{visible_dates, WeekGridWideMode};
use crate::widgets::models::{DayData, TwoDayData, WeekData, WeekDisplayStatus, WidgetData};
use crate::widgets::today_nav::{NavStore, PrefValue};
use crate::widgets::week_display::{
    courses_for_date, courses_for_date_wide, resolve as resolve_display, status_for_selected_date,
    wide_data_semester_status, NearestBusyDayTrigger, WeekDisplayContext,
};

/// 实例管线宿主环境: prefs/nav/绑定/外观 raw + 数据快照 + 注入时钟。
/// tables 顺序 = 基线 getAll createdAt DESC(供给方负责排序, 本层照单遍历)。
pub struct InstanceDataEnv {
    pub prefs: AppPrefs<JsonFilePrefs>,
    pub nav: NavStore,
    pub bindings: HashMap<String, i64>,
    pub appearances: BTreeMap<String, PrefValue>,
    pub hue: CourseHueStore,
    pub hue_dao: Box<dyn CourseColorDao>,
    pub tables: Vec<TimeTable>,
    pub courses: Vec<Course>,
    pub period_tables: Vec<PeriodTable>,
    pub holiday_entries: Vec<HolidayEntry>,
    pub now: NaiveDateTime,
    pub os_dark: bool,
}

fn period_table_by_id(env: &InstanceDataEnv, id: Option<i64>) -> Option<&PeriodTable> {
    let id = id?;
    env.period_tables.iter().find(|p| p.id == id)
}

fn courses_of(env: &InstanceDataEnv, table_id: i64) -> Vec<Course> {
    env.courses
        .iter()
        .filter(|c| c.table_id == table_id)
        .cloned()
        .collect()
}

/// resolveCurrentTable(WidgetTableResolver.kt:20-48)。
pub fn resolve_current_table(env: &InstanceDataEnv) -> Option<TimeTable> {
    let chosen = select_current_table(&env.tables, &env.courses, env.prefs.get_current_table_id())?;
    Some(chosen.hydrated_with(
        period_table_by_id(env, chosen.period_table_id),
        env.now.date(),
    ))
}

/// 小组件和提醒预览共用选表顺序。课程数相同时保留排在前面的表。
pub fn select_current_table<'a>(
    tables: &'a [TimeTable],
    courses: &[Course],
    current_selected_id: Option<i64>,
) -> Option<&'a TimeTable> {
    let mut selected_hit: Option<&TimeTable> = None;
    let mut default_hit: Option<&TimeTable> = None;
    let mut best: Option<&TimeTable> = None;
    let mut best_count: i64 = -1;
    for table in tables {
        let count = courses
            .iter()
            .filter(|course| course.table_id == table.id)
            .count() as i64;
        if current_selected_id == Some(table.id) {
            selected_hit = Some(table);
        }
        if table.is_default && count > 0 && default_hit.is_none() {
            default_hit = Some(table);
        }
        if count > best_count {
            best = Some(table);
            best_count = count;
        }
    }
    selected_hit
        .or(default_hit)
        .or_else(|| best.filter(|_| best_count > 0))
}

/// resolveBoundTable(WidgetTableResolver.kt:60-79): 懒失效, 不改写绑定。
pub fn resolve_bound_table(env: &InstanceDataEnv, widget_id: i32) -> Option<TimeTable> {
    let bound_id = binding::read(&env.bindings, widget_id)?;
    let table = env.tables.iter().find(|t| t.id == bound_id)?;
    Some(table.hydrated_with(
        period_table_by_id(env, table.period_table_id),
        env.now.date(),
    ))
}

/// WidgetWeekSource(WidgetWeekDataLoader.kt:23-62)。
pub struct WidgetWeekSource {
    pub table: TimeTable,
    pub courses: Vec<Course>,
    pub display: WeekDisplayContext,
    pub transfers: Vec<HolidayTransferEntry>,
    pub period_table: Option<PeriodTable>,
}

impl WidgetWeekSource {
    /// tableFor(:30): 按日水合。
    pub fn table_for(&self, date: NaiveDate) -> TimeTable {
        self.table.hydrated_with(self.period_table.as_ref(), date)
    }

    /// coursesOn(:32-41): previewBeforeStart 分支 + sortedBy startNode。
    pub fn courses_on(&self, date: NaiveDate, preview_before_start: bool) -> Vec<Course> {
        if preview_before_start
            && self.display.semester_status == SemesterStatus::AfterEnd
            && self.transfers.iter().all(|t| t.target_date != date)
        {
            return Vec::new();
        }
        if preview_before_start
            && self
                .transfers
                .iter()
                .all(|t| t.source_date != date && t.target_date != date)
            && semester_status(&self.table.start_date, self.table.max_week, date)
                == SemesterStatus::BeforeStart
        {
            return self.courses_for(date.weekday().number_from_monday() as i32, 1);
        }
        let mut out = courses_for_date(
            date,
            &self.table.start_date,
            self.table.max_week,
            &self.courses,
            &self.transfers,
        );
        out.sort_by_key(|c| c.start_node);
        out
    }

    /// 三天窗口取课(WidgetCompactWindow.kt:30-41): 未调休且早于学期的日期预览第 1 周周课, 其余按真实日期。
    pub fn compact_courses_on(&self, date: NaiveDate) -> Vec<Course> {
        if course_date_for_date(date, &self.transfers) == Some(date)
            && semester_status(&self.table.start_date, self.table.max_week, date)
                == SemesterStatus::BeforeStart
        {
            let mut out = self.courses_for(date.weekday().number_from_monday() as i32, 1);
            out.retain(|course| course.fixed_date.is_none());
            return out;
        }
        self.courses_on(date, false)
    }

    /// coursesFor(:43-47)。
    pub fn courses_for(&self, day_of_week: i32, week: i32) -> Vec<Course> {
        let mut out: Vec<Course> = self
            .courses
            .iter()
            .filter(|c| c.day == day_of_week && c.in_week(week))
            .cloned()
            .collect();
        out.sort_by_key(|c| c.start_node);
        out
    }

    /// dateFor(:49-54): 学期前且 NORMAL → 第 1 周同星期日期(预习);
    /// 否则以 targetDate 为参照取该星期几的真实日期。
    pub fn date_for(&self, day_of_week: i32) -> NaiveDate {
        if self.display.semester_status == SemesterStatus::BeforeStart
            && self.display.status == WeekDisplayStatus::Normal
        {
            sleepy_core::date_utils::date_of_week(&self.table.start_date, 1, day_of_week)
        } else {
            sleepy_core::date_utils::date_of_week_day(self.display.target_date, day_of_week)
        }
    }

    /// resolvedToday(:60-66): NEAREST_BUSY_DAY 档返回 targetDate, 否则真实今天。
    pub fn resolved_today(&self, now: NaiveDate) -> NaiveDate {
        if self.display.status == WeekDisplayStatus::NearestBusyDay {
            self.display.target_date
        } else {
            now
        }
    }
}

fn nearest_busy_trigger(env: &InstanceDataEnv) -> NearestBusyDayTrigger {
    if env.prefs.is_nearest_busy_day_empty_day_trigger() {
        NearestBusyDayTrigger::EmptyDay
    } else {
        NearestBusyDayTrigger::AfterClasses
    }
}

/// WidgetWeekDataLoader.resolve(:67-92): hue 快照自刷(失败不阻断) →
/// 绑定表 → current 表 → None; display 经已锁 resolve 单点。
pub fn resolve_week_source(
    env: &mut InstanceDataEnv,
    widget_id: i32,
    nearest_busy_day_enabled: bool,
) -> Option<WidgetWeekSource> {
    env.hue
        .refresh(env.prefs.get_course_color_mode(), env.hue_dao.as_mut());
    let table = resolve_bound_table(env, widget_id).or_else(|| resolve_current_table(env))?;
    let period_table = period_table_by_id(env, table.period_table_id).cloned();
    let courses = courses_of(env, table.id);
    let transfers = env.prefs.get_holiday_transfers(table.id);
    let display = resolve_display(
        &table.start_date,
        table.max_week,
        env.now,
        &courses,
        &table.time_json,
        nearest_busy_day_enabled,
        &transfers,
        nearest_busy_trigger(env),
    );
    Some(WidgetWeekSource {
        table,
        courses,
        display,
        transfers,
        period_table,
    })
}

fn is_dark(env: &InstanceDataEnv) -> bool {
    env.prefs.is_dark_mode(env.os_dark)
}

/// nearestBusyTargetDate 三条件 takeIf(TodayWidget.kt:583-586 / :154-158)。
fn nearest_hint(source: &WidgetWeekSource, today: NaiveDate) -> Option<NaiveDate> {
    let target = source.display.target_date;
    (target != today
        && source.display.status == WeekDisplayStatus::NearestBusyDay
        && !source.courses_on(target, false).is_empty())
    .then_some(target)
}

fn grey_inputs(
    env: &mut InstanceDataEnv,
    table_id: i64,
) -> (Vec<HolidayTransferEntry>, bool, bool, bool) {
    let transfers = env.prefs.get_holiday_transfers(table_id);
    (
        transfers,
        env.prefs.is_holiday_grey_holiday(),
        env.prefs.is_holiday_grey_weekend(),
        env.prefs.is_holiday_ignore_workday(),
    )
}

fn should_grey(
    env: &mut InstanceDataEnv,
    date: NaiveDate,
    table_id: i64,
    ranges: &[sleepy_core::prefs::holiday::HolidayRange],
) -> bool {
    let (transfers, grey_holiday, grey_weekend, ignore_workday) = grey_inputs(env, table_id);
    should_grey_pure(
        date,
        &env.holiday_entries,
        ranges,
        grey_holiday,
        grey_weekend,
        ignore_workday,
        Some(table_id),
        &transfers,
    )
}

/// loadDataForDate(TodayWidget.kt:539-591): today 与 target 同源自调用方。
pub fn load_data_for_date(
    env: &mut InstanceDataEnv,
    widget_id: i32,
    target: NaiveDate,
    today: NaiveDate,
    auto_nearest_busy_day: bool,
) -> WidgetData {
    let dark = is_dark(env);
    let theme_key = env.prefs.get_theme_key();
    let enabled = env.prefs.is_nearest_busy_day() && env.prefs.is_nearest_busy_day_widget_today();
    let source = resolve_week_source(env, widget_id, enabled);
    let mut data = match source {
        None => WidgetData {
            is_dark: dark,
            theme_key,
            is_today: target == today,
            ..WidgetData::new(
                target,
                Vec::new(),
                sleepy_core::time_table::DEFAULT_TIME_JSON.to_string(),
                false,
            )
        },
        Some(source) => {
            let effective_target = if auto_nearest_busy_day
                && source.display.status == WeekDisplayStatus::NearestBusyDay
            {
                source.display.target_date
            } else {
                target
            };
            let table = source.table_for(effective_target);
            let ranges = env.prefs.get_holiday_ranges();
            let is_grey = should_grey(env, effective_target, table.id, &ranges);
            let course_date = course_date_for_date(effective_target, &source.transfers)
                .unwrap_or(effective_target);
            let status = semester_status(&table.start_date, table.max_week, course_date);
            let visible = source.courses_on(effective_target, false);
            WidgetData {
                is_dark: dark,
                theme_key,
                semester_status: status,
                is_today: effective_target == today,
                is_grey,
                nearest_busy_target_date: nearest_hint(&source, today),
                week_display_status: status_for_selected_date(&source.display, effective_target),
                ..WidgetData::new(effective_target, visible, table.time_json.clone(), true)
            }
        }
    };
    data.appearance = Some(appearance_store::read(&env.appearances, widget_id));
    data
}

/// loadDataSync(TodayWidget.kt:524-531): now 只取一次贯穿全程。
pub fn load_data_sync(env: &mut InstanceDataEnv, widget_id: i32) -> WidgetData {
    let now = env.now.date();
    let target = env.nav.target(widget_id, now);
    let manual_navigation = env.nav.has_navigation(widget_id, now);
    load_data_for_date(env, widget_id, target, now, !manual_navigation)
}

/// toggleNearestBusyDay(TodayWidget.kt:149-162)。
pub fn toggle_nearest_busy_day(env: &mut InstanceDataEnv, widget_id: i32) {
    let today = env.now.date();
    let current = load_data_sync(env, widget_id);
    let enabled = env.prefs.is_nearest_busy_day() && env.prefs.is_nearest_busy_day_widget_today();
    let source = resolve_week_source(env, widget_id, enabled);
    let nearest = source.as_ref().and_then(|s| nearest_hint(s, today));
    let target =
        crate::widgets::today_nav::resolve_center_button_target(current.date, nearest, today);
    match target {
        None => env.nav.remove(widget_id),
        Some(target) => env.nav.select(widget_id, today, target),
    }
}

/// WeekGridWideWidgetProvider.coursesForDate(:92-100): 宽预览学期前注课口径。
pub fn wide_courses_for_date(source: &WidgetWeekSource, date: NaiveDate) -> Vec<Course> {
    courses_for_date_wide(
        date,
        &source.table.start_date,
        source.table.max_week,
        &source.courses,
        &source.transfers,
    )
}

/// dataForSource(WeekGridWideWidgetProvider.kt:119-140)宿主装配。
/// appearance 由调用方(编辑页 live 优先)后置覆写; 本层不读外观 store。
pub fn wide_data_for_source(
    env: &mut InstanceDataEnv,
    source: Option<&WidgetWeekSource>,
    mode: WeekGridWideMode,
) -> WeekData {
    let dark = is_dark(env);
    let theme_key = env.prefs.get_theme_key();
    let Some(source) = source else {
        return WeekData {
            is_dark: dark,
            theme_key,
            ..WeekData::new(Vec::new(), false)
        };
    };
    let anchor = if source.display.status == WeekDisplayStatus::NearestBusyDay {
        source.display.target_date
    } else {
        env.now.date()
    };
    let dates = visible_dates(anchor, mode);
    let ranges = env.prefs.get_holiday_ranges();
    let show_date = env.prefs.is_show_date();
    let mut days = Vec::new();
    for date in &dates {
        let is_grey = should_grey(env, *date, source.table.id, &ranges);
        days.push(DayData {
            is_grey,
            ..DayData::new(
                *date,
                date.weekday().number_from_monday() as i32,
                wide_courses_for_date(source, *date),
                source.table_for(*date).time_json,
            )
        });
    }
    WeekData {
        is_dark: dark,
        theme_key,
        show_date,
        visible_days: dates
            .iter()
            .map(|d| d.weekday().number_from_monday() as i32)
            .collect(),
        semester_status: wide_data_semester_status(&days, source.display.semester_status),
        week_display_status: source.display.status,
        nearest_busy_target_date: (source.display.status == WeekDisplayStatus::NearestBusyDay)
            .then_some(source.display.target_date),
        ..WeekData::new(days, true)
    }
}

/// BOUNDARY_FAMILIES(WidgetBoundaryScheduler.kt:41-47), 顺序即契约。
pub fn boundary_families() -> Vec<WidgetFamily> {
    vec![
        WidgetFamily::Today,
        WidgetFamily::TodaySmall,
        WidgetFamily::TwoDay,
        WidgetFamily::TwoDaySmall,
        WidgetFamily::WeekGridSmall,
    ]
}

/// desktop_new 契约(:157 productionSchedulerOnlyArmsPeriodBoundaryForVertical):
/// 周期边界闹钟仅竖直宽网格形态挂; 横向与行边界族恒不挂。
/// 安卓以 AlarmManager 实现, 桌面以定时器实现, 决策函数在此单点。
pub fn period_boundary_armed(family: WidgetFamily) -> bool {
    family == WidgetFamily::WeekGridVertical
}

// ===== P1-3(修复轮1): 小窗实例数据装配五项 — 生产装配单点 =====
// 基线: TodayWidget.loadDataSync(:524-592) / TwoDayWidget.loadDataSync(:216-262) /
// WeekListWidget.loadDataSync(:163-213) / WeekViewWidget(:194-234) /
// WeekGridWidgetProvider.loadWeekData(:1034-1084) / WidgetWeekDataLoader(:45-62)。
// 生产 paint_float_widgets 曾手搓 `in_week(1)` + 原表 timeJson + 真实今天 + 固定
// colorless=false/hue=None; 本单点把五处偏差收口到 WeekDisplayResolver 已锁语义。

/// 各族「最近有课日」开关(基线 isNearestBusyDayEnabledForWidget* 三族闸):
/// Today 族 = enabled_for_widget_today; TwoDay 族 = *_two_day;
/// WeekList/WeekView = *_week_list; WeekGrid 族 = *_week_grid。
pub fn nearest_busy_enabled_for_family(
    prefs: &AppPrefs<JsonFilePrefs>,
    family: WidgetFamily,
) -> bool {
    match family {
        WidgetFamily::Today | WidgetFamily::TodaySmall | WidgetFamily::TodayWide => {
            prefs.is_nearest_busy_day_enabled_for_widget_today()
        }
        WidgetFamily::TwoDay | WidgetFamily::TwoDaySmall | WidgetFamily::TwoDayWide => {
            prefs.is_nearest_busy_day_enabled_for_widget_two_day()
        }
        WidgetFamily::WeekList
        | WidgetFamily::WeekListSmall
        | WidgetFamily::WeekListWide
        | WidgetFamily::WeekView
        | WidgetFamily::WeekViewSmall => prefs.is_nearest_busy_day_enabled_for_widget_week_list(),
        WidgetFamily::WeekGrid
        | WidgetFamily::WeekGridSmall
        | WidgetFamily::WeekGridVertical
        | WidgetFamily::WeekGridHorizontal => {
            prefs.is_nearest_busy_day_enabled_for_widget_week_grid()
        }
    }
}

/// 小窗三形态模型装配结果(宿主 paint_float_widgets 消费)。
pub struct WidgetFormModels {
    pub today: WidgetData,
    pub two_day: TwoDayData,
    pub week: WeekData,
}

/// 装配单点: 一次 source 解析 → 三模型。五项对位:
/// 1) 周族逐日 dateFor + coursesFor(targetWeek) 语义(coursesOn 时间域投影);
/// 2) 调休投影走 HolidayTransferOps.coursesForDate(source.courses_on);
/// 3) 作息水合走 tableFor(date) = hydratedWith(periodTable, date);
/// 4) NEAREST_BUSY_DAY 档锚 targetDate(resolved_today);
/// 5) 取色不在此层(宿主按 prefs colorless + hueMap 消费 color_of)。
///    is_grey 由调用方(带 prefs/节假日缓存的宿主)后置覆写(HolidayManager.shouldGrey 面);
///    本层保持 DayData::new 默认 false, 与基线未接节假日缓存的降级语义一致。
pub fn assemble_widget_forms(source: &WidgetWeekSource, now: NaiveDateTime) -> WidgetFormModels {
    let today = now.date();
    let resolved_today = source.resolved_today(today);
    let status = source.display.status;
    let dark = false;

    // Today 族(loadDataSync: target = nav target, 无导航时 = resolvedToday)。
    let today_table = source.table_for(resolved_today);
    let today_courses = source.courses_on(resolved_today, false);
    let mut today_data = WidgetData::new(
        resolved_today,
        today_courses,
        today_table.time_json.clone(),
        true,
    );
    today_data.is_dark = dark;
    today_data.is_today = resolved_today == today;
    today_data.semester_status = semester_status(
        &today_table.start_date,
        today_table.max_week,
        course_date_for_date(resolved_today, &source.transfers).unwrap_or(resolved_today),
    );
    today_data.week_display_status = status_for_selected_date(&source.display, resolved_today);
    today_data.nearest_busy_target_date =
        (status == WeekDisplayStatus::NearestBusyDay).then_some(source.display.target_date);

    // TwoDay 族(:216-262): NORMAL → today/tomorrow; NEAREST_BUSY_DAY → 最近两个有课日,
    // 不足两个回落 targetDate/targetDate+1。
    let two_dates: Vec<NaiveDate> = if status == WeekDisplayStatus::NearestBusyDay {
        let nearest = find_nearest_for_source(source, today, 2);
        if nearest.len() >= 2 {
            nearest.into_iter().take(2).collect()
        } else {
            vec![
                source.display.target_date,
                source.display.target_date + chrono::Duration::days(1),
            ]
        }
    } else {
        vec![today, today + chrono::Duration::days(1)]
    };
    let two_days: Vec<DayData> = two_dates
        .iter()
        .map(|date| {
            DayData::new(
                *date,
                date.weekday().number_from_monday() as i32,
                source.courses_on(*date, false),
                source.table_for(*date).time_json,
            )
        })
        .collect();
    let mut two_day = TwoDayData::new(two_days, true);
    two_day.is_dark = dark;
    two_day.semester_status = if two_day.days.iter().any(|d| !d.courses.is_empty()) {
        SemesterStatus::InRange
    } else {
        semester_status(
            &source.table.start_date,
            source.table.max_week,
            two_dates[0],
        )
    };
    two_day.week_display_status = status;

    // 周族(WeekList/WeekView/WeekGrid): week = display.targetWeek;
    // 逐日 dateFor + coursesOn(previewBeforeStart=true) + tableFor(date).timeJson。
    let week_days: Vec<DayData> = (1..=7)
        .map(|dow| {
            let date = source.date_for(dow);
            DayData::new(
                date,
                dow,
                source.courses_on(date, true),
                source.table_for(date).time_json,
            )
        })
        .collect();
    let mut week = WeekData::new(week_days, true);
    week.is_dark = dark;
    week.semester_status = if week.days.iter().any(|d| !d.courses.is_empty())
        && source.display.semester_status == SemesterStatus::AfterEnd
    {
        SemesterStatus::InRange
    } else {
        source.display.semester_status
    };
    week.week_display_status = status;
    week.nearest_busy_target_date =
        (status == WeekDisplayStatus::NearestBusyDay).then_some(source.display.target_date);

    WidgetFormModels {
        today: today_data,
        two_day,
        week,
    }
}

/// findNearestBusyDays 包装(source 内 courses/transfers 快照)。
fn find_nearest_for_source(
    source: &WidgetWeekSource,
    today: NaiveDate,
    count: usize,
) -> Vec<NaiveDate> {
    crate::widgets::week_display::find_nearest_busy_days(
        &source.table.start_date,
        source.display.actual_week,
        source.table.max_week,
        today,
        &source.courses,
        count,
        &source.transfers,
    )
}
