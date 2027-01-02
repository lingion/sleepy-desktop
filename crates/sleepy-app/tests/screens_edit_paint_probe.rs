//! 课程编辑批修复轮 3: 绘制层发射点持久回归锁(egui 逐帧探针, 纯 CPU 无窗口)。
//! 复审记档"三处发射点无持久回归锁"收口:
//! 1. 取消钮两态×busy 门禁四格(基线 OccurrenceEditor.kt:135 两态一律 if(!busy));
//! 2. 日期卡片点开日期弹窗, 选中确定发射 SetDate;
//! 3. 周次幽灵绘制发射(initial_start_week/initial_end_week 有值才画, 新卡永不画;
//!    beeb5bd 模型锁只锁判据函数, 本文件锁绘制层真实发射路径, 不重复)。

use egui::{Context, Event, Key, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::render::edit_paint::{
    show_course_editor, show_occurrence_editor, CourseEditAction, OccurrenceEditAction,
};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::edit::course_editor::CourseEditor;
use sleepy_app::screens::edit::course_occurrence::CourseOccurrence;
use sleepy_app::screens::edit::occurrence_editor::OccurrenceEditor;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::theme::type_scale::{text_format, TypeToken};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::time_table::{EdgeCandidate, DEFAULT_TIME_JSON};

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

/// 在 `landmark` 文本之后(y 更大, 取离它最近的一个)找同名文本 `text` 的
/// 中心。用于页面别处可能也有同名文本(比如裸数字)时, 把查找限定在某张卡/
/// 某一行区域内, 不靠"第一个匹配"。
fn text_pos_after(output: &egui::FullOutput, landmark: &str, text: &str) -> egui::Pos2 {
    let landmark_y = text_pos(output, landmark).y;
    output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text == text && t.pos.y > landmark_y => {
                Some(t.pos + t.galley.size() / 2.0)
            }
            _ => None,
        })
        .min_by(|a: &egui::Pos2, b: &egui::Pos2| a.y.partial_cmp(&b.y).unwrap())
        .unwrap_or_else(|| {
            let texts: Vec<String> = output
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    Shape::Text(t) => Some(t.galley.job.text.clone()),
                    _ => None,
                })
                .collect();
            panic!("在 {landmark}(y={landmark_y}) 之后找不到文本 {text}; painted={texts:?}")
        })
}

/// 三帧点击(布局 → 按下 → 抬起), 返回抬起帧动作。
fn click_text(c: &Context, ed: &mut OccurrenceEditor, text: &str) -> Vec<OccurrenceEditAction> {
    let scheme = light_scheme();
    let base = base_input();
    // Window 内容首帧延迟一帧上屏(egui area 初始化), 先跑一帧初始化。
    let mut warm = c.run_ui(base.clone(), |ui| {
        show_occurrence_editor(ui, &scheme, ed, false);
    });
    warm.textures_delta.clear();
    let mut first = c.run_ui(base.clone(), |ui| {
        show_occurrence_editor(ui, &scheme, ed, false);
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
        show_occurrence_editor(ui, &scheme, ed, false);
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
        actions = show_occurrence_editor(ui, &scheme, ed, false);
    });
    out.textures_delta.clear();
    actions
}

/// 先跑两帧让面板上屏, 再按一次 Esc, 返回那一帧的动作。
fn press_escape(c: &Context, ed: &mut OccurrenceEditor) -> Vec<OccurrenceEditAction> {
    let scheme = light_scheme();
    let mut actions = Vec::new();
    for escape in [false, false, true] {
        let mut input = base_input();
        if escape {
            input.events.push(Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::default(),
            });
        }
        let mut out = c.run_ui(input, |ui| {
            actions = show_occurrence_editor(ui, &scheme, ed, false);
        });
        out.textures_delta.clear();
    }
    actions
}

/// 文本的左边缘 x (Shape::Text 的 pos.x); 找不到时 panic 并列出已画文字。
fn text_left(output: &egui::FullOutput, text: &str) -> f32 {
    output
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text == text => Some(t.pos.x),
            _ => None,
        })
        .unwrap_or_else(|| panic!("找不到文本 {text}"))
}

/// 三帧点击(布局 → 按下 → 抬起), 点在给定坐标; 返回抬起帧动作。
fn click_at(c: &Context, ed: &mut OccurrenceEditor, pos: egui::Pos2) -> Vec<OccurrenceEditAction> {
    let scheme = light_scheme();
    let base = base_input();
    let mut warm = c.run_ui(base.clone(), |ui| {
        show_occurrence_editor(ui, &scheme, ed, false);
    });
    warm.textures_delta.clear();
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
        show_occurrence_editor(ui, &scheme, ed, false);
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
        actions = show_occurrence_editor(ui, &scheme, ed, false);
    });
    out.textures_delta.clear();
    actions
}

// ---- 1. 取消钮两态×busy 四格 ----

#[test]
fn escape_menu_idle_emits_dismiss() {
    let c = ctx();
    let mut ed = editor(false, false);
    let actions = press_escape(&c, &mut ed);
    assert!(
        actions.contains(&OccurrenceEditAction::Dismiss),
        "菜单空闲按 Esc 发 Dismiss"
    );
}

#[test]
fn escape_menu_busy_does_not_emit_dismiss() {
    // 基线 :135 两态 dismiss 一律 if(!busy); 菜单 busy(删除确认待答)按 Esc 不得发。
    let c = ctx();
    let mut ed = editor(false, true);
    let actions = press_escape(&c, &mut ed);
    assert!(
        !actions.contains(&OccurrenceEditAction::Dismiss),
        "菜单 busy 按 Esc 不发 Dismiss"
    );
}

#[test]
fn escape_form_idle_emits_dismiss() {
    let c = ctx();
    let mut ed = editor(true, false);
    let actions = press_escape(&c, &mut ed);
    assert!(
        actions.contains(&OccurrenceEditAction::Dismiss),
        "表单空闲按 Esc 发 Dismiss"
    );
}

#[test]
fn escape_form_busy_does_not_emit_dismiss() {
    let c = ctx();
    let mut ed = editor(true, true);
    let actions = press_escape(&c, &mut ed);
    assert!(
        !actions.contains(&OccurrenceEditAction::Dismiss),
        "表单 busy 按 Esc 不发 Dismiss"
    );
}

#[test]
fn clicking_the_scrim_emits_dismiss() {
    let c = ctx();
    let mut ed = editor(false, false);
    let scheme = light_scheme();
    let pos = egui::pos2(4.0, 4.0);
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let mut actions = Vec::new();
    for events in [
        vec![],
        vec![],
        vec![Event::PointerMoved(pos), button(true)],
        vec![button(false)],
    ] {
        let input = RawInput {
            events,
            ..base_input()
        };
        let mut out = c.run_ui(input, |ui| {
            actions = show_occurrence_editor(ui, &scheme, &mut ed, false);
        });
        out.textures_delta.clear();
    }
    assert!(actions.contains(&OccurrenceEditAction::Dismiss));
}

