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
    let _ = ctx.run_ui(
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
