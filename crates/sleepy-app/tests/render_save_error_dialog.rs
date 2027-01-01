//! `render::edit_paint::show_save_error_dialog` 契约锁(egui 逐帧探针, 纯
//! CPU 无窗口), 对照 `AddCourseScreen.kt:569-577`:
//! 1. 有 `save_error` 时能找到标题(`occurrence_save_error_title`)和错误
//!    文字;
//! 2. 点确定后返回 true;
//! 3. 点弹窗外(窗口左上角)后也返回 true。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::render::edit_paint::show_save_error_dialog;
use sleepy_app::render::strings::resolve_string;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;

fn ctx() -> Context {
    let c = Context::default();
    install_fonts(&c);
    c
}

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 900.0),
        )),
        ..Default::default()
    }
}

fn text_pos(output: &egui::FullOutput, text: &str) -> egui::Pos2 {
    output
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text == text => Some(t.pos + t.galley.size() / 2.0),
            _ => None,
        })
        .unwrap_or_else(|| {
            let texts: Vec<String> = output
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    Shape::Text(t) => Some(t.galley.job.text.clone()),
                    _ => None,
                })
                .collect();
            panic!("找不到文本 {text}; painted={texts:?}")
        })
}

#[test]
fn save_error_dialog_shows_title_and_message() {
    let c = ctx();
    c.all_styles_mut(|style| style.animation_time = 0.0);
    let scheme = light_scheme();
    let base = base_input();
    let message = "保存失败: 网络错误";

    // 弹窗第一帧不可见, 先空画两帧。
    let mut warm = c.run_ui(base.clone(), |ui| {
        let _ = show_save_error_dialog(ui, &scheme, message);
    });
    warm.textures_delta.clear();
    let mut out = c.run_ui(base.clone(), |ui| {
        let _ = show_save_error_dialog(ui, &scheme, message);
    });
    out.textures_delta.clear();

    let title = resolve_string("occurrence_save_error_title");
    // 两处文本都应画出来, 找不到会 panic(text_pos 自带诊断信息)。
    let _ = text_pos(&out, &title);
    let _ = text_pos(&out, message);
}

#[test]
fn clicking_confirm_returns_true_and_clears_error() {
    let c = ctx();
    c.all_styles_mut(|style| style.animation_time = 0.0);
    let scheme = light_scheme();
    let base = base_input();
    let message = "保存失败: 网络错误";

    let mut warm = c.run_ui(base.clone(), |ui| {
        let _ = show_save_error_dialog(ui, &scheme, message);
    });
    warm.textures_delta.clear();
    let confirm_label = resolve_string("ok");
    let mut opened = c.run_ui(base.clone(), |ui| {
        let _ = show_save_error_dialog(ui, &scheme, message);
    });
    opened.textures_delta.clear();
    let confirm_pos = text_pos(&opened, &confirm_label);

    let press = RawInput {
        events: vec![
            Event::PointerMoved(confirm_pos),
            Event::PointerButton {
                pos: confirm_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base.clone()
    };
    let mut mid = c.run_ui(press, |ui| {
        let _ = show_save_error_dialog(ui, &scheme, message);
    });
    mid.textures_delta.clear();

    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: confirm_pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base
    };
    let mut closed = false;
    let mut out = c.run_ui(release, |ui| {
        closed = show_save_error_dialog(ui, &scheme, message);
    });
    out.textures_delta.clear();
    assert!(closed, "点确定应返回 true, 调用点据此清空 save_error");
}

#[test]
fn clicking_outside_modal_returns_true() {
    let c = ctx();
    c.all_styles_mut(|style| style.animation_time = 0.0);
    let scheme = light_scheme();
    let base = base_input();
    let message = "保存失败: 网络错误";

    let mut warm = c.run_ui(base.clone(), |ui| {
        let _ = show_save_error_dialog(ui, &scheme, message);
    });
    warm.textures_delta.clear();
    let mut opened = c.run_ui(base.clone(), |ui| {
        let _ = show_save_error_dialog(ui, &scheme, message);
    });
    opened.textures_delta.clear();
    let modal_rect = opened
        .shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Rect(r) if r.fill == scheme.surface_container_high => Some(r.rect),
            _ => None,
        })
        .expect("保存失败弹窗应能找到外壳底色矩形");
    let outside = egui::pos2(4.0, 4.0);
    assert!(
        !modal_rect.contains(outside),
        "测试前提: (4,4) 必须在弹窗矩形 {modal_rect:?} 之外"
    );

    let press = RawInput {
        events: vec![
            Event::PointerMoved(outside),
            Event::PointerButton {
                pos: outside,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base.clone()
    };
    let mut mid = c.run_ui(press, |ui| {
        let _ = show_save_error_dialog(ui, &scheme, message);
    });
    mid.textures_delta.clear();

    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: outside,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base
    };
    let mut closed = false;
    let mut out = c.run_ui(release, |ui| {
        closed = show_save_error_dialog(ui, &scheme, message);
    });
    out.textures_delta.clear();
    assert!(closed, "点遮罩外应等同点确定, 返回 true");
}
