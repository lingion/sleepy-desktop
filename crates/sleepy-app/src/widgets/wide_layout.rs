//! WeekGridWideRenderer.layout/layoutText/textLine + WeekGridWideSettingsStore +
//! WeekGridWideWidgetProvider.modeForReceiverName + WidgetBoundaryScheduler 纯函数 +
//! WidgetUpdater.nextMidnightDelayMillis(b356e2349)直译。
//! Paint 测宽与字体度量以闭包注入; 位图绘制与 AlarmManager/WorkManager 门面
//! 归 widgets-2 / 宿主壳层。

use std::collections::HashMap;

use chrono::{NaiveDateTime, Timelike};
use sleepy_core::model::Course;
use sleepy_core::time_table::time_slots_for;

use crate::widgets::fixed_window::entries_of;
use crate::widgets::geometry::{
    visible_dates, visible_periods, wide_capacity, wide_periods, PeriodWindow,
    WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings, WidePeriod,
};
use crate::widgets::lanes::{grid_day_lanes, week_lane_rows};
use crate::widgets::models::WeekData;
use crate::widgets::text::{display_name, ellipsize_by};

/// RectF 值语义(左/上/右/下)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl RectF {
    pub fn width(&self) -> f32 {
        self.right - self.left
    }
    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }
    pub fn center_y(&self) -> f32 {
        (self.top + self.bottom) / 2.0
    }
    fn inset(&self, dx: f32, dy: f32) -> RectF {
        RectF {
            left: self.left + dx,
            top: self.top + dy,
            right: self.right - dx,
            bottom: self.bottom - dy,
        }
    }
}

/// Paint.FontMetrics 注入面(仅 ascent/descent 参与行高与基线)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    pub ascent: f32,
    pub descent: f32,
}

/// WideText(:25)。
#[derive(Debug, Clone, PartialEq)]
pub struct WideText {
    pub text: String,
    pub bounds: RectF,
    pub baseline: f32,
    pub size: f32,
}

/// WideCard(:26): 课程按值持有(桌面端无引用语义)。
#[derive(Debug, Clone, PartialEq)]
pub struct WideCard {
    pub course: Course,
    pub date: chrono::NaiveDate,
    pub bounds: RectF,
    pub title: WideText,
    pub room: WideText,
}

/// WideGridLayout(:27-30)。
#[derive(Debug, Clone, PartialEq)]
pub struct WideGridLayout {
    pub dates: Vec<chrono::NaiveDate>,
    pub periods: Vec<WidePeriod>,
    pub window: PeriodWindow,
    pub body: RectF,
    pub cards: Vec<WideCard>,
    pub day_extent: f32,
    pub period_extent: f32,
}

/// 布局环境: 密度/字号缩放/形态设置/别名开关(基线从 Context/AppPrefs 读)。
#[derive(Debug, Clone, Copy)]
pub struct WideLayoutSettings {
    pub density: f32,
    pub font_scale: f32,
    pub settings: WeekGridWideSettings,
    pub use_alias: bool,
}

/// layout(:50-101): 物理槽位窗口 + 分数行(ownTime 课) + lane 分宽 + inset(d,d)。
/// 文字测量与度量注入, 默认简化度量(0.6em 宽, ascent -0.8/descent 0.2)。
pub fn layout(
    data: &WeekData,
    env: &WideLayoutSettings,
    now: NaiveDateTime,
    width_px: i32,
    height_px: i32,
) -> WideGridLayout {
    layout_with(
        data,
        env,
        now,
        width_px,
        height_px,
        |text, size| size * 0.6 * text.chars().count() as f32,
        |size| FontMetrics {
            ascent: -0.8 * size,
            descent: 0.2 * size,
        },
    )
}

