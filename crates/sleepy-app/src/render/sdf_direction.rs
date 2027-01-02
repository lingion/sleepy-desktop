//! render-1 义务6: I6 sdf 方向判据升级(台账 Ruling 509)。
//! 真源: 浅色主题 dock 发丝为黑色(sleepy_glass::fallback dock_border_color,
//! LiquidGlassNavigationBar.kt:566 浅 Color(0x1F000000)), 正向亮度增长判据
//! 在浅色暗发丝场景漏检。判据升级为按 border.rgb 相对亮度定向:
//! 亮发丝正增长触发, 暗发丝负增长触发, 各自独立判失败。
//! 亮度系数与 fallback.wgsl vibrancy kLuma 同源(0.213/0.715/0.072,
//! kyant ColorFilter.kt:47-75)。本文件为纯判据函数, 金像 harness/compare.py
//! 以同一口径消费(元数据由 render::golden_meta 供给)。

/// border.rgb 相对亮度(直 alpha 色, 0..1 域)。
pub fn border_relative_luminance(rgb: [f32; 3]) -> f32 {
    0.213 * rgb[0] + 0.715 * rgb[1] + 0.072 * rgb[2]
}

/// 增长方向: +1 亮发丝(正增长)/ −1 暗发丝(负增长)。
/// 阈值 0.5, 恰在边界按亮发丝处理(正向为既有默认, 不引入新盲区)。
pub fn border_growth_direction(rgb: [f32; 3]) -> i32 {
    if border_relative_luminance(rgb) >= 0.5 {
        1
    } else {
        -1
    }
}
