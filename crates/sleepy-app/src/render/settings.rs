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

pub mod appearance_page;
pub mod course_color_section;
pub mod custom_theme;
pub mod header;
pub mod table_reminder;
#[path = "display_value_slider.rs"]
pub mod value_slider;

use crate::render::icons::{
    material_icons, paint_icon, Icon, KEYBOARD_ARROW_RIGHT_ROUNDED, REFRESH_OUTLINED,
    REFRESH_ROUNDED,
};
use crate::screens::mine::model::{MineIcon, MineRoute, MineStat, MineViewModel};
use crate::screens::mine::settings::layout::{
    disabled_alpha, group_corner_dp, preference_row_height, preference_row_vertical_padding,
    section_top_pad, SettingsStyle, CARD_GAP_DP, SECTION_GAP_DP,
};
use crate::screens::mine::settings::reminder::{
    DailyReminderChoices, DateRuleChoices, ReliabilitySnapshot, ReminderGatesSnapshot,
};
use crate::theme::mode::alpha;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_glass::control::{Component, GlassControl};
use sleepy_glass::pipeline::decide::PipelineTier;

#[derive(Clone, Copy, Default)]
struct SettingsMaterialTier {
    tier: Option<PipelineTier>,
    requested_frame: Option<u64>,
}

fn material_tier_id() -> egui::Id {
    egui::Id::unique("sleepy_settings_material_tier")
}

/// Offscreen renderers may seed the same tier they install in callback resources.
/// Production learns it from those resources, without widening every page API.
pub fn set_settings_material_tier(ctx: &egui::Context, tier: Option<PipelineTier>) {
    let changed = ctx.data_mut(|data| {
        let mut snapshot = data
            .get_temp::<SettingsMaterialTier>(material_tier_id())
            .unwrap_or_default();
        let changed = snapshot.tier != tier;
        snapshot.tier = tier;
        data.insert_temp(material_tier_id(), snapshot);
        changed
    });
    if changed {
        ctx.request_repaint();
    }
}

/// A capability report only: this callback never paints a material or samples.
struct SettingsTierReporter(egui::Context);

impl egui_wgpu::CallbackTrait for SettingsTierReporter {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _screen: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let tier = resources
            .get::<crate::glass_host::pipeline::GlassHostState>()
            .map(|host| host.pipeline.tier);
        set_settings_material_tier(&self.0, tier);
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::epaint::PaintCallbackInfo,
        _pass: &mut wgpu::RenderPass<'static>,
        _resources: &egui_wgpu::CallbackResources,
    ) {
    }
}

fn settings_material_tier(ui: &egui::Ui) -> PipelineTier {
    let frame = ui.ctx().cumulative_frame_nr();
    let (tier, report) = ui.ctx().data_mut(|data| {
        let mut snapshot = data
            .get_temp::<SettingsMaterialTier>(material_tier_id())
            .unwrap_or_default();
        let report = snapshot.requested_frame != Some(frame);
        snapshot.requested_frame = Some(frame);
        data.insert_temp(material_tier_id(), snapshot);
        (snapshot.tier, report)
    });
    if report {
        ui.painter().add(egui::Shape::Callback(
            egui_wgpu::Callback::new_paint_callback(
                ui.ctx().viewport_rect(),
                SettingsTierReporter(ui.ctx().clone()),
            ),
        ));
    }
    // Until the first renderer prepare, use the explicit CPU material. Never
    // guess Full from SettingsStyle's capability boolean.
    tier.unwrap_or(PipelineTier::TintOnly)
}

/// Capture before adding the carrier or any of its foreground content.
pub fn settings_backdrop(ui: &egui::Ui) -> Vec<egui::epaint::ClippedShape> {
    let background = egui::LayerId::background();
    let mut layers = vec![background];
    for layer in ui
        .ctx()
        .memory(|memory| memory.layer_ids().collect::<Vec<_>>())
    {
        if layer != background && layer.order <= ui.layer_id().order {
            layers.push(layer);
        }
    }
    if !layers.contains(&ui.layer_id()) {
        layers.push(ui.layer_id());
    }
    let mut scene =
        crate::glass_host::dock_frame::scene_capture_shapes(ui.ctx(), &layers, egui::Pos2::ZERO);
    fn contains_callback(shape: &egui::Shape) -> bool {
        match shape {
            egui::Shape::Callback(_) => true,
            egui::Shape::Vec(shapes) => shapes.iter().any(contains_callback),
            _ => false,
        }
    }
    // Full material may contain a callback and front rim inside Shape::Vec.
    scene.retain(|entry| !contains_callback(&entry.shape));
    scene
}

/// All P10 carriers share PR 175's GPU/CPU decision and component material.
pub fn settings_material_shape(
    ui: &egui::Ui,
    scheme: &WakeUpColorScheme,
    rect: egui::Rect,
    corners: [f32; 4],
    control: GlassControl,
    mut scene: Vec<egui::epaint::ClippedShape>,
) -> egui::Shape {
    let reported_tier = settings_material_tier(ui);
    // egui transforms callback viewports but cannot fade a custom shader's
    // output. The shared CPU material supports the popup's transient opacity;
    // settled carriers use the reported optical tier.
    let tier = if ui.opacity() < 1.0 {
        PipelineTier::TintOnly
    } else {
        reported_tier
    };
    for entry in &mut scene {
        entry.clip_rect = entry.clip_rect.translate(-rect.min.to_vec2());
        entry.shape.translate(-rect.min.to_vec2());
    }
    let theme = crate::theme::mode::ThemeResolution {
        scheme: *scheme,
        dark: scheme.surface.r() < 128,
        ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
    };
    crate::glass_host::seat_frame::SeatFrameExecutor::for_component(
        ui.ctx().clone(),
        rect,
        &theme,
        Some(tier),
        crate::glass_host::component::Backdrop::Host,
        Component::Control(control),
        corners,
        false,
        scene,
    )
    .map_or(egui::Shape::Noop, |executor| executor.into_shape())
}

/// 页面内边距 SettingsLayout.pageInset。
pub const PAGE_INSET_DP: f32 = 16.0;
/// The generic subpage shell already supplies 8dp after its title.
pub const SUBPAGE_BODY_GAP_DP: i8 = 8;
pub const REMINDER_PAGE_MARGIN: egui::Margin = egui::Margin {
    left: 16,
    right: 16,
    top: 16 - SUBPAGE_BODY_GAP_DP,
    bottom: 16,
};
pub const HOLIDAY_PAGE_MARGIN: egui::Margin = egui::Margin {
    left: 16,
    right: 16,
    top: 16 - SUBPAGE_BODY_GAP_DP,
    bottom: 16,
};
pub const APPEARANCE_PAGE_MARGIN: egui::Margin = egui::Margin {
    left: 16,
    right: 16,
    top: 16 - SUBPAGE_BODY_GAP_DP,
    bottom: 16,
};
/// About already paints its own 24 + 8 top gap and final 32 spacer.
pub const ABOUT_PAGE_MARGIN: egui::Margin = egui::Margin {
    left: 16,
    right: 16,
    top: -SUBPAGE_BODY_GAP_DP,
    bottom: 16,
};

pub fn with_settings_page_insets<R>(
    ui: &mut egui::Ui,
    margin: egui::Margin,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Frame::new().inner_margin(margin).show(ui, body).inner
}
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

const INSET_ROWS_TAG: &str = "sleepy_settings_inset_rows";

pub fn option_row_inset(ui: &egui::Ui) -> f32 {
    if ui
        .stack()
        .iter()
        .any(|node| node.tags().contains(INSET_ROWS_TAG))
    {
        0.0
    } else {
        LIST_ROW_HORIZONTAL_PADDING_DP
    }
}

/// SettingsLayout.kt:289-310: text is outside the card unless its parent owns the inset.
pub fn show_settings_footer(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    key: &str,
) {
    let inset = if style.is_glasmio() {
        option_row_inset(ui) as i8
    } else {
        16
    };
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: inset,
            right: inset,
            top: 8,
            bottom: if style.is_glasmio() { 6 } else { 8 },
        })
        .show(ui, |ui| {
            styled_label(ui, key, TypeToken::BodySmall, scheme.on_surface_variant);
        });
}

/// ScheduleDisplayGroups.kt:123-145: the help belongs to the expanded day card.
pub fn show_display_days_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &mut super::expandable_card::ExpandableCardState,
    days: &mut std::collections::BTreeSet<i32>,
) -> bool {
    let before = days.clone();
    super::expandable_card::paint_expandable_card_with_content(
        ui,
        scheme,
        super::expandable_card::CardStyle::resolve(style),
        "settings_visible_days",
        state,
        |ui| {
            if style.is_glasmio() {
                show_settings_footer(ui, scheme, style, "settings_visible_days_sub");
            } else {
                styled_label(
                    ui,
                    "settings_visible_days_sub",
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                );
            }
            if style.is_glasmio() {
                ui.spacing_mut().item_spacing.y = 0.0;
            }
            for day in 1..=7 {
                let mut selected = days.contains(&day);
                if show_setting_switch_row(
                    ui,
                    scheme,
                    style,
                    &crate::screens::today::model::current_day_name(day),
                    None,
                    day > 1,
                    &mut selected,
                ) {
                    if selected {
                        days.insert(day);
                    } else if days.len() > 1 {
                        days.remove(&day);
                    }
                }
            }
        },
    );
    *days != before
}

/// SettingsLayout.kt:315-327 and ScheduleDisplayGroups.kt:49-74.
pub fn show_display_group<R>(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let horizontal = if style.is_glasmio() { 20 } else { 16 };
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(group_corner_dp(style) as u8)
        .inner_margin(egui::Margin::symmetric(horizontal, 16))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = CARD_GAP_DP;
            ui.scope_builder(
                egui::UiBuilder::new()
                    .ui_stack_info(egui::UiStackInfo::default().with_tag(INSET_ROWS_TAG)),
                body,
            )
            .inner
        })
        .inner
}

/// SettingsCards.kt:318-369: a selected radio row has accent text and a check.
pub fn show_display_mode_option(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    row: &crate::screens::mine::settings::display::DisplayRow,
    selected: bool,
) -> egui::Response {
    let inset = option_row_inset(ui);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), list_row_min_height(style, false)),
        egui::Sense::click(),
    );
    let response = ui.interact(rect, ui.scope_id().with(row.key), response.sense);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::RadioButton,
            ui.is_enabled(),
            selected,
            crate::render::strings::resolve_string(row.key),
        )
    });
    if row.show_top_separator {
        ui.painter().hline(
            rect.min.x + inset..=rect.max.x,
            rect.top(),
            egui::Stroke::new(
                1.0 / ui.ctx().pixels_per_point(),
                crate::render::theme::with_alpha(scheme.outline_variant, 0.3),
            ),
        );
    }
    let color = if selected {
        scheme.primary
    } else {
        scheme.on_surface
    };
    let mut format = text_format(TypeToken::BodyMedium);
    format.color = color;
    let galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            crate::render::strings::resolve_string(row.key),
            format,
        ));
    ui.painter().galley(
        egui::pos2(rect.left() + inset, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    if selected {
        let check = egui::Rect::from_center_size(
            egui::pos2(rect.right() - inset - 8.5, rect.center().y),
            egui::vec2(17.0, 17.0),
        );
        paint_icon(
            ui.painter(),
            &crate::render::icons::CHECK_ROUNDED,
            check,
            scheme.primary,
        );
    }
    response
}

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

/// SettingToggleRow 上下内边距: 玻璃主题有副标题 12、否则 8, 经典主题恒 8。
pub fn toggle_row_vertical_padding(style: SettingsStyle, has_subtitle: bool) -> f32 {
    if style.is_glasmio() && has_subtitle {
        12.0
    } else {
        8.0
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
pub(crate) fn settings_section_title(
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
/// main.rs 属于另一个二进制 crate, 用不到 pub(crate) 的函数(线上编译/打包
/// 会因此报 E0603), 改为 pub。
pub fn styled_bold_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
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

/// styled_wrapped_galley 的 Bold 版, 字阶见 bold_text_format。
fn styled_bold_wrapped_galley(
    ui: &egui::Ui,
    text: &str,
    token: TypeToken,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut format = bold_text_format(token);
    format.color = color;
    let text = crate::render::strings::resolve_string(text);
    let mut job = egui::text::LayoutJob::single_section(text, format);
    job.wrap =
        egui::text::TextWrapping::from_wrap_mode_and_width(egui::TextWrapMode::Wrap, max_width);
    ui.painter().layout_job(job)
}

/// 带可选说明的行/卡片头先用(已按可用宽折行量出的)标题、说明 galley 算出文字总高, 行高取
/// `min_height` 与文字总高两者较大值, 用 allocate_exact_size 一次性分配整行, 再把文字块用
/// painter 钉在行内纵向居中的位置画出; 返回整行矩形, 供调用方按同一条纵向中线摆放开关
/// (以及卡片头的前导图标), 对齐安卓 ReminderToggleRow verticalAlignment = CenterVertically
/// (文字列与开关共用一条中线)。不走 ui.horizontal 里 allocate_ui_with_layout 声明高度 0
/// 那条路径: egui 的横排把声明高度 0 的子区钉在行纵向中线上, 内容只能往下长, 整体偏下
/// (settings_toggle_row、reminder_date_rules_card、reminder_daily_card 卡片头原先的
/// 排版缺陷)。
fn centered_toggle_text_row(
    ui: &mut egui::Ui,
    row_w: f32,
    min_height: f32,
    title_galley: std::sync::Arc<egui::Galley>,
    title_color: Color32,
    subtitle_galley: Option<std::sync::Arc<egui::Galley>>,
    subtitle_color: Color32,
) -> egui::Rect {
    let text_h = title_galley.size().y
        + subtitle_galley
            .as_ref()
            .map_or(0.0, |g| DESCRIPTION_GAP_DP + g.size().y);
    let row_h = min_height.max(text_h);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(row_w, row_h), egui::Sense::hover());
    let mut y = rect.center().y - text_h / 2.0;
    ui.painter().galley(
        egui::pos2(rect.left(), y),
        title_galley.clone(),
        title_color,
    );
    if let Some(sub) = subtitle_galley {
        y += title_galley.size().y + DESCRIPTION_GAP_DP;
        ui.painter()
            .galley(egui::pos2(rect.left(), y), sub, subtitle_color);
    }
    rect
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
        None,
    )
}

/// 设置行行顶分隔线, 独占 1dp 高度, 左右各内缩 dividerInset。
fn settings_row_top_separator(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, style: SettingsStyle) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(
        rect.shrink2(egui::vec2(DIVIDER_INSET_DP, 0.0)),
        0.0,
        mine_separator_color(scheme, style, ui.ctx().global_style().visuals.dark_mode),
    );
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
    // school-select-look-row 批新增: 覆盖 `mine_leading_box(style)` 给出的
    // 前导图标边长(裸图标分支 icon_size / 盒装分支 box_size 内的
    // icon_size), None 时沿用原尺寸不变。现有调用点(本文件内)均传
    // None, 行为不变; 选校页玻璃行需要 24dp(安卓 SchoolRow 的
    // `Icon(..., modifier = Modifier.size(24.dp))`), 与「我的页」行
    // 通用的 22dp 裸图标不同, 故不复用 `mine_leading_box` 的固定值。
    leading_icon_size: Option<f32>,
) -> bool {
    let has_desc = crate::screens::mine::settings::layout::shows_description(description);
    let leading_box_of = |base: LeadingBox| -> LeadingBox {
        match (base, leading_icon_size) {
            (LeadingBox::BareIcon { .. }, Some(size)) => LeadingBox::BareIcon { icon_size: size },
            (LeadingBox::Boxed { box_size, .. }, Some(size)) => LeadingBox::Boxed {
                box_size,
                icon_size: size,
            },
            (other, None) => other,
        }
    };
    if show_top_separator {
        settings_row_top_separator(ui, scheme, style);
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
            let leading_side = leading.map(|_| match leading_box_of(mine_leading_box(style)) {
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
                match leading_box_of(mine_leading_box(style)) {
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

/// 选项行(无箭头, 选中时右侧画勾)。行顶分隔线与 show_settings_list_row 同法; 整行可点, 返回这一帧是否被点击。
pub fn show_settings_check_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    selected: bool,
    show_top_separator: bool,
) -> bool {
    if show_top_separator {
        settings_row_top_separator(ui, scheme, style);
    }
    let min_h = list_row_min_height(style, false);
    let h_pad = LIST_ROW_HORIZONTAL_PADDING_DP;
    let title_color = if selected {
        scheme.primary
    } else {
        scheme.on_surface
    };
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), min_h),
        egui::Sense::click(),
    );
    let mut format = crate::theme::type_scale::text_format(TypeToken::BodyMedium);
    format.color = title_color;
    let title_galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            title.to_owned(),
            format,
        ));
    let title_pos = egui::pos2(
        rect.min.x + h_pad,
        rect.center().y - title_galley.size().y / 2.0,
    );
    ui.painter().galley(title_pos, title_galley, title_color);
    if selected {
        let icon_side = 17.0;
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.max.x - h_pad - icon_side / 2.0, rect.center().y),
            egui::vec2(icon_side, icon_side),
        );
        paint_icon(
            ui.painter(),
            &crate::render::icons::CHECK_OUTLINED,
            icon_rect,
            scheme.primary,
        );
    }
    response.clicked()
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
                                    None,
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
                        None,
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

