//! GlassUniforms 坐标契约段装配。
//! 真源: LiquidGlassShader.kt build():281-330 区段(uSize/uFrame/uSample/uClamp/
//! uTexels/uFrostRadiusMode/uHaze*/uVeil/uShape/uCorners/uOptics);
//! :195-198 NO_HAZE 常量(Dart _noHaze 拆段)。

use bytemuck::Zeroable;
use sleepy_glass::material::{Color, LiquidGlassStyle};
use sleepy_glass::pipeline::uniforms::{fill_head, HeadInput, NO_HAZE_CLAMP, NO_HAZE_SAMPLE};
use sleepy_glass::shader::GlassUniforms;

fn bits(x: f32) -> u32 {
    x.to_bits()
}

fn sample_input() -> HeadInput {
    HeadInput {
        size_dp: [150.0, 31.0],
        origin_px: [47.0, 94.0],
        density: 2.0,
        stretch: 1.0,
        atlas_size_px: [394.0, 156.0],
        sampling: [-23.5, -47.0, 0.5, 0.5, 0.5, 0.5, 299.5, 61.5],
        haze_sampling: None,
        held_frost_texel_px: 3.0,
        frost_radius_sampling: false,
        veil: [0.0; 4],
        corners_dp: [15.5, 15.5, 15.5, 15.5],
        circular_corners: true,
    }
}

#[test]
fn head_fills_coordinate_contract_fields_verbatim() {
    let mut u = GlassUniforms::zeroed();
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    fill_head(&mut u, &sample_input(), &style);
    assert_eq!(u.u_size.map(bits), [394.0f32, 156.0].map(bits));
    assert_eq!(u.u_frame.map(bits), [-23.5f32, -47.0, 0.5, 0.5].map(bits));
    assert_eq!(u.u_sample.map(bits), [-23.5f32, -47.0, 0.5, 0.5].map(bits));
    assert_eq!(u.u_clamp.map(bits), [0.5f32, 0.5, 299.5, 61.5].map(bits));
    // uTexels=(1/(density×stretch), heldFrostTexelPx)。
    assert_eq!(u.u_texels.map(bits), [0.5f32, 3.0].map(bits));
    assert_eq!(bits(u.u_frost_radius_mode), bits(0.0));
    // uShape=(w,h,bevel,blur) dp;默认 style bevel20/blur2.5。
    assert_eq!(u.u_shape.map(bits), [150.0f32, 31.0, 20.0, 2.5].map(bits));
    assert_eq!(u.u_corners.map(bits), [15.5f32; 4].map(bits));
    assert_eq!(bits(u.u_circular_corners), bits(1.0));
    // uOptics=(refraction,saturation,brightness) 默认 60/1.5/1。
    assert_eq!(u.u_optics.map(bits), [60.0f32, 1.5, 1.0].map(bits));
    assert_eq!(u.u_veil.map(bits), [0.0f32; 4].map(bits));
}

#[test]
fn no_haze_uses_dart_no_haze_split_constants() {
    let mut u = GlassUniforms::zeroed();
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    fill_head(&mut u, &sample_input(), &style);
    assert_eq!(u.u_haze_sample.map(bits), NO_HAZE_SAMPLE.map(bits));
    assert_eq!(u.u_haze_clamp.map(bits), NO_HAZE_CLAMP.map(bits));
    assert_eq!(bits(u.u_haze), bits(0.0));
    assert_eq!(NO_HAZE_SAMPLE.map(bits), [0.0f32, 0.0, 1.0, 1.0].map(bits));
    assert_eq!(NO_HAZE_CLAMP.map(bits), [0.0f32; 4].map(bits));
}

#[test]
fn haze_sampling_present_writes_slot_and_share() {
    let mut u = GlassUniforms::zeroed();
    let mut style = LiquidGlassStyle::new(Color::TRANSPARENT);
    style.haze = 0.72;
    let mut input = sample_input();
    input.haze_sampling = Some([-70.5, -47.0, 0.5, 0.5, 300.5, 0.5, 393.5, 61.5]);
    fill_head(&mut u, &input, &style);
    assert_eq!(u.u_haze_sample.map(bits), [-70.5f32, -47.0, 0.5, 0.5].map(bits));
    assert_eq!(u.u_haze_clamp.map(bits), [300.5f32, 0.5, 393.5, 61.5].map(bits));
    assert_eq!(bits(u.u_haze), bits(0.72));
}

#[test]
fn frost_radius_mode_and_stretch_follow_inputs() {
    let mut u = GlassUniforms::zeroed();
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let mut input = sample_input();
    input.frost_radius_sampling = true;
    input.stretch = 2.0;
    fill_head(&mut u, &input, &style);
    assert_eq!(bits(u.u_frost_radius_mode), bits(1.0));
    // 1/(2×2)=0.25。
    assert_eq!(bits(u.u_texels[0]), bits(0.25));
}

#[test]
fn head_fill_leaves_other_fields_untouched() {
    let mut u = GlassUniforms::zeroed();
    u.u_profile[7] = 0.125;
    u.u_exact1[143] = 42.0;
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    fill_head(&mut u, &sample_input(), &style);
    assert_eq!(bits(u.u_profile[7]), bits(0.125));
    assert_eq!(bits(u.u_exact1[143]), bits(42.0));
}
// ---------------------------------------------------------------------
// glass-pane 批: fill_contour 轮廓段装配(LiquidGlassShader.build :322-529)
// ---------------------------------------------------------------------

use sleepy_glass::contour::{
    capsule_continuous_path, liquid_glass_corner_curves, liquid_glass_goo_uniforms,
    liquid_glass_shine_uniforms, Goo, LiquidGlassCornerRadii, LiquidGlassExactContour, OutlinePath,
};
use sleepy_glass::material::{LiquidGlassGlow, LiquidGlassRim};
use sleepy_glass::pipeline::uniforms::{fill_contour, ContourInput};
use sleepy_glass::shape::{build_path, Radii, Rect2, Size2};

fn contour_input() -> ContourInput<'static> {
    ContourInput {
        size_dp: [150.0, 31.0],
        corners: LiquidGlassCornerRadii::uniform(15.5),
        glow: LiquidGlassGlow::NONE,
        density: 2.0,
        outline: None,
        dual_contours: None,
        goo: None,
        rim: None,
        exact_contours: None,
        cached_outline_profile: None,
        tolerance: 0.01,
    }
}

fn superellipse_outline(w: f32, h: f32, r: f32) -> OutlinePath {
    OutlinePath::new(build_path(Rect2::new(0.0, 0.0, w, h), Radii::make_radius(r)))
}

// uCurves 直通 cornerCurves(已对拍), uCircularCorners 归 fill_head 不重写。
#[test]
fn android_fill_contour_curves_from_corner_curves() {
    let mut u = GlassUniforms::zeroed();
    u.u_circular_corners = 1.0;
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    fill_contour(&mut u, &contour_input(), &style);
    let expected = liquid_glass_corner_curves(Size2::new(150.0, 31.0), LiquidGlassCornerRadii::uniform(15.5));
    assert_eq!(u.u_curves.map(bits), expected.map(bits));
    // fill_contour 不触碰 head 字段。
    assert_eq!(bits(u.u_circular_corners), bits(1.0));
}

// uOutlined 六分支判别锁(build :464-473)。
#[test]
fn android_outlined_six_branch_discriminator() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let outline = superellipse_outline(300.0, 120.0, 26.0);
    let exact = LiquidGlassExactContour::from(&outline.ops, outline.bounds().center()).unwrap();
    let goo = Goo { pills: vec![Rect2::new(0.0, 0.0, 60.0, 28.0)], blends: vec![], first_radius: None };
    let second = superellipse_outline(100.0, 40.0, 20.0);
    let exact2 = LiquidGlassExactContour::from(&second.ops, second.bounds().center()).unwrap();

    // 0: outline null。
    let mut u = GlassUniforms::zeroed();
    fill_contour(&mut u, &contour_input(), &style);
    assert_eq!(bits(u.u_outlined), bits(0.0));

    // 1: outline 在, goo null, exact 缺席。
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput { outline: Some(&outline), ..contour_input() };
    fill_contour(&mut u, &input, &style);
    assert_eq!(bits(u.u_outlined), bits(1.0));

    // 2: outline + goo(exact 即便提供也被 goo 否决)。
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        outline: Some(&outline),
        goo: Some(&goo),
        exact_contours: Some(std::slice::from_ref(&exact)),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    assert_eq!(bits(u.u_outlined), bits(2.0));
    assert_eq!(u.u_exact1.map(bits), [0u32; 144]);

    // 3: dualContours 在, exact 缺席。
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput { dual_contours: Some((&outline, &second)), ..contour_input() };
    fill_contour(&mut u, &input, &style);
    assert_eq!(bits(u.u_outlined), bits(3.0));

    // 4: 单 exact 接受(outline 在, dual null, goo null)。
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        outline: Some(&outline),
        exact_contours: Some(std::slice::from_ref(&exact)),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    assert_eq!(bits(u.u_outlined), bits(4.0));
    assert_eq!(u.u_exact1.map(bits), exact.pack(2.0).unwrap().map(bits));
    assert_eq!(u.u_exact2.map(bits), [0u32; 144]);

    // 5: 双 exact 接受(dual 在)。
    let mut u = GlassUniforms::zeroed();
    let two = [exact.clone(), exact2];
    let input = ContourInput {
        dual_contours: Some((&outline, &second)),
        exact_contours: Some(&two),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    assert_eq!(bits(u.u_outlined), bits(5.0));
    assert_eq!(u.u_exact1.map(bits), two[0].pack(2.0).unwrap().map(bits));
    assert_eq!(u.u_exact2.map(bits), two[1].pack(2.0).unwrap().map(bits));
}

