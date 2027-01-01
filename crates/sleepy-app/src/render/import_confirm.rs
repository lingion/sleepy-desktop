//! P05 导入确认绘制。会话及落库由宿主持有，入口可由截图和集成测试直接调用。
//! 安卓 b356e2349 ImportSheet.kt:619-675。

use crate::render::dialog_actions::{
    dialog_action_layout, dialog_action_required_width, show_dialog_actions,
    show_glass_dialog_actions, DialogActionChoice, DialogActionLayout, DialogActionSpec,
};
use crate::render::dialog_shell::{dismiss_requested, themed_dialog, DialogTheme};
use crate::render::filled_text_field::{filled_text_field, FilledTextFieldOptions};
use crate::render::strings::resolve_string;
use crate::screens::manage::edit_table::{
    EditTableForm, TimeSlotEditorMode, TimeSlotEditorUiState,
};
use crate::shell::nav::UiStyle;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_core::format::native_parser::ParsedPeriodTable;
use sleepy_core::model::PeriodTable;
use sleepy_core::time_table::{
    build_time_json_from_rows, effective_rows_for_confirm, parse_time_slot_rows,
};
use sleepy_jw::pipeline::preview::ImportPreview;
use sleepy_jw::pipeline::smart_config::{resolve_auto_period_config, SmartPeriodConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportConfirmAction {
    Confirm,
    Dismiss,
}

/// 两个主题都消费公共动作组件。经典分开传启用态，空名字时仍可取消。
fn confirm_actions(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
    width: f32,
    confirm: &str,
    valid: bool,
    busy: bool,
) -> Option<ImportConfirmAction> {
    let cancel = resolve_string("cancel");
    let choice = if theme.style == UiStyle::LiquidGlass {
        ui.add_enabled_ui(!busy, |ui| {
            show_glass_dialog_actions(
                ui,
                scheme,
                &DialogActionSpec {
                    dismiss: Some(&cancel),
                    third: None,
                    confirm,
                    destructive: false,
                    third_destructive: false,
                },
                width,
                valid && !busy,
            )
        })
        .inner
    } else {
        let required = [
            dialog_action_required_width(&cancel),
            dialog_action_required_width(confirm),
        ];
        let layout = dialog_action_layout(&required, 8.0, width);
        let mut choice = None;
        let mut draw = |ui: &mut egui::Ui, widths: &[f32]| {
            for (index, label) in [cancel.as_str(), confirm].iter().enumerate() {
                let mut colors = *scheme;
                if index == 0 {
                    colors.primary = scheme.secondary_container;
                    colors.on_primary = scheme.on_secondary_container;
                }
                let spec = DialogActionSpec {
                    dismiss: None,
                    third: None,
                    confirm: label,
                    destructive: false,
                    third_destructive: false,
                };
                let clicked = ui
                    .add_enabled_ui(!busy && (index == 0 || valid), |ui| {
                        show_dialog_actions(ui, &colors, &spec, widths[index])
                    })
                    .inner;
                if clicked.is_some() {
                    choice = Some(if index == 0 {
                        DialogActionChoice::Dismiss
                    } else {
                        DialogActionChoice::Confirm
                    });
                }
            }
        };
        match layout {
            DialogActionLayout::Horizontal(widths) => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    draw(ui, &widths);
                });
            }
            DialogActionLayout::Vertical(width) => {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    draw(ui, &[width, width]);
                });
            }
        }
        choice
    };
    match choice {
        Some(DialogActionChoice::Confirm) if valid && !busy => Some(ImportConfirmAction::Confirm),
        Some(DialogActionChoice::Dismiss) if !busy => Some(ImportConfirmAction::Dismiss),
        _ => None,
    }
}

fn label(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    let mut format = text_format(TypeToken::BodyMedium);
    format.color = color;
    ui.label(egui::text::LayoutJob::single_section(
        text.to_owned(),
        format,
    ));
}

