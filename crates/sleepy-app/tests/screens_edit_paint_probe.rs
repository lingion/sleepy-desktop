//! 课程编辑批修复轮 3: 绘制层发射点持久回归锁(egui 逐帧探针, 纯 CPU 无窗口)。
//! 复审记档"三处发射点无持久回归锁"收口:
//! 1. 取消钮两态×busy 门禁四格(基线 OccurrenceEditor.kt:135 两态一律 if(!busy));
//! 2. 日期行 TextEdit 粘贴整串 → 解析闸发射/拒发 SetDate;
//! 3. 周次幽灵绘制发射(initial_start_week/initial_end_week 有值才画, 新卡永不画;
//!    beeb5bd 模型锁只锁判据函数, 本文件锁绘制层真实发射路径, 不重复)。

use egui::{Context, Event, Key, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::render::edit_paint::{
    show_course_editor, show_occurrence_editor, OccurrenceEditAction,
};
use sleepy_app::screens::edit::course_editor::CourseEditor;
use sleepy_app::screens::edit::course_occurrence::CourseOccurrence;
use sleepy_app::screens::edit::occurrence_editor::OccurrenceEditor;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::time_table::DEFAULT_TIME_JSON;

fn date(s: &str) -> chrono::NaiveDate {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn editor(editing: bool, busy: bool) -> OccurrenceEditor {
    let course = Course {
        id: 7,
        table_id: 1,
        group_id: "math".into(),
        course_name: "Math".into(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        ..Course::default()
    };
    let occ = CourseOccurrence {
        course,
        source_date: date("2026-09-21"),
        display_date: date("2026-09-21"),
    };
    let table = TimeTable {
        id: 1,
        start_date: "2026-09-07".into(),
        max_week: 16,
        ..TimeTable::default()
    };
    let mut ed = OccurrenceEditor::new(occ, table, editing);
    ed.busy = busy;
    ed
}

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

/// 三帧点击(布局 → 按下 → 抬起), 返回抬起帧动作。
fn click_text(c: &Context, ed: &mut OccurrenceEditor, text: &str) -> Vec<OccurrenceEditAction> {
    let scheme = light_scheme();
    let base = base_input();
    // Window 内容首帧延迟一帧上屏(egui area 初始化), 先跑一帧初始化。
    let mut warm = c.run_ui(base.clone(), |ui| {
        show_occurrence_editor(ui, &scheme, ed);
    });
    warm.textures_delta.clear();
    let mut first = c.run_ui(base.clone(), |ui| {
        show_occurrence_editor(ui, &scheme, ed);
    });
    first.textures_delta.clear();
    let pos = text_pos(&first, text);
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
    let mut mid = c.run_ui(press, |ui| {
        show_occurrence_editor(ui, &scheme, ed);
    });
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
    let mut actions = Vec::new();
    let mut out = c.run_ui(release, |ui| {
        actions = show_occurrence_editor(ui, &scheme, ed);
    });
    out.textures_delta.clear();
    actions
}

// ---- 1. 取消钮两态×busy 四格 ----

#[test]
fn cancel_menu_idle_emits_dismiss() {
    let c = ctx();
    let mut ed = editor(false, false);
    let actions = click_text(&c, &mut ed, "取消");
    assert!(
        actions.contains(&OccurrenceEditAction::Dismiss),
        "菜单空闲点取消发 Dismiss"
    );
}

#[test]
fn cancel_menu_busy_does_not_emit_dismiss() {
    // 基线 :135 两态 dismiss 一律 if(!busy); 菜单 busy(删除确认待答)点取消不得发。
    let c = ctx();
    let mut ed = editor(false, true);
    let actions = click_text(&c, &mut ed, "取消");
    assert!(
        !actions.contains(&OccurrenceEditAction::Dismiss),
        "菜单 busy 点取消不发 Dismiss"
    );
}

#[test]
fn cancel_form_idle_emits_dismiss() {
    let c = ctx();
    let mut ed = editor(true, false);
    let actions = click_text(&c, &mut ed, "取消");
    assert!(
        actions.contains(&OccurrenceEditAction::Dismiss),
        "表单空闲点取消发 Dismiss"
    );
}

#[test]
fn cancel_form_busy_does_not_emit_dismiss() {
    let c = ctx();
    let mut ed = editor(true, true);
    let actions = click_text(&c, &mut ed, "取消");
    assert!(
        !actions.contains(&OccurrenceEditAction::Dismiss),
        "表单 busy 点取消不发 Dismiss"
    );
}

// ---- G15(修复批 B2 单元 7): 菜单态调整/删除两钮 busy 门禁 ----
// 基线 OccurrenceEditor.kt:145-152: 玻璃 DialogActionButtons confirmEnabled/
// dismissEnabled=!busy 与经典 SleepyGlassActionButton enabled=!busy 双分支均门禁。
// 桌面此前 ui.button 无 add_enabled: Adjust 在 busy 中可切表单态(无模型兜底),
// Delete 虽有 save() busy 早退兜底, 绘制层仍与基线分歧。四格锁沿取消钮先例。

#[test]
fn adjust_menu_idle_emits_adjust() {
    let c = ctx();
    let mut ed = editor(false, false);
    let actions = click_text(&c, &mut ed, "调整本次");
    assert!(
        actions.contains(&OccurrenceEditAction::Adjust),
        "菜单空闲点调整发 Adjust"
    );
}

#[test]
fn adjust_menu_busy_does_not_emit_adjust() {
    let c = ctx();
    let mut ed = editor(false, true);
    let actions = click_text(&c, &mut ed, "调整本次");
    assert!(
        !actions.contains(&OccurrenceEditAction::Adjust),
        "菜单 busy 点调整不发 Adjust"
    );
}

#[test]
fn delete_menu_idle_emits_delete() {
    let c = ctx();
    let mut ed = editor(false, false);
    let actions = click_text(&c, &mut ed, "删除本次");
    assert!(
        actions.contains(&OccurrenceEditAction::Delete),
        "菜单空闲点删除发 Delete"
    );
}

#[test]
fn delete_menu_busy_does_not_emit_delete() {
    let c = ctx();
    let mut ed = editor(false, true);
    let actions = click_text(&c, &mut ed, "删除本次");
    assert!(
        !actions.contains(&OccurrenceEditAction::Delete),
        "菜单 busy 点删除不发 Delete"
    );
}

// ---- 2. 日期行粘贴整串 → 解析闸 ----

fn paste_date(c: &Context, ed: &mut OccurrenceEditor, payload: &str) -> Vec<OccurrenceEditAction> {
    let scheme = light_scheme();
    let base = base_input();
    let mut warm = c.run_ui(base.clone(), |ui| {
        show_occurrence_editor(ui, &scheme, ed);
    });
    warm.textures_delta.clear();
    let mut first = c.run_ui(base.clone(), |ui| {
        show_occurrence_editor(ui, &scheme, ed);
    });
    first.textures_delta.clear();
    let pos = text_pos(&first, "2026-09-21");
    // 帧2: 点击聚焦日期 TextEdit。
    let focus = RawInput {
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            },
        ],
        ..base.clone()
    };
    let mut mid = c.run_ui(focus, |ui| {
        show_occurrence_editor(ui, &scheme, ed);
    });
    mid.textures_delta.clear();
    // 帧3: 全选 + 粘贴整串。
    let paste = RawInput {
        events: vec![
            // egui 全选绑定 = Key::A + modifiers.command(平台规范键, macOS=CMD)。
            Event::Key {
                key: Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            },
            Event::Key {
                key: Key::A,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            },
            Event::Paste(payload.to_owned()),
        ],
        ..base
    };
    let mut actions = Vec::new();
    let mut out = c.run_ui(paste, |ui| {
        actions = show_occurrence_editor(ui, &scheme, ed);
    });
    out.textures_delta.clear();
    actions
}

#[test]
fn date_row_paste_valid_full_string_emits_set_date() {
    let c = ctx();
    let mut ed = editor(true, false);
    let actions = paste_date(&c, &mut ed, "2026-09-23");
    assert!(
        actions.contains(&OccurrenceEditAction::SetDate(date("2026-09-23"))),
        "粘贴合法整串发射 SetDate: {actions:?}"
    );
}

#[test]
fn date_row_paste_invalid_string_does_not_emit() {
    let c = ctx();
    let mut ed = editor(true, false);
    let actions = paste_date(&c, &mut ed, "bad");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, OccurrenceEditAction::SetDate(_))),
        "非法串不发射(parse 闸): {actions:?}"
    );
}

