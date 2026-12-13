//! 磁吸浮卡 peek 圆角取侧(float_drag.rs:132 渲染层义务)。
//! 基线 EdgePeek.kt:86-90: onLeft(dir<0) 外缘(左)直角、内缘(右)圆角 16×scale;
//! 右侧镜像。半径值消费 float_edge_peek_corner_dp 单一真源, 本层只取侧。

use crate::screens::schedule::float_drag::float_edge_peek_corner_dp;

/// 四角半径(dp), 顺序对位 egui CornerRadius{nw, ne, se, sw}。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeekCorners {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

/// dir<0 → 左 peek(内缘右侧圆角); 否则右 peek(内缘左侧圆角)。
/// dir==0 与右侧同分支, 对位 float_edge_peek_origin_x 的 else 分支。
pub fn peek_corner_radii(dir: i32, scale: f32) -> PeekCorners {
    let r = float_edge_peek_corner_dp(scale);
    if dir < 0 {
        PeekCorners { top_left: 0.0, top_right: r, bottom_right: r, bottom_left: 0.0 }
    } else {
        PeekCorners { top_left: r, top_right: 0.0, bottom_right: 0.0, bottom_left: r }
    }
}

/// PeekCorners → egui CornerRadius(像素域, egui 角序 nw/ne/se/sw 同序)。
pub fn to_egui_corner_radius(c: &PeekCorners) -> egui::CornerRadius {
    let q = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    egui::CornerRadius { nw: q(c.top_left), ne: q(c.top_right), se: q(c.bottom_right), sw: q(c.bottom_left) }
}
