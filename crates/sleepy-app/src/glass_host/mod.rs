//! glass-3 接线层:egui_wgpu 0.38 PaintCallback/CallbackTrait 离屏管线。
//! backdrop 捕获 RT → glass-2 WGSL 光学 pass → 前景;haze 双图谱两趟高斯;
//! Dock 字形 lensContent 独立 RT。本机禁 GPU 实跑(GuC 固件缺陷),接线层验证
//! 只有 cargo check;真实渲染验证归 CI xvfb+llvmpipe(desktop-2 矩阵)。

pub mod availability;
pub mod component;
pub mod dock_frame;
pub mod neutral_blur;
pub mod pipeline;
pub mod plan;
pub mod seat_frame;
pub mod vertical_paint;

/// haze 第二槽分离高斯 shader(两趟一维,CLAMP 边缘,权重上限半径 63)。
pub const HAZE_BLUR_WGSL: &str = include_str!("haze_blur.wgsl");

/// 公共全屏三角形 vertex(glass-2 liquid_glass.wgsl 只有 fragment)。
pub const FULLSCREEN_WGSL: &str = include_str!("fullscreen.wgsl");

/// 降级档 tint/vibrancy 合成 shader。
pub const FALLBACK_WGSL: &str = include_str!("fallback.wgsl");

/// Dock lensBackdrop 合成 blit(预乘 SRC_OVER 叠图)。
pub const BLIT_WGSL: &str = include_str!("blit.wgsl");
