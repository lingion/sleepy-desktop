//! SettingsLayout.kt + SettingsCards.kt token 与行决策纯函数。
//! 基线证据 (冻结 b356e2349):
//! - SettingsLayout.kt:64-73 pageInset/cardInset=16(md), cardGap/controlGap=12(sm),
//!   sectionGap=24(lg), headerGap=8(xs), descriptionGap=4(xxs), dividerInset=16,
//!   minRowHeight=52 (:72); Theme.kt:408-415 Spacing 值;
//! - :75-76 isGlasmioSettings = LiquidGlass && GlassHost != null;
//! - :102-107 groupShape = glasmio medium (Glasmio 0.1.4 = 26dp,
//!   glasmio-core GlasmioTheme.kt:33) / classic SleepyTheme.shapes.large = 16dp
//!   (Theme.kt:344); SettingsCards.kt:123,241 FlClashGlassShape(26f) 是
//!   LiquidGlass 非 glasmio 卡片形状, 不是分组形状;
//! - :390-447 SettingsListRow classic 行: min 52, disabled alpha 0.38 (:406);
//! - :452-535 SettingsPreferenceEntry glasmio: hasDescription=description 非 blank (:468),
//!   minimumHeight = hasDescription||content!=null ? 68 : 52 (:469), disabled alpha 0.5,
//!   vertical padding = rich ? 12 : 8;
//! - :538-550 SettingsSection top = first ? 0 : sectionGap - cardGap (:545);
//! - SettingsCards.kt:181-196 glasmio 段宽 requiredWidth=(maxLabel+28)*n <= maxWidth,
//!   :259 classic tabWidth=(maxLabel+32)*n+8, :266 inline=options 非空 &&
//!   titleWidth+controlGap+tabWidth <= maxWidth, :268 回退单选行当 tabWidth>maxWidth。
//!
//! 空说明零高度: isNullOrBlank 判定走 core grammar (Kotlin isBlank)。
//! 像素级渲染不移植; 本层只锁决策与算术。

use sleepy_core::format::kotlin_trim;

use crate::theme::shape::{corner_radius, ShapeToken};

/// SettingsLayout.minRowHeight (:72)。
pub const MIN_ROW_HEIGHT_DP: f32 = 52.0;
/// SettingsPreferenceEntry 富内容行高 (:469)。
pub const RICH_ROW_HEIGHT_DP: f32 = 68.0;
/// LiquidGlass 非 glasmio 卡片圆角 FlClashGlassShape(26f) (SettingsCards.kt:123,241)。
/// 与 sleepy-glass geometry::settings::CARD_CORNER_RADIUS 同一单点。
pub const LIQUID_GLASS_CARD_CORNER_DP: f32 = sleepy_glass::geometry::settings::CARD_CORNER_RADIUS;
/// Glasmio 分组形状 medium = ContinuousRoundedRectangle(26.dp)
/// (glasmio-ui 0.1.4, glasmio-core GlasmioTheme.kt:33; 本地库对版 tag v0.1.4)。
pub const GLASMIO_MEDIUM_CORNER_DP: f32 = 26.0;

/// SettingsLayout.groupShape() (:102-107): glasmio → LocalGlasmioShapes.medium;
/// 经典(含 LiquidGlass 非 glasmio 分支) → SleepyTheme.shapes.large。
pub fn group_corner_dp(style: SettingsStyle) -> f32 {
    if style.is_glasmio() {
        GLASMIO_MEDIUM_CORNER_DP
    } else {
        corner_radius(ShapeToken::Large)
    }
}
/// SettingsSection top pad 补差 (:545)。
pub const SECTION_GAP_DP: f32 = 24.0;
pub const CARD_GAP_DP: f32 = 12.0;
/// classic SettingsListRow disabled alpha (:406)。
pub const DISABLED_ALPHA_CLASSIC: f32 = 0.38;
/// glasmio SettingsPreferenceEntry disabled alpha (:485,:493)。
pub const DISABLED_ALPHA_GLASMIO: f32 = 0.5;
/// 设置行禁用透明度。
pub const fn disabled_alpha(style: SettingsStyle) -> f32 {
    if style.is_glasmio() {
        DISABLED_ALPHA_GLASMIO
    } else {
        DISABLED_ALPHA_CLASSIC
    }
}

