//! 简版单次课表单(SingleOccurrenceCourseForm)对齐安卓布局批(course-editor-
//! look): 标题去重外壳独画、卡片+颜色一节+两整宽按钮、保存中双按钮禁用
//! 且不叠加变淡、弹窗统一路径四条契约(egui 逐帧探针, 纯 CPU 无窗口)。
//! 写法照 screens_edit_paint_probe.rs。

use egui::{Color32, Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::render::edit_paint::{show_course_editor, CourseEditAction};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::edit::course_editor::{CourseEditor, InitialCourseSlot};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::time_table::DEFAULT_TIME_JSON;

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

fn text_pos(output: &egui::FullOutput, text: &str) -> Option<egui::Pos2> {
    output.shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.job.text == text => Some(t.pos + t.galley.size() / 2.0),
        _ => None,
    })
}

fn has_text(output: &egui::FullOutput, text: &str) -> bool {
    text_pos(output, text).is_some()
}

/// 空格子入口(table_id/week/day/node/step 随意取值, 只要求命中简版表单
/// 判据: initial_slot 有值且 editing_course 无值)。
fn simple_slot() -> InitialCourseSlot {
    InitialCourseSlot {
        table_id: 1,
        week: 1,
        day: 1,
        node: 1,
        step: 1,
    }
}

fn paint(
    c: &Context,
    input: RawInput,
    ed: &mut CourseEditor,
) -> (egui::FullOutput, Vec<CourseEditAction>) {
    let scheme = light_scheme();
    let mut actions = Vec::new();
    let out = c.run_ui(input, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                actions = show_course_editor(
                    ui,
                    &scheme,
                    ed,
                    true,
                    false,
                    "周一 1-2 节",
                    DEFAULT_TIME_JSON,
                    12,
                    false,
                );
            });
    });
    (out, actions)
}

/// 空画两帧(egui 布局/Area 落定)后取一帧正式画面。
fn settle(c: &Context, ed: &mut CourseEditor) -> egui::FullOutput {
    let (mut warm, _) = paint(c, base_input(), ed);
    warm.textures_delta.clear();
    let (mut out, _) = paint(c, base_input(), ed);
    out.textures_delta.clear();
    out
}

fn card_rect(out: &egui::FullOutput, fill: egui::Color32) -> egui::Rect {
    out.shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Rect(r) if r.fill == fill && r.corner_radius.nw == 28 => Some(r.rect),
            _ => None,
        })
        .expect("卡片外框应被绘制")
}

fn button_rect(out: &egui::FullOutput, fill: egui::Color32) -> egui::Rect {
    out.shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Rect(r) if r.fill == fill && (r.rect.height() - 48.0).abs() < 0.01 => {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("按钮底色矩形应被绘制")
}

/// 点击测试三帧口径: 先空画两帧(egui 布局/Area 落定), 再分别发按下与抬起
/// 两帧; 每帧结束清 textures_delta。
fn click_at(c: &Context, ed: &mut CourseEditor, pos: egui::Pos2) -> Vec<CourseEditAction> {
    let base = base_input();
    let (mut warm1, _) = paint(c, base.clone(), ed);
    warm1.textures_delta.clear();
    let (mut warm2, _) = paint(c, base.clone(), ed);
    warm2.textures_delta.clear();
    let press = RawInput {
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base.clone()
    };
    let (mut mid, _) = paint(c, press, ed);
    mid.textures_delta.clear();
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base
    };
    let (mut out, actions) = paint(c, release, ed);
    out.textures_delta.clear();
    actions
}

// ---- 一、标题去重(外壳独画, show_course_editor 不再自画) ----

#[test]
fn simple_form_has_no_occurrence_add_title_text() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, Some(simple_slot()), None, 12);
    assert!(!ed.show_full_editor, "空格子入口 = 简版表单");
    let out = settle(&c, &mut ed);
    assert!(
        !has_text(&out, &resolve_string("occurrence_add_title")),
        "简版表单不应再自画标题(标题已改由外壳独画)"
    );
}

#[test]
fn full_editor_has_no_create_course_title_text() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    assert!(ed.show_full_editor, "无 initial_slot 时走完整编辑");
    let out = settle(&c, &mut ed);
    assert!(
        !has_text(&out, &resolve_string("create_course")),
        "完整表单不应再自画标题(标题已改由外壳独画)"
    );
}

// ---- 二、卡片 + 两整宽按钮 ----

