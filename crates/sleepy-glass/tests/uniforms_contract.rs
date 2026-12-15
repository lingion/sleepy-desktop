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
    assert_eq!(
        u.u_haze_sample.map(bits),
        [-70.5f32, -47.0, 0.5, 0.5].map(bits)
    );
    assert_eq!(
        u.u_haze_clamp.map(bits),
        [300.5f32, 0.5, 393.5, 61.5].map(bits)
    );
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
    OutlinePath::new(build_path(
        Rect2::new(0.0, 0.0, w, h),
        Radii::make_radius(r),
    ))
}

/// 矩形多边形轮廓(直线段; 其弧长度量与基线 PathMeasure 语义替身逐位一致)。
fn rect_outline(w: f32, h: f32) -> OutlinePath {
    use sleepy_glass::shape::PathOp;
    OutlinePath::new(vec![
        PathOp::Move { x: 0.0, y: 0.0 },
        PathOp::Line { x: w, y: 0.0 },
        PathOp::Line { x: w, y: h },
        PathOp::Line { x: 0.0, y: h },
        PathOp::Close,
    ])
}

// 黄金剖面位模式(与 contour_parity android_parity_profile_rect_* 同源)。
const GOLDEN_P100: [u32; 64] = [
    0x42480000u32,
    0x4248f7bcu32,
    0x424beb11u32,
    0x4250ffdcu32,
    0x42587a7bu32,
    0x4262c712u32,
    0x4257fe8au32,
    0x423d2838u32,
    0x4229b4a4u32,
    0x421b3cbbu32,
    0x421052a1u32,
    0x4208110bu32,
    0x4201e317u32,
    0x41facca1u32,
    0x41f4b3aeu32,
    0x41f12948u32,
    0x41f00000u32,
    0x41f12948u32,
    0x41f4b3aeu32,
    0x41facca1u32,
    0x4201e317u32,
    0x4208110bu32,
    0x421052a1u32,
    0x421b3cbbu32,
    0x4229b4a4u32,
    0x423d2838u32,
    0x4257fe8au32,
    0x4262c712u32,
    0x42587a7bu32,
    0x4250ffdcu32,
    0x424beb11u32,
    0x4248f7bcu32,
    0x42480000u32,
    0x4248f7bcu32,
    0x424beb11u32,
    0x4250ffdcu32,
    0x42587a7bu32,
    0x4262c712u32,
    0x4257fe8au32,
    0x423d2838u32,
    0x4229b4a4u32,
    0x421b3cbbu32,
    0x421052a1u32,
    0x4208110bu32,
    0x4201e317u32,
    0x41facca1u32,
    0x41f4b3aeu32,
    0x41f12948u32,
    0x41f00000u32,
    0x41f12948u32,
    0x41f4b3aeu32,
    0x41facca1u32,
    0x4201e317u32,
    0x4208110bu32,
    0x421052a1u32,
    0x421b3cbbu32,
    0x4229b4a4u32,
    0x423d2838u32,
    0x4257fe8au32,
    0x4262c712u32,
    0x42587a7bu32,
    0x4250ffdcu32,
    0x424beb11u32,
    0x4248f7bcu32,
];
const GOLDEN_P150: [u32; 64] = [
    0x42960000u32,
    0x4296b9cdu32,
    0x4298f04du32,
    0x4255955cu32,
    0x42220389u32,
    0x42038627u32,
    0x41df31b1u32,
    0x41c3765cu32,
    0x41af5cccu32,
    0x41a0696cu32,
    0x4195222fu32,
    0x418c9a25u32,
    0x41863775u32,
    0x41819464u32,
    0x417cdbceu32,
    0x41793331u32,
    0x41780000u32,
    0x41793331u32,
    0x417cdbceu32,
    0x41819464u32,
    0x41863775u32,
    0x418c9a25u32,
    0x4195222fu32,
    0x41a0696cu32,
    0x41af5cccu32,
    0x41c3765cu32,
    0x41df31b1u32,
    0x42038627u32,
    0x42220389u32,
    0x4255955cu32,
    0x4298f04du32,
    0x4296b9cdu32,
    0x42960000u32,
    0x4296b9cdu32,
    0x4298f04du32,
    0x4255955cu32,
    0x42220389u32,
    0x42038627u32,
    0x41df31b1u32,
    0x41c3765cu32,
    0x41af5cccu32,
    0x41a0696cu32,
    0x4195222fu32,
    0x418c9a25u32,
    0x41863775u32,
    0x41819464u32,
    0x417cdbceu32,
    0x41793331u32,
    0x41780000u32,
    0x41793331u32,
    0x417cdbceu32,
    0x41819464u32,
    0x41863775u32,
    0x418c9a25u32,
    0x4195222fu32,
    0x41a0696cu32,
    0x41af5cccu32,
    0x41c3765cu32,
    0x41df31b1u32,
    0x42038627u32,
    0x42220389u32,
    0x4255955cu32,
    0x4298f04du32,
    0x4296b9cdu32,
];

