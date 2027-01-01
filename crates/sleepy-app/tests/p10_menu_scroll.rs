use egui::{Event, Modifiers, MouseWheelUnit, PointerButton, RawInput, Rect};
use sleepy_app::render::choice_menu::{show_scrollable_menu, ChoiceMotion, ChoiceOption};

#[test]
fn long_menu_scrolls_to_last_option_and_clips_hit_testing() {
    for glass in [false, true] {
        let ctx = egui::Context::default();
        sleepy_app::theme::fonts::install_fonts(&ctx);
        let options: Vec<_> = (0..40)
            .map(|n| ChoiceOption::new(n.to_string(), format!("Item {n}")))
            .collect();
        let menu = Rect::from_min_size(egui::pos2(16.0, 16.0), egui::vec2(250.0, 220.0));
        let mut last = Rect::NOTHING;
        let mut offset = 0.0;
        let mut picked = None;
        for phase in 0..45 {
            let events = match phase {
                1 => vec![
                    Event::PointerMoved(menu.center()),
                    Event::MouseWheel {
                        unit: MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -5000.0),
                        modifiers: Modifiers::NONE,
                    },
                ],
                42 | 43 => vec![
                    Event::PointerMoved(last.center()),
                    Event::PointerButton {
                        pos: last.center(),
                        button: PointerButton::Primary,
                        pressed: phase == 42,
                        modifiers: Modifiers::NONE,
                    },
                ],
                _ => vec![],
            };
            let _ = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 400.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let result = show_scrollable_menu(
                        ui,
                        &sleepy_app::theme::palette::light_scheme(),
                        egui::Id::unique("scroll"),
                        menu,
                        &options,
                        "0",
                        glass,
                        true,
                    );
                    last = *result.rows.last().unwrap();
                    offset = result.scroll_offset;
                    if result.picked.is_some() {
                        picked = result.picked;
                    }
                },
            );
        }
        assert!(offset > 1000.0);
        assert!(menu.contains(last.center()));
        assert_eq!(picked.as_deref(), Some("39"));
    }
}

#[test]
fn spring_exit_keeps_output_until_removal_and_reaches_idle_geometry() {
    let mut motion = ChoiceMotion::settled(true);
    motion.close();
    motion.tick(1.0 / 60.0);
    assert!(!motion.can_remove());
    assert!(motion.alpha() > 0.0 && motion.alpha() < 1.0);
    for _ in 0..180 {
        motion.tick(1.0 / 60.0);
    }
    assert!(motion.can_remove());
    assert_eq!(motion.alpha(), 0.0);
}
