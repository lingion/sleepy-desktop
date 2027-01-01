use sleepy_app::host::back_input::map_mouse_back_to_escape;

fn pointer(button: egui::PointerButton, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: egui::pos2(10.0, 10.0),
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

fn escape(pressed: bool) -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn raw_with(events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        events,
        ..Default::default()
    }
}

fn has_back_button(events: &[egui::Event]) -> bool {
    events.iter().any(|event| match event {
        egui::Event::PointerButton { button, .. } => *button == egui::PointerButton::Extra1,
        _ => false,
    })
}

fn escape_count(events: &[egui::Event], pressed: bool) -> usize {
    events
        .iter()
        .filter(|event| match event {
            egui::Event::Key {
                key, pressed: p, ..
            } => *key == egui::Key::Escape && *p == pressed,
            _ => false,
        })
        .count()
}

#[test]
fn back_press_becomes_escape_press_then_release() {
    let mut raw = raw_with(vec![
        pointer(egui::PointerButton::Extra1, true),
        pointer(egui::PointerButton::Extra1, false),
    ]);
    map_mouse_back_to_escape(&mut raw);
    assert!(!has_back_button(&raw.events));
    assert_eq!(escape_count(&raw.events, true), 1);
    assert_eq!(escape_count(&raw.events, false), 1);
    assert!(matches!(
        raw.events.iter().next_back(),
        Some(egui::Event::Key {
            key: egui::Key::Escape,
            pressed: false,
            ..
        })
    ));
}

#[test]
fn back_release_alone_emits_no_escape() {
    let mut raw = raw_with(vec![pointer(egui::PointerButton::Extra1, false)]);
    map_mouse_back_to_escape(&mut raw);
    assert!(!has_back_button(&raw.events));
    assert_eq!(escape_count(&raw.events, true), 0);
    assert_eq!(escape_count(&raw.events, false), 0);
}

#[test]
fn escape_and_back_in_same_frame_emit_one_escape_press() {
    let mut raw = raw_with(vec![
        escape(true),
        pointer(egui::PointerButton::Extra1, true),
    ]);
    map_mouse_back_to_escape(&mut raw);
    assert!(!has_back_button(&raw.events));
    assert_eq!(escape_count(&raw.events, true), 1);
}

#[test]
fn extra2_and_primary_pass_through_unchanged() {
    let input = vec![
        pointer(egui::PointerButton::Extra2, true),
        pointer(egui::PointerButton::Primary, true),
        pointer(egui::PointerButton::Primary, false),
    ];
    let mut raw = raw_with(input.clone());
    map_mouse_back_to_escape(&mut raw);
    assert_eq!(raw.events, input);
    assert_eq!(escape_count(&raw.events, true), 0);
    assert_eq!(escape_count(&raw.events, false), 0);
}

#[test]
fn back_press_reaches_egui_as_escape_key_for_one_frame() {
    let ctx = egui::Context::default();
    let mut raw = raw_with(vec![
        pointer(egui::PointerButton::Extra1, true),
        pointer(egui::PointerButton::Extra1, false),
    ]);
    map_mouse_back_to_escape(&mut raw);
    let mut output = ctx.run_ui(raw, |ui| {
        ui.input(|input| {
            assert!(input.key_pressed(egui::Key::Escape));
            assert!(!input.keys_down.contains(&egui::Key::Escape));
        });
    });
    output.textures_delta.clear();
}