// exact 接受门槛(build :447-453): 单 exact 无 outline 拒绝; 双 exact 无 dual 拒绝。
#[test]
fn android_exact_acceptance_gates() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let outline = superellipse_outline(300.0, 120.0, 26.0);
    let exact = LiquidGlassExactContour::from(&outline.ops, outline.bounds().center()).unwrap();

    // 单 exact 但 outline null → exact 拒绝, uOutlined=0。
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput { exact_contours: Some(std::slice::from_ref(&exact)), ..contour_input() };
    fill_contour(&mut u, &input, &style);
    assert_eq!(bits(u.u_outlined), bits(0.0));
    assert_eq!(u.u_exact1.map(bits), [0u32; 144]);

    // 双 exact 但 dual null → 拒绝, 退回 outline 分支 1。
    let second = superellipse_outline(100.0, 40.0, 20.0);
    let exact2 = LiquidGlassExactContour::from(&second.ops, second.bounds().center()).unwrap();
    let two = [exact.clone(), exact2];
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        outline: Some(&outline),
        exact_contours: Some(&two),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    assert_eq!(bits(u.u_outlined), bits(1.0));
    assert_eq!(u.u_exact1.map(bits), [0u32; 144]);
}

// uProfile 三分支(build :475-482): firstContour / outline null 全零 / 现算。
#[test]
fn android_profile_three_branches() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    // outline null → FLAT_PROFILE 全零, centers 全零。
    let mut u = GlassUniforms::zeroed();
    fill_contour(&mut u, &contour_input(), &style);
    assert_eq!(u.u_profile.map(bits), [0u32; 64]);
    assert_eq!(u.u_profile2.map(bits), [0u32; 64]);
    assert_eq!(u.u_profile_centers.map(bits), [0u32; 4]);

    // outline 在但无 exact → 现算 profile(中心=pane 中点参与射线),
    // 但基线 :484-485 的 uProfileCenters 只取 firstContour; 本分支
    // firstContour 缺席, centers 保持全零(基线怪癖照搬)。
    let outline = superellipse_outline(300.0, 120.0, 26.0);
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput { outline: Some(&outline), ..contour_input() };
    fill_contour(&mut u, &input, &style);
    assert!(u.u_profile.iter().any(|v| *v > 0.0));
    assert_eq!(u.u_profile_centers.map(bits), [0u32; 4]);

    // dual → 两条轮廓各自中心与剖面。
    let second = superellipse_outline(100.0, 40.0, 20.0);
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput { dual_contours: Some((&outline, &second)), ..contour_input() };
    fill_contour(&mut u, &input, &style);
    assert!(u.u_profile.iter().any(|v| *v > 0.0));
    assert!(u.u_profile2.iter().any(|v| *v > 0.0));
    // 中心来自 Compose Rect.center(bounds), bounds 是含控制点的保守包,
    // 可略越出矩形 → 中心与标称 (w/2,h/2) 可有 1 ULP 差, 按容差断言。
    let expected_centers = [150.0f32, 60.0, 50.0, 20.0];
    for i in 0..4 {
        assert!((u.u_profile_centers[i] - expected_centers[i]).abs() < 1e-3,
            "center[{i}] actual={} expected={}", u.u_profile_centers[i], expected_centers[i]);
    }
}

