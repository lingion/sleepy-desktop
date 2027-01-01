use sleepy_app::glass_host::neutral_blur::{FloatGridEffects, GridBlurCapture};
use sleepy_app::screens::schedule::float_drag::{CourseFloatState, FloatLift};
use sleepy_core::model::Course;

fn lifted() -> CourseFloatState {
    let mut state = CourseFloatState::default();
    state.lift(
        Course {
            id: 1,
            course_name: "数学".into(),
            ..Default::default()
        },
        FloatLift {
            day: 1,
            week: 3,
            start_node: 1,
            end_node: 2,
            x: 30.0,
            y: 80.0,
            width: 70.0,
            height: 80.0,
            is_grey: false,
        },
    );
    state
}

#[test]
fn lifted_host_animates_to_twenty_and_dragging_snaps_to_zero() {
    let mut effect = FloatGridEffects::default();
    effect.set_gpu_limit(Some(8192));
    let mut state = lifted();
    assert_eq!(effect.frame(&state, Some(1), 3, 0.0).radius_dp, 0.0);
    let entering = effect.frame(&state, Some(1), 3, 0.016);
    assert!(entering.radius_dp > 0.0 && entering.radius_dp < 20.0);
    assert!(entering.repaint);
    let settled = effect.frame(&state, Some(1), 3, 1.0);
    assert_eq!(settled.radius_dp, 20.0);
    assert_eq!(settled.scrim_alpha(true), 0.12);
    assert_eq!(settled.scrim_alpha(false), 0.35);
    assert!(!settled.repaint);
    state.dragging = true;
    let dragging = effect.frame(&state, Some(1), 3, 1.001);
    assert_eq!(dragging.radius_dp, 0.0);
    assert!(!dragging.repaint);
    assert_eq!(effect.frame(&state, Some(1), 4, 1.1).radius_dp, 0.0);
}

#[test]
fn no_gpu_uses_low_api_scrim_and_scope_changes_cannot_reuse_an_old_frame() {
    let mut effect = FloatGridEffects::default();
    let mut state = lifted();
    effect.frame(&state, Some(1), 3, 0.0);
    let frame = effect.frame(&state, Some(1), 3, 1.0);
    assert!(frame.plan(egui::vec2(320.0, 480.0), 2.0).is_none());
    assert_eq!(frame.scrim_alpha(false), 0.35);
    effect.set_gpu_limit(Some(1024));
    let frame = effect.frame(&state, Some(1), 3, 1.1);
    assert!(frame.plan(egui::vec2(320.0, 480.0), 2.0).is_some());
    assert_eq!(
        frame.plan(egui::vec2(300.0, 400.0), 2.0).unwrap().size_px,
        [600, 800]
    );
    assert!(frame.plan(egui::vec2(640.0, 480.0), 2.0).is_none());
    assert_eq!(effect.frame(&state, Some(2), 3, 1.2).radius_dp, 0.0);
    state.dismiss();
    effect.frame(&state, Some(2), 3, 1.3);
    assert_eq!(effect.frame(&state, Some(2), 3, 2.3).radius_dp, 0.0);
    effect.reset();
    assert_eq!(effect.frame(&state, Some(1), 3, 3.0).radius_dp, 0.0);
}

#[test]
fn grid_capture_excludes_topbar_and_blur_is_below_clear_card_and_menu() {
    let ctx = egui::Context::default();
    sleepy_app::theme::fonts::install_fonts(&ctx);
    let input = |time| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(500.0, 700.0),
        )),
        time: Some(time),
        ..Default::default()
    };
    let paint = |ui: &mut egui::Ui| {
        let rect = egui::Rect::from_min_size(egui::pos2(20.0, 60.0), egui::vec2(320.0, 480.0));
        ui.painter().rect_filled(
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 40.0)),
            0.0,
            egui::Color32::RED,
        );
        let capture = GridBlurCapture::begin(ui);
        ui.painter().rect_filled(rect, 16.0, egui::Color32::BLUE);
        let recorded = capture.read(ui.ctx()).unwrap();
        assert_eq!(recorded.rect, rect);
        assert_eq!(recorded.scene.len(), 1);
        assert!(matches!(&recorded.scene[0].shape, egui::Shape::Rect(r)
            if r.corner_radius == egui::CornerRadius::ZERO));
        assert_eq!(
            recorded.scene[0].shape.visual_bounding_rect().min,
            egui::Pos2::ZERO
        );
        let mut effect = FloatGridEffects::default();
        effect.set_gpu_limit(Some(8192));
        let mut state = lifted();
        effect.frame(&state, Some(1), 3, 0.0);
        let frame = effect.frame(&state, Some(1), 3, 1.0);
        capture.paint(ui, frame, &sleepy_app::theme::palette::light_scheme());
        let mut paint_state = state.clone();
        paint_state.x += rect.min.x;
        paint_state.y += rect.min.y;
        sleepy_app::render::float_host::paint_float_card(
            ui,
            &paint_state,
            &Default::default(),
            &sleepy_app::theme::palette::light_scheme(),
            &Default::default(),
            false,
            |_| 0xFF00FF00,
        );
        let _ = sleepy_app::render::float_host::show_float_actions(ui, &mut state, rect.min, false);
        ui.painter().rect_filled(
            egui::Rect::from_min_size(egui::pos2(0.0, 620.0), egui::vec2(500.0, 60.0)),
            0.0,
            egui::Color32::YELLOW,
        );
    };
    let mut warmup = ctx.run_ui(input(0.0), paint);
    warmup.textures_delta.clear();
    let mut output = ctx.run_ui(input(1.0), paint);
    let at = |color| {
        output
            .shapes
            .iter()
            .position(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == color))
            .unwrap()
    };
    let blur = output
        .shapes
        .iter()
        .position(|s| matches!(&s.shape, egui::Shape::Callback(_)))
        .unwrap();
    assert!(at(egui::Color32::RED) < at(egui::Color32::BLUE));
    assert!(at(egui::Color32::BLUE) < blur);
    assert!(blur < at(egui::Color32::GREEN));
    assert!(blur < at(egui::Color32::YELLOW));
    let menu = output.shapes.iter().position(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == sleepy_app::render::strings::resolve_string("occurrence_delete"))).unwrap();
    assert!(blur < menu);
    output.textures_delta.clear();
}

#[test]
fn logical_renderer_keeps_grid_and_paints_low_api_scrim_without_callback() {
    let ctx = egui::Context::default();
    let mut effect = FloatGridEffects::default();
    let state = lifted();
    effect.frame(&state, Some(1), 3, 0.0);
    let frame = effect.frame(&state, Some(1), 3, 1.0);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let capture = GridBlurCapture::begin(ui);
        ui.painter().rect_filled(
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0)),
            16.0,
            egui::Color32::BLUE,
        );
        assert!(!capture.paint(
            ui,
            frame.clone(),
            &sleepy_app::theme::palette::light_scheme()
        ));
    });
    assert!(!output
        .shapes
        .iter()
        .any(|s| matches!(&s.shape, egui::Shape::Callback(_))));
    let scrim = sleepy_app::render::theme::with_alpha(
        sleepy_app::theme::palette::light_scheme().scrim,
        0.35,
    );
    assert!(output
        .shapes
        .iter()
        .any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == scrim)));
    output.textures_delta.clear();
}
