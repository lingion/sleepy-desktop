//! screens-1 header: PeriodHeaderFormatter(Test) / PeriodHeaderLayoutModel(Test) /
//! PeriodHeaderCellContent 纯决策面(threeLineWidthDp 投影/legacy dash 轴/union 垂直/
//! hideTime 单行/三行守卫/ink union 居中) 逐条直译。基线 b356e2349。
//!
//! 移植边界(报告记录): TextMeasurer 实测宽/高由调用方注入(metrics/row ink),
//! 本层只做几何决策; Compose 渲染(字号 style/offset/clip)不移植。

use sleepy_app::screens::schedule::header::{
    adaptive_card_height_px, adaptive_font_compute, adaptive_font_for_column,
    adaptive_font_for_preview, clamp_hanging, header_label_text, hide_time_font_scale,
    ink_union_placement, legacy_axis_x, legacy_centered_column_px, legacy_column_vertical_fit,
    legacy_column_width_dp, legacy_dash_column_px, legacy_line_width_dp, legacy_row_offsets,
    legacy_time_width_dp, legacy_vertical_fit, normalize_header_layout, normalize_time_alignment,
    period_full_label, period_label, period_range, solve_column_placement, solve_placement,
    three_line_guard_scale, three_line_width_dp, AdaptiveFont, LegacyDashRowInk,
    PeriodHeaderMetrics, RowConstraint, BASE_LABEL_SP, BASE_TIME_SP, MAX_LABEL_SP, MAX_TIME_SP,
    MIN_LABEL_SP, MIN_TIME_SP, PERIOD_HEADER_CARD_PAD_DP,
};
use sleepy_core::prefs::keys::{
    KEY_PERIOD_HEADER_HANGING, KEY_PERIOD_HEADER_HIDE_TIME, KEY_PERIOD_HEADER_LAYOUT,
    KEY_PERIOD_HEADER_SHOW_X, KEY_PERIOD_HEADER_STYLE, KEY_PERIOD_HEADER_TIME_ALIGNMENT,
};

fn bits_eq(a: f32, b: f32) {
    assert_eq!(a.to_bits(), b.to_bits(), "{a} != {b} (bit equality)");
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.001, "{a} != {b}");
}

// ===== PeriodHeaderFormatter(Test) =====

#[test]
fn formatter_five_styles_produce_distinct_labels() {
    let labels: std::collections::HashSet<String> =
        ["arabic", "chinese", "financial", "circled", "roman"]
            .iter()
            .map(|s| period_label(1, s))
            .collect();
    assert_eq!(5, labels.len());
    assert_ne!("1", period_label(1, "chinese"));
}

#[test]
fn formatter_style_tables_cover_nodes_1_to_16() {
    assert_eq!("1", period_label(1, "arabic"));
    assert_eq!("16", period_label(16, "arabic"));
    assert_eq!("一", period_label(1, "chinese"));
    assert_eq!("十二", period_label(12, "chinese"));
    assert_eq!("壹", period_label(1, "financial"));
    assert_eq!("拾贰", period_label(12, "financial"));
    assert_eq!("①", period_label(1, "circled"));
    assert_eq!("⑫", period_label(12, "circled"));
    assert_eq!("Ⅰ", period_label(1, "roman"));
    assert_eq!("Ⅻ", period_label(12, "roman"));
}

#[test]
fn formatter_out_of_table_nodes_fall_back_to_arabic() {
    assert_eq!("17", period_label(17, "chinese"));
    assert_eq!("0", period_label(0, "financial"));
    assert_eq!("20", period_label(20, "circled"));
}

#[test]
fn formatter_roman_uses_subtractive_glyphs_up_to_39() {
    // 基线缺陷按实码保留: 13..39 走贪心 values 表(10/9/5/4/1), 无 3 的字形 —
    // 13 = Ⅹ+Ⅰ+Ⅰ+Ⅰ(非紧凑 ⅩⅢ); 4/9 有减法字形, 14/19/24/39 正常。
    assert_eq!("ⅩⅠⅠⅠ", period_label(13, "roman"));
    assert_eq!("ⅩⅣ", period_label(14, "roman"));
    assert_eq!("ⅩⅨ", period_label(19, "roman"));
    assert_eq!("ⅩⅩⅣ", period_label(24, "roman"));
    assert_eq!("ⅩⅩⅩⅨ", period_label(39, "roman"));
    // 超出 1..39 → 数字回落
    assert_eq!("40", period_label(40, "roman"));
    assert_eq!("0", period_label(0, "roman"));
}

