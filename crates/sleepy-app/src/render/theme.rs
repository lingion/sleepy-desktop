//! 主题取色消费点(render-1 义务7): 30 角色色板 → egui Visuals 映射。
//! 每个 egui 槽指向一个已锁角色(shell-2 palette.rs, 基线 Theme.kt),
//! 禁发明色值。OS 深浅查询经 OsTheme trait 注入(egui system_theme 对位
//! isSystemInDarkTheme; 无值时 Compose 默认浅色)。

use egui::{style::Widgets, Color32, Stroke, Style, Visuals};

use crate::theme::mode::OsTheme;
use crate::theme::palette::WakeUpColorScheme;

/// egui 系统主题 → OsTheme 注入(theme/mode.rs resolve_theme 消费)。
pub struct EguiOsTheme(pub Option<egui::Theme>);

impl OsTheme for EguiOsTheme {
    fn is_dark(&self) -> bool {
        self.0 == Some(egui::Theme::Dark)
    }
}

/// 30 角色 → egui Visuals: 槽位映射一一对应已锁角色, 无自产色。
/// M3 → egui 槽对位: background=面板底, surfaceContainerHigh=弹层底,
/// secondaryContainer=选中指示(NavigationBarItemDefaults 同角色),
/// outlineVariant=分隔发丝。
pub fn scheme_to_visuals(scheme: &WakeUpColorScheme, dark: bool) -> Visuals {
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.dark_mode = dark;
    v.panel_fill = scheme.background;
    v.window_fill = scheme.surface_container_high;
    v.extreme_bg_color = scheme.surface_container_lowest;
    v.faint_bg_color = scheme.surface_container_low;
    v.override_text_color = Some(scheme.on_surface);
    v.hyperlink_color = scheme.primary;
    v.selection.bg_fill = scheme.secondary_container;
    v.selection.stroke = Stroke::new(1.0, scheme.on_secondary_container);
    v.error_fg_color = scheme.error;
    v.warn_fg_color = scheme.tertiary;
    v.code.bg_color = scheme.surface_container;
    v.window_stroke = Stroke::new(1.0, scheme.outline_variant);
    let widgets = &mut v.widgets;
    *widgets = Widgets {
        noninteractive: egui::style::WidgetVisuals {
            bg_fill: scheme.surface_container,
            weak_bg_fill: scheme.surface_container,
            bg_stroke: Stroke::new(1.0, scheme.outline_variant),
            fg_stroke: Stroke::new(1.0, scheme.on_surface_variant),
            corner_radius: egui::CornerRadius::same(8),
            expansion: 0.0,
        },
        inactive: egui::style::WidgetVisuals {
            bg_fill: scheme.surface_container_highest,
            weak_bg_fill: scheme.surface_container_highest,
            bg_stroke: Stroke::NONE,
            fg_stroke: Stroke::new(1.0, scheme.on_surface),
            corner_radius: egui::CornerRadius::same(8),
            expansion: 0.0,
        },
        hovered: egui::style::WidgetVisuals {
            bg_fill: scheme.surface_container_high,
            weak_bg_fill: scheme.surface_container_high,
            bg_stroke: Stroke::new(1.0, scheme.outline),
            fg_stroke: Stroke::new(1.5, scheme.on_surface),
            corner_radius: egui::CornerRadius::same(8),
            expansion: 1.0,
        },
        active: egui::style::WidgetVisuals {
            bg_fill: scheme.secondary_container,
            weak_bg_fill: scheme.secondary_container,
            bg_stroke: Stroke::new(1.0, scheme.secondary),
            fg_stroke: Stroke::new(1.5, scheme.on_secondary_container),
            corner_radius: egui::CornerRadius::same(8),
            expansion: 1.0,
        },
        open: egui::style::WidgetVisuals {
            bg_fill: scheme.surface_container_high,
            weak_bg_fill: scheme.surface_container_high,
            bg_stroke: Stroke::new(1.0, scheme.outline),
            fg_stroke: Stroke::new(1.0, scheme.on_surface),
            corner_radius: egui::CornerRadius::same(8),
            expansion: 0.0,
        },
    };
    v
}

/// 决议 → egui Style(Visuals + 默认间距), 供 ctx.set_style 每帧注入。
pub fn scheme_to_style(scheme: &WakeUpColorScheme, dark: bool) -> Style {
    Style {
        visuals: scheme_to_visuals(scheme, dark),
        ..Default::default()
    }
}

/// 半透明角色叠加(alpha 档位由 theme/mode.rs alpha 单点供给)。
/// 与安卓 Color.copy(alpha) 同义, 只替换透明度; 要在现有透明度上再乘一档用 multiply_alpha。
pub fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// 整卡置灰(CourseTableView.kt:1763 graphicsLayer alpha 等价): 在现有
/// alpha 基础上再乘一档, 而非直接覆盖(灰日已降过 alpha 的颜色还要再乘
/// 拖拽置灰系数, 与 Compose 合成层叠乘语义一致)。
pub fn multiply_alpha(color: Color32, factor: f32) -> Color32 {
    let factor = factor.clamp(0.0, 1.0);
    color.gamma_multiply(factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_alpha_replaces_alpha_without_darkening_translucent_color() {
        let base = Color32::from_rgb(200, 100, 50);
        let direct = with_alpha(base, 0.8);
        let twice = with_alpha(with_alpha(base, 0.5), 0.8);
        assert_eq!(twice.a(), direct.a());
        for (name, got, want) in [
            ("r", twice.r(), direct.r()),
            ("g", twice.g(), direct.g()),
            ("b", twice.b(), direct.b()),
        ] {
            assert!(
                (got as i32 - want as i32).abs() <= 2,
                "{name} 应约 {want}, 实测 {got}"
            );
        }
        assert_eq!(with_alpha(base, 1.0), base);
    }
}
