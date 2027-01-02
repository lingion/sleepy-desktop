//! ConflictLayoutEngine.kt(b356e2349)渲染编排段: weekLaneRows / gridDayLanes 逐字直译。
//! 基线测试 ConflictLayoutEngineTest.kt v7.10.6 / v7.10.8 用例逐条, 另含
//! TodayOverflowGeometryTest.kt issue #37 节点域对照(时间域零交集不得并成假冲突行)。
//! 结构不变量: 区域是划分(每课恰属一个区域恰渲染一次); 行序锁行首节点升序。

use sleepy_app::widgets::lanes::{grid_day_lanes, week_lane_rows, WeekLaneRow};
use sleepy_core::model::Course;

fn course(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: format!("课{id}"),
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        color: "blue".into(),
        ..Course::default()
    }
}

fn own_course(id: i64, start: &str, end: &str) -> Course {
    Course {
        id,
        group_id: "g".into(),
        table_id: 1,
        course_name: format!("课{id}"),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        own_time: true,
        start_time: start.into(),
        end_time: end.into(),
        ..Course::default()
    }
}

/// 用户「默认3」表 day1 七课: 1-4 / 1-3 / 4-6 / 5-7 / 7-8 / 8-9 / 9-11 — 全连通一区域。
fn user_day1() -> Vec<Course> {
    vec![
        course(1, 1, 1, 4),
        course(2, 1, 1, 3),
        course(3, 1, 4, 3),
        course(4, 1, 5, 3),
        course(5, 1, 7, 2),
        course(6, 1, 8, 2),
        course(7, 1, 9, 3),
    ]
}

/// 用户「默认3」表 day2 三课: 1-3 / 2-4 / 4-6。
fn user_day2() -> Vec<Course> {
    vec![course(8, 2, 1, 3), course(9, 2, 2, 3), course(10, 2, 4, 3)]
}

fn row_ids(rows: &[WeekLaneRow]) -> Vec<Vec<i64>> {
    rows.iter()
        .map(|r| r.courses.iter().map(|c| c.id).collect())
        .collect()
}

#[test]
fn rows_day1_chain7_every_course_exactly_once() {
    let rows = week_lane_rows(&user_day1(), None);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].courses.len(), 7);
    let ids: Vec<i64> = rows[0].courses.iter().map(|c| c.id).collect();
    // sortedBy(startNode) 稳定: 同节点平手保持区域内 (step升,id升) 序 → 课2(step3)先于课1(step4)。
    assert_eq!(
        ids,
        vec![2, 1, 3, 4, 5, 6, 7],
        "行内按 startNode 升序(稳定平手)"
    );
    assert_eq!(rows[0].lane_of.len(), 7);
}

#[test]
fn connected_courses_share_lanes_only_when_their_periods_are_disjoint() {
    let rows = week_lane_rows(&user_day1(), None);
    let lane_of = &rows[0].lane_of;
    let lane0: Vec<i64> = (1..=7).filter(|id| lane_of[id] == 0).collect();
    let lane1: Vec<i64> = (1..=7).filter(|id| lane_of[id] == 1).collect();
    assert_eq!(lane0, vec![2, 3, 5, 7]);
    assert_eq!(lane1, vec![1, 4, 6]);
    assert_eq!(rows[0].lane_count, 2);
}

#[test]
fn rows_day2_single_region_no_duplicate() {
    let rows = week_lane_rows(&user_day2(), None);
    assert_eq!(rows.len(), 1);
    assert_eq!(row_ids(&rows), vec![vec![8, 9, 10]]);
}

#[test]
fn rows_solo_course_own_row_preserves_order() {
    let mut courses = user_day1();
    courses.push(course(20, 1, 12, 1));
    let rows = week_lane_rows(&courses, None);
    assert_eq!(rows.len(), 2);
    assert_eq!(row_ids(&rows), vec![vec![2, 1, 3, 4, 5, 6, 7], vec![20]]);
    assert_eq!(rows[1].lane_count, 1);
    assert!(rows[1].lane_of.is_empty(), "无冲突行 laneOf 为空");
}

#[test]
fn rows_empty_input_yields_empty() {
    assert!(week_lane_rows(&[], None).is_empty());
}

#[test]
fn rows_are_sorted_by_head_start_node_across_days() {
    // day2 行首节点 1 晚于 day1 行首 1? 同日首节点平手时保持分组先后;
    // 构造 day2 首节点 0 的场景确认全局排序而非天分组顺序。
    let courses = vec![course(1, 1, 5, 1), course(2, 2, 2, 1)];
    let rows = week_lane_rows(&courses, None);
    assert_eq!(row_ids(&rows), vec![vec![2], vec![1]]);
}

#[test]
fn grid_two_overlap_split_half_width() {
    let rects = grid_day_lanes(&[course(1, 1, 1, 2), course(2, 1, 1, 2)], None);
    let ra = rects.iter().find(|r| r.course.id == 1).unwrap();
    let rb = rects.iter().find(|r| r.course.id == 2).unwrap();
    assert_eq!(ra.lane_start_fraction.to_bits(), 0.0f32.to_bits());
    assert_eq!(ra.lane_width_fraction.to_bits(), 0.5f32.to_bits());
    assert_eq!(rb.lane_start_fraction.to_bits(), 0.5f32.to_bits());
    assert_eq!(rb.lane_width_fraction.to_bits(), 0.5f32.to_bits());
}

