//! File 行(ImportSheet.kt:262-283 OpenDocument launcher + :512-520 入口行
//! onClick)桌面折算: 系统选择文件窗口抽 trait 供宿主注入, 真实弹窗(rfd)
//! 只在生产路径发生; 测试注入假现, 不弹真窗口(本机/CI 零 GUI)。

use std::path::PathBuf;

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
