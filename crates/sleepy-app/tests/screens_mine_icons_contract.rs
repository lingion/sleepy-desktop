//! 金像移植偏差修复 S 路 3b 契约(纯模型): 我的页入口携带图标标识。
//! 依据 task-golden-triage-shell-report.md 子问题 3b, 安卓基线 v1.1.0 MineScreen.kt:167-238。

use std::collections::HashSet;

use sleepy_app::render::icons::material_icons;
use sleepy_app::screens::mine::model::{build_mine_view_model, MineIcon, MineInput, MineRoute};

/// MineScreen.kt 各入口声明的符号, 页面自上而下: (路由, 图标, icons_data.rs 符号名)。
const ANDROID_ENTRY_ICONS: [(MineRoute, MineIcon, &str); 8] = [
    (MineRoute::Appearance, MineIcon::Palette, "PALETTE"), // :167
    (MineRoute::ScheduleDisplay, MineIcon::ViewWeek, "VIEW_WEEK"), // :174
    (
        MineRoute::Reminder,
        MineIcon::Notifications,
        "NOTIFICATIONS",
    ), // :191
    (MineRoute::Holiday, MineIcon::DateRange, "DATE_RANGE"), // :198
    (MineRoute::Widget, MineIcon::Widgets, "WIDGETS"),     // :203
    (MineRoute::General, MineIcon::Tune, "TUNE"),          // :219
    (MineRoute::Backup, MineIcon::SaveAlt, "SAVE_ALT"),    // :226
    (MineRoute::About, MineIcon::Info, "INFO"),            // :238
];

fn entry_icons(liquid_glass: bool) -> Vec<(MineRoute, MineIcon)> {
    let view = build_mine_view_model(&MineInput {
        liquid_glass,
        ..MineInput::default()
    });
    let mut out: Vec<(MineRoute, MineIcon)> = view
        .sections
        .iter()
        .flat_map(|s| s.entries.iter())
        .map(|e| (e.route, e.icon))
        .collect();
    out.push((view.about.route, view.about.icon));
    out
}

/// 不变量: 七个入口加关于入口的图标身份永远等于安卓声明, 两种主题下相同。
#[test]
fn mine_entry_icons_follow_android_declarations_in_both_styles() {
    let want: Vec<(MineRoute, MineIcon)> = ANDROID_ENTRY_ICONS
        .iter()
        .map(|(route, icon, _)| (*route, *icon))
        .collect();
    for liquid_glass in [false, true] {
        assert_eq!(
            entry_icons(liquid_glass),
            want,
            "liquid_glass={liquid_glass}"
        );
    }
}

/// 不变量: 液态玻璃永远取 Filled, 否则取 Outlined(:167-238 的 if (isLiquidGlass));
/// 两个变体的名字永远能在图标表里找到; 八个入口的符号互不相同。
#[test]
fn mine_entry_icon_assets_pick_filled_for_liquid_glass_else_outlined() {
    let table = material_icons();
    let mut seen = HashSet::new();
    for (_, icon, symbol) in ANDROID_ENTRY_ICONS {
        assert_eq!(icon.asset_name(false), format!("{symbol}_OUTLINED"));
        assert_eq!(icon.asset_name(true), format!("{symbol}_FILLED"));
        for liquid_glass in [false, true] {
            let name = icon.asset_name(liquid_glass);
            assert!(table.iter().any(|(n, _)| *n == name), "图标表缺 {name}");
        }
        assert!(seen.insert(symbol), "{symbol} 重复");
    }
}
