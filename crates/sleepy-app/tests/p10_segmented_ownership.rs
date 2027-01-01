#[path = "support/p10.rs"]
mod p10;

use egui::{Event, Modifiers, PointerButton, RawInput, Rect};
use sleepy_app::render::segmented::{show_segmented, SegmentOption};

#[test]
fn glass_segment_press_owns_vertical_drag_until_release_inside_scroll_area() {
    assert!(
        vertical_drag_offset(false) > 50.0,
        "the control fixture must actually let the parent capture a background drag"
    );
    assert_eq!(vertical_drag_offset(true), 0.0);
}

fn vertical_drag_offset(with_segment: bool) -> f32 {
    let ctx = egui::Context::default();
    sleepy_app::theme::fonts::install_fonts(&ctx);
    let options = vec![
        SegmentOption::new(0, "settings_conflict_stack"),
        SegmentOption::new(1, "settings_conflict_fold"),
    ];
    let mut seat = Rect::NOTHING;
    let mut picked = None;
    let mut offset = 0.0;
    // 先完整空跑三帧，让滚动背景登记与上一帧命中表就绪后再按下。
    for phase in 0..8 {
        let pos = if phase <= 3 {
            seat.center()
        } else {
            seat.center() + egui::vec2(0.0, -100.0)
        };
        let mut events = vec![];
        if phase == 3 {
            events.push(Event::PointerMoved(pos));
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            });
        } else if (4..=5).contains(&phase) {
            events.push(Event::PointerMoved(pos));
        } else if phase == 6 {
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
                time: Some(phase as f64 / 60.0),
                events,
                ..Default::default()
            },
            |ui| {
                let out = egui::ScrollArea::vertical()
                    .scroll_source(egui::scroll_area::ScrollSource {
                        drag: egui::scroll_area::DragScroll::Always,
                        ..Default::default()
                    })
                    .show(ui, |ui| {
                        ui.add_space(120.0);
                        let before = ui.cursor().top();
                        if with_segment {
                            picked = show_segmented(
                                ui,
                                &sleepy_app::theme::palette::light_scheme(),
                                true,
                                "ownership",
                                &options,
                                &0,
                            );
                        } else {
                            ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 40.0),
                                egui::Sense::hover(),
                            );
                        }
                        if phase < 3 {
                            seat = Rect::from_min_max(
                                egui::pos2(ui.max_rect().left(), before),
                                egui::pos2(ui.max_rect().right(), ui.cursor().top()),
                            );
                        }
                        ui.add_space(900.0);
                    });
                // Include overscroll: a clamped zero could hide a captured drag.
                offset = out.state.unclamped_offset().y;
            },
        );
        assert!(picked.is_none(), "a drag must not select a segment");
        if with_segment {
            assert_eq!(
                offset, 0.0,
                "the parent must not capture the child's held gesture"
            );
        }
    }
    offset
}
