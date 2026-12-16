//! 金像移植偏差修复 W 路(小组件悬浮窗)契约。
//! 依据: task-golden-fix-brief.md 第四节裁决 5 到 8, task-golden-triage-widget-report.md。
//! 安卓基线 v1.1.0(b356e2349)只读参考, 行号见各测试注释。
//! 纯 CPU: 无头 egui Context 跑一帧, 只断言图元的先后顺序与矩形几何, 不锁像素快照。

use sleepy_app::render::widgets_paint::week_grid_max_node;
use sleepy_app::widgets::models::{DayData, WeekData};
use sleepy_core::model::Course;
use sleepy_core::time_table::{time_slots_for, DEFAULT_TIME_JSON};

fn d(s: &str) -> chrono::NaiveDate {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn course(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        course_name: format!("课程{id}"),
        ..Course::default()
    }
}

/// 2026-12-07 是周一。周一 1-2 节、周三 3-4 节, 课程最大结束节为 4。
fn grid_week(courses_by_day: &[(i32, Vec<Course>)]) -> WeekData {
    let tj = DEFAULT_TIME_JSON.to_string();
    let monday = d("2026-12-07");
    let days = (1..=7)
        .map(|dow: i32| {
            let courses = courses_by_day
                .iter()
                .find(|(day, _)| *day == dow)
                .map(|(_, list)| list.clone())
                .unwrap_or_default();
            DayData::new(
                monday + chrono::Duration::days(i64::from(dow - 1)),
                dow,
                courses,
                tj.clone(),
            )
        })
        .collect();
    let mut week = WeekData::new(days, true);
    // 与宿主 main.rs:6591、夹具 targets.rs:924 一致: 紧凑窗口取本周七天。
    week.compact_window = week.days.clone();
    week
}

fn standard_week() -> WeekData {
    grid_week(&[(1, vec![course(1, 1, 1, 2)]), (3, vec![course(2, 3, 3, 2)])])
}

/// 5a 不变量: 节次总数永远等于课程最大结束节, 无课时取作息表节次数, 至少为 1;
/// 随课程数据变化, 不随写死常量变化。安卓 :250-254。
#[test]
fn week_grid_max_node_follows_course_max_end_node() {
    assert_eq!(week_grid_max_node(&standard_week()), 4);
    let late = grid_week(&[(2, vec![course(1, 2, 5, 3)]), (4, vec![course(2, 4, 1, 1)])]);
    assert_eq!(week_grid_max_node(&late), 7, "5 节起 3 节, 最大结束节 7");
    let empty = grid_week(&[]);
    let slots = time_slots_for(DEFAULT_TIME_JSON).len() as i32;
    assert_eq!(
        week_grid_max_node(&empty),
        slots.max(1),
        "无课取作息表节次数"
    );
    assert!(week_grid_max_node(&WeekData::new(Vec::new(), true)) >= 1);
}
