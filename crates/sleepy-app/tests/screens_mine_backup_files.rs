//! P06 / M-099: native dialog decisions, atomic publication and launcher callbacks.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sleepy_app::desktop::file_picker::{
    open_backup_with_picker, save_file_with_picker, write_new_file, BackupFilePicker,
    FileSelection, SaveFilePicker, SaveFileRequest,
};
use sleepy_app::host::backup_chain::{BackupChain, PrefsFiles};
use sleepy_app::host::repo::Repo;
use sleepy_app::render::strings::{resolve_string, resolve_string_locale};
use sleepy_app::screens::mine::backup_host::{BackupFileCompletion, LocalBackupFiles};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("sleepy-backup-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[derive(Default)]
struct Picker {
    save: Option<PathBuf>,
    open: Option<PathBuf>,
    requests: Mutex<Vec<SaveFileRequest>>,
}
impl SaveFilePicker for Picker {
    fn save_file(&self, request: &SaveFileRequest) -> Option<PathBuf> {
        self.requests.lock().unwrap().push(request.clone());
        self.save.clone()
    }
}
impl BackupFilePicker for Picker {
    fn open_backup(&self, _: &str, _: &str) -> Option<PathBuf> {
        self.open.clone()
    }
}

#[test]
fn cancelling_backup_dialogs_leaves_files_and_notifications_unchanged() {
    let dir = Directory::new();
    let path = dir.file("existing.sleepybackup");
    fs::write(&path, b"original").unwrap();
    let picker = Picker::default();
    let result = save_file_with_picker(
        &picker,
        &SaveFileRequest::backup("existing.sleepybackup", "en"),
        b"new",
    )
    .unwrap();
    assert_eq!(result, FileSelection::Cancelled);
    assert_eq!(
        open_backup_with_picker(&picker, "en").unwrap(),
        FileSelection::Cancelled
    );
    assert_eq!(fs::read(path).unwrap(), b"original");
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    let mut chain = prepared_export();
    LocalBackupFiles::apply_completion(&mut chain, BackupFileCompletion::Export(Ok(result)));
    LocalBackupFiles::apply_completion(
        &mut chain,
        BackupFileCompletion::Restore(Ok(FileSelection::Cancelled)),
    );
    assert!(!chain.migration_busy());
    assert!(chain.take_toast().is_none());
    assert!(!chain.show_import_dialog());
}

#[test]
fn backup_save_uses_dialog_destination_and_replaces_only_that_file() {
    let dir = Directory::new();
    let chosen = dir.file("chosen.sleepybackup");
    let suggested = dir.file("suggested.sleepybackup");
    fs::write(&chosen, b"old chosen").unwrap();
    fs::write(&suggested, b"old suggestion").unwrap();
    let picker = Picker {
        save: Some(chosen.clone()),
        ..Default::default()
    };
    let request = SaveFileRequest::backup("suggested.sleepybackup", "ja");
    assert_eq!(
        save_file_with_picker(&picker, &request, b"complete backup").unwrap(),
        FileSelection::Selected(chosen.clone())
    );
    assert_eq!(fs::read(chosen).unwrap(), b"complete backup");
    assert_eq!(fs::read(suggested).unwrap(), b"old suggestion");
    assert_eq!(picker.requests.lock().unwrap().as_slice(), &[request]);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
}

#[test]
fn failed_publication_keeps_existing_destination_and_cleans_temporary() {
    let dir = Directory::new();
    let destination = dir.file("existing-directory");
    fs::create_dir(&destination).unwrap();
    fs::write(destination.join("original"), b"keep").unwrap();
    let picker = Picker {
        save: Some(destination.clone()),
        ..Default::default()
    };
    assert!(save_file_with_picker(
        &picker,
        &SaveFileRequest::backup("backup.sleepybackup", "en"),
        b"new"
    )
    .is_err());
    assert_eq!(fs::read(destination.join("original")).unwrap(), b"keep");
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn typed_path_without_dialog_cannot_overwrite_existing_file() {
    let dir = Directory::new();
    let path = dir.file("existing.json");
    fs::write(&path, b"original").unwrap();
    assert!(write_new_file(&path, b"new").is_err());
    assert_eq!(fs::read(path).unwrap(), b"original");
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    assert_eq!(
        write_new_file(Path::new("relative.json"), b"new")
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidInput
    );
}

#[test]
fn restore_selection_stages_bytes_for_confirmation_without_importing() {
    let dir = Directory::new();
    let path = dir.file("backup.sleepybackup");
    fs::write(&path, b"selected bytes").unwrap();
    let picker = Picker {
        open: Some(path.clone()),
        ..Default::default()
    };
    let mut chain = BackupChain::default();
    LocalBackupFiles::apply_completion(
        &mut chain,
        BackupFileCompletion::Restore(open_backup_with_picker(&picker, "es")),
    );
    assert_eq!(
        chain.pending_import_bytes(),
        Some(b"selected bytes".as_slice())
    );
    assert!(chain.show_import_dialog());
    assert_eq!(chain.refresh_widgets_requests(), 0);
    assert!(chain.take_toast().is_none());
    chain.dismiss_import_dialog();
    assert!(chain.pending_import_bytes().is_none());
    assert_eq!(fs::read(path).unwrap(), b"selected bytes");
}

fn prepared_export() -> BackupChain {
    let repo = Repo::new(
        sleepy_core::db::open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        || 0,
    );
    let mut chain = BackupChain::default();
    assert!(chain
        .on_export_click(&repo, &PrefsFiles::in_memory(), 0)
        .is_some());
    assert!(chain.migration_busy());
    chain
}

#[test]
fn backup_file_failures_release_busy_and_report_resource_key_once() {
    let mut chain = prepared_export();
    LocalBackupFiles::apply_completion(
        &mut chain,
        BackupFileCompletion::Export(Err(io::Error::other("disk full"))),
    );
    assert!(!chain.migration_busy());
    assert_eq!(
        chain.take_toast(),
        Some(resolve_string("settings_migration_export_fail"))
    );
    assert!(chain.take_toast().is_none());
    LocalBackupFiles::apply_completion(
        &mut chain,
        BackupFileCompletion::Restore(Err(io::Error::from(io::ErrorKind::PermissionDenied))),
    );
    assert_eq!(
        chain.take_toast(),
        Some(resolve_string("settings_migration_import_fail"))
    );
    assert!(!chain.show_import_dialog());
}

#[test]
fn successful_backup_completion_is_consumed_once_and_context_survives_navigation() {
    let dir = Directory::new();
    let path = dir.file("backup.sleepybackup");
    let ctx = egui::Context::default();
    let picker = Arc::new(Picker {
        save: Some(path.clone()),
        ..Default::default()
    });
    let files = LocalBackupFiles::in_context(&ctx);
    *files.lock().unwrap() = LocalBackupFiles::new(picker.clone());
    assert!(files.lock().unwrap().start_export(
        &ctx,
        SaveFileRequest::backup("backup.sleepybackup", "en"),
        b"backup".to_vec()
    ));
    assert!(!files.lock().unwrap().start_restore(&ctx, "en".into()));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        if let Some(completion) = LocalBackupFiles::in_context(&ctx).lock().unwrap().poll() {
            assert!(
                matches!(&completion, BackupFileCompletion::Export(Ok(FileSelection::Selected(selected))) if selected == &path)
            );
            let mut chain = prepared_export();
            LocalBackupFiles::apply_completion(&mut chain, completion);
            assert!(!chain.migration_busy());
            assert_eq!(
                chain.take_toast(),
                Some(resolve_string("settings_migration_export_ok"))
            );
            assert!(chain.take_toast().is_none());
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "worker did not complete"
        );
        std::thread::yield_now();
    }
    assert!(!files.lock().unwrap().is_busy());
    assert!(files.lock().unwrap().poll().is_none());
    assert_eq!(picker.requests.lock().unwrap().len(), 1);
    assert_eq!(fs::read(path).unwrap(), b"backup");
}

#[test]
fn oversized_backup_is_rejected_before_allocating_or_showing_import_dialog() {
    let dir = Directory::new();
    let path = dir.file("large.sleepybackup");
    fs::File::create(&path)
        .unwrap()
        .set_len(sleepy_core::backup::MAX_BACKUP_BYTES + 1)
        .unwrap();
    let picker = Picker {
        open: Some(path),
        ..Default::default()
    };
    let result = open_backup_with_picker(&picker, "en");
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
}

#[test]
fn backup_dialog_filter_and_title_are_present_in_every_repository_locale() {
    for locale in ["zh-CN", "en", "es", "ja", "zh-TW"] {
        let request = SaveFileRequest::backup("sleepy-backup-20270101-120000.sleepybackup", locale);
        assert_eq!(request.extensions, ["sleepybackup", "zip"]);
        assert_eq!(
            request.title,
            resolve_string_locale("settings_backup_create", locale)
        );
        assert_eq!(
            request.filter_name,
            resolve_string_locale("desktop_backup_file_filter", locale)
        );
        assert_ne!(request.filter_name, "desktop_backup_file_filter");
    }
}