// uCurves 直通 cornerCurves(已对拍), uCircularCorners 归 fill_head 不重写。
#[test]
fn android_fill_contour_curves_from_corner_curves() {
    let mut u = GlassUniforms::zeroed();
    u.u_circular_corners = 1.0;
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    fill_contour(&mut u, &contour_input(), &style);
    let expected = liquid_glass_corner_curves(
        Size2::new(150.0, 31.0),
        LiquidGlassCornerRadii::uniform(15.5),
    );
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
    let goo = Goo {
        pills: vec![Rect2::new(0.0, 0.0, 60.0, 28.0)],
        blends: vec![],
        first_radius: None,
    };
    let second = superellipse_outline(100.0, 40.0, 20.0);
    let exact2 = LiquidGlassExactContour::from(&second.ops, second.bounds().center()).unwrap();

    // 0: outline null。
    let mut u = GlassUniforms::zeroed();
    fill_contour(&mut u, &contour_input(), &style);
    assert_eq!(bits(u.u_outlined), bits(0.0));

    // 1: outline 在, goo null, exact 缺席。
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        outline: Some(&outline),
        ..contour_input()
    };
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
    let input = ContourInput {
        dual_contours: Some((&outline, &second)),
        ..contour_input()
    };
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
    let input = ContourInput {
        exact_contours: Some(std::slice::from_ref(&exact)),
        ..contour_input()
    };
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
    // 用多边形轮廓逐值位级锁(矩形弧长与直线段 PathMeasure 语义替身双实现
    // 交叉逐位一致, 黄金值同 contour_parity profile_rect_150x31;
    // Skia 真值逐位性归 CI 金像)。曲线轮廓现算分支的回归由本文件
    // android_profile_curved_outline_computed_branch 以几何不变量覆盖
    // (全槽有限正/半径域/长短轴关系/对侧对称), 精确值受展平容差影响
    // 不可位级锁, 像素级归 CI 金像。
    let outline = rect_outline(150.0, 31.0);
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        outline: Some(&outline),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    let expected_profile: [u32; 64] = GOLDEN_P150;
    assert_eq!(u.u_profile.map(bits), expected_profile);
    assert_eq!(u.u_profile_centers.map(bits), [0u32; 4]);

    // dual → 两条轮廓各自中心与剖面, 逐值位级(矩形黄金值)。
    let second = rect_outline(100.0, 60.0);
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        dual_contours: Some((&outline, &second)),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    let expected2: [u32; 64] = GOLDEN_P100;
    assert_eq!(u.u_profile.map(bits), expected_profile);
    assert_eq!(u.u_profile2.map(bits), expected2);
    // 矩形 bounds 无控制点外扩, 中心精确 = (w/2,h/2), 位级断言。
    assert_eq!(
        u.u_profile_centers.map(bits),
        [75.0f32, 15.5, 50.0, 30.0].map(bits)
    );
}

