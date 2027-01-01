//! 降级阶梯常量(DESIGN.md :121 契约:满血 WGSL → 高斯 blur+vibrancy(sat 1.5)+tint
//! +0.5dp 描边 → 仅 tint+描边,Dock 半透明色块 α.72/.88+1dp 边框)。
//!
//! 来源(基线 b356e2349,与参照树工作区逐字节一致,行号已核):
//! - 二级(API<33 或 shader 抛错,两分支同实现):LiquidGlassEffect.kt:59-74 与
//!   :206-226 —— LiquidGlassStyle.standard 坍缩(material.rs::standard 已交付)后
//!   blur(剩余 √max(r²−held²,0))+vibrancy;tint drawRect 在
//!   GlassControlModifier.kt:275-278;CPU 渐变发丝描边 :249-272。
//! - vibrancy 矩阵:kyant-backdrop ColorFilter.kt:41(VibrantColorFilter,
//!   saturation=1.5f)与 :47-75(colorControlsColorFilter 矩阵式)。
//! - HWUI radius↔sigma:LiquidGlassInputBlur.kt:8-26。
//! - 三级(API<31,RenderEffect 整体不可用):仅 tint+描边;Dock 背板
//!   LiquidGlassNavigationBar.kt:561-570:surfaceContainer α=.72(深)/.88(浅)
//!   +1dp 边框(深 White α.12,浅 Color(0x1F000000) 即黑 α=31/255)。

/// kyant ColorFilter.kt:41 vibrancy 饱和度。
pub const VIBRANCY_SATURATION: f32 = 1.5;

/// GlassControlModifier.kt:266/269/271 CPU 发丝描边宽(dp,乘 density 后使用)。
pub const CPU_HAIRLINE_WIDTH_DP: f32 = 0.5;

/// LiquidGlassNavigationBar.kt:562 Dock 半透明色块 α(深色)。
pub const DOCK_ALPHA_DARK: f32 = 0.72;
/// LiquidGlassNavigationBar.kt:562 Dock 半透明色块 α(浅色)。
pub const DOCK_ALPHA_LIGHT: f32 = 0.88;
/// LiquidGlassNavigationBar.kt:565 Dock 边框宽(dp)。
pub const DOCK_BORDER_WIDTH_DP: f32 = 1.0;

/// LiquidGlassInputBlur.kt:8 ANDROID_BLUR_SIGMA_SCALE。
const ANDROID_BLUR_SIGMA_SCALE: f32 = 0.57735;

/// LiquidGlassInputBlur.kt:11-14:radius>0 → 0.57735r+0.5,否则 0。
/// 入口 require(:12): radiusPx.isFinite() && radiusPx >= 0f —
/// 负数/NaN/∞ 一律拒绝, 不再静默返 0。
pub fn android_blur_radius_to_sigma(radius_px: f32) -> f32 {
    assert!(radius_px.is_finite() && radius_px >= 0.0);
    if radius_px > 0.0 {
        ANDROID_BLUR_SIGMA_SCALE * radius_px + 0.5
    } else {
        0.0
    }
}

/// LiquidGlassInputBlur.kt:20-26:σ=0 → 0;否则 (σ−0.5)/scale 在 f64 完成(:23)。
/// 守卫对位基线两条 require:
/// - :21 require(sigmaPx.isFinite() && (sigmaPx == 0f || sigmaPx > 0.5f)) —
///   σ∈(0,.5] 不可表达;
/// - :24 require(radius <= Float.MAX_VALUE.toDouble()) "Android blur radius overflows" —
///   f64 中间值超出 f32 上限时拒绝, 不再静默饱和成 ∞。
pub fn android_blur_sigma_to_radius(sigma_px: f32) -> f32 {
    assert!(sigma_px.is_finite() && (sigma_px == 0.0 || sigma_px > 0.5));
    if sigma_px == 0.0 {
        return 0.0;
    }
    let radius = (sigma_px as f64 - 0.5) / ANDROID_BLUR_SIGMA_SCALE as f64;
    assert!(radius <= f32::MAX as f64, "Android blur radius overflows");
    radius as f32
}

/// LiquidGlassEffect.kt:63-64:requested=blur_dp×density,
/// remainder=√max(requested²−sampled²,0)(纹理已含模糊正交扣除)。
pub fn blur_remainder_px(blur_dp: f32, density: f32, sampled_blur_px: f32) -> f32 {
    let requested = blur_dp * density;
    (requested * requested - sampled_blur_px * sampled_blur_px)
        .max(0.0)
        .sqrt()
}

/// kyant ColorFilter.kt:41-75 vibrancy 颜色矩阵(4×5,行主序;
/// brightness=0,contrast=1,saturation=1.5)。系数常量 0.213/0.715/0.072
/// 是 Android ColorMatrix 惯用 luma,与 shader kLuma(0.2126/0.7152/0.0722)不同源,
/// 逐字保留不合并。
pub fn vibrancy_matrix() -> [f32; 20] {
    let saturation = VIBRANCY_SATURATION;
    let inv_sat = 1.0 - saturation;
    let r = 0.213 * inv_sat;
    let g = 0.715 * inv_sat;
    let b = 0.072 * inv_sat;
    let c = 1.0;
    let t = (0.5 - c * 0.5 + 0.0) * 255.0;
    let (cr, cg, cb, cs) = (c * r, c * g, c * b, c * saturation);
    [
        cr + cs,
        cg,
        cb,
        0.0,
        t,
        cr,
        cg + cs,
        cb,
        0.0,
        t,
        cr,
        cg,
        cb + cs,
        0.0,
        t,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
    ]
}

