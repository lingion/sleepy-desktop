//! 设置行布局契约 (screens-4 批, 单元 2)。
//! 安卓对照: SettingsLayoutTest.kt (行高/圆角/空说明零高度/大字体不裁切),
//! SettingsFlatCardOverflowTest.kt (段宽算术), SettingsCardExpandPipelineTest.kt (折叠),
//! SettingsTypographyContractTest.kt (字号 token 不覆盖).
//! 基线证据: SettingsLayout.kt:64-73 (token), :75-76 (isGlasmioSettings), :102-107 (groupShape),
//! :390-447 (SettingsListRow classic, alpha .38 :406), :452-535 (SettingsPreferenceEntry, 68/52 :469, alpha .5),
//! :538-550 (SettingsSection top pad); SettingsCards.kt:181-196/:252-291 (段宽算术).

use sleepy_app::screens::mine::settings::layout::{
    flat_card_choice_layout, group_corner_dp, preference_row_height,
    preference_row_vertical_padding, section_top_pad, shows_description, ChoiceLayout,
    SettingsStyle, CARD_GAP_DP, DISABLED_ALPHA_CLASSIC, DISABLED_ALPHA_GLASMIO,
    GLASMIO_MEDIUM_CORNER_DP, LIQUID_GLASS_CARD_CORNER_DP, MIN_ROW_HEIGHT_DP, RICH_ROW_HEIGHT_DP,
    SECTION_GAP_DP,
};

#[test]
fn row_height_tokens_are_52_and_68() {
    assert_eq!(MIN_ROW_HEIGHT_DP, 52.0);
    assert_eq!(RICH_ROW_HEIGHT_DP, 68.0);
}

#[test]
fn group_corner_is_classic_large_16_and_glasmio_medium_26() {
    // SettingsLayout.kt:102-107 groupShape: glasmio → LocalGlasmioShapes.medium;
    // 经典(含非 glasmio 的 LiquidGlass) → SleepyTheme.shapes.large = 16 (Theme.kt:344)。
    // SettingsCards.kt:123,241 FlClashGlassShape(26f) 是 LiquidGlass 卡片形状, 不是分组形状。
    // Glasmio 0.1.4 medium = ContinuousRoundedRectangle(26.dp) (glasmio-core GlasmioTheme.kt:33, tag v0.1.4)。
    assert_eq!(group_corner_dp(SettingsStyle::resolve(false, false)), 16.0);
    assert_eq!(group_corner_dp(SettingsStyle::resolve(true, false)), 16.0);
    assert_eq!(group_corner_dp(SettingsStyle::resolve(false, true)), 16.0);
    assert_eq!(group_corner_dp(SettingsStyle::resolve(true, true)), 26.0);
    assert_eq!(GLASMIO_MEDIUM_CORNER_DP, 26.0);
    assert_eq!(LIQUID_GLASS_CARD_CORNER_DP, 26.0);
}

#[test]
fn disabled_alphas_are_038_classic_and_05_glasmio() {
    assert_eq!(DISABLED_ALPHA_CLASSIC, 0.38);
    assert_eq!(DISABLED_ALPHA_GLASMIO, 0.5);
}

#[test]
fn glasmio_requires_liquid_glass_and_glass_host_both() {
    assert!(!SettingsStyle::resolve(false, false).is_glasmio());
    assert!(!SettingsStyle::resolve(true, false).is_glasmio());
    assert!(!SettingsStyle::resolve(false, true).is_glasmio());
    assert!(SettingsStyle::resolve(true, true).is_glasmio());
}

#[test]
fn section_top_pad_is_zero_for_first_else_section_gap_minus_card_gap() {
    assert_eq!(SECTION_GAP_DP, 24.0);
    assert_eq!(CARD_GAP_DP, 12.0);
    assert_eq!(section_top_pad(true), 0.0);
    assert_eq!(section_top_pad(false), 12.0);
}

#[test]
fn preference_row_height_68_only_when_description_or_content_present() {
    assert_eq!(preference_row_height(true, true, false), 52.0);
    assert_eq!(preference_row_height(false, false, true), 52.0);
    assert_eq!(preference_row_height(true, false, true), 68.0);
    assert_eq!(preference_row_height(false, true, true), 68.0);
    assert_eq!(preference_row_height(true, true, true), 68.0);
}

