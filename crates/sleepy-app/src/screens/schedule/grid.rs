//! 周网格几何与决策纯逻辑。
//! 真源(冻结基线 b356e2349):
//! - util/TimetableViewportPolicy.kt(全文 279 行): 行高链/晚间收起/垂直锁/长课间折权/捏合锚点。
//! - util/MealBreakDetector.kt(全文 87 行): 餐段带检测与显示行映射。
//! - util/GridSeparatorGeometry.kt(全文 24 行): 竖线分段。
//! - ui/component/CourseTableView.kt:321-507/623/1739/1835-1838: 缩放联动/前缀和/列宽/圆角。
//! - util/TimeTableUtils.kt:241-248: 占位行文字适配与展开权重。
//!   纯内存, 禁 GUI/GPU。几何口径与安卓逐位一致(f32 运算顺序保持)。

use std::collections::{HashMap, HashSet};

use chrono::{NaiveTime, Timelike};
use sleepy_core::model::Course;
use sleepy_core::time_table::{self, course_time_parts, parse_time_slot_rows, TimeSlot};
use sleepy_core::wakeup::compat::grammar::kotlin_trim;
use sleepy_core::wakeup::compat::orgjson;

// ---- TimetableViewportPolicy.kt:16-25 常量 ----
pub const DEFAULT_ROW_DP: f32 = 56.0;
pub const FIXED_ROW_DP: f32 = 52.0;
pub const MIN_ROW_DP: f32 = 36.0;
pub const MAX_ROW_DP: f32 = 96.0;
pub const ROW_GAP_DP: f32 = 4.0;
pub const VERTICAL_GESTURE_THRESHOLD_DP: f32 = 8.0;
pub const VERTICAL_DOMINANCE_RATIO: f32 = 1.25;

/// EVENING_START(:25) = 18:00。
pub fn evening_start() -> NaiveTime {
    NaiveTime::from_hms_opt(18, 0, 0).unwrap()
}

fn clamp_f(v: f32, lo: f32, hi: f32) -> f32 {
    v.max(lo).min(hi)
}

/// java.time.LocalTime.parse 语义(HH:mm 或 HH:mm:ss, 与 core 同口径)。
fn parse_local_time(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(s, "%H:%M"))
        .ok()
}

/// parseEveningStart(:28-29): 解析失败回退 18:00。
pub fn parse_evening_start(raw: Option<&str>) -> NaiveTime {
    raw.and_then(parse_local_time).unwrap_or_else(evening_start)
}

fn seconds_of_day(t: NaiveTime) -> i64 {
    (t.hour() * 3600 + t.minute() * 60 + t.second()) as i64
}

/// courseInterval(:253-278): courseTimeParts 优先; 失败退槽位首尾 display 串;
/// 解析失败或 end<=start → None。
fn course_interval(
    course: &Course,
    time_slots: &[TimeSlot],
    time_json: Option<&str>,
) -> Option<(NaiveTime, NaiveTime)> {
    let mapped = time_json.and_then(|json| {
        course_time_parts(
            course.start_node,
            course.step,
            json,
            course.own_time,
            &course.start_time,
            &course.end_time,
        )
    });
    let parts = match mapped {
        Some(p) => p,
        None => {
            let end_node = course.start_node + course.step.max(1) - 1;
            let first = time_slots
                .iter()
                .find(|s| s.node_start == course.start_node)?;
            let last = time_slots.iter().find(|s| s.node_start == end_node)?;
            (first.display_start.clone(), last.display_end.clone())
        }
    };
    let start = parse_local_time(&parts.0)?;
    let end = parse_local_time(&parts.1)?;
    if end > start {
        Some((start, end))
    } else {
        None
    }
}

/// selectVisibleSlots(:41-70) 的产物。
#[derive(Debug, Clone, PartialEq)]
pub struct VisibleSlots {
    pub slots: Vec<TimeSlot>,
    pub hidden_evening_count: usize,
}

