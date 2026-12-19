//! screens-1 conflict: ConflictCardGeometryTest.kt + ConflictFoldSwitchEndStateTest.kt
//! 逐条直译(基线 b356e2349)。colW=100/rowH=58/gapH=4; STACK 测试基线 inset=8,
//! RAIL/默认走 AppPrefs.CONFLICT_TOP_INSET_DEFAULT=7(core prefs 同源)。
//! 几何黄金值独立字面量 + f32 位相等。

use sleepy_app::screens::schedule::conflict::{
    cluster_form, cluster_y_offset_dp, conflict_card_rect, conflict_mark_rect, conflict_show_badge,
    fold_eligible, fold_switch_hit_area, layout_cluster, overlay_mark_order, CourseDrawItem,
    FOLD_SIZE_DP, MARK_HIT_PAD_DP, RAIL_INSET_DP, STACK_OFFSET_DP,
};
use sleepy_core::conflict::{chain_groups, ConflictCluster, ConflictVariant};
use sleepy_core::model::Course;
use sleepy_core::prefs::keys::{
    CONFLICT_FOLD_SIZE_DEFAULT, CONFLICT_FOLD_SIZE_RANGE, CONFLICT_TOP_INSET_DEFAULT,
};

const COL_W: f32 = 100.0;
const ROW_H: f32 = 58.0;
const GAP_H: f32 = 4.0;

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

fn rect(
    start_node: i32,
    own_rows: i32,
    is_top: bool,
    form: ConflictVariant,
    min_start: i32,
    top_inset: f32,
) -> sleepy_core::conflict::ConflictRect {
    conflict_card_rect(
        start_node, own_rows, is_top, form, COL_W, ROW_H, GAP_H, min_start, top_inset,
    )
}

// ===== 常量三套 inset 分离(ConflictCard.kt:112-124, AppPrefs.kt:88-93) =====
#[test]
fn inset_constants_three_baselines_stay_separate() {
    assert_eq!(STACK_OFFSET_DP.to_bits(), 8.0f32.to_bits());
    assert_eq!(RAIL_INSET_DP.to_bits(), 10.0f32.to_bits());
    assert_eq!(CONFLICT_TOP_INSET_DEFAULT.to_bits(), 7.0f32.to_bits());
    assert_eq!(MARK_HIT_PAD_DP.to_bits(), 20.0f32.to_bits());
    assert_eq!(FOLD_SIZE_DP.to_bits(), 16.0f32.to_bits());
}

// ===== clusterYOffset 符号契约(issue#146, 2026-10-09 参数反了回归) =====
#[test]
fn cluster_y_offset_returns_min_minus_base_even_with_span_dp_of() {
    let base = 1.0f32;
    let min = 0.0f32;
    assert_eq!(
        cluster_y_offset_dp(ROW_H, base, min, None).to_bits(),
        (-58.0f32).to_bits()
    );
    let span = |from: f32, to: f32| ROW_H * (to - from);
    assert_eq!(
        cluster_y_offset_dp(ROW_H, base, min, Some(&span)).to_bits(),
        (-58.0f32).to_bits()
    );
    assert_eq!(
        cluster_y_offset_dp(ROW_H, 2.0, 2.0, Some(&span)).to_bits(),
        0.0f32.to_bits()
    );
}

