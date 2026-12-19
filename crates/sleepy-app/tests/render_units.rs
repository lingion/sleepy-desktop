//! render-1 义务1: Kotlin roundToPx/ceil 取整(Compose Density 语义)。
//! 真源: topbar.rs:12 移植边界「Kotlin roundToPx/ceil 取整归渲染层」;
//! grid.rs grid_padding_dp 已示范 roundToPx = floor(px+0.5)/density。

use sleepy_app::render::units::{ceil_to_px, dp_to_px, round_to_px, rounded_dp};

#[test]
fn round_to_px_is_floor_plus_half_not_rust_round() {
    assert_eq!(round_to_px(0.49), 0);
    assert_eq!(round_to_px(0.5), 1);
    assert_eq!(round_to_px(1.5), 2);
    assert_eq!(round_to_px(2.5), 3);
    assert_eq!(round_to_px(-0.49), 0);
    assert_eq!(round_to_px(-0.5), 0);
    assert_eq!(round_to_px(-1.5), -1);
}

#[test]
fn dp_to_px_multiplies_density() {
    assert_eq!(dp_to_px(12.0, 1.0), 12.0);
    assert_eq!(dp_to_px(12.0, 2.5), 30.0);
    assert_eq!(dp_to_px(0.0, 3.0), 0.0);
}

#[test]
fn rounded_dp_round_trips_through_round_to_px() {
    assert_eq!(rounded_dp(12.3, 1.0), 12.0);
    assert_eq!(rounded_dp(12.5, 1.0), 13.0);
    assert_eq!(rounded_dp(4.9, 2.0), 5.0);
}

#[test]
fn ceil_to_px_matches_kotlin_ceil() {
    assert_eq!(ceil_to_px(12.0, 1.0), 12);
    assert_eq!(ceil_to_px(12.01, 1.0), 13);
    assert_eq!(ceil_to_px(12.1, 2.0), 25);
    assert_eq!(ceil_to_px(-12.1, 1.0), -12);
}