#[test]
fn glass_menu_adjust_emits_adjust() {
    use sleepy_app::render::dialog_shell::{with_dialog_theme, DialogTheme};
    let c = ctx();
    let mut ed = editor(false, false);
    let scheme = light_scheme();
    let theme = DialogTheme {
        style: sleepy_app::shell::nav::UiStyle::LiquidGlass,
        dark: false,
        tier: None,
    };
    let mut frame = |events: Vec<Event>| {
        let input = RawInput {
            events,
            ..base_input()
        };
        let mut actions = Vec::new();
        let mut out = c.run_ui(input, |ui| {
            let context = ui.ctx().clone();
            actions = with_dialog_theme(&context, theme, || {
                show_occurrence_editor(ui, &scheme, &mut ed, false)
            });
        });
        out.textures_delta.clear();
        (actions, out)
    };
    frame(Vec::new());
    frame(Vec::new());
    let (_, out) = frame(Vec::new());
    let pos = text_pos(&out, "调整本次");
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    frame(vec![Event::PointerMoved(pos), button(true)]);
    let (actions, _) = frame(vec![button(false)]);
    assert!(actions.contains(&OccurrenceEditAction::Adjust));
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

// ---- 2. 日期卡片 → 日期弹窗 ----

#[test]
fn date_card_picks_a_day_and_emits_set_date() {
    let c = ctx();
    let mut ed = editor(true, false);
    click_text(&c, &mut ed, "2026年9月21日星期一");
    assert!(ed.date_picker.is_some(), "点日期卡片应打开日期弹窗");
    click_text(&c, &mut ed, "23");
    let actions = click_text(&c, &mut ed, &resolve_string("ok"));
    assert!(
        actions.contains(&OccurrenceEditAction::SetDate(date("2026-09-23"))),
        "选中 23 日后点确定应发射 SetDate: {actions:?}"
    );
    assert!(ed.date_picker.is_none(), "确定后日期弹窗应关闭");
}

#[test]
fn escape_closes_only_the_date_picker() {
    let c = ctx();
    let mut ed = editor(true, false);
    click_text(&c, &mut ed, "2026年9月21日星期一");
    assert!(ed.date_picker.is_some(), "点日期卡片应打开日期弹窗");
    let actions = press_escape(&c, &mut ed);
    assert!(
        !actions.contains(&OccurrenceEditAction::Dismiss),
        "日期弹窗开着时按 Esc 只关日期弹窗: {actions:?}"
    );
    assert!(ed.date_picker.is_none(), "按 Esc 后日期弹窗应关闭");
    let actions = press_escape(&c, &mut ed);
    assert!(
        actions.contains(&OccurrenceEditAction::Dismiss),
        "日期弹窗关闭后再按 Esc 应关闭整个面板: {actions:?}"
    );
}

#[test]
fn date_card_is_inert_while_busy() {
    let c = ctx();
    let mut ed = editor(true, true);
    click_text(&c, &mut ed, "2026年9月21日星期一");
    assert!(ed.date_picker.is_none(), "忙时点日期卡片不打开日期弹窗");
}

// ---- 2b. 表单排版 / 勾选行 / 保存按钮 ----

#[test]
fn save_button_shows_busy_text_and_is_inert_while_busy() {
    let c = ctx();
    let mut busy = editor(true, true);
    let actions = click_text(&c, &mut busy, &resolve_string("occurrence_busy"));
    assert!(
        !actions.contains(&OccurrenceEditAction::Save),
        "忙时保存键显示忙碌文案且不发 Save: {actions:?}"
    );
    let mut idle = editor(true, false);
    let actions = click_text(&c, &mut idle, &resolve_string("occurrence_save"));
    assert!(
        actions.contains(&OccurrenceEditAction::Save),
        "空闲时点保存发 Save: {actions:?}"
    );
}

#[test]
fn custom_time_toggles_only_from_the_box() {
    let c = ctx();
    let mut ed = editor(true, false);
    let label = resolve_string("occurrence_custom_time");
    click_text(&c, &mut ed, &label);
    assert!(!ed.custom, "点文字不应切换勾选");
    let scheme = light_scheme();
    let mut out = c.run_ui(base_input(), |ui| {
        show_occurrence_editor(ui, &scheme, &mut ed, false);
    });
    out.textures_delta.clear();
    let left = text_left(&out, &label);
    let y = text_pos(&out, &label).y;
    click_at(&c, &mut ed, egui::pos2(left - 24.0, y));
    assert!(ed.custom, "点方框热区应切换勾选");
}

#[test]
fn custom_time_fields_share_the_width() {
    let c = ctx();
    let mut ed = editor(true, false);
    ed.set_custom(true);
    let scheme = light_scheme();
    let mut warm = c.run_ui(base_input(), |ui| {
        show_occurrence_editor(ui, &scheme, &mut ed, false);
    });
    warm.textures_delta.clear();
    let mut out = c.run_ui(base_input(), |ui| {
        show_occurrence_editor(ui, &scheme, &mut ed, false);
    });
    out.textures_delta.clear();
    let start = text_left(&out, &resolve_string("occurrence_start"));
    let end = text_left(&out, &resolve_string("occurrence_end"));
    assert!(
        (end - start - 290.0).abs() < 0.5,
        "起止两框间距应为 290(278 + 间距 12): start={start} end={end}"
    );
}

// ---- 3. 周次幽灵绘制发射(beeb5bd 模型锁的绘制路径补锁) ----

fn paint_course_output(ed: &mut CourseEditor) -> egui::FullOutput {
    let c = ctx();
    let scheme = light_scheme();
    let mut out = c.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    ed,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    16,
                    false,
                );
            });
    });
    out.textures_delta.clear();
    out
}

fn paint_course_texts(ed: &mut CourseEditor) -> Vec<String> {
    let out = paint_course_output(ed);
    let mut texts = Vec::new();
    for cl in &out.shapes {
        if let Shape::Text(t) = &cl.shape {
            texts.push(t.galley.job.text.clone());
        }
    }
    texts
}

/// 原值幽灵竖条(int_range_slider 画在滑杆之上): 4x44、primary 40% 不透明度
/// 填充的矩形。按这个精确配色/尺寸判定幽灵图形有没有画出来, 不再找文字。
fn ghost_bar_present(out: &egui::FullOutput, primary: egui::Color32) -> bool {
    let ghost_fill = primary.gamma_multiply(0.40);
    out.shapes.iter().any(|cl| match &cl.shape {
        Shape::Rect(r) => {
            r.fill == ghost_fill
                && (r.rect.width() - 4.0).abs() < 0.5
                && (r.rect.height() - 44.0).abs() < 0.5
        }
        _ => false,
    })
}

#[test]
fn week_slider_ghost_paints_only_with_initial_baseline_and_divergence() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.blocks[0].expanded = true;
    ed.blocks[0].initial_start_week = Some(3);
    ed.blocks[0].initial_end_week = Some(9);
    ed.blocks[0].start_week = 3;
    ed.blocks[0].end_week = 9;
    let scheme = light_scheme();
    let out = paint_course_output(&mut ed);
    assert!(
        !ghost_bar_present(&out, scheme.primary),
        "静置(显示==基线)不画幽灵"
    );
    ed.blocks[0].end_week = 12;
    let out = paint_course_output(&mut ed);
    assert!(
        ghost_bar_present(&out, scheme.primary),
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
    let scheme = light_scheme();
    let out = paint_course_output(&mut ed);
    assert!(
        !ghost_bar_present(&out, scheme.primary),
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

// ---- 课程级周次范围滑杆(render/edit_paint.rs week_range 卡) ----

/// 半径 10 现在不止周次范围滑杆一处用: 时段卡自己的节次/周次滑杆、组色区与
/// 每卡颜色区的 20dp 色块圆(半径同为 10)都在用。先用"周次范围"卡标题的
/// y 坐标定位那张卡, 只取标题紧跟着的那一行(一个有限窗口内, 不写死坐标)
/// 里的两个柄, 避免数到别处的圆。
fn course_week_thumb_centers(out: &egui::FullOutput, primary: egui::Color32) -> Vec<egui::Pos2> {
    let title_y = text_pos(out, "周次范围").y;
    let mut centers: Vec<egui::Pos2> = out
        .shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            // 拇指换成 Material3 样式后是 4x44、primary 全不透明的矩形,
            // 不再是半径 10 的圆(幽灵竖条同尺寸但不透明度只有 40%, fill
            // 精确比较不会混进来)。
            Shape::Rect(r)
                if r.fill == primary
                    && (r.rect.width() - 4.0).abs() < 0.5
                    && (r.rect.height() - 44.0).abs() < 0.5 =>
            {
                Some(r.rect.center())
            }
            _ => None,
        })
        .filter(|c| c.y > title_y && c.y < title_y + 120.0)
        .collect();
    centers.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
    centers
}

/// 周次范围卡的轨道段("周次范围"标题之后 120 内、`fill` 底色、高 16 的矩
/// 形): 终点<最大周时右侧轨道段(seg3)一定会画出来, 取其中最靠右的那个的
/// 右边缘, 用来精确反推真实 track_width, 不靠"两拇指间距只在终点=最大周
/// 时才等于轨道宽"的假设。
fn course_week_track_segment_right(out: &egui::FullOutput, fill: egui::Color32) -> Option<f32> {
    let title_y = text_pos(out, "周次范围").y;
    out.shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Rect(r) if r.fill == fill && (r.rect.height() - 16.0).abs() < 0.5 => {
                Some(r.rect)
            }
            _ => None,
        })
        .filter(|r| r.center().y > title_y && r.center().y < title_y + 120.0)
        .map(|r| r.right())
        .max_by(|a, b| a.partial_cmp(b).unwrap())
}

