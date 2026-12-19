//! render-1 义务4: screens-4 mine/设置族绘制接线。
//! 决策唯一真源 = screens/mine 已锁模型(model/about/backup_form/settings/*),
//! 本文件只做像素折算与绘制, 行序/键/文案一律消费模型输出。
//! 基线视觉证据(冻结 b356e2349):
//! - SettingsLayout.kt:64-73 pageInset/cardInset 16, cardGap/controlGap 12,
//!   sectionGap 24, headerGap 8, descriptionGap 4, dividerInset 16, minRowHeight 52;
//! - :390-406 classic SettingsListRow: min 52, horizontal cardInset 16,
//!   vertical 12, disabled alpha 0.38, 间距 controlGap 12;
//! - :349-359 glasmio 委托 SettingsPreferenceEntry(行高/内边距走
//!   settings/layout.rs preference_row_height / preference_row_vertical_padding);
//! - :120-124 separatorColor: glasmio LocalGlassColors.separator(glasmio 库
//!   颜色未移植, 本层以 outlineVariant@hairline 兜底并记档 CI 金像标定),
//!   classic outlineVariant.copy(alpha=hairline 0.3);
//! - MineScreen.kt:129-142 header headlineMedium Bold + bodyMedium 副标题,
//!   间距 xxs 4, 列间距 sectionGap 24;
//! - :272-310 StatsCard: groupShape 圆角 surfaceContainer,
//!   pad vertical md 16 / horizontal xs 8, SpaceEvenly 三列;
//!   StatItem value headlineSmall Bold primary / label labelMedium
//!   onSurfaceVariant, 间距 xxs 4, pad sm 12 / xxs 4;
//!   VerticalDivider height 36 width 1 separatorColor;
//! - :317-345 leading: classic 36dp medium 盒 primaryContainer 内 20dp
//!   onPrimaryContainer 图标; glasmio 22dp 裸图标 primary;
//!   highlighted 标题 primary(glasmio accent 未移植, primary 兜底记档);
//! - :364-382 MineSettingsSection: classic headerGap 8, glasmio 无间距。

use egui::Color32;

use crate::render::icons::{material_icons, paint_icon, Icon, KEYBOARD_ARROW_RIGHT_ROUNDED};
use crate::screens::mine::model::{MineIcon, MineRoute, MineStat, MineViewModel};
use crate::screens::mine::settings::layout::{
    disabled_alpha, group_corner_dp, preference_row_height, preference_row_vertical_padding,
    section_top_pad, SettingsStyle, SECTION_GAP_DP,
};
use crate::theme::mode::alpha;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// 页面内边距 SettingsLayout.pageInset。
pub const PAGE_INSET_DP: f32 = 16.0;
/// 分组标题与卡间距 headerGap。
pub const HEADER_GAP_DP: f32 = 8.0;
/// glasmio 分组标题(GlasmioSectionTitle 的回退几何, SettingsLayout.kt:262-275): 左右各内缩 16、
/// 文字底部留 9。39dp 最小高度来自玻璃库的实测几何, 未在此还原(会改动块间距契约, 需实机截图确认)。
const GLASMIO_SECTION_TITLE_INSET_DP: i8 = 16;
const GLASMIO_SECTION_TITLE_BOTTOM_DP: i8 = 9;
/// 描述行距 descriptionGap。
pub const DESCRIPTION_GAP_DP: f32 = 4.0;
/// 行内水平间距 controlGap。
pub const CONTROL_GAP_DP: f32 = 12.0;
/// glasmio 行尾 trailing Row 的 spacedBy(16.dp)(SettingsLayout.kt:361): 摘要与箭头外框的间距。
const GLASMIO_TRAILING_GAP_DP: f32 = 16.0;
/// 设置行左右内边距 16: 经典 SettingsListRow 是 padding(horizontal = cardInset)
/// (SettingsLayout.kt:407; cardInset = Spacing.md, :66、Theme.kt:412); glasmio
/// SettingsPreferenceEntry 外层 Row 是 padding(horizontal = 16.dp)(:482)。安卓只在
/// SettingsGroupedContent 里把它置 0(:326), 改由容器自己让出左右内边距(:316、:322);
/// 桌面没有这种容器。
const LIST_ROW_HORIZONTAL_PADDING_DP: f32 = 16.0;
/// glasmio 前导外包 Box 的 padding(horizontal = 4.dp)(SettingsLayout.kt:485)。
const GLASMIO_LEADING_PADDING_DP: f32 = 4.0;
/// glasmio 前导之后的 Spacer(Modifier.width(12.dp))(SettingsLayout.kt:486)。内层 Row 里 trailing
/// 之前的 Spacer 12(:516)与它同值, show_settings_list_row 用同一个横排间距给出两者。
const GLASMIO_LEADING_SPACER_DP: f32 = 12.0;
/// 分隔线内缩 dividerInset。
pub const DIVIDER_INSET_DP: f32 = 16.0;

/// classic SettingsListRow 最小行高(:72); glasmio 走 preference 单点(:469)。
pub fn list_row_min_height(style: SettingsStyle, has_description: bool) -> f32 {
    preference_row_height(has_description, false, style.is_glasmio())
}

/// 设置行纵向内边距: classic 恒 12(SettingsLayout.kt:407); glasmio 有描述或有内容 12, 否则 8(:494)。
pub fn list_row_vertical_padding(style: SettingsStyle, has_description: bool) -> f32 {
    if style.is_glasmio() {
        preference_row_vertical_padding(has_description, false)
    } else {
        12.0
    }
}

/// MineScreen leading 形态(:317-345)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LeadingBox {
    Boxed { box_size: f32, icon_size: f32 },
    BareIcon { icon_size: f32 },
}

/// classic 36dp medium 盒内 20dp 图标; glasmio 22dp 裸图标。
pub fn mine_leading_box(style: SettingsStyle) -> LeadingBox {
    if style.is_glasmio() {
        LeadingBox::BareIcon { icon_size: 22.0 }
    } else {
        LeadingBox::Boxed {
            box_size: 36.0,
            icon_size: 20.0,
        }
    }
}

/// 我的页入口图标图形 (MineScreen.kt:167-238): 符号来自模型 MineIcon, 变体按 isLiquidGlass
/// (SettingsStyle.liquid_glass) 取 Filled 或 Outlined, 图形取 icons_data.rs 同名常量。
/// 注意盒装与裸图标按 isGlasmioSettings 分(:327-350), 与变体判据不同。
pub fn mine_entry_icon(icon: MineIcon, style: SettingsStyle) -> &'static Icon {
    let name = icon.asset_name(style.liquid_glass);
    material_icons()
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, glyph)| *glyph)
        .unwrap_or_else(|| panic!("icons_data.rs 缺少 {name}"))
}

/// disclosure 箭头的占位外框与图形边长。
/// 经典(SettingsLayout.kt:437-444): Icon 20dp, 外框就是图形。
/// glasmio(:368-381): Box(width 8.dp, heightIn(min = 22.dp)) 居中放 requiredSize 22dp 的
/// SF chevron.forward, 字形左右溢出外框。桌面没有 SF 字形, icons_data.rs 也没有这个符号
/// (该文件不在本路所有权内), 所以两支都画 KEYBOARD_ARROW_RIGHT_ROUNDED,
/// 即经典分支用的 Icons.AutoMirrored.Rounded.KeyboardArrowRight。
pub fn disclosure_frame(style: SettingsStyle) -> (egui::Vec2, f32) {
    if style.is_glasmio() {
        (egui::vec2(8.0, 22.0), 22.0)
    } else {
        (egui::vec2(20.0, 20.0), 20.0)
    }
}

/// glasmio 设置分组内 tertiaryContent 的 alpha(SettingsLayout.kt:148 SettingsGlassColors)。
const SETTINGS_GLASS_TERTIARY_ALPHA: f32 = 0.72;

