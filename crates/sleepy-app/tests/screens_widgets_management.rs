//! screens/widgets/management — 管理页页级决策契约(widgets-2 单元 1)。
//! 基线(b356e2349)逐条:
//! - WidgetManagementScreen.kt:78-95 空态(空列表 → 空态文案 + 进画廊按钮);
//!   :107-118 非空 → 单分组列表; :112 showTopSeparator = index > 0;
//!   :113 onSelect(widgetId) = 编辑入口; :48-49/:67-75 右上「＋」进画廊;
//!   :56-62 ON_RESUME 重扫(平台事件归壳, 决策由重扫后行集重建表达)。
//! - :130 PlacedWidgetRow.tableLabel = tableName ?: 默认文案;
//!   :132 标题 = variant.displayNameRes(无第二形态徽章)。
//! - 删除守卫: 管理页基线没有删除行(全文无 delete 路径, 逐字核验);
//!   实例删除走 receiver onDeleted 宿主回调, 清理清单按基类分列
//!   (WidgetBindingCleanupWiringTest 3 例折算为清理清单决策锁)。
//!   widgets-1 去重: build_placed_items(行构建)/tap_request_code(路由)已在
//!   widgets::management 与 widgets_gallery_management_contract.rs 锁定, 本批只消费不重译。

use sleepy_app::screens::widgets::management::{
    build_management_page, cleanup_plan_for, is_known_receiver, ManagementAction,
    ManagementRowKind, PrefsStoreKind,
};
use sleepy_app::widgets::forms::{all_widget_variants, WidgetVariantInfo};
use sleepy_app::widgets::management::{build_placed_items, PlacedWidgetItem};

fn variant(name: &str) -> WidgetVariantInfo {
    *all_widget_variants()
        .iter()
        .find(|v| v.receiver_name == name)
        .unwrap()
}

fn placed(widget_id: i32, receiver: &str, table_name: Option<&str>) -> PlacedWidgetItem {
    PlacedWidgetItem {
        widget_id,
        variant: variant(receiver),
        table_name: table_name.map(str::to_string),
    }
}

// ---- 空态 / 非空态分支(WidgetManagementScreen.kt:78) ----

#[test]
fn empty_list_yields_empty_state_with_gallery_entry_only() {
    let page = build_management_page(vec![]);
    assert!(page.is_empty, ":78 items.isEmpty 空态分支");
    let kinds: Vec<ManagementRowKind> = page.rows.iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        vec![
            ManagementRowKind::EmptyMessage,
            ManagementRowKind::EmptyGalleryButton
        ],
        "空态 = 文案 + 画廊按钮两元素(:87-95), 无列表行"
    );
}

#[test]
fn non_empty_list_yields_single_group_rows_in_input_order() {
    let page = build_management_page(vec![
        placed(11, "WeekGridWidgetProvider", None),
        placed(7, "TodayWidgetReceiver", Some("数学课表")),
        placed(3, "TwoDayWidgetReceiver", None),
    ]);
    assert!(!page.is_empty);
    let keys: Vec<(i32, bool)> = page
        .rows
        .iter()
        .filter_map(|r| match r.kind {
            ManagementRowKind::PlacedRow => Some((r.widget_id.unwrap(), r.show_top_separator)),
            _ => None,
        })
        .collect();
    assert_eq!(
        keys,
        vec![(11, false), (7, true), (3, true)],
        "行序 = 输入序; showTopSeparator = index > 0(:112), 首行无分隔"
    );
}

#[test]
fn placed_row_title_uses_variant_label_and_subtitle_falls_back_to_default() {
    // :130 tableName ?: widget_edit_default_label; :132 标题 = displayNameRes。
    let page = build_management_page(vec![
        placed(1, "TodayWidgetReceiver", Some("本人课表")),
        placed(2, "WeekListSmallWidgetReceiver", None),
    ]);
    let first = &page.rows[0];
    assert_eq!(first.title_res, "widget_today_label");
    assert_eq!(first.subtitle.as_deref(), Some("本人课表"));
    assert!(!first.subtitle_is_default);
    let second = &page.rows[1];
    assert_eq!(second.title_res, "widget_week_list_small_label");
    assert!(second.subtitle_is_default, "tableName=None → 默认文案占位");
    assert_eq!(second.subtitle_res, Some("widget_edit_default_label"));
}

