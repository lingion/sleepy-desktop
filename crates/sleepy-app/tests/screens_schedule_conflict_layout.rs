//! screens-1 conflict: ConflictLayoutEngineTest.kt 逐条直译(基线 b356e2349)。
//! 聚簇/主序/链组/簇键复用 sleepy-core; layoutCluster/layoutFor/overlayMarkOrder
//! 归 screens 编排层。顺序类断言锁顺序本身(交换成员会变红)。

use std::collections::HashMap;

use sleepy_app::screens::schedule::conflict::{
    layout_cluster, layout_for, overlay_mark_order, CourseDrawItem, LaidOutCourse,
};
use sleepy_core::conflict::{
    chain_groups, find_clusters, primary_order, ConflictCluster, ConflictVariant,
};
use sleepy_core::model::Course;

fn c(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        group_id: format!("grp-{id}"),
        table_id: 1,
        course_name: "课程".to_string(),
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 16,
        color: String::new(),
        ..Course::default()
    }
}

fn layout_by_id(
    courses: &[Course],
    style: &str,
    top_override_id: Option<i64>,
    max_node: Option<i32>,
) -> HashMap<i64, LaidOutCourse> {
    layout_cluster(
        &ConflictCluster {
            day: courses[0].day,
            courses: courses.to_vec(),
        },
        style,
        top_override_id,
        max_node,
        None,
    )
    .into_iter()
    .map(|l| (l.course.id, l))
    .collect()
}

fn ids(laid: &[LaidOutCourse]) -> Vec<i64> {
    laid.iter().map(|l| l.course.id).collect()
}

fn draw_order_ids(items: &[CourseDrawItem]) -> Vec<String> {
    items
        .iter()
        .map(|it| match it {
            CourseDrawItem::Card(l) => format!("Card:{}", l.course.id),
            CourseDrawItem::Mark {
                hidden_course_id, ..
            } => format!("Mark:{hidden_course_id}"),
        })
        .collect()
}

// ============================ findClusters(:58-118) ============================

#[test]
fn clusters_share_node_merge_into_one_cluster() {
    let a = c(1, 1, 1, 2);
    let b = c(2, 1, 2, 2);
    let clusters = find_clusters(&[a.clone(), b.clone()], None);
    assert_eq!(1, clusters.len());
    assert_eq!(1, clusters[0].day);
    assert_eq!(vec![a, b], clusters[0].courses);
}

#[test]
fn clusters_transitive_closure_through_chain() {
    let a = c(1, 2, 1, 2);
    let b = c(2, 2, 2, 2);
    let d = c(3, 2, 3, 2);
    let clusters = find_clusters(&[a.clone(), b.clone(), d.clone()], None);
    assert_eq!(1, clusters.len());
    assert_eq!(2, clusters[0].day);
    assert_eq!(vec![a, b, d], clusters[0].courses);
}

#[test]
fn clusters_disjoint_same_day_not_merged() {
    assert!(find_clusters(&[c(1, 1, 1, 2), c(2, 1, 3, 2)], None).is_empty());
}

#[test]
fn clusters_cross_day_never_merged() {
    assert!(find_clusters(&[c(1, 1, 1, 2), c(2, 2, 1, 2)], None).is_empty());
}

#[test]
fn clusters_single_course_and_empty_input_not_returned() {
    assert!(find_clusters(&[c(1, 1, 1, 2)], None).is_empty());
    assert!(find_clusters(&[], None).is_empty());
}

#[test]
fn clusters_output_days_ascending() {
    let d3 = c(1, 3, 1, 2);
    let d3b = c(2, 3, 2, 2);
    let d1 = c(3, 1, 1, 2);
    let d1b = c(4, 1, 2, 2);
    let clusters = find_clusters(&[d3, d3b, d1.clone(), d1b.clone()], None);
    assert_eq!(
        vec![1, 3],
        clusters.iter().map(|cl| cl.day).collect::<Vec<_>>()
    );
    assert_eq!(vec![d1, d1b], clusters[0].courses);
}

// ============================ primaryOrder(:122-161) ============================

#[test]
fn primary_order_step_descending_is_first_component() {
    let one = c(1, 1, 1, 1);
    let two = c(2, 1, 2, 2);
    let three = c(3, 1, 3, 3);
    assert_eq!(
        vec![three, two, one],
        primary_order(&[c(1, 1, 1, 1), c(3, 1, 3, 3), c(2, 1, 2, 2)])
    );
}

#[test]
fn primary_order_same_step_start_node_ascending() {
    let late = c(1, 1, 3, 2);
    let early = c(2, 1, 1, 2);
    assert_eq!(
        vec![early, late],
        primary_order(&[c(1, 1, 3, 2), c(2, 1, 1, 2)])
    );
}

