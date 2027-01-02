//! B00 路由接缝预埋: `paint_manage` 原样搬迁到本文件, 行为零变化。
use crate::{ShellApp, Subpage};
use sleepy_app::render::pages::{show_manage_tab_styled, ManageTabAction};
use sleepy_app::screens::mine::model::MineRoute;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

pub(crate) fn paint_manage(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
) {
    // 义务 11: ManagementPage.kt:119 table_info = currentWeek +
    // state.courses.size(当前表课程条数, 非 distinct)。
    let table = app.pipeline.current_table().cloned();
    let current_week = app.pipeline.current_week();
    let course_count = app.pipeline.courses().len();
    match show_manage_tab_styled(
        ui,
        scheme,
        table.as_ref(),
        current_week,
        course_count,
        ui_style,
    ) {
        Some(ManageTabAction::AddTable) => app.push_import_entry(false),
        Some(ManageTabAction::ManualAdd) => app.push_import_entry(true),
        Some(ManageTabAction::PeriodTables) => {
            app.push_subpage(Subpage::Mine(MineRoute::PeriodTables))
        }
        Some(ManageTabAction::Export) => app.push_subpage(Subpage::Export),
        Some(ManageTabAction::AllTables) => app.push_subpage(Subpage::Mine(MineRoute::AllTables)),
        // 无表时 show_manage_tab_styled 不产 EditCurrentTable; 分支保留为完整消费。
        Some(ManageTabAction::EditCurrentTable) => app.push_subpage(Subpage::EditTable),
        None => {}
    }
}
