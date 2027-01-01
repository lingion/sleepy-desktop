//! ColorPickerDialog 绘制面几何锁。
//! 基线 ColorPickerDialog.kt: SVPanel height 200dp(:106-110), HueSlider height 48dp(:117-121),
//! 预览圆 size 40dp(:129-134), 内容列 spacedBy 12dp(:95)。
//! 外壳改 `course_edit_modal`(带遮罩 egui::Modal)后: SV 面板/色相条改连续渐变
//! Mesh(不再是定宽纯色矩形格), 按 Shape::Mesh 的包围盒高度定位, 不再靠
//! 260/64 宽的矩形找。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::render::edit_paint::{
    show_color_picker, show_color_picker_with_id, CourseEditAction,
};
use sleepy_app::screens::edit::color_picker::ColorPickerState;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;

fn input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 700.0),
        )),
        ..Default::default()
    }
}

/// `egui::Modal` 首帧不可交互(测量/淡入帧), 取第二帧的绘制输出。
fn record_picker(picker: &mut ColorPickerState) -> egui::FullOutput {
    let c = Context::default();
    install_fonts(&c);
    let scheme = light_scheme();
    let mut out = egui::FullOutput::default();
    for _ in 0..3 {
        out = c.run_ui(input(), |ui| {
            show_color_picker(ui, &scheme, picker, "课程颜色");
        });
        out.textures_delta.clear();
    }
    out
}

#[test]
fn sibling_picker_windows_keep_distinct_controls() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let mut pickers = [
        ColorPickerState::new("#FFFF0000"),
        ColorPickerState::new("#FF00FF00"),
    ];
    let mut roots = [egui::Id::NULL; 2];
    for _ in 0..4 {
        let mut output = ctx.run_ui(input(), |ui| {
            for (index, picker) in pickers.iter_mut().enumerate() {
                ui.push_id(("picker-test", index), |ui| {
                    roots[index] = ui.make_persistent_id(("color-picker", "same title"));
                    show_color_picker(ui, &scheme, picker, "same title");
                });
            }
        });
        output.textures_delta.clear();
    }
    assert_ne!(roots[0], roots[1]);
    let mut controls = std::collections::HashSet::new();
    let mut layers = Vec::new();
    for root in roots {
        for salt in ["color-picker-sv", "color-picker-hue"] {
            let id = root.with(salt);
            let response = ctx.read_response(id).expect("painted picker control");
            assert_eq!(response.id, id);
            assert!(controls.insert(id), "picker controls must not share an ID");
            if salt == "color-picker-hue" {
                layers.push(response.layer_id);
            }
        }
    }
    assert_ne!(layers[0], layers[1]);
}

fn rects(out: &egui::FullOutput) -> Vec<egui::Rect> {
    out.shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) => Some(r.rect),
            _ => None,
        })
        .collect()
}

/// (center, radius) 按绘制顺序。
fn circles(out: &egui::FullOutput) -> Vec<(egui::Pos2, f32)> {
    out.shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Circle(circle) => Some((circle.center, circle.radius)),
            _ => None,
        })
        .collect()
}

/// SV 面板/色相条渐变改画成 `egui::Mesh`(四角圆角遮罩补片也是小 Mesh), 取
/// 每个 Mesh 的包围盒, 按高度区分: 面板高 200, 色相条高 48, 圆角补片远小于
/// 两者(半径 16 量级)。
fn mesh_bounds(out: &egui::FullOutput) -> Vec<egui::Rect> {
    out.shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Mesh(m) => Some(m.calc_bounds()),
            _ => None,
        })
        .collect()
}

#[test]
fn hue_slider_is_48dp_tall() {
    // HueSlider modifier .height(48.dp) (:120)。色相条现由一个横向渐变 Mesh 组成。
    let mut picker = ColorPickerState::new("#FF6750A4");
    let out = record_picker(&mut picker);
    let strip = mesh_bounds(&out)
        .into_iter()
        .map(|r| r.height())
        .find(|h| (40.0..60.0).contains(h))
        .expect("色相条应被绘制");
    assert!((strip - 48.0).abs() < 0.01, "色相条高 48, 实际 {strip}");
}

