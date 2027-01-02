//! Resolve the current theme snapshot (including the legacy dock_theme migration)
//! before building either GPU payload. No component owns a separate preference.
use sleepy_glass::contour::LiquidGlassCornerRadii;
use sleepy_glass::control::{Component, ComponentMaterial};
use sleepy_glass::material::{Color, ColorScheme, LiquidGlassGlow};
use sleepy_glass::pipeline::atlas;
use sleepy_glass::pipeline::decide::PipelineTier;
use sleepy_glass::pipeline::uniforms::{ContourInput, HeadInput};
use sleepy_glass::pipeline::wire::{fallback_uniform, FallbackInput};
use sleepy_glass::shape::Rect2;

use super::availability::glass_pipeline_available;
use super::pipeline::assemble_full_pane_uniforms;
use crate::render::nav::GlassControlSeat;
use crate::theme::mode::ThemeResolution;
use crate::theme::palette::WakeUpColorScheme;

fn color(value: egui::Color32) -> Color {
    let [r, g, b, a] = value.to_srgba_unmultiplied();
    Color::from_argb(u32::from_be_bytes([a, r, g, b]))
}

pub(super) fn material(
    component: Component,
    scheme: &WakeUpColorScheme,
    dark: bool,
    tier: PipelineTier,
) -> Option<ComponentMaterial> {
    let colors = ColorScheme {
        surface_container_highest: color(scheme.surface_container_highest),
    };
    component.resolve(&colors, color(scheme.primary), dark, tier)
}

/// GlassControlModifier.kt:125. An explicit scene can replace an absent host,
/// but still needs a usable desktop pipeline. Grouped children share the parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    Host,
    Override,
    Grouped,
    Missing,
}

pub fn resolve_component(
    theme: &ThemeResolution,
    tier: Option<PipelineTier>,
    backdrop: Backdrop,
    component: Component,
) -> Option<ComponentMaterial> {
    let has_source = match backdrop {
        Backdrop::Host => true,
        Backdrop::Override => matches!(component, Component::Control(_)),
        Backdrop::Missing | Backdrop::Grouped => false,
    };
    if !theme.glass_host_enabled() || !glass_pipeline_available(tier) || !has_source {
        return None;
    }
    material(component, &theme.scheme, theme.dark, tier?)
}

/// The executor captures an unfiltered local scene. Only an already filtered
/// source may report held blur. Raw captures always start with zero held blur.
pub fn component_pane(
    material: &ComponentMaterial,
    size_dp: [f32; 2],
    corners_dp: [f32; 4],
    circular_corners: bool,
    density: f32,
    tier: PipelineTier,
) -> GlassControlSeat {
    let origin_px = [0.0; 2];
    let atlas_size_px = size_dp.map(|side| side * density);
    let sampling = atlas::sampling(
        origin_px,
        density,
        Rect2::new(0.0, 0.0, atlas_size_px[0], atlas_size_px[1]),
    );
    let head = HeadInput {
        size_dp,
        origin_px,
        density,
        stretch: 1.0,
        atlas_size_px,
        sampling,
        haze_sampling: None,
        held_frost_texel_px: 0.0,
        frost_radius_sampling: material.radius_sampling,
        veil: [0.0; 4],
        corners_dp,
        circular_corners,
    };
    let contour = ContourInput {
        size_dp,
        corners: LiquidGlassCornerRadii::from_dp(corners_dp),
        glow: LiquidGlassGlow::NONE,
        density,
        outline: None,
        dual_contours: None,
        goo: None,
        rim: material.rim.as_ref(),
        exact_contours: None,
        cached_outline_profile: None,
        tolerance: 0.01,
    };
    let uniforms = assemble_full_pane_uniforms(&head, &contour, &material.style);
    let tint = material.style.tint;
    let border_alpha = material.rim.map_or_else(
        || material.style.hairline_side_or_hairline(),
        |rim| rim.flat,
    );
    let fallback = fallback_uniform(
        &FallbackInput {
            origin_px,
            density,
            sampling,
            atlas_size_px,
            pane_size_dp: size_dp,
            tint: [tint.r, tint.g, tint.b, tint.a],
            corners_dp,
            border: [0.0, 0.0, 0.0, border_alpha as f32],
        },
        tier,
    );
    GlassControlSeat { uniforms, fallback }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::mode::resolve_theme_scheme;
    use sleepy_core::prefs::keys::{DOCK_THEME_LIQUID_GLASS, KEY_DOCK_THEME, KEY_UI_STYLE};
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore};
    use sleepy_glass::control::{GlassControl, GlassMaterialRole};

    #[test]
    fn preference_and_capability_both_gate_optical_controls() {
        let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        prefs
            .store_mut()
            .put_string(KEY_DOCK_THEME, DOCK_THEME_LIQUID_GLASS);
        let control = Component::Control(GlassControl {
            selected: true,
            ..Default::default()
        });
        let theme = resolve_theme_scheme(&prefs, false);
        for tier in [None, Some(PipelineTier::TintOnly)] {
            assert!(resolve_component(&theme, tier, Backdrop::Host, control).is_none());
        }
        for tier in [Some(PipelineTier::Full), Some(PipelineTier::BlurVibrancy)] {
            for source in [Backdrop::Host, Backdrop::Override] {
                let selected = resolve_component(&theme, tier, source, control).unwrap();
                assert_eq!(
                    selected.style.tint,
                    color(theme.scheme.primary).with_alpha(0.82)
                );
            }
            for source in [Backdrop::Missing, Backdrop::Grouped] {
                assert!(resolve_component(&theme, tier, source, control).is_none());
            }
            assert!(resolve_component(
                &theme,
                tier,
                Backdrop::Override,
                Component::Slider { lift: 1.0 }
            )
            .is_none());
        }
        for key in ["classic", "unknown"] {
            prefs.store_mut().put_string(KEY_UI_STYLE, key);
            let theme = resolve_theme_scheme(&prefs, true);
            assert!(
                resolve_component(&theme, Some(PipelineTier::Full), Backdrop::Host, control)
                    .is_none()
            );
        }
    }

    #[test]
    fn alert_override_reaches_shader_and_fallback_payloads() {
        let component = Component::Control(GlassControl {
            role: GlassMaterialRole::Alert,
            ..Default::default()
        });
        let scheme = crate::theme::palette::light_scheme();
        for tier in [
            PipelineTier::Full,
            PipelineTier::BlurVibrancy,
            PipelineTier::TintOnly,
        ] {
            let selected = material(component, &scheme, false, tier).unwrap();
            let pane = component_pane(&selected, [320.0, 144.0], [34.0; 4], false, 2.0, tier);
            assert_eq!(pane.uniforms.u_shape[3], 8.0);
            assert_eq!(pane.uniforms.u_edge_frost, [1.1, 26.0]);
            assert_eq!(pane.uniforms.u_frost_radius_mode, 1.0);
            assert_eq!(
                pane.uniforms.u_contour_stroke,
                [0.0, 0.0, 0.06, 34.0 / 320.0]
            );
            assert_eq!(
                pane.fallback.params[0] == 1.0,
                tier == PipelineTier::BlurVibrancy
            );
            assert_eq!(pane.fallback.tint[3], 0.743);
            assert_eq!(pane.fallback.border[3], 0.06);
        }
    }
}
