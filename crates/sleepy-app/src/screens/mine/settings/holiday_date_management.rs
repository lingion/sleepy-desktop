//! parity100 批次F(plan_HOLIDAY_DATA.md): 日期管理组绘制(标题"日期管理"+
//! 副标题折叠头, 展开后逐段展示 `merged.active` 原序行 + 底部新增按钮)。
//! 基线证据(冻结 b356e2349) — HolidaySettingsScreen.kt:
//! - :413-416 `HolidayGroupHeader`(:707-722 同款, 标题/副标题+展开指示,
//!   折叠内容 top padding = cardGap)复用 `expandedGroups`("dates" 键), 与
//!   放假日段映射卡共享同一 remember(year, activeTableId) 展开集
//!   (:144-147), 换年/换表一并重置, 默认收起(初始空集)。
//! - :417-420 `merged.active.forEach { HolidayDateManagementRow(seg,
//!   onEdit = resolveEditTarget(seg, userRangeIds)) }`: 不按类型过滤,
//!   法定假日段与补班日段原序混排(:584-623 对位 `build_date_management_row`
//!   已覆盖单行文案逻辑, 本文件只接绘制)。
//! - :438-455 底部"添加"按钮: 整宽 tonal, `HolidayRangeOps.newId()`、
//!   当年 1 月 1 日、PUBLIC_HOLIDAY、无 sourceKey 新目标 → 打开编辑弹窗。
//!   本批(F)只接通"点击后产出 EditingTarget"这一步, 弹窗绘制留给 H 批
//!   (`holiday_edit_dialog.rs`), 不做比安卓多的行为。

use std::collections::HashSet;

use crate::screens::mine::settings::holiday::{
    build_date_management_row, new_editing_target, resolve_edit_target, EditingTarget,
    ExpansionState,
};
use crate::screens::mine::settings::layout::{group_corner_dp, SettingsStyle};
use crate::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::holiday::{new_id, HolidayRange};

/// 展开集键 (:413 `"dates" in expandedGroups`), 与映射卡共用调用方同一
/// `ExpansionState` 实例(按 year/activeTableId 范围持有, :144-147)。
pub const DATES_GROUP_KEY: &str = "dates";

fn card_frame(scheme: &WakeUpColorScheme, settings_style: SettingsStyle) -> egui::Frame {
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(
            group_corner_dp(settings_style) as u8
        ))
}

