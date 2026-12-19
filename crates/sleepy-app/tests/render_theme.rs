//! render-1 义务7: 30 角色色板 → egui Visuals 映射(主题取色消费点)。
//! 真源: shell-2 palette.rs WakeUpColorScheme(基线 Theme.kt:48-228);
//! 映射只取色不发明色值: 每个 egui 槽都指向一个已锁角色。

use sleepy_app::render::theme::{scheme_to_visuals, EguiOsTheme};
use sleepy_app::theme::mode::OsTheme;
use sleepy_app::theme::palette::{dark_scheme, light_scheme};

#[test]
fn dark_flag_flows_from_resolution() {
    let v_dark = scheme_to_visuals(&dark_scheme(), true);
    let v_light = scheme_to_visuals(&light_scheme(), false);
    assert!(v_dark.dark_mode);
    assert!(!v_light.dark_mode);
}

#[test]
fn role_mapping_is_one_to_one_no_invented_colors() {
    let scheme = light_scheme();
    let v = scheme_to_visuals(&scheme, false);
    assert_eq!(v.panel_fill, scheme.background);
    assert_eq!(v.window_fill, scheme.surface_container_high);
    assert_eq!(v.extreme_bg_color, scheme.surface_container_lowest);
    assert_eq!(v.faint_bg_color, scheme.surface_container_low);
    assert_eq!(v.override_text_color, Some(scheme.on_surface));
    assert_eq!(v.hyperlink_color, scheme.primary);
    assert_eq!(v.selection.bg_fill, scheme.secondary_container);
    assert_eq!(v.selection.stroke.color, scheme.on_secondary_container);
    assert_eq!(v.error_fg_color, scheme.error);
    assert_eq!(v.widgets.noninteractive.bg_fill, scheme.surface_container);
    assert_eq!(
        v.widgets.noninteractive.bg_stroke.color,
        scheme.outline_variant
    );
    assert_eq!(
        v.widgets.noninteractive.fg_stroke.color,
        scheme.on_surface_variant
    );
    assert_eq!(v.widgets.inactive.bg_fill, scheme.surface_container_highest);
    assert_eq!(v.widgets.hovered.bg_fill, scheme.surface_container_high);
    assert_eq!(v.widgets.active.bg_fill, scheme.secondary_container);
}

#[test]
fn os_theme_reads_egui_system_theme() {
    let dark = EguiOsTheme(Some(egui::Theme::Dark));
    let light = EguiOsTheme(Some(egui::Theme::Light));
    let unknown = EguiOsTheme(None);
    assert!(dark.is_dark());
    assert!(!light.is_dark());
    // 未知系统主题回落浅色(isSystemInDarkTheme 无值时 Compose 默认浅色)。
    assert!(!unknown.is_dark());
}