#[test]
fn primary_order_same_step_same_start_node_id_ascending() {
    let big = c(9, 1, 1, 2);
    let small = c(4, 1, 1, 2);
    assert_eq!(
        vec![small, big],
        primary_order(&[c(9, 1, 1, 2), c(4, 1, 1, 2)])
    );
}

#[test]
fn primary_order_full_tie_break_chain() {
    let start_late = c(5, 1, 4, 2);
    let id_small = c(2, 1, 1, 2);
    let id_big = c(7, 1, 1, 2);
    assert_eq!(
        vec![id_small, id_big, start_late],
        primary_order(&[c(5, 1, 4, 2), c(7, 1, 1, 2), c(2, 1, 1, 2)])
    );
}

// ============================ layoutCluster(:184-318) ============================

#[test]
fn layout_fully_overlapping_pair_hidden_true_variants_per_style() {
    let top = c(1, 1, 1, 3);
    let under = c(2, 1, 1, 3);
    let courses = [top.clone(), under.clone()];
    for (style, variant) in [
        ("stack", ConflictVariant::Stack),
        ("fold", ConflictVariant::Fold),
        ("rail", ConflictVariant::Rail),
    ] {
        let by_id = layout_by_id(&courses, style, None, None);
        let t = &by_id[&1];
        assert_eq!(
            (t.z_rank, t.hidden, t.variant),
            (0, false, ConflictVariant::None)
        );
        let u = &by_id[&2];
        assert_eq!((u.z_rank, u.hidden, u.variant), (1, true, variant));
    }
}

#[test]
fn layout_same_start_different_end_short_course_zero_exposure_hidden() {
    let by_id = layout_by_id(&[c(1, 1, 1, 4), c(2, 1, 1, 3)], "rail", None, None);
    assert_eq!(0, by_id[&1].z_rank);
    assert!(!by_id[&1].hidden);
    assert_eq!(1, by_id[&2].z_rank);
    assert!(by_id[&2].hidden);
    assert_eq!(ConflictVariant::Rail, by_id[&2].variant);
    assert_eq!(ConflictVariant::None, by_id[&1].variant);
}

#[test]
fn layout_fully_contained_inner_course_hidden() {
    let by_id = layout_by_id(&[c(1, 2, 1, 5), c(2, 2, 2, 2)], "fold", None, None);
    assert_eq!(
        (by_id[&1].z_rank, by_id[&1].hidden, by_id[&1].variant),
        (0, false, ConflictVariant::None)
    );
    assert_eq!(
        (by_id[&2].z_rank, by_id[&2].hidden, by_id[&2].variant),
        (1, true, ConflictVariant::Fold)
    );
}

#[test]
fn layout_trapezoid_all_courses_have_exposure() {
    // 顺序锁: zOrder 必须恰为 2-4(z0), 1-3(z1), 3-5(z2); 交换任意两项即红。
    let laid = layout_cluster(
        &ConflictCluster {
            day: 3,
            courses: vec![c(1, 3, 1, 2), c(2, 3, 2, 2), c(3, 3, 3, 2)],
        },
        "stack",
        None,
        None,
        None,
    );
    assert_eq!(vec![2, 1, 3], ids(&laid));
    assert_eq!(
        vec![0, 1, 2],
        laid.iter().map(|l| l.z_rank).collect::<Vec<_>>()
    );
    assert!(laid
        .iter()
        .all(|l| !l.hidden && l.variant == ConflictVariant::None && !l.chain_front));
}

#[test]
fn layout_top_override_flips_z_order_and_recomputes_hidden() {
    let flipped = layout_by_id(&[c(1, 1, 1, 5), c(2, 1, 2, 5)], "stack", Some(2), None);
    assert_eq!(0, flipped[&2].z_rank);
    assert!(!flipped[&2].hidden);
    assert_eq!(1, flipped[&1].z_rank);
    assert!(!flipped[&1].hidden); // 独占节 1 仍露出

    let same = layout_by_id(&[c(1, 2, 1, 3), c(2, 2, 1, 3)], "stack", Some(2), None);
    assert_eq!(0, same[&2].z_rank);
    assert_eq!(1, same[&1].z_rank);
    assert!(same[&1].hidden);
    assert_eq!(ConflictVariant::Stack, same[&1].variant);
    assert_eq!(ConflictVariant::None, same[&2].variant);
}

#[test]
fn layout_top_override_miss_falls_back_to_primary_order() {
    let by_id = layout_by_id(&[c(1, 1, 1, 3), c(2, 1, 1, 3)], "rail", Some(999), None);
    assert_eq!(0, by_id[&1].z_rank);
    assert!(by_id[&2].hidden);
    assert_eq!(ConflictVariant::Rail, by_id[&2].variant);
}

