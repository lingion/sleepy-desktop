//! 弹窗外壳公共小工具: 第 3 步(作息表编辑页保存预览/删除确认)引入的
//! `egui::Modal` 遮罩/居中/宽度 clamp 写法, 第 4 步(复制命名框)在列表页与
//! 编辑页两处再复用, 提到本模块避免三处各自重复一份常量与 Frame 构造
//! (参照 render/time_picker_field.rs 的既有同款用法, 值同口径)。
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::theme::shape::{corner_radius, ShapeToken};

pub(crate) const DIALOG_MIN_WIDTH_DP: f32 = 280.0;
pub(crate) const DIALOG_MAX_WIDTH_DP: f32 = 560.0;
pub(crate) const DIALOG_PADDING_DP: f32 = 24.0;

/// 弹窗内容宽度: 按视口宽度 clamp 到 280..560, 再扣掉两侧内边距。
pub(crate) fn content_width(ui: &egui::Ui) -> f32 {
    ui.ctx()
        .viewport_rect()
        .width()
        .clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP)
        - 2.0 * DIALOG_PADDING_DP
}

/// 弹窗底色/圆角/内边距同一份 Frame, 两处(保存预览/删除确认/复制命名)
/// 调用点共用, 不单独起样式。
pub(crate) fn frame(scheme: &WakeUpColorScheme) -> egui::Frame {
    egui::Frame::new()
        .fill(scheme.surface_container_high)
        .corner_radius(corner_radius(ShapeToken::ExtraLarge))
        .inner_margin(egui::Margin::same(DIALOG_PADDING_DP as i8))
}
