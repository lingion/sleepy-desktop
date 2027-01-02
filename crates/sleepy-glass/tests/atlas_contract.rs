//! haze 双图谱几何契约(f32 位级)。
//! 真源: 基线 b356e2349 LiquidGlassShader.kt:66-103(hazeAtlas)、:52-64(HAZE_ATLAS_SHADER)、
//! :221-229(sampling);BackdropAwareForeground.kt:73-96(前景双槽)。
//! 锁的不变量: padding=ceil(max(短边×0.5, 剩余blur×3, minimumPadding));
//! 槽沿短轴排列;等宽时 horizontal(width<=height);uClamp=像素中心钳位。

use sleepy_glass::pipeline::atlas::{foreground_atlas, haze_atlas, haze_slot_covered, sampling};
use sleepy_glass::shape::Rect2;

fn bits(x: f32) -> u32 {
    x.to_bits()
}

#[test]
fn padding_short_edge_branch_dock_pill() {
    // Dock pill: hazeBlur=15.6dp×density1=15.6px,sampled=0 → remaining=15.6,
    // 3×15.6=46.8 > 短边62×0.5=31 → padding=ceil(46.8)=47。
    let a = haze_atlas([300.0, 62.0], [10.0, 20.0], 15.6, 0.0, 0.0);
    assert_eq!(bits(a.padding_px), bits(47.0));
    assert_eq!(bits(a.remaining_blur_px), bits(15.6));
    // 高瘦 pane 不横排:300>62 → horizontal=false,槽沿 y 排。
    assert_eq!(a.clear_bounds_px, Rect2::new(0.0, 0.0, 300.0, 62.0));
    assert_eq!(a.haze_bounds_px, Rect2::new(0.0, 62.0, 300.0, 124.0));
    assert_eq!(a.size_px, [300.0 + 94.0, 62.0 + 94.0]);
    assert_eq!(a.source_origin_px, [10.0 + 47.0, 20.0 + 47.0]);
}

#[test]
fn padding_half_short_edge_branch_when_blur_small() {
    // 宽 pane:width=100<=height=200 → horizontal=true,槽沿 x 排。
    // remaining=1 → 3px < 短边100×0.5=50 → padding=50。
    let a = haze_atlas([100.0, 200.0], [0.0, 0.0], 1.0, 0.0, 0.0);
    assert_eq!(bits(a.padding_px), bits(50.0));
    assert_eq!(a.clear_bounds_px, Rect2::new(0.0, 0.0, 100.0, 200.0));
    assert_eq!(a.haze_bounds_px, Rect2::new(100.0, 0.0, 200.0, 200.0));
    assert_eq!(a.size_px, [200.0, 300.0]);
    assert_eq!(a.source_origin_px, [50.0, 50.0]);
}

#[test]
fn equal_width_and_height_is_horizontal() {
    // width<=height 含相等(:88)。正方形 64×64,blur=0 → padding=ceil(32)=32。
    let a = haze_atlas([64.0, 64.0], [1.0, 2.0], 0.0, 0.0, 0.0);
    assert_eq!(a.haze_bounds_px, Rect2::new(64.0, 0.0, 128.0, 64.0));
    assert_eq!(bits(a.padding_px), bits(32.0));
    assert_eq!(bits(a.remaining_blur_px), bits(0.0));
}

#[test]
fn remaining_blur_subtracts_sampled_in_quadrature() {
    // hazeBlur=16,sampled=12 → √(256−144)=√112。
    let a = haze_atlas([40.0, 120.0], [0.0, 0.0], 16.0, 12.0, 0.0);
    let expect = (16.0f32 * 16.0 - 12.0 * 12.0).max(0.0).sqrt();
    assert_eq!(bits(a.remaining_blur_px), bits(expect));
    // sampled 超过请求 → remaining 钳 0(:90 max(...,0f)),padding 走短边分支。
    let b = haze_atlas([40.0, 120.0], [0.0, 0.0], 10.0, 16.0, 0.0);
    assert_eq!(bits(b.remaining_blur_px), bits(0.0));
    assert_eq!(bits(b.padding_px), bits(20.0));
}