/// disclosure 箭头着色。经典: secondaryContentColor()(:127, onSurfaceVariant)
/// .copy(alpha = Alpha.inactive)(:441)。glasmio: LocalGlassColors.tertiaryContent(:377),
/// 设置分组由 SettingsGroupedList(:167-168) 换成 SettingsGlassColors,
/// 即 onSurfaceVariant.copy(alpha = .72f)(:148)。
pub fn disclosure_tint(scheme: &WakeUpColorScheme, style: SettingsStyle) -> Color32 {
    let a = if style.is_glasmio() {
        SETTINGS_GLASS_TERTIARY_ALPHA
    } else {
        alpha::INACTIVE
    };
    crate::render::theme::with_alpha(scheme.on_surface_variant, a)
}

/// StatItem value 色(:301): primary。
pub fn stat_item_value_color(scheme: &WakeUpColorScheme) -> Color32 {
    scheme.primary
}

/// StatsCard 竖分隔线高(:283): 36dp。
pub fn stat_divider_height() -> f32 {
    36.0
}

/// StatsCard 竖分隔线宽(MineScreen.kt:275、:282): 1dp。
const STAT_DIVIDER_WIDTH_DP: f32 = 1.0;
/// StatItem 内边距(MineScreen.kt:298): 水平 Spacing.sm 12, 垂直 Spacing.xxs 4(Theme.kt:411、:409)。
const STAT_ITEM_PADDING_H_DP: f32 = 12.0;
const STAT_ITEM_PADDING_V_DP: f32 = 4.0;
/// StatItem 数值与标签的间距 spacedBy(Spacing.xxs 4)(MineScreen.kt:294)。
const STAT_ITEM_GAP_DP: f32 = 4.0;

/// Arrangement.SpaceEvenly(StatsCard, MineScreen.kt:268): 把行内剩余宽平均分成子项数加一份,
/// 放在首个子项之前、相邻子项之间和最后一个子项之后; 返回各子项左缘相对行左缘的偏移。
/// 子项总宽超过行宽时间隙取 0, 子项从行左缘起依次排开。
fn space_evenly_offsets(total: f32, widths: &[f32]) -> Vec<f32> {
    let used: f32 = widths.iter().sum();
    let gap = ((total - used) / (widths.len() as f32 + 1.0)).max(0.0);
    let mut x = gap;
    widths
        .iter()
        .map(|w| {
            let at = x;
            x += w + gap;
            at
        })
        .collect()
}

/// separatorColor(:120-124): glasmio = LocalGlassColors.separator
/// (Glasmio v0.1.4 GlassTokens.kt:186 真值, light 0xFFE6E6E6 / dark 0x2BFFFFFF;
/// SettingsGlassColors.kt:147 保留 Glasmio 原值), classic = outlineVariant@hairline。
pub fn mine_separator_color(
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    dark: bool,
) -> Color32 {
    if style.is_glasmio() {
        return if dark {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x2B)
        } else {
            Color32::from_rgb(0xE6, 0xE6, 0xE6)
        };
    }
    let rgba = scheme.outline_variant.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(
        rgba[0],
        rgba[1],
        rgba[2],
        (alpha::HAIRLINE * 255.0).round() as u8,
    )
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    formatted_label(ui, text, text_format(token), color);
}

/// 设置分组标题(SettingsSectionTitle, SettingsLayout.kt:256-283)。glasmio 是 labelLarge、
/// 次要色, 左右内缩 16、底部留 9; 其余(经典与无玻璃宿主的液态玻璃)是 SectionHeader
/// (SettingsCards.kt:65-80): headingStyle、onBackground, 不内缩、不留底。
fn settings_section_title(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    text: &str,
) {
    if style.is_glasmio() {
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: GLASMIO_SECTION_TITLE_INSET_DP,
                right: GLASMIO_SECTION_TITLE_INSET_DP,
                top: 0,
                bottom: GLASMIO_SECTION_TITLE_BOTTOM_DP,
            })
            .show(ui, |ui| {
                styled_label(ui, text, TypeToken::LabelLarge, scheme.on_surface_variant);
            });
    } else {
        styled_label(ui, text, TypeToken::TitleSmall, scheme.on_background);
    }
}

/// 安卓 `.copy(fontWeight = FontWeight.Bold)` 的桌面落点(我的页标题 MineScreen.kt:134、
/// 统计数值 :302): 字号、行高与字距照字阶, 字族换成 bold_family(桌面只嵌三档字重,
/// 先例 pages.rs 管理页标题)。
fn bold_text_format(token: TypeToken) -> egui::TextFormat {
    let mut format = text_format(token);
    format.font_id.family = crate::theme::fonts::bold_family();
    format
}

/// styled_label 的 Bold 版, 字阶见 bold_text_format。
fn styled_bold_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    formatted_label(ui, text, bold_text_format(token), color);
}

fn formatted_label(ui: &mut egui::Ui, text: &str, mut format: egui::TextFormat, color: Color32) {
    format.color = color;
    // P2-4: 资源键经单点解析出中文; 数据面文本原样透传。
    let text = crate::render::strings::resolve_string(text);
    let job = egui::text::LayoutJob::single_section(text, format);
    ui.add(egui::Label::new(job));
}

/// styled_label 的量测版: 同样经 resolve_string 单点解析, 排成不换行的 galley,
/// 供要先量尺寸、再按位置摆放的统计卡使用。
fn styled_galley(
    ui: &egui::Ui,
    text: &str,
    token: TypeToken,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    formatted_galley(ui, text, text_format(token), color)
}

/// styled_galley 的 Bold 版, 字阶见 bold_text_format。
fn styled_bold_galley(
    ui: &egui::Ui,
    text: &str,
    token: TypeToken,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    formatted_galley(ui, text, bold_text_format(token), color)
}

fn formatted_galley(
    ui: &egui::Ui,
    text: &str,
    mut format: egui::TextFormat,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    format.color = color;
    let text = crate::render::strings::resolve_string(text);
    ui.painter()
        .layout_job(egui::text::LayoutJob::single_section(text, format))
}

/// styled_galley 的折行版: 按 max_width 以 TextWrapMode::Wrap 折行, 与 egui Label 在纵向子区里
/// 用可用宽覆盖 job.wrap 的结果一致(egui-0.38.0 src/widget_text.rs:882-885), 供要先量文字列
/// 高度、再按整行高居中摆放的设置行使用。
fn styled_wrapped_galley(
    ui: &egui::Ui,
    text: &str,
    token: TypeToken,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut format = text_format(token);
    format.color = color;
    let text = crate::render::strings::resolve_string(text);
    let mut job = egui::text::LayoutJob::single_section(text, format);
    job.wrap =
        egui::text::TextWrapping::from_wrap_mode_and_width(egui::TextWrapMode::Wrap, max_width);
    ui.painter().layout_job(job)
}