/// 名称查重范围是课表与作息表的名字并集；确认只返回动作，不建空课表。
pub fn show_pure_period_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
    name: &mut String,
    existing_names: &[String],
    applying: bool,
) -> Option<ImportConfirmAction> {
    let native = theme.style == UiStyle::LiquidGlass;
    let confirm = resolve_string("period_table_import_confirm");
    let (response, action) = themed_dialog(
        ctx,
        scheme,
        theme,
        egui::Id::unique("p05_pure_period"),
        &resolve_string("period_table_import_title"),
        |ui, width| {
            ui.spacing_mut().item_spacing.y = 12.0;
            label(
                ui,
                &resolve_string("period_table_import_body"),
                scheme.on_surface_variant,
            );
            let field_label = resolve_string("period_table_name_label");
            let error = resolve_string("period_table_name_taken");
            let taken = sleepy_jw::pipeline::import_policy::is_table_name_taken(
                name.trim(),
                existing_names,
                &[],
            );
            ui.add_enabled_ui(!applying, |ui| {
                filled_text_field(
                    ui,
                    scheme,
                    name,
                    FilledTextFieldOptions {
                        label: Some(&field_label),
                        error: taken,
                        supporting_text: taken.then_some(error.as_str()),
                        width: Some(width),
                        ..Default::default()
                    },
                );
            });
            let valid = !sleepy_core::format::kotlin_is_blank(name)
                && !sleepy_jw::pipeline::import_policy::is_table_name_taken(
                    name.trim(),
                    existing_names,
                    &[],
                );
            let classic = if native {
                None
            } else {
                ui.add_space(12.0);
                confirm_actions(ui, scheme, theme, width, &confirm, valid, applying)
            };
            (valid, classic)
        },
        |ui, width, (valid, classic)| {
            if native {
                confirm_actions(ui, scheme, theme, width, &confirm, valid, applying)
            } else {
                classic
            }
        },
    );
    action.or_else(|| {
        (!applying && dismiss_requested(&response)).then_some(ImportConfirmAction::Dismiss)
    })
}

/// 确认草稿由宿主跨帧持有；编辑器及智能配置与管理页共用。
pub struct ImportConfirmationState {
    pub form: EditTableForm,
    pub editor: TimeSlotEditorUiState,
    pub selected_bind: Option<i64>,
    pub error: Option<String>,
    pub from_jw: bool,
    /// 教务解析时的默认名字；用户清空名称后合成选项仍保留可读名字。
    pub default_table_name: String,
}

impl ImportConfirmationState {
    pub fn from_preview(preview: &ImportPreview, from_jw: bool) -> Self {
        let parsed = &preview.parse_result;
        let rows = parse_time_slot_rows(&parsed.time_json);
        let config = resolve_auto_period_config(&rows, None).unwrap_or_else(|| SmartPeriodConfig {
            total_periods: (rows.len() as i32).max(1),
            start_time: rows
                .first()
                .map(|row| row.start.clone())
                .filter(|time| !sleepy_core::format::kotlin_is_blank(time))
                .unwrap_or_else(|| "08:00".into()),
            ..Default::default()
        });
        Self {
            form: EditTableForm {
                name: parsed.table_name.clone(),
                start_date: parsed.start_date.clone(),
                max_week_text: parsed
                    .max_week
                    .max(parsed.courses.iter().map(|c| c.end_week).max().unwrap_or(0))
                    .to_string(),
                rows,
                stored_config: Some(config),
                baseline_time_json: parsed.time_json.clone(),
                baseline_config_json: String::new(),
            },
            editor: TimeSlotEditorUiState::default(),
            selected_bind: from_jw.then_some(-1),
            error: None,
            from_jw,
            default_table_name: parsed.table_name.clone(),
        }
    }

    pub fn period_options(&self, periods: &[PeriodTable]) -> Vec<(i64, String, i32)> {
        let mut options = Vec::new();
        if self.from_jw && !self.form.rows.is_empty() {
            let name = if sleepy_core::format::kotlin_is_blank(&self.form.name) {
                &self.default_table_name
            } else {
                &self.form.name
            };
            options.push((-1, name.clone(), self.form.rows.len() as i32));
        }
        options.extend(
            periods
                .iter()
                .map(|p| (p.id, p.name.clone(), p.nodes_per_day)),
        );
        options
    }

    /// 确认后取出完整快照。日期课程须先由宿主重算到 content.preview。
    /// 界面保留 None 为内置、-1 为新建、正数为已有作息的三态。
    /// 请求已归一为仅传正数绑定；教务新建作息通过解析快照传递。
    pub fn confirmed_import(
        &mut self,
        content: &ImportConfirmationContent<'_>,
    ) -> Option<(
        ImportPreview,
        sleepy_jw::pipeline::preview::NewTableImportRequest,
    )> {
        if !self.validate(content) {
            return None;
        }
        let mut preview = content.preview.clone();
        let confirmed_time_json = build_time_json_from_rows(&self.form.rows);
        if self.from_jw {
            preview.parse_result.max_week = self.form.max_week_text.parse().ok()?;
            preview.parse_result.period_table =
                (self.selected_bind == Some(-1)).then(|| ParsedPeriodTable {
                    source_id: 0,
                    name: self.form.name.clone(),
                    nodes_per_day: self.form.rows.iter().map(|row| row.node).max().unwrap_or(1),
                    time_json: confirmed_time_json.clone(),
                });
        }
        let request = sleepy_jw::pipeline::preview::NewTableImportRequest {
            confirmed_start_date_raw: self.form.start_date.clone(),
            confirmed_table_name: self.form.name.clone(),
            confirmed_time_json,
            bind_period_table_id: self.selected_bind.filter(|id| *id > 0),
            confirmed_smart_config_json: if self.from_jw {
                self.form
                    .stored_config
                    .as_ref()
                    .and_then(|config| serde_json::to_string(config).ok())
                    .unwrap_or_default()
            } else {
                String::new()
            },
            confirmed_combo_schedule_json: preview.parse_result.combo_schedule_json.clone(),
            from_confirmed_jw_import: self.from_jw,
        };
        Some((preview, request))
    }

    fn validate(&mut self, content: &ImportConfirmationContent<'_>) -> bool {
        let result = (|| {
            if self.from_jw {
                let minimum = content
                    .preview
                    .parse_result
                    .courses
                    .iter()
                    .map(|c| c.end_week)
                    .max()
                    .unwrap_or(0);
                if !self
                    .form
                    .max_week_text
                    .parse::<i32>()
                    .ok()
                    .is_some_and(|w| (minimum..=366).contains(&w))
                {
                    return Err(resolve_string("jw_invalid_semester_weeks").replacen(
                        "%1$d",
                        &minimum.to_string(),
                        1,
                    ));
                }
            }
            let date = &self.form.start_date;
            if sleepy_core::format::kotlin_is_blank(date) {
                return Err(resolve_string("import_start_date_required"));
            }
            let shape = date.len() == 10
                && date.as_bytes()[4] == b'-'
                && date.as_bytes()[7] == b'-'
                && date
                    .bytes()
                    .enumerate()
                    .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit());
            if !shape || chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() {
                return Err(resolve_string("start_date_format"));
            }
            let tables: Vec<_> = content
                .period_tables
                .iter()
                .map(|p| (p.id, p.time_json.clone()))
                .collect();
            let rows = effective_rows_for_confirm(&self.form.rows, self.selected_bind, &tables);
            if let Some(error) = sleepy_jw::pipeline::preview::import_period_validation_error(
                &content.preview.parse_result.courses,
                &rows,
            ) {
                return Err(error);
            }
            let combo_schedule_json = &content.preview.parse_result.combo_schedule_json;
            if self.from_jw && !sleepy_core::format::kotlin_is_blank(combo_schedule_json) {
                if self.selected_bind.is_some_and(|id| id > 0) {
                    return Err(resolve_string("jw_combo_schedule_bind_conflict"));
                }
                if let Err(e) = sleepy_core::effective_period::validate(
                    &build_time_json_from_rows(&rows),
                    combo_schedule_json,
                ) {
                    let e = if sleepy_core::format::kotlin_is_blank(&e) {
                        "请重新导入"
                    } else {
                        &e
                    };
                    return Err(format!("组合作息无效：{e}"));
                }
            }
            self.form.rows = rows;
            Ok(())
        })();
        self.error = result.err();
        self.error.is_none()
    }
}

pub struct ImportConfirmationContent<'a> {
    pub preview: &'a ImportPreview,
    pub period_tables: &'a [PeriodTable],
    pub parser_warning: Option<&'a str>,
    pub dated_calendar: bool,
}

fn confirmation_field(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    key: &str,
    value: &mut String,
) {
    filled_text_field(
        ui,
        scheme,
        value,
        FilledTextFieldOptions {
            label: Some(&resolve_string(key)),
            width: Some(ui.available_width()),
            ..Default::default()
        },
    );
}

/// ImportSheet.kt:1805-1960 / JwImportActivity.kt:860-951。宿主负责持久化与日期课重算。
pub fn show_new_table_confirm_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
    content: &ImportConfirmationContent<'_>,
    state: &mut ImportConfirmationState,
    applying: bool,
) -> Option<ImportConfirmAction> {
    let glass = theme.style == UiStyle::LiquidGlass;
    let confirm = resolve_string("import_confirm");
    let title = resolve_string(if state.from_jw {
        "jw_config_title"
    } else {
        "import_confirm_title"
    });
    let (response, action) = themed_dialog(
        ctx,
        scheme,
        theme,
        egui::Id::unique("p05_import_confirm"),
        &title,
        |ui, width| {
            ui.spacing_mut().item_spacing.y = 12.0;
            label(
                ui,
                &resolve_string("export_course_count").replacen(
                    "%1$d",
                    &content.preview.parse_result.courses.len().to_string(),
                    1,
                ),
                scheme.on_surface_variant,
            );
            let limit = crate::render::scroll_limit::scroll_area_height_limit(
                360.0,
                ctx.content_rect().height(),
                220.0,
            );
            egui::ScrollArea::vertical()
                .id_salt("p05_confirm_body")
                .max_height(limit)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    if let Some(warning) = content.parser_warning {
                        egui::Frame::new()
                            .fill(scheme.error_container)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.set_width((width - 24.0).max(0.0));
                                label(ui, warning, scheme.on_error_container);
                            });
                    }
                    if !state.from_jw {
                        let parsed = &content.preview.parse_result;
                        if !parsed.dropped_lines.is_empty() {
                            label(
                                ui,
                                &resolve_string("import_dropped_title").replacen(
                                    "%1$d",
                                    &parsed.dropped_lines.len().to_string(),
                                    1,
                                ),
                                scheme.error,
                            );
                            for line in parsed.dropped_lines.iter().take(3) {
                                label(ui, line, scheme.on_surface_variant);
                            }
                        }
                        for warning in &parsed.warnings {
                            label(ui, warning, scheme.on_surface_variant);
                        }
                        label(
                            ui,
                            &resolve_string("import_confirm_body"),
                            scheme.on_surface_variant,
                        );
                    }
                    ui.add_enabled_ui(!applying, |ui| {
                        if !state.from_jw {
                            confirmation_field(
                                ui,
                                scheme,
                                "import_table_name",
                                &mut state.form.name,
                            );
                        }
                        confirmation_field(
                            ui,
                            scheme,
                            "import_week_start",
                            &mut state.form.start_date,
                        );
                        if content.dated_calendar {
                            label(
                                ui,
                                &resolve_string("jw_dated_calendar_rebase_hint"),
                                scheme.on_surface_variant,
                            );
                        }
                        if state.from_jw {
                            confirmation_field(
                                ui,
                                scheme,
                                "edit_table_max_week",
                                &mut state.form.max_week_text,
                            );
                            confirmation_field(
                                ui,
                                scheme,
                                "jw_table_name_label",
                                &mut state.form.name,
                            );
                        }
                        if let Some(error) = &state.error {
                            label(ui, error, scheme.error);
                        }
                        let options = state.period_options(content.period_tables);
                        let mut slots = |ui: &mut egui::Ui| {
                            // 玻璃正文仅 260pt，公共手动编辑器保留可横向滚动的完整字段。
                            egui::ScrollArea::horizontal()
                                .id_salt("p05_confirm_slot_width")
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    if state.editor.mode != TimeSlotEditorMode::PeriodTable {
                                        ui.set_min_width(360.0);
                                    }
                                    let action = crate::render::manage::show_time_slot_editor(
                                        ui,
                                        scheme,
                                        &mut state.form,
                                        &mut state.editor,
                                        &options,
                                        state.selected_bind,
                                    );
                                    ui.add_space(ui.spacing().scroll.bar_width);
                                    if let Some(
                                        crate::render::manage::EditTableAction::SelectPeriodBind(
                                            id,
                                        ),
                                    ) = action
                                    {
                                        state.selected_bind = id;
                                    }
                                });
                        };
                        if state.from_jw {
                            slots(ui);
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("p05_confirm_slots")
                                .max_height(320.0)
                                .auto_shrink([false, true])
                                .show(ui, slots);
                        }
                    });
                });
            if glass {
                None
            } else {
                ui.add_space(12.0);
                confirm_actions(ui, scheme, theme, width, &confirm, true, applying)
            }
        },
        |ui, width, classic| {
            if glass {
                confirm_actions(ui, scheme, theme, width, &confirm, true, applying)
            } else {
                classic
            }
        },
    );
    let action = action.or_else(|| {
        (!applying && dismiss_requested(&response)).then_some(ImportConfirmAction::Dismiss)
    });
    match action {
        Some(ImportConfirmAction::Confirm) if !state.validate(content) => None,
        other => other,
    }
}
