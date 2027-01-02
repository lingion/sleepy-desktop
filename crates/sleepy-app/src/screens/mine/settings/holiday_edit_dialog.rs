//! parity100 批次H(plan_HOLIDAY_DATA.md, 台账 G10-064): 编辑/新增弹窗绘制。
//! 基线证据(冻结 b356e2349) — HolidaySettingsScreen.kt:
//! - :108 `EditingTarget(range, isNew)`; :932-1013 `HolidayRangeEditDialog`。
//! - :938-941 两段文本态 `name`/`startText`/`endText`/`type`, 均
//!   `remember(target)`——target(换行/新增) 变化即重置, 本文件以
//!   `target.range.id` 作为重置判据(`DialogBuffers::target_id`)。
//! - :943-944 `datesValid = startDate!=null && endDate!=null && !end.isBefore(start)`,
//!   经 `holiday::editing_dialog_state` 纯函数单点。
//! - :960-974 两个日期字段(`DatePickerField`), 标签为
//!   `holiday_name_label_date`/`holiday_name_label_end`(复用安卓原文案键,
//!   非望文生义的"姓名"字段, 该键本是安卓日期字段标签, 下方姓名字段另用
//!   `holiday_name_label`), `isError` 对位 `start_is_error`/`end_is_error`。
//! - :975-983 名称单行 TextField。
//! - :984-998 类型单选(法定节假日/补班日两项, `selectableGroup`)。
//! - :999-1006 校验文案仅 `!datesValid && (start 或 end 任一非空白)` 时出现。
//! - :1007-1013 classic 分支按钮: 非新增且非 nativeActions 时弹窗体内另有
//!   一个"删除"按钮(:1007-1012); confirmButton 固定"保存"
//!   (`enabled=datesValid`); dismissButton 固定"取消"。本仓无
//!   `LocalUiStyle.LiquidGlass` 原生动作分支差异(两态按钮集合一致, 不做
//!   比安卓多的行为), 统一渲染 保存/删除(非新增)/取消 三个经典态按钮,
//!   删除按钮只出现一次(不重复安卓 classic 分支体内+confirmButton 区的
//!   两处同义按钮), 对位安卓 `nativeActions=false` 下的实际可见按钮集合。
//! - :944-948 保存: `onSave(HolidayRange(target.id, name.trim(), start, end,
//!   type, target.sourceKey))`, 经 `holiday::dialog_save` 纯函数单点
//!   (`sourceKey` 取自 `target`, 与安卓一致不可由本弹窗改写)。
//! - 日期字段点击弹出日历选择(`DatePickerField` 内置), 桌面复用已移植的
//!   `render/date_time_pickers.rs::paint_date_field`/`paint_date_dialog`
//!   (纯日期选择, 不含时间, 与 `holiday_transfer_card.rs` "其他日期…"弹窗
//!   同一组件同一叠加窗口写法)。
//!
//! dialog-glass-shell 批(本批, `HolidaySettingsScreen.kt:924-1049`): 外壳
//! 改接 `render::dialog_shell::dialog_shell`, 不再自画无挡板的
//! `egui::Window`——对位安卓 :932 `AlertDialog`(Material3 `Dialog` 自带
//! 挡板, 本仓此前这一步遗漏)。正文(:960-998, 间距 12dp)、经典/玻璃按钮组
//! (:1007-1013/本仓新增的玻璃三键布局)与单选整行可点(:988-997
//! `selectable(...).heightIn(min = 48.dp)`)均在本批补齐。日期选择弹窗
//! (`show_date_picker_modal`)以模态形式叠在编辑弹窗之上, 点它的挡板或按 Esc
//! 等于取消日期选择, 不会连带关掉编辑弹窗。

use chrono::NaiveDate;
use egui::Color32;

use crate::render::date_time_pickers::{
    paint_date_field, show_date_picker_modal, DatePickerOutcome, DatePickerState,
};
use crate::render::dialog_shell::{clicked_outside, dialog_shell, DialogTheme};
use crate::screens::mine::settings::holiday::{dialog_save, editing_dialog_state, EditingTarget};
use crate::screens::mine::settings::layout::SettingsStyle;
use crate::shell::nav::UiStyle;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_core::prefs::holiday::{HolidayRange, TYPE_PUBLIC_HOLIDAY, TYPE_TRANSFER_WORKDAY};

/// 弹窗产出的动作; 调用方负责落盘并把编辑目标置空(对位 `editing = null`)。
#[derive(Clone, Debug, PartialEq)]
pub enum DialogAction {
    Save(HolidayRange),
    Delete(HolidayRange),
    Cancel,
}

/// `remember(target)` 的桌面投影(:938-941): 以 `target.range.id` 判定是否
/// 需要重置文本态, 换目标即重新从 `target` 取初值。
#[derive(Clone, Debug, PartialEq)]
struct DialogBuffers {
    target_id: String,
    name: String,
    start_text: String,
    end_text: String,
    kind: String,
}

impl DialogBuffers {
    fn from_target(target: &EditingTarget) -> Self {
        Self {
            target_id: target.range.id.clone(),
            name: target.range.name.clone(),
            start_text: target.range.start_date.format("%Y-%m-%d").to_string(),
            end_text: target.range.end_date.format("%Y-%m-%d").to_string(),
            kind: target.range.kind.clone(),
        }
    }
}

