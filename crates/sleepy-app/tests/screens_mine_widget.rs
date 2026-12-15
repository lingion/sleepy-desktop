//! 小组件设置页契约 (screens-4 批, 单元 8)。
//! 安卓对照: WidgetMiscOrganizationContractTest.java 两条本页用例
//! (widgetPageStartsWithManagementAndEndsWithConditionalRefresh:
//! manage → global_appearance → colorless → separator → shared_display →
//! advanced → vert_punct → if(items.isNotEmpty) → refresh;
//! sharedDateBehaviorHasOneOwnerAndWidgetPunctuationKeepsItsPreference:
//! 页内无 nearestBusyDay setter, 共享显示导航单一归属, 竖排标点保留偏好,
//! 每次变更 notifyDataChanged)。
//! 基线证据: WidgetSettingsScreen.kt:78 (expanded rememberSaveable 默认 true),
//! :144-154 (管理入口), :156-184 (全局外观卡: colorless → separator, 每次写即刷),
//! :185-195 (共享显示导航 → onOpenScheduleDisplay), :196-210 (高级竖排标点),
//! :212-231 (刷新按钮 iff items 非空, 点击 notifyDataChanged+snackbar)。
//! 键默认: core-2 keys.rs :219-225 (vert_punct=false, colorless=false, separator=true)。

use sleepy_app::screens::mine::settings::widget::{
    refresh_button_visible, set_colorless, set_separator, set_vert_punct, toggle_global_card,
    widget_page_rows, GlobalCardState, WidgetRowKind, WidgetToggle,
};

#[test]
fn page_rows_follow_contract_order_with_conditional_refresh() {
    // WidgetMiscOrganizationContractTest.widgetPageStartsWithManagementAndEndsWithConditionalRefresh
    let rows = widget_page_rows(false);
    let keys: Vec<&str> = rows.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "widget_manage_entry",
            "settings_widget_global_appearance",
            "settings_widget_colorless",
            "settings_widget_separator",
            "settings_widget_shared_display",
            "settings_widget_advanced",
            "settings_widget_vert_punct_experimental",
        ]
    );
    let with_items = widget_page_rows(true);
    let keys: Vec<&str> = with_items.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "widget_manage_entry",
            "settings_widget_global_appearance",
            "settings_widget_colorless",
            "settings_widget_separator",
            "settings_widget_shared_display",
            "settings_widget_advanced",
            "settings_widget_vert_punct_experimental",
            "mine_refresh_widgets",
        ]
    );
    // 刷新按钮 iff 已放置实例非空 (:213)。
    assert!(refresh_button_visible(true));
    assert!(!refresh_button_visible(false));
    let refresh = with_items.last().unwrap();
    assert_eq!(refresh.kind, WidgetRowKind::RefreshButton);
}

#[test]
fn manage_and_shared_display_are_navigation_entries() {
    let rows = widget_page_rows(false);
    assert_eq!(rows[0].kind, WidgetRowKind::Navigation);
    let shared = rows
        .iter()
        .find(|r| r.key == "settings_widget_shared_display")
        .unwrap();
    assert_eq!(shared.kind, WidgetRowKind::Navigation);
    // 共享显示页是显示行为唯一归属: 本页模型不含 nearest_busy_day 写入面
    // (结构锁: WidgetToggle 只有 colorless/separator/vert_punct 三键)。
    let toggles: Vec<&str> = rows
        .iter()
        .filter_map(|r| match r.kind {
            WidgetRowKind::Toggle(t) => Some(t.key()),
            _ => None,
        })
        .collect();
    assert_eq!(
        toggles,
        vec![
            "settings_widget_colorless",
            "settings_widget_separator",
            "settings_widget_vert_punct_experimental"
        ]
    );
}

#[test]
fn global_card_starts_expanded_and_toggles_in_place() {
    // :78 rememberSaveable { mutableStateOf(true) } — 与我的页折叠卡相反, 默认展开。
    let mut state = GlobalCardState::default();
    assert!(state.expanded);
    toggle_global_card(&mut state);
    assert!(!state.expanded);
    toggle_global_card(&mut state);
    assert!(state.expanded);
}

#[test]
fn every_toggle_write_persists_and_requests_widget_refresh() {
    // :166-170 / :177-181 / :203-207 三处 onCheckedChange 均 set + refreshWidgets。
    let colorless = set_colorless(true);
    assert_eq!(colorless.persist_key, "widget_colorless");
    assert_eq!(colorless.value, true);
    assert!(colorless.notify_data_changed);
    let separator = set_separator(false);
    assert_eq!(separator.persist_key, "widget_separator");
    assert_eq!(separator.value, false);
    assert!(separator.notify_data_changed);
    let punct = set_vert_punct(true);
    assert_eq!(punct.persist_key, "vert_punct_replace");
    assert_eq!(punct.value, true);
    assert!(punct.notify_data_changed);
    // 枚举面锁: 本页没有第四个可写开关。
    assert_eq!(WidgetToggle::Colorless.key(), "settings_widget_colorless");
    assert_eq!(WidgetToggle::Separator.key(), "settings_widget_separator");
    assert_eq!(
        WidgetToggle::VertPunct.key(),
        "settings_widget_vert_punct_experimental"
    );
}
