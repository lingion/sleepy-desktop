//! parity100 批次G(plan_HOLIDAY_DATA.md): 维护组绘制(失效映射卡 + 已删除
//! 段恢复卡), 整组仅在孤儿或已删除段非空时出现。
//! 基线证据(冻结 b356e2349) — HolidaySettingsScreen.kt:
//! - :466-521 维护组整体: `if (orphanEntries.isNotEmpty() || merged.removed
//!   .isNotEmpty())` 才出现该 item; 组标题 `HolidayGroupHeader`(:707-722
//!   同款, 本组无副标题)复用同一 `expandedGroups`("maintenance" 键);
//!   展开内容先孤儿卡(若非空), 再 `holiday_removed_section` 小标题 +
//!   `HolidayRemovedCard`(若非空), 两者都非空时用 `cardGap` 间隔。
//! - :733-782 `HolidayOrphanCard`: 标题 `holiday_transfer_orphan_title` +
//!   提示 `holiday_transfer_orphan_hint`, 逐行 "来源 → 目标 (周X)" 文案
//!   (对位已就绪的 `build_orphan_rows`), 行尾 `holiday_transfer_clear`
//!   按钮(secondaryContainer 色块) → `onClear(entry.sourceDate)`
//!   对位 `saveTransfer(source, null, "orphan")`。
//! - :881-930 `HolidayRemovedCard`: 逐行 `segment.name.ifBlank{
//!   shortDateSlash(startDate)}` + `segmentDateLabel(segment)` + 行尾
//!   `holiday_restore` 按钮(同色块) → `onRestore(segment)` 对位
//!   `restoreRange`(移除该 id 覆盖, 含 REMOVED, 使网络段回归 `merged.active`);
//!   行间 `HorizontalDivider`(末行不加)。
//!
//! 本批只接绘制与"点击产出动作"这一步, 覆盖落盘(清映射/移除覆盖)由调用方
//! (`mine_holiday.rs`)接棒执行, 不在本文件内读写 `prefs`。

use chrono::NaiveDate;

use crate::screens::mine::settings::holiday::{
    build_orphan_rows, segment_date_label, ExpansionState,
};
use crate::screens::mine::settings::layout::{group_corner_dp, SettingsStyle};
use crate::theme::palette::WakeUpColorScheme;
use sleepy_core::format::kotlin_is_blank;
use sleepy_core::prefs::holiday::{HolidayRange, HolidayTransferEntry};

/// 展开集键 (:469 `"maintenance" in expandedGroups`), 与日期管理组/映射卡
/// 共用调用方同一 `ExpansionState` 实例。
pub const MAINTENANCE_GROUP_KEY: &str = "maintenance";

/// 本帧用户在维护组内触发的动作; 两个字段互斥(一次点击只命中一处)。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MaintenanceActions {
    /// 清除孤儿映射 (:761 `onClear(entry.sourceDate)`)。
    pub clear_orphan: Option<NaiveDate>,
    /// 恢复某已删除网络段 (:925 `onRestore(segment)`)。
    pub restore: Option<HolidayRange>,
}

fn card_frame(scheme: &WakeUpColorScheme, settings_style: SettingsStyle) -> egui::Frame {
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(
            group_corner_dp(settings_style) as u8
        ))
}

fn paint_orphan_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
    orphans: &[HolidayTransferEntry],
) -> Option<NaiveDate> {
    let mut clear: Option<NaiveDate> = None;
    let rows = build_orphan_rows(orphans);
    card_frame(scheme, settings_style)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(
                    egui::RichText::new(string("holiday_transfer_orphan_title"))
                        .strong()
                        .color(scheme.on_surface_variant),
                );
                ui.colored_label(
                    scheme.on_surface_variant,
                    string("holiday_transfer_orphan_hint"),
                );
                for row in &rows {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&row.text).color(scheme.on_surface_variant),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(string("holiday_transfer_clear"))
                                        .fill(scheme.secondary_container),
                                )
                                .clicked()
                            {
                                clear = Some(row.source_date);
                            }
                        });
                    });
                }
            });
        });
    clear
}

fn paint_removed_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
    removed: &[HolidayRange],
) -> Option<HolidayRange> {
    let mut restore: Option<HolidayRange> = None;
    card_frame(scheme, settings_style)
        .inner_margin(egui::Margin::symmetric(16, 8))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                let last = removed.len().saturating_sub(1);
                for (idx, segment) in removed.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let title = if kotlin_is_blank(&segment.name) {
                            segment_date_label(segment)
                        } else {
                            segment.name.clone()
                        };
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(title).color(scheme.on_surface_variant),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(string("holiday_restore"))
                                        .fill(scheme.secondary_container),
                                )
                                .clicked()
                            {
                                restore = Some(segment.clone());
                            }
                            ui.add_space(8.0);
                            ui.colored_label(
                                scheme.on_surface_variant,
                                segment_date_label(segment),
                            );
                        });
                    });
                    if idx != last {
                        ui.separator();
                    }
                }
            });
        });
    restore
}