#[test]
fn formatter_range_keeps_multi_period_labels_on_one_line() {
    assert_eq!("1-2节", period_range(1, 2, "arabic"));
    assert_eq!("一-二", period_range(1, 2, "chinese"));
    assert_eq!("Ⅰ-Ⅱ", period_range(1, 2, "roman"));
}

#[test]
fn formatter_single_period_range_does_not_create_a_range() {
    assert_eq!("12", period_range(12, 12, "arabic"));
    assert_eq!("十二", period_range(12, 12, "chinese"));
}

#[test]
fn formatter_full_label_replaces_x_with_the_selected_style() {
    assert_eq!("第12节", period_full_label(12, "arabic"));
    assert_eq!("第十二节", period_full_label(12, "chinese"));
    assert_eq!("第拾贰节", period_full_label(12, "financial"));
    assert_eq!("第⑫节", period_full_label(12, "circled"));
    assert_eq!("第Ⅻ节", period_full_label(12, "roman"));
}

#[test]
fn header_label_uses_full_label_only_for_single_node_with_show_x() {
    assert_eq!("第3节", header_label_text(3, 3, "arabic", true));
    assert_eq!("3", header_label_text(3, 3, "arabic", false));
    assert_eq!("3-4节", header_label_text(3, 4, "arabic", true));
}

// ===== prefs 键与归一(AppPrefs.kt:153-158/941-996) =====

#[test]
fn period_header_pref_key_literals_are_locked() {
    assert_eq!("period_header_layout", KEY_PERIOD_HEADER_LAYOUT);
    assert_eq!("period_header_style", KEY_PERIOD_HEADER_STYLE);
    assert_eq!("period_header_hanging", KEY_PERIOD_HEADER_HANGING);
    assert_eq!("period_header_show_x", KEY_PERIOD_HEADER_SHOW_X);
    assert_eq!("period_header_hide_time", KEY_PERIOD_HEADER_HIDE_TIME);
    assert_eq!(
        "period_header_time_alignment",
        KEY_PERIOD_HEADER_TIME_ALIGNMENT
    );
}

#[test]
fn layout_normalizes_vertical_alias_to_three_line_else_legacy() {
    assert_eq!("three_line", normalize_header_layout("three_line"));
    assert_eq!("three_line", normalize_header_layout("vertical"));
    assert_eq!("legacy", normalize_header_layout("legacy"));
    assert_eq!("legacy", normalize_header_layout("whatever"));
}

#[test]
fn time_alignment_normalizes_to_center_or_dash() {
    assert_eq!("center", normalize_time_alignment("center"));
    assert_eq!("dash", normalize_time_alignment("dash"));
    assert_eq!("dash", normalize_time_alignment("CENTER"));
    assert_eq!("dash", normalize_time_alignment(""));
}

#[test]
fn hanging_clamps_to_minus_one_plus_one() {
    bits_eq(-1.0, clamp_hanging(-3.0));
    bits_eq(1.0, clamp_hanging(2.5));
    bits_eq(0.5, clamp_hanging(0.5));
    bits_eq(0.0, clamp_hanging(0.0));
}

// ===== PeriodHeaderMetrics / solvePlacement(LayoutModelTest) =====

fn metrics() -> PeriodHeaderMetrics {
    PeriodHeaderMetrics {
        start_width: 40.0,
        end_width: 36.0,
        label_width: 28.0,
        show_x: false,
    }
}

#[test]
fn left_endpoint_uses_actual_outer_rectangle() {
    let p = solve_placement(&metrics(), -1.0);
    near(68.0, p.content_width);
    near(28.0, p.time_base_left);
    near(0.0, p.label_left);
}

#[test]
fn right_endpoint_uses_actual_outer_rectangle() {
    let p = solve_placement(&metrics(), 1.0);
    near(68.0, p.content_width);
    near(0.0, p.time_base_left);
    near(40.0, p.label_left);
}

#[test]
fn current_rectangle_contains_time_rows_and_label() {
    let m = metrics();
    for u in [-1.0f32, 0.0, 1.0] {
        let p = solve_placement(&m, u);
        assert!(p.time_base_left >= -0.001);
        assert!(p.time_base_left + m.time_max() <= p.content_width + 0.001);
        assert!(p.label_left >= -0.001);
        assert!(p.label_left + m.label_width <= p.content_width + 0.001);
    }
}

