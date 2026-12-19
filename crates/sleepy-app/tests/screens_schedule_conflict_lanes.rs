//! screens-1 conflict: ConflictLayoutEngineTest.kt 周视图行分组/网格分栏/
//! 并排栏位/轮换五函数逐条直译(基线 b356e2349)。
//! Kotlin applyLayerRotation 的 `===` 同实例语义 Rust 无对应, 按值等价断言(报告记录)。

use sleepy_app::screens::schedule::conflict::{
    apply_layer_rotation, assign_lanes, default_layer_id_order, grid_day_lanes, hidden_layer_count,
    layout_cluster, member_to_layer_rep, override_aware_layer_order, week_lane_rows,
};
use sleepy_core::conflict::{chain_groups, find_clusters};
use sleepy_core::model::Course;

fn c(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        group_id: format!("grp-{id}"),
        table_id: 1,
        course_name: format!("课{id}"),
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 16,
        color: String::new(),
        ..Course::default()
    }
}

// ==================== assignLanes(:170-197) ====================

#[test]
fn assign_lanes_disjoint_intervals_share_one_lane() {
    let out = assign_lanes(&[(1, (1.0, 2.0)), (2, (3.0, 2.0)), (3, (5.0, 1.0))]);
    assert_eq!(out[&1], 0);
    assert_eq!(out[&2], 0);
    assert_eq!(out[&3], 0);
}

#[test]
fn assign_lanes_overlapping_intervals_split_lanes() {
    let out = assign_lanes(&[(1, (1.0, 3.0)), (2, (2.0, 3.0))]);
    assert_eq!(out[&1], 0);
    assert_eq!(out[&2], 1);
}

#[test]
fn assign_lanes_sorts_by_start_then_longer_span_first() {
    // 同起点长跨度先入栏0, 短跨度进栏1; 后续课复用第一个右端不越过起点的栏。
    let out = assign_lanes(&[(1, (1.0, 2.0)), (2, (1.0, 4.0)), (3, (3.0, 1.0))]);
    assert_eq!(out[&2], 0); // 长跨度先
    assert_eq!(out[&1], 1);
    assert_eq!(out[&3], 1); // 栏1右端3 <= 起点3(+eps) 复用
}

#[test]
fn assign_lanes_boundary_touch_within_epsilon_reuses_lane() {
    // 右端恰等于起点(+0.001 容差) → 复用同栏
    let out = assign_lanes(&[(1, (0.0, 2.0)), (2, (2.0, 2.0))]);
    assert_eq!(out[&1], 0);
    assert_eq!(out[&2], 0);
}

// ==================== weekLaneRows(:460-495) ====================

fn user_day1() -> Vec<Course> {
    vec![
        c(1, 1, 1, 4),
        c(2, 1, 1, 3),
        c(3, 1, 4, 3),
        c(4, 1, 5, 3),
        c(5, 1, 7, 2),
        c(6, 1, 8, 2),
        c(7, 1, 9, 3),
    ]
}

fn user_day2() -> Vec<Course> {
    vec![c(8, 2, 1, 3), c(9, 2, 2, 3), c(10, 2, 4, 3)]
}

