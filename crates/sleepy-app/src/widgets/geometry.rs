//! TodayRowGeometry.kt + 四族 FIXED 窗口 compute + bottomBarWideFits + 内容全展开高度 +
//! 紧凑窗列选取/最小档映射 + WeekGridWideWindowCore + sanitizeTimeJsonForDisplay
//! (b356e2349)直译。全部 dp 纯函数零 GUI; 文本度量以闭包注入。
//! 容量口径与渲染逐字节同源, 滚动归属闸(静态/条带)以内容高度与窗口结果判定。

use chrono::{Datelike, NaiveDate};
use sleepy_core::model::Course;
use sleepy_core::wakeup::compat::grammar::kotlin_trim;

use crate::widgets::fixed_window::{entries_of, window, Mode, WindowResult};
use crate::widgets::lanes::{week_lane_rows, WeekLaneRow};
use crate::widgets::models::{
    DayData, SemesterStatus, TwoDayData, WeekData, WeekDisplayStatus, WidgetData,
};
use crate::widgets::text::{display_name, wrap_max_2_lines};

/// ROW_H_DP(TodayRowGeometry.kt:24)。
pub const ROW_H_DP: f32 = 30.0;
/// ROW_GAP_DP(:27)。
pub const ROW_GAP_DP: f32 = 4.0;
/// STACK_GAP_DP(:30)。
pub const STACK_GAP_DP: f32 = 3.0;
/// PAD_TOP_DP(:33)。
pub const PAD_TOP_DP: f32 = 10.0;
/// HEADER_ADVANCE_DP(:36)。
pub const HEADER_ADVANCE_DP: f32 = 20.0;
/// PAD_BOTTOM_DP(:39)。
pub const PAD_BOTTOM_DP: f32 = 14.0;
/// NAV_BAR_H_DP(:46)。
pub const NAV_BAR_H_DP: f32 = 28.0;

/// RowSpan(TodayRowGeometry.kt:48-53): 行序 + [topDp, bottomDp)。
#[derive(Debug, Clone, PartialEq)]
pub struct RowSpan {
    pub row_index: usize,
    pub row: WeekLaneRow,
    pub top_dp: f32,
    pub bottom_dp: f32,
}

/// contentTopDp(:56-57)。
pub fn content_top_dp(header_space: bool) -> f32 {
    if header_space {
        PAD_TOP_DP
    } else {
        PAD_TOP_DP + HEADER_ADVANCE_DP
    }
}

/// rowHeightDp(:82-89): laneCount=1 → 行内课数堆叠; 冲突行 → 最高栏堆叠数。
pub fn row_height_dp(row: &WeekLaneRow) -> f32 {
    let max_stack = max_stack_of(row);
    max_stack as f32 * ROW_H_DP + (max_stack - 1) as f32 * STACK_GAP_DP
}

/// 最高栏堆叠数(冲突行 groupBy lane 取最大组; 单栏取行内课数; 至少 1)。
fn max_stack_of(row: &WeekLaneRow) -> usize {
    if row.lane_count == 1 {
        return row.courses.len().max(1);
    }
    let mut counts: std::collections::HashMap<i32, usize> = std::collections::HashMap::new();
    for c in &row.courses {
        *counts
            .entry(row.lane_of.get(&c.id).copied().unwrap_or(0))
            .or_default() += 1;
    }
    counts.values().copied().max().unwrap_or(0).max(1)
}

/// rowSpans(:68-79): 顺序 = 渲染顺序(weekLaneRows 行序), 逐行累加行高 + ROW_GAP_DP。
pub fn row_spans(courses: &[Course], header_space: bool, time_json: Option<&str>) -> Vec<RowSpan> {
    let mut spans = Vec::new();
    let mut y = content_top_dp(header_space);
    for (idx, row) in week_lane_rows(courses, time_json).into_iter().enumerate() {
        let h = row_height_dp(&row);
        spans.push(RowSpan {
            row_index: idx,
            row,
            top_dp: y,
            bottom_dp: y + h,
        });
        y += h + ROW_GAP_DP;
    }
    spans
}