#[test]
fn three_w_is_motion_range_not_card_width() {
    let m = metrics();
    near(120.0, m.track_width());
    assert!(m.ink_width(-1.0) < m.track_width());
    assert!(m.ink_width(1.0) < m.track_width());
}

#[test]
fn label_reference_moves_with_endpoint_edges() {
    let m = metrics();
    let left = solve_placement(&m, -1.0);
    let right = solve_placement(&m, 1.0);
    near(m.label_width, left.time_base_left);
    near(m.time_max(), right.label_left);
}

#[test]
fn zero_hanging_centers_label_on_time_block_center() {
    // u=0: rawLabelLeft = -28 + 0.5×68 = 6; 标签中心 6+14=20 = timeMax/2。
    let p = solve_placement(&metrics(), 0.0);
    near(6.0, p.label_left);
    near(20.0, p.label_left + 14.0);
}

// ===== solveColumnPlacement(PeriodHeaderColumnUniformPlacementTest) =====

fn wide_row() -> PeriodHeaderMetrics {
    PeriodHeaderMetrics {
        start_width: 34.0,
        end_width: 34.0,
        label_width: 60.0,
        show_x: false,
    }
}

fn narrow_row() -> PeriodHeaderMetrics {
    PeriodHeaderMetrics {
        start_width: 30.0,
        end_width: 30.0,
        label_width: 16.0,
        show_x: false,
    }
}

#[test]
fn all_rows_share_the_widest_row_card_width() {
    let placements = solve_column_placement(&[wide_row(), narrow_row()], 0.0);
    assert_eq!(2, placements.len());
    near(placements[0].content_width, placements[1].content_width);
    near(60.0, placements[0].content_width);
}

#[test]
fn widest_row_placement_unchanged_from_per_row_solution() {
    let placements = solve_column_placement(&[wide_row(), narrow_row()], 0.0);
    let alone = solve_placement(&wide_row(), 0.0);
    near(alone.time_base_left, placements[0].time_base_left);
    near(alone.label_left, placements[0].label_left);
    near(alone.content_width, placements[0].content_width);
}

#[test]
fn every_row_element_midpoints_align_to_widest_row() {
    let placements = solve_column_placement(&[wide_row(), narrow_row()], 0.0);
    let base = &placements[0];
    let other = &placements[1];
    near(base.time_base_left + 17.0, other.time_base_left + 15.0);
    near(base.label_left + 30.0, other.label_left + 8.0);
    // 黄金值: 基准 timeMid=30, labelMid=30 → 窄行 timeBaseLeft=15, labelLeft=22。
    near(15.0, other.time_base_left);
    near(22.0, other.label_left);
}

#[test]
fn staggered_relationship_is_preserved_not_flattened_to_center() {
    let placements = solve_column_placement(&[wide_row(), narrow_row()], -1.0);
    let base = &placements[0];
    let other = &placements[1];
    let base_time_mid = base.time_base_left + 17.0;
    let base_label_mid = base.label_left + 30.0;
    let other_time_mid = other.time_base_left + 15.0;
    let other_label_mid = other.label_left + 8.0;
    assert!(base_label_mid < base_time_mid);
    assert!(other_label_mid < other_time_mid);
    near(base_time_mid, other_time_mid);
    near(base_label_mid, other_label_mid);
}

#[test]
fn empty_column_returns_empty_list() {
    assert!(solve_column_placement(&[], 0.0).is_empty());
}

#[test]
fn single_row_degenerates_to_per_row_placement() {
    let placements = solve_column_placement(&[narrow_row()], 0.0);
    let alone = solve_placement(&narrow_row(), 0.0);
    near(alone.time_base_left, placements[0].time_base_left);
    near(alone.label_left, placements[0].label_left);
    near(alone.content_width, placements[0].content_width);
}

// ===== PeriodHeaderAdaptiveFont(PeriodHeaderAdaptiveFontTest) =====

#[test]
fn adaptive_font_readable_bounds_are_locked() {
    bits_eq(16.0, MAX_LABEL_SP);
    bits_eq(14.0, MAX_TIME_SP);
    bits_eq(11.0, MIN_LABEL_SP);
    bits_eq(10.0, MIN_TIME_SP);
    bits_eq(12.0, BASE_LABEL_SP);
    bits_eq(11.0, BASE_TIME_SP);
    bits_eq(3.0, PERIOD_HEADER_CARD_PAD_DP);
}