#[test]
fn sv_panel_is_200dp_tall() {
    // SVPanel .height(200.dp) (:108)。SV 面板现由一个渐变 Mesh 组成。
    let mut picker = ColorPickerState::new("#FF6750A4");
    let out = record_picker(&mut picker);
    let panel = mesh_bounds(&out)
        .into_iter()
        .map(|r| r.height())
        .find(|h| *h > 150.0)
        .expect("SV 面板应被绘制");
    assert!((panel - 200.0).abs() < 0.01, "SV 面板高 200, 实际 {panel}");
}

#[test]
fn preview_circle_is_40dp() {
    // 预览 Box .size(40.dp).clip(CircleShape) (:131-132) → 半径 20。
    // 窗口淡入会给填充色乘透明度, 故按半径而非颜色取圆(指示器半径 ≤ 10)。
    let mut picker = ColorPickerState::new("#FF6750A4");
    let out = record_picker(&mut picker);
    let radii: Vec<f32> = circles(&out)
        .into_iter()
        .map(|c| c.1)
        .filter(|r| *r > 11.0)
        .collect();
    assert_eq!(radii.len(), 1, "大于指示器的圆只应有预览圆, 实际 {radii:?}");
    let radius = radii[0];
    assert!((radius - 20.0).abs() < 0.01, "预览圆半径 20, 实际 {radius}");
}

#[test]
fn sv_panel_draws_indicator_at_saturation_value() {
    // SVPanel 指示器: cx = s*width, cy = (1-v)*height, 白圆 r10 + 黑 hairline 描边 r10(:195-202)。
    // 面板宽=弹窗 content_width(随外壳布局决定, 不再是写死的 260), 从同一次
    // 绘制的面板 Mesh 包围盒读出实际宽高, 不单独假定具体数值。
    let mut a = ColorPickerState::new("#FF6750A4");
    a.set_sv(0.0, 1.0);
    let out_a = record_picker(&mut a);
    let panel = mesh_bounds(&out_a)
        .into_iter()
        .find(|r| r.height() > 150.0)
        .expect("SV 面板应被绘制");
    let mut b = ColorPickerState::new("#FF6750A4");
    b.set_sv(1.0, 0.0);
    let pa = circles(&out_a)
        .into_iter()
        .filter(|c| (c.1 - 10.0).abs() < 0.01)
        .collect::<Vec<_>>();
    let pb = circles(&record_picker(&mut b))
        .into_iter()
        .filter(|c| (c.1 - 10.0).abs() < 0.01)
        .collect::<Vec<_>>();
    assert!(
        pa.len() >= 2 && pb.len() >= 2,
        "SV 指示器应有白圆与描边两个 r10 圆"
    );
    assert!(
        (pb[0].0.x - pa[0].0.x - panel.width()).abs() < 0.01
            && (pb[0].0.y - pa[0].0.y - panel.height()).abs() < 0.01,
        "s:0→1 / v:1→0 指示器应位移 ({}, {}), 实际 {:?}",
        panel.width(),
        panel.height(),
        pb[0].0 - pa[0].0
    );
}

#[test]
fn hue_slider_draws_thumb_at_hue_fraction() {
    // HueSlider 指示器: cx = hue/360*width, cy = height/2, 白圆 r10 + 色相圆 r8(:262-270)。
    // 色相条宽同样读自其 Mesh 包围盒, 不写死 260。
    let mut a = ColorPickerState::new("#FFFF0000");
    a.set_hue(0.0);
    let out_a = record_picker(&mut a);
    let strip = mesh_bounds(&out_a)
        .into_iter()
        .find(|r| (40.0..60.0).contains(&r.height()))
        .expect("色相条应被绘制");
    let mut b = ColorPickerState::new("#FFFF0000");
    b.set_hue(180.0);
    let find_inner =
        |out: &egui::FullOutput| circles(out).into_iter().find(|c| (c.1 - 8.0).abs() < 0.01);
    let ca = find_inner(&out_a).expect("色相指示器内圆 r8 应被绘制");
    let cb = find_inner(&record_picker(&mut b)).expect("色相指示器内圆 r8 应被绘制");
    assert!(
        (cb.0.x - ca.0.x - strip.width() / 2.0).abs() < 0.01 && (cb.0.y - ca.0.y).abs() < 0.01,
        "hue 0→180 指示器应右移 {}, 实际 {:?}",
        strip.width() / 2.0,
        cb.0 - ca.0
    );
}

