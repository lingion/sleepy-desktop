//! “我的”页的小组件入口复用独立 WidgetSettings 实现。
use crate::ShellApp;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    super::widget_settings::paint(app, ui, scheme, settings_style);
}
