//! 课表提醒：独立路由和提醒页内嵌卡共用读写、回声确认及失败反馈。
use crate::ShellApp;
use sleepy_app::render::expandable_card::ExpandableCardState;
use sleepy_app::render::settings::table_reminder::{self, TableReminderAction};
use sleepy_app::render::settings::PAGE_INSET_DP;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::table_reminder::{
    table_reminder_view, TableReminderState, TableRow,
};
use sleepy_app::theme::palette::WakeUpColorScheme;

#[derive(Default)]
pub(crate) struct PageState {
    expanded: ExpandableCardState,
    writes: TableReminderState,
    failure_until: Option<f64>,
}

fn observed_tables(app: &ShellApp) -> Vec<TableRow> {
    app.repo
        .get_reminder_tables()
        .into_iter()
        .map(|table| TableRow {
            id: table.id,
            name: table.name,
            reminder_enabled: table.reminder_enabled,
        })
        .collect()
}

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
) {
    let master = app.repo.prefs().is_reminder_enabled();
    egui::Frame::new()
        .inner_margin(egui::Margin::same(PAGE_INSET_DP as i8))
        .show(ui, |ui| paint_shared(app, ui, scheme, style, master, false));
}

pub(crate) fn paint_card(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    master: bool,
) {
    paint_shared(app, ui, scheme, style, master, true);
}

fn paint_shared(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    master: bool,
    embedded: bool,
) {
    let tables = observed_tables(app);
    let state = &mut app.table_reminder;
    state.writes.acknowledge_observed_tables(Some(&tables));
    let view = table_reminder_view(
        master,
        Some(&tables),
        &state.writes,
        embedded,
        style.is_glasmio(),
    );
    let now = ui.input(|input| input.time);
    let save_failed = state.failure_until.is_some_and(|until| now < until);
    if let Some(until) = state.failure_until.filter(|until| now < *until) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(until - now));
    }
    let action = if embedded {
        table_reminder::show_card(ui, scheme, style, &mut state.expanded, &view, save_failed)
    } else {
        table_reminder::show_content(ui, scheme, style, &view, false, save_failed)
    };
    if let Some(action) = action {
        dispatch(app, action, now);
        ui.ctx().request_repaint();
    }
}

