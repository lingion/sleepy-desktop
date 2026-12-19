// FLClash 衍生玻璃材质工厂(A 级直译,GPL-3.0)。
// 真源: Sleepy Android v1.1.0(基线 b356e2349)
//   libraries/liquid-glass/runtime/.../LiquidGlassStyle.kt
// 许可: FLClash = GPL-3.0; 本仓库同许可(参照树 agsl 头注 1-4 行的写法)。

//! 液态玻璃外观参数与材质工厂常量表,逐字段对 LiquidGlassStyle.kt。
//! 长度单位 dp;着色器会把 bevel/refraction 收缩到放得下它们的面板尺寸。
//!
//! 休眠分支按 brief 不移植:DockToneResponse / DockBrightRimResponse /
//! DockDarkLowToneResponse / DockToneThresholds(Style.kt:12-118)与
//! dockToneResponse / dockBaseRimCubicShoulderBlend 字段(:187-190),
//! 生产全仓无构造点(glass-render.md §2)。

use serde::{Deserialize, Serialize};

/// sRGB 颜色,分量 0..1,对位 Compose `Color`(alpha 为 f32,与源一致)。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    pub const BLACK: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };

    /// Compose `Color(0xAARRGGBB)`。
    pub const fn from_argb(argb: u32) -> Self {
        Self {
            a: ((argb >> 24) & 0xFF) as f32 / 255.0,
            r: ((argb >> 16) & 0xFF) as f32 / 255.0,
            g: ((argb >> 8) & 0xFF) as f32 / 255.0,
            b: (argb & 0xFF) as f32 / 255.0,
        }
    }

    /// Compose `Color.copy(alpha = ...)`。
    pub const fn with_alpha(self, alpha: f32) -> Self {
        Self { a: alpha, ..self }
    }
}

/// 工厂消费的主题色子集。LiquidGlassStyle.kt 的工厂只读
/// surfaceContainerHighest(regular/pill 深色 tint),其余工厂不借主题色。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorScheme {
    pub surface_container_highest: Color,
}

/// 可选的边缘限定通道分离(:121)。blend 控制从继承剖面的连续过渡。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DispersionProfile {
    pub width_dp: f64,
    pub blend: f64,
}

impl DispersionProfile {
    pub const fn new(width_dp: f64) -> Self {
        Self {
            width_dp,
            blend: 1.0,
        }
    }
}

/// 有限二次内采样肩(:124);None 保持继承的圆截面。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RefractionShoulder {
    pub width_dp: f64,
    pub blend: f64,
}

impl RefractionShoulder {
    pub const fn new(width_dp: f64) -> Self {
        Self {
            width_dp,
            blend: 1.0,
        }
    }
}

/// 继承霜化的局部替换,在其 inset 区间两端羽化(:127-133)。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FrostBand {
    pub start_dp: f64,
    pub end_dp: f64,
    pub feather_dp: f64,
    pub blur_dp: f64,
    pub blend: f64,
}

impl FrostBand {
    pub const fn new(start_dp: f64, end_dp: f64, feather_dp: f64, blur_dp: f64) -> Self {
        Self {
            start_dp,
            end_dp,
            feather_dp,
            blur_dp,
            blend: 1.0,
        }
    }
}

