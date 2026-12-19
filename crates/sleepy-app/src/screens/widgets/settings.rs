//! 小窗行为设置(置顶/点击穿透/锁定位)— 桌面新增, 非基线对位。
//! 真源: docs/DESIGN.md :135-137 悬浮小窗节 + 用户裁决。基线 WidgetSettingsScreen
//! (ui/screen/mine/, b356e2349)没有这三项; 其行序/三开关归 screens-4
//! screens/mine/settings/widget.rs 单点, 本模块只交付桌面新增项与生效值决策。
//! 语义(窗口壳消费):
//! - 置顶默认 true(悬浮小窗定义即无边框置顶), 可关;
//! - 点击穿透默认 false; 穿透开启时窗口收不到指针事件, 锁定位生效值与拖拽
//!   一律按已锁定处理, 存储值保持独立, 关闭穿透即恢复;
//! - 锁定位默认 false。
//!   存储沿用 widgets-1 cores 同模式: raw map 进出, per-widget 动态键, 零平台依赖。

use std::collections::HashMap;

/// 桌面新增存储文件名(与基线 widget_scroll_prefs 等并列, 独立命名空间)。
pub const PREFS_NAME: &str = "widget_desktop_settings";

pub fn always_on_top_key(widget_id: i32) -> String {
    format!("always_on_top_{widget_id}")
}

pub fn click_through_key(widget_id: i32) -> String {
    format!("click_through_{widget_id}")
}

pub fn position_locked_key(widget_id: i32) -> String {
    format!("position_locked_{widget_id}")
}

/// 单实例三项设置(存储值)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopWidgetSettings {
    pub always_on_top: bool,
    pub click_through: bool,
    pub position_locked: bool,
}

impl Default for DesktopWidgetSettings {
    fn default() -> Self {
        Self {
            always_on_top: true,
            click_through: false,
            position_locked: false,
        }
    }
}

/// read: 逐键回默认(缺键 = 从未设置)。
pub fn read(raw: &HashMap<String, bool>, widget_id: i32) -> DesktopWidgetSettings {
    let defaults = DesktopWidgetSettings::default();
    DesktopWidgetSettings {
        always_on_top: raw
            .get(&always_on_top_key(widget_id))
            .copied()
            .unwrap_or(defaults.always_on_top),
        click_through: raw
            .get(&click_through_key(widget_id))
            .copied()
            .unwrap_or(defaults.click_through),
        position_locked: raw
            .get(&position_locked_key(widget_id))
            .copied()
            .unwrap_or(defaults.position_locked),
    }
}

/// write: 三键整体写入。
pub fn write(raw: &mut HashMap<String, bool>, widget_id: i32, settings: &DesktopWidgetSettings) {
    raw.insert(always_on_top_key(widget_id), settings.always_on_top);
    raw.insert(click_through_key(widget_id), settings.click_through);
    raw.insert(position_locked_key(widget_id), settings.position_locked);
}

/// remove: 只清本实例三键(实例隔离)。
pub fn remove(raw: &mut HashMap<String, bool>, widget_id: i32) {
    raw.remove(&always_on_top_key(widget_id));
    raw.remove(&click_through_key(widget_id));
    raw.remove(&position_locked_key(widget_id));
}

/// 生效锁定位 = 显式锁定位 或 点击穿透(穿透窗口收不到指针事件)。
pub fn position_locked_effective(settings: &DesktopWidgetSettings) -> bool {
    settings.position_locked || settings.click_through
}

/// 拖拽允许 = 未生效锁定。
pub fn drag_enabled(settings: &DesktopWidgetSettings) -> bool {
    !position_locked_effective(settings)
}

/// 单项写入效果: set + notifyDataChanged(窗口壳据此刷新 viewport)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopWriteEffects {
    pub persist_key: String,
    pub value: bool,
    pub notify_data_changed: bool,
}

pub fn set_always_on_top_effects(widget_id: i32, value: bool) -> DesktopWriteEffects {
    DesktopWriteEffects {
        persist_key: always_on_top_key(widget_id),
        value,
        notify_data_changed: true,
    }
}

pub fn set_click_through_effects(widget_id: i32, value: bool) -> DesktopWriteEffects {
    DesktopWriteEffects {
        persist_key: click_through_key(widget_id),
        value,
        notify_data_changed: true,
    }
}

pub fn set_position_locked_effects(widget_id: i32, value: bool) -> DesktopWriteEffects {
    DesktopWriteEffects {
        persist_key: position_locked_key(widget_id),
        value,
        notify_data_changed: true,
    }
}

/// 行为开关三种。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BehaviorToggleKind {
    AlwaysOnTop,
    ClickThrough,
    PositionLocked,
}

/// 行为设置行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BehaviorRow {
    pub kind: BehaviorToggleKind,
    pub label_res: &'static str,
    pub value: bool,
    /// 桌面新增标记(禁冒充基线对位)。
    pub desktop_new: bool,
}

/// 行为设置行序(顺序即契约): 置顶 → 穿透 → 锁定位; 锁定位行显示生效值。
pub fn behavior_rows(settings: &DesktopWidgetSettings) -> Vec<BehaviorRow> {
    vec![
        BehaviorRow {
            kind: BehaviorToggleKind::AlwaysOnTop,
            label_res: "settings_widget_always_on_top",
            value: settings.always_on_top,
            desktop_new: true,
        },
        BehaviorRow {
            kind: BehaviorToggleKind::ClickThrough,
            label_res: "settings_widget_click_through",
            value: settings.click_through,
            desktop_new: true,
        },
        BehaviorRow {
            kind: BehaviorToggleKind::PositionLocked,
            label_res: "settings_widget_position_locked",
            value: position_locked_effective(settings),
            desktop_new: true,
        },
    ]
}