#[test]
fn placed_row_click_routes_to_edit_of_same_widget_id() {
    // :113 onSelect(item.widgetId) — 行身份 = widgetId 原样传递。
    let page = build_management_page(vec![placed(42, "TodayWideWidgetReceiver", None)]);
    assert_eq!(page.rows[0].on_click, ManagementAction::OpenEdit(42));
}

#[test]
fn gallery_entry_action_present_for_both_empty_and_non_empty() {
    // :48-49/:67-75 标题栏「＋」恒在; 空态另有正文按钮(:92)。
    for items in [vec![], vec![placed(1, "TodayWidgetReceiver", None)]] {
        let page = build_management_page(items);
        assert_eq!(page.top_bar_action, ManagementAction::OpenGallery);
    }
}

#[test]
fn rescan_rebuilds_rows_from_new_instance_set() {
    // :56-62 ON_RESUME 重扫 = 用新行集整页重建, 旧实例不残留。
    let before = build_management_page(vec![placed(1, "TodayWidgetReceiver", None)]);
    let after = build_management_page(vec![
        placed(1, "TodayWidgetReceiver", None),
        placed(9, "WeekGridVerticalWidgetProvider", Some("新课表")),
    ]);
    assert_eq!(before.rows.len(), 1);
    assert_eq!(after.rows.len(), 2);
    assert_eq!(after.rows[1].widget_id, Some(9));
}

// ---- 删除守卫: 管理页无删除路径 ----

#[test]
fn management_page_has_no_delete_action_on_any_row() {
    // 基线逐字核验: WidgetManagementScreen.kt 无删除入口; 行只 OpenEdit。
    let page = build_management_page(vec![placed(5, "TwoDaySmallWidgetReceiver", None)]);
    for row in &page.rows {
        assert!(matches!(
            row.on_click,
            ManagementAction::OpenEdit(_) | ManagementAction::None
        ));
    }
}

// ---- onDeleted 清理清单(WidgetBindingCleanupWiringTest 折算) ----

#[test]
fn today_family_cleanup_includes_nav_and_resize_generation() {
    // TodayWidget.kt:85-91: binding, nav, scroll, appearance, resize。
    let plan = cleanup_plan_for("TodayWidgetReceiver");
    let stores: Vec<PrefsStoreKind> = plan.stores.clone();
    assert_eq!(
        stores,
        vec![
            PrefsStoreKind::Binding,
            PrefsStoreKind::TodayNav,
            PrefsStoreKind::Scroll,
            PrefsStoreKind::Appearance,
        ],
        "清理序 = 基线语句序"
    );
    assert!(
        plan.clear_resize_generation,
        ":90 WidgetResizeCore.remove(id)"
    );
}

#[test]
fn twoday_family_cleanup_omits_nav_and_resize() {
    // TwoDayWidget.kt:126-130: binding, scroll, appearance(无 nav/resize)。
    let plan = cleanup_plan_for("TwoDayWidgetReceiver");
    assert_eq!(
        plan.stores,
        vec![
            PrefsStoreKind::Binding,
            PrefsStoreKind::Scroll,
            PrefsStoreKind::Appearance
        ]
    );
    assert!(!plan.clear_resize_generation);
}

#[test]
fn weeklist_and_weekview_cleanup_includes_compact_window() {
    // WeekListWidget.kt:131 / WeekViewWidget.kt:153: binding, scroll, compact, appearance。
    for receiver in ["WeekListWidgetReceiver", "WeekViewWidgetReceiver"] {
        let plan = cleanup_plan_for(receiver);
        assert_eq!(
            plan.stores,
            vec![
                PrefsStoreKind::Binding,
                PrefsStoreKind::Scroll,
                PrefsStoreKind::CompactWindow,
                PrefsStoreKind::Appearance,
            ],
            "{receiver} compact 在 scroll 后 appearance 前(基线语句序)"
        );
        assert!(!plan.clear_resize_generation);
    }
}

