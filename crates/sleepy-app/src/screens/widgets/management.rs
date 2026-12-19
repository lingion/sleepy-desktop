//! WidgetManagementScreen.kt(b356e2349)页级决策直译。
//! - :78-95 空态 = 空态文案 + 进画廊按钮; 非空 = 单分组列表(:107-118)。
//! - :112 showTopSeparator = index > 0; :113 行点击 onSelect(widgetId) 进编辑页。
//! - :130 副标题 = tableName ?: widget_edit_default_label; :132 标题 = displayNameRes。
//! - :48-49/:67-75 右上「＋」恒在(进画廊); :56-62 ON_RESUME 重扫由壳层触发,
//!   决策层表现为用新实例集整页重建(build_management_page 无内部缓存)。
//!   删除守卫: 基线管理页无删除入口(逐字核验无 delete 路径); 实例删除走宿主
//!   onDeleted 回调, 清理清单按基类分列(WidgetBindingCleanupWiringTest 六基类)。
//!   行构建单点 = widgets-1 widgets::management::build_placed_items, 本层只消费。

use crate::widgets::management::PlacedWidgetItem;

/// 行动作(基线仅编辑入口与画廊入口两种)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManagementAction {
    None,
    OpenEdit(i32),
    OpenGallery,
}

/// 行种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManagementRowKind {
    /// :87-91 空态文案(widget_manage_empty_v2)。
    EmptyMessage,
    /// :92-94 空态正文进画廊按钮。
    EmptyGalleryButton,
    /// :110-114 PlacedWidgetRow。
    PlacedRow,
}

/// 单行决策(PlacedWidgetRow :124-138)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagementRow {
    pub kind: ManagementRowKind,
    /// 仅 PlacedRow 有值; 行身份 = widgetId(:113 原样传递)。
    pub widget_id: Option<i32>,
    /// :132 stringResource(item.variant.displayNameRes)。
    pub title_res: &'static str,
    /// :130 已绑定且表存在 → 表名; 否则 None 并以 subtitle_res 占位。
    pub subtitle: Option<String>,
    pub subtitle_is_default: bool,
    pub subtitle_res: Option<&'static str>,
    /// :112 showTopSeparator = index > 0。
    pub show_top_separator: bool,
    pub on_click: ManagementAction,
}

/// 整页决策。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagementPage {
    pub is_empty: bool,
    pub rows: Vec<ManagementRow>,
    /// 标题栏右上「＋」(:67-75), 空态非空态恒在。
    pub top_bar_action: ManagementAction,
}

/// buildPlacedItems 产物 → 页行集(每次重扫整页重建)。
pub fn build_management_page(items: Vec<PlacedWidgetItem>) -> ManagementPage {
    let is_empty = items.is_empty();
    let rows = if is_empty {
        vec![
            ManagementRow {
                kind: ManagementRowKind::EmptyMessage,
                widget_id: None,
                title_res: "widget_manage_empty_v2",
                subtitle: None,
                subtitle_is_default: false,
                subtitle_res: None,
                show_top_separator: false,
                on_click: ManagementAction::None,
            },
            ManagementRow {
                kind: ManagementRowKind::EmptyGalleryButton,
                widget_id: None,
                title_res: "widget_gallery_title",
                subtitle: None,
                subtitle_is_default: false,
                subtitle_res: None,
                show_top_separator: false,
                on_click: ManagementAction::OpenGallery,
            },
        ]
    } else {
        items
            .iter()
            .enumerate()
            .map(|(index, item)| ManagementRow {
                kind: ManagementRowKind::PlacedRow,
                widget_id: Some(item.widget_id),
                title_res: item.variant.display_name_res,
                subtitle: item.table_name.clone(),
                subtitle_is_default: item.table_name.is_none(),
                subtitle_res: if item.table_name.is_none() {
                    Some("widget_edit_default_label")
                } else {
                    None
                },
                show_top_separator: index > 0,
                on_click: ManagementAction::OpenEdit(item.widget_id),
            })
            .collect()
    };
    ManagementPage {
        is_empty,
        rows,
        top_bar_action: ManagementAction::OpenGallery,
    }
}