/// StatsCard 的 Row 内容(MineScreen.kt:262-286): StatItem、VerticalDivider、StatItem、
/// VerticalDivider、StatItem。先量出每个子项, 再一次占下整行(宽为卡内宽, 高为最高子项的高),
/// 按 SpaceEvenly 横向摆放, 按 CenterVertically 在整行高度内居中; 不用 ui.horizontal 边放边长。
fn show_mine_stats_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    stats: &[MineStat],
) -> Option<SettingsAction> {
    // StatItem(:290-310): 数值 headlineSmall Bold primary(:300-304), 标签 labelMedium
    // onSurfaceVariant, spacedBy(xxs 4), padding(horizontal = sm 12, vertical = xxs 4), 两段文字
    // 水平居中(:293)。
    let items: Vec<_> = stats
        .iter()
        .map(|stat| {
            let value = styled_bold_galley(
                ui,
                &stat.value,
                TypeToken::HeadlineSmall,
                stat_item_value_color(scheme),
            );
            let label = styled_galley(
                ui,
                &stat.label,
                TypeToken::LabelMedium,
                scheme.on_surface_variant,
            );
            let size = egui::vec2(
                value.size().x.max(label.size().x) + 2.0 * STAT_ITEM_PADDING_H_DP,
                value.size().y + STAT_ITEM_GAP_DP + label.size().y + 2.0 * STAT_ITEM_PADDING_V_DP,
            );
            (value, label, size)
        })
        .collect();
    // 子项依次为 StatItem 与 VerticalDivider 交替(:271-285): 第 k 个 StatItem 在第 2k 格,
    // 它前面的分隔线在第 2k-1 格。
    let divider = egui::vec2(STAT_DIVIDER_WIDTH_DP, stat_divider_height());
    let mut sizes = Vec::with_capacity(items.len() * 2);
    for (index, (_, _, size)) in items.iter().enumerate() {
        if index > 0 {
            sizes.push(divider);
        }
        sizes.push(*size);
    }
    let row_height = sizes.iter().map(|s| s.y).fold(0.0, f32::max);
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), row_height),
        egui::Sense::hover(),
    );
    let widths: Vec<f32> = sizes.iter().map(|s| s.x).collect();
    let offsets = space_evenly_offsets(row.width(), &widths);
    // CenterVertically(:269): 每个子项在整行高度内居中。
    let slot = |index: usize| {
        let size = sizes[index];
        egui::Rect::from_min_size(
            egui::pos2(row.left() + offsets[index], row.center().y - size.y / 2.0),
            size,
        )
    };
    let separator = mine_separator_color(scheme, style, ui.ctx().global_style().visuals.dark_mode);
    let mut action = None;
    for (index, (value, label, _)) in items.into_iter().enumerate() {
        if index > 0 {
            ui.painter()
                .rect_filled(slot(2 * index - 1), 0.0, separator);
        }
        let item = slot(2 * index);
        let value_top = item.top() + STAT_ITEM_PADDING_V_DP;
        let label_top = value_top + value.size().y + STAT_ITEM_GAP_DP;
        let value_pos = egui::pos2(item.center().x - value.size().x / 2.0, value_top);
        let label_pos = egui::pos2(item.center().x - label.size().x / 2.0, label_top);
        ui.painter().galley(value_pos, value, Color32::TRANSPARENT);
        ui.painter().galley(label_pos, label, Color32::TRANSPARENT);
        // StatItem 整块可点(:296-297 clip + noRippleClickable 在 padding 之外)。
        if ui
            .interact(
                item,
                ui.scope_id().with(("mine_stat", index)),
                egui::Sense::click(),
            )
            .clicked()
        {
            action = Some(stats[index].route);
        }
    }
    action
}

/// mine 入口行帧动作: 路由目标。
pub type SettingsAction = MineRoute;

/// 通用设置行(SettingsListRow 消费面), 不带前导图标。
/// leading 布尔入参只为宿主 main.rs 与各设置页的既有调用点保留, 它们都传 false;
/// 带前导图标的行走 show_settings_icon_row。
pub fn show_settings_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    description: Option<&str>,
    enabled: bool,
    highlighted: bool,
    show_top_separator: bool,
    leading: bool,
) -> bool {
    debug_assert!(!leading, "带前导图标的行改走 show_settings_icon_row");
    show_settings_icon_row(
        ui,
        scheme,
        style,
        title,
        description,
        enabled,
        highlighted,
        show_top_separator,
        None,
    )
}

/// 带前导图标、不带行尾摘要的设置行, 委托 show_settings_list_row(detail 传 None)。
/// leading 是前导图标图形(MineScreen.kt:327-350 的 mine-entry-icon), None 时不画前导。
pub fn show_settings_icon_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    description: Option<&str>,
    enabled: bool,
    highlighted: bool,
    show_top_separator: bool,
    leading: Option<&Icon>,
) -> bool {
    show_settings_list_row(
        ui,
        scheme,
        style,
        title,
        description,
        None,
        enabled,
        highlighted,
        show_top_separator,
        leading,
    )
}