/// 设置风格判定 (:75-76)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsStyle {
    pub liquid_glass: bool,
    pub glass_host_present: bool,
}

impl SettingsStyle {
    pub const fn resolve(liquid_glass: bool, glass_host_present: bool) -> Self {
        Self {
            liquid_glass,
            glass_host_present,
        }
    }

    pub const fn is_glasmio(self) -> bool {
        self.liquid_glass && self.glass_host_present
    }
}

/// SettingsSection top pad (:545)。
pub const fn section_top_pad(first: bool) -> f32 {
    if first {
        0.0
    } else {
        SECTION_GAP_DP - CARD_GAP_DP
    }
}

/// hasDescription = !description.isNullOrBlank() (:468)。
pub fn shows_description(description: Option<&str>) -> bool {
    match description {
        None => false,
        Some(text) => !kotlin_trim(text).is_empty(),
    }
}

/// SettingsPreferenceEntry minimumHeight (:469)。
pub const fn preference_row_height(has_description: bool, has_content: bool, glasmio: bool) -> f32 {
    if glasmio && (has_description || has_content) {
        RICH_ROW_HEIGHT_DP
    } else {
        MIN_ROW_HEIGHT_DP
    }
}

/// SettingsPreferenceEntry vertical padding (:490)。
pub const fn preference_row_vertical_padding(has_description: bool, has_content: bool) -> f32 {
    if has_description || has_content {
        12.0
    } else {
        8.0
    }
}

/// SettingsFlatCard 选项布局形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceLayout {
    /// 无选项: 仅标题 + 调用方 content, 不渲染任何选项控件
    /// (SettingsCards.kt:176 glasmio content 为 null; :232 空选项只调 content();
    /// :266 inline 要求非空; :293-307 两分支皆不渲染分段)。
    TitleAndContentOnly,
    /// classic 标题与选项同行 (SettingsCards.kt:293-301)。
    ClassicInline,
    /// classic 标题在上, 选项换行, 分段控件 (:302-307, tabWidth<=maxWidth :268)。
    ClassicStackedSegmented,
    /// classic 回退单选行 (tabWidth>maxWidth :278-290)。
    ClassicStackedRows,
    /// glasmio 分段控件 (:189-196)。
    GlasmioSegmented,
    /// glasmio 单选行 (:197-226)。
    GlasmioStackedRows,
}

/// SettingsFlatCard 选项布局决策 (纯算术, 输入为已测 dp 宽度)。
/// - 空选项: 两风格一律 TitleAndContentOnly, 分段/单选行都不渲染 (:176,:232,:266,:305)。
/// - glasmio: requiredWidth=(maxLabel+28)*n, <= maxWidth → 分段 (:187-188)。
/// - classic: tabWidth=(maxLabel+32)*n+8 (:258-259);
///   inline = options 非空 && titleWidth+controlGap+tabWidth <= maxWidth (:266);
///   非 inline 且 tabWidth <= maxWidth → 分段 (:268), 否则单选行。
pub fn flat_card_choice_layout(
    title_width: f32,
    max_label_width: f32,
    option_count: usize,
    max_width: f32,
    style: SettingsStyle,
) -> ChoiceLayout {
    if option_count == 0 {
        return ChoiceLayout::TitleAndContentOnly;
    }
    let n = option_count as f32;
    if style.is_glasmio() {
        let required_width = (max_label_width + 28.0) * n;
        if required_width <= max_width {
            ChoiceLayout::GlasmioSegmented
        } else {
            ChoiceLayout::GlasmioStackedRows
        }
    } else {
        let tab_width = (max_label_width + 32.0) * n + 8.0;
        let inline = option_count > 0 && title_width + CARD_GAP_DP + tab_width <= max_width;
        if inline {
            ChoiceLayout::ClassicInline
        } else if tab_width <= max_width {
            ChoiceLayout::ClassicStackedSegmented
        } else {
            ChoiceLayout::ClassicStackedRows
        }
    }
}