// uContourStroke: analyticStroke 分支与 opacity 钳制(build :488-492)。
#[test]
fn android_contour_stroke_analytic_branch() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let rim = LiquidGlassRim {
        side: 0.5,
        corner: 1.5,
        flat: -0.2,
        shine: 0.2,
        minimum_shine: 0.0,
        screen_minimum_shine: false,
        analytic_stroke: true,
    };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        rim: Some(&rim),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    // opacity: finite coerceIn(0,1); 第 4 位 = (topLeft/width).coerceIn(0,.4)。
    assert_eq!(
        u.u_contour_stroke.map(bits),
        [0.5f32, 1.0, 0.0, (15.5f32 / 150.0).min(0.4)].map(bits)
    );

    // analyticStroke=false → 全零。
    let rim2 = LiquidGlassRim {
        analytic_stroke: false,
        ..rim
    };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        rim: Some(&rim2),
        ..contour_input()
    };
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

    let rim = LiquidGlassRim {
        side: 0.0,
        corner: 0.0,
        flat: 0.0,
        shine: 0.24,
        minimum_shine: 0.0,
        screen_minimum_shine: false,
        analytic_stroke: false,
    };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        rim: Some(&rim),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    let table = liquid_glass_shine_uniforms(Size2::new(150.0, 31.0), 0.24, 15.5);
    assert_eq!(
        u.u_shine_turns
            .to_vec()
            .iter()
            .map(|v| bits(*v))
            .collect::<std::vec::Vec<u32>>(),
        table[0..8]
            .iter()
            .copied()
            .map(bits)
            .collect::<std::vec::Vec<u32>>()
    );
    assert_eq!(
        u.u_shine_lit
            .to_vec()
            .iter()
            .map(|v| bits(*v))
            .collect::<std::vec::Vec<u32>>(),
        table[8..16]
            .iter()
            .copied()
            .map(bits)
            .collect::<std::vec::Vec<u32>>()
    );
    assert_eq!(u.u_shine_floor_lit.map(bits), [0u32; 8]);
    assert_eq!(
        u.u_shine_ends
            .to_vec()
            .iter()
            .map(|v| bits(*v))
            .collect::<std::vec::Vec<u32>>(),
        table[16..28]
            .iter()
            .copied()
            .map(bits)
            .collect::<std::vec::Vec<u32>>()
    );
    assert_eq!(
        u.u_shine_shares
            .to_vec()
            .iter()
            .map(|v| bits(*v))
            .collect::<std::vec::Vec<u32>>(),
        table[28..40]
            .iter()
            .copied()
            .map(bits)
            .collect::<std::vec::Vec<u32>>()
    );
}

