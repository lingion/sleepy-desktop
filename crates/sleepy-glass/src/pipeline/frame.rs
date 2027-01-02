//! RT 创建参数契约与 pane 帧映射。
//! 控制器派单注记 1:backdrop/haze/lensContent RT 一律 mip_level_count=1
//! (glass-2 把 textureSample 换成 textureSampleLevel(lod 0) 的前提是采样目标无 mip 链)。

/// 管线离屏 RT 的角色。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtKind {
    /// 玻璃下方内容捕获(全屏或 pane 域)。
    Backdrop,
    /// haze 双图谱(clear+高斯预模糊两槽)。
    HazeAtlas,
    /// Dock 字形透镜内容(文字层单独 RT)。
    LensContent,
    /// 分离高斯中间趟。
    BlurTemp,
}

/// RT 创建参数(纯数据,wgpu TextureDescriptor 的锁定子集)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtSpec {
    pub width: u32,
    pub height: u32,
    pub mip_level_count: u32,
    pub sample_count: u32,
}

/// 所有玻璃 RT 的创建参数:mip=1(禁 mip 链)、sample=1。宽高向上取整、至少 1
/// (wgpu TextureDescriptor:所有分量必须>0)。
pub fn rt_spec(_kind: RtKind, size_px: [f32; 2]) -> RtSpec {
    let w = size_px[0].ceil().max(1.0) as u32;
    let h = size_px[1].ceil().max(1.0) as u32;
    RtSpec {
        width: w,
        height: h,
        mip_level_count: 1,
        sample_count: 1,
    }
}

/// uFrame 装配(LiquidGlassShader.kt build put("uFrame"),blob :291-296):
/// (−originPx.x/density, −originPx.y/density, 1/density, 1/density)。
/// framebuffer 物理 px → pane 本地 dp;(0,0) 恒指 pane 左上。
pub fn frame_uniform(origin_px: [f32; 2], density: f32) -> [f32; 4] {
    [
        -origin_px[0] / density,
        -origin_px[1] / density,
        1.0 / density,
        1.0 / density,
    ]
}
