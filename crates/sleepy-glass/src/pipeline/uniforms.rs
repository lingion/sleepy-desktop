//! GlassUniforms 头部字段装配。
//! 真源: LiquidGlassShader.kt build()(blob :281-330 区段)的
//! uSize/uFrame/uSample/uClamp/uTexels/uFrostRadiusMode/uHazeSample/uHazeClamp/uHaze/
//! uVeil/uShape/uCorners/uCircularCorners/uOptics 段。
//! 几何轮廓段(uCurves/uProfile/uExact/uShine 等)属形状批消费面,
//! 本装配只填坐标契约字段,其余保持调用方给定值。

use crate::material::LiquidGlassStyle;
use crate::shader::GlassUniforms;

/// LiquidGlassShader.kt:195-198 NO_HAZE_SAMPLE/NO_HAZE_CLAMP
/// (Dart _noHaze=[0,0,1,1,0,0,0,0] 拆 uHazeSample+uHazeClamp 两段)。
pub const NO_HAZE_SAMPLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
pub const NO_HAZE_CLAMP: [f32; 4] = [0.0, 0.0, 0.0, 0.0];

/// 坐标契约段输入(Effect.kt:146-167 装配参数中本批负责的子集)。
#[derive(Debug, Clone, Copy)]
pub struct HeadInput {
    /// pane 尺寸(dp)。
    pub size_dp: [f32; 2],
    /// pane 左上在纹理中的 px(paneOrigin)。
    pub origin_px: [f32; 2],
    pub density: f32,
    pub stretch: f32,
    /// 纹理(backdrop atlas)px 尺寸。
    pub atlas_size_px: [f32; 2],
    /// uSample+uClamp 8 float(atlas::sampling 产物)。
    pub sampling: [f32; 8],
    /// haze 槽位 8 float;None = 无 haze。
    pub haze_sampling: Option<[f32; 8]>,
    /// 纹理已含 frost sigma(纹理 px)。
    pub held_frost_texel_px: f32,
    /// inputBlurPx 非 null 时为 true(frostRadiusSampling)。
    pub frost_radius_sampling: bool,
    /// 直 alpha veil。
    pub veil: [f32; 4],
    /// pane 四角圆角 TL/TR/BR/BL(dp)。
    pub corners_dp: [f32; 4],
    /// 精确圆弧角开关。
    pub circular_corners: bool,
}

/// 把坐标契约字段写进 GlassUniforms(其余字段不动)。
/// 运算序逐字对位 LiquidGlassShader.build 的 put 调用。
pub fn fill_head(u: &mut GlassUniforms, input: &HeadInput, style: &LiquidGlassStyle) {
    // put("uSize", atlas.width, atlas.height)。
    u.u_size = input.atlas_size_px;
    // put("uFrame", −origin.x/density, −origin.y/density, 1/density, 1/density)
    // (0 原点产出 −0.0,基线怪癖保留)。
    u.u_frame = super::frame::frame_uniform(input.origin_px, input.density);
    u.u_sample = [input.sampling[0], input.sampling[1], input.sampling[2], input.sampling[3]];
    u.u_clamp = [input.sampling[4], input.sampling[5], input.sampling[6], input.sampling[7]];
    // put("uTexels", 1/(density×stretch), heldFrostTexelPx)。
    u.u_texels = [1.0 / (input.density * input.stretch), input.held_frost_texel_px];
    u.u_frost_radius_mode = if input.frost_radius_sampling { 1.0 } else { 0.0 };
    if let Some(haze) = input.haze_sampling {
        u.u_haze_sample = [haze[0], haze[1], haze[2], haze[3]];
        u.u_haze_clamp = [haze[4], haze[5], haze[6], haze[7]];
        u.u_haze = style.haze as f32;
    } else {
        u.u_haze_sample = NO_HAZE_SAMPLE;
        u.u_haze_clamp = NO_HAZE_CLAMP;
        u.u_haze = 0.0;
    }
    u.u_veil = input.veil;
    // put("uShape", w, h, bevel, blur)(dp)。
    u.u_shape = [
        input.size_dp[0],
        input.size_dp[1],
        style.bevel as f32,
        style.blur as f32,
    ];
    u.u_corners = input.corners_dp;
    u.u_circular_corners = if input.circular_corners { 1.0 } else { 0.0 };
    // put("uOptics", refraction, saturation, brightness)。
    u.u_optics = [
        style.refraction as f32,
        style.saturation as f32,
        style.brightness as f32,
    ];
}