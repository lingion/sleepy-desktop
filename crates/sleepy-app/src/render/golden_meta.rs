//! render-1 义务6: 金像 harness 的 pane 轮廓 / border.rgb 元数据供给。
//! 台账 Ruling 509: I6 sdf 方向判据升级为按 border.rgb 相对亮度定向,
//! 所需元数据由本文件单点供给, tests/golden/targets.rs 与 compare.py 消费。
//! 色值真源 = sleepy_glass::fallback(基线 LiquidGlassNavigationBar.kt:565-566):
//! 深色 dock 发丝 White α0.12 / 浅色 黑 α31/255。pane 轮廓真源 =
//! 各绘制面已锁圆角档位(widget 卡 16dp, 宽档壳 16dp, Dock 由形状批供给)。

use sleepy_glass::fallback::dock_border_color;

use crate::render::sdf_direction::{border_growth_direction, border_relative_luminance};

/// pane 轮廓(四角独立圆角, dp; TL/TR/BR/BL 与 fallback.wgsl corners 同序)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneOutline {
    pub width_dp: f32,
    pub height_dp: f32,
    pub corners_dp: [f32; 4],
}

/// widget 悬浮小窗 pane 轮廓: 卡壳 16dp 四角同档(render/widgets_paint
/// widget_card 与 wide_shell paint_wide_background 同源)。
pub fn widget_pane_outline(width_dp: f32, height_dp: f32) -> PaneOutline {
    PaneOutline {
        width_dp,
        height_dp,
        corners_dp: [16.0; 4],
    }
}

/// 主题 → 发丝色(直 alpha RGBA, 0..1)。glass_light 黑 α31/255,
/// glass_dark 白 α0.12(dock_border_color 单点, 不重写色值)。
pub fn glass_border_rgba(dark: bool) -> [f32; 4] {
    dock_border_color(dark)
}

/// border.rgb 的 8bit 通道值(compare.py 消费口径)。
pub fn glass_border_rgb8(dark: bool) -> [u8; 3] {
    let c = glass_border_rgba(dark);
    [
        (c[0] * 255.0).round() as u8,
        (c[1] * 255.0).round() as u8,
        (c[2] * 255.0).round() as u8,
    ]
}

/// I6 方向投影: 给定 border.rgb8 与逐通道带符号差, 返回「长出覆盖率」量。
/// 亮发丝取 max(signed)(正增长), 暗发丝取 -min(signed)(负增长);
/// 与 compare.py coverage_growth 升级判据同式。
pub fn growth_toward_border(rgb8: [u8; 3], signed: [i32; 3]) -> i32 {
    let rgb = [
        rgb8[0] as f32 / 255.0,
        rgb8[1] as f32 / 255.0,
        rgb8[2] as f32 / 255.0,
    ];
    if border_growth_direction(rgb) > 0 {
        signed.into_iter().max().unwrap_or(0)
    } else {
        -signed.into_iter().min().unwrap_or(0)
    }
}

/// 判据元数据自描述(供 harness 契约测试与 compare.py 对表)。
pub fn border_luminance(dark: bool) -> f32 {
    let c = glass_border_rgba(dark);
    border_relative_luminance([c[0], c[1], c[2]])
}