/// contentHeightDp(:94-99): 末行底 + 底 pad; 空 = 起点 + 底 pad。
pub fn content_height_dp(courses: &[Course], header_space: bool, time_json: Option<&str>) -> f32 {
    match row_spans(courses, header_space, time_json).last() {
        Some(last) => last.bottom_dp + PAD_BOTTOM_DP,
        None => content_top_dp(header_space) + PAD_BOTTOM_DP,
    }
}

/// computeTodayWindow(TodayWidget.kt:473-497):
/// availH = hDp − contentTopDp(false) − 底部导航条 28 = hDp − 58;
/// 行几何与渲染同源; nowMin=None → HEAD; footerH=0 填满档(条高已在 availH 外恒扣)。
pub fn compute_today_window(data: &WidgetData, h_dp: f32, now_min: Option<i32>) -> WindowResult {
    let avail_h = h_dp - content_top_dp(false) - NAV_BAR_H_DP;
    let display_time_json = sanitize_time_json_for_display(&data.time_json);
    let rows = week_lane_rows(&data.courses, Some(&display_time_json));
    let entries = entries_of(&rows, Some(&display_time_json), row_height_dp);
    window(
        &entries,
        avail_h,
        if now_min.is_some() {
            Mode::TimeWindow
        } else {
            Mode::Head
        },
        now_min,
        ROW_GAP_DP,
        0.0,
    )
}

/// TwoDay 行高(:182 内联 heightOf): laneCount=1 → 36; 冲突行 maxStack*36+(maxStack−1)*3。
fn two_day_row_height_dp(row: &WeekLaneRow) -> f32 {
    if row.lane_count == 1 {
        36.0
    } else {
        let max_stack = max_stack_of(row);
        max_stack as f32 * 36.0 + (max_stack - 1) as f32 * 3.0
    }
}

/// computeTwoDayWindows(TwoDayWidget.kt:182-205): availH=hDp−44; 今天列 TIME_WINDOW,
/// 明天列 HEAD(nowMin 只传给 isToday 列); gap 6; footerH 由调用方按胶囊开关给。
/// day.isToday 以 today 注入日期比较(DayData.isToday)。
pub fn compute_two_day_windows(
    data: &TwoDayData,
    h_dp: f32,
    now_min: Option<i32>,
    footer_h: f32,
    today: NaiveDate,
) -> Vec<WindowResult> {
    data.days
        .iter()
        .map(|day| {
            let avail_h = h_dp - 44.0;
            let rows = week_lane_rows(&day.courses, Some(&day.time_json));
            let entries = entries_of(&rows, Some(&day.time_json), two_day_row_height_dp);
            let is_today = day.is_today(today);
            window(
                &entries,
                avail_h,
                if is_today && now_min.is_some() {
                    Mode::TimeWindow
                } else {
                    Mode::Head
                },
                if is_today { now_min } else { None },
                6.0,
                footer_h,
            )
        })
        .collect()
}

/// computeWeekListWindows(WeekListWidget.kt:142-159): availH=hDp−58−statusH;
/// 每课一行 19dp(16+3 含尾 gap), HEAD, gap 0, 页脚 19。
pub fn compute_week_list_windows(
    shown_days: &[DayData],
    h_dp: f32,
    status_h: f32,
) -> Vec<WindowResult> {
    shown_days
        .iter()
        .map(|day| {
            let avail_h = h_dp - 58.0 - status_h;
            let entries = day
                .courses
                .iter()
                .map(|c| crate::widgets::fixed_window::WindowEntry {
                    row: WeekLaneRow {
                        courses: vec![c.clone()],
                        lane_of: std::collections::HashMap::from([(c.id, 0)]),
                        lane_count: 1,
                    },
                    height_dp: 19.0,
                    start_min: None,
                    end_min: None,
                })
                .collect::<Vec<_>>();
            window(&entries, avail_h, Mode::Head, None, 0.0, 19.0)
        })
        .collect()
}

