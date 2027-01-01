//! 管理页按实例编号打开编辑页，画廊仍走独立子页。
use crate::{ShellApp, Subpage};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::management::ManagementAction;
use sleepy_app::screens::widgets::ui::show_management_rows;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    // D5: 实例集真值消费(此前恒空列表, 创建后管理页看不到实例)。
    let items = sleepy_app::widgets::management::build_placed_items(
        sleepy_app::widgets::forms::all_widget_variants(),
        |variant| {
            app.float_widgets
                .instances()
                .iter()
                .filter(|i| i.request.receiver_name == variant.receiver_name)
                .map(|i| i.widget_id)
                .collect()
        },
        |id| {
            app.float_widgets
                .instances()
                .iter()
                .find(|i| i.widget_id == id)
                .and_then(|i| app.widget_edits.binding(i))
        },
        |table_id| {
            app.pipeline
                .tables()
                .iter()
                .find(|t| t.id == table_id)
                .map(|t| t.name.clone())
        },
    );
    dispatch(app, show_management_rows(ui, scheme, items, settings_style));
}

pub(crate) fn dispatch(app: &mut ShellApp, action: ManagementAction) {
    match action {
        ManagementAction::None => {}
        ManagementAction::OpenGallery => app.push_subpage(Subpage::WidgetGallery),
        ManagementAction::OpenEdit(id) => super::widget_edit::open(app, id),
    }
}
