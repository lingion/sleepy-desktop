//! 文件接收状态模型 (安卓 v1.1.0 b356e2349 ImportReceiverActivity.kt:17-96 直译)。
//!
//! 行为对位:
//! - :31-35 uri == null → finishWithError("no_uri") 静默回主窗;
//! - :52-53 路由决策 (桌面 file_assoc 承担扩展名/MIME 对应面);
//! - :58-61 内容 isNullOrBlank → finishWithError("empty") 静默回主窗;
//! - :63-71 成功 → companion.pendingImportText 覆盖写 + 转发 MainActivity;
//! - ImportSheet.kt:221-236 一次性消费 (take 即清)。
//!
//! 多文件处置: 基线 manifest 只注册 ACTION_VIEW 单文件 (无 ACTION_SEND_MULTIPLE),
//! 桌面拖放多文件 = 逐文件走同一接收链, 槽位覆盖语义保留最后一份成功投递。
//!
//! MIME 注册面 = AndroidManifest.xml:106-121 逐字 (OpenJsonAlias intent-filter),
//! 二进制 MIME 不在注册面 (基线测试 ManifestExternalOpenFilterTest 锁定)。

use std::cell::RefCell;

use crate::desktop::file_assoc::{decide_open, AssocRoute, OpenDecision};
use crate::desktop::import_seam::{
    decode_import_payload_bytes, deliver_open, deliver_open_bytes, unframe_payload, ImportByteSink,
    ImportSink,
};

pub use crate::desktop::import_seam::MAX_CHANNEL_PAYLOAD_BYTES;

/// AndroidManifest.xml:106-121 ACTION_VIEW mimeType 注册面 (顺序逐字)。
pub const REGISTERED_MIMES: [&str; 10] = [
    "application/json",
    "text/plain",
    "text/html",
    "application/xhtml+xml",
    "text/calendar",
    "text/x-vcalendar",
    "text/csv",
    "text/comma-separated-values",
    "text/xml",
    "application/xml",
];

/// 二进制 MIME 前缀黑名单 (基线不注册任何二进制类型;
/// ManifestExternalOpenFilterTest 禁二进制注册语义)。
pub const FORBIDDEN_MIME_PREFIXES: [&str; 6] = [
    "application/octet-stream",
    "application/pdf",
    "application/zip",
    "image/",
    "video/",
    "audio/",
];

/// ImportReceiverActivity companion extras 键 (:20-21, 转发 MainActivity 用)。
pub const EXTRA_FROM_IMPORT_RECEIVER: &str = "extra_from_import_receiver";
pub const EXTRA_IMPORT_TEXT: &str = "extra_import_text";

/// MIME 是否在注册面 (精确匹配, 不做通配)。
pub fn mime_registered(mime: &str) -> bool {
    REGISTERED_MIMES.contains(&mime)
}

/// 接收结果: 触达导入流 或 静默回主窗 (finishWithError 三分支统一语义)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiverOutcome {
    Delivered(AssocRoute),
    SilentMainWindow,
}

/// companion.pendingImportText 槽位载荷 (桌面扩容: backup 走原始字节)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingPayload {
    Text { route: AssocRoute, text: String },
    BackupBytes(Vec<u8>),
}

/// 文件接收器: 覆盖写一次性槽 (ImportReceiverActivity companion 语义)。
pub struct ImportReceiver {
    pending: RefCell<Option<PendingPayload>>,
}

impl ImportReceiver {
    pub fn new() -> Self {
        Self { pending: RefCell::new(None) }
    }

    /// 文本投递 (ImportReceiverActivity :52-71): 空白/未知扩展名静默回主窗。
    pub fn receive_text(&self, path: &str, text: &str) -> ReceiverOutcome {
        if path.is_empty() {
            return ReceiverOutcome::SilentMainWindow;
        }
        match deliver_open(path, text, self) {
            OpenDecision::ImportPreview(route) => ReceiverOutcome::Delivered(route),
            OpenDecision::MainWindowOnly => ReceiverOutcome::SilentMainWindow,
        }
    }

    /// 字节投递 (.sleepybackup ZIP 二进制走 ImportByteSink;
    /// 文本路由无效 UTF-8 → 静默, 导入流按文本消费)。
    pub fn receive_bytes(&self, path: &str, content: &[u8]) -> ReceiverOutcome {
        if let OpenDecision::ImportPreview(route) = decide_open(path) {
            if route != AssocRoute::BackupMigration && std::str::from_utf8(content).is_err() {
                return ReceiverOutcome::SilentMainWindow;
            }
        }
        match deliver_open_bytes(path, content, self) {
            OpenDecision::ImportPreview(route) => ReceiverOutcome::Delivered(route),
            OpenDecision::MainWindowOnly => ReceiverOutcome::SilentMainWindow,
        }
    }

    /// 多文件拖放: 按给定顺序逐文件走接收链, 返回逐文件决策
    /// (基线无 SEND_MULTIPLE, 槽位覆盖保留最后一份成功投递)。
    pub fn receive_paths(&self, files: &[(String, Vec<u8>)]) -> Vec<ReceiverOutcome> {
        files
            .iter()
            .map(|(path, bytes)| self.receive_bytes(path, bytes))
            .collect()
    }

    /// 单实例通道帧消费 (desktop-2 移交消费面): 长度帧 → 载荷解码 → 槽位。
    /// 坏帧/坏载荷/空内容一律静默 (不弹任何 dialog)。
    pub fn receive_channel_frame(&self, frame: &[u8]) -> ReceiverOutcome {
        let Some(payload) = unframe_payload(frame) else {
            return ReceiverOutcome::SilentMainWindow;
        };
        let Some((route, content)) = decode_import_payload_bytes(payload) else {
            return ReceiverOutcome::SilentMainWindow;
        };
        match route {
            AssocRoute::BackupMigration => {
                if content.is_empty() {
                    return ReceiverOutcome::SilentMainWindow;
                }
                self.deliver_bytes(route, &content);
            }
            AssocRoute::NativeSchedule | AssocRoute::ScheduleText => {
                let Ok(text) = std::str::from_utf8(&content) else {
                    return ReceiverOutcome::SilentMainWindow;
                };
                if text.trim().is_empty() {
                    return ReceiverOutcome::SilentMainWindow;
                }
                self.deliver(route, text);
            }
        }
        ReceiverOutcome::Delivered(route)
    }

    /// ImportSheet.kt:221-236 一次性消费: take 即清, 二次读为 None。
    pub fn consume_pending(&self) -> Option<PendingPayload> {
        self.pending.borrow_mut().take()
    }
}

impl Default for ImportReceiver {
    fn default() -> Self {
        Self::new()
    }
}

impl ImportSink for ImportReceiver {
    fn deliver(&self, route: AssocRoute, content: &str) {
        // companion 覆盖写 (:64): 后到投递替换先到, 消费方读到最近一份。
        *self.pending.borrow_mut() = Some(PendingPayload::Text {
            route,
            text: content.to_string(),
        });
    }
}

impl ImportByteSink for ImportReceiver {
    fn deliver_bytes(&self, route: AssocRoute, content: &[u8]) {
        let payload = match route {
            AssocRoute::BackupMigration => PendingPayload::BackupBytes(content.to_vec()),
            AssocRoute::NativeSchedule | AssocRoute::ScheduleText => {
                let Ok(text) = std::str::from_utf8(content) else { return };
                PendingPayload::Text { route, text: text.to_string() }
            }
        };
        *self.pending.borrow_mut() = Some(payload);
    }
}