/// selectVisibleSlots(:41-70): 只裁尾部晚间槽; 不可解析课程保留全表;
/// 课程结束严格晚于 eveningStart 即保留全部晚间。
pub fn select_visible_slots(
    all_courses: &[Course],
    time_slots: &[TimeSlot],
    visible_days: &HashSet<i32>,
    time_json: Option<&str>,
    auto_hide_empty_evening: bool,
    evening_start: NaiveTime,
) -> VisibleSlots {
    let full = || VisibleSlots {
        slots: time_slots.to_vec(),
        hidden_evening_count: 0,
    };
    if !auto_hide_empty_evening || time_slots.is_empty() {
        return full();
    }
    let Some(first_evening) = time_slots.iter().position(|s| s.start >= evening_start) else {
        return full();
    };
    let relevant: Vec<&Course> = all_courses
        .iter()
        .filter(|c| visible_days.contains(&c.day))
        .collect();
    let has_unknown = relevant
        .iter()
        .any(|c| course_interval(c, time_slots, time_json).is_none());
    if has_unknown {
        return full();
    }
    let has_evening = relevant.iter().any(|c| {
        course_interval(c, time_slots, time_json)
            .map(|(_, end)| end > evening_start)
            .unwrap_or(false)
    });
    if has_evening {
        return full();
    }
    VisibleSlots {
        slots: time_slots[..first_evening].to_vec(),
        hidden_evening_count: time_slots.len() - first_evening,
    }
}

/// fitRowHeightDp(:73-89): 总权重先除, 再钳 [36×safeScale, 56×safeScale]。
pub fn fit_row_height_dp(
    available_grid_height_dp: f32,
    slot_weights: Option<&[f32]>,
    slot_count: usize,
    content_scale: f32,
) -> f32 {
    let safe_scale = clamp_f(content_scale, 0.7, 1.3);
    let min_row = MIN_ROW_DP * safe_scale;
    let default_row = DEFAULT_ROW_DP * safe_scale;
    let total_weight = match slot_weights {
        None => (slot_count.max(1)) as f32,
        Some([]) => (slot_count.max(1)) as f32,
        Some(w) => {
            let mut sum = 0.0f32;
            for x in w {
                sum += x;
            }
            sum.max(1.0)
        }
    };
    clamp_f(
        available_grid_height_dp / total_weight,
        min_row,
        default_row,
    )
}

/// baseRowHeightDp(:92-100): 自适应开=拟合; 关=52×clamp(scale,0.7,1.3)。
pub fn base_row_height_dp(adaptive: bool, fit_row_height_dp: f32, content_scale: f32) -> f32 {
    if adaptive {
        fit_row_height_dp
    } else {
        FIXED_ROW_DP * clamp_f(content_scale, 0.7, 1.3)
    }
}

/// manualRowHeightDp(:103-108)。
pub fn manual_row_height_dp(
    base_row_height_dp: f32,
    vertical_scale: f32,
    min_row_height_dp: f32,
    max_row_height_dp: f32,
) -> f32 {
    clamp_f(
        base_row_height_dp * vertical_scale,
        min_row_height_dp,
        max_row_height_dp,
    )
}

/// expandWeightsForLongBreaks(:116-134): 空隙分钟折进餐段前一行权重;
/// 分母 = breakUnitMinutes[锚行](>0) 否则 periodMinutes(>0) 否则 45。
pub fn expand_weights_for_long_breaks(
    weights: &[f32],
    breaks_after: &HashSet<usize>,
    break_minutes: &HashMap<usize, i32>,
    break_unit_minutes: Option<&HashMap<usize, i32>>,
    period_minutes: i32,
    enabled: bool,
) -> Vec<f32> {
    if !enabled || breaks_after.is_empty() || weights.is_empty() {
        return weights.to_vec();
    }
    let fallback = if period_minutes > 0 {
        period_minutes
    } else {
        45
    };
    weights
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if !breaks_after.contains(&i) {
                *w
            } else {
                let unit = break_unit_minutes
                    .and_then(|m| m.get(&i).copied())
                    .filter(|u| *u > 0)
                    .unwrap_or(fallback);
                w + break_minutes.get(&i).copied().unwrap_or(0) as f32 / unit as f32
            }
        })
        .collect()
}

/// longBreakCardHeightDp(:143-144): 带厚永不进卡高 — 签名无带参数(基线缺陷防御口径)。
pub fn long_break_card_height_dp(natural_span_dp: f32, gap_dp: f32, min_span_dp: f32) -> f32 {
    natural_span_dp.max(min_span_dp) - gap_dp
}