/// computeWeekViewWindows(WeekViewWidget.kt:164-182): availH=hDp−56−statusH;
/// heightOf 注入(行数×lineH+3 与渲染同源), HEAD, gap 0, 页脚 lineH+3。
pub fn compute_week_view_windows(
    shown_days: &[DayData],
    h_dp: f32,
    status_h: f32,
    line_h: f32,
    height_of: impl Fn(&Course) -> f32,
) -> Vec<WindowResult> {
    shown_days
        .iter()
        .map(|day| {
            let avail_h = h_dp - 56.0 - status_h;
            let entries = day
                .courses
                .iter()
                .map(|c| crate::widgets::fixed_window::WindowEntry {
                    row: WeekLaneRow {
                        courses: vec![c.clone()],
                        lane_of: std::collections::HashMap::from([(c.id, 0)]),
                        lane_count: 1,
                    },
                    height_dp: height_of(c),
                    start_min: None,
                    end_min: None,
                })
                .collect::<Vec<_>>();
            window(&entries, avail_h, Mode::Head, None, 0.0, line_h + 3.0)
        })
        .collect()
}

/// bottomBarWideFits(TodayWidget.kt:274-285):
/// pad 20 + 可选胶囊(36+4) + 按钮(无导航 0 / 80 / 中央钮 132) ≤ wDp; wDp≤0 → 宽档。
pub fn bottom_bar_wide_fits(
    w_dp: i32,
    is_today: bool,
    nav_enabled: bool,
    show_capsule: bool,
    show_center_button: bool,
) -> bool {
    let _ = is_today; // 中央钮默认值 = !isToday, 由调用方求值后显式传入。
    if w_dp <= 0 {
        return true;
    }
    let buttons = if !nav_enabled {
        0.0
    } else if show_center_button {
        132.0
    } else {
        80.0
    };
    let capsule = if show_capsule { 36.0 + 4.0 } else { 0.0 };
    20.0 + capsule + buttons <= w_dp as f32
}

/// todayContentHeightDp(WidgetBitmapRenderers.kt:577-586):
/// 无课表 → top+20; 学期外/无课 → top+22+14; 否则行几何单一真值。
pub fn today_content_height_dp(data: &WidgetData, header_space: bool) -> f32 {
    if !data.has_table {
        return content_top_dp(header_space) + 20.0;
    }
    if data.semester_status != SemesterStatus::InRange {
        return content_top_dp(header_space) + 22.0 + 14.0;
    }
    if data.courses.is_empty() {
        return content_top_dp(header_space) + 22.0 + 14.0;
    }
    content_height_dp(&data.courses, header_space, Some(&data.time_json))
}

/// twoDayContentHeightDp(:751-772): pad 12 顶; 无课表/零天 → +20; 学期外 → +22+14;
/// 最高列 = 列头 20 + 冲突分行课程(单栏 36+6, 冲突行 maxStack 公式+6)/空列 16; 底 pad 12。
pub fn two_day_content_height_dp(data: &TwoDayData) -> f32 {
    let h = 12.0f32;
    if !data.has_table || data.days.is_empty() {
        return h + 20.0;
    }
    if data.semester_status != SemesterStatus::InRange {
        return h + 22.0 + 14.0;
    }
    let col_h = data
        .days
        .iter()
        .map(|day| {
            if day.courses.is_empty() {
                return 20.0 + 16.0;
            }
            let mut cy = 20.0f32;
            for row in week_lane_rows(&day.courses, Some(&day.time_json)) {
                if row.lane_count == 1 {
                    cy += 36.0 + 6.0;
                } else {
                    let max_stack = max_stack_of(&row);
                    cy += max_stack as f32 * 36.0 + (max_stack - 1) as f32 * 3.0 + 6.0;
                }
            }
            cy
        })
        .fold(f32::NEG_INFINITY, f32::max);
    h + col_h + 12.0
}

