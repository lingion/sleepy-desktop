//! FixedWindowCore.kt(b356e2349)逐字直译: 默认不滚动 = 固定窗口。
//! 在 availH 预算内选一段连续渲染行(行原子), 窗外课程以「+N」提示。
//! 锚点: TIME_WINDOW 进行中行优先, 无进行中取最近将来行; 全部结束且分钟全可解析 →
//! ALL_DONE 公共闸(fits/溢出之上统一判); HEAD 自首行贪心。
//! 页脚 best-effort: 先无页脚贪心, 有隐藏才预留页脚重算, 预留后 0 行 → 丢页脚保 1 行;
//! footerH=0 → 填满档(底部条高已在 availH 外恒扣, 不再二次预留)。

use sleepy_core::model::Course;
use sleepy_core::time_table::effective_course_time;

use crate::widgets::lanes::WeekLaneRow;

/// FOOTER_H_DP(FixedWindowCore.kt:27): 「+N 节待上 · 截至 HH:mm」单行高。
pub const FOOTER_H_DP: f32 = 20.0;

/// Mode(FixedWindowCore.kt:29)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    TimeWindow,
    Head,
}

/// Status(FixedWindowCore.kt:31)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    None,
    AllDone,
}

/// WindowEntry(FixedWindowCore.kt:34-39): 行体 + 高(dp) + 真实分钟(不可解析 = None)。
#[derive(Debug, Clone, PartialEq)]
pub struct WindowEntry {
    pub row: WeekLaneRow,
    pub height_dp: f32,
    pub start_min: Option<i32>,
    pub end_min: Option<i32>,
}

/// WindowResult(FixedWindowCore.kt:41-47)。
#[derive(Debug, Clone, PartialEq)]
pub struct WindowResult {
    pub visible: Vec<WindowEntry>,
    pub footer: bool,
    /// 窗尾之后被隐藏的课程数(行前已下课不计)。
    pub hidden_ahead_courses: i32,
    pub status: Status,
}

/// courseStartEndMin(:50-60): effectiveCourseTime 同一契约; 无法解析 → None;
/// e <= s → None; toSecondOfDay()/60(秒段截断)。
pub fn course_start_end_min(c: &Course, time_json: Option<&str>) -> Option<(i32, i32)> {
    let (s, e) = effective_course_time(
        c.is_irregular_time() || c.own_time,
        &c.start_time,
        &c.end_time,
        c.start_node,
        c.step,
        time_json.unwrap_or(""),
    )?;
    let s = parse_local_time(&s)?;
    let e = parse_local_time(&e)?;
    if e <= s {
        return None;
    }
    Some((s / 60, e / 60))
}

/// LocalTime.parse → toSecondOfDay — 单点走 core parse_local_time(G1: 含小数秒, 坏尾拒)。
fn parse_local_time(s: &str) -> Option<i32> {
    let t = sleepy_core::time_table::parse_local_time(s)?;
    use chrono::Timelike;
    Some((t.hour() * 3600 + t.minute() * 60 + t.second()) as i32)
}

/// entriesOf(:63-75): 行时间 = 行内课程 min(start)/max(end); 全不可解析 → None。
pub fn entries_of(
    rows: &[WeekLaneRow],
    time_json: Option<&str>,
    height_of: impl Fn(&WeekLaneRow) -> f32,
) -> Vec<WindowEntry> {
    rows.iter()
        .map(|row| {
            let times: Vec<(i32, i32)> = row
                .courses
                .iter()
                .filter_map(|c| course_start_end_min(c, time_json))
                .collect();
            WindowEntry {
                height_dp: height_of(row),
                start_min: times.iter().map(|t| t.0).min(),
                end_min: times.iter().map(|t| t.1).max(),
                row: row.clone(),
            }
        })
        .collect()
}

