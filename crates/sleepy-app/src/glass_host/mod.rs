//! glass-3 接线层:egui_wgpu 0.38 PaintCallback/CallbackTrait 离屏管线。
//! backdrop 捕获 RT → glass-2 WGSL 光学 pass → 前景;haze 双图谱两趟高斯;
//! Dock 字形 lensContent 独立 RT。本机禁 GPU 实跑(GuC 固件缺陷),接线层验证
//! 只有 cargo check;真实渲染验证归 CI xvfb+llvmpipe(desktop-2 矩阵)。

pub mod plan;
pub mod vertical_paint;

/// haze 第二槽分离高斯 shader(两趟一维,CLAMP 边缘,权重上限半径 63)。
pub const HAZE_BLUR_WGSL: &str = include_str!("haze_blur.wgsl");