#[test]
fn hue_ghost_is_double_stroke_bar_only_when_dragged_off_baseline() {
    // 幽灵: 黑 0.85 描边条(宽 2+2*1=4) + 白 0.95 芯条(宽 2), 满高 48(:276-293);
    // 拖回基线消失。
    let bars = |picker: &mut ColorPickerState| {
        rects(&record_picker(picker))
            .into_iter()
            .filter(|r| {
                (r.height() - 48.0).abs() < 0.01 && (r.width() - 4.0).abs() < 0.01
                    || (r.height() - 48.0).abs() < 0.01 && (r.width() - 2.0).abs() < 0.01
            })
            .count()
    };
    let mut at_baseline = ColorPickerState::new("#FFFF0000");
    assert_eq!(bars(&mut at_baseline), 0, "基线处不应出现幽灵条");
    let mut dragged = ColorPickerState::new("#FFFF0000");
    dragged.set_hue(180.0);
    assert_eq!(bars(&mut dragged), 2, "拖离基线应出现黑描边条 + 白芯条");
}

#[test]
fn hex_text_uses_label_large_style() {
    // 预览行 hex 文本: MaterialTheme.typography.labelLarge, onSurfaceVariant(:136-140)。
    use sleepy_app::theme::type_scale::{text_format, TypeToken};
    let expected = text_format(TypeToken::LabelLarge);
    let mut picker = ColorPickerState::new("#FF6750A4");
    let out = record_picker(&mut picker);
    let format = out
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text == "#FF6750A4" => {
                Some(t.galley.job.sections[0].format.clone())
            }
            _ => None,
        })
        .expect("hex 文本应被绘制");
    assert_eq!(
        format.font_id, expected.font_id,
        "hex 文本字体应为 labelLarge"
    );
    assert!(
        (format.extra_letter_spacing - expected.extra_letter_spacing).abs() < 0.001,
        "hex 文本字距应为 labelLarge 的 {}, 实际 {}",
        expected.extra_letter_spacing,
        format.extra_letter_spacing
    );
}

/// 移动→按下→抬起三帧点击(`egui::Modal` 首帧不可交互, 调用前应先空画过
/// 若干帧); 返回最后一帧的绘制输出与动作。
fn three_frame_click(
    c: &Context,
    scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
    picker: &mut ColorPickerState,
    pos: egui::Pos2,
) -> (egui::FullOutput, Option<CourseEditAction>) {
    let mut action = None;
    let mut out = c.run_ui(
        RawInput {
            events: vec![Event::PointerMoved(pos)],
            ..input()
        },
        |ui| {
            action = show_color_picker(ui, scheme, picker, "课程颜色");
        },
    );
    out.textures_delta.clear();
    out = c.run_ui(
        RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            }],
            ..input()
        },
        |ui| {
            action = show_color_picker(ui, scheme, picker, "课程颜色");
        },
    );
    out.textures_delta.clear();
    out = c.run_ui(
        RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            }],
            ..input()
        },
        |ui| {
            action = show_color_picker(ui, scheme, picker, "课程颜色");
        },
    );
    out.textures_delta.clear();
    (out, action)
}

