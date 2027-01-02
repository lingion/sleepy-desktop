//! GlassUniforms 头部字段装配。
//! 真源: LiquidGlassShader.kt build()(blob :281-330 区段)的
//! uSize/uFrame/uSample/uClamp/uTexels/uFrostRadiusMode/uHazeSample/uHazeClamp/uHaze/
//! uVeil/uShape/uCorners/uCircularCorners/uOptics 段。
//! 几何轮廓段(uCurves/uProfile/uExact/uShine 等)属形状批消费面,
//! 本装配只填坐标契约字段,其余保持调用方给定值。

use crate::material::LiquidGlassStyle;
use crate::shader::GlassUniforms;

/// LiquidGlassShader.kt:195-198 NO_HAZE_SAMPLE/NO_HAZE_CLAMP
/// (Dart _noHaze=[0,0,1,1,0,0,0,0] 拆 uHazeSample+uHazeClamp 两段)。
pub const NO_HAZE_SAMPLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
pub const NO_HAZE_CLAMP: [f32; 4] = [0.0, 0.0, 0.0, 0.0];

/// 坐标契约段输入(Effect.kt:146-167 装配参数中本批负责的子集)。
#[derive(Debug, Clone, Copy)]
pub struct HeadInput {
    /// pane 尺寸(dp)。
    pub size_dp: [f32; 2],
    /// pane 左上在纹理中的 px(paneOrigin)。
    pub origin_px: [f32; 2],
    pub density: f32,
    pub stretch: f32,
    /// 纹理(backdrop atlas)px 尺寸。
    pub atlas_size_px: [f32; 2],
    /// uSample+uClamp 8 float(atlas::sampling 产物)。
    pub sampling: [f32; 8],
    /// haze 槽位 8 float;None = 无 haze。
    pub haze_sampling: Option<[f32; 8]>,
    /// 纹理已含 frost sigma(纹理 px)。
    pub held_frost_texel_px: f32,
    /// inputBlurPx 非 null 时为 true(frostRadiusSampling)。
    pub frost_radius_sampling: bool,
    /// 直 alpha veil。
    pub veil: [f32; 4],
    /// pane 四角圆角 TL/TR/BR/BL(dp)。
    pub corners_dp: [f32; 4],
    /// 精确圆弧角开关。
    pub circular_corners: bool,
}

/// 把坐标契约字段写进 GlassUniforms(其余字段不动)。
/// 运算序逐字对位 LiquidGlassShader.build 的 put 调用。
pub fn fill_head(u: &mut GlassUniforms, input: &HeadInput, style: &LiquidGlassStyle) {
    // put("uSize", atlas.width, atlas.height)。
    u.u_size = input.atlas_size_px;
    // put("uFrame", −origin.x/density, −origin.y/density, 1/density, 1/density)
    // (0 原点产出 −0.0,基线怪癖保留)。
    u.u_frame = super::frame::frame_uniform(input.origin_px, input.density);
    u.u_sample = [
        input.sampling[0],
        input.sampling[1],
        input.sampling[2],
        input.sampling[3],
    ];
    u.u_clamp = [
        input.sampling[4],
        input.sampling[5],
        input.sampling[6],
        input.sampling[7],
    ];
    // put("uTexels", 1/(density×stretch), heldFrostTexelPx)。
    u.u_texels = [
        1.0 / (input.density * input.stretch),
        input.held_frost_texel_px,
    ];
    u.u_frost_radius_mode = if input.frost_radius_sampling {
        1.0
    } else {
        0.0
    };
    if let Some(haze) = input.haze_sampling {
        u.u_haze_sample = [haze[0], haze[1], haze[2], haze[3]];
        u.u_haze_clamp = [haze[4], haze[5], haze[6], haze[7]];
        u.u_haze = style.haze as f32;
    } else {
        u.u_haze_sample = NO_HAZE_SAMPLE;
        u.u_haze_clamp = NO_HAZE_CLAMP;
        u.u_haze = 0.0;
    }
    u.u_veil = input.veil;
    // put("uShape", w, h, bevel, blur)(dp)。
    u.u_shape = [
        input.size_dp[0],
        input.size_dp[1],
        style.bevel as f32,
        style.blur as f32,
    ];
    u.u_corners = input.corners_dp;
    u.u_circular_corners = if input.circular_corners { 1.0 } else { 0.0 };
    // put("uOptics", refraction, saturation, brightness)。
    u.u_optics = [
        style.refraction as f32,
        style.saturation as f32,
        style.brightness as f32,
    ];
}
// ---------------------------------------------------------------------
// glass-pane 批: 轮廓段装配(LiquidGlassShader.kt build :322-529)
// ---------------------------------------------------------------------