#[test]
fn preview_and_grid_use_the_same_font_for_the_same_card() {
    let preview = adaptive_font_for_preview(240.0, 52.0);
    let grid = adaptive_font_for_column(
        240.0,
        52.0,
        &[RowConstraint {
            ink_width_sp: 86.0,
            time_max_width_sp: 58.0,
            label_width_sp: 72.0,
        }],
    );
    near(preview.time_size, grid.time_size);
    near(preview.label_size, grid.label_size);
}

#[test]
fn standard_card_52dp_size_is_exact_fit_not_comfortable_bound() {
    let v = adaptive_font_compute(240.0, 52.0, 86.0, 58.0, 72.0);
    near((52.0 + 2.5) / 3.75, v.label_size);
    near(v.label_size - 1.0, v.time_size);
}

#[test]
fn widget_card_44dp_fits_three_rows_exactly() {
    let v = adaptive_font_compute(200.0, 44.0, 80.0, 56.0, 60.0);
    near((44.0 + 2.5) / 3.75, v.label_size);
    near(v.label_size - 1.0, v.time_size);
}

#[test]
fn mid_card_39dp_uses_proportional_size_not_clamped() {
    let v = adaptive_font_compute(100.0, 39.0, 60.0, 30.0, 36.0);
    near((39.0 + 2.5) / 3.75, v.label_size);
    near(v.label_size - 1.0, v.time_size);
}

#[test]
fn tiny_card_30dp_prefers_no_overlap_over_minimum_size() {
    let v = adaptive_font_compute(60.0, 30.0, 40.0, 18.0, 24.0);
    near((30.0 + 2.5) / 3.75, v.label_size);
    assert!(v.label_size < 11.0);
}

#[test]
fn extreme_tiny_card_shrinks_proportionally_not_floored() {
    let v = adaptive_font_compute(30.0, 18.0, 24.0, 12.0, 16.0);
    assert!(v.label_size < 11.0);
    assert!(v.label_size > 5.0);
}

#[test]
fn three_rows_never_overlap_for_any_card_height() {
    for h in [
        14.0f32, 18.0, 22.0, 26.0, 30.0, 36.0, 44.0, 52.0, 60.0, 80.0, 96.0,
    ] {
        let v = adaptive_font_compute(200.0, h, 0.0, 0.0, 0.0);
        let occupied = v.time_size * 2.5 + v.label_size * 1.25;
        assert!(occupied <= h + 0.001, "h={h}: occupied={occupied}");
    }
}

#[test]
fn width_shrink_also_preserves_no_overlap() {
    let v = adaptive_font_compute(20.0, 30.0, 80.0, 40.0, 60.0);
    let occupied = v.time_size * 2.5 + v.label_size * 1.25;
    assert!(occupied <= 30.001);
}

#[test]
fn font_shrinks_when_ink_exceeds_card_width() {
    let v = adaptive_font_compute(20.0, 52.0, 80.0, 40.0, 60.0);
    let unscaled = adaptive_font_compute(200.0, 52.0, 80.0, 40.0, 60.0);
    assert!(v.label_size < unscaled.label_size);
    assert!(v.time_size < unscaled.time_size);
    // 墨迹按字号比投影: projectedInk = 80×(14.5333/12), scale = 20/projectedInk。
    let cap = (52.0f32 + 2.5) / 3.75;
    let projected = 80.0 * (cap / 12.0);
    near(cap * (20.0 / projected), v.label_size);
}

#[test]
fn label_size_is_always_larger_than_time_size() {
    for h in [36.0f32, 44.0, 52.0, 60.0] {
        let v = adaptive_font_compute(200.0, h, 80.0, 50.0, 60.0);
        assert!(v.label_size > v.time_size, "h={h}");
        assert!(v.label_size - v.time_size <= 2.01, "h={h}");
    }
}

#[test]
fn preview_skips_ink_guard_keeping_baseline() {
    let v = adaptive_font_for_preview(240.0, 52.0);
    near((52.0 + 2.5) / 3.75, v.label_size);
    near((52.0 + 2.5) / 3.75 - 1.0, v.time_size);
}