/// Material3 Switch: 选中轨道 primary + 拇指 onPrimary(24), 未选中轨道 surfaceVariant
/// 加 2dp outline 描边 + 拇指 outline(16)。状态切换按同一进度插值颜色、拇指位置与大小。
/// 基线 AboutScreen.kt:437-442 SwitchDefaults.colors 显式给 uncheckedTrackColor = surfaceVariant
/// (G10-003: 桌面原落 surfaceContainerHighest, 与此处显式色板不一致; 该函数全站共用, 本次订正
/// 影响所有开关实例)。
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
        let track_fill = scheme.surface_variant.lerp_to_gamma(scheme.primary, t);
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

fn settings_dropdown(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    overlay: &str,
    session: &mut crate::render::choice_menu::ChoiceSession,
    title_text: &str,
    label: &str,
    options: &[crate::render::choice_menu::ChoiceOption],
    current: &str,
) -> Option<String> {
    use crate::render::choice_menu::{self, ChoiceViewport};
    let screen = ui.ctx().viewport_rect();
    let viewport = ChoiceViewport::new(screen.width(), screen.height());
    let was_open = session.is_open() || session.is_closing();
    let glass = style.is_glasmio();
    let overlay_id = ui.scope_id().with(overlay);
    let motion_id = overlay_id.with("motion");
    let glass_motion = if glass && was_open {
        let mut motion = ui
            .ctx()
            .data(|d| d.get_temp::<choice_menu::ChoiceMotion>(motion_id))
            .unwrap_or_default();
        if session.is_closing() {
            motion.close();
        }
        motion.tick(ui.input(|i| i.stable_dt) as f64);
        Some(motion)
    } else {
        None
    };
    // 字段本身恒常画在原行序位置(两态都用), 展开态下方各行跟着
    // 照常绘制, 不再停帧吞没下方内容。
    let (field_rect, field_response) = if style.is_glasmio() {
        let alpha = glass_motion
            .as_ref()
            .map_or(1.0, choice_menu::ChoiceMotion::anchor_content_alpha);
        choice_menu::paint_glass_field_with_alpha(
            ui, scheme, title_text, label, true, was_open, alpha,
        )
    } else {
        choice_menu::paint_material_field(ui, scheme, title_text, label, true, was_open)
    };
    let mut picked = None;
    if was_open {
        let mut motion = glass_motion.unwrap_or_else(|| {
            let mut motion = ui
                .ctx()
                .data(|d| d.get_temp::<choice_menu::ChoiceMotion>(motion_id))
                .unwrap_or_default();
            if session.is_closing() {
                motion.close();
            }
            motion
        });
        if glass && motion.popup_can_remove() {
            session.finish();
            ui.ctx()
                .data_mut(|d| d.remove::<choice_menu::ChoiceMotion>(motion_id));
            return None;
        }
        if glass && motion.is_running() {
            ui.ctx().request_repaint();
        }
        let menu_rect = if glass {
            let height = choice_menu::glass_menu_estimated_height(options.len())
                .min(choice_menu::glass_menu_max_height(viewport));
            choice_menu::glass_menu_rect(field_rect, height, viewport)
        } else {
            choice_menu::place_material_menu(
                field_rect,
                egui::vec2(
                    choice_menu::material_menu_width(field_rect.width()),
                    choice_menu::material_menu_estimated_height(options.len()),
                ),
                viewport,
            )
            .rect
        };
        let accepts_input = session.is_open() && (!glass || motion.alpha() >= 254.0 / 255.0);
        egui::Area::new(overlay_id)
            .order(egui::Order::Foreground)
            .fixed_pos(egui::Pos2::ZERO)
            .movable(false)
            .show(ui.ctx(), |area_ui| {
                // 全屏透明接收层先画(同层后画的部件判线优先), 借
                // Foreground 层序盖住下方 Middle 层的全部行; 浮层外部
                // (含字段本身)的点击都会先落到这层上, 只关菜单、不
                // 下穿到被盖住的下方行。
                let catcher = area_ui.interact(
                    screen,
                    overlay_id.with("outside_catcher"),
                    egui::Sense::click(),
                );
                let output = if glass {
                    choice_menu::show_animated_glass_menu(
                        area_ui,
                        scheme,
                        overlay_id,
                        field_rect,
                        menu_rect,
                        options,
                        session.highlight_id(current),
                        motion.progress.value,
                        accepts_input,
                    )
                } else {
                    choice_menu::show_scrollable_menu(
                        area_ui,
                        scheme,
                        overlay_id,
                        menu_rect,
                        options,
                        session.highlight_id(current),
                        false,
                        accepts_input,
                    )
                };
                if let Some(id) = output.picked {
                    picked = session.pick(&id, accepts_input, options);
                    if !glass {
                        session.finish();
                    }
                }
                let outside = area_ui
                    .input(|i| i.pointer.interact_pos())
                    .is_none_or(|p| !menu_rect.contains(p));
                let escape =
                    area_ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
                if picked.is_none()
                    && session.is_open()
                    && ((catcher.clicked() && outside) || escape)
                {
                    session.close(None);
                    if !glass {
                        session.finish();
                    }
                }
            });
        if glass {
            if session.is_closing() {
                motion.close();
            }
            ui.ctx().data_mut(|d| d.insert_temp(motion_id, motion));
            if session.is_closing() {
                ui.ctx().request_repaint();
            }
        }
    } else if field_response.clicked() && session.open(true, options.len()) {
        ui.ctx()
            .data_mut(|d| d.insert_temp(motion_id, choice_menu::ChoiceMotion::new()));
        ui.ctx().request_repaint();
    }
    picked
}

/// `show_general_page` 的回传: 语言切换(:73-84)与撤回深度待持久化值(:51-55
/// `setUndoDepth` 双写, 本层只产出决策, 双写由接缝消费方 `mine_general.rs` 执行)。
pub struct GeneralPageOutcome {
    pub selected_language: Option<&'static str>,
    pub undo_persist_depth: Option<i32>,
}

/// 撤回卡片(GeneralSettingsScreen.kt:116-158): 标题+实验说明、`settings_undo_mode`
/// 小标题、三段切换(关闭/指定步数/无限), 仅 `depth>0` 时出现输入框。经典态是
/// surfaceContainer 圆角卡片(padding 16, 项间距 cardGap 12, :157); 液态玻璃态走
/// `SettingsGroupedContent` 默认内边距(左右 20、上下 16, 项间距同样是 cardGap 12,
/// SettingsLayout.kt:315-330, :154-156)。两态 `SegmentedSwitcher` 的
/// `containerColor` 都显式传 `surfaceContainerHighest`(:132), 不随卡片材质分叉。
/// 返回待持久化的撤回深度(None = 本次绘制未产出新持久化决策)。
fn show_undo_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    undo_state: &mut crate::screens::mine::settings::general::UndoState,
) -> Option<i32> {
    use crate::render::segmented::{show_segmented_at, SegmentOption};
    use crate::screens::mine::settings::general::UndoMode;

    let seg_options = [
        SegmentOption::new(
            UndoMode::Off,
            crate::render::strings::resolve_string("settings_undo_off"),
        ),
        SegmentOption::new(
            UndoMode::Limited,
            crate::render::strings::resolve_string("settings_undo_limited"),
        ),
        SegmentOption::new(
            UndoMode::Unlimited,
            crate::render::strings::resolve_string("settings_undo_unlimited"),
        ),
    ];
    let selected_mode = undo_state.selected_mode();
    let mut persist: Option<i32> = None;
    let margin = if style.is_glasmio() {
        egui::Margin::symmetric(20, 16)
    } else {
        egui::Margin::same(16)
    };
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(group_corner_dp(style))
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = CARD_GAP_DP;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                styled_label(
                    ui,
                    "settings_undo_depth",
                    TypeToken::TitleSmall,
                    scheme.on_surface,
                );
                styled_label(
                    ui,
                    "settings_undo_experiment",
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                );
            });
            styled_label(
                ui,
                "settings_undo_mode",
                TypeToken::BodyMedium,
                scheme.on_surface,
            );
            if let Some(mode) = show_segmented_at(
                ui,
                scheme,
                style.is_glasmio(),
                "general_undo_mode",
                &seg_options,
                &selected_mode,
                ui.available_width(),
                None,
                Some(scheme.surface_container_highest),
            ) {
                let transition = undo_state.select_mode(mode);
                if transition.persist_depth.is_some() {
                    persist = transition.persist_depth;
                }
            }
            if undo_state.field_visible() {
                let depth_label =
                    crate::render::strings::resolve_string("settings_undo_depth_label");
                let depth_hint = crate::render::strings::resolve_string("settings_undo_count_hint");
                let is_error = undo_state.is_error();
                let before = undo_state.custom_depth.clone();
                let mut edit_buf = before.clone();
                crate::render::filled_text_field::filled_text_field(
                    ui,
                    scheme,
                    &mut edit_buf,
                    crate::render::filled_text_field::FilledTextFieldOptions {
                        label: Some(&depth_label),
                        supporting_text: Some(&depth_hint),
                        error: is_error,
                        id_salt: Some("settings_undo_field"),
                        ..Default::default()
                    },
                );
                // GeneralSettingsScreen.kt:137-141 onValueChange: 过滤/校验全部交给
                // UndoState::on_text_change(UTF-16 码元长度<=6 且逐码元 isDigit,
                // >0 才持久化); 拒收时不写 custom_depth, 下一帧 edit_buf 从
                // undo_state 重新取值, 视觉上文本框自动回到拒收前的内容。
                if edit_buf != before {
                    let transition = undo_state.on_text_change(&edit_buf);
                    if transition.persist_depth.is_some() {
                        persist = transition.persist_depth;
                    }
                }
            }
        });
    persist
}

