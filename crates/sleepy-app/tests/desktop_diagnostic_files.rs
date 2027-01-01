//! G06-06f：保存和定位均使用替身，不打开系统文件管理器。
use sleepy_app::desktop::file_picker::{
    reveal_failed_message, reveal_saved_file_with, save_diagnostic_dump_with, FileRevealer,
    FileSelection, SaveFilePicker, SaveFileRequest,
};
use sleepy_app::render::strings::resolve_string_locale;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("sleepy-diag-files-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[derive(Default)]
struct Platform {
    save: Option<PathBuf>,
    requests: Mutex<Vec<SaveFileRequest>>,
    revealed: Mutex<Vec<PathBuf>>,
    fail_reveal: bool,
}
impl SaveFilePicker for Platform {
    fn save_file(&self, request: &SaveFileRequest) -> Option<PathBuf> {
        self.requests.lock().unwrap().push(request.clone());
        self.save.clone()
    }
}
impl FileRevealer for Platform {
    fn reveal_file(&self, path: &Path) -> io::Result<()> {
        assert!(path.is_file(), "只能在真实保存后定位");
        self.revealed.lock().unwrap().push(path.to_owned());
        if self.fail_reveal {
            Err(io::Error::other("file manager unavailable"))
        } else {
            Ok(())
        }
    }
}

#[test]
fn diagnostic_file_is_published_before_reveal_and_path_is_returned() {
    let directory = Directory::new();
    let platform = Platform::default();
    let FileSelection::Selected(receipt) = save_diagnostic_dump_with(
        &directory.0,
        "dump.zip",
        b"safe zip bytes",
        "en",
        &platform,
        &platform,
    )
    .unwrap() else {
        panic!("saved")
    };
    assert_eq!(fs::read(&receipt.path).unwrap(), b"safe zip bytes");
    assert!(receipt.reveal_error.is_none());
    assert_eq!(
        platform.revealed.lock().unwrap().as_slice(),
        &[receipt.path]
    );
    assert!(platform.requests.lock().unwrap().is_empty());
}

#[test]
fn repeated_diagnostic_name_opens_save_dialog_and_cancel_preserves_old_file() {
    let directory = Directory::new();
    let platform = Platform::default();
    let FileSelection::Selected(first) = save_diagnostic_dump_with(
        &directory.0,
        "dump.zip",
        b"original",
        "en",
        &platform,
        &platform,
    )
    .unwrap() else {
        panic!("saved")
    };
    let second = save_diagnostic_dump_with(
        &directory.0,
        "dump.zip",
        b"replacement",
        "en",
        &platform,
        &platform,
    )
    .unwrap();
    assert!(matches!(second, FileSelection::Cancelled));
    assert_eq!(fs::read(first.path).unwrap(), b"original");
    assert_eq!(platform.requests.lock().unwrap().len(), 1);
    assert_eq!(platform.revealed.lock().unwrap().len(), 1);
}

#[test]
fn diagnostic_name_collision_replaces_only_the_dialog_selected_destination() {
    let directory = Directory::new();
    let platform = Platform::default();
    let FileSelection::Selected(first) = save_diagnostic_dump_with(
        &directory.0,
        "dump.zip",
        b"original",
        "ja",
        &platform,
        &platform,
    )
    .unwrap() else {
        panic!("saved")
    };
    let alternate = directory.0.join("chosen.zip");
    fs::write(&alternate, b"old alternate").unwrap();
    let platform = Platform {
        save: Some(alternate.clone()),
        ..Default::default()
    };
    let FileSelection::Selected(saved) = save_diagnostic_dump_with(
        &directory.0,
        "dump.zip",
        b"replacement",
        "ja",
        &platform,
        &platform,
    )
    .unwrap() else {
        panic!("saved")
    };
    assert_eq!(saved.path, alternate);
    assert_eq!(fs::read(saved.path).unwrap(), b"replacement");
    assert_eq!(fs::read(first.path).unwrap(), b"original");
    assert_eq!(platform.requests.lock().unwrap()[0].extensions, ["zip"]);
}

#[test]
fn reveal_failure_retains_saved_file_and_localized_complete_path() {
    let directory = Directory::new();
    let platform = Platform {
        fail_reveal: true,
        ..Default::default()
    };
    let FileSelection::Selected(receipt) = save_diagnostic_dump_with(
        &directory.0,
        "dump.zip",
        b"safe",
        "en",
        &platform,
        &platform,
    )
    .unwrap() else {
        panic!("saved")
    };
    assert!(receipt.reveal_error.is_some());
    assert_eq!(fs::read(&receipt.path).unwrap(), b"safe");
    for locale in ["zh-CN", "en", "es", "ja", "zh-TW"] {
        assert!(
            reveal_failed_message(&receipt.path, locale).contains(receipt.path.to_str().unwrap())
        );
        for key in [
            "desktop_file_reveal",
            "desktop_save_to_file",
            "desktop_diagnostic_file_filter",
        ] {
            assert_ne!(resolve_string_locale(key, locale), key);
        }
    }
}

#[test]
fn failed_save_and_missing_file_never_launch_file_manager() {
    let directory = Directory::new();
    let platform = Platform::default();
    let file = directory.0.join("not-a-directory");
    fs::write(&file, b"keep").unwrap();
    assert!(
        save_diagnostic_dump_with(&file, "dump.zip", b"bytes", "en", &platform, &platform).is_err()
    );
    assert!(save_diagnostic_dump_with(
        &directory.0,
        "../dump.zip",
        b"bytes",
        "en",
        &platform,
        &platform
    )
    .is_err());
    assert!(reveal_saved_file_with(&platform, &directory.0.join("missing.zip")).is_err());
    assert!(platform.revealed.lock().unwrap().is_empty());
    assert_eq!(fs::read(file).unwrap(), b"keep");
}
