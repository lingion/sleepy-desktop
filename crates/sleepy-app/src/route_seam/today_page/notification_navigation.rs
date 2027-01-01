//! Notification navigation waits for drafts, then uses the ordinary subpage back entry.
use crate::{MineRoute, ShellApp, Subpage};
use sleepy_app::desktop::platform::notify::AgendaNotificationAction;
use sleepy_app::render::period_edit::PeriodEditState;
use sleepy_app::screens::edit::course_editor::CourseEditor;
use sleepy_app::screens::manage::edit_table::TimeSlotEditorUiState;
use sleepy_app::shell::tabs::Tab;
use sleepy_core::time_table::{build_time_json_from_rows, parse_time_slot_rows, TimeSlotRow};

pub(super) fn poll(
    app: &mut ShellApp,
    ctx: &egui::Context,
    incoming: Option<AgendaNotificationAction>,
    now_epoch_ms: i64,
) {
    if let Some(action) = incoming.filter(|a| a.date_for_action(None, now_epoch_ms).is_some()) {
        app.pending_notification_agenda = Some(action);
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    if app.host.session().selected() != Tab::Today {
        app.notification_agenda_date = None;
    }
    let Some(action) = app.pending_notification_agenda else {
        return;
    };
    if action.date_for_action(None, now_epoch_ms).is_none() {
        app.pending_notification_agenda = None;
        return;
    }
    if has_pending_edit_or_write(app, ctx) {
        // No worker or UI wait. Recheck after UI back/save events later in this
        // frame, and wake at expiry even if the user leaves the window idle.
        let remaining = action
            .expires_at_epoch_ms
            .saturating_sub(now_epoch_ms)
            .clamp(1, i64::from(i32::MAX)) as u64;
        ctx.request_repaint_after(std::time::Duration::from_millis(remaining.min(250)));
        return;
    }
    while !app.subpages.is_empty() {
        let depth = app.subpages.len();
        // This is also the Esc entry: pending-new cleanup and per-page back guards
        // stay owned by their original handlers. Never replace them with a stack clear.
        if !app.handle_subpage_esc() || app.subpages.len() >= depth {
            return;
        }
    }
    app.pending_notification_agenda = None;
    app.host.session_mut().select(Tab::Today);
    app.notification_agenda_date = Some(action.date);
    app.detail_sheet = None;
    app.detail_course = None;
    app.detail_schedule_inputs = None;
}

fn has_pending_edit_or_write(app: &ShellApp, ctx: &egui::Context) -> bool {
    if app.backup_chain.migration_busy()
        || app.backup_chain.webdav_busy()
        || app.backup_chain.show_import_dialog()
        || app.occurrence_editor.as_ref().is_some_and(|s| !s.dismissed)
        || app.float_handler.as_ref().is_some_and(|s| s.busy())
        || app.quick_add_state.selection.is_some()
        // poll runs before this frame's fields consume text/IME events.
        || ctx.egui_wants_keyboard_input()
        || app
            .webdav
            .as_ref()
            .is_some_and(|s| s.show_settings || s.show_upload_confirm || s.show_remote)
        || egui::Popup::is_any_open(ctx)
        || (app.detail_sheet.is_none() && ctx.memory(|m| m.top_modal_layer().is_some()))
    {
        return true;
    }
    // Check every layer before popping any: a child page must not hide its parent's draft.
    app.subpages.iter().any(|page| match page {
        Subpage::EditTable => table_has_draft(app),
        Subpage::CourseEdit => course_has_draft(app),
        Subpage::PeriodEdit => app.period_edit.as_ref().is_some_and(|state| {
            let baseline = PeriodEditState::new(
                state.table.clone(),
                parse_time_slot_rows(&state.table.time_json),
                false,
            );
            state.unsaved_new
                || state.saving
                || state.form != baseline.form
                || time_input_has_draft(&state.editor, &state.form.rows)
                || state.pending.table.is_some()
                || state.pending.preview.is_some()
                || state.show_delete_confirm
                || state.show_copy_dialog
                || state.show_share_sheet
        }),
        Subpage::ImportEntry => {
            !app.import_text.is_empty()
                || app.import_parsed.is_some()
                || app.import_preview.is_some()
                || app.pending_selection_preview.is_some()
                || app.pending_jw_update_confirm.is_some()
                || app.import_file_pick_rx.is_some()
                || app.pending_diag_dump.is_some()
                || app.diag_dump_busy
                || app.import_state.as_ref().is_some_and(|state| {
                    !state.dismiss_allowed()
                        || state.parse_enabled()
                        || state.has_preview()
                        || state.pending_selection()
                })
        }
        // Native login and UI-owned editors do not expose a complete draft snapshot.
        // Preserve the whole session until the user returns from that workflow.
        Subpage::JwWebViewLogin
        | Subpage::SchoolSelect
        | Subpage::WidgetEdit(_)
        | Subpage::CustomThemeEditor
        | Subpage::CreatePeriodTable
        | Subpage::Holiday
        | Subpage::TableHoliday(_)
        | Subpage::Mine(MineRoute::Holiday) => true,
        _ => false,
    })
}

fn time_input_has_draft(editor: &TimeSlotEditorUiState, rows: &[TimeSlotRow]) -> bool {
    editor
        .number_buffers
        .values()
        .any(|(value, text)| *text != value.to_string())
        || editor.editor_rows.as_ref().is_some_and(|draft| {
            draft.iter().any(|r| r.pending_manual_insertion)
                || draft.iter().map(|r| &r.row).ne(rows.iter())
        })
}

fn table_has_draft(app: &ShellApp) -> bool {
    if app.edit_pending_new.is_some()
        || app.show_conflict_sheet
        || app.pending_rebind.is_some()
        || app.delete_table_confirm.is_some()
    {
        return true;
    }
    let Some(table) = app.edit_table_id.and_then(|id| app.repo.get_table(id)) else {
        return false;
    };
    let form = &app.edit_form;
    form.name != table.name
        || form.start_date != table.start_date
        || form.max_week_text != table.max_week.to_string()
        || app.edit_pending_bind != table.period_table_id
        || build_time_json_from_rows(&form.rows) != form.baseline_time_json
        || form.stored_config.as_ref().is_some_and(|config| {
            serde_json::to_string(config).unwrap_or_default() != form.baseline_config_json
        })
        || app
            .edit_policy
            .as_ref()
            .is_some_and(|s| s.has_schedule_changed())
        || time_input_has_draft(&app.edit_editor_state, &form.rows)
}

fn course_has_draft(app: &ShellApp) -> bool {
    let Some(editor) = app.course_editor.as_ref() else {
        return false;
    };
    if editor.saving
        || editor.carried.is_some()
        || editor.dialogs.question.is_some()
        || editor.delete_confirm
        || editor.group_picker.is_some()
        || editor.block_picker.is_some()
        || editor.edge_pick_target.is_some()
        || editor.new_slot_target.is_some()
        || editor.slot_edit_target.is_some()
    {
        return true;
    }
    let time_json = app
        .pipeline
        .effective_render_time_json()
        .unwrap_or_else(|| sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned());
    let mut baseline = CourseEditor::new(
        editor.editing_course.clone(),
        editor.initial_slot,
        None,
        sleepy_core::time_table::max_standard_node(&time_json),
    );
    if editor.editing_course.is_some() {
        if let Some(id) = app.pipeline.selected_table_id() {
            baseline.backfill(&app.repo, id, &time_json);
        }
    }
    editor.course_name != baseline.course_name
        || editor.course_alias != baseline.course_alias
        || editor.start_week != baseline.start_week
        || editor.end_week != baseline.end_week
        || editor.blocks != baseline.blocks
        || editor.draft_group_color_hex.is_some()
        || editor.pending_group_color_hex.is_some()
        || !editor.pending_edge_inserts.is_empty()
        || !editor.pending_edge_edits.is_empty()
}

#[cfg(test)]
mod tests;