// uContourStroke: analyticStroke 分支与 opacity 钳制(build :488-492)。
#[test]
fn android_contour_stroke_analytic_branch() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let rim = LiquidGlassRim { side: 0.5, corner: 1.5, flat: -0.2, shine: 0.2, minimum_shine: 0.0, screen_minimum_shine: false, analytic_stroke: true };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput { rim: Some(&rim), ..contour_input() };
    fill_contour(&mut u, &input, &style);
    // opacity: finite coerceIn(0,1); 第 4 位 = (topLeft/width).coerceIn(0,.4)。
    assert_eq!(u.u_contour_stroke.map(bits), [0.5f32, 1.0, 0.0, (15.5f32 / 150.0).min(0.4)].map(bits));

    // analyticStroke=false → 全零。
    let rim2 = LiquidGlassRim { analytic_stroke: false, ..rim };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput { rim: Some(&rim2), ..contour_input() };
    fill_contour(&mut u, &input, &style);
    assert_eq!(u.u_contour_stroke.map(bits), [0u32; 4]);

    // rim null → 全零。
    let mut u = GlassUniforms::zeroed();
    fill_contour(&mut u, &contour_input(), &style);
    assert_eq!(u.u_contour_stroke.map(bits), [0u32; 4]);
}

// uShine 五段: rim null 全零; rim 在对拍表直通(build :493-517)。
#[test]
fn android_shine_five_segments_null_and_table() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let mut u = GlassUniforms::zeroed();
    fill_contour(&mut u, &contour_input(), &style);
    assert_eq!(u.u_shine_turns.map(bits), [0u32; 8]);
    assert_eq!(u.u_shine_lit.map(bits), [0u32; 8]);
    assert_eq!(u.u_shine_floor_lit.map(bits), [0u32; 8]);
    assert_eq!(u.u_shine_ends.map(bits), [0u32; 12]);
    assert_eq!(u.u_shine_shares.map(bits), [0u32; 12]);

    let rim = LiquidGlassRim { side: 0.0, corner: 0.0, flat: 0.0, shine: 0.24, minimum_shine: 0.0, screen_minimum_shine: false, analytic_stroke: false };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput { rim: Some(&rim), ..contour_input() };
    fill_contour(&mut u, &input, &style);
    let table = liquid_glass_shine_uniforms(Size2::new(150.0, 31.0), 0.24, 15.5);
    assert_eq!(u.u_shine_turns.to_vec().iter().map(|v| bits(*v)).collect::<std::vec::Vec<u32>>(), table[0..8].iter().copied().map(bits).collect::<std::vec::Vec<u32>>());
    assert_eq!(u.u_shine_lit.to_vec().iter().map(|v| bits(*v)).collect::<std::vec::Vec<u32>>(), table[8..16].iter().copied().map(bits).collect::<std::vec::Vec<u32>>());
    assert_eq!(u.u_shine_floor_lit.map(bits), [0u32; 8]);
    assert_eq!(u.u_shine_ends.to_vec().iter().map(|v| bits(*v)).collect::<std::vec::Vec<u32>>(), table[16..28].iter().copied().map(bits).collect::<std::vec::Vec<u32>>());
    assert_eq!(u.u_shine_shares.to_vec().iter().map(|v| bits(*v)).collect::<std::vec::Vec<u32>>(), table[28..40].iter().copied().map(bits).collect::<std::vec::Vec<u32>>());
}

// minimumShine floor(build :505-511): max 提升 + screen 增量。
#[test]
fn android_shine_minimum_floor_and_screen_delta() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let table = liquid_glass_shine_uniforms(Size2::new(150.0, 31.0), 0.24, 15.5);
    let floor = 0.10f32;

    // screen=false: lit 提升, floorLit 保持零。
    let rim = LiquidGlassRim { side: 0.0, corner: 0.0, flat: 0.0, shine: 0.24, minimum_shine: 0.10, screen_minimum_shine: false, analytic_stroke: false };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput { rim: Some(&rim), ..contour_input() };
    fill_contour(&mut u, &input, &style);
    for i in 0..8 {
        let expected = table[8 + i].max(floor);
        assert_eq!(bits(u.u_shine_lit[i]), bits(expected), "lit[{i}]");
    }
    assert_eq!(u.u_shine_floor_lit.map(bits), [0u32; 8]);

    // screen=true: floorLit = 提升后 − 原值。
    let rim2 = LiquidGlassRim { screen_minimum_shine: true, ..rim };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput { rim: Some(&rim2), ..contour_input() };
    fill_contour(&mut u, &input, &style);
    for i in 0..8 {
        let previous = table[8 + i];
        let raised = previous.max(floor);
        assert_eq!(bits(u.u_shine_lit[i]), bits(raised), "lit[{i}]");
        assert_eq!(bits(u.u_shine_floor_lit[i]), bits(raised - previous), "floor[{i}]");
    }
}

