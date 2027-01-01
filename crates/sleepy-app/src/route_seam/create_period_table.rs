//! G01：新建路由在 push_subpage 中创建一次草稿并进入现有 PeriodEdit。
//! 兼容分派同样复用编辑器；保存、弹窗、返回和未保存丢弃只有一套实现。
use crate::ShellApp;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
) {
    super::period_edit::paint(app, ui, scheme, style);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Subpage;
    use sleepy_app::host::repo::Repo;
    use sleepy_app::render::strings::{current_ui_locale, resolve_string, set_ui_locale};
    use sleepy_app::screens::mine::model::MineRoute;
    use sleepy_app::screens::mine::settings::layout::SettingsStyle;
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

    fn app(locale: &str, style: UiStyle) -> ShellApp {
        set_ui_locale(locale);
        let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        prefs.set_language(locale);
        prefs.set_ui_style(style);
        let repo: Repo<JsonFilePrefs, fn() -> i64> =
            Repo::new(sleepy_core::db::open_memory().unwrap(), prefs, || 0);
        let mut app = ShellApp::with_repo(repo, None);
        app.push_subpage(Subpage::Mine(MineRoute::PeriodTables));
        app
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        ctx
    }

    fn frame(
        app: &mut ShellApp,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let pane = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 1600.0));
        let page = *app.subpages.last().unwrap();
        let style = SettingsStyle::resolve(
            app.repo.prefs().get_ui_style() == UiStyle::LiquidGlass,
            true,
        );
        let ui_style =
            sleepy_app::host::prefs_bridge::to_shell_ui_style(app.repo.prefs().get_ui_style());
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(pane),
                events,
                ..Default::default()
            },
            |ui| {
                ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
                    ui.set_clip_rect(pane);
                    app.paint_subpage(ui, page, &light_scheme(), style, ui_style, false);
                });
            },
        );
        output.textures_delta.clear();
        output
    }

    fn text_rect(output: &egui::FullOutput, text: &str) -> egui::Rect {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(value) if value.galley.text() == text => {
                    Some(egui::Rect::from_min_size(value.pos, value.galley.size()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing text {text:?}"))
    }

    fn click(pos: egui::Pos2) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ]
    }

    #[test]
    fn list_new_uses_shared_editor_and_back_discards_one_draft_in_five_locales() {
        let original_locale = current_ui_locale();
        // 固定安卓 strings.xml 的 period_table_new，简体中文取 values-zh-rCN。
        for (locale, expected_name) in [
            ("zh-CN", "新建作息表"),
            ("en", "New bell schedule"),
            ("es", "Nuevo horario de períodos"),
            ("ja", "新しい時程表"),
            ("zh-TW", "新增作息表"),
        ] {
            for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
                let mut app = app(locale, style);
                let before = app.repo.get_all_period_tables().len();
                let ctx = context();
                let list = frame(&mut app, &ctx, vec![]);
                frame(
                    &mut app,
                    &ctx,
                    click(text_rect(&list, expected_name).center()),
                );
                assert_eq!(
                    app.subpages,
                    vec![Subpage::Mine(MineRoute::PeriodTables), Subpage::PeriodEdit]
                );
                let state = app.period_edit.as_ref().unwrap();
                assert!(state.unsaved_new);
                let id = state.table.id;
                assert_eq!(state.form.name, expected_name);
                assert_eq!(app.repo.get_period(id).unwrap().name, expected_name);
                assert_eq!(app.repo.get_all_period_tables().len(), before + 1);

                app.period_edit.as_mut().unwrap().form.name = "Unfinished draft".into();
                app.push_subpage(Subpage::CreatePeriodTable);
                assert_eq!(app.repo.get_all_period_tables().len(), before + 1);
                assert_eq!(app.period_edit.as_ref().unwrap().table.id, id);
                assert_eq!(
                    app.period_edit.as_ref().unwrap().form.name,
                    "Unfinished draft"
                );
                let editor = frame(&mut app, &ctx, vec![]);
                for key in [
                    "period_tables_title",
                    "period_table_name_label",
                    "edit_table_time_slots",
                    "edit_table_save",
                ] {
                    assert!(text_rect(&editor, &resolve_string(key)).is_positive());
                }
                frame(&mut app, &ctx, click(text_rect(&editor, "←").center()));
                assert_eq!(app.subpages, vec![Subpage::Mine(MineRoute::PeriodTables)]);
                assert!(app.period_edit.is_none());
                assert!(app.repo.get_period(id).is_none());
                assert_eq!(app.repo.get_all_period_tables().len(), before);
            }
        }
        set_ui_locale(&original_locale);
    }

    #[test]
    fn create_route_reuses_save_preview_and_reads_saved_values_back() {
        let original_locale = current_ui_locale();
        for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
            let mut app = app("en", style);
            app.push_subpage(Subpage::CreatePeriodTable);
            let state = app.period_edit.as_mut().unwrap();
            let id = state.table.id;
            state.form.name = "Saved bell schedule".into();
            state.form.rows[0].end = "08:46".into();
            let ctx = context();
            let editor = frame(&mut app, &ctx, vec![]);
            frame(
                &mut app,
                &ctx,
                click(text_rect(&editor, &resolve_string("edit_table_save")).center()),
            );
            assert!(app.period_edit.as_ref().unwrap().pending.preview.is_some());
            let preview = frame(&mut app, &ctx, vec![]);
            frame(
                &mut app,
                &ctx,
                click(
                    text_rect(&preview, &resolve_string("period_table_preview_confirm")).center(),
                ),
            );
            assert_eq!(app.subpages, vec![Subpage::Mine(MineRoute::PeriodTables)]);
            assert!(app.period_edit.is_none());
            let saved = app.repo.get_period(id).unwrap();
            assert_eq!(saved.name, "Saved bell schedule");
            let rows = sleepy_core::time_table::parse_time_slot_rows(&saved.time_json);
            assert_eq!(rows[0].end, "08:46");
            assert_eq!(saved.nodes_per_day as usize, rows.len());
            app.open_period_edit(id);
            assert!(app.handle_subpage_esc());
            assert_eq!(app.repo.get_period(id).unwrap(), saved);

            app.push_subpage(Subpage::CreatePeriodTable);
            let discarded_id = app.period_edit.as_ref().unwrap().table.id;
            assert!(app.handle_subpage_esc());
            assert!(app.repo.get_period(discarded_id).is_none());
            assert!(app.repo.get_period(id).is_some());
            assert_eq!(app.subpages, vec![Subpage::Mine(MineRoute::PeriodTables)]);
        }
        set_ui_locale(&original_locale);
    }
}
