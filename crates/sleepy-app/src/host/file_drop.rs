//! 拖入文件导入(ref #235): 拖入列表判定 + 拖入提示遮罩。
//! 导入路径与双击关联文件共用 instance_wiring::launch_file_payload, 本层零宿主副作用。

use egui::{Align2, CornerRadius, Id, LayerId, Order};

use crate::host::instance_wiring::launch_file_payload;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};

/// 拖入列表的判定结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropOutcome {
    /// 没有拖入文件。
    None,
    /// 第一个能识别的文件的通道载荷(与双击关联文件同一格式)。
    Import(Vec<u8>),
    /// 有文件但没有一个能导入。
    Unsupported,
}

/// 拖入列表 → 导入结果。按顺序只取第一个能识别的文件。
/// egui 0.38 的拖入项是 DroppedFileHandle(Arc<dyn DroppedFile>), path() 返回本地路径。
pub fn drop_outcome(files: &[egui::DroppedFileHandle]) -> DropOutcome {
    if files.is_empty() {
        return DropOutcome::None;
    }
    for file in files {
        let path = file.path();
        if path.as_os_str().is_empty() {
            continue;
        }
        if let Some(payload) = launch_file_payload(path) {
            return DropOutcome::Import(payload);
        }
    }
    DropOutcome::Unsupported
}

/// 拖入悬停时在前景图层画满窗口的半透明遮罩与居中提示; 没有悬停文件时什么都不画。
pub fn paint_drop_hint(ctx: &egui::Context, scheme: &WakeUpColorScheme, message: &str) {
    if ctx.input(|i| i.raw.hovered_files.is_empty()) {
        return;
    }
    let screen = ctx.viewport_rect();
    let painter = ctx.layer_painter(LayerId::new(
        Order::Foreground,
        Id::unique("file_drop_hint"),
    ));
    painter.rect_filled(
        screen,
        CornerRadius::ZERO,
        scheme.surface.gamma_multiply(0.85),
    );
    painter.text(
        screen.center(),
        Align2::CENTER_CENTER,
        message,
        text_format(TypeToken::BodyMedium).font_id,
        scheme.on_surface,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::Arc;

    #[derive(Debug)]
    struct FakeDropped(std::path::PathBuf);

    impl egui::DroppedFile for FakeDropped {
        fn path(&self) -> &Path {
            &self.0
        }

        fn bytes(&self) -> Result<Vec<u8>, String> {
            std::fs::read(&self.0).map_err(|e| e.to_string())
        }
    }

    fn handle(path: &Path) -> egui::DroppedFileHandle {
        Arc::new(FakeDropped(path.to_path_buf()))
    }

    fn temp_file(name: &str, content: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sleepy-drop-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn empty_list_is_none() {
        assert_eq!(drop_outcome(&[]), DropOutcome::None);
    }

    #[test]
    fn ics_file_imports_the_same_payload_as_launch() {
        let path = temp_file("drop-ics.ics", "拖入课表".as_bytes());
        let expected = launch_file_payload(&path).unwrap();
        assert_eq!(
            drop_outcome(&[handle(&path)]),
            DropOutcome::Import(expected)
        );
    }

    #[test]
    fn first_recognized_file_wins_over_earlier_unknown() {
        let png = temp_file("drop-first.png", b"x");
        let ics = temp_file("drop-first.ics", "先png后ics".as_bytes());
        let expected = launch_file_payload(&ics).unwrap();
        assert_eq!(
            drop_outcome(&[handle(&png), handle(&ics)]),
            DropOutcome::Import(expected)
        );
    }

    #[test]
    fn only_unknown_files_are_unsupported() {
        let png = temp_file("drop-only.png", b"x");
        assert_eq!(drop_outcome(&[handle(&png)]), DropOutcome::Unsupported);
    }

    #[test]
    fn file_without_path_is_unsupported() {
        assert_eq!(
            drop_outcome(&[handle(Path::new(""))]),
            DropOutcome::Unsupported
        );
    }
}
