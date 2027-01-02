//! ClusterOwnTimeGeometryTest(b356e2349, 185 行)聚簇/键域/矩形四例对位
//! (另两条几何真值锁在 time_table_render_tests)。
//! ConflictLayoutEngine.kt:71-155/407-432/549-550/634-663 双域聚簇 +
//! ConflictCard.kt:240-245/289-324/350-378 纯几何(Dp 以 f32 表达)。

use sleepy_core::conflict::{
    cluster_y_offset, conflict_card_rect_frac, conflict_cluster_key, conflict_mark_rect_frac,
    find_clusters, primary_order, prune_conflict_default_top, ConflictVariant,
};
use sleepy_core::model::Course;

const TJ: &str = r#"[{"node":1,"start":"08:00","end":"08:45"},
        {"node":2,"start":"08:55","end":"09:40"},{"node":3,"start":"09:50","end":"10:35"},
        {"node":4,"start":"10:45","end":"11:30"},{"node":5,"start":"11:40","end":"12:25"},
        {"node":6,"start":"14:00","end":"14:45"},{"node":7,"start":"14:55","end":"15:40"},
        {"node":8,"start":"16:00","end":"16:45"},{"node":9,"start":"17:05","end":"17:50"},
        {"node":10,"start":"18:00","end":"18:45"},{"node":11,"start":"18:55","end":"19:40"},
        {"node":12,"start":"19:50","end":"20:35"}]"#;

fn c(id: i64, day: i32, sn: i32, step: i32, own: bool, st: &str, en: &str) -> Course {
    Course {
        id,
        group_id: "g".into(),
        table_id: 1,
        course_name: if own { "B".into() } else { "REG".into() },
        day,
        start_node: sn,
        step,
        start_week: 1,
        end_week: 16,
        color: String::new(),
        own_time: own,
        start_time: st.into(),
        end_time: en.into(),
        ..Course::default()
    }
}

// ---- R3: 非网格面的假冲突(节点域 vs 时间域) ----

#[test]
fn detail_sheet_path_raw_rows_no_false_cluster_for_disjoint_times() {
    // 落库原样: ownTime 课节点区间同为 [1..2], 时间天各一方
    let morning = c(1, 1, 1, 2, true, "08:20", "09:05");
    let b = c(2, 1, 1, 2, true, "16:40", "16:50");
    let by_time = find_clusters(&[morning.clone(), b.clone()], Some(TJ));
    assert!(
        by_time.is_empty(),
        "时间零交集的 ownTime 课对不得成簇(详情页/今日页路径)"
    );
    let by_node = find_clusters(&[morning, b], None);
    assert_eq!(
        1,
        by_node.len(),
        "节点域对照: 同节点区间会成簇(旧路径误报本体)"
    );
}

#[test]
fn detail_sheet_path_real_overlap_still_clusters() {
    let reg = c(1, 1, 8, 1, false, "", "");
    let b = c(2, 1, 8, 1, true, "16:40", "16:50");
    let clusters = find_clusters(&[reg, b], Some(TJ));
    assert_eq!(
        1,
        clusters.len(),
        "16:40-16:50 与 16:00-16:45 重叠 5 分钟 → 成簇"
    );
}

#[test]
fn cluster_key_time_domain_matches_grid_domain_for_own_time_pair() {
    let reg = c(1, 1, 8, 1, false, "", "");
    let b = c(2, 1, 8, 1, true, "16:40", "16:50");
    let cluster_time = find_clusters(&[reg.clone(), b.clone()], Some(TJ))
        .into_iter()
        .next()
        .unwrap();
    let mut stored = std::collections::HashMap::new();
    stored.insert(conflict_cluster_key(&cluster_time), 2i64);
    let pruned = prune_conflict_default_top(&stored, &[reg, b], None);
    assert_eq!(1, pruned.len(), "网格簇键必须被 prune 判活(键域一致)");
}

// ---- R1/R2: 矩形几何 ----

#[test]
fn frac_rect_stack_bottom_card_bounded_to_weighted_own_interval() {
    let row_h = 58.0f32;
    let gap_h = 4.0f32;
    let inset = 7.0f32;
    let min_start_row = 7.0f32;
    let start_frac = 7.0 + 40.0 / 45.0;
    let span = 9.0 - start_frac; // ≈ 1.111
    let r = conflict_card_rect_frac(
        start_frac,
        span,
        false,
        ConflictVariant::Stack,
        100.0,
        row_h,
        gap_h,
        min_start_row,
        inset,
        None,
        None,
    );
    let own_h = row_h * span - gap_h;
    let h = own_h - inset;
    assert!(
        (r.height - h).abs() < 1e-3,
        "底卡高度 = 加权自身时长 - inset: {}",
        r.height
    );
    assert!(
        ((r.y + r.height) - (row_h * (9.0 - min_start_row) - gap_h)).abs() < 1e-3,
        "底卡下缘贴自身加权区间底(节9 行底 = 加权 2.0 行处)"
    );
    assert_eq!(inset, r.x, "STACK 底卡锚右下: x = topInset");
    assert_eq!(100.0 - inset, r.width);
}

