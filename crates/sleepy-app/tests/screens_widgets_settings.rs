//! screens/widgets/settings — 小窗行为设置(置顶/点击穿透/锁定位)契约(widgets-2 单元 4)。
//! 真源: docs/DESIGN.md :135-137 悬浮小窗节 + 用户裁决。基线 WidgetSettingsScreen
//! 没有这三项, 全部按「桌面新增」记档, 禁冒充基线对位。
//! 基线对位面(行序/三开关)归 screens-4 screens/mine/settings/widget.rs, 本文件只断言
//! 消费接缝不重复实现。
//! 语义约定(桌面新增, 窗口壳消费):
//! - 置顶默认 true(悬浮小窗定义即无边框置顶), 可关;
//! - 点击穿透默认 false; 穿透开启时窗口收不到指针事件, 锁定位生效值与拖拽
//!   一律按「已锁定」处理, 但存储值保持独立, 关闭穿透即恢复;
//! - 锁定位默认 false。

use std::collections::HashMap;

use sleepy_app::screens::widgets::settings::{
    always_on_top_key, behavior_rows, click_through_key, drag_enabled, position_locked_effective,
    position_locked_key, read, remove, set_always_on_top_effects, set_click_through_effects,
    set_position_locked_effects, write, BehaviorRow, BehaviorToggleKind, DesktopWidgetSettings,
    DesktopWriteEffects, PREFS_NAME,
};

// ---- 键名与默认值 ----

#[test]
fn per_widget_dynamic_keys_are_distinct_and_literal() {
    assert_eq!(PREFS_NAME, "widget_desktop_settings");
    assert_eq!(always_on_top_key(96), "always_on_top_96");
    assert_eq!(click_through_key(96), "click_through_96");
    assert_eq!(position_locked_key(96), "position_locked_96");
    // 同实例三键互异, 跨实例互异。
    let keys = [
        always_on_top_key(96),
        click_through_key(96),
        position_locked_key(96),
        always_on_top_key(97),
    ];
    let mut sorted = keys.to_vec();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 4, "动态键不得碰撞");
}

#[test]
fn defaults_are_on_top_true_click_through_false_position_locked_false() {
    let raw = HashMap::new();
    assert_eq!(
        read(&raw, 96),
        DesktopWidgetSettings {
            always_on_top: true,
            click_through: false,
            position_locked: false
        }
    );
    // 结构体默认与空存储一致。
    assert_eq!(DesktopWidgetSettings::default(), read(&raw, 96));
}

#[test]
fn partial_raw_falls_back_per_key_to_defaults() {
    let mut raw = HashMap::new();
    raw.insert(click_through_key(96), true);
    let settings = read(&raw, 96);
    assert!(settings.always_on_top, "缺键回默认 true");
    assert!(settings.click_through);
    assert!(!settings.position_locked, "缺键回默认 false");
}

// ---- 写入/删除 ----

#[test]
fn write_read_roundtrip_and_instance_isolation() {
    let mut raw = HashMap::new();
    write(
        &mut raw,
        96,
        &DesktopWidgetSettings {
            always_on_top: false,
            click_through: false,
            position_locked: true,
        },
    );
    write(&mut raw, 97, &DesktopWidgetSettings::default());
    assert_eq!(
        read(&raw, 96),
        DesktopWidgetSettings {
            always_on_top: false,
            click_through: false,
            position_locked: true
        }
    );
    assert_eq!(read(&raw, 97), DesktopWidgetSettings::default(), "实例隔离");
}

#[test]
fn remove_clears_only_this_instance_three_keys() {
    let mut raw = HashMap::new();
    write(&mut raw, 96, &DesktopWidgetSettings::default());
    write(&mut raw, 97, &DesktopWidgetSettings::default());
    remove(&mut raw, 96);
    assert_eq!(
        read(&raw, 96),
        DesktopWidgetSettings::default(),
        "键全清后回默认"
    );
    assert!(raw.contains_key(&always_on_top_key(97)), "他实例不受伤");
    assert_eq!(raw.len(), 3);
}