/// 通用设置行(SettingsListRow 消费面, SettingsLayout.kt:334-448): 标题/描述/行尾摘要/leading/箭头。
/// description 对应 subtitle, 画在标题下面(:421-427); detail 对应 detail, 画在标题列之后、
/// 箭头之前(:429-435)。enabled=false 时行顶分隔线之外的整行按 disabled_alpha 变淡, 经典 0.38
/// (:406), glasmio 0.5(:485、:493)。
/// leading 是前导图标图形(MineScreen.kt:327-350 的 mine-entry-icon), None 时不画前导。
pub fn show_settings_list_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    description: Option<&str>,
    detail: Option<&str>,
    enabled: bool,
    highlighted: bool,
    show_top_separator: bool,
    leading: Option<&Icon>,
) -> bool {
    let has_desc = crate::screens::mine::settings::layout::shows_description(description);
    if show_top_separator {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter().rect_filled(
            rect.shrink2(egui::vec2(DIVIDER_INSET_DP, 0.0)),
            0.0,
            mine_separator_color(scheme, style, ui.ctx().global_style().visuals.dark_mode),
        );
    }
    let min_h = list_row_min_height(style, has_desc);
    // 左右内边距与纵向内边距分开取。原来把纵向内边距(经典 12, glasmio 12 或 8)
    // 当左右留白, 纵向反而没加。安卓经典 Row 先 heightIn(min = 52) 再 padding(horizontal =
    // cardInset 16, vertical = 12)(SettingsLayout.kt:405-407), 内边距算在最小行高之内; glasmio
    // 外层 Row 左右 16(:482), 前导在外层、只有左右 4(:484-487), 内层 Row 先 heightIn(min) 再
    // padding(vertical = 有描述 12 否则 8)(:491、:494)。
    let h_pad = LIST_ROW_HORIZONTAL_PADDING_DP;
    let v_pad = list_row_vertical_padding(style, has_desc);
    let title_color = if highlighted {
        scheme.primary // glasmio accent 未移植, primary 兜底记档
    } else {
        scheme.on_surface
    };
    let response = ui
        .horizontal(|ui| {
            // 禁用态: 安卓经典 Row 带 .alpha(if (enabled) 1f else 0.38f)(SettingsLayout.kt:406),
            // 前导、标题列、摘要与箭头都在这个 Row 里(:411-444); glasmio 前导 Box 与内层 Row 各带
            // .alpha(if (enabled) 1f else .5f)(:485、:493), 内层 Row 包着标题列与 trailing。两支都是
            // 行顶分隔线之外的内容一起变淡, 分隔线不变(经典 :392-397 在 Row 之外, glasmio :492 的
            // 分隔线修饰排在 alpha 之前); 这里的分隔线在上面另占一行先画, 不在这个横排里。原来只有
            // 标题色乘了透明度, 前导、描述、摘要与箭头照常不透明。现在给横排的画笔乘上禁用透明度:
            // 画笔每次加入形状时把系数乘在颜色上(egui-0.38.0 src/painter.rs:201-208、:563-569),
            // 子区复制父级画笔(src/ui.rs:241), 文字列与行尾子区一并变淡。egui 逐个形状相乘, 不像
            // Compose 的 alpha 先整层合成再变淡, 前导底盒与盒内图标重叠处会透出底盒颜色。
            if !enabled {
                ui.multiply_opacity(disabled_alpha(style));
            }
            // 安卓 Row(verticalAlignment = CenterVertically) 是子项量完后整行统一纵向居中
            // (SettingsLayout.kt:398-410; glasmio :470-471、:488-496)。egui 横排按放入那一刻的
            // 行高居中, ui.vertical 子区又从行顶往下排(egui-0.38.0 src/ui.rs:2667-2672), 所以先量出
            // 前导、文字列与箭头, 定下整行高再逐个放入: 前导与箭头在定高的行里居中, 文字列用
            // allocate_ui_with_layout 给定宽高, 在行内居中(layout.rs:604-614、:639-653)。
            let leading_side = leading.map(|_| match mine_leading_box(style) {
                LeadingBox::Boxed { box_size, .. } => box_size,
                LeadingBox::BareIcon { icon_size } => icon_size,
            });
            let (frame, glyph) = disclosure_frame(style);
            // 横排子项间距: 经典 Row spacedBy(controlGap 12)(:409); glasmio 前导之后的 Spacer 12
            // (:486)与 trailing 之前的 Spacer 12(:516)同值, 都由这一个间距给出。
            let gap_x = if style.is_glasmio() {
                GLASMIO_LEADING_SPACER_DP
            } else {
                CONTROL_GAP_DP
            };
            // 摘要到箭头外框的间距: 经典同在 spacedBy(controlGap 12) 的 Row 里(:409), glasmio
            // trailing Row spacedBy 16(:361)。
            let trailing_gap = if style.is_glasmio() {
                GLASMIO_TRAILING_GAP_DP
            } else {
                CONTROL_GAP_DP
            };
            let leading_extent = leading_side.map_or(0.0, |side| {
                if style.is_glasmio() {
                    GLASMIO_LEADING_PADDING_DP + side + GLASMIO_LEADING_PADDING_DP + gap_x
                } else {
                    side + gap_x
                }
            });
            // 行尾摘要(SettingsListRow 的 detail): 经典 descriptionStyle bodySmall(:429-435、:96-100);
            // glasmio 进 trailing Row, 用 itemStyle 14sp(:358-366、:89-93); 着色 secondaryContentColor,
            // 即 onSurfaceVariant(:127)。不折行, 先量出宽, 文字列宽要扣去它。
            let detail_galley = crate::screens::mine::settings::layout::shows_description(detail)
                .then(|| {
                    let token = if style.is_glasmio() {
                        TypeToken::BodyMedium
                    } else {
                        TypeToken::BodySmall
                    };
                    styled_galley(ui, detail.unwrap_or(""), token, scheme.on_surface_variant)
                });
            // 行尾宽: 文字列到行尾的间距、摘要(连它到箭头的间距)、箭头外框与右侧内边距。
            let trailing_extent = gap_x
                + detail_galley
                    .as_ref()
                    .map_or(0.0, |galley| galley.size().x + trailing_gap)
                + frame.x
                + h_pad;
            // 文字列宽: 安卓标题列是 Column(weight 1f)(经典 :412-415, glasmio
            // :497-500), 只拿其余子项量完后剩下的宽, 即行宽减左右内边距、前导(连间距)与行尾。原来
            // 只扣到前导为止, 长标题折到行右缘, 压住摘要与箭头。先按这个宽折行量出 galley, 下面再
            // 给文字列同样的宽。
            let text_w = (ui.available_width() - h_pad - leading_extent - trailing_extent).max(0.0);
            // itemStyle bodyMedium(:75-107)。P2-4: 标题键单点解析。
            let title_galley =
                styled_wrapped_galley(ui, title, TypeToken::BodyMedium, title_color, text_w);
            let description_galley = has_desc.then(|| {
                styled_wrapped_galley(
                    ui,
                    description.unwrap_or(""),
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                    text_w,
                )
            });
            let text_h = title_galley.size().y
                + description_galley
                    .as_ref()
                    .map_or(0.0, |galley| DESCRIPTION_GAP_DP + galley.size().y);
            let trailing_h = frame
                .y
                .max(detail_galley.as_ref().map_or(0.0, |galley| galley.size().y));
            let leading_h = leading_side.unwrap_or(0.0);
            // 纵向内边距算在最小行高之内(heightIn 在 padding 之前)。经典前导、文字列、行尾同在
            // 一个 Row 里, 一起加上下 12(:405-411); glasmio 前导在外层 Row, 没有纵向内边距,
            // 只和内层 Row 的高取大(:484-494)。
            let row_h = if style.is_glasmio() {
                min_h
                    .max(text_h.max(trailing_h) + 2.0 * v_pad)
                    .max(leading_h)
            } else {
                min_h.max(text_h.max(trailing_h).max(leading_h) + 2.0 * v_pad)
            };
            ui.set_min_height(row_h);
            ui.add_space(h_pad);
            // 前导与文字列、文字列与行尾的间距(见上 gap_x): 经典 Row spacedBy(controlGap 12)
            // (:409); glasmio 是前导 Box 左右各 4 之后再 Spacer 12(:485-486), trailing 之前再
            // Spacer 12(:516)。
            ui.spacing_mut().item_spacing.x = gap_x;
            if let Some(icon) = leading {
                if style.is_glasmio() {
                    ui.add_space(GLASMIO_LEADING_PADDING_DP);
                }
                match mine_leading_box(style) {
                    LeadingBox::Boxed {
                        box_size,
                        icon_size,
                    } => {
                        let (box_rect, _) = ui.allocate_exact_size(
                            egui::vec2(box_size, box_size),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(
                            box_rect,
                            corner_radius(ShapeToken::Medium),
                            scheme.primary_container,
                        );
                        // MineScreen.kt:343-348: 盒内居中 20dp onPrimaryContainer 图标。
                        let inner = egui::Rect::from_center_size(
                            box_rect.center(),
                            egui::vec2(icon_size, icon_size),
                        );
                        paint_icon(ui.painter(), icon, inner, scheme.on_primary_container);
                    }
                    LeadingBox::BareIcon { icon_size } => {
                        let (icon_rect, _) = ui.allocate_exact_size(
                            egui::vec2(icon_size, icon_size),
                            egui::Sense::hover(),
                        );
                        // :329-334: 22dp primary 裸图标。
                        paint_icon(ui.painter(), icon, icon_rect, scheme.primary);
                    }
                }
                if style.is_glasmio() {
                    ui.add_space(GLASMIO_LEADING_PADDING_DP);
                }
            }
            ui.allocate_ui_with_layout(
                egui::vec2(text_w, text_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                    ui.add(egui::Label::new(title_galley));
                    if let Some(galley) = description_galley {
                        ui.add(egui::Label::new(galley));
                    }
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // 行尾留白放在这个 right_to_left 子区里, 先留白再放箭头。子区占满了行内剩余宽,
                // 若在子区之后再 add_space, 光标会越过行的右缘, add_space 把本行的 min_rect 与
                // max_rect 扩到光标处(egui-0.38.0 src/layout.rs:674-679、:59-63), 整行就比卡片
                // 宽; 卡片内容区随之扩大(:52-55), 后面各行跟着逐个变宽。
                ui.add_space(h_pad);
                // 箭头与左侧摘要的间距(见上 trailing_gap): 经典 Row spacedBy(controlGap 12)(:409),
                // glasmio trailing Row spacedBy 16(:361)。
                ui.spacing_mut().item_spacing.x = trailing_gap;
                // disclosure 箭头(SettingsLayout.kt:437-444 经典, :368-381 glasmio)。
                let (rect, _) = ui.allocate_exact_size(frame, egui::Sense::hover());
                paint_icon(
                    ui.painter(),
                    &KEYBOARD_ARROW_RIGHT_ROUNDED,
                    egui::Rect::from_center_size(rect.center(), egui::vec2(glyph, glyph)),
                    disclosure_tint(scheme, style),
                );
                // 右到左布局里箭头之后放摘要, 摘要就落在箭头左侧、标题列之后(:429-444 经典,
                // :364-368 glasmio), 与整行同一纵向中线。
                if let Some(galley) = detail_galley {
                    ui.add(egui::Label::new(galley));
                }
            });
        })
        .response;
    let interact = ui.interact(
        response.rect,
        ui.scope_id().with(("settings_row", title)),
        egui::Sense::click(),
    );
    enabled && interact.clicked()
}

/// 我的页整页(MineScreen 消费面): header → stats → 分组卡 → 关于卡。
pub fn show_mine_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    view: &MineViewModel,
) -> Option<SettingsAction> {
    let mut action = None;
    egui::Frame::new()
        .inner_margin(egui::Margin::same(PAGE_INSET_DP as i8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = SECTION_GAP_DP;
            // Header(:129-142): headlineMedium Bold(:134) + bodyMedium, xxs 4。
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                styled_bold_label(
                    ui,
                    &view.header_title,
                    TypeToken::HeadlineMedium,
                    scheme.on_background,
                );
                styled_label(
                    ui,
                    &view.header_subtitle,
                    TypeToken::BodyMedium,
                    scheme.on_surface_variant,
                );
            });
            // StatsCard(:251-287): groupShape 圆角 surfaceContainer, fillMaxWidth,
            // padding(vertical = md 16, horizontal = xs 8); 行内排布见 show_mine_stats_row。
            egui::Frame::new()
                .fill(scheme.surface_container)
                .corner_radius(group_corner_dp(style))
                .inner_margin(egui::Margin::symmetric(8, 16))
                .show(ui, |ui| {
                    if let Some(route) = show_mine_stats_row(ui, scheme, style, &view.stats) {
                        action = Some(route);
                    }
                });
            // 分组卡(:159-227): classic headerGap 8 / glasmio 无间距(:364-382)。
            // 页面是 spacedBy(sectionGap) 的 LazyColumn(MineScreen.kt:127), 块间距已由上面的
            // item_spacing 给出; SettingsSection 的 sectionGap - cardGap 补差只属于设置子页。
            for section in &view.sections {
                ui.vertical(|ui| {
                    // 液态玻璃(含无玻璃宿主)的 MineSettingsSection 是不带间距的 Column
                    // { SettingsSectionTitle; content }(MineScreen.kt:369-373); 经典才是
                    // spacedBy(headerGap)(:375-381)。
                    ui.spacing_mut().item_spacing.y = if style.liquid_glass {
                        0.0
                    } else {
                        HEADER_GAP_DP
                    };
                    settings_section_title(ui, scheme, style, &section.title);
                    egui::Frame::new()
                        .fill(scheme.surface_container)
                        .corner_radius(group_corner_dp(style))
                        .show(ui, |ui| {
                            // 安卓经典 SettingsGroupedList 是不带 verticalArrangement 的
                            // Column(SettingsLayout.kt:180-187), 行与行之间没有间距, 分隔线画在下一行
                            // 行顶(SettingsListRow 是 Column { HorizontalDivider; Row }, :391-398)。
                            // 卡内 Ui 原来继承分组 ui.vertical 的 HEADER_GAP 8, 分隔线上下各多 8;
                            // glasmio 的分组本来就是 0, 不受影响。
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for entry in &section.entries {
                                // SettingsItem 把摘要传给 SettingsListRow 的 detail, 不传 subtitle
                                // (MineScreen.kt:324-326)。
                                if show_settings_list_row(
                                    ui,
                                    scheme,
                                    style,
                                    &entry.label,
                                    None,
                                    entry.detail.as_deref(),
                                    true,
                                    entry.highlighted,
                                    entry.show_top_separator,
                                    entry.has_icon.then(|| mine_entry_icon(entry.icon, style)),
                                ) {
                                    action = Some(entry.route);
                                }
                            }
                        });
                });
            }
            // 关于卡(:229-241): 无分组标题。
            egui::Frame::new()
                .fill(scheme.surface_container)
                .corner_radius(group_corner_dp(style))
                .show(ui, |ui| {
                    if show_settings_list_row(
                        ui,
                        scheme,
                        style,
                        &view.about.label,
                        None,
                        view.about.detail.as_deref(),
                        true,
                        view.about.highlighted,
                        view.about.show_top_separator,
                        view.about
                            .has_icon
                            .then(|| mine_entry_icon(view.about.icon, style)),
                    ) {
                        action = Some(view.about.route);
                    }
                });
        });
    action
}

