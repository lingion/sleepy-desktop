//! render-1 义务6: I6 sdf 方向判据升级(台账 Ruling 509)。
//! 真源: sleepy_glass::fallback dock_border_color(深 White α.12 /
//! 浅 黑 α31/255)。判据按 border.rgb 相对亮度定向:
//! 亮发丝正增长触发, 暗发丝负增长触发(浅色主题黑 dock 发丝盲区修复)。

use sleepy_app::render::sdf_direction::{border_growth_direction, border_relative_luminance};
use sleepy_glass::fallback::dock_border_color;

#[test]
fn bright_border_directs_positive_growth() {
    // 深色主题 dock 发丝 = White α0.12, rgb 全白 → 正增长。
    let dark = dock_border_color(true);
    assert_eq!(border_growth_direction([dark[0], dark[1], dark[2]]), 1);
    assert_eq!(border_growth_direction([1.0, 1.0, 1.0]), 1);
}

#[test]
fn dark_border_directs_negative_growth() {
    // 浅色主题 dock 发丝 = 黑 α31/255, rgb 全黑 → 负增长(Ruling 509 盲区)。
    let light = dock_border_color(false);
    assert_eq!(border_growth_direction([light[0], light[1], light[2]]), -1);
    assert_eq!(border_growth_direction([0.0, 0.0, 0.0]), -1);
}

#[test]
fn luminance_uses_vibrancy_coefficients_and_half_boundary_is_bright() {
    // 系数与 fallback.wgsl vibrancy kLuma 同源(0.213/0.715/0.072)。
    let l = border_relative_luminance([1.0, 0.0, 0.0]);
    assert!((l - 0.213).abs() < 1e-6);
    let g = border_relative_luminance([0.0, 1.0, 0.0]);
    assert!((g - 0.715).abs() < 1e-6);
    // 阈值 0.5: 恰在边界按亮发丝处理(正向为既有默认, 不引入新盲区)。
    assert_eq!(border_growth_direction([0.5, 0.5, 0.5]), 1);
    assert_eq!(border_growth_direction([0.4, 0.4, 0.4]), -1);
}