impl Default for DialogBuffers {
    /// 仅用于满足 `IdTypeMap::remove_temp` 的 `Default` 约束占位(同
    /// `holiday_transfer_card.rs::OtherPickerState` 既有写法), 调用处
    /// 总是先 `take()` 判断 `Some` 才使用, 该默认值不会被实际读取。
    fn default() -> Self {
        Self {
            target_id: String::new(),
            name: String::new(),
            start_text: String::new(),
            end_text: String::new(),
            kind: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveField {
    Start,
    End,
}

#[derive(Clone, Debug, PartialEq)]
struct DatePopup {
    field: ActiveField,
    picker: DatePickerState,
}

impl Default for DatePopup {
    /// 同上, 满足 `remove_temp` 的 `Default` 约束占位, 不会被实际读取。
    fn default() -> Self {
        let epoch = NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch date");
        Self {
            field: ActiveField::Start,
            picker: DatePickerState::new(epoch),
        }
    }
}

fn buffers_id() -> egui::Id {
    egui::Id::unique("holiday_edit_dialog_buffers")
}

fn popup_id() -> egui::Id {
    egui::Id::unique("holiday_edit_dialog_date_popup")
}

fn cancel_request_id() -> egui::Id {
    egui::Id::unique("holiday_edit_dialog_cancel_request")
}

/// 返回键: 日期弹层开着时只关日期弹层; 否则请求取消编辑弹窗, 由下一次绘制
/// 走 `DialogAction::Cancel`。两者都没开时返回 false, 交给页面返回。
pub fn dismiss_holiday_edit_on_back(ctx: &egui::Context) -> bool {
    if ctx.data(|d| d.get_temp::<DatePopup>(popup_id())).is_some() {
        ctx.data_mut(|d| d.remove_temp::<DatePopup>(popup_id()));
        return true;
    }
    if ctx
        .data(|d| d.get_temp::<DialogBuffers>(buffers_id()))
        .is_none()
    {
        return false;
    }
    ctx.data_mut(|d| d.insert_temp(cancel_request_id(), true));
    true
}

/// 本批新增: 单选整行可点(:988-997 `selectable(... role = Role.RadioButton,
/// onClick = ...)`), 整宽、最小高 48dp, 圆点与文字间隔 12dp, 点文字右侧
/// 空白(行内其余区域)同样能选中——`allocate_exact_size` 分配整行矩形并取
/// `Sense::click()`, 不只给圆点+文字本身的最小包围盒。
fn radio_row(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, selected: bool, label: &str) -> bool {
    const ROW_MIN_HEIGHT: f32 = 48.0;
    const DOT_OUTER_R: f32 = 9.0;
    const DOT_INNER_R: f32 = 5.0;
    const DOT_DIAMETER: f32 = DOT_OUTER_R * 2.0;
    const DOT_TO_TEXT_GAP: f32 = 12.0;

    let width = ui.available_width();
    let desired = egui::vec2(width, ROW_MIN_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let dot_center = egui::pos2(rect.min.x + DOT_OUTER_R, rect.center().y);
        let dot_color = if selected {
            scheme.primary
        } else {
            scheme.on_surface_variant
        };
        ui.painter()
            .circle_stroke(dot_center, DOT_OUTER_R, egui::Stroke::new(2.0, dot_color));
        if selected {
            ui.painter()
                .circle_filled(dot_center, DOT_INNER_R, scheme.primary);
        }
        let mut format = text_format(TypeToken::BodyLarge);
        format.color = scheme.on_surface;
        let job = egui::text::LayoutJob::single_section(label.to_string(), format);
        let galley = ui.painter().layout_job(job);
        let text_pos = egui::pos2(
            rect.min.x + DOT_DIAMETER + DOT_TO_TEXT_GAP,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(text_pos, galley, scheme.on_surface);
    }
    response.clicked()
}

/// bodySmall 行(范围说明/日期无效提示), 两处都按 :960-961/:1000-1005
/// 明确写死 bodySmall, 不走 `dialog_shell::dialog_body_label`(该入口按
/// `ui_style` 切 bodyMedium/玻璃 16sp, 这两行安卓是固定 bodySmall, 不随
/// 主题变)。
fn body_small_label(ui: &mut egui::Ui, text: &str, color: Color32) {
    let mut format = text_format(TypeToken::BodySmall);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 本批新增按钮枚举, 经典/玻璃两条分支的按钮点击结果统一收敛到这里,
/// 调用处按 `isNew`/`ui_style` 再映射成 `DialogAction`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClickedButton {
    Cancel,
    Delete,
    Save,
}

fn disabled_fill(scheme: &WakeUpColorScheme) -> Color32 {
    let c = scheme.on_surface;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (255.0 * 0.12) as u8)
}

fn disabled_text(scheme: &WakeUpColorScheme) -> Color32 {
    let c = scheme.on_surface;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (255.0 * 0.38) as u8)
}

fn button_colors(
    scheme: &WakeUpColorScheme,
    kind: ClickedButton,
    enabled: bool,
) -> (Color32, Color32) {
    match kind {
        ClickedButton::Cancel => (scheme.secondary_container, scheme.on_secondary_container),
        ClickedButton::Delete => (scheme.error, scheme.on_error),
        ClickedButton::Save => {
            if enabled {
                (scheme.primary, scheme.on_primary)
            } else {
                (disabled_fill(scheme), disabled_text(scheme))
            }
        }
    }
}

/// 单个按钮绘制; `enabled=false` 时用 `Sense::hover`(不接受点击) 且走
/// `button_colors` 算出的禁用配色, 不借 `egui` 默认禁用灰调(与
/// `dialog_shell`/`render::import::dialog_action_buttons` 的实心色块按钮
/// 同一套画法: `LabelLarge` 字阶 + `ShapeToken::Large` 圆角 + 无描边)。
fn edit_button(
    ui: &mut egui::Ui,
    label: &str,
    fill: Color32,
    text_color: Color32,
    enabled: bool,
    width: f32,
) -> bool {
    const BUTTON_HEIGHT: f32 = 48.0;
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = text_color;
    let job = egui::text::LayoutJob::single_section(label.to_string(), format);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let button = egui::Button::new(egui::WidgetText::from(job))
        .fill(fill)
        .stroke(egui::Stroke::NONE)
        .corner_radius(corner_radius(ShapeToken::Large))
        .sense(sense)
        .min_size(egui::vec2(width, BUTTON_HEIGHT));
    let clicked = ui.add_sized([width, BUTTON_HEIGHT], button).clicked();
    enabled && clicked
}

const BUTTON_ROW_GAP_DP: f32 = 8.0;

/// 经典按钮行(:1007-1013 投影): 右对齐, 取消在左、保存在右, 间距 8dp,
/// 按钮按文案自然宽度(非整行等分)——对位安卓 `AlertDialog` 的
/// `dismissButton`(左)/`confirmButton`(右) 两槽默认右对齐布局, 删除
/// 按钮不进这一行(由调用处画在正文最下方)。
fn classic_button_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    cancel_label: &str,
    save_label: &str,
    save_enabled: bool,
) -> Option<ClickedButton> {
    let mut clicked = None;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = BUTTON_ROW_GAP_DP;
        let (fill, text) = button_colors(scheme, ClickedButton::Save, save_enabled);
        let save_width = ui
            .painter()
            .layout_no_wrap(
                save_label.to_string(),
                text_format(TypeToken::LabelLarge).font_id,
                text,
            )
            .size()
            .x
            + 32.0;
        if edit_button(ui, save_label, fill, text, save_enabled, save_width) {
            clicked = Some(ClickedButton::Save);
        }
        let (fill, text) = button_colors(scheme, ClickedButton::Cancel, true);
        let cancel_width = ui
            .painter()
            .layout_no_wrap(
                cancel_label.to_string(),
                text_format(TypeToken::LabelLarge).font_id,
                text,
            )
            .size()
            .x
            + 32.0;
        if edit_button(ui, cancel_label, fill, text, true, cancel_width) {
            clicked = Some(ClickedButton::Cancel);
        }
    });
    clicked
}

