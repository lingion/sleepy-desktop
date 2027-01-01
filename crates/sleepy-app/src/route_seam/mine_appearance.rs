//! B00 路由接缝预埋: `MineRoute::Appearance` 分支绘制体原样搬迁, 行为零变化。
//! 后续 C09c 落地时只改本文件, 不再触碰 main.rs。
//! 批次6(G10-016): 深浅切换接通持久化+回调, 沿用 `AppearanceScreen.kt:193-200`。
use crate::ShellApp;
use sleepy_app::render::settings::custom_theme::show_grid;
use sleepy_app::render::settings::show_appearance_sections;
use sleepy_app::screens::mine::settings::appearance::{
    theme_mode_change_effect, theme_mode_options,
};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::custom::CustomThemeStore;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let current = app.appearance_mode.clone();
    let mut picked: Option<&'static str> = None;
    let themes = CustomThemeStore::get_all(app.repo.prefs().store());
    let selected = app.repo.prefs().get_theme_key();
    let mut grid_action = None;
    sleepy_app::render::settings::with_settings_page_insets(
        ui,
        sleepy_app::render::settings::APPEARANCE_PAGE_MARGIN,
        |ui| {
            show_appearance_sections(ui, scheme, settings_style, |ui, key| {
                if key == "appearance_section_theme" {
                    for (mode_key, label) in theme_mode_options() {
                        if ui
                            .selectable_label(mode_key == current.as_str(), label)
                            .clicked()
                        {
                            picked = Some(mode_key);
                        }
                    }
                    grid_action = show_grid(
                        ui,
                        scheme,
                        settings_style,
                        &themes,
                        &selected,
                        scheme.background.r() < 128,
                    );
                }
            });
        },
    );
    if let Some(action) = grid_action {
        super::custom_theme_editor::dispatch_grid(app, action);
    }
    if let Some(mode) = picked {
        let course_color_mode = app.repo.prefs().get_course_color_mode();
        if let Some(effect) = theme_mode_change_effect(mode, &current, course_color_mode) {
            // :193 AppPrefs.setThemeMode(context, mode) — 写穿 prefs store。
            app.repo.prefs_mut().set_theme_mode(effect.new_mode);
            // :193 onThemeModeChange(mode) — 宿主会话态同步回调对位。
            app.appearance_mode = effect.new_mode.to_owned();
            if effect.recalc_courses {
                // TODO(G10-016 后续批次): :199 recalcAllCourses() 与 refreshWidgets()
                // 在桌面尚无对位管线(跨课程持久化色相重算 / 悬浮小组件刷新触发均落在
                // host/repo.rs 与 widgets 刷新批次, 不在本批文件范围 `appearance.rs`
                // 内), 此处先完成可调用+可测的换档决策与持久化, 重算与刷新接线留给
                // 对应批次补齐, 不在此处臆造行为。
            }
        }
    }
}