/// GlassControlModifier.kt:266/269/271 描边宽(px)=0.5dp×density。
pub fn cpu_hairline_width_dp(density: f32) -> f32 {
    CPU_HAIRLINE_WIDTH_DP * density
}

/// GlassControlModifier.kt:253-264 水平渐变停靠点:
/// across=min(radius/width,0.4),停靠 0/across÷4/across 及其镜像,共 6 个
/// (alpha 停靠 side/corner/flat 由材质 rim 常量喂,material.rs 已交付)。
pub fn hairline_gradient_stops(radius_px: f32, width_px: f32) -> [f32; 6] {
    let across = (radius_px / width_px).min(0.4);
    [
        0.0,
        across / 4.0,
        across,
        1.0 - across,
        1.0 - across / 4.0,
        1.0,
    ]
}

/// Attach the GlassControlModifier.kt:248-272 black horizontal rim to the
/// existing 128-byte fallback payload. All eight vec4 offsets stay unchanged:
/// border=(0, side, corner, flat), params.z=across, params.w=1 selects the
/// gradient. A zero mode retains the original straight RGBA border, including
/// colored borders supplied by older callers. Blur/tint lanes are untouched.
pub fn with_hairline_gradient(
    mut f: crate::pipeline::wire::FallbackUniform,
    rim: &crate::material::LiquidGlassRim,
    radius_dp: f32,
) -> crate::pipeline::wire::FallbackUniform {
    let [width, height] = [f.size_shape[2], f.size_shape[3]];
    assert!(width.is_finite() && width > 0.0 && height.is_finite() && height > 0.0);
    let radius = radius_dp.clamp(0.0, width.min(height) * 0.5);
    f.border = [0.0, rim.side as f32, rim.corner as f32, rim.flat as f32];
    f.params[2] = hairline_gradient_stops(radius, width)[2];
    f.params[3] = 1.0;
    f
}

/// Straight RGBA at a pane-local dp position. This mirrors fallback.wgsl's
/// gradient calculation; the tessellator's expanded bounds must not stretch it.
pub fn fallback_border_at(f: &crate::pipeline::wire::FallbackUniform, x_dp: f32) -> [f32; 4] {
    if f.params[3] <= 0.5 {
        return f.border;
    }
    let x = (x_dp / f.size_shape[2]).clamp(0.0, 1.0);
    let distance = x.min(1.0 - x);
    let across = f.params[2];
    let quarter = across * 0.25;
    let [_, side, corner, flat] = f.border;
    let alpha = if across <= 0.0 || distance >= across {
        flat
    } else if distance < quarter {
        side + (corner - side) * (distance / quarter)
    } else {
        corner + (flat - corner) * ((distance - quarter) / (across - quarter))
    };
    [0.0, 0.0, 0.0, alpha]
}

/// LiquidGlassNavigationBar.kt:562 Dock 底座 α。
pub fn dock_backing_alpha(dark: bool) -> f32 {
    if dark {
        DOCK_ALPHA_DARK
    } else {
        DOCK_ALPHA_LIGHT
    }
}

/// LiquidGlassNavigationBar.kt:565 边框宽(px)=1dp×density。
pub fn dock_border_width_dp(density: f32) -> f32 {
    DOCK_BORDER_WIDTH_DP * density
}

/// LiquidGlassNavigationBar.kt:566 边框色(直 alpha RGBA):
/// 深 White α0.12;浅 Color(0x1F000000) → 黑 α=31/255。
pub fn dock_border_color(dark: bool) -> [f32; 4] {
    if dark {
        [1.0, 1.0, 1.0, 0.12]
    } else {
        [0.0, 0.0, 0.0, 31.0 / 255.0]
    }
}

#[cfg(test)]
mod tests {
    use super::{android_blur_radius_to_sigma, android_blur_sigma_to_radius};

    /// G6 反例锁(守卫对称性, 基线 LiquidGlassInputBlur.kt:12/:24):
    /// 入口与逆变换对非法域必须 panic, 合法域必须放行 — 两侧对称成对断言。
    #[test]
    fn radius_to_sigma_guards_match_entry_require() {
        assert_eq!(android_blur_radius_to_sigma(0.0), 0.0);
        assert!(android_blur_radius_to_sigma(10.0) > 0.0);
        for bad in [-1.0f32, -0.5, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let got = std::panic::catch_unwind(|| android_blur_radius_to_sigma(bad));
            assert!(got.is_err(), "entry require must reject {bad}");
        }
    }

    #[test]
    fn sigma_to_radius_guards_match_inverse_requires() {
        assert_eq!(android_blur_sigma_to_radius(0.0), 0.0);
        // σ∈(0,.5] 不可表达(:21)
        for bad in [0.4f32, 0.1, f32::NAN, f32::INFINITY] {
            let got = std::panic::catch_unwind(|| android_blur_sigma_to_radius(bad));
            assert!(got.is_err(), "inverse require must reject sigma {bad}");
        }
        // 溢出闸(:24): f32::MAX 的 f64 反算 ≈5.89e38 > f32::MAX
        let got = std::panic::catch_unwind(|| android_blur_sigma_to_radius(f32::MAX));
        assert!(got.is_err(), "radius <= Float.MAX overflow guard must fire");
        // 合法带: 往返一致
        let s = android_blur_radius_to_sigma(10.0);
        assert!((android_blur_sigma_to_radius(s) - 10.0).abs() < 1e-3);
    }
}
