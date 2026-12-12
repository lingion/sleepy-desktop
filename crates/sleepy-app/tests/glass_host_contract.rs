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
    PaneRequest { id, depth, source, target: DrawTarget::Screen }
}

#[test]
fn captures_run_before_panes_in_insertion_order() {
    let captures = [cap(1, CaptureRole::Backdrop), cap(2, CaptureRole::LensContent)];
    let panes = [pane(10, 0.5, 1), pane(11, 2.0, 2)];
    let steps = plan_frame(&captures, &panes).unwrap();
    assert_eq!(
        steps,
        vec![Step::Capture(0), Step::Capture(1), Step::Pane(0), Step::Pane(1)]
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
        vec![Step::Capture(0), Step::Pane(1), Step::Pane(0), Step::Pane(2)]
    );
}

#[test]
fn offscreen_pane_target_must_exist_as_capture() {
    let captures = [cap(1, CaptureRole::Backdrop), cap(2, CaptureRole::LensBackdrop)];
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
    assert_eq!(plan_frame(&captures, &panes), Err(PlanError::MissingCapture(99)));
}

#[test]
fn missing_target_capture_is_error() {
    let captures = [cap(1, CaptureRole::Backdrop)];
    let mut p = pane(10, 1.0, 1);
    p.target = DrawTarget::Capture(99);
    assert_eq!(plan_frame(&captures, &[p]), Err(PlanError::MissingCapture(99)));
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
