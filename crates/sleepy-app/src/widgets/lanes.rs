//! ConflictLayoutEngine.kt(b356e2349)渲染编排段逐字直译: weekLaneRows / gridDayLanes。
//! core 冲突模块只交付聚簇/主序/链组, mergeOverlapping 与渲染编排按 core 头注归 UI 批次,
//! 本文件在本域内忠实复刻秒域聚簇(混合域不并簇)与区域划分。
//! 结构不变量: 区域是划分(每课恰属一个区域恰渲染一次); 行序 = 行首课 startNode 升序(稳定)。

use std::collections::HashMap;

use sleepy_core::conflict::chain_groups;
use sleepy_core::model::Course;
use sleepy_core::time_table::effective_course_time;

/// WeekLaneRow(ConflictLayoutEngine.kt:442-446)。
#[derive(Debug, Clone, PartialEq)]
pub struct WeekLaneRow {
    /// 行内全部课, 按 startNode 升序。
    pub courses: Vec<Course>,
    /// courseId → 栏位序号(仅冲突行非空)。
    pub lane_of: HashMap<i64, i32>,
    /// 冲突行 = 栏数; 无冲突行 = 1。
    pub lane_count: i32,
}

/// GridLaneRect(ConflictLayoutEngine.kt:506-510)。
#[derive(Debug, Clone, PartialEq)]
pub struct GridLaneRect {
    pub course: Course,
    /// 横向起点占列宽比例 0..1。
    pub lane_start_fraction: f32,
    /// 横向宽度占列宽比例 0..1。
    pub lane_width_fraction: f32,
}

/// 课的真实时间区间(秒, 自午夜起, realIntervalOf :145-155) —
/// 不可解析/非正区间 → None。与 core 冲突模块同一契约(该函数私有, 本域复刻)。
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

/// LocalTime.parse 后 toSecondOfDay — 单点走 core parse_local_time(G1: 含小数秒, 坏尾拒)。
fn parse_clock(s: &str) -> Option<i32> {
    let t = sleepy_core::time_table::parse_local_time(s)?;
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

/// startNode 升 > step 升 > id 升(weekLaneRows/gridDayLanes 同一排序三键)。
fn sort_key(c: &Course) -> (i32, i32, i64) {
    (c.start_node, c.step, c.id)
}

/// weekLaneRows(:460-494)。time_json None = 节点域; Some = ownTime 课先归一化节点,
/// 区域划分走秒域(混合域不成簇)。行序 = 行首课 startNode 升序(稳定排序, 平手保持分组先后)。
pub fn week_lane_rows(courses: &[Course], time_json: Option<&str>) -> Vec<WeekLaneRow> {
    if courses.is_empty() {
        return Vec::new();
    }
    let prepared: Vec<Course> = match time_json {
        None => courses.to_vec(),
        Some(tj) => courses.iter().map(|c| c.normalize_node(tj)).collect(),
    };
    // groupBy 保持天首次出现顺序(LinkedHashMap 语义)。
    let mut day_order: Vec<i32> = Vec::new();
    let mut by_day: HashMap<i32, Vec<Course>> = HashMap::new();
    for c in prepared {
        if !by_day.contains_key(&c.day) {
            day_order.push(c.day);
        }
        by_day.entry(c.day).or_default().push(c);
    }
    let mut rows: Vec<WeekLaneRow> = Vec::new();
    for day in day_order {
        let mut day_courses = by_day.remove(&day).unwrap();
        day_courses.sort_by_key(sort_key);
        let regions = match time_json {
            Some(tj) => merge_overlapping_by_time(&day_courses, tj),
            None => merge_overlapping(&day_courses),
        };
        for region in regions {
            if region.len() < 2 {
                for c in region {
                    rows.push(WeekLaneRow {
                        courses: vec![c],
                        lane_of: HashMap::new(),
                        lane_count: 1,
                    });
                }
                continue;
            }
            let lanes = chain_groups(&region);
            let mut lane_of = HashMap::with_capacity(region.len());
            for (lane_idx, lane) in lanes.iter().enumerate() {
                for c in lane {
                    lane_of.insert(c.id, lane_idx as i32);
                }
            }
            let mut sorted_region = region;
            sorted_region.sort_by_key(|c| c.start_node);
            rows.push(WeekLaneRow {
                courses: sorted_region,
                lane_of,
                lane_count: lanes.len() as i32,
            });
        }
    }
    rows.sort_by_key(|r| r.courses[0].start_node);
    rows
}

/// gridDayLanes(:517-540)。输入无须预排序; 输出按 startNode 升序。
/// laneGap 由渲染器自行扣除(本函数只给比例)。
pub fn grid_day_lanes(courses: &[Course], time_json: Option<&str>) -> Vec<GridLaneRect> {
    if courses.is_empty() {
        return Vec::new();
    }
    let prepared: Vec<Course> = match time_json {
        None => courses.to_vec(),
        Some(tj) => courses.iter().map(|c| c.normalize_node(tj)).collect(),
    };
    let mut sorted = prepared;
    sorted.sort_by_key(sort_key);
    let regions = match time_json {
        Some(tj) => merge_overlapping_by_time(&sorted, tj),
        None => merge_overlapping(&sorted),
    };
    let mut out: Vec<GridLaneRect> = Vec::new();
    for region in regions {
        if region.len() < 2 {
            for c in region {
                out.push(GridLaneRect {
                    course: c,
                    lane_start_fraction: 0.0,
                    lane_width_fraction: 1.0,
                });
            }
            continue;
        }
        let lanes = chain_groups(&region);
        let w = 1.0f32 / lanes.len() as f32;
        for (lane_idx, lane) in lanes.iter().enumerate() {
            for c in lane {
                out.push(GridLaneRect {
                    course: c.clone(),
                    lane_start_fraction: lane_idx as f32 * w,
                    lane_width_fraction: w,
                });
            }
        }
    }
    out.sort_by_key(|r| r.course.start_node);
    out
}