#[test]
fn column_picks_widest_row_to_decide_label_size() {
    let shared = adaptive_font_for_column(
        240.0,
        52.0,
        &[
            RowConstraint {
                ink_width_sp: 80.0,
                time_max_width_sp: 58.0,
                label_width_sp: 72.0,
            },
            RowConstraint {
                ink_width_sp: 120.0,
                time_max_width_sp: 58.0,
                label_width_sp: 90.0,
            },
        ],
    );
    let widest = adaptive_font_compute(240.0, 52.0, 120.0, 58.0, 90.0);
    near(widest.time_size, shared.time_size);
    near(widest.label_size, shared.label_size);
}

#[test]
fn empty_column_font_falls_back_to_preview_formula() {
    let empty = adaptive_font_for_column(240.0, 52.0, &[]);
    let preview = adaptive_font_for_preview(240.0, 52.0);
    near(preview.label_size, empty.label_size);
    near(preview.time_size, empty.time_size);
}

#[test]
fn line_height_sp_is_max_of_box_and_gradient() {
    let f = AdaptiveFont {
        time_size: 14.0,
        label_size: 16.0,
    };
    // max(14×1.25, 14+1) = max(17.5, 15) = 17.5
    near(17.5, f.line_height_sp());
    let small = AdaptiveFont {
        time_size: 2.0,
        label_size: 3.0,
    };
    // max(2.5, 3) = 3
    near(3.0, small.line_height_sp());
}

#[test]
fn adaptive_card_height_is_three_rows_with_18_floor() {
    near(168.0, adaptive_card_height_px(56.0));
    near(18.0, adaptive_card_height_px(4.0));
    near(18.0, adaptive_card_height_px(6.0));
}

// ===== legacyColumnWidthDp =====

#[test]
fn legacy_column_width_is_the_widest_measured_row() {
    near(52.0, legacy_column_width_dp(&[48.0, 52.0, 45.0]));
    bits_eq(0.0, legacy_column_width_dp(&[]));
}

// ===== legacyDashColumnPx(LegacyDashColumnGeometryTest) =====

fn row_a() -> LegacyDashRowInk {
    LegacyDashRowInk {
        label_px: 16.0,
        time_left_px: 30.0,
        dash_px: 0.0,
        time_right_px: 30.0,
        label_height_px: 0.0,
        time_height_px: 0.0,
    }
}

fn row_b() -> LegacyDashRowInk {
    LegacyDashRowInk {
        label_px: 80.0,
        time_left_px: 20.0,
        dash_px: 0.0,
        time_right_px: 45.0,
        label_height_px: 0.0,
        time_height_px: 0.0,
    }
}

#[test]
fn every_row_dash_falls_on_shared_dash_center() {
    let rows = [row_a(), row_b()];
    let g = legacy_dash_column_px(&rows, 3.0);
    for (i, row) in rows.iter().enumerate() {
        near(
            g.dash_center_x,
            g.placements[i].time_left + row.time_left_px + row.dash_px / 2.0,
        );
    }
}

#[test]
fn label_centers_on_shared_dash_axis() {
    let rows = [row_a(), row_b()];
    let g = legacy_dash_column_px(&rows, 3.0);
    for (i, row) in rows.iter().enumerate() {
        near(
            g.dash_center_x,
            g.placements[i].label_left + row.label_px / 2.0,
        );
    }
}

#[test]
fn widest_row_keeps_padding_margin_on_both_sides() {
    let rows = [row_a(), row_b()];
    let g = legacy_dash_column_px(&rows, 3.0);
    near(3.0 + 40.0, g.dash_center_x);
    near(40.0 + 45.0 + 6.0, g.column_width_px);
    near(3.0, g.placements[1].label_left);
    near(
        g.column_width_px - 3.0,
        g.dash_center_x + rows[1].dash_px + rows[1].time_right_px,
    );
}

#[test]
fn all_ink_stays_inside_column() {
    let rows = [row_a(), row_b()];
    let g = legacy_dash_column_px(&rows, 3.0);
    for (i, row) in rows.iter().enumerate() {
        let p = &g.placements[i];
        assert!(p.label_left >= -0.001);
        assert!(p.time_left >= -0.001);
        assert!(p.label_left + row.label_px <= g.column_width_px + 0.001);
        assert!(p.time_left + row.time_left_px + row.time_right_px <= g.column_width_px + 0.001);
    }
}

#[test]
fn empty_dash_column_returns_zero_geometry() {
    let g = legacy_dash_column_px(&[], 3.0);
    bits_eq(0.0, g.column_width_px);
    assert!(g.placements.is_empty());
}