/// shownDays 单一口径(weekList/weekView 共用): visibleDays 空 → 全量; 否则过滤 + 星序。
fn shown_days<'a>(days: &'a [DayData], visible_days: &[i32]) -> Vec<&'a DayData> {
    let mut out: Vec<&DayData> = if visible_days.is_empty() {
        days.iter().collect()
    } else {
        days.iter()
            .filter(|d| visible_days.contains(&d.day_of_week))
            .collect()
    };
    out.sort_by_key(|d| d.day_of_week);
    out
}

/// weekListContentHeightDp(:777-798): 外 pad 6×2; 状态行 16(学期外);
/// 列 = 状态 + 标题 12+14 + chip 14+6 + 课程 (16+3)*n。
pub fn week_list_content_height_dp(data: &WeekData, visible_days: &[i32]) -> f32 {
    let outer_pad = 6.0f32;
    if !data.has_table {
        return outer_pad * 2.0 + 20.0;
    }
    let shown = shown_days(&data.days, visible_days);
    if shown.is_empty() {
        return outer_pad * 2.0 + 20.0;
    }
    let status_h = if data.semester_status != SemesterStatus::InRange {
        16.0
    } else {
        0.0
    };
    let col_h = shown
        .iter()
        .map(|day| {
            let mut cy = status_h + 12.0 + 14.0;
            if !day.courses.is_empty() {
                cy += 14.0 + 6.0;
                cy += day.courses.len() as f32 * 16.0 + (day.courses.len() - 1) as f32 * 3.0;
            }
            cy
        })
        .fold(f32::NEG_INFINITY, f32::max);
    outer_pad * 2.0 + col_h
}

/// weekViewContentHeightDp(:807-858): 外 pad 6×2; 列宽同渲染式;
/// 课程行 = wrapMax2Lines 行数×lineH + 3(含尾课收尾), 静态脸 take(maxCoursesPerDay)。
/// lineH(9sp fontMetrics/density)由调用方注入; breakText/measure 注入度量。
pub fn week_view_content_height_dp(
    data: &WeekData,
    visible_days: &[i32],
    w_dp: f32,
    density: f32,
    line_h: f32,
    max_courses_per_day: usize,
    use_alias: bool,
    break_text: impl Fn(&str, f32) -> usize,
    measure: impl Fn(&str) -> f32,
) -> f32 {
    let outer_pad = 6.0f32;
    if !data.has_table {
        return outer_pad * 2.0 + 20.0;
    }
    let shown = shown_days(&data.days, visible_days);
    if shown.is_empty() {
        return outer_pad * 2.0 + 20.0;
    }
    let status_h = if data.semester_status != SemesterStatus::InRange {
        16.0
    } else {
        0.0
    };
    let col_gap = 4.0f32;
    let col_w = (w_dp - outer_pad * 2.0 - col_gap * (shown.len() - 1) as f32) / shown.len() as f32;
    let text_pad = 4.0f32;
    let max_text_width = col_w - text_pad * 2.0;
    let col_h = shown
        .iter()
        .map(|day| {
            let mut cy = status_h + 12.0 + 14.0;
            if !day.courses.is_empty() {
                cy += 14.0 + 4.0;
                for course in day.courses.iter().take(max_courses_per_day) {
                    let name = display_name(course, use_alias);
                    let lines =
                        wrap_max_2_lines(&name, &break_text, &measure, max_text_width * density);
                    cy += lines.len() as f32 * line_h;
                    cy += 3.0;
                }
            }
            cy
        })
        .fold(f32::NEG_INFINITY, f32::max);
    outer_pad * 2.0 + col_h
}

