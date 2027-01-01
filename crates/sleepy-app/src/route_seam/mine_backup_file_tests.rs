use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Shape};
use sleepy_app::desktop::file_picker::{BackupFilePicker, SaveFilePicker, SaveFileRequest};
use sleepy_app::host::repo::Repo;
use sleepy_app::render::strings::resolve_string;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
use std::{path::PathBuf, sync::Arc};

struct Picker(PathBuf);
impl SaveFilePicker for Picker {
    fn save_file(&self, _: &SaveFileRequest) -> Option<PathBuf> {
        panic!("restore must not save")
    }
}
impl BackupFilePicker for Picker {
    fn open_backup(&self, _: &str, _: &str) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

struct ExportPicker(Option<PathBuf>);
impl SaveFilePicker for ExportPicker {
    fn save_file(&self, _: &SaveFileRequest) -> Option<PathBuf> {
        self.0.clone()
    }
}
impl BackupFilePicker for ExportPicker {
    fn open_backup(&self, _: &str, _: &str) -> Option<PathBuf> {
        panic!("export must not open")
    }
}

fn frame(ctx: &egui::Context, app: &mut ShellApp, events: Vec<Event>) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(900.0, 1800.0),
            )),
            events,
            time: Some(ctx.input(|input| input.time) + 0.05),
            ..Default::default()
        },
        |ui| {
            paint(
                app,
                ui,
                &sleepy_app::theme::palette::light_scheme(),
                SettingsStyle::resolve(false, false),
            );
        },
    );
    output.textures_delta.clear();
    output
}

fn text_position(shape: &Shape, target: &str) -> Option<Pos2> {
    match shape {
        Shape::Text(text) if text.galley.job.text == target => {
            Some(text.pos + text.galley.size() / 2.0)
        }
        Shape::Vec(shapes) => shapes.iter().find_map(|shape| text_position(shape, target)),
        _ => None,
    }
}

fn click_row(ctx: &egui::Context, app: &mut ShellApp, label: &str) {
    let output = frame(ctx, app, vec![]);
    let position = output
        .shapes
        .iter()
        .find_map(|shape| text_position(&shape.shape, label))
        .expect("settings row");
    let _ = frame(
        ctx,
        app,
        vec![
            Event::PointerMoved(position),
            Event::PointerButton {
                pos: position,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
    );
    let _ = frame(
        ctx,
        app,
        vec![Event::PointerButton {
            pos: position,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
    );
}

#[test]
fn backup_restore_row_opens_picker_then_stages_confirmation_without_database_writes() {
    let dir = crate::TestDataDir::new();
    let path = dir.paths().root().join("selected.sleepybackup");
    std::fs::write(&path, b"backup fixture").unwrap();
    let mut app = ShellApp::with_repo(
        Repo::new(
            sleepy_core::db::open_memory().unwrap(),
            AppPrefs::new(JsonFilePrefs::in_memory()),
            || 0,
        ),
        None,
    );
    let tables = app.repo.get_all_tables();
    let ctx = egui::Context::default();
    sleepy_app::theme::fonts::install_fonts(&ctx);
    *LocalBackupFiles::in_context(&ctx).lock().unwrap() =
        LocalBackupFiles::new(Arc::new(Picker(path.clone())));
    let _ = frame(&ctx, &mut app, vec![]);
    click_row(&ctx, &mut app, &resolve_string("settings_backup_restore"));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !app.backup_chain.show_import_dialog() {
        pump_file_operations(&mut app, &ctx);
        assert!(
            std::time::Instant::now() < deadline,
            "restore picker was not consumed"
        );
        std::thread::yield_now();
    }
    assert_eq!(
        app.backup_chain.pending_import_bytes(),
        Some(b"backup fixture".as_slice())
    );
    assert_eq!(app.repo.get_all_tables(), tables);
    assert!(app.backup_toast.is_none());
    assert_eq!(std::fs::read(path).unwrap(), b"backup fixture");
}

fn export_session(selected: Option<PathBuf>) -> (ShellApp, egui::Context) {
    let conn = sleepy_core::db::open_memory().unwrap();
    let mut app = ShellApp::with_repo(
        Repo::new(conn, AppPrefs::new(JsonFilePrefs::in_memory()), || {
            1_700_000_000_000
        }),
        None,
    );
    app.repo
        .insert_table(sleepy_core::model::TimeTable {
            name: "甲".to_owned(),
            start_date: "2026-09-07".to_owned(),
            max_week: 20,
            nodes_per_day: 12,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..sleepy_core::model::TimeTable::default()
        })
        .unwrap();
    app.reload_data();
    let ctx = egui::Context::default();
    sleepy_app::theme::fonts::install_fonts(&ctx);
    *LocalBackupFiles::in_context(&ctx).lock().unwrap() =
        LocalBackupFiles::new(Arc::new(ExportPicker(selected)));
    let _ = frame(&ctx, &mut app, vec![]);
    (app, ctx)
}

fn wait_export_finished(app: &mut ShellApp, ctx: &egui::Context) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.backup_chain.migration_busy() {
        pump_file_operations(app, ctx);
        assert!(
            std::time::Instant::now() < deadline,
            "export picker was not consumed"
        );
        std::thread::yield_now();
    }
}

#[test]
fn export_row_writes_selected_file_and_reports_success() {
    let dir = crate::TestDataDir::new();
    let path = dir.paths().root().join("out.sleepybackup");
    let (mut app, ctx) = export_session(Some(path.clone()));
    click_row(&ctx, &mut app, &resolve_string("settings_backup_create"));
    wait_export_finished(&mut app, &ctx);
    assert!(std::fs::read(&path).unwrap().starts_with(b"PK"));
    assert_eq!(app.pending_export_filename, None);
    assert_eq!(
        app.backup_chain.take_toast(),
        Some(resolve_string("settings_migration_export_ok"))
    );
}

#[test]
fn export_cancel_is_silent_and_releases_busy() {
    let (mut app, ctx) = export_session(None);
    click_row(&ctx, &mut app, &resolve_string("settings_backup_create"));
    wait_export_finished(&mut app, &ctx);
    assert_eq!(app.backup_chain.take_toast(), None);
    assert_eq!(app.pending_export_filename, None);
}

#[test]
fn backup_toast_is_forwarded_to_import_notice_queue() {
    let (mut app, ctx) = export_session(None);
    app.backup_toast = Some("提示".to_owned());
    pump_frame(&mut app, &ctx);
    assert_eq!(app.backup_toast, None);
    assert_eq!(
        app.import_notice_queue.back().map(String::as_str),
        Some("提示")
    );
}
