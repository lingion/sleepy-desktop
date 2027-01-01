//! WGSL 静态契约:naga parse + validate 零错误,uniform 布局 16N 对齐。
//! 真源:task-glass-2-brief TDD 1;shader 文本 = agsl 1233 行全译(休眠面除外)。

use naga::valid::{Capabilities, ValidationFlags, Validator};
use sleepy_glass::shader::{uniform_size_bytes, GlassUniforms, LIQUID_GLASS_WGSL};

fn parse_and_validate() -> (naga::Module, naga::valid::ModuleInfo) {
    let module = naga::front::wgsl::parse_str(LIQUID_GLASS_WGSL).unwrap_or_else(|e| {
        panic!(
            "WGSL parse failed:\n{}",
            e.emit_to_string(LIQUID_GLASS_WGSL)
        )
    });
    let mut validator = Validator::new(ValidationFlags::all(), Capabilities::all());
    let info = validator
        .validate(&module)
        .unwrap_or_else(|e| panic!("WGSL validate failed: {e:?}"));
    (module, info)
}

#[test]
fn wgsl_parses_and_validates_without_errors() {
    let (module, _info) = parse_and_validate();
    // fragment 入口必须存在(桌面管线 fs_main)。
    assert!(module
        .entry_points
        .iter()
        .any(|ep| ep.stage == naga::ShaderStage::Fragment && ep.name == "fs_main"));
}

#[test]
fn rounded_rectangle_masks_premultiplied_output_with_signed_inset() {
    let (_module, _info) = parse_and_validate();
    let fs_main = LIQUID_GLASS_WGSL
        .split_once("fn fs_main(")
        .expect("fragment entry present")
        .1;
    let (geometry, shading) = fs_main
        .split_once("  let lens =")
        .expect("geometry precedes shading");
    let (other_contours, rounded_rectangle) = geometry
        .rsplit_once("\n  } else {")
        .expect("rounded rectangle is the final geometry branch");
    assert!(other_contours.contains("var mask: f32 = 1.0;"));
    assert_eq!(
        other_contours
            .matches("mask = clamp(0.5 + inset / max(u.uTexels.x, 1e-4), 0.0, 1.0);")
            .count(),
        3
    );
    let rounded_rectangle = rounded_rectangle
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(rounded_rectangle.contains(
        "if (u.uCircularCorners >= 0.5) { \
         signed = -roundedBoxDistance(centered, halfSize, radius); \
         } else { signed = cornerInset(centered, halfSize); }"
    ));
    assert!(rounded_rectangle
        .contains("mask = clamp(0.5 + signed / max(u.uTexels.x, 1e-4), 0.0, 1.0);"));
    assert!(!shading.contains("mask ="));
    assert!(shading.contains("return vec4f(min(glass, vec3f(coverage)) * mask, coverage * mask);"));
}

#[test]
fn uniform_struct_size_is_16_aligned_and_matches_rust_layout() {
    let (module, _) = parse_and_validate();
    let (_, ty) = module
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("GlassUniforms"))
        .expect("GlassUniforms struct present");
    let naga::TypeInner::Struct { ref members, span } = ty.inner else {
        panic!("GlassUniforms must be a struct");
    };
    assert_eq!(
        span % 16,
        0,
        "uniform address space requires 16-byte struct span"
    );
    assert_eq!(span as usize, uniform_size_bytes());
    assert_eq!(span as usize, core::mem::size_of::<GlassUniforms>());
    for m in members {
        assert_eq!(
            m.offset % 4,
            0,
            "member {} misaligned",
            m.name.clone().unwrap_or_default()
        );
    }
}

#[test]
fn uniform_arrays_are_vec4_stepped() {
    let (module, _) = parse_and_validate();
    let (_, ty) = module
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("GlassUniforms"))
        .unwrap();
    let naga::TypeInner::Struct { ref members, .. } = ty.inner else {
        panic!()
    };
    // 数组 uniform 一律 vec4f 步进(agsl float4[N] 与 float2[6] 的 12 float 重排)。
    let expect_arrays: &[(&str, u32)] = &[
        ("uCurves", 12),
        ("uProfile", 16),
        ("uProfile2", 16),
        ("uExact1", 36),
        ("uExact2", 36),
        ("uShineTurns", 2),
        ("uShineLit", 2),
        ("uShineFloorLit", 2),
        ("uShineEnds", 3),
        ("uShineShares", 3),
        ("uPills", 6),
        ("uGoo", 2),
        ("uPillCurves", 6),
        ("uPillCenters", 3),
    ];
    for (name, count) in expect_arrays {
        let m = members
            .iter()
            .find(|m| m.name.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("missing array member {name}"));
        let naga::TypeInner::Array { base, size, stride } = module.types[m.ty].inner else {
            panic!("{name} must be an array");
        };
        assert_eq!(stride, 16, "{name} stride");
        assert_eq!(
            size,
            naga::ArraySize::Constant(std::num::NonZeroU32::new(*count).unwrap())
        );
        assert!(
            matches!(
                module.types[base].inner,
                naga::TypeInner::Vector {
                    size: naga::VectorSize::Quad,
                    scalar: naga::Scalar {
                        kind: naga::ScalarKind::Float,
                        width: 4
                    }
                }
            ),
            "{name} element must be vec4f"
        );
    }
}

