//! 最小 egui 接线(编译验证层, 本机禁 GUI/GPU/窗口执行)。
//! 只把本批纯决策模型接到 egui 控件面: 行/按钮/开关的排布与动作回传;
//! 文案一律走资源键占位(壳层注入翻译), 平台窗口壳(eframe viewport 创建/
//! 置顶/穿透)归 desktop 批, 本文件不创建任何窗口, 不跑渲染循环。
//! 决策唯一真源 = 本目录 management/gallery/edit/settings/create 五模块,
//! 本文件零第二份逻辑。
//! 义务5 升级: 占位 label 全部换真实绘制(卡片框/行高/选中态/开关/滑杆),
//! 布局常量对照基线 Composable:
//! - WidgetManagementScreen.kt:107-118 单分组列表, 行 = 标题 + 副标题两行,
//!   index>0 顶部分隔线;
//! - WidgetGalleryScreen.kt:82 两列 + :312/:333 卡框比例 row_box_aspect_ratios,
//!   卡内 = 变体名 + 预览占位(资源图未移植, 记 CI 金像/资源批);
//! - WidgetEditScreen 各分区: Schedule 单选行 / Alias 单选行 / Compact 单选行 /
//!   Scroll 开关 + 确认流 / Appearance 透明度滑杆与色板;
//! - 行为设置行: 标题 + 右侧开关(置顶/穿透/锁定位, desktop 新增标记不额外绘制)。

use crate::screens::widgets::create::{CreateRequest, PinOutcome};
use crate::screens::widgets::edit::{
    build_alias_options, build_compact_options, build_schedule_options,
    build_scroll_toggle_decision, opacity_slider_change, reset_appearance, swatch_click,
    swatch_list, EditSection, EditState, ScrollToggleDecision,
};
use crate::screens::widgets::gallery::{
    card_enabled, gallery_click, GalleryClickOutcome, GalleryInteraction, GalleryRow,
    GALLERY_COLUMNS,
};
use crate::screens::widgets::management::{
    build_management_page, ManagementAction, ManagementRowKind,
};
use crate::screens::widgets::settings::{behavior_rows, BehaviorToggleKind, DesktopWidgetSettings};
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};
use crate::widgets::appearance::TodayWidgetAppearance;
use crate::widgets::forms::WidgetVariantInfo;
use crate::widgets::gallery::row_box_aspect_ratios;
use crate::widgets::geometry::{WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings};
use crate::widgets::management::PlacedWidgetItem;

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: egui::Color32) {
    let mut format = text_format(token);
    format.color = color;
    // P2-4: 资源键经单点解析出中文; 数据面文本原样透传。
    let text = crate::render::strings::resolve_string(text);
    ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
        text, format,
    )));
}

/// 单选行: 20dp 环 + 选中内点, 行高 48dp(基线 RadioButton 触控档)。
fn radio_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    label: &str,
    selected: bool,
    enabled: bool,
) -> bool {
    let height = 48.0f32;
    let desired = egui::vec2(ui.available_width(), height);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let center = egui::pos2(rect.left() + 20.0, rect.center().y);
        let color = if enabled {
            scheme.on_surface
        } else {
            scheme.on_surface.gamma_multiply(0.38)
        };
        ui.painter().circle_stroke(
            center,
            10.0,
            egui::Stroke::new(2.0, scheme.on_surface_variant),
        );
        if selected {
            ui.painter().circle_filled(center, 5.0, scheme.primary);
        }
        ui.painter().text(
            egui::pos2(rect.left() + 44.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            crate::render::strings::resolve_string(label),
            egui::FontId::proportional(14.0),
            color,
        );
    }
    enabled && resp.clicked()
}

