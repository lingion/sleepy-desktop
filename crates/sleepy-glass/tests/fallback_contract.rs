//! 降级阶梯常量契约(DESIGN.md :121 三级:满血 WGSL → blur+vibrancy+tint+0.5dp 描边 → 仅 tint+描边)。
//! 来源(基线 b356e2349,与参照树工作区逐字节一致):
//! - kyant-backdrop ColorFilter.kt:41-75(vibrancy sat 1.5 与矩阵系数)
//! - LiquidGlassEffect.kt:59-74 / :206-226(API<33 与 shader 抛错同一 blur+vibrancy 分支)
//! - LiquidGlassInputBlur.kt:8-26(0.57735r+0.5 换算与逆变换)
//! - GlassControlModifier.kt:249-278(CPU 0.5dp 渐变发丝描边 + tint drawRect)
//! - LiquidGlassNavigationBar.kt:561-570(Dock 半透明色块 α.72/.88 + 1dp 边框)

use sleepy_glass::fallback::{
    android_blur_radius_to_sigma, android_blur_sigma_to_radius, cpu_hairline_width_dp,
    dock_backing_alpha, dock_border_color, dock_border_width_dp, vibrancy_matrix,
    CPU_HAIRLINE_WIDTH_DP, DOCK_ALPHA_DARK, DOCK_ALPHA_LIGHT, DOCK_BORDER_WIDTH_DP,
    VIBRANCY_SATURATION,
};
use sleepy_glass::pipeline::decide::PipelineTier;

#[test]
fn vibrancy_saturation_is_one_point_five() {
    assert_eq!(VIBRANCY_SATURATION.to_bits(), 1.5f32.to_bits());
}

#[test]
fn vibrancy_matrix_matches_kyant_color_controls() {
    // ColorFilter.kt:47-75:saturation=1.5, brightness=0, contrast=1。
    // invSat=1−1.5=−0.5;r=0.213*invSat,g=0.715*invSat,b=0.072*invSat;
    // c=1 → cr=r,cg=g,cb=b,cs=1.5;t=(0.5−0.5+0)*255=0。
    let m = vibrancy_matrix();
    let inv = 1.0f32 - 1.5;
    let r = 0.213f32 * inv;
    let g = 0.715f32 * inv;
    let b = 0.072f32 * inv;
    let s = 1.5f32;
    let want = [
        r + s,
        g,
        b,
        0.0,
        0.0,
        r,
        g + s,
        b,
        0.0,
        0.0,
        r,
        g,
        b + s,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
    ];
    for (i, (a, w)) in m.iter().zip(want.iter()).enumerate() {
        assert_eq!(a.to_bits(), w.to_bits(), "matrix[{i}]");
    }
}

#[test]
fn android_blur_radius_sigma_roundtrip() {
    // LiquidGlassInputBlur.kt:11-26。
    assert_eq!(android_blur_radius_to_sigma(0.0), 0.0);
    let s = android_blur_radius_to_sigma(10.0);
    assert_eq!(s.to_bits(), (0.57735f32 * 10.0 + 0.5).to_bits());
    // 逆变换在 f64 完成(:23)。
    let r = android_blur_sigma_to_radius(s);
    assert!((r - 10.0).abs() < 1e-3, "roundtrip {r}");
    assert_eq!(android_blur_sigma_to_radius(0.0), 0.0);
}

#[test]
fn blur_remainder_subtracts_sampled_blur_in_quadrature() {
    // LiquidGlassEffect.kt:63-64:requested=blur*density,remainder=√max(r²−held²,0)。
    let rem = sleepy_glass::fallback::blur_remainder_px(2.5, 2.0, 3.0);
    let want = ((5.0f32 * 5.0 - 3.0 * 3.0).max(0.0)).sqrt();
    assert_eq!(rem.to_bits(), want.to_bits());
    // held >= requested → 0。
    assert_eq!(
        sleepy_glass::fallback::blur_remainder_px(2.5, 2.0, 6.0),
        0.0
    );
}

#[test]
fn cpu_hairline_is_half_dp_with_three_stop_gradient() {
    // GlassControlModifier.kt:249-272:0.5f*density 描边,across=min(radius/width,.4),
    // 停靠点 0 / across/4 / across(镜像)。
    assert_eq!(CPU_HAIRLINE_WIDTH_DP.to_bits(), 0.5f32.to_bits());
    assert_eq!(
        cpu_hairline_width_dp(2.75).to_bits(),
        (0.5f32 * 2.75).to_bits()
    );
    let stops = sleepy_glass::fallback::hairline_gradient_stops(31.0, 100.0);
    let across = (31.0f32 / 100.0).min(0.4);
    let want = [
        0.0,
        across / 4.0,
        across,
        1.0 - across,
        1.0 - across / 4.0,
        1.0,
    ];
    for (i, (a, w)) in stops.iter().zip(want.iter()).enumerate() {
        assert_eq!(a.to_bits(), w.to_bits(), "stop[{i}]");
    }
    // across 上限 0.4(radius 大于 0.4*width 时钳制)。
    let stops = sleepy_glass::fallback::hairline_gradient_stops(62.0, 100.0);
    assert_eq!(stops[2].to_bits(), 0.4f32.to_bits());
}

