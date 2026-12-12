//! clash 可读性 5 点 tap 与平均 luma(shader 内 tap,免读回)。
//! 真源: agsl:1065-1082(生产分支五点/veiled 均值/kLuma 点积/clash 公式);
//! agsl:209-211 veiled;BackdropLumaSampler.kt:213-220(Dock 明暗五点)
//! 与 :263-269(sRGB 通道直读,非线性光亮度)。

use crate::shader::reference::K_LUMA;
use crate::shape::Rect2;

/// agsl:1067-1071 的乘数序(中心 1.0 在前)。
const CLASH_TAP_SCALES: [[f32; 2]; 5] = [
    [1.0, 1.0],
    [0.4, 0.6],
    [1.6, 0.6],
    [0.4, 1.4],
    [1.6, 1.4],
];

/// pane 本地 dp 的 5 个 tap 位置(顺序即 agsl 加法序)。
pub fn clash_tap_positions(half_size: [f32; 2]) -> [[f32; 2]; 5] {
    core::array::from_fn(|i| {
        [half_size[0] * CLASH_TAP_SCALES[i][0], half_size[1] * CLASH_TAP_SCALES[i][1]]
    })
}

fn dot_luma(rgb: [f32; 3]) -> f32 {
    rgb[0] * K_LUMA[0] + rgb[1] * K_LUMA[1] + rgb[2] * K_LUMA[2]
}

/// agsl:1072-1073:behind=veiled(Σtaps×0.2);luma=dot(rgb/max(a,1e-4),kLuma)。
/// taps 为直 alpha RGBA,veil 为直 alpha(agsl:209-211:
/// veiled(c)=c×(1−veil.a)+(veil.rgb×veil.a, veil.a))。
pub fn mean_luma(taps: [[f32; 4]; 5], veil: [f32; 4]) -> f32 {
    let mut sum = [0.0f32; 4];
    for t in taps {
        for c in 0..4 {
            sum[c] += t[c];
        }
    }
    for c in 0..4 {
        sum[c] *= 0.2;
    }
    let inv = 1.0 - veil[3];
    let mut behind = [0.0f32; 4];
    for c in 0..3 {
        behind[c] = sum[c] * inv + veil[c] * veil[3];
    }
    behind[3] = sum[3] * inv + veil[3];
    let a = behind[3].max(1e-4);
    dot_luma([behind[0] / a, behind[1] / a, behind[2] / a])
}

/// agsl:1074-1078:clamp((sign(glowW)×(dot(tint,kLuma)−behindLuma)−0.3)/0.5, 0, 1)。
pub fn clash(tint_rgb: [f32; 3], behind_luma: f32, glow_w: f32) -> f32 {
    let sign = if glow_w > 0.0 {
        1.0
    } else if glow_w < 0.0 {
        -1.0
    } else {
        0.0
    };
    ((sign * (dot_luma(tint_rgb) - behind_luma) - 0.3) / 0.5).clamp(0.0, 1.0)
}

/// BackdropLumaSampler.kt:214-220 的 Dock 明暗采样分数(中心+四象限 20/80×30/70)。
pub const DOCK_LUMA_FRACTIONS: [[f32; 2]; 5] = [
    [0.5, 0.5],
    [0.2, 0.3],
    [0.8, 0.3],
    [0.2, 0.7],
    [0.8, 0.7],
];

/// BackdropLumaSampler.kt:221-222:bounds.left+width×fx, bounds.top+height×fy(物理 px)。
pub fn dock_luma_points(bounds: Rect2) -> [[f32; 2]; 5] {
    core::array::from_fn(|i| {
        [
            bounds.left + bounds.width() * DOCK_LUMA_FRACTIONS[i][0],
            bounds.top + bounds.height() * DOCK_LUMA_FRACTIONS[i][1],
        ]
    })
}

/// BackdropLumaSampler.kt:263-269:Σ(.2126R+.7152G+.0722B)/255 后 ÷5
/// (sRGB 通道直读,与 shader kLuma 同权重但不同路径,逐字保留)。
pub fn dock_mean_luma_from_argb(pixels: [u32; 5]) -> f32 {
    let mut total = 0.0f32;
    for pixel in pixels {
        total += (0.2126 * ((pixel >> 16) & 255) as f32
            + 0.7152 * ((pixel >> 8) & 255) as f32
            + 0.0722 * (pixel & 255) as f32)
            / 255.0;
    }
    total / 5.0
}