#[test]
fn layout_three_courses_stack_keeps_stack_variant() {
    let by_id = layout_by_id(
        &[c(1, 1, 1, 3), c(2, 1, 1, 3), c(3, 1, 1, 3)],
        "stack",
        None,
        None,
    );
    assert_eq!(
        (by_id[&1].z_rank, by_id[&1].hidden, by_id[&1].variant),
        (0, false, ConflictVariant::None)
    );
    assert_eq!(
        (by_id[&2].z_rank, by_id[&2].hidden, by_id[&2].variant),
        (1, true, ConflictVariant::Stack)
    );
    assert_eq!(
        (by_id[&3].z_rank, by_id[&3].hidden, by_id[&3].variant),
        (2, true, ConflictVariant::Stack)
    );
}

#[test]
fn layout_rail_variant_independent_of_cluster_size() {
    let two = [c(1, 1, 1, 3), c(2, 1, 1, 3)];
    assert_eq!(
        ConflictVariant::Rail,
        layout_by_id(&two, "rail", None, None)[&2].variant
    );
    let three = [c(1, 1, 1, 3), c(2, 1, 1, 3), c(3, 1, 1, 3)];
    let by_id = layout_by_id(&three, "rail", None, None);
    assert_eq!(ConflictVariant::Rail, by_id[&2].variant);
    assert_eq!(ConflictVariant::Rail, by_id[&3].variant);
}

// ============================ v7.9 默认置顶(:326-391) ============================

fn abc() -> Vec<Course> {
    vec![c(1, 1, 1, 3), c(2, 1, 3, 4), c(3, 1, 1, 2)]
}

#[test]
fn v79_default_top_lifts_chain_layer_atomically() {
    let courses = abc();
    let groups = chain_groups(&courses);
    assert_eq!(2, groups.len());
    assert!(groups
        .iter()
        .any(|g| g.iter().any(|x| x.id == 3) && g.iter().any(|x| x.id == 2)));
    assert!(groups.iter().any(|g| g.len() == 1 && g[0].id == 1));

    let default_laid = layout_by_id(&courses, "rail", None, None);
    assert_eq!(0, default_laid[&1].z_rank);
    assert_eq!(1, default_laid[&3].z_rank);
    assert_eq!(2, default_laid[&2].z_rank);

    let picked = layout_by_id(&courses, "rail", Some(3), None);
    assert_eq!(0, picked[&3].z_rank);
    assert_eq!(1, picked[&2].z_rank);
    assert_eq!(2, picked[&1].z_rank);
}

#[test]
fn v79_default_top_lifts_singleton_layer() {
    let outer = c(10, 1, 1, 3);
    let inner = c(20, 1, 1, 2);
    let default_laid = layout_by_id(&[outer.clone(), inner.clone()], "rail", None, None);
    assert_eq!(0, default_laid[&10].z_rank);
    assert_eq!(1, default_laid[&20].z_rank);
    let picked = layout_by_id(&[outer, inner], "rail", Some(20), None);
    assert_eq!(0, picked[&20].z_rank);
    assert_eq!(1, picked[&10].z_rank);
}

#[test]
fn v79_default_top_chain_rep_same_as_member_lifts_whole_layer() {
    let picked = layout_by_id(&abc(), "rail", Some(2), None);
    assert_eq!(0, picked[&3].z_rank);
    assert_eq!(1, picked[&2].z_rank);
    assert_eq!(2, picked[&1].z_rank);
}

// ============================ v7.6/v7.8 图层语义(:395-499) ============================

fn strip() -> Vec<Course> {
    vec![c(1, 1, 1, 3), c(2, 1, 4, 3), c(3, 1, 1, 4)]
}

#[test]
fn chain_groups_layer_count_group_counts_as_single_layer() {
    let groups = chain_groups(&[c(1, 1, 1, 3), c(2, 1, 4, 3), c(3, 1, 1, 6)]);
    assert_eq!(
        vec![2, 1],
        groups.iter().map(|g| g.len()).collect::<Vec<_>>()
    );
}

#[test]
fn layout_grouped_overlapper_hidden_variant_not_driven_by_raw_course_count() {
    let by_id = layout_by_id(
        &[c(1, 1, 1, 3), c(2, 1, 4, 3), c(3, 1, 1, 6)],
        "stack",
        None,
        None,
    );
    assert!(!by_id[&3].hidden);
    assert_eq!(ConflictVariant::None, by_id[&3].variant);
}