/// Material3 Switch 轨道宽(安卓 SwitchDefaults 52 x 32)。
pub const SWITCH_TRACK_W_DP: f32 = 52.0;
/// Material3 Switch 轨道高。
pub const SWITCH_TRACK_H_DP: f32 = 32.0;
/// 选中拇指直径 24 的半径。
const SWITCH_THUMB_CHECKED_R_DP: f32 = 12.0;
/// 未选中拇指直径 16 的半径。
const SWITCH_THUMB_UNCHECKED_R_DP: f32 = 8.0;
/// 拇指圆心到所在一侧轨道边的距离(选中 4 + 12, 未选中 8 + 8, 两态一致)。
const SWITCH_THUMB_CENTER_INSET_DP: f32 = 16.0;
/// 未选中轨道描边宽。
const SWITCH_UNCHECKED_OUTLINE_DP: f32 = 2.0;

/// Material3 Switch: 选中轨道 primary + 拇指 onPrimary(24), 未选中轨道 surfaceContainerHighest
/// 加 2dp outline 描边 + 拇指 outline(16)。状态切换按同一进度插值颜色、拇指位置与大小。
pub fn material_switch(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    value: &mut bool,
) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(
        egui::vec2(SWITCH_TRACK_W_DP, SWITCH_TRACK_H_DP),
        egui::Sense::click(),
    );
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let checked = *value;
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, checked, ""));
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(response.id, checked);
        let track_fill = scheme
            .surface_container_highest
            .lerp_to_gamma(scheme.primary, t);
        let outline = egui::Stroke::new(SWITCH_UNCHECKED_OUTLINE_DP * (1.0 - t), scheme.outline);
        let painter = ui.painter();
        painter.rect(
            rect,
            egui::CornerRadius::same((SWITCH_TRACK_H_DP / 2.0) as u8),
            track_fill,
            outline,
            egui::StrokeKind::Inside,
        );
        let left = rect.min.x + SWITCH_THUMB_CENTER_INSET_DP;
        let right = rect.max.x - SWITCH_THUMB_CENTER_INSET_DP;
        let center = egui::pos2(left + (right - left) * t, rect.center().y);
        let radius = SWITCH_THUMB_UNCHECKED_R_DP
            + (SWITCH_THUMB_CHECKED_R_DP - SWITCH_THUMB_UNCHECKED_R_DP) * t;
        painter.circle_filled(
            center,
            radius,
            scheme.outline.lerp_to_gamma(scheme.on_primary, t),
        );
    }
    response
}

/// 通用设置页(GeneralSettingsScreen 消费面): 行序走 general_page_rows 单点。
/// 语言五段/撤回三段的选择回传由宿主按 key 路由, 本层只画行与开关。
pub fn show_general_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    language_label: &str,
    high_refresh: &mut bool,
    undo_depth_text: &mut String,
) -> Option<&'static str> {
    let mut clicked_key = None;
    for row in crate::screens::mine::settings::general::general_page_rows() {
        if row.is_section_title {
            styled_label(ui, row.key, TypeToken::TitleSmall, scheme.on_surface);
            continue;
        }
        match row.key {
            "settings_language" => {
                if show_settings_row(
                    ui,
                    scheme,
                    style,
                    row.key,
                    Some(language_label),
                    true,
                    false,
                    row.show_top_separator,
                    false,
                ) {
                    clicked_key = Some(row.key);
                }
            }
            "settings_high_refresh" => {
                ui.horizontal(|ui| {
                    ui.set_min_height(list_row_min_height(style, false));
                    styled_label(ui, row.key, TypeToken::BodyMedium, scheme.on_surface);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        material_switch(ui, scheme, high_refresh);
                    });
                });
            }
            "settings_undo_field" => {
                ui.add(egui::TextEdit::singleline(undo_depth_text));
            }
            _ => {
                if show_settings_row(
                    ui,
                    scheme,
                    style,
                    row.key,
                    None,
                    true,
                    false,
                    row.show_top_separator,
                    false,
                ) {
                    clicked_key = Some(row.key);
                }
            }
        }
    }
    clicked_key
}