#[test]
fn simple_form_buttons_align_with_card_and_are_48_tall() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, Some(simple_slot()), None, 12);
    let out = settle(&c, &mut ed);
    let scheme = light_scheme();
    let card = card_rect(&out, scheme.surface_container);
    let save = button_rect(&out, scheme.primary);
    let more = button_rect(&out, scheme.secondary_container);
    for (label, rect) in [("保存", save), ("更多", more)] {
        assert!(
            (rect.left() - card.left()).abs() <= 1.0,
            "{label} 按钮左边应与卡片左边对齐(容差 1): 按钮={rect:?} 卡片={card:?}"
        );
        assert!(
            (rect.right() - card.right()).abs() <= 1.0,
            "{label} 按钮右边应与卡片右边对齐(容差 1): 按钮={rect:?} 卡片={card:?}"
        );
        assert!(
            (rect.height() - 48.0).abs() < 0.01,
            "{label} 按钮高应为 48, 实际 {}",
            rect.height()
        );
    }
}

// ---- 三、保存中: busy 文案 + 双按钮不可点 ----

#[test]
fn simple_form_saving_shows_busy_label_and_blocks_both_buttons() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, Some(simple_slot()), None, 12);
    ed.saving = true;
    let out = settle(&c, &mut ed);
    assert!(
        has_text(&out, &resolve_string("occurrence_busy")),
        "保存中第一个按钮应显示 occurrence_busy"
    );
    let scheme = light_scheme();
    let disabled_fill = Color32::from_rgba_unmultiplied(
        scheme.on_surface.r(),
        scheme.on_surface.g(),
        scheme.on_surface.b(),
        (0.12_f32 * 255.0).round() as u8,
    );
    let mut disabled_rects: Vec<egui::Rect> = out
        .shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Rect(r) if r.fill == disabled_fill && (r.rect.height() - 48.0).abs() < 0.01 => {
                Some(r.rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        disabled_rects.len(),
        2,
        "保存中应恰好有 2 个禁用底色、高 48 的按钮矩形: {disabled_rects:?}"
    );
    disabled_rects.sort_by(|a, b| a.top().partial_cmp(&b.top()).unwrap());
    let save = disabled_rects[0];
    let more = disabled_rects[1];
    let stale_enabled_rect = out.shapes.iter().find(|cl| match &cl.shape {
        Shape::Rect(r) => {
            (r.rect.height() - 48.0).abs() < 0.01
                && (r.fill == scheme.primary || r.fill == scheme.secondary_container)
        }
        _ => false,
    });
    assert!(
        stale_enabled_rect.is_none(),
        "保存中不应再有按启用色(primary/secondary_container)画的高 48 按钮矩形: {stale_enabled_rect:?}"
    );
    let save_actions = click_at(&c, &mut ed, save.center());
    assert!(
        save_actions.is_empty(),
        "保存中点保存按钮不应产生动作: {save_actions:?}"
    );
    let more_actions = click_at(&c, &mut ed, more.center());
    assert!(
        more_actions.is_empty(),
        "保存中点更多按钮不应产生动作: {more_actions:?}"
    );
}

// ---- 四、点「更多」产生 ShowMore ----

#[test]
fn simple_form_more_button_emits_show_more() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, Some(simple_slot()), None, 12);
    let out = settle(&c, &mut ed);
    let scheme = light_scheme();
    let more = button_rect(&out, scheme.secondary_container);
    let actions = click_at(&c, &mut ed, more.center());
    assert!(
        actions.contains(&CourseEditAction::ShowMore),
        "点更多应产生 ShowMore: {actions:?}"
    );
}

// ---- 五、简版表单里的时段颜色选择弹窗(修复轮 1 OpenBlockPicker 接线) ----

#[test]
fn simple_form_block_color_picker_opens_with_dialog_title() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, Some(simple_slot()), None, 12);
    let id = ed.blocks[0].id;
    // 组色模式下不画自定义色点, 先切到 AUTO(与安卓同口径: 打开「使用不同
    // 颜色」开关)才会画出可点的自定义色点("＋")。
    ed.set_block_color_mode(id, sleepy_core::model::course_color_mode::AUTO);
    let out = settle(&c, &mut ed);
    let pos = text_pos(&out, "＋").expect("自定义色点应画出＋占位符");
    let actions = click_at(&c, &mut ed, pos);
    assert!(
        actions.contains(&CourseEditAction::OpenBlockPicker(id)),
        "点自定义色点应产生 OpenBlockPicker: {actions:?}"
    );
    ed.open_block_picker(id);
    let out2 = settle(&c, &mut ed);
    assert!(
        has_text(&out2, &resolve_string("course_color")),
        "简版表单里打开时段颜色选择后, 画面里应出现颜色选择弹窗的标题"
    );
}
