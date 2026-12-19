//! G7 glasmio separator(修复批 B2 单元 2): SettingsLayout.kt:119-124 separatorColor 分支锁。
//! glasmio = LocalGlassColors.current.separator(Glasmio v0.1.4 GlassTokens.kt:144/:186 真值,
//! light 0xFFE6E6E6 / dark 0x2BFFFFFF, 经 SettingsGlassColors.kt:147 保留原值);
//! classic = outlineVariant@hairline(0.3)。桌面曾不分风格恒走 classic 分支 = 缺陷。

use sleepy_app::render::settings::mine_separator_color;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::{all as theme_presets, default_preset, WakeUpColorScheme};

fn scheme(dark: bool) -> WakeUpColorScheme {
    let preset = default_preset();
    if dark {
        preset.dark
    } else {
        preset.light
    }
}

fn glasmio() -> SettingsStyle {
    SettingsStyle::resolve(true, true)
}

fn classic() -> SettingsStyle {
    SettingsStyle::resolve(false, false)
}

#[test]
fn glasmio_light_separator_is_glasmio_default_constant() {
    // 0xFFE6E6E6 = 不透明浅灰发丝, 与 outlineVariant@hairline 不同。
    let color = mine_separator_color(&scheme(false), glasmio(), false);
    assert_eq!(color, egui::Color32::from_rgb(0xE6, 0xE6, 0xE6));
}

#[test]
fn glasmio_dark_separator_is_glasmio_default_constant() {
    // 0x2BFFFFFF = 43% 白发丝(ARGB)。
    let color = mine_separator_color(&scheme(true), glasmio(), true);
    assert_eq!(
        color,
        egui::Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x2B)
    );
}

#[test]
fn classic_separator_stays_outline_variant_at_hairline() {
    for dark in [false, true] {
        let s = scheme(dark);
        let rgba = s.outline_variant.to_srgba_unmultiplied();
        let expected = egui::Color32::from_rgba_unmultiplied(
            rgba[0],
            rgba[1],
            rgba[2],
            (0.3_f32 * 255.0).round() as u8,
        );
        assert_eq!(mine_separator_color(&s, classic(), dark), expected);
        // 非 glasmio 分支与 glasmio 常量不同(分支真实分流, 非同一兜底)。
        assert_ne!(
            mine_separator_color(&s, classic(), dark),
            mine_separator_color(&s, glasmio(), dark)
        );
    }
}

#[test]
fn glasmio_separator_is_style_independent_of_scheme_palette() {
    // LocalGlassColors.separator 是 Glasmio 定值, 不随用户主题色板漂移。
    for preset in theme_presets() {
        assert_eq!(
            mine_separator_color(&preset.light, glasmio(), false),
            egui::Color32::from_rgb(0xE6, 0xE6, 0xE6)
        );
        assert_eq!(
            mine_separator_color(&preset.dark, glasmio(), true),
            egui::Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x2B)
        );
    }
}
