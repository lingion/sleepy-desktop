//! 最小 egui 接线(编译验证层, 本机禁 GUI/GPU/窗口执行)。
//! 只把本批纯决策模型接到 egui 控件面: 行/按钮/开关的排布与动作回传;
//! 文案一律走资源键占位(壳层注入翻译), 平台窗口壳(eframe viewport 创建/
//! 置顶/穿透)归 desktop 批, 本文件不创建任何窗口, 不跑渲染循环。
//! 决策唯一真源 = 本目录 management/gallery/edit/settings/create 五模块,
//! 本文件零第二份逻辑。

use crate::screens::widgets::create::{CreateRequest, PinOutcome};
use crate::screens::widgets::edit::{EditSection, EditState};
use crate::screens::widgets::gallery::{GalleryRow, GalleryInteraction};
use crate::screens::widgets::management::{build_management_page, ManagementAction, ManagementRowKind};
use crate::screens::widgets::settings::{behavior_rows, BehaviorToggleKind, DesktopWidgetSettings};
use crate::widgets::management::PlacedWidgetItem;

/// 管理页接线: 整页重建 → 行控件; 返回本次帧触发的动作(无动作 = None)。
pub fn show_management_page(ui: &mut egui::Ui, items: Vec<PlacedWidgetItem>) -> ManagementAction {
    let page = build_management_page(items);
    let mut action = ManagementAction::None;
    ui.horizontal(|ui| {
        ui.label("widget_manage_title");
        if ui.button("+").clicked() {
            action = page.top_bar_action;
        }
    });
    for row in &page.rows {
        if row.show_top_separator {
            ui.separator();
        }
        match row.kind {
            ManagementRowKind::EmptyMessage => {
                ui.label(row.title_res);
            }
            ManagementRowKind::EmptyGalleryButton => {
                if ui.button(row.title_res).clicked() {
                    action = row.on_click;
                }
            }
            ManagementRowKind::PlacedRow => {
                let subtitle = row
                    .subtitle
                    .clone()
                    .unwrap_or_else(|| row.subtitle_res.unwrap_or("widget_edit_default_label").to_string());
                if ui.button(format!("{} · {}", row.title_res, subtitle)).clicked() {
                    action = row.on_click;
                }
            }
        }
    }
    action
}

/// 画廊接线: 行排布消费 build_gallery_rows; 点击回传变体名或展开组键。
pub fn show_gallery(
    ui: &mut egui::Ui,
    rows: &[GalleryRow],
    interaction: &GalleryInteraction,
) -> Option<String> {
    let mut clicked: Option<String> = None;
    for row in rows {
        match row {
            GalleryRow::Collapsed { first, second, .. } => {
                ui.horizontal(|ui| {
                    for group in [Some(first), second.as_ref()].into_iter().flatten() {
                        let enabled = crate::screens::widgets::gallery::card_enabled(
                            interaction,
                            group.primary_variant.receiver_name,
                        );
                        if ui
                            .add_enabled(enabled, egui::Button::new(group.key.as_str()))
                            .clicked()
                        {
                            clicked = Some(group.key.clone());
                        }
                    }
                });
            }
            GalleryRow::Expanded { group } => {
                ui.label(group.key.as_str());
                for variant in &group.all_variants {
                    let enabled =
                        crate::screens::widgets::gallery::card_enabled(interaction, variant.receiver_name);
                    if ui
                        .add_enabled(enabled, egui::Button::new(variant.display_name_res))
                        .clicked()
                    {
                        clicked = Some(variant.receiver_name.to_string());
                    }
                }
            }
        }
    }
    clicked
}

/// 编辑页接线: 分区序消费 build_edit_sections, 每分区一个占位控件组。
pub fn show_edit_page(ui: &mut egui::Ui, state: &EditState, sections: &[EditSection]) {
    for section in sections {
        ui.separator();
        match section {
            EditSection::WideGrid => {
                ui.label("widget_edit_wide_grid");
            }
            EditSection::Appearance => {
                ui.label("widget_edit_appearance");
                ui.add(egui::Slider::new(
                    &mut { state.appearance.opacity },
                    0..=100,
                ));
            }
            EditSection::Schedule => {
                ui.label("widget_edit_schedule");
            }
            EditSection::Alias => {
                ui.label("widget_edit_alias");
            }
            EditSection::Compact => {
                ui.label("widget_edit_compact_window");
            }
            EditSection::Scroll => {
                ui.label("widget_edit_scroll");
            }
        }
    }
}

/// 小窗行为设置接线(桌面新增三项): 行序/生效值消费 settings 单点,
/// 回传被拨动的开关与目标值。
pub fn show_behavior_settings(
    ui: &mut egui::Ui,
    settings: &DesktopWidgetSettings,
) -> Option<(BehaviorToggleKind, bool)> {
    let mut changed = None;
    for row in behavior_rows(settings) {
        let mut value = row.value;
        if ui.checkbox(&mut value, row.label_res).changed() {
            changed = Some((row.kind, value));
        }
    }
    changed
}

/// 创建结果接线: REQUESTED → 请求模型交壳层(本批不创建真窗口);
/// Hint → 提示文案键。返回壳层待消费的创建请求。
pub fn show_create_outcome(ui: &mut egui::Ui, outcome: &PinOutcome) -> Option<CreateRequest> {
    match outcome {
        PinOutcome::Requested(request) => {
            ui.label("widget_create_floating_title");
            Some(request.clone())
        }
        PinOutcome::Hint(res) => {
            ui.label(*res);
            None
        }
    }
}