#[test]
fn dormant_dock_uniforms_are_absent() {
    // 休眠裁决(task-glass-2-brief):生产无构造点的 Dock 响应面不译。
    for name in [
        "uDockTone",
        "uDockToneBright",
        "uDockToneDark",
        "uDockDarkLowTone",
        "uDockDarkLowToneBlend",
        "uDockBrightRim",
        "uDockBrightRimChroma",
        "uDockBrightRimAngular",
        "uDockBrightRimCosine",
        "uDockBrightRimCubicShoulder",
        "uDockBrightRimLogit",
        "uDockBrightRimHeadroom",
        "uDockDarkRim",
        "uDockDarkRimChroma",
        "uDockDarkRimAngular",
        "uDockDarkRimCosine",
        "uDockDarkRimCubicShoulder",
        "uDockDarkRimLogit",
        "uDockDarkRimHeadroom",
        "uDockBaseRimCubicShoulder",
    ] {
        // 名字后跟非标识符字符才算命中(uDockTone 不能误伤 uDockToneBright 之外的注释)。
        let hit = LIQUID_GLASS_WGSL.match_indices(name).any(|(i, _)| {
            let after = LIQUID_GLASS_WGSL[i + name.len()..].chars().next();
            !after.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        assert!(!hit, "dormant uniform {name} must not appear in WGSL");
    }
}

#[test]
fn backdrop_sampling_is_uniform_control_flow_safe() {
    // 桌面等价替换:textureSampleLevel(显式 lod 0),禁隐式导数 textureSample。
    assert!(LIQUID_GLASS_WGSL.contains("textureSampleLevel"));
    let implicit = LIQUID_GLASS_WGSL.match_indices("textureSample(").count();
    assert_eq!(
        implicit, 0,
        "implicit-derivative textureSample must not be used"
    );
}

#[test]
fn optical_constants_are_verbatim_in_wgsl() {
    // agsl :179-207 常量逐字(f32 十进制字面量原文进 WGSL)。
    for lit in [
        "0.2126",
        "0.7152",
        "0.0722",
        "6.28318530718",
        "2.39996322973",
        "2.07846096908",
        "0.67",
        "0.298",
        "0.03",
        "10.0",
        "7.0",
        "4.5",
        "8.0",
        "0.57735",
    ] {
        assert!(
            LIQUID_GLASS_WGSL.contains(lit),
            "constant literal {lit} missing"
        );
    }
}
#[test]
fn every_uniform_field_offset_matches_rust_pod_layout() {
    // 全字段偏移锁:WGSL struct 成员 offset 必须与 Rust Pod struct 的
    // offset_of 一致(pad 字段跳过,但其占位由相邻实字段偏移间接锁定)。
    let (module, _) = parse_and_validate();
    let (_, ty) = module
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("GlassUniforms"))
        .unwrap();
    let naga::TypeInner::Struct { ref members, .. } = ty.inner else {
        panic!()
    };
    macro_rules! check {
        ($wgsl:literal, $rust:ident) => {{
            let m = members
                .iter()
                .find(|m| m.name.as_deref() == Some($wgsl))
                .unwrap_or_else(|| panic!("missing member {}", $wgsl));
            assert_eq!(
                m.offset as usize,
                core::mem::offset_of!(GlassUniforms, $rust),
                "offset mismatch for {}",
                $wgsl
            );
        }};
    }
    check!("uSize", u_size);
    check!("uFrame", u_frame);
    check!("uSample", u_sample);
    check!("uClamp", u_clamp);
    check!("uTexels", u_texels);
    check!("uHazeSample", u_haze_sample);
    check!("uHazeClamp", u_haze_clamp);
    check!("uHaze", u_haze);
    check!("uVeil", u_veil);
    check!("uShape", u_shape);
    check!("uFrostRadiusMode", u_frost_radius_mode);
    check!("uCorners", u_corners);
    check!("uCircularCorners", u_circular_corners);
    check!("uCurves", u_curves);
    check!("uOptics", u_optics);
    check!("uRefractionLimit", u_refraction_limit);
    check!("uRefractionProfilePower", u_refraction_profile_power);
    check!("uRefractionShoulder", u_refraction_shoulder);
    check!("uFrostBand", u_frost_band);
    check!("uFrostBandBlend", u_frost_band_blend);
    check!("uLateralRefractionGain", u_lateral_refraction_gain);
    check!("uEdgeFrost", u_edge_frost);
    check!("uContourStroke", u_contour_stroke);
    check!("uTint", u_tint);
    check!("uLight", u_light);
    check!("uGlow", u_glow);
    check!("uGlowSpread", u_glow_spread);
    check!("uEdge", u_edge);
    check!("uDispersionProfile", u_dispersion_profile);
    check!("uRim", u_rim);
    check!("uOutlined", u_outlined);
    check!("uProfile", u_profile);
    check!("uProfile2", u_profile2);
    check!("uProfileCenters", u_profile_centers);
    check!("uExact1", u_exact1);
    check!("uExact2", u_exact2);
    check!("uShineTurns", u_shine_turns);
    check!("uShineLit", u_shine_lit);
    check!("uShineFloorLit", u_shine_floor_lit);
    check!("uShineEnds", u_shine_ends);
    check!("uShineShares", u_shine_shares);
    check!("uPills", u_pills);
    check!("uGoo", u_goo);
    check!("uPillCurves", u_pill_curves);
    check!("uPillCenters", u_pill_centers);
}
