//! 控件 dp 几何契约锁(对安卓 v1.1.0 基线 b356e2349)。
//!
//! 锁的不变量:
//! 1. 每个 dp 常量与 Kotlin 源数值逐值相等(注释标源文件与行号);
//!    改任何常量或漏搬任何一项,本文件对应用例变红。
//! 2. 从常量派生的布局公式(Toggle thumb 尺寸/行程、Slider thumb 缩放、
//!    弹窗按压弹簧、FlClashGlassShape 半径钳制)与安卓实现行为一致。
//! 3. dragDim=0.38 与禁用 Slider 整条 alpha=0.38 是两个来源的巧合等值,
//!    各自独立锁定,防止"顺手合并"后单侧漂移。

use sleepy_glass::geometry;
use sleepy_glass::physics::SpringDescription;

/// dp 常量锁在 f32 空间逐位比较(f32→f64 的表示误差会假红)。
fn close(actual: f32, expected: f32) {
    assert!(actual == expected, "actual={actual} expected={expected}");
}

fn close64(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-12,
        "actual={actual} expected={expected}"
    );
}

#[test]
fn dock_constants_match_navigation_physics_source() {
    // LiquidGlassPhysics.kt:374-408(FlClashDockPhysics)
    close(geometry::dock::BAR_HEIGHT, 62.0); // :374
    close(geometry::dock::BAR_PADDING, 4.0); // :375
    close(geometry::dock::EDGE_MARGIN, 21.0); // :376
    close(geometry::dock::SHADOW_ROOM, 8.0); // :377
    close(geometry::dock::HIT_SLOP, 8.0); // :378
    close(geometry::dock::MAX_ITEM_EXTENT, 86.0); // :379
    close(geometry::dock::MIN_LENS_WIDTH, 94.0); // :381
    assert_eq!(geometry::dock::FULL_WIDTH_COUNT, 5); // :382
    close(geometry::dock::ICON_SIZE, 28.0); // :383
    close(geometry::dock::LABEL_GAP, 2.0); // :384
    close(geometry::dock::LABEL_INSET, 2.0); // :385
    close(geometry::dock::LABEL_SIZE, 10.0); // :386
    close(geometry::dock::LABEL_LEADING, 14.5); // :387
    close(geometry::dock::MIN_LABEL_SIZE, 9.0); // :388
    close(geometry::dock::PRESS_GROWTH, 0.125); // :389 = 1/8
    close(geometry::dock::MAX_PRESS_GROWTH, 16.0); // :390
    close(geometry::dock::LENS_GROWTH, 8.0); // :391
    close(geometry::dock::LENS_MAGNIFY, 0.16); // :392
    close(geometry::dock::LIFT_SNAP, 0.975); // :393
    close(geometry::dock::LIFT_RELEASE, 0.04); // :394
    close(geometry::dock::OVERDRAG, 0.35); // :405
    close(geometry::dock::PULL_LIMIT, 7.0f32 / 32.0); // :406
    close(geometry::dock::PULL_STRETCH, 0.5); // :407
    close64(geometry::dock::FLING_PROJECTION_SEC, 0.1); // :408
}

#[test]
fn dock_backing_matches_navigation_bar_source() {
    // LiquidGlassNavigationBar.kt:554-570
    close(geometry::dock::BACKING_SHADOW_DP, 12.0); // :555
    close(geometry::dock::BACKING_SHADOW_AMBIENT_ALPHA_DARK, 0.25); // :558
    close(geometry::dock::BACKING_SHADOW_AMBIENT_ALPHA_LIGHT, 0.16); // :558
    close(geometry::dock::BACKING_SHADOW_SPOT_ALPHA_DARK, 0.35); // :559
    close(geometry::dock::BACKING_SHADOW_SPOT_ALPHA_LIGHT, 0.22); // :559
    close(geometry::dock::BACKING_ALPHA_DARK, 0.72); // :562
    close(geometry::dock::BACKING_ALPHA_LIGHT, 0.88); // :562
    close(geometry::dock::BACKING_BORDER_DP, 1.0); // :566
    close(geometry::dock::BACKING_BORDER_ALPHA_DARK, 0.12); // :567 白 0.12
    assert_eq!(geometry::dock::BACKING_BORDER_COLOR_LIGHT, 0x1F000000); // :567
}

#[test]
fn dock_lens_stroke_matches_navigation_bar_source() {
    // LiquidGlassNavigationBar.kt:842-851
    close(geometry::dock::LENS_STROKE_DP, 1.1); // :842
    close(geometry::dock::LENS_HAIRLINE_DP, 0.67); // :851
    close(geometry::dock::LENS_HAIRLINE_ALPHA_DARK, 0.15); // :845
    close(geometry::dock::LENS_HAIRLINE_ALPHA_LIGHT, 0.08); // :845
}