/// 小组件设置页行序消费(widget_page_rows 单点): 回传被点行 key 或被拨开关。
pub fn show_widget_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    items_non_empty: bool,
    colorless: &mut bool,
    separator: &mut bool,
    vert_punct: &mut bool,
) -> Option<&'static str> {
    use crate::screens::mine::settings::widget::{
        widget_page_rows, widget_row_subtitle, WidgetRowKind,
    };
    let mut clicked_key = None;
    for row in widget_page_rows(items_non_empty) {
        match row.kind {
            WidgetRowKind::CardTitle | WidgetRowKind::SectionTitle => {
                styled_label(ui, row.key, TypeToken::TitleSmall, scheme.on_surface);
            }
            WidgetRowKind::Toggle(kind) => {
                let value: &mut bool = match kind {
                    crate::screens::mine::settings::widget::WidgetToggle::Colorless => {
                        &mut *colorless
                    }
                    crate::screens::mine::settings::widget::WidgetToggle::Separator => {
                        &mut *separator
                    }
                    crate::screens::mine::settings::widget::WidgetToggle::VertPunct => {
                        &mut *vert_punct
                    }
                };
                let subtitle =
                    widget_row_subtitle(row.key).map(crate::render::strings::resolve_string);
                settings_toggle_row(ui, scheme, style, row.key, subtitle.as_deref(), value);
            }
            WidgetRowKind::Navigation => {
                let subtitle =
                    widget_row_subtitle(row.key).map(crate::render::strings::resolve_string);
                if show_settings_row(
                    ui,
                    scheme,
                    style,
                    row.key,
                    subtitle.as_deref(),
                    true,
                    false,
                    false,
                    false,
                ) {
                    clicked_key = Some(row.key);
                }
            }
            WidgetRowKind::RefreshButton => {
                if tonal_action_button(ui, scheme, row.key) {
                    clicked_key = Some(row.key);
                }
            }
        }
    }
    clicked_key
}

/// 带可选副标题的开关行(SettingToggleRow, SettingsCards.kt:375-419): 左侧标题列(标题 bodyMedium、
/// 副标题 bodySmall 次要色, 间距 4), 右侧 Material3 Switch; 标题列宽为行宽扣去开关与间距,
/// 副标题可折行。行高取最小行高与内容高的较大者。
fn settings_toggle_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    subtitle: Option<&str>,
    value: &mut bool,
) {
    let has_sub = subtitle.is_some();
    ui.horizontal(|ui| {
        ui.set_min_height(list_row_min_height(style, has_sub));
        let text_w = (ui.available_width() - SWITCH_TRACK_W_DP - CONTROL_GAP_DP).max(0.0);
        ui.allocate_ui_with_layout(
            egui::vec2(text_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(text_w);
                ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                styled_label(ui, title, TypeToken::BodyMedium, scheme.on_surface);
                if let Some(sub) = subtitle {
                    styled_label(ui, sub, TypeToken::BodySmall, scheme.on_surface_variant);
                }
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            material_switch(ui, scheme, value);
        });
    });
}

/// Material3 FilledTonalButton 的桌面落点: 整宽、最小高 40、大圆角(16)、
/// secondaryContainer 底、onSecondaryContainer 居中标签; 被点返回 true。
fn tonal_action_button(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, key: &str) -> bool {
    const BUTTON_MIN_HEIGHT: f32 = 40.0;
    const BUTTON_RADIUS: u8 = 16;
    let size = egui::vec2(ui.available_width(), BUTTON_MIN_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(BUTTON_RADIUS),
        scheme.secondary_container,
    );
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = scheme.on_secondary_container;
    let text = crate::render::strings::resolve_string(key);
    let galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(text, format));
    let pos = rect.center() - galley.size() / 2.0;
    ui.painter()
        .galley(pos, galley, scheme.on_secondary_container);
    response.clicked()
}

/// 提醒页卡片之间的间距(SettingsLayout.cardGap = Spacing.sm = 12)。
const REMINDER_CARD_GAP_DP: f32 = 12.0;
/// ReminderCard 内边距与圆角(ReminderScreen.kt:1476-1481: SleepyTheme.shapes.large = 16, padding 16)。
const REMINDER_CARD_PADDING_DP: i8 = 16;
const REMINDER_CARD_RADIUS_DP: u8 = 16;
/// IconBox: 36dp 方盒(shapes.small = 8)内 20dp 图标(ReminderScreen.kt:1494-1506)。
const REMINDER_ICON_BOX_DP: f32 = 36.0;
const REMINDER_ICON_DP: f32 = 20.0;
const REMINDER_ICON_BOX_RADIUS_DP: u8 = 8;

/// 提醒总开关卡片(ReminderScreen.kt:592-627): ReminderCard 容器内一行, 前导 IconBox(通知图标),
/// 中间标题(titleSmall SemiBold)加副标题(bodySmall onSurfaceVariant, 间隔 descriptionGap 4),
/// 行尾 Switch; 行上下各 4dp。
fn reminder_master_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    title: &str,
    master: &mut bool,
) {
    let outer_w = ui.available_width();
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(REMINDER_CARD_RADIUS_DP))
        .inner_margin(egui::Margin::same(REMINDER_CARD_PADDING_DP))
        .show(ui, |ui| {
            ui.set_width(outer_w - 2.0 * f32::from(REMINDER_CARD_PADDING_DP));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let (box_rect, _) = ui.allocate_exact_size(
                    egui::vec2(REMINDER_ICON_BOX_DP, REMINDER_ICON_BOX_DP),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(
                    box_rect,
                    egui::CornerRadius::same(REMINDER_ICON_BOX_RADIUS_DP),
                    scheme.primary_container,
                );
                paint_icon(
                    ui.painter(),
                    &crate::render::icons::NOTIFICATIONS_OUTLINED,
                    egui::Rect::from_center_size(
                        box_rect.center(),
                        egui::vec2(REMINDER_ICON_DP, REMINDER_ICON_DP),
                    ),
                    scheme.on_primary_container,
                );
                ui.add_space(CONTROL_GAP_DP);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                    styled_bold_label(ui, title, TypeToken::TitleSmall, scheme.on_surface);
                    styled_label(
                        ui,
                        "reminder_master_sub",
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    material_switch(ui, scheme, master);
                });
            });
            ui.add_space(4.0);
        });
}

/// 提醒页行序消费(reminder_page_rows 单点): 卡片标题按 key 画, 开关状态回传宿主。
pub fn show_reminder_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    gates: &crate::screens::mine::settings::reminder::ReminderGatesSnapshot,
    attention: bool,
    master: &mut bool,
) -> Option<&'static str> {
    use crate::screens::mine::settings::reminder::{reminder_page_rows, ReminderPageRowKind};
    let mut clicked_key = None;
    for row in reminder_page_rows(gates, attention) {
        match row.kind {
            ReminderPageRowKind::MasterCard => {
                reminder_master_card(ui, scheme, row.key, master);
                ui.add_space(REMINDER_CARD_GAP_DP);
            }
            ReminderPageRowKind::AttentionBanner => {
                // 安卓点击滚动到页底(ReminderScreen.kt:633-641), 桌面页没有该滚动目标, 不上报点击。
                tonal_action_button(ui, scheme, row.key);
                ui.add_space(REMINDER_CARD_GAP_DP);
            }
            ReminderPageRowKind::TableReminderCard { master_enabled } => {
                if show_settings_row(
                    ui,
                    scheme,
                    style,
                    row.key,
                    None,
                    master_enabled,
                    false,
                    false,
                    false,
                ) {
                    clicked_key = Some(row.key);
                }
            }
            ReminderPageRowKind::Card | ReminderPageRowKind::Navigate => {
                if show_settings_row(ui, scheme, style, row.key, None, true, false, false, false) {
                    clicked_key = Some(row.key);
                }
            }
        }
    }
    clicked_key
}

/// 备份页行序消费(backup_page_rows 单点): 本地动作可用性走 local_actions_enabled。
pub fn show_backup_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    migration_busy: bool,
    webdav_busy: bool,
) -> Option<&'static str> {
    use crate::screens::mine::backup_form::{
        backup_page_rows, local_actions_enabled, BackupRowKind,
    };
    let enabled = local_actions_enabled(migration_busy, webdav_busy);
    let mut clicked_key = None;
    for row in backup_page_rows() {
        match row {
            BackupRowKind::Description => {
                styled_label(
                    ui,
                    "backup_description",
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                );
            }
            BackupRowKind::LocalCreate | BackupRowKind::LocalRestore => {
                let (key, subtitle_key) = match row {
                    BackupRowKind::LocalCreate => {
                        ("backup_local_create", "settings_migration_export_sub")
                    }
                    _ => ("backup_local_restore", "settings_migration_import_sub"),
                };
                let subtitle = crate::render::strings::resolve_string(subtitle_key);
                if show_settings_row(
                    ui,
                    scheme,
                    style,
                    key,
                    Some(subtitle.as_ref()),
                    enabled,
                    false,
                    false,
                    false,
                ) {
                    clicked_key = Some(key);
                }
            }
            // 修复轮 P2-4: WebDavCard 槽位不画占位行 — 基线
            // BackupScreen.kt:400-407 该槽即 WebDavBackupCard 真卡,
            // 由宿主 paint_webdav_card 紧随本地组之后消费(行序不变);
            // 占位行曾与真卡双份上屏且点击无路由。
            BackupRowKind::WebDavCard => {}
        }
    }
    clicked_key
}