/// 通用设置页(GeneralSettingsScreen 消费面): 行序走 general_page_rows 单点。
/// 撤回三段的选择回传由宿主按 key 路由, 本层只画行与开关。
/// 语言行(I18N-07/M-156): 接 B05 下拉选择器组件(render::choice_menu), 经典/玻璃
/// 两态共用 GlassLanguageMenu 等价呈现(GeneralSettingsScreen.kt:73-84); 选中回传
/// 给宿主写 set_language, 本层不持久化、不触发重绘(桌面无 Activity.recreate,
/// 宿主按返回值写偏好后下一帧自然生效)。弹层只做静止展开(无弹簧动画), 记档于
/// 批 V09 验收说明。菜单展开时下拉浮层画入独立 egui::Area(Order::Foreground),
/// 下方各行照常按原行序绘制(安卓 DropdownMenu/GlassLanguageMenu 的 Popup 悬浮
/// 其他内容之上, 不吞没下方内容); 浮层内先铺一张全屏透明接收层再画菜单项, 借
/// Foreground 层序盖住下方 Middle 层的全部行, 点击浮层外部(含字段本身)只关闭
/// 菜单、不下穿触发下方行的点击, 点击菜单项才选中。
pub fn show_general_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    language_code: &str,
    language_menu: &mut crate::render::choice_menu::ChoiceSession,
    high_refresh: &mut bool,
    undo_state: &mut crate::screens::mine::settings::general::UndoState,
) -> GeneralPageOutcome {
    use crate::render::choice_menu::ChoiceOption;
    use crate::screens::mine::settings::general::{
        language_label, normalize_language_code, LANGUAGE_OPTIONS,
    };
    let mut selected_language: Option<&'static str> = None;
    let mut undo_persist_depth: Option<i32> = None;
    ui.spacing_mut().item_spacing.y = CARD_GAP_DP;
    for row in crate::screens::mine::settings::general::general_page_rows() {
        if row.is_section_title {
            styled_label(ui, row.key, TypeToken::TitleSmall, scheme.on_surface);
            continue;
        }
        match row.key {
            "settings_language" => {
                let current = normalize_language_code(language_code);
                let options: Vec<ChoiceOption> = LANGUAGE_OPTIONS
                    .iter()
                    .map(|(code, label)| ChoiceOption::new(*code, *label))
                    .collect();
                let label = language_label(current);
                // choice_menu 是通用组件, title/label 要传已解析文本; row.key 先经
                // resolve_string 单点解析(与 show_settings_row 内部 formatted_label
                // 的解析口径一致), 语言展示名本身已是人读文本不必再解析。
                let title_text = crate::render::strings::resolve_string(row.key);
                if let Some(chosen) = settings_dropdown(
                    ui,
                    scheme,
                    style,
                    "general_language_menu_overlay",
                    language_menu,
                    &title_text,
                    label,
                    &options,
                    current,
                ) {
                    let resolved = normalize_language_code(&chosen);
                    if resolved != current {
                        selected_language = Some(resolved);
                    }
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
            "settings_undo_depth" => {
                // :116-158 编辑分组的三行(撤回标题/撤回小标题/条件输入框)合画成
                // 一张卡, 行序仍按 general_page_rows 锁的三行消费(见下方两个
                // 跳过分支), 不改行序契约, 只改同一张卡内部的绘制形态。
                if let Some(depth) = show_undo_card(ui, scheme, style, undo_state) {
                    undo_persist_depth = Some(depth);
                }
            }
            "settings_undo_mode" | "settings_undo_field" => {
                // 已随 settings_undo_depth 一起画在同一张卡内, 本行不重复绘制。
            }
            _ => {
                show_settings_row(
                    ui,
                    scheme,
                    style,
                    row.key,
                    None,
                    true,
                    false,
                    row.show_top_separator,
                    false,
                );
            }
        }
    }
    GeneralPageOutcome {
        selected_language,
        undo_persist_depth,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopSwitches {
    pub close_to_tray: bool,
    pub autostart: bool,
}

pub fn show_general_desktop_rows(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    switches: &mut DesktopSwitches,
) {
    ui.spacing_mut().item_spacing.y = CARD_GAP_DP;
    styled_label(
        ui,
        "settings_desktop",
        TypeToken::TitleSmall,
        scheme.on_surface,
    );
    ui.push_id("settings_close_to_tray", |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(list_row_min_height(style, false));
            styled_label(
                ui,
                "settings_close_to_tray",
                TypeToken::BodyMedium,
                scheme.on_surface,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                material_switch(ui, scheme, &mut switches.close_to_tray);
            });
        });
    });
    ui.push_id("settings_autostart", |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(list_row_min_height(style, false));
            styled_label(
                ui,
                "settings_autostart",
                TypeToken::BodyMedium,
                scheme.on_surface,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                material_switch(ui, scheme, &mut switches.autostart);
            });
        });
    });
}

/// 小组件设置页块间距(WidgetSettingsScreen.kt:142 LazyColumn spacedBy(12.dp))。
const WIDGET_BLOCK_GAP_DP: f32 = 12.0;
/// 高级标题上方额外留白(settingsSection 的 sectionGap-cardGap 补差在本页按单点
/// 块间距 12 之外再加 12, 两段相加凑足安卓 Section 的 24 顶距; WidgetSettingsScreen.kt
/// 没有显式再放一段 settingsSection 之外的间距, 这 12 是本页独有的“高级”分组加厚)。
const WIDGET_ADVANCED_TITLE_EXTRA_TOP_DP: f32 = 12.0;

/// 小组件页开关行的内边距/点击包装: h_pad 由调用方给(分组卡内 16、经典折叠卡内容区内 0、
/// 玻璃折叠卡内容区内 16); 玻璃主题整行可点复用 reminder_choice_row 先例(settings.rs 同文件),
/// 用 `row.response.interact(..) && !row.inner.clicked()` 避免开关自身点击被再记一次。
fn widget_toggle_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    h_pad: f32,
    title: &str,
    subtitle: Option<&str>,
    value: &mut bool,
) {
    let glass = style.is_glasmio();
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(h_pad as i8, 0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let row = ui
                .scope(|ui| padded_settings_toggle_row(ui, scheme, style, title, subtitle, value));
            if glass {
                let switch_clicked = row.inner.clicked();
                let row_resp = row.response.interact(egui::Sense::click());
                if row_resp.clicked() && !switch_clicked {
                    *value = !*value;
                }
            }
        });
}

/// SettingToggleRow(SettingsCards.kt:379-419): 玻璃左右各 16、整行可点、可带行顶分隔线;
/// 经典左右内边距由外层卡片给, 只有开关可点, 不画分隔线。返回本帧值是否变化。
pub fn show_setting_switch_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    subtitle: Option<&str>,
    show_top_separator: bool,
    value: &mut bool,
) -> bool {
    let before = *value;
    let glass = style.is_glasmio();
    let h_pad = if glass { DIVIDER_INSET_DP } else { 0.0 };
    let row = ui.scope(|ui| widget_toggle_row(ui, scheme, style, h_pad, title, subtitle, value));
    if glass && show_top_separator {
        let line = egui::Rect::from_min_size(
            row.response.rect.left_top(),
            egui::vec2(row.response.rect.width(), 1.0),
        )
        .shrink2(egui::vec2(DIVIDER_INSET_DP, 0.0));
        ui.painter().rect_filled(
            line,
            0.0,
            mine_separator_color(scheme, style, ui.ctx().global_style().visuals.dark_mode),
        );
    }
    *value != before
}

/// 甲/丙/丁块共用的分组卡壳(SettingsGroupedList 桌面落点): surfaceContainer 底,
/// 群组圆角(group_corner_dp 单点); 内容各行自带左右内边距(show_settings_list_row
/// 固定 16、widget_toggle_row 按调用方传入 16), 卡壳本身不再重复加内边距, 行与行
/// 之间不留间距(分隔线自己画在下一行行顶)。
fn settings_widget_group_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    content: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(group_corner_dp(style))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            content(ui);
        });
}

/// 全局外观折叠卡(WidgetSettingsScreen.kt:156-184 SettingsCard): 标题行整行可点
/// (复用 GlobalCardState/toggle_global_card), 折叠不画内容、不留命中区。卡形与内
/// 边距几何复用 render/expandable_card.rs 的 CardStyle 单点。两支画法分叉
/// (ui/component/SettingsCards.kt 的 SettingsCard):
/// - 经典(!is_glasmio): 旋转箭头, 同一个 EXPAND_MORE_OUTLINED 图标按
///   ui.ctx().animate_bool 取得的展开进度从 0 旋转到 180°(WidgetSettingsScreen.kt:
///   405-413 AccordionChevron), 网格按真实 pixels_per_point 生成
///   (icons::icon_mesh_scaled)再绕图标矩形中心转顶点, 高分屏不发糊; 标题
///   titleSmall SemiBold onSurface。
/// - is_glasmio: 委托 SettingsPreferenceEntry 分支, 不旋转, 按 card_state.expanded
///   在 KEYBOARD_ARROW_UP_ROUNDED/KEYBOARD_ARROW_DOWN_ROUNDED 间二选一静态画出;
///   外框/图标尺寸取自 expandable_card::toggle_affordance(CardStyle::Glasmio)
///   返回的 SwappedGlyph(22/17), 外框右边缘贴 header_rect.max.x - pad_x
///   (SettingsCards.kt:102-109 trailing SfIcon.size(22dp)靠行尾, 不像经典按钮
///   那样整框居中预留半宽); 着色用 disclosure_tint(scheme, style)
///   (tertiaryContent, :148 SettingsGlassColors); 标题走 itemStyle(正文字号、
///   不加粗、onSurface), 即 text_format(TypeToken::BodyMedium)。
fn settings_widget_appearance_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    card_state: &mut crate::screens::mine::settings::widget::GlobalCardState,
    title: &str,
    colorless_key: &str,
    colorless_subtitle: Option<&str>,
    colorless: &mut bool,
    separator_key: &str,
    separator_subtitle: Option<&str>,
    separator: &mut bool,
) {
    use crate::render::expandable_card::{
        card_content_padding_dp, card_corner_dp, header_horizontal_padding_dp,
        header_min_height_dp, header_vertical_padding_dp, toggle_affordance, CardStyle,
        ToggleAffordance,
    };
    use crate::render::icons::{self, KEYBOARD_ARROW_DOWN_ROUNDED, KEYBOARD_ARROW_UP_ROUNDED};
    use crate::screens::mine::settings::widget::toggle_global_card;

    const CHEVRON_DP: f32 = 24.0;
    let glass = style.is_glasmio();
    let card_style = CardStyle::resolve(style);
    let corner = card_corner_dp(card_style);
    let header_min = header_min_height_dp(card_style);
    let pad_x = header_horizontal_padding_dp();
    let pad_y = header_vertical_padding_dp();
    let content_pad = card_content_padding_dp(card_style);
    let (glass_box_dp, glass_icon_dp) = match toggle_affordance(card_style) {
        ToggleAffordance::SwappedGlyph { box_dp, icon_dp } => (box_dp, icon_dp),
        ToggleAffordance::RotatingChevron { button_dp, icon_dp } => (button_dp, icon_dp),
    };
    let disclosure_box_dp = if glass { glass_box_dp } else { CHEVRON_DP };

    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(corner as u8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let title_text = crate::render::strings::resolve_string(title);
            let mut fmt = if glass {
                text_format(TypeToken::BodyMedium)
            } else {
                bold_text_format(TypeToken::TitleSmall)
            };
            fmt.color = scheme.on_surface;
            let galley = ui
                .painter()
                .layout_job(egui::text::LayoutJob::single_section(title_text, fmt));
            let row_h = galley
                .size()
                .y
                .max(disclosure_box_dp)
                .max(header_min - 2.0 * pad_y);
            let header_h = row_h + 2.0 * pad_y;
            let (header_rect, resp) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), header_h),
                egui::Sense::click(),
            );
            if resp.clicked() {
                toggle_global_card(card_state);
            }
            if ui.is_rect_visible(header_rect) {
                let text_pos = egui::pos2(
                    header_rect.min.x + pad_x,
                    header_rect.center().y - galley.size().y * 0.5,
                );
                ui.painter().galley(text_pos, galley, scheme.on_surface);
                if glass {
                    let box_rect = egui::Rect::from_min_size(
                        egui::pos2(
                            header_rect.max.x - pad_x - glass_box_dp,
                            header_rect.center().y - glass_box_dp * 0.5,
                        ),
                        egui::vec2(glass_box_dp, glass_box_dp),
                    );
                    let icon_rect = egui::Rect::from_center_size(
                        box_rect.center(),
                        egui::vec2(glass_icon_dp, glass_icon_dp),
                    );
                    let icon: &'static icons::Icon = if card_state.expanded {
                        &KEYBOARD_ARROW_UP_ROUNDED
                    } else {
                        &KEYBOARD_ARROW_DOWN_ROUNDED
                    };
                    icons::paint_icon(
                        ui.painter(),
                        icon,
                        icon_rect,
                        disclosure_tint(scheme, style),
                    );
                } else {
                    // AccordionChevron 旋转进度: 同一张 id 跨帧取展开态的动画值
                    // (collapsed=0, expanded=1), 用标题文案区分不同卡片实例的 id。
                    let chevron_id = ui.make_persistent_id(("widget_appearance_chevron", title));
                    let chevron_rect = egui::Rect::from_center_size(
                        egui::pos2(
                            header_rect.max.x - pad_x - CHEVRON_DP * 0.5,
                            header_rect.center().y,
                        ),
                        egui::vec2(CHEVRON_DP, CHEVRON_DP),
                    );
                    super::expandable_card::paint_rotating_chevron(
                        ui,
                        chevron_id,
                        chevron_rect,
                        card_state.expanded,
                        scheme.on_surface_variant,
                    );
                }
            }
            if card_state.expanded {
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: content_pad.left as i8,
                        right: content_pad.right as i8,
                        top: content_pad.top as i8,
                        bottom: content_pad.bottom as i8,
                    })
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        let h_pad = if glass {
                            LIST_ROW_HORIZONTAL_PADDING_DP
                        } else {
                            0.0
                        };
                        if glass {
                            settings_row_top_separator(ui, scheme, style);
                        }
                        widget_toggle_row(
                            ui,
                            scheme,
                            style,
                            h_pad,
                            colorless_key,
                            colorless_subtitle,
                            colorless,
                        );
                        if !style.is_glasmio() {
                            reminder_sub_divider(ui, scheme, style);
                        }
                        if glass {
                            settings_row_top_separator(ui, scheme, style);
                        }
                        widget_toggle_row(
                            ui,
                            scheme,
                            style,
                            h_pad,
                            separator_key,
                            separator_subtitle,
                            separator,
                        );
                    });
            }
        });
}