#[test]
fn column_width_accommodates_full_time_string_including_dash() {
    let rows = [
        LegacyDashRowInk {
            label_px: 16.0,
            time_left_px: 30.0,
            dash_px: 6.0,
            time_right_px: 30.0,
            label_height_px: 0.0,
            time_height_px: 0.0,
        },
        LegacyDashRowInk {
            label_px: 60.0,
            time_left_px: 32.0,
            dash_px: 6.0,
            time_right_px: 45.0,
            label_height_px: 0.0,
            time_height_px: 0.0,
        },
    ];
    let g = legacy_dash_column_px(&rows, 3.0);
    near(3.0 + 35.0, g.dash_center_x);
    near(35.0 + 48.0 + 6.0, g.column_width_px);
    for (i, row) in rows.iter().enumerate() {
        near(
            g.dash_center_x,
            g.placements[i].time_left + row.time_left_px + row.dash_px / 2.0,
        );
    }
    let p = &g.placements[1];
    let full_right = p.time_left + rows[1].time_left_px + rows[1].dash_px + rows[1].time_right_px;
    assert!(full_right <= g.column_width_px + 0.001);
}

// ===== legacyCenteredColumnPx(LegacyCenteredColumnTest) =====

#[test]
fn centers_complete_time_range_and_period_label_on_same_axis() {
    let rows = [
        LegacyDashRowInk {
            label_px: 20.0,
            time_left_px: 30.0,
            dash_px: 6.0,
            time_right_px: 36.0,
            label_height_px: 0.0,
            time_height_px: 0.0,
        },
        LegacyDashRowInk {
            label_px: 54.0,
            time_left_px: 32.0,
            dash_px: 6.0,
            time_right_px: 30.0,
            label_height_px: 0.0,
            time_height_px: 0.0,
        },
    ];
    let g = legacy_centered_column_px(&rows, 4.0);
    near(g.column_width_px / 2.0, g.dash_center_x);
    for (i, row) in rows.iter().enumerate() {
        let p = &g.placements[i];
        near(g.dash_center_x, p.label_left + row.label_px / 2.0);
        near(
            g.dash_center_x,
            p.time_left + (row.time_left_px + row.dash_px + row.time_right_px) / 2.0,
        );
    }
    // halfExtent = max(10, 36, 27, 34) = 36 → center 40, width 80。
    near(40.0, g.dash_center_x);
    near(80.0, g.column_width_px);
}

#[test]
fn empty_centered_column_returns_zero_geometry() {
    let g = legacy_centered_column_px(&[], 4.0);
    bits_eq(0.0, g.column_width_px);
    assert!(g.placements.is_empty());
}

// ===== legacyVerticalFit / legacyColumnVerticalFit(LegacyDashVerticalFitTest) =====

fn vrow() -> LegacyDashRowInk {
    LegacyDashRowInk {
        label_px: 20.0,
        time_left_px: 30.0,
        dash_px: 6.0,
        time_right_px: 30.0,
        label_height_px: 14.0,
        time_height_px: 13.0,
    }
}

#[test]
fn tall_card_centers_union_vertically() {
    let fit = legacy_vertical_fit(&vrow(), 54.0, 0.6);
    near(13.5, fit.label_top_px);
    near(13.5 + 14.0, fit.time_top_px);
    near(1.0, fit.font_scale);
}

#[test]
fn short_card_shrinks_both_lines_by_same_factor() {
    let fit = legacy_vertical_fit(&vrow(), 20.0, 0.6);
    near(0.0, fit.label_top_px);
    near(14.0 * (20.0 / 27.0), fit.time_top_px);
    near(20.0 / 27.0, fit.font_scale);
}

#[test]
fn vertical_fit_floors_scale_at_min_scale() {
    // cardH 5, union 27 → 5/27 < 0.6 → 钳 0.6, 底部溢出由 minScale 接住。
    let fit = legacy_vertical_fit(&vrow(), 5.0, 0.6);
    near(0.6, fit.font_scale);
    near(0.0, fit.label_top_px);
    near(14.0 * 0.6, fit.time_top_px);
}

#[test]
fn vertical_fit_degrades_to_width_when_heights_unmeasured() {
    // 高度 0 → labelH=labelPx=20, timeH=30+6+30=66 → union 86。
    let row = LegacyDashRowInk {
        label_height_px: 0.0,
        time_height_px: 0.0,
        ..vrow()
    };
    let fit = legacy_vertical_fit(&row, 86.0, 0.6);
    near(1.0, fit.font_scale);
    near(0.0, fit.label_top_px);
    near(20.0, fit.time_top_px);
}

