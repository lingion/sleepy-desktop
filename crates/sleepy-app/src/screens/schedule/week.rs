//! 周视图纯决策层 — CourseTableView.kt DetailPanel(:2160-2246) 两栏分配/隐藏无课日/
//! 面板几何 + AppPrefs week_scale 钳制(:919-922) + CourseDisplayUtil.kt 展示名。
//! 冻结基线 b356e2349。
//!
//! 基线差异(报告记录): brief 写「week_hide_empty_days 仅两栏生效」,
//! 冻结实码 :2167-2169 在 sortedDays 上先行过滤, 单栏同样生效 — 按实码实现。

use std::collections::{HashMap, HashSet};

use sleepy_core::model::Course;
use sleepy_core::wakeup::compat::grammar::kotlin_trim;

/// week_display_days(:2167-2169): visibleDays.sorted() 后按需过滤无课日。
/// 过滤发生在分栏判定之前, 单栏/两栏同规(基线实码语义)。
pub fn week_display_days(
    visible_days: &HashSet<i32>,
    by_day: &HashMap<i32, Vec<Course>>,
    hide_empty_days: bool,
) -> Vec<i32> {
    let mut sorted: Vec<i32> = visible_days.iter().copied().collect();
    sorted.sort();
    if hide_empty_days {
        sorted.retain(|d| by_day.get(d).map(|v| !v.is_empty()).unwrap_or(false));
    }
    sorted
}

/// split_week_columns(:2176-2188): twoColumn 且剩余天数 >=2 才分栏, 否则 None(单栏)。
/// days = 按天对半(splitIdx=(n+1)/2, 奇数天多的一天落左栏);
/// balance = 贪心逐天放进累计权重更矮的栏(l<=r 进左), 权重 = max(课程数, 1)。
/// 未知 mode 回落 days(:2177 if twoColumnMode=="balance" else 对半)。
pub fn split_week_columns(
    sorted_days: &[i32],
    by_day: &HashMap<i32, Vec<Course>>,
    two_column: bool,
    two_column_mode: &str,
) -> Option<(Vec<i32>, Vec<i32>)> {
    if !two_column || sorted_days.len() < 2 {
        return None;
    }
    if two_column_mode == "balance" {
        let mut l = 0usize;
        let mut r = 0usize;
        let mut left = Vec::new();
        let mut right = Vec::new();
        for &day in sorted_days {
            let w = by_day.get(&day).map(|v| v.len()).unwrap_or(0).max(1);
            if l <= r {
                left.push(day);
                l += w;
            } else {
                right.push(day);
                r += w;
            }
        }
        Some((left, right))
    } else {
        let split_idx = sorted_days.len().div_ceil(2);
        Some((
            sorted_days[..split_idx].to_vec(),
            sorted_days[split_idx..].to_vec(),
        ))
    }
}

/// getWeekScale(AppPrefs.kt:919): clamp 0.7..1.3, 与网格 grid_scale 互相独立。
pub fn clamp_week_scale(v: f32) -> f32 {
    v.clamp(0.7, 1.3)
}

/// setWeekTwoColumnMode(AppPrefs.kt:1016): 非 "balance" 一律归一为 "days"。
pub fn normalize_two_column_mode(v: &str) -> &'static str {
    if v == "balance" {
        "balance"
    } else {
        "days"
    }
}

/// 单栏面板圆角(:2224): 16 × scale × cornerRatio。
pub fn week_panel_corner_dp(scale: f32, corner_ratio: f32) -> f32 {
    16.0 * scale * corner_ratio
}

/// 面板内边距(:2226): 12 × scale。
pub fn week_panel_padding_dp(scale: f32) -> f32 {
    12.0 * scale
}

/// 两栏模式栏内边距(DayColumn :2276): 10 × scale。
/// 基线两栏的每个 DayColumn 各自 .padding(sd(10f)), 与单栏面板 :2225 的
/// sd(12f) 是两个独立值(P2-1: 新消费面把两栏也喂 12 即差 2dp×scale);
/// 外层两栏 Row(:2193) 才是 12 + 栏间距 10。消费线(pages.rs)归波B 接本单点。
pub fn week_column_padding_dp(scale: f32) -> f32 {
    10.0 * scale
}

/// 天卡片纵向间距(:2227): 10 × scale。
pub fn week_panel_gap_dp(scale: f32) -> f32 {
    10.0 * scale
}

/// weekLaneFontScale(CourseTableView.kt:2425-2437): lane 实宽 >=150dp 保 1.0,
/// 以下按 laneW/150 线性压缩, 0.6 封底(WEEK_LANE_SCALE_BASE/FLOOR)。
pub fn week_lane_font_scale(lane_w_dp: f32) -> f32 {
    if lane_w_dp >= 150.0 {
        1.0
    } else {
        (lane_w_dp / 150.0).max(0.6)
    }
}

/// weekLaneHideSideLabel(:2440): lane 实宽 <110dp 隐藏侧栏节次/时间标签。
pub fn week_lane_hide_side_label(lane_w_dp: f32) -> bool {
    lane_w_dp < 110.0
}

/// 单栏天卡片课程排序(:2237): sortedBy { startNode }(Kotlin 稳定排序)。
pub fn day_courses_sorted(courses: &[Course]) -> Vec<Course> {
    let mut out = courses.to_vec();
    out.sort_by_key(|c| c.start_node);
    out
}

/// CourseDisplayUtil.displayName(:18-22): 场景开关开 → trim 别名, 空回退原名; 关 → 原名。
/// 别名只是展示名, 不参与身份场景(匹配/导出/通知/详情直接读 course_name)。
/// trim = Kotlin String.trim(:20), 消费 core kotlin_trim 单点(修复轮1 F2):
/// U+2007/U+001C..001F Kotlin 剥而 Rust str::trim 不剥; U+0085 反之。
pub fn display_name(course: &Course, use_alias: bool) -> String {
    if !use_alias {
        return course.course_name.clone();
    }
    let trimmed = kotlin_trim(&course.alias);
    if trimmed.is_empty() {
        course.course_name.clone()
    } else {
        trimmed.to_string()
    }
}