#[test]
fn grid_solo_course_full_width() {
    let rects = grid_day_lanes(&[course(5, 1, 3, 2)], None);
    assert_eq!(rects.len(), 1);
    assert_eq!(rects[0].lane_start_fraction.to_bits(), 0.0f32.to_bits());
    assert_eq!(rects[0].lane_width_fraction.to_bits(), 1.0f32.to_bits());
}

#[test]
fn grid_chain7_user_real_data_two_lanes() {
    let rects = grid_day_lanes(&user_day1(), None);
    assert_eq!(rects.len(), 7);
    let by_id = |id: i64| rects.iter().find(|r| r.course.id == id).unwrap();
    for id in [2, 3, 5, 7] {
        assert_eq!(by_id(id).lane_start_fraction.to_bits(), 0.0f32.to_bits());
        assert_eq!(by_id(id).lane_width_fraction.to_bits(), 0.5f32.to_bits());
    }
    for id in [1, 4, 6] {
        assert_eq!(by_id(id).lane_start_fraction.to_bits(), 0.5f32.to_bits());
        assert_eq!(by_id(id).lane_width_fraction.to_bits(), 0.5f32.to_bits());
    }
}

#[test]
fn grid_mixed_conflict_and_solo() {
    let rects = grid_day_lanes(
        &[course(1, 1, 1, 2), course(2, 1, 1, 2), course(3, 1, 5, 1)],
        None,
    );
    let by_id = |id: i64| rects.iter().find(|r| r.course.id == id).unwrap();
    assert_eq!(by_id(3).lane_width_fraction.to_bits(), 1.0f32.to_bits());
    assert_eq!(by_id(1).lane_width_fraction.to_bits(), 0.5f32.to_bits());
    assert_eq!(by_id(2).lane_width_fraction.to_bits(), 0.5f32.to_bits());
}

#[test]
fn grid_output_sorted_by_start_node() {
    let rects = grid_day_lanes(
        &[course(9, 1, 5, 1), course(1, 1, 1, 1), course(5, 1, 3, 1)],
        None,
    );
    let ids: Vec<i64> = rects.iter().map(|r| r.course.id).collect();
    assert_eq!(ids, vec![1, 5, 9]);
}

const TJ37: &str = r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":2,"start":"08:55","end":"09:40"},{"node":3,"start":"09:50","end":"10:35"}]"#;

#[test]
fn time_domain_zero_intersection_stays_two_rows() {
    // issue #37 报障: 9:45 下课的非标准课与 16:40 课时间零交集, 不得因占位节点相同成假冲突。
    let courses = vec![
        own_course(1, "08:20", "09:45"),
        own_course(2, "16:40", "16:50"),
    ];
    let with_time = week_lane_rows(&courses, Some(TJ37));
    assert_eq!(with_time.len(), 2, "时间域: 两行独立");
    assert!(with_time.iter().all(|r| r.lane_count == 1));
}

#[test]
fn node_domain_merges_same_placeholder_nodes_as_baseline_defect() {
    // 对照(缺陷保留): 节点域旧路径不带 timeJson → 同占位节点必成假冲突 1 行 2 栏。
    let courses = vec![
        own_course(1, "08:20", "09:45"),
        own_course(2, "16:40", "16:50"),
    ];
    let by_node = week_lane_rows(&courses, None);
    assert_eq!(by_node.len(), 1, "节点域: 同占位节点 → 1 行");
    assert_eq!(by_node[0].lane_count, 2);
}

#[test]
fn time_domain_normalizes_own_time_nodes_before_grouping() {
    // ownTime 8:20-9:45 落在节次 1-2 内, 与节次 1-2 的常规课真实时间相交 → 同一区域分栏。
    let mut regular = course(3, 1, 1, 2);
    regular.own_time = false;
    let courses = vec![own_course(1, "08:20", "09:45"), regular];
    let rows = week_lane_rows(&courses, Some(TJ37));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].lane_count, 2);
}

#[test]
fn partition_invariant_each_course_exactly_once_in_any_input() {
    // 结构不变量: 区域是划分 → 每个 id 恰好出现一次(丢课/重复在结构上不可能)。
    let mut courses = user_day1();
    courses.extend(user_day2());
    courses.push(course(30, 3, 1, 1));
    courses.push(course(31, 3, 2, 1));
    let rows = week_lane_rows(&courses, None);
    let mut seen: Vec<i64> = rows
        .iter()
        .flat_map(|r| r.courses.iter().map(|c| c.id))
        .collect();
    seen.sort();
    let mut expected: Vec<i64> = courses.iter().map(|c| c.id).collect();
    expected.sort();
    assert_eq!(seen, expected);
}

#[test]
fn swap_mutation_breaks_lane_assignment_so_order_is_locked() {
    // 顺序锁: 把 user_day1 的 id 升序输入换成逆序, 行内顺序仍按 startNode 升序;
    // 同 startNode 平手时按 step 升序再按 id 升序 — 基线排序三键, 逆序输入不得改变输出。
    let mut reversed = user_day1();
    reversed.reverse();
    let rows = week_lane_rows(&reversed, None);
    let ids: Vec<i64> = rows[0].courses.iter().map(|c| c.id).collect();
    assert_eq!(ids, vec![2, 1, 3, 4, 5, 6, 7], "与正序输入输出逐位一致");
    let forward = week_lane_rows(&user_day1(), None);
    assert_eq!(row_ids(&rows), row_ids(&forward));
}