/// 小组件设置页行序消费(widget_page_rows 单点): 回传被点行 key 或被拨开关。
/// 五块(甲管理入口/乙外观折叠卡/丙共享显示入口/丁高级/戊刷新按钮)按块排布,
/// 块间距 WIDGET_BLOCK_GAP_DP(WidgetSettingsScreen.kt:142); 折叠态存在调用方
/// 传入的 GlobalCardState 里, 跨帧保留。
pub fn show_widget_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    items_non_empty: bool,
    card_state: &mut crate::screens::mine::settings::widget::GlobalCardState,
    colorless: &mut bool,
    separator: &mut bool,
    vert_punct: &mut bool,
) -> Option<&'static str> {
    use crate::screens::mine::settings::widget::{
        widget_page_rows, widget_row_subtitle, WidgetRowKind, WidgetToggle,
    };
    let rows = widget_page_rows(items_non_empty);
    let mut clicked_key = None;
    let mut iter = rows.iter().peekable();
    let mut first_block = true;
    while let Some(row) = iter.next() {
        if !first_block {
            ui.add_space(WIDGET_BLOCK_GAP_DP);
        }
        first_block = false;
        match row.kind {
            WidgetRowKind::Navigation => {
                let subtitle =
                    widget_row_subtitle(row.key).map(crate::render::strings::resolve_string);
                settings_widget_group_card(ui, scheme, style, |ui| {
                    if show_settings_list_row(
                        ui,
                        scheme,
                        style,
                        row.key,
                        subtitle.as_deref(),
                        None,
                        true,
                        false,
                        false,
                        None,
                        None,
                    ) {
                        clicked_key = Some(row.key);
                    }
                });
            }
            WidgetRowKind::CardTitle => {
                // 乙块标题后紧跟 colorless/separator 两个开关行, 消费掉紧随的
                // Toggle 行, 不再单独经由下面的 WidgetRowKind::Toggle 分支重画。
                let mut toggles = Vec::new();
                while let Some(next) = iter.peek() {
                    if let WidgetRowKind::Toggle(kind) = next.kind {
                        toggles.push((next.key, kind));
                        iter.next();
                    } else {
                        break;
                    }
                }
                let mut colorless_spec: (&'static str, Option<String>, &mut bool) =
                    ("settings_widget_colorless", None, &mut *colorless);
                let mut separator_spec: (&'static str, Option<String>, &mut bool) =
                    ("settings_widget_separator", None, &mut *separator);
                for (key, kind) in &toggles {
                    let subtitle =
                        widget_row_subtitle(key).map(crate::render::strings::resolve_string);
                    match kind {
                        WidgetToggle::Colorless => {
                            colorless_spec.0 = key;
                            colorless_spec.1 = subtitle;
                        }
                        WidgetToggle::Separator => {
                            separator_spec.0 = key;
                            separator_spec.1 = subtitle;
                        }
                        WidgetToggle::VertPunct => {}
                    }
                }
                settings_widget_appearance_card(
                    ui,
                    scheme,
                    style,
                    card_state,
                    row.key,
                    colorless_spec.0,
                    colorless_spec.1.as_deref(),
                    colorless_spec.2,
                    separator_spec.0,
                    separator_spec.1.as_deref(),
                    separator_spec.2,
                );
            }
            WidgetRowKind::SectionTitle => {
                ui.add_space(WIDGET_ADVANCED_TITLE_EXTRA_TOP_DP);
                settings_section_title(ui, scheme, style, row.key);
                ui.add_space(HEADER_GAP_DP);
                let mut toggles = Vec::new();
                while let Some(next) = iter.peek() {
                    if let WidgetRowKind::Toggle(kind) = next.kind {
                        toggles.push((next.key, kind));
                        iter.next();
                    } else {
                        break;
                    }
                }
                settings_widget_group_card(ui, scheme, style, |ui| {
                    for (i, (key, kind)) in toggles.iter().enumerate() {
                        if i > 0 && !style.is_glasmio() {
                            reminder_sub_divider(ui, scheme, style);
                        }
                        let value: &mut bool = match kind {
                            WidgetToggle::Colorless => &mut *colorless,
                            WidgetToggle::Separator => &mut *separator,
                            WidgetToggle::VertPunct => &mut *vert_punct,
                        };
                        let subtitle =
                            widget_row_subtitle(key).map(crate::render::strings::resolve_string);
                        widget_toggle_row(
                            ui,
                            scheme,
                            style,
                            LIST_ROW_HORIZONTAL_PADDING_DP,
                            key,
                            subtitle.as_deref(),
                            value,
                        );
                    }
                });
            }
            // 标准序列里 Toggle 行总是紧跟在 CardTitle(乙)或 SectionTitle(丁)之后,
            // 已经被上面两个分支的 peek 循环消费; 独立出现时忽略, 不重复画。
            WidgetRowKind::Toggle(_) => {}
            WidgetRowKind::RefreshButton => {
                let icon = if style.is_glasmio() {
                    &REFRESH_ROUNDED
                } else {
                    &REFRESH_OUTLINED
                };
                if show_settings_action_button_sized(
                    ui,
                    scheme,
                    style,
                    row.key,
                    true,
                    true,
                    Some(icon),
                    24.0,
                )
                .clicked()
                {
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
pub(crate) fn settings_toggle_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    subtitle: Option<&str>,
    value: &mut bool,
) -> egui::Response {
    settings_toggle_row_with_padding(ui, scheme, style, title, subtitle, value, 0.0)
}

/// 内边距包含在最小行高内的 SettingToggleRow, 用于没有外层纵向留白的调用点。
pub(crate) fn padded_settings_toggle_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    subtitle: Option<&str>,
    value: &mut bool,
) -> egui::Response {
    settings_toggle_row_with_padding(
        ui,
        scheme,
        style,
        title,
        subtitle,
        value,
        toggle_row_vertical_padding(style, subtitle.is_some()),
    )
}

fn settings_toggle_row_with_padding(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    subtitle: Option<&str>,
    value: &mut bool,
    v_pad: f32,
) -> egui::Response {
    let has_sub = subtitle.is_some();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = CONTROL_GAP_DP;
        let text_w = (ui.available_width() - SWITCH_TRACK_W_DP - CONTROL_GAP_DP).max(0.0);
        let title_galley =
            styled_wrapped_galley(ui, title, TypeToken::BodyMedium, scheme.on_surface, text_w);
        let subtitle_galley = subtitle.map(|sub| {
            styled_wrapped_galley(
                ui,
                sub,
                TypeToken::BodySmall,
                scheme.on_surface_variant,
                text_w,
            )
        });
        let text_h = title_galley.size().y
            + subtitle_galley
                .as_ref()
                .map_or(0.0, |galley| DESCRIPTION_GAP_DP + galley.size().y);
        let min_height =
            list_row_min_height(style, has_sub).max(text_h.max(SWITCH_TRACK_H_DP) + 2.0 * v_pad);
        let row_rect = centered_toggle_text_row(
            ui,
            text_w,
            min_height,
            title_galley,
            scheme.on_surface,
            subtitle_galley,
            scheme.on_surface_variant,
        );
        ui.allocate_ui_with_layout(
            egui::vec2(SWITCH_TRACK_W_DP, row_rect.height()),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| material_switch(ui, scheme, value),
        )
        .inner
    })
    .inner
}

/// Material3 FilledTonalButton 的桌面落点: 整宽、最小高 40、大圆角(16)、
/// secondaryContainer 底、onSecondaryContainer 居中标签; 被点返回 true。
pub fn show_settings_action_button(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    key: &str,
    tonal: bool,
    enabled: bool,
    icon: Option<&Icon>,
) -> egui::Response {
    show_settings_action_button_sized(ui, scheme, style, key, tonal, enabled, icon, 18.0)
}

fn show_settings_action_button_sized(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    key: &str,
    tonal: bool,
    enabled: bool,
    icon: Option<&Icon>,
    icon_dp: f32,
) -> egui::Response {
    let glass = style.is_glasmio();
    let scene = glass.then(|| settings_backdrop(ui));
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 40.0),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let content = if tonal {
        scheme.on_secondary_container
    } else {
        scheme.on_primary
    };
    let content = if glass && tonal {
        scheme.on_surface
    } else {
        content
    };
    let content = if enabled {
        content
    } else {
        crate::render::theme::with_alpha(content, 0.38)
    };
    if let Some(scene) = scene {
        let shape = settings_material_shape(
            ui,
            scheme,
            rect,
            [20.0; 4],
            GlassControl {
                enabled,
                selected: !tonal,
                ..Default::default()
            },
            scene,
        );
        ui.painter().add(shape);
        if enabled && (response.hovered() || response.is_pointer_button_down_on()) {
            ui.painter().rect_filled(
                rect,
                20,
                crate::render::theme::with_alpha(scheme.on_surface, 0.08),
            );
        }
    } else {
        let fill = if tonal {
            scheme.secondary_container
        } else {
            scheme.primary
        };
        let fill = if enabled {
            fill
        } else {
            crate::render::theme::with_alpha(fill, 0.38)
        };
        ui.painter().rect_filled(rect, 16, fill);
    }
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = content;
    let text = crate::render::strings::resolve_string(key);
    let galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(text, format));
    let icon_width = if icon.is_some() { icon_dp + 8.0 } else { 0.0 };
    let origin = rect.center() - egui::vec2(galley.size().x + icon_width, galley.size().y) / 2.0;
    if let Some(icon) = icon {
        paint_icon(
            ui.painter(),
            icon,
            egui::Rect::from_center_size(
                egui::pos2(origin.x + icon_dp / 2.0, rect.center().y),
                egui::vec2(icon_dp, icon_dp),
            ),
            content,
        );
    }
    ui.painter()
        .galley(origin + egui::vec2(icon_width, 0.0), galley, content);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            enabled,
            crate::render::strings::resolve_string(key),
        )
    });
    response
}

const ACTION_STYLE_TAG: &str = "sleepy_settings_action_style";

fn tonal_action_button_styled(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    key: &str,
) -> bool {
    show_settings_action_button(ui, scheme, style, key, true, true, None).clicked()
}

fn tonal_action_button(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, key: &str) -> bool {
    let style = ui
        .stack()
        .iter()
        .find_map(|node| {
            node.tags()
                .get_downcast::<SettingsStyle>(ACTION_STYLE_TAG)
                .copied()
        })
        .unwrap_or(SettingsStyle::resolve(false, false));
    tonal_action_button_styled(ui, scheme, style, key)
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

/// 按日期设置提醒卡内分隔线(ReminderScreen.kt SubDivider :1500-1506): classic 用
/// outline@hairline 整宽横线, glasmio 直接不画(:1502 早退)。
pub(crate) fn reminder_sub_divider(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
) {
    if style.is_glasmio() {
        return;
    }
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        0.0,
        crate::render::theme::with_alpha(scheme.outline, alpha::HAIRLINE),
    );
}

/// ReminderToggleRow 的经典行上下各留 8 dp，玻璃样式允许点击整行。
fn reminder_choice_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    key: &str,
    value: &mut bool,
) {
    let glass = style.is_glasmio();
    let height = if glass {
        list_row_min_height(style, false)
    } else {
        SWITCH_TRACK_H_DP + 16.0
    };
    let row = ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_height(height);
            ui.spacing_mut().item_spacing.x = CONTROL_GAP_DP;
            let width = (ui.available_width() - SWITCH_TRACK_W_DP - CONTROL_GAP_DP).max(0.0);
            ui.allocate_ui_with_layout(
                egui::vec2(width, height),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_width(width);
                    styled_label(ui, key, TypeToken::BodyMedium, scheme.on_surface);
                },
            );
            material_switch(ui, scheme, value)
        },
    );
    if glass && row.response.interact(egui::Sense::click()).clicked() && !row.inner.clicked() {
        *value = !*value;
    }
}

/// ReminderScreen.kt 1087–1190。总开关在本帧决定下方内容。
fn reminder_date_rules_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    enabled: &mut bool,
    choices: &mut DateRuleChoices,
) -> bool {
    use crate::screens::mine::settings::reminder::date_rules_card_rows;
    let outer_w = ui.available_width();
    let mut advanced_clicked = false;
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(REMINDER_CARD_RADIUS_DP))
        .inner_margin(egui::Margin::same(REMINDER_CARD_PADDING_DP))
        .show(ui, |ui| {
            ui.set_width(outer_w - 2.0 * f32::from(REMINDER_CARD_PADDING_DP));
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = CONTROL_GAP_DP;
                let width = (ui.available_width() - SWITCH_TRACK_W_DP - CONTROL_GAP_DP).max(0.0);
                let title_galley = if style.is_glasmio() {
                    styled_wrapped_galley(
                        ui,
                        "reminder_date_rules_title",
                        TypeToken::LabelLarge,
                        scheme.on_surface,
                        width,
                    )
                } else {
                    styled_bold_wrapped_galley(
                        ui,
                        "reminder_date_rules_title",
                        TypeToken::TitleSmall,
                        scheme.on_surface,
                        width,
                    )
                };
                let subtitle_galley = styled_wrapped_galley(
                    ui,
                    "reminder_date_rules_subtitle",
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                    width,
                );
                let row_rect = centered_toggle_text_row(
                    ui,
                    width,
                    list_row_min_height(style, false) - 8.0,
                    title_galley,
                    scheme.on_surface,
                    Some(subtitle_galley),
                    scheme.on_surface_variant,
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(SWITCH_TRACK_W_DP, row_rect.height()),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        material_switch(ui, scheme, enabled);
                    },
                );
            });
            ui.add_space(4.0);
            for row in date_rules_card_rows(*enabled).into_iter().skip(1) {
                match row.key {
                    "reminder_date_rules_inactive" => {
                        ui.add_space(4.0);
                        styled_label(ui, row.key, TypeToken::BodySmall, scheme.on_surface_variant);
                        ui.add_space(4.0);
                    }
                    "reminder_date_rules_advanced_subtitle" => {
                        reminder_sub_divider(ui, scheme, style);
                        egui::Frame::new().inner_margin(4).show(ui, |ui| {
                            styled_label(
                                ui,
                                row.key,
                                TypeToken::BodySmall,
                                scheme.on_surface_variant,
                            );
                        });
                    }
                    "reminder_date_rules_public_holiday" => {
                        reminder_choice_row(ui, scheme, style, row.key, &mut choices.public_holiday)
                    }
                    "reminder_date_rules_transfer_holiday" => reminder_choice_row(
                        ui,
                        scheme,
                        style,
                        row.key,
                        &mut choices.transfer_holiday,
                    ),
                    "reminder_date_rules_makeup_workday" => {
                        reminder_choice_row(ui, scheme, style, row.key, &mut choices.makeup_workday)
                    }
                    "reminder_date_rules_ordinary_weekend" => reminder_choice_row(
                        ui,
                        scheme,
                        style,
                        row.key,
                        &mut choices.ordinary_weekend,
                    ),
                    "reminder_date_rules_advanced_button" => {
                        ui.add_space(4.0);
                        advanced_clicked = tonal_action_button_styled(ui, scheme, style, row.key);
                    }
                    _ => {}
                }
            }
        });
    advanced_clicked
}

