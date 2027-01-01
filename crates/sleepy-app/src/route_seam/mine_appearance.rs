//! B00 路由接缝预埋: `MineRoute::Appearance` 分支绘制体原样搬迁, 行为零变化。
//! 后续 C09c 落地时只改本文件, 不再触碰 main.rs。
//! 批次6(G10-016): 深浅切换接通持久化+回调, 沿用 `AppearanceScreen.kt:193-200`。
//! 整页绘制在库内 `appearance_page::show_appearance_page`, 本文件只读设置并分派动作。
use crate::ShellApp;
use sleepy_app::host::repo::SqlCourseColorDao;
use sleepy_app::render::settings::appearance_page::{
    show_appearance_page, AppearancePageAction, AppearancePageState,
};
use sleepy_app::render::settings::course_color_section::{CourseColorAction, CourseColorState};
use sleepy_app::render::strings::format_string;
use sleepy_app::screens::mine::settings::appearance::{on_mode_change, theme_mode_change_effect};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::course_color::{hue_of_color, CourseColorDao};
use sleepy_app::theme::custom::CustomThemeStore;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::model::{Course, CourseColor};
use std::collections::HashSet;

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
    let preview_groups = preview_course_groups(app);
    let persisted = persisted_hues(app);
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
            preview_groups: preview_groups.as_slice(),
            persisted_hues: persisted.as_slice(),
        },
    };
    let action = sleepy_app::render::settings::with_settings_page_insets(
        ui,
        sleepy_app::render::settings::APPEARANCE_PAGE_MARGIN,
        |ui| show_appearance_page(ui, scheme, settings_style, &state),
    );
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
        Some(AppearancePageAction::CourseColor(course)) => {
            dispatch_course_color(app, scheme.primary, course);
        }
        None => {}
    }
}

/// 课程配色预览数据(对位 AppearanceScreen.kt 127-140): 默认课表的课程按 id 升序,
/// 跳过空白组, 按组去重保留首个, 最多 5 组; 无默认课表时取全部课程。
fn preview_course_groups(app: &ShellApp) -> Vec<(String, String)> {
    let mut courses: Vec<Course> = match app.repo.get_default_table() {
        Some(table) => app.repo.get_courses(table.id),
        None => app.repo.get_all_courses(),
    };
    courses.sort_by_key(|course| course.id);
    let mut seen: HashSet<String> = HashSet::new();
    let mut groups: Vec<(String, String)> = Vec::new();
    for course in courses {
        if course.group_id.trim().is_empty() || !seen.insert(course.group_id.clone()) {
            continue;
        }
        groups.push((course.group_id, course.course_name));
        if groups.len() == 5 {
            break;
        }
    }
    groups
}

/// 已持久化的课程色相快照(对位 schedule_page 的单表 getHueMap 读取)。
fn persisted_hues(app: &ShellApp) -> Vec<(String, f32)> {
    let mut dao = SqlCourseColorDao::new(app.repo.connection());
    CourseColorDao::get_hue_map(&mut dao, CourseColor::GLOBAL_TABLE_KEY)
}

/// 课程配色动作分派(对位 AppearanceScreen.kt 326-374), 测试可直接调用而无需点击界面。
pub(crate) fn dispatch_course_color(
    app: &mut ShellApp,
    primary: egui::Color32,
    action: CourseColorAction,
) {
    match action {
        CourseColorAction::Uniform => app.repo.prefs_mut().set_course_colorless(true),
        CourseColorAction::Mode(new_mode) => {
            let mode = app.repo.prefs().get_course_color_mode();
            let seed = app.repo.prefs().get_course_color_seed_hue();
            let effect = on_mode_change(mode, seed, new_mode, hue_of_color(primary));
            if effect.clear_colorless {
                app.repo.prefs_mut().set_course_colorless(false);
            }
            if let Some(seed) = effect.seed {
                app.repo.prefs_mut().set_course_color_seed_hue(seed);
            }
            if let Some(mode) = effect.persist_mode {
                app.repo.prefs_mut().set_course_color_mode(mode);
            }
            if effect.recalc {
                app.repo.recalc_all_course_hues();
            }
            if effect.refresh_widgets {
                app.pipeline.request_widgets_refresh();
            }
        }
        CourseColorAction::SeedCommit(hue) => {
            app.repo.prefs_mut().set_course_color_seed_hue(hue);
            app.repo.recalc_all_course_hues();
            app.pipeline.request_widgets_refresh();
        }
        CourseColorAction::Recalc => {
            let count = app.repo.recalc_all_course_hues();
            app.show_about_toast(format_string(
                "course_color_recalc_done",
                &[&count.to_string()],
            ));
            app.pipeline.request_widgets_refresh();
        }
    }
}