// ===== 规则 1: 右下 = 自身区间右下 =====
#[test]
fn stack_hidden_bottom_anchors_own_interval_not_cluster() {
    // ownH = 58*2-4 = 112; shrunk = 104; y = 8。
    let r = rect(1, 2, false, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    assert_eq!(r.y.to_bits(), 8.0f32.to_bits());
    assert_eq!(r.width.to_bits(), 92.0f32.to_bits());
    assert_eq!(r.height.to_bits(), 104.0f32.to_bits());
    assert_eq!((r.y + r.height).to_bits(), (ROW_H * 2.0 - GAP_H).to_bits());

    let d = rect(
        1,
        2,
        false,
        ConflictVariant::Stack,
        1,
        CONFLICT_TOP_INSET_DEFAULT,
    );
    assert_eq!(d.y.to_bits(), CONFLICT_TOP_INSET_DEFAULT.to_bits());
    assert_eq!((d.y + d.height).to_bits(), (ROW_H * 2.0 - GAP_H).to_bits());
}

#[test]
fn stack_hidden_bottom_of_long_course_anchors_its_own_bottom() {
    let r = rect(1, 3, false, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    assert_eq!((r.y + r.height).to_bits(), 170.0f32.to_bits());
    assert_eq!(r.height.to_bits(), 162.0f32.to_bits());
}

#[test]
fn stack_bottom_card_row_within_own_rows_only() {
    let r = rect(2, 1, false, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    assert_eq!(r.y.to_bits(), 66.0f32.to_bits());
    assert_eq!(r.height.to_bits(), 46.0f32.to_bits());
    assert!(r.y >= ROW_H);
    assert!(r.y + r.height <= ROW_H * 2.0 - GAP_H);
}

// ===== 规则 2: 尺寸固定, 切换只换层级 =====
#[test]
fn stack_sizes_invariant_across_repeated_swaps() {
    let short_top = rect(1, 2, true, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    let long_bottom = rect(1, 3, false, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    let long_top = rect(1, 3, true, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    let short_bottom = rect(1, 2, false, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    assert_eq!(short_top.width.to_bits(), short_bottom.width.to_bits());
    assert_eq!(short_top.height.to_bits(), short_bottom.height.to_bits());
    assert_eq!(long_bottom.width.to_bits(), long_top.width.to_bits());
    assert_eq!(long_bottom.height.to_bits(), long_top.height.to_bits());
    let short_top_again = rect(1, 2, true, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    let long_bottom_again = rect(1, 3, false, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    assert_eq!(short_top, short_top_again);
    assert_eq!(long_bottom, long_bottom_again);
}

#[test]
fn rail_narrow_top_follows_top_course_and_sizes_invariant() {
    // 测试注释写「默认 topInset=10 → 窄卡宽 90」但实码用 AppPrefs 默认=7 → 93。
    // 按实码黄金值(基线怪癖保留, 报告记录)。
    let inset = CONFLICT_TOP_INSET_DEFAULT;
    let short_as_top = rect(1, 2, true, ConflictVariant::Rail, 1, inset);
    let long_as_bottom = rect(1, 3, false, ConflictVariant::Rail, 1, inset);
    assert_eq!(short_as_top.width.to_bits(), 93.0f32.to_bits());
    assert_eq!(short_as_top.height.to_bits(), 112.0f32.to_bits());
    assert_eq!(long_as_bottom.width.to_bits(), COL_W.to_bits());
    assert_eq!(long_as_bottom.height.to_bits(), 170.0f32.to_bits());

    let long_as_top = rect(1, 3, true, ConflictVariant::Rail, 1, inset);
    let short_as_bottom = rect(1, 2, false, ConflictVariant::Rail, 1, inset);
    assert_eq!(long_as_top.width.to_bits(), 93.0f32.to_bits());
    assert_eq!(long_as_top.height.to_bits(), 170.0f32.to_bits());
    assert_eq!(short_as_bottom.width.to_bits(), 100.0f32.to_bits());
    assert_eq!(short_as_bottom.height.to_bits(), 112.0f32.to_bits());

    assert_eq!(
        short_as_top,
        rect(1, 2, true, ConflictVariant::Rail, 1, inset)
    );
    assert_eq!(
        long_as_top,
        rect(1, 3, true, ConflictVariant::Rail, 1, inset)
    );

    let at16 = rect(1, 2, true, ConflictVariant::Rail, 1, 16.0);
    assert_eq!(at16.width.to_bits(), 84.0f32.to_bits());
}

#[test]
fn rail_exposed_edge_is_short_course_own_length() {
    let short_bottom = rect(1, 2, false, ConflictVariant::Rail, 1, STACK_OFFSET_DP);
    assert_eq!(
        short_bottom.height.to_bits(),
        (ROW_H * 2.0 - GAP_H).to_bits()
    );
}

// ===== 命中区锚自身区间 =====
#[test]
fn stack_mark_anchored_own_interval_bottom_right() {
    let m = conflict_mark_rect(
        1,
        2,
        ConflictVariant::Stack,
        COL_W,
        ROW_H,
        GAP_H,
        1,
        ROW_H * 3.0 - GAP_H,
        CONFLICT_TOP_INSET_DEFAULT,
    );
    assert_eq!(m.width.to_bits(), 36.0f32.to_bits());
    assert_eq!(m.height.to_bits(), 36.0f32.to_bits());
    assert_eq!((m.y + m.height).to_bits(), (ROW_H * 2.0 - GAP_H).to_bits());
    assert_eq!((m.x + m.width).to_bits(), COL_W.to_bits());
}

#[test]
fn rail_mark_bounded_to_own_interval() {
    let m = conflict_mark_rect(
        1,
        2,
        ConflictVariant::Rail,
        COL_W,
        ROW_H,
        GAP_H,
        1,
        ROW_H * 3.0 - GAP_H,
        CONFLICT_TOP_INSET_DEFAULT,
    );
    assert_eq!(m.width.to_bits(), 36.0f32.to_bits());
    assert_eq!(m.height.to_bits(), 36.0f32.to_bits());
    assert_eq!((m.y + m.height).to_bits(), (ROW_H * 2.0 - GAP_H).to_bits());
    assert_eq!((m.x + m.width).to_bits(), COL_W.to_bits());
}

#[test]
fn mark_never_exceeds_cluster_bottom() {
    let m = conflict_mark_rect(
        2,
        2,
        ConflictVariant::Rail,
        COL_W,
        ROW_H,
        GAP_H,
        1,
        ROW_H * 3.0 - GAP_H,
        CONFLICT_TOP_INSET_DEFAULT,
    );
    assert!(m.y + m.height <= ROW_H * 3.0 - GAP_H);
}

// ===== 形态不塌缩(clusterForm) =====
#[test]
fn form_survives_swap_when_no_hidden_course_remains() {
    assert_eq!(ConflictVariant::Rail, cluster_form("rail", None, false));
    assert_eq!(ConflictVariant::Stack, cluster_form("stack", None, false));
    assert_eq!(ConflictVariant::Fold, cluster_form("fold", None, true));
    assert_eq!(ConflictVariant::Stack, cluster_form("fold", None, false));
}

#[test]
fn form_prefers_engine_variant_when_hidden_exists() {
    assert_eq!(
        ConflictVariant::Fold,
        cluster_form("fold", Some(ConflictVariant::Fold), false)
    );
    assert_eq!(
        ConflictVariant::Stack,
        cluster_form("fold", Some(ConflictVariant::Stack), false)
    );
}

// ===== foldEligible = drawList 非空 && topLayer.size>=2(ConflictCard.kt:540-545) =====
// topLayer = chainGroups(cluster.courses).firstOrNull() — 与 override 无关(基线语义)。
#[test]
fn fold_eligible_requires_multi_member_first_chain_layer() {
    let strip = vec![c(1, 1, 1, 3), c(2, 1, 4, 3), c(3, 1, 1, 4)];
    let strip_laid = layout_cluster(
        &ConflictCluster {
            day: 1,
            courses: strip.clone(),
        },
        "fold",
        Some(1),
        Some(12),
        None,
    );
    assert!(fold_eligible(&strip_laid, &strip));
    // override 切到单课层不改变 topLayer(仍取 chainGroups 首层 {1-3,4-6}) → 仍 true
    let single_top = layout_cluster(
        &ConflictCluster {
            day: 1,
            courses: strip.clone(),
        },
        "fold",
        Some(3),
        Some(12),
        None,
    );
    assert!(fold_eligible(&single_top, &strip));
    // 经典完全重叠: 首层单课 → false
    let classic = vec![c(1, 1, 1, 3), c(2, 1, 1, 3)];
    let classic_laid = layout_cluster(
        &ConflictCluster {
            day: 1,
            courses: classic.clone(),
        },
        "fold",
        None,
        Some(12),
        None,
    );
    assert!(!fold_eligible(&classic_laid, &classic));
    assert!(!fold_eligible(&[], &[]));
}

// ===== N 徽标(conflictShowBadge) =====
#[test]
fn conflict_show_badge_two_layers_never_shows_even_with_hidden() {
    assert!(!conflict_show_badge(2, 1));
    assert!(conflict_show_badge(3, 1));
    assert!(!conflict_show_badge(3, 0));
}

// ===== v7.8 链组切顶后几何 =====
#[test]
fn stack_chain_group_member_when_lifted_anchors_top_left_and_shrinks() {
    let r = rect(1, 3, true, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    assert_eq!(r.x.to_bits(), 0.0f32.to_bits());
    assert_eq!(r.y.to_bits(), 0.0f32.to_bits());
    assert_eq!(r.width.to_bits(), 92.0f32.to_bits());
    assert_eq!(r.height.to_bits(), 162.0f32.to_bits());
    let r4 = rect(4, 3, true, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    assert_eq!(r4.x.to_bits(), 0.0f32.to_bits());
    assert_eq!(r4.y.to_bits(), 174.0f32.to_bits());
    assert_eq!(r4.width.to_bits(), 92.0f32.to_bits());
    assert_eq!(r4.height.to_bits(), 162.0f32.to_bits());
}

#[test]
fn stack_chain_group_member_when_at_bottom_anchors_bottom_right() {
    let r = rect(1, 3, false, ConflictVariant::Stack, 1, STACK_OFFSET_DP);
    assert_eq!(r.x.to_bits(), 8.0f32.to_bits());
    assert_eq!(r.y.to_bits(), 8.0f32.to_bits());
    assert_eq!(r.width.to_bits(), 92.0f32.to_bits());
    assert_eq!(r.height.to_bits(), 162.0f32.to_bits());
    assert_eq!((r.y + r.height).to_bits(), (ROW_H * 3.0 - GAP_H).to_bits());
}

#[test]
fn rail_chain_group_member_top_is_narrow_bottom_is_full_width() {
    let inset = CONFLICT_TOP_INSET_DEFAULT;
    let top = rect(1, 3, true, ConflictVariant::Rail, 1, inset);
    let bot = rect(1, 3, false, ConflictVariant::Rail, 1, inset);
    assert_eq!(top.width.to_bits(), 93.0f32.to_bits());
    assert_eq!(bot.width.to_bits(), COL_W.to_bits());
    assert_eq!(top.height.to_bits(), 170.0f32.to_bits());
    assert_eq!(bot.height.to_bits(), 170.0f32.to_bits());
}

#[test]
fn fold_card_geometry_full_size_regardless_of_layer() {
    let top_f = rect(1, 3, true, ConflictVariant::Fold, 1, STACK_OFFSET_DP);
    let bot_f = rect(1, 3, false, ConflictVariant::Fold, 1, STACK_OFFSET_DP);
    assert_eq!(top_f.x.to_bits(), 0.0f32.to_bits());
    assert_eq!(top_f.y.to_bits(), 0.0f32.to_bits());
    assert_eq!(top_f.width.to_bits(), 100.0f32.to_bits());
    assert_eq!(top_f.height.to_bits(), 170.0f32.to_bits());
    assert_eq!(bot_f.x.to_bits(), 0.0f32.to_bits());
    assert_eq!(bot_f.y.to_bits(), 0.0f32.to_bits());
    assert_eq!(bot_f.width.to_bits(), 100.0f32.to_bits());
    assert_eq!(bot_f.height.to_bits(), 170.0f32.to_bits());
}

// ===== foldSwitchHitArea(v7.10.16h/o) =====
#[test]
fn fold_switch_hit_area_fold_covers_flap_and_cutout_36dp() {
    let (w, h) = fold_switch_hit_area(ConflictVariant::Fold, 60.0, 120.0, FOLD_SIZE_DP);
    assert_eq!(w.to_bits(), 36.0f32.to_bits());
    assert_eq!(h.to_bits(), 36.0f32.to_bits());
}

#[test]
fn fold_switch_hit_area_non_fold_variants_are_not_tappable() {
    for variant in [
        ConflictVariant::Stack,
        ConflictVariant::Rail,
        ConflictVariant::None,
    ] {
        let (w, h) = fold_switch_hit_area(variant, 60.0, 120.0, FOLD_SIZE_DP);
        assert_eq!(w.to_bits(), 0.0f32.to_bits());
        assert_eq!(h.to_bits(), 0.0f32.to_bits());
    }
}

#[test]
fn fold_switch_hit_area_follows_user_fold_size_setting() {
    let (w, h) = fold_switch_hit_area(ConflictVariant::Fold, 100.0, 170.0, FOLD_SIZE_DP);
    assert_eq!(w.to_bits(), 36.0f32.to_bits());
    assert_eq!(h.to_bits(), 36.0f32.to_bits());
    let (w28, h28) = fold_switch_hit_area(ConflictVariant::Fold, 100.0, 170.0, 28.0);
    assert_eq!(w28.to_bits(), 48.0f32.to_bits());
    assert_eq!(h28.to_bits(), 48.0f32.to_bits());
    let (w8, _) = fold_switch_hit_area(ConflictVariant::Fold, 100.0, 170.0, 8.0);
    assert_eq!(w8.to_bits(), 28.0f32.to_bits());
    let (clamped, _) = fold_switch_hit_area(ConflictVariant::Fold, 30.0, 170.0, 28.0);
    assert_eq!(clamped.to_bits(), 30.0f32.to_bits());
    let (stack_w, _) = fold_switch_hit_area(ConflictVariant::Stack, 100.0, 170.0, 28.0);
    assert_eq!(stack_w.to_bits(), 0.0f32.to_bits());
}

#[test]
fn fold_switch_hit_area_clamped_to_card_bounds() {
    let (w, h) = fold_switch_hit_area(ConflictVariant::Fold, 20.0, 10.0, FOLD_SIZE_DP);
    assert_eq!(w.to_bits(), 10.0f32.to_bits());
    assert_eq!(h.to_bits(), 10.0f32.to_bits());
}

#[test]
fn fold_size_pref_and_range_constants_exist() {
    assert_eq!(CONFLICT_FOLD_SIZE_RANGE.0.to_bits(), 8.0f32.to_bits());
    assert_eq!(CONFLICT_FOLD_SIZE_RANGE.1.to_bits(), 28.0f32.to_bits());
    assert_eq!(CONFLICT_FOLD_SIZE_DEFAULT.to_bits(), 16.0f32.to_bits());
}

// ==================== ConflictFoldSwitchEndStateTest.kt ====================

fn strip_cluster() -> ConflictCluster {
    ConflictCluster {
        day: 1,
        courses: vec![c(1, 1, 1, 3), c(2, 1, 4, 3), c(3, 1, 1, 4)],
    }
}

fn fold_laid(
    top_override: Option<i64>,
) -> Vec<sleepy_app::screens::schedule::conflict::LaidOutCourse> {
    layout_cluster(&strip_cluster(), "fold", top_override, Some(12), None)
}

#[test]
fn fold_end_state_sunk_chain_members_hidden_so_dash_outline_covers_them() {
    let laid = fold_laid(Some(3));
    let by_id = |id: i64| laid.iter().find(|l| l.course.id == id).unwrap();
    assert!(by_id(2).hidden);
    assert!(by_id(1).hidden);
    assert_eq!(ConflictVariant::Fold, by_id(1).variant);
    assert_eq!(ConflictVariant::Fold, by_id(2).variant);
    let order = overlay_mark_order(&fold_laid(Some(3)));
    let mut marks: Vec<i64> = order
        .iter()
        .filter_map(|it| match it {
            CourseDrawItem::Mark {
                hidden_course_id, ..
            } => Some(*hidden_course_id),
            _ => None,
        })
        .collect();
    marks.sort();
    assert_eq!(vec![1, 2], marks);
}

#[test]
fn fold_switch_hit_area_available_whenever_next_layer_exists_regardless_of_strip_active() {
    let end_state = fold_laid(Some(3));
    let strip_state = fold_laid(Some(1));
    assert_eq!(2, chain_groups(&strip_cluster().courses).len());
    assert!(end_state.iter().any(|l| l.z_rank == 0));
    assert!(strip_state.iter().any(|l| l.z_rank == 0 && l.chain_front));
}

#[test]
fn stack_style_sunk_chain_members_stay_real_cards_not_hidden() {
    let laid = layout_cluster(&strip_cluster(), "stack", Some(3), Some(12), None);
    let by_id = |id: i64| laid.iter().find(|l| l.course.id == id).unwrap();
    assert!(!by_id(1).hidden);
    assert!(!by_id(2).hidden);
    assert_eq!(ConflictVariant::None, by_id(1).variant);
}

#[test]
fn fold_strip_state_unchanged_when_strip_on_top() {
    let laid = fold_laid(Some(1));
    let by_id = |id: i64| laid.iter().find(|l| l.course.id == id).unwrap();
    assert!(!by_id(1).hidden);
    assert!(!by_id(2).hidden);
}

#[test]
fn fold_partial_overlap_pair_both_directions_hidden_with_real_switch_target() {
    let cluster = ConflictCluster {
        day: 3,
        courses: vec![c(20, 3, 1, 3), c(21, 3, 2, 4)],
    };
    let default = layout_cluster(&cluster, "fold", None, Some(12), None);
    let d_by = |id: i64| default.iter().find(|l| l.course.id == id).unwrap();
    assert!(!d_by(21).hidden);
    assert!(d_by(20).hidden);
    assert_eq!(ConflictVariant::Fold, d_by(20).variant);

    let switched = layout_cluster(&cluster, "fold", Some(20), Some(12), None);
    let s_by = |id: i64| switched.iter().find(|l| l.course.id == id).unwrap();
    assert!(!s_by(20).hidden);
    assert!(s_by(21).hidden);
    assert_eq!(ConflictVariant::Fold, s_by(21).variant);

    let marks_of = |laid: &[sleepy_app::screens::schedule::conflict::LaidOutCourse]| -> Vec<i64> {
        overlay_mark_order(laid)
            .iter()
            .filter_map(|it| match it {
                CourseDrawItem::Mark {
                    hidden_course_id, ..
                } => Some(*hidden_course_id),
                _ => None,
            })
            .collect()
    };
    assert_eq!(vec![20], marks_of(&default));
    assert_eq!(vec![21], marks_of(&switched));
}

#[test]
fn fold_partial_overlap_chain_of_three_every_non_front_layer_hidden() {
    let cluster = ConflictCluster {
        day: 4,
        courses: vec![c(30, 4, 1, 3), c(31, 4, 2, 4), c(32, 4, 3, 5)],
    };
    assert_eq!(3, chain_groups(&cluster.courses).len());
    let laid = layout_cluster(&cluster, "fold", None, Some(12), None);
    let by = |id: i64| laid.iter().find(|l| l.course.id == id).unwrap();
    assert!(!by(32).hidden);
    assert!(by(30).hidden);
    assert!(by(31).hidden);
    assert_eq!(ConflictVariant::Fold, by(30).variant);
    assert_eq!(ConflictVariant::Fold, by(31).variant);
    let mid = layout_cluster(&cluster, "fold", Some(31), Some(12), None);
    let m_by = |id: i64| mid.iter().find(|l| l.course.id == id).unwrap();
    assert!(!m_by(31).hidden);
    assert!(m_by(30).hidden);
    assert!(m_by(32).hidden);
}

#[test]
fn fold_classic_pair_overlapped_hidden_semantics_unchanged() {
    let cluster = ConflictCluster {
        day: 2,
        courses: vec![c(10, 2, 1, 3), c(11, 2, 1, 3)],
    };
    let laid = layout_cluster(&cluster, "fold", None, Some(12), None);
    let by = |id: i64| laid.iter().find(|l| l.course.id == id).unwrap();
    assert!(!by(10).hidden);
    assert!(by(11).hidden);
    assert_eq!(ConflictVariant::Fold, by(11).variant);
}
