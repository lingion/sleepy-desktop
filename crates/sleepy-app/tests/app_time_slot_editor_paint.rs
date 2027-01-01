//! app-closeout 义务 2: TimeSlotEditor 消费面绘制探针(纯 CPU, 无窗口)。
//! 基线对位:
//! - TimeSlotEditorMotionPipelineTest.kt 三例(增行入场稳态/删行收拢+守卫/
//!   单行禁删) → 本文件前三例。基线用 testTag 计数, 桌面以绘制实体计数:
//!   行 = course_node_format "第N节" 只读标签; 删除入口 = REMOVE_CIRCLE_
//!   OUTLINE_OUTLINED 网格(20dp 图标矩形, 48dp 触达由 icon_action_button 承载)。
//!   AnimatedVisibility/animateContentSize 过程帧属 Compose motion 平台面,
//!   基线测试自身只锁稳态终态存在性, 此处同口径。
//! - SmartPeriodLayoutTest.kt:117-131 narrowNumberFieldsKeepTheirEditableIdentity
//!   → 第四例: smart_duration 字段整串替换 "50" → periodMinutes=50。
//!   前三例像素面(47.9dp 格宽/8dp 沟/整行文本)记档归 CI(控制器裁决)。

use egui::{Context, Event, Key, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::render::manage::show_time_slot_editor;
use sleepy_app::screens::manage::edit_table::{
    EditTableForm, TimeSlotEditorMode, TimeSlotEditorUiState,
};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::time_table::TimeSlotRow;
use sleepy_jw::pipeline::smart_config::SmartPeriodConfig;

fn ctx() -> Context {
    let c = Context::default();
    install_fonts(&c);
    c
}

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 1200.0),
        )),
        ..Default::default()
    }
}

fn form(rows: Vec<TimeSlotRow>) -> EditTableForm {
    EditTableForm {
        name: "测试课表".into(),
        start_date: "2026-09-07".into(),
        max_week_text: "16".into(),
        rows,
        stored_config: None,
        baseline_time_json: String::new(),
        baseline_config_json: String::new(),
    }
}

fn row(node: i32, start: &str, end: &str) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: None,
    }
}

/// 删除图标(REMOVE_CIRCLE_OUTLINE_OUTLINED)20dp 槽内 glyph 墨迹包围盒基线
/// (viewport 24 中 20 见方, 20*20/24, 羽化前的真实轮廓尺寸)。
const DELETE_ICON_BOUNDS_DP: f32 = 16.67;

/// 图标羽化(icons.rs ICON_AA_FEATHER)在默认 pixels_per_point=1 下, 不透明
/// 填充边界相对真实轮廓整体内缩的量: 每侧内缩半物理像素, 两侧合计 1 个
/// 单位; 认不透明边界时需要按这个量折算基线, 不能直接拿羽化前的基线比。
const AA_OPAQUE_INSET: f32 = 1.0;

/// 只用不透明顶点(alpha>0)求包围盒: 羽化后网格外沿多出的半物理像素透明
/// 渐变顶点会把 calc_bounds() 的尺寸撑大约 1 个单位, 不能再用来认图标真实
/// 尺寸; 不透明顶点(填充三角化 + 羽化条带内缘)边界则相对真实轮廓整体内
/// 缩了同样的量, 按 AA_OPAQUE_INSET 折算后就是与羽化前基线等价、不受
/// AA 影响的判据。
fn opaque_bounds(m: &egui::epaint::Mesh) -> egui::Rect {
    let mut bounds = egui::Rect::NOTHING;
    for v in &m.vertices {
        if v.color.a() > 0 {
            bounds.extend_with(v.pos);
        }
    }
    bounds
}

/// 帧内绘制实体统计: (行标签数, 删除图标网格数)。
fn paint_counts(out: &egui::FullOutput) -> (usize, usize) {
    let mut rows = 0;
    let mut deletes = 0;
    for cl in &out.shapes {
        match &cl.shape {
            Shape::Text(t) => {
                let text = &t.galley.job.text;
                if text.starts_with('第')
                    && text.ends_with('节')
                    && text[3..text.len() - 3].chars().all(|c| c.is_ascii_digit())
                    && text.len() > 6
                {
                    rows += 1;
                }
            }
            Shape::Mesh(m) => {
                let bounds = opaque_bounds(m);
                // REMOVE_CIRCLE_OUTLINE_OUTLINED: 20dp 图标矩形内 glyph 墨迹
                // 包围盒 16.67dp(viewport 24 中 20 见方, 20*20/24), 实测
                // 两行帧唯一 16.67 见方网格即删除钮(RadioButton 圆点 10.5)。
                // 认的是羽化后不透明边界, 按 AA_OPAQUE_INSET 内缩量折算回
                // 同一基线比较, 容差仍为 0.5。
                if (bounds.width() - (DELETE_ICON_BOUNDS_DP - AA_OPAQUE_INSET)).abs() <= 0.5
                    && (bounds.height() - (DELETE_ICON_BOUNDS_DP - AA_OPAQUE_INSET)).abs() <= 0.5
                {
                    deletes += 1;
                }
            }
            _ => {}
        }
    }
    (rows, deletes)
}

fn texts(out: &egui::FullOutput) -> Vec<String> {
    out.shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect()
}

fn text_pos(out: &egui::FullOutput, text: &str) -> egui::Pos2 {
    out.shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Text(t) if t.galley.job.text == text => Some(t.pos + t.galley.size() / 2.0),
            _ => None,
        })
        .unwrap_or_else(|| panic!("找不到文本 {text}; painted={:?}", texts(out)))
}

fn editor_frame(
    c: &Context,
    input: RawInput,
    form: &mut EditTableForm,
    editor: &mut TimeSlotEditorUiState,
) -> egui::FullOutput {
    let scheme = light_scheme();
    let mut out = c.run_ui(input, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_time_slot_editor(ui, &scheme, form, editor, &[], None);
            });
    });
    out.textures_delta.clear();
    out
}

/// 三帧点击文本(布局 → 按下 → 抬起)。
fn click_text(
    c: &Context,
    form: &mut EditTableForm,
    editor: &mut TimeSlotEditorUiState,
    text: &str,
) {
    let base = base_input();
    editor_frame(c, base.clone(), form, editor);
    let first = editor_frame(c, base.clone(), form, editor);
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
    editor_frame(c, press, form, editor);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base
    };
    editor_frame(c, release, form, editor);
}

/// 三帧点击删除图标网格中心(第一个 20dp 网格)。
fn click_first_delete(c: &Context, form: &mut EditTableForm, editor: &mut TimeSlotEditorUiState) {
    let base = base_input();
    editor_frame(c, base.clone(), form, editor);
    let first = editor_frame(c, base.clone(), form, editor);
    let pos = first
        .shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Mesh(m) => {
                let b = opaque_bounds(m);
                if (b.width() - (DELETE_ICON_BOUNDS_DP - AA_OPAQUE_INSET)).abs() <= 0.5
                    && (b.height() - (DELETE_ICON_BOUNDS_DP - AA_OPAQUE_INSET)).abs() <= 0.5
                {
                    Some(b.center())
                } else {
                    None
                }
            }
            _ => None,
        })
        .expect("两行态必须画删除图标");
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
    editor_frame(c, press, form, editor);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base
    };
    editor_frame(c, release, form, editor);
}

#[test]
fn android_motion_adding_a_row_shows_the_entered_row_and_updates_count() {
    // MotionPipeline 例 1: 初始 1 行, 点添加 → 稳态 2 行, holder.rows=2。
    let c = ctx();
    let mut f = form(vec![row(1, "08:00", "09:40")]);
    let mut editor = TimeSlotEditorUiState::default();
    let out = editor_frame(&c, base_input(), &mut f, &mut editor);
    let (rows, _) = paint_counts(&out);
    assert_eq!(1, rows, "初始 1 行");
    click_text(&c, &mut f, &mut editor, "添加一节");
    let out = editor_frame(&c, base_input(), &mut f, &mut editor);
    let (rows, _) = paint_counts(&out);
    assert_eq!(2, rows, "新增行入场后必须稳态可见");
    assert_eq!(2, f.rows.len());
}

#[test]
fn android_motion_deleting_a_row_collapses_it_away() {
    // MotionPipeline 例 2: 两行各配删除钮, 点第一行删除 → 1 行 0 钮。
    let c = ctx();
    let mut f = form(vec![row(1, "08:00", "09:40"), row(2, "10:00", "11:40")]);
    let mut editor = TimeSlotEditorUiState::default();
    let out = editor_frame(&c, base_input(), &mut f, &mut editor);
    let (rows, deletes) = paint_counts(&out);
    assert_eq!(2, rows);
    assert_eq!(2, deletes, "两行时删除钮必须各就各位");
    click_first_delete(&c, &mut f, &mut editor);
    let out = editor_frame(&c, base_input(), &mut f, &mut editor);
    let (rows, deletes) = paint_counts(&out);
    assert_eq!(1, rows, "删行收拢后行节点必须消失");
    assert_eq!(1, f.rows.len());
    assert_eq!(
        0, deletes,
        "剩单行后删除入口必须收起 (canDelete = size > 1)"
    );
}

#[test]
fn android_motion_single_row_has_no_delete_affordance() {
    // MotionPipeline 例 3: 单行禁删守卫(删空即坏数据)。
    let c = ctx();
    let mut f = form(vec![row(1, "08:00", "09:40")]);
    let mut editor = TimeSlotEditorUiState::default();
    let out = editor_frame(&c, base_input(), &mut f, &mut editor);
    let (rows, deletes) = paint_counts(&out);
    assert_eq!(0, deletes, "单行禁删守卫不许破");
    assert_eq!(1, rows);
}

#[test]
fn android_layout_narrow_number_fields_keep_their_editable_identity() {
    // SmartPeriodLayout 例 4: smart_duration 整串替换 "50" → periodMinutes=50。
    // 216dp 窄容器对位; 缓冲闸/remember(value) 全走 number_field_input 单点。
    let c = ctx();
    let mut f = form(vec![row(1, "08:00", "08:45")]);
    f.stored_config = Some(SmartPeriodConfig::default());
    let mut editor = TimeSlotEditorUiState {
        mode: TimeSlotEditorMode::Auto,
        ..Default::default()
    };
    let scheme = light_scheme();
    let narrow = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(216.0, 1800.0),
        )),
        ..Default::default()
    };
    let frame = |c: &Context,
                 input: RawInput,
                 f: &mut EditTableForm,
                 editor: &mut TimeSlotEditorUiState| {
        let mut out = c.run_ui(input, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    show_time_slot_editor(ui, &scheme, f, editor, &[], None);
                });
        });
        out.textures_delta.clear();
        out
    };
    frame(&c, narrow.clone(), &mut f, &mut editor);
    let first = frame(&c, narrow.clone(), &mut f, &mut editor);
    // 默认 periodMinutes=45: 字段缓冲文本即 "45"。
    let pos = text_pos(&first, "45");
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
        ..narrow.clone()
    };
    frame(&c, focus, &mut f, &mut editor);
    let paste = RawInput {
        events: vec![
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
            Event::Paste("50".to_owned()),
        ],
        ..narrow
    };
    frame(&c, paste, &mut f, &mut editor);
    assert_eq!(
        50,
        f.stored_config
            .as_ref()
            .expect("Auto 模式必须持有配置")
            .period_minutes,
        "整串替换 50 必须写进 periodMinutes(可编辑身份不丢)"
    );
}

/// 时间框背景: 填充 surface_container_highest、框高 56 的矩形(filled_text_field 绘制)。
fn time_field_rects(out: &egui::FullOutput) -> Vec<egui::Rect> {
    let fill = light_scheme().surface_container_highest;
    out.shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Rect(r) if r.fill == fill && (r.rect.height() - 56.0).abs() < 0.5 => {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

/// 删除图标网格的中心点(与 paint_counts 同一判据)。
fn delete_icon_centers(out: &egui::FullOutput) -> Vec<egui::Pos2> {
    let side = DELETE_ICON_BOUNDS_DP - AA_OPAQUE_INSET;
    out.shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Mesh(m) => {
                let bounds = opaque_bounds(m);
                ((bounds.width() - side).abs() <= 0.5 && (bounds.height() - side).abs() <= 0.5)
                    .then(|| bounds.center())
            }
            _ => None,
        })
        .collect()
}

