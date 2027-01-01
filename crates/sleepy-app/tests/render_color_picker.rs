//! ColorPickerDialog 绘制面几何锁。
//! 基线 ColorPickerDialog.kt: SVPanel height 200dp(:106-110), HueSlider height 48dp(:117-121),
//! 预览圆 size 40dp(:129-134), 内容列 spacedBy 12dp(:95)。

use egui::{Context, RawInput, Shape};
use sleepy_app::render::edit_paint::show_color_picker;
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

/// Window 首帧是尺寸测量帧, 取第二帧的绘制输出。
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

#[test]
fn hue_slider_is_48dp_tall() {
    // HueSlider modifier .height(48.dp) (:120)。色相条由 64 段等宽矩形组成。
    let mut picker = ColorPickerState::new("#FF6750A4");
    let out = record_picker(&mut picker);
    let strip = rects(&out)
        .into_iter()
        .filter(|r| (r.width() - 260.0 / 64.0).abs() < 0.01)
        .map(|r| r.height())
        .next()
        .expect("色相条应被绘制");
    assert!((strip - 48.0).abs() < 0.01, "色相条高 48, 实际 {strip}");
}

#[test]
fn sv_panel_is_200dp_tall() {
    // SVPanel .height(200.dp) (:108)。SV 面板当前由 16 行色块组成。
    let mut picker = ColorPickerState::new("#FF6750A4");
    let out = record_picker(&mut picker);
    let cell = rects(&out)
        .into_iter()
        .filter(|r| (r.width() - 260.0 / 16.0).abs() < 0.01)
        .map(|r| r.height())
        .next()
        .expect("SV 面板应被绘制");
    assert!(
        (cell * 16.0 - 200.0).abs() < 0.01,
        "SV 面板高 200, 实际 {}",
        cell * 16.0
    );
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
    let mut a = ColorPickerState::new("#FF6750A4");
    a.set_sv(0.0, 1.0);
    let mut b = ColorPickerState::new("#FF6750A4");
    b.set_sv(1.0, 0.0);
    let pa = circles(&record_picker(&mut a))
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
        (pb[0].0.x - pa[0].0.x - 260.0).abs() < 0.01
            && (pb[0].0.y - pa[0].0.y - 200.0).abs() < 0.01,
        "s:0→1 / v:1→0 指示器应位移 (260, 200), 实际 {:?}",
        pb[0].0 - pa[0].0
    );
}

#[test]
fn hue_slider_draws_thumb_at_hue_fraction() {
    // HueSlider 指示器: cx = hue/360*width, cy = height/2, 白圆 r10 + 色相圆 r8(:262-270)。
    let mut a = ColorPickerState::new("#FFFF0000");
    a.set_hue(0.0);
    let mut b = ColorPickerState::new("#FFFF0000");
    b.set_hue(180.0);
    let find = |picker: &mut ColorPickerState| {
        circles(&record_picker(picker))
            .into_iter()
            .find(|c| (c.1 - 8.0).abs() < 0.01)
    };
    let ca = find(&mut a).expect("色相指示器内圆 r8 应被绘制");
    let cb = find(&mut b).expect("色相指示器内圆 r8 应被绘制");
    assert!(
        (cb.0.x - ca.0.x - 130.0).abs() < 0.01 && (cb.0.y - ca.0.y).abs() < 0.01,
        "hue 0→180 指示器应右移 130, 实际 {:?}",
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
