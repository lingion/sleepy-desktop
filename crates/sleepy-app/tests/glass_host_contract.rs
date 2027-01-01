//! glass_host 帧规划纯逻辑契约(不触 GPU)。
//! 层序真源: GlassHost.kt drawPrefix(背景/源段先于玻璃消费)、scenes.rs 不变量;
//! Dock 四层真源: LiquidGlassNavigationBar.kt(platter→lensBackdrop 合成→lens→lensContent)。

use sleepy_app::glass_host::plan::{
    dock_fallback_paint, plan_frame, CaptureRequest, CaptureRole, DrawTarget, PaneRequest,
    PlanError, Step,
};
use sleepy_glass::fallback::{DOCK_ALPHA_DARK, DOCK_ALPHA_LIGHT};
use sleepy_glass::pipeline::decide::PipelineTier;

fn cap(id: u32, role: CaptureRole) -> CaptureRequest {
    CaptureRequest { id, role }
}

fn pane(id: u32, depth: f32, source: u32) -> PaneRequest {
    PaneRequest {
        id,
        depth,
        source,
        target: DrawTarget::Screen,
    }
}

#[test]
fn captures_run_before_panes_in_insertion_order() {
    let captures = [
        cap(1, CaptureRole::Backdrop),
        cap(2, CaptureRole::LensContent),
    ];
    let panes = [pane(10, 0.5, 1), pane(11, 2.0, 2)];
    let steps = plan_frame(&captures, &panes).unwrap();
    assert_eq!(
        steps,
        vec![
            Step::Capture(0),
            Step::Capture(1),
            Step::Pane(0),
            Step::Pane(1)
        ]
    );
}

#[test]
fn panes_sorted_by_depth_ascending_stable() {
    let captures = [cap(1, CaptureRole::Backdrop)];
    // 插入序 depth 2,1,2:排序后必须是 1,2(第一个),2(第二个)。
    let panes = [pane(10, 2.0, 1), pane(11, 1.0, 1), pane(12, 2.0, 1)];
    let steps = plan_frame(&captures, &panes).unwrap();
    assert_eq!(
        steps,
        vec![
            Step::Capture(0),
            Step::Pane(1),
            Step::Pane(0),
            Step::Pane(2)
        ]
    );
}

#[test]
fn offscreen_pane_target_must_exist_as_capture() {
    let captures = [
        cap(1, CaptureRole::Backdrop),
        cap(2, CaptureRole::LensBackdrop),
    ];
    let mut platter = pane(10, 1.0, 1);
    platter.target = DrawTarget::Capture(2);
    let lens = pane(11, 2.0, 2);
    let steps = plan_frame(&captures, &[platter, lens]).unwrap();
    assert_eq!(steps.len(), 4);
}

#[test]
fn missing_source_capture_is_error() {
    let captures = [cap(1, CaptureRole::Backdrop)];
    let panes = [pane(10, 1.0, 99)];
    assert_eq!(
        plan_frame(&captures, &panes),
        Err(PlanError::MissingCapture(99))
    );
}

#[test]
fn missing_target_capture_is_error() {
    let captures = [cap(1, CaptureRole::Backdrop)];
    let mut p = pane(10, 1.0, 1);
    p.target = DrawTarget::Capture(99);
    assert_eq!(
        plan_frame(&captures, &[p]),
        Err(PlanError::MissingCapture(99))
    );
}

#[test]
fn empty_requests_plan_empty() {
    assert_eq!(plan_frame(&[], &[]).unwrap(), Vec::new());
}

#[test]
fn dock_fallback_paint_matches_tier_and_theme() {
    // TintOnly:色块 α.72(深)/.88(浅)+1dp 边框;Full/BlurVibrancy 不退化。
    assert!(dock_fallback_paint(PipelineTier::Full).is_none());
    assert!(dock_fallback_paint(PipelineTier::BlurVibrancy).is_none());
    let dark = dock_fallback_paint(PipelineTier::TintOnly).unwrap();
    assert_eq!(dark.tint_alpha(true), DOCK_ALPHA_DARK);
    assert_eq!(dark.tint_alpha(false), DOCK_ALPHA_LIGHT);
    assert_eq!(dark.border_width_px(2.0), 2.0);
    assert_eq!(dark.border_color(true), [1.0, 1.0, 1.0, 0.12]);
    assert_eq!(dark.border_color(false), [0.0, 0.0, 0.0, 31.0 / 255.0]);
}
#[test]
fn render_capture_missing_id_is_result_error() {
    // 执行层与 plan.rs 同一不变量(FINDING 2): 缺失 capture id 必须显式报错,
    // 不许静默空返回——漏一层 = 整块玻璃采样错背景,plan 期的错误在执行期
    // 同样必须可观测。纯逻辑锁 API 形状,不触 GPU。
    use sleepy_app::glass_host::pipeline::GlassHostState;
    use sleepy_app::glass_host::plan::PlanError;
    fn assert_result<F, T>(_: F)
    where
        F: FnOnce(&mut GlassHostState) -> Result<T, PlanError>,
    {
    }
    assert_result(|state| state.capture_target(0));
    assert_eq!(
        GlassHostState::resolve_capture(&[], 3),
        Err(PlanError::MissingCapture(3))
    );
}