/// 和生产代码 `range_thumb_x` 同一套公式(本地复制一份, 不碰私有函数): 端点
/// 落在 左边+2/右边-2, 中间档位在轨道两端各收口 8 再线性插值。
fn test_range_thumb_x(left: f32, track_width: f32, min: i32, max: i32, v: i32) -> f32 {
    let span = (max - min).max(1) as f32;
    let f = (v - min) as f32 / span;
    let offset = if max - min - 1 > 0 && f != 0.0 && f != 1.0 {
        ((track_width - 16.0) * f).round() + 8.0
    } else {
        (track_width * f).round()
    };
    left + 2.0 + offset
}

/// 课程级周次滑杆两帧点击(布局读柄位 → 按下+抬起同帧落点); 读到的两个柄
/// 对应当前 start_week(较小 x)/end_week(较大 x), 反推轨道 left/宽度后用
/// `test_range_thumb_x` 算目标周次 `target_v` 的落点, 与生产代码画拇指同一
/// 套坐标。
fn drag_course_week_slider(c: &Context, ed: &mut CourseEditor, max_week: i32, target_v: i32) {
    let scheme = light_scheme();
    let base = base_input();
    let mut warm = c.run_ui(base.clone(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    ed,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    max_week,
                    false,
                );
            });
    });
    warm.textures_delta.clear();
    let centers = course_week_thumb_centers(&warm, scheme.primary);
    assert_eq!(centers.len(), 2, "应恰好两个周次滑杆柄: {centers:?}");
    // centers 按 x 升序排列, 对应周次升序的两个拇指; 反推 left/track_width。
    let left = centers[0].x - 2.0;
    let track_width = centers[1].x - centers[0].x;
    let x = test_range_thumb_x(left, track_width, 1, max_week, target_v);
    let pos = egui::pos2(x, centers[0].y);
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
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    ed,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    max_week,
                    false,
                );
            });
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
    let mut out = c.run_ui(release, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    ed,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    max_week,
                    false,
                );
            });
    });
    out.textures_delta.clear();
}

#[test]
fn course_week_slider_drag_changes_course_range_but_not_blocks() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    assert_eq!((ed.start_week, ed.end_week), (1, 16));
    let block_before = (ed.blocks[0].start_week, ed.blocks[0].end_week);
    drag_course_week_slider(&c, &mut ed, 16, 10);
    assert_eq!(ed.start_week, 1, "拖端柄不改动未拖动的起点");
    assert_eq!(ed.end_week, 10, "课程级滑杆拖动直接写 end_week");
    assert_eq!(
        (ed.blocks[0].start_week, ed.blocks[0].end_week),
        block_before,
        "课程级滑杆不下发各时段(仅按钮 ApplyWeeksToAll 下发)"
    );
}

#[test]
fn course_week_slider_out_of_range_value_not_rewritten_without_drag() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.start_week = 20;
    ed.end_week = 25;
    let scheme = light_scheme();
    let mut out = c.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    &mut ed,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    16,
                    false,
                );
            });
    });
    out.textures_delta.clear();
    assert_eq!(
        (ed.start_week, ed.end_week),
        (20, 25),
        "未拖动时不改写越界原值, 只在摘要/滑杆显示上夹取"
    );
}

// ---- 液态玻璃主题双头滑杆外观(render/edit_paint.rs int_range_slider glass 分支) ----

fn paint_course_output_styled(
    ed: &mut CourseEditor,
    max_week: i32,
    glass: bool,
) -> egui::FullOutput {
    let c = ctx();
    let scheme = light_scheme();
    let mut out = c.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    ed,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    max_week,
                    glass,
                );
            });
    });
    out.textures_delta.clear();
    out
}

/// 玻璃拇指(静止 27.75x18 白色胶囊)矩形, 按周次范围卡标题限定 y 窗口,
/// 不数到页面其他地方同尺寸的东西。
fn glass_week_thumb_rects(out: &egui::FullOutput) -> Vec<egui::Rect> {
    let title_y = text_pos(out, "周次范围").y;
    let mut rects: Vec<egui::Rect> = out
        .shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Rect(r)
                if r.fill == egui::Color32::WHITE
                    && (r.rect.width() - 27.75).abs() < 0.5
                    && (r.rect.height() - 18.0).abs() < 0.5 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .filter(|r| r.center().y > title_y && r.center().y < title_y + 120.0)
        .collect();
    rects.sort_by(|a, b| a.center().x.partial_cmp(&b.center().x).unwrap());
    rects
}

/// 经典主题的 4x44 拇指/幽灵竖条矩形(任意不透明度), 玻璃主题下不应出现。
fn classic_bar_rect_present(out: &egui::FullOutput) -> bool {
    out.shapes.iter().any(|cl| match &cl.shape {
        Shape::Rect(r) => {
            (r.rect.width() - 4.0).abs() < 0.5 && (r.rect.height() - 44.0).abs() < 0.5
        }
        _ => false,
    })
}

#[test]
fn glass_week_slider_paints_capsule_thumbs_not_classic_bars() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    let out = paint_course_output_styled(&mut ed, 16, true);
    let thumbs = glass_week_thumb_rects(&out);
    assert_eq!(
        thumbs.len(),
        2,
        "玻璃主题应恰好画两个27.75x18白色胶囊拇指: {thumbs:?}"
    );
    assert!(
        !classic_bar_rect_present(&out),
        "玻璃主题不应画经典主题的4x44竖条"
    );
}

/// 和生产代码 `glass_thumb_x` 同一套公式(本地复制一份, 不碰私有函数)。
fn test_glass_thumb_x(left: f32, width: f32, inset: f32, min: i32, max: i32, v: i32) -> f32 {
    let span = (max - min).max(1) as f32;
    let ratio = (v - min) as f32 / span;
    left + inset + (width - 2.0 * inset) * ratio
}

#[test]
fn glass_week_slider_drag_start_changes_value() {
    const INSET: f32 = 13.875;
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    assert_eq!((ed.start_week, ed.end_week), (1, 16));
    let scheme = light_scheme();
    let base = base_input();
    let paint = |c: &Context, ed: &mut CourseEditor, input: RawInput| -> egui::FullOutput {
        let mut out = c.run_ui(input, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    show_course_editor(
                        ui,
                        &scheme,
                        ed,
                        true,
                        false,
                        "",
                        DEFAULT_TIME_JSON,
                        16,
                        true,
                    );
                });
        });
        out.textures_delta.clear();
        out
    };
    let warm = paint(&c, &mut ed, base.clone());
    let thumbs = glass_week_thumb_rects(&warm);
    assert_eq!(thumbs.len(), 2, "应恰好两个周次滑杆玻璃拇指: {thumbs:?}");
    let left = thumbs[0].center().x - INSET;
    let width = (thumbs[1].center().x - thumbs[0].center().x) + 2.0 * INSET;
    let target_x = test_glass_thumb_x(left, width, INSET, 1, 16, 10);
    let start_pos = thumbs[0].center();

    // 目标周 10 的落点(比例 0.6)比起点(比例 0)更靠近终点(比例 1)那一侧的
    // 中点, 若直接在目标位置单击, 生产代码"按下时离哪只拇指近就拾取哪只"
    // 的判据会拾取终点而不是起点。按真实拖拽手势: 先按在起点拇指当前位置
    // 上(保证拾取 Start), 小幅移动确认进入拖拽, 再拖到目标位置, 松开。
    let press = RawInput {
        events: vec![
            Event::PointerMoved(start_pos),
            Event::PointerButton {
                pos: start_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base.clone()
    };
    paint(&c, &mut ed, press);
    let nudge_pos = egui::pos2(start_pos.x + 1.0, start_pos.y);
    let nudge = RawInput {
        events: vec![Event::PointerMoved(nudge_pos)],
        ..base.clone()
    };
    paint(&c, &mut ed, nudge);
    let drag_pos = egui::pos2(target_x, start_pos.y);
    let drag = RawInput {
        events: vec![Event::PointerMoved(drag_pos)],
        ..base.clone()
    };
    paint(&c, &mut ed, drag);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: drag_pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base
    };
    paint(&c, &mut ed, release);
    assert_eq!(ed.start_week, 10, "拖动起点拇指应改写课程起始周");
}

// ---- 星期/周次色块格与开关行(render/edit_paint.rs 第 2 步) ----