// ---- 3. 周次幽灵绘制发射(beeb5bd 模型锁的绘制路径补锁) ----

fn paint_course_texts(ed: &mut CourseEditor) -> Vec<String> {
    let c = ctx();
    let scheme = light_scheme();
    let mut texts = Vec::new();
    let mut out = c.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(ui, &scheme, ed, true, false, "", DEFAULT_TIME_JSON, 16);
            });
    });
    out.textures_delta.clear();
    for cl in &out.shapes {
        if let Shape::Text(t) = &cl.shape {
            texts.push(t.galley.job.text.clone());
        }
    }
    texts
}

#[test]
fn week_slider_ghost_paints_only_with_initial_baseline_and_divergence() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.blocks[0].expanded = true;
    ed.blocks[0].initial_start_week = Some(3);
    ed.blocks[0].initial_end_week = Some(9);
    ed.blocks[0].start_week = 3;
    ed.blocks[0].end_week = 9;
    let texts = paint_course_texts(&mut ed);
    assert!(
        !texts.iter().any(|t| t.contains("原周次")),
        "静置(显示==基线)不画幽灵"
    );
    ed.blocks[0].end_week = 12;
    let texts = paint_course_texts(&mut ed);
    assert!(
        texts.iter().any(|t| t.contains("原周次")),
        "拖离基线绘制层必须画幽灵"
    );
}