// goo 段: null 全零; 在对拍表切片直通(build :518-529)。
#[test]
fn android_goo_segments_null_and_packed() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let mut u = GlassUniforms::zeroed();
    fill_contour(&mut u, &contour_input(), &style);
    assert_eq!(u.u_pills.map(bits), [0u32; 24]);
    assert_eq!(u.u_goo.map(bits), [0u32; 8]);
    assert_eq!(u.u_pill_curves.map(bits), [0u32; 24]);
    assert_eq!(u.u_pill_centers.map(bits), [0u32; 12]);

    let goo = Goo {
        pills: vec![
            Rect2::new(0.0, 0.0, 60.0, 28.0),
            Rect2::new(64.0, 0.0, 124.0, 28.0),
            Rect2::new(128.0, 0.0, 188.0, 28.0),
        ],
        blends: vec![0.6, 0.4],
        first_radius: Some(14.0),
    };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput { goo: Some(&goo), ..contour_input() };
    fill_contour(&mut u, &input, &style);
    let packed = liquid_glass_goo_uniforms(&goo.pills, &goo.blends, goo.first_radius);
    assert_eq!(u.u_pills.to_vec().iter().map(|v| bits(*v)).collect::<std::vec::Vec<u32>>(), packed[0..24].iter().copied().map(bits).collect::<std::vec::Vec<u32>>());
    assert_eq!(u.u_goo.to_vec().iter().map(|v| bits(*v)).collect::<std::vec::Vec<u32>>(), packed[24..32].iter().copied().map(bits).collect::<std::vec::Vec<u32>>());
    assert_eq!(u.u_pill_curves.to_vec().iter().map(|v| bits(*v)).collect::<std::vec::Vec<u32>>(), packed[32..56].iter().copied().map(bits).collect::<std::vec::Vec<u32>>());
    assert_eq!(u.u_pill_centers.to_vec().iter().map(|v| bits(*v)).collect::<std::vec::Vec<u32>>(), packed[56..68].iter().copied().map(bits).collect::<std::vec::Vec<u32>>());
}

// 外观段(build :328-446, 休眠 Dock 字段除外): 默认 style 逐值。
#[test]
fn android_appearance_segments_default_style() {
    let mut u = GlassUniforms::zeroed();
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    fill_contour(&mut u, &contour_input(), &style);
    assert_eq!(bits(u.u_refraction_limit), bits(1.0));
    assert_eq!(bits(u.u_refraction_profile_power), bits(1.0));
    assert_eq!(u.u_refraction_shoulder.map(bits), [0u32; 2]);
    assert_eq!(u.u_frost_band.map(bits), [0u32; 4]);
    assert_eq!(bits(u.u_frost_band_blend), bits(0.0));
    assert_eq!(bits(u.u_lateral_refraction_gain), bits(0.0));
    assert_eq!(u.u_edge_frost.map(bits), [0u32; 2]);
    assert_eq!(u.u_tint.map(bits), [0u32; 4]);
    // uLight=(rim .6, rimWidth 1.3, endShade 0)。
    assert_eq!(u.u_light.map(bits), [0.6f32, 1.3, 0.0].map(bits));
    // uGlow 第 4 位=contrast; NONE glow=(0,0,0,contrast 0)。
    assert_eq!(u.u_glow.map(bits), [0u32; 4]);
    assert_eq!(u.u_glow_spread.map(bits), [1.0f32, 0.0].map(bits));
    assert_eq!(u.u_edge.map(bits), [0u32; 3]);
    assert_eq!(u.u_dispersion_profile.map(bits), [0u32; 2]);
    // uRim=(rimTail 0, rimFocus 0, rimAdded 0, hairlineSideOrHairline 0)。
    assert_eq!(u.u_rim.map(bits), [0u32; 4]);
}

