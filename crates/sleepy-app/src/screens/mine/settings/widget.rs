//! 小组件设置页纯逻辑: 行序/全局外观卡展开态/三开关写入即刷。
//! 基线证据 (冻结 b356e2349) — WidgetSettingsScreen.kt:
//! - :78 expanded rememberSaveable 默认 true (与我的页折叠卡相反)。
//! - :144-154 管理入口导航; :156-184 全局外观卡 colorless → separator;
//!   :185-195 共享课表显示导航 (显示行为唯一归属 = 课表设置页, 本页无
//!   nearestBusyDay setter, WidgetMiscOrganizationContractTest 锁);
//!   :196-210 高级竖排标点; :212-231 刷新按钮 iff 已放置实例非空。
//! - 三开关 onCheckedChange (:166-170/:177-181/:203-207) 均 set + notifyDataChanged。
//!   上游单点: 键名/默认值消费 core-2 prefs::keys (KEY_WIDGET_COLORLESS=false,
//!   KEY_WIDGET_SEPARATOR=true, KEY_VERT_PUNCT_REPLACE=false)。

use sleepy_core::prefs::keys::{
    KEY_VERT_PUNCT_REPLACE, KEY_WIDGET_COLORLESS, KEY_WIDGET_SEPARATOR,
};

/// 本页可写开关面 (仅三键, 无 nearest_busy_day)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetToggle {
    Colorless,
    Separator,
    VertPunct,
}

impl WidgetToggle {
    pub fn key(self) -> &'static str {
        match self {
            Self::Colorless => "settings_widget_colorless",
            Self::Separator => "settings_widget_separator",
            Self::VertPunct => "settings_widget_vert_punct_experimental",
        }
    }
}

/// 行种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetRowKind {
    Navigation,
    CardTitle,
    SectionTitle,
    Toggle(WidgetToggle),
    RefreshButton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidgetRow {
    pub key: &'static str,
    pub kind: WidgetRowKind,
}

/// 页行序 (:144-231); items_non_empty = 已放置实例非空。
pub fn widget_page_rows(items_non_empty: bool) -> Vec<WidgetRow> {
    let mut rows = vec![
        WidgetRow {
            key: "widget_manage_entry",
            kind: WidgetRowKind::Navigation,
        },
        WidgetRow {
            key: "settings_widget_global_appearance",
            kind: WidgetRowKind::CardTitle,
        },
        WidgetRow {
            key: "settings_widget_colorless",
            kind: WidgetRowKind::Toggle(WidgetToggle::Colorless),
        },
        WidgetRow {
            key: "settings_widget_separator",
            kind: WidgetRowKind::Toggle(WidgetToggle::Separator),
        },
        WidgetRow {
            key: "settings_widget_shared_display",
            kind: WidgetRowKind::Navigation,
        },
        WidgetRow {
            key: "settings_widget_advanced",
            kind: WidgetRowKind::SectionTitle,
        },
        WidgetRow {
            key: "settings_widget_vert_punct_experimental",
            kind: WidgetRowKind::Toggle(WidgetToggle::VertPunct),
        },
    ];
    if items_non_empty {
        rows.push(WidgetRow {
            key: "mine_refresh_widgets",
            kind: WidgetRowKind::RefreshButton,
        });
    }
    rows
}

/// 行副标题键(WidgetSettingsScreen.kt:176/187/201/212); 无副标题的行返回 None。
pub fn widget_row_subtitle(key: &str) -> Option<&'static str> {
    match key {
        "settings_widget_colorless" => Some("settings_widget_colorless_sub"),
        "settings_widget_separator" => Some("settings_widget_separator_sub"),
        "settings_widget_shared_display" => Some("settings_widget_shared_display_sub"),
        "settings_widget_vert_punct_experimental" => Some("settings_vert_punct_sub"),
        _ => None,
    }
}

/// 刷新按钮存在条件 (:213)。
pub fn refresh_button_visible(items_non_empty: bool) -> bool {
    items_non_empty
}

/// 全局外观卡 (:78 默认展开)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalCardState {
    pub expanded: bool,
}

impl Default for GlobalCardState {
    fn default() -> Self {
        Self { expanded: true }
    }
}

pub fn toggle_global_card(state: &mut GlobalCardState) {
    state.expanded = !state.expanded;
}

/// 开关写入效果: set + notifyDataChanged。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidgetToggleWrite {
    pub persist_key: &'static str,
    pub value: bool,
    pub notify_data_changed: bool,
}

fn write(key: &'static str, value: bool) -> WidgetToggleWrite {
    WidgetToggleWrite {
        persist_key: key,
        value,
        notify_data_changed: true,
    }
}

pub fn set_colorless(value: bool) -> WidgetToggleWrite {
    write(KEY_WIDGET_COLORLESS, value)
}

pub fn set_separator(value: bool) -> WidgetToggleWrite {
    write(KEY_WIDGET_SEPARATOR, value)
}

pub fn set_vert_punct(value: bool) -> WidgetToggleWrite {
    write(KEY_VERT_PUNCT_REPLACE, value)
}