#[test]
fn layout_output_preserves_primary_order_with_override_last() {
    let courses = [c(3, 1, 1, 3), c(1, 1, 1, 3), c(2, 1, 1, 3)];
    let cluster = ConflictCluster {
        day: 1,
        courses: courses.to_vec(),
    };
    // 顺序锁: 默认 a,b,c; override=c → c,a,b。
    assert_eq!(
        vec![1, 2, 3],
        ids(&layout_cluster(&cluster, "rail", None, None, None))
    );
    assert_eq!(
        vec![3, 1, 2],
        ids(&layout_cluster(&cluster, "rail", Some(3), None, None))
    );
}

#[test]
fn layout_cluster_max_node_clamps_exposure_space_out_of_grid_tail_hidden() {
    let by_id = layout_by_id(&[c(1, 1, 10, 3), c(2, 1, 11, 3)], "rail", None, Some(12));
    assert_eq!(0, by_id[&1].z_rank);
    assert!(!by_id[&1].hidden);
    assert!(by_id[&2].hidden);
    assert_eq!(ConflictVariant::Rail, by_id[&2].variant);
}

#[test]
fn layout_cluster_max_node_mixed_groups_in_one_cluster() {
    let by_id = layout_by_id(
        &[c(1, 1, 1, 2), c(2, 1, 1, 2), c(3, 1, 3, 2), c(4, 1, 3, 2)],
        "stack",
        None,
        None,
    );
    assert_eq!(
        (by_id[&1].z_rank, by_id[&1].hidden, by_id[&1].chain_front),
        (0, false, true)
    );
    assert_eq!(
        (by_id[&3].z_rank, by_id[&3].hidden, by_id[&3].chain_front),
        (1, false, true)
    );
    assert_eq!(
        (by_id[&2].z_rank, by_id[&2].hidden, by_id[&2].chain_front),
        (2, false, false)
    );
    assert_eq!(
        (by_id[&4].z_rank, by_id[&4].hidden, by_id[&4].chain_front),
        (3, false, false)
    );
    assert!(by_id.values().all(|l| l.variant == ConflictVariant::None));
}

#[test]
fn layout_cluster_max_node_tail_out_of_grid_course_produces_no_phantom_coverage() {
    let by_id = layout_by_id(&[c(1, 1, 13, 3), c(2, 1, 12, 2)], "rail", None, Some(12));
    assert!(by_id[&1].hidden);
    assert!(!by_id[&2].hidden);
}

// ============================ layoutFor(:506-571) ============================

#[test]
fn layout_for_multi_cluster_input_flattens_all_cluster_courses() {
    let laid = layout_for(
        &[
            c(1, 1, 1, 2),
            c(2, 1, 2, 2),
            c(3, 3, 1, 3),
            c(4, 3, 1, 3),
            c(5, 3, 1, 3),
            c(9, 2, 1, 2),
        ],
        "stack",
        None,
    );
    assert_eq!(vec![1, 2, 3, 4, 5], ids(&laid));
}

#[test]
fn layout_for_z_rank_restarts_from_zero_per_cluster() {
    let laid = layout_for(
        &[c(1, 1, 1, 2), c(2, 1, 2, 2), c(3, 3, 1, 3), c(4, 3, 1, 3)],
        "stack",
        None,
    );
    assert_eq!(
        vec![0, 1, 0, 1],
        laid.iter().map(|l| l.z_rank).collect::<Vec<_>>()
    );
}

#[test]
fn layout_for_top_override_applies_to_target_cluster_only() {
    let laid = layout_for(
        &[c(1, 1, 1, 2), c(2, 1, 2, 2), c(3, 3, 1, 3), c(4, 3, 1, 3)],
        "stack",
        Some(4),
    );
    assert_eq!(vec![1, 2], ids(&laid[..2]));
    assert_eq!(
        vec![0, 1],
        laid[..2].iter().map(|l| l.z_rank).collect::<Vec<_>>()
    );
    assert_eq!(vec![4, 3], ids(&laid[2..]));
    assert_eq!(
        vec![0, 1],
        laid[2..].iter().map(|l| l.z_rank).collect::<Vec<_>>()
    );
    assert!(!laid[2].hidden);
    assert!(laid[3].hidden);
    assert_eq!(ConflictVariant::Stack, laid[3].variant);
}

#[test]
fn layout_for_no_conflicts_returns_empty() {
    assert!(layout_for(&[c(1, 1, 1, 2), c(2, 1, 3, 2)], "rail", None).is_empty());
    assert!(layout_for(&[], "rail", None).is_empty());
}