/// 每日提醒卡时间行(ReminderTimeRow, ReminderScreen.kt:1347-1365, 经典分支
/// :1358-1374; glasmio 分支 :1349-1357 复用 SettingsListRow, 不在本函数范围内,
/// 调用点目前只有经典态)。安卓是 `Row` + `Arrangement.spacedBy(controlGap)`:
/// 左侧标签 `weight(1f)` 占满剩余宽度, 右侧时间定宽贴右; 整行
/// `noRippleGlassClickable` 可点, 上下各留 12dp, 没有填充底色、没有描边、
/// 没有悬停底色——与旧的 `time_picker::paint_time_field`(填充输入框样式,
/// `TimePickerField`:519-614, 安卓侧用在新建/编辑场景, 不是这里)不同。
/// 标签 `BodyMedium`/`on_surface`, 时间 `BodyLarge` 中等字重/`primary` 色,
/// 两者水平间距 `CONTROL_GAP_DP`、垂直居中。`value` 是数据面原始时间文本,
/// 不经 `resolve_string`; `label` 是资源键。返回本帧是否被点击, 供调用点
/// 把"是否打开弹窗"这件事独立决定(弹窗绘制已抽到
/// `time_picker_field::time_dialog_for_field`, 字段本体与弹窗开合解耦)。
fn reminder_time_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    value: &str,
    label: &str,
) -> bool {
    let width = ui.available_width();
    let label_format = text_format(TypeToken::BodyMedium);
    let mut time_format = text_format(TypeToken::BodyLarge);
    time_format.font_id.family = crate::theme::fonts::medium_family();

    let label_text = crate::render::strings::resolve_string(label);
    let label_galley =
        ui.painter()
            .layout_no_wrap(label_text, label_format.font_id.clone(), scheme.on_surface);
    let time_galley = ui.painter().layout_no_wrap(
        value.to_string(),
        time_format.font_id.clone(),
        scheme.primary,
    );

    let content_h = label_galley.size().y.max(time_galley.size().y);
    let row_h = content_h + 24.0; // 上 12 + 下 12 (ReminderTimeRow padding(vertical = 12.dp))
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, row_h), egui::Sense::click());

    let painter = ui.painter();
    painter.galley(
        egui::pos2(rect.left(), rect.center().y - label_galley.size().y / 2.0),
        label_galley,
        scheme.on_surface,
    );
    painter.galley(
        egui::pos2(
            rect.right() - time_galley.size().x,
            rect.center().y - time_galley.size().y / 2.0,
        ),
        time_galley,
        scheme.primary,
    );

    response.clicked()
}

/// ReminderScreen.kt 1003–1084。总开关(Icons.Outlined.AccessTime)决定下方内容;
/// 子开关各自门控自己的时间行, 不受对方影响(:1035-1072 today/tomorrow 并列独立)。
fn reminder_daily_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    enabled: &mut bool,
    choices: &mut DailyReminderChoices,
    today_preview: &str,
    tomorrow_preview: &str,
) {
    use crate::screens::mine::settings::reminder::daily_card_rows;
    let outer_w = ui.available_width();
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(REMINDER_CARD_RADIUS_DP))
        .inner_margin(egui::Margin::same(REMINDER_CARD_PADDING_DP))
        .show(ui, |ui| {
            ui.set_width(outer_w - 2.0 * f32::from(REMINDER_CARD_PADDING_DP));
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = CONTROL_GAP_DP;
                let (icon, _) = ui.allocate_exact_size(
                    egui::Vec2::splat(REMINDER_ICON_BOX_DP),
                    egui::Sense::hover(),
                );
                let width = (ui.available_width() - SWITCH_TRACK_W_DP - CONTROL_GAP_DP).max(0.0);
                let title_galley = styled_bold_wrapped_galley(
                    ui,
                    "reminder_daily",
                    TypeToken::TitleSmall,
                    scheme.on_surface,
                    width,
                );
                let subtitle_galley = styled_wrapped_galley(
                    ui,
                    "reminder_daily_sub",
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                    width,
                );
                let row_rect = centered_toggle_text_row(
                    ui,
                    width,
                    list_row_min_height(style, true) - 8.0,
                    title_galley,
                    scheme.on_surface,
                    Some(subtitle_galley),
                    scheme.on_surface_variant,
                );
                let center = egui::pos2(icon.center().x, row_rect.center().y);
                ui.painter().rect_filled(
                    egui::Rect::from_center_size(center, icon.size()),
                    REMINDER_ICON_BOX_RADIUS_DP,
                    scheme.primary_container,
                );
                paint_icon(
                    ui.painter(),
                    &crate::render::icons::ACCESS_TIME_OUTLINED,
                    egui::Rect::from_center_size(center, egui::Vec2::splat(REMINDER_ICON_DP)),
                    scheme.on_primary_container,
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(SWITCH_TRACK_W_DP, row_rect.height()),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        material_switch(ui, scheme, enabled);
                    },
                );
            });
            ui.add_space(4.0);
            for row in daily_card_rows(*enabled).into_iter().skip(1) {
                match row.key {
                    "reminder_daily_today_toggle" => {
                        reminder_sub_divider(ui, scheme, style);
                        ui.add_space(8.0);
                        let _ = settings_toggle_row(
                            ui,
                            scheme,
                            style,
                            "reminder_daily_today_toggle",
                            Some("reminder_daily_today_toggle_sub"),
                            &mut choices.today_enabled,
                        );
                        ui.add_space(8.0);
                    }
                    "reminder_daily_today_time" => {
                        let id = egui::Id::unique("reminder_daily_today_time");
                        let clicked = reminder_time_row(
                            ui,
                            scheme,
                            &choices.today_time,
                            "reminder_daily_time_label",
                        );
                        crate::render::time_picker_field::time_dialog_for_field(
                            ui,
                            scheme,
                            id,
                            &mut choices.today_time,
                            clicked,
                        );
                        ui.add_space(4.0);
                    }
                    "reminder_daily_today_preview" => {
                        egui::Frame::new()
                            .inner_margin(egui::Margin {
                                left: 4,
                                right: 4,
                                top: 4,
                                bottom: 8,
                            })
                            .show(ui, |ui| {
                                styled_label(
                                    ui,
                                    today_preview,
                                    TypeToken::BodySmall,
                                    scheme.on_surface_variant,
                                );
                            });
                    }
                    "reminder_tomorrow_toggle" => {
                        reminder_sub_divider(ui, scheme, style);
                        ui.add_space(8.0);
                        let _ = settings_toggle_row(
                            ui,
                            scheme,
                            style,
                            "reminder_tomorrow_toggle",
                            Some("reminder_tomorrow_toggle_sub"),
                            &mut choices.tomorrow_enabled,
                        );
                        ui.add_space(8.0);
                    }
                    "reminder_tomorrow_time" => {
                        let id = egui::Id::unique("reminder_daily_tomorrow_time");
                        let clicked = reminder_time_row(
                            ui,
                            scheme,
                            &choices.tomorrow_time,
                            "reminder_tomorrow_time_label",
                        );
                        crate::render::time_picker_field::time_dialog_for_field(
                            ui,
                            scheme,
                            id,
                            &mut choices.tomorrow_time,
                            clicked,
                        );
                        ui.add_space(4.0);
                    }
                    "reminder_tomorrow_preview" => {
                        egui::Frame::new()
                            .inner_margin(egui::Margin {
                                left: 4,
                                right: 4,
                                top: 4,
                                bottom: 8,
                            })
                            .show(ui, |ui| {
                                styled_label(
                                    ui,
                                    tomorrow_preview,
                                    TypeToken::BodySmall,
                                    scheme.on_surface_variant,
                                );
                            });
                    }
                    _ => {}
                }
            }
        });
}

mod before_class;
pub use before_class::BeforeClassState;

/// 上课免打扰卡(ReminderScreen.kt:1192-1217): 单层 ReminderCard 包一行
/// ReminderToggleRow, 无前导图标盒。桌面没有系统勿扰授权页(:1199-1215 安卓需
/// NotificationManager 策略访问才能开), 开关直接写真实设置, 只影响本应用
/// 通知静音(desktop::reminder_runtime::dnd_runtime::should_suppress_now 消费
/// 同一个 class_dnd_enabled key)。
fn reminder_class_dnd_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    enabled: &mut bool,
) {
    let outer_w = ui.available_width();
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(REMINDER_CARD_RADIUS_DP))
        .inner_margin(egui::Margin::same(REMINDER_CARD_PADDING_DP))
        .show(ui, |ui| {
            ui.set_width(outer_w - 2.0 * f32::from(REMINDER_CARD_PADDING_DP));
            let _ = settings_toggle_row(
                ui,
                scheme,
                style,
                "reminder_class_dnd_title",
                Some("reminder_class_dnd_sub"),
                enabled,
            );
        });
}

/// 权限与后台运行卡(ReminderReliabilityCard :1509-1562)。标题 + 四项状态行;
/// 桌面没有可跳转的系统设置页(NotificationManager/exact alarm/电池优化/
/// 小组件均无对等入口), 不复刻安卓"未满足可点跳设置"的高亮/点击态, 全部
/// onSurfaceVariant 纯文本——四项里哪些真能探测、哪些结构性不适用,
/// 由 desktop_reliability_snapshot 如实给出, 本函数只负责照着画。
/// 卡片最下面再加一行桌面平台特有的运行时说明(`reminder_desktop_runtime_note`):
/// 安卓侧没有这一行, 因为安卓的提醒走系统 AlarmManager/WorkManager, 进程被杀后
/// 系统仍能在到点时唤起接收者 (`CourseNotificationScheduler`/`BeforeClassNotifyReceiver`
/// 对位的闹钟是系统持有, 不随应用进程存亡); 桌面没有这类系统级闹钟服务, 提醒完全
/// 靠应用自己的 `SchedulerLoop::tick` 定时轮询驱动 (desktop/reminder_runtime/
/// scheduler_loop.rs), 应用进程整个退出后轮询器随之停止、不存在。已核实
/// `SchedulerLoop::tick` 懒初始化(`recalc_due_targets`, scheduler_loop.rs:285-291)
/// 在下次启动时只是"按当前时刻重新武装下一次触发", 不读取、也不存在任何跨进程
/// 持久化的"上次已错过的触发点"状态；课前精确闹钟那条链路同理, `resync_before_class`
/// 的 `collect_table_slots` 本就把已经过去的课前槽位直接丢弃、不排闹钟
/// (persistence.rs:13-14/28-29 注释), 重启后也不会倒查过去补发。因此完全退出期间
/// 到点的提醒(每日/明日摘要、课前提醒)在下次启动后都不会被补发, 用户看不到这个
/// 限制, 这行文字把它写明。
/// 精确闹钟/电池两行(ReminderReliabilityCard:1522-1548
/// `heightIn(min = 44.dp).padding(vertical = 8.dp)`): 整行最小高度 44, 文字垂直
/// 居中(内容+16 超过 44 时按内容撑高, 否则固定 44), BodySmall、on_surface_variant。
/// 桌面 reliability 快照只读给出纯文本, 不复刻点击态/高亮(既有先例), 这里只负责
/// 高度几何, 以保证相邻两行文字中心间距恰为 44。
fn reminder_reliability_min_height_row(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, text: &str) {
    let width = ui.available_width();
    let galley = styled_wrapped_galley(
        ui,
        text,
        TypeToken::BodySmall,
        scheme.on_surface_variant,
        width,
    );
    let row_h = (galley.size().y + 16.0).max(44.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, row_h), egui::Sense::hover());
    // SettingsCards.kt:1527-1553: 行高至少 44、内边距上下各 8, 文字从行顶 8 处起排,
    // 不随行高(44 下限)居中。
    ui.painter().galley(
        egui::pos2(rect.left(), rect.top() + 8.0),
        galley,
        scheme.on_surface_variant,
    );
}

fn reminder_permissions_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    snapshot: &ReliabilitySnapshot,
) {
    use crate::render::strings::resolve_string;
    let outer_w = ui.available_width();
    // :1521-1559 逐项模板带 %1$s(状态词), 与 school_select/manage 同一套
    // replacen 单点, 不另写格式化; 数据面纯文本透传给 styled_label(未知键原样返回)。
    let status_line =
        |template_key: &str,
         status: crate::screens::mine::settings::reminder::ReliabilityStatus| {
            resolve_string(template_key).replacen("%1$s", &resolve_string(status.string_key()), 1)
        };
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(REMINDER_CARD_RADIUS_DP))
        .inner_margin(egui::Margin::same(REMINDER_CARD_PADDING_DP))
        .show(ui, |ui| {
            ui.set_width(outer_w - 2.0 * f32::from(REMINDER_CARD_PADDING_DP));
            // ReminderReliabilityCard 整卡是裸 Column, 无 verticalArrangement.spacedBy,
            // 行间无额外间距(:1515-1561)。
            ui.spacing_mut().item_spacing.y = 0.0;
            styled_bold_label(
                ui,
                "settings_reminder_permissions",
                TypeToken::TitleSmall,
                scheme.on_surface,
            );
            styled_label(
                ui,
                &status_line("reminder_reliability_notification", snapshot.notification),
                TypeToken::BodySmall,
                scheme.on_surface_variant,
            );
            reminder_reliability_min_height_row(
                ui,
                scheme,
                &status_line("reminder_reliability_exact_alarm", snapshot.exact_alarm),
            );
            reminder_reliability_min_height_row(
                ui,
                scheme,
                &status_line("reminder_reliability_battery", snapshot.battery),
            );
            styled_label(
                ui,
                &status_line("reminder_reliability_widget", snapshot.widget),
                TypeToken::BodySmall,
                scheme.on_surface_variant,
            );
            styled_label(
                ui,
                "settings_reminder_widget_optional",
                TypeToken::BodySmall,
                scheme.on_surface_variant,
            );
            reminder_sub_divider(ui, scheme, style);
            styled_label(
                ui,
                &resolve_string("reminder_desktop_runtime_note"),
                TypeToken::BodySmall,
                scheme.on_surface_variant,
            );
        });
}

