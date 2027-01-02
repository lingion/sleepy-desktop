//! Android v1.1.0 GlassControlModifier.kt:125-160. Role overrides belong to
//! the consumer, so the reference factories retain their original defaults.
use crate::fallback::android_blur_radius_to_sigma;
use crate::material::{Color, ColorScheme, LiquidGlassRim, LiquidGlassStyle};
use crate::pipeline::decide::PipelineTier;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GlassMaterialRole {
    #[default]
    Regular,
    Menu,
    Alert,
    Sheet,
}

#[derive(Debug, Clone, Copy)]
pub struct GlassControl {
    pub role: GlassMaterialRole,
    pub tint: Option<Color>,
    pub enabled: bool,
    pub selected: bool,
}

impl Default for GlassControl {
    fn default() -> Self {
        Self {
            role: GlassMaterialRole::Regular,
            tint: None,
            enabled: true,
            selected: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Component {
    Control(GlassControl),
    Switch { lift: f32 },
    Slider { lift: f32 },
    RangeSlider { lift: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComponentMaterial {
    pub style: LiquidGlassStyle,
    pub rim: Option<LiquidGlassRim>,
    pub radius_sampling: bool,
}

impl ComponentMaterial {
    fn lens(style: LiquidGlassStyle, lift: f32) -> Option<Self> {
        (lift > 0.0 && lift.is_finite()).then(|| Self {
            style: style.scale(f64::from(lift)),
            rim: None,
            radius_sampling: false,
        })
    }

    /// GlassControlModifier.kt:155-160, 217-223. A clearer rim limits the
    /// prefilter even when the body requests a stronger blur.
    pub fn minimum_blur_dp(&self) -> f32 {
        (self.style.blur + self.style.rim_blur.min(0.0)).max(0.0) as f32
    }

    pub fn input_blur_px(&self, density: f32) -> Option<f32> {
        self.radius_sampling
            .then(|| android_blur_radius_to_sigma(self.minimum_blur_dp() * density))
    }

    pub fn sampled_blur_px(&self, density: f32, band_ready: bool) -> f32 {
        if band_ready {
            self.input_blur_px(density)
                .unwrap_or_else(|| self.minimum_blur_dp() * density)
        } else {
            0.0
        }
    }
}

impl GlassControl {
    fn resolve(self, colors: &ColorScheme, primary: Color, dark: bool) -> ComponentMaterial {
        use GlassMaterialRole::*;
        let style = if self.selected || (self.enabled && self.tint.is_some()) {
            LiquidGlassStyle::tinted(colors, self.tint.unwrap_or(primary), dark)
        } else {
            match self.role {
                Regular => LiquidGlassStyle::regular(colors, dark),
                Menu => LiquidGlassStyle::menu(colors, dark),
                Alert if !dark => LiquidGlassStyle {
                    blur: 8.0,
                    edge_frost_width: 1.1,
                    edge_frost_blur: 26.0,
                    ..LiquidGlassStyle::alert(colors, dark)
                },
                Alert => LiquidGlassStyle::alert(colors, dark),
                Sheet if !dark => LiquidGlassStyle {
                    blur: 10.0,
                    ..LiquidGlassStyle::sheet(dark)
                },
                Sheet => LiquidGlassStyle::sheet(dark),
            }
        };
        // Tint replaces the body only. The rim and radius mode follow the role.
        let rim = match self.role {
            Regular => None,
            Menu => Some(LiquidGlassRim::menu(dark)),
            Alert if !dark => Some(LiquidGlassRim {
                side: 0.0,
                corner: 0.0,
                flat: 0.06,
                minimum_shine: 0.08,
                screen_minimum_shine: true,
                analytic_stroke: true,
                ..LiquidGlassRim::alert(dark)
            }),
            Alert => Some(LiquidGlassRim::alert(dark)),
            Sheet => Some(LiquidGlassRim::sheet()),
        };
        ComponentMaterial {
            style,
            rim,
            radius_sampling: (!dark && matches!(self.role, Alert | Sheet)) || style.rim_blur < 0.0,
        }
    }
}

impl Component {
    /// GlassSwitch.kt:159-178 and GlassSliderThumb.kt:63-64,108-117 draw
    /// the lens only above zero lift. The solid thumb belongs to the caller.
    pub fn resolve(
        self,
        colors: &ColorScheme,
        primary: Color,
        dark: bool,
        tier: PipelineTier,
    ) -> Option<ComponentMaterial> {
        let mut material = match self {
            Self::Control(control) => control.resolve(colors, primary, dark),
            Self::Switch { lift } => {
                ComponentMaterial::lens(LiquidGlassStyle::control_lens(colors, dark), lift)?
            }
            Self::Slider { lift } => {
                ComponentMaterial::lens(LiquidGlassStyle::slider_lens(dark), lift)?
            }
            Self::RangeSlider { lift } => {
                ComponentMaterial::lens(LiquidGlassStyle::range_slider_lens(dark), lift)?
            }
        };
        if tier != PipelineTier::Full {
            material.style = LiquidGlassStyle::standard(material.style);
        }
        Some(material)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use GlassMaterialRole::*;

    const COLORS: ColorScheme = ColorScheme {
        surface_container_highest: Color::from_argb(0xff445566),
    };
    const PRIMARY: Color = Color::from_argb(0xff6750a4);
    const CUSTOM: Color = Color::from_argb(0x33993311);

    #[test]
    fn tint_priority_keeps_role_rim_and_sampling() {
        for dark in [false, true] {
            for role in [Regular, Menu, Alert, Sheet] {
                let base = GlassControl {
                    role,
                    ..Default::default()
                }
                .resolve(&COLORS, PRIMARY, dark);
                for enabled in [false, true] {
                    for selected in [false, true] {
                        for tint in [None, Some(CUSTOM)] {
                            let body = GlassControl {
                                role,
                                enabled,
                                selected,
                                tint,
                            }
                            .resolve(&COLORS, PRIMARY, dark);
                            let expected = match (enabled, selected, tint) {
                                (_, true, None) => LiquidGlassStyle::tinted(&COLORS, PRIMARY, dark),
                                (true, _, Some(c)) | (_, true, Some(c)) => {
                                    LiquidGlassStyle::tinted(&COLORS, c, dark)
                                }
                                _ => base.style,
                            };
                            assert_eq!(body.style, expected);
                            assert_eq!(body.rim, base.rim);
                            assert_eq!(body.radius_sampling, base.radius_sampling);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn role_overrides_only_apply_to_light_alert_and_sheet() {
        for dark in [false, true] {
            let resolve = |role| {
                GlassControl {
                    role,
                    ..Default::default()
                }
                .resolve(&COLORS, PRIMARY, dark)
            };
            let regular = resolve(Regular);
            assert_eq!(regular.style, LiquidGlassStyle::regular(&COLORS, dark));
            assert_eq!(regular.rim, None);
            let menu = resolve(Menu);
            assert_eq!(menu.style, LiquidGlassStyle::menu(&COLORS, dark));
            assert_eq!(menu.rim, Some(LiquidGlassRim::menu(dark)));
            assert!(!menu.radius_sampling && !regular.radius_sampling);
            let sheet = resolve(Sheet);
            assert_eq!(sheet.rim, Some(LiquidGlassRim::sheet()));
            assert_eq!(sheet.style.blur, if dark { 12.0 } else { 10.0 });
            assert_eq!(sheet.radius_sampling, !dark);
            let alert = resolve(Alert);
            assert_eq!(alert.radius_sampling, !dark);
            if dark {
                assert_eq!(alert.style, LiquidGlassStyle::alert(&COLORS, true));
                assert_eq!(alert.rim, Some(LiquidGlassRim::alert(true)));
            } else {
                assert_eq!(
                    alert.style,
                    LiquidGlassStyle {
                        blur: 8.0,
                        edge_frost_width: 1.1,
                        edge_frost_blur: 26.0,
                        ..LiquidGlassStyle::alert(&COLORS, false)
                    }
                );
                assert_eq!(
                    alert.rim,
                    Some(LiquidGlassRim {
                        side: 0.0,
                        corner: 0.0,
                        flat: 0.06,
                        shine: 0.16,
                        minimum_shine: 0.08,
                        screen_minimum_shine: true,
                        analytic_stroke: true
                    })
                );
            }
        }
    }

    #[test]
    fn prefilter_uses_minimum_blur_and_only_credits_ready_bands() {
        let mut body = GlassControl {
            role: Alert,
            ..Default::default()
        }
        .resolve(&COLORS, PRIMARY, false);
        assert_eq!(body.sampled_blur_px(2.0, false), 0.0);
        assert_eq!(
            body.input_blur_px(2.0),
            Some(android_blur_radius_to_sigma(16.0))
        );
        body.style.rim_blur = -3.0;
        assert_eq!(
            body.sampled_blur_px(2.0, true),
            android_blur_radius_to_sigma(10.0)
        );
        body.style.rim_blur = -9.0;
        assert_eq!(body.minimum_blur_dp(), 0.0);
        let menu = GlassControl {
            role: Menu,
            ..Default::default()
        }
        .resolve(&COLORS, PRIMARY, false);
        assert_eq!(menu.input_blur_px(2.0), None);
        assert_eq!(menu.sampled_blur_px(2.0, true), 24.0);
    }

    #[test]
    fn lens_lift_precedes_standard_fallback() {
        for dark in [false, true] {
            for lift in [-0.1, 0.0, 0.5, 1.0, 1.2] {
                for (component, lens) in [
                    (
                        Component::Switch { lift },
                        LiquidGlassStyle::control_lens(&COLORS, dark),
                    ),
                    (
                        Component::Slider { lift },
                        LiquidGlassStyle::slider_lens(dark),
                    ),
                    (
                        Component::RangeSlider { lift },
                        LiquidGlassStyle::range_slider_lens(dark),
                    ),
                ] {
                    for tier in [
                        PipelineTier::Full,
                        PipelineTier::BlurVibrancy,
                        PipelineTier::TintOnly,
                    ] {
                        let result = component.resolve(&COLORS, PRIMARY, dark, tier);
                        if lift <= 0.0 {
                            assert!(result.is_none());
                            continue;
                        }
                        let scaled = lens.scale(f64::from(lift));
                        let style = if tier == PipelineTier::Full {
                            scaled
                        } else {
                            LiquidGlassStyle::standard(scaled)
                        };
                        assert_eq!(
                            result,
                            Some(ComponentMaterial {
                                style,
                                rim: None,
                                radius_sampling: false
                            })
                        );
                    }
                }
            }
        }
    }
}