#[test]
fn layout_for_style_propagates_to_hidden_variants() {
    let courses = [c(1, 1, 1, 3), c(2, 1, 1, 3)];
    for (style, variant) in [
        ("rail", ConflictVariant::Rail),
        ("fold", ConflictVariant::Fold),
    ] {
        let laid = layout_for(&courses, style, None);
        assert_eq!(
            variant,
            laid.iter().find(|l| l.course.id == 2).unwrap().variant
        );
    }
}

// ============================ overlayMarkOrder(:587-647) ============================

#[test]
fn overlay_mark_order_marks_come_after_top_card_in_draw_order() {
    let order = overlay_mark_order(&layout_for(&[c(1, 1, 1, 3), c(2, 1, 1, 3)], "stack", None));
    assert_eq!(vec!["Card:2", "Card:1", "Mark:2"], draw_order_ids(&order));
}

#[test]
fn overlay_mark_order_all_hidden_marks_appended_and_pickable() {
    let order = overlay_mark_order(&layout_for(
        &[c(1, 1, 1, 3), c(2, 1, 1, 3), c(3, 1, 1, 3)],
        "rail",
        None,
    ));
    assert_eq!(
        vec!["Card:3", "Card:2", "Card:1", "Mark:2", "Mark:3"],
        draw_order_ids(&order)
    );
}

#[test]
fn overlay_mark_order_no_hidden_only_cards_and_top_last() {
    let order = overlay_mark_order(&layout_for(
        &[c(1, 3, 1, 2), c(2, 3, 2, 2), c(3, 3, 3, 2)],
        "stack",
        None,
    ));
    assert_eq!(vec!["Card:3", "Card:1", "Card:2"], draw_order_ids(&order));
}

#[test]
fn overlay_mark_order_override_moves_hidden_mark_with_course() {
    let order = overlay_mark_order(&layout_for(
        &[c(1, 1, 1, 3), c(2, 1, 1, 3)],
        "fold",
        Some(2),
    ));
    assert_eq!(vec!["Card:1", "Card:2", "Mark:1"], draw_order_ids(&order));
}

#[test]
fn overlay_mark_order_out_of_grid_top_falls_back_to_first_visible() {
    let visible = vec![
        LaidOutCourse {
            course: c(2, 1, 1, 2),
            z_rank: 1,
            hidden: false,
            variant: ConflictVariant::None,
            chain_front: false,
        },
        LaidOutCourse {
            course: c(3, 1, 2, 2),
            z_rank: 2,
            hidden: false,
            variant: ConflictVariant::None,
            chain_front: false,
        },
    ];
    let order = overlay_mark_order(&visible);
    assert_eq!(vec!["Card:3", "Card:2"], draw_order_ids(&order));
}

#[test]
fn overlay_mark_order_empty_input_returns_empty() {
    assert!(overlay_mark_order(&[]).is_empty());
}

// ============================ FOLD 闸门(:713-760) ============================

#[test]
fn fold_gate_same_start_keeps_fold() {
    let by_id = layout_by_id(&[c(1, 1, 1, 3), c(2, 1, 1, 3)], "fold", None, None);
    assert_eq!(ConflictVariant::Fold, by_id[&2].variant);
}

#[test]
fn fold_gate_different_start_still_folds() {
    let by_id = layout_by_id(&[c(1, 1, 2, 3), c(2, 1, 3, 2)], "fold", None, Some(3));
    assert_eq!(0, by_id[&1].z_rank);
    assert!(by_id[&2].hidden);
    assert_eq!(ConflictVariant::Fold, by_id[&2].variant);
    let same = layout_by_id(&[c(3, 2, 1, 3), c(4, 2, 1, 3)], "fold", None, None);
    assert_eq!(ConflictVariant::Fold, same[&4].variant);
}

#[test]
fn fold_gate_chain_middle_course_compares_to_immediate_above() {
    let by_id = layout_by_id(
        &[c(1, 1, 1, 4), c(2, 1, 1, 3), c(3, 1, 1, 2)],
        "fold",
        None,
        None,
    );
    assert_eq!(ConflictVariant::Fold, by_id[&2].variant);
    assert_eq!(ConflictVariant::Fold, by_id[&3].variant);
}

#[test]
fn fold_gate_trapezoid_partial_overlap_hidden_with_variant() {
    let by_id = layout_by_id(&[c(1, 1, 1, 3), c(2, 1, 2, 3)], "fold", None, None);
    assert!(by_id[&2].hidden);
    assert_eq!(ConflictVariant::Fold, by_id[&2].variant);
}

// ============================ chainGroups(:764-993) ============================

