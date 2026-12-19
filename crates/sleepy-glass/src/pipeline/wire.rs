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
        origin: [
            out_origin_px[0],
            out_origin_px[1],
            tex_size_px[0],
            tex_size_px[1],
        ],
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
    let content = [
        atlas.clear_bounds_px.width(),
        atlas.clear_bounds_px.height(),
    ];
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
/// haze 双槽 sampling 对(clear/haze 各 8 float,uSample+uClamp)。
/// 基线调用方语义(Effect.kt:133-144):clear originPx=Offset.Zero、
/// haze originPx=hazeBoundsPx.topLeft,均不含 sourceOrigin;padding 折 dp
/// 由 uFrame 的 paneOrigin=sourceOriginPx(Effect.kt:125)单独承担,
/// agsl sampleGlass/sampleHaze 无第二次 frame 折算,禁双重偏移。
/// clamp=槽像素中心(atlas::sampling 逐字复用)。
pub fn haze_sampling_pair(atlas: &HazeAtlas, texels_per_dp: f32) -> ([f32; 8], [f32; 8]) {
    let haze_origin = [atlas.haze_bounds_px.left, atlas.haze_bounds_px.top];
    (
        super::atlas::sampling([0.0, 0.0], texels_per_dp, atlas.clear_bounds_px),
        super::atlas::sampling(haze_origin, texels_per_dp, atlas.haze_bounds_px),
    )
}

/// 降级档 tint/blur 合成 pass 的输入(纯数据)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FallbackInput {
    pub origin_px: [f32; 2],
    pub density: f32,
    pub sampling: [f32; 8],
    pub atlas_size_px: [f32; 2],
    pub pane_size_dp: [f32; 2],
    pub tint: [f32; 4],
    pub corners_dp: [f32; 4],
    pub border: [f32; 4],
}

/// 降级档 uniform 装配(GPU 侧布局见 fallback_uniform_bytes)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FallbackUniform {
    pub frame: [f32; 4],
    pub sample: [f32; 4],
    pub clamp: [f32; 4],
    pub size_shape: [f32; 4],
    pub tint: [f32; 4],
    pub corners: [f32; 4],
    pub border: [f32; 4],
    pub params: [f32; 4],
}

/// 降级档装配:BlurVibrancy=采样+sat1.5 vibrancy+tint+0.5dp 发丝
/// (Effect.kt:59-74);TintOnly=不采样,仅 tint+发丝(GlassControlModifier:275-278)。
/// params=(blurEnabled, hairlinePx, 保留, 保留)。
pub fn fallback_uniform(
    input: &FallbackInput,
    tier: crate::pipeline::decide::PipelineTier,
) -> FallbackUniform {
    let blur_enabled = tier == crate::pipeline::decide::PipelineTier::BlurVibrancy;
    FallbackUniform {
        frame: super::frame::frame_uniform(input.origin_px, input.density),
        sample: [
            input.sampling[0],
            input.sampling[1],
            input.sampling[2],
            input.sampling[3],
        ],
        clamp: [
            input.sampling[4],
            input.sampling[5],
            input.sampling[6],
            input.sampling[7],
        ],
        size_shape: [
            input.atlas_size_px[0],
            input.atlas_size_px[1],
            input.pane_size_dp[0],
            input.pane_size_dp[1],
        ],
        tint: input.tint,
        corners: input.corners_dp,
        border: input.border,
        params: [
            if blur_enabled { 1.0 } else { 0.0 },
            crate::fallback::cpu_hairline_width_dp(input.density),
            0.0,
            0.0,
        ],
    }
}

/// 发丝叠填充的预乘域 SRC_OVER(N1 修复):填充色必须先乘其 alpha 再被
/// 发丝覆盖,否则外半带 cover=0 时零 alpha 填充色会污染外环颜色。
/// 输入 fill_rgb=直色、fill_alpha=含覆盖率的填充 alpha;输出预乘 RGBA。
/// 数学:ha=border.a*hair_coverage;out_rgb=border.rgb*ha+fill_rgb*fill_alpha*(1−ha);
/// out_a=ha+fill_alpha*(1−ha)。fill_alpha=0 时外环恰为 border.rgb*ha / ha。
pub fn fallback_hairline_over(
    fill_rgb: [f32; 3],
    fill_alpha: f32,
    border: [f32; 4],
    hair_coverage: f32,
) -> [f32; 4] {
    let ha = border[3] * hair_coverage;
    [
        border[0] * ha + fill_rgb[0] * fill_alpha * (1.0 - ha),
        border[1] * ha + fill_rgb[1] * fill_alpha * (1.0 - ha),
        border[2] * ha + fill_rgb[2] * fill_alpha * (1.0 - ha),
        ha + fill_alpha * (1.0 - ha),
    ]
}

/// 8×vec4f=128 字节,字段序与 WGSL FallbackUniforms 一致。
pub fn fallback_uniform_bytes(f: &FallbackUniform) -> [u8; 128] {
    let mut bytes = [0u8; 128];
    let mut off = 0;
    for v in f
        .frame
        .into_iter()
        .chain(f.sample)
        .chain(f.clamp)
        .chain(f.size_shape)
        .chain(f.tint)
        .chain(f.corners)
        .chain(f.border)
        .chain(f.params)
    {
        bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
        off += 4;
    }
    debug_assert_eq!(off, 128);
    bytes
}
