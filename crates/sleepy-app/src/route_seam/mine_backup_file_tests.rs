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
    let output = frame(&ctx, &mut app, vec![]);
    let label = resolve_string("settings_backup_restore");
    let position = output
        .shapes
        .iter()
        .find_map(|shape| text_position(&shape.shape, &label))
        .expect("restore row");
    let _ = frame(
        &ctx,
        &mut app,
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
        &ctx,
        &mut app,
        vec![Event::PointerButton {
            pos: position,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
    );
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
