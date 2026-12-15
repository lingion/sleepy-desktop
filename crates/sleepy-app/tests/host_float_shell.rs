//! host-runtime 义务 5: 悬浮小窗平台壳 — widgets-2 create.rs 窗口请求模型
//! 消费 → eframe viewport 命令(本机编译验证, 平台真实行为归 CI 冒烟)。
//! 裁决(DESIGN.md:135-141 + settings.rs 头注): 无边框; 置顶默认 true 可关;
//! 点击穿透开启时锁定位生效值 = 显式锁定 OR 穿透(settings.rs 已锁单点),
//! 存储值独立; 窗口几何记忆消费 desktop/window_memory(每实例独立键)。
//! 关闭实例 → 设置三键 + 几何键清理(管理页 onDeleted 清单的桌面新增部分)。

use std::collections::HashMap;

use egui::{ViewportCommand, WindowLevel};
use sleepy_app::desktop::window_memory::{
    restore_widget_geometry, save_widget_geometry, widget_geometry_key, WindowGeometry, WorkArea,
};
use sleepy_app::host::float_shell::{
    close_widget_commands, create_widget_viewport_commands, settings_change_commands,
    widget_viewport_id,
};
use sleepy_app::screens::widgets::create::build_create_request;
use sleepy_app::screens::widgets::settings::{
    self, position_locked_effective, DesktopWidgetSettings,
};
use sleepy_app::widgets::forms::all_widget_variants;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore};

fn work() -> WorkArea {
    WorkArea {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    }
}

fn request() -> sleepy_app::screens::widgets::create::CreateRequest {
    let variant = all_widget_variants()
        .into_iter()
        .find(|v| v.receiver_name == "TodayWidgetReceiver")
        .expect("注册表含 Today");
    build_create_request(&variant, None).expect("注册表内可建")
}

#[test]
fn create_commands_are_borderless_top_sized_and_not_passthrough_by_default() {
    let req = request();
    let geometry = WindowGeometry::default();
    let cmds = create_widget_viewport_commands(&req, 2.0, geometry);
    assert!(
        cmds.contains(&ViewportCommand::Decorations(false)),
        "悬浮小窗无边框"
    );
    assert!(
        cmds.contains(&ViewportCommand::InnerSize(egui::vec2(
            req.width_dp * 2.0,
            req.height_dp * 2.0
        ))),
        "尺寸 = 声明档位 dp × density"
    );
    assert!(
        cmds.contains(&ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop)),
        "置顶默认 true"
    );
    assert!(
        cmds.contains(&ViewportCommand::MousePassthrough(false)),
        "穿透默认 false"
    );
    // 无几何记忆(x/y None) → 不发 OuterPosition, 交给系统居中。
    assert!(!cmds
        .iter()
        .any(|c| matches!(c, ViewportCommand::OuterPosition(_))));
}

#[test]
fn create_commands_honor_stored_settings_and_remembered_position() {
    let mut req = request();
    req.settings = DesktopWidgetSettings {
        always_on_top: false,
        click_through: true,
        position_locked: false,
    };
    let geometry = WindowGeometry {
        x: Some(2400.0),
        y: Some(-50.0),
        width: 300.0,
        height: 200.0,
    };
    let clamped = sleepy_app::desktop::window_memory::clamp_to_work_area(geometry, work());
    let cmds = create_widget_viewport_commands(&req, 1.0, clamped);
    assert!(
        cmds.contains(&ViewportCommand::WindowLevel(WindowLevel::Normal)),
        "置顶关 → Normal"
    );
    assert!(
        cmds.contains(&ViewportCommand::MousePassthrough(true)),
        "穿透开 → passthrough"
    );
    let pos = cmds
        .iter()
        .find_map(|c| match c {
            ViewportCommand::OuterPosition(p) => Some(p),
            _ => None,
        })
        .expect("有几何记忆必须发 OuterPosition");
    assert!(
        pos.x <= work().width - clamped.width && pos.x >= 0.0,
        "位置钳进工作区"
    );
    assert!(pos.y >= 0.0);
    // 生效锁 = 显式 OR 穿透(settings 单点), 存储值独立。
    assert!(position_locked_effective(&req.settings));
    assert!(!req.settings.position_locked, "存储值保持独立");
}

#[test]
fn settings_change_commands_diff_only_changed_platform_faces() {
    let old = DesktopWidgetSettings::default();
    let mut new = old;
    new.always_on_top = false;
    let cmds = settings_change_commands(&old, &new);
    assert_eq!(
        cmds,
        vec![ViewportCommand::WindowLevel(WindowLevel::Normal)]
    );
    let mut newer = new;
    newer.click_through = true;
    let cmds = settings_change_commands(&new, &newer);
    assert_eq!(cmds, vec![ViewportCommand::MousePassthrough(true)]);
    // 仅锁定位变化: 无平台命令(拖拽闸在输入层消费 drag_enabled)。
    let mut locked = newer;
    locked.position_locked = true;
    assert!(settings_change_commands(&newer, &locked).is_empty());
    assert!(settings_change_commands(&old, &old).is_empty());
}

#[test]
fn close_commands_close_viewport_and_clean_settings_and_geometry_keys() {
    let mut raw: HashMap<String, bool> = HashMap::new();
    settings::write(&mut raw, 81, &DesktopWidgetSettings::default());
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    save_widget_geometry(
        &mut prefs,
        81,
        WindowGeometry {
            x: Some(10.0),
            y: Some(20.0),
            width: 300.0,
            height: 200.0,
        },
    );
    let cmds = close_widget_commands(81, &mut raw, &mut prefs);
    assert_eq!(cmds, vec![ViewportCommand::Close]);
    assert!(raw.is_empty(), "三设置键全清");
    assert!(
        prefs
            .store()
            .get_string_opt(&widget_geometry_key(81))
            .is_none(),
        "几何记忆键清除"
    );
}

#[test]
fn widget_geometry_memory_roundtrips_per_instance_and_clamps_on_restore() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    save_widget_geometry(
        &mut prefs,
        81,
        WindowGeometry {
            x: Some(100.0),
            y: Some(50.0),
            width: 320.0,
            height: 240.0,
        },
    );
    save_widget_geometry(
        &mut prefs,
        82,
        WindowGeometry {
            x: Some(500.0),
            y: Some(60.0),
            width: 400.0,
            height: 300.0,
        },
    );
    let g81 = restore_widget_geometry(&mut prefs, 81, work());
    let g82 = restore_widget_geometry(&mut prefs, 82, work());
    assert_eq!((g81.x, g81.y, g81.width), (Some(100.0), Some(50.0), 320.0));
    assert_eq!((g82.x, g82.width), (Some(500.0), 400.0), "实例几何互不串");
    // 无记忆实例 → 默认几何(位置 None)。
    let g83 = restore_widget_geometry(&mut prefs, 83, work());
    assert_eq!(g83, WindowGeometry::default());
    // 换小屏恢复 → 钳进工作区。
    let small = WorkArea {
        x: 0.0,
        y: 0.0,
        width: 600.0,
        height: 400.0,
    };
    let g = restore_widget_geometry(&mut prefs, 82, small);
    assert!(g.x.unwrap() + g.width <= 600.0 && g.y.unwrap() + g.height <= 400.0);
}

#[test]
fn viewport_ids_are_stable_and_distinct_per_instance() {
    assert_eq!(widget_viewport_id(81), widget_viewport_id(81));
    assert_ne!(widget_viewport_id(81), widget_viewport_id(82));
}