/// 液态玻璃外观参数,逐字段对位 LiquidGlassStyle.kt:143-191
/// (去掉休眠的 dockToneResponse/dockBaseRimCubicShoulderBlend)。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LiquidGlassStyle {
    pub tint: Color,
    /// tint 在比背景明显更暗(或相反,负值)的内容之上加厚多少(:145-146)。
    pub contrast: f64,
    pub blur: f64, // :147 默认 2.5
    /// 经 haze_blur 而非 blur 看到背景的比例(:148-149)。
    pub haze: f64,
    pub haze_blur: f64, // :150
    /// 负值表示凸起的镜片,其边缘向外折射(:151-152)。
    pub refraction: f64, // :152 默认 60
    pub bevel: f64,     // :153 默认 20
    pub saturation: f64, // :154 默认 1.5
    pub brightness: f64, // :155
    pub rim: f64,       // :156
    pub rim_width: f64, // :157
    pub rim_tail: f64,  // :158
    /// 0 让 rim 在两端变暗(如 iOS 标签栏),1 如其控件(:159-160)。
    pub rim_focus: f64,
    /// rim 中作为光而非向白色混合的比例(:161-162)。
    pub rim_added: f64,
    pub end_shade: f64,                                // :163
    pub dispersion: f64,                               // :164
    pub dispersion_profile: Option<DispersionProfile>, // :166
    pub rim_blur: f64,                                 // :167
    pub hairline: f64,                                 // :168
    pub hairline_side: Option<f64>,                    // :169
    /// 正折射位移相对面板短边一半的上限倍数;不影响负折射镜片(:170-171)。
    pub refraction_limit: f64,
    /// 正折射截面的可校准形状指数;1 保留原圆弧截面(:172-176)。
    pub refraction_profile_power: f64,
    pub refraction_shoulder: Option<RefractionShoulder>, // :178
    pub frost_band: Option<FrostBand>,                   // :180
    /// 工程面板源场增益,非已识别物理厚度;0 保持仅法线折射(:181-182)。
    pub lateral_refraction_gain: f64,
    pub edge_frost_width: f64, // :184
    pub edge_frost_blur: f64,  // :186
}

impl LiquidGlassStyle {
    /// Kotlin 主构造器默认值(:143-191)。
    pub const fn new(tint: Color) -> Self {
        Self {
            tint,
            contrast: 0.0,
            blur: 2.5,
            haze: 0.0,
            haze_blur: 0.0,
            refraction: 60.0,
            bevel: 20.0,
            saturation: 1.5,
            brightness: 1.0,
            rim: 0.6,
            rim_width: 1.3,
            rim_tail: 0.0,
            rim_focus: 0.0,
            rim_added: 0.0,
            end_shade: 0.0,
            dispersion: 0.0,
            dispersion_profile: None,
            rim_blur: 0.0,
            hairline: 0.0,
            hairline_side: None,
            refraction_limit: 1.0,
            refraction_profile_power: 1.0,
            refraction_shoulder: None,
            frost_band: None,
            lateral_refraction_gain: 0.0,
            edge_frost_width: 0.0,
            edge_frost_blur: 0.0,
        }
    }

    /// Dart `_hairlineSide`:未单独指定时退回 hairline(:193)。
    pub fn hairline_side_or_hairline(&self) -> f64 {
        self.hairline_side.unwrap_or(self.hairline)
    }

    /// 从无到有地渐入,如玻璃靠弯曲而非淡入显形(:196-230)。
    /// 强度随 t 缩放,深度剖面(bevel/rimWidth/rimTail/rimFocus/rimAdded/
    /// refractionLimit/profilePower/shoulder/edgeFrostWidth/hazeBlur)保持。
    pub fn scale(&self, t: f64) -> Self {
        let amount = t.clamp(0.0, 1.0);
        Self {
            tint: self.tint.with_alpha((self.tint.a as f64 * amount) as f32),
            contrast: self.contrast * amount,
            blur: self.blur * amount,
            haze: self.haze * amount,
            haze_blur: self.haze_blur,
            refraction: self.refraction * amount,
            refraction_limit: self.refraction_limit,
            refraction_profile_power: self.refraction_profile_power,
            refraction_shoulder: self.refraction_shoulder,
            frost_band: self.frost_band.map(|b| FrostBand {
                blur_dp: b.blur_dp * amount,
                ..b
            }),
            lateral_refraction_gain: self.lateral_refraction_gain,
            edge_frost_width: self.edge_frost_width,
            edge_frost_blur: self.edge_frost_blur * amount,
            bevel: self.bevel,
            saturation: 1.0 + (self.saturation - 1.0) * amount,
            brightness: 1.0 + (self.brightness - 1.0) * amount,
            rim: self.rim * amount,
            rim_width: self.rim_width,
            rim_tail: self.rim_tail,
            rim_focus: self.rim_focus,
            rim_added: self.rim_added,
            end_shade: self.end_shade * amount,
            dispersion: self.dispersion * amount,
            dispersion_profile: self.dispersion_profile,
            rim_blur: self.rim_blur * amount,
            hairline: self.hairline * amount,
            hairline_side: self.hairline_side.map(|s| s * amount),
        }
    }

