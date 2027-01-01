#[path = "support/p10.rs"]
mod p10;

use egui::{Event, Modifiers, PointerButton, RawInput, Rect};
use sleepy_app::render::segmented::{show_segmented, SegmentOption};

#[test]
fn glass_segment_press_owns_vertical_drag_until_release_inside_scroll_area() {
    let ctx = egui::Context::default();
    sleepy_app::theme::fonts::install_fonts(&ctx);
    let options = vec![
        SegmentOption::new(0, "settings_conflict_stack"),
        SegmentOption::new(1, "settings_conflict_fold"),
    ];
    let mut seat = Rect::NOTHING;
    let mut picked = None;
    let mut offset = 0.0;
    for phase in 0..6 {
        let pos = if phase <= 1 {
            seat.center()
        } else {
            seat.center() + egui::vec2(0.0, -100.0)
        };
        let mut events = vec![];
        if phase == 1 {
            events.push(Event::PointerMoved(pos));
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            });
        } else if (2..=3).contains(&phase) {
            events.push(Event::PointerMoved(pos));
        } else if phase == 4 {
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            });
        }
        let _ = p10::run_ui(
            &ctx,
            RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 350.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                let out = egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(120.0);
                    let before = ui.cursor().top();
                    picked = show_segmented(
                        ui,
                        &sleepy_app::theme::palette::light_scheme(),
                        true,
                        "ownership",
                        &options,
                        &0,
                    );
                    if phase == 0 {
                        seat = Rect::from_min_max(
                            egui::pos2(ui.max_rect().left(), before),
                            egui::pos2(ui.max_rect().right(), ui.cursor().top()),
                        );
                    }
                    ui.add_space(900.0);
                });
                offset = out.state.offset.y;
            },
        );
        assert!(picked.is_none(), "a drag must not select a segment");
        assert_eq!(
            offset, 0.0,
            "the parent must not capture the child's held gesture"
        );
    }
}