#[test]
fn minimum_padding_wins_and_fractional_sizes_ceil() {
    // minimumPadding=80 > max(50, 3) → 80。尺寸 100.2×200.7 → ceil 101×201,
    // 短边分支用 ceil 后的 101:101×0.5=50.5,但 minimum 80 仍最大。
    let a = haze_atlas([100.2, 200.7], [3.5, 4.5], 1.0, 0.0, 80.0);
    assert_eq!(bits(a.padding_px), bits(80.0));
    assert_eq!(a.clear_bounds_px, Rect2::new(0.0, 0.0, 101.0, 201.0));
    assert_eq!(a.haze_bounds_px, Rect2::new(101.0, 0.0, 202.0, 201.0));
    // sizePx = ceil(w+2p), ceil(h+2p)(:96)。
    assert_eq!(a.size_px, [101.0 + 160.0, 201.0 + 160.0]);
    assert_eq!(a.source_origin_px, [3.5 + 80.0, 4.5 + 80.0]);
}

#[test]
fn padding_ceils_three_sigma_not_floor() {
    // remaining=√(2.5²)=2.5 → 3×2.5=7.5 → ceil=8;短边 10×0.5=5 < 7.5。
    let a = haze_atlas([10.0, 30.0], [0.0, 0.0], 2.5, 0.0, 0.0);
    assert_eq!(bits(a.padding_px), bits(8.0));
}

#[test]
#[should_panic]
fn rejects_zero_min_dimension() {
    haze_atlas([0.0, 62.0], [0.0, 0.0], 1.0, 0.0, 0.0);
}

#[test]
#[should_panic]
fn rejects_negative_haze_blur() {
    haze_atlas([10.0, 30.0], [0.0, 0.0], -1.0, 0.0, 0.0);
}

#[test]
fn slot_clip_is_half_open_inside_only() {
    // HAZE_ATLAS_SHADER(:56-62):local=point−slot.xy;越界(<0 或 >=w/h)→ 透明。
    let slot = [10.0, 20.0, 30.0, 40.0];
    assert!(haze_slot_covered(slot, [10.0, 20.0])); // 左上含
    assert!(haze_slot_covered(slot, [39.999, 59.999]));
    assert!(!haze_slot_covered(slot, [40.0, 30.0])); // right 开
    assert!(!haze_slot_covered(slot, [20.0, 60.0])); // bottom 开
    assert!(!haze_slot_covered(slot, [9.999, 30.0]));
    assert!(!haze_slot_covered(slot, [20.0, 19.999]));
}

#[test]
fn sampling_maps_origin_and_pixel_center_clamp() {
    // LiquidGlassShader.sampling(:221-229):perDp=1/texelsPerDp;
    // uSample=(−origin×perDp, perDp, perDp);uClamp=像素中心 [l+.5,t+.5,r−.5,b−.5]。
    let s = sampling([47.0, 94.0], 2.0, Rect2::new(0.0, 0.0, 100.0, 200.0));
    assert_eq!(
        s.map(bits),
        [-47.0f32 * 0.5, -94.0 * 0.5, 0.5, 0.5, 0.5, 0.5, 99.5, 199.5].map(bits)
    );
}

#[test]
fn foreground_atlas_packs_two_disjoint_slots_without_padding() {
    // BackdropAwareForeground.create(:80-95):w=ceil,h=ceil,horizontal=w<=h,
    // scene=(0,0,w,h),mask 沿短轴翻倍。
    let f = foreground_atlas([100.4, 50.2]);
    assert_eq!(f.content_size_px, [101, 51]);
    assert_eq!(f.atlas_size_px, [101, 102]);
    assert_eq!(f.scene_slot, Rect2::new(0.0, 0.0, 101.0, 51.0));
    assert_eq!(f.mask_slot, Rect2::new(0.0, 51.0, 101.0, 102.0));
    let g = foreground_atlas([50.0, 100.0]);
    assert_eq!(g.atlas_size_px, [100, 100]);
    assert_eq!(g.mask_slot, Rect2::new(50.0, 0.0, 100.0, 100.0));
}
