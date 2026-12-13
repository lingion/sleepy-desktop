//! render-1 义务2/8: 壳层导航绘制接线的纯逻辑面。
//! 真源: shell-1 nav.rs 已锁 NavForm 分派; 基线 SleepyNavHost.kt:853-855 /
//! GlasmioChromeBridge.kt:180-184 Dock 实测遮挡语义; glass-3 plan.rs
//! 捕获先行/pane 深度。本测试只锁接线映射, 不测像素。

use egui::{Pos2, Rect};
use sleepy_app::host::dock_inset::DockOverlaySeam;
use sleepy_app::render::nav::{
    dock_glass_plan, floating_dock_estimate, measures_overlay, report_dock_measurement, tab_label,
};
use sleepy_app::shell::nav::NavForm;
use sleepy_app::shell::tabs::Tab;
use sleepy_glass::pipeline::decide::PipelineTier;

#[test]
fn tab_labels_match_strings_source_order() {
    assert_eq!(tab_label(Tab::Schedule), "课表");
    assert_eq!(tab_label(Tab::Today), "今日");
    assert_eq!(tab_label(Tab::Manage), "管理");
    assert_eq!(tab_label(Tab::Mine), "我的");
}

#[test]
fn floating_estimates_use_each_control_own_height() {
    // 经典 Pill: capsuleHeight 64 + bottomFloat 12 = 76(shell-1 已锁公式同值)。
    assert_eq!(floating_dock_estimate(NavForm::PillNavigationBar), 76.0);
    // 玻璃 Dock: BAR_HEIGHT 62 + bottomFloat 12 = 74(两控件常量禁合并)。
    assert_eq!(floating_dock_estimate(NavForm::GlassDock), 74.0);
}

#[test]
fn only_overlay_forms_report_measurement() {
    assert!(measures_overlay(NavForm::GlassDock));
    assert!(measures_overlay(NavForm::PillNavigationBar));
    assert!(measures_overlay(NavForm::GlassAttachedNavigationBar));
    assert!(!measures_overlay(NavForm::NavigationBar));
    assert!(!measures_overlay(NavForm::Rail));
}

#[test]
fn measured_overlay_flows_into_seam_and_zero_restores_estimate() {
    let mut seam = DockOverlaySeam::new();
    let rect = Rect::from_min_max(Pos2::new(0.0, 726.0), Pos2::new(420.0, 800.0));
    report_dock_measurement(&mut seam, NavForm::GlassDock, rect);
    assert_eq!(seam.measured_overlay(), 74.0);
    assert_eq!(seam.bottom_inset(), 74.0);
    // Rail/经典贴底不遮挡: 上报 0, 回落到已锁估算 76。
    report_dock_measurement(&mut seam, NavForm::Rail, rect);
    assert_eq!(seam.measured_overlay(), 0.0);
    assert_eq!(seam.bottom_inset(), 76.0);
}

#[test]
fn glass_plan_only_for_glass_forms_with_pipeline() {
    // Full/BlurVibrancy 玻璃形态: 捕获先行 + pane 深度 0 请求。
    let (capture, pane) = dock_glass_plan(NavForm::GlassDock, Some(PipelineTier::Full)).unwrap();
    assert_eq!(capture.id, pane.source);
    assert_eq!(pane.depth, 0.0);
    assert!(dock_glass_plan(NavForm::GlassAttachedNavigationBar, Some(PipelineTier::BlurVibrancy)).is_some());
    // TintOnly 纯 CPU 档/缺渲染器/经典形态: 无 pane 请求。
    assert!(dock_glass_plan(NavForm::GlassDock, Some(PipelineTier::TintOnly)).is_none());
    assert!(dock_glass_plan(NavForm::GlassDock, None).is_none());
    assert!(dock_glass_plan(NavForm::PillNavigationBar, Some(PipelineTier::Full)).is_none());
    assert!(dock_glass_plan(NavForm::Rail, Some(PipelineTier::Full)).is_none());
}

#[test]
fn glass_plan_passes_plan_frame_validation() {
    use sleepy_app::glass_host::plan::plan_frame;
    let (capture, pane) = dock_glass_plan(NavForm::GlassDock, Some(PipelineTier::Full)).unwrap();
    let steps = plan_frame(&[capture], &[pane]).expect("捕获先行 + 深度序必须通过 plan_frame");
    assert_eq!(steps.len(), 2);
}