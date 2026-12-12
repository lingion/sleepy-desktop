//! 接线层纯数据:uniform 字节化与 haze 两趟高斯 pass 参数(不触 GPU)。
//! 真源: crate::pipeline::atlas(槽位几何)、crate::pipeline::blur(核与 sigma)、
//! glass_host/haze_blur.wgsl 的 BlurUniforms 布局(2 vec4 + weights[16] vec4,共 288 字节)。

use super::atlas::HazeAtlas;
use super::blur::gaussian_kernel_1d;
use crate::shader::GlassUniforms;

/// haze_blur.wgsl weights 数组容量:array<vec4f, 16> = 64 权重槽。
/// 对称核半径上限 63(中心 + 63 个对称侧)。
pub const MAX_BLUR_RADIUS: usize = 63;

/// GlassUniforms(2784 字节,16 对齐)逐字节物化。
pub fn uniform_bytes(u: &GlassUniforms) -> [u8; core::mem::size_of::<GlassUniforms>()] {
    let mut bytes = [0u8; core::mem::size_of::<GlassUniforms>()];
    bytes.copy_from_slice(bytemuck::bytes_of(u));
    bytes
}

/// haze_blur.wgsl @group(0) @binding(0) 的 288 字节 uniform(GPU 侧 16 对齐)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlurUniform {
    /// x=horizontal(1/0), y=radius, zw=CLAMP 域尺寸(内容域,边缘夹取用)。
    pub direction_size: [f32; 4],
    /// xy=输出槽原点(atlas px),zw=源纹理整图尺寸(uv 归一化用)。
    pub origin: [f32; 4],
    /// 中心权重在 [0][0];±j 共用 [j/4][j%4];半径外补 0。
    pub weights: [[f32; 4]; 16],
}

/// 一维核 → BlurUniform。kernel[radius] 是中心,index i 处权重对应 |dx|=i−radius。
/// 空核按恒等处理(radius 0,中心权重 1),调用方通常已按 None 跳过 pass。
pub fn blur_uniform(
    kernel: &[f32],
    clamp_size_px: [f32; 2],
    out_origin_px: [f32; 2],
    tex_size_px: [f32; 2],
    horizontal: bool,
) -> BlurUniform {
    let mut weights = [[0.0f32; 4]; 16];
    let radius;
    if kernel.is_empty() {
        radius = 0;
        weights[0][0] = 1.0;
    } else {
        assert_eq!(kernel.len() % 2, 1, "一维核必须奇数长(中心对称)");
        radius = kernel.len() / 2;
        assert!(radius <= MAX_BLUR_RADIUS, "核半径超出 weights 数组容量 63");
        for j in 0..=radius {
            weights[j / 4][j % 4] = kernel[radius + j];
        }
    }
    BlurUniform {
        direction_size: [
            if horizontal { 1.0 } else { 0.0 },
            radius as f32,
            clamp_size_px[0],
            clamp_size_px[1],
        ],
        origin: [out_origin_px[0], out_origin_px[1], tex_size_px[0], tex_size_px[1]],
        weights,
    }
}

/// BlurUniform 逐字节物化(2×vec4 + 16×vec4)。
pub fn blur_uniform_bytes(b: &BlurUniform) -> [u8; 288] {
    let mut bytes = [0u8; 288];
    let mut off = 0;
    for v in b.direction_size {
        bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
        off += 4;
    }
    for v in b.origin {
        bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
        off += 4;
    }
    for row in b.weights {
        for v in row {
            bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
            off += 4;
        }
    }
    debug_assert_eq!(off, 288);
    bytes
}

/// haze 第二槽两趟分离高斯参数:第一趟 atlas→BlurTemp(水平,源=atlas 整图,
/// clear 槽在 (0,0),CLAMP 边界即 clear 槽边界);第二趟 BlurTemp→haze 槽(垂直,
/// 源=BlurTemp 内容域,frag_coord−haze 槽原点映回 temp 像素)。
/// σ≤0 返回 None(恒等,pass 跳过,kyant Blur.kt:14)。
pub fn haze_blur_pass_pair(atlas: &HazeAtlas, sigma_px: f32) -> Option<[BlurUniform; 2]> {
    let kernel = gaussian_kernel_1d(sigma_px);
    if kernel.is_empty() {
        return None;
    }
    let content = [atlas.clear_bounds_px.width(), atlas.clear_bounds_px.height()];
    // 第一趟:CLAMP 域=内容尺寸(Android 只对内容位图做 CLAMP 高斯,
    // 越槽会吸到空槽),uv 归一化用 atlas 整图(clear 槽在 (0,0))。
    let h = blur_uniform(&kernel, content, [0.0, 0.0], atlas.size_px, true);
    // 第二趟:源=BlurTemp(内容尺寸),CLAMP 域与 uv 归一化都是内容尺寸。
    let v = blur_uniform(
        &kernel,
        content,
        [atlas.haze_bounds_px.left, atlas.haze_bounds_px.top],
        content,
        false,
    );
    Some([h, v])
}