/// locksVerticalResize(:147-159): 纵向变化 ≥8dp 且 ≥横向×1.25。
pub fn locks_vertical_resize(
    start_vertical_span: f32,
    current_vertical_span: f32,
    start_horizontal_span: f32,
    current_horizontal_span: f32,
) -> bool {
    let vertical_delta = (current_vertical_span - start_vertical_span).abs();
    let horizontal_delta = (current_horizontal_span - start_horizontal_span).abs();
    vertical_delta >= VERTICAL_GESTURE_THRESHOLD_DP
        && vertical_delta >= horizontal_delta * VERTICAL_DOMINANCE_RATIO
}

/// rowHeightFromVerticalSpan(:161-171): 比例下限 0.1; 起点跨度非正 → 基座直接钳。
pub fn row_height_from_vertical_span(
    start_row_height_dp: f32,
    start_vertical_span: f32,
    current_vertical_span: f32,
    min_row_height_dp: f32,
    max_row_height_dp: f32,
) -> f32 {
    if start_vertical_span <= 0.0 {
        return clamp_f(start_row_height_dp, min_row_height_dp, max_row_height_dp);
    }
    let ratio = (current_vertical_span / start_vertical_span).max(0.1);
    clamp_f(
        start_row_height_dp * ratio,
        min_row_height_dp,
        max_row_height_dp,
    )
}

// ---- 捏合锚点(:179-251) ----

/// PinchAnchor(:179-184)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinchAnchor {
    pub start_scroll_px: f32,
    pub weighted_rows_above: f32,
}

/// weightedRowsAbove(:187-194): Kotlin toInt 截断口径。
pub fn weighted_rows_above(r: f32, weights: &[f32]) -> f32 {
    if r <= 0.0 || weights.is_empty() {
        return 0.0;
    }
    let full = (r as i32).max(0) as usize;
    let full = full.min(weights.len());
    let mut acc = 0.0f32;
    for w in &weights[..full] {
        acc += w;
    }
    if full < weights.len() && r > full as f32 {
        acc += weights[full] * (r - full as f32);
    }
    acc
}

/// crossedMealBreaks(:197-200): b < full 严格。
pub fn crossed_meal_breaks(r: f32, break_rows: &[usize]) -> usize {
    let full = (r as i32).max(0);
    break_rows.iter().filter(|b| (**b as i32) < full).count()
}