#[test]
fn frac_rect_top_stack_and_rail_and_full_forms() {
    // 顶卡 STACK: 锚左上, 宽高各缩 inset
    let top = conflict_card_rect_frac(
        2.0,
        3.0,
        true,
        ConflictVariant::Stack,
        100.0,
        58.0,
        4.0,
        1.0,
        7.0,
        None,
        None,
    );
    assert_eq!(
        (0.0, 58.0, 93.0, 58.0 * 3.0 - 4.0 - 7.0),
        (top.x, top.y, top.width, top.height)
    );
    // 顶卡 RAIL: 右缘收窄, 高不缩
    let rail = conflict_card_rect_frac(
        2.0,
        3.0,
        true,
        ConflictVariant::Rail,
        100.0,
        58.0,
        4.0,
        1.0,
        7.0,
        None,
        None,
    );
    assert_eq!(
        (0.0, 93.0, 58.0 * 3.0 - 4.0),
        (rail.x, rail.width, rail.height)
    );
    // 非顶 RAIL / FOLD / NONE: 全宽全高
    let full = conflict_card_rect_frac(
        2.0,
        3.0,
        false,
        ConflictVariant::Rail,
        100.0,
        58.0,
        4.0,
        1.0,
        7.0,
        None,
        None,
    );
    assert_eq!(
        (0.0, 100.0, 58.0 * 3.0 - 4.0),
        (full.x, full.width, full.height)
    );
    // 高度下限 rowH * 0.3
    let tiny = conflict_card_rect_frac(
        1.0,
        0.1,
        false,
        ConflictVariant::None,
        100.0,
        58.0,
        4.0,
        1.0,
        7.0,
        None,
        None,
    );
    assert_eq!(58.0 * 0.3 - 4.0, tiny.height);
}

#[test]
fn frac_rect_weighted_span_callback_overrides_bare_row_height() {
    // spanDpOf: 行差按分钟加权换算 dp(与外层 yOfRows 同一真值)
    let span = |from: f32, to: f32| (to - from) * 40.0;
    let r = conflict_card_rect_frac(
        2.5,
        1.0,
        false,
        ConflictVariant::Stack,
        100.0,
        58.0,
        4.0,
        1.0,
        7.0,
        Some(&span),
        None,
    );
    assert_eq!(
        (2.5 - 1.0) * 40.0 + 7.0,
        r.y,
        "y 走加权 span, x/y 锚自身区间"
    );
    // contentSpanDpOf 优先于 spanDpOf 决定高度, 位置仍走 spanDpOf
    let content = |from: f32, to: f32| (to - from) * 30.0;
    let r2 = conflict_card_rect_frac(
        2.5,
        1.0,
        false,
        ConflictVariant::Stack,
        100.0,
        58.0,
        4.0,
        1.0,
        7.0,
        Some(&span),
        Some(&content),
    );
    assert_eq!(30.0 - 4.0 - 7.0, r2.height);
    assert_eq!((2.5 - 1.0) * 40.0 + 7.0, r2.y);
}

#[test]
fn mark_rect_anchors_own_interval_bottom_right_36dp_square() {
    let r = conflict_mark_rect_frac(
        2.0,
        2.0,
        ConflictVariant::Stack,
        100.0,
        58.0,
        4.0,
        1.0,
        58.0 * 4.0,
        7.0,
        None,
        None,
    );
    let own_h = 58.0 * 2.0 - 4.0;
    assert_eq!(36.0, r.width, "16 + 20 = 36dp 见方");
    assert_eq!(36.0, r.height);
    assert_eq!(100.0 - 36.0, r.x);
    assert_eq!(58.0 + own_h - 36.0, r.y);
    // side 超课高时压回课高
    let small = conflict_mark_rect_frac(
        1.0,
        0.2,
        ConflictVariant::Rail,
        100.0,
        58.0,
        4.0,
        1.0,
        300.0,
        7.0,
        None,
        None,
    );
    let own_h_small = (58.0 * 0.2f32).max(58.0 * 0.3) - 4.0;
    assert_eq!(own_h_small, small.width);
    // FOLD/NONE → 零矩形
    let zero = conflict_mark_rect_frac(
        2.0,
        2.0,
        ConflictVariant::Fold,
        100.0,
        58.0,
        4.0,
        1.0,
        200.0,
        7.0,
        None,
        None,
    );
    assert_eq!(
        (0.0, 0.0, 0.0, 0.0),
        (zero.x, zero.y, zero.width, zero.height)
    );
}

#[test]
fn cluster_y_offset_is_negative_or_zero_toward_min_start_row() {
    // issue#146: 主分支与兜底必须同号(向上)
    assert_eq!(58.0 * (7.0 - 8.5), cluster_y_offset(58.0, 8.5, 7.0, None));
    let span = |from: f32, to: f32| (to - from) * 40.0;
    assert_eq!(
        (7.0 - 8.5) * 40.0,
        cluster_y_offset(58.0, 8.5, 7.0, Some(&span))
    );
    assert_eq!(0.0, cluster_y_offset(58.0, 7.0, 7.0, None));
}

// ---- 双域聚簇补充契约 ----

#[test]
fn node_domain_transitive_chain_and_cross_day_isolation() {
    // 1-2 / 2-3 / 3-4 链式同簇; 跨天永不聚簇; size<2 不返回
    let a = c(1, 1, 1, 2, false, "", "");
    let b = c(2, 1, 2, 2, false, "", "");
    let d = c(3, 1, 3, 2, false, "", "");
    let other_day = c(4, 2, 1, 2, false, "", "");
    let lonely = c(5, 3, 1, 1, false, "", "");
    let clusters = find_clusters(&[a, b, d, other_day, lonely], None);
    assert_eq!(1, clusters.len());
    assert_eq!(1, clusters[0].day);
    assert_eq!(
        vec![1i64, 2, 3],
        clusters[0].courses.iter().map(|x| x.id).collect::<Vec<_>>()
    );
}

#[test]
fn cluster_members_sorted_by_primary_order_step_desc_then_node_then_id() {
    let long = c(9, 1, 1, 4, false, "", "");
    let short_a = c(2, 1, 1, 2, false, "", "");
    let short_b = c(1, 1, 1, 2, false, "", "");
    let clusters = find_clusters(&[short_a.clone(), long.clone(), short_b.clone()], None);
    assert_eq!(
        vec![9i64, 1, 2],
        clusters[0].courses.iter().map(|x| x.id).collect::<Vec<_>>()
    );
    assert_eq!(
        vec![9i64, 1, 2],
        primary_order(&[short_a.clone(), long.clone(), short_b.clone()])
            .iter()
            .map(|x| x.id)
            .collect::<Vec<_>>()
    );
}

#[test]
fn time_domain_mixed_dirty_own_time_never_merges_across_domains() {
    // 一方时间不可解析(空串) → 节点域; 另一方时间域 → 混合域不成簇(宁可漏报不可误报)
    let morning = c(1, 1, 1, 2, false, "", "");
    let dirty = c(2, 1, 1, 2, true, "", "");
    let clusters = find_clusters(&[morning, dirty], Some(TJ));
    assert!(clusters.is_empty(), "混合域无公共可比域 → 不并簇");
}

#[test]
fn time_domain_both_dirty_falls_back_to_node_domain() {
    let dirty_a = c(1, 1, 1, 2, true, "", "");
    let dirty_b = c(2, 1, 2, 2, true, "", "");
    let clusters = find_clusters(&[dirty_a, dirty_b], Some(TJ));
    assert_eq!(1, clusters.len(), "双双不可解析 → 双双节点域相交成簇");
}

#[test]
fn cluster_key_formula_is_day_start_step_of_first_member() {
    let reg = c(1, 5, 8, 3, false, "", "");
    let b = c(2, 5, 8, 1, false, "", "");
    let clusters = find_clusters(&[reg, b], None);
    assert_eq!(
        "5:8:3",
        conflict_cluster_key(&clusters[0]),
        "主序最前(step 最大)为锚"
    );
}

#[test]
fn prune_drops_dead_rep_and_dead_key_keeps_live_pair() {
    let reg = c(1, 1, 8, 1, false, "", "");
    let b = c(2, 1, 8, 1, true, "16:40", "16:50");
    let mut stored = std::collections::HashMap::new();
    stored.insert("1:8:1".to_string(), 2i64); // 活键活 rep → 保留
    stored.insert("1:8:1".to_string(), 2i64);
    stored.insert("1:9:1".to_string(), 2i64); // 键不出现存簇 → 删
    stored.insert("1:8:1".to_string(), 2i64);
    let mut stored2 = std::collections::HashMap::new();
    stored2.insert("1:8:1".to_string(), 99i64); // rep 已删 → 删
    let pruned = prune_conflict_default_top(&stored, &[reg.clone(), b.clone()], Some(TJ));
    assert_eq!(1, pruned.len());
    assert_eq!(Some(&2), pruned.get("1:8:1"));
    assert!(prune_conflict_default_top(&stored2, &[reg.clone(), b.clone()], Some(TJ)).is_empty());
    assert!(
        prune_conflict_default_top(&stored, &[], Some(TJ)).is_empty(),
        "课程清空 → 全删"
    );
}
