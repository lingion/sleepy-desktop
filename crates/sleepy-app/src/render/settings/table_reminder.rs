//! TableReminderScreen.kt:153-265：独立页与提醒页折叠卡共用内容。

use super::{
    list_row_min_height, material_switch, mine_separator_color, styled_label, CONTROL_GAP_DP,
    DIVIDER_INSET_DP, SWITCH_TRACK_H_DP, SWITCH_TRACK_W_DP,
};
use crate::render::expandable_card::{
    card_corner_dp, paint_expandable_card_with_content, CardStyle, ExpandableCardState,
};
use crate::screens::mine::settings::layout::{disabled_alpha, SettingsStyle, CARD_GAP_DP};
use crate::screens::mine::settings::table_reminder::{TableReminderRowView, TableReminderView};
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableReminderAction {
    pub table_id: i64,
    pub enabled: bool,
}

pub fn show_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    expanded: &mut ExpandableCardState,
    view: &TableReminderView,
    save_failed: bool,
) -> Option<TableReminderAction> {
    paint_expandable_card_with_content(
        ui,
        scheme,
        CardStyle::resolve(style),
        "settings_table_reminder_scope",
        expanded,
        |ui| show_content(ui, scheme, style, view, true, save_failed),
    )
    .flatten()
}

pub fn show_content(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    view: &TableReminderView,
    embedded: bool,
    save_failed: bool,
) -> Option<TableReminderAction> {
    let mut action = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = CARD_GAP_DP;
        if !style.is_glasmio() {
            styled_label(
                ui,
                view.subtitle_key,
                TypeToken::BodyMedium,
                scheme.on_surface_variant,
            );
        }
        let mut rows = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.y = if style.is_glasmio() { 0.0 } else { CARD_GAP_DP };
            if view.empty_visible {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(
                        if style.is_glasmio() { 16 } else { 0 },
                        12,
                    ))
                    .show(ui, |ui| {
                        styled_label(
                            ui,
                            "table_reminder_empty",
                            TypeToken::BodyMedium,
                            scheme.on_surface_variant,
                        );
                    });
            }
            for row in &view.rows {
                ui.push_id(("table_reminder", row.id), |ui| {
                    if row.show_top_separator {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 1.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(
                            rect.shrink2(egui::vec2(DIVIDER_INSET_DP, 0.0)),
                            0.0,
                            mine_separator_color(
                                scheme,
                                style,
                                ui.ctx().global_style().visuals.dark_mode,
                            ),
                        );
                    }
                    let clicked = if style.is_glasmio() {
                        show_table_row(ui, scheme, style, row)
                    } else {
                        egui::Frame::new()
                            .fill(scheme.surface_container)
                            .corner_radius(egui::CornerRadius::same(card_corner_dp(
                                CardStyle::resolve(style),
                            )
                                as u8))
                            .show(ui, |ui| show_table_row(ui, scheme, style, row))
                            .inner
                    };
                    if clicked {
                        action = Some(TableReminderAction {
                            table_id: row.id,
                            enabled: !row.reminder_enabled,
                        });
                    }
                });
            }
        };
        if style.is_glasmio() && !embedded {
            egui::Frame::new()
                .fill(scheme.surface_container)
                .corner_radius(egui::CornerRadius::same(
                    card_corner_dp(CardStyle::Glasmio) as u8
                ))
                .show(ui, rows);
        } else {
            rows(ui);
        }
        if style.is_glasmio() {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(16, 0))
                .show(ui, |ui| {
                    styled_label(
                        ui,
                        view.subtitle_key,
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                });
        }
        if save_failed {
            styled_label(
                ui,
                "table_reminder_save_failed",
                TypeToken::BodyMedium,
                scheme.error,
            );
        }
    });
    action
}

fn show_table_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    row: &TableReminderRowView,
) -> bool {
    ui.add_enabled_ui(row.enabled, |ui| {
        if !row.enabled {
            ui.multiply_opacity(disabled_alpha(style));
        }
        let width = ui.available_width();
        let text_width = (width - 32.0 - CONTROL_GAP_DP - SWITCH_TRACK_W_DP).max(1.0);
        let mut format = text_format(if style.is_glasmio() {
            TypeToken::BodyMedium
        } else {
            TypeToken::TitleSmall
        });
        format.color = scheme.on_surface;
        // 课表名是用户数据，不当成资源键解析。
        let mut job = egui::text::LayoutJob::single_section(row.name.clone(), format);
        job.wrap = egui::text::TextWrapping::from_wrap_mode_and_width(
            egui::TextWrapMode::Wrap,
            text_width,
        );
        let galley = ui.painter().layout_job(job);
        let vertical_padding = if style.is_glasmio() { 8.0 } else { 16.0 };
        let height = list_row_min_height(style, false)
            .max(galley.size().y.max(SWITCH_TRACK_H_DP) + 2.0 * vertical_padding);
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::CheckBox,
                row.enabled,
                row.reminder_enabled,
                &row.name,
            )
        });
        ui.painter().galley(
            egui::pos2(rect.left() + 16.0, rect.center().y - galley.size().y / 2.0),
            galley,
            scheme.on_surface,
        );
        let switch_rect = egui::Rect::from_center_size(
            egui::pos2(
                rect.right() - 16.0 - SWITCH_TRACK_W_DP / 2.0,
                rect.center().y,
            ),
            egui::vec2(SWITCH_TRACK_W_DP, SWITCH_TRACK_H_DP),
        );
        let mut checked = row.reminder_enabled;
        let switch = ui
            .scope_builder(egui::UiBuilder::new().max_rect(switch_rect), |ui| {
                material_switch(ui, scheme, &mut checked)
            })
            .inner;
        row.enabled && (response.clicked() || switch.changed())
    })
    .inner
}