/// rowCoordinateFromBodyY(:207-226): yOfRows 逆, 30 次二分(带内无精确解, 返回带边界)。
pub fn row_coordinate_from_body_y(
    body_y: f32,
    row_px: f32,
    meal_gap_extra_px: f32,
    break_rows: &[usize],
    weights: &[f32],
) -> f32 {
    if row_px <= 0.0 || body_y <= 0.0 || weights.is_empty() {
        return 0.0;
    }
    let body_y_of = |r: f32| -> f32 {
        row_px * weighted_rows_above(r, weights)
            + meal_gap_extra_px * crossed_meal_breaks(r, break_rows) as f32
    };
    let max_r = weights.len() as f32;
    if body_y >= body_y_of(max_r) {
        return max_r;
    }
    let mut lo = 0.0f32;
    let mut hi = max_r;
    for _ in 0..30 {
        let mid = (lo + hi) / 2.0;
        if body_y_of(mid) < body_y {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

/// capturePinchAnchor(:232-244): 中心落表头区 → acc=0 退化顶端固定。
pub fn capture_pinch_anchor(
    scroll_px: f32,
    center_y_px: f32,
    header_px: f32,
    row_px: f32,
    meal_gap_extra_px: f32,
    break_rows: &[usize],
    weights: &[f32],
) -> PinchAnchor {
    let body_y = (scroll_px + center_y_px - header_px).max(0.0);
    let r = row_coordinate_from_body_y(body_y, row_px, meal_gap_extra_px, break_rows, weights);
    PinchAnchor {
        start_scroll_px: scroll_px,
        weighted_rows_above: weighted_rows_above(r, weights),
    }
}

/// pinchTargetScrollPx(:250-251): 表头与带厚不进补偿, 目标钳非负。
pub fn pinch_target_scroll_px(anchor: &PinchAnchor, row_px0: f32, row_px1: f32) -> f32 {
    (anchor.start_scroll_px + anchor.weighted_rows_above * (row_px1 - row_px0)).max(0.0)
}

// ---- MealBreakDetector.kt ----

/// Zone(:10)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MealZone {
    Midday,
    Evening,
}

/// Break(:12): minutes 用 Long 语义(i64)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MealBreak {
    pub after_row_index: usize,
    pub minutes: i64,
    pub zone: MealZone,
}

/// org.json optString 口径(MealBreakDetector.kt:40, 安卓 API35 生产面):
/// String 原样; Number/Bool 强转字符串; 显式 null → "null"; 对象/数组 →
/// toString 紧凑 JSON(键保插入序, 数字 numberToString, 字符串 android_quote);
/// 缺键 → ""。
fn org_opt_string(
    obj: &serde_json::Map<String, serde_json::Value>,
    order: &orgjson::KeyOrder,
    key: &str,
) -> String {
    match obj.get(key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        Some(serde_json::Value::Bool(b)) => b.to_string(),
        Some(serde_json::Value::Null) => "null".to_string(),
        Some(v) => orgjson::ordered_value_to_string(
            v,
            order.child(&[key]).unwrap_or(&orgjson::KeyOrder::Leaf),
        ),
        None => String::new(),
    }
}

fn plus_minutes_wrapping(t: NaiveTime, minutes: i64) -> NaiveTime {
    let secs = (seconds_of_day(t) + minutes * 60).rem_euclid(86_400);
    NaiveTime::from_num_seconds_from_midnight_opt(secs as u32, 0).unwrap()
}

/// courseCrosses(:70-84): 标准课跨节次直接命中; 否则按有效时间区间与空隙开区间相交。
fn course_crosses(
    course: &Course,
    left_node: i32,
    right_node: i32,
    gap_start: NaiveTime,
    gap_end: NaiveTime,
    time_json: &str,
) -> bool {
    if !course.is_irregular_time()
        && course.start_node <= left_node
        // 基线写作 startNode + step - 1 >= rightNode, 整数比较下与 > 等价。
        && course.start_node + course.step > right_node
    {
        return true;
    }
    let Some((s, e)) = time_table::effective_course_time(
        course.is_irregular_time(),
        &course.start_time,
        &course.end_time,
        course.start_node,
        course.step,
        time_json,
    ) else {
        return false;
    };
    let Some(start) = parse_local_time(kotlin_trim(&s)) else {
        return false;
    };
    let Some(end) = parse_local_time(kotlin_trim(&e)) else {
        return false;
    };
    start < gap_end && end > gap_start
}

/// detect(:32-68): 严格校验(缺数据=不推断, 绝不猜默认铃时);
/// 空隙 (45,240] 分钟; 中点落午/晚区间; 被课程跨越则弃; 每区唯一才保留。
pub fn detect_meal_breaks(time_json: &str, courses: &[Course]) -> Vec<MealBreak> {
    // 基线 JSONArray(timeJson)(MealBreakDetector.kt:33)走安卓 API35 词法
    // (拒对象尾逗号/NaN/Inf, 尾部垃圾容忍), 键插入序 LinkedHashMap;
    // 容器 optString 的 toString 键序依赖该入口保序(修复轮 P1)。
    let Some((array, order)) = orgjson::android_array_construct(time_json) else {
        return Vec::new();
    };
    if array.len() < 2 {
        return Vec::new();
    }
    let array_orders = order.array_items();
    for (i, item) in array.iter().enumerate() {
        let Some(row) = item.as_object() else {
            return Vec::new();
        };
        if !row.contains_key("node") || !row.contains_key("start") || !row.contains_key("end") {
            return Vec::new();
        }
        let row_order = array_orders.get(i).unwrap_or(&orgjson::KeyOrder::Leaf);
        if parse_local_time(kotlin_trim(&org_opt_string(row, row_order, "start"))).is_none()
            || parse_local_time(kotlin_trim(&org_opt_string(row, row_order, "end"))).is_none()
        {
            return Vec::new();
        }
    }
    let rows = parse_time_slot_rows(time_json);
    if rows.len() != array.len() {
        return Vec::new();
    }
    for row in &rows {
        let Some(start) = parse_local_time(kotlin_trim(&row.start)) else {
            return Vec::new();
        };
        let Some(end) = parse_local_time(kotlin_trim(&row.end)) else {
            return Vec::new();
        };
        if !(end > start) {
            return Vec::new();
        }
    }
    let mut candidates: Vec<MealBreak> = Vec::new();
    for i in 0..rows.len() - 1 {
        let left = &rows[i];
        let right = &rows[i + 1];
        if left.edge_class.is_some() || right.edge_class.is_some() || right.node != left.node + 1 {
            continue;
        }
        let Some(left_end) = parse_local_time(kotlin_trim(&left.end)) else {
            continue;
        };
        let Some(right_start) = parse_local_time(kotlin_trim(&right.start)) else {
            continue;
        };
        let gap_minutes = (seconds_of_day(right_start) - seconds_of_day(left_end)) / 60;
        if gap_minutes <= 45 || gap_minutes > 240 || !(right_start > left_end) {
            continue;
        }
        let midpoint = plus_minutes_wrapping(left_end, gap_minutes / 2);
        let t = |h, m| NaiveTime::from_hms_opt(h, m, 0).unwrap();
        let zone = if midpoint >= t(10, 30) && midpoint <= t(14, 30) {
            MealZone::Midday
        } else if midpoint >= t(16, 30) && midpoint <= t(20, 30) {
            MealZone::Evening
        } else {
            continue;
        };
        if courses
            .iter()
            .any(|c| course_crosses(c, left.node, right.node, left_end, right_start, time_json))
        {
            continue;
        }
        candidates.push(MealBreak {
            after_row_index: i,
            minutes: gap_minutes,
            zone,
        });
    }
    let mut out: Vec<MealBreak> = Vec::new();
    for zone in [MealZone::Midday, MealZone::Evening] {
        let in_zone: Vec<MealBreak> = candidates
            .iter()
            .copied()
            .filter(|b| b.zone == zone)
            .collect();
        if in_zone.len() == 1 {
            out.push(in_zone[0]);
        }
    }
    out.sort_by_key(|b| b.after_row_index);
    out
}

/// detectDisplayRowIndexes(:19-29): 检测行(数组序) → 渲染行(按 nodeEnd 稳定身份, indexOfLast)。
pub fn detect_display_row_indexes(
    time_json: &str,
    courses: &[Course],
    displayed_node_ends: &[i32],
) -> HashSet<usize> {
    let configured_rows = parse_time_slot_rows(time_json);
    detect_meal_breaks(time_json, courses)
        .into_iter()
        .filter_map(|detected| {
            let left_node = configured_rows.get(detected.after_row_index)?.node;
            displayed_node_ends.iter().rposition(|n| *n == left_node)
        })
        .collect()
}

// ---- GridSeparatorGeometry.kt ----

/// Span(:5)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub start: f32,
    pub end: f32,
}