// minimumShine floor(build :505-511): max 提升 + screen 增量。
#[test]
fn android_shine_minimum_floor_and_screen_delta() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let table = liquid_glass_shine_uniforms(Size2::new(150.0, 31.0), 0.24, 15.5);
    let floor = 0.10f32;

    // screen=false: lit 提升, floorLit 保持零。
    let rim = LiquidGlassRim {
        side: 0.0,
        corner: 0.0,
        flat: 0.0,
        shine: 0.24,
        minimum_shine: 0.10,
        screen_minimum_shine: false,
        analytic_stroke: false,
    };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        rim: Some(&rim),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    for i in 0..8 {
        let expected = table[8 + i].max(floor);
        assert_eq!(bits(u.u_shine_lit[i]), bits(expected), "lit[{i}]");
    }
    assert_eq!(u.u_shine_floor_lit.map(bits), [0u32; 8]);

    // screen=true: floorLit = 提升后 − 原值。
    let rim2 = LiquidGlassRim {
        screen_minimum_shine: true,
        ..rim
    };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        rim: Some(&rim2),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    for i in 0..8 {
        let previous = table[8 + i];
        let raised = previous.max(floor);
        assert_eq!(bits(u.u_shine_lit[i]), bits(raised), "lit[{i}]");
        assert_eq!(
            bits(u.u_shine_floor_lit[i]),
            bits(raised - previous),
            "floor[{i}]"
        );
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
    let input = ContourInput {
        goo: Some(&goo),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    let packed = liquid_glass_goo_uniforms(&goo.pills, &goo.blends, goo.first_radius);
    assert_eq!(
        u.u_pills
            .to_vec()
            .iter()
            .map(|v| bits(*v))
            .collect::<std::vec::Vec<u32>>(),
        packed[0..24]
            .iter()
            .copied()
            .map(bits)
            .collect::<std::vec::Vec<u32>>()
    );
    assert_eq!(
        u.u_goo
            .to_vec()
            .iter()
            .map(|v| bits(*v))
            .collect::<std::vec::Vec<u32>>(),
        packed[24..32]
            .iter()
            .copied()
            .map(bits)
            .collect::<std::vec::Vec<u32>>()
    );
    assert_eq!(
        u.u_pill_curves
            .to_vec()
            .iter()
            .map(|v| bits(*v))
            .collect::<std::vec::Vec<u32>>(),
        packed[32..56]
            .iter()
            .copied()
            .map(bits)
            .collect::<std::vec::Vec<u32>>()
    );
    assert_eq!(
        u.u_pill_centers
            .to_vec()
            .iter()
            .map(|v| bits(*v))
            .collect::<std::vec::Vec<u32>>(),
        packed[56..68]
            .iter()
            .copied()
            .map(bits)
            .collect::<std::vec::Vec<u32>>()
    );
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
    style.refraction_shoulder = Some(RefractionShoulder {
        width_dp: 40.0,
        blend: 1.5,
    });
    style.frost_band = Some(FrostBand {
        start_dp: 1.0,
        end_dp: 40.0,
        feather_dp: 0.5,
        blur_dp: 40.0,
        blend: -0.2,
    });
    style.lateral_refraction_gain = 0.9;
    style.edge_frost_width = 12.0;
    style.edge_frost_blur = -1.0;
    style.dispersion_profile = Some(DispersionProfile {
        width_dp: 40.0,
        blend: 2.0,
    });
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
    style2.dispersion_profile = Some(DispersionProfile {
        width_dp: 1e-9,
        blend: 0.8,
    });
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

// 修复轮 1: minimumShine floor 的 NaN 传播(Math.max 对位)。
#[test]
fn android_shine_minimum_floor_nan_propagates() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let rim = LiquidGlassRim {
        side: 0.0,
        corner: 0.0,
        flat: 0.0,
        shine: f64::NAN,
        minimum_shine: 0.10,
        screen_minimum_shine: true,
        analytic_stroke: false,
    };
    let mut u = GlassUniforms::zeroed();
    let input = ContourInput {
        rim: Some(&rim),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    assert!(
        u.u_shine_lit.iter().all(|v| v.is_nan()),
        "NaN shine must poison lit"
    );
    assert!(
        u.u_shine_floor_lit.iter().all(|v| v.is_nan()),
        "NaN floor delta must propagate"
    );
}

// 修复轮 2: 曲线轮廓现算分支判别用例(修复项 2, 补真覆盖)。
// 曲线剖面精确值受展平容差影响不可位级锁(报告记档), 此处锁几何不变量:
// 全 64 槽有限且为正、剖面在矩形内切圆与外接半径之间、长轴方向槽 > 短轴方向槽、
// 四象限对称。任何把曲线分支误接 FLAT_PROFILE/中心错位/量纲错误的回归都会红。
#[test]
fn android_profile_curved_outline_computed_branch() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    // 300x120 超椭圆 r26: 中心 (150,60), 半短边 60、半长边 150。
    let outline = superellipse_outline(300.0, 120.0, 26.0);
    let mut u = GlassUniforms::zeroed();
    // 夹具尺寸必须与轮廓一致(现算分支的射线中心取 pane 中点 size/2)。
    let input = ContourInput {
        size_dp: [300.0, 120.0],
        outline: Some(&outline),
        ..contour_input()
    };
    fill_contour(&mut u, &input, &style);
    let p = u.u_profile;
    // 全槽有限正数(现算分支真产出, 不是 FLAT_PROFILE)。
    assert!(
        p.iter().all(|v| v.is_finite() && *v > 0.0),
        "all slots computed"
    );
    // 半径域: 内切半径 ≤ profile ≤ 包围盒半对角线(保守包外扩余量放宽 1dp)。
    let half_diag = (150.0f32 * 150.0 + 60.0 * 60.0).sqrt() + 1.0;
    assert!(
        p.iter().all(|v| *v >= 55.0 && *v <= half_diag),
        "profile out of radial bounds: min={} max={}",
        p.iter().cloned().fold(f32::INFINITY, f32::min),
        p.iter().cloned().fold(f32::NEG_INFINITY, f32::max)
    );
    // slot0 = +x 方向(长轴): 接近 150; slot16 = +y 方向(短轴): 接近 60。
    assert!((p[0] - 150.0).abs() < 1.0, "long-axis slot0={}", p[0]);
    assert!((p[16] - 60.0).abs() < 1.0, "short-axis slot16={}", p[16]);
    assert!(p[0] > p[16], "long axis must exceed short axis");
    // 中心对称轮廓: slot k 与 slot k+32 在基线算法固有不对称内近似相等。
    // 实测与展平容差无关(tol 0.01/0.001/0.0001 下最大差恒 ~1.36e-3 dp):
    // 根因是 cross_ray 的角度量化写槽(first=ceil..last=floor), 同一几何边
    // 的采样点方向相对槽边界略不对称时写入不同槽集合, 基线同算法同现象;
    // 150 量级半径上取 2e-3 dp 上界(基线 Skia 弧长采样下的对称性归 CI 金像)。
    for k in 0..32 {
        assert!(
            (p[k] - p[k + 32]).abs() < 2e-3,
            "opposite slot {k}: {} vs {}",
            p[k],
            p[k + 32]
        );
    }
    // 基线怪癖: 本分支 firstContour 缺席 → centers 全零。
    assert_eq!(u.u_profile_centers.map(bits), [0u32; 4]);
}