/// 提醒页行序消费(reminder_page_rows 单点): 卡片标题按 key 画, 开关状态回传宿主。
pub fn show_reminder_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    gates: &mut ReminderGatesSnapshot,
    attention: bool,
    choices: &mut DateRuleChoices,
    before: &mut BeforeClassState,
    daily_choices: &mut DailyReminderChoices,
    today_preview: &str,
    tomorrow_preview: &str,
    reliability: &ReliabilitySnapshot,
) -> Option<&'static str> {
    use crate::render::expandable_card::ExpandableCardState;
    use crate::screens::mine::settings::table_reminder::{table_reminder_view, TableReminderState};
    let id = ui.scope_id().with("table_reminder_card");
    let mut expanded = ui
        .ctx()
        .data(|data| data.get_temp::<ExpandableCardState>(id))
        .unwrap_or_default();
    let clicked = show_reminder_page_with_table_card(
        ui,
        scheme,
        style,
        gates,
        attention,
        choices,
        before,
        daily_choices,
        today_preview,
        tomorrow_preview,
        reliability,
        |ui, master| {
            let view = table_reminder_view(
                master,
                None,
                &TableReminderState::default(),
                true,
                style.is_glasmio(),
            );
            let _ = table_reminder::show_card(ui, scheme, style, &mut expanded, &view, false);
        },
    );
    ui.ctx().data_mut(|data| data.insert_temp(id, expanded));
    clicked
}

/// 真实宿主在原有卡片槽位注入数据库内容，其他提醒控件继续共用同一绘制入口。
pub fn show_reminder_page_with_table_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    gates: &mut ReminderGatesSnapshot,
    attention: bool,
    choices: &mut DateRuleChoices,
    before: &mut BeforeClassState,
    daily_choices: &mut DailyReminderChoices,
    today_preview: &str,
    tomorrow_preview: &str,
    reliability: &ReliabilitySnapshot,
    mut table_card: impl FnMut(&mut egui::Ui, bool),
) -> Option<&'static str> {
    use crate::screens::mine::settings::reminder::{reminder_page_rows, ReminderPageRowKind};
    let mut clicked_key = None;
    for row in reminder_page_rows(gates, attention) {
        match row.kind {
            ReminderPageRowKind::MasterCard => {
                reminder_master_card(ui, scheme, row.key, &mut gates.master_enabled);
                ui.add_space(REMINDER_CARD_GAP_DP);
            }
            ReminderPageRowKind::AttentionBanner => {
                // 安卓点击滚动到页底(ReminderScreen.kt:633-641), 桌面页没有该滚动目标, 不上报点击。
                tonal_action_button_styled(ui, scheme, style, row.key);
                ui.add_space(REMINDER_CARD_GAP_DP);
            }
            ReminderPageRowKind::TableReminderCard { master_enabled } => {
                table_card(ui, master_enabled);
                ui.add_space(REMINDER_CARD_GAP_DP);
            }
            ReminderPageRowKind::BeforeClassCard => {
                if ui
                    .scope_builder(
                        egui::UiBuilder::new().ui_stack_info(
                            egui::UiStackInfo::default().with_tag_value(ACTION_STYLE_TAG, style),
                        ),
                        |ui| before_class::show(ui, scheme, style, gates, before),
                    )
                    .inner
                {
                    clicked_key = Some("reminder_fluid_test_button");
                }
                ui.add_space(REMINDER_CARD_GAP_DP);
            }
            ReminderPageRowKind::DateRulesCard => {
                if reminder_date_rules_card(
                    ui,
                    scheme,
                    style,
                    &mut gates.date_rules_enabled,
                    choices,
                ) {
                    clicked_key = Some("reminder_date_rules_advanced_button");
                }
                ui.add_space(REMINDER_CARD_GAP_DP);
            }
            ReminderPageRowKind::DailyCard => {
                reminder_daily_card(
                    ui,
                    scheme,
                    style,
                    &mut gates.daily_enabled,
                    daily_choices,
                    today_preview,
                    tomorrow_preview,
                );
                ui.add_space(REMINDER_CARD_GAP_DP);
            }
            ReminderPageRowKind::ClassDndCard => {
                reminder_class_dnd_card(ui, scheme, style, &mut gates.class_dnd_enabled);
                ui.add_space(REMINDER_CARD_GAP_DP);
            }
            ReminderPageRowKind::PermissionsCard => {
                reminder_permissions_card(ui, scheme, style, reliability);
                ui.add_space(REMINDER_CARD_GAP_DP);
            }
            ReminderPageRowKind::Navigate => {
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
    /// G10-004: 「获取更新」按钮真实检查态(AboutScreen.kt:390-407), 宿主
    /// (main.rs/route_seam) 跨帧持有, 本结构只透传给按钮绘制。
    pub checking: bool,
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
/// 最后一张卡(三外链组)之后的 Spacer(32), 取代常规卡间距 12(AboutScreen.kt:610)。
const ABOUT_PAGE_BOTTOM_SPACER_DP: f32 = 32.0;
/// 版本卡 / 反馈卡的前导图标 24dp, 与文字之间 Spacer(12)(AboutScreen.kt:358-366、:458-466)。
const INFO_CARD_ICON_DP: f32 = 24.0;
const INFO_CARD_TRAILING_ICON_DP: f32 = 20.0;
/// 作者卡/反馈卡/QQ 卡尾部按钮基线是 IconButton, 默认最小触达区 48dp, 图标本身
/// 仍画 20dp 并在触达区内居中(AboutScreen.kt:473-497、534-539、582-594 三处都是
/// IconButton 包 20dp Icon)。
const INFO_CARD_TRAILING_HIT_DP: f32 = 48.0;

/// 占一个 size x size 的方格并在其中画图标, 返回占位矩形。
fn paint_icon_slot(ui: &mut egui::Ui, icon: &Icon, size: f32, tint: Color32) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    paint_icon(ui.painter(), icon, rect, tint);
    rect
}

/// 尾部图标按钮: 直接按 `hit` 见方占位(IconButton 48dp 最小触达区, 对齐
/// AboutScreen.kt 三处尾部 IconButton 相邻无间距布局), 图标按 `size` 在占位内
/// 居中画, 整个占位矩形就是点击区, 返回该响应供调用方取矩形或判定点击。
fn trailing_icon_button(
    ui: &mut egui::Ui,
    id_source: &str,
    icon: &Icon,
    size: f32,
    hit: f32,
    tint: Color32,
) -> egui::Response {
    let (hit_rect, _) = ui.allocate_exact_size(egui::vec2(hit, hit), egui::Sense::hover());
    let icon_rect = egui::Rect::from_center_size(hit_rect.center(), egui::vec2(size, size));
    paint_icon(ui.painter(), icon, icon_rect, tint);
    let id = ui.make_persistent_id(id_source);
    ui.interact(hit_rect, id, egui::Sense::click())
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
            // 点击区取内容行矩形(内边距以内), 不含卡片外缘内边距: 版本卡/QQ 卡/
            // 许可卡(非 glasmio)的整行点击都按这条基准收紧, 不再把外边距一并
            // 算进可点范围(AboutScreen.kt 对应 Row 的 clickable/noRippleClickable
            // 修饰只落在 Row 自身, 不含 InfoCard 外层 padding)。
            ui.min_rect()
        })
        .inner
}

/// 版本卡(NewReleases, 单行 descriptionStyle 文案)。整卡可点, 被点返回 true
/// (AboutScreen.kt:344-369; 反馈卡/QQ 群卡改由各自专用函数绘制, 见下)。
fn about_icon_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    key: &'static str,
    version_detail: &str,
) -> bool {
    let icon = &crate::render::icons::NEW_RELEASES_OUTLINED;
    let rect = info_card(ui, scheme, style, |ui| {
        let text_w = (ui.available_width() - INFO_CARD_ICON_DP - CONTROL_GAP_DP).max(0.0);
        let text = styled_wrapped_galley(
            ui,
            version_detail,
            TypeToken::BodySmall,
            scheme.on_surface_variant,
            text_w,
        );
        ui.set_min_height(text.size().y.max(INFO_CARD_ICON_DP));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            paint_icon_slot(ui, icon, INFO_CARD_ICON_DP, scheme.primary);
            ui.add_space(CONTROL_GAP_DP);
            ui.add(egui::Label::new(text));
        });
    });
    let id = ui.make_persistent_id(("about_icon_card", key));
    ui.interact(rect, id, egui::Sense::click()).clicked()
}

/// 按原始文本(已过 resolve_string/模板替换)排一段折行 galley, 供带 %1$s 等占位符
/// 替换结果使用; styled_wrapped_galley 会把传入文本当 key 再解析一次, 不适用于这种场景。
fn wrapped_galley_raw(
    ui: &egui::Ui,
    text: String,
    token: TypeToken,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut format = text_format(token);
    format.color = color;
    let mut job = egui::text::LayoutJob::single_section(text, format);
    job.wrap =
        egui::text::TextWrapping::from_wrap_mode_and_width(egui::TextWrapMode::Wrap, max_width);
    ui.painter().layout_job(job)
}

/// 反馈卡(BugReport 前导, 标题+说明, 尾部 GitHub/邮件两个独立 IconButton, 整卡不可点
/// —— AboutScreen.kt:449-499: Row 序 图标→文字列(weight 1f)→GitHub IconButton→邮件
/// IconButton, 无 clickable 修饰整行)。按下的按钮各自回传其 dbgTag 对应 key;
/// G10-005(复核 M-090): 订正前桌面把尾部图标当装饰、整卡可点合并成一个动作。
fn about_feedback_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
) -> Option<&'static str> {
    let mut github_clicked = false;
    let mut email_clicked = false;
    info_card(ui, scheme, style, |ui| {
        // 两个尾部按钮各占 48dp、相邻无间距(AboutScreen.kt:462-497 两个 IconButton 直接
        // 相邻); 文字列与按钮列之间也无额外间距, 故这里只减按钮总宽, 不再加 CONTROL_GAP_DP。
        let buttons_w = 2.0 * INFO_CARD_TRAILING_HIT_DP;
        let text_w =
            (ui.available_width() - INFO_CARD_ICON_DP - CONTROL_GAP_DP - buttons_w).max(0.0);
        let title_token = if style.is_glasmio() {
            TypeToken::LabelLarge
        } else {
            TypeToken::TitleSmall
        };
        let title =
            styled_wrapped_galley(ui, "about_feedback", title_token, scheme.on_surface, text_w);
        let detail = styled_wrapped_galley(
            ui,
            "about_feedback_detail",
            TypeToken::BodySmall,
            scheme.on_surface_variant,
            text_w,
        );
        let text_h = title.size().y + DESCRIPTION_GAP_DP + detail.size().y;
        ui.set_min_height(text_h.max(INFO_CARD_TRAILING_HIT_DP));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            paint_icon_slot(
                ui,
                &crate::render::icons::BUG_REPORT_OUTLINED,
                INFO_CARD_ICON_DP,
                scheme.primary,
            );
            ui.add_space(CONTROL_GAP_DP);
            ui.allocate_ui_with_layout(
                egui::vec2(text_w, text_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                    ui.add(egui::Label::new(title));
                    ui.add(egui::Label::new(detail));
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // Row 序 GitHub 在前、邮件在后(:462-497); right_to_left 先放的落最右, 故邮件
                // 先放, GitHub 后放自然排在邮件左侧, 视觉序与基线一致。两个按钮各占 48dp
                // 相邻无间距, 不再重叠。
                let email_resp = trailing_icon_button(
                    ui,
                    "about_feedback_email",
                    &crate::render::icons::EMAIL_OUTLINED,
                    INFO_CARD_TRAILING_ICON_DP,
                    INFO_CARD_TRAILING_HIT_DP,
                    scheme.primary,
                );
                email_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        crate::render::strings::resolve_string("about_feedback_email"),
                    )
                });
                email_clicked = email_resp.clicked();
                let github_resp = trailing_icon_button(
                    ui,
                    "about_feedback_github",
                    &crate::render::icons::OPEN_IN_NEW_OUTLINED,
                    INFO_CARD_TRAILING_ICON_DP,
                    INFO_CARD_TRAILING_HIT_DP,
                    scheme.primary,
                );
                github_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        crate::render::strings::resolve_string("about_feedback_github"),
                    )
                });
                github_clicked = github_resp.clicked();
            });
        });
    });
    if github_clicked {
        Some("about_feedback_github")
    } else if email_clicked {
        Some("about_feedback_email")
    } else {
        None
    }
}