/// P2-3(修复轮1): 关于页更新面注入态 — banner 版本(noticeVisible 真值由宿主
/// 过滤后注入, None = 不画)与自动检查开关当前值。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AboutUpdateUi {
    pub update_version: Option<String>,
    pub update_check_enabled: bool,
}

/// 关于页交互出口(宿主消费: dismiss 持久化 / clearCache / 外链平台面)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AboutPageAction {
    /// banner 叉号(AboutScreen.kt:312 → UpdateNotifier.dismiss(version))。
    DismissUpdate,
    /// 自动检查开关(:429-435 onCheckedChange; false → clearCache)。
    UpdateCheckChanged(bool),
    /// banner 主体点击(:307-311 浏览器开 releases tag 页; 平台面归 CI)。
    OpenUpdatePage,
    /// 其余卡点击(既有 clicked_key 语义)。
    Card(&'static str),
}

/// 更新 banner 前导 / 尾部图标尺寸与图文间距(AboutScreen.kt:815-833)。
const BANNER_LEADING_ICON_DP: f32 = 20.0;
const BANNER_TRAILING_ICON_DP: f32 = 18.0;
const BANNER_ICON_GAP_DP: f32 = 10.0;
/// 叉号 IconButton 触控目标 48dp, 内部 Close 图标 24dp(AboutScreen.kt:835-850)。
const BANNER_CLOSE_TARGET_DP: f32 = 48.0;
const BANNER_CLOSE_ICON_DP: f32 = 24.0;
/// 页面顶部无条件的 Spacer(24)(AboutScreen.kt:319)。
const ABOUT_TOP_SPACER_DP: f32 = 24.0;
/// InfoCard 内边距(AboutScreen.kt:638-664: 经典 padding 20; glasmio 横 20 纵 16)。
const INFO_CARD_PADDING_DP: i8 = 20;
const INFO_CARD_GLASMIO_VERTICAL_DP: i8 = 16;
/// 卡片之间的 Spacer(12)(AboutScreen.kt:419、:431)。
const INFO_CARD_GAP_DP: f32 = 12.0;
/// 版本卡 / 反馈卡的前导图标 24dp, 与文字之间 Spacer(12)(AboutScreen.kt:358-366、:458-466)。
const INFO_CARD_ICON_DP: f32 = 24.0;
const INFO_CARD_TRAILING_ICON_DP: f32 = 20.0;

/// 占一个 size x size 的方格并在其中画图标, 返回占位矩形。
fn paint_icon_slot(ui: &mut egui::Ui, icon: &Icon, size: f32, tint: Color32) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    paint_icon(ui.painter(), icon, rect, tint);
    rect
}

/// AboutScreen 的 InfoCard: surfaceContainer 底、大圆角、整宽, 内边距 20(glasmio 纵向 16)。
/// 返回卡片外框矩形, 供调用方在内容之后叠加整卡点击。
fn info_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Rect {
    let vertical = if style.is_glasmio() {
        INFO_CARD_GLASMIO_VERTICAL_DP
    } else {
        INFO_CARD_PADDING_DP
    };
    let outer_w = ui.available_width();
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(group_corner_dp(style))
        .inner_margin(egui::Margin {
            left: INFO_CARD_PADDING_DP,
            right: INFO_CARD_PADDING_DP,
            top: vertical,
            bottom: vertical,
        })
        .show(ui, |ui| {
            ui.set_width(outer_w - 2.0 * f32::from(INFO_CARD_PADDING_DP));
            add_contents(ui);
        })
        .response
        .rect
}

/// 版本卡(NewReleases, 单行 descriptionStyle 文案)与反馈卡(BugReport, 标题加说明, 行尾
/// OpenInNew)。整卡可点, 被点返回 true。
fn about_icon_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    key: &'static str,
    version_detail: &str,
) -> bool {
    let feedback = key == "about_feedback";
    let icon = if feedback {
        &crate::render::icons::BUG_REPORT_OUTLINED
    } else {
        &crate::render::icons::NEW_RELEASES_OUTLINED
    };
    let rect = info_card(ui, scheme, style, |ui| {
        let trailing_w = if feedback {
            CONTROL_GAP_DP + INFO_CARD_TRAILING_ICON_DP
        } else {
            0.0
        };
        let text_w =
            (ui.available_width() - INFO_CARD_ICON_DP - CONTROL_GAP_DP - trailing_w).max(0.0);
        let title_token = if style.is_glasmio() {
            TypeToken::LabelLarge
        } else {
            TypeToken::TitleSmall
        };
        let (first, second) = if feedback {
            (
                styled_wrapped_galley(ui, key, title_token, scheme.on_surface, text_w),
                Some(styled_wrapped_galley(
                    ui,
                    "about_feedback_detail",
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                    text_w,
                )),
            )
        } else {
            (
                styled_wrapped_galley(
                    ui,
                    version_detail,
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                    text_w,
                ),
                None,
            )
        };
        let text_h = first.size().y
            + second
                .as_ref()
                .map_or(0.0, |g| DESCRIPTION_GAP_DP + g.size().y);
        ui.set_min_height(text_h.max(INFO_CARD_ICON_DP));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            paint_icon_slot(ui, icon, INFO_CARD_ICON_DP, scheme.primary);
            ui.add_space(CONTROL_GAP_DP);
            ui.allocate_ui_with_layout(
                egui::vec2(text_w, text_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                    ui.add(egui::Label::new(first));
                    if let Some(detail) = second {
                        ui.add(egui::Label::new(detail));
                    }
                },
            );
            if feedback {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    paint_icon_slot(
                        ui,
                        &crate::render::icons::OPEN_IN_NEW_OUTLINED,
                        INFO_CARD_TRAILING_ICON_DP,
                        scheme.primary,
                    );
                });
            }
        });
    });
    let id = ui.make_persistent_id(("about_icon_card", key));
    ui.interact(rect, id, egui::Sense::click()).clicked()
}

