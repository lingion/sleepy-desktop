//! 交付 7③: tray 接 tray-icon 0.28 (menu 经 muda 重导出)。
//! 菜单 id↔动作双射为纯函数可测; build_platform_tray 是平台调用面
//! (TrayIconBuilder + MenuItem), 真实托盘归 CI xvfb 冒烟, 本机禁真托盘。
//! MenuEvent → TrayAction 由宿主循环 try_recv 消费 (tray::TrayState 已锁)。

use crate::desktop::tray::{menu_items, TrayAction};

/// 动作 → 稳定菜单 id (双射单点, MenuEvent 路由用)。
pub fn action_menu_id(action: TrayAction) -> &'static str {
    match action {
        TrayAction::ShowMainWindow => "sleepy.tray.show_main",
        TrayAction::TodayOverview => "sleepy.tray.today_overview",
        TrayAction::Quit => "sleepy.tray.quit",
    }
}

/// 菜单 id → 动作; 未知 id None (宿主忽略)。
pub fn action_from_menu_id(id: &str) -> Option<TrayAction> {
    for item in menu_items() {
        if action_menu_id(item.action) == id {
            return Some(item.action);
        }
    }
    None
}

/// 菜单规格 (恒定顺序: 显示主窗 → 今日速览 → 退出)。
pub fn tray_menu_spec() -> [(TrayAction, &'static str); 3] {
    menu_items().map(|item| (item.action, item.label))
}

/// 平台托盘构建 (真实调用面, CI 冒烟; 本机禁调用 — 会创建系统托盘)。
/// icon 由宿主注入 (应用图标 RGBA); on_menu 在事件线程回调。
pub fn build_platform_tray(
    icon_rgba: Vec<u8>,
    icon_width: u32,
    icon_height: u32,
) -> Result<tray_icon::TrayIcon, String> {
    let menu = tray_icon::menu::Menu::new();
    for (action, label) in tray_menu_spec() {
        let item = tray_icon::menu::MenuItem::with_id(action_menu_id(action), label, true, None);
        menu.append(&item).map_err(|e| e.to_string())?;
    }
    let icon = tray_icon::Icon::from_rgba(icon_rgba, icon_width, icon_height)
        .map_err(|e| e.to_string())?;
    tray_icon::TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Sleepy")
        .with_icon(icon)
        .build()
        .map_err(|e| e.to_string())
}