// 外观段钳制: profilePower 非有限退 1, shoulder/frostBand 合法性门槛,
// lateralGain/edgeFrost/dispersion 钳制(build :331-440)。
#[test]
fn android_appearance_clamps_and_validity_gates() {
    use sleepy_glass::material::{DispersionProfile, FrostBand, RefractionShoulder};
    let mut style = LiquidGlassStyle::new(Color::TRANSPARENT);
    style.refraction_profile_power = f64::NAN;
    style.refraction_shoulder = Some(RefractionShoulder { width_dp: 40.0, blend: 1.5 });
    style.frost_band = Some(FrostBand { start_dp: 1.0, end_dp: 40.0, feather_dp: 0.5, blur_dp: 40.0, blend: -0.2 });
    style.lateral_refraction_gain = 0.9;
    style.edge_frost_width = 12.0;
    style.edge_frost_blur = -1.0;
    style.dispersion_profile = Some(DispersionProfile { width_dp: 40.0, blend: 2.0 });
    let mut u = GlassUniforms::zeroed();
    fill_contour(&mut u, &contour_input(), &style);
    assert_eq!(bits(u.u_refraction_profile_power), bits(1.0));
    // shoulder: width coerceAtMost(32)=32, blend coerceIn(0,1)=1。
    assert_eq!(u.u_refraction_shoulder.map(bits), [32.0f32, 1.0].map(bits));
    // frostBand: end 40>32 → 非法 → 全零。
    assert_eq!(u.u_frost_band.map(bits), [0u32; 4]);
    assert_eq!(bits(u.u_frost_band_blend), bits(0.0));
    assert_eq!(bits(u.u_lateral_refraction_gain), bits(0.5));
    assert_eq!(u.u_edge_frost.map(bits), [8.0f32, 0.0].map(bits));
    assert_eq!(u.u_dispersion_profile.map(bits), [32.0f32, 1.0].map(bits));

    // dispersion width 下溢(<1e-3f)禁用 blend。
    let mut style2 = LiquidGlassStyle::new(Color::TRANSPARENT);
    style2.dispersion_profile = Some(DispersionProfile { width_dp: 1e-9, blend: 0.8 });
    let mut u = GlassUniforms::zeroed();
    fill_contour(&mut u, &contour_input(), &style2);
    assert_eq!(u.u_dispersion_profile.map(bits), [0u32; 2]);
}

// fill_head + fill_contour 两段合成后布局契约不变: 字节数/关键偏移不动。
#[test]
fn android_two_stage_assembly_layout_contract_unchanged() {
    let mut u = GlassUniforms::zeroed();
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    fill_head(&mut u, &sample_input(), &style);
    let outline = OutlinePath::new(capsule_continuous_path(Size2::new(300.0, 62.0)).unwrap());
    let exact = LiquidGlassExactContour::from_path(&outline).unwrap();
    let rim = LiquidGlassRim::sheet();
    let input = ContourInput {
        size_dp: [150.0, 31.0],
        corners: LiquidGlassCornerRadii::uniform(15.5),
        glow: LiquidGlassGlow::NONE,
        density: 2.0,
        outline: Some(&outline),
        dual_contours: None,
        goo: None,
        rim: Some(&rim),
        exact_contours: Some(std::slice::from_ref(&exact)),
        cached_outline_profile: None,
        tolerance: 0.01,
    };
    fill_contour(&mut u, &input, &style);
    assert_eq!(core::mem::size_of::<GlassUniforms>(), 2784);
    assert_eq!(core::mem::offset_of!(GlassUniforms, u_curves), 208);
    assert_eq!(core::mem::offset_of!(GlassUniforms, u_profile), 640);
    assert_eq!(core::mem::offset_of!(GlassUniforms, u_exact1), 1168);
    // head 字段保持 fill_head 产物。
    assert_eq!(u.u_frame.map(bits), [-23.5f32, -47.0, 0.5, 0.5].map(bits));
    assert_eq!(u.u_shape.map(bits), [150.0f32, 31.0, 20.0, 2.5].map(bits));
    // exact 接受(单轮廓 + outline 在 + goo null)→ uOutlined=4。
    assert_eq!(bits(u.u_outlined), bits(4.0));
}
