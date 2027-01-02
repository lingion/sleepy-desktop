//! B00 路由接缝预埋: `MineRoute::AllTables` 分支绘制体原样搬迁, 行为零变化。
use crate::ShellApp;
use sleepy_app::render::manage::{show_all_tables, TablesPageAction};
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
) {
    // 义务 11: 真实表集合/选中态/当前周 + 学校目录(教务更新入口判定)。
    let tables = app.pipeline.tables().to_vec();
    let selected = app.pipeline.selected_table_id().unwrap_or(0);
    let current_week = app.pipeline.current_week();
    let action = show_all_tables(
        ui,
        scheme,
        ui_style,
        &tables,
        selected,
        current_week,
        &app.catalog,
    );
    match action {
        Some(TablesPageAction::Edit(id)) => app.open_edit_table(id),
        // app-closeout 义务 8c: 新建键 = onCreateNewTable
        // (AllTablesScreen.kt:286-296 → MainActivity.kt:310-312
        // createTableAndEdit), 不是导入壳。
        Some(TablesPageAction::CreateNew) => app.create_table_and_edit(),
        Some(TablesPageAction::Select(id)) => {
            // AllTablesScreen.kt:140-146: 点非当前行 selectTable,
            // 留在本页(v7.10.16w 选中态就地高亮)。
            if sleepy_app::screens::manage::tables::table_tap_decision(selected, id)
                != sleepy_app::screens::manage::tables::TableTapDecision::Noop
            {
                let now = app.data_now();
                app.pipeline.select_table(&mut app.repo, id, now);
                app.schedule_week = app.pipeline.selected_week();
                app.schedule_max_week = app.pipeline.display_max_week();
            }
        }
        Some(TablesPageAction::Copy(id)) => {
            // :211-224 复制先命名弹窗(suggestUniqueName 预填)。
            let periods = app.repo.get_all_period_tables();
            app.copy_dialog =
                sleepy_app::screens::manage::tables::open_table_copy_dialog(&tables, &periods, id);
        }
        Some(TablesPageAction::UpdateFromJw(id)) => app.start_jw_update(id),
        None => {}
    }
    app.paint_copy_dialog(ui, scheme);
}
