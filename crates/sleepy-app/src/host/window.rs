//! 交付 3: is_split 的输入语义 — 窗口逻辑尺寸, 不是面板 available_size。
//! spike main.rs 曾用 ui.available_size() (中央面板剩余空间, 被顶栏/边距
//! 吃掉的量依赖渲染顺序), 判定输入必须是窗口矩形:
//! - 物理 inner_size (frame.winit_window().inner_size()) ÷ pixels_per_point;
//! - egui viewport 逻辑矩形 (ctx.viewport_rect(), 已是逻辑像素)。
//!   两路等价; 600dp 边界对位 shell_layout_contract 黄金值。

/// 窗口逻辑尺寸 (逻辑像素 = dp, shell/layout.rs 桌面 dp 换算约定)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowSize {
    pub width: f32,
    pub height: f32,
}

/// 物理内窗尺寸 → 逻辑尺寸。scale 非正/非有限按 1 处理 (首帧兜底,
/// 不产生 inf/NaN 几何)。
pub fn logical_window_size(
    physical_width: f32,
    physical_height: f32,
    pixels_per_point: f32,
) -> WindowSize {
    let scale = if pixels_per_point.is_finite() && pixels_per_point > 0.0 {
        pixels_per_point
    } else {
        1.0
    };
    WindowSize {
        width: physical_width / scale,
        height: physical_height / scale,
    }
}

/// egui viewport 逻辑矩形 → 窗口逻辑尺寸 (矩形已是逻辑像素, 直取宽高)。
pub fn window_logical_size(viewport: egui::Rect) -> WindowSize {
    WindowSize {
        width: viewport.width(),
        height: viewport.height(),
    }
}