/// window(:85-125)。不变量:
/// 1 空行 → 空结果; 2 ALL_DONE 公共闸在 fits 之上; 3 锚行必在可视段(超高保留底裁);
/// 4 贪心按行序连续段行原子; 5 页脚 best-effort 0 行回退; footerH<=0 → 填满档。
pub fn window(
    entries: &[WindowEntry],
    avail_h: f32,
    mode: Mode,
    now_min: Option<i32>,
    gap_dp: f32,
    footer_h: f32,
) -> WindowResult {
    if entries.is_empty() {
        return WindowResult {
            visible: Vec::new(),
            footer: false,
            hidden_ahead_courses: 0,
            status: Status::None,
        };
    }

    let anchor_idx = if mode == Mode::TimeWindow {
        if let Some(now) = now_min {
            if entries.iter().all(|e| e.end_min.is_some())
                && entries.iter().map(|e| e.end_min.unwrap()).max().unwrap() < now
            {
                return WindowResult {
                    visible: Vec::new(),
                    footer: false,
                    hidden_ahead_courses: 0,
                    status: Status::AllDone,
                };
            }
            let in_progress = entries.iter().position(
                |e| matches!((e.start_min, e.end_min), (Some(s), Some(en)) if s <= now && now < en),
            );
            match in_progress {
                Some(idx) => idx,
                None => entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.start_min.is_some_and(|s| s > now))
                    .min_by_key(|(_, e)| e.start_min.unwrap())
                    .map(|(idx, _)| idx)
                    .unwrap_or(0),
            }
        } else {
            0
        }
    } else {
        0
    };

    let tail = &entries[anchor_idx..];
    let full = greedy(tail, avail_h, gap_dp, true);
    if full.len() == tail.len() {
        return WindowResult {
            visible: full,
            footer: false,
            hidden_ahead_courses: 0,
            status: Status::None,
        };
    }

    // footerH=0 → 填满档: 底部条高已在 availH 外恒扣, 装得下几行画几行, 隐藏课只点亮胶囊。
    if footer_h <= 0.0 {
        let hidden = hidden_courses(entries, anchor_idx + full.len());
        return WindowResult {
            visible: full,
            footer: true,
            hidden_ahead_courses: hidden,
            status: Status::None,
        };
    }

    let with_footer = greedy(tail, avail_h - footer_h, gap_dp, false);
    if with_footer.is_empty() {
        let hidden = hidden_courses(entries, anchor_idx + full.len());
        WindowResult {
            visible: full,
            footer: false,
            hidden_ahead_courses: hidden,
            status: Status::None,
        }
    } else {
        let hidden = hidden_courses(entries, anchor_idx + with_footer.len());
        WindowResult {
            visible: with_footer,
            footer: true,
            hidden_ahead_courses: hidden,
            status: Status::None,
        }
    }
}

/// hiddenCourses(:127-128): 自截断下标起的课程总数。
fn hidden_courses(entries: &[WindowEntry], from_index: usize) -> i32 {
    entries
        .iter()
        .skip(from_index)
        .map(|e| e.row.courses.len() as i32)
        .sum()
}

/// greedy(:131-148): 连续段贪心; force_first=true 首行无条件保留(锚行超高底裁)。
/// 预算容差 +0.01f; 首行溢出(force_first=false)直接空; 中途首次溢出即断。
fn greedy(tail: &[WindowEntry], budget: f32, gap_dp: f32, force_first: bool) -> Vec<WindowEntry> {
    if tail.is_empty() {
        return Vec::new();
    }
    if !force_first && tail[0].height_dp > budget + 0.01 {
        return Vec::new();
    }
    let mut out: Vec<WindowEntry> = Vec::with_capacity(tail.len());
    let mut used = 0.0f32;
    for e in tail {
        let add = if out.is_empty() {
            e.height_dp
        } else {
            gap_dp + e.height_dp
        };
        if out.is_empty() || used + add <= budget + 0.01 {
            out.push(e.clone());
            used += add;
        } else {
            break;
        }
    }
    out
}