#[test]
fn clicking_sv_panel_center_sets_saturation_and_value_near_half() {
    // 安卓 SVPanel 除拖动外还有 detectTapGestures(:160-166), 单击面板中心
    // 应取 s≈0.5, v≈0.5(中心点)。
    let c = Context::default();
    install_fonts(&c);
    let scheme = light_scheme();
    let mut picker = ColorPickerState::new("#FF6750A4");
    // 空画两帧(Modal 首帧不可交互, 第二帧起才能正常交互)。
    for _ in 0..2 {
        let mut out = c.run_ui(input(), |ui| {
            show_color_picker(ui, &scheme, &mut picker, "课程颜色");
        });
        out.textures_delta.clear();
    }
    let warm = c.run_ui(input(), |ui| {
        show_color_picker(ui, &scheme, &mut picker, "课程颜色");
    });
    let panel = mesh_bounds(&warm)
        .into_iter()
        .find(|r| r.height() > 150.0)
        .expect("SV 面板应被绘制");
    let center = panel.center();
    let (_, action) = three_frame_click(&c, &scheme, &mut picker, center);
    assert_eq!(action, None, "面板内点击不应产生弹窗级动作");
    assert!(
        (picker.saturation - 0.5).abs() < 0.05,
        "点面板中心应取 saturation≈0.5, 实际 {}",
        picker.saturation
    );
    assert!(
        (picker.value - 0.5).abs() < 0.05,
        "点面板中心应取 value≈0.5, 实际 {}",
        picker.value
    );
}

#[test]
fn clicking_outside_modal_returns_picker_cancel() {
    // 外壳换 course_edit_modal(带遮罩), 点遮罩等同安卓 onDismissRequest,
    // 对应 PickerCancel。视口 900x700, 弹窗最大宽 560 居中, (4,4) 必在弹窗外。
    let c = Context::default();
    install_fonts(&c);
    let scheme = light_scheme();
    let mut picker = ColorPickerState::new("#FF6750A4");
    for _ in 0..2 {
        let mut out = c.run_ui(input(), |ui| {
            show_color_picker(ui, &scheme, &mut picker, "课程颜色");
        });
        out.textures_delta.clear();
    }
    let outside = egui::pos2(4.0, 4.0);
    let (_, action) = three_frame_click(&c, &scheme, &mut picker, outside);
    assert_eq!(
        action,
        Some(CourseEditAction::PickerCancel),
        "点遮罩应得到 PickerCancel"
    );
}

#[test]
fn cancel_button_is_left_of_confirm_and_both_48_tall() {
    // show_dialog_actions 按钮高 48(`DIALOG_ACTION_HEIGHT_DP`), 取消在左、
    // 确定在右(对位安卓 AlertDialog dismissButton 左 / confirmButton 右)。
    let mut picker = ColorPickerState::new("#FF6750A4");
    let out = record_picker(&mut picker);
    use sleepy_app::render::strings::resolve_string;
    let cancel = resolve_string("cancel");
    let confirm = resolve_string("ok");
    let find_button_rect = |label: &str| -> egui::Rect {
        let text_center = out
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() / 2.0),
                _ => None,
            })
            .unwrap_or_else(|| panic!("按钮文字 {label} 应被绘制"));
        rects(&out)
            .into_iter()
            .find(|r| (r.height() - 48.0).abs() < 0.01 && r.contains(text_center))
            .unwrap_or_else(|| panic!("按钮 {label} 的高 48 底色矩形应被绘制"))
    };
    let cancel_rect = find_button_rect(&cancel);
    let confirm_rect = find_button_rect(&confirm);
    assert!(
        (cancel_rect.height() - 48.0).abs() < 0.01 && (confirm_rect.height() - 48.0).abs() < 0.01,
        "两键高都应为 48, 实际取消 {} 确定 {}",
        cancel_rect.height(),
        confirm_rect.height()
    );
    assert!(
        cancel_rect.right() <= confirm_rect.left() + 0.01,
        "取消键应在确定键左边, 取消 {cancel_rect:?} 确定 {confirm_rect:?}"
    );
}

fn glass_theme() -> sleepy_app::render::dialog_shell::DialogTheme {
    sleepy_app::render::dialog_shell::DialogTheme {
        style: sleepy_app::shell::nav::UiStyle::LiquidGlass,
        dark: false,
        tier: Some(sleepy_glass::pipeline::decide::PipelineTier::Full),
    }
}