/// 维护组 (:466-521)。调用方只在 `maintenance_visible(has_orphans,
/// has_removed)` 为真时绘制本组(对位 :473 外层 `if` item 条件)。
pub fn paint_maintenance_group(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
    expansion: &mut ExpansionState,
    orphans: &[HolidayTransferEntry],
    removed: &[HolidayRange],
) -> MaintenanceActions {
    let mut actions = MaintenanceActions::default();
    let expanded = expansion.is_expanded(MAINTENANCE_GROUP_KEY);
    card_frame(scheme, settings_style)
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                // HolidayGroupHeader(:707-722 同款, 本组无副标题)。
                let header = egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(string("settings_holiday_maintenance"))
                                    .strong()
                                    .color(scheme.on_surface),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(if expanded { "⌃" } else { "⌄" });
                                },
                            );
                        });
                    });
                if ui
                    .interact(
                        header.response.rect,
                        ui.scope_id().with("holiday_maintenance_group_toggle"),
                        egui::Sense::click(),
                    )
                    .clicked()
                {
                    expansion.toggle(MAINTENANCE_GROUP_KEY);
                }
                if expanded {
                    egui::Frame::new()
                        .inner_margin(egui::Margin {
                            left: 16,
                            right: 16,
                            top: 0,
                            bottom: 12,
                        })
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 8.0;
                                if !orphans.is_empty() {
                                    actions.clear_orphan = paint_orphan_card(
                                        ui,
                                        scheme,
                                        settings_style,
                                        string,
                                        orphans,
                                    );
                                }
                                if !removed.is_empty() {
                                    ui.label(
                                        egui::RichText::new(string("holiday_removed_section"))
                                            .small()
                                            .color(scheme.on_surface_variant),
                                    );
                                    actions.restore = paint_removed_card(
                                        ui,
                                        scheme,
                                        settings_style,
                                        string,
                                        removed,
                                    );
                                }
                            });
                        });
                }
            });
        });
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use egui::epaint::ClippedShape;
    use egui::{pos2, vec2, Context, Event, PointerButton, RawInput, Rect, Shape};
    use sleepy_core::prefs::holiday::TYPE_PUBLIC_HOLIDAY;

    const PANE_W: f32 = 412.0;
    const PANE_H: f32 = 900.0;

    fn classic() -> SettingsStyle {
        SettingsStyle::resolve(false, false)
    }

    fn pane_input(events: Vec<Event>) -> RawInput {
        RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, PANE_H))),
            events,
            ..Default::default()
        }
    }

    fn new_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx
    }

    fn transfer(source: &str, target: &str) -> HolidayTransferEntry {
        HolidayTransferEntry {
            source_date: NaiveDate::parse_from_str(source, "%Y-%m-%d").unwrap(),
            target_date: NaiveDate::parse_from_str(target, "%Y-%m-%d").unwrap(),
            segment_id: "seg".to_string(),
        }
    }

    fn removed_segment(id: &str, name: &str) -> HolidayRange {
        let d = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
        HolidayRange {
            id: id.to_string(),
            name: name.to_string(),
            start_date: d,
            end_date: d,
            kind: TYPE_PUBLIC_HOLIDAY.to_string(),
            source_key: Some("holiday:2026-05-01".to_string()),
        }
    }

    fn frame(
        ctx: &Context,
        expansion: &mut ExpansionState,
        orphans: &[HolidayTransferEntry],
        removed: &[HolidayRange],
        events: Vec<Event>,
    ) -> (Vec<ClippedShape>, MaintenanceActions) {
        let scheme = crate::theme::palette::light_scheme();
        let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, PANE_H));
        let string = |key: &str| key.to_string();
        let mut actions = MaintenanceActions::default();
        let mut output = ctx.run_ui(pane_input(events), |ui| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
                ui.set_clip_rect(pane);
                actions = paint_maintenance_group(
                    ui,
                    &scheme,
                    classic(),
                    &string,
                    expansion,
                    orphans,
                    removed,
                );
            });
        });
        output.textures_delta.clear();
        (output.shapes, actions)
    }

    fn rects_filled(shapes: &[ClippedShape], fill: egui::Color32) -> Vec<&egui::epaint::RectShape> {
        shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Rect(r) if r.fill == fill => Some(r),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn collapsed_by_default_hides_action_buttons() {
        let ctx = new_ctx();
        let mut expansion = ExpansionState::default();
        let scheme = crate::theme::palette::light_scheme();
        let orphans = vec![transfer("2026-05-01", "2026-05-03")];
        let removed = vec![removed_segment("r1", "")];
        let (shapes, actions) = frame(&ctx, &mut expansion, &orphans, &removed, vec![]);
        assert!(rects_filled(&shapes, scheme.secondary_container).is_empty());
        assert_eq!(actions, MaintenanceActions::default());
    }

    #[test]
    fn clicking_header_expands_group_without_emitting_actions() {
        let ctx = new_ctx();
        let mut expansion = ExpansionState::default();
        let orphans = vec![transfer("2026-05-01", "2026-05-03")];
        let (shapes, _) = frame(&ctx, &mut expansion, &orphans, &[], vec![]);
        let title_pos = shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text.contains("settings_holiday_maintenance") => {
                    Some(t.pos)
                }
                _ => None,
            })
            .expect("title text shape present");
        let click_pos = pos2(title_pos.x + 4.0, title_pos.y + 2.0);
        let click = |pos: egui::Pos2| {
            let press = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            vec![Event::PointerMoved(pos), press(true), press(false)]
        };
        let (_, actions) = frame(&ctx, &mut expansion, &orphans, &[], click(click_pos));
        assert!(expansion.is_expanded(MAINTENANCE_GROUP_KEY));
        assert_eq!(actions, MaintenanceActions::default());
    }

    #[test]
    fn clicking_orphan_clear_button_emits_source_date() {
        let ctx = new_ctx();
        let mut expansion = ExpansionState::default();
        expansion.toggle(MAINTENANCE_GROUP_KEY);
        let orphans = vec![transfer("2026-05-01", "2026-05-03")];
        let scheme = crate::theme::palette::light_scheme();
        let (shapes, _) = frame(&ctx, &mut expansion, &orphans, &[], vec![]);
        let button_rect = rects_filled(&shapes, scheme.secondary_container)
            .first()
            .expect("clear button rect present when expanded")
            .rect;
        let click = |pos: egui::Pos2| {
            let press = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            vec![Event::PointerMoved(pos), press(true), press(false)]
        };
        let (_, actions) = frame(
            &ctx,
            &mut expansion,
            &orphans,
            &[],
            click(button_rect.center()),
        );
        assert_eq!(
            actions.clear_orphan,
            Some(NaiveDate::from_ymd_opt(2026, 5, 1).unwrap())
        );
        assert_eq!(actions.restore, None);
    }

    #[test]
    fn clicking_restore_button_emits_segment() {
        let ctx = new_ctx();
        let mut expansion = ExpansionState::default();
        expansion.toggle(MAINTENANCE_GROUP_KEY);
        let removed = vec![removed_segment("r1", "劳动节")];
        let scheme = crate::theme::palette::light_scheme();
        let (shapes, _) = frame(&ctx, &mut expansion, &[], &removed, vec![]);
        let button_rect = rects_filled(&shapes, scheme.secondary_container)
            .first()
            .expect("restore button rect present when expanded")
            .rect;
        let click = |pos: egui::Pos2| {
            let press = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            vec![Event::PointerMoved(pos), press(true), press(false)]
        };
        let (_, actions) = frame(
            &ctx,
            &mut expansion,
            &[],
            &removed,
            click(button_rect.center()),
        );
        assert_eq!(actions.restore, Some(removed[0].clone()));
        assert_eq!(actions.clear_orphan, None);
    }

    #[test]
    fn maintenance_group_absent_from_tree_when_caller_skips_it() {
        // 安卓 :473 的可见性判定由调用方(`mine_holiday.rs`)负责——本组一旦
        // 绘制总会出现外壳, 调用方必须在 `maintenance_visible` 为假时整体
        // 不调用本函数。此测试只断言本组内部在两个列表皆空时不画任何按钮,
        // 真正的"整组跳过绘制"由 `mine_holiday.rs` 侧用例覆盖。
        let ctx = new_ctx();
        let mut expansion = ExpansionState::default();
        expansion.toggle(MAINTENANCE_GROUP_KEY);
        let scheme = crate::theme::palette::light_scheme();
        let (shapes, actions) = frame(&ctx, &mut expansion, &[], &[], vec![]);
        assert!(rects_filled(&shapes, scheme.secondary_container).is_empty());
        assert_eq!(actions, MaintenanceActions::default());
    }
}
