//! 交付 6: spike 占位退役 — 宿主每帧决策纯函数 + Esc 接线。
//! main.rs 消费本模块的决策结果做 egui 渲染接线 (渲染正确性归 CI 金像轨)。
//! 决策输入 = 窗口逻辑尺寸 (host::window) + 会话态 (host::session) +
//! prefs 快照 (nav_dock/ui_style) + 玻璃管线可用性 + Dock 实测遮挡。
//! 全部委托 shell-1 已锁纯函数, 本层零新公式。

use crate::host::session::ShellHostState;
use crate::shell::back::BackOutcome;
use crate::shell::layout::{dock_bottom_inset, is_split, split_geometry, SplitGeometry};
use crate::shell::nav::{decide_nav_form, NavForm, UiStyle};
use crate::shell::tabs::{ShellRoute, Tab, TabSessionState};

/// 每帧壳层决策。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShellFrameDecision {
    /// 子页全屏覆盖主壳 (双栏/单栏皆然, 不变量 5)。
    Subpage,
    /// 主页壳: 双栏几何/单栏 + 底栏形态 + Dock 遮挡余量。
    Main {
        split: bool,
        geometry: Option<SplitGeometry>,
        nav_form: NavForm,
        dock_bottom_inset: f32,
    },
}

/// 每帧决策纯函数: 逐帧真实几何重判, 无缓存。
#[allow(clippy::too_many_arguments)]
pub fn decide_shell_frame(
    window_width: f32,
    window_height: f32,
    session: &TabSessionState,
    nav_dock: bool,
    ui_style: UiStyle,
    glass_available: bool,
    measured_dock_overlay: f32,
) -> ShellFrameDecision {
    if session.route() == ShellRoute::Subpage {
        return ShellFrameDecision::Subpage;
    }
    let split = is_split(window_width, window_height);
    // 非 Compact 横屏恒 Rail (is_compact/portrait 由同一几何派生, 与 is_split 同闸)。
    let is_compact = window_width < crate::shell::layout::SPLIT_MIN_WIDTH;
    let portrait = window_width < window_height;
    let nav_form = decide_nav_form(is_compact, portrait, nav_dock, ui_style, glass_available);
    ShellFrameDecision::Main {
        split,
        geometry: if split {
            Some(split_geometry(window_width, window_height))
        } else {
            None
        },
        nav_form,
        dock_bottom_inset: dock_bottom_inset(measured_dock_overlay),
    }
}

/// Esc 结果 (宿主消费: Exit → ViewportCommand::Close)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscOutcome {
    PoppedSubpage,
    ReturnedHome(Tab),
    PressAgainToExit,
    Exit,
}

/// Esc 接线: 子页先 pop (NavHost 栈语义), 主页层交给 back 状态机;
/// now_ms 必须是开机起点单调毫秒 (host::boot_clock)。
pub fn handle_esc(host: &mut ShellHostState, now_ms: u64) -> EscOutcome {
    if host.session().route() == ShellRoute::Subpage {
        host.session_mut().pop_subpage();
        return EscOutcome::PoppedSubpage;
    }
    match host.press_back(now_ms) {
        BackOutcome::ReturnedHome(tab) => EscOutcome::ReturnedHome(tab),
        BackOutcome::PressAgainToExit => EscOutcome::PressAgainToExit,
        BackOutcome::Exit => EscOutcome::Exit,
    }
}
