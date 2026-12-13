//! render-1 义务4: detail/share 弹层绘制接线纯逻辑锁。
//! 真源: screens-2 detail.rs/share.rs 决策 + 基线 CourseDetailSheet.kt /
//! ShareScheduleSheet.kt / ExportScreen.kt ExportItem 视觉常量。
//! 只锁形状/底色/分隔线档位, 绘制面 cargo check 编译验证。
//! UiStyle 只有 Classic/LiquidGlass 两值(core 已锁), 基线 Glasmio 语义
//! = LiquidGlass && glass_host 在场, 由 header_background 的 host 入参表达。

use sleepy_app::render::sheets::{
    header_background, share_divider_color, share_divider_count, sheet_top_corner,
    time_chip_corner,
};
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::prefs::store::UiStyle;

#[test]
fn classic_sheet_has_28dp_top_corners_and_liquid_glass_delegates_to_glass() {
    // CourseDetailSheet.kt:102-103: LiquidGlass → shape=null(玻璃回调画),
    // 否则 topStart/topEnd 28dp。
    assert_eq!(sheet_top_corner(UiStyle::Classic), 28.0);
    assert_eq!(sheet_top_corner(UiStyle::LiquidGlass), 0.0);
}

#[test]
fn header_background_transparent_only_with_native_glass() {
    // CourseDetailSheet.kt:254-259: LiquidGlass && host → 透明, 否则 surfaceContainer。
    let scheme = light_scheme();
    assert_eq!(
        header_background(&scheme, UiStyle::LiquidGlass, true),
        egui::Color32::TRANSPARENT
    );
    assert_eq!(
        header_background(&scheme, UiStyle::LiquidGlass, false),
        scheme.surface_container
    );
    assert_eq!(
        header_background(&scheme, UiStyle::Classic, true),
        scheme.surface_container
    );
}

#[test]
fn time_chip_uses_medium_shape() {
    // CourseDetailSheet.kt:283: clip(SleepyTheme.shapes.medium) = 12dp。
    assert_eq!(time_chip_corner(), 12.0);
}

#[test]
fn share_dividers_sit_between_five_entries() {
    // ShareScheduleSheet.kt:92/117/141/163: 五入口之间 4 条分隔线。
    assert_eq!(share_divider_count(), 4);
}

#[test]
fn share_divider_is_outline_variant_at_hairline_alpha() {
    // :94-95 thickness 0.5dp, outlineVariant.copy(alpha = Alpha.hairline=0.3)。
    let scheme = light_scheme();
    let color = share_divider_color(&scheme);
    // Color32 内部预乘: r()/g()/b() 返回预乘值, 与 to_srgba_unmultiplied 比较
    // 须先把 scheme 色也走同一预乘往返。
    let rgba = color.to_srgba_unmultiplied();
    let base = scheme.outline_variant.to_srgba_unmultiplied();
    // 预乘存储的整数量化: alpha=77 往返最多引入 1 单位 RGB 偏差, 属存储层
    // 量化而非取色决策偏差; RGB 锁 1 单位容差, alpha 精确锁。
    assert!((rgba[0] as i16 - base[0] as i16).abs() <= 1);
    assert!((rgba[1] as i16 - base[1] as i16).abs() <= 1);
    assert!((rgba[2] as i16 - base[2] as i16).abs() <= 1);
    assert_eq!(rgba[3], (0.3f32 * 255.0).round() as u8);
}