#[test]
fn vertical_fit_zero_inputs_return_identity() {
    let fit = legacy_vertical_fit(&vrow(), 0.0, 0.6);
    near(1.0, fit.font_scale);
    near(0.0, fit.label_top_px);
    near(0.0, fit.time_top_px);
}

#[test]
fn column_uses_widest_row_for_scale() {
    let rows = [
        vrow(),
        LegacyDashRowInk {
            label_px: 80.0,
            ..vrow()
        },
    ];
    let col = legacy_column_vertical_fit(&rows, 27.0, 0.6, 0.0);
    near(1.0, col.font_scale);
    near(0.0, col.label_top_px);
}

#[test]
fn column_shrinks_to_tightest_row() {
    let rows = [
        vrow(),
        LegacyDashRowInk {
            label_px: 80.0,
            ..vrow()
        },
    ];
    let col = legacy_column_vertical_fit(&rows, 20.0, 0.6, 0.0);
    near(20.0 / 27.0, col.font_scale);
}

#[test]
fn row_gap_holds_when_card_fits() {
    let col = legacy_column_vertical_fit(&[vrow()], 54.0, 0.6, 4.0);
    near(1.0, col.font_scale);
    near(11.5, col.label_top_px);
    near(11.5 + 14.0 + 4.0, col.time_top_px);
}

#[test]
fn row_gap_shrinks_before_text_when_card_tight() {
    let col = legacy_column_vertical_fit(&[vrow()], 30.0, 0.6, 4.0);
    near(1.0, col.font_scale);
    near(0.0, col.label_top_px);
    near(0.0 + 14.0 + 3.0, col.time_top_px);
}

#[test]
fn row_gap_zero_when_card_too_short_even_after_gap_shrink() {
    let col = legacy_column_vertical_fit(&[vrow()], 20.0, 0.6, 4.0);
    near(20.0 / 27.0, col.font_scale);
    near(0.0, col.label_top_px);
    near(14.0 * (20.0 / 27.0), col.time_top_px);
}

#[test]
fn empty_column_vertical_fit_returns_identity() {
    let col = legacy_column_vertical_fit(&[], 54.0, 0.6, 4.0);
    near(1.0, col.font_scale);
    near(0.0, col.label_top_px);
    near(0.0, col.time_top_px);
}

// ===== 宽度公式(PeriodHeaderCellContent:68-176, 测量值注入) =====

#[test]
fn three_line_width_projects_ink_to_target_font_and_adds_double_pad() {
    // metrics(40,36,28) u=0 → inkWidth: raw=6, left=0, right=max(40,34)=40 → 40。
    // 投影 16/12 → 40×4/3; density=1 → dp 同值; + 2×3×scale。
    let rows = [metrics()];
    let w = three_line_width_dp(&rows, 0.0, 16.0, 1.0, 1.0);
    near(40.0 * (16.0 / 12.0) + 6.0, w);
    // scale=2: pad 项 ×2。
    let w2 = three_line_width_dp(&rows, 0.0, 16.0, 2.0, 1.0);
    near(40.0 * (16.0 / 12.0) + 12.0, w2);
}

#[test]
fn three_line_width_takes_widest_row_envelope() {
    let rows = [metrics(), wide_row()];
    // wide u=0: raw=-13, left=-13, right=47 → ink 60 → 60×4/3+6。
    let w = three_line_width_dp(&rows, 0.0, 16.0, 1.0, 1.0);
    near(60.0 * (16.0 / 12.0) + 6.0, w);
}

#[test]
fn three_line_width_empty_rows_only_pad() {
    near(6.0, three_line_width_dp(&[], 0.0, 16.0, 1.0, 1.0));
}

#[test]
fn legacy_line_width_uses_dash_column_plus_double_pad() {
    let rows = [row_a(), row_b()];
    // dash 列宽 85(pad 0) → +6。
    let w = legacy_line_width_dp(&rows, 1.0, 1.0);
    near(85.0 + 6.0, w);
}