/// 指定屏宽渲染手动编辑器两帧, 返回第二帧并记下滚动区内的实际可用宽度。
fn manual_output(
    c: &Context,
    screen_width: f32,
    f: &mut EditTableForm,
    editor: &mut TimeSlotEditorUiState,
    available: &mut f32,
) -> egui::FullOutput {
    let scheme = light_scheme();
    let mut paint = |ui: &mut egui::Ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                *available = ui.available_width();
                show_time_slot_editor(ui, &scheme, f, editor, &[], None);
            });
    };
    let mut out = None;
    for _ in 0..2 {
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(screen_width, 1200.0),
            )),
            ..Default::default()
        };
        let mut frame = c.run_ui(input, &mut paint);
        frame.textures_delta.clear();
        out = Some(frame);
    }
    out.expect("两帧必须渲染")
}

#[test]
fn android_layout_two_rows_split_the_row_width_evenly_between_time_fields() {
    let c = ctx();
    let mut f = form(vec![row(1, "08:00", "09:40"), row(2, "10:00", "11:40")]);
    let mut editor = TimeSlotEditorUiState::default();
    let mut available = 0.0;
    let out = manual_output(&c, 412.0, &mut f, &mut editor, &mut available);
    // 行宽 = 可用宽 - 外框内边距 20 - 行内边距 20; 时间框 = (行宽 - 标签 44 - 删除 48 - 3 个间距 24) / 2。
    let expected = (available - 20.0 - 20.0 - 44.0 - 48.0 - 24.0) / 2.0;
    let fields = time_field_rects(&out);
    assert_eq!(4, fields.len(), "两行各两个时间框");
    for field in fields {
        assert!(
            (field.width() - expected).abs() <= 0.5,
            "时间框宽 {} 应为 {expected}",
            field.width()
        );
    }
}

#[test]
fn android_layout_time_fields_and_delete_icon_share_the_row_centre() {
    let c = ctx();
    let mut f = form(vec![row(1, "08:00", "09:40"), row(2, "10:00", "11:40")]);
    let mut editor = TimeSlotEditorUiState::default();
    let mut available = 0.0;
    let out = manual_output(&c, 412.0, &mut f, &mut editor, &mut available);
    let fields = time_field_rects(&out);
    let deletes = delete_icon_centers(&out);
    assert_eq!(2, deletes.len(), "两行时删除钮各就各位");
    assert!(fields.len() >= 2, "首行时间框必须画出");
    assert!(
        (fields[0].center().y - deletes[0].y).abs() <= 0.5,
        "同一行的时间框与删除图标中线必须对齐"
    );
}

#[test]
fn android_layout_narrow_editor_keeps_time_fields_inside_the_width_and_paints_both_rows() {
    let c = ctx();
    let mut f = form(vec![row(1, "08:00", "09:40"), row(2, "10:00", "11:40")]);
    let mut editor = TimeSlotEditorUiState::default();
    let mut available = 0.0;
    let out = manual_output(&c, 260.0, &mut f, &mut editor, &mut available);
    let fields = time_field_rects(&out);
    assert_eq!(4, fields.len(), "两行各两个时间框");
    for field in &fields {
        assert!(
            field.right() <= 260.0 + 0.5,
            "时间框右缘 {} 不得越过 260",
            field.right()
        );
    }
    let painted = texts(&out);
    for time in ["08:00", "09:40", "10:00", "11:40"] {
        assert!(
            painted.iter().any(|text| text.as_str() == time),
            "时间文字 {time} 必须画出"
        );
    }
}

#[test]
fn android_layout_narrow_editor_labels_rows_with_the_bare_number() {
    let c = ctx();
    let mut f = form(vec![row(1, "08:00", "09:40")]);
    let mut editor = TimeSlotEditorUiState::default();
    let mut available = 0.0;
    let out = manual_output(&c, 216.0, &mut f, &mut editor, &mut available);
    let painted = texts(&out);
    assert!(
        painted.iter().any(|text| text.as_str() == "1"),
        "窄宽节次标签只画数字"
    );
    assert!(
        !painted.iter().any(|text| text.as_str() == "第1节"),
        "窄宽下不写整句节次"
    );
}
