//! 交付 1: 宿主启动快照 — 四键全部经 core AppPrefs typed getter
//! (cast_or_panic 崩溃语义单点, 禁另写宽松通道); core UiStyle→shell
//! 接缝枚举全函数双射转换 (shell/nav.rs 接缝参数注释的对位落点)。

use crate::shell::nav::UiStyle as ShellUiStyle;
use crate::shell::tabs::TabSessionState;
use sleepy_core::prefs::store::{AppPrefs, PrefsStore, UiStyle as CoreUiStyle};

/// core UiStyle → shell 接缝枚举 (全函数, 双射)。
pub fn to_shell_ui_style(style: CoreUiStyle) -> ShellUiStyle {
    match style {
        CoreUiStyle::Classic => ShellUiStyle::Classic,
        CoreUiStyle::LiquidGlass => ShellUiStyle::LiquidGlass,
    }
}

/// shell 接缝枚举 → core UiStyle (反向, 双射锁)。
pub fn to_core_ui_style(style: ShellUiStyle) -> CoreUiStyle {
    match style {
        ShellUiStyle::Classic => CoreUiStyle::Classic,
        ShellUiStyle::LiquidGlass => CoreUiStyle::LiquidGlass,
    }
}

/// 宿主启动时从 prefs 读的启动配置快照。
/// start_view 协议对位 MainActivity.kt:257-259 (getStartView == "today" → Tab.Today);
/// nav_dock/ui_style/theme 经 typed getter, 类型损坏 panic 不吞。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPrefsSnapshot {
    pub start_view: String,
    pub nav_dock: bool,
    pub ui_style: ShellUiStyle,
    pub theme_mode: String,
    pub theme_key: String,
}

impl HostPrefsSnapshot {
    pub fn read<S: PrefsStore>(prefs: &AppPrefs<S>) -> Self {
        Self {
            start_view: prefs.get_start_view(),
            nav_dock: prefs.is_nav_dock(),
            ui_style: to_shell_ui_style(prefs.get_ui_style()),
            theme_mode: prefs.get_theme_mode(),
            theme_key: prefs.get_theme_key(),
        }
    }

    /// 冷启动会话态: start_view 字符串协议直入 TabSessionState::new。
    pub fn new_tab_session(&self) -> TabSessionState {
        TabSessionState::new(&self.start_view)
    }
}

/// host-runtime 义务 15: 课表页/浮卡环境实值装配。
/// 基线读取点(CourseTableView.kt): :323 getGridScale, :324
/// getGridCornerRatio, :248 isGridLongBreakSpacing, :1743 isGridUseAlias;
/// 钳位语义在 core typed getter 单点。density/font_scale 为平台注入
/// (LocalDensity.density / LocalConfiguration.fontScale 对位:
/// ctx.pixels_per_point / ctx.zoom_factor), 本层只透传。
pub fn schedule_page_env<S: PrefsStore>(
    prefs: &AppPrefs<S>,
    density: f32,
    font_scale: f32,
) -> crate::render::pages::SchedulePageEnv {
    crate::render::pages::SchedulePageEnv {
        scale: prefs.get_grid_scale(),
        density,
        font_scale,
        corner_ratio: prefs.get_grid_corner_ratio(),
        long_break_spacing: prefs.is_grid_long_break_spacing(),
        use_alias: prefs.is_grid_use_alias(),
    }
}