    /// FLClash regular(:400-426)。
    pub fn regular(color_scheme: &ColorScheme, dark: bool) -> Self {
        if dark {
            Self {
                tint: color_scheme.surface_container_highest.with_alpha(0.62), // :403
                contrast: -0.4,                                                // :404
                saturation: 2.84,                                              // :405
                rim: 0.28,                                                     // :406
                rim_width: 1.2,                                                // :407
                rim_tail: 0.17,                                                // :408
                rim_focus: 1.0,                                                // :409
                rim_added: 0.38,                                               // :410
                hairline_side: Some(0.75),                                     // :411
                ..Self::new(Color::TRANSPARENT)
            }
        } else {
            Self {
                tint: Color::from_argb(0x8AFDFDFD), // :415
                contrast: 0.4,                      // :416
                saturation: 2.08,                   // :417
                rim: 0.28,                          // :418
                rim_width: 1.2,                     // :419
                rim_tail: 0.17,                     // :420
                rim_focus: 1.0,                     // :421
                rim_added: 0.38,                    // :422
                hairline: 0.25,                     // :423
                hairline_side: Some(0.75),          // :424
                ..Self::new(Color::TRANSPARENT)
            }
        }
    }

    /// FLClash pill,Dock 背板(:433-456)。1.5x 正折射上限是临时校准候选。
    pub fn pill(color_scheme: &ColorScheme, dark: bool) -> Self {
        if dark {
            Self {
                tint: color_scheme.surface_container_highest.with_alpha(0.48), // :436
                contrast: -0.4,                                                // :437
                blur: 0.0,                                                     // :438
                haze: 0.72,                                                    // :439
                haze_blur: 15.6,                                               // :440
                refraction_limit: 1.5,                                         // :441
                saturation: 1.925,                                             // :442
                rim: 0.35,                                                     // :443
                ..Self::new(Color::TRANSPARENT)
            }
        } else {
            Self {
                tint: Color::from_argb(0x93F4F4F4), // :447
                contrast: 0.4,                      // :448
                blur: 0.0,                          // :449
                haze: 0.72,                         // :450
                haze_blur: 15.6,                    // :451
                refraction_limit: 1.5,              // :452
                saturation: 2.1,                    // :453
                hairline: 0.35,                     // :454
                ..Self::new(Color::TRANSPARENT)
            }
        }
    }

    /// 中性呈现材质,对 iOS 26.5 背景捕获拟合(:464-481)。
    pub fn menu(_color_scheme: &ColorScheme, dark: bool) -> Self {
        if dark {
            Self {
                tint: Color::from_argb(0xFF313131).with_alpha(0.747), // :467
                blur: 12.0,                                           // :468
                saturation: 2.16,                                     // :469
                brightness: 0.82,                                     // :470
                rim: 0.0,                                             // :471
                ..Self::new(Color::TRANSPARENT)
            }
        } else {
            Self {
                tint: Color::from_argb(0xFFF2F2F2).with_alpha(0.743), // :475
                blur: 12.0,                                           // :476
                saturation: 1.67,                                     // :477
                brightness: 1.07,                                     // :478
                rim: 0.0,                                             // :479
                ..Self::new(Color::TRANSPARENT)
            }
        }
    }