#[test]
fn legacy_time_width_hide_time_collapses_to_label_with_36_floor() {
    let rows = [row_a(), row_b()];
    // hideTime: max label 80 → 80+6=86 > 36。
    near(
        86.0,
        legacy_time_width_dp(&[16.0, 80.0], &rows, 1.0, 1.0, true, false),
    );
    // 短标签 → 36×scale 下限。
    near(
        36.0,
        legacy_time_width_dp(&[10.0], &rows, 1.0, 1.0, true, false),
    );
    near(
        72.0,
        legacy_time_width_dp(&[10.0], &rows, 2.0, 1.0, true, false),
    );
}

#[test]
fn legacy_time_width_center_time_uses_centered_column() {
    let rows = [row_a(), row_b()];
    // centered: halfExtent = max(8,30,40,32.5)=40 → width 80 → +6。
    near(
        86.0,
        legacy_time_width_dp(&[16.0, 80.0], &rows, 1.0, 1.0, false, true),
    );
    // dash 模式走 legacyLineWidthDp。
    near(
        91.0,
        legacy_time_width_dp(&[16.0, 80.0], &rows, 1.0, 1.0, false, false),
    );
}

// ===== 三行守卫 / hideTime 单行 / ink union(CellContent 决策面) =====

#[test]
fn three_line_guard_scales_font_only_when_rows_overflow() {
    bits_eq(1.0, three_line_guard_scale(100.0, 90.0));
    bits_eq(1.0, three_line_guard_scale(100.0, 100.0));
    near(0.5, three_line_guard_scale(50.0, 100.0));
    // 非法输入不缩。
    bits_eq(1.0, three_line_guard_scale(0.0, 100.0));
    bits_eq(1.0, three_line_guard_scale(100.0, 0.0));
}

#[test]
fn hide_time_font_scale_clamps_at_06_only_in_shrink_window() {
    // cardH ∈ [1, labelH) 才缩; 否则 1。
    bits_eq(1.0, hide_time_font_scale(40.0, 20.0));
    bits_eq(1.0, hide_time_font_scale(20.0, 20.0));
    near(0.75, hide_time_font_scale(15.0, 20.0));
    near(0.6, hide_time_font_scale(5.0, 20.0));
    bits_eq(1.0, hide_time_font_scale(0.5, 20.0));
    bits_eq(1.0, hide_time_font_scale(10.0, 0.0));
}

#[test]
fn ink_union_recenters_offsets_and_clamps_width() {
    // placement: timeBaseLeft 28, labelLeft 0; timeMax 40, label 28。
    // inkLeft=0, inkRight=max(68,28)=68 → time 偏移 28, label 0, 宽 68。
    let p = solve_placement(&metrics(), -1.0);
    let u = ink_union_placement(&p, 40.0, 28.0);
    near(28.0, u.time_left);
    near(0.0, u.label_left);
    near(68.0, u.width);
    // 悬挂右端: timeBaseLeft 0, labelLeft 40 → inkLeft 0, right=max(40,68)=68。
    let p = solve_placement(&metrics(), 1.0);
    let u = ink_union_placement(&p, 40.0, 28.0);
    near(0.0, u.time_left);
    near(40.0, u.label_left);
    near(68.0, u.width);
}

#[test]
fn legacy_axis_defaults_to_row_extent_or_card_center() {
    let row = LegacyDashRowInk {
        label_px: 16.0,
        time_left_px: 30.0,
        dash_px: 6.0,
        time_right_px: 30.0,
        label_height_px: 0.0,
        time_height_px: 0.0,
    };
    // dash 模式: max(label/2, timeLeft+dash/2) = max(8, 33) = 33。
    near(33.0, legacy_axis_x(&row, false, 200.0));
    // center 模式: 卡宽一半。
    near(100.0, legacy_axis_x(&row, true, 200.0));
}

#[test]
fn legacy_row_offsets_put_dash_glyph_or_string_center_on_axis() {
    let row = LegacyDashRowInk {
        label_px: 16.0,
        time_left_px: 30.0,
        dash_px: 6.0,
        time_right_px: 30.0,
        label_height_px: 0.0,
        time_height_px: 0.0,
    };
    // dash: labelLeft = 33-8 = 25; timeLeft = 33-30-3 = 0。
    let (label_left, time_left) = legacy_row_offsets(&row, 33.0, false);
    near(25.0, label_left);
    near(0.0, time_left);
    // center: timeLeft = 33 - (30+6+30)/2 = 0。
    let (_, time_left) = legacy_row_offsets(&row, 33.0, true);
    near(0.0, time_left);
}