/// layout 的测量注入版: measure_at(text, textSizePx), metrics_of(textSizePx)。
pub fn layout_with(
    data: &WeekData,
    env: &WideLayoutSettings,
    now: NaiveDateTime,
    width_px: i32,
    height_px: i32,
    measure_at: impl Fn(&str, f32) -> f32,
    metrics_of: impl Fn(f32) -> FontMetrics,
) -> WideGridLayout {
    let d = env.density;
    let pad = 6.0 * d;
    let anchor_date = data.nearest_busy_target_date.unwrap_or(now.date());
    let dates = visible_dates(anchor_date, env.settings.mode);
    let time_json = data
        .days
        .first()
        .map(|day| day.time_json.as_str())
        .unwrap_or("");
    let periods = wide_periods(time_json);
    let vertical = env.settings.mode == WeekGridWideMode::Vertical;
    let now_min = (now.hour() * 60 + now.minute()) as i32;
    let window = if vertical {
        visible_periods(
            &periods,
            now_min,
            wide_capacity(height_px as f32, d, env.font_scale),
        )
    } else {
        PeriodWindow {
            start_index: 0,
            count: periods.len() as i32,
        }
    };
    let label_width = (if vertical { 22.0 } else { 34.0 }) * d;
    let header = if vertical { 0.0 } else { 34.0 * d };
    let left_labels = vertical || env.settings.label_side == WeekGridWideLabelSide::Left;
    let body = RectF {
        left: pad + if left_labels { label_width } else { 0.0 },
        top: pad + header,
        right: (width_px as f32 - pad - if left_labels { 0.0 } else { label_width })
            .max(pad + label_width + d),
        bottom: (height_px as f32 - pad).max(pad + header + d),
    };
    let day_extent = (if vertical {
        body.width()
    } else {
        body.height()
    }) / dates.len().max(1) as f32;
    let period_extent = (if vertical {
        body.height()
    } else {
        body.width()
    }) / window.count.max(1) as f32;
    let slots = time_slots_for(time_json);
    let mut cards: Vec<WideCard> = Vec::new();
    for (day_index, date) in dates.iter().enumerate() {
        let Some(day) = data.days.iter().find(|day| day.date == *date) else {
            continue;
        };
        for lane in grid_day_lanes(&day.courses, Some(&day.time_json)) {
            let course = &lane.course;
            let Some(first) = periods.iter().position(|p| p.node >= course.start_node) else {
                continue;
            };
            let first = first as i32;
            let step = course.step.max(1);
            let end = periods
                .iter()
                .rposition(|p| p.node < course.start_node + step)
                .map(|i| i as i32 + 1)
                .unwrap_or(0);
            if first < 0 || end <= first {
                continue;
            }
            let fractional = if course.own_time || course.is_irregular_time() {
                sleepy_core::time_table::time_to_fractional_rows(
                    &course.start_time,
                    &course.end_time,
                    &slots,
                )
            } else {
                None
            };
            let start = fractional
                .map(|f| f.0)
                .unwrap_or(first as f32)
                .max(window.start_index as f32)
                - window.start_index as f32;
            let finish = fractional
                .map(|f| f.1)
                .unwrap_or(end as f32)
                .min((window.start_index + window.count) as f32)
                - window.start_index as f32;
            if finish <= start {
                continue;
            }
            let day_start = day_index as f32 + lane.lane_start_fraction;
            let day_end = day_start + lane.lane_width_fraction;
            let rect = if vertical {
                RectF {
                    left: body.left + day_start * day_extent,
                    top: body.top + start * period_extent,
                    right: body.left + day_end * day_extent,
                    bottom: body.top + finish * period_extent,
                }
            } else {
                RectF {
                    left: body.left + start * period_extent,
                    top: body.top + day_start * day_extent,
                    right: body.left + finish * period_extent,
                    bottom: body.top + day_end * day_extent,
                }
            };
            let rect = rect.inset(d, d);
            if rect.width() <= 0.0 || rect.height() <= 0.0 {
                continue;
            }
            let name = display_name(course, env.use_alias);
            let (title, room) = layout_text(
                rect,
                &name,
                &course.room,
                d,
                env.font_scale,
                &measure_at,
                &metrics_of,
            );
            cards.push(WideCard {
                course: course.clone(),
                date: *date,
                bounds: rect,
                title,
                room,
            });
        }
    }
    WideGridLayout {
        dates,
        periods,
        window,
        body,
        cards,
        day_extent,
        period_extent,
    }
}

/// layoutText(:104-111): inset=min(3d, w*.08, h*.08); 教室占内区高 36%;
/// 标题 preferred 11d*font, 教室 8d*font。
pub fn layout_text(
    rect: RectF,
    name: &str,
    room: &str,
    density: f32,
    font: f32,
    measure_at: impl Fn(&str, f32) -> f32,
    metrics_of: impl Fn(f32) -> FontMetrics,
) -> (WideText, WideText) {
    let font = font.max(1.0);
    let inset = (3.0 * density)
        .min(rect.width() * 0.08)
        .min(rect.height() * 0.08);
    let inner = rect.inset(inset, inset);
    let room_height = if crate::theme::course_color::kotlin_is_blank(room) {
        0.0
    } else {
        inner.height() * 0.36
    };
    let title_area = RectF {
        left: inner.left,
        top: inner.top,
        right: inner.right,
        bottom: inner.bottom - room_height,
    };
    let room_area = RectF {
        left: inner.left,
        top: inner.bottom - room_height,
        right: inner.right,
        bottom: inner.bottom,
    };
    let title = text_line(
        name,
        title_area,
        11.0 * density * font,
        &measure_at,
        &metrics_of,
    );
    let room_text = text_line(
        room,
        room_area,
        8.0 * density * font,
        &measure_at,
        &metrics_of,
    );
    (title, room_text)
}

/// breakText 贪心: 最长字符前缀宽度 <= max_w(至少 0)。
fn break_text(text: &str, max_w: f32, measure_at: &impl Fn(&str, f32) -> f32, size: f32) -> usize {
    let mut count = 0usize;
    let mut candidate = String::new();
    for ch in text.chars() {
        let mut next = candidate.clone();
        next.push(ch);
        if measure_at(&next, size) > max_w {
            break;
        }
        candidate = next;
        count += 1;
    }
    count
}

/// textLine(:113-136): 字号 min(preferred, h*0.8) 地板 0.1; 首字形超宽等比缩;
/// maxLines=floor(h/lineHeight) 地板 1; 换行归一空格; 末行 ellipsize,
/// 只剩省略号/空白 → breakText 硬截兜底。
pub fn text_line(
    value: &str,
    bounds: RectF,
    preferred: f32,
    measure_at: impl Fn(&str, f32) -> f32,
    metrics_of: impl Fn(f32) -> FontMetrics,
) -> WideText {
    let mut size = preferred.min(bounds.height() * 0.8).max(0.1);
    let trimmed = sleepy_core::wakeup::compat::grammar::kotlin_trim_start(value);
    let first_glyph: String = trimmed.chars().take(1).collect();
    if !first_glyph.is_empty() {
        let glyph_width = measure_at(&first_glyph, size);
        if glyph_width > bounds.width() && glyph_width > 0.0 {
            size *= bounds.width() / glyph_width;
        }
    }
    let metrics = metrics_of(size);
    let line_height = metrics.descent - metrics.ascent;
    let max_lines = ((bounds.height() / line_height) as i32).max(1) as usize;
    let mut remaining = value.replace('\n', " ");
    let mut lines: Vec<String> = Vec::new();
    while !remaining.is_empty() && lines.len() < max_lines && bounds.width() > 0.0 {
        if lines.len() == max_lines - 1 {
            let shortened = ellipsize_by(|t| measure_at(t, size), &remaining, bounds.width());
            let has_real_char = shortened.chars().any(|c| c != '…' && !c.is_whitespace());
            let line = if has_real_char {
                shortened
            } else {
                let n = break_text(&remaining, bounds.width(), &measure_at, size);
                remaining.chars().take(n).collect()
            };
            lines.push(line);
            break;
        }
        let length = break_text(&remaining, bounds.width(), &measure_at, size);
        if length == 0 {
            break;
        }
        let head: String = remaining.chars().take(length).collect();
        remaining = remaining.chars().skip(length).collect();
        lines.push(head);
    }
    let baseline =
        bounds.center_y() - lines.len().max(1) as f32 * line_height / 2.0 - metrics.ascent;
    WideText {
        text: lines.join("\n"),
        bounds,
        baseline,
        size,
    }
}

// ── WeekGridWideSettingsStore(raw map 进出) ──

/// modeForReceiverName(WeekGridWideWidgetProvider.kt:86-90): 取 '.' 后简名。
pub fn mode_for_receiver_name(name: Option<&str>) -> Option<WeekGridWideMode> {
    match name.map(|n| n.rsplit('.').next().unwrap_or(n)) {
        Some("WeekGridVerticalWidgetProvider") => Some(WeekGridWideMode::Vertical),
        Some("WeekGridHorizontalWidgetProvider") => Some(WeekGridWideMode::Horizontal),
        _ => None,
    }
}

pub const WIDE_SETTINGS_PREFS_NAME: &str = "widget_wide_grid";