    /// Alert 保留的背景光远少于上下文菜单(:484-493)。
    pub fn alert(_color_scheme: &ColorScheme, dark: bool) -> Self {
        if dark {
            Self {
                tint: Color::from_argb(0xFF313131).with_alpha(0.556), // :486
                blur: 16.0,                                           // :487
                brightness: 0.281,                                    // :487
                saturation: 1.67,                                     // :487
                rim: 0.0,                                             // :487
                lateral_refraction_gain: 0.45,                        // :488
                ..Self::new(Color::TRANSPARENT)
            }
        } else {
            Self {
                tint: Color::from_argb(0xFFF2F2F2).with_alpha(0.743), // :490
                blur: 16.0,                                           // :491
                brightness: 0.915,                                    // :491
                saturation: 1.69,                                     // :491
                rim: 0.0,                                             // :491
                lateral_refraction_gain: 0.45,                        // :492
                ..Self::new(Color::TRANSPARENT)
            }
        }
    }

    /// 系统 sheet:中性背板,深色保留更少背景光(:500-511)。
    pub fn sheet(dark: bool) -> Self {
        if dark {
            Self {
                tint: Color::from_argb(0xFF313131).with_alpha(0.59), // :502
                contrast: -0.09,                                     // :503
                blur: 12.0,                                          // :503
                brightness: 0.315,                                   // :503
                saturation: 2.50,                                    // :504
                rim: 0.0,                                            // :504
                lateral_refraction_gain: 0.45,                       // :505
                ..Self::new(Color::TRANSPARENT)
            }
        } else {
            Self {
                tint: Color::from_argb(0xFFF2F2F2).with_alpha(0.70), // :507
                contrast: 0.05,                                      // :508
                blur: 12.0,                                          // :508
                brightness: 0.88,                                    // :508
                saturation: 1.90,                                    // :509
                rim: 0.0,                                            // :509
                lateral_refraction_gain: 0.45,                       // :510
                ..Self::new(Color::TRANSPARENT)
            }
        }
    }

    /// 染色控件(:513-524)。
    pub fn tinted(_color_scheme: &ColorScheme, color: Color, dark: bool) -> Self {
        Self {
            tint: color.with_alpha(0.82),                       // :515
            saturation: 1.2,                                    // :516
            rim: if dark { 0.14 } else { 0.2 },                 // :517
            rim_width: 1.2,                                     // :518
            rim_tail: 0.17,                                     // :519
            rim_focus: 1.0,                                     // :520
            rim_added: 0.38,                                    // :521
            hairline: if dark { 0.0 } else { 0.34 },            // :522
            hairline_side: Some(if dark { 0.73 } else { 0.5 }), // :523
            ..Self::new(Color::TRANSPARENT)
        }
    }

    /// 浮起镜片(:526-540)。
    pub fn lens(_color_scheme: &ColorScheme, dark: bool) -> Self {
        Self {
            tint: Color::TRANSPARENT,                  // :528
            blur: 0.0,                                 // :529
            refraction: -4.3,                          // :530
            bevel: 5.5,                                // :531
            saturation: 1.0,                           // :532
            brightness: if dark { 1.33 } else { 1.0 }, // :533
            rim: if dark { 0.3 } else { 0.6 },         // :534
            rim_width: 1.1,                            // :535
            end_shade: 0.045,                          // :536
            dispersion: 6.5,                           // :537
            rim_blur: 1.5,                             // :538
            hairline: 0.42,                            // :539
            ..Self::new(Color::TRANSPARENT)
        }
    }

    /// 浮动控件共享 Dock 的边缘色散(:543-544)。
    pub fn control_lens(color_scheme: &ColorScheme, dark: bool) -> Self {
        Self::lens(color_scheme, dark)
    }

    /// 单 Slider 稳态本体(:554-558),在 checkpoint 上覆盖折射与内肩。
    pub fn slider_lens(dark: bool) -> Self {
        Self {
            refraction: 7.8,                                         // :556
            refraction_shoulder: Some(RefractionShoulder::new(7.5)), // :557
            ..Self::slider_lens_checkpoint(dark)
        }
    }

