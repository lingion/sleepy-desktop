//! 托盘菜单模型与状态 (桌面新增能力, DESIGN.md:141: 显示主窗/今日速览/退出)。
//! 纯逻辑: 菜单三动作恒定顺序, 状态机管主窗可见性与退出请求。
//! TODO(平台壳/CI): tray-icon 0.28 的 TrayIconBuilder/MenuEvent 接线归 shell-3;
//! 本文件零 tray-icon 调用, CI xvfb+llvmpipe 冒烟真实托盘。

/// 托盘三动作 (DESIGN 桌面集成节)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowMainWindow,
    TodayOverview,
    Quit,
}

/// 单个菜单项。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayMenuItem {
    pub action: TrayAction,
    pub label: &'static str,
}

/// 菜单项恒定顺序: 显示主窗 → 今日速览 → 退出。
pub fn menu_items() -> [TrayMenuItem; 3] {
    [
        TrayMenuItem {
            action: TrayAction::ShowMainWindow,
            label: "显示主窗",
        },
        TrayMenuItem {
            action: TrayAction::TodayOverview,
            label: "今日速览",
        },
        TrayMenuItem {
            action: TrayAction::Quit,
            label: "退出",
        },
    ]
}

/// 宿主要执行的动作 (平台壳消费)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayOutcome {
    ShowAndFocusMainWindow,
    OpenTodayOverview,
    Quit,
    HideToTray,
}

/// 托盘状态机: 主窗可见性 + 退出请求 (单向, 一旦置位不复位)。
#[derive(Debug, Clone)]
pub struct TrayState {
    main_window_visible: bool,
    quit_requested: bool,
}

impl Default for TrayState {
    fn default() -> Self {
        Self::new()
    }
}

impl TrayState {
    pub fn new() -> Self {
        Self {
            main_window_visible: true,
            quit_requested: false,
        }
    }

    pub fn main_window_visible(&self) -> bool {
        self.main_window_visible
    }

    pub fn set_main_window_visible(&mut self, visible: bool) {
        self.main_window_visible = visible;
    }

    pub fn quit_requested(&self) -> bool {
        self.quit_requested
    }

    /// 菜单激活: 显示主窗 (解除隐藏并聚焦) / 今日速览 / 退出 (幂等)。
    pub fn activate(&mut self, action: TrayAction) -> TrayOutcome {
        match action {
            TrayAction::ShowMainWindow => {
                self.main_window_visible = true;
                TrayOutcome::ShowAndFocusMainWindow
            }
            TrayAction::TodayOverview => TrayOutcome::OpenTodayOverview,
            TrayAction::Quit => {
                self.quit_requested = true;
                TrayOutcome::Quit
            }
        }
    }

    /// 主窗关闭按钮 = 隐藏驻留托盘, 不结束进程 (只有托盘退出才退出)。
    pub fn main_window_close_requested(&mut self) -> TrayOutcome {
        self.main_window_visible = false;
        TrayOutcome::HideToTray
    }
}