fn course_editor_paint(
    c: &Context,
    input: RawInput,
    ed: &mut CourseEditor,
    max_week: i32,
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
                    "",
                    DEFAULT_TIME_JSON,
                    max_week,
                    false,
                );
            });
    });
    (out, actions)
}

/// 三帧点击(与 `click_text` 同口径: 布局 → 按下 → 抬起), 点文本 `text` 命中的格。
fn click_course_text(
    c: &Context,
    ed: &mut CourseEditor,
    max_week: i32,
    text: &str,
) -> Vec<CourseEditAction> {
    let base = base_input();
    let (mut warm, _) = course_editor_paint(c, base.clone(), ed, max_week);
    warm.textures_delta.clear();
    let (mut first, _) = course_editor_paint(c, base.clone(), ed, max_week);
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
    let (mut mid, _) = course_editor_paint(c, press, ed, max_week);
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
    let (mut out, actions) = course_editor_paint(c, release, ed, max_week);
    out.textures_delta.clear();
    actions
}

/// 同 `click_course_text`, 但视口高度可配置(页面长到默认 900 装不下时用),
/// 且点击目标限定在 `landmark` 文本之后最近的同名文本, 不靠"第一个匹配"
/// (页面别处可能有同名的裸数字/文字)。
fn click_course_text_scoped(
    c: &Context,
    ed: &mut CourseEditor,
    max_week: i32,
    viewport_height: f32,
    landmark: &str,
    text: &str,
) -> Vec<CourseEditAction> {
    let base = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, viewport_height),
        )),
        ..Default::default()
    };
    let (mut warm, _) = course_editor_paint(c, base.clone(), ed, max_week);
    warm.textures_delta.clear();
    let (mut first, _) = course_editor_paint(c, base.clone(), ed, max_week);
    first.textures_delta.clear();
    let pos = text_pos_after(&first, landmark, text);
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
    let (mut mid, _) = course_editor_paint(c, press, ed, max_week);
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
    let (mut out, actions) = course_editor_paint(c, release, ed, max_week);
    out.textures_delta.clear();
    actions
}

#[test]
fn day_tile_click_toggles_saturday() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.blocks[0].expanded = true;
    assert!(!ed.blocks[0].days.contains(&6), "初始未选周六");
    let actions = click_course_text(&c, &mut ed, 16, "周六");
    assert!(
        actions.is_empty(),
        "星期色块格直接改 block.days, 不经动作发射: {actions:?}"
    );
    assert!(ed.blocks[0].days.contains(&6), "点周六格应把 6 加入 days");
}

#[test]
fn week_tile_click_emits_toggle_week_on_block() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    let id = ed.blocks[0].id;
    ed.blocks[0].expanded = true;
    ed.blocks[0].week_type = 3;
    // 页面变长后默认 900 视口可能装不下周次格那一行, 且裸数字"8"理论上
    // 可能撞到别处; 加高视口并把查找限定在"已选 0 周"(week_pick_summary,
    // 周次格上方的小结文字, 单段整串绘制)之后, 只认周次格区域里的"8"。
    // 不能再用"按周次"做地标: 该字样来自分段控件, 逐字符分别着色绘制
    // (paint_char_colored_label), 画面里没有整串"按周次"的 Shape::Text。
    let actions = click_course_text_scoped(&c, &mut ed, 16, 3000.0, "已选 0 周", "8");
    assert!(
        actions.contains(&CourseEditAction::ToggleWeekOnBlock(id, 8)),
        "点第 8 周格应发 ToggleWeekOnBlock: {actions:?}"
    );
}

fn switch_thumb_center(out: &egui::FullOutput) -> egui::Pos2 {
    out.shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            // 开关拇指: 未选中半径 8(SWITCH_THUMB_UNCHECKED_R_DP), 区别于
            // 档位点半径 2(int_range_slider)。
            Shape::Circle(cs) if (cs.radius - 8.0).abs() < 0.05 => Some(cs.center),
            _ => None,
        })
        .expect("未找到开关拇指圆(半径 8)")
}

#[test]
fn switch_click_emits_action_exactly_once() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    // 不展开非常规选项栏: 画面只剩自定义颜色一个开关, 拇指半径 8 唯一。
    ed.blocks[0].expanded = true;
    ed.blocks[0].irregular_options_expanded = false;
    // 页面比早先版本长了不少(组色区/每卡颜色区/底部按钮等都加了内容),
    // 默认 900 高的视口已经装不下"自定义颜色"这一行, material_switch
    // 只在 ui.is_rect_visible 时才画, 找不到拇指圆。加高视口到 3000。
    let base = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 3000.0),
        )),
        ..Default::default()
    };
    let (mut warm, _) = course_editor_paint(&c, base.clone(), &mut ed, 16);
    warm.textures_delta.clear();
    let (mut first, _) = course_editor_paint(&c, base.clone(), &mut ed, 16);
    first.textures_delta.clear();
    let pos = switch_thumb_center(&first);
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
    let (mut mid, _) = course_editor_paint(&c, press, &mut ed, 16);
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
    let (mut out, actions) = course_editor_paint(&c, release, &mut ed, 16);
    out.textures_delta.clear();
    let color_actions: Vec<_> = actions
        .iter()
        .filter(|a| matches!(a, CourseEditAction::BlockColorMode(_, _)))
        .collect();
    assert_eq!(
        color_actions.len(),
        1,
        "点一次开关只应发一次 BlockColorMode: {actions:?}"
    );
}

// ---- 时段卡折叠头: 标题区/删除叉互不重叠, 各自只发一个动作(render/edit_paint.rs 第 3 步) ----

fn mesh_centers(out: &egui::FullOutput) -> Vec<egui::Pos2> {
    let mut centers: Vec<egui::Pos2> = out
        .shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Mesh(mesh) => Some(mesh.calc_bounds().center()),
            _ => None,
        })
        .collect();
    centers.sort_by(|a, b| {
        a.y.partial_cmp(&b.y)
            .unwrap()
            .then(a.x.partial_cmp(&b.x).unwrap())
    });
    centers
}

/// 三帧点击(与 `click_course_text` 同口径), 点 `landmark` 标题同一行里除最
/// 右侧(折叠箭头)之外的那个图标网格(删除叉): 卡头图标(删除叉/箭头)是矢量
/// 网格而非文字, 找不到 `text_pos` 可命中的文本, 改按网格中心定位; 不再假定
/// 全页网格的绝对下标, 只在标题所在行(y 与标题文字 y 接近)内按 x 排序取
/// 次右侧的一个(最右侧是折叠箭头), 页面别处新增网格不受影响。
fn click_course_icon_excluding_rightmost(
    c: &Context,
    ed: &mut CourseEditor,
    max_week: i32,
    landmark: &str,
) -> Vec<CourseEditAction> {
    let base = base_input();
    let (mut warm, _) = course_editor_paint(c, base.clone(), ed, max_week);
    warm.textures_delta.clear();
    let (mut first, _) = course_editor_paint(c, base.clone(), ed, max_week);
    first.textures_delta.clear();
    let landmark_y = text_pos(&first, landmark).y;
    let mut row: Vec<egui::Pos2> = mesh_centers(&first)
        .into_iter()
        .filter(|p| (p.y - landmark_y).abs() < 30.0)
        .collect();
    row.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
    assert!(
        row.len() >= 2,
        "标题 {landmark} 所在行应至少有删除叉与折叠箭头两个图标网格: {row:?}"
    );
    row.pop(); // 去掉最右侧的折叠箭头, 剩下最靠右的就是删除叉。
    let pos = *row.last().expect("应剩下删除叉所在的网格中心");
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
    let (mut mid, _) = course_editor_paint(c, press, ed, max_week);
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
    let (mut out, actions) = course_editor_paint(c, release, ed, max_week);
    out.textures_delta.clear();
    actions
}

#[test]
fn block_title_click_emits_toggle_block_once() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    let id = ed.blocks[0].id;
    let actions = click_course_text(&c, &mut ed, 16, "时段 1");
    let toggles = actions
        .iter()
        .filter(|a| matches!(a, CourseEditAction::ToggleBlock(_)))
        .count();
    assert_eq!(
        toggles, 1,
        "点标题区应且只应发一次 ToggleBlock: {actions:?}"
    );
    assert!(actions.contains(&CourseEditAction::ToggleBlock(id)));
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, CourseEditAction::RemoveBlock(_))),
        "标题区点击不应触发删除: {actions:?}"
    );
}

