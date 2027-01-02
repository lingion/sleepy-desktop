//! B00 路由接缝预埋: `paint_mine` 原样搬迁到本文件, 行为零变化。
use crate::{ShellApp, Subpage};
use sleepy_app::render::settings::show_mine_page;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

pub(crate) fn paint_mine(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    ui_style: UiStyle,
) {
    let view = app.mine_model(ui_style);
    if let Some(route) = show_mine_page(ui, scheme, settings_style, &view) {
        app.push_subpage(Subpage::Mine(route));
    }
}
