//! 上课免打扰边界纯函数 (基线 b356e2349, widget/notification/ClassDndScheduler.kt)。
//! 对位差异: 安卓切换系统勿扰 (INTERRUPTION_FILTER, 需通知策略权限);
//! 桌面不接平台 DND API, 边界纯函数产出「上课时段」, 宿主据此抑制自身通知。

use super::reminder::{courses_on, format_hm, parse_clock, Clock, CoursesSource};
use chrono::{Duration, NaiveDate, NaiveDateTime};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::time_table::parse_nodes;

// ==================== 上课免打扰 (ClassDndScheduler.kt) ====================
// 对位差异: 安卓切换系统勿扰 (INTERRUPTION_FILTER, 需通知策略权限);
// 桌面不接平台 DND API, 边界纯函数产出「上课时段」, 宿主据此抑制自身通知。

/// ClassDndScheduler.WINDOW_DAYS (:48)。
pub const DND_WINDOW_DAYS: usize = 7;
/// ClassDndScheduler.RC_START/RC_END (:46-47)。
pub const DND_RC_START: i32 = 7701;
pub const DND_RC_END: i32 = 7702;

/// 下一次课程区间边界 (:43); None = 窗口内无未来边界。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DndBoundaries {
    pub next_start: Option<NaiveDateTime>,
    pub next_end: Option<NaiveDateTime>,
}

/// isCurrentlyInClass (:72-75): 区间 [start, end) 半开。
pub fn is_currently_in_class(
    intervals: &[(NaiveDateTime, NaiveDateTime)],
    now: NaiveDateTime,
) -> bool {
    intervals.iter().any(|(s, e)| now >= *s && now < *e)
}

/// nextBoundaries (:78-84): 只取严格未来的最早开始/最早结束。
pub fn next_boundaries(
    intervals: &[(NaiveDateTime, NaiveDateTime)],
    now: NaiveDateTime,
) -> DndBoundaries {
    DndBoundaries {
        next_start: intervals.iter().map(|iv| iv.0).filter(|s| *s > now).min(),
        next_end: intervals.iter().map(|iv| iv.1).filter(|e| *e > now).min(),
    }
}

/// courseInterval (:87-110): 单门课 → (start, end); 破损/找不到节点/end<=start → None。
pub fn course_interval(
    date: NaiveDate,
    course: &Course,
    nodes: &[sleepy_core::time_table::NodeTime],
) -> Option<(NaiveDateTime, NaiveDateTime)> {
    let start_str =
        if course.own_time && !crate::theme::course_color::kotlin_is_blank(&course.start_time) {
            course.start_time.clone()
        } else {
            nodes
                .iter()
                .find(|n| n.node == course.start_node)
                .map(|n| format_hm(n.start))?
        };
    let end_node = course.start_node + course.step - 1;
    let end_str =
        if course.own_time && !crate::theme::course_color::kotlin_is_blank(&course.end_time) {
            course.end_time.clone()
        } else {
            nodes
                .iter()
                .find(|n| n.node == end_node)
                .map(|n| format_hm(n.end))?
        };
    let start = parse_clock(&start_str)?;
    let end = parse_clock(&end_str)?;
    let start = date.and_time(start);
    let end = date.and_time(end);
    if end <= start {
        return None; // 跨天课罕见, 保守跳过 (:108)。
    }
    Some((start, end))
}

/// buildIntervals (:162-182): 未来 7 天 (含今天), 节假日策略豁免的天跳过,
/// 每天节次按 date 水合; 与课前提醒同一日期语义。
pub fn build_dnd_intervals<C: Clock, S: CoursesSource>(
    clock: &C,
    source: &S,
    table: &TimeTable,
) -> Vec<(NaiveDateTime, NaiveDateTime)> {
    let today = clock.today();
    let mut result = Vec::new();
    for offset in 0..DND_WINDOW_DAYS {
        let date = today + Duration::days(offset as i64);
        if !source.allows_reminder(table.id, date) {
            continue;
        }
        let nodes = parse_nodes(&source.effective_time_json(table, date));
        result.extend(
            courses_on(source, table, date)
                .iter()
                .filter_map(|c| course_interval(date, c, &nodes)),
        );
    }
    result
}