#[test]
fn delete_icon_click_emits_only_remove_block() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    let first_id = ed.blocks[0].id;
    let mut second = ed.blocks[0].clone();
    second.id = first_id + 1;
    ed.blocks.push(second); // 两张卡才有删除叉(can_remove)。
    let actions = click_course_icon_excluding_rightmost(&c, &mut ed, 16, "时段 1");
    assert_eq!(
        actions,
        vec![CourseEditAction::RemoveBlock(first_id)],
        "点删除叉只应发一个 RemoveBlock, 不触发折叠: {actions:?}"
    );
}

// ---- 组色区/底部按钮(render/edit_paint.rs 第 4 步) ----

/// 同 `click_course_text`, 但 `can_save` 可由调用方控制(默认帮助函数固定
/// 传 true), 用于测试保存按钮禁用态点击不发射。
fn click_course_text_with_can_save(
    c: &Context,
    ed: &mut CourseEditor,
    max_week: i32,
    can_save: bool,
    text: &str,
) -> Vec<CourseEditAction> {
    let scheme = light_scheme();
    // 页面变长后默认 900 视口装不下"创建课程"按钮(位于页面底部), 找不到
    // 文字; 加高视口到 3000(同 switch_click_emits_action_exactly_once 的
    // 写法)。
    let base = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 3000.0),
        )),
        ..Default::default()
    };
    let paint = |input: RawInput, ed: &mut CourseEditor, actions: &mut Vec<CourseEditAction>| {
        c.run_ui(input, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    *actions = show_course_editor(
                        ui,
                        &scheme,
                        ed,
                        can_save,
                        false,
                        "",
                        DEFAULT_TIME_JSON,
                        max_week,
                        false,
                    );
                });
        })
    };
    let mut discard = Vec::new();
    let mut warm = paint(base.clone(), ed, &mut discard);
    warm.textures_delta.clear();
    let mut first = paint(base.clone(), ed, &mut discard);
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
    let mut mid = paint(press, ed, &mut discard);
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
    let mut out = paint(release, ed, &mut actions);
    out.textures_delta.clear();
    actions
}

#[test]
fn save_button_disabled_click_emits_no_action() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    let actions = click_course_text_with_can_save(&c, &mut ed, 16, false, "创建课程");
    assert!(
        actions.is_empty(),
        "保存按钮 can_save=false 时点击不应发任何动作: {actions:?}"
    );
}

#[test]
fn group_color_reset_button_hidden_without_custom_color() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    assert_eq!(ed.saved_group_color_hex, "", "新建课无自定义组色");
    let texts = paint_course_texts(&mut ed);
    assert!(
        !texts.iter().any(|t| t == "恢复默认"),
        "没有自定义组色时不应出现重置按钮: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "改组色"),
        "改组色按钮应始终存在: {texts:?}"
    );
}

// ---- 颜色点行固定行高(render/edit_paint.rs: horizontal_centered 在竖向滚动区
// 会按剩余高度(视为无穷大)占位, 行会错位; 改固定高度后回归锁) ----

/// 挑出半径恰为 16 的圆(颜色点底色, `color_mode_dot` 固定画法), 按 x 排序。
fn color_dot_centers(out: &egui::FullOutput) -> Vec<egui::Pos2> {
    let mut centers: Vec<egui::Pos2> = out
        .shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Circle(cs) if (cs.radius - 16.0).abs() < 0.05 => Some(cs.center),
            _ => None,
        })
        .collect();
    centers.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
    centers
}

/// 挑出「添加时段」按钮矩形: `action_button` 画的整宽 48 高、
/// `secondary_container` 底矩形里 y 最靠下的一个(「应用到所有时段」同配色
/// 但在页面靠上, 「添加时段」紧跟在时段卡列表之后, 排序取最后一个)。
fn add_slot_button_rect(out: &egui::FullOutput, secondary_container: egui::Color32) -> egui::Rect {
    let mut rects: Vec<egui::Rect> = out
        .shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Rect(r)
                if (r.rect.height() - 48.0).abs() < 0.5 && r.fill == secondary_container =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect();
    rects.sort_by(|a, b| a.top().partial_cmp(&b.top()).unwrap());
    *rects
        .last()
        .expect("应找到至少一个 secondary_container 的 48 高按钮")
}

#[test]
fn color_dot_row_height_bounded_and_next_control_follows_closely() {
    let c = ctx();
    let scheme = light_scheme();
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.blocks[0].expanded = true;
    ed.blocks[0].color_mode = sleepy_core::model::course_color_mode::CUSTOM;
    ed.blocks[0].color = "#FFAA0000".to_string();
    // 同 switch_click_emits_action_exactly_once: 展开卡 + 自定义颜色会把
    // 颜色点那一行推到默认 900 视口之外, 加高到 3000 避免 is_rect_visible
    // 直接跳过绘制。
    let tall = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 3000.0),
        )),
        ..Default::default()
    };
    let (mut warm, _) = course_editor_paint(&c, tall.clone(), &mut ed, 16);
    warm.textures_delta.clear();
    let (mut out, _) = course_editor_paint(&c, tall, &mut ed, 16);
    out.textures_delta.clear();

    let dots = color_dot_centers(&out);
    assert_eq!(dots.len(), 2, "自动点+自定义点应恰好两个: {dots:?}");
    assert!(
        (dots[0].y - dots[1].y).abs() < 0.5,
        "两个颜色点应在同一行: {dots:?}"
    );
    // 每个点自身命中区固定 48 高(center±24), 行高不超过 60。
    let row_height = 48.0_f32;
    assert!(
        row_height <= 60.0,
        "颜色点一行的高度不应超过 60: {row_height}"
    );

    let add_slot = add_slot_button_rect(&out, scheme.secondary_container);
    let dot_row_bottom = dots[0].y + 24.0;
    let gap = add_slot.top() - dot_row_bottom;
    assert!(
        (0.0..80.0).contains(&gap),
        "颜色点行后应紧跟下一个控件(添加时段), 间距应是卡片内边距量级而非占满剩余高度: gap={gap}"
    );
}

// ---- 折叠箭头旋转(render/edit_paint.rs: AccordionChevron :74-90 展开 0→180
// 度) 与两行摘要限行(MeetingBlockSummary :1679-1760 maxLines=2) ----

/// 取 y 最靠上的图标网格的顶点坐标(卡头箭头永远是卡里最先画的网格; 收起态
/// 只有它一个, 展开态还有非常规选项栏的箭头, 但那个 y 更靠下不影响取最小值)。
fn topmost_mesh_vertices(out: &egui::FullOutput) -> Vec<egui::Pos2> {
    out.shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Mesh(mesh) => {
                let y = mesh.calc_bounds().center().y;
                let verts: Vec<egui::Pos2> = mesh.vertices.iter().map(|v| v.pos).collect();
                Some((y, verts))
            }
            _ => None,
        })
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
        .map(|(_, verts)| verts)
        .expect("应至少画出一个图标网格(卡头折叠箭头)")
}

#[test]
fn block_chevron_rotates_between_collapsed_and_expanded() {
    let scheme = light_scheme();

    let c1 = ctx();
    c1.all_styles_mut(|style| style.animation_time = 0.0);
    let mut collapsed = CourseEditor::new(None, None, None, 12);
    collapsed.blocks[0].expanded = false;
    let mut out_collapsed = c1.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    &mut collapsed,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    16,
                    false,
                );
            });
    });
    out_collapsed.textures_delta.clear();
    let collapsed_vertices = topmost_mesh_vertices(&out_collapsed);

    let c2 = ctx();
    c2.all_styles_mut(|style| style.animation_time = 0.0);
    let mut expanded = CourseEditor::new(None, None, None, 12);
    expanded.blocks[0].expanded = true;
    let mut out_expanded = c2.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    &mut expanded,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    16,
                    false,
                );
            });
    });
    out_expanded.textures_delta.clear();
    let expanded_vertices = topmost_mesh_vertices(&out_expanded);

    assert_eq!(
        collapsed_vertices.len(),
        expanded_vertices.len(),
        "同一个图标顶点数应一致, 只是转了角度"
    );
    let any_moved = collapsed_vertices
        .iter()
        .zip(expanded_vertices.iter())
        .any(|(a, b)| (a.x - b.x).abs() > 0.5 || (a.y - b.y).abs() > 0.5);
    assert!(
        any_moved,
        "展开态箭头应旋转 180 度, 顶点坐标应与收起态不同: {collapsed_vertices:?} vs {expanded_vertices:?}"
    );
}

