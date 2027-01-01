//! parity100 批次E(plan_HOLIDAY_DATA.md): 调休说明卡下方的放假日段映射卡绘制。
//! 基线证据(冻结 b356e2349) — HolidaySettingsScreen.kt:
//! - :386-411 页面只对 `merged.active` 里 `type==PUBLIC_HOLIDAY` 的段逐个起卡,
//!   `groupKey = "transfer:" + (seg.sourceKey ?: if (seg.id in userRangeIds) seg.id
//!   else networkKeyOf(seg.type, seg.startDate))`, 展开态记在 `expandedGroups`。
//! - :634-708 `HolidayTransferCard`(classic/LiquidGlass 分支): 标题
//!   `segment.name.ifBlank{shortDateSlash(startDate)}`, 副标题 `segmentDateLabel`,
//!   `HolidayGroupHeader`(标题+副标题列+尾部展开指示)之下, 展开时逐日渲染
//!   `HolidayTransferRow`, 内容 padding start/end=16 bottom=12, 行间距 8dp。
//! - :783-879 `HolidayTransferRow`: 左侧 `shortDateSlash(date) (周X)`(weight 1),
//!   箭头图标, 右侧下拉——候选 = 当年补班日全量升序 + none(无) + other(其他日期…),
//!   下拉自身展示用 `targetDate` 格式化或字面 em dash "—"(:789-792 `rightLabel`,
//!   与候选项自身文案 `noMappingLabel`/`pickOtherLabel`(:793/:794)各自独立文案源,
//!   不互相复用); 选 none→
//!   `onPick(null)`; 选 other→只弹日期选择器, 不立即落映射; 选其余项→
//!   `onPick(LocalDate.parse(selectedId))`。
//! - 本批只画 `HolidayTransferCard`/`HolidayTransferRow`, 不画日期管理组(F批)/
//!   维护组(G批), 对应 `plan_HOLIDAY_DATA.md` 批次E范围。

use chrono::{Datelike, NaiveDate};

use crate::render::date_time_pickers::{paint_date_dialog, DatePickerOutcome, DatePickerState};
use crate::screens::mine::settings::holiday::{
    dropdown_candidates, dropdown_select, DropdownOption, ExpansionState, TransferCard,
    TransferCardRow,
};
use crate::screens::mine::settings::layout::{group_corner_dp, SettingsStyle};
use crate::screens::mine::settings::reminder::short_date_slash;
use crate::screens::today::model::current_day_name;
use crate::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

/// 左侧/下拉候选项共用的 "date (周X)" 文案(与 `holiday::dropdown_candidates`
/// 候选项标签同一构造口径, 对位 Android `dayNames[date.dayOfWeek.value - 1]`)。
fn date_weekday_label(date: NaiveDate) -> String {
    format!(
        "{} ({})",
        short_date_slash(date),
        current_day_name(date.weekday().number_from_monday() as i32)
    )
}

fn card_frame(scheme: &WakeUpColorScheme, settings_style: SettingsStyle) -> egui::Frame {
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(
            group_corner_dp(settings_style) as u8
        ))
}

/// 本卡的"其他日期…"弹窗状态: 每个 group_key 独立一份, 只在用户选了
/// `other` 候选项后出现(对位 `showDatePicker`/`rememberDatePickerState`,
/// 桌面无逐日 `remember`, 改为按卡分组粒度持有, 同一时刻一张卡至多一个
/// 弹窗, 与安卓系统弹窗同一时刻全局至多一个的效果等价)。
fn other_picker_temp_id(group_key: &str) -> egui::Id {
    egui::Id::unique("holiday_transfer_other_picker").with(group_key)
}

#[derive(Clone, Debug, PartialEq)]
struct OtherPickerState {
    source_date: NaiveDate,
    picker: DatePickerState,
}

impl Default for OtherPickerState {
    fn default() -> Self {
        // 仅用于满足 `IdTypeMap::remove_temp` 的 `Default` 约束占位,
        // 该值不会被实际读取: 调用处总是先 take() 判断 Some 才使用。
        let epoch = NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch date");
        Self {
            source_date: epoch,
            picker: DatePickerState::new(epoch),
        }
    }
}