/// compactShownDays(:1062-1074): compactWindow 优先(visibleDays 过滤空集回退全窗,
/// 按日期升序); 空 → 回退 weekViewCompactColumns 旧口径(星序)。
pub fn compact_shown_days(data: &WeekData, visible_days: &[i32], today_dow: i32) -> Vec<DayData> {
    if !data.compact_window.is_empty() {
        let win: Vec<DayData> = if visible_days.is_empty() {
            data.compact_window.clone()
        } else {
            let filtered: Vec<DayData> = data
                .compact_window
                .iter()
                .filter(|d| visible_days.contains(&d.day_of_week))
                .cloned()
                .collect();
            if filtered.is_empty() {
                data.compact_window.clone()
            } else {
                filtered
            }
        };
        let mut win = win;
        win.sort_by_key(|d| d.date);
        return win;
    }
    let pool: Vec<DayData> = if visible_days.is_empty() {
        data.days.clone()
    } else {
        data.days
            .iter()
            .filter(|d| visible_days.contains(&d.day_of_week))
            .cloned()
            .collect()
    };
    let pooled = WeekData::new(pool, data.has_table);
    let dows = week_view_compact_columns(&pooled, today_dow, 3);
    let mut out: Vec<DayData> = data
        .days
        .iter()
        .filter(|d| dows.contains(&d.day_of_week))
        .cloned()
        .collect();
    out.sort_by_key(|d| d.day_of_week);
    out
}

/// visibleDaysForRender(:1082-1091): keepDateOrder=true 保输入序(真实日期序);
/// false → 星序(regular 历史行为)。
pub fn visible_days_for_render(
    days: &[DayData],
    visible_days: &[i32],
    keep_date_order: bool,
) -> Vec<DayData> {
    let mut filtered: Vec<DayData> = if visible_days.is_empty() {
        days.to_vec()
    } else {
        days.iter()
            .filter(|d| visible_days.contains(&d.day_of_week))
            .cloned()
            .collect()
    };
    if !keep_date_order {
        filtered.sort_by_key(|d| d.day_of_week);
    }
    filtered
}

/// compactWindowDates(:1098-1104): 今日居首 → [a, a+1, a+2]; 居次 → [a−1, a, a+1];
/// 固定三天不跳空, 可越出本周。anchor 默认 today(最近有课日自动跳时显式传入)。
pub fn compact_window_dates(
    today: NaiveDate,
    today_first: bool,
    anchor_date: NaiveDate,
) -> Vec<NaiveDate> {
    let _ = today; // 缺省 anchor=today 由调用方求值后显式传入。
    if today_first {
        vec![
            anchor_date,
            anchor_date + chrono::Duration::days(1),
            anchor_date + chrono::Duration::days(2),
        ]
    } else {
        vec![
            anchor_date - chrono::Duration::days(1),
            anchor_date,
            anchor_date + chrono::Duration::days(1),
        ]
    }
}

/// weekViewCompactColumns(:1112-1121): 有课日成池(空回退全部), 今天必保;
/// 与今天距离最近 maxColumns 列(稳定排序平手保持池序), 最终星序输出。
pub fn week_view_compact_columns(data: &WeekData, today_dow: i32, max_columns: usize) -> Vec<i32> {
    let mut pool: Vec<i32> = {
        let busy: Vec<i32> = data
            .days
            .iter()
            .filter(|d| !d.courses.is_empty())
            .map(|d| d.day_of_week)
            .collect();
        if busy.is_empty() {
            data.days.iter().map(|d| d.day_of_week).collect()
        } else {
            busy
        }
    };
    if !pool.contains(&today_dow) {
        pool.push(today_dow);
    }
    pool.sort_by_key(|d| (d - today_dow).abs());
    let mut out: Vec<i32> = pool.into_iter().take(max_columns).collect();
    out.sort();
    out
}

