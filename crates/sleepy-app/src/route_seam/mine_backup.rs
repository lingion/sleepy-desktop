//! P06：备份恢复经系统选择器读入，主线程再显示合并或覆盖确认。
use crate::ShellApp;
use sleepy_app::desktop::file_picker::SaveFileRequest;
use sleepy_app::render::settings::show_backup_page;
use sleepy_app::screens::mine::backup_host::LocalBackupFiles;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

#[cfg(test)]
#[path = "mine_backup_file_tests.rs"]
mod file_tests;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    pump_file_operations(app, ui.ctx());
    let files = LocalBackupFiles::in_context(ui.ctx());
    let file_busy = files.lock().unwrap().is_busy();
    // 义务 11: 双 busy 真值 + 行点击路由(BackupScreen.kt:322-400)。
    let clicked = show_backup_page(
        ui,
        scheme,
        settings_style,
        app.backup_chain.migration_busy() || file_busy,
        app.backup_chain.webdav_busy(),
    );
    match clicked {
        Some("backup_local_create") => {
            if let Some((name, bytes)) = app.on_backup_export_click() {
                let request = SaveFileRequest::backup(&name, &app.repo.prefs().get_language());
                let started = files.lock().unwrap().start_export(ui.ctx(), request, bytes);
                if !started {
                    app.backup_chain.export_launcher_result(false, false);
                    app.pending_export_filename = None;
                }
            }
        }
        Some("backup_local_restore") => {
            files
                .lock()
                .unwrap()
                .start_restore(ui.ctx(), app.repo.prefs().get_language());
        }
        _ => {}
    }
    // app-closeout 义务 1: WebDav 卡真行序消费 + 三弹窗
    // (BackupScreen.kt:400-407/:412-463)。
    app.paint_webdav_card(ui, scheme, settings_style);
    app.paint_webdav_settings_dialog(ui, scheme);
    app.paint_webdav_upload_confirm(ui, scheme);
    app.paint_webdav_remote_dialog(ui, scheme);
    app.paint_backup_import_dialog(ui, scheme, settings_style);
    app.drain_backup_toasts();
    app.drain_webdav_toasts();
}

/// P00: pump_frame calls this every frame, so leaving the backup page cannot strand a job.
pub(crate) fn pump_file_operations(app: &mut ShellApp, ctx: &egui::Context) {
    let files = LocalBackupFiles::in_context(ctx);
    let mut files = files.lock().unwrap();
    if let Some(completion) = files.poll() {
        let exported = matches!(
            &completion,
            sleepy_app::screens::mine::backup_host::BackupFileCompletion::Export(_)
        );
        LocalBackupFiles::apply_completion(&mut app.backup_chain, completion);
        if exported {
            app.pending_export_filename = None;
        }
    }
    if files.is_busy() {
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
}

pub(crate) fn pump_frame(app: &mut ShellApp, ctx: &egui::Context) {
    pump_file_operations(app, ctx);
    app.drain_backup_toasts();
    if let Some(message) = app.backup_toast.take() {
        app.import_notice_queue.push_back(message);
    }
}