fn dispatch(app: &mut ShellApp, action: TableReminderAction, now: f64) {
    let Some(handle) = app
        .table_reminder
        .writes
        .set_enabled(action.table_id, action.enabled)
    else {
        return;
    };
    match app
        .repo
        .set_table_reminder_enabled(action.table_id, action.enabled)
    {
        Ok(changed) => {
            app.table_reminder.writes.complete_success(handle);
            // 同步 SQLite 写返回后重新读库确认，不能用目标值冒充数据库回声。
            let observed = observed_tables(app);
            app.table_reminder
                .writes
                .acknowledge_observed_tables(Some(&observed));
            app.table_reminder.failure_until = None;
            if changed {
                app.reload_data();
            }
        }
        Err(_) => {
            app.table_reminder.writes.fail(handle);
            app.table_reminder.failure_until = Some(now + 3.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Subpage;
    use sleepy_app::host::repo::Repo;
    use sleepy_app::render::settings::{SWITCH_TRACK_H_DP, SWITCH_TRACK_W_DP};
    use sleepy_app::render::strings::{current_ui_locale, resolve_string, set_ui_locale};
    use sleepy_app::screens::mine::model::MineRoute;
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::model::TimeTable;
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

    fn app() -> (ShellApp, i64) {
        let repo: Repo<JsonFilePrefs, fn() -> i64> = Repo::new(
            sleepy_core::db::open_memory().unwrap(),
            AppPrefs::new(JsonFilePrefs::in_memory()),
            || 1_700_000_000_000,
        );
        let mut app = ShellApp::with_repo(repo, None);
        let id = app
            .repo
            .insert_table(TimeTable {
                name: "My timetable".into(),
                ..TimeTable::default()
            })
            .unwrap();
        app.repo.prefs_mut().set_current_table_id(id);
        app.reload_data();
        (app, id)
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
        style: SettingsStyle,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let pane = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(412.0, 2000.0));
        let page = *app.subpages.last().unwrap();
        let ui_style =
            sleepy_app::host::prefs_bridge::to_shell_ui_style(app.repo.prefs().get_ui_style());
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(pane),
                time: Some(1.0),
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

    fn contains(output: &egui::FullOutput, text: &str) -> bool {
        output.shapes.iter().any(
            |shape| matches!(&shape.shape, egui::Shape::Text(value) if value.galley.text() == text),
        )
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
    fn reminder_card_expands_in_place_with_master_off_and_writes_from_row_or_switch() {
        for style in [
            SettingsStyle::resolve(false, false),
            SettingsStyle::resolve(true, false),
            SettingsStyle::resolve(true, true),
        ] {
            let (mut app, id) = app();
            app.repo.prefs_mut().set_reminder_enabled(false);
            app.push_subpage(Subpage::Mine(MineRoute::Reminder));
            let ctx = context();
            let collapsed = frame(&mut app, &ctx, style, vec![]);
            assert!(!contains(&collapsed, "My timetable"));
            let header =
                text_rect(&collapsed, &resolve_string("settings_table_reminder_scope")).center();
            frame(&mut app, &ctx, style, click(header));
            let expanded = frame(&mut app, &ctx, style, vec![]);
            assert!(contains(
                &expanded,
                &resolve_string("table_reminder_master_off")
            ));
            assert_eq!(app.subpages, vec![Subpage::Mine(MineRoute::Reminder)]);
            let row = text_rect(&expanded, "My timetable");
            frame(&mut app, &ctx, style, click(row.center()));
            assert_eq!(
                app.repo.get_table(id).unwrap().reminder_override,
                Some(false)
            );
            assert!(!app.table_reminder.writes.is_pending(id));
            let updated = frame(&mut app, &ctx, style, vec![]);
            let switch = updated
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(value)
                        if (value.rect.width() - SWITCH_TRACK_W_DP).abs() < 0.5
                            && (value.rect.height() - SWITCH_TRACK_H_DP).abs() < 0.5
                            && (value.rect.center().y - row.center().y).abs() < 1.0 =>
                    {
                        Some(value.rect.center())
                    }
                    _ => None,
                })
                .expect("the timetable switch is painted");
            frame(&mut app, &ctx, style, click(switch));
            assert_eq!(
                app.repo.get_table(id).unwrap().reminder_override,
                Some(true)
            );
            assert!(!app.repo.prefs().is_reminder_enabled());
            assert!(app.handle_subpage_esc());
            assert!(app.subpages.is_empty());
        }
    }

    #[test]
    fn legacy_page_paints_five_locales_and_back_returns_to_parent() {
        let original_locale = current_ui_locale();
        for locale in ["zh-CN", "en", "es", "ja", "zh-TW"] {
            set_ui_locale(locale);
            for style in [
                SettingsStyle::resolve(false, false),
                SettingsStyle::resolve(true, true),
            ] {
                let (mut app, _) = app();
                app.repo.prefs_mut().set_language(locale);
                app.repo.prefs_mut().set_reminder_enabled(true);
                app.push_subpage(Subpage::Mine(MineRoute::Reminder));
                app.push_subpage(Subpage::TableReminder);
                let ctx = context();
                let painted = frame(&mut app, &ctx, style, vec![]);
                assert!(contains(
                    &painted,
                    &resolve_string("settings_table_reminder_scope")
                ));
                assert!(contains(
                    &painted,
                    &resolve_string("table_reminder_subtitle")
                ));
                assert!(contains(&painted, "My timetable"));
                frame(
                    &mut app,
                    &ctx,
                    style,
                    click(text_rect(&painted, "←").center()),
                );
                assert_eq!(app.subpages, vec![Subpage::Mine(MineRoute::Reminder)]);
            }
        }
        set_ui_locale(&original_locale);
    }

    #[test]
    fn failed_write_keeps_database_state_displays_error_and_allows_retry() {
        let (mut app, id) = app();
        app.repo.connection().execute_batch("CREATE TRIGGER reject_reminder BEFORE UPDATE OF reminderEnabled ON time_tables BEGIN SELECT RAISE(ABORT, 'write rejected'); END;").unwrap();
        app.push_subpage(Subpage::TableReminder);
        let ctx = context();
        let style = SettingsStyle::resolve(false, false);
        let painted = frame(&mut app, &ctx, style, vec![]);
        frame(
            &mut app,
            &ctx,
            style,
            click(text_rect(&painted, "My timetable").center()),
        );
        let failed = frame(&mut app, &ctx, style, vec![]);
        assert!(contains(
            &failed,
            &resolve_string("table_reminder_save_failed")
        ));
        assert!(app.repo.get_table(id).unwrap().reminder_enabled);
        assert!(!app.table_reminder.writes.is_pending(id));
        app.repo
            .connection()
            .execute_batch("DROP TRIGGER reject_reminder")
            .unwrap();
        frame(
            &mut app,
            &ctx,
            style,
            click(text_rect(&failed, "My timetable").center()),
        );
        assert_eq!(
            app.repo.get_table(id).unwrap().reminder_override,
            Some(false)
        );
        assert!(app.table_reminder.failure_until.is_none());
    }

    #[test]
    fn pending_row_ignores_clicks_until_database_echo() {
        let (mut app, id) = app();
        app.push_subpage(Subpage::TableReminder);
        let handle = app.table_reminder.writes.set_enabled(id, false).unwrap();
        let ctx = context();
        let style = SettingsStyle::resolve(true, true);
        let painted = frame(&mut app, &ctx, style, vec![]);
        frame(
            &mut app,
            &ctx,
            style,
            click(text_rect(&painted, "My timetable").center()),
        );
        assert!(app.repo.get_table(id).unwrap().reminder_enabled);
        assert!(app.table_reminder.writes.is_pending(id));
        assert_eq!(app.table_reminder.writes.writes_log(), vec![(id, false)]);
        app.table_reminder.writes.complete_success(handle);
        frame(&mut app, &ctx, style, vec![]);
        assert!(
            app.table_reminder.writes.is_pending(id),
            "write completion is not a database echo"
        );
        app.repo.set_table_reminder_enabled(id, false).unwrap();
        frame(&mut app, &ctx, style, vec![]);
        assert!(!app.table_reminder.writes.is_pending(id));
    }

    #[test]
    fn empty_page_and_glass_footer_have_android_order() {
        for style in [
            SettingsStyle::resolve(false, false),
            SettingsStyle::resolve(true, true),
        ] {
            let repo: Repo<JsonFilePrefs, fn() -> i64> = Repo::new(
                sleepy_core::db::open_memory().unwrap(),
                AppPrefs::new(JsonFilePrefs::in_memory()),
                || 0,
            );
            let mut app = ShellApp::with_repo(repo, None);
            app.repo.prefs_mut().set_reminder_enabled(false);
            app.push_subpage(Subpage::TableReminder);
            let painted = frame(&mut app, &context(), style, vec![]);
            let empty = text_rect(&painted, &resolve_string("table_reminder_empty"));
            let subtitle = text_rect(&painted, &resolve_string("table_reminder_master_off"));
            if style.is_glasmio() {
                assert!(empty.bottom() < subtitle.top());
            } else {
                assert!(subtitle.bottom() < empty.top());
            }
        }
    }
}