#[test]
fn preference_row_vertical_padding_12_when_rich_else_8() {
    assert_eq!(preference_row_vertical_padding(false, false), 8.0);
    assert_eq!(preference_row_vertical_padding(true, false), 12.0);
    assert_eq!(preference_row_vertical_padding(false, true), 12.0);
}

#[test]
fn blank_but_nonempty_description_still_counts_as_absent() {
    // SettingsLayoutTest.blank-description: subtitle="  " 与无说明同高。
    assert!(!shows_description(Some("")));
    assert!(!shows_description(Some("  ")));
    assert!(
        !shows_description(Some("\u{2003}")),
        "Kotlin isBlank 覆盖 U+2003"
    );
    assert!(!shows_description(None));
    assert!(shows_description(Some("显示日期")));
    assert!(
        shows_description(Some("  显示日期  ")),
        "非空即显示, 不做 trim 后判空"
    );
}

#[test]
fn classic_flat_card_inline_decision_uses_title_plus_control_plus_tab_width() {
    // 2 选项, 最长标签 40, 标题 80, 内容宽 360:
    // tab = (40+32)*2+8 = 152; 80+12+152 = 244 <= 360 → 同行。
    assert_eq!(
        flat_card_choice_layout(80.0, 40.0, 2, 360.0, SettingsStyle::resolve(false, false)),
        ChoiceLayout::ClassicInline
    );
    // 标题 200: 200+12+152 = 364 > 360 → 选项换行, 且 tab 152 <= 360 仍分段控件。
    assert_eq!(
        flat_card_choice_layout(200.0, 40.0, 2, 360.0, SettingsStyle::resolve(false, false)),
        ChoiceLayout::ClassicStackedSegmented
    );
    // tab = (150+32)*2+8 = 372 > 360 → 单选行。
    assert_eq!(
        flat_card_choice_layout(80.0, 150.0, 2, 360.0, SettingsStyle::resolve(false, false)),
        ChoiceLayout::ClassicStackedRows
    );
}

#[test]
fn glasmio_flat_card_requires_28_inset_and_no_extra_8() {
    // 2 选项, 标签 40: required = (40+28)*2 = 136 <= 360 → 分段。
    assert_eq!(
        flat_card_choice_layout(80.0, 40.0, 2, 360.0, SettingsStyle::resolve(true, true)),
        ChoiceLayout::GlasmioSegmented
    );
    // 标签 160: required = (160+28)*2 = 376 > 360 → 单选行。
    assert_eq!(
        flat_card_choice_layout(80.0, 160.0, 2, 360.0, SettingsStyle::resolve(true, true)),
        ChoiceLayout::GlasmioStackedRows
    );
}

#[test]
fn inline_decision_is_equality_inclusive_on_both_boundaries() {
    // 80+12+152 = 244; 内容宽恰好 244 → 同行 (<=)。
    assert_eq!(
        flat_card_choice_layout(80.0, 40.0, 2, 244.0, SettingsStyle::resolve(false, false)),
        ChoiceLayout::ClassicInline
    );
    // title=0: inline=0+12+152=164>152 不成立; tab=152 恰好等于内容宽 → 分段 (<= 等值边界)。
    assert_eq!(
        flat_card_choice_layout(0.0, 40.0, 2, 152.0, SettingsStyle::resolve(false, false)),
        ChoiceLayout::ClassicStackedSegmented
    );
    assert_eq!(
        flat_card_choice_layout(200.0, 40.0, 2, 152.0, SettingsStyle::resolve(false, false)),
        ChoiceLayout::ClassicStackedSegmented
    );
}

#[test]
fn empty_options_render_title_and_content_only_in_both_styles() {
    // SettingsCards.kt:176 glasmio content = if (options.isNotEmpty()) → 空选项为 null,
    // :232 空选项只调 content(); :266 inline 要求 options 非空;
    // :293-307 两分支都不在空选项时渲染分段控件。两风格一律只出标题 + 调用方 content。
    assert_eq!(
        flat_card_choice_layout(10.0, 10.0, 0, 400.0, SettingsStyle::resolve(false, false)),
        ChoiceLayout::TitleAndContentOnly
    );
    assert_eq!(
        flat_card_choice_layout(10.0, 10.0, 0, 400.0, SettingsStyle::resolve(true, true)),
        ChoiceLayout::TitleAndContentOnly
    );
    assert_eq!(
        flat_card_choice_layout(10.0, 10.0, 0, 400.0, SettingsStyle::resolve(true, false)),
        ChoiceLayout::TitleAndContentOnly
    );
}
