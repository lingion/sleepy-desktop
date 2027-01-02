//! `Subpage::TableHoliday(table_id)` 分派点: 复用 `mine_holiday` 的共用
//! 页面主体, 携带打开时的课表编号 (对位安卓 `SleepyNavHost.kt:436-443`
//! `TableHoliday(tableId)` → `HolidaySettingsScreen(initialTableId)`)。
//! 入口按钮接线留给后续批次。
use crate::ShellApp;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    table_id: i64,
) {
    super::mine_holiday::paint(app, ui, scheme, settings_style, Some(table_id));
}
