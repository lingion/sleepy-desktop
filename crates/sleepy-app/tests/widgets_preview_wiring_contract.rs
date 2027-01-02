//! WeekGridWidePreviewLoader 状态决策 + WeekGridWideRegistrationTest 纯逻辑用例 +
//! WidgetUpdaterWiringTest 刷新清单 + WidgetVendorActionsTest 常量 +
//! WeekGridWidgetProvider.renderBitmap 餐段检测行到显示行映射(b356e2349)。
//! 预览 observe 流的监听注册/取消与位图渲染归平台壳与 widgets-2 金像轨。

use sleepy_app::widgets::forms::all_widget_variants;
use sleepy_app::widgets::forms::{
    edit_wide_grid_applies_to, refresh_receiver_names, XIAOMI_UPDATE_ACTION,
};
use sleepy_app::widgets::grid_card::{meal_break_display_index, meal_break_display_map};
use sleepy_app::widgets::preview::{
    resolve_wide_preview_status, status_has_frames, WidePreviewInput, WidePreviewStatus,
};

fn input() -> WidePreviewInput {
    WidePreviewInput {
        mode_known: true,
        receiver_unchanged: true,
        binding_unchanged: true,
        settings_unchanged: true,
        theme_unchanged: true,
        alias_unchanged: true,
        has_source: true,
        all_days_empty: false,
    }
}

// ---- WeekGridWidePreviewLoader.load 状态优先级 ----

#[test]
fn preview_unknown_receiver_is_unavailable_without_frames() {
    let mut i = input();
    i.mode_known = false;
    assert_eq!(
        resolve_wide_preview_status(&i),
        WidePreviewStatus::Unavailable
    );
    assert!(!status_has_frames(WidePreviewStatus::Unavailable));
}

#[test]
fn preview_receiver_changed_mid_render_is_unavailable_even_when_stale() {
    let mut i = input();
    i.receiver_unchanged = false;
    i.binding_unchanged = false;
    assert_eq!(
        resolve_wide_preview_status(&i),
        WidePreviewStatus::Unavailable,
        "二次可用性检查先于陈旧检查"
    );
}

#[test]
fn preview_any_re_read_difference_is_stale_and_wins_over_content_status() {
    for field in 0..4 {
        let mut i = input();
        i.has_source = false;
        match field {
            0 => i.binding_unchanged = false,
            1 => i.settings_unchanged = false,
            2 => i.theme_unchanged = false,
            _ => i.alias_unchanged = false,
        }
        assert_eq!(
            resolve_wide_preview_status(&i),
            WidePreviewStatus::Stale,
            "字段 {field} 变化必须判陈旧"
        );
        assert!(!status_has_frames(WidePreviewStatus::Stale));
    }
}

#[test]
fn preview_missing_table_is_no_table_with_one_honest_empty_frame() {
    let mut i = input();
    i.has_source = false;
    assert_eq!(resolve_wide_preview_status(&i), WidePreviewStatus::NoTable);
    assert!(status_has_frames(WidePreviewStatus::NoTable));
}

#[test]
fn preview_all_days_empty_is_empty_not_no_table() {
    let mut i = input();
    i.all_days_empty = true;
    assert_eq!(resolve_wide_preview_status(&i), WidePreviewStatus::Empty);
    assert!(status_has_frames(WidePreviewStatus::Empty));
}

#[test]
fn preview_ready_and_loading_error_frame_rules() {
    assert_eq!(
        resolve_wide_preview_status(&input()),
        WidePreviewStatus::Ready
    );
    assert!(status_has_frames(WidePreviewStatus::Ready));
    assert!(!status_has_frames(WidePreviewStatus::Loading));
    assert!(!status_has_frames(WidePreviewStatus::Error));
}

// ---- WeekGridWideRegistrationTest / WidgetUpdaterWiringTest(纯逻辑部分) ----

#[test]
fn registration_first_five_receivers_and_wide_pair_sizes() {
    let names: Vec<&str> = all_widget_variants()
        .iter()
        .map(|v| v.receiver_name)
        .collect();
    assert_eq!(
        names[..5],
        [
            "WeekGridWidgetProvider",
            "WeekGridSmallWidgetProvider",
            "WeekGridVerticalWidgetProvider",
            "WeekGridHorizontalWidgetProvider",
            "TodayWidgetReceiver",
        ]
    );
    assert!(!names.contains(&"WeekGridWideWidgetProvider"));
    for name in [
        "WeekGridVerticalWidgetProvider",
        "WeekGridHorizontalWidgetProvider",
    ] {
        let entry = all_widget_variants()
            .iter()
            .find(|v| v.receiver_name == name)
            .unwrap();
        assert_eq!((entry.width_dp, entry.height_dp), (300, 160));
        assert!(refresh_receiver_names().contains(&entry.receiver_name));
    }
}

