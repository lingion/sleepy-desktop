//! B00 路由接缝预埋: `MineRoute::Appearance` 分支绘制体原样搬迁, 行为零变化。
//! 后续 C09c 落地时只改本文件, 不再触碰 main.rs。
//! 批次6(G10-016): 深浅切换接通持久化+回调, 沿用 `AppearanceScreen.kt:193-200`。
//! 整页绘制在库内 `appearance_page::show_appearance_page`, 本文件只读设置并分派动作。
use crate::ShellApp;
use sleepy_app::render::settings::appearance_page::{
    show_appearance_page, AppearancePageAction, AppearancePageState,
};
use sleepy_app::render::settings::course_color_section::CourseColorState;
use sleepy_app::screens::mine::settings::appearance::theme_mode_change_effect;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::custom::CustomThemeStore;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let theme_mode = app.repo.prefs().get_theme_mode();
    let theme_key = app.repo.prefs().get_theme_key();
    let dock_theme = app.repo.prefs().get_dock_theme();
    let nav_dock = app.repo.prefs().is_nav_dock();
    let course_colorless = app.repo.prefs().is_course_colorless();
    let course_mode = app.repo.prefs().get_course_color_mode();
    let course_seed = app.repo.prefs().get_course_color_seed_hue();
    let themes = CustomThemeStore::get_all(app.repo.prefs().store());
    let state = AppearancePageState {
        theme_mode: &theme_mode,
        theme_key: &theme_key,
        themes: &themes,
        nav_dock,
        dock_theme: &dock_theme,
        course_color: CourseColorState {
            colorless: course_colorless,
            mode: course_mode,
            seed: course_seed,
            preview_groups: &[],
            persisted_hues: &[],
        },
    };
    let action = show_appearance_page(ui, scheme, settings_style, &state);
    match action {
        Some(AppearancePageAction::ThemeMode(mode)) => {
            let current = app.appearance_mode.clone();
            let course_color_mode = app.repo.prefs().get_course_color_mode();
            if let Some(effect) = theme_mode_change_effect(mode, &current, course_color_mode) {
                // :193 AppPrefs.setThemeMode(context, mode) — 写穿 prefs store。
                app.repo.prefs_mut().set_theme_mode(effect.new_mode);
                // :193 onThemeModeChange(mode) — 宿主会话态同步回调对位。
                app.appearance_mode = effect.new_mode.to_owned();
                if effect.recalc_courses {
                    app.repo.recalc_all_course_hues();
                }
                app.pipeline.request_widgets_refresh();
            }
        }
        Some(AppearancePageAction::Grid(grid)) => {
            super::custom_theme_editor::dispatch_grid(app, grid);
        }
        Some(AppearancePageAction::NavDock(on)) => app.repo.prefs_mut().set_nav_dock(on),
        Some(AppearancePageAction::DockTheme(key)) => app.repo.prefs_mut().set_dock_theme(key),
        // 课程配色动作的宿主分派在后续提交接入, 本提交只画出段落。
        Some(AppearancePageAction::CourseColor(_)) => {}
        None => {}
    }
}
