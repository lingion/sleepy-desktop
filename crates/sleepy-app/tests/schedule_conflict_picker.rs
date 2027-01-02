//! 冲突徽标选课弹窗(卡 ConflictCoursePickerDialog :1197-1256)取形测试:
//! 真实 run_ui 跑弹窗, 查 Esc 只关弹窗/点行返回选中 id/三层簇弹窗覆盖
//! 三行。main.rs 的落库(轮换/置顶)另在逻辑层测, 本文件只管弹窗本身。

use egui::{Color32, Context, Event, FontId, Key, PointerButton, Pos2, RawInput, Rect, Shape};
use sleepy_app::render::conflict_picker::{show_conflict_course_picker, ConflictPickerAction};
use sleepy_app::screens::schedule::conflict::{default_layer_id_order, layout_for_with_session};
use sleepy_app::screens::schedule::ScheduleOverrideSession;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;

const TJ: &str = sleepy_core::time_table::DEFAULT_TIME_JSON;

fn course(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        course_name: format!("课程{id}"),
        ..Course::default()
    }
}

fn run_picker(
    courses: &[Course],
    layer_rep_of: &std::collections::HashMap<i64, i64>,
    top_rep_id: i64,
    input: RawInput,
) -> ConflictPickerAction {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    // 第一次点击前先空画两帧暖身(字形纹理装载)。
    for _ in 0..2 {
        let mut warm = ctx.run_ui(RawInput::default(), |_ui| {});
        warm.textures_delta.clear();
    }
    let mut action = ConflictPickerAction::None;
    let mut output = ctx.run_ui(input, |ui| {
        action = show_conflict_course_picker(
            ui.ctx(),
            &scheme,
            courses,
            layer_rep_of,
            top_rep_id,
            true,
            "zh",
        );
    });
    output.textures_delta.clear();
    action
}

#[test]
fn escape_dismisses_without_picking() {
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1), course(3, 1, 1, 1)];
    let layer_rep_of: std::collections::HashMap<i64, i64> =
        [(1, 1), (2, 2), (3, 3)].into_iter().collect();
    let input = RawInput {
        events: vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
        ..Default::default()
    };
    let action = run_picker(&courses, &layer_rep_of, 1, input);
    assert_eq!(
        action,
        ConflictPickerAction::Dismissed,
        "Esc 应只关弹窗, 不产出选中结果"
    );
}

#[test]
fn picking_third_layer_brings_it_to_front_via_rotation_target() {
    // 选第三层后它成为前层: 徽标弹窗选中 = 轮换步数设为该层在基准序的
    // 位置(main.rs apply 出口直译), 验证落在核心层序函数上确实生效。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1), course(3, 1, 1, 1)];
    let defaults = std::collections::HashMap::new();
    let baseline = default_layer_id_order(&courses);
    assert_eq!(baseline.len(), 3);
    let third_layer_id = baseline[2];

    let mut session = ScheduleOverrideSession::default();
    let target = baseline
        .iter()
        .position(|&id| id == third_layer_id)
        .unwrap();
    session.on_rotation_step("1:1:1", target as i32);

    let laid = layout_for_with_session(&courses, "rail", &session, &defaults, Some(TJ));
    let (_, laid) = laid
        .iter()
        .find(|(k, _)| k == "1:1:1")
        .expect("应有该簇")
        .clone();
    let front_id = laid.iter().find(|l| l.z_rank == 0).unwrap().course.id;
    assert_eq!(front_id, third_layer_id, "选中的第三层应成为顶层(前层)");
}

fn flatten(shape: &Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(children) => children.iter().for_each(|c| flatten(c, out)),
        other => out.push(other.clone()),
    }
}

