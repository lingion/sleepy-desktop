//! 底栏四分支决策 (DESIGN.md 不变量 4)。
//! 基线证据 (b356e2349, ui/nav/SleepyNavHost.kt):
//! - :642 if (!isCompact && !portrait) → 官方 NavigationRail。
//! - :825 else if (navDock) → :826 glasmioChromeEnabled() (API>=31 且 LiquidGlass)
//!   走 SleepyGlasmioDockHost (玻璃 Dock), 否则 PillNavigationBar(dock=true)。
//! - :904 else 贴底 → LiquidGlass 走 GlassAttachedNavigationBar(:910-968),
//!   Classic 走官方 NavigationBar(:969-1000)。
//!   桌面对位: 安卓 API 31 门槛换成 wgpu 玻璃管线初始化成败 (bool 注入);
//!   管线失败时 LiquidGlass 样式降级到经典形态, 不黑屏。

/// 应用材质选择 (接缝参数): 调用方从 sleepy-core prefs UiStyle 注入
/// (Classic/LiquidGlass 同名映射)。shell 层不直接依赖 core 存储层,
/// 保持纯逻辑可独立测试; 接线批在宿主侧做枚举转换。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiStyle {
    Classic,
    LiquidGlass,
}

/// 单栏/竖屏底栏与双栏侧栏的五种形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavForm {
    /// 非 Compact 横屏: 官方 NavigationRail + 双栏壳。
    Rail,
    /// Compact + 悬浮 dock + 玻璃可用: Glasmio 玻璃 Dock。
    GlassDock,
    /// Compact + 悬浮 dock + 经典 (或玻璃管线失败降级): PillNavigationBar(dock=true)。
    PillNavigationBar,
    /// Compact + 贴底 + 玻璃可用: GlassAttachedNavigationBar。
    GlassAttachedNavigationBar,
    /// Compact + 贴底 + 经典 (或降级): 官方 NavigationBar 等价。
    NavigationBar,
}

/// 四分支决策纯函数。is_compact = 窗口逻辑宽 < 600dp (M3 Compact);
/// portrait = 宽 < 高 (逐帧真实几何)。非 Compact 横屏恒 Rail,
/// 其余按 nav_dock × ui_style × glass_available 正交分派。
pub fn decide_nav_form(
    is_compact: bool,
    portrait: bool,
    nav_dock: bool,
    ui_style: UiStyle,
    glass_available: bool,
) -> NavForm {
    if !is_compact && !portrait {
        return NavForm::Rail;
    }
    // 玻璃形态要求 LiquidGlass 样式且 wgpu 管线可用; 管线失败降级到
    // 同分支的经典形态 (不黑屏)。
    let glass = ui_style == UiStyle::LiquidGlass && glass_available;
    if nav_dock {
        if glass {
            NavForm::GlassDock
        } else {
            NavForm::PillNavigationBar
        }
    } else if glass {
        NavForm::GlassAttachedNavigationBar
    } else {
        NavForm::NavigationBar
    }
}