#[test]
fn tint_only_pane_shape_is_pure_cpu_centered_stroke() {
    // N2 裁决执行锁(修复轮 2):TintOnly 档纯 CPU 色块绘制,不依赖任何
    // GPU 管线;色块=tint 直 alpha,发丝=Stroke 中心线(StrokeKind::Middle,
    // 0.5dp),对位 GlassControlModifier.kt:266-278。RectShape 是 epaint
    // 纯数据,构造与断言全程不触 GPU。
    use sleepy_app::glass_host::pipeline::tint_only_pane_shape;
    use sleepy_glass::pipeline::wire::{fallback_uniform, FallbackInput};
    let input = FallbackInput {
        origin_px: [0.0, 0.0],
        density: 2.0,
        sampling: [0.0, 0.0, 0.5, 0.5, 0.5, 0.5, 99.5, 59.5],
        atlas_size_px: [100.0, 60.0],
        pane_size_dp: [50.0, 30.0],
        tint: [1.0, 1.0, 1.0, 0.5],
        corners_dp: [12.0, 12.0, 12.0, 12.0],
        border: [0.0, 0.0, 0.0, 0.12],
    };
    let f = fallback_uniform(&input, PipelineTier::TintOnly);
    let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(50.0, 30.0));
    let shape = tint_only_pane_shape(rect, &f, 2.0);
    assert_eq!(shape.rect, rect);
    assert_eq!(
        shape.stroke_kind,
        egui::epaint::StrokeKind::Middle,
        "中心线跨内外各 0.25dp"
    );
    assert_eq!(
        shape.stroke.width, 0.5,
        "0.5dp 发丝(params.y=1px ÷ density=2)"
    );
    assert_eq!(shape.fill.a(), 128, "tint α=0.5 → 128/255");
    assert_eq!(shape.stroke.color.a(), 31, "border α=0.12 → 31/255(取整)");
    assert_eq!(shape.corner_radius.nw, 12);
}

#[test]
fn tint_only_tier_never_selects_gpu_pipeline() {
    // N2 决策一致性(执行层视角):pipeline_init_failed=true 时 decide_tier
    // 必裁 TintOnly;TintOnly 的绘制入口是 tint_only_pane_shape(纯 CPU),
    // 不是 fallback_pipeline。锁「决策档可被无管线执行」这条链的两端。
    use sleepy_glass::pipeline::decide::{decide_tier, PipelineFailure};
    let tier = decide_tier(PipelineFailure {
        shader_compile_failed: false,
        pipeline_init_failed: true,
        blur_unavailable: false,
    });
    assert_eq!(tier, PipelineTier::TintOnly);
    // dock 背板同档退色块(plan.rs 直通),同样无管线。
    assert!(dock_fallback_paint(tier).is_some());
}

#[test]
fn tint_only_gradient_uses_pane_coordinates_and_splits_at_each_stop() {
    use sleepy_app::glass_host::pipeline::tint_only_pane_shapes;
    use sleepy_glass::fallback::with_hairline_gradient;
    use sleepy_glass::material::LiquidGlassRim;
    use sleepy_glass::pipeline::wire::{fallback_uniform, FallbackInput};

    let input = FallbackInput {
        origin_px: [0.0; 2],
        density: 2.0,
        sampling: [0.0; 8],
        atlas_size_px: [320.0, 160.0],
        pane_size_dp: [160.0, 80.0],
        tint: [1.0, 1.0, 1.0, 0.5],
        corners_dp: [24.0; 4],
        border: [0.0, 0.0, 0.0, 0.09],
    };
    let f = with_hairline_gradient(
        fallback_uniform(&input, PipelineTier::TintOnly),
        &LiquidGlassRim::menu(false),
        24.0,
    );
    let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(160.0, 80.0));
    let egui::Shape::Path(path) = tint_only_pane_shapes(rect, &f, 2.0) else {
        panic!("gradient pane must remain a CPU path");
    };
    assert!(path.closed);
    assert_eq!(path.fill.a(), 128);
    assert_eq!(path.stroke.width, 0.5);
    assert_eq!(path.stroke.kind, egui::epaint::StrokeKind::Middle);
    let egui::epaint::ColorMode::UV(color_at) = &path.stroke.color else {
        panic!("rim must retain the horizontal gradient");
    };
    for (x, alpha) in [
        (10.0, 64),
        (16.0, 38),
        (34.0, 23),
        (146.0, 23),
        (164.0, 38),
        (170.0, 64),
    ] {
        // UV bounds include antialiasing; the gradient must retain pane bounds.
        assert_eq!(color_at(rect.expand(5.0), egui::pos2(x, 20.0)).a(), alpha);
        assert!(
            path.points.iter().any(|p| (p.x - x).abs() < 1e-4),
            "missing stop at {x}"
        );
    }
    let legacy = fallback_uniform(&input, PipelineTier::TintOnly);
    assert!(matches!(
        tint_only_pane_shapes(rect, &legacy, 2.0),
        egui::Shape::Rect(_)
    ));
}
