#[path = "support/p10.rs"]
mod p10;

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
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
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
            let _ = p10::run_ui(
                &ctx,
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
fn animated_menu_does_not_pick_while_visual_scale_differs_from_hit_testing() {
    use sleepy_app::render::choice_menu::show_animated_glass_menu;

    for (progress, expected) in [(1.05, None), (1.0, Some("one"))] {
        let ctx = egui::Context::default();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let options = [ChoiceOption::new("one", "One")];
        let menu = Rect::from_min_size(egui::pos2(16.0, 60.0), egui::vec2(250.0, 100.0));
        let anchor = Rect::from_min_size(egui::pos2(16.0, 16.0), egui::vec2(250.0, 40.0));
        let mut target = menu.center();
        let mut picked = None;
        for phase in 0..4 {
            let events = match phase {
                1 | 3 => vec![
                    Event::PointerMoved(target),
                    Event::PointerButton {
                        pos: target,
                        button: PointerButton::Primary,
                        pressed: phase == 1,
                        modifiers: Modifiers::NONE,
                    },
                ],
                2 => vec![Event::PointerMoved(target + egui::vec2(1.0, 0.0))],
                _ => vec![],
            };
            let _ = p10::run_ui(
                &ctx,
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let result = show_animated_glass_menu(
                        ui,
                        &scheme,
                        egui::Id::unique("scaled_menu_input"),
                        anchor,
                        menu,
                        &options,
                        "one",
                        progress,
                        true,
                    );
                    target = result.rows[0].center();
                    if result.picked.is_some() {
                        picked = result.picked;
                    }
                },
            );
        }
        assert_eq!(picked.as_deref(), expected);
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

#[test]
fn popup_exit_removes_invisible_output_without_waiting_for_language_morph_path() {
    let mut motion = ChoiceMotion::settled(true);
    motion.close();
    motion.progress.value = 1.0 / 255.0;
    motion.progress.velocity = -0.1;
    assert!(motion.popup_can_remove());
    assert!(
        !motion.can_remove(),
        "language morph still retains its path"
    );
    motion.progress.velocity = 0.1;
    assert!(
        !motion.popup_can_remove(),
        "do not remove an output returning into view"
    );
    let (scale, alpha) = sleepy_app::render::choice_menu::glass_popup_layer(1.05);
    assert!((scale - 1.045).abs() < 0.00001);
    assert_eq!(alpha, 1.0);
}

#[test]
fn pressed_glass_row_keeps_08_capsule_until_release_and_closing_disables_input() {
    let ctx = egui::Context::default();
    let scheme = sleepy_app::theme::palette::light_scheme();
    let options = vec![
        ChoiceOption::new("one", "One"),
        ChoiceOption::new("two", "Two"),
    ];
    let menu = Rect::from_min_size(egui::pos2(16.0, 16.0), egui::vec2(250.0, 150.0));
    let mut first = Rect::NOTHING;
    for phase in 0..5 {
        let pos = if phase <= 1 {
            egui::pos2(first.right() - 1.0, first.center().y)
        } else if phase == 2 {
            egui::pos2(first.right() - 3.0, first.center().y)
        } else {
            // 移出行外超过点击位移后松手，不选中也不高亮。
            egui::pos2(first.right() + 12.0, first.center().y)
        };
        let events = match phase {
            1 => vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            2 => vec![Event::PointerMoved(pos)],
            3 => vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
            _ => vec![],
        };
        let output = p10::run_ui(
            &ctx,
            RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let result = show_scrollable_menu(
                    ui,
                    &scheme,
                    egui::Id::unique("pressed_menu"),
                    menu,
                    &options,
                    "two",
                    true,
                    phase != 4,
                );
                first = result.rows[0];
                assert!(result.picked.is_none());
            },
        );
        let active = output.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == sleepy_app::render::choice_menu::glass_hover_color(&scheme) && (r.rect.height()-42.0).abs()<0.1));
        if phase == 1 || phase == 2 {
            assert!(active);
        }
        if phase >= 3 {
            assert!(!active);
        }
    }
}

#[test]
fn menu_row_press_and_release_inside_picks_row() {
    for glass in [false, true] {
        let ctx = egui::Context::default();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let options = [
            ChoiceOption::new("one", "One"),
            ChoiceOption::new("two", "Two"),
        ];
        let menu = Rect::from_min_size(egui::pos2(16.0, 16.0), egui::vec2(250.0, 150.0));
        let mut first = Rect::NOTHING;
        let mut picked = None;
        for phase in 0..4 {
            let pos = first.center() + egui::vec2(if phase >= 2 { 1.0 } else { 0.0 }, 0.0);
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
            let _ = p10::run_ui(
                &ctx,
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let result = show_scrollable_menu(
                        ui,
                        &scheme,
                        egui::Id::unique("inside_release_menu"),
                        menu,
                        &options,
                        "two",
                        glass,
                        true,
                    );
                    first = result.rows[0];
                    picked = result.picked;
                },
            );
            if phase < 3 {
                assert!(picked.is_none());
            }
        }
        assert_eq!(picked.as_deref(), Some("one"));
    }
}

#[test]
fn focused_menu_row_enter_picks_row() {
    for glass in [false, true] {
        let ctx = egui::Context::default();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let options = [
            ChoiceOption::new("one", "One"),
            ChoiceOption::new("two", "Two"),
        ];
        let menu = Rect::from_min_size(egui::pos2(16.0, 16.0), egui::vec2(250.0, 150.0));
        let id = egui::Id::unique("enter_menu");
        let mut picked = None;
        let _ = p10::run_ui(&ctx, RawInput::default(), |ui| {
            let result = show_scrollable_menu(ui, &scheme, id, menu, &options, "two", glass, true);
            picked = result.picked;
        });
        assert!(picked.is_none());
        let row_id = id.with(("item", "one"));
        ctx.memory_mut(|memory| memory.request_focus(row_id));
        assert!(ctx.memory(|memory| memory.has_focus(row_id)));
        let _ = p10::run_ui(
            &ctx,
            RawInput {
                events: vec![Event::Key {
                    key: egui::Key::Enter,
                    physical_key: Some(egui::Key::Enter),
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| {
                let result =
                    show_scrollable_menu(ui, &scheme, id, menu, &options, "two", glass, true);
                picked = result.picked;
            },
        );
        assert_eq!(picked.as_deref(), Some("one"));
    }
}