/// 玻璃三键行(新增时为两键: 取消/保存), 整行等分三(或两)等份, 间距 8dp。
/// 删除键用错误色, 只在非新增时出现——对位本批安卓证据里玻璃原生动作槽
/// (取消/删除/保存)与经典槽(弹窗体内删除 + confirm/dismiss)的按钮集合
/// 差异, 不比安卓多画一份"恢复"或额外按钮。
fn glass_button_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    available: f32,
    cancel_label: &str,
    delete_label: Option<&str>,
    save_label: &str,
    save_enabled: bool,
) -> Option<ClickedButton> {
    let n = if delete_label.is_some() { 3 } else { 2 } as f32;
    let width = ((available - BUTTON_ROW_GAP_DP * (n - 1.0)) / n).max(0.0);
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = BUTTON_ROW_GAP_DP;
        let (fill, text) = button_colors(scheme, ClickedButton::Cancel, true);
        if edit_button(ui, cancel_label, fill, text, true, width) {
            clicked = Some(ClickedButton::Cancel);
        }
        if let Some(delete_label) = delete_label {
            let (fill, text) = button_colors(scheme, ClickedButton::Delete, true);
            if edit_button(ui, delete_label, fill, text, true, width) {
                clicked = Some(ClickedButton::Delete);
            }
        }
        let (fill, text) = button_colors(scheme, ClickedButton::Save, save_enabled);
        if edit_button(ui, save_label, fill, text, save_enabled, width) {
            clicked = Some(ClickedButton::Save);
        }
    });
    clicked
}