#[test]
fn chain_groups_end_to_end_courses_share_group() {
    let groups = chain_groups(&[c(1, 1, 1, 2), c(2, 1, 2, 2), c(3, 1, 3, 2)]);
    assert_eq!(2, groups.len());
    let idsets: Vec<Vec<i64>> = groups
        .iter()
        .map(|g| g.iter().map(|x| x.id).collect())
        .collect();
    assert!(idsets.contains(&vec![1, 3]));
    assert!(idsets.contains(&vec![2]));
}

#[test]
fn chain_groups_gap_between_courses_still_one_group() {
    let groups = chain_groups(&[c(3, 1, 1, 9), c(1, 1, 1, 3), c(2, 1, 5, 5)]);
    assert_eq!(2, groups.len());
    let idsets: Vec<Vec<i64>> = groups
        .iter()
        .map(|g| g.iter().map(|x| x.id).collect())
        .collect();
    assert!(idsets.contains(&vec![1, 2]));
    assert!(idsets.contains(&vec![3]));
}

#[test]
fn chain_groups_cross_region_courses_never_share_group() {
    let groups = chain_groups(&[
        c(1, 1, 1, 3),
        c(2, 1, 4, 3),
        c(3, 1, 1, 4),
        c(4, 1, 7, 3),
        c(5, 1, 10, 3),
        c(6, 1, 7, 6),
    ]);
    assert_eq!(2, groups.len());
    let idsets: Vec<Vec<i64>> = groups
        .iter()
        .map(|g| g.iter().map(|x| x.id).collect())
        .collect();
    assert!(idsets.contains(&vec![1, 2, 4, 5]));
    assert!(idsets.contains(&vec![3, 6]));
}

#[test]
fn chain_groups_unrelated_zero_overlap_pair_not_grouped() {
    let groups = chain_groups(&[c(1, 1, 1, 3), c(2, 1, 7, 3)]);
    assert_eq!(1, groups.len());
    assert_eq!(
        vec![1, 2],
        groups[0].iter().map(|x| x.id).collect::<Vec<_>>()
    );
}

#[test]
fn chain_groups_one_overlapper_two_disjoint_form_group() {
    let groups = chain_groups(&[c(1, 1, 1, 9), c(2, 1, 1, 3), c(3, 1, 5, 5)]);
    assert_eq!(2, groups.len());
    let idsets: Vec<Vec<i64>> = groups
        .iter()
        .map(|g| g.iter().map(|x| x.id).collect())
        .collect();
    assert!(idsets.contains(&vec![2, 3]));
    assert!(idsets.contains(&vec![1]));
}

#[test]
fn chain_groups_overlap_never_same_group() {
    assert_eq!(2, chain_groups(&[c(1, 1, 1, 3), c(2, 1, 3, 3)]).len());
}

#[test]
fn chain_groups_full_overlap_separate_groups() {
    assert_eq!(2, chain_groups(&[c(1, 1, 1, 3), c(2, 1, 1, 3)]).len());
}

#[test]
fn chain_groups_hard_case_123_23_24() {
    assert_eq!(
        3,
        chain_groups(&[c(1, 1, 1, 3), c(2, 1, 2, 2), c(3, 1, 2, 3)]).len()
    );
}

#[test]
fn chain_layering_b_group_top_shows_ac_chained() {
    let by_id = layout_by_id(
        &[c(1, 1, 1, 2), c(2, 1, 2, 2), c(3, 1, 3, 2)],
        "stack",
        Some(2),
        None,
    );
    assert_eq!(0, by_id[&2].z_rank);
    assert_eq!(1, by_id[&1].z_rank);
    assert_eq!(2, by_id[&3].z_rank);
    assert!(!by_id[&1].hidden);
    assert!(!by_id[&3].hidden);
}

#[test]
fn chain_default_z_multi_course_group_front_by_default() {
    let by_id = layout_by_id(&strip(), "stack", None, None);
    assert_eq!(0, by_id[&3].z_rank);
    assert_eq!(1, by_id[&1].z_rank);
    assert_eq!(2, by_id[&2].z_rank);
    assert!(by_id.values().all(|l| !l.hidden && !l.chain_front));
}

#[test]
fn chained_overlapper_uses_no_strip_in_either_style() {
    for style in ["fold", "stack"] {
        let by_id = layout_by_id(&strip(), style, None, None);
        assert_eq!(ConflictVariant::None, by_id[&3].variant, "style={style}");
    }
}

#[test]
fn chain_override_singleton_group_flips_front() {
    let by_id = layout_by_id(&strip(), "fold", Some(3), None);
    assert_eq!(0, by_id[&3].z_rank);
    assert!(by_id[&1].hidden);
    assert!(by_id[&2].hidden);
    assert_eq!(ConflictVariant::Fold, by_id[&1].variant);
    assert_eq!(ConflictVariant::Fold, by_id[&2].variant);
    assert!(!by_id[&3].hidden);
    assert!(!by_id[&3].chain_front);
}

