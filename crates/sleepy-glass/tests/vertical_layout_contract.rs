//! 竖排布局几何/色带/卡片样式契约锁(对安卓 v1.1.0 基线 b356e2349
//! WeekGridWidgetProvider.kt :168-210, :745-753, :843-881)。
//!
//! 行几何三函数逐条移植基线 WidgetDegradationLadderTest(:40-125)的
//! WeekGrid 部分;课堂窗口四族测试不属于本批竖排范围,折算见报告。
//! 所有几何/字号断言 f32 位相等。

use std::collections::BTreeSet;

use sleepy_glass::vertical::fit::fit_vertical_name;
use sleepy_glass::vertical::layout::{
    color_band, color_band_radius, layout_name, meal_break_band_px, name_block_top, span_height_px,
    week_grid_body_geom_px, week_grid_color_band, week_grid_room_label_layout,
    week_grid_row_top_px, CARD_CORNER_RADIUS_DP, CARD_STROKE_WIDTH_DP,
};
use sleepy_glass::vertical::tokenize::TokenType;

mod vertical_common;
use vertical_common::TableMeasure;

fn close(actual: f32, expected: f32) {
    assert!(
        actual == expected,
        "actual={actual:?} expected={expected:?} (bits {:08x} vs {:08x})",
        actual.to_bits(),
        expected.to_bits()
    );
}

#[test]
fn card_radius_and_stroke_are_10dp_and_half_dp() {
    // :745/:753 drawRoundRect(... dp(10), dp(10));:750 strokeWidth=dp(0.5)。
    close(CARD_CORNER_RADIUS_DP, 10.0);
    close(CARD_STROKE_WIDTH_DP, 0.5);
}

#[test]
fn color_band_threshold_is_strictly_below_9dp_rounded_px() {
    // :192-193 slotHPx < roundToInt(9*density)。
    assert!(week_grid_color_band(17.9, 2.0)); // round(18)=18
    assert!(!week_grid_color_band(18.0, 2.0));
    assert!(!week_grid_color_band(19.0, 2.0));
    assert!(week_grid_color_band(26.9, 3.0)); // round(27)=27
    assert!(!week_grid_color_band(27.0, 3.0));
    assert_eq!(color_band(17.9, 2.0), week_grid_color_band(17.9, 2.0));
}

#[test]
fn color_band_radius_is_min_4dp_and_half_bar_height() {
    // :478 r=min(dp(4), barH/2)。
    close(color_band_radius(100.0, 8.0), 8.0);
    close(color_band_radius(10.0, 8.0), 5.0);
    close(color_band_radius(0.0, 8.0), 0.0);
}

#[test]
fn body_geom_matches_baseline_degradation_examples() {
    // 基线 WidgetDegradationLadderTest:64-97。40/80dp 色带,600dp 常规。
    for density in [2.0, 3.0] {
        for max_node in [8, 12] {
            let (body_h, slot_h) =
                week_grid_body_geom_px((40.0 * density) as i32, density, max_node, 0, 1.0);
            assert!(body_h >= (20.0 * density) as i32);
            assert!(slot_h >= 3.0 * density);
            assert!(week_grid_color_band(slot_h, density));
        }
        let (_, slot_h) = week_grid_body_geom_px((80.0 * density) as i32, density, 12, 0, 1.0);
        assert!(week_grid_color_band(slot_h, density));
        let (_, slot_h) = week_grid_body_geom_px((600.0 * density) as i32, density, 12, 0, 1.0);
        assert!(!week_grid_color_band(slot_h, density));
        assert!(slot_h > 18.0 * density);
    }
}

#[test]
fn body_geom_meal_band_preserves_equal_row_height() {
    // 基线 WidgetDegradationLadderTest:99-125。
    let (normal_body, normal_slot) = week_grid_body_geom_px(1200, 2.0, 12, 0, 1.0);
    let (break_body, break_slot) = week_grid_body_geom_px(1200, 2.0, 12, 1, 1.0);
    assert_eq!(normal_body, break_body);
    assert!(break_slot < normal_slot);
    assert!(normal_slot - break_slot < 0.05 * normal_slot);
    close(meal_break_band_px(2.0, 1.0), 48.0);
    let gap = (1.5f32 * 2.0).round();
    let band = meal_break_band_px(2.0, 1.0);
    let body_top = 100.0;
    let breaks = BTreeSet::from([3]);
    let top = |i| week_grid_row_top_px(body_top, gap, break_slot, i, &breaks, band);
    let h0 = top(1) - top(0) - gap;
    let h3 = top(4) - top(3) - gap - band;
    close(h0, h3);
    close(top(4) - top(3), break_slot + band + gap);
    close(top(2), body_top + gap + 2.0 * (break_slot + gap));
}

#[test]
fn row_top_counts_only_crossed_break_rows() {
    let breaks = BTreeSet::from([1, 3]);
    close(
        week_grid_row_top_px(100.0, 2.0, 10.0, 0, &breaks, 5.0),
        102.0,
    );
    close(
        week_grid_row_top_px(100.0, 2.0, 10.0, 1, &breaks, 5.0),
        114.0,
    );
    close(
        week_grid_row_top_px(100.0, 2.0, 10.0, 2, &breaks, 5.0),
        131.0,
    );
    close(
        week_grid_row_top_px(100.0, 2.0, 10.0, 4, &breaks, 5.0),
        160.0,
    );
}

