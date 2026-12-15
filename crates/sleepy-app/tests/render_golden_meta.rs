//! render-1 义务6: 金像元数据供给契约(台账 Ruling 509 消费面)。
//! pane 轮廓 / border.rgb 元数据由 render::golden_meta 单点供给,
//! 与 sleepy_glass::fallback dock 发丝真源逐值一致。

use sleepy_app::render::golden_meta::{
    border_luminance, glass_border_rgb8, glass_border_rgba, growth_toward_border,
    widget_pane_outline,
};

#[test]
fn widget_pane_outline_is_16dp_all_corners() {
    let pane = widget_pane_outline(320.0, 240.0);
    assert_eq!(pane.width_dp, 320.0);
    assert_eq!(pane.height_dp, 240.0);
    assert_eq!(pane.corners_dp, [16.0; 4]);
}

#[test]
fn glass_border_matches_dock_hairline_source() {
    // LiquidGlassNavigationBar.kt:566: 深 White α0.12 / 浅 黑 α31/255。
    let dark = glass_border_rgba(true);
    assert_eq!(dark, [1.0, 1.0, 1.0, 0.12]);
    let light = glass_border_rgba(false);
    assert_eq!([light[0], light[1], light[2]], [0.0, 0.0, 0.0]);
    assert!((light[3] - 31.0 / 255.0).abs() < 1e-6);
    assert_eq!(glass_border_rgb8(true), [255, 255, 255]);
    assert_eq!(glass_border_rgb8(false), [0, 0, 0]);
}

#[test]
fn growth_projects_toward_border_direction() {
    // 亮发丝: 正增长计, 负收缩不计。
    assert_eq!(growth_toward_border([255, 255, 255], [4, 0, -1]), 4);
    assert_eq!(growth_toward_border([255, 255, 255], [-4, -2, -1]), -1);
    // 暗发丝: 负增长计(浅色黑 dock 发丝盲区), 正变化不计。
    assert_eq!(growth_toward_border([0, 0, 0], [-4, 0, 1]), 4);
    assert_eq!(growth_toward_border([0, 0, 0], [4, 2, 1]), -1);
}

#[test]
fn luminance_matches_vibrancy_coefficients() {
    assert!((border_luminance(true) - 1.0).abs() < 1e-6);
    assert!((border_luminance(false) - 0.0).abs() < 1e-6);
}
