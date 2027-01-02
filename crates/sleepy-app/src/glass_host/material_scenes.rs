//! Glass component scene for the two themes and both GPU tiers. The frame
//! uses actual component callbacks, with contrasting stripes below the panes.
use super::*;
use crate::glass_host::dock_frame::scene_capture_shapes;
use crate::render::nav::glass_control_seat;
use crate::theme::palette::{dark_scheme, light_scheme};
use egui::{pos2, vec2, Rect};
use sleepy_core::prefs::store::UiStyle;
use sleepy_glass::control::GlassMaterialRole;
use sleepy_glass::geometry::{overlays, slider, toggle};

fn paint_material_scene(ui: &mut egui::Ui, theme: &ThemeResolution, tier: PipelineTier) {
    let scheme = theme.scheme;
    for i in 0..20 {
        let stripe = Rect::from_min_size(pos2(i as f32 * 24.0, 0.0), vec2(24.0, 320.0));
        let fill = if i % 2 == 0 {
            scheme.primary
        } else {
            scheme.surface_container_highest
        };
        ui.painter().rect_filled(stripe, 0, fill);
    }
    let control = |role| {
        Component::Control(GlassControl {
            role,
            ..Default::default()
        })
    };
    let selected = Component::Control(GlassControl {
        selected: true,
        ..Default::default()
    });
    let (width, height) = toggle::thumb_size(1.0, 0.0);
    let thumb =
        |range| vec2(slider::thumb_width(range), slider::thumb_height(range)) * slider::LIFT_SCALE;
    let panes = [
        (
            control(GlassMaterialRole::Menu),
            pos2(12.0, 12.0),
            vec2(160.0, 120.0),
            overlays::MENU_CORNER_RADIUS,
        ),
        (
            control(GlassMaterialRole::Alert),
            pos2(184.0, 12.0),
            vec2(284.0, 120.0),
            overlays::ALERT_CORNER_RADIUS,
        ),
        (
            control(GlassMaterialRole::Sheet),
            pos2(12.0, 144.0),
            vec2(456.0, 88.0),
            36.0,
        ),
        (
            control(GlassMaterialRole::Regular),
            pos2(24.0, 256.0),
            vec2(36.0, 36.0),
            18.0,
        ),
        (selected, pos2(94.0, 256.0), vec2(36.0, 36.0), 18.0),
        (
            Component::Switch { lift: 1.0 },
            pos2(166.0, 256.0),
            vec2(width, height),
            height / 2.0,
        ),
        (
            Component::Slider { lift: 1.0 },
            pos2(260.0, 256.0),
            thumb(false),
            thumb(false).y / 2.0,
        ),
        (
            Component::RangeSlider { lift: 1.0 },
            pos2(362.0, 256.0),
            thumb(true),
            thumb(true).y / 2.0,
        ),
    ];
    for (component, origin, size, radius) in panes {
        let rect = Rect::from_min_size(origin, size);
        let scene = scene_capture_shapes(ui.ctx(), &[ui.layer_id()], origin);
        let executor = SeatFrameExecutor::for_component(
            ui.ctx().clone(),
            rect,
            theme,
            Some(tier),
            Backdrop::Host,
            component,
            [radius; 4],
            radius == size.y / 2.0,
            scene,
        )
        .unwrap();
        let pane = executor.pane();
        let got = [pane.uniforms.u_shape[0], pane.uniforms.u_shape[1]];
        let want = [size.x, size.y];
        for (g, w) in got.iter().zip(want.iter()) {
            assert!(
                (g - w).abs() < 1e-3,
                "u_shape mismatch: got {:?} want {:?}",
                got,
                want
            );
        }
        assert_eq!(
            pane.fallback.params[0] == 1.0,
            tier == PipelineTier::BlurVibrancy
        );
        ui.painter().add(egui::Shape::Callback(
            egui_wgpu::Callback::new_paint_callback(rect, executor),
        ));
    }
}

#[test]
fn glass_material_scenes_record_all_eight_callbacks() {
    for dark in [false, true] {
        let theme = ThemeResolution {
            scheme: if dark { dark_scheme() } else { light_scheme() },
            dark,
            ui_style: UiStyle::LiquidGlass,
        };
        for tier in [PipelineTier::Full, PipelineTier::BlurVibrancy] {
            let ctx = egui::Context::default();
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(480.0, 320.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| paint_material_scene(ui, &theme, tier));
            assert_eq!(
                output
                    .shapes
                    .iter()
                    .filter(|s| matches!(s.shape, egui::Shape::Callback(_)))
                    .count(),
                8
            );
            output.textures_delta.clear();
        }
    }
}

#[test]
fn legacy_seat_keeps_the_navigation_payload() {
    for dark in [false, true] {
        let scheme = if dark { dark_scheme() } else { light_scheme() };
        for tier in [PipelineTier::Full, PipelineTier::BlurVibrancy] {
            let executor = SeatFrameExecutor::new(
                egui::Context::default(),
                Rect::from_min_size(egui::Pos2::ZERO, vec2(36.0, 36.0)),
                1.0,
                scheme,
                dark,
                2.0,
                tier,
                Vec::new(),
            );
            let actual = executor.pane();
            let expected = glass_control_seat(&scheme, dark, 1.0, 2.0, tier);
            assert_eq!(actual.fallback, expected.fallback);
            assert_eq!(
                uniform_bytes(&actual.uniforms),
                uniform_bytes(&expected.uniforms)
            );
        }
    }
}