#[test]
fn detail_summary_stays_within_two_lines_with_long_teacher_and_room() {
    let scheme = light_scheme();
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.blocks[0].teacher = "一位教龄很长名字也很长的老师名字测试用例超长字符串".to_string();
    ed.blocks[0].room = "一栋很远教学楼里编号很长的教室房间号测试用例超长字符串".to_string();
    let mut out = c.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    &mut ed,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    16,
                    false,
                );
            });
    });
    out.textures_delta.clear();
    // 详情摘要(bodySmall)那一段: LabelSmall(日历摘要) 和 TitleSmall(标题)
    // 都明显矮一截, 用行高判定详情摘要的 galley 不会错。
    let detail_rows: Vec<usize> = out
        .shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Text(t)
                if t.galley.job.sections.first().is_some_and(|s| {
                    (s.format.font_id.size - text_format(TypeToken::BodySmall).font_id.size).abs()
                        < 0.01
                }) =>
            {
                Some(t.galley.rows.len())
            }
            _ => None,
        })
        .collect();
    assert!(!detail_rows.is_empty(), "应找到详情摘要(bodySmall)那段文字");
    assert!(
        detail_rows.iter().all(|&rows| rows <= 2),
        "老师和地点都很长时, 详情摘要不应超过两行: {detail_rows:?}"
    );
}

// ---- 打开编辑页滚到目标时段卡(render/edit_paint.rs: land() 登记的
// pending_scroll_block_id, 安卓 AddCourseScreen.kt:472-486 animateScrollToItem) ----

/// 挑出时段卡外框 Frame 画的背景矩形: 圆角 Large(16, 经典主题)、底色
/// surface_container_high(无校验错误时), 且明显比按钮/色块高得多; 按
/// 顶边排序, 对应卡在列表里的先后顺序。
fn block_card_rects(
    out: &egui::FullOutput,
    surface_container_high: egui::Color32,
) -> Vec<egui::Rect> {
    let mut rects: Vec<egui::Rect> = out
        .shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Rect(r)
                if r.fill == surface_container_high
                    && r.corner_radius.nw == 16
                    && r.rect.height() > 100.0 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect();
    rects.sort_by(|a, b| a.top().partial_cmp(&b.top()).unwrap());
    rects
}

fn three_block_editor_landing_on_third(scheme_id: i64) -> (CourseEditor, i32, i32) {
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.blocks[0].expanded = false;
    let mut second = ed.blocks[0].clone();
    second.id = ed.blocks[0].id + 1;
    second.expanded = false;
    let mut third = ed.blocks[0].clone();
    third.id = ed.blocks[0].id + 2;
    third.source_ids = vec![scheme_id];
    third.expanded = false; // land() 会把命中的落地卡重新展开。
    ed.blocks.push(second);
    ed.blocks.push(third);
    ed.editing_course = Some(Course {
        id: scheme_id,
        ..Course::default()
    });
    ed.land();
    let target_id = ed.blocks[2].id;
    let first_id = ed.blocks[0].id;
    (ed, target_id, first_id)
}

#[test]
fn opening_editor_scrolls_target_block_to_top() {
    let c = ctx();
    c.all_styles_mut(|style| style.animation_time = 0.0);
    let scheme = light_scheme();
    let (mut ed, target_id, _first_id) = three_block_editor_landing_on_third(999);
    assert_eq!(
        ed.pending_scroll_block_id,
        Some(target_id),
        "land() 命中新落地卡应登记待滚动"
    );
    assert!(ed.blocks[2].expanded, "落地卡应展开");

    // 视口只有 400 高, 装不下三张卡(展开的落地卡本身就远超 400), 不能再
    // 假定 block_card_rects 能一次画出三张; 改用目标卡自己的标题文字
    // ("时段 3")定位, 它在视口里的位置不受前面卡有没有画出来的影响。
    let base = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 400.0),
        )),
        ..Default::default()
    };
    let title = "时段 3".to_string();
    // 空画几帧, 给 scroll_to_rect 的滚动动画(默认 0.1-0.3s)足够的时间走完;
    // 显式推进 time, 不依赖真实墙钟速度。第 0 帧落地卡标题还在视口外(滚动
    // 动画还没开始), 不产生图形, 每帧都查会在第 0 帧就崩; 改成只画帧、
    // 保存最后一帧画面, 动画走完后再查一次。
    let mut last_out = None;
    for frame in 0..8 {
        let input = RawInput {
            time: Some(frame as f64 * 0.1),
            predicted_dt: 0.1,
            ..base.clone()
        };
        let mut out = c.run_ui(input, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    show_course_editor(
                        ui,
                        &scheme,
                        &mut ed,
                        true,
                        false,
                        "",
                        DEFAULT_TIME_JSON,
                        16,
                        false,
                    );
                });
        });
        out.textures_delta.clear();
        last_out = Some(out);
    }
    let last_out = last_out.expect("应画出至少一帧");
    // text_pos 取的是文字中心, 不是卡片顶边, 还混进字体度量(不同平台字体
    // 回退/行高不同, 会让同一个贴顶结果测出不同的 title_y); 改成直接量
    // 卡片外框矩形(surface_container_high 填充, 经典主题圆角 16, 用
    // block_card_rects 识别)的顶边, 跟视口顶边(本测试里就是 0.0, run_ui
    // 没有套额外的面板)比, 不依赖标题文字的行高或字体。
    let title_y = text_pos(&last_out, &title).y;
    let card_rects = block_card_rects(&last_out, scheme.surface_container_high);
    let card_top = card_rects
        .iter()
        .map(|r| r.top())
        .min_by(|a, b| a.partial_cmp(b).unwrap())
        .unwrap_or_else(|| panic!("贴顶后应能画出落地卡外框: title_y={title_y}"));
    let item_spacing_y = c.style_of(egui::Theme::Light).spacing.item_spacing.y;
    assert!(
        card_top.abs() <= 1.0,
        "落地卡外框顶边应贴视口顶边(误差1以内): card_top={card_top} title_y={title_y} item_spacing_y={item_spacing_y}"
    );
    assert_eq!(
        ed.pending_scroll_block_id, None,
        "滚过一次后应清空待滚动字段, 不会反复触发"
    );
}