fn run_glass_frame(
    c: &Context,
    scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
    picker: &mut ColorPickerState,
    picker_id: egui::Id,
    raw: RawInput,
) -> (egui::FullOutput, Option<CourseEditAction>) {
    let mut action = None;
    let out = c.run_ui(raw, |ui| {
        let ctx = ui.ctx().clone();
        action = sleepy_app::render::dialog_shell::with_dialog_theme(&ctx, glass_theme(), || {
            show_color_picker_with_id(ui, scheme, picker, "课程颜色", picker_id)
        });
    });
    (out, action)
}

fn flatten_shapes(out: &egui::FullOutput) -> Vec<&Shape> {
    fn walk<'a>(shape: &'a Shape, into: &mut Vec<&'a Shape>) {
        match shape {
            Shape::Vec(children) => {
                for child in children {
                    walk(child, into);
                }
            }
            other => into.push(other),
        }
    }
    let mut into = Vec::new();
    for clipped in &out.shapes {
        walk(&clipped.shape, &mut into);
    }
    into
}

#[test]
fn glass_picker_uses_glass_panel_with_rounded_sv() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let mut picker = ColorPickerState::new("#FF6750A4");
    let picker_id = egui::Id::unique("glass-picker-test");
    let mut out = egui::FullOutput::default();
    for _ in 0..4 {
        let (mut frame, _) = run_glass_frame(&ctx, &scheme, &mut picker, picker_id, input());
        frame.textures_delta.clear();
        out = frame;
    }
    let shapes = flatten_shapes(&out);
    assert!(
        shapes.iter().any(|s| matches!(s, Shape::Callback(_))),
        "玻璃外壳应绘制 Callback"
    );
    assert!(
        shapes
            .iter()
            .any(|s| matches!(s, Shape::Text(t) if t.galley.text() == "课程颜色")),
        "标题应被绘制"
    );
    let rect = ctx
        .read_response(picker_id.with("color-picker-sv"))
        .expect("玻璃面板 SV 控件应被绘制")
        .rect;
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ];
    let meshes: Vec<&egui::Mesh> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Mesh(m) => Some(&**m),
            _ => None,
        })
        .collect();
    for mesh in &meshes {
        for vertex in &mesh.vertices {
            for corner in corners {
                assert!(
                    vertex.pos.distance(corner) >= 0.5,
                    "玻璃 SV 面板不应有直角顶点, 实际 {:?}",
                    vertex.pos
                );
            }
        }
    }
    assert!(
        meshes
            .iter()
            .any(|mesh| (mesh.calc_bounds().height() - rect.height()).abs() < 0.5),
        "应存在一个与 SV 面板等高的渐变 Mesh"
    );
}

#[test]
fn glass_picker_cancel_returns_cancel() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let mut picker = ColorPickerState::new("#FF6750A4");
    let picker_id = egui::Id::unique("glass-picker-cancel-test");
    let mut out = egui::FullOutput::default();
    for _ in 0..4 {
        let (mut frame, _) = run_glass_frame(&ctx, &scheme, &mut picker, picker_id, input());
        frame.textures_delta.clear();
        out = frame;
    }
    let cancel = sleepy_app::render::strings::resolve_string("cancel");
    let center = flatten_shapes(&out)
        .into_iter()
        .find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == cancel.as_str() => {
                Some(t.pos + t.galley.rect.center().to_vec2())
            }
            _ => None,
        })
        .expect("取消按钮文字应被绘制");
    let press = RawInput {
        events: vec![
            Event::PointerMoved(center),
            Event::PointerButton {
                pos: center,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..input()
    };
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: center,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..input()
    };
    let mut actions = Vec::new();
    for raw in [press, release] {
        let (mut frame, action) = run_glass_frame(&ctx, &scheme, &mut picker, picker_id, raw);
        frame.textures_delta.clear();
        actions.push(action);
    }
    assert!(
        actions.contains(&Some(CourseEditAction::PickerCancel)),
        "点取消应返回 PickerCancel, 实际 {actions:?}"
    );
}
