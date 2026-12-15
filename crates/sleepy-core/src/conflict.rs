//! ConflictLayoutEngine.kt(b356e2349)纯函数层 + ConflictCard.kt 纯几何(Dp 以 f32 表达)。
//! 本切片: 双域聚簇 findClusters / primaryOrder / chainGroups / 簇键公式 /
//! pruneConflictDefaultTop / conflictCardRectFrac / conflictMarkRectFrac / clusterYOffset。
//! layoutCluster/weekLaneRows/gridDayLanes 等渲染编排归 UI 批次。

use crate::model::Course;
use crate::time_table::effective_course_time;

/// 同一天的冲突簇 — 簇内课程节点区间(或真实时间区间)两两经传递闭包相连。
#[derive(Debug, Clone, PartialEq)]
pub struct ConflictCluster {
    pub day: i32,
    pub courses: Vec<Course>,
}

/// 变体标记类型(ConflictLayoutEngine.kt:22)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictVariant {
    None,
    Stack,
    Fold,
    Rail,
}

/// ConflictRect(ConflictCard.kt:220), Dp 数值以 f32 表达。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConflictRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// 主课判定序(:407-411): step 降 > startNode 升 > id 升。
fn primary_cmp(a: &Course, b: &Course) -> std::cmp::Ordering {
    b.step
        .cmp(&a.step)
        .then(a.start_node.cmp(&b.start_node))
        .then(a.id.cmp(&b.id))
}

/// primaryOrder(:160-161)。
pub fn primary_order(courses: &[Course]) -> Vec<Course> {
    let mut out = courses.to_vec();
    out.sort_by(primary_cmp);
    out
}

/// 课的真实时间区间(秒, 自午夜起, :145-155) — ownTime 课用自身起止,
/// 常规课用节次起止(effectiveCourseTime 同一契约); 不可解析/非正区间 → None。
fn real_interval_of(c: &Course, time_json: &str) -> Option<(i64, i64)> {
    let (s, e) = effective_course_time(
        c.is_irregular_time() || c.own_time,
        &c.start_time,
        &c.end_time,
        c.start_node,
        c.step,
        time_json,
    )?;
    let st = parse_clock(&s)?;
    let et = parse_clock(&e)?;
    if et <= st {
        return None;
    }
    Some((st as i64, et as i64))
}

/// LocalTime.parse 后 toSecondOfDay(仅接受 HH:mm[:ss])。
fn parse_clock(s: &str) -> Option<i32> {
    let t = chrono::NaiveTime::parse_from_str(s, "%H:%M:%S")
        .or_else(|_| chrono::NaiveTime::parse_from_str(s, "%H:%M"))
        .ok()?;
    use chrono::Timelike;
    Some((t.hour() * 3600 + t.minute() * 60 + t.second()) as i32)
}

/// mergeOverlapping(:417-432): 线性扫已按 startNode 排序的区间, 相邻相交合并(传递闭包)。
fn merge_overlapping(sorted: &[Course]) -> Vec<Vec<Course>> {
    if sorted.is_empty() {
        return Vec::new();
    }
    let mut clusters: Vec<Vec<Course>> = vec![vec![sorted[0].clone()]];
    let mut current_end = sorted[0].start_node + sorted[0].step - 1;
    for c in sorted.iter().skip(1) {
        if c.start_node <= current_end {
            clusters.last_mut().unwrap().push(c.clone());
            current_end = current_end.max(c.start_node + c.step - 1);
        } else {
            clusters.push(vec![c.clone()]);
            current_end = c.start_node + c.step - 1;
        }
    }
    clusters
}

