//! host-runtime 义务 5: 悬浮小窗平台壳 — CreateRequest → eframe viewport
//! 命令的编译期接缝。本机禁 GUI/GPU: 本层只产 ViewportCommand 列表与
//! ViewportId, 真实 show_viewport_immediate/send_viewport_cmd 执行与平台
//! 行为(无边框/置顶/穿透/拖拽)归 CI 冒烟(xvfb+llvmpipe / windows)。
//! 裁决真源: DESIGN.md:135-141 + screens/widgets/settings.rs 头注 —
//! 置顶默认 true 可关; 穿透开启时锁定位生效值 = 显式 OR 穿透(存储独立);
//! 尺寸 = 声明档位 dp × density(widgets-1 forms 唯一真源, 经 CreateRequest);
//! 几何记忆消费 desktop/window_memory 每实例键。

use std::collections::HashMap;

use egui::{ViewportCommand, ViewportId, WindowLevel};
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

use crate::desktop::window_memory::{remove_widget_geometry, WindowGeometry};
use crate::screens::widgets::create::CreateRequest;
use crate::screens::widgets::settings::{self, DesktopWidgetSettings};

/// 每实例稳定 viewport 身份(同 id 恒同, 异 id 恒异)。
pub fn widget_viewport_id(widget_id: i32) -> ViewportId {
    ViewportId::from_hash_of(("sleepy-float-widget", widget_id))
}

fn level_of(settings: &DesktopWidgetSettings) -> WindowLevel {
    if settings.always_on_top {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }
}

/// 创建小窗的初始命令序列: 无边框 → 尺寸(dp×density) → 置顶 → 穿透 →
/// (有记忆位置时)OuterPosition。位置须先经 clamp_to_work_area。
pub fn create_widget_viewport_commands(
    request: &CreateRequest,
    density: f32,
    geometry: WindowGeometry,
) -> Vec<ViewportCommand> {
    let mut cmds = vec![
        ViewportCommand::Decorations(!request.borderless),
        ViewportCommand::InnerSize(egui::vec2(
            request.width_dp * density,
            request.height_dp * density,
        )),
        ViewportCommand::WindowLevel(level_of(&request.settings)),
        ViewportCommand::MousePassthrough(request.settings.click_through),
    ];
    if let (Some(x), Some(y)) = (geometry.x, geometry.y) {
        cmds.push(ViewportCommand::OuterPosition(egui::pos2(x, y)));
    }
    cmds
}

/// 设置变更 → 平台命令差量: 置顶变 → WindowLevel; 穿透变 → MousePassthrough;
/// 仅锁定位变 → 无平台命令(拖拽闸在输入层消费 settings::drag_enabled)。
pub fn settings_change_commands(
    old: &DesktopWidgetSettings,
    new: &DesktopWidgetSettings,
) -> Vec<ViewportCommand> {
    let mut cmds = Vec::new();
    if old.always_on_top != new.always_on_top {
        cmds.push(ViewportCommand::WindowLevel(level_of(new)));
    }
    if old.click_through != new.click_through {
        cmds.push(ViewportCommand::MousePassthrough(new.click_through));
    }
    cmds
}

/// 关闭实例: Close 命令 + 桌面设置三键清理 + 几何记忆清除。
/// 基线 onDeleted 的 binding/nav/scroll/appearance 清单走
/// screens/widgets/management.rs cleanup_plan_for, 本函数只补桌面新增项。
pub fn close_widget_commands<S: PrefsStore>(
    widget_id: i32,
    desktop_settings_raw: &mut HashMap<String, bool>,
    prefs: &mut AppPrefs<S>,
) -> Vec<ViewportCommand> {
    settings::remove(desktop_settings_raw, widget_id);
    remove_widget_geometry(prefs, widget_id);
    vec![ViewportCommand::Close]
}
