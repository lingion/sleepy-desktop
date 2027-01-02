//! 托盘菜单模型与状态 (桌面新增能力, DESIGN.md:141: 显示/隐藏主窗、今日速览、退出)。
//! 纯逻辑: 菜单三动作恒定顺序, 状态机管主窗可见性与退出请求。
//! 平台接线 (tray-icon 构建、菜单与图标点击事件转发) 在 platform/tray.rs, 本文件零平台调用。

/// 托盘动作。ShowMainWindow 只由托盘图标左键点击触发, 不进菜单。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleMainWindow,
    ShowMainWindow,
    TodayOverview,
    Quit,
}

/// 单个菜单项; label_key 为文案键, 由 tray_labels 按语言解析为显示文字。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayMenuItem {
    pub action: TrayAction,
    pub label_key: &'static str,
}

/// 菜单项恒定顺序: 显示/隐藏主窗 → 今日速览 → 退出。
pub fn menu_items() -> [TrayMenuItem; 3] {
    [
        TrayMenuItem {
            action: TrayAction::ToggleMainWindow,
            label_key: "tray_toggle_window",
        },
        TrayMenuItem {
            action: TrayAction::TodayOverview,
            label_key: "tray_today",
        },
        TrayMenuItem {
            action: TrayAction::Quit,
            label_key: "tray_quit",
        },
    ]
}

/// 宿主要执行的动作 (平台壳消费)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayOutcome {
    ShowAndFocusMainWindow,
    HideMainWindow,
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

    /// 托盘激活: 切换主窗 (可见则隐藏, 否则显示并聚焦) / 显示主窗 /
    /// 今日速览 (先显示主窗再请求速览) / 退出 (幂等)。
    pub fn activate(&mut self, action: TrayAction) -> TrayOutcome {
        match action {
            TrayAction::ToggleMainWindow => {
                if self.main_window_visible {
                    self.main_window_visible = false;
                    TrayOutcome::HideMainWindow
                } else {
                    self.main_window_visible = true;
                    TrayOutcome::ShowAndFocusMainWindow
                }
            }
            TrayAction::ShowMainWindow => {
                self.main_window_visible = true;
                TrayOutcome::ShowAndFocusMainWindow
            }
            TrayAction::TodayOverview => {
                self.main_window_visible = true;
                TrayOutcome::OpenTodayOverview
            }
            TrayAction::Quit => {
                self.quit_requested = true;
                TrayOutcome::Quit
            }
        }
    }

    /// 主窗关闭按钮: 已请求退出, 或不驻留托盘 (keep_in_tray 为 false) 时返回 Quit 且可见性不变;
    /// 否则隐藏驻留托盘, 不结束进程 (只有托盘退出才退出)。
    pub fn main_window_close_requested(&mut self, keep_in_tray: bool) -> TrayOutcome {
        if self.quit_requested || !keep_in_tray {
            return TrayOutcome::Quit;
        }
        self.main_window_visible = false;
        TrayOutcome::HideToTray
    }
}