    /// sliderLensCheckpoint(:560-576)。
    fn slider_lens_checkpoint(dark: bool) -> Self {
        Self {
            tint: Color::from_argb(0x21C5C5C3),                    // :562
            blur: 0.0,                                             // :563
            refraction: 2.15,                                      // :564
            frost_band: Some(FrostBand::new(1.5, 7.0, 0.5, 1.1)),  // :565
            bevel: 5.5,                                            // :566
            saturation: 1.0,                                       // :567
            brightness: 1.0,                                       // :568
            rim: if dark { 0.3 } else { 0.6 },                     // :569
            rim_width: 1.1,                                        // :570
            end_shade: 0.045,                                      // :571
            dispersion: 5.0,                                       // :572
            dispersion_profile: Some(DispersionProfile::new(6.5)), // :573
            rim_blur: 1.5,                                         // :574
            hairline: 0.42,                                        // :575
            ..Self::new(Color::TRANSPARENT)
        }
    }

    /// range 把手保留 checkpoint,直到小镜片有自己的源传输验证(:582)。
    pub fn range_slider_lens(dark: bool) -> Self {
        Self::slider_lens_checkpoint(dark)
    }

    /// 字形折射保留 Dock 的独立内容色散(:585-586)。
    pub fn control_lens_content(color_scheme: &ColorScheme, dark: bool) -> Self {
        Self::lens_content(color_scheme, dark)
    }

    /// FLClash navigation_dock.dart `_lensShadows`,浮动控件共享(:589-591)。
    pub fn control_lens_shadow(dark: bool, lift: f32) -> Shadow {
        Shadow {
            radius_dp: 5.0,
            offset_x_dp: 0.0,
            offset_y_dp: 8.0,
            color: Color::BLACK
                .with_alpha(0.055 * (if dark { 3.0 } else { 1.0 }) * lift.clamp(0.0, 1.0)),
        }
    }

    /// 字形内容镜片(:593-604)。
    pub fn lens_content(_color_scheme: &ColorScheme, dark: bool) -> Self {
        Self {
            tint: Color::TRANSPARENT,                  // :595
            blur: 0.0,                                 // :596
            refraction: 14.0,                          // :597
            bevel: 11.2,                               // :598
            saturation: 1.0,                           // :599
            brightness: if dark { 1.33 } else { 1.0 }, // :600
            rim: 0.0,                                  // :601
            dispersion: 3.6,                           // :602
            rim_blur: 2.5,                             // :603
            ..Self::new(Color::TRANSPARENT)
        }
    }

    /// Dart `_standard`:标准档位不分色,整片雾感用一层模糊(:610-618)。
    pub fn standard(style: Self) -> Self {
        if style.haze == 0.0 && style.dispersion == 0.0 {
            return style;
        }
        Self {
            blur: if style.haze > 0.0 {
                style.haze_blur
            } else {
                style.blur
            },
            haze: 0.0,
            haze_blur: 0.0,
            dispersion: 0.0,
            ..style
        }
    }