/// 管理页接线: 整页重建 → 行控件; 返回本帧触发的动作(无动作 = None)。
pub fn show_management_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    items: Vec<PlacedWidgetItem>,
) -> ManagementAction {
    let page = build_management_page(items);
    let mut action = ManagementAction::None;
    ui.horizontal(|ui| {
        styled_label(
            ui,
            "widget_manage_title",
            TypeToken::TitleLarge,
            scheme.on_surface,
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new("+")
                        .frame(false)
                        .min_size(egui::vec2(48.0, 48.0)),
                )
                .clicked()
            {
                action = page.top_bar_action;
            }
        });
    });
    for row in &page.rows {
        if row.show_top_separator {
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter().hline(
                rect.x_range(),
                rect.center().y,
                egui::Stroke::new(1.0, scheme.outline_variant),
            );
        }
        match row.kind {
            ManagementRowKind::EmptyMessage => {
                styled_label(
                    ui,
                    row.title_res,
                    TypeToken::BodyMedium,
                    scheme.on_surface_variant,
                );
            }
            ManagementRowKind::EmptyGalleryButton => {
                if ui
                    .add(
                        egui::Button::new(crate::render::strings::resolve_string(row.title_res))
                            .fill(scheme.primary_container)
                            .min_size(egui::vec2(ui.available_width(), 48.0)),
                    )
                    .clicked()
                {
                    action = row.on_click;
                }
            }
            ManagementRowKind::PlacedRow => {
                let subtitle = row
                    .subtitle
                    .clone()
                    .or_else(|| row.subtitle_res.map(crate::render::strings::resolve_string))
                    .unwrap_or_default();
                let (rect, resp) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 68.0),
                    egui::Sense::click(),
                );
                if ui.is_rect_visible(rect) {
                    ui.painter()
                        .rect_filled(rect, 16.0f32, scheme.surface_container);
                    ui.painter().text(
                        egui::pos2(rect.left() + 16.0, rect.center().y - 10.0),
                        egui::Align2::LEFT_CENTER,
                        crate::render::strings::resolve_string(row.title_res),
                        egui::FontId::proportional(14.0),
                        scheme.on_surface,
                    );
                    ui.painter().text(
                        egui::pos2(rect.left() + 16.0, rect.center().y + 10.0),
                        egui::Align2::LEFT_CENTER,
                        &subtitle,
                        egui::FontId::proportional(12.0),
                        scheme.on_surface_variant,
                    );
                }
                if resp.clicked() {
                    action = row.on_click;
                }
            }
        }
    }
    action
}

/// 两列卡宽(间距 12dp, :305 spacedBy(12.dp))。
fn gallery_card_width(ui: &egui::Ui) -> f32 {
    (ui.available_width() - 12.0) / GALLERY_COLUMNS as f32
}

/// 卡框比例越界回落 1.2f(:312/:333/:473 if index in indices else 1.2f)。
pub fn ratio_at(ratios: &[f32], index: usize) -> f32 {
    ratios
        .get(index)
        .copied()
        .filter(|r| r.is_finite() && *r > 0.0)
        .unwrap_or(1.2)
}

/// 折叠卡尺寸: 比例取「主变体组序」行比例(基线 :244/:312)。
fn collapsed_card_size(ui: &egui::Ui, primary_ratios: &[f32], index: usize) -> egui::Vec2 {
    let width = gallery_card_width(ui);
    egui::vec2(width, width / ratio_at(primary_ratios, index))
}

/// 展开卡尺寸: 比例取组内 allVariants 行比例(基线 :435/:527)。
fn gallery_card_size(ui: &egui::Ui, variants: &[WidgetVariantInfo], index: usize) -> egui::Vec2 {
    let width = gallery_card_width(ui);
    let ratios = row_box_aspect_ratios(variants, GALLERY_COLUMNS);
    egui::vec2(width, width / ratio_at(&ratios, index))
}

fn gallery_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    title: &str,
    enabled: bool,
    size: egui::Vec2,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_filled(rect, 20.0f32, scheme.surface_container_high);
        let color = if enabled {
            scheme.on_surface
        } else {
            scheme.on_surface.gamma_multiply(0.38)
        };
        ui.painter().text(
            egui::pos2(rect.center().x, rect.bottom() - 14.0),
            egui::Align2::CENTER_BOTTOM,
            crate::render::strings::resolve_string(title),
            egui::FontId::proportional(12.0),
            color,
        );
    }
    enabled && resp.clicked()
}