#[test]
fn weekgrid_base_cleanup_is_binding_scroll_appearance() {
    // WeekGridWidgetProvider.kt:102。
    let plan = cleanup_plan_for("WeekGridWidgetProvider");
    assert_eq!(
        plan.stores,
        vec![
            PrefsStoreKind::Binding,
            PrefsStoreKind::Scroll,
            PrefsStoreKind::Appearance
        ]
    );
    assert!(!plan.clear_resize_generation);
}

#[test]
fn weekgrid_wide_cleanup_replaces_scroll_with_wide_settings() {
    // WeekGridWideWidgetProvider.kt:77-81: binding, appearance, wideGridSettings
    // (无 scroll — 网格族恒静止), super.onDeleted 在循环后(:82)。
    let plan = cleanup_plan_for("WeekGridVerticalWidgetProvider");
    assert_eq!(
        plan.stores,
        vec![
            PrefsStoreKind::Binding,
            PrefsStoreKind::Appearance,
            PrefsStoreKind::WideGridSettings
        ]
    );
    assert!(!plan.clear_resize_generation);
}

#[test]
fn every_registered_variant_maps_to_a_cleanup_base() {
    // WidgetBindingCleanupWiringTest: 15 变体全部落在六个清理基类之一。
    for info in all_widget_variants() {
        let plan = cleanup_plan_for(info.receiver_name);
        assert!(
            !plan.stores.is_empty(),
            "{} 必须有清理路径(R7)",
            info.receiver_name
        );
        assert!(is_known_receiver(info.receiver_name));
    }
    // 子壳继承: small/wide/vertical/horizontal 与基类同清单。
    assert_eq!(
        cleanup_plan_for("TodaySmallWidgetReceiver"),
        cleanup_plan_for("TodayWidgetReceiver")
    );
    assert_eq!(
        cleanup_plan_for("TodayWideWidgetReceiver"),
        cleanup_plan_for("TodayWidgetReceiver")
    );
    assert_eq!(
        cleanup_plan_for("TwoDaySmallWidgetReceiver"),
        cleanup_plan_for("TwoDayWidgetReceiver")
    );
    assert_eq!(
        cleanup_plan_for("TwoDayWideWidgetReceiver"),
        cleanup_plan_for("TwoDayWidgetReceiver")
    );
    assert_eq!(
        cleanup_plan_for("WeekListSmallWidgetReceiver"),
        cleanup_plan_for("WeekListWidgetReceiver")
    );
    assert_eq!(
        cleanup_plan_for("WeekListWideWidgetReceiver"),
        cleanup_plan_for("WeekListWidgetReceiver")
    );
    assert_eq!(
        cleanup_plan_for("WeekViewSmallWidgetReceiver"),
        cleanup_plan_for("WeekViewWidgetReceiver")
    );
    assert_eq!(
        cleanup_plan_for("WeekGridSmallWidgetProvider"),
        cleanup_plan_for("WeekGridWidgetProvider")
    );
    assert_eq!(
        cleanup_plan_for("WeekGridHorizontalWidgetProvider"),
        cleanup_plan_for("WeekGridVerticalWidgetProvider")
    );
    assert!(
        !is_known_receiver("WeekGridWideWidgetProvider"),
        "宽网格抽象基类不在注册表"
    );
    assert!(!is_known_receiver("NoSuchReceiver"));
}

// ---- 与 widgets-1 行构建的接缝(消费而非重译) ----

#[test]
fn page_consumes_widgets1_row_builder_without_reordering() {
    let variants = [
        variant("WeekGridWidgetProvider"),
        variant("TodayWidgetReceiver"),
    ];
    let items = build_placed_items(
        &variants,
        |v| {
            if v.receiver_name == "TodayWidgetReceiver" {
                vec![11, 7]
            } else {
                vec![3]
            }
        },
        |_| None,
        |_| None,
    );
    let page = build_management_page(items);
    let ids: Vec<i32> = page.rows.iter().filter_map(|r| r.widget_id).collect();
    assert_eq!(
        ids,
        vec![3, 11, 7],
        "元数据序 → 系统枚举 id 序(widgets-1 单点)"
    );
}