#[test]
fn three_setters_emit_exact_key_write_with_notify() {
    let on_top = set_always_on_top_effects(96, false);
    assert_eq!(
        on_top,
        DesktopWriteEffects {
            persist_key: always_on_top_key(96),
            value: false,
            notify_data_changed: true
        }
    );
    let through = set_click_through_effects(96, true);
    assert_eq!(through.persist_key, click_through_key(96));
    assert!(through.value);
    let locked = set_position_locked_effects(96, true);
    assert_eq!(locked.persist_key, position_locked_key(96));
    assert!(locked.value);
}

// ---- 生效值与窗口行为决策 ----

#[test]
fn click_through_forces_effective_position_lock_without_overwriting_storage() {
    let mut raw = HashMap::new();
    write(
        &mut raw,
        96,
        &DesktopWidgetSettings {
            always_on_top: true,
            click_through: true,
            position_locked: false,
        },
    );
    let settings = read(&raw, 96);
    assert!(!settings.position_locked, "存储值保持独立");
    assert!(
        position_locked_effective(&settings),
        "穿透生效 → 锁定位生效"
    );
    assert!(!drag_enabled(&settings), "穿透窗口收不到指针事件, 拖拽禁用");
    assert!(raw.contains_key(&click_through_key(96)));

    // 关闭穿透后恢复存储值。
    write(
        &mut raw,
        96,
        &DesktopWidgetSettings {
            always_on_top: true,
            click_through: false,
            position_locked: false,
        },
    );
    let settings = read(&raw, 96);
    assert!(!position_locked_effective(&settings));
    assert!(drag_enabled(&settings));
}

#[test]
fn effective_position_lock_covers_explicit_lock_alone() {
    let settings = DesktopWidgetSettings {
        always_on_top: true,
        click_through: false,
        position_locked: true,
    };
    assert!(position_locked_effective(&settings));
    assert!(!drag_enabled(&settings), "锁定位即禁拖拽");
}

// ---- 行为设置行(桌面新增) ----

#[test]
fn behavior_rows_lock_full_order_and_marks_desktop_new() {
    let settings = DesktopWidgetSettings {
        always_on_top: false,
        click_through: true,
        position_locked: true,
    };
    let rows = behavior_rows(&settings);
    assert_eq!(
        rows,
        vec![
            BehaviorRow {
                kind: BehaviorToggleKind::AlwaysOnTop,
                label_res: "settings_widget_always_on_top",
                value: false,
                desktop_new: true,
            },
            BehaviorRow {
                kind: BehaviorToggleKind::ClickThrough,
                label_res: "settings_widget_click_through",
                value: true,
                desktop_new: true,
            },
            BehaviorRow {
                kind: BehaviorToggleKind::PositionLocked,
                label_res: "settings_widget_position_locked",
                // 字面期望: 显式锁定 true 或 穿透 true → 生效 true(禁与实现同源现算)。
                value: true,
                desktop_new: true,
            },
        ],
        "顺序即契约(完整 Vec 相等), 三项均标桌面新增"
    );
}

#[test]
fn behavior_rows_effective_lock_reflects_click_through_coupling() {
    let settings = DesktopWidgetSettings {
        always_on_top: true,
        click_through: true,
        position_locked: false,
    };
    let rows = behavior_rows(&settings);
    assert!(rows[2].value, "行内锁定位显示的是生效值(穿透耦合)");
    let settings = DesktopWidgetSettings {
        always_on_top: true,
        click_through: false,
        position_locked: false,
    };
    assert!(!behavior_rows(&settings)[2].value);
}

// ---- 与 screens-4 基线设置页的接缝(不重复实现) ----

#[test]
fn baseline_settings_page_rows_stay_owned_by_screens4_single_point() {
    use sleepy_app::screens::mine::settings::widget::widget_page_rows;
    let rows = widget_page_rows(true);
    let keys: Vec<&str> = rows.iter().map(|r| r.key).collect();
    assert!(
        !keys.iter().any(|k| k.contains("always_on_top")
            || k.contains("click_through")
            || k.contains("position_locked")),
        "桌面新增三项不进基线页行序, 基线行序归 screens-4 单点"
    );
    assert_eq!(keys[0], "widget_manage_entry");
}