/// verticalSegments(:8-23): 排除带后的剩余竖线段; 非有限/倒序输入 → 空。
pub fn vertical_segments(start: f32, end: f32, excluded: &[Span]) -> Vec<Span> {
    if !start.is_finite() || !end.is_finite() || end <= start {
        return Vec::new();
    }
    let mut sorted: Vec<Span> = excluded.to_vec();
    // Kotlin sortedBy 稳定排序, NaN 比较按 totalOrder — f32 total_cmp 等价。
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut result: Vec<Span> = Vec::new();
    let mut cursor = start;
    for span in sorted {
        if !span.start.is_finite() || !span.end.is_finite() {
            continue;
        }
        let gap_start = clamp_f(span.start, start, end);
        let gap_end = clamp_f(span.end, start, end);
        if gap_end <= gap_start || gap_end <= cursor {
            continue;
        }
        if gap_start > cursor {
            result.push(Span {
                start: cursor,
                end: gap_start,
            });
        }
        cursor = cursor.max(gap_end);
    }
    if cursor < end {
        result.push(Span { start: cursor, end });
    }
    result
}

// ---- CourseTableView.kt 前缀和几何(:464-507) ----

/// naturalWeightPrefixSum + mealBreakPrefixCount(:464-477) 的 O(1) 几何表。
#[derive(Debug, Clone)]
pub struct GridGeometry {
    natural_weights: Vec<f32>,
    natural_weight_prefix_sum: Vec<f32>,
    meal_break_prefix_count: Vec<usize>,
    meal_break_after_rows: HashSet<usize>,
}

impl GridGeometry {
    pub fn new(natural_weights: &[f32], meal_break_after_rows: &HashSet<usize>) -> Self {
        let mut prefix = Vec::with_capacity(natural_weights.len() + 1);
        prefix.push(0.0f32);
        let mut sum = 0.0f32;
        for w in natural_weights {
            sum += w;
            prefix.push(sum);
        }
        let mut counts = Vec::with_capacity(natural_weights.len() + 1);
        counts.push(0usize);
        let mut count = 0usize;
        for i in 0..natural_weights.len() {
            if meal_break_after_rows.contains(&i) {
                count += 1;
            }
            counts.push(count);
        }
        Self {
            natural_weights: natural_weights.to_vec(),
            natural_weight_prefix_sum: prefix,
            meal_break_prefix_count: counts,
            meal_break_after_rows: meal_break_after_rows.clone(),
        }
    }

    fn full_of(&self, r: f32) -> usize {
        // Kotlin r.toInt().coerceAtMost(size); 负坐标由调用方钳(卡侧 coerceAtLeast(0))。
        ((r as i32).max(0) as usize).min(self.natural_weights.len())
    }

    /// naturalSpan(:494-502): 无折权累计跨度(权重域)。
    pub fn natural_span(&self, r: f32) -> f32 {
        let full = self.full_of(r);
        let mut acc = self.natural_weight_prefix_sum[full];
        if full < self.natural_weights.len() && r > full as f32 {
            acc += self.natural_weights[full] * (r - full as f32);
        }
        acc
    }

    /// mealBreakPrefixCount[full](:489)。
    pub fn crossed_breaks(&self, r: f32) -> usize {
        self.meal_break_prefix_count[self.full_of(r)]
    }

    /// yOfRows(:482-491): rowH×acc + 带厚×跨带数(boundary 口径)。
    pub fn y_of_rows(&self, r: f32, row_h: f32, meal_gap_extra: f32) -> f32 {
        row_h * self.natural_span(r) + meal_gap_extra * self.crossed_breaks(r) as f32
    }

    /// gapAfterRow(:507): gapH + 带厚(仅带锚行)。
    pub fn gap_after_row(&self, i: usize, gap_h: f32, meal_gap_extra: f32) -> f32 {
        gap_h
            + if self.meal_break_after_rows.contains(&i) {
                meal_gap_extra
            } else {
                0.0
            }
    }
}

// ---- CourseTableView.kt 缩放联动常量(:321-396/623/1739/1835-1838) ----

/// headH = d(52f)(:328)。
pub fn head_height_dp(scale: f32) -> f32 {
    52.0 * scale
}

/// gapH = d(4f)(:375)。
pub fn row_gap_scaled_dp(scale: f32) -> f32 {
    4.0 * scale
}

/// gapW = d(5f)(:376)。
pub fn col_gap_scaled_dp(scale: f32) -> f32 {
    5.0 * scale
}

/// timeW 下限 d(46f)(:362/:372)。
pub fn min_time_width_dp(scale: f32) -> f32 {
    46.0 * scale
}

/// mealGapExtra(:380): 开 = d(24f)×fontScale(乘法顺序保持), 关 = 0。
pub fn meal_gap_extra_dp(long_break_spacing: bool, scale: f32, font_scale: f32) -> f32 {
    if long_break_spacing {
        (24.0 * scale) * font_scale
    } else {
        0.0
    }
}

/// gridPadding(:396): d(8f).roundToPx().toDp() — Compose roundToInt = floor(x+0.5)。
pub fn grid_padding_dp(scale: f32, density: f32) -> f32 {
    let px = (8.0 * scale) * density;
    let rounded = (px + 0.5).floor();
    rounded / density
}

/// availableGridHeight(:415-419): 扣表头/行隙/导航垫/带总厚, 钳非负。
pub fn available_grid_height_dp(
    max_height: f32,
    head_h: f32,
    gap_h: f32,
    nav_extra: f32,
    meal_band_total: f32,
) -> f32 {
    (max_height - head_h - gap_h - nav_extra - meal_band_total).max(0.0)
}

/// colW(:623) = (maxWidth − timeW − gapW×(dayCount+1)) / dayCount。
pub fn column_width_dp(max_width: f32, time_w: f32, gap_w: f32, day_count: usize) -> f32 {
    (max_width - time_w - gap_w * (day_count as f32 + 1.0)) / day_count as f32
}

/// 课程卡圆角(:1739) = 12×scale×cornerRatio。
pub fn course_card_corner_dp(scale: f32, corner_ratio: f32) -> f32 {
    (12.0 * scale) * corner_ratio
}

/// 日头高度(:1835): 有日期 56×scale, 否则 52×scale。
pub fn day_head_height_dp(scale: f32, has_date: bool) -> f32 {
    (if has_date { 56.0 } else { 52.0 }) * scale
}

