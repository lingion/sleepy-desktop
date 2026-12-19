//! clash 可读性 5 点 tap 与 luma 契约。
//! 真源: agsl:1065-1082(生产分支五点/veiled 均值/kLuma 点积/clash 公式);
//! agsl:209-211 veiled;BackdropLumaSampler.kt:213-220(Dock 分数)与 :263-269(sRGB 直读)。

use sleepy_glass::pipeline::luma::{
    clash, clash_tap_positions, dock_luma_points, dock_mean_luma_from_argb, mean_luma,
    DOCK_LUMA_FRACTIONS,
};
use sleepy_glass::shape::Rect2;

fn bits(x: f32) -> u32 {
    x.to_bits()
}

#[test]
fn clash_taps_are_center_then_four_quadrant_offsets_in_source_order() {
    // agsl:1067-1071:halfSize、×(0.4,0.6)、×(1.6,0.6)、×(0.4,1.4)、×(1.6,1.4)。
    // 顺序本身即加法序,锁定。halfSize=(50,20)。
    let taps = clash_tap_positions([50.0, 20.0]);
    let expect = [
        [50.0, 20.0],
        [20.0, 12.0],
        [80.0, 12.0],
        [20.0, 28.0],
        [80.0, 28.0],
    ];
    for i in 0..5 {
        assert_eq!(taps[i].map(bits), expect[i].map(bits), "tap {i}");
    }
}

#[test]
fn mean_luma_averages_five_taps_with_veil_then_unpremultiplies() {
    // 5 个相同直 alpha 采样 (0.2,0.4,0.6,0.5),veil 全透明 →
    // behind=(0.2,0.4,0.6,0.5);rgb/a=(0.4,0.8,1.2);dot kLuma。
    let taps = [[0.2, 0.4, 0.6, 0.5]; 5];
    let veil = [0.0, 0.0, 0.0, 0.0];
    let l = mean_luma(taps, veil);
    let expect = 0.2126 * 0.4 + 0.7152 * 0.8 + 0.0722 * 1.2;
    assert!((l - expect).abs() < 1e-6, "l={l} expect={expect}");
}

#[test]
fn mean_luma_applies_veil_after_averaging() {
    // agsl:1072:behind=veiled(sum×0.2)。veil=(1,1,1,0.5) 直 alpha:
    // veiled(c)=c×0.5+(0.5,0.5,0.5,0.5)。taps 全 (0,0,0,1) →
    // behind=(0.5,0.5,0.5,1.0) → luma=0.5×(0.2126+0.7152+0.0722)=0.5。
    let taps = [[0.0, 0.0, 0.0, 1.0]; 5];
    let l = mean_luma(taps, [1.0, 1.0, 1.0, 0.5]);
    assert!((l - 0.5).abs() < 1e-6, "l={l}");
}

#[test]
fn mean_luma_guards_zero_alpha_with_1e4_floor() {
    // agsl:1073:max(behind.a,1e-4)。全透明黑 taps + 透明 veil → rgb=0 → luma 0(非 NaN)。
    let l = mean_luma([[0.0; 4]; 5], [0.0; 4]);
    assert_eq!(bits(l), bits(0.0));
}

#[test]
fn clash_clamps_and_follows_glow_sign() {
    // agsl:1074-1077:(sign(w)×(tintLuma−behindLuma)−0.3)/0.5 夹 [0,1]。
    // tint 白(luma≈1),behind 0.1,w>0 → (0.9−0.3)/0.5=1.2 → 1。
    let tint = [1.0, 1.0, 1.0];
    let a = clash(tint, 0.1, 1.0);
    assert_eq!(bits(a), bits(1.0));
    // 差恰 0.3 → 0;差 0.55 → 0.5。
    let tint_luma: f32 = 0.2126 + 0.7152 + 0.0722;
    let b = clash(tint, tint_luma - 0.3, 1.0);
    assert!(b.abs() < 1e-6, "b={b}");
    let c = clash(tint, tint_luma - 0.55, 1.0);
    assert!((c - 0.5).abs() < 1e-5, "c={c}");
    // w<0 反号:behind 比 tint 亮才 clash。
    let d = clash([0.0, 0.0, 0.0], 0.9, -1.0);
    assert_eq!(bits(d), bits(1.0));
}

#[test]
fn dock_fractions_and_points_match_sampler_source() {
    // BackdropLumaSampler.kt:214-220。
    assert_eq!(
        DOCK_LUMA_FRACTIONS.map(|f| f.map(bits)),
        [[0.5, 0.5], [0.2, 0.3], [0.8, 0.3], [0.2, 0.7], [0.8, 0.7]].map(|f| f.map(bits))
    );
    // bounds=(10,20)-(110,220) → w=100,h=200。
    let pts = dock_luma_points(Rect2::new(10.0, 20.0, 110.0, 220.0));
    let expect = [
        [60.0, 120.0],
        [30.0, 80.0],
        [90.0, 80.0],
        [30.0, 160.0],
        [90.0, 160.0],
    ];
    for i in 0..5 {
        assert_eq!(pts[i].map(bits), expect[i].map(bits), "point {i}");
    }
}

#[test]
fn dock_mean_luma_reads_srgb_channels_directly() {
    // :263-269:(.2126R+.7152G+.0722B)/255 逐像素求和后 ÷5。
    // 全白 0xFFFFFFFF → 1(浮点容差);全黑 → 0;混色手算。
    let white = dock_mean_luma_from_argb([0xFFFFFFFF; 5]);
    assert!((white - 1.0).abs() < 1e-6);
    assert_eq!(bits(dock_mean_luma_from_argb([0xFF000000; 5])), bits(0.0));
    // 单像素 R=255 其余黑:mean=(0.2126)/5。
    let one_red =
        dock_mean_luma_from_argb([0xFFFF0000, 0xFF000000, 0xFF000000, 0xFF000000, 0xFF000000]);
    let expect = 0.2126f32 / 5.0;
    assert!((one_red - expect).abs() < 1e-7, "got {one_red}");
}