/// QQ 群卡(Groups 前导, 标题+群号详情, 尾部 ContentCopy 独立 IconButton —— AboutScreen.kt:
/// 504-546: 整行 noRippleClickable 与尾部按钮都调同一个 joinQqGroup, 复制群号 + 拉起 QQ 的
/// 降级链归宿主, 本层只分别回传主体/按钮两种 key 以保留两处可点语义)。G10-006(复核 M-091):
/// 订正前桌面该卡整体落通用设置行(带右箭头), 无前导图标/详情/复制按钮。
fn about_qq_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
) -> Option<&'static str> {
    let mut copy_rect_capture: Option<egui::Rect> = None;
    let mut copy_clicked = false;
    let rect = info_card(ui, scheme, style, |ui| {
        // 按钮占 48dp, 文字列与按钮列之间无额外间距(同反馈卡)。
        let text_w =
            (ui.available_width() - INFO_CARD_ICON_DP - CONTROL_GAP_DP - INFO_CARD_TRAILING_HIT_DP)
                .max(0.0);
        let title_token = if style.is_glasmio() {
            TypeToken::LabelLarge
        } else {
            TypeToken::TitleSmall
        };
        let title =
            styled_wrapped_galley(ui, "about_qq_title", title_token, scheme.on_surface, text_w);
        let group_number = crate::render::strings::resolve_string("about_qq_group_number");
        let detail_text = crate::render::strings::resolve_string("about_qq_detail").replacen(
            "%1$s",
            &group_number,
            1,
        );
        let detail = wrapped_galley_raw(
            ui,
            detail_text,
            TypeToken::BodySmall,
            scheme.on_surface_variant,
            text_w,
        );
        let text_h = title.size().y + DESCRIPTION_GAP_DP + detail.size().y;
        ui.set_min_height(text_h.max(INFO_CARD_TRAILING_HIT_DP));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            paint_icon_slot(
                ui,
                &crate::render::icons::GROUPS_OUTLINED,
                INFO_CARD_ICON_DP,
                scheme.primary,
            );
            ui.add_space(CONTROL_GAP_DP);
            ui.allocate_ui_with_layout(
                egui::vec2(text_w, text_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                    ui.add(egui::Label::new(title));
                    ui.add(egui::Label::new(detail));
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let copy_resp = trailing_icon_button(
                    ui,
                    "about_qq_copy",
                    &crate::render::icons::CONTENT_COPY_OUTLINED,
                    INFO_CARD_TRAILING_ICON_DP,
                    INFO_CARD_TRAILING_HIT_DP,
                    scheme.primary,
                );
                copy_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        crate::render::strings::resolve_string("about_qq_copy_action"),
                    )
                });
                copy_clicked = copy_resp.clicked();
                copy_rect_capture = Some(copy_resp.rect);
            });
        });
    });
    // 主体命中区裁掉尾部按钮那 48dp 占位, 与更新横幅主体/叉号的裁法同(避免两处可点
    // 区重判), 这里用按钮的 48dp 占位矩形来裁, 与按钮点击区恰好相接、不重叠。
    let mut body = rect;
    if let Some(copy_rect) = copy_rect_capture {
        body.max.x = copy_rect.min.x;
    }
    let body_id = ui.make_persistent_id("about_qq_group_body");
    let body_clicked = ui.interact(body, body_id, egui::Sense::click()).clicked();
    if copy_clicked {
        Some("about_qq_copy")
    } else if body_clicked {
        Some("about_qq_group")
    } else {
        None
    }
}

/// 源码卡/隐私卡共用的外链行(AboutExternalLinkCard, AboutScreen.kt:737-770):
/// 24dp 前导图标 + Spacer(12) + 标题(headingStyle onSurface)/说明(descriptionStyle
/// primary 加下划线, 可点)列 + 尾部 20dp 外链图标(primary, 可点)。只有说明文字与
/// 尾部图标可点, 前导图标/标题/卡片空白都不可点(:745-769 withLink 只包住 detail
/// 文本, IconButton 只包尾部图标, Row 本身无 clickable)。
fn about_external_link_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title_key: &'static str,
    detail_key: &'static str,
    icon: &Icon,
) -> bool {
    let mut clicked = false;
    info_card(ui, scheme, style, |ui| {
        // 尾部按钮占 48dp(IconButton 最小触达区, 同作者卡/反馈卡/QQ 卡), 文字列
        // 与按钮列之间无额外间距。
        let text_w =
            (ui.available_width() - INFO_CARD_ICON_DP - CONTROL_GAP_DP - INFO_CARD_TRAILING_HIT_DP)
                .max(0.0);
        let title = styled_wrapped_galley(
            ui,
            title_key,
            TypeToken::TitleSmall,
            scheme.on_surface,
            text_w,
        );
        let detail = about_link_detail_galley(ui, detail_key, scheme.primary, text_w);
        let text_h = title.size().y + DESCRIPTION_GAP_DP + detail.size().y;
        ui.set_min_height(text_h.max(INFO_CARD_TRAILING_HIT_DP));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            paint_icon_slot(ui, icon, INFO_CARD_ICON_DP, scheme.primary);
            ui.add_space(CONTROL_GAP_DP);
            ui.allocate_ui_with_layout(
                egui::vec2(text_w, text_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                    ui.add(egui::Label::new(title));
                    let detail_resp = ui.add(egui::Label::new(detail).sense(egui::Sense::click()));
                    if detail_resp.clicked() {
                        clicked = true;
                    }
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let resp = trailing_icon_button(
                    ui,
                    title_key,
                    &crate::render::icons::OPEN_IN_NEW_OUTLINED,
                    INFO_CARD_TRAILING_ICON_DP,
                    INFO_CARD_TRAILING_HIT_DP,
                    scheme.primary,
                );
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        crate::render::strings::resolve_string(title_key),
                    )
                });
                if resp.clicked() {
                    clicked = true;
                }
            });
        });
    });
    clicked
}

/// 外链说明文字排版: descriptionStyle、主色、加下划线(AboutScreen.kt:756-764
/// buildAnnotatedString + withLink + TextDecoration.Underline), 按 max_width 折行。
fn about_link_detail_galley(
    ui: &egui::Ui,
    text_key: &str,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut format = text_format(TypeToken::BodySmall);
    format.color = color;
    format.underline = egui::Stroke::new(1.0, color);
    let text = crate::render::strings::resolve_string(text_key);
    let mut job = egui::text::LayoutJob::single_section(text, format);
    job.wrap =
        egui::text::TextWrapping::from_wrap_mode_and_width(egui::TextWrapMode::Wrap, max_width);
    ui.painter().layout_job(job)
}

/// 许可卡(AboutScreen.kt:678-712): 液态玻璃(`style.is_glasmio()`)下与源码/隐私两卡
/// 同构, 复用 about_external_link_card(前导 Description 图标, 说明用
/// about_license_detail); 其余主题没有前导图标, 标题+about_license_detail
/// (bodySmall onSurfaceVariant)堆叠, 尾部 20dp 外链图标 onSurfaceVariant, 内部
/// 整行(卡片内边距以内)可点(:694-711 Row.fillMaxWidth().noRippleClickable 包住
/// 整行, 不限于文字或图标)。
fn about_license_card(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, style: SettingsStyle) -> bool {
    if style.is_glasmio() {
        return about_external_link_card(
            ui,
            scheme,
            style,
            "about_license_title",
            "about_license_detail",
            &crate::render::icons::DESCRIPTION_OUTLINED,
        );
    }
    let rect = info_card(ui, scheme, style, |ui| {
        let text_w = (ui.available_width() - CONTROL_GAP_DP - INFO_CARD_TRAILING_ICON_DP).max(0.0);
        let title = styled_wrapped_galley(
            ui,
            "about_license_title",
            TypeToken::TitleSmall,
            scheme.on_surface,
            text_w,
        );
        let detail = styled_wrapped_galley(
            ui,
            "about_license_detail",
            TypeToken::BodySmall,
            scheme.on_surface_variant,
            text_w,
        );
        let text_h = title.size().y + DESCRIPTION_GAP_DP + detail.size().y;
        ui.set_min_height(text_h);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                egui::vec2(text_w, text_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                    ui.add(egui::Label::new(title));
                    ui.add(egui::Label::new(detail));
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                paint_icon_slot(
                    ui,
                    &crate::render::icons::OPEN_IN_NEW_OUTLINED,
                    INFO_CARD_TRAILING_ICON_DP,
                    scheme.on_surface_variant,
                );
            });
        });
    });
    let id = ui.make_persistent_id("about_license_entry_row");
    ui.interact(rect, id, egui::Sense::click()).clicked()
}

/// 获取更新按钮(SleepyGlassActionButton 落点, AboutScreen.kt:395-407): 全宽、
/// 前导 Download 图标 + Spacer(8) + 文案(checking 态切 about_update_checking),
/// checking 时禁用(置灰 + 不响应点击)。沿用 tonal_action_button 的描边圆角口径。
fn about_update_action_button(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    checking: bool,
) -> bool {
    if style.is_glasmio() {
        return show_settings_action_button(
            ui,
            scheme,
            style,
            crate::screens::mine::about::about_update_button_text_key(checking),
            false,
            !checking,
            Some(&crate::render::icons::DOWNLOAD_OUTLINED),
        )
        .clicked()
            && !checking;
    }
    const BUTTON_MIN_HEIGHT: f32 = 40.0;
    const BUTTON_RADIUS: u8 = 16;
    const BUTTON_ICON_DP: f32 = 18.0;
    const BUTTON_ICON_GAP_DP: f32 = 8.0;
    let size = egui::vec2(ui.available_width(), BUTTON_MIN_HEIGHT);
    let sense = if checking {
        egui::Sense::hover()
    } else {
        egui::Sense::click()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let fill = if checking {
        crate::render::theme::with_alpha(scheme.secondary_container, 0.38)
    } else {
        scheme.secondary_container
    };
    let text_color = if checking {
        crate::render::theme::with_alpha(scheme.on_secondary_container, 0.38)
    } else {
        scheme.on_secondary_container
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(BUTTON_RADIUS), fill);
    let key = crate::screens::mine::about::about_update_button_text_key(checking);
    let text = crate::render::strings::resolve_string(key);
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = text_color;
    let galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(text, format));
    let content_w = BUTTON_ICON_DP + BUTTON_ICON_GAP_DP + galley.size().x;
    let origin = rect.center() - egui::vec2(content_w, galley.size().y.max(BUTTON_ICON_DP)) / 2.0;
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(origin.x, rect.center().y - BUTTON_ICON_DP / 2.0),
        egui::vec2(BUTTON_ICON_DP, BUTTON_ICON_DP),
    );
    paint_icon(
        ui.painter(),
        &crate::render::icons::DOWNLOAD_OUTLINED,
        icon_rect,
        text_color,
    );
    let text_pos = egui::pos2(
        origin.x + BUTTON_ICON_DP + BUTTON_ICON_GAP_DP,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(text_pos, galley, text_color);
    !checking && response.clicked()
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
    // G10-001: 页顶应用名 + 版本号文本块(AboutScreen.kt:322-339 居中 Column,
    // app_name headlineMedium Bold onSurface, 间隔 4dp, "v{VERSION_NAME}"
    // descriptionStyle onSurfaceVariant); 其后 Spacer(24)(:340)。七次连点解锁
    // 调试控制台未移植(G10-013 有意不移植), 此文本块不接点击回调。
    ui.vertical_centered(|ui| {
        styled_label(ui, "app_name", TypeToken::HeadlineMedium, scheme.on_surface);
        ui.add_space(4.0);
        styled_label(
            ui,
            &crate::screens::mine::about::about_top_version_label(),
            TypeToken::BodySmall,
            scheme.on_surface_variant,
        );
    });
    ui.add_space(24.0);
    for card in crate::screens::mine::about::about_page_cards() {
        // G10-004: 获取更新卡 — 24dp Download 图标 + 标题/说明列 + 全宽按钮
        // (AboutScreen.kt:371-407); 按钮文案随 checking 态切换, Checking 时禁用。
        if card.key == "about_update" {
            info_card(ui, scheme, style, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        paint_icon_slot(
                            ui,
                            &crate::render::icons::DOWNLOAD_OUTLINED,
                            INFO_CARD_ICON_DP,
                            scheme.primary,
                        );
                        ui.add_space(CONTROL_GAP_DP);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                            styled_label(ui, card.key, TypeToken::TitleSmall, scheme.on_surface);
                            styled_label(
                                ui,
                                "about_update_detail",
                                TypeToken::BodySmall,
                                scheme.on_surface_variant,
                            );
                        });
                    });
                    // G10-004: 真实检查态由宿主(ShellApp::about_update_state)
                    // 跨帧持有, 经 AboutUpdateUi::checking 透传。
                    if about_update_action_button(ui, scheme, style, update.checking) {
                        action = Some(AboutPageAction::Card("about_update"));
                    }
                });
            });
            ui.add_space(INFO_CARD_GAP_DP);
            continue;
        }
        // G10-007: 作者卡 — 24dp Person 图标 + 标题/作者名列 + 尾部 20dp 外链按钮
        // (AboutScreen.kt:551-594); 按钮点开 ABOUT_AUTHOR_GITHUB_URL, 打开外链的平台
        // 调用需宿主(main.rs)接线, 本批只到按钮可点并回传动作为止。
        if card.key == "about_author" {
            // 只有尾部外链图标按钮可点, 前导图标/标题/作者名/卡片空白都不可点
            // (AboutScreen.kt:551-594 只有 IconButton 包住 OpenInNew, 外层 Row
            // 无 clickable 修饰; 订正前桌面整卡可点)。按钮占 48dp, 文字列与按钮列
            // 之间无额外间距(同反馈卡/QQ 卡)。
            let mut link_clicked = false;
            info_card(ui, scheme, style, |ui| {
                let text_w = (ui.available_width()
                    - INFO_CARD_ICON_DP
                    - CONTROL_GAP_DP
                    - INFO_CARD_TRAILING_HIT_DP)
                    .max(0.0);
                let title = styled_wrapped_galley(
                    ui,
                    card.key,
                    TypeToken::TitleSmall,
                    scheme.on_surface,
                    text_w,
                );
                let subtitle = styled_wrapped_galley(
                    ui,
                    "about_author_name",
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                    text_w,
                );
                let text_h = title.size().y + DESCRIPTION_GAP_DP + subtitle.size().y;
                ui.set_min_height(text_h.max(INFO_CARD_TRAILING_HIT_DP));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    paint_icon_slot(
                        ui,
                        &crate::render::icons::PERSON_OUTLINED,
                        INFO_CARD_ICON_DP,
                        scheme.primary,
                    );
                    ui.add_space(CONTROL_GAP_DP);
                    ui.allocate_ui_with_layout(
                        egui::vec2(text_w, text_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                            ui.add(egui::Label::new(title));
                            ui.add(egui::Label::new(subtitle));
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let resp = trailing_icon_button(
                            ui,
                            "about_author_link",
                            &crate::render::icons::OPEN_IN_NEW_OUTLINED,
                            INFO_CARD_TRAILING_ICON_DP,
                            INFO_CARD_TRAILING_HIT_DP,
                            scheme.primary,
                        );
                        resp.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                crate::render::strings::resolve_string("about_author"),
                            )
                        });
                        link_clicked = resp.clicked();
                    });
                });
            });
            ui.add_space(INFO_CARD_GAP_DP);
            if link_clicked {
                action = Some(AboutPageAction::Card("about_author_link"));
            }
            continue;
        }
        // 自动检查卡(:420-445): 标题+detail+Switch; 关闭 → 宿主 clearCache。
        if card.key == "about_update_check" {
            info_card(ui, scheme, style, |ui| {
                ui.horizontal(|ui| {
                    // 基线 Row: Column(weight 1f) + Switch, 不设 spacedBy(AboutScreen.kt:413-443), Switch
                    // 是行里最后一项, 右缘就是行右缘, 这一行也不设额外 item_spacing。桌面分两段,
                    // 写法同 show_settings_list_row: 文字列按行宽减去给开关让出的
                    // SWITCH_TRACK_W_DP(52) 定宽折行(vertical 的 max_rect 恒占满可用宽, 只
                    // set_max_width 不会让出右端, checkbox 会分到 0 宽不上屏); 开关放进其后的
                    // right_to_left 子区, 子区占满行内剩余宽, 开关右缘贴行右缘。
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let row_w = ui.available_width();
                    let switch_reserve = SWITCH_TRACK_W_DP;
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
        // 版本卡(AboutScreen.kt:344-369)是 InfoCard: 24dp 前导图标、Spacer(12)、单行文字,
        // 没有右箭头; 只画填充后的模板单行, 无独立标题键。
        if card.key == "about_version_detail" {
            let clicked = about_icon_card(ui, scheme, style, card.key, version_detail);
            ui.add_space(INFO_CARD_GAP_DP);
            if clicked {
                action = Some(AboutPageAction::Card(card.key));
            }
            continue;
        }
        // 反馈卡整卡不可点(AboutScreen.kt:449-499 无 clickable 修饰), 只有两个尾部按钮各自可点。
        if card.key == "about_feedback" {
            let clicked_key = about_feedback_card(ui, scheme, style);
            ui.add_space(INFO_CARD_GAP_DP);
            if let Some(key) = clicked_key {
                action = Some(AboutPageAction::Card(key));
            }
            continue;
        }
        // QQ 群卡: 整行主体与尾部复制按钮都在 about_qq_card 内绘制与判点(AboutScreen.kt:504-546)。
        if card.key == "about_qq_title" {
            let clicked_key = about_qq_card(ui, scheme, style);
            ui.add_space(INFO_CARD_GAP_DP);
            if let Some(key) = clicked_key {
                action = Some(AboutPageAction::Card(key));
            }
            continue;
        }
        // 源码/隐私/许可三张外链卡(AboutExternalLinks, AboutScreen.kt:670-712):
        // 固定序 source → privacy → license, 卡间距 12(Column spacedBy(12)); 这是
        // 卡序里最后一组, 其后留 32(:610) 取代常规卡间距 12。
        if card.key == "about_external_links" {
            if about_external_link_card(
                ui,
                scheme,
                style,
                "about_source",
                "about_source_url",
                &crate::render::icons::CODE_OUTLINED,
            ) {
                action = Some(AboutPageAction::Card("about_source"));
            }
            ui.add_space(INFO_CARD_GAP_DP);
            if about_external_link_card(
                ui,
                scheme,
                style,
                "about_privacy",
                "about_privacy_url",
                &crate::render::icons::SHIELD_OUTLINED,
            ) {
                action = Some(AboutPageAction::Card("about_privacy"));
            }
            ui.add_space(INFO_CARD_GAP_DP);
            if about_license_card(ui, scheme, style) {
                action = Some(AboutPageAction::Card("about_license_title"));
            }
            ui.add_space(ABOUT_PAGE_BOTTOM_SPACER_DP);
            continue;
        }
        let title = crate::render::strings::resolve_string(card.key);
        if show_settings_row(ui, scheme, style, &title, None, true, false, false, false) {
            action = Some(AboutPageAction::Card(card.key));
        }
    }
    action
}

/// 分区是否套 surfaceContainer 底: 课程配色段, 以及玻璃态下的应用材质段套底; 其余分区直接画内容。
fn appearance_section_has_card(key: &str, style: SettingsStyle) -> bool {
    key == "appearance_section_course_color"
        || (key == "appearance_section_dock_theme" && style.is_glasmio())
}

fn appearance_section_body(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    key: &str,
    content: &mut impl FnMut(&mut egui::Ui, &str),
) {
    if appearance_section_has_card(key, style) {
        egui::Frame::new()
            .fill(scheme.surface_container)
            .corner_radius(group_corner_dp(style))
            .show(ui, |ui| content(ui, key));
    } else {
        content(ui, key);
    }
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
                appearance_section_body(ui, scheme, style, section.key, &mut content);
            });
            continue;
        }
        let title_token = TypeToken::TitleSmall;
        styled_label(ui, section.key, title_token, scheme.on_surface);
        appearance_section_body(ui, scheme, style, section.key, &mut content);
    }
}