/// 清理涉及的 per-widget prefs 存储(键空间单点在 widgets-1 cores/today_nav/wide_layout)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefsStoreKind {
    /// widgets::cores::binding(widget_bindings)。
    Binding,
    /// widgets::today_nav(widget_today_nav)。
    TodayNav,
    /// widgets::cores::scroll(widget_scroll_prefs)。
    Scroll,
    /// widgets::cores::compact_window(widget_compact_window_prefs)。
    CompactWindow,
    /// TodayWidgetAppearanceStore(widget_today_appearance) — 门面本批 edit.rs 交付。
    Appearance,
    /// widgets::wide_layout wide_settings_remove(widget_wide_grid)。
    WideGridSettings,
}

/// onDeleted 清理清单(顺序 = 基类 onDeleted 语句序)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupPlan {
    pub stores: Vec<PrefsStoreKind>,
    /// TodayWidget.kt:90 WidgetResizeCore.remove(id)(仅 Today 基类)。
    pub clear_resize_generation: bool,
}

/// 注册表 15 变体 → 六个清理基类的映射(继承关系逐字对基线类声明)。
fn cleanup_base(receiver_name: &str) -> Option<&'static str> {
    match receiver_name {
        "TodayWidgetReceiver" | "TodaySmallWidgetReceiver" | "TodayWideWidgetReceiver" => {
            Some("TodayWidgetReceiver")
        }
        "TwoDayWidgetReceiver" | "TwoDaySmallWidgetReceiver" | "TwoDayWideWidgetReceiver" => {
            Some("TwoDayWidgetReceiver")
        }
        "WeekListWidgetReceiver" | "WeekListSmallWidgetReceiver" | "WeekListWideWidgetReceiver" => {
            Some("WeekListWidgetReceiver")
        }
        "WeekViewWidgetReceiver" | "WeekViewSmallWidgetReceiver" => Some("WeekViewWidgetReceiver"),
        "WeekGridWidgetProvider" | "WeekGridSmallWidgetProvider" => Some("WeekGridWidgetProvider"),
        "WeekGridVerticalWidgetProvider" | "WeekGridHorizontalWidgetProvider" => {
            Some("WeekGridWideWidgetProvider")
        }
        _ => None,
    }
}

/// 注册表内 receiver 才有清理路径(WeekGridWideWidgetProvider 抽象基类不在注册表)。
pub fn is_known_receiver(receiver_name: &str) -> bool {
    crate::widgets::forms::all_widget_variants()
        .iter()
        .any(|v| v.receiver_name == receiver_name)
}

/// 删除实例时的清理决策。未知 receiver → 空清单(壳层不执行任何删除)。
pub fn cleanup_plan_for(receiver_name: &str) -> CleanupPlan {
    use PrefsStoreKind::*;
    match cleanup_base(receiver_name) {
        // TodayWidget.kt:85-91。
        Some("TodayWidgetReceiver") => CleanupPlan {
            stores: vec![Binding, TodayNav, Scroll, Appearance],
            clear_resize_generation: true,
        },
        // TwoDayWidget.kt:126-130。
        Some("TwoDayWidgetReceiver") => CleanupPlan {
            stores: vec![Binding, Scroll, Appearance],
            clear_resize_generation: false,
        },
        // WeekListWidget.kt:131 / WeekViewWidget.kt:153。
        Some("WeekListWidgetReceiver") | Some("WeekViewWidgetReceiver") => CleanupPlan {
            stores: vec![Binding, Scroll, CompactWindow, Appearance],
            clear_resize_generation: false,
        },
        // WeekGridWidgetProvider.kt:102。
        Some("WeekGridWidgetProvider") => CleanupPlan {
            stores: vec![Binding, Scroll, Appearance],
            clear_resize_generation: false,
        },
        // WeekGridWideWidgetProvider.kt:77-81(无 scroll — 网格族恒静止)。
        Some("WeekGridWideWidgetProvider") => CleanupPlan {
            stores: vec![Binding, Appearance, WideGridSettings],
            clear_resize_generation: false,
        },
        _ => CleanupPlan {
            stores: Vec::new(),
            clear_resize_generation: false,
        },
    }
}