#[test]
fn week_slider_ghost_never_paints_for_fresh_card_without_initials() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.blocks[0].expanded = true;
    assert_eq!(
        (
            ed.blocks[0].initial_start_week,
            ed.blocks[0].initial_end_week
        ),
        (None, None)
    );
    let texts = paint_course_texts(&mut ed);
    assert!(
        !texts.iter().any(|t| t.contains("原周次")),
        "新卡无原值永不画幽灵"
    );
}

/// 删表确认弹窗(DialogActionButtons 对照): 两键各点一次得到对应结果。
#[test]
fn delete_table_confirm_buttons_return_matching_answer() {
    use sleepy_app::render::edit_paint::{show_delete_table_confirm, DeleteTableAnswer};

    fn frame(c: &Context, input: RawInput) -> (egui::FullOutput, DeleteTableAnswer) {
        let scheme = light_scheme();
        let mut answer = DeleteTableAnswer::None;
        let mut out = c.run_ui(input, |ui| {
            answer = show_delete_table_confirm(ui, &scheme, "删除后不可恢复");
        });
        out.textures_delta.clear();
        (out, answer)
    }

    fn click(c: &Context, label: &str) -> DeleteTableAnswer {
        let base = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        };
        frame(c, base.clone());
        let (laid_out, _) = frame(c, base.clone());
        let pos = laid_out
            .shapes
            .iter()
            .find_map(|cl| match &cl.shape {
                Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() / 2.0),
                _ => None,
            })
            .unwrap_or_else(|| panic!("弹窗应画出 {label} 键"));
        frame(
            c,
            RawInput {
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
            },
        );
        let (_, answer) = frame(
            c,
            RawInput {
                events: vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::default(),
                }],
                ..base
            },
        );
        answer
    }

    let c1 = Context::default();
    install_fonts(&c1);
    assert!(matches!(click(&c1, "删除"), DeleteTableAnswer::Confirm));

    let c2 = Context::default();
    install_fonts(&c2);
    assert!(matches!(click(&c2, "取消"), DeleteTableAnswer::Cancel));
}