/// 候选项展示文案 (:793/:794 noMappingLabel/pickOtherLabel): `dropdown_candidates`
/// 是纯函数无 locale 上下文, none/other 两项按 id 覆盖成调用方传入的已本地化
/// 文案, 其余候选沿用纯函数给出的日期标签原样。
fn dropdown_option_label(option: &DropdownOption, none_label: &str, other_label: &str) -> String {
    match option.id.as_str() {
        "none" => none_label.to_string(),
        "other" => other_label.to_string(),
        _ => option.label.clone(),
    }
}

/// 一行映射 (:783-879)。返回用户本帧选中的新映射(`None` = 清除, 不含
/// "other"——other 只开弹窗不出这个返回值, 对位 `onPick` 在 other 分支
/// 不被调用)。
fn paint_transfer_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    string: &impl Fn(&str) -> String,
    row: &TransferCardRow,
    workday_dates: &[NaiveDate],
    row_salt: &str,
) -> (Option<Option<NaiveDate>>, bool) {
    let mut picked: Option<Option<NaiveDate>> = None;
    let mut open_other = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(date_weekday_label(row.date)).color(scheme.on_surface));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let selected_id = row
                .target_date
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| "none".to_string());
            let right_label = match row.target_date {
                Some(d) => date_weekday_label(d),
                // rightLabel (:789-792): 无映射显示字面 em dash "—", 与候选项
                // 自身的 noMappingLabel(holiday_makeup_unset) 是两个互不复用的
                // 独立文案源, 不可合并(见本文件头说明)。
                None => "—".to_string(),
            };
            egui::ComboBox::from_id_salt(("holiday_target", row_salt))
                .selected_text(right_label)
                .show_ui(ui, |ui| {
                    let none_label = string("holiday_makeup_unset");
                    let other_label = string("holiday_transfer_pick_other");
                    for option in dropdown_candidates(workday_dates) {
                        let chosen = option.id == selected_id;
                        let label = dropdown_option_label(&option, &none_label, &other_label);
                        if ui.selectable_label(chosen, &label).clicked() {
                            let (next, show_picker) = dropdown_select(&option.id);
                            if show_picker {
                                open_other = true;
                            } else {
                                picked = Some(next);
                            }
                        }
                    }
                });
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("→")
                    .small()
                    .color(scheme.on_surface_variant),
            );
        });
    });
    (picked, open_other)
}