/// weekGridMinimumTodayData(:1126-1148): 最近有课日 → 显式 target ?: 首个有课日 ?:
/// 最早日期 ?: today; 否则 today。timeJson 取首日; isToday=target==today。
pub fn week_grid_minimum_today_data(data: &WeekData, today: NaiveDate) -> WidgetData {
    let time_json = data
        .days
        .first()
        .map(|d| d.time_json.clone())
        .unwrap_or_default();
    let target_date = if data.week_display_status == WeekDisplayStatus::NearestBusyDay {
        data.nearest_busy_target_date
            .or_else(|| {
                data.days
                    .iter()
                    .find(|d| !d.courses.is_empty())
                    .map(|d| d.date)
            })
            .or_else(|| data.days.iter().map(|d| d.date).min())
            .unwrap_or(today)
    } else {
        today
    };
    let target_day = data.days.iter().find(|d| d.date == target_date);
    let mut out = WidgetData::new(
        target_date,
        target_day.map(|d| d.courses.clone()).unwrap_or_default(),
        time_json,
        data.has_table,
    );
    out.is_dark = data.is_dark;
    out.theme_key = data.theme_key.clone();
    out.semester_status = data.semester_status;
    out.is_today = target_date == today;
    out.is_grey = target_day.map(|d| d.is_grey).unwrap_or(false);
    out.week_display_status = data.week_display_status;
    out
}

// ── WeekGridWideWindowCore(4×2 专属窗口核心) ──

/// WeekGridWideMode。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeekGridWideMode {
    Vertical,
    Horizontal,
}

/// WeekGridWideLabelSide。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeekGridWideLabelSide {
    Left,
    Right,
}

/// WeekGridWideSettings: 默认 VERTICAL/LEFT。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeekGridWideSettings {
    pub mode: WeekGridWideMode,
    pub label_side: WeekGridWideLabelSide,
}

impl Default for WeekGridWideSettings {
    fn default() -> Self {
        Self {
            mode: WeekGridWideMode::Vertical,
            label_side: WeekGridWideLabelSide::Left,
        }
    }
}

/// WidePeriod: 物理节次行(node 为标签, 索引用物理槽位)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidePeriod {
    pub node: i32,
    pub start_minute: Option<i32>,
    pub end_minute: Option<i32>,
}

/// PeriodWindow。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeriodWindow {
    pub start_index: i32,
    pub count: i32,
}

/// visibleDates: HORIZONTAL → 今天起 3 天(跨周/月/年保日期序);
/// VERTICAL → 本周一日起 7 天。
pub fn visible_dates(today: NaiveDate, mode: WeekGridWideMode) -> Vec<NaiveDate> {
    let start = if mode == WeekGridWideMode::Horizontal {
        today
    } else {
        today - chrono::Duration::days(today.weekday().number_from_monday() as i64 - 1)
    };
    let count = if mode == WeekGridWideMode::Horizontal {
        3
    } else {
        7
    };
    (0..count)
        .map(|i| start + chrono::Duration::days(i))
        .collect()
}

/// visiblePeriods: count=capacity.max(4).min(size); finished=takeWhile 已下课;
/// 时间不可解析的行不得借课程结束时间跳过(takeWhile 中断)。
pub fn visible_periods(periods: &[WidePeriod], now_minute: i32, capacity: i32) -> PeriodWindow {
    let size = periods.len() as i32;
    let count = capacity.max(4).min(size);
    let finished = periods
        .iter()
        .take_while(|p| p.end_minute.is_some_and(|end| now_minute >= end))
        .count() as i32;
    PeriodWindow {
        start_index: finished.min(size - count),
        count,
    }
}

/// intersectPeriodSpan: 窗口相对 [first, last] 闭区间; 无交集 → None。
pub fn intersect_period_span(
    start_index: i32,
    end_exclusive: i32,
    window: PeriodWindow,
) -> Option<(i32, i32)> {
    let first = start_index.max(window.start_index);
    let end = end_exclusive.min(window.start_index + window.count);
    if first < end {
        Some((first - window.start_index, end - window.start_index - 1))
    } else {
        None
    }
}