/// 画廊接线: 行排布消费 build_gallery_rows; 点击回传变体名或展开组键。
pub fn show_gallery(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    groups: &[crate::widgets::gallery::WidgetGalleryGroup],
    rows: &[GalleryRow],
    interaction: &GalleryInteraction,
) -> Option<String> {
    // 基线 :244 折叠卡比例按「组序头主变体」跨组算行(:312/:333 按组下标取),
    // 本层同一口径: primaryRowAspectRatios = row_box_aspect_ratios(主变体, 2)。
    let primaries: Vec<WidgetVariantInfo> = groups.iter().map(|g| g.primary_variant).collect();
    let primary_ratios = row_box_aspect_ratios(&primaries, GALLERY_COLUMNS);
    let mut clicked: Option<String> = None;
    for row in rows {
        match row {
            GalleryRow::Collapsed { first, second, .. } => {
                ui.horizontal(|ui| {
                    for group in [Some(first), second.as_ref()].into_iter().flatten() {
                        let enabled =
                            card_enabled(interaction, group.primary_variant.receiver_name);
                        let index = groups.iter().position(|g| g.key == group.key).unwrap_or(0);
                        let size = collapsed_card_size(ui, &primary_ratios, index);
                        // N3: 折叠卡标题消费已锁单点 collapsed_display_name
                        // (基线 :375-378 base+多尺寸后缀), render 层只出文案不重写决策。
                        let full = crate::render::strings::resolve_string(
                            group.primary_variant.display_name_res,
                        );
                        let title =
                            crate::screens::widgets::gallery::collapsed_display_name(group, &full);
                        if gallery_card(ui, scheme, &title, enabled, size) {
                            clicked = Some(match gallery_click(group) {
                                GalleryClickOutcome::ExpandGroup(key) => key.to_string(),
                                GalleryClickOutcome::CreateVariant(receiver) => {
                                    receiver.to_string()
                                }
                            });
                        }
                    }
                });
            }
            GalleryRow::Expanded { group } => {
                // N3: 展开组头消费已锁单点 expanded_display_name
                // (基线 :431-433 仅基名, 无「（多尺寸）」后缀)。
                let full =
                    crate::render::strings::resolve_string(group.primary_variant.display_name_res);
                let title = crate::screens::widgets::gallery::expanded_display_name(group, &full);
                styled_label(ui, &title, TypeToken::TitleSmall, scheme.on_surface);
                let mut index = 0usize;
                while index < group.all_variants.len() {
                    ui.horizontal(|ui| {
                        for offset in 0..GALLERY_COLUMNS {
                            let Some(variant) = group.all_variants.get(index + offset) else {
                                continue;
                            };
                            let enabled = card_enabled(interaction, variant.receiver_name);
                            let size = gallery_card_size(ui, &group.all_variants, index + offset);
                            if gallery_card(ui, scheme, variant.display_name_res, enabled, size) {
                                clicked = Some(variant.receiver_name.to_string());
                            }
                        }
                    });
                    index += GALLERY_COLUMNS;
                }
            }
        }
    }
    clicked
}

/// 编辑页帧动作(全部走 edit 模型单点回传, 本层不写存储)。
#[derive(Debug, Clone, PartialEq)]
pub enum EditPaintAction {
    WideSettings(WeekGridWideSettings),
    SetAppearance(TodayWidgetAppearance),
    BindTable(Option<i64>),
    SetAlias(bool),
    SetCompactTodayFirst(bool),
    /// 滚动开关被拨动: ShowConfirm 时壳层弹确认, Write 时直接落盘。
    Scroll(ScrollToggleDecision),
}

/// 编辑页接线: 分区序消费 build_edit_sections, 每分区真实控件。
pub fn show_edit_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &EditState,
    sections: &[EditSection],
) -> Option<EditPaintAction> {
    let mut action = None;
    for section in sections {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.center().y,
            egui::Stroke::new(1.0, scheme.outline_variant),
        );
        match section {
            EditSection::WideGrid => {
                styled_label(
                    ui,
                    "widget_edit_wide_grid",
                    TypeToken::TitleSmall,
                    scheme.on_surface,
                );
                for (mode, label) in [
                    (WeekGridWideMode::Vertical, "widget_wide_vertical"),
                    (WeekGridWideMode::Horizontal, "widget_wide_horizontal"),
                ] {
                    if radio_row(
                        ui,
                        scheme,
                        label,
                        state.wide_grid_settings.mode == mode,
                        true,
                    ) {
                        action = Some(EditPaintAction::WideSettings(WeekGridWideSettings {
                            mode,
                            ..state.wide_grid_settings
                        }));
                    }
                }
                for (side, label) in [
                    (WeekGridWideLabelSide::Left, "widget_wide_label_left"),
                    (WeekGridWideLabelSide::Right, "widget_wide_label_right"),
                ] {
                    if radio_row(
                        ui,
                        scheme,
                        label,
                        state.wide_grid_settings.label_side == side,
                        true,
                    ) {
                        action = Some(EditPaintAction::WideSettings(WeekGridWideSettings {
                            label_side: side,
                            ..state.wide_grid_settings
                        }));
                    }
                }
            }
            EditSection::Appearance => {
                styled_label(
                    ui,
                    "widget_edit_appearance",
                    TypeToken::TitleSmall,
                    scheme.on_surface,
                );
                let mut value = state.appearance.opacity as f32;
                if ui
                    .add(egui::Slider::new(&mut value, 0.0..=100.0).show_value(true))
                    .changed()
                {
                    let (_, write) = opacity_slider_change(&state.appearance, value);
                    if let Some(next) = write {
                        action = Some(EditPaintAction::SetAppearance(next));
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    for hex in swatch_list(&state.custom_background_colors) {
                        let selected = state
                            .appearance
                            .background_color_hex
                            .as_deref()
                            .is_some_and(|h| h.eq_ignore_ascii_case(&hex));
                        let fill = crate::widgets::appearance::parse_hex_rgb(Some(&hex))
                            .map(|argb| {
                                egui::Color32::from_rgb(
                                    ((argb >> 16) & 0xFF) as u8,
                                    ((argb >> 8) & 0xFF) as u8,
                                    (argb & 0xFF) as u8,
                                )
                            })
                            .unwrap_or(scheme.surface_container);
                        let resp = ui.add(
                            egui::Button::new("")
                                .fill(fill)
                                .corner_radius(12.0f32)
                                .min_size(egui::vec2(32.0, 32.0)),
                        );
                        if selected {
                            ui.painter().rect_stroke(
                                resp.rect.expand(2.0),
                                14.0f32,
                                egui::Stroke::new(2.0, scheme.primary),
                                egui::StrokeKind::Outside,
                            );
                        }
                        if resp.clicked() {
                            action = Some(EditPaintAction::SetAppearance(swatch_click(
                                &state.appearance,
                                &hex,
                            )));
                        }
                    }
                });
                if ui
                    .button(crate::render::strings::resolve_string(
                        "widget_appearance_reset",
                    ))
                    .clicked()
                {
                    action = Some(EditPaintAction::SetAppearance(reset_appearance()));
                }
            }
            EditSection::Schedule => {
                styled_label(
                    ui,
                    "widget_edit_schedule",
                    TypeToken::TitleSmall,
                    scheme.on_surface,
                );
                for option in build_schedule_options(state) {
                    if radio_row(ui, scheme, &option.label, option.selected, true) {
                        action = Some(EditPaintAction::BindTable(option.table_id));
                    }
                }
            }
            EditSection::Alias => {
                styled_label(
                    ui,
                    "widget_edit_alias",
                    TypeToken::TitleSmall,
                    scheme.on_surface,
                );
                for option in build_alias_options(state.use_alias) {
                    if radio_row(ui, scheme, option.label_res, option.selected, true) {
                        action = Some(EditPaintAction::SetAlias(option.value));
                    }
                }
            }
            EditSection::Compact => {
                styled_label(
                    ui,
                    "widget_edit_compact_window",
                    TypeToken::TitleSmall,
                    scheme.on_surface,
                );
                for option in build_compact_options(state.compact_today_first) {
                    if radio_row(ui, scheme, option.label_res, option.selected, true) {
                        action = Some(EditPaintAction::SetCompactTodayFirst(option.value));
                    }
                }
            }
            EditSection::Scroll => {
                styled_label(
                    ui,
                    "widget_edit_scroll",
                    TypeToken::TitleSmall,
                    scheme.on_surface,
                );
                let mut on = state.scroll_enabled;
                if ui
                    .checkbox(
                        &mut on,
                        crate::render::strings::resolve_string("widget_edit_scroll_enable"),
                    )
                    .changed()
                {
                    action = Some(EditPaintAction::Scroll(build_scroll_toggle_decision(on)));
                }
            }
        }
    }
    action
}

