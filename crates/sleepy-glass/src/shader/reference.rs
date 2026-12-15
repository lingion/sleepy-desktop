//! shader 可纯 CPU 复算函数的 Rust 镜像(数值契约测试的锚)。
//! 真源:agsl :179-207 常量、:230-307 Vogel/frost、:309-329 sampleBehind、
//! :331-342 SDF。f32 运算序逐式对齐(见 glass-1 报告坑位 1 的精度约定)。

/// agsl:179 kLuma。
pub const K_LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];
/// agsl:180 kTau。
pub const K_TAU: f32 = 6.28318530718;
/// agsl:181 kTurns。
pub const K_TURNS: f32 = 64.0;
/// agsl:186 kFrostTaps。
pub const K_FROST_TAPS: i32 = 64;
/// agsl:187 kGoldenAngle。
pub const K_GOLDEN_ANGLE: f32 = 2.39996322973;
/// agsl:190 kFrostReach = 1.2×√3(引擎核 reach (σ−0.5)√3 的 1.2 倍)。
pub const K_FROST_REACH: f32 = 2.07846096908;
/// agsl:193 kLine:暗线宽(dp)。
pub const K_LINE: f32 = 0.67;
/// agsl:194 kLineCap:单通道最大扣减。
pub const K_LINE_CAP: f32 = 0.298;
/// agsl:197 kCornerGap(与 shape::K_CORNER_GAP 同值,shader 侧独立真源)。
pub const K_CORNER_GAP: f32 = 0.03;
/// agsl:199 kEndShade:端部压暗深度(dp)。
pub const K_END_SHADE: f32 = 3.0;
/// agsl:202 kPartReach:色散作用域(dp)。
pub const K_PART_REACH: f32 = 10.0;
/// agsl:203 kPartHold:色散收拢起点(dp)。
pub const K_PART_HOLD: f32 = 7.0;
/// agsl:205 kRimTail:高光尾长(dp)。
pub const K_RIM_TAIL: f32 = 4.5;
/// agsl:207 kSteadyFrost:宽雾化单读阈值(dp)。
pub const K_STEADY_FROST: f32 = 8.0;

/// agsl:62 uFrostRadiusMode 的两个语义档。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrostMode {
    /// style frost 是真 sigma(dp→纹理 px 后直接扣 held)。
    TrueSigma,
    /// Android RenderEffect radius 档:0.57735σ+0.5 换算(agsl:288-289)。
    HwuiRadius,
}

/// agsl:283-291:σ=frost/uSample.zw;HWUI 档先 0.57735σ+0.5(σ>0 时),
/// 再 √max(σ²−held²,0)(held=uTexels.y,纹理已含 sigma)。
pub fn frost_sigma(
    frost: f32,
    sample_scale: [f32; 2],
    held_texel: f32,
    mode: FrostMode,
) -> [f32; 2] {
    let mut sx = frost / sample_scale[0];
    let mut sy = frost / sample_scale[1];
    if mode == FrostMode::HwuiRadius {
        sx = if sx > 0.0 { 0.57735 * sx + 0.5 } else { 0.0 };
        sy = if sy > 0.0 { 0.57735 * sy + 0.5 } else { 0.0 };
    }
    [
        (sx * sx - held_texel * held_texel).max(0.0).sqrt(),
        (sy * sy - held_texel * held_texel).max(0.0).sqrt(),
    ]
}

/// agsl:292 reach=max(σ−0.5,0)×kFrostReach。
pub fn frost_reach(sigma: [f32; 2]) -> [f32; 2] {
    [
        (sigma[0] - 0.5).max(0.0) * K_FROST_REACH,
        (sigma[1] - 0.5).max(0.0) * K_FROST_REACH,
    ]
}

/// agsl:299-306 分档:widest≤2→16,≤3.5→32,否则 64。
pub fn frost_tap_count(sigma: [f32; 2]) -> usize {
    let widest = sigma[0].max(sigma[1]);
    if widest <= 2.0 {
        16
    } else if widest <= 3.5 {
        32
    } else {
        64
    }
}

/// agsl:296-297 ratio=reach/σ,falloff=0.5*ratio.x*ratio.y。
/// 调用方保证 reach>0(否则 agsl 走 sampleGlass 直读,不进盘)。
pub fn frost_falloff(sigma: [f32; 2], reach: [f32; 2]) -> f32 {
    let rx = reach[0] / sigma[0];
    let ry = reach[1] / sigma[1];
    0.5 * rx * ry
}

/// agsl:230-279 的 Vogel 盘抽头偏移序列:ray0=(1,0),每步以
/// turn=(cos kGoldenAngle, sin kGoldenAngle) 复数旋转(f32 累乘,运算序同 shader),
/// spread=√((i+0.5)/N),offset=ray*reach*spread。
pub fn frost_taps(n: usize, reach: [f32; 2]) -> Vec<[f32; 2]> {
    debug_assert!(n == 16 || n == 32 || n == 64);
    let turn = [K_GOLDEN_ANGLE.cos(), K_GOLDEN_ANGLE.sin()];
    let mut ray = [1.0f32, 0.0f32];
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let spread = ((i as f32 + 0.5) / n as f32).sqrt();
        out.push([ray[0] * reach[0] * spread, ray[1] * reach[1] * spread]);
        ray = [
            ray[0] * turn[0] - ray[1] * turn[1],
            ray[0] * turn[1] + ray[1] * turn[0],
        ];
    }
    out
}

/// agsl:231-241 权重序列:decay=exp(−falloff/N),weight0=√decay,逐抽头 ×decay。
pub fn frost_weights(n: usize, falloff: f32) -> Vec<f32> {
    let decay = (-falloff / n as f32).exp();
    let mut weight = decay.sqrt();
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(weight);
        weight *= decay;
    }
    out
}

/// agsl:324-328 sampleBehind 的四对角抽头偏移:spread=(w,−w),
/// xx/yy/xy/yx 四点,各 0.25 权。
pub fn sample_behind_offsets(frost_dp: f32) -> [[f32; 2]; 4] {
    let spread = [frost_dp, -frost_dp];
    [
        [spread[0], spread[0]],
        [spread[1], spread[1]],
        [spread[0], spread[1]],
        [spread[1], spread[0]],
    ]
}

/// agsl:331-334 圆角盒 SDF。
pub fn rounded_box_distance(p: [f32; 2], half_size: [f32; 2], radius: f32) -> f32 {
    let qx = p[0].abs() - half_size[0] + radius;
    let qy = p[1].abs() - half_size[1] + radius;
    (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt() + qx.max(qy).min(0.0) - radius
}

/// agsl:336-342 圆角盒外法线:角部 normalize(q),否则取 q 主导轴,符号随象限。
pub fn rounded_box_normal(p: [f32; 2], half_size: [f32; 2], radius: f32) -> [f32; 2] {
    let qx = p[0].abs() - half_size[0] + radius;
    let qy = p[1].abs() - half_size[1] + radius;
    let n = if qx > 0.0 && qy > 0.0 {
        let len = (qx * qx + qy * qy).sqrt();
        [qx / len, qy / len]
    } else if qx > qy {
        [1.0, 0.0]
    } else {
        [0.0, 1.0]
    };
    [
        n[0] * if p[0] < 0.0 { -1.0 } else { 1.0 },
        n[1] * if p[1] < 0.0 { -1.0 } else { 1.0 },
    ]
}
