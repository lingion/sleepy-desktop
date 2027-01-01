#[path = "support/p10.rs"]
mod p10;

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
use sleepy_app::render::settings::value_slider;
use sleepy_app::screens::mine::settings::display::{
    display_content_sliders, DisplaySection, DisplaySliderState,
};

fn state() -> DisplaySliderState {
    DisplaySliderState::enter(
        1.0,
        display_content_sliders(DisplaySection::Week, "stack").remove(0),
    )
}
fn frame(ctx: &egui::Context, state: &mut DisplaySliderState, events: Vec<Event>) -> (Rect, bool) {
    let mut result = (Rect::NOTHING, false);
    let _ = p10::run_ui(
        &ctx,
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 250.0))),
            events,
            ..Default::default()
        },
        |ui| {
            let out =
                value_slider::show(ui, &sleepy_app::theme::palette::light_scheme(), state, true);
            result = (out.response.rect, out.finished);
        },
    );
    result
}
fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}
#[test]
fn near_thumb_press_preserves_value_and_drag_uses_relative_delta() {
    let ctx = egui::Context::default();
    let mut state = state();
    let rect = frame(&ctx, &mut state, vec![]).0;
    let down = rect.center() + egui::vec2(20.0, 0.0);
    frame(
        &ctx,
        &mut state,
        vec![Event::PointerMoved(down), button(down, true)],
    );
    assert_eq!(state.value, 1.0);
    let moved = down + egui::vec2(40.0, 0.0);
    frame(&ctx, &mut state, vec![Event::PointerMoved(moved)]);
    let raw = 1.0 + 40.0 / (rect.width() - 4.0) * 0.6;
    assert!((state.value - raw).abs() < 0.0001);
    assert!(frame(&ctx, &mut state, vec![button(moved, false)]).1);
    assert!((state.value - 1.05).abs() < 0.0001);
    assert_eq!(state.baseline, 1.0);
}

#[test]
fn far_press_then_pure_vertical_drag_out_keeps_original_value() {
    let ctx = egui::Context::default();
    let mut state = state();
    let rect = frame(&ctx, &mut state, vec![]).0;
    let down = egui::pos2(rect.right() - 12.0, rect.center().y);
    frame(
        &ctx,
        &mut state,
        vec![Event::PointerMoved(down), button(down, true)],
    );
    assert_eq!(state.value, 1.0, "far press is only a pending tap");
    let outside = down + egui::vec2(0.0, 100.0);
    frame(&ctx, &mut state, vec![Event::PointerMoved(outside)]);
    assert_eq!(state.value, 1.0);
    assert!(frame(&ctx, &mut state, vec![button(outside, false)]).1);
    assert_eq!(state.value, 1.0, "vertical detour must not become a click");
    assert!(!state.ghost_visible());
}

#[test]
fn far_tap_commits_on_release_and_a_new_gesture_does_not_reuse_the_previous_origin() {
    let ctx = egui::Context::default();
    let mut state = state();
    let rect = frame(&ctx, &mut state, vec![]).0;
    let down = egui::pos2(rect.right() - 12.0, rect.center().y);
    frame(
        &ctx,
        &mut state,
        vec![Event::PointerMoved(down), button(down, true)],
    );
    assert_eq!(state.value, 1.0);
    assert!(frame(&ctx, &mut state, vec![button(down, false)]).1);
    assert!(state.value > 1.2);
    let committed = state.value;
    frame(
        &ctx,
        &mut state,
        vec![Event::PointerMoved(down), button(down, true)],
    );
    let outside = down + egui::vec2(0.0, 80.0);
    frame(&ctx, &mut state, vec![Event::PointerMoved(outside)]);
    frame(&ctx, &mut state, vec![button(outside, false)]);
    assert_eq!(state.value, committed);
}
