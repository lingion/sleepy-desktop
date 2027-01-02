use sleepy_glass::fallback::android_blur_radius_to_sigma;
use sleepy_glass::pipeline::neutral::{NeutralBlurPlan, NEUTRAL_BLUR_WGSL};
use sleepy_glass::pipeline::wire::MAX_BLUR_RADIUS;

#[test]
fn android_radius_is_scaled_to_pixels_before_sigma_conversion() {
    for density in [1.0, 1.25, 2.0, 3.0, 4.0] {
        let plan = NeutralBlurPlan::new([320.0, 480.0], 20.0, density).unwrap();
        assert_eq!(
            plan.size_px,
            [(320.0 * density) as u32, (480.0 * density) as u32]
        );
        assert_eq!(plan.sigma_px, android_blur_radius_to_sigma(20.0 * density));
        let per_pair_sigma = plan.sigma_px / (plan.pairs as f32).sqrt();
        assert!((per_pair_sigma.powi(2) * plan.pairs as f32 - plan.sigma_px.powi(2)).abs() < 0.001);
        assert!(plan.passes[0].direction_size[1] <= MAX_BLUR_RADIUS as f32);
        assert_eq!(plan.passes[0].direction_size[0], 1.0);
        assert_eq!(plan.passes[1].direction_size[0], 0.0);
    }
    let one = NeutralBlurPlan::new([320.0, 480.0], 20.0, 1.0).unwrap();
    assert!((one.sigma_px - 12.047).abs() < 0.0001);
    assert_eq!(one.pairs, 1);
    assert!(
        NeutralBlurPlan::new([320.0, 480.0], 20.0, 3.0)
            .unwrap()
            .pairs
            > 1
    );
}

#[test]
fn zero_radius_or_invalid_geometry_has_no_offscreen_plan() {
    for (size, radius, density) in [
        ([320.0, 480.0], 0.0, 1.0),
        ([0.0, 480.0], 20.0, 1.0),
        ([320.0, f32::NAN], 20.0, 1.0),
        ([320.0, 480.0], 20.0, 0.0),
        ([320.0, 480.0], f32::INFINITY, 1.0),
        ([f32::MIN_POSITIVE, 480.0], 20.0, f32::MIN_POSITIVE),
    ] {
        assert!(NeutralBlurPlan::new(size, radius, density).is_none());
    }
}

#[test]
fn neutral_shader_and_uniform_layout_validate_without_material_parameters() {
    let module = naga::front::wgsl::parse_str(NEUTRAL_BLUR_WGSL)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(NEUTRAL_BLUR_WGSL)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    let (_, ty) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("NeutralUniforms"))
        .unwrap();
    let naga::TypeInner::Struct { span, ref members } = ty.inner else {
        panic!("uniform struct")
    };
    assert_eq!(span, 32);
    assert_eq!(members.len(), 2);
    for name in ["fs_main", "fs_main_srgb"] {
        assert!(module
            .entry_points
            .iter()
            .any(|ep| ep.name == name && ep.stage == naga::ShaderStage::Fragment));
    }
}
