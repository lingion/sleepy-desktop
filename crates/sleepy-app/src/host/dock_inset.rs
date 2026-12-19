//! 交付 5: Dock 实测遮挡高度注入接缝。
//! glass-3 glass_host 截至本批未交付实测遮挡高度回调 (缺口归属见
//! task-shell-3-report.md), 本接缝即回调落点: 玻璃 Dock 渲染层量出
//! 实际遮挡高度后 report_measured_overlay 注入; 未注入/收起 (<=0)
//! 用自研 Pill 常量估算 64+12=76。公式单点在 shell/layout.rs
//! dock_bottom_inset (shell-1 已锁), 本层只持有最近实测值。

use crate::shell::layout::dock_bottom_inset;

/// 实测遮挡高度注入接缝 (宿主持有, 渲染回调写入, 布局每帧读)。
#[derive(Debug, Clone, Default)]
pub struct DockOverlaySeam {
    measured_overlay: f32,
}

impl DockOverlaySeam {
    pub fn new() -> Self {
        Self {
            measured_overlay: 0.0,
        }
    }

    /// 渲染层实测回调: >0 生效, <=0 视为未测/收起 (回落估算)。
    pub fn report_measured_overlay(&mut self, overlay_dp: f32) {
        self.measured_overlay = overlay_dp;
    }

    pub fn measured_overlay(&self) -> f32 {
        self.measured_overlay
    }

    /// Dock 遮挡余量 (dp), 委托 shell-1 已锁公式。
    pub fn bottom_inset(&self) -> f32 {
        dock_bottom_inset(self.measured_overlay)
    }
}