#[test]
fn toggle_constants_match_glass_switch_source() {
    // GlassSwitch.kt
    close(geometry::toggle::TARGET_WIDTH, 68.0); // :163
    close(geometry::toggle::TARGET_HEIGHT, 48.0); // :163
    close(geometry::toggle::TRACK_WIDTH, 63.0); // :165
    close(geometry::toggle::TRACK_HEIGHT, 28.0); // :165
    close(geometry::toggle::THUMB_WIDTH_REST, 37.0); // :150
    close(geometry::toggle::THUMB_WIDTH_GROWTH, 21.0); // :150
    close(geometry::toggle::THUMB_HEIGHT_REST, 24.0); // :151
    close(geometry::toggle::THUMB_HEIGHT_GROWTH, 43.0f32 / 3.0); // :151
    close(geometry::toggle::THUMB_HEIGHT_MIN_GROWTH, 13.0); // :152
    close(geometry::toggle::TRAVEL_DP, 22.0); // :69-71
    close(geometry::toggle::FOCUS_BORDER_DP, 2.0); // :167
    close(geometry::toggle::STRETCH_FACTOR, 0.25); // :149
}

#[test]
fn toggle_thumb_size_matches_measured_presentation_layers() {
    // GlassSwitch.kt:147-152 + GlassControlMotion.kt:423-426(基线 blob):
    // 静止 37x24;按住(lift=1, stretch=0)58x38⅓;下限 24+13*lift。
    let (w, h) = geometry::toggle::thumb_size(0.0, 0.0);
    close(w, 37.0);
    close(h, 24.0);
    let (w, h) = geometry::toggle::thumb_size(1.0, 0.0);
    close(w, 58.0);
    close(h, 24.0 + 43.0 / 3.0);
    // 纵向压缩受下限保护:height*(1-stretch*1.35) 低于 24+13*lift 时取下限。
    let (_, h) = geometry::toggle::thumb_size(1.0, 1.0);
    close(h, 37.0);
    // 横向按 stretch 放大:width*(1+stretch)。
    let (w, _) = geometry::toggle::thumb_size(0.0, 0.2);
    close(w, 37.0 * 1.2f32);
}

#[test]
fn slider_constants_match_slider_visuals_and_baseline_glass_slider() {
    // SliderVisuals.kt:39-46(GlassSliderThumbMetrics)
    close(geometry::slider::THUMB_WIDTH, 37.0); // :39
    close(geometry::slider::THUMB_HEIGHT, 24.0); // :40
    close(geometry::slider::RANGE_SCALE, 0.75); // :41
    close(geometry::slider::TRACK_HEIGHT, 8.0); // :42
    close(geometry::slider::TICK_DIAMETER, 2.0); // :43
    close(geometry::slider::TICK_OFFSET, 14.0); // :44
    close(geometry::slider::TOUCH_HEIGHT, 48.0); // :45
    close(geometry::slider::LIFT_SCALE, 1.55); // :46
                                               // 基线 GlassSlider.kt(b356e2349 blob)
    close(geometry::slider::DRAG_SLOP_DP, 10.0); // :69
    close(geometry::slider::GHOST_TRACK_HEIGHT, 16.0); // :179
    close(geometry::slider::GHOST_TRACK_ALPHA, 0.25); // :181
    close(geometry::slider::GHOST_HANDLE_WIDTH, 4.0); // :184
    close(geometry::slider::GHOST_HANDLE_HEIGHT, 44.0); // :185
    close(geometry::slider::GHOST_HANDLE_ALPHA, 0.40); // :187
    close(geometry::slider::DISABLED_ALPHA, 0.38); // :272
}

#[test]
fn slider_range_thumb_scales_the_shared_silhouette() {
    // SliderVisuals.kt:48-49
    close(geometry::slider::thumb_width(false), 37.0);
    close(geometry::slider::thumb_height(false), 24.0);
    close(geometry::slider::thumb_width(true), 27.75);
    close(geometry::slider::thumb_height(true), 18.0);
}

#[test]
fn button_constants_match_glass_buttons_source() {
    // GlassButtons.kt:61-66(GlassControlLayout)
    close(geometry::buttons::TOUCH_TARGET, 48.0); // :62
    close(geometry::buttons::ICON_DISC, 36.0); // :63
    close(geometry::buttons::ICON_CLEARANCE, 6.0); // :64
    close(geometry::buttons::CONTROL_GAP, 8.0); // :65
    close(geometry::buttons::DENSE_CLEARANCE, 4.0); // :66
                                                    // StandaloneGlassButtonDefaults :75-83
    close(geometry::buttons::MIN_BODY_HEIGHT, 33.5); // :75
    close(geometry::buttons::CONTENT_PADDING_HORIZONTAL, 12.0); // :79
    close(geometry::buttons::CONTENT_PADDING_VERTICAL, 6.0); // :79
    close(geometry::buttons::TEXT_SIZE_SP, 16.0); // :83
}

