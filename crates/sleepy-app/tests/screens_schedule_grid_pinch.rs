//! screens-1 grid: TimetableViewportPolicyPinchAnchorTest.kt 逐条直译(基线 b356e2349)。

use sleepy_app::screens::schedule::grid;

fn uniform() -> Vec<f32> {
    vec![1.0; 12]
}

fn body_y_of(
    r: f32,
    row_px: f32,
    meal_gap_extra_px: f32,
    break_rows: &[usize],
    weights: &[f32],
) -> f32 {
    row_px * grid::weighted_rows_above(r, weights)
        + meal_gap_extra_px * grid::crossed_meal_breaks(r, break_rows) as f32
}

// ===== :31-41 =====
#[test]
fn row_coordinate_inversion_round_trips_without_breaks() {
    let row_px = 52.0 * 3.0;
    for r in [0.5, 1.0, 3.25, 6.5, 11.9] {
        let y = body_y_of(r, row_px, 0.0, &[], &uniform());
        let back = grid::row_coordinate_from_body_y(y, row_px, 0.0, &[], &uniform());
        assert!((r - back).abs() < 0.01, "r={r} back={back}");
    }
}

// ===== :43-55 =====
#[test]
fn row_coordinate_inversion_round_trips_with_meal_breaks() {
    let row_px = 40.0;
    let extra = 24.0 * 2.0;
    let breaks = [3usize, 7];
    for r in [0.5, 3.5, 4.0, 7.5, 9.0, 11.99] {
        let y = body_y_of(r, row_px, extra, &breaks, &uniform());
        let back = grid::row_coordinate_from_body_y(y, row_px, extra, &breaks, &uniform());
        assert!((r - back).abs() < 0.01, "r={r} back={back}");
    }
}

// ===== :57-73 =====
#[test]
fn anchor_at_body_midpoint_pins_content_under_pinch_center() {
    let anchor = grid::capture_pinch_anchor(300.0, 200.0, 100.0, 40.0, 0.0, &[], &uniform());
    assert!((300.0 - anchor.start_scroll_px).abs() < 0.01);
    assert!((10.0 - anchor.weighted_rows_above).abs() < 0.01);
    let target = grid::pinch_target_scroll_px(&anchor, 40.0, 60.0);
    assert!((500.0 - target).abs() < 0.01, "target={target}");
}

// ===== :75-89 =====
#[test]
fn anchor_above_body_degenerates_to_top_fixed() {
    let anchor = grid::capture_pinch_anchor(0.0, 50.0, 100.0, 40.0, 24.0, &[3], &uniform());
    assert!((0.0 - anchor.weighted_rows_above).abs() < 0.001);
    let target = grid::pinch_target_scroll_px(&anchor, 40.0, 80.0);
    assert!((0.0 - target).abs() < 0.001);
}

// ===== :91-114 =====
#[test]
fn meal_gap_thickness_excluded_from_compensation() {
    let row_px = 40.0;
    let extra = 24.0 * 2.0;
    let breaks = [3usize];
    let body_y = body_y_of(4.0, row_px, extra, &breaks, &uniform());
    let anchor = grid::capture_pinch_anchor(
        0.0,
        body_y + 100.0,
        100.0,
        row_px,
        extra,
        &breaks,
        &uniform(),
    );
    assert!((4.0 - anchor.weighted_rows_above).abs() < 0.01);
    let target = grid::pinch_target_scroll_px(&anchor, row_px, 60.0);
    assert!((80.0 - target).abs() < 0.01, "target={target}");
}

// ===== :116-131 =====
#[test]
fn shrinking_below_zero_clamps_to_top() {
    let anchor = grid::capture_pinch_anchor(100.0, 150.0, 100.0, 40.0, 0.0, &[], &uniform());
    let target = grid::pinch_target_scroll_px(&anchor, 40.0, 10.0);
    assert!(target >= 0.0, "target={target}");
    assert!((0.0 - target).abs() < 0.01);
}

// ===== :133-142 =====
#[test]
fn weighted_rows_above_matches_placeholder_expansion() {
    let weights = [1.0, 0.25, 1.0, 1.0];
    assert!((1.125 - grid::weighted_rows_above(1.5, &weights)).abs() < 0.001);
    let breaks = [1usize];
    assert_eq!(0, grid::crossed_meal_breaks(1.5, &breaks));
    assert_eq!(1, grid::crossed_meal_breaks(2.0, &breaks));
}
