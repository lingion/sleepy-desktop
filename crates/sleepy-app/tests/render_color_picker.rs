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

fn rects(out: &egui::FullOutput) -> Vec<egui::Rect> {
    out.shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) => Some(r.rect),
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
    // 窗口淡入会给填充色乘透明度, 故按形状而非颜色取圆(窗口内只有预览一个圆)。
    let mut picker = ColorPickerState::new("#FF6750A4");
    let out = record_picker(&mut picker);
    let radius = out
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Circle(circle) => Some(circle.radius),
            _ => None,
        })
        .expect("预览圆应被绘制");
    assert!((radius - 20.0).abs() < 0.01, "预览圆半径 20, 实际 {radius}");
}