    /// 逐字段插值(:367-398,去掉休眠字段)。
    pub fn lerp(a: &Self, b: &Self, t: f64) -> Self {
        Self {
            tint: lerp_color(a.tint, b.tint, t),
            contrast: lerp_double(a.contrast, b.contrast, t),
            blur: lerp_double(a.blur, b.blur, t),
            haze: lerp_double(a.haze, b.haze, t),
            haze_blur: lerp_double(a.haze_blur, b.haze_blur, t),
            refraction: lerp_double(a.refraction, b.refraction, t),
            refraction_limit: lerp_double(a.refraction_limit, b.refraction_limit, t),
            refraction_profile_power: lerp_double(
                a.refraction_profile_power,
                b.refraction_profile_power,
                t,
            ),
            refraction_shoulder: lerp_refraction_shoulder(
                a.refraction_shoulder,
                b.refraction_shoulder,
                t,
            ),
            frost_band: lerp_frost_band(a.frost_band, b.frost_band, t),
            lateral_refraction_gain: lerp_double(
                a.lateral_refraction_gain,
                b.lateral_refraction_gain,
                t,
            ),
            edge_frost_width: lerp_double(a.edge_frost_width, b.edge_frost_width, t),
            edge_frost_blur: lerp_double(a.edge_frost_blur, b.edge_frost_blur, t),
            bevel: lerp_double(a.bevel, b.bevel, t),
            saturation: lerp_double(a.saturation, b.saturation, t),
            brightness: lerp_double(a.brightness, b.brightness, t),
            rim: lerp_double(a.rim, b.rim, t),
            rim_width: lerp_double(a.rim_width, b.rim_width, t),
            rim_tail: lerp_double(a.rim_tail, b.rim_tail, t),
            rim_focus: lerp_double(a.rim_focus, b.rim_focus, t),
            rim_added: lerp_double(a.rim_added, b.rim_added, t),
            end_shade: lerp_double(a.end_shade, b.end_shade, t),
            dispersion: lerp_double(a.dispersion, b.dispersion, t),
            dispersion_profile: lerp_dispersion_profile(
                a.dispersion_profile,
                b.dispersion_profile,
                t,
            ),
            rim_blur: lerp_double(a.rim_blur, b.rim_blur, t),
            hairline: lerp_double(a.hairline, b.hairline, t),
            hairline_side: Some(lerp_double(
                a.hairline_side_or_hairline(),
                b.hairline_side_or_hairline(),
                t,
            )),
        }
    }
}

/// FLClash `ui.lerpDouble`(:238-239):端点相等直接返回端点。
fn lerp_double(a: f64, b: f64, t: f64) -> f64 {
    if a == b {
        a
    } else {
        a * (1.0 - t) + b * t
    }
}

/// Flutter `Color.lerp`(:247-256):逐通道线性插值 sRGB,夹 0..1,
/// 无端点提前返回(私有 _lerpDouble 语义)。
fn lerp_color(a: Color, b: Color, t: f64) -> Color {
    fn channel(x: f32, y: f32, t: f64) -> f32 {
        ((x as f64) * (1.0 - t) + (y as f64) * t).clamp(0.0, 1.0) as f32
    }
    Color {
        r: channel(a.r, b.r, t),
        g: channel(a.g, b.g, t),
        b: channel(a.b, b.b, t),
        a: channel(a.a, b.a, t),
    }
}

/// :328-338。
fn lerp_dispersion_profile(
    a: Option<DispersionProfile>,
    b: Option<DispersionProfile>,
    t: f64,
) -> Option<DispersionProfile> {
    match (a, b) {
        (Some(x), Some(y)) if x == y => Some(x),
        (None, None) => None,
        (None, Some(y)) => Some(DispersionProfile {
            blend: y.blend * t,
            ..y
        }),
        (Some(x), None) => Some(DispersionProfile {
            blend: x.blend * (1.0 - t),
            ..x
        }),
        (Some(x), Some(y)) => Some(DispersionProfile {
            width_dp: lerp_double(x.width_dp, y.width_dp, t),
            blend: lerp_double(x.blend, y.blend, t),
        }),
    }
}

/// :340-350。
fn lerp_refraction_shoulder(
    a: Option<RefractionShoulder>,
    b: Option<RefractionShoulder>,
    t: f64,
) -> Option<RefractionShoulder> {
    match (a, b) {
        (Some(x), Some(y)) if x == y => Some(x),
        (None, None) => None,
        (None, Some(y)) => Some(RefractionShoulder {
            blend: y.blend * t,
            ..y
        }),
        (Some(x), None) => Some(RefractionShoulder {
            blend: x.blend * (1.0 - t),
            ..x
        }),
        (Some(x), Some(y)) => Some(RefractionShoulder {
            width_dp: lerp_double(x.width_dp, y.width_dp, t),
            blend: lerp_double(x.blend, y.blend, t),
        }),
    }
}

