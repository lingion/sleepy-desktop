//! render-1 义务4: screens-4 mine/设置族绘制接线纯逻辑锁。
//! 真源: screens/mine 已锁模型 + SettingsLayout.kt / MineScreen.kt 视觉常量。
//! 只锁行高/内边距/配色档位, 绘制面 cargo check 编译验证。

use sleepy_app::render::settings::{
    list_row_min_height, list_row_vertical_padding, mine_leading_box, mine_separator_color,
    stat_divider_height, stat_item_value_color, LeadingBox,
};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::light_scheme;

#[test]
fn classic_list_row_is_52_min_with_12_vertical_padding() {
    // SettingsLayout.kt:390-406: min 52, vertical pad 12, disabled alpha 0.38。
    let classic = SettingsStyle::resolve(false, false);
    assert_eq!(list_row_min_height(classic, false), 52.0);
    assert_eq!(list_row_min_height(classic, true), 52.0);
    assert_eq!(list_row_vertical_padding(classic, false), 12.0);
}

#[test]
fn glasmio_list_row_routes_to_preference_heights() {
    // :349-359 glasmio 委托 SettingsPreferenceEntry:
    // 有描述/内容 68 否则 52, vertical pad rich?12:8。
    let glasmio = SettingsStyle::resolve(true, true);
    assert_eq!(list_row_min_height(glasmio, true), 68.0);
    assert_eq!(list_row_min_height(glasmio, false), 52.0);
    assert_eq!(list_row_vertical_padding(glasmio, true), 12.0);
    assert_eq!(list_row_vertical_padding(glasmio, false), 8.0);
}

#[test]
fn mine_leading_is_36dp_box_classic_and_22dp_bare_icon_glasmio() {
    // MineScreen.kt:317-345: classic 36dp medium 盒 primaryContainer
    // 内 20dp 图标; glasmio 22dp 裸图标 tint primary。
    let classic = SettingsStyle::resolve(false, false);
    assert_eq!(
        mine_leading_box(classic),
        LeadingBox::Boxed {
            box_size: 36.0,
            icon_size: 20.0
        }
    );
    let glasmio = SettingsStyle::resolve(true, true);
    assert_eq!(
        mine_leading_box(glasmio),
        LeadingBox::BareIcon { icon_size: 22.0 }
    );
    // LiquidGlass 无宿主仍走 classic 盒(SettingsLayout isGlasmioSettings 判定)。
    let glass_no_host = SettingsStyle::resolve(true, false);
    assert_eq!(
        mine_leading_box(glass_no_host),
        LeadingBox::Boxed {
            box_size: 36.0,
            icon_size: 20.0
        }
    );
}

#[test]
fn stat_value_is_primary_and_divider_is_36dp_hairline() {
    // MineScreen.kt:299-310: value headlineSmall Bold primary,
    // VerticalDivider height 36 width 1 separatorColor。
    let scheme = light_scheme();
    assert_eq!(stat_item_value_color(&scheme), scheme.primary);
    assert_eq!(stat_divider_height(), 36.0);
    let classic = SettingsStyle::resolve(false, false);
    let color = mine_separator_color(&scheme, classic, false);
    assert_eq!(
        color.to_srgba_unmultiplied()[3],
        (0.3f32 * 255.0).round() as u8
    );
}
