#[path = "support/p10.rs"]
mod p10;

use sleepy_app::render::choice_menu::{paint_glass_menu, ChoiceOption};
use sleepy_app::render::settings::set_settings_material_tier;
use sleepy_glass::pipeline::decide::PipelineTier;

fn callbacks_for(shape: &egui::Shape, rect: egui::Rect) -> usize {
    match shape {
        egui::Shape::Callback(callback) => usize::from(callback.rect == rect),
        egui::Shape::Vec(shapes) => shapes.iter().map(|shape| callbacks_for(shape, rect)).sum(),
        _ => 0,
    }
}

#[test]
fn menu_carrier_uses_reported_gpu_tier_and_explicit_cpu_fallback() {
    let rect = egui::Rect::from_min_size(egui::pos2(25.0, 40.0), egui::vec2(250.0, 160.0));
    for tier in [
        None,
        Some(PipelineTier::TintOnly),
        Some(PipelineTier::Full),
        Some(PipelineTier::BlurVibrancy),
    ] {
        let ctx = egui::Context::default();
        set_settings_material_tier(&ctx, tier);
        let output = p10::run_ui(&ctx, Default::default(), |ui| {
            paint_glass_menu(
                ui,
                &sleepy_app::theme::palette::light_scheme(),
                rect,
                &[ChoiceOption::new("one", "One")],
                "one",
                None,
            );
        });
        let callbacks: usize = output
            .shapes
            .iter()
            .map(|shape| callbacks_for(&shape.shape, rect))
            .sum();
        assert_eq!(
            callbacks,
            usize::from(matches!(
                tier,
                Some(PipelineTier::Full | PipelineTier::BlurVibrancy)
            ))
        );
        assert!(output.shapes.len() > 2);
    }
}

#[test]
fn classic_menu_does_not_register_optical_callbacks() {
    let ctx = egui::Context::default();
    let output = p10::run_ui(&ctx, Default::default(), |ui| {
        sleepy_app::render::choice_menu::paint_material_menu(
            ui,
            &sleepy_app::theme::palette::light_scheme(),
            egui::Rect::from_min_size(egui::pos2(25.0, 40.0), egui::vec2(250.0, 160.0)),
            &[],
            "",
            true,
        );
    });
    assert!(output
        .shapes
        .iter()
        .all(|shape| !matches!(shape.shape, egui::Shape::Callback(_))));
}

#[test]
fn transient_popup_carrier_fades_through_the_shared_cpu_material() {
    let ctx = egui::Context::default();
    set_settings_material_tier(&ctx, Some(PipelineTier::Full));
    let rect = egui::Rect::from_min_size(egui::pos2(25.0, 40.0), egui::vec2(250.0, 160.0));
    let output = p10::run_ui(&ctx, Default::default(), |ui| {
        ui.multiply_opacity(0.5);
        paint_glass_menu(
            ui,
            &sleepy_app::theme::palette::light_scheme(),
            rect,
            &[],
            "",
            None,
        );
    });
    assert_eq!(
        output
            .shapes
            .iter()
            .map(|shape| callbacks_for(&shape.shape, rect))
            .sum::<usize>(),
        0
    );
    assert!(output
        .shapes
        .iter()
        .any(|shape| !matches!(shape.shape, egui::Shape::Callback(_) | egui::Shape::Noop)));
}