/// org.json JSONObject.optInt(name, fallback) 语义(WeekGridWideRenderer.kt:38):
/// Number → intValue(浮点向零截断, 超 i32 域按 Java 窄化取低 32 位);
/// String → Integer.parseInt(Unicode Nd 含全角, 不 trim), 失败回退;
/// 缺失/null/布尔/对象/数组 → 回退。core 各 optInt 为私有跨域不可消费,
/// 本域按 org.json 契约直译; 整数解析复用 grammar::java_parse_int。
fn opt_int(node: Option<&serde_json::Value>, fallback: i32) -> i32 {
    match node {
        Some(serde_json::Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                i as i32
            } else if let Some(u) = n.as_u64() {
                u as i32
            } else {
                n.as_f64().map(|f| f as i32).unwrap_or(fallback)
            }
        }
        Some(serde_json::Value::String(s)) => {
            sleepy_core::wakeup::compat::grammar::java_parse_int(s).unwrap_or(fallback)
        }
        _ => fallback,
    }
}

/// WeekGridWideRenderer.periods(:35-43): node 缺省 index+1; 分钟钟面解析(HH:mm[:ss]);
/// 非对象行跳过; 按 node 稳定排序; 坏 JSON → 空。
pub fn wide_periods(time_json: &str) -> Vec<WidePeriod> {
    let Ok(serde_json::Value::Array(rows)) = serde_json::from_str::<serde_json::Value>(time_json)
    else {
        return Vec::new();
    };
    let mut out: Vec<WidePeriod> = rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let obj = row.as_object()?;
            let minute = |key: &str| -> Option<i32> {
                let raw =
                    kotlin_trim(obj.get(key).and_then(|v| v.as_str()).unwrap_or("")).to_string();
                let t = sleepy_core::time_table::parse_local_time(&raw)?;
                use chrono::Timelike;
                Some((t.hour() * 3600 + t.minute() * 60 + t.second()) as i32 / 60)
            };
            Some(WidePeriod {
                node: opt_int(obj.get("node"), index as i32 + 1),
                start_minute: minute("start"),
                end_minute: minute("end"),
            })
        })
        .collect();
    out.sort_by_key(|p| p.node);
    out
}

/// WeekGridWideRenderer.capacity(:46-50): floor((heightPx/density − 12)/(36*font)), 至少 4;
/// fontScale < 1 按 1。
pub fn wide_capacity(height_px: f32, density: f32, font_scale: f32) -> i32 {
    let font = font_scale.max(1.0);
    (((height_px / density - 12.0) / (36.0 * font)).floor() as i32).max(4)
}

// ── sanitizeTimeJsonForDisplay(TimeTableUtils.kt:755-806) ──

/// 严格分钟钟面 "(?:[01]\d|2[0-3]):[0-5]\d"(core parse_period_clock 私有, 本域同款复刻)。
fn is_period_clock(raw: &str) -> bool {
    let v = kotlin_trim(raw);
    let b = v.as_bytes();
    if b.len() != 5 || b[2] != b':' {
        return false;
    }
    let hour_ok = (b[0] == b'0' || b[0] == b'1') && b[1].is_ascii_digit()
        || b[0] == b'2' && (b'0'..=b'3').contains(&b[1]);
    let min_ok = (b'0'..=b'5').contains(&b[3]) && b[4].is_ascii_digit();
    hour_ok && min_ok
}

/// 保键序 JSON 值: serde_json 默认 Map 为键排序 BTreeMap, 会丢 JSONArray.toString
/// 的键插入序契约; 用自定义 Visitor 按文档序收键(MapAccess 逐键喂入即文档序),
/// 零新依赖。数字经 serde_json::Number 保真 Display。
#[derive(Debug, Clone)]
enum OrderedJson {
    Null,
    Bool(bool),
    Number(serde_json::Number),
    String(String),
    Array(Vec<OrderedJson>),
    Object(Vec<(String, OrderedJson)>),
}