/// read: 布局由 receiver 固定(缺省 VERTICAL), 只有 side 持久化;
/// 非法 side → LEFT。legacy mode 键被忽略。
pub fn wide_settings_read(
    raw: &HashMap<String, String>,
    widget_id: i32,
    receiver_name: Option<&str>,
) -> WeekGridWideSettings {
    let mode = mode_for_receiver_name(receiver_name).unwrap_or(WeekGridWideMode::Vertical);
    let side = match raw.get(&format!("side_{widget_id}")).map(String::as_str) {
        Some("LEFT") => WeekGridWideLabelSide::Left,
        Some("RIGHT") => WeekGridWideLabelSide::Right,
        _ => WeekGridWideLabelSide::Left,
    };
    WeekGridWideSettings {
        mode,
        label_side: side,
    }
}

/// write: 只写 side, 并清除 legacy mode 键。
pub fn wide_settings_write(
    raw: &mut HashMap<String, String>,
    widget_id: i32,
    settings: WeekGridWideSettings,
) {
    raw.remove(&format!("mode_{widget_id}"));
    let side = match settings.label_side {
        WeekGridWideLabelSide::Left => "LEFT",
        WeekGridWideLabelSide::Right => "RIGHT",
    };
    raw.insert(format!("side_{widget_id}"), side.to_string());
}

pub fn wide_settings_remove(raw: &mut HashMap<String, String>, widget_id: i32) {
    raw.remove(&format!("mode_{widget_id}"));
    raw.remove(&format!("side_{widget_id}"));
}

// ── WidgetBoundaryScheduler 纯函数 ──

/// nextBoundaryMin: min(end+1) 且严格 > nowMin; 无未来边界 → None。
pub fn next_boundary_min(end_mins: &[i32], now_min: i32) -> Option<i32> {
    end_mins
        .iter()
        .map(|e| e + 1)
        .filter(|b| *b > now_min)
        .min()
}

/// nextWidePeriodBoundary: 枚举各节 end 分钟(0..1439 且 > nowMin),
/// 首个令可见窗变化的边界 → 当日该分钟时刻; 无 → None。
pub fn next_wide_period_boundary(
    periods: &[WidePeriod],
    now: NaiveDateTime,
    capacity: i32,
) -> Option<NaiveDateTime> {
    let minute = (now.hour() * 60 + now.minute()) as i32;
    let current = visible_periods(periods, minute, capacity);
    let mut candidates: Vec<i32> = periods
        .iter()
        .filter_map(|p| p.end_minute)
        .filter(|m| (0..=1439).contains(m) && *m > minute)
        .collect();
    candidates.sort_unstable();
    candidates
        .into_iter()
        .find(|m| visible_periods(periods, *m, capacity) != current)
        .map(|m| now.date().and_hms_opt(0, 0, 0).unwrap() + chrono::Duration::minutes(m as i64))
}

/// rowEndMins: 与 FIXED 锚点同源(weekLaneRows → entriesOf, 行取 max end,
/// 不可解析剔除); heightOf 常量 38 只占位不参与分钟。
pub fn row_end_mins(courses: &[Course], time_json: Option<&str>) -> Vec<i32> {
    let rows = week_lane_rows(courses, time_json);
    entries_of(&rows, time_json, |_| 38.0)
        .into_iter()
        .filter_map(|e| e.end_min)
        .collect()
}

// ── WidgetUpdater.nextMidnightDelayMillis ──

/// 距下一个本地午夜的毫秒数 — 恒 > 0(午夜整点 = 整 24h)。
pub fn next_midnight_delay_millis(now: NaiveDateTime) -> i64 {
    let next_midnight = (now.date() + chrono::Duration::days(1))
        .and_hms_opt(0, 0, 0)
        .unwrap();
    (next_midnight - now).num_milliseconds()
}

// week_grid_row_top_px 的 break_after_rows 集合类型在 grid_card 定义;
// 本模块布局不直接消费(渲染接线批处理), 此处仅重导出边界族清单常量。

/// BOUNDARY_FAMILIES(WidgetBoundaryScheduler.kt): 窗口锚点随课程边界变化的族。
pub const BOUNDARY_FAMILIES: [&str; 5] = [
    "TodayWidgetReceiver",
    "TodaySmallWidgetReceiver",
    "TwoDayWidgetReceiver",
    "TwoDaySmallWidgetReceiver",
    "WeekGridSmallWidgetProvider",
];