use crate::contour::{
    liquid_glass_contour_profile, liquid_glass_corner_curves, liquid_glass_goo_uniforms,
    liquid_glass_profile, liquid_glass_shine_uniforms, Goo, LiquidGlassCachedOutlineProfile,
    LiquidGlassContourProfile, LiquidGlassCornerRadii, LiquidGlassExactContour, OutlinePath,
    LIQUID_GLASS_EXACT_FLOATS,
};
use crate::material::{LiquidGlassGlow, LiquidGlassRim};
use crate::shape::{Size2, Vec};

/// Dart `_flatProfile`(Shader.kt:199, 全零 64)。
const FLAT_PROFILE: [f32; 64] = [0.0; 64];

/// 轮廓段输入, 字段与基线 build 参数一一对位(:254-274 中本段消费的子集)。
/// 坐标契约段参数(originPx/atlas/sampling 等)归 HeadInput。
pub struct ContourInput<'a> {
    /// pane 尺寸(dp)。
    pub size_dp: [f32; 2],
    /// pane 四角圆角(dp)。
    pub corners: LiquidGlassCornerRadii,
    /// 按压光(pane 本地 dp)。
    pub glow: LiquidGlassGlow,
    /// 节点 density(设备 px 每 dp), exact pack 用。
    pub density: f32,
    /// pane 轮廓路径(dp); None = 圆角矩形。
    pub outline: Option<&'a OutlinePath>,
    /// 双凸轮廓(dp), 各自径向中心。
    pub dual_contours: Option<(&'a OutlinePath, &'a OutlinePath)>,
    /// goo 药丸布局; None = 无 goo。
    pub goo: Option<&'a Goo>,
    /// 外圈; shine 与方向亮度下限进着色器。
    pub rim: Option<&'a LiquidGlassRim>,
    /// 形状产出的精确轮廓描述符(未 pack)。
    pub exact_contours: Option<&'a [LiquidGlassExactContour]>,
    /// 保留剖面, 仅对匹配的单 exact 轮廓生效。
    pub cached_outline_profile: Option<&'a LiquidGlassCachedOutlineProfile>,
    /// 剖面度量的三次展平容差(dp, 桌面 PathMeasure 对位参数)。
    pub tolerance: f32,
}

