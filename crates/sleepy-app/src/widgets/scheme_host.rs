//! host-runtime 义务 16: 小组件宿主配色决议 — resolveSchemePublic /
//! schemeForAppearance / appearanceScheme 覆写决议的桌面对位。
//! 基线(b356e2349):
//! - WidgetContent.kt:101-151 resolveSchemePublic: system+API31 动态取色
//!   (桌面缝恒假 → byKey 未知键回落 Default); custom: 前缀 → CustomThemeStore
//!   getById → CustomSchemeDeriver.derive, 缺失 → byKey(KEY_DEFAULT) 预设
//!   (注意与 App 端 fallback_custom_theme 字面量派生不同, widget 路径回落预设);
//!   其余 byKey 预设按 isDark 取档。
//! - WidgetBitmapRenderers.kt:59-77 schemeForAppearance: bg = s.surface,
//!   其余同名槽直取, toIntArgb 不透明 ARGB, isDark 透传, 派生位默认。
//! - WeekGridWidgetProvider.kt:219-236: scheme 按小组件自身 themeKey 决议;
//!   appearanceScheme = data.appearance?.let { resolveTodayScheme(基底, it) };
//!   bgSurface/bgContainer = appearanceScheme?.bg ?: scheme.surface/...;
//!   fgPrimary/fgOnSurface/fgOnSurfaceVar 同型覆写; bgToday/gridLine/
//!   unifiedCourseBg/bgSurfaceLow 恒取 app scheme, 禁覆写。

use egui::Color32;
use sleepy_core::prefs::store::PrefsStore;

use crate::theme::custom::{CustomSchemeDeriver, CustomThemeStore};
use crate::theme::palette::{by_key, to_argb, WakeUpColorScheme, CUSTOM_KEY_PREFIX};
use crate::widgets::appearance::{resolve_today_scheme, WidgetScheme};
use crate::widgets::models::WeekData;

/// resolveSchemePublic(WidgetContent.kt:101-136)三分支。
pub fn resolve_widget_color_scheme(
    prefs: &dyn PrefsStore,
    theme_key: &str,
    is_dark: bool,
) -> WakeUpColorScheme {
    if theme_key.starts_with(CUSTOM_KEY_PREFIX) {
        return match CustomThemeStore::get_by_id(prefs, &theme_key[CUSTOM_KEY_PREFIX.len()..]) {
            Some(theme) => CustomSchemeDeriver::derive(&theme, is_dark),
            // :129-132 已删/损坏 → byKey(KEY_DEFAULT), 非 App 端回落字面量。
            None => {
                let preset = by_key(None);
                if is_dark {
                    preset.dark
                } else {
                    preset.light
                }
            }
        };
    }
    // system 键桌面无动态取色 → 与未知键同走 byKey 回落(:134-136)。
    let preset = by_key(Some(theme_key));
    if is_dark {
        preset.dark
    } else {
        preset.light
    }
}

/// schemeForAppearance(WidgetBitmapRenderers.kt:59-77): bg = s.surface。
pub fn scheme_for_appearance(s: &WakeUpColorScheme, is_dark: bool) -> WidgetScheme {
    WidgetScheme {
        bg: to_argb(s.surface),
        primary: to_argb(s.primary),
        primary_container: to_argb(s.primary_container),
        secondary_container: to_argb(s.secondary_container),
        on_primary_container: to_argb(s.on_primary_container),
        on_surface: to_argb(s.on_surface),
        on_surface_variant: to_argb(s.on_surface_variant),
        surface_container: to_argb(s.surface_container),
        surface_container_lowest: to_argb(s.surface_container_lowest),
        surface_variant: to_argb(s.surface_variant),
        is_dark,
        minimal: false,
        course_color_marker: false,
        course_fill_alpha: None,
    }
}

/// ARGB u32 → Color32 保 alpha(外观派生 bg 可带非 FF alpha, 禁走丢 alpha 的
/// color_from_argb; egui Color32 非预乘, apply_alpha 语义原样落)。
pub fn argb_to_color32(argb: u32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
        ((argb >> 24) & 0xFF) as u8,
    )
}

/// WeekGridWidgetProvider.kt:227-232 覆写决议结果(表头消费槽)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactHeaderColors {
    pub bg_surface: u32,
    pub bg_today: u32,
    pub fg_primary: u32,
    pub fg_on_surface: u32,
    pub fg_on_surface_var: u32,
}

/// 宿主决议: 基底按小组件自身 data.theme_key + data.is_dark 取(:225),
/// appearance 经 resolveTodayScheme 派生后逐槽 `appearanceScheme?.x ?: scheme.x`;
/// bgToday 恒取传入 app scheme(:229)。
pub fn compact_header_colors(
    prefs: &dyn PrefsStore,
    data: &WeekData,
    scheme: &WakeUpColorScheme,
) -> CompactHeaderColors {
    let appearance_scheme = data.appearance.as_ref().map(|appearance| {
        let base = resolve_widget_color_scheme(prefs, &data.theme_key, data.is_dark);
        resolve_today_scheme(
            &scheme_for_appearance(&base, data.is_dark),
            Some(appearance),
        )
    });
    CompactHeaderColors {
        bg_surface: appearance_scheme
            .as_ref()
            .map(|s| s.bg)
            .unwrap_or_else(|| to_argb(scheme.surface)),
        bg_today: to_argb(scheme.primary_container),
        fg_primary: appearance_scheme
            .as_ref()
            .map(|s| s.primary)
            .unwrap_or_else(|| to_argb(scheme.primary)),
        fg_on_surface: appearance_scheme
            .as_ref()
            .map(|s| s.on_surface)
            .unwrap_or_else(|| to_argb(scheme.on_surface)),
        fg_on_surface_var: appearance_scheme
            .as_ref()
            .map(|s| s.on_surface_variant)
            .unwrap_or_else(|| to_argb(scheme.on_surface_variant)),
    }
}
