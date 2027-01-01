//! 顶栏快捷分享的桌面交付：文本复制到系统剪贴板，文件复用日历保存流程。
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::today::share::{CalendarSave, SharePayload};

pub(super) type ClipboardWriter = Box<dyn FnMut(&str) -> Result<(), String>>;

/// 首次复制才连接系统剪贴板，并持有后端以维持 Linux 剪贴板所有权。
/// 初始化失败不缓存，用户再次点击时可重试。
#[cfg(not(test))]
pub(super) fn system_clipboard() -> ClipboardWriter {
    let mut clipboard = None;
    Box::new(move |text| {
        if clipboard.is_none() {
            clipboard = Some(arboard::Clipboard::new().map_err(|error| error.to_string())?);
        }
        match &mut clipboard {
            Some(clipboard) => clipboard.set_text(text).map_err(|error| error.to_string()),
            None => Err("System clipboard is unavailable".to_owned()),
        }
    })
}

/// 逻辑测试不访问系统剪贴板；真实入口测试按需替换成记录或失败闭包。
#[cfg(test)]
pub(super) fn system_clipboard() -> ClipboardWriter {
    Box::new(|_| Ok(()))
}

impl crate::ShellApp {
    pub(super) fn deliver_share_payload(&mut self, payload: SharePayload) {
        self.schedule_toast = None;
        self.calendar_save = None;
        match &payload {
            SharePayload::Text { content, .. } => {
                self.schedule_toast = Some(match (self.share_clipboard)(content) {
                    Ok(()) => resolve_string("copied"),
                    Err(error) => format!("{}: {error}", resolve_string("export_failed")),
                });
            }
            SharePayload::File { file_name, .. } => {
                self.calendar_save = Some(CalendarSave::for_file(file_name));
            }
        }
        self.last_share_payload = Some(payload);
    }
}