/// 小窗行为设置接线(桌面新增三项): 行序/生效值消费 settings 单点,
/// 回传被拨动的开关与目标值。
pub fn show_behavior_settings(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings: &DesktopWidgetSettings,
) -> Option<(BehaviorToggleKind, bool)> {
    let mut changed = None;
    for row in behavior_rows(settings) {
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 52.0), egui::Sense::click());
        let mut value = row.value;
        if ui.is_rect_visible(rect) {
            ui.painter().text(
                egui::pos2(rect.left() + 16.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                crate::render::strings::resolve_string(row.label_res),
                egui::FontId::proportional(14.0),
                scheme.on_surface,
            );
        }
        // 开关手柄: 右侧 32x18 轨道, 选中填充 primary。
        let switch_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 32.0, rect.center().y),
            egui::vec2(32.0, 18.0),
        );
        ui.painter().rect_filled(
            switch_rect,
            9.0f32,
            if value {
                scheme.primary
            } else {
                scheme.surface_container_highest
            },
        );
        let knob_x = if value {
            switch_rect.right() - 9.0
        } else {
            switch_rect.left() + 9.0
        };
        ui.painter().circle_filled(
            egui::pos2(knob_x, switch_rect.center().y),
            7.0,
            scheme.on_primary,
        );
        if resp.clicked() {
            value = !value;
            changed = Some((row.kind, value));
        }
    }
    changed
}

/// 创建结果接线: REQUESTED → 请求模型交壳层(本批不创建真窗口);
/// Hint → 提示文案键。返回壳层待消费的创建请求。
pub fn show_create_outcome(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    outcome: &PinOutcome,
) -> Option<CreateRequest> {
    match outcome {
        PinOutcome::Requested(request) => {
            egui::Frame::new()
                .fill(scheme.surface_container)
                .corner_radius(16.0f32)
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    styled_label(
                        ui,
                        "widget_create_floating_title",
                        TypeToken::TitleSmall,
                        scheme.on_surface,
                    );
                });
            Some(request.clone())
        }
        PinOutcome::Hint(res) => {
            styled_label(ui, res, TypeToken::BodyMedium, scheme.on_surface_variant);
            None
        }
    }
}
