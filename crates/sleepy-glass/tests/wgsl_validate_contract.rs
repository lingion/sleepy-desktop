//! WGSL 静态契约:naga parse + validate 零错误,uniform 布局 16N 对齐。
//! 真源:task-glass-2-brief TDD 1;shader 文本 = agsl 1233 行全译(休眠面除外)。

use naga::valid::{Capabilities, ValidationFlags, Validator};
use sleepy_glass::shader::{uniform_size_bytes, GlassUniforms, LIQUID_GLASS_WGSL};

fn parse_and_validate() -> (naga::Module, naga::valid::ModuleInfo) {
    let module = naga::front::wgsl::parse_str(LIQUID_GLASS_WGSL)
        .unwrap_or_else(|e| panic!("WGSL parse failed:\n{}", e.emit_to_string(LIQUID_GLASS_WGSL)));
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
    assert_eq!(span % 16, 0, "uniform address space requires 16-byte struct span");
    assert_eq!(span as usize, uniform_size_bytes());
    assert_eq!(span as usize, core::mem::size_of::<GlassUniforms>());
    for m in members {
        assert_eq!(m.offset % 4, 0, "member {} misaligned", m.name.clone().unwrap_or_default());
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
    let naga::TypeInner::Struct { ref members, .. } = ty.inner else { panic!() };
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
        assert_eq!(size, naga::ArraySize::Constant(std::num::NonZeroU32::new(*count).unwrap()));
        assert!(matches!(
            module.types[base].inner,
            naga::TypeInner::Vector { size: naga::VectorSize::Quad, scalar: naga::Scalar { kind: naga::ScalarKind::Float, width: 4 } }
        ), "{name} element must be vec4f");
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
            !after.map_or(false, |c| c.is_ascii_alphanumeric() || c == '_')
        });
        assert!(!hit, "dormant uniform {name} must not appear in WGSL");
    }
}

#[test]
fn backdrop_sampling_is_uniform_control_flow_safe() {
    // 桌面等价替换:textureSampleLevel(显式 lod 0),禁隐式导数 textureSample。
    assert!(LIQUID_GLASS_WGSL.contains("textureSampleLevel"));
    let implicit = LIQUID_GLASS_WGSL
        .match_indices("textureSample(")
        .count();
    assert_eq!(implicit, 0, "implicit-derivative textureSample must not be used");
}

#[test]
fn optical_constants_are_verbatim_in_wgsl() {
    // agsl :179-207 常量逐字(f32 十进制字面量原文进 WGSL)。
    for lit in [
        "0.2126", "0.7152", "0.0722",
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
        assert!(LIQUID_GLASS_WGSL.contains(lit), "constant literal {lit} missing");
    }
}