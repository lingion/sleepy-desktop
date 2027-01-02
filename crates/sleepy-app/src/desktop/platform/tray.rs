//! 交付 7③: tray 接 tray-icon 0.28 (Linux 经 ksni 纯 D-Bus, 见根 Cargo.toml)。
//! 菜单 id↔动作双射为纯函数可测; build_platform_tray / forward_tray_events 是平台调用面
//! (TrayIconBuilder + MenuItem + 全局事件处理器), 真实托盘归 CI xvfb 冒烟, 本机禁真托盘。
//! 菜单激活与托盘图标左键抬起都在事件回调里经 forward_tray_events 的 send 交给宿主。

use std::sync::Arc;

use crate::desktop::tray::{menu_items, TrayAction};
use tray_icon::menu::{Menu, MenuEvent, MenuEventHandler, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// 动作 → 稳定菜单 id (双射单点, MenuEvent 路由用)。
pub fn action_menu_id(action: TrayAction) -> &'static str {
    match action {
        TrayAction::ToggleMainWindow => "sleepy.tray.toggle_main",
        TrayAction::ShowMainWindow => "sleepy.tray.show_main",
        TrayAction::TodayOverview => "sleepy.tray.today_overview",
        TrayAction::Quit => "sleepy.tray.quit",
    }
}

/// 菜单 id → 动作; 未知 id 或不在菜单中的动作 (ShowMainWindow) 返回 None, 宿主忽略。
pub fn action_from_menu_id(id: &str) -> Option<TrayAction> {
    for item in menu_items() {
        if action_menu_id(item.action) == id {
            return Some(item.action);
        }
    }
    None
}

/// 已构建的平台托盘: 持有图标保持存活, 记录每个菜单项的动作、文案键与菜单项句柄。
pub struct PlatformTray {
    _icon: TrayIcon,
    items: Vec<(TrayAction, &'static str, MenuItem)>,
}

/// 平台托盘构建 (真实调用面, CI 冒烟; 本机禁调用 — 会创建系统托盘)。
/// 图标由宿主注入 (应用图标 RGBA); 标签由 label 按文案键解析。
/// 左键不弹菜单 (with_menu_on_left_click(false)), 左键交给 forward_tray_events 转为显示主窗。
pub fn build_platform_tray(
    icon_rgba: Vec<u8>,
    icon_width: u32,
    icon_height: u32,
    label: &dyn Fn(&'static str) -> String,
) -> Result<PlatformTray, String> {
    let menu = Menu::new();
    let mut items = Vec::new();
    for item in menu_items() {
        let menu_item = MenuItem::with_id(
            action_menu_id(item.action),
            label(item.label_key),
            true,
            None,
        );
        menu.append(&menu_item).map_err(|e| e.to_string())?;
        items.push((item.action, item.label_key, menu_item));
    }
    let icon = Icon::from_rgba(icon_rgba, icon_width, icon_height).map_err(|e| e.to_string())?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Sleepy")
        .with_icon(icon)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(PlatformTray { _icon: tray, items })
}

impl PlatformTray {
    /// 语言切换后逐项重写菜单文案。
    pub fn set_labels(&self, label: &dyn Fn(&'static str) -> String) {
        for (_, key, item) in &self.items {
            item.set_text(label(*key));
        }
    }
}

/// 注册全局事件处理器: 菜单激活 → 对应动作; 托盘图标左键抬起 → ShowMainWindow。
/// 两个处理器都只做查表与转发, 不 panic。
pub fn forward_tray_events(send: impl Fn(TrayAction) + Send + Sync + 'static) {
    let send = Arc::new(send);
    let menu_send = Arc::clone(&send);
    let menu_handler: MenuEventHandler = Arc::new(move |event: MenuEvent| {
        if let Some(action) = action_from_menu_id(event.id.0.as_str()) {
            (*menu_send)(action);
        }
    });
    MenuEvent::set_event_handler(Some(menu_handler));
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            (*send)(TrayAction::ShowMainWindow);
        }
    }));
}
