//! glass-2:liquid_glass.agsl(1233 行)全译 WGSL + uniform 布局 + CPU 参考数学。
//!
//! uniform 布局契约:[`GlassUniforms`] 是 repr(C) + bytemuck Pod,字段序与 WGSL
//! `struct GlassUniforms` 逐字段一致(含显式 pad 字段),字节偏移与 uniform 地址
//! 空间规则(vec3 占 16 字节槽、数组 vec4f 步进 16)对齐。休眠 Dock 响应面
//! (agsl :91-116)不译,布局连续重排;每字段注释标 agsl 原行号。
//! tests/wgsl_validate_contract.rs 用 naga 校验 WGSL struct span 与本结构
//! size_of 相等且 16 对齐。

use bytemuck::{Pod, Zeroable};

/// 全译 WGSL 源码(编译期内嵌)。
pub mod reference;

pub const LIQUID_GLASS_WGSL: &str = include_str!("liquid_glass.wgsl");

/// uniform 块 GPU 侧布局(2784 字节,16 对齐)。字段序 = WGSL 声明序;
/// 数组平铺为 `[f32; 4N]`(GPU 侧 vec4f 步进,字节布局相同)(uPillCenters 的 float2[6] 12 float 恢复 FLClash
/// float4[3] 打包,值序不变,见 wgsl 头注)。上传用 bytemuck::bytes_of。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GlassUniforms {
    pub u_size: [f32; 2],                    // agsl:37 纹理 px 尺寸
    pub _pad0: [f32; 2],
    pub u_frame: [f32; 4],                   // agsl:40 fragCoord→pane dp 原点+缩放
    pub u_sample: [f32; 4],                  // agsl:42 clear 槽位映射
    pub u_clamp: [f32; 4],                   // agsl:45 clear 槽位像素中心钳位
    pub u_texels: [f32; 2],                  // agsl:48 dp/设备px + 已含 frost sigma
    pub _pad1: [f32; 2],
    pub u_haze_sample: [f32; 4],             // agsl:52
    pub u_haze_clamp: [f32; 4],              // agsl:53
    pub u_haze: f32,                         // agsl:54
    pub _pad2: f32,
    pub _pad3: [f32; 2],
    pub u_veil: [f32; 4],                    // agsl:58
    pub u_shape: [f32; 4],                   // agsl:60 宽/高/bevel/frost(dp)
    pub u_frost_radius_mode: f32,            // agsl:62
    pub _pad4: f32,
    pub _pad5: [f32; 2],
    pub u_corners: [f32; 4],                 // agsl:64 TL/TR/BR/BL(dp)
    pub u_circular_corners: f32,             // agsl:66
    pub _pad6: f32,
    pub _pad7: [f32; 2],
    pub u_curves: [f32; 48],            // agsl:71
    pub u_optics: [f32; 3],                  // agsl:74 折射/饱和/亮度
    pub _pad_optics: f32,
    pub u_refraction_limit: f32,             // agsl:76
    pub u_refraction_profile_power: f32,     // agsl:78
    pub _pad8: [f32; 2],
    pub u_refraction_shoulder: [f32; 2],     // agsl:80
    pub _pad_rs: [f32; 2],
    pub u_frost_band: [f32; 4],              // agsl:81
    pub u_frost_band_blend: f32,             // agsl:82
    pub u_lateral_refraction_gain: f32,      // agsl:84
    pub _pad_ef: [f32; 2],
    pub u_edge_frost: [f32; 2],              // agsl:86
    pub _pad_cs: [f32; 2],
    pub u_contour_stroke: [f32; 4],          // agsl:88
    // agsl:91-116 Dock 响应面休眠,自此连续重排。
    pub u_tint: [f32; 4],                    // agsl:118
    pub u_light: [f32; 3],                   // agsl:121
    pub _pad9: f32,
    pub u_glow: [f32; 4],                    // agsl:124 w=clash 可读性
    pub u_glow_spread: [f32; 2],             // agsl:126
    pub _pad10: [f32; 2],
    pub u_edge: [f32; 3],                    // agsl:130
    pub _pad11: f32,
    pub u_dispersion_profile: [f32; 2],      // agsl:131
    pub _pad12: [f32; 2],
    pub u_rim: [f32; 4],                     // agsl:135 w=hairlineSide
    pub u_outlined: f32,                     // agsl:138
    pub _pad13: f32,
    pub _pad14: [f32; 2],
    pub u_profile: [f32; 64],           // agsl:141
    pub u_profile2: [f32; 64],          // agsl:145
    pub u_profile_centers: [f32; 4],         // agsl:146
    pub u_exact1: [f32; 144],            // agsl:151
    pub u_exact2: [f32; 144],            // agsl:152
    pub u_shine_turns: [f32; 8],        // agsl:156
    pub u_shine_lit: [f32; 8],          // agsl:157
    pub u_shine_floor_lit: [f32; 8],    // agsl:160
    pub u_shine_ends: [f32; 12],         // agsl:161
    pub u_shine_shares: [f32; 12],       // agsl:162
    pub u_pills: [f32; 24],              // agsl:165
    pub u_goo: [f32; 8],                // agsl:169
    pub u_pill_curves: [f32; 24],        // agsl:172
    pub u_pill_centers: [f32; 12],       // agsl:176 float2[6]→float4[3]
}

/// uniform 块总字节数(编译期)。
pub const fn uniform_size_bytes() -> usize {
    core::mem::size_of::<GlassUniforms>()
}

// 编译期断言:总量 2784、16 对齐;关键数组偏移与 WGSL 布局规则一致。
const _: () = assert!(uniform_size_bytes() == 2784);
const _: () = assert!(uniform_size_bytes() % 16 == 0);
const _: () = assert!(core::mem::offset_of!(GlassUniforms, u_curves) == 208);
const _: () = assert!(core::mem::offset_of!(GlassUniforms, u_optics) == 400);
const _: () = assert!(core::mem::offset_of!(GlassUniforms, u_tint) == 512);
const _: () = assert!(core::mem::offset_of!(GlassUniforms, u_profile) == 640);
const _: () = assert!(core::mem::offset_of!(GlassUniforms, u_exact1) == 1168);
const _: () = assert!(core::mem::offset_of!(GlassUniforms, u_pill_centers) == 2736);