//! glass_host 帧规划(纯逻辑,不触 GPU)。
//! 真源: GlassHost.kt drawPrefix(捕获内容必须先于玻璃消费完成)、scenes.rs 层序不变量;
//! LiquidGlassNavigationBar.kt Dock 四层(platter→lensBackdrop 合成→lens→lensContent)。

use sleepy_glass::fallback;
use sleepy_glass::pipeline::decide::PipelineTier;

/// 离屏捕获请求(id 由调用方分配,role 决定 RT 语义)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureRequest {
    pub id: u32,
    pub role: CaptureRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureRole {
    /// 玻璃下方内容(场景前缀)。
    Backdrop,
    /// haze 双图谱源(内容域捕获,clear 槽 copy 的来源)。
    HazeSource,
    /// Dock 字形层(独立 RT,lens 采样源)。
    LensContent,
    /// Dock lensBackdrop(外部 backdrop × platterBackdrop 合成 RT)。
    LensBackdrop,
}

/// 玻璃 pane 绘制输出目标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawTarget {
    /// 主屏 egui pass(callback paint)。
    Screen,
    /// 写进另一捕获 RT(prepare 阶段,供后续 pane 采样)。
    Capture(u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneRequest {
    pub id: u32,
    pub depth: f32,
    /// 采样源 capture id。
    pub source: u32,
    pub target: DrawTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    /// source/target 引用了不存在的 capture。
    MissingCapture(u32),
}

/// 帧内执行步(索引指回输入数组,保持插入序可追溯)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Capture(usize),
    Pane(usize),
}

/// 规划:全部捕获先行(插入序),pane 按 depth 升序稳定排(scenes.rs 同源语义)。
/// source/target 引用的 capture id 必须存在(GlassHost 漏一层=整块玻璃采样错背景,
/// 这里把「漏层」在规划期变成显式错误)。
pub fn plan_frame(
    captures: &[CaptureRequest],
    panes: &[PaneRequest],
) -> Result<Vec<Step>, PlanError> {
    let mut steps: Vec<Step> = (0..captures.len()).map(Step::Capture).collect();
    let mut order: Vec<usize> = (0..panes.len()).collect();
    order.sort_by(|&a, &b| {
        panes[a]
            .depth
            .partial_cmp(&panes[b].depth)
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    for i in order {
        let p = &panes[i];
        if !captures.iter().any(|c| c.id == p.source) {
            return Err(PlanError::MissingCapture(p.source));
        }
        if let DrawTarget::Capture(id) = p.target {
            if !captures.iter().any(|c| c.id == id) {
                return Err(PlanError::MissingCapture(id));
            }
        }
        steps.push(Step::Pane(i));
    }
    Ok(steps)
}

/// TintOnly 档 Dock 背板退化参数(fallback 常量直通,NavigationBar:561-571)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockFallbackPaint;

/// 仅 TintOnly 返回退化参数;其余档 Dock 背板走 blur+tint 正常路径
/// (decide.rs dock_backing_degrades 同源)。
pub fn dock_fallback_paint(tier: PipelineTier) -> Option<DockFallbackPaint> {
    if tier == PipelineTier::TintOnly {
        Some(DockFallbackPaint)
    } else {
        None
    }
}

impl DockFallbackPaint {
    /// NavigationBar:562 surfaceContainer α=.72(深)/.88(浅)。
    pub fn tint_alpha(&self, dark: bool) -> f32 {
        fallback::dock_backing_alpha(dark)
    }
    /// NavigationBar:565 1dp×density。
    pub fn border_width_px(&self, density: f32) -> f32 {
        fallback::dock_border_width_dp(density)
    }
    /// NavigationBar:566 深 White α.12;浅黑 α=31/255。
    pub fn border_color(&self, dark: bool) -> [f32; 4] {
        fallback::dock_border_color(dark)
    }
}
