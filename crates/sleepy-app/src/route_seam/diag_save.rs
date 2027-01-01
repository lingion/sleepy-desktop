//! 排查包落盘后台化: 界面线程组装好 ZIP 字节后, 由本模块起一个后台线程调用
//! `save_diagnostic_dump_with` 写盘。首次发布不覆盖, 重名时弹原生保存窗口;
//! 结果经 mpsc 由每帧的 `poll` 取回并收尾: 成功暂存字节并提示完整路径,
//! 取消静默, 失败报原因。保存窗口与写盘都不阻塞界面线程。

use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use sleepy_app::desktop::file_picker::{
    reveal_failed_message, save_diagnostic_dump_with, DiagnosticFileReceipt, FileRevealer,
    FileSelection, RfdFilePicker, SaveFilePicker, SystemFileRevealer,
};
use sleepy_app::render::strings::resolve_string_locale;
use sleepy_app::screens::import::diag_dump::diag_export_failed_text;

use crate::ShellApp;

/// 保存窗口与定位器的注入缝; 生产用 rfd 与系统定位, 测试换成假实现。
pub(crate) struct DiagSaveIo {
    pub picker: Arc<dyn SaveFilePicker>,
    pub revealer: Arc<dyn FileRevealer + Send + Sync>,
}

impl Default for DiagSaveIo {
    fn default() -> Self {
        Self {
            picker: Arc::new(RfdFilePicker),
            revealer: Arc::new(SystemFileRevealer),
        }
    }
}

/// 后台保存的在途任务; `rx` 收到结果前界面线程每帧轮询。
pub(crate) struct DiagSaveTask {
    zip_name: String,
    bytes: Arc<Vec<u8>>,
    locale: String,
    rx: mpsc::Receiver<std::io::Result<FileSelection<DiagnosticFileReceipt>>>,
}

pub(crate) fn start(
    io: &DiagSaveIo,
    base: PathBuf,
    zip_name: String,
    bytes: Vec<u8>,
    locale: String,
) -> std::io::Result<DiagSaveTask> {
    let picker = Arc::clone(&io.picker);
    let revealer = Arc::clone(&io.revealer);
    let bytes = Arc::new(bytes);
    let worker_bytes = Arc::clone(&bytes);
    let worker_name = zip_name.clone();
    let worker_locale = locale.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("diag-save".to_owned())
        .spawn(move || {
            let result = save_diagnostic_dump_with(
                &base,
                &worker_name,
                worker_bytes.as_slice(),
                &worker_locale,
                picker.as_ref(),
                revealer.as_ref(),
            );
            let _ = tx.send(result);
        })?;
    Ok(DiagSaveTask {
        zip_name,
        bytes,
        locale,
        rx,
    })
}

pub(crate) fn poll(app: &mut ShellApp, ctx: Option<&egui::Context>) {
    let Some(task) = app.diag_save.as_ref() else {
        return;
    };
    let outcome = match task.rx.try_recv() {
        Ok(result) => result.map_err(|error| error.to_string()),
        Err(mpsc::TryRecvError::Empty) => {
            if let Some(ctx) = ctx {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            return;
        }
        Err(mpsc::TryRecvError::Disconnected) => Err("存储失败".to_owned()),
    };
    let Some(task) = app.diag_save.take() else {
        return;
    };
    app.diag_dump_busy = false;
    app.diag_dump_progress = None;
    let message =
        match outcome {
            Ok(FileSelection::Cancelled) => return,
            Ok(FileSelection::Selected(receipt)) => {
                app.pending_diag_zip = Some((task.zip_name.clone(), task.bytes.to_vec()));
                match receipt.reveal_error {
                    Some(_) => reveal_failed_message(&receipt.path, &task.locale),
                    None => resolve_string_locale("desktop_export_saved_to", &task.locale)
                        .replacen("%1$s", &receipt.path.display().to_string(), 1),
                }
            }
            Err(reason) => diag_export_failed_text(&reason, &task.locale),
        };
    app.show_import_message(message);
}
