#[path = "support/p10.rs"]
mod p10;

use egui::{Event, Modifiers, PointerButton, RawInput, Rect};
use sleepy_app::render::settings::show_settings_action_button;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;

#[test]
fn glass_action_press_survives_small_move_and_disabled_release_does_not_click() {
    let scheme = sleepy_app::theme::palette::light_scheme();
    for enabled in [false, true] {
        let ctx = egui::Context::default();
        let mut rect = Rect::NOTHING;
        let mut clicked = false;
        for phase in 0..4 {
            let pos = rect.center() + egui::vec2(if phase >= 2 { 2.0 } else { 0.0 }, 0.0);
            let events = match phase {
                1 | 3 => vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: phase == 1,
                        modifiers: Modifiers::NONE,
                    },
                ],
                2 => vec![Event::PointerMoved(pos)],
                _ => vec![],
            };
            let output = p10::run_ui(
                &ctx,
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let response = show_settings_action_button(
                        ui,
                        &scheme,
                        SettingsStyle::resolve(true, true),
                        "mine_refresh_widgets",
                        true,
                        enabled,
                        None,
                    );
                    rect = response.rect;
                    clicked |= response.clicked();
                },
            );
            let state = output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(r) if r.fill == sleepy_app::render::theme::with_alpha(scheme.on_surface, 0.08)));
            if phase == 1 || phase == 2 {
                assert_eq!(state, enabled);
            }
        }
        assert_eq!(clicked, enabled);
    }
}

#[test]
fn classic_tonal_action_retains_40_height_16_radius_and_secondary_fill() {
    let scheme = sleepy_app::theme::palette::light_scheme();
    let ctx = egui::Context::default();
    let output = p10::run_ui(&ctx, Default::default(), |ui| {
        let response = show_settings_action_button(
            ui,
            &scheme,
            SettingsStyle::resolve(false, false),
            "mine_refresh_widgets",
            true,
            true,
            None,
        );
        assert_eq!(response.rect.height(), 40.0);
    });
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(r) if r.fill == scheme.secondary_container && r.corner_radius.nw == 16)));
    assert!(output
        .shapes
        .iter()
        .all(|shape| !matches!(shape.shape, egui::Shape::Callback(_))));
}