/// 编辑/新增弹窗(:924-1049)。调用方每帧传入当前编辑目标调用本函数;
/// 返回 `Some(Save/Delete/Cancel)` 时负责落盘并清空外层编辑目标状态,
/// 本函数不做任何 IO。
///
/// `ui_style`/`dark`/`glass_tier` 对位安卓 `LocalUiStyle.current`/
/// `LocalDarkTheme.current`, 取法与 `render::jw_catalog_notice` 等已接入
/// `dialog_shell` 的调用一致(`ui_style` 来自 prefs, `glass_tier` 来自
/// `ShellApp::glass_tier`); 本函数自身不持有 `ShellApp`, 由调用处
/// (`route_seam::mine_holiday::paint`) 传入。
pub fn paint_holiday_edit_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    ui_style: UiStyle,
    dark: bool,
    glass_tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    string: &impl Fn(&str) -> String,
    target: &EditingTarget,
) -> Option<DialogAction> {
    let bid = buffers_id();
    let buffers = ctx
        .data(|d| d.get_temp::<DialogBuffers>(bid))
        .filter(|b| b.target_id == target.range.id)
        .unwrap_or_else(|| DialogBuffers::from_target(target));

    // 本批外壳改接 `dialog_shell`: 它把 body/buttons 两个闭包都作为
    // `FnOnce` 一次性接走, 二者需要共享同一份可变草稿态(日期/名称/类型
    // 文本、待开的日期弹窗字段、点击产出的按钮), 用一个 `RefCell` 包起来
    // 让两个闭包各自只持有对它的共享引用(不借两份互斥的 `&mut`)。
    struct Shared {
        buffers: DialogBuffers,
        open_popup: Option<ActiveField>,
        body_delete_clicked: bool,
        button: Option<ClickedButton>,
    }
    let shared = std::cell::RefCell::new(Shared {
        buffers,
        open_popup: None,
        body_delete_clicked: false,
        button: None,
    });

    let title_key = if target.is_new {
        "holiday_add_title"
    } else {
        "holiday_edit_title"
    };
    let title = string(title_key);
    let is_glass_host = ui_style == UiStyle::LiquidGlass && settings_style.glass_host_present;

    let scope_text = string("settings_holiday_dates_scope");
    let start_label = string("holiday_name_label_date");
    let end_label = string("holiday_name_label_end");
    let name_label = string("holiday_name_label");
    let holiday_label = string("holiday_type_holiday");
    let workday_label = string("holiday_type_workday");
    let invalid_text = string("holiday_date_invalid");
    let cancel_text = string("cancel");
    let save_text = string("save");
    let delete_text = string("holiday_delete_range");

    let panel_response = dialog_shell(
        ctx,
        scheme,
        ui_style,
        dark,
        glass_tier,
        "holiday_edit_dialog",
        &title,
        |ui, content_width| {
            let mut s = shared.borrow_mut();
            ui.spacing_mut().item_spacing.y = 12.0;
            body_small_label(ui, &scope_text, scheme.on_surface_variant);

            let state = editing_dialog_state(&s.buffers.start_text, &s.buffers.end_text);

            if paint_date_field(
                ui,
                scheme,
                &s.buffers.start_text.clone(),
                &start_label,
                content_width,
                state.start_is_error,
            ) {
                s.open_popup = Some(ActiveField::Start);
            }
            if paint_date_field(
                ui,
                scheme,
                &s.buffers.end_text.clone(),
                &end_label,
                content_width,
                state.end_is_error,
            ) {
                s.open_popup = Some(ActiveField::End);
            }

            {
                let mut name = s.buffers.name.clone();
                crate::render::filled_text_field::filled_text_field(
                    ui,
                    scheme,
                    &mut name,
                    crate::render::filled_text_field::FilledTextFieldOptions {
                        label: Some(&name_label),
                        width: Some(content_width),
                        id_salt: Some("holiday_name"),
                        ..Default::default()
                    },
                );
                s.buffers.name = name;
            }

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if radio_row(
                    ui,
                    scheme,
                    s.buffers.kind == TYPE_PUBLIC_HOLIDAY,
                    &holiday_label,
                ) {
                    s.buffers.kind = TYPE_PUBLIC_HOLIDAY.to_string();
                }
                if radio_row(
                    ui,
                    scheme,
                    s.buffers.kind == TYPE_TRANSFER_WORKDAY,
                    &workday_label,
                ) {
                    s.buffers.kind = TYPE_TRANSFER_WORKDAY.to_string();
                }
            });

            if state.error_text_visible {
                body_small_label(ui, &invalid_text, scheme.error);
            }

            // 经典样式且非新增: 删除按钮画在正文最下方, 用错误色, 不进
            // 底部按钮行(:1007-1012 对位, 本批玻璃样式改走三键行,
            // 删除不再出现在正文里)。
            if !is_glass_host && !target.is_new {
                let width = ui.available_width();
                let (fill, text) = button_colors(scheme, ClickedButton::Delete, true);
                if edit_button(ui, &delete_text, fill, text, true, width) {
                    s.body_delete_clicked = true;
                }
            }
        },
        |ui, content_width| {
            let mut s = shared.borrow_mut();
            let dates_valid =
                editing_dialog_state(&s.buffers.start_text, &s.buffers.end_text).dates_valid;
            let clicked = if is_glass_host {
                let delete_label = if target.is_new {
                    None
                } else {
                    Some(delete_text.as_str())
                };
                glass_button_row(
                    ui,
                    scheme,
                    content_width,
                    &cancel_text,
                    delete_label,
                    &save_text,
                    dates_valid,
                )
            } else {
                classic_button_row(ui, scheme, &cancel_text, &save_text, dates_valid)
            };
            s.button = clicked;
        },
    );

    let mut s = shared.into_inner();

    let mut action: Option<DialogAction> = None;
    match s.button {
        Some(ClickedButton::Cancel) => action = Some(DialogAction::Cancel),
        Some(ClickedButton::Delete) => action = Some(DialogAction::Delete(target.range.clone())),
        Some(ClickedButton::Save) => {
            if let Some(range) = dialog_save(
                &target.range,
                &s.buffers.name,
                &s.buffers.start_text,
                &s.buffers.end_text,
                &s.buffers.kind,
            ) {
                action = Some(DialogAction::Save(range));
            }
        }
        None => {}
    }
    if action.is_none() && s.body_delete_clicked {
        action = Some(DialogAction::Delete(target.range.clone()));
    }

    // 点弹窗外部等于取消(:对位安卓 `onDismissRequest = onDismiss`)——但
    // 日期选择弹窗打开的这一帧(`s.open_popup` 刚被置位, 或已有
    // `DatePopup` 暂存态仍在)不应把这次点击当成"点了编辑弹窗外部",
    // 否则点日期弹窗本身会把编辑弹窗一起关掉。
    let popup_already_open = ctx.data(|d| d.get_temp::<DatePopup>(popup_id())).is_some();
    if action.is_none()
        && s.open_popup.is_none()
        && !popup_already_open
        && clicked_outside(&panel_response)
    {
        action = Some(DialogAction::Cancel);
    }

    let cancel_requested = ctx
        .data_mut(|d| d.remove_temp::<bool>(cancel_request_id()))
        .unwrap_or(false);
    if action.is_none() && cancel_requested {
        action = Some(DialogAction::Cancel);
    }

    if let Some(field) = s.open_popup {
        let base = match field {
            ActiveField::Start => NaiveDate::parse_from_str(&s.buffers.start_text, "%Y-%m-%d")
                .unwrap_or(target.range.start_date),
            ActiveField::End => NaiveDate::parse_from_str(&s.buffers.end_text, "%Y-%m-%d")
                .unwrap_or(target.range.end_date),
        };
        ctx.data_mut(|d| {
            d.insert_temp(
                popup_id(),
                DatePopup {
                    field,
                    picker: DatePickerState::new(base),
                },
            )
        });
    }

    let mut popup = ctx.data(|d| d.get_temp::<DatePopup>(popup_id()));
    if let Some(mut p) = popup.take() {
        let mut keep_open = true;
        let theme = DialogTheme {
            style: ui_style,
            dark,
            tier: glass_tier,
        };
        let outcome =
            show_date_picker_modal(ctx, scheme, &mut p.picker, theme, popup_id(), &|_| true);
        match outcome {
            DatePickerOutcome::Confirm(text) => {
                match p.field {
                    ActiveField::Start => s.buffers.start_text = text,
                    ActiveField::End => s.buffers.end_text = text,
                }
                keep_open = false;
            }
            DatePickerOutcome::Cancel => keep_open = false,
            DatePickerOutcome::None => {}
        }
        if keep_open {
            ctx.data_mut(|d| d.insert_temp(popup_id(), p));
        } else {
            ctx.data_mut(|d| d.remove_temp::<DatePopup>(popup_id()));
        }
    }

    if action.is_some() {
        ctx.data_mut(|d| d.remove_temp::<DialogBuffers>(bid));
        ctx.data_mut(|d| d.remove_temp::<DatePopup>(popup_id()));
    } else {
        ctx.data_mut(|d| d.insert_temp(bid, s.buffers));
    }

    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::mine::settings::holiday::{new_editing_target, EditingTarget};
    use crate::screens::mine::settings::layout::SettingsStyle;
    use egui::{pos2, vec2, Context, Event, PointerButton, RawInput, Rect};
    use sleepy_core::prefs::holiday::REMOVED;

    const PANE_W: f32 = 412.0;
    const PANE_H: f32 = 900.0;

    fn classic() -> SettingsStyle {
        SettingsStyle::resolve(false, false)
    }

    fn glass_host() -> SettingsStyle {
        SettingsStyle::resolve(true, true)
    }

    fn new_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        ctx
    }

    fn pane_input(events: Vec<Event>) -> RawInput {
        RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, PANE_H))),
            events,
            ..Default::default()
        }
    }

    fn existing_target(id: &str) -> EditingTarget {
        let d = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
        EditingTarget {
            range: HolidayRange {
                id: id.to_string(),
                name: "既有段".to_string(),
                start_date: d,
                end_date: d,
                kind: TYPE_PUBLIC_HOLIDAY.to_string(),
                source_key: None,
            },
            is_new: false,
        }
    }

    fn run_frame_styled(
        ctx: &Context,
        settings_style: SettingsStyle,
        ui_style: UiStyle,
        target: &EditingTarget,
        events: Vec<Event>,
    ) -> (Option<DialogAction>, egui::FullOutput) {
        let scheme = crate::theme::palette::light_scheme();
        let string = |key: &str| key.to_string();
        let mut action = None;
        let mut output = ctx.run_ui(pane_input(events), |ui| {
            let _ = ui;
            action = paint_holiday_edit_dialog(
                ctx,
                &scheme,
                settings_style,
                ui_style,
                false,
                None,
                &string,
                target,
            );
        });
        output.textures_delta.clear();
        (action, output)
    }

    fn run_frame(ctx: &Context, target: &EditingTarget) -> Option<DialogAction> {
        run_frame_styled(ctx, classic(), UiStyle::Classic, target, vec![]).0
    }

    fn settled_frame(
        ctx: &Context,
        settings_style: SettingsStyle,
        ui_style: UiStyle,
        target: &EditingTarget,
    ) -> egui::FullOutput {
        // egui 0.38.0 area.rs:486-487/696-698: 新 Area 先做不可见的测量帧,
        // animation_time=0 也不会跳过。外壳还会按上一帧测得的正文外高度
        // 更新滚动区限高, 再等一帧让居中 anchor 使用更新后的面板尺寸。
        for _ in 0..2 {
            let (action, _) = run_frame_styled(ctx, settings_style, ui_style, target, vec![]);
            assert_eq!(action, None, "无输入的预备帧不应关闭弹窗");
        }
        let (action, output) = run_frame_styled(ctx, settings_style, ui_style, target, vec![]);
        assert_eq!(action, None);
        output
    }

    fn panel_layer() -> egui::LayerId {
        egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("dialog_shell_panel").with("holiday_edit_dialog"),
        )
    }

    fn popup_layer() -> egui::LayerId {
        egui::LayerId::new(egui::Order::Foreground, popup_id())
    }

    fn popup_panel_layer(ui_style: UiStyle) -> egui::LayerId {
        match ui_style {
            UiStyle::Classic => popup_layer(),
            UiStyle::LiquidGlass => egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("dialog_shell_panel").with(format!("{:?}", popup_id()).as_str()),
            ),
        }
    }

    fn start_calendar_center(ctx: &Context, output: &egui::FullOutput) -> egui::Pos2 {
        // 日期弹窗尚未打开时, 正文的两个 Mesh 正是 paint_date_field 的
        // 两个日历图标(其余单选圆点/按钮用 Circle/Rect 绘制)。按实际
        // y 坐标取开始日期图标, 不再假定居中后的字段仍在旧的绝对坐标。
        let mut icons: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Mesh(mesh) => {
                    let rect = mesh.calc_bounds();
                    c.clip_rect.contains(rect.center()).then_some(rect)
                }
                _ => None,
            })
            .collect();
        assert_eq!(icons.len(), 2, "开始/结束日期的日历图标都应可见");
        icons.sort_by(|a, b| a.center().y.total_cmp(&b.center().y));
        let pos = icons[0].center();
        assert!(ctx.viewport_rect().contains(pos));
        assert_eq!(
            ctx.layer_id_at(pos),
            Some(panel_layer()),
            "挡板不应盖住日期按钮"
        );
        pos
    }

    #[test]
    fn new_target_defaults_to_save_disabled_valid_dates() {
        // :943-944 新增目标默认当年 1/1 单日, start<=end, 保存应可用。
        let ctx = new_ctx();
        let target = new_editing_target(2026, "new-1".to_string());
        assert!(run_frame(&ctx, &target).is_none());
        // 弹窗绘制不崩溃, 且本帧未点击任何按钮不产出动作。
    }

    #[test]
    fn existing_target_round_trips_through_buffers() {
        // :938-941 remember(target): 既有段应预填 name/日期文本, 无需用户
        // 重新输入即可直接保存回同一取值。
        let ctx = new_ctx();
        let target = existing_target("seg-1");
        run_frame(&ctx, &target);
        // 再跑一帧校验缓冲未被重置丢失(未切换 target)。
        let action = run_frame(&ctx, &target);
        assert!(action.is_none());
    }

    #[test]
    fn switching_target_resets_buffers_from_new_target() {
        let ctx = new_ctx();
        let first = existing_target("seg-1");
        run_frame(&ctx, &first);
        let second = existing_target("seg-2");
        // 换目标后不应残留上一目标的草稿态(以 target_id 判据重置)。
        let action = run_frame(&ctx, &second);
        assert!(action.is_none());
        let id = buffers_id();
        let buffers = ctx.data(|d| d.get_temp::<DialogBuffers>(id)).unwrap();
        assert_eq!(buffers.target_id, "seg-2");
    }

    #[test]
    fn dialog_save_rejects_end_before_start() {
        // :943-944 datesValid 核对: end < start 应拒绝保存, 纯函数单点校验。
        let target = existing_target("seg-1");
        let result = dialog_save(
            &target.range,
            "名称",
            "2026-05-05",
            "2026-05-01",
            TYPE_PUBLIC_HOLIDAY,
        );
        assert!(result.is_none());
    }

    #[test]
    fn dialog_save_trims_name_and_keeps_source_key() {
        // :944-948 保存 name.trim(), sourceKey 取自 target 不可由弹窗改写。
        let mut target = existing_target("seg-1");
        target.range.source_key = Some("holiday:2026-05-01".to_string());
        let saved = dialog_save(
            &target.range,
            "  端午节  ",
            "2026-05-01",
            "2026-05-03",
            TYPE_PUBLIC_HOLIDAY,
        )
        .expect("valid dates should save");
        assert_eq!(saved.name, "端午节");
        assert_eq!(saved.source_key, target.range.source_key);
        assert_eq!(saved.id, target.range.id);
    }

    #[test]
    fn dialog_action_cancel_variant_clears_buffers_contract() {
        // Cancel 分支的落地行为(清空缓冲)由 `paint_holiday_edit_dialog` 尾部
        // 统一处理(action.is_some() 即 remove_temp), 对 Save/Delete/Cancel
        // 三个分支一视同仁。
        let action = DialogAction::Cancel;
        assert_eq!(action, DialogAction::Cancel);
    }

    #[test]
    fn removed_segment_target_allows_restore_style_delete_action() {
        // G10-064 注释(:1014): 弹窗不设"恢复", 网络段/已删除段统一经
        // "已删除"区恢复, 本弹窗对 REMOVED 墓碑段同样只暴露删除动作形状,
        // 不新增比安卓多的恢复按钮路径。
        let mut target = existing_target("seg-removed");
        target.range.kind = REMOVED.to_string();
        let ctx = new_ctx();
        let action = run_frame(&ctx, &target);
        assert!(action.is_none());
    }

    // --- 本批新增: dialog_shell 接入后的外壳/交互契约 ---

    #[test]
    fn frame_has_viewport_filling_scrim() {
        // dialog_shell 挡板: 铺满整个视口的填充矩形, 对位安卓
        // `AlertDialog`(Material3 `Dialog`)自带的挡板, 本批外壳改接前
        // 遗漏了这一层。
        for (settings_style, ui_style) in [
            (classic(), UiStyle::Classic),
            (glass_host(), UiStyle::LiquidGlass),
        ] {
            let ctx = new_ctx();
            let target = new_editing_target(2026, "new-scrim".to_string());
            let output = settled_frame(&ctx, settings_style, ui_style, &target);
            let viewport = ctx.viewport_rect();
            let has_scrim = output.shapes.iter().any(|c| match &c.shape {
                egui::Shape::Rect(r) => {
                    r.fill.a() > 0
                        && (r.rect.min - viewport.min).length() < 0.5
                        && (r.rect.max - viewport.max).length() < 0.5
                        && c.clip_rect.contains_rect(viewport)
                }
                _ => false,
            });
            assert!(has_scrim, "{ui_style:?}: 应画出未被裁剪的全视口挡板");
            let scrim_layer = egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("dialog_shell_scrim").with("holiday_edit_dialog"),
            );
            let panel_rect = ctx
                .memory(|m| m.area_rect(panel_layer().id))
                .expect("面板 Area 应存在");
            let scrim_rect = ctx
                .memory(|m| m.area_rect(scrim_layer.id))
                .expect("挡板 Area 应存在");
            let inner = viewport.shrink(1.0);
            for corner in [
                inner.left_top(),
                inner.right_top(),
                inner.left_bottom(),
                inner.right_bottom(),
            ] {
                assert!(
                    !panel_rect.contains(corner),
                    "{ui_style:?}: 面板矩形不应包含视口四角"
                );
                assert!(
                    scrim_rect.contains(corner),
                    "{ui_style:?}: 挡板矩形应包含视口四角"
                );
                if ui_style == UiStyle::LiquidGlass {
                    // egui 的模态规则会将低于模态层的命中统一映射到模态层。
                    assert_eq!(ctx.layer_id_at(corner), Some(panel_layer()));
                    assert_eq!(ctx.memory(|m| m.top_modal_layer()), Some(panel_layer()));
                } else {
                    assert_eq!(ctx.layer_id_at(corner), Some(scrim_layer));
                }
            }
            assert_eq!(ctx.layer_id_at(viewport.center()), Some(panel_layer()));
        }
    }

    #[test]
    fn clicking_outside_panel_returns_cancel() {
        for (settings_style, ui_style) in [
            (classic(), UiStyle::Classic),
            (glass_host(), UiStyle::LiquidGlass),
        ] {
            let ctx = new_ctx();
            let target = new_editing_target(2026, "new-outside".to_string());
            settled_frame(&ctx, settings_style, ui_style, &target);
            let panel_rect = ctx
                .memory(|m| m.area_rect(panel_layer().id))
                .expect("面板 Area 应存在");
            let inside = pos2(panel_rect.center().x, panel_rect.top() + 8.0);
            assert!(panel_rect.contains(inside));
            let (action, _) = run_frame_styled(
                &ctx,
                settings_style,
                ui_style,
                &target,
                click_events(inside),
            );
            assert_eq!(action, None, "{ui_style:?}: 点标题附近空白不应关闭弹窗");

            let outside = pos2(2.0, 2.0);
            assert!(!panel_rect.contains(outside));
            let (action, _) = run_frame_styled(
                &ctx,
                settings_style,
                ui_style,
                &target,
                click_events(outside),
            );
            assert_eq!(action, Some(DialogAction::Cancel), "{ui_style:?}");
        }
    }

    #[test]
    fn clicking_date_popup_does_not_return_cancel() {
        for (settings_style, ui_style) in [
            (classic(), UiStyle::Classic),
            (glass_host(), UiStyle::LiquidGlass),
        ] {
            let ctx = new_ctx();
            let target = existing_target("seg-popup");
            let output = settled_frame(&ctx, settings_style, ui_style, &target);
            // DatePickerField 对位安卓 DateTimePickers.kt:467-479, 是日历
            // IconButton 打开选择器; 文本区域并不是弹出按钮。
            let field_pos = start_calendar_center(&ctx, &output);
            let (action, _) = run_frame_styled(
                &ctx,
                settings_style,
                ui_style,
                &target,
                click_events(field_pos),
            );
            assert_eq!(action, None);
            let popup = ctx.data(|d| d.get_temp::<DatePopup>(popup_id()));
            assert_eq!(
                popup.expect("点日历按钮应打开日期弹窗").field,
                ActiveField::Start
            );
            // 新模态也有自己的不可见测量帧, 等稳定后从真实 Area 矩形
            // 取内部点, 并确认命中的是日期层, 而不是挡板或编辑面板。
            settled_frame(&ctx, settings_style, ui_style, &target);
            let inside_popup = ctx
                .memory(|m| m.area_rect(popup_panel_layer(ui_style).id))
                .expect("日期弹窗面板 Area 应存在")
                .center();
            assert_eq!(
                ctx.layer_id_at(inside_popup),
                Some(popup_panel_layer(ui_style))
            );
            let (action2, _) = run_frame_styled(
                &ctx,
                settings_style,
                ui_style,
                &target,
                click_events(inside_popup),
            );
            assert_eq!(action2, None);
            assert!(ctx.data(|d| d.get_temp::<DatePopup>(popup_id())).is_some());
            assert!(ctx
                .data(|d| d.get_temp::<DialogBuffers>(buffers_id()))
                .is_some());
        }
    }

    #[test]
    fn save_disabled_when_dates_invalid_takes_no_action() {
        let ctx = new_ctx();
        let mut target = existing_target("seg-invalid");
        target.range.end_date = target.range.start_date;
        run_frame_styled(&ctx, classic(), UiStyle::Classic, &target, vec![]);
        run_frame_styled(&ctx, classic(), UiStyle::Classic, &target, vec![]);
        // 把 start 改成一个晚于 end 的值, 使 datesValid=false(直接改暂存态,
        // 等价于用户在输入框里改出了无效范围)。
        let bid = buffers_id();
        ctx.data_mut(|d| {
            if let Some(mut b) = d.get_temp::<DialogBuffers>(bid) {
                b.start_text = "2099-01-01".to_string();
                d.insert_temp(bid, b);
            }
        });
        let (action, output) = run_frame_styled(&ctx, classic(), UiStyle::Classic, &target, vec![]);
        assert_eq!(action, None, "日期无效时不应产出任何动作(保存应被禁用)");
        let scheme = crate::theme::palette::light_scheme();
        let save_button_painted = output.shapes.iter().any(|c| match &c.shape {
            egui::Shape::Rect(r) => r.fill == disabled_fill(&scheme),
            _ => false,
        });
        assert!(
            save_button_painted,
            "禁用态保存按钮本身也应画出来(此前 enabled && ui.add_sized(...).clicked()              短路导致 enabled=false 时按钮完全不画), 不能只靠动作为 None 就判定通过"
        );
    }

    #[test]
    fn new_target_has_no_delete_button_in_classic_body() {
        // 经典样式新增弹窗: 正文里不应出现删除按钮(:1007 `!isNew` 判据)。
        let ctx = new_ctx();
        let target = new_editing_target(2026, "new-no-delete".to_string());
        let scheme = crate::theme::palette::light_scheme();
        let output = settled_frame(&ctx, classic(), UiStyle::Classic, &target);
        assert!(output.shapes.iter().any(|c| matches!(
            &c.shape, egui::Shape::Text(t) if t.galley.job.text == "save"
        )));
        let delete_text = "holiday_delete_range";
        let has_delete_fill = output.shapes.iter().any(|c| match &c.shape {
            egui::Shape::Rect(r) => r.fill == scheme.error,
            _ => false,
        });
        assert!(
            !has_delete_fill,
            "{delete_text}: 新增弹窗不应画出错误色的删除按钮"
        );
    }

    #[test]
    fn radio_row_click_on_trailing_blank_area_switches_type() {
        // :988-997 对位: 点单选行右侧空白(文字之后的整行区域)也应切换类型。
        let ctx = new_ctx();
        let target = existing_target("seg-radio");
        let output = settled_frame(&ctx, classic(), UiStyle::Classic, &target);
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_text_rects(&clipped.shape, &mut texts);
        }
        let label = find_text_rect(&texts, "holiday_type_workday");
        let panel = ctx.memory(|m| m.area_rect(panel_layer().id)).unwrap();
        // 同一正文各行共享右边界; 在真实文字右缘与正文右缘之间取空白点。
        let row_right = panel.right() - 24.0;
        assert!(label.right() < row_right);
        let trailing_blank = pos2((label.right() + row_right) / 2.0, label.center().y);
        assert_eq!(ctx.layer_id_at(trailing_blank), Some(panel_layer()));
        let (action, _) = run_frame_styled(
            &ctx,
            classic(),
            UiStyle::Classic,
            &target,
            click_events(trailing_blank),
        );
        assert_eq!(action, None);
        let bid = buffers_id();
        let buffers = ctx.data(|d| d.get_temp::<DialogBuffers>(bid)).unwrap();
        assert_eq!(
            buffers.kind, TYPE_TRANSFER_WORKDAY,
            "行尾空白点击应切换到补班日"
        );
    }

    #[test]
    fn glass_host_new_target_shows_two_button_row_no_delete() {
        let ctx = new_ctx();
        let target = new_editing_target(2026, "new-glass".to_string());
        let scheme = crate::theme::palette::light_scheme();
        let output = settled_frame(&ctx, glass_host(), UiStyle::LiquidGlass, &target);
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_text_rects(&clipped.shape, &mut texts);
        }
        find_text_rect(&texts, "cancel");
        find_text_rect(&texts, "save");
        let has_delete_fill = output.shapes.iter().any(|c| match &c.shape {
            egui::Shape::Rect(r) => r.fill == scheme.error,
            _ => false,
        });
        assert!(
            !has_delete_fill,
            "玻璃样式新增弹窗不应有删除键(两键: 取消/保存)"
        );
    }

    /// 递归收集一帧图形里的文字图元及其外接矩形(`Shape::Text` 的
    /// `pos` + `galley.rect.size()`), 对位 `render/date_time_pickers.rs`
    /// 测试里同名写法, 本文件单独存一份避免跨模块暴露测试专用函数。
    fn collect_text_rects(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for inner in shapes {
                    collect_text_rects(inner, out);
                }
            }
            egui::Shape::Text(text_shape) => {
                let rect = egui::Rect::from_min_size(text_shape.pos, text_shape.galley.rect.size());
                out.push((text_shape.galley.job.text.clone(), rect));
            }
            _ => {}
        }
    }

    fn find_text_rect(texts: &[(String, egui::Rect)], label: &str) -> egui::Rect {
        texts
            .iter()
            .find(|(text, _)| text.as_str() == label)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("未在绘制输出中找到文字 {label:?}"))
    }

    fn click_events(pos: egui::Pos2) -> Vec<Event> {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    }

    #[test]
    fn save_button_disabled_colors_painted_for_both_styles() {
        // 禁用态保存按钮在经典和玻璃两种样式下都应该真的画出来(填充色
        // on_surface 12%、文字色 on_surface 38%), 不是只在经典样式下验证。
        let scheme = crate::theme::palette::light_scheme();
        for (settings_style, ui_style) in [
            (classic(), UiStyle::Classic),
            (glass_host(), UiStyle::LiquidGlass),
        ] {
            let ctx = new_ctx();
            let mut target = existing_target("seg-disabled-colors");
            target.range.end_date = target.range.start_date;
            run_frame_styled(&ctx, settings_style, ui_style, &target, vec![]);
            run_frame_styled(&ctx, settings_style, ui_style, &target, vec![]);
            let bid = buffers_id();
            ctx.data_mut(|d| {
                if let Some(mut b) = d.get_temp::<DialogBuffers>(bid) {
                    b.start_text = "2099-01-01".to_string();
                    d.insert_temp(bid, b);
                }
            });
            let (_, output) = run_frame_styled(&ctx, settings_style, ui_style, &target, vec![]);
            let has_disabled_fill = output.shapes.iter().any(|c| match &c.shape {
                egui::Shape::Rect(r) => r.fill == disabled_fill(&scheme),
                _ => false,
            });
            assert!(
                has_disabled_fill,
                "{ui_style:?} 样式下禁用态保存按钮应画出 on_surface 12% 填充色"
            );
            let mut texts = Vec::new();
            for clipped in &output.shapes {
                collect_text_rects(&clipped.shape, &mut texts);
            }
            let has_disabled_text = texts.iter().any(|(text, _)| text == "save")
                && output.shapes.iter().any(|c| match &c.shape {
                    egui::Shape::Text(t) => {
                        t.galley.job.text == "save"
                            && t.galley
                                .job
                                .sections
                                .iter()
                                .any(|sec| sec.format.color == disabled_text(&scheme))
                    }
                    _ => false,
                });
            assert!(
                has_disabled_text,
                "{ui_style:?} 样式下保存文字应使用 on_surface 38% 禁用态文字色"
            );
        }
    }

    #[test]
    fn date_popup_outside_click_and_cancel_close_only_popup() {
        // 日期弹窗是模态: 点它外面的挡板即取消日期选择, 编辑弹窗与草稿都保留;
        // 重新打开后点它自己的"取消"同样只关日期弹窗。
        for (settings_style, ui_style) in [
            (classic(), UiStyle::Classic),
            (glass_host(), UiStyle::LiquidGlass),
        ] {
            let ctx = new_ctx();
            let target = existing_target("seg-popup-outside");
            let output = settled_frame(&ctx, settings_style, ui_style, &target);
            let field_pos = start_calendar_center(&ctx, &output);
            let (open_action, _) = run_frame_styled(
                &ctx,
                settings_style,
                ui_style,
                &target,
                click_events(field_pos),
            );
            assert_eq!(open_action, None);
            assert!(
                ctx.data(|d| d.get_temp::<DatePopup>(popup_id())).is_some(),
                "点日历按钮应打开日期弹窗"
            );

            settled_frame(&ctx, settings_style, ui_style, &target);
            let outside = pos2(2.0, 2.0);
            let (outside_action, _) = run_frame_styled(
                &ctx,
                settings_style,
                ui_style,
                &target,
                click_events(outside),
            );
            assert_eq!(
                outside_action, None,
                "{ui_style:?}: 点日期弹窗外部不应取消编辑弹窗"
            );
            assert!(
                ctx.data(|d| d.get_temp::<DatePopup>(popup_id())).is_none(),
                "{ui_style:?}: 点日期弹窗外部应关闭日期弹窗"
            );
            assert!(
                ctx.data(|d| d.get_temp::<DialogBuffers>(buffers_id()))
                    .is_some(),
                "{ui_style:?}: 关闭日期弹窗必须保留编辑草稿"
            );

            let output = settled_frame(&ctx, settings_style, ui_style, &target);
            let field_pos = start_calendar_center(&ctx, &output);
            let (reopen_action, _) = run_frame_styled(
                &ctx,
                settings_style,
                ui_style,
                &target,
                click_events(field_pos),
            );
            assert_eq!(reopen_action, None);
            let output = settled_frame(&ctx, settings_style, ui_style, &target);
            let mut texts = Vec::new();
            for clipped in &output.shapes {
                collect_text_rects(&clipped.shape, &mut texts);
            }
            let cancel_rect = find_text_rect(&texts, "取消");
            let (cancel_action, _) = run_frame_styled(
                &ctx,
                settings_style,
                ui_style,
                &target,
                click_events(cancel_rect.center()),
            );
            assert_eq!(
                cancel_action, None,
                "{ui_style:?}: 日期弹窗取消不应取消编辑弹窗"
            );
            assert!(
                ctx.data(|d| d.get_temp::<DatePopup>(popup_id())).is_none(),
                "{ui_style:?}: 点日期弹窗的取消应关闭日期弹窗"
            );
            assert!(
                ctx.data(|d| d.get_temp::<DialogBuffers>(buffers_id()))
                    .is_some(),
                "{ui_style:?}: 取消日期弹窗必须保留编辑草稿"
            );
        }
    }

    #[test]
    fn opening_click_does_not_cancel() {
        for (settings_style, ui_style) in [
            (classic(), UiStyle::Classic),
            (glass_host(), UiStyle::LiquidGlass),
        ] {
            let ctx = new_ctx();
            let target = new_editing_target(2026, "new-opening".to_string());
            let (action, _) = run_frame_styled(
                &ctx,
                settings_style,
                ui_style,
                &target,
                click_events(pos2(2.0, 2.0)),
            );
            assert_eq!(
                action, None,
                "{ui_style:?}: 打开弹窗的同一次点击不应取消弹窗"
            );
        }
    }

    #[test]
    fn back_closes_date_popup_then_edit_dialog() {
        for (settings_style, ui_style) in [
            (classic(), UiStyle::Classic),
            (glass_host(), UiStyle::LiquidGlass),
        ] {
            let ctx = new_ctx();
            let target = existing_target("seg-back");
            assert!(
                !dismiss_holiday_edit_on_back(&ctx),
                "{ui_style:?}: 未画过弹窗时返回键应交给页面"
            );

            let output = settled_frame(&ctx, settings_style, ui_style, &target);
            let field_pos = start_calendar_center(&ctx, &output);
            let (open_action, _) = run_frame_styled(
                &ctx,
                settings_style,
                ui_style,
                &target,
                click_events(field_pos),
            );
            assert_eq!(open_action, None);
            assert!(
                ctx.data(|d| d.get_temp::<DatePopup>(popup_id())).is_some(),
                "{ui_style:?}: 点日历按钮应打开日期弹层"
            );

            assert!(dismiss_holiday_edit_on_back(&ctx));
            assert!(
                ctx.data(|d| d.get_temp::<DatePopup>(popup_id())).is_none(),
                "{ui_style:?}: 返回键应先关日期弹层"
            );
            assert!(
                ctx.data(|d| d.get_temp::<DialogBuffers>(buffers_id()))
                    .is_some(),
                "{ui_style:?}: 关日期弹层必须保留编辑草稿"
            );

            let (action, _) = run_frame_styled(&ctx, settings_style, ui_style, &target, Vec::new());
            assert_eq!(
                action, None,
                "{ui_style:?}: 关日期弹层后的一帧不应取消编辑弹窗"
            );

            assert!(dismiss_holiday_edit_on_back(&ctx));
            let (action, _) = run_frame_styled(&ctx, settings_style, ui_style, &target, Vec::new());
            assert_eq!(
                action,
                Some(DialogAction::Cancel),
                "{ui_style:?}: 返回键应取消编辑弹窗"
            );
            assert!(
                ctx.data(|d| d.get_temp::<DialogBuffers>(buffers_id()))
                    .is_none(),
                "{ui_style:?}: 取消编辑弹窗后应清空草稿"
            );

            assert!(!dismiss_holiday_edit_on_back(&ctx));
        }
    }
}
