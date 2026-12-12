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