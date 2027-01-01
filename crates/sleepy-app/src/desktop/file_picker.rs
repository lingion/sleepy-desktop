//! File 行(ImportSheet.kt:262-283 OpenDocument launcher + :512-520 入口行
//! onClick)桌面折算: 系统选择文件窗口抽 trait 供宿主注入, 真实弹窗(rfd)
//! 只在生产路径发生; 测试注入假现, 不弹真窗口(本机/CI 零 GUI)。

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::render::strings::resolve_string_locale;

/// 选择窗口的可替换接口: 宿主在后台线程调用, 结果经 mpsc 回帧泵消费,
/// 不得阻塞 UI 线程(基线无对位, 桌面独有的同步选择框折算)。
pub trait ImportFilePicker: Send + Sync {
    /// `Some(path)` = 用户选中一个文件; `None` = 取消/未选中, 不视为错误
    /// (对位 :263-264 `uri: Uri? ... uri?.let { ... }`, null 直接跳过)。
    fn pick_file(&self) -> Option<PathBuf>;
}

/// 生产实现: rfd 原生对话框(Windows 原生 / Linux 默认桌面门户
/// xdg-desktop-portal, 不开 gtk3 特性)。过滤项 json/txt/csv/html/ics
/// (安卓 :520 MIME 数组 application/json・text/plain・text/csv・text/html
/// 的桌面扩展名折算, ics 为桌面侧另加) + 一条「所有文件」(对位 `*/*`)。
#[derive(Debug, Default, Clone, Copy)]
pub struct RfdFilePicker;

impl ImportFilePicker for RfdFilePicker {
    fn pick_file(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Sleepy Import", &["json", "txt", "csv", "html", "ics"])
            .add_filter("All Files", &["*"])
            .pick_file()
    }
}

/// A cancelled native dialog has no error or success notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileSelection<T> {
    Cancelled,
    Selected(T),
}

/// Text is resolved on the UI thread, before a native dialog moves to a worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFileRequest {
    pub title: String,
    pub file_name: String,
    pub directory: Option<PathBuf>,
    pub filter_name: String,
    pub extensions: Vec<String>,
}

impl SaveFileRequest {
    pub fn backup(file_name: &str, locale: &str) -> Self {
        Self {
            title: resolve_string_locale("settings_backup_create", locale),
            file_name: file_name.to_owned(),
            directory: dirs::download_dir(),
            filter_name: resolve_string_locale("desktop_backup_file_filter", locale),
            extensions: vec!["sleepybackup".into(), "zip".into()],
        }
    }
}

/// Implementations must return a save path only after native overwrite consent.
/// A path typed into an application field is only a hint for this dialog.
pub trait SaveFilePicker: Send + Sync {
    fn save_file(&self, request: &SaveFileRequest) -> Option<PathBuf>;
}

pub trait BackupFilePicker: SaveFilePicker {
    fn open_backup(&self, title: &str, filter_name: &str) -> Option<PathBuf>;
}

impl SaveFilePicker for RfdFilePicker {
    fn save_file(&self, request: &SaveFileRequest) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new()
            .set_title(&request.title)
            .set_file_name(&request.file_name)
            .add_filter(&request.filter_name, &request.extensions);
        if let Some(directory) = &request.directory {
            dialog = dialog.set_directory(directory);
        }
        dialog.save_file()
    }
}

impl BackupFilePicker for RfdFilePicker {
    fn open_backup(&self, title: &str, filter_name: &str) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_title(title)
            .add_filter(filter_name, &["sleepybackup", "zip"])
            .pick_file()
    }
}

/// No bytes are written before the save dialog returns a selected destination.
pub fn save_file_with_picker<P: SaveFilePicker + ?Sized>(
    picker: &P,
    request: &SaveFileRequest,
    bytes: &[u8],
) -> io::Result<FileSelection<PathBuf>> {
    let Some(path) = picker.save_file(request) else {
        return Ok(FileSelection::Cancelled);
    };
    atomic_write(&path, true, |file| file.write_all(bytes))?;
    Ok(FileSelection::Selected(path))
}

/// Legacy path fields may create a new file, but cannot authorize replacement.
/// Hard-link publication is atomic and fails if another process wins the name.
pub fn write_new_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    atomic_write(path, false, |file| file.write_all(bytes))
}

/// BackupScreen.kt:178-192: read without changing data, then ask merge/overwrite.
/// Bound allocation even when a selected file grows after the dialog closes.
pub fn open_backup_with_picker<P: BackupFilePicker + ?Sized>(
    picker: &P,
    locale: &str,
) -> io::Result<FileSelection<Vec<u8>>> {
    let title = resolve_string_locale("settings_backup_restore", locale);
    let filter = resolve_string_locale("desktop_backup_file_filter", locale);
    let Some(path) = picker.open_backup(&title, &filter) else {
        return Ok(FileSelection::Cancelled);
    };
    let limit = sleepy_core::backup::MAX_BACKUP_BYTES;
    let file = File::open(path)?;
    if file.metadata()?.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "backup too large",
        ));
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "backup too large",
        ));
    }
    Ok(FileSelection::Selected(bytes))
}

struct PendingFile {
    path: PathBuf,
    file: Option<File>,
}

impl Drop for PendingFile {
    fn drop(&mut self) {
        drop(self.file.take());
        let _ = fs::remove_file(&self.path);
    }
}

/// Write and sync a sibling temporary file; never truncate or remove the target.
/// The last fallible operation is publication, so Err keeps the old file intact.
fn atomic_write(
    path: &Path,
    replace_confirmed: bool,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    if !path.is_absolute() || path.file_name().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "absolute file path required",
        ));
    }
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let temporary_path = parent.join(format!(".sleepy-save-{}.tmp", uuid::Uuid::new_v4()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(&temporary_path)?;
    // Only a temporary file created by us may be removed on a failure path.
    let mut temporary = PendingFile {
        path: temporary_path,
        file: Some(file),
    };
    let file = temporary.file.as_mut().expect("temporary file is open");
    write(file)?;
    file.sync_all()?;
    // Windows cannot rename a file while its write handle is still open.
    drop(temporary.file.take());
    if replace_confirmed {
        fs::rename(&temporary.path, path)
    } else {
        fs::hard_link(&temporary.path, path)
    }
}

#[cfg(test)]
mod atomic_tests {
    use super::*;

    #[test]
    fn partial_write_failure_keeps_original_and_removes_temporary() {
        let dir = std::env::temp_dir().join(format!("sleepy-atomic-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("original.sleepybackup");
        fs::write(&path, b"original bytes").unwrap();
        let result = atomic_write(&path, true, |file| {
            file.write_all(b"partial replacement")?;
            Err(io::Error::other("injected write failure"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"original bytes");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
