//! glass-3 接线层 WGSL 静态契约:naga parse+validate 零错误(纯 CPU,不触 GPU)。
//! 覆盖 sleepy-app glass_host 的三个 shader(haze 两趟高斯/全屏 vertex/降级合成)。
//! include_str 相对路径跨 crate 只读消费,不改他人文件。

use naga::valid::{Capabilities, ValidationFlags, Validator};

const HAZE_BLUR: &str = include_str!("../../sleepy-app/src/glass_host/haze_blur.wgsl");
const FULLSCREEN: &str = include_str!("../../sleepy-app/src/glass_host/fullscreen.wgsl");
const FALLBACK: &str = include_str!("../../sleepy-app/src/glass_host/fallback.wgsl");
const BLIT: &str = include_str!("../../sleepy-app/src/glass_host/blit.wgsl");

fn validate(src: &str, name: &str) -> naga::Module {
    let module = naga::front::wgsl::parse_str(src)
        .unwrap_or_else(|e| panic!("{name} parse failed:\n{}", e.emit_to_string(src)));
    let mut validator = Validator::new(ValidationFlags::all(), Capabilities::all());
    validator
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name} validate failed: {e:?}"));
    module
}

#[test]
fn haze_blur_validates_with_two_entry_points() {
    let m = validate(HAZE_BLUR, "haze_blur");
    assert!(m
        .entry_points
        .iter()
        .any(|ep| ep.stage == naga::ShaderStage::Vertex && ep.name == "vs_main"));
    assert!(m
        .entry_points
        .iter()
        .any(|ep| ep.stage == naga::ShaderStage::Fragment && ep.name == "fs_main"));
}

#[test]
fn fullscreen_vertex_validates() {
    let m = validate(FULLSCREEN, "fullscreen");
    assert!(m
        .entry_points
        .iter()
        .any(|ep| ep.stage == naga::ShaderStage::Vertex && ep.name == "vs_main"));
}

#[test]
fn fallback_validates_with_fragment_entry() {
    let m = validate(FALLBACK, "fallback");
    assert!(m
        .entry_points
        .iter()
        .any(|ep| ep.stage == naga::ShaderStage::Fragment && ep.name == "fs_main"));
}

#[test]
fn blur_uniform_struct_span_is_288_and_16_aligned() {
    let m = validate(HAZE_BLUR, "haze_blur");
    let (_, ty) = m
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("BlurUniforms"))
        .unwrap();
    let naga::TypeInner::Struct { span, .. } = ty.inner else {
        panic!("BlurUniforms 须是 struct")
    };
    assert_eq!(span, 288);
    assert_eq!(span % 16, 0);
}

#[test]
fn fallback_uniform_struct_span_is_128_and_16_aligned() {
    let m = validate(FALLBACK, "fallback");
    let (_, ty) = m
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("FallbackUniforms"))
        .unwrap();
    let naga::TypeInner::Struct { span, .. } = ty.inner else {
        panic!("FallbackUniforms 须是 struct")
    };
    assert_eq!(span, 128);
    assert_eq!(span % 16, 0);
}

#[test]
fn fallback_gradient_keeps_all_eight_vec4_offsets() {
    let m = validate(FALLBACK, "fallback");
    let (_, ty) = m
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("FallbackUniforms"))
        .unwrap();
    let naga::TypeInner::Struct { members, span } = &ty.inner else {
        panic!("FallbackUniforms must be a struct");
    };
    assert_eq!(*span, 128);
    assert_eq!(members.len(), 8);
    for (member, (name, offset)) in members.iter().zip([
        ("frame", 0),
        ("sample", 16),
        ("clamp_", 32),
        ("size_shape", 48),
        ("tint", 64),
        ("corners", 80),
        ("border", 96),
        ("params", 112),
    ]) {
        assert_eq!(member.name.as_deref(), Some(name));
        assert_eq!(member.offset, offset);
    }
    assert!(m
        .functions
        .iter()
        .any(|(_, f)| f.name.as_deref() == Some("hairline_border")));
}

#[test]
fn glass_vertex_plus_glass_fragment_link_into_pipeline() {
    // 接线层用 fullscreen.vs_main + liquid_glass.fs_main 组 pipeline;
    // 两模块 interface 必须兼容(vertex 只输出 position,fragment 只吃 builtin)。
    let vs = validate(FULLSCREEN, "fullscreen");
    let fs = validate(sleepy_glass::shader::LIQUID_GLASS_WGSL, "liquid_glass");
    let v_ep = vs
        .entry_points
        .iter()
        .find(|ep| ep.name == "vs_main")
        .unwrap();
    let f_ep = fs
        .entry_points
        .iter()
        .find(|ep| ep.name == "fs_main")
        .unwrap();
    assert!(v_ep.stage == naga::ShaderStage::Vertex);
    assert!(f_ep.stage == naga::ShaderStage::Fragment);
    // fragment 无用户输入 varying(全部 builtin/uniform),vertex 无需提供 varyings。
}
#[test]
fn blit_validates_with_fragment_entry() {
    let m = validate(BLIT, "blit");
    assert!(m
        .entry_points
        .iter()
        .any(|ep| ep.stage == naga::ShaderStage::Fragment && ep.name == "fs_main"));
}

#[test]
fn fallback_hairline_is_centered_stroke_semantics() {
    // FINDING 3: 基线 GlassControlModifier.kt:266-272 Stroke(width=0.5f*density)
    // 中心线跨轮廓内外各 0.25dp;旧内侧带(edge<hair && inner>0)已被替换。
    // 锁源码结构(naga 验证之外):SDF 原始距离暴露 + abs(sdf) 中心线判定,
    // 冗余的 inner 覆盖率重算已清。
    assert!(FALLBACK.contains("fn rounded_sdf"), "必须暴露原始 SDF 距离");
    assert!(
        FALLBACK.contains("abs(sdf) - hair_dp * 0.5"),
        "发丝必须 abs(sdf)<hairline/2 中心线语义"
    );
    assert!(
        !FALLBACK.contains("rounded_coverage"),
        "旧内侧带覆盖率函数须移除"
    );
    assert!(!FALLBACK.contains("let inner"), "inner 冗余重算须清除");
}

#[test]
fn fallback_hairline_over_is_premultiplied() {
    // N1(修复轮 2):发丝合成在预乘域做 SRC_OVER,填充 rgb 必须乘其
    // fill_alpha 再被发丝覆盖;外半带零 alpha 填充色不得污染外环颜色。
    // 与 wire::fallback_hairline_over 同式,此处锁 shader 源码结构。
    assert!(
        FALLBACK.contains("fill_rgb * fill_alpha * (1.0 - ha)"),
        "发丝合成必须把填充 rgb 先乘其 alpha(预乘 SRC_OVER)"
    );
    assert!(
        FALLBACK.contains("let out_alpha = ha + fill_alpha * (1.0 - ha)"),
        "alpha 通道同式"
    );
    assert!(
        FALLBACK.contains("return vec4f(out_rgb, out_alpha)"),
        "输出已是预乘域,不得再乘一次 alpha"
    );
    assert!(!FALLBACK.contains("rgb * alpha"), "旧非预乘合成式必须移除");
}
