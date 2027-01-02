//! `Subpage::Holiday` 分派点: 复用 `mine_holiday` 的共用页面主体,
//! 不携带初始课表 (对位 android `initialTableId == null`), 页内以
//! 当前选中课表为准。入口按钮接线留给后续批次。
use crate::ShellApp;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    super::mine_holiday::paint(app, ui, scheme, settings_style, None);
}
