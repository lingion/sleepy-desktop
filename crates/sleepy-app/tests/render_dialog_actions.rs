//! `render::dialog_actions` 排版/点击契约锁(egui 逐帧探针, 纯 CPU 无窗口):
//! 1. 宽度分配纯函数(不依赖界面)在横排/竖排/三键三种情况下的结果;
//! 2. 取消/第三键/确认三键各自的点击返回值;
//! 3. 保存管线对话框(`show_save_dialog`)点遮罩返回 `DialogAnswer(None)`。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::render::dialog_actions::{
    dialog_action_layout, dialog_action_required_width, show_dialog_actions, DialogActionChoice,
    DialogActionLayout, DialogActionSpec,
};
use sleepy_app::render::edit_paint::{show_save_dialog, CourseEditAction};
use sleepy_app::screens::edit::save_dialogs::Question;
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

// ---- 一、宽度分配纯函数(不依赖界面) ----

#[test]
fn layout_horizontal_when_required_fits_available() {
    // 两键必需宽 60+80=140, 间距 8, 合计 148 <= 200 → 横排按比例分权重。
    let widths = match dialog_action_layout(&[60.0, 80.0], 8.0, 200.0) {
        DialogActionLayout::Horizontal(w) => w,
        DialogActionLayout::Vertical(_) => panic!("应判定为横排"),
    };
    let row = 200.0 - 8.0;
    assert!((widths[0] - row * 60.0 / 140.0).abs() < 0.01);
    assert!((widths[1] - row * 80.0 / 140.0).abs() < 0.01);
}

#[test]
fn layout_vertical_when_required_exceeds_available() {
    // 两键必需宽 140+160=300, 间距 8, 合计 308 > 200 → 竖排整宽, 顺序不变。
    match dialog_action_layout(&[140.0, 160.0], 8.0, 200.0) {
        DialogActionLayout::Vertical(width) => assert_eq!(width, 200.0),
        DialogActionLayout::Horizontal(_) => panic!("应判定为竖排"),
    }
}

#[test]
fn layout_three_keys_horizontal_weights_sum_to_available_minus_gaps() {
    let required = [
        dialog_action_required_width("取消"),
        dialog_action_required_width("第三键"),
        dialog_action_required_width("确定"),
    ];
    let widths = match dialog_action_layout(&required, 8.0, 400.0) {
        DialogActionLayout::Horizontal(w) => w,
        DialogActionLayout::Vertical(_) => panic!("应判定为横排"),
    };
    assert_eq!(widths.len(), 3, "三键横排应各自给出一个宽度");
    let gaps = 8.0 * 2.0;
    let sum: f32 = widths.iter().sum();
    assert!(
        (sum - (400.0 - gaps)).abs() < 0.05,
        "三键宽度之和应等于可用宽减间距总和, got {sum}"
    );
}

// ---- 二、三键各自点击返回值 ----

fn paint_dialog_actions(
    c: &Context,
    input: RawInput,
    spec: &DialogActionSpec,
) -> (egui::FullOutput, Option<DialogActionChoice>) {
    let scheme = light_scheme();
    let mut clicked = None;
    let mut out = c.run_ui(input, |ui| {
        clicked = show_dialog_actions(ui, &scheme, spec, 400.0);
    });
    out.textures_delta.clear();
    (out, clicked)
}

fn three_frame_click_choice(
    c: &Context,
    base: &RawInput,
    spec: &DialogActionSpec,
    pos: egui::Pos2,
) -> Option<DialogActionChoice> {
    let _ = paint_dialog_actions(
        c,
        RawInput {
            events: vec![Event::PointerMoved(pos)],
            ..base.clone()
        },
        spec,
    );
    let _ = paint_dialog_actions(
        c,
        RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            }],
            ..base.clone()
        },
        spec,
    );
    let (_, clicked) = paint_dialog_actions(
        c,
        RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            }],
            ..base.clone()
        },
        spec,
    );
    clicked
}

#[test]
fn show_dialog_actions_each_key_click_returns_matching_choice() {
    let c = ctx();
    let base = base_input();
    let spec = DialogActionSpec {
        dismiss: Some("取消"),
        third: Some("第三键"),
        confirm: "确定",
        destructive: false,
        third_destructive: false,
    };
    // 弹窗/控件第一帧不可见(egui area/布局落定), 点击前先空画两帧。
    let _ = paint_dialog_actions(&c, base.clone(), &spec);
    let (out, _) = paint_dialog_actions(&c, base.clone(), &spec);
    let dismiss_pos = text_pos(&out, "取消");
    let third_pos = text_pos(&out, "第三键");
    let confirm_pos = text_pos(&out, "确定");

    assert_eq!(
        three_frame_click_choice(&c, &base, &spec, dismiss_pos),
        Some(DialogActionChoice::Dismiss),
        "点取消应返回 Dismiss"
    );
    assert_eq!(
        three_frame_click_choice(&c, &base, &spec, third_pos),
        Some(DialogActionChoice::Third),
        "点第三键应返回 Third"
    );
    assert_eq!(
        three_frame_click_choice(&c, &base, &spec, confirm_pos),
        Some(DialogActionChoice::Confirm),
        "点确认应返回 Confirm"
    );
}

// ---- 三、保存弹窗点遮罩取消 ----

#[test]
fn save_dialog_backdrop_click_returns_dialog_answer_none() {
    let c = ctx();
    // 关掉淡入, 第二帧就是完全不透明的 surface_container_high, 避免
    // egui::Modal 的 Area 淡入乘过不透明度, 找不到精确底色矩形。
    c.all_styles_mut(|style| style.animation_time = 0.0);
    let scheme = light_scheme();
    let q = Question {
        title: "标题".to_string(),
        message: "消息正文".to_string(),
        choices: vec!["确定".to_string()],
        destructive: false,
    };
    let base = base_input();
    // 弹窗第一帧不可见, 点击前先空画两帧。
    let mut warm = c.run_ui(base.clone(), |ui| {
        let _ = show_save_dialog(ui, &scheme, &q);
    });
    warm.textures_delta.clear();
    let mut opened = c.run_ui(base.clone(), |ui| {
        let _ = show_save_dialog(ui, &scheme, &q);
    });
    opened.textures_delta.clear();
    let modal_rect = opened
        .shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Rect(r) if r.fill == scheme.surface_container_high => Some(r.rect),
            _ => None,
        })
        .expect("保存弹窗应能找到外壳底色矩形");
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
        let _ = show_save_dialog(ui, &scheme, &q);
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
    let mut answer = None;
    let mut out = c.run_ui(release, |ui| {
        answer = show_save_dialog(ui, &scheme, &q);
    });
    out.textures_delta.clear();
    assert_eq!(
        answer,
        Some(CourseEditAction::DialogAnswer(None)),
        "点遮罩应等同「返回修改」, 得到 DialogAnswer(None)"
    );
}