/// (文本, 字色, 字号族, 左上角), 取法同 render_import.rs::painted_texts。
fn painted_texts(shapes: &[Shape]) -> Vec<(String, Color32, FontId, Pos2)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) => {
                let format = &t.galley.job.sections[0].format;
                Some((
                    t.galley.job.text.clone(),
                    format.color,
                    format.font_id.clone(),
                    t.pos,
                ))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn dialog_stays_above_scrim_after_press_drag_release_on_scrim() {
    // 遮罩与弹窗同为 Foreground Area: egui 在 Area 上按下会把它提到本序
    // 最上层(egui 0.38 containers/area.rs:611-615), 在遮罩上按住拖开再
    // 松手若不钉死子层关系, 遮罩会盖住弹窗, 课程行点不到。本测试复现该
    // 拖拽序列, 验证修复后弹窗层序与可点性都不受影响。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let layer_rep_of: std::collections::HashMap<i64, i64> = [(1, 1), (2, 2)].into_iter().collect();
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 1400.0));
    let base = || RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let draw = |input: RawInput| -> (ConflictPickerAction, Vec<Shape>) {
        let mut action = ConflictPickerAction::None;
        let mut out = ctx.run_ui(input, |ui| {
            action = show_conflict_course_picker(
                ui.ctx(),
                &scheme,
                &courses,
                &layer_rep_of,
                1,
                true,
                "zh",
            );
        });
        out.textures_delta.clear();
        let mut flat = Vec::new();
        for clipped in &out.shapes {
            flatten(&clipped.shape, &mut flat);
        }
        (action, flat)
    };
    // 先空画两帧暖身(字形纹理装载)。
    for _ in 0..2 {
        draw(base());
    }
    // 首帧(未发生任何交互)落定后, 弹窗(后画)天然在遮罩之上, 记下此时
    // 弹窗中心命中的层, 作为"正确层序"的基线, 供拖拽后比对是否还原。
    let (_, _) = draw(base());
    let baseline_layer = ctx.layer_id_at(screen.center());
    assert!(baseline_layer.is_some(), "弹窗中心首帧应可命中到某一层");

    let press_pos = egui::pos2(20.0, 20.0); // 遮罩上, 远离居中弹窗
    let drag_pos = egui::pos2(850.0, 1380.0); // 移动较远, 仍在遮罩上
    let mut press_input = base();
    press_input.events = vec![
        Event::PointerMoved(press_pos),
        Event::PointerButton {
            pos: press_pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ];
    draw(press_input);

    let mut move_input = base();
    move_input.events = vec![Event::PointerMoved(drag_pos)];
    draw(move_input);

    let mut release_input = base();
    release_input.events = vec![Event::PointerButton {
        pos: drag_pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }];
    draw(release_input);

    // 再空画两帧, 让拖拽后的层序结算落定。
    let mut last_shapes = Vec::new();
    for _ in 0..2 {
        let (_, shapes) = draw(base());
        last_shapes = shapes;
    }

    let after_drag_layer = ctx.layer_id_at(screen.center());
    assert_eq!(
        after_drag_layer, baseline_layer,
        "遮罩上按下拖开再松开后, 弹窗中心命中的层不应变化(仍是弹窗层, 不是被提升的遮罩层)"
    );

    // 点课程行仍应返回选中结果: 若遮罩真的盖住了弹窗, 点击会被遮罩的
    // 全屏 catcher 吞掉(返回 Dismissed), 而不是命中课程行。
    let (name, _, _, pos) = painted_texts(&last_shapes)
        .into_iter()
        .find(|(t, ..)| t == "课程1")
        .expect("课程1 应已上屏");
    let row_point = pos + egui::vec2(4.0, 4.0);
    let mut row_press = base();
    row_press.events = vec![
        Event::PointerMoved(row_point),
        Event::PointerButton {
            pos: row_point,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ];
    draw(row_press);
    let mut row_release = base();
    row_release.events = vec![Event::PointerButton {
        pos: row_point,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }];
    let (action, _) = draw(row_release);
    assert_eq!(
        action,
        ConflictPickerAction::Picked(1),
        "拖拽后点课程行({name})仍应可点中, 不应被遮罩吞掉"
    );
}

#[test]
fn release_of_the_opening_press_keeps_picker_open() {
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let layer_rep_of: std::collections::HashMap<i64, i64> = [(1, 1), (2, 2)].into_iter().collect();
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let outside = egui::pos2(4.0, 4.0);
    let frame = |time: f64, pressed: Option<bool>, visible: bool| {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 1400.0))),
            time: Some(time),
            ..Default::default()
        };
        if let Some(pressed) = pressed {
            input.events = vec![
                Event::PointerMoved(outside),
                Event::PointerButton {
                    pos: outside,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ];
        }
        let mut action = ConflictPickerAction::None;
        let mut output = ctx.run_ui(input, |ui| {
            if visible {
                action = show_conflict_course_picker(
                    ui.ctx(),
                    &scheme,
                    &courses,
                    &layer_rep_of,
                    1,
                    true,
                    "zh",
                );
            }
        });
        output.textures_delta.clear();
        action
    };
    frame(0.05, None, false);
    // 按下那一帧弹窗就出现, 隔几帧松手不关。
    assert_eq!(frame(0.10, Some(true), true), ConflictPickerAction::None);
    assert_eq!(frame(0.15, None, true), ConflictPickerAction::None);
    assert_eq!(frame(0.20, Some(false), true), ConflictPickerAction::None);
    assert_eq!(frame(0.25, None, true), ConflictPickerAction::None);
    // 之后再点外面才关。
    assert_eq!(frame(0.30, Some(true), true), ConflictPickerAction::None);
    assert_eq!(
        frame(0.35, Some(false), true),
        ConflictPickerAction::Dismissed
    );
}

#[test]
fn glass_picker_returns_the_clicked_course() {
    use sleepy_app::render::dialog_shell::{with_dialog_theme, DialogTheme};
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let layer_rep_of: std::collections::HashMap<i64, i64> = [(1, 1), (2, 2)].into_iter().collect();
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let theme = DialogTheme {
        style: sleepy_app::shell::nav::UiStyle::LiquidGlass,
        dark: false,
        tier: None,
    };
    let frame = |time: f64, events: Vec<Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 900.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut action = ConflictPickerAction::None;
        let mut output = ctx.run_ui(input, |ui| {
            action = with_dialog_theme(ui.ctx(), theme, || {
                show_conflict_course_picker(
                    ui.ctx(),
                    &scheme,
                    &courses,
                    &layer_rep_of,
                    1,
                    true,
                    "zh",
                )
            });
        });
        output.textures_delta.clear();
        let mut flat = Vec::new();
        for clipped in &output.shapes {
            flatten(&clipped.shape, &mut flat);
        }
        (action, painted_texts(&flat))
    };
    for index in 0..3 {
        frame(0.05 * f64::from(index), Vec::new());
    }
    let (action, texts) = frame(0.20, Vec::new());
    assert_eq!(action, ConflictPickerAction::None);
    let target = texts
        .iter()
        .find(|(text, ..)| text == "课程2")
        .map(|(_, _, _, pos)| *pos + egui::vec2(4.0, 4.0))
        .expect("玻璃弹窗应画出第二门课");
    let button = |pressed| Event::PointerButton {
        pos: target,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(0.25, vec![Event::PointerMoved(target), button(true)]);
    assert_eq!(
        frame(0.30, vec![button(false)]).0,
        ConflictPickerAction::Picked(2)
    );
}
