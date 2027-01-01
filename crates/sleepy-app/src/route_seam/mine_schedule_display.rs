//! B00 路由接缝预埋: `MineRoute::ScheduleDisplay` 分支绘制体原样搬迁, 行为零变化。
use crate::ShellApp;
use sleepy_app::screens::mine::settings::display::{common_rows, grid_rows, week_rows};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let rows = common_rows(false);
    app.paint_common_rows(ui, scheme, settings_style, &rows);
    for row in week_rows(app.repo.prefs().is_week_two_column()) {
        app.paint_display_row(ui, scheme, settings_style, &row);
    }
    for row in grid_rows(false) {
        app.paint_display_row(ui, scheme, settings_style, &row);
    }
    // ScheduleDisplayScreen.kt:220: after grid display, before conflict/holiday settings.
    let open_header = egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(sleepy_app::render::expandable_card::card_corner_dp(
            sleepy_app::render::expandable_card::CardStyle::resolve(settings_style),
        ) as u8)
        .show(ui, |ui| {
            sleepy_app::render::settings::show_settings_row(
                ui,
                scheme,
                settings_style,
                "appearance_period_header",
                None,
                true,
                false,
                false,
                false,
            )
        })
        .inner;
    if open_header {
        super::header_settings::open(app);
    }
}