impl OrderedJson {
    fn to_compact_string(&self) -> String {
        match self {
            OrderedJson::Null => "null".into(),
            OrderedJson::Bool(b) => b.to_string(),
            OrderedJson::Number(n) => n.to_string(),
            OrderedJson::String(s) => serde_json::to_string(s).expect("字符串序列化不失败"),
            OrderedJson::Array(items) => {
                let parts: Vec<String> = items.iter().map(|v| v.to_compact_string()).collect();
                format!("[{}]", parts.join(","))
            }
            OrderedJson::Object(entries) => {
                let parts: Vec<String> = entries
                    .iter()
                    .map(|(k, v)| {
                        format!(
                            "{}:{}",
                            serde_json::to_string(k).expect("键序列化不失败"),
                            v.to_compact_string()
                        )
                    })
                    .collect();
                format!("{{{}}}", parts.join(","))
            }
        }
    }
}

impl<'de> serde::Deserialize<'de> for OrderedJson {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = OrderedJson;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("任意 JSON 值")
            }
            fn visit_unit<E>(self) -> Result<OrderedJson, E> {
                Ok(OrderedJson::Null)
            }
            fn visit_bool<E>(self, v: bool) -> Result<OrderedJson, E> {
                Ok(OrderedJson::Bool(v))
            }
            fn visit_i64<E>(self, v: i64) -> Result<OrderedJson, E> {
                Ok(OrderedJson::Number(v.into()))
            }
            fn visit_u64<E>(self, v: u64) -> Result<OrderedJson, E> {
                Ok(OrderedJson::Number(v.into()))
            }
            fn visit_f64<E>(self, v: f64) -> Result<OrderedJson, E> {
                Ok(serde_json::Number::from_f64(v)
                    .map(OrderedJson::Number)
                    .unwrap_or(OrderedJson::Null))
            }
            fn visit_str<E>(self, v: &str) -> Result<OrderedJson, E> {
                Ok(OrderedJson::String(v.to_string()))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<OrderedJson, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element()? {
                    items.push(item);
                }
                Ok(OrderedJson::Array(items))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<OrderedJson, A::Error> {
                let mut entries = Vec::new();
                while let Some((k, v)) = map.next_entry::<String, OrderedJson>()? {
                    entries.push((k, v));
                }
                Ok(OrderedJson::Object(entries))
            }
        }
        deserializer.deserialize_any(V)
    }
}

/// 仅格式规整: start/end 为字符串且可解析且带首尾空白 → trim; 其它一律原样。
/// 解析失败/非数组 → 原串; 无变化 → 原串逐字节(键序/空白不动)。
/// 有变化 → 紧凑序列化且对象键保持文档序。
pub fn sanitize_time_json_for_display(time_json: &str) -> String {
    let Ok(OrderedJson::Array(rows)) = serde_json::from_str::<OrderedJson>(time_json) else {
        return time_json.to_string();
    };
    let mut changed = false;
    let mut out_rows: Vec<OrderedJson> = Vec::with_capacity(rows.len());
    for row in rows {
        let OrderedJson::Object(entries) = row else {
            out_rows.push(row);
            continue;
        };
        let mut new_entries = Vec::with_capacity(entries.len());
        for (key, value) in entries {
            if key == "start" || key == "end" {
                if let OrderedJson::String(raw) = &value {
                    let trimmed = kotlin_trim(raw);
                    if is_period_clock(raw) && raw != trimmed {
                        new_entries.push((key, OrderedJson::String(trimmed.to_string())));
                        changed = true;
                        continue;
                    }
                }
            }
            new_entries.push((key, value));
        }
        out_rows.push(OrderedJson::Object(new_entries));
    }
    if changed {
        OrderedJson::Array(out_rows).to_compact_string()
    } else {
        time_json.to_string()
    }
}
