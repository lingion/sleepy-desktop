//! glass-pane 批: Full 档 pane uniforms 两段合成装配契约(纯 CPU, 不触 GPU)。
//! 真源: LiquidGlassEffect.kt:146-167(build 调用方) + LiquidGlassShader.build;
//! GlassPaneCallback 可携完整轮廓 uniforms, prepare 经 uniform_bytes 上传(:573 路径)。

use sleepy_app::glass_host::pipeline::{assemble_full_pane_uniforms, GlassPaneCallback};
use sleepy_glass::contour::{
    capsule_continuous_path, LiquidGlassCornerRadii, LiquidGlassExactContour, OutlinePath,
};
use sleepy_glass::material::{Color, LiquidGlassGlow, LiquidGlassRim, LiquidGlassStyle};
use sleepy_glass::pipeline::decide::PipelineTier;
use sleepy_glass::pipeline::uniforms::{ContourInput, HeadInput};
use sleepy_glass::pipeline::wire::{fallback_uniform, uniform_bytes, FallbackInput};
use sleepy_glass::shader::GlassUniforms;

fn head_input() -> HeadInput {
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
        corners_dp: [15.5; 4],
        circular_corners: false,
    }
}

fn contour_input<'a>(
    outline: &'a OutlinePath,
    exact: &'a [LiquidGlassExactContour],
    rim: &'a LiquidGlassRim,
) -> ContourInput<'a> {
    ContourInput {
        size_dp: [150.0, 31.0],
        corners: LiquidGlassCornerRadii::uniform(15.5),
        glow: LiquidGlassGlow::NONE,
        density: 2.0,
        outline: Some(outline),
        dual_contours: None,
        goo: None,
        rim: Some(rim),
        exact_contours: Some(exact),
        cached_outline_profile: None,
        tolerance: 0.01,
    }
}

// 两段合成: head 坐标契约字段与轮廓段字段同时在位。
#[test]
fn android_assembled_uniforms_carry_head_and_contour() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let outline = OutlinePath::new(capsule_continuous_path(size()).unwrap());
    let exact = LiquidGlassExactContour::from_path(&outline).unwrap();
    let rim = LiquidGlassRim::sheet();
    let u = assemble_full_pane_uniforms(
        &head_input(),
        &contour_input(&outline, std::slice::from_ref(&exact), &rim),
        &style,
    );
    // head 段。
    assert_eq!(u.u_frame, [-23.5, -47.0, 0.5, 0.5]);
    assert_eq!(u.u_corners, [15.5; 4]);
    assert_eq!(u.u_shape, [150.0, 31.0, 20.0, 2.5]);
    // 轮廓段: 单 exact + outline 在 → uOutlined=4, uExact1 非零。
    assert_eq!(u.u_outlined, 4.0);
    assert!(u.u_exact1.iter().any(|v| *v != 0.0));
    assert!(u.u_curves.iter().any(|v| *v != 0.0));
    // shine(sheet rim): minimumShine=0.10 floor 生效。
    assert!(u.u_shine_lit.iter().all(|v| *v >= 0.10 - 1e-6));
}

fn size() -> sleepy_glass::shape::Size2 {
    sleepy_glass::shape::Size2::new(300.0, 62.0)
}

// GlassPaneCallback 经装配函数构造后携完整 uniforms, uniform_bytes 全长 2784。
#[test]
fn android_pane_callback_carries_full_contour_uniforms() {
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let outline = OutlinePath::new(capsule_continuous_path(size()).unwrap());
    let exact = LiquidGlassExactContour::from_path(&outline).unwrap();
    let rim = LiquidGlassRim::sheet();
    let u = assemble_full_pane_uniforms(
        &head_input(),
        &contour_input(&outline, std::slice::from_ref(&exact), &rim),
        &style,
    );
    let fallback = fallback_uniform(
        &FallbackInput {
            origin_px: [47.0, 94.0],
            density: 2.0,
            sampling: [-23.5, -47.0, 0.5, 0.5, 0.5, 0.5, 299.5, 61.5],
            atlas_size_px: [394.0, 156.0],
            pane_size_dp: [150.0, 31.0],
            tint: [0.0; 4],
            corners_dp: [15.5; 4],
            border: [0.0; 4],
        },
        PipelineTier::BlurVibrancy,
    );
    let cb = GlassPaneCallback::new(u, fallback, 7);
    assert_eq!(cb.source_capture, 7);
    let bytes = uniform_bytes(&cb.uniforms);
    assert_eq!(bytes.len(), 2784);
    // uOutlined 字节落位(offset 636 = u_rim 后): 4.0 的位模式出现在字节流。
    let outlined_off = core::mem::offset_of!(GlassUniforms, u_outlined);
    let mut word = [0u8; 4];
    word.copy_from_slice(&bytes[outlined_off..outlined_off + 4]);
    assert_eq!(f32::from_le_bytes(word), 4.0);
    // exact1 区段非零。
    let exact_off = core::mem::offset_of!(GlassUniforms, u_exact1);
    assert!(bytes[exact_off..exact_off + 576].iter().any(|b| *b != 0));
}

// 装配产物与手工 fill_head+fill_contour 逐字节一致(装配函数只是两段顺序合成)。
#[test]
fn android_assembly_equals_manual_two_stage_fill() {
    use sleepy_glass::pipeline::uniforms::{fill_contour, fill_head};
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    let outline = OutlinePath::new(capsule_continuous_path(size()).unwrap());
    let exact = LiquidGlassExactContour::from_path(&outline).unwrap();
    let rim = LiquidGlassRim::sheet();
    let assembled = assemble_full_pane_uniforms(
        &head_input(),
        &contour_input(&outline, std::slice::from_ref(&exact), &rim),
        &style,
    );
    let mut manual: GlassUniforms = unsafe { core::mem::zeroed() };
    fill_head(&mut manual, &head_input(), &style);
    fill_contour(
        &mut manual,
        &contour_input(&outline, std::slice::from_ref(&exact), &rim),
        &style,
    );
    assert_eq!(uniform_bytes(&assembled), uniform_bytes(&manual));
}