/// 日头圆角(:1836) = 10×scale×min(cornerRatio,1)。
pub fn day_head_corner_dp(scale: f32, corner_ratio: f32) -> f32 {
    (10.0 * scale) * corner_ratio.min(1.0)
}

/// 日头"有日期"判定(:1031 showDate && startDate.isNotBlank()): 两者都成立才算,
/// 决定日头统一高度取 56 还是 52(:1835)。纯逻辑单点, 供 pages.rs 消费。
pub fn grid_day_head_has_date(show_date: bool, start_date: &str) -> bool {
    show_date && !start_date.trim().is_empty()
}

/// 网格外框圆角(:395 gridBgShape = SleepyTheme.shapes.large, Theme.kt:344
/// large = RoundedCornerShape(16.dp)): 固定主题值, Kotlin 字面量没有 "* scale"
/// 项, 与日头/课卡圆角(都显式乘 scale×cornerRatio)不同源, 不随网格缩放或圆角比例
/// 偏好改变。
pub const GRID_BG_CORNER_DP: f32 = 16.0;

/// GridCourseNameLayoutTest 契约: 每行字数 = floor(width/charWidth), 下限 1。
pub fn chars_per_line(width_px: f32, character_width_px: f32) -> i32 {
    ((width_px / character_width_px) as i32).max(1)
}

// ---- TimeTableUtils.kt:241-248 占位行 ----

/// placeholderTextFits(:241-242)。
pub fn placeholder_text_fits(
    row_weight: f32,
    row_height_dp: f32,
    gap_dp: f32,
    required_text_height_dp: f32,
) -> bool {
    row_height_dp * row_weight - gap_dp >= required_text_height_dp
}

/// placeholderExpandedWeight(:247-248): (text+gap)/rowHeight, 上限 0.99 恒不满行。
pub fn placeholder_expanded_weight(
    row_height_dp: f32,
    gap_dp: f32,
    required_text_height_dp: f32,
) -> f32 {
    ((required_text_height_dp + gap_dp) / row_height_dp).min(0.99)
}

// ---- container-fold: org_opt_string 取值级判别(container-fold 批) ----
// detect_meal_breaks 对容器/null/空串下游同为整表拒绝, 消费点无判别;
// 取值级判别锁在本单点(私有函数直接可测), 突变验证见 task-container-fold-report。
#[cfg(test)]
mod container_fold_tests {
    use super::org_opt_string;
    use sleepy_core::wakeup::compat::orgjson;

    #[test]
    fn android_grid_opt_string_container_returns_compact_json_insertion_order() {
        let (value, order) =
            orgjson::strict_value_ordered(r#"{"start":{"z":1,"a":2},"end":[1,2]}"#).unwrap();
        let row = value.as_object().unwrap();
        assert_eq!(
            r#"{"z":1,"a":2}"#,
            org_opt_string(row, &order, "start"),
            "对象 → toString 紧凑文本, 插入序 z 前 a 后; 突变回空串/合法钟面即红"
        );
        assert_eq!(
            "[1,2]",
            org_opt_string(row, &order, "end"),
            "数组 → toString 紧凑文本"
        );
        assert_eq!("", org_opt_string(row, &order, "absent"), "缺键返回空串");
    }
}

#[cfg(test)]
mod grid_day_head_has_date_tests {
    use super::grid_day_head_has_date;

    #[test]
    fn requires_both_switch_on_and_anchor_date_present() {
        assert!(grid_day_head_has_date(true, "2026-09-01"));
        assert!(
            !grid_day_head_has_date(false, "2026-09-01"),
            "开关关闭即退回旧行为"
        );
        assert!(!grid_day_head_has_date(true, ""), "锚日空串视为无效");
        assert!(!grid_day_head_has_date(true, "   "), "锚日全空白视为无效");
    }
}

#[cfg(test)]
mod grid_bg_corner_dp_tests {
    use super::GRID_BG_CORNER_DP;

    #[test]
    fn matches_theme_shapes_large_16dp_flat_value() {
        // Theme.kt:344 large = RoundedCornerShape(16.dp), 字面量没有 "* scale" 项;
        // 回归锁定这个固定值, 防止日后被误改成按 scale/cornerRatio 换算。
        assert_eq!(16.0_f32, GRID_BG_CORNER_DP);
    }
}
