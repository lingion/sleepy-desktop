//! P05 导入确认绘制。会话及落库由宿主持有，入口可由截图和集成测试直接调用。
//! 安卓 b356e2349 ImportSheet.kt:619-675。

use crate::render::dialog_actions::{
    dialog_action_layout, dialog_action_required_width, show_dialog_actions,
    show_glass_dialog_actions, DialogActionChoice, DialogActionLayout, DialogActionSpec,
};
use crate::render::dialog_shell::{dismiss_requested, themed_dialog, DialogTheme};
use crate::render::filled_text_field::{filled_text_field, FilledTextFieldOptions};
use crate::render::strings::resolve_string;
use crate::shell::nav::UiStyle;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};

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
