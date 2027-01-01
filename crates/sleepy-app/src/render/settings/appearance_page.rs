//! 外观页整页绘制(库内单点): 深浅三段、主题网格、导航位置、应用材质三段、课程配色段。
//! 课程配色段由 course_color_section 绘制, 动作回传给宿主, 宿主分派在后续提交接入。
//! 宿主与截图夹具都调用 show_appearance_page。
use super::course_color_section::{show_course_color_section, CourseColorAction, CourseColorState};
use super::custom_theme::{show_grid, show_system_theme_card, GridAction};
use super::header::choice_card;
use super::{show_appearance_sections, show_settings_check_row};
use crate::render::segmented::{show_segmented, SegmentOption};
use crate::render::strings::resolve_string;
use crate::screens::mine::settings::appearance::{
    dock_theme_options, glasmio_dock_rows, select_dock_theme, select_theme_mode,
    theme_mode_options, DOCK_THEME_CLASSIC,
};
use crate::screens::mine::settings::layout::SettingsStyle;
use crate::theme::custom::CustomTheme;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::palette::KEY_SYSTEM;

pub struct AppearancePageState<'a> {
    pub theme_mode: &'a str,
    pub theme_key: &'a str,
    pub themes: &'a [CustomTheme],
    pub nav_dock: bool,
    pub dock_theme: &'a str,
    pub course_color: CourseColorState<'a>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AppearancePageAction {
    ThemeMode(&'static str),
    Grid(GridAction),
    NavDock(bool),
    DockTheme(&'static str),
    CourseColor(CourseColorAction),
}

pub fn show_appearance_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &AppearancePageState,
) -> Option<AppearancePageAction> {
    let mut action = None;
    show_appearance_sections(ui, scheme, style, |ui, key| match key {
        "theme_appearance" => {
            let options: Vec<SegmentOption<&'static str>> = theme_mode_options()
                .into_iter()
                .map(|(value, label)| SegmentOption::new(value, label))
                .collect();
            let selected: &'static str = theme_mode_options()
                .iter()
                .map(|(value, _)| *value)
                .find(|value| *value == state.theme_mode)
                .unwrap_or("system");
            let picked = show_segmented(
                ui,
                scheme,
                style.liquid_glass,
                "appearance_theme_mode",
                &options,
                &selected,
            );
            if let Some(mode) = picked.and_then(|v| select_theme_mode(v, state.theme_mode)) {
                action = Some(AppearancePageAction::ThemeMode(mode));
            }
        }
        "appearance_section_theme" => {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let system_selected = state.theme_key == KEY_SYSTEM;
                if show_system_theme_card(ui, scheme, style, system_selected) {
                    action = Some(AppearancePageAction::Grid(GridAction::Apply(
                        KEY_SYSTEM.to_owned(),
                    )));
                }
                ui.add_space(12.0);
                let dark = scheme.background.r() < 128;
                if let Some(grid) =
                    show_grid(ui, scheme, style, state.themes, state.theme_key, dark)
                {
                    action = Some(AppearancePageAction::Grid(grid));
                }
            });
        }
        "settings_appearance_navigation" => {
            let selected = if state.nav_dock { "floating" } else { "docked" };
            let picked = choice_card(
                ui,
                scheme,
                style,
                "settings_nav_style",
                &[
                    ("docked", "settings_nav_style_docked"),
                    ("floating", "settings_nav_style_floating"),
                ],
                selected,
            );
            if let Some(on) = picked.map(|v| v == "floating") {
                if on != state.nav_dock {
                    action = Some(AppearancePageAction::NavDock(on));
                }
            }
        }
        "appearance_section_dock_theme" => {
            if style.is_glasmio() {
                ui.spacing_mut().item_spacing.y = 0.0;
                for row in glasmio_dock_rows(state.dock_theme) {
                    let title = dock_theme_options()
                        .into_iter()
                        .find(|option| option.key == row.key)
                        .map(|option| resolve_string(option.label))
                        .unwrap_or_default();
                    if show_settings_check_row(
                        ui,
                        scheme,
                        style,
                        &title,
                        row.selected,
                        row.show_top_separator,
                    ) {
                        if let Some(next) = select_dock_theme(state.dock_theme, row.key) {
                            action = Some(AppearancePageAction::DockTheme(next));
                        }
                    }
                }
            } else {
                let options: Vec<SegmentOption<&'static str>> = dock_theme_options()
                    .into_iter()
                    .map(|option| {
                        let label = resolve_string(option.label);
                        match option.badge {
                            Some(badge) => {
                                SegmentOption::with_badge(option.key, label, resolve_string(badge))
                            }
                            None => SegmentOption::new(option.key, label),
                        }
                    })
                    .collect();
                let selected: &'static str = dock_theme_options()
                    .into_iter()
                    .map(|option| option.key)
                    .find(|key| *key == state.dock_theme)
                    .unwrap_or(DOCK_THEME_CLASSIC);
                let picked = show_segmented(
                    ui,
                    scheme,
                    style.liquid_glass,
                    "appearance_dock_theme",
                    &options,
                    &selected,
                );
                if let Some(next) = picked.and_then(|v| select_dock_theme(state.dock_theme, v)) {
                    action = Some(AppearancePageAction::DockTheme(next));
                }
            }
        }
        "appearance_section_course_color" => {
            if let Some(course) = show_course_color_section(ui, scheme, style, &state.course_color)
            {
                action = Some(AppearancePageAction::CourseColor(course));
            }
        }
        _ => {}
    });
    action
}