/// 把轮廓段与外观段写进 GlassUniforms(head 字段不动)。
/// 运算序逐字对位 LiquidGlassShader.build :322-529;
/// 休眠 Dock 响应面字段(:359-419)不在 GlassUniforms 布局内, 不装配。
pub fn fill_contour(u: &mut GlassUniforms, input: &ContourInput<'_>, style: &LiquidGlassStyle) {
    let size = Size2::new(input.size_dp[0], input.size_dp[1]);
    let corners = input.corners;
    // put("uCurves", *liquidGlassCornerCurves(size, corners))(:322)。
    u.u_curves = liquid_glass_corner_curves(size, corners);
    // uCircularCorners(:323)归 fill_head, 此处不重写。

    // put("uOptics")(:324-327)归 fill_head。
    u.u_refraction_limit = style.refraction_limit as f32;
    // 正有限指数保住平端为零, 含下溢请求; 非有限保留旧形状(:329-337)。
    let profile_power = style.refraction_profile_power;
    u.u_refraction_profile_power = if profile_power.is_finite() {
        profile_power.clamp(1e-3, f32::MAX as f64) as f32
    } else {
        1.0
    };
    let shoulder = style.refraction_shoulder;
    let valid_shoulder = shoulder
        .map(|s| s.width_dp.is_finite() && s.width_dp >= 1e-3 && s.blend.is_finite())
        .unwrap_or(false);
    u.u_refraction_shoulder = if valid_shoulder {
        let s = shoulder.unwrap();
        [s.width_dp.min(32.0) as f32, s.blend.clamp(0.0, 1.0) as f32]
    } else {
        [0.0, 0.0]
    };
    let frost_band = style.frost_band;
    let valid_frost_band = frost_band
        .map(|b| {
            [b.start_dp, b.end_dp, b.feather_dp, b.blur_dp, b.blend]
                .iter()
                .all(|v| v.is_finite())
                && b.start_dp >= 0.0
                && b.end_dp <= 32.0
                && b.feather_dp >= 1e-3
                && b.blur_dp >= 0.0
                && b.end_dp - b.start_dp >= 2.0 * b.feather_dp
        })
        .unwrap_or(false);
    if valid_frost_band {
        let b = frost_band.unwrap();
        u.u_frost_band = [
            b.start_dp as f32,
            b.end_dp as f32,
            b.feather_dp as f32,
            b.blur_dp.min(32.0) as f32,
        ];
        u.u_frost_band_blend = b.blend.clamp(0.0, 1.0) as f32;
    } else {
        u.u_frost_band = [0.0; 4];
        u.u_frost_band_blend = 0.0;
    }
    let lateral_gain = style.lateral_refraction_gain;
    u.u_lateral_refraction_gain = if lateral_gain.is_finite() {
        lateral_gain.clamp(0.0, 0.5) as f32
    } else {
        0.0
    };
    u.u_edge_frost = [
        if style.edge_frost_width.is_finite() {
            style.edge_frost_width.clamp(0.0, 8.0) as f32
        } else {
            0.0
        },
        if style.edge_frost_blur.is_finite() {
            style.edge_frost_blur.clamp(0.0, 32.0) as f32
        } else {
            0.0
        },
    ];
    u.u_tint = [style.tint.r, style.tint.g, style.tint.b, style.tint.a];
    u.u_light = [
        style.rim as f32,
        style.rim_width as f32,
        style.end_shade as f32,
    ];
    // uGlow 第 4 位 = style.contrast(clash 可读性), 不是 glow 数据(:420-424)。
    u.u_glow = [
        input.glow.center.0,
        input.glow.center.1,
        input.glow.strength as f32,
        style.contrast as f32,
    ];
    u.u_glow_spread = [input.glow.reach as f32, input.glow.wash as f32];
    u.u_edge = [
        style.hairline as f32,
        style.dispersion as f32,
        style.rim_blur as f32,
    ];
    let dispersion_width = style.dispersion_profile.map(|p| p.width_dp).unwrap_or(0.0);
    let bound_dispersion_width = if dispersion_width.is_finite() {
        dispersion_width.clamp(0.0, 32.0) as f32
    } else {
        0.0
    };
    // 校验真正送 GPU 的 Float, 含下溢; 禁用的 support 必须连 blend 一起禁(:432-440)。
    let valid_dispersion_width = bound_dispersion_width >= 1e-3f32;
    let dispersion_blend = style.dispersion_profile.map(|p| p.blend).unwrap_or(0.0);
    u.u_dispersion_profile = [
        if valid_dispersion_width {
            bound_dispersion_width
        } else {
            0.0
        },
        if valid_dispersion_width && dispersion_blend.is_finite() {
            dispersion_blend.clamp(0.0, 1.0) as f32
        } else {
            0.0
        },
    ];
    // uRim 第 4 位 = hairlineSide(?? hairline)(:441-446)。
    u.u_rim = [
        style.rim_tail as f32,
        style.rim_focus as f32,
        style.rim_added as f32,
        style.hairline_side_or_hairline() as f32,
    ];

    // exact 接受门槛(:447-453): 全部 pack 成功 && goo null &&
    // (单轮廓需 outline 在且 dual null; 双轮廓需 dual 在)。
    let exact: Option<std::vec::Vec<[f32; LIQUID_GLASS_EXACT_FLOATS]>> =
        input.exact_contours.and_then(|contours| {
            let packed: std::vec::Vec<_> = contours
                .iter()
                .filter_map(|c| c.pack(input.density))
                .collect();
            if packed.len() == contours.len()
                && input.goo.is_none()
                && ((packed.len() == 1 && input.dual_contours.is_none() && input.outline.is_some())
                    || (packed.len() == 2 && input.dual_contours.is_some()))
            {
                Some(packed)
            } else {
                None
            }
        });

    // 剖面保留为异常求解回退; exact 模式与其判别位分离, 回退永不被报成 exact(:454-462)。
    let first_contour: Option<LiquidGlassContourProfile> = input
        .dual_contours
        .map(|(first, _)| first)
        .or(input
            .outline
            .filter(|_| exact.as_ref().map(|e| e.len()) == Some(1)))
        .map(|path| {
            input
                .cached_outline_profile
                .filter(|_| {
                    input.dual_contours.is_none() && exact.as_ref().map(|e| e.len()) == Some(1)
                })
                .and_then(|cached| {
                    let single = input.exact_contours.and_then(|c| {
                        if c.len() == 1 {
                            Some(&c[0])
                        } else {
                            None
                        }
                    });
                    cached.matching_profile(path, single).cloned()
                })
                .unwrap_or_else(|| liquid_glass_contour_profile(path, input.tolerance))
        });
    let second_contour: Option<LiquidGlassContourProfile> = input
        .dual_contours
        .map(|(_, second)| liquid_glass_contour_profile(second, input.tolerance));

    // 4/5 = 一/两条实际 CPU 三次轮廓; 0/1/2/3 保留原义(:463-473)。
    u.u_outlined = match exact.as_ref().map(|e| e.len()) {
        Some(2) => 5.0,
        Some(1) => 4.0,
        _ if input.dual_contours.is_some() => 3.0,
        _ if input.outline.is_none() => 0.0,
        _ if input.goo.is_none() => 1.0,
        _ => 2.0,
    };
    u.u_profile = match (&first_contour, input.outline) {
        (Some(first), _) => first.radii,
        (None, None) => FLAT_PROFILE,
        (None, Some(outline)) => liquid_glass_profile(
            &outline.polylines(input.tolerance),
            Vec::new(size.width / 2.0, size.height / 2.0),
        ),
    };
    u.u_profile2 = second_contour
        .as_ref()
        .map(|c| c.radii)
        .unwrap_or(FLAT_PROFILE);
    u.u_profile_centers = [
        first_contour.as_ref().map(|c| c.center.x).unwrap_or(0.0),
        first_contour.as_ref().map(|c| c.center.y).unwrap_or(0.0),
        second_contour.as_ref().map(|c| c.center.x).unwrap_or(0.0),
        second_contour.as_ref().map(|c| c.center.y).unwrap_or(0.0),
    ];
    u.u_exact1 = exact
        .as_ref()
        .and_then(|e| e.first().copied())
        .unwrap_or([0.0; LIQUID_GLASS_EXACT_FLOATS]);
    u.u_exact2 = exact
        .as_ref()
        .and_then(|e| e.get(1).copied())
        .unwrap_or([0.0; LIQUID_GLASS_EXACT_FLOATS]);

    // uContourStroke(:488-492)。
    if input.rim.map(|r| r.analytic_stroke) == Some(true) {
        let rim = input.rim.unwrap();
        let opacity = |value: f64| {
            if value.is_finite() {
                value.clamp(0.0, 1.0) as f32
            } else {
                0.0
            }
        };
        u.u_contour_stroke = [
            opacity(rim.side),
            opacity(rim.corner),
            opacity(rim.flat),
            (corners.top_left / size.width).clamp(0.0, 0.4),
        ];
    } else {
        u.u_contour_stroke = [0.0; 4];
    }

    // uShine 五段(:493-517)。
    if let Some(rim) = input.rim {
        let mut shine = liquid_glass_shine_uniforms(size, rim.shine as f32, corners.top_left);
        let mut floor_light = [0.0f32; 8];
        // 中性系统 sheet 沿长边保留边缘高光; 经验下限复用既有角度插值、
        // 深度环带与逐像素覆盖, 其余材质保留精确表(:502-511)。
        if rim.minimum_shine > 0.0 {
            for index in 8..16 {
                let previous = shine[index];
                shine[index] = crate::contour::kotlin_max_f32(previous, rim.minimum_shine as f32);
                if rim.screen_minimum_shine {
                    floor_light[index - 8] = shine[index] - previous;
                }
            }
        }
        u.u_shine_turns.copy_from_slice(&shine[0..8]);
        u.u_shine_lit.copy_from_slice(&shine[8..16]);
        u.u_shine_floor_lit = floor_light;
        u.u_shine_ends.copy_from_slice(&shine[16..28]);
        u.u_shine_shares.copy_from_slice(&shine[28..40]);
    } else {
        u.u_shine_turns = [0.0; 8];
        u.u_shine_lit = [0.0; 8];
        u.u_shine_floor_lit = [0.0; 8];
        u.u_shine_ends = [0.0; 12];
        u.u_shine_shares = [0.0; 12];
    }

    // goo 四段(:518-529)。
    if let Some(goo) = input.goo {
        let packed = liquid_glass_goo_uniforms(&goo.pills, &goo.blends, goo.first_radius);
        u.u_pills.copy_from_slice(&packed[0..24]);
        u.u_goo.copy_from_slice(&packed[24..32]);
        u.u_pill_curves.copy_from_slice(&packed[32..56]);
        u.u_pill_centers.copy_from_slice(&packed[56..68]);
    } else {
        u.u_pills = [0.0; 24];
        u.u_goo = [0.0; 8];
        u.u_pill_curves = [0.0; 24];
        u.u_pill_centers = [0.0; 12];
    }
}