/// 日期管理组 (:413-455)。返回本帧用户触发的编辑目标(行点击=编辑既有段,
/// 新增按钮=空白新段), `None` = 本帧未触发。
pub fn paint_date_management_group(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
    expansion: &mut ExpansionState,
    year: i32,
    segments: &[HolidayRange],
    user_range_ids: &HashSet<String>,
) -> Option<EditingTarget> {
    let mut editing: Option<EditingTarget> = None;
    let expanded = expansion.is_expanded(DATES_GROUP_KEY);
    card_frame(scheme, settings_style)
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                // HolidayGroupHeader(:707-722 同款): 标题+副标题列, 尾部展开指示,
                // horizontal=16/vertical=8 内边距, 整行可点触发 toggle。
                let header = egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(string("settings_holiday_dates"))
                                        .strong()
                                        .color(scheme.on_surface),
                                );
                                ui.colored_label(
                                    scheme.on_surface_variant,
                                    string("settings_holiday_dates_scope"),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    // 同 holiday_transfer_card.rs 既有 AccordionChevron 占位约定。
                                    ui.label(if expanded { "⌃" } else { "⌄" });
                                },
                            );
                        });
                    });
                if ui
                    .interact(
                        header.response.rect,
                        ui.scope_id().with("holiday_dates_group_toggle"),
                        egui::Sense::click(),
                    )
                    .clicked()
                {
                    expansion.toggle(DATES_GROUP_KEY);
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
                                for (idx, segment) in segments.iter().enumerate() {
                                    let row = build_date_management_row(segment);
                                    let row_frame = egui::Frame::new()
                                        .inner_margin(egui::Margin::symmetric(0, 4))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(&row.title)
                                                            .color(scheme.on_surface),
                                                    );
                                                    ui.colored_label(
                                                        scheme.on_surface_variant,
                                                        &row.subtitle,
                                                    );
                                                });
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        ui.colored_label(
                                                            scheme.on_surface_variant,
                                                            string(row.type_label_key),
                                                        );
                                                    },
                                                );
                                            });
                                        });
                                    if ui
                                        .interact(
                                            row_frame.response.rect,
                                            ui.scope_id().with(("holiday_date_row", idx)),
                                            egui::Sense::click(),
                                        )
                                        .clicked()
                                    {
                                        editing =
                                            Some(resolve_edit_target(segment, user_range_ids));
                                    }
                                }
                                ui.add_space(4.0);
                                let add_clicked = ui
                                    .add_sized(
                                        [ui.available_width(), 40.0],
                                        egui::Button::new(string("holiday_add_entry"))
                                            .fill(scheme.secondary_container),
                                    )
                                    .clicked();
                                if add_clicked {
                                    editing = Some(new_editing_target(year, new_id()));
                                }
                            });
                        });
                }
            });
        });
    editing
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

    fn segment(id: &str) -> HolidayRange {
        let d = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
        HolidayRange {
            id: id.to_string(),
            name: String::new(),
            start_date: d,
            end_date: d,
            kind: TYPE_PUBLIC_HOLIDAY.to_string(),
            source_key: None,
        }
    }

    /// 跑一帧并回收形状(供按填色定位控件)与本帧产出的编辑目标。
    fn frame(
        ctx: &Context,
        expansion: &mut ExpansionState,
        segments: &[HolidayRange],
        events: Vec<Event>,
    ) -> (Vec<ClippedShape>, Option<EditingTarget>) {
        let scheme = crate::theme::palette::light_scheme();
        let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, PANE_H));
        let string = |key: &str| key.to_string();
        let ids: HashSet<String> = HashSet::new();
        let mut editing = None;
        let mut output = ctx.run_ui(pane_input(events), |ui| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
                ui.set_clip_rect(pane);
                editing = paint_date_management_group(
                    ui,
                    &scheme,
                    classic(),
                    &string,
                    expansion,
                    2026,
                    segments,
                    &ids,
                );
            });
        });
        output.textures_delta.clear();
        (output.shapes, editing)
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

    fn click_at(pos: egui::Pos2) -> Vec<Event> {
        let press = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        vec![Event::PointerMoved(pos), press(true), press(false)]
    }

    #[test]
    fn collapsed_by_default_hides_add_button() {
        // :144-147 expandedGroups 初始空集 → "dates" 未命中 → 收起,
        // 新增按钮(secondaryContainer 填色矩形)不出现。
        let ctx = new_ctx();
        let mut expansion = ExpansionState::default();
        let scheme = crate::theme::palette::light_scheme();
        let segs = vec![segment("a")];
        let (shapes, editing) = frame(&ctx, &mut expansion, &segs, vec![]);
        assert!(rects_filled(&shapes, scheme.secondary_container).is_empty());
        assert!(editing.is_none());
    }

    #[test]
    fn clicking_header_expands_group_without_emitting_edit() {
        // 不猜测像素坐标: 先定位标题文本("settings_holiday_dates", 测试用
        // `string` 回显 key 本身)的绘制位置, 在其正上方一点点击整行标题头,
        // 与 clicking_add_button_* 用填色定位控件同一思路, 避免布局细节
        // (内边距/行高)变化导致坐标漂移。
        let ctx = new_ctx();
        let mut expansion = ExpansionState::default();
        let segs: Vec<HolidayRange> = vec![];
        let (shapes, _) = frame(&ctx, &mut expansion, &segs, vec![]);
        let title_pos = shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text.contains("settings_holiday_dates") => {
                    Some(t.pos)
                }
                _ => None,
            })
            .expect("title text shape present");
        let click_pos = pos2(title_pos.x + 4.0, title_pos.y + 2.0);
        let (_, editing) = frame(&ctx, &mut expansion, &segs, click_at(click_pos));
        assert!(expansion.is_expanded(DATES_GROUP_KEY));
        assert!(editing.is_none());
    }

    #[test]
    fn clicking_add_button_when_expanded_emits_new_editing_target() {
        let ctx = new_ctx();
        let mut expansion = ExpansionState::default();
        expansion.toggle(DATES_GROUP_KEY);
        let segs: Vec<HolidayRange> = vec![];
        let scheme = crate::theme::palette::light_scheme();
        // 先跑一帧定位新增按钮矩形(secondaryContainer 填色, 唯一一块)。
        let (shapes, _) = frame(&ctx, &mut expansion, &segs, vec![]);
        let button_rect = rects_filled(&shapes, scheme.secondary_container)
            .first()
            .expect("add button rect present when expanded")
            .rect;
        let (_, editing) = frame(&ctx, &mut expansion, &segs, click_at(button_rect.center()));
        let target = editing.expect("add button click should emit a new editing target");
        assert!(target.is_new);
        assert_eq!(target.range.kind, TYPE_PUBLIC_HOLIDAY);
        assert_eq!(
            target.range.start_date,
            NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()
        );
        assert_eq!(target.range.end_date, target.range.start_date);
        assert!(target.range.source_key.is_none());
    }

    #[test]
    fn add_button_absent_when_collapsed_even_with_segments() {
        let ctx = new_ctx();
        let mut expansion = ExpansionState::default();
        let scheme = crate::theme::palette::light_scheme();
        let segs = vec![segment("a"), segment("b")];
        let (shapes, _) = frame(&ctx, &mut expansion, &segs, vec![]);
        assert!(rects_filled(&shapes, scheme.secondary_container).is_empty());
    }
}