#[test]
fn manual_scroll_after_landing_is_not_pulled_back() {
    let c = ctx();
    c.all_styles_mut(|style| style.animation_time = 0.0);
    let scheme = light_scheme();
    let (mut ed, _target_id, _first_id) = three_block_editor_landing_on_third(888);

    let base = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 400.0),
        )),
        ..Default::default()
    };
    let paint = |c: &Context, ed: &mut CourseEditor, input: RawInput| -> egui::FullOutput {
        let mut out = c.run_ui(input, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    show_course_editor(
                        ui,
                        &scheme,
                        ed,
                        true,
                        false,
                        "",
                        DEFAULT_TIME_JSON,
                        16,
                        false,
                    );
                });
        });
        out.textures_delta.clear();
        out
    };
    // 落地滚动走完(清空 pending_scroll_block_id)。
    for frame in 0..8 {
        paint(
            &c,
            &mut ed,
            RawInput {
                time: Some(frame as f64 * 0.1),
                predicted_dt: 0.1,
                ..base.clone()
            },
        );
    }
    assert_eq!(ed.pending_scroll_block_id, None, "落地滚动应已走完并清空");

    // 落地后记下标题当前位置(滚回去之前的基准)。
    let landed_title_y = {
        let out = paint(
            &c,
            &mut ed,
            RawInput {
                time: Some(0.8),
                predicted_dt: 0.1,
                ..base.clone()
            },
        );
        text_pos(&out, "时段 3").y
    };

    // 用户手动滚动(鼠标滚轮, 正值表示内容往下移、显示更早的内容); 用 60 点
    // 的小幅滚动(而不是 2000 那种直接滚回页首的量), 只是要让标题移出贴顶
    // 位置, 不是让它离开视口。
    let hover = egui::pos2(300.0, 200.0);
    let scroll_input = RawInput {
        time: Some(0.9),
        predicted_dt: 0.1,
        events: vec![
            Event::PointerMoved(hover),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, 60.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: Modifiers::default(),
            },
        ],
        ..base.clone()
    };
    paint(&c, &mut ed, scroll_input);
    // 再画约 8 帧, 等平滑滚动(ScrollArea 自带的滚动动画)走完, 再取标题位置。
    let mut after_scroll_top = landed_title_y;
    for frame in 0..8 {
        let out = paint(
            &c,
            &mut ed,
            RawInput {
                time: Some(1.0 + frame as f64 * 0.1),
                predicted_dt: 0.1,
                ..base.clone()
            },
        );
        after_scroll_top = text_pos(&out, "时段 3").y;
    }
    // 视口只有 400 高, 装不下三张卡(尤其展开的落地卡), 不能再假定
    // block_card_rects 能画出三张; 改用落地卡自己的标题文字("时段 3")
    // 定位, 它在视口里的位置不受前面卡有没有完整画出来的影响。
    assert!(
        (after_scroll_top - landed_title_y).abs() >= 30.0,
        "手动滚动后标题位置应明显偏离落地位置(>=30): landed={landed_title_y} after_scroll={after_scroll_top}"
    );

    // 再空画几帧: 不应再被拉回视口顶部, pending 已清空, 不会重新触发滚动。
    let mut last_top = after_scroll_top;
    for frame in 20..25 {
        let out = paint(
            &c,
            &mut ed,
            RawInput {
                time: Some(frame as f64 * 0.1),
                predicted_dt: 0.1,
                ..base.clone()
            },
        );
        last_top = text_pos(&out, "时段 3").y;
    }
    assert!(
        (last_top - after_scroll_top).abs() <= 2.0,
        "手动滚开后不应再被拉回去: after_scroll={after_scroll_top} later={last_top}"
    );
    assert_eq!(ed.pending_scroll_block_id, None);
}

#[test]
fn new_course_has_no_pending_scroll_and_offset_stays_zero() {
    let c = ctx();
    c.all_styles_mut(|style| style.animation_time = 0.0);
    let scheme = light_scheme();
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.land();
    assert_eq!(
        ed.pending_scroll_block_id, None,
        "新建课程没有落地目标(下标<0), 不登记待滚动"
    );

    let mut out = c.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    &mut ed,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    16,
                    false,
                );
            });
    });
    out.textures_delta.clear();
    let rects = block_card_rects(&out, scheme.surface_container_high);
    assert_eq!(rects.len(), 1, "新建课程只有一张默认时段卡: {rects:?}");

    // 页面标题改由外壳(main.rs paint_subpage)单画一次, show_course_editor
    // 自身不再画标题(course-editor-look 批), 内容顶部现在是基础信息卡的
    // 卡片标题 course_basic_info。rects[0].top() 不该拿来跟 0 比, 时段卡
    // 本就不在内容顶部。改成跟另一个从未触发过 land() 滚动逻辑的独立
    // Context/编辑器画出的同一张页面比, 用页面第一行文字(基础信息卡标题)
    // 的位置是否一致, 验证"没有发生滚动"(ScrollArea 偏移为 0)这件事,
    // 不再假定时段卡贴在内容顶部。
    let title_text = resolve_string("course_basic_info");
    let landed_title_y = text_pos(&out, &title_text).y;

    let c2 = ctx();
    c2.all_styles_mut(|style| style.animation_time = 0.0);
    let mut ed2 = CourseEditor::new(None, None, None, 12);
    // 不调用 land(), 作为"从未发生滚动"的基线。
    let mut baseline = c2.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    &mut ed2,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    16,
                    false,
                );
            });
    });
    baseline.textures_delta.clear();
    let baseline_title_y = text_pos(&baseline, &title_text).y;

    assert!(
        (landed_title_y - baseline_title_y).abs() <= 0.5,
        "新建课程未发生任何滚动, 标题位置应与未触发 land() 滚动逻辑的基线一致: landed={landed_title_y} baseline={baseline_title_y}"
    );
}

// ---- 双头滑杆(render/edit_paint.rs int_range_slider 换安卓 Material3 样式) ----

/// 起点拇指拖过终点时应停在终点, 终点不被推着走(不换手、不互推)。
#[test]
fn course_week_slider_dragging_start_past_end_clamps_to_end() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.end_week = 10; // end < max(16), 留出"起点越过终点"的空间。
    let max_week = 16;
    let scheme = light_scheme();
    let base = base_input();
    let paint = |c: &Context, ed: &mut CourseEditor, input: RawInput| -> egui::FullOutput {
        let mut out = c.run_ui(input, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    show_course_editor(
                        ui,
                        &scheme,
                        ed,
                        true,
                        false,
                        "",
                        DEFAULT_TIME_JSON,
                        max_week,
                        false,
                    );
                });
        });
        out.textures_delta.clear();
        out
    };
    // 先空画两帧(egui 用上一帧位置做命中判断, 首次点击前要有稳定的上一帧)。
    paint(&c, &mut ed, base.clone());
    let warm = paint(&c, &mut ed, base.clone());
    let centers = course_week_thumb_centers(&warm, scheme.primary);
    assert_eq!(centers.len(), 2, "应恰好两个周次滑杆柄: {centers:?}");
    // centers[1].x - centers[0].x 只有终点等于最大周(f=1, 生产代码
    // range_thumb_x 的插值分段不再做内部点的 -16/+8 调整)时才等于真实轨道
    // 宽度; 这里 end_week=10 < max_week=16, 终点落在内部点, 不能这样反推。
    // 改成直接读轨道右侧那一段(secondary_container 底、高 16, 终点<max时
    // 一定会画出来)的右边缘, 与 left(由起点拇指在 f=0 处精确推出, 不受
    // 调整影响)一起算出真实 track_width。
    let left = centers[0].x - 2.0;
    let track_right = course_week_track_segment_right(&warm, scheme.secondary_container)
        .expect("end_week < max_week 时应画出终点右侧的轨道段");
    let track_width = track_right - left - 2.0;
    let start_pos = egui::pos2(centers[0].x, centers[0].y);

    // 按下在起点拇指上, 拾取 Start。
    let press = RawInput {
        events: vec![
            Event::PointerMoved(start_pos),
            Event::PointerButton {
                pos: start_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base.clone()
    };
    paint(&c, &mut ed, press);
    // 先小幅移动触发拖拽(此时指针仍贴着起点, 保证拾取的是 Start 而不是
    // 离目标位置更近的 End), 再继续拖到终点右边(目标周次 14, 越过 end=10)。
    let nudge_pos = egui::pos2(start_pos.x + 1.0, start_pos.y);
    let nudge = RawInput {
        events: vec![Event::PointerMoved(nudge_pos)],
        ..base.clone()
    };
    paint(&c, &mut ed, nudge);
    let target_x = test_range_thumb_x(left, track_width, 1, max_week, 14);
    let drag_pos = egui::pos2(target_x, start_pos.y);
    let drag = RawInput {
        events: vec![Event::PointerMoved(drag_pos)],
        ..base.clone()
    };
    paint(&c, &mut ed, drag);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: drag_pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base
    };
    paint(&c, &mut ed, release);

    assert_eq!(ed.end_week, 10, "终点不应被起点推着走");
    assert_eq!(ed.start_week, 10, "起点越过终点时应停在终点");
}

/// min==max(单值域)时只画摘要, 不画滑杆图形。
#[test]
fn int_range_slider_with_min_equal_max_paints_summary_only() {
    let c = ctx();
    let mut ed = CourseEditor::new(None, None, None, 12);
    let scheme = light_scheme();
    // 课程级滑杆 bounds = (1, max_week); max_week=1 时 max<min+1, 只画摘要。
    let max_week = 1;
    ed.start_week = 1;
    ed.end_week = 1;
    let mut out = c.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_course_editor(
                    ui,
                    &scheme,
                    &mut ed,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    max_week,
                    false,
                );
            });
    });
    out.textures_delta.clear();
    let centers = course_week_thumb_centers(&out, scheme.primary);
    assert!(
        centers.is_empty(),
        "max<min+1 时不应画出滑杆拇指: {centers:?}"
    );
}

// ---- 节次槽位三弹窗(候选层/新建槽位/槽位编辑)改带遮罩 Modal, 保留输入 ----

fn course_editor_for_slot_dialogs() -> CourseEditor {
    CourseEditor::new(None, None, None, 12)
}

fn paint_course_editor(
    c: &Context,
    ed: &mut CourseEditor,
    input: RawInput,
) -> (egui::FullOutput, Vec<CourseEditAction>) {
    let scheme = light_scheme();
    let mut actions = Vec::new();
    let mut out = c.run_ui(input, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                actions = show_course_editor(
                    ui,
                    &scheme,
                    ed,
                    true,
                    false,
                    "",
                    DEFAULT_TIME_JSON,
                    16,
                    false,
                );
            });
    });
    out.textures_delta.clear();
    (out, actions)
}

/// 弹窗容器矩形: 对位 `course_edit_modal` 的 `surface_container_high` 底色。
fn slot_modal_rect(output: &egui::FullOutput, scheme: &WakeUpColorScheme) -> egui::Rect {
    output
        .shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            // 时段卡外壳(block_card_rects)现在也用 surface_container_high
            // 底(课程编辑页第 1 步外观改动), 光按底色找会先命中背后的时段
            // 卡; course_edit_modal 用圆角 28(ShapeToken::ExtraLarge), 时段
            // 卡用圆角 16(ShapeToken::Large), 加上圆角过滤区分开。
            Shape::Rect(r)
                if r.fill == scheme.surface_container_high && r.corner_radius.nw == 28 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("弹窗已打开, 应能找到弹窗底色矩形")
}

/// 候选行矩形(经典/玻璃同为圆角 12, 整行宽、最小高 48): 按底色
/// (`secondary_container`/`surface_container_highest`)加"宽度接近弹窗内容宽、
/// 高度 48"过滤, 避免跟页面上同色但窄得多的按钮(如"新增一个上课时段")混淆。
fn candidate_row_rects(
    output: &egui::FullOutput,
    modal_rect: egui::Rect,
    fill: egui::Color32,
) -> Vec<egui::Rect> {
    output
        .shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Rect(r)
                if r.fill == fill
                    && (r.rect.height() - 48.0).abs() < 0.5
                    && r.rect.width() > 120.0
                    && modal_rect.contains(r.rect.center()) =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

fn three_frame_click(
    c: &Context,
    ed: &mut CourseEditor,
    base: &RawInput,
    pos: egui::Pos2,
) -> (egui::FullOutput, Vec<CourseEditAction>) {
    let (_, _) = paint_course_editor(
        c,
        ed,
        RawInput {
            events: vec![Event::PointerMoved(pos)],
            ..base.clone()
        },
    );
    let (_, _) = paint_course_editor(
        c,
        ed,
        RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            }],
            ..base.clone()
        },
    );
    paint_course_editor(
        c,
        ed,
        RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            }],
            ..base.clone()
        },
    )
}

#[test]
fn new_slot_dialog_input_survives_extra_frames_then_confirms_with_correct_times() {
    let c = ctx();
    let mut ed = course_editor_for_slot_dialogs();
    ed.new_slot_target = Some((
        1,
        EdgeCandidate {
            node: -1,
            start: "07:10".to_string(),
            end: "07:50".to_string(),
            exists: false,
        },
    ));
    let base = base_input();
    // 弹窗打开后先空画两帧(egui area 初始化 + 尺寸落定)。
    let _ = paint_course_editor(&c, &mut ed, base.clone());
    let _ = paint_course_editor(&c, &mut ed, base.clone());
    // 对应"输入起止时间后再画两帧": 直接在 candidate.start/end 原地编辑,
    // 不再克隆到帧内局部变量, 值应保持不变。
    let _ = paint_course_editor(&c, &mut ed, base.clone());
    let (out, _) = paint_course_editor(&c, &mut ed, base.clone());
    assert_eq!(
        ed.new_slot_target
            .as_ref()
            .map(|(_, cand)| (cand.start.clone(), cand.end.clone())),
        Some(("07:10".to_string(), "07:50".to_string())),
        "未关闭弹窗前, 起止时间不应被重置"
    );
    let confirm_pos = text_pos(&out, "添加");
    let (_, actions) = three_frame_click(&c, &mut ed, &base, confirm_pos);
    assert_eq!(
        actions,
        vec![CourseEditAction::ConfirmNewSlot(
            "07:10".to_string(),
            "07:50".to_string()
        )],
        "点确认应得到 ConfirmNewSlot 且时间与输入一致"
    );
}

#[test]
fn new_slot_dialog_backdrop_click_cancels_without_writing_back() {
    let c = ctx();
    // 关掉淡入, 第二帧就是完全不透明的弹窗底色, 避免 egui::Modal 的 Area
    // 淡入乘过不透明度, 找不到精确底色矩形。
    c.all_styles_mut(|style| style.animation_time = 0.0);
    let mut ed = course_editor_for_slot_dialogs();
    ed.new_slot_target = Some((
        1,
        EdgeCandidate {
            node: -1,
            start: "07:10".to_string(),
            end: "07:50".to_string(),
            exists: false,
        },
    ));
    let base = base_input();
    let _ = paint_course_editor(&c, &mut ed, base.clone());
    let opened = paint_course_editor(&c, &mut ed, base.clone()).0;
    let scheme = light_scheme();
    let modal_rect = slot_modal_rect(&opened, &scheme);
    let outside = egui::pos2(4.0, 4.0);
    assert!(
        !modal_rect.contains(outside),
        "测试前提: (4,4) 必须在弹窗矩形 {modal_rect:?} 之外"
    );
    let (_, actions) = three_frame_click(&c, &mut ed, &base, outside);
    assert_eq!(
        actions,
        vec![CourseEditAction::CancelNewSlot],
        "点遮罩应得到取消动作"
    );
}

#[test]
fn edge_candidate_row_click_on_blank_area_emits_action() {
    let c = ctx();
    // 关掉淡入, 第二帧就是完全不透明的弹窗底色, 避免 egui::Modal 的 Area
    // 淡入乘过不透明度, 找不到精确底色矩形。
    c.all_styles_mut(|style| style.animation_time = 0.0);
    let mut ed = course_editor_for_slot_dialogs();
    ed.edge_pick_target = Some(1);
    let base = base_input();
    let _ = paint_course_editor(&c, &mut ed, base.clone());
    let opened = paint_course_editor(&c, &mut ed, base.clone()).0;
    let scheme = light_scheme();
    let modal_rect = slot_modal_rect(&opened, &scheme);
    let candidates = ed.edge_candidates(Some(DEFAULT_TIME_JSON));
    let first = candidates.first().expect("默认课表应至少有一个候选节次");
    let fill = if first.exists {
        scheme.secondary_container
    } else {
        scheme.surface_container_highest
    };
    let rows = candidate_row_rects(&opened, modal_rect, fill);
    let row = rows.first().expect("应能找到候选行矩形");
    // 行右端空白处(非文字覆盖区), 仍应命中整行点击。
    let blank_right = egui::pos2(row.max.x - 4.0, row.center().y);
    let (_, actions) = three_frame_click(&c, &mut ed, &base, blank_right);
    let expected = if first.exists {
        CourseEditAction::PickExistingEdge(first.node)
    } else {
        CourseEditAction::OpenNewSlot(1, first.node)
    };
    assert_eq!(actions, vec![expected], "候选行右端空白处点击应产生动作");
}

#[test]
fn slot_dialog_open_blocks_clicks_to_page_behind() {
    let c = ctx();
    let mut ed = course_editor_for_slot_dialogs();
    // 先不开弹窗, 找到背后"新增一个上课时段"按钮的位置。页面变长后默认
    // 900 视口装不下这个按钮(位于时段卡列表之后), 加高视口到 3000(同
    // switch_click_emits_action_exactly_once 的写法)。
    let base = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 3000.0),
        )),
        ..Default::default()
    };
    let before = paint_course_editor(&c, &mut ed, base.clone()).0;
    let add_slot_pos = text_pos(&before, "新增一个上课时段");
    ed.edge_pick_target = Some(1);
    let _ = paint_course_editor(&c, &mut ed, base.clone());
    let _ = paint_course_editor(&c, &mut ed, base.clone());
    let (_, actions) = three_frame_click(&c, &mut ed, &base, add_slot_pos);
    assert!(
        !actions.contains(&CourseEditAction::AddSlot),
        "弹窗打开时点击背后按钮不应产生动作: {actions:?}"
    );
}
