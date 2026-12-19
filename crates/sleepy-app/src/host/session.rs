//! 交付 4: 会话态宿主作用域 — TabSessionState 与 BackContract 持在
//! 被重建的布局作用域之外。对位安卓 MainActivity.kt:256-259
//! rememberSaveable 提升到 AppRoot (不属于任何路由的会话态)。
//! 布局每帧按窗口几何重建 (纯值), 本结构不随布局重建:
//! 选择/各 tab 滚动/草稿/route/back 记时全部存活。

use crate::shell::back::{BackContract, BackOutcome};
use crate::shell::layout::{is_split, split_geometry, SplitGeometry};
use crate::shell::tabs::TabSessionState;

/// 当帧布局决策 (纯值, 允许每帧重建)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShellLayoutFrame {
    Split(SplitGeometry),
    Single,
}

/// 宿主壳状态: 会话态 + back 状态机, 生命周期 = 进程, 与布局作用域解耦。
pub struct ShellHostState {
    session: TabSessionState,
    back: BackContract,
}

impl ShellHostState {
    /// 冷启动: start_view 字符串协议 (prefs_bridge 快照注入)。
    pub fn new(start_view: &str) -> Self {
        Self {
            session: TabSessionState::new(start_view),
            back: BackContract::new(),
        }
    }

    pub fn session(&self) -> &TabSessionState {
        &self.session
    }

    pub fn session_mut(&mut self) -> &mut TabSessionState {
        &mut self.session
    }

    /// 状态实例恒等断言用 (契约测试): 布局重建前后必须同值。
    pub fn session_id(&self) -> usize {
        &self.session as *const TabSessionState as usize
    }

    pub fn back_id(&self) -> usize {
        &self.back as *const BackContract as usize
    }

    /// 一次返回 (Esc/鼠标侧键); now_ms 必须是开机起点单调毫秒 (boot_clock)。
    pub fn press_back(&mut self, now_ms: u64) -> BackOutcome {
        self.back.press(&mut self.session, now_ms)
    }

    /// 每帧布局决策: 输入 = 窗口逻辑尺寸 (host::window), 不触会话态。
    pub fn layout_frame(&mut self, window_width: f32, window_height: f32) -> ShellLayoutFrame {
        if is_split(window_width, window_height) {
            ShellLayoutFrame::Split(split_geometry(window_width, window_height))
        } else {
            ShellLayoutFrame::Single
        }
    }
}
