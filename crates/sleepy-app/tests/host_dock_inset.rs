//! shell-3 交付 5: Dock 实测遮挡高度注入接缝契约锁。
//! glass-3 未交付实测遮挡高度回调 (缺口归属见报告), 本批留注入接缝:
//! 实测 > 0 用实测, 否则 64+12=76 自研常量 (shell/layout.rs dock_bottom_inset)。

use sleepy_app::host::dock_inset::DockOverlaySeam;
use sleepy_app::shell::layout::{dock_bottom_inset, DOCK_BOTTOM_FLOAT, DOCK_CAPSULE_HEIGHT};

#[test]
fn unmeasured_first_frame_uses_capsule_plus_float_estimate() {
    let seam = DockOverlaySeam::new();
    assert_eq!(seam.measured_overlay().to_bits(), 0.0_f32.to_bits());
    assert_eq!(
        seam.bottom_inset().to_bits(),
        (DOCK_CAPSULE_HEIGHT + DOCK_BOTTOM_FLOAT).to_bits()
    );
    assert_eq!(seam.bottom_inset().to_bits(), 76.0_f32.to_bits());
}

#[test]
fn positive_measured_overlay_replaces_estimate() {
    let mut seam = DockOverlaySeam::new();
    seam.report_measured_overlay(88.5);
    assert_eq!(seam.bottom_inset().to_bits(), 88.5_f32.to_bits());
    // 后续帧持续用最近一次实测值 (回调再报前的保持语义)。
    assert_eq!(seam.bottom_inset().to_bits(), 88.5_f32.to_bits());
}

#[test]
fn zero_or_negative_measurement_falls_back_to_estimate() {
    let mut seam = DockOverlaySeam::new();
    seam.report_measured_overlay(88.5);
    seam.report_measured_overlay(0.0); // 玻璃 Dock 收起/未挂载
    assert_eq!(seam.bottom_inset().to_bits(), 76.0_f32.to_bits());
    seam.report_measured_overlay(-3.0);
    assert_eq!(seam.bottom_inset().to_bits(), 76.0_f32.to_bits());
}

#[test]
fn seam_delegates_to_locked_shell_layout_formula() {
    // 接缝不得自写公式: 与 shell-1 已锁 dock_bottom_inset 逐值一致。
    let mut seam = DockOverlaySeam::new();
    for measured in [0.0_f32, 0.1, 76.0, 120.0, -1.0] {
        seam.report_measured_overlay(measured);
        assert_eq!(
            seam.bottom_inset().to_bits(),
            dock_bottom_inset(measured).to_bits()
        );
    }
}
