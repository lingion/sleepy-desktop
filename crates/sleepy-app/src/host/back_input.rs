//! 鼠标后退侧键 (PointerButton::Extra1) 在进入 egui 前换成 Esc 按键, 让各弹窗的 Esc 处理同样响应后退键。

pub fn map_mouse_back_to_escape(raw_input: &mut egui::RawInput) {
    let mut back_pressed = false;
    raw_input.events.retain(|event| match event {
        egui::Event::PointerButton {
            button: egui::PointerButton::Extra1,
            pressed,
            ..
        } => {
            back_pressed |= *pressed;
            false
        }
        _ => true,
    });
    if back_pressed && !has_escape_press(&raw_input.events) {
        raw_input.events.push(escape_key(true));
        raw_input.events.push(escape_key(false));
    }
}

fn has_escape_press(events: &[egui::Event]) -> bool {
    events.iter().any(|event| match event {
        egui::Event::Key { key, pressed, .. } => *key == egui::Key::Escape && *pressed,
        _ => false,
    })
}

fn escape_key(pressed: bool) -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}