#[test]
fn dock_translucent_block_alphas_are_72_88() {
    // LiquidGlassNavigationBar.kt:562:alpha = if (dark) 0.72f else 0.88f。
    assert_eq!(DOCK_ALPHA_DARK.to_bits(), 0.72f32.to_bits());
    assert_eq!(DOCK_ALPHA_LIGHT.to_bits(), 0.88f32.to_bits());
    assert_eq!(dock_backing_alpha(true).to_bits(), 0.72f32.to_bits());
    assert_eq!(dock_backing_alpha(false).to_bits(), 0.88f32.to_bits());
}

#[test]
fn dock_border_is_one_dp_white12_or_black1f() {
    // LiquidGlassNavigationBar.kt:565-569:width=1.dp,
    // dark → Color.White.copy(alpha=0.12f),light → Color(0x1F000000)(α=31/255)。
    assert_eq!(DOCK_BORDER_WIDTH_DP.to_bits(), 1.0f32.to_bits());
    assert_eq!(dock_border_width_dp(3.0).to_bits(), 3.0f32.to_bits());
    let dark = dock_border_color(true);
    assert_eq!(dark, [1.0, 1.0, 1.0, 0.12f32]);
    let light = dock_border_color(false);
    assert_eq!(light[0..3], [0.0, 0.0, 0.0]);
    assert_eq!(light[3].to_bits(), (31.0f32 / 255.0).to_bits());
}

#[test]
fn fallback_rim_interpolates_all_six_stops_without_changing_the_wire_size() {
    use sleepy_glass::fallback::{fallback_border_at, with_hairline_gradient};
    use sleepy_glass::material::LiquidGlassRim;
    use sleepy_glass::pipeline::wire::{fallback_uniform, fallback_uniform_bytes, FallbackInput};

    for density in [1.0, 2.0, 2.75] {
        let input = FallbackInput {
            origin_px: [0.0; 2],
            density,
            sampling: [0.0; 8],
            atlas_size_px: [160.0 * density, 80.0 * density],
            pane_size_dp: [160.0, 80.0],
            tint: [1.0, 1.0, 1.0, 0.5],
            corners_dp: [24.0; 4],
            border: [0.0, 0.0, 0.0, 0.09],
        };
        for tier in [PipelineTier::BlurVibrancy, PipelineTier::TintOnly] {
            let plain = fallback_uniform(&input, tier);
            let f = with_hairline_gradient(plain, &LiquidGlassRim::menu(false), 24.0);
            for (x, alpha) in [
                (-1.0, 0.25),
                (0.0, 0.25),
                (3.0, 0.20),
                (6.0, 0.15),
                (15.0, 0.12),
                (24.0, 0.09),
                (80.0, 0.09),
                (136.0, 0.09),
                (154.0, 0.15),
                (160.0, 0.25),
                (161.0, 0.25),
            ] {
                let got = fallback_border_at(&f, x);
                assert_eq!(&got[..3], &[0.0; 3]);
                assert!((got[3] - alpha).abs() < 1e-6, "x={x}: {got:?}");
                assert_eq!(fallback_border_at(&plain, x), input.border);
            }
            let bytes = fallback_uniform_bytes(&f);
            assert_eq!(bytes.len(), 128);
            for (offset, value) in [
                (100, 0.25f32),
                (104, 0.15),
                (108, 0.09),
                (120, 0.15),
                (124, 1.0),
            ] {
                assert_eq!(&bytes[offset..offset + 4], &value.to_le_bytes());
            }
            assert_eq!(f.tint, plain.tint);
            assert_eq!(&f.params[..2], &plain.params[..2]);
            let square = with_hairline_gradient(plain, &LiquidGlassRim::menu(false), 0.0);
            assert_eq!(fallback_border_at(&square, 80.0)[3], 0.09);
            let capped = with_hairline_gradient(plain, &LiquidGlassRim::menu(false), 400.0);
            assert_eq!(
                capped.params[2], 0.25,
                "radius is capped at half the short side"
            );
        }
    }
}