#[test]
fn v7106_rows_day1_chain7_every_course_exactly_once() {
    let rows = week_lane_rows(&user_day1(), None);
    assert_eq!(1, rows.len());
    let row = &rows[0];
    assert_eq!(7, row.courses.len());
    let mut ids: Vec<i64> = row.courses.iter().map(|x| x.id).collect();
    ids.sort();
    assert_eq!(ids, vec![1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(7, row.lane_of.len());
}

#[test]
fn connected_courses_share_lanes_only_when_their_periods_are_disjoint() {
    let rows = week_lane_rows(&user_day1(), None);
    let lane_of = &rows[0].lane_of;
    let mut lane0: Vec<i64> = lane_of
        .iter()
        .filter(|(_, l)| **l == 0)
        .map(|(id, _)| *id)
        .collect();
    let mut lane1: Vec<i64> = lane_of
        .iter()
        .filter(|(_, l)| **l == 1)
        .map(|(id, _)| *id)
        .collect();
    lane0.sort();
    lane1.sort();
    assert_eq!(lane0, vec![2, 3, 5, 7]);
    assert_eq!(lane1, vec![1, 4, 6]);
    assert_eq!(2, rows[0].lane_count);
}

#[test]
fn v7106_rows_day2_single_region_no_duplicate() {
    let rows = week_lane_rows(&user_day2(), None);
    assert_eq!(1, rows.len());
    let mut ids: Vec<i64> = rows[0].courses.iter().map(|x| x.id).collect();
    ids.sort();
    assert_eq!(ids, vec![8, 9, 10]);
    assert_eq!(3, ids.len());
}

#[test]
fn v7106_rows_solo_course_own_row_preserves_order() {
    let mut courses = user_day1();
    courses.push(c(20, 1, 12, 1));
    let rows = week_lane_rows(&courses, None);
    assert_eq!(2, rows.len());
    assert_eq!(
        vec![20],
        rows[1].courses.iter().map(|x| x.id).collect::<Vec<_>>()
    );
    assert_eq!(1, rows[1].lane_count);
}

#[test]
fn v7106_rows_empty_input() {
    assert!(week_lane_rows(&[], None).is_empty());
}

// ==================== gridDayLanes(:517-542) ====================

#[test]
fn v7108_grid_two_overlap_split_half_width() {
    let rects = grid_day_lanes(&[c(1, 1, 1, 2), c(2, 1, 1, 2)], None);
    let ra = rects.iter().find(|r| r.course.id == 1).unwrap();
    let rb = rects.iter().find(|r| r.course.id == 2).unwrap();
    assert_eq!(ra.lane_start_fraction.to_bits(), 0.0f32.to_bits());
    assert_eq!(ra.lane_width_fraction.to_bits(), 0.5f32.to_bits());
    assert_eq!(rb.lane_start_fraction.to_bits(), 0.5f32.to_bits());
    assert_eq!(rb.lane_width_fraction.to_bits(), 0.5f32.to_bits());
}

#[test]
fn v7108_grid_solo_course_full_width() {
    let rects = grid_day_lanes(&[c(5, 1, 3, 2)], None);
    assert_eq!(rects[0].lane_start_fraction.to_bits(), 0.0f32.to_bits());
    assert_eq!(rects[0].lane_width_fraction.to_bits(), 1.0f32.to_bits());
}

#[test]
fn v7108_grid_chain7_user_real_data_two_lanes() {
    let rects = grid_day_lanes(&user_day1(), None);
    assert_eq!(7, rects.len());
    for id in [2, 3, 5, 7] {
        let r = rects.iter().find(|r| r.course.id == id).unwrap();
        assert_eq!(r.lane_start_fraction.to_bits(), 0.0f32.to_bits(), "id={id}");
        assert_eq!(r.lane_width_fraction.to_bits(), 0.5f32.to_bits(), "id={id}");
    }
    for id in [1, 4, 6] {
        let r = rects.iter().find(|r| r.course.id == id).unwrap();
        assert_eq!(r.lane_start_fraction.to_bits(), 0.5f32.to_bits(), "id={id}");
        assert_eq!(r.lane_width_fraction.to_bits(), 0.5f32.to_bits(), "id={id}");
    }
}

#[test]
fn v7108_grid_mixed_conflict_and_solo() {
    let rects = grid_day_lanes(&[c(1, 1, 1, 2), c(2, 1, 1, 2), c(3, 1, 5, 1)], None);
    let by_id = |id: i64| rects.iter().find(|r| r.course.id == id).unwrap();
    assert_eq!(by_id(3).lane_width_fraction.to_bits(), 1.0f32.to_bits());
    assert_eq!(by_id(1).lane_width_fraction.to_bits(), 0.5f32.to_bits());
    assert_eq!(by_id(2).lane_width_fraction.to_bits(), 0.5f32.to_bits());
}

#[test]
fn grid_day_lanes_output_sorted_by_start_node() {
    // 输入乱序 → 输出按 startNode 升序(稳定)
    let rects = grid_day_lanes(&[c(3, 1, 5, 1), c(1, 1, 1, 2), c(2, 1, 1, 2)], None);
    assert_eq!(
        vec![1, 2, 3],
        rects.iter().map(|r| r.course.id).collect::<Vec<_>>()
    );
}

// ==================== 轮换五函数(:576-631) ====================

fn abc_rotation() -> Vec<Course> {
    vec![c(1, 1, 1, 2), c(2, 1, 1, 3), c(3, 1, 1, 4)]
}

#[test]
fn rotation_layer_order_maps_ids_by_default_z_order() {
    assert_eq!(vec![3, 2, 1], default_layer_id_order(&abc_rotation()));
}

#[test]
fn rotation_override_aware_baseline_puts_user_top_first() {
    let courses = abc_rotation();
    assert_eq!(vec![1, 3, 2], override_aware_layer_order(&courses, Some(1)));
    assert_eq!(vec![3, 2, 1], override_aware_layer_order(&courses, None));
}

#[test]
fn rotation_full_order_override_drives_complete_z_reorder() {
    // 顺序锁: 完整层序重排, 第二可见层随完整序走(旧「只前置一层」语义永不可达)。
    let cluster = find_clusters(&abc_rotation(), None)
        .into_iter()
        .next()
        .unwrap();
    let z_order = |layer_order: Vec<i64>| -> Vec<(i64, i32)> {
        let mut laid = layout_cluster(&cluster, "stack", None, Some(12), Some(&layer_order));
        laid.sort_by_key(|l| l.z_rank);
        laid.into_iter().map(|l| (l.course.id, l.z_rank)).collect()
    };
    assert_eq!(vec![(3, 0), (2, 1), (1, 2)], z_order(vec![3, 2, 1]));
    assert_eq!(vec![(2, 0), (1, 1), (3, 2)], z_order(vec![2, 1, 3]));
    assert_eq!(vec![(1, 0), (3, 1), (2, 2)], z_order(vec![1, 3, 2]));
}

#[test]
fn rotation_full_order_override_none_falls_back_to_top_override_semantics() {
    let cluster = find_clusters(&abc_rotation(), None)
        .into_iter()
        .next()
        .unwrap();
    let laid = layout_cluster(&cluster, "stack", Some(1), Some(12), None);
    let at = |rank: i32| laid.iter().find(|l| l.z_rank == rank).unwrap().course.id;
    assert_eq!(1, at(0));
    assert_eq!(3, at(1));
    assert_eq!(2, at(2));
}

#[test]
fn rotation_layer_order_override_ignores_unknown_ids_keeps_known_tail() {
    let cluster = find_clusters(&abc_rotation(), None)
        .into_iter()
        .next()
        .unwrap();
    let mut laid = layout_cluster(&cluster, "stack", None, Some(12), Some(&[2, 999]));
    laid.sort_by_key(|l| l.z_rank);
    assert_eq!(
        vec![2, 3, 1],
        laid.iter().map(|l| l.course.id).collect::<Vec<_>>()
    );
}

#[test]
fn rotation_chain_layer_rep_unified_as_comparator_max() {
    // 层代表 = maxWith(primaryComparator): step 最小端; 同 step 取 startNode 最大端。
    let all = vec![
        c(1, 1, 1, 2), // 1-2
        c(2, 1, 2, 2), // 2-3
        c(3, 1, 3, 2), // 3-4
        c(4, 1, 4, 6), // 4-9
        c(5, 1, 5, 2), // 5-6
        c(6, 1, 6, 2), // 6-7
    ];
    let order = default_layer_id_order(&all);
    assert_eq!(vec![2, 5, 6], order);

    let rep = member_to_layer_rep(&all);
    assert_eq!(2, rep[&2]);
    assert_eq!(2, rep[&4]);
    assert_eq!(5, rep[&1]);
    for (member, r) in &rep {
        assert!(order.contains(r), "member {member} rep {r} not in order");
    }

    let cluster = find_clusters(&all, None).into_iter().next().unwrap();
    let mut laid = layout_cluster(&cluster, "stack", None, Some(12), Some(&order));
    laid.sort_by_key(|l| l.z_rank);
    // 顺序锁: 层内按 startNode 拼 b,d,a,c,e,f。
    assert_eq!(
        vec![2, 4, 1, 3, 5, 6],
        laid.iter().map(|l| l.course.id).collect::<Vec<_>>()
    );
}

#[test]
fn rotation_override_aware_resolves_non_rep_member_to_its_layer() {
    let courses = vec![c(1, 1, 1, 3), c(2, 1, 4, 3), c(3, 1, 2, 4)];
    assert_eq!(vec![3, 2], default_layer_id_order(&courses));
    let rep = member_to_layer_rep(&courses);
    assert_eq!(2, rep[&1]);
    assert_eq!(2, rep[&2]);
    assert_eq!(
        vec![2, 3],
        override_aware_layer_order(&courses, Some(rep[&1]))
    );
}

#[test]
fn rotation_layer_order_override_duplicate_ids_do_not_duplicate_layers() {
    let cluster = find_clusters(&[c(1, 1, 1, 2), c(2, 1, 1, 3)], None)
        .into_iter()
        .next()
        .unwrap();
    let laid = layout_cluster(&cluster, "stack", None, Some(12), Some(&[2, 2]));
    assert_eq!(2, laid.len());
}

#[test]
fn rotation_badge_hidden_layers_formula() {
    assert_eq!(1, hidden_layer_count(3));
    assert_eq!(2, hidden_layer_count(4));
    assert_eq!(5, hidden_layer_count(7));
    assert_eq!(0, hidden_layer_count(2));
    assert_eq!(0, hidden_layer_count(1));
    assert_eq!(0, hidden_layer_count(0));
}

#[test]
fn apply_layer_rotation_cyclic_left_shift_by_steps() {
    let base = vec![1i64, 2, 3];
    assert_eq!(vec![2, 3, 1], apply_layer_rotation(&base, 1));
    assert_eq!(vec![3, 1, 2], apply_layer_rotation(&base, 2));
    assert_eq!(vec![1, 2, 3], apply_layer_rotation(&base, 3));
}

#[test]
fn apply_layer_rotation_step_zero_or_full_cycle_returns_baseline_itself() {
    // Kotlin `===` 同实例语义在 Rust 无对应; 按值等价断言(基线怪癖记录在报告)。
    let base = vec![7i64, 8, 9, 10];
    assert_eq!(base, apply_layer_rotation(&base, 0));
    assert_eq!(base, apply_layer_rotation(&base, 4));
    assert_eq!(base, apply_layer_rotation(&base, 8));
}

#[test]
fn apply_layer_rotation_negative_steps_wrap_forward() {
    let base = vec![1i64, 2, 3];
    assert_eq!(vec![3, 1, 2], apply_layer_rotation(&base, -1));
    assert_eq!(
        apply_layer_rotation(&base, 1),
        apply_layer_rotation(&base, -2)
    );
}

#[test]
fn apply_layer_rotation_single_layer_or_empty_returns_input() {
    let single = vec![42i64];
    assert_eq!(single, apply_layer_rotation(&single, 5));
    assert!(apply_layer_rotation(&[], 3).is_empty());
}

// ==================== 时间域行分组/分栏(:469-495/:526-542) ====================

const TJ: &str = sleepy_core::time_table::DEFAULT_TIME_JSON;

fn own_time(mut course: Course, start: &str, end: &str) -> Course {
    course.own_time = true;
    course.start_time = start.to_string();
    course.end_time = end.to_string();
    course
}

#[test]
fn week_lane_rows_time_domain_disjoint_own_time_courses_split_rows() {
    // 同占位节点但真实时间不相交 → 两独行(时间域分区), 不再假冲突行。
    let a = own_time(c(1, 1, 3, 2), "10:00", "11:00");
    let b = own_time(c(2, 1, 3, 2), "15:00", "16:00");
    let rows = week_lane_rows(&[a, b], Some(TJ));
    assert_eq!(2, rows.len());
    assert!(rows
        .iter()
        .all(|r| r.courses.len() == 1 && r.lane_count == 1));
}

#[test]
fn grid_day_lanes_time_domain_disjoint_own_time_courses_full_width() {
    let a = own_time(c(1, 1, 3, 2), "10:00", "11:00");
    let b = own_time(c(2, 1, 3, 2), "15:00", "16:00");
    let rects = grid_day_lanes(&[a, b], Some(TJ));
    assert!(rects
        .iter()
        .all(|r| r.lane_width_fraction.to_bits() == 1.0f32.to_bits()));
}

#[test]
fn week_lane_rows_time_json_normalizes_own_time_nodes() {
    // ownTime 课先 normalizeNode: 10:00-11:30 映射到默认表真实节次(第3节 10:00-10:45,
    // 第4节 10:55-11:40 → startNode 3 step 2), 与常规 3-4 课同区域同栏冲突。
    let a = own_time(c(1, 1, 9, 1), "10:00", "11:40");
    let b = c(2, 1, 3, 2);
    let rows = week_lane_rows(&[a, b], Some(TJ));
    assert_eq!(1, rows.len());
    assert_eq!(2, rows[0].courses.len());
    assert_eq!(2, rows[0].lane_count);
    // 归一化后行内课 startNode 已是真实节次
    let normalized = rows[0].courses.iter().find(|x| x.id == 1).unwrap();
    assert_eq!(3, normalized.start_node);
    assert_eq!(2, normalized.step);
}

#[test]
fn week_lane_rows_cross_day_rows_sorted_by_first_course_start_node() {
    // day2 早课(节1) + day1 晚课(节5): 行序按行首课 startNode 全局升序穿插
    let d2 = c(8, 2, 1, 2);
    let d1 = c(1, 1, 5, 2);
    let rows = week_lane_rows(&[d1.clone(), d2.clone()], None);
    assert_eq!(2, rows.len());
    assert_eq!(8, rows[0].courses[0].id);
    assert_eq!(1, rows[1].courses[0].id);
}

// ==================== chainGroups 时间域聚簇防幽灵(core 双域复用契约) ====================

#[test]
fn find_clusters_time_domain_suppresses_placeholder_node_phantom() {
    // 同占位 startNode=3 但真实时间 10:00-11:00 vs 15:00-16:00 → 不成簇。
    let a = own_time(c(1, 1, 3, 2), "10:00", "11:00");
    let b = own_time(c(2, 1, 3, 2), "15:00", "16:00");
    assert!(find_clusters(&[a.clone(), b.clone()], Some(TJ)).is_empty());
    assert_eq!(1, find_clusters(&[a, b], None).len()); // 节点域仍旧聚簇(兼容口径)
}

#[test]
fn chain_groups_empty_input_returns_empty() {
    assert!(chain_groups(&[]).is_empty());
}