#[test]
fn overlay_constants_match_glass_overlays_and_popup_menu() {
    // GlassOverlays.kt:139,233,304(FlClashGlassShape 载体圆角)
    close(geometry::overlays::ALERT_CORNER_RADIUS, 34.0); // :139
    close(geometry::overlays::MENU_CORNER_RADIUS, 32.0); // :233
    close(geometry::overlays::DATE_CORNER_RADIUS, 34.0); // :304
                                                         // GlassOverlays.kt:146-149,308-310(整板按压)
    close(geometry::overlays::PRESS_SCALE, 1.0125); // :146,308
    close(geometry::overlays::PRESS_SPRING_DAMPING_RATIO, 0.565); // :147,309
    close64(geometry::overlays::PRESS_SPRING_STIFFNESS, 256.0); // :147,309
    close64(
        geometry::overlays::PRESS_SPRING_VISIBILITY_THRESHOLD,
        0.00001,
    ); // :147,309
       // GlassPopupMenu.kt:121-171
    close(geometry::overlays::MENU_MIN_WIDTH, 112.0); // :153
    close(geometry::overlays::MENU_MAX_WIDTH, 280.0); // :153
    close(geometry::overlays::MENU_WINDOW_MARGIN, 16.0); // :121-122
    close(geometry::overlays::MENU_VERTICAL_PADDING, 10.0); // :171
}

#[test]
fn overlay_press_spring_matches_compose_damping_ratio_formula() {
    // Compose spring(dampingRatio, stiffness) 的阻尼系数 c = ratio * 2 * sqrt(m*k), m=1。
    let s = geometry::overlays::press_spring();
    let expected = SpringDescription::with_damping_ratio(1.0, 256.0, 0.565).unwrap();
    close64(s.mass, expected.mass);
    close64(s.stiffness, expected.stiffness);
    // dampingRatio 常量按源存为 f32(.565f),提升 f64 后参与 Compose 公式。
    close64(
        s.damping,
        geometry::overlays::PRESS_SPRING_DAMPING_RATIO as f64 * 2.0 * 256.0f64.sqrt(),
    );
}

#[test]
fn settings_constants_match_baseline_cards_layout_and_theme_spacing() {
    // 基线 SettingsCards.kt:123,241(b356e2349 blob)
    close(geometry::settings::CARD_CORNER_RADIUS, 26.0);
    // 基线 SettingsLayout.kt:72,469
    close(geometry::settings::MIN_ROW_HEIGHT, 52.0); // :72
    close(geometry::settings::MIN_ROW_HEIGHT_WITH_DESCRIPTION, 68.0); // :469
                                                                      // 基线 Theme.kt:408-415(SleepyTheme.Spacing)
    close(geometry::settings::SPACING_XXS, 4.0);
    close(geometry::settings::SPACING_XS, 8.0);
    close(geometry::settings::SPACING_SM, 12.0);
    close(geometry::settings::SPACING_MD, 16.0);
    close(geometry::settings::SPACING_LG, 24.0);
    close(geometry::settings::SPACING_XL, 32.0);
}

#[test]
fn drag_dim_matches_baseline_theme_and_is_independent_from_slider_disabled_alpha() {
    // 基线 Theme.kt:400(dragDim,M3 SelectedDisabledContainerOpacity 档)
    close(geometry::DRAG_DIM, 0.38);
    // 两个 0.38 来源不同,不允许共享同一常量后单侧漂移。
    close(geometry::slider::DISABLED_ALPHA, 0.38);
}

#[test]
fn carrier_radius_clamps_to_half_min_dimension_like_flclash_glass_shape() {
    // FlClashGlassShape.kt:14: radius = (radiusDp * density).coerceIn(0, minDim/2)
    close(geometry::carrier_radius_px(34.0, 1.0, 320.0, 172.0), 34.0);
    // 34*2.75=93.5 超过 minDim/2=86,钳到 86(FlClashGlassShape.kt:14)。
    close(geometry::carrier_radius_px(34.0, 2.75, 320.0, 172.0), 86.0);
    close(geometry::carrier_radius_px(34.0, 1.0, 40.0, 100.0), 20.0);
    close(geometry::carrier_radius_px(-5.0, 1.0, 100.0, 100.0), 0.0);
}