#[test]
fn updater_refresh_list_covers_every_variant_in_declaration_order() {
    let receivers = refresh_receiver_names();
    assert_eq!(
        receivers,
        all_widget_variants()
            .iter()
            .map(|v| v.receiver_name)
            .collect::<Vec<_>>()
    );
    for expected in [
        "TodayWidgetReceiver",
        "TodaySmallWidgetReceiver",
        "TwoDayWidgetReceiver",
        "TwoDaySmallWidgetReceiver",
        "WeekListWidgetReceiver",
        "WeekListSmallWidgetReceiver",
        "WeekViewWidgetReceiver",
        "WeekViewSmallWidgetReceiver",
        "WeekGridWidgetProvider",
        "WeekGridSmallWidgetProvider",
    ] {
        assert!(receivers.contains(&expected), "缺少 {expected}");
    }
}

#[test]
fn edit_wide_grid_section_only_applies_to_explicit_new_receivers() {
    assert!(edit_wide_grid_applies_to(Some(
        "WeekGridVerticalWidgetProvider"
    )));
    assert!(edit_wide_grid_applies_to(Some(
        "WeekGridHorizontalWidgetProvider"
    )));
    for name in [
        None,
        Some("WeekGridWideWidgetProvider"),
        Some("WeekGridWidgetProvider"),
        Some("WeekGridSmallWidgetProvider"),
        Some("TodayWideWidgetReceiver"),
    ] {
        assert!(
            !edit_wide_grid_applies_to(name),
            "{name:?} 不该出现宽网格编辑段"
        );
    }
}

#[test]
fn xiaomi_refresh_action_is_public_appvault_broadcast() {
    assert_eq!(
        XIAOMI_UPDATE_ACTION,
        "miui.appwidget.action.APPWIDGET_UPDATE"
    );
}

// ---- 餐段检测行 → 显示行映射(renderBitmap :259-267) ----

fn twelve_slots() -> Vec<i32> {
    (1..=12).collect()
}

#[test]
fn meal_break_maps_left_node_to_last_matching_display_row() {
    // 午休落在第 4 节后: 配置行数组下标 3 的 node=4, 显示行 indexOfLast(nodeEnd==4)=3。
    let detected = [(3usize, 120i64)];
    let map = meal_break_display_map(&twelve_slots(), &detected, &twelve_slots());
    assert_eq!(map, vec![(3, 120)]);
    assert_eq!(meal_break_display_index(&twelve_slots(), 4), Some(3));
}

#[test]
fn meal_break_last_display_row_is_dropped() {
    // displayIndex 必须落在 0 until slots.lastIndex; 最后一行后的空隙不画带。
    assert_eq!(meal_break_display_index(&twelve_slots(), 12), None);
    let detected = [(11usize, 90i64)];
    assert!(meal_break_display_map(&twelve_slots(), &detected, &twelve_slots()).is_empty());
    // 单行窗口: lastIndex=0 → 任何命中都被丢弃。
    assert_eq!(meal_break_display_index(&[1], 1), None);
}

#[test]
fn meal_break_unknown_left_node_or_out_of_range_row_is_dropped() {
    assert_eq!(meal_break_display_index(&twelve_slots(), 99), None);
    assert_eq!(meal_break_display_index(&[], 1), None);
    let detected = [(20usize, 60i64), (0usize, 60i64)];
    let map = meal_break_display_map(&twelve_slots(), &detected, &twelve_slots());
    assert_eq!(map, vec![(0, 60)], "配置行越界项跳过, 其余保序");
}

#[test]
fn meal_break_max_node_truncates_display_slots() {
    // slots = allSlots.take(maxNode): 只显示前 4 节时第 4 节成为末行, 午休带被丢弃。
    let displayed: Vec<i32> = (1..=4).collect();
    assert_eq!(meal_break_display_index(&displayed, 4), None);
    assert_eq!(meal_break_display_index(&displayed, 2), Some(1));
    // indexOfLast: 合并槽(同 nodeEnd 重复)取最后一个。
    assert_eq!(meal_break_display_index(&[1, 2, 2, 3], 2), Some(2));
}
