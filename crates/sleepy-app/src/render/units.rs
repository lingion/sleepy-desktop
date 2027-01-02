//! Kotlin roundToPx/ceil 像素折算(Compose Density 语义)。
//! 真源: topbar.rs:12 / grid.rs grid_padding_dp 示范 — 决策层全 f32 dp 域,
//! roundToPx = floor(px+0.5)(非 Rust f32::round 的远离零取整), ceil 向上取整。

/// dp → px(未取整), density 为像素密度。
pub fn dp_to_px(dp: f32, density: f32) -> f32 {
    dp * density
}

/// Kotlin Dp.roundToPx(): floor(dp×density + 0.5)。
pub fn round_to_px(px: f32) -> i32 {
    (px + 0.5).floor() as i32
}

/// roundToPx 后再除回 density 的 dp 值(grid.rs grid_padding_dp 同口径)。
pub fn rounded_dp(dp: f32, density: f32) -> f32 {
    round_to_px(dp_to_px(dp, density)) as f32 / density
}

/// Kotlin Dp.ceilToPx(): ceil(dp×density)。
pub fn ceil_to_px(dp: f32, density: f32) -> i32 {
    dp_to_px(dp, density).ceil() as i32
}
