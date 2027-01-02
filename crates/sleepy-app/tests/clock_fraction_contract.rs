//! G1 钟面小数秒(修复批 B2 单元 1): java.time.LocalTime.parse 单点在各 app 消费点的接线锁。
//! 基线 TimeTableUtils.kt 与 ConflictLayoutEngine.kt 一律走 LocalTime.parse, "08:00:00.5" 合法。
//!
//! 可达性说明(实测红绿):
//! - geometry wide_periods 直接解析 timeJson 原始串, 小数秒可达, 是真实红绿点;
//! - conflict/lanes/fixed_window 的钟面输入先经 effectiveCourseTime 归一: 自带时间的课走
//!   parseFlexibleLocalTime(TimeTableUtils.kt:1030-1040), 秒段 toIntOrNull 失败归 0(基线 `?: 0` 怪癖),
//!   小数秒在到达钟面前已被截掉; 标准课走 formatTime 恒 HH:mm。这三处是单点收敛(语义对齐),
//!   行为由基线怪 quirks 锁住: "08:00:00.5" 与坏尾 "08:00:00.5x" 都归 08:00:00, 原样保留。

use sleepy_core::model::Course;
use sleepy_core::time_table::DEFAULT_TIME_JSON;

fn own(id: i64, start_node: i32, step: i32, start: &str, end: &str) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: format!("课{id}"),
        day: 1,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        color: "blue".into(),
        own_time: true,
        start_time: start.into(),
        end_time: end.into(),
        ..Course::default()
    }
}

#[test]
fn schedule_conflict_time_domain_merges_fractional_clock_courses() {
    // 两门自带时间的课时间域重叠(10:00:00.5-11:00:00.5 与 10:30-11:30): 小数秒课经
    // effectiveCourseTime 归一后仍可解析, 双可解析 → 时间域并成一区(1 行), 不落入混域不并簇。
    let a = own(1, 1, 1, "10:00:00.5", "11:00:00.5");
    let b = own(2, 1, 1, "10:30", "11:30");
    let rows =
        sleepy_app::screens::schedule::conflict::week_lane_rows(&[a, b], Some(DEFAULT_TIME_JSON));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].courses.len(), 2);
}

#[test]
fn widget_lanes_time_domain_merges_fractional_clock_courses() {
    let a = own(1, 1, 1, "10:00:00.5", "11:00:00.5");
    let b = own(2, 1, 1, "10:30", "11:30");
    let rows = sleepy_app::widgets::lanes::week_lane_rows(&[a, b], Some(DEFAULT_TIME_JSON));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].courses.len(), 2);
}

#[test]
fn fixed_window_course_minutes_truncate_fractional_seconds_per_baseline_quirk() {
    use sleepy_app::widgets::fixed_window::course_start_end_min;
    // 基线 parseFlexibleLocalTime 秒段解析失败归 0: 小数秒与坏尾一律截成整秒, 原样保留。
    let fractional = own(1, 1, 2, "08:00:00.5", "09:40:00.5");
    assert_eq!(
        course_start_end_min(&fractional, Some(DEFAULT_TIME_JSON)),
        Some((480, 580))
    );
    let bad_tail = own(2, 1, 2, "08:00:00.5x", "09:40");
    assert_eq!(
        course_start_end_min(&bad_tail, Some(DEFAULT_TIME_JSON)),
        Some((480, 580))
    );
    // 标准课(非自带时间)走节点时间表, 与钟面无关。
    let standard = Course {
        own_time: false,
        ..own(3, 1, 1, "", "")
    };
    assert_eq!(
        course_start_end_min(&standard, Some(DEFAULT_TIME_JSON)),
        Some((480, 525))
    );
}

#[test]
fn widget_geometry_wide_periods_accept_fractional_seconds_clocks() {
    // 基线 WeekGridWideRenderer.periods: LocalTime.parse(row.optString(key).trim()).toSecondOfDay()/60,
    // 小数秒合法且不参与分钟取整。
    use sleepy_app::widgets::geometry::wide_periods;
    let json = r#"[{"node":1,"start":"08:00:00.5","end":"09:40:00.25"}]"#;
    let periods = wide_periods(json);
    assert_eq!(periods.len(), 1);
    assert_eq!(periods[0].start_minute, Some(480));
    assert_eq!(periods[0].end_minute, Some(580));
    // 坏尾整体拒绝: 该字段为 None(行保留, 基线 runCatching.getOrNull)。
    let bad = r#"[{"node":1,"start":"08:00:00.5x","end":"09:40"}]"#;
    let periods = wide_periods(bad);
    assert_eq!(periods.len(), 1);
    assert_eq!(periods[0].start_minute, None);
    assert_eq!(periods[0].end_minute, Some(580));
}