#[test]
fn span_height_uses_rigid_rows_and_internal_gaps() {
    // :402-405 rows=(start+step).min(maxNode)-start; slotH*rows+gap*(rows-1), floor 1。
    close(span_height_px(10.0, 2.0, 0, 1, 12), 10.0);
    close(span_height_px(10.0, 2.0, 0, 3, 12), 34.0);
    close(span_height_px(10.0, 2.0, 10, 5, 12), 22.0);
    close(span_height_px(0.0, 0.0, 0, 1, 12), 1.0);
}

#[test]
fn room_label_layout_clamps_size_and_anchors_baseline() {
    // 基线 :201-210 与 WidgetDegradationLadderTest:41-62。
    let (size, baseline) = week_grid_room_label_layout(30.0, 4.0, 2.0, 5.0);
    assert!(size <= 2.0 / 1.1);
    assert!(baseline >= 30.0 - 4.0 - size);
    let (size, baseline) = week_grid_room_label_layout(100.0, 4.0, 12.0, 6.0);
    close(size, 6.0);
    close(baseline, 100.0 - 4.0 - 6.0 * 0.3);
    let (size, baseline) = week_grid_room_label_layout(30.0, 4.0, 0.0, 5.0);
    close(size, 0.0);
    close(baseline, 26.0);
}

#[test]
fn name_block_top_centers_remaining_body_not_name_budget() {
    // :843 用 availCardH-roomReserveH-nameBlockH,不是 nameAvailH。
    let reserve = 22.0f32 * 0.7f32;
    close(
        name_block_top(100.0, 8.0, 84.0, reserve, 33.0),
        100.0 + 8.0 + (84.0 - reserve - 33.0) / 2.0,
    );
    close(name_block_top(0.0, 4.0, 10.0, 0.0, 10.0), 4.0);
}

#[test]
fn stack_geometry_upright_cjk_and_rotated_latin_and_punct() {
    // :846-881 逐 token cy 累加;CJK 基线 top+size*.82;
    // Latin/PUNCT 中心=(nameCenterX, top+h/2),局部 baseline=size*.35。
    let fit = fit_vertical_name("学Web(一)", 200.0, 11.0, false, &TableMeasure::BOLD);
    let layout = layout_name(&fit, 100.0, 184.0, 8.0, 0.0, 40.0);
    assert_eq!(layout.tokens.len(), 5);
    close(
        layout.block_top,
        100.0 + 8.0 + (184.0 - fit.block_height) / 2.0,
    );
    let t0 = &layout.tokens[0];
    assert_eq!(t0.kind, TokenType::Cjk);
    close(t0.top, layout.block_top);
    close(t0.baseline, t0.top + 11.0 * 0.82);
    assert_eq!(t0.rotation_center, None);
    let t1 = &layout.tokens[1];
    assert_eq!(t1.kind, TokenType::Latin);
    close(t1.top, t0.top + t0.height);
    close(t1.rotation_center.unwrap().0, 40.0);
    close(t1.rotation_center.unwrap().1, t1.top + t1.height / 2.0);
    close(t1.baseline, 11.0 * 0.35);
    let t2 = &layout.tokens[2];
    assert_eq!(t2.kind, TokenType::Punct);
    close(t2.top, t1.top + t1.height);
    close(t2.rotation_center.unwrap().1, t2.top + t2.height / 2.0);
    let t3 = &layout.tokens[3];
    assert_eq!(t3.kind, TokenType::Cjk);
    close(t3.baseline, t3.top + 11.0 * 0.82);
    let t4 = &layout.tokens[4];
    assert_eq!(t4.kind, TokenType::Punct);
    close(t4.top, t3.top + t3.height);
    assert_eq!(layout.ellipsis, None);
}

#[test]
fn ellipsis_is_stacked_after_last_token_with_horizontal_baseline() {
    // :878-881 省略号不旋转,baseline=cy+charSize*.82;方案B 仅换字符。
    let fit = fit_vertical_name("高等数学", 40.0, 11.0, false, &TableMeasure::BOLD);
    let layout = layout_name(&fit, 0.0, 56.0, 8.0, 0.0, 40.0);
    let e = layout.ellipsis.expect("truncated layout has ellipsis");
    assert_eq!(e.character, '…');
    close(e.size, 11.0);
    let last = layout.tokens.last().unwrap();
    close(e.top, last.top + last.height);
    close(e.baseline, e.top + 11.0 * 0.82);
    let fit = fit_vertical_name("高等数学", 40.0, 11.0, true, &TableMeasure::BOLD);
    let layout = layout_name(&fit, 0.0, 56.0, 8.0, 0.0, 40.0);
    assert_eq!(layout.ellipsis.unwrap().character, '︙');
}

#[test]
fn tiny_fallback_layout_has_upright_first_token_and_no_ellipsis() {
    let fit = fit_vertical_name("Web", 3.0, 11.0, false, &TableMeasure::BOLD);
    let layout = layout_name(&fit, 0.0, 3.0, 8.0, 0.0, 40.0);
    assert_eq!(layout.tokens.len(), 1);
    assert_eq!(layout.tokens[0].kind, TokenType::Cjk);
    assert_eq!(layout.tokens[0].rotation_center, None);
    assert!(layout.ellipsis.is_none());
    close(layout.block_top, 8.0 + (3.0 - fit.block_height) / 2.0);
}

#[test]
fn empty_fit_has_empty_layout_and_no_ellipsis() {
    let fit = fit_vertical_name("", 20.0, 11.0, false, &TableMeasure::BOLD);
    let layout = layout_name(&fit, 0.0, 36.0, 8.0, 0.0, 40.0);
    assert!(layout.tokens.is_empty());
    assert!(layout.ellipsis.is_none());
}