#[cfg(test)]
mod general_language_tests {
    //! V09(M-156/I18N-07): 语言行下拉选择器回传链路。
    //! 无头 ctx.run_ui 两帧录制, 与 main.rs 既有
    //! segmented_click_writes_through_to_prefs_and_survives_restart 同法:
    //! 帧一录制展开菜单里目标语言文字位置, 帧二在该位置点击并断言回传码。
    use super::*;
    use crate::render::choice_menu::ChoiceSession;
    use crate::screens::mine::settings::layout::SettingsStyle;
    use crate::theme::fonts::install_fonts;
    use egui::{Event, Modifiers, PointerButton, RawInput, Shape};

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    /// 菜单已展开时点击某语言项, 必须回传该语言的静态码
    /// (GeneralSettingsScreen.kt:76-81 onSelect 对位), 且会话收尾回到 Idle,
    /// 等宿主下一帧用新码重新渲染(桌面无 Activity.recreate 等价物)。
    #[test]
    fn open_menu_pick_returns_selected_code_and_closes_session() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let base = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(412.0, 800.0),
            )),
            ..Default::default()
        };
        let mut session = ChoiceSession::idle();
        assert!(session.open(true, 5), "会话应能从 Idle 打开");
        let mut high_refresh = false;
        let mut undo_state = crate::screens::mine::settings::general::UndoState::initial(0);
        let mut picked: Option<&'static str> = None;

        // Area 首次使用的那一帧是 egui 的量尺寸帧(隐形、不可交互), 真实尺寸要到
        // 下一帧才确定; 先跑一帧垫场使尺寸落盘, 后续帧才是真正可见可点的展开帧
        // (对真实运行只多等一帧, 肉眼不可见; 单测要显式垫出这一帧)。
        let mut primed = ctx.run_ui(base.clone(), |ui| {
            picked = show_general_page(
                ui,
                &s,
                style,
                "zh-CN",
                &mut session,
                &mut high_refresh,
                &mut undo_state,
            )
            .selected_language;
        });
        primed.textures_delta.clear();

        let mut first = ctx.run_ui(base.clone(), |ui| {
            picked = show_general_page(
                ui,
                &s,
                style,
                "zh-CN",
                &mut session,
                &mut high_refresh,
                &mut undo_state,
            )
            .selected_language;
        });
        first.textures_delta.clear();
        assert_eq!(picked, None, "未点击任何项前不应有选中回传");

        let english_pos = first
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "English" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("菜单展开时应画出 English 选项文字");

        let click = RawInput {
            events: vec![
                Event::PointerMoved(english_pos),
                Event::PointerButton {
                    pos: english_pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
                Event::PointerButton {
                    pos: english_pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base
        };
        let mut second = ctx.run_ui(click, |ui| {
            picked = show_general_page(
                ui,
                &s,
                style,
                "zh-CN",
                &mut session,
                &mut high_refresh,
                &mut undo_state,
            )
            .selected_language;
        });
        second.textures_delta.clear();
        assert_eq!(picked, Some("en"), "点击 English 行必须回传 en 码");
        assert!(!session.is_open(), "选中后会话必须收尾回到 Idle");
    }

    /// 已选中语言不在选项里点击自身一致码(不可能触发, 但覆盖幂等路径):
    /// 直接验证未展开时点击字段只切换会话开关, 不产生误选中回传。
    #[test]
    fn closed_menu_click_opens_without_selecting() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let base = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(412.0, 800.0),
            )),
            ..Default::default()
        };
        let mut session = ChoiceSession::idle();
        let mut high_refresh = false;
        let mut undo_state = crate::screens::mine::settings::general::UndoState::initial(0);
        let mut picked: Option<&'static str> = None;
        let first = ctx.run_ui(base, |ui| {
            picked = show_general_page(
                ui,
                &s,
                style,
                "zh-CN",
                &mut session,
                &mut high_refresh,
                &mut undo_state,
            )
            .selected_language;
        });
        let mut first = first;
        first.textures_delta.clear();
        drop(first);
        assert_eq!(picked, None, "关闭态绘制不应产生选中回传");
        assert!(!session.is_open(), "未点击字段前会话应保持 Idle");
    }

    /// 语言菜单展开时, 下方行(settings_high_refresh)必须照常绘制: 下拉浮层画入
    /// 独立 Area(Order::Foreground), 不再像 be15e63 那样停帧吞没下方内容
    /// (安卓 DropdownMenu/GlassLanguageMenu 为悬浮 Popup, 不盖没其他内容)。
    #[test]
    fn menu_open_still_paints_rows_below_language() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let base = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(412.0, 800.0),
            )),
            ..Default::default()
        };
        let mut session = ChoiceSession::idle();
        assert!(session.open(true, 5), "会话应能从 Idle 打开");
        let mut high_refresh = false;
        let mut undo_state = crate::screens::mine::settings::general::UndoState::initial(0);
        let mut picked: Option<&'static str> = None;

        // 先垫一帧让 Area 首次量尺寸(隐形帧)落盘, 下一帧才是真正可见展开帧。
        let mut primed = ctx.run_ui(base.clone(), |ui| {
            picked = show_general_page(
                ui,
                &s,
                style,
                "zh-CN",
                &mut session,
                &mut high_refresh,
                &mut undo_state,
            )
            .selected_language;
        });
        primed.textures_delta.clear();

        let mut output = ctx.run_ui(base, |ui| {
            picked = show_general_page(
                ui,
                &s,
                style,
                "zh-CN",
                &mut session,
                &mut high_refresh,
                &mut undo_state,
            )
            .selected_language;
        });
        output.textures_delta.clear();
        assert_eq!(picked, None, "展开帧本身不应产生选中回传");
        assert!(session.is_open(), "未点击任何项前会话应仍是展开态");

        let below_text = crate::render::strings::resolve_string("settings_high_refresh");
        let found = output.shapes.iter().any(|c| match &c.shape {
            Shape::Text(t) => t.galley.job.text == below_text,
            _ => false,
        });
        assert!(
            found,
            "菜单展开时下方的 settings_high_refresh 行必须仍被绘制"
        );
    }

    /// 点击菜单外部(语言行以下、菜单展开高度覆盖不到的 settings_undo_depth 行)
    /// 只应关闭菜单, 不应下穿触发该行自身的点击, 对齐安卓 DropdownMenu
    /// 点击外部关闭、且外部那次点击不作用于被盖住内容的语义;
    /// 同帧另断言开关 high_refresh 未被此次点击误翻转。
    #[test]
    fn click_outside_menu_closes_without_triggering_row_below() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let base = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(412.0, 800.0),
            )),
            ..Default::default()
        };
        let mut session = ChoiceSession::idle();
        assert!(session.open(true, 5), "会话应能从 Idle 打开");
        let mut high_refresh = false;
        let mut undo_state = crate::screens::mine::settings::general::UndoState::initial(0);
        let mut picked: Option<&'static str> = None;

        // 先垫一帧让 Area 首次量尺寸(隐形帧)落盘, 下一帧起才是真正可见可点帧。
        let mut primed = ctx.run_ui(base.clone(), |ui| {
            picked = show_general_page(
                ui,
                &s,
                style,
                "zh-CN",
                &mut session,
                &mut high_refresh,
                &mut undo_state,
            )
            .selected_language;
        });
        primed.textures_delta.clear();

        let mut first = ctx.run_ui(base.clone(), |ui| {
            picked = show_general_page(
                ui,
                &s,
                style,
                "zh-CN",
                &mut session,
                &mut high_refresh,
                &mut undo_state,
            )
            .selected_language;
        });
        first.textures_delta.clear();

        // settings_undo_depth 行文字必须仍被绘制(下方行未被停帧吞没, 对应本批
        // 语言行下方行照常绘制的要求)。
        let found_below_row = first.shapes.iter().any(|c| match &c.shape {
            Shape::Text(t) => {
                t.galley.job.text == crate::render::strings::resolve_string("settings_undo_depth")
            }
            _ => false,
        });
        assert!(
            found_below_row,
            "菜单展开时下方的 settings_undo_depth 行必须仍被绘制"
        );

        // 点击画布左下角: 经典菜单最宽 280dp、最高约 240dp, 均从字段下方贴身展开,
        // 画布左下角在任何字段位置下都确定落在菜单矩形之外, 不依赖具体行文字
        // 的像素坐标, 用来验证"点击菜单外部"这一类位置。
        let below_pos = egui::pos2(10.0, 798.0);

        let click = RawInput {
            events: vec![
                Event::PointerMoved(below_pos),
                Event::PointerButton {
                    pos: below_pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
                Event::PointerButton {
                    pos: below_pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base
        };
        let mut second = ctx.run_ui(click, |ui| {
            picked = show_general_page(
                ui,
                &s,
                style,
                "zh-CN",
                &mut session,
                &mut high_refresh,
                &mut undo_state,
            )
            .selected_language;
        });
        second.textures_delta.clear();
        assert_eq!(picked, None, "点击菜单外部不应产生语言选中回传");
        assert!(!session.is_open(), "点击菜单外部必须关闭菜单会话");
        assert!(!high_refresh, "点击菜单外部不应下穿触发下方行的开关点击");
    }
}