#[test]
fn chain_override_member_toggles_whole_group_front() {
    let by_id = layout_by_id(&strip(), "stack", Some(2), None);
    assert_eq!(0, by_id[&1].z_rank);
    assert_eq!(1, by_id[&2].z_rank);
    assert_eq!(2, by_id[&3].z_rank);
    assert!(!by_id[&3].hidden);
    assert!(!by_id[&2].hidden);
    assert!(by_id[&1].chain_front);
    assert!(by_id[&2].chain_front);
    assert!(!by_id[&3].chain_front);
}

#[test]
fn chain_override_flips_between_group_and_singleton_repeatedly() {
    let flip1 = layout_by_id(&strip(), "stack", Some(3), None);
    assert_eq!(0, flip1[&3].z_rank);
    assert!(!flip1[&1].hidden);
    assert!(!flip1[&2].hidden);
    let flip2 = layout_by_id(&strip(), "stack", Some(2), None);
    assert_eq!(0, flip2[&1].z_rank);
    assert_eq!(1, flip2[&2].z_rank);
    assert_eq!(2, flip2[&3].z_rank);
    assert!(!flip2[&3].hidden);
    assert!(flip2[&2].chain_front);
}

#[test]
fn layering_five_courses_two_chain_layers() {
    let layers = chain_groups(&[
        c(1, 1, 1, 3),
        c(2, 1, 4, 3),
        c(3, 1, 7, 3),
        c(4, 1, 2, 3),
        c(5, 1, 5, 4),
    ]);
    assert_eq!(2, layers.len());
    assert_eq!(
        vec![1, 2, 3],
        layers[0].iter().map(|x| x.id).collect::<Vec<_>>()
    );
    assert_eq!(
        vec![4, 5],
        layers[1].iter().map(|x| x.id).collect::<Vec<_>>()
    );
}

#[test]
fn layering_1346_regresses_same_partition() {
    let layers = chain_groups(&strip());
    assert_eq!(2, layers.len());
    assert_eq!(
        vec![1, 2],
        layers[0].iter().map(|x| x.id).collect::<Vec<_>>()
    );
    assert_eq!(vec![3], layers[1].iter().map(|x| x.id).collect::<Vec<_>>());
}

#[test]
fn layering_full_overlap_degenerates_to_singletons() {
    let layers = chain_groups(&[c(1, 1, 1, 3), c(2, 1, 1, 3), c(3, 1, 1, 3)]);
    assert_eq!(3, layers.len());
    assert!(layers.iter().all(|g| g.len() == 1));
}

#[test]
fn v78_click_member_lifts_whole_layer() {
    let by_id = layout_by_id(&strip(), "stack", Some(1), None);
    assert_eq!(0, by_id[&1].z_rank);
    assert_eq!(1, by_id[&2].z_rank);
    assert_eq!(2, by_id[&3].z_rank);
    assert!(by_id.values().all(|l| !l.hidden));
}

#[test]
fn v78_toggle_back_to_overlapper_layer() {
    let by_id = layout_by_id(&strip(), "stack", Some(3), None);
    assert_eq!(0, by_id[&3].z_rank);
    assert_eq!(1, by_id[&1].z_rank);
    assert_eq!(2, by_id[&2].z_rank);
}

#[test]
fn v78_five_courses_default_and_click() {
    let courses = [
        c(1, 1, 1, 3),
        c(2, 1, 4, 3),
        c(3, 1, 7, 3),
        c(4, 1, 2, 3),
        c(5, 1, 5, 4),
    ];
    let by_id = layout_by_id(&courses, "stack", None, None);
    let mut zsorted: Vec<&LaidOutCourse> = by_id.values().collect();
    zsorted.sort_by_key(|l| l.z_rank);
    // 顺序锁: 默认 z 序 [4,5,1,2,3]。
    assert_eq!(
        vec![4, 5, 1, 2, 3],
        zsorted.iter().map(|l| l.course.id).collect::<Vec<_>>()
    );
    assert!(by_id.values().all(|l| !l.hidden));

    let clicked = layout_by_id(&courses, "stack", Some(1), None);
    let mut zsorted: Vec<&LaidOutCourse> = clicked.values().collect();
    zsorted.sort_by_key(|l| l.z_rank);
    assert_eq!(
        vec![1, 2, 3, 4, 5],
        zsorted.iter().map(|l| l.course.id).collect::<Vec<_>>()
    );
}