/// 调休映射卡 (:634-708)。`on_pick(source_date, target_date)` 对位
/// `saveTransfer`/`AppPrefs.updateHolidayTransfer`; `target_date=None` 对位
/// 清除映射。
pub fn paint_transfer_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
    expansion: &mut ExpansionState,
    group_key: &str,
    card: &TransferCard,
    workday_dates: &[NaiveDate],
    mut on_pick: impl FnMut(NaiveDate, Option<NaiveDate>),
) {
    let expanded = expansion.is_expanded(group_key);
    card_frame(scheme, settings_style)
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                // HolidayGroupHeader(:707-722): 标题+副标题列, 尾部展开指示,
                // horizontal=16/vertical=8 内边距, 整行可点触发 onToggle。
                let header = egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(&card.title)
                                        .strong()
                                        .color(scheme.on_surface),
                                );
                                ui.colored_label(scheme.on_surface_variant, &card.subtitle);
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    // AccordionChevron(安卓 ExpandMore 旋转 0/180): 本仓用
                                    // 等宽符号占位绘制(非文案表字符, 同 mine_holiday.rs
                                    // 既有"⟳"约定), 展开态朝上, 收起态朝下。
                                    ui.label(if expanded { "⌃" } else { "⌄" });
                                },
                            );
                        });
                    });
                if ui
                    .interact(
                        header.response.rect,
                        ui.scope_id().with(("holiday_transfer_toggle", group_key)),
                        egui::Sense::click(),
                    )
                    .clicked()
                {
                    expansion.toggle(group_key);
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
                                for (idx, row) in card.rows.iter().enumerate() {
                                    let row_salt = format!("{group_key}_{idx}");
                                    let (picked, open_other) = paint_transfer_row(
                                        ui,
                                        scheme,
                                        string,
                                        row,
                                        workday_dates,
                                        &row_salt,
                                    );
                                    if let Some(target) = picked {
                                        on_pick(row.date, target);
                                    }
                                    if open_other {
                                        let today = row.target_date.unwrap_or(row.date);
                                        ui.ctx().data_mut(|d| {
                                            d.insert_temp(
                                                other_picker_temp_id(group_key),
                                                OtherPickerState {
                                                    source_date: row.date,
                                                    picker: DatePickerState::new(today),
                                                },
                                            )
                                        });
                                    }
                                }
                            });
                        });
                }
            });
        });

    // "其他日期…" 弹窗(对位 Android DatePickerDialog): 只在用户为本卡某行选了
    // other 候选项后出现, 确认/取消后清空临时态。
    let popup_id = other_picker_temp_id(group_key);
    let mut state = ui.ctx().data(|d| d.get_temp::<OtherPickerState>(popup_id));
    if let Some(mut s) = state.take() {
        let mut keep_open = true;
        egui::Window::new(string("holiday_transfer_pick_other"))
            .id(popup_id)
            .resizable(false)
            .collapsible(false)
            .show(ui.ctx(), |ui| {
                let ui_style = if settings_style.liquid_glass {
                    UiStyle::LiquidGlass
                } else {
                    UiStyle::Classic
                };
                let outcome = paint_date_dialog(
                    ui,
                    scheme,
                    &mut s.picker,
                    ui_style,
                    settings_style.glass_host_present,
                    &|_| true,
                );
                match outcome {
                    DatePickerOutcome::Confirm(text) => {
                        if let Ok(picked) = NaiveDate::parse_from_str(&text, "%Y-%m-%d") {
                            on_pick(s.source_date, Some(picked));
                        }
                        keep_open = false;
                    }
                    DatePickerOutcome::Cancel => {
                        keep_open = false;
                    }
                    DatePickerOutcome::None => {}
                }
            });
        if keep_open {
            ui.ctx().data_mut(|d| d.insert_temp(popup_id, s));
        } else {
            ui.ctx()
                .data_mut(|d| d.remove_temp::<OtherPickerState>(popup_id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_weekday_label_combines_short_date_and_weekday() {
        // 2026-12-28 为周一, 对位 Android leftLabel/rightLabel 共用的
        // "shortDateSlash(date) (周X)" 拼法(:784/:790)。
        let date = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        assert_eq!(date_weekday_label(date), "12/28 (周一)");
    }

    #[test]
    fn dropdown_option_label_overrides_only_none_and_other() {
        let workday = NaiveDate::from_ymd_opt(2026, 2, 7).unwrap();
        let options = dropdown_candidates(&[workday]);
        let labels: Vec<String> = options
            .iter()
            .map(|o| dropdown_option_label(o, "无映射", "选其他日期"))
            .collect();
        // 日期候选项(:793 之外的其余项)沿用纯函数原文案, 不被覆盖。
        assert_eq!(labels[0], "2/7 (周六)");
        // none/other 两项(:793/:794)改用调用方传入的已本地化文案, 对位
        // noMappingLabel/pickOtherLabel, 不复用 rightLabel 的 "—"。
        assert_eq!(labels[1], "无映射");
        assert_eq!(labels[2], "选其他日期");
    }

    #[test]
    fn dropdown_option_label_unknown_id_falls_back_to_option_label() {
        let option = DropdownOption {
            id: "2026-02-07".to_string(),
            label: "固定文案".to_string(),
        };
        assert_eq!(
            dropdown_option_label(&option, "无映射", "选其他日期"),
            "固定文案"
        );
    }
}