/// 关于页卡片序消费(about_page_cards 单点) + 更新 banner/自动检查开关
/// (基线 AboutScreen.kt:303-317 UpdateBanner(:785-847) + :420-445 Switch)。
pub fn show_about_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    version_detail: &str,
    update: &mut AboutUpdateUi,
) -> Option<AboutPageAction> {
    let mut action = None;
    // UpdateBanner(:785-847): primary@0.12 圆角容器(经典 shapes.large=16dp,
    // glass FlClashGlassShape 26dp), padding 16/4/8/8; 文案 about_update_available
    // 填 "v$version"(:814), bodyMedium SemiBold primary; 叉号 dismiss。
    if let Some(version) = update.update_version.clone() {
        ui.add_space(12.0);
        let corner = if style.liquid_glass { 26.0 } else { 16.0 };
        let mut close_slot: Option<egui::Rect> = None;
        let banner = egui::Frame::new()
            .fill(crate::render::theme::with_alpha(scheme.primary, 0.12))
            .corner_radius(corner)
            .inner_margin(egui::Margin {
                left: 16,
                right: 4,
                top: 8,
                bottom: 8,
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // 前导 NewReleases 20dp, 之后 Spacer(10)(AboutScreen.kt:815-826)。
                    ui.spacing_mut().item_spacing.x = 0.0;
                    paint_icon_slot(
                        ui,
                        &crate::render::icons::NEW_RELEASES_OUTLINED,
                        BANNER_LEADING_ICON_DP,
                        scheme.primary,
                    );
                    ui.add_space(BANNER_ICON_GAP_DP);
                    let text = crate::render::strings::resolve_string("about_update_available")
                        .replacen("%1$s", &format!("v{version}"), 1);
                    let mut format = crate::theme::type_scale::text_format(TypeToken::BodyMedium);
                    format.font_id.family = crate::theme::fonts::bold_family();
                    format.color = scheme.primary;
                    ui.set_min_height(BANNER_CLOSE_TARGET_DP);
                    ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
                        text, format,
                    )));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // 叉号是 Close 图标按钮, 触控目标 48dp(AboutScreen.kt:835-850)。
                        let (close_rect, close) = ui.allocate_exact_size(
                            egui::vec2(BANNER_CLOSE_TARGET_DP, BANNER_CLOSE_TARGET_DP),
                            egui::Sense::click(),
                        );
                        close_slot = Some(close_rect);
                        let icon_rect = egui::Rect::from_center_size(
                            close_rect.center(),
                            egui::vec2(BANNER_CLOSE_ICON_DP, BANNER_CLOSE_ICON_DP),
                        );
                        paint_icon(
                            ui.painter(),
                            &crate::render::icons::CLOSE_OUTLINED,
                            icon_rect,
                            scheme.primary,
                        );
                        close.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                crate::render::strings::resolve_string("about_update_dismiss"),
                            )
                        });
                        if close.clicked() {
                            action = Some(AboutPageAction::DismissUpdate);
                        }
                        // 尾部 OpenInNew 18dp, 位于文字之后、叉号之前(AboutScreen.kt:828-833)。
                        paint_icon_slot(
                            ui,
                            &crate::render::icons::OPEN_IN_NEW_OUTLINED,
                            BANNER_TRAILING_ICON_DP,
                            scheme.primary,
                        );
                    });
                });
            });
        // 整条主体(除叉号区)可点, 跳 Releases 页(AboutScreen.kt:808-812)。
        let mut body = banner.response.rect;
        if let Some(close_rect) = close_slot {
            body.max.x = close_rect.min.x;
        }
        let body_id = ui.make_persistent_id("about_update_banner_body");
        if ui.interact(body, body_id, egui::Sense::click()).clicked() {
            action = Some(AboutPageAction::OpenUpdatePage);
        }
        ui.add_space(8.0);
    }
    // 页面顶部无条件 Spacer(24)(AboutScreen.kt:319), 横幅有无都在。
    ui.add_space(ABOUT_TOP_SPACER_DP);
    // 版本卡之前的 Spacer(8)(AboutScreen.kt:321)。
    ui.add_space(8.0);
    for card in crate::screens::mine::about::about_page_cards() {
        // 自动检查卡(:420-445): 标题+detail+Switch; 关闭 → 宿主 clearCache。
        if card.key == "about_update_check" {
            info_card(ui, scheme, style, |ui| {
                ui.horizontal(|ui| {
                    // 基线 Row: Column(weight 1f) + Switch, 不设 spacedBy(AboutScreen.kt:413-443), Switch
                    // 是行里最后一项, 右缘就是行右缘。桌面分两段, 写法同 show_settings_list_row: 文字列按
                    // 行宽减去给开关让出的 40dp 定宽折行(vertical 的 max_rect 恒占满可用宽, 只
                    // set_max_width 不会让出右端, checkbox 会分到 0 宽不上屏); 开关放进其后的
                    // right_to_left 子区, 子区占满行内剩余宽, 开关右缘贴行右缘。
                    let row_w = ui.available_width();
                    let switch_reserve = 40.0;
                    let text_w = (row_w - switch_reserve).max(0.0);
                    // 标题 style 是 SettingsLayout.headingStyle(AboutScreen.kt:420): glasmio labelLarge
                    // Medium, 否则 titleSmall SemiBold(SettingsLayout.kt:79-86)。桌面字族没有 SemiBold,
                    // 两支都落 Medium 字族(同 sheets.rs 置顶区标题的近似)。颜色是 :421 显式给的 onSurface。
                    let title_token = if style.is_glasmio() {
                        TypeToken::LabelLarge
                    } else {
                        TypeToken::TitleSmall
                    };
                    let title =
                        styled_wrapped_galley(ui, card.key, title_token, scheme.on_surface, text_w);
                    // 说明 bodySmall、onSurfaceVariant(:423-427), 按列宽折行。
                    let detail = styled_wrapped_galley(
                        ui,
                        "about_update_check_detail",
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                        text_w,
                    );
                    // Row(verticalAlignment = CenterVertically)(:413-416)不设 heightIn, 行高是文字列
                    // (Column spacedBy(descriptionGap), :417)与 Switch 里较高的那个, 两者都在行内纵向
                    // 居中。egui 横排按放入那一刻的行高居中, 所以先量出两段文字定下行高再放入, 做法同
                    // show_settings_list_row。开关高固定为 Material3 Switch 轨道高 32dp。
                    let text_h = title.size().y + DESCRIPTION_GAP_DP + detail.size().y;
                    let switch_h = SWITCH_TRACK_H_DP;
                    let row_h = text_h.max(switch_h);
                    ui.set_min_height(row_h);
                    ui.allocate_ui_with_layout(
                        egui::vec2(text_w, text_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                            ui.add(egui::Label::new(title));
                            ui.add(egui::Label::new(detail));
                        },
                    );
                    // 开关列不能定宽: 横排里子区占的是它实际的 min_rect, 光标紧跟其右缘再加 item_spacing
                    // 前进, 不按申请的宽(egui-0.38.0 src/ui.rs:1593、:2473-2475, src/layout.rs:753)。
                    // 文字短于列宽时, 接在文字列后的定宽开关列会跟着左移; 文字接近列宽时又越出行右缘。
                    // right_to_left 子区从光标排到行右缘, 纵向范围是前面 set_min_height 撑开的整行高(同
                    // show_settings_list_row 的行尾子区), 开关仍在行内纵向居中。
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if material_switch(ui, scheme, &mut update.update_check_enabled).changed() {
                            action = Some(AboutPageAction::UpdateCheckChanged(
                                update.update_check_enabled,
                            ));
                        }
                    });
                });
            });
            ui.add_space(INFO_CARD_GAP_DP);
            continue;
        }
        // 版本卡(AboutScreen.kt:344-369)与反馈卡(:458-470)是 InfoCard: 24dp 前导图标、
        // Spacer(12)、文字列, 没有右箭头; 版本卡只画填充后的模板单行, 无独立标题键。
        if card.key == "about_version_detail" || card.key == "about_feedback" {
            let clicked = about_icon_card(ui, scheme, style, card.key, version_detail);
            ui.add_space(INFO_CARD_GAP_DP);
            if clicked {
                action = Some(AboutPageAction::Card(card.key));
            }
            continue;
        }
        let title = crate::render::strings::resolve_string(card.key);
        if show_settings_row(ui, scheme, style, &title, None, true, false, false, false) {
            action = Some(AboutPageAction::Card(card.key));
        }
    }
    action
}

/// 外观页分区序消费(appearance_sections 单点): 分区标题 + 选项行由宿主注入内容。
/// section_first 决定 section_top_pad(0 / sectionGap-cardGap)。
pub fn show_appearance_sections(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    mut content: impl FnMut(&mut egui::Ui, &str),
) {
    for section in crate::screens::mine::settings::appearance::appearance_sections() {
        ui.add_space(section_top_pad(section.first));
        // 标题与内容之间没有间距(SettingsSection, SettingsLayout.kt:532-543); glasmio 的 9dp
        // 底距已在标题里。非 glasmio 仍用宿主间距, 实机未证实, 不改。
        if style.is_glasmio() {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                settings_section_title(ui, scheme, style, section.key);
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(group_corner_dp(style))
                    .show(ui, |ui| content(ui, section.key));
            });
            continue;
        }
        let title_token = TypeToken::TitleSmall;
        styled_label(ui, section.key, title_token, scheme.on_surface);
        egui::Frame::new()
            .fill(scheme.surface_container)
            .corner_radius(group_corner_dp(style))
            .show(ui, |ui| content(ui, section.key));
    }
}