#[test]
fn v78_classic_full_overlap_keeps_hidden_semantics() {
    let by_id = layout_by_id(
        &[c(1, 1, 1, 3), c(2, 1, 1, 3), c(3, 1, 1, 3)],
        "stack",
        None,
        None,
    );
    assert!(!by_id[&1].hidden);
    assert!(by_id[&2].hidden);
    assert!(by_id[&3].hidden);
    assert_eq!(ConflictVariant::Stack, by_id[&2].variant);
}

#[test]
fn v78_partial_overlap_chain_all_visible() {
    let by_id = layout_by_id(&[c(1, 1, 1, 2), c(2, 1, 2, 2)], "stack", None, None);
    assert!(!by_id[&1].hidden);
    assert!(!by_id[&2].hidden);
}

fn hidden_layer_json() -> String {
    let rows: Vec<sleepy_core::time_table::TimeSlotRow> = (1..=14)
        .map(|node| sleepy_core::time_table::TimeSlotRow {
            node,
            start: format!("{:02}:00", node + 7),
            end: format!("{:02}:45", node + 7),
            edge_class: None,
        })
        .collect();
    sleepy_core::time_table::build_time_json_from_rows(&rows)
}

fn hidden_layer_course(id: i64, start_node: i32, end_node: i32, day: i32) -> Course {
    Course {
        id,
        group_id: format!("grp-{id}"),
        table_id: 1,
        course_name: "课程".to_string(),
        day,
        start_node,
        step: end_node - start_node + 1,
        start_week: 1,
        end_week: 16,
        color: String::new(),
        ..Course::default()
    }
}

fn hidden_layer_days(courses: Vec<Course>, time_json: &str) -> Vec<i32> {
    sleepy_app::screens::schedule::conflict::days_with_hidden_layers(&courses, Some(time_json))
}

#[test]
fn days_with_hidden_layers_finds_days_with_more_than_two_overlapping_layers() {
    let json = hidden_layer_json();
    let days = |courses: Vec<Course>| hidden_layer_days(courses, &json);
    assert!(days(Vec::new()).is_empty());
    assert!(
        days(vec![
            hidden_layer_course(1, 1, 3, 1),
            hidden_layer_course(2, 1, 4, 1),
            hidden_layer_course(3, 4, 6, 1),
        ])
        .is_empty(),
        "两层都直接显示"
    );
    assert_eq!(
        vec![2, 5],
        days(vec![
            hidden_layer_course(1, 1, 2, 5),
            hidden_layer_course(2, 1, 3, 5),
            hidden_layer_course(3, 2, 4, 5),
            hidden_layer_course(4, 6, 7, 2),
            hidden_layer_course(5, 6, 7, 2),
            hidden_layer_course(6, 7, 8, 2),
            hidden_layer_course(7, 1, 2, 3),
            hidden_layer_course(8, 1, 2, 3),
        ])
    );
}

#[test]
fn hidden_layers_are_counted_within_one_week_and_by_real_time() {
    let json = hidden_layer_json();
    let days = |courses: Vec<Course>| hidden_layer_days(courses, &json);
    let base = || {
        vec![
            hidden_layer_course(1, 1, 2, 1),
            hidden_layer_course(2, 1, 2, 1),
        ]
    };

    assert!(
        days(vec![
            hidden_layer_course(1, 1, 2, 1),
            Course {
                end_week: 8,
                ..hidden_layer_course(2, 1, 2, 1)
            },
            Course {
                start_week: 9,
                ..hidden_layer_course(3, 1, 2, 1)
            },
        ])
        .is_empty(),
        "前后半学期不同时上"
    );
    assert!(
        days(vec![
            hidden_layer_course(1, 1, 2, 1),
            Course {
                week_type: 1,
                ..hidden_layer_course(2, 1, 2, 1)
            },
            Course {
                week_type: 2,
                ..hidden_layer_course(3, 1, 2, 1)
            },
        ])
        .is_empty(),
        "单双周不同时上"
    );
    let mut with_even = base();
    with_even.push(Course {
        week_type: 2,
        ..hidden_layer_course(3, 1, 2, 1)
    });
    assert_eq!(vec![1], days(with_even), "双周课从第 2 周才同时出现");
    let mut listed = base();
    listed.push(Course {
        week_type: 3,
        selected_weeks: sleepy_core::model::encode_selected_weeks(&[7]),
        ..hidden_layer_course(3, 1, 2, 1)
    });
    assert_eq!(vec![1], days(listed), "只在列出的周次重叠");
    let mut own = base();
    own.push(Course {
        own_time: true,
        start_time: "09:45".to_string(),
        end_time: "10:30".to_string(),
        ..hidden_layer_course(3, 1, 2, 1)
    });
    assert!(days(own).is_empty(), "节次相同但真实时间错开");
}