/// mergeOverlappingByTime(:94-139): 真实时间区间聚簇。
/// 双双可解析 → 秒域 start < currentEnd; 双双不可解析 → 节点域 start <= currentEnd;
/// 混合域无公共可比域 → 不并簇(宁可漏报不可误报)。
fn merge_overlapping_by_time(sorted: &[Course], time_json: &str) -> Vec<Vec<Course>> {
    if sorted.is_empty() {
        return Vec::new();
    }
    let intervals: Vec<Option<(i64, i64)>> = sorted
        .iter()
        .map(|c| real_interval_of(c, time_json))
        .collect();
    let mut clusters: Vec<Vec<Course>> = vec![vec![sorted[0].clone()]];
    let mut current_end = intervals[0]
        .map(|iv| iv.1)
        .unwrap_or((sorted[0].start_node + sorted[0].step - 1) as i64);
    let mut current_end_is_time = intervals[0].is_some();
    for i in 1..sorted.len() {
        let c = &sorted[i];
        let iv = intervals[i];
        let (start, end, is_time) = match iv {
            Some((s, e)) => (s, e, true),
            None => (
                c.start_node as i64,
                (c.start_node + c.step - 1) as i64,
                false,
            ),
        };
        let overlaps = if current_end_is_time && iv.is_some() {
            start < current_end
        } else if !current_end_is_time && iv.is_none() {
            start <= current_end
        } else {
            false
        };
        if overlaps {
            clusters.last_mut().unwrap().push(c.clone());
            if end > current_end {
                current_end = end;
                current_end_is_time = is_time;
            }
        } else {
            clusters.push(vec![c.clone()]);
            current_end = end;
            current_end_is_time = is_time;
        }
    }
    clusters
}

/// findClusters(:71-87): 按 day 分组升序 → 簇内 startNode/step/id 升序线性扫 →
/// size>=2 的簇按主课判定序输出。timeJson None = 历史节点域行为。
pub fn find_clusters(courses: &[Course], time_json: Option<&str>) -> Vec<ConflictCluster> {
    let mut by_day: std::collections::BTreeMap<i32, Vec<Course>> =
        std::collections::BTreeMap::new();
    for c in courses {
        by_day.entry(c.day).or_default().push(c.clone());
    }
    let mut out = Vec::new();
    for (day, mut day_courses) in by_day {
        day_courses.sort_by(|a, b| {
            a.start_node
                .cmp(&b.start_node)
                .then(a.step.cmp(&b.step))
                .then(a.id.cmp(&b.id))
        });
        let merged = match time_json {
            Some(tj) => merge_overlapping_by_time(&day_courses, tj),
            None => merge_overlapping(&day_courses),
        };
        for mut group in merged {
            if group.len() >= 2 {
                group.sort_by(primary_cmp);
                out.push(ConflictCluster {
                    day,
                    courses: group,
                });
            }
        }
    }
    out
}

/// chainGroups(:378-405): 反复从剩余课提取最大互不重叠集合(按右端点贪心)。
pub fn chain_groups(courses: &[Course]) -> Vec<Vec<Course>> {
    let mut remaining: Vec<Course> = courses.to_vec();
    let mut layers = Vec::new();
    while !remaining.is_empty() {
        let mut sorted = remaining.clone();
        sorted.sort_by(|a, b| {
            a.start_node
                .cmp(&b.start_node)
                .then(a.step.cmp(&b.step))
                .then(a.id.cmp(&b.id))
        });
        let mut layer: Vec<Course> = Vec::new();
        let mut current_end = -1;
        for c in sorted {
            if c.start_node > current_end {
                current_end = c.start_node + c.step - 1;
                layer.push(c);
            }
        }
        let ids: std::collections::HashSet<i64> = layer.iter().map(|c| c.id).collect();
        remaining.retain(|c| !ids.contains(&c.id));
        layer.sort_by_key(|c| c.start_node);
        layers.push(layer);
    }
    layers
}

/// conflictClusterKey(:549-550): "day:startNode:step"(锚课三元组)。
pub fn conflict_cluster_key_of(anchor: &Course) -> String {
    format!("{}:{}:{}", anchor.day, anchor.start_node, anchor.step)
}

/// conflictClusterKey(cluster)(:634-635): 簇首课(主序最前)为锚。
pub fn conflict_cluster_key(cluster: &ConflictCluster) -> String {
    conflict_cluster_key_of(&cluster.courses[0])
}

/// pruneConflictDefaultTop(:651-663): repId 不在现存课 / 键不出现存簇键集 → 删。
/// timeJson 与网格聚簇同一时间域(2026-09-10 报障: 域分裂会静默误删偏好)。
pub fn prune_conflict_default_top(
    stored: &std::collections::HashMap<String, i64>,
    current_courses: &[Course],
    time_json: Option<&str>,
) -> std::collections::HashMap<String, i64> {
    if stored.is_empty() || current_courses.is_empty() {
        return std::collections::HashMap::new();
    }
    let live_ids: std::collections::HashSet<i64> = current_courses.iter().map(|c| c.id).collect();
    let live_keys: std::collections::HashSet<String> = find_clusters(current_courses, time_json)
        .iter()
        .map(conflict_cluster_key)
        .collect();
    stored
        .iter()
        .filter(|(key, rep)| live_keys.contains(*key) && live_ids.contains(rep))
        .map(|(k, v)| (k.clone(), *v))
        .collect()
}

/// clusterYOffset(ConflictCard.kt:240-245, issue#146):
/// 偏移 = spanDpOf(baseRowFrac, minStartRow) 或 rowH*(minStartRow - baseRowFrac), 恒向上或 0。
pub fn cluster_y_offset(
    row_h: f32,
    base_row_frac: f32,
    min_start_row: f32,
    span_dp_of: Option<&dyn Fn(f32, f32) -> f32>,
) -> f32 {
    match span_dp_of {
        Some(span) => span(base_row_frac, min_start_row),
        None => row_h * (min_start_row - base_row_frac),
    }
}

type SpanFn<'a> = Option<&'a dyn Fn(f32, f32) -> f32>;

/// conflictCardRectFrac(ConflictCard.kt:289-324): 一切锚定相对该课自身区间。
/// STACK 顶卡锚左上宽高各缩 inset; STACK 非顶卡锚右下(y + ownH - h);
/// RAIL 顶卡右缘收窄; 其余全宽。高度下限 rowH*0.3; contentSpanDpOf 优先决定高度。
#[allow(clippy::too_many_arguments)]
pub fn conflict_card_rect_frac(
    start_row_frac: f32,
    own_rows_frac: f32,
    is_top: bool,
    form: ConflictVariant,
    col_w: f32,
    row_h: f32,
    gap_h: f32,
    min_start_row: f32,
    top_inset: f32,
    span_dp_of: SpanFn<'_>,
    content_span_dp_of: SpanFn<'_>,
) -> ConflictRect {
    let height_span = content_span_dp_of.or(span_dp_of);
    let own_span_dp = match height_span {
        Some(f) => f(start_row_frac, start_row_frac + own_rows_frac),
        None => row_h * own_rows_frac,
    }
    .max(row_h * 0.3);
    let own_h = own_span_dp - gap_h;
    let y = match span_dp_of {
        Some(f) => f(min_start_row, start_row_frac),
        None => row_h * (start_row_frac - min_start_row),
    };
    if is_top && form == ConflictVariant::Stack {
        ConflictRect {
            x: 0.0,
            y,
            width: col_w - top_inset,
            height: own_h - top_inset,
        }
    } else if is_top && form == ConflictVariant::Rail {
        ConflictRect {
            x: 0.0,
            y,
            width: col_w - top_inset,
            height: own_h,
        }
    } else if !is_top && form == ConflictVariant::Stack {
        let h = own_h - top_inset;
        ConflictRect {
            x: top_inset,
            y: y + own_h - h,
            width: col_w - top_inset,
            height: h,
        }
    } else {
        ConflictRect {
            x: 0.0,
            y,
            width: col_w,
            height: own_h,
        }
    }
}

const MARK_SQUARE_DP: f32 = 16.0;
const MARK_HIT_PAD_DP: f32 = 20.0;

/// conflictMarkRectFrac(ConflictCard.kt:350-378): STACK/RAIL 命中区 = 自身区间右下
/// 36dp 见方(side 超列宽/课高时压回); FOLD/NONE → 零矩形。topInset 基线即未使用。
#[allow(clippy::too_many_arguments)]
pub fn conflict_mark_rect_frac(
    start_row_frac: f32,
    own_rows_frac: f32,
    form: ConflictVariant,
    col_w: f32,
    row_h: f32,
    gap_h: f32,
    min_start_row: f32,
    _cluster_h: f32,
    _top_inset: f32,
    span_dp_of: SpanFn<'_>,
    content_span_dp_of: SpanFn<'_>,
) -> ConflictRect {
    let height_span = content_span_dp_of.or(span_dp_of);
    let own_h = match height_span {
        Some(f) => f(start_row_frac, start_row_frac + own_rows_frac),
        None => row_h * own_rows_frac,
    }
    .max(row_h * 0.3)
        - gap_h;
    let y = match span_dp_of {
        Some(f) => f(min_start_row, start_row_frac),
        None => row_h * (start_row_frac - min_start_row),
    };
    match form {
        ConflictVariant::Stack | ConflictVariant::Rail => {
            let side = (MARK_SQUARE_DP + MARK_HIT_PAD_DP).min(col_w).min(own_h);
            ConflictRect {
                x: col_w - side,
                y: y + own_h - side,
                width: side,
                height: side,
            }
        }
        _ => ConflictRect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        },
    }
}