/// :352-365。
fn lerp_frost_band(a: Option<FrostBand>, b: Option<FrostBand>, t: f64) -> Option<FrostBand> {
    match (a, b) {
        (Some(x), Some(y)) if x == y => Some(x),
        (None, None) => None,
        (None, Some(y)) => Some(FrostBand {
            blend: y.blend * t,
            ..y
        }),
        (Some(x), None) => Some(FrostBand {
            blend: x.blend * (1.0 - t),
            ..x
        }),
        (Some(x), Some(y)) => Some(FrostBand {
            start_dp: lerp_double(x.start_dp, y.start_dp, t),
            end_dp: lerp_double(x.end_dp, y.end_dp, t),
            feather_dp: lerp_double(x.feather_dp, y.feather_dp, t),
            blur_dp: lerp_double(x.blur_dp, y.blur_dp, t),
            blend: lerp_double(x.blend, y.blend, t),
        }),
    }
}

/// kyant `Shadow` 的 dp 描述(controlLensShadow 消费),对位 Style.kt:589-591。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub radius_dp: f32,
    pub offset_x_dp: f32,
    pub offset_y_dp: f32,
    pub color: Color,
}

/// iOS 27 的菜单/警告玻璃外圈,FLClash `LiquidGlassRim`(:627-670)。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LiquidGlassRim {
    pub side: f64,
    pub corner: f64,
    pub flat: f64,
    /// 增补的光而非盖上的白:深浅两种面板都被提亮(:631)。
    pub shine: f64,
    /// 方向性 shine 表的经验下限,非 Apple 参数(:633-634)。
    pub minimum_shine: f64,
    /// 只把增补的角度下限向白反射,而非加无界光(:635-636)。
    pub screen_minimum_shine: bool,
    /// 在光学 pass 内积分半 dp 描边,而非二次光栅化(:637-638)。
    pub analytic_stroke: bool,
}

impl LiquidGlassRim {
    /// :640-649。
    pub fn scale(&self, t: f64) -> Self {
        let amount = t.clamp(0.0, 1.0);
        Self {
            side: self.side * amount,
            corner: self.corner * amount,
            flat: self.flat * amount,
            shine: self.shine * amount,
            minimum_shine: self.minimum_shine * amount,
            ..*self
        }
    }

    /// 系统 sheet 边缘经光学 shine 拟合,不画发丝线(:653-654)。
    pub const fn sheet() -> Self {
        Self {
            side: 0.0,
            corner: 0.0,
            flat: 0.0,
            shine: 0.24,
            minimum_shine: 0.10,
            screen_minimum_shine: false,
            analytic_stroke: false,
        }
    }

    /// :656-661。
    pub const fn alert(dark: bool) -> Self {
        if dark {
            Self {
                side: 0.75,
                corner: 0.1,
                flat: 0.03,
                shine: 0.22,
                minimum_shine: 0.0,
                screen_minimum_shine: false,
                analytic_stroke: false,
            }
        } else {
            Self {
                side: 0.35,
                corner: 0.22,
                flat: 0.12,
                shine: 0.16,
                minimum_shine: 0.0,
                screen_minimum_shine: false,
                analytic_stroke: false,
            }
        }
    }

    /// :663-668。
    pub const fn menu(dark: bool) -> Self {
        if dark {
            Self {
                side: 0.27,
                corner: 0.1,
                flat: 0.02,
                shine: 0.22,
                minimum_shine: 0.0,
                screen_minimum_shine: false,
                analytic_stroke: false,
            }
        } else {
            Self {
                side: 0.25,
                corner: 0.15,
                flat: 0.09,
                shine: 0.16,
                minimum_shine: 0.0,
                screen_minimum_shine: false,
                analytic_stroke: false,
            }
        }
    }
}

/// 一次按压打在面板上的光,面板自身坐标:strength 在 center,
/// 在 reach 内衰减到铺满面板的 wash。FLClash `LiquidGlassGlow`(:677-686)。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LiquidGlassGlow {
    pub center: (f32, f32),
    pub reach: f64,
    pub strength: f64,
    pub wash: f64,
}

impl LiquidGlassGlow {
    /// :684。
    pub const NONE: Self = Self {
        center: (0.0, 0.0),
        reach: 1.0,
        strength: 0.0,
        wash: 0.0,
    };
}
