//! ReminderScreen.kt 640–1002。只保存编辑中的文本和下拉菜单会话，开关由宿主回读。
use super::*;
use crate::render::choice_menu::{ChoiceOption, ChoiceSession};
use crate::render::segmented::{show_segmented_at, SegmentOption};
use crate::render::strings::resolve_string;
use crate::screens::mine::settings::reminder::{
    before_class_card_rows, debounce_minutes, filter_minutes_input, mode_options, select_mode,
    MinutesAccept, ModeSelection, FLUID_FIELD_OPTIONS,
};
use sleepy_core::prefs::keys::{BEFORE_CLASS_MODE_BANNER, BEFORE_CLASS_MODE_FLUID};

#[derive(Clone)]
pub struct BeforeClassState {
    minutes: String,
    deadline: Option<f64>,
    pub primary: String,
    pub mode_change: Option<&'static str>,
    menu: ChoiceSession,
    preview: String,
    pub test_failed: bool,
}

impl BeforeClassState {
    pub fn new(minutes: i32, primary: String, preview: String) -> Self {
        Self {
            minutes: minutes.to_string(),
            deadline: None,
            primary,
            mode_change: None,
            menu: ChoiceSession::idle(),
            preview,
            test_failed: false,
        }
    }

    /// 只替换预览文字, 不动其余正在编辑的状态(倒计时、下拉菜单会话等)。
    /// 语言切换后重新生成预览文字时用这个, 而不是重建整个 `BeforeClassState`。
    pub fn set_preview(&mut self, preview: String) {
        self.preview = preview;
    }

    pub fn take_due_minutes(&mut self, ctx: &egui::Context) -> Option<i32> {
        let remaining = self.deadline? - ctx.input(|i| i.time);
        if remaining > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining));
            return None;
        }
        self.deadline = None;
        debounce_minutes(&self.minutes)
    }
}

fn header(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, style: SettingsStyle, enabled: &mut bool) {
    let glass = style.is_glasmio();
    let icon_size = if glass { 23.0 } else { REMINDER_ICON_BOX_DP };
    let width =
        (ui.available_width() - icon_size - SWITCH_TRACK_W_DP - 2.0 * CONTROL_GAP_DP).max(0.0);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = CONTROL_GAP_DP;
        let (icon, _) = ui.allocate_exact_size(egui::Vec2::splat(icon_size), egui::Sense::hover());
        let title_galley = if glass {
            styled_wrapped_galley(
                ui,
                "reminder_before_class_title",
                TypeToken::LabelLarge,
                scheme.on_surface,
                width,
            )
        } else {
            styled_bold_wrapped_galley(
                ui,
                "reminder_before_class_title",
                TypeToken::TitleSmall,
                scheme.on_surface,
                width,
            )
        };
        let subtitle_galley = styled_wrapped_galley(
            ui,
            "reminder_before_class_sub",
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
        let center = egui::pos2(icon.center().x, row_rect.center().y);
        if !glass {
            ui.painter().rect_filled(
                egui::Rect::from_center_size(center, icon.size()),
                REMINDER_ICON_BOX_RADIUS_DP,
                scheme.primary_container,
            );
        }
        paint_icon(
            ui.painter(),
            &crate::render::icons::SCHOOL_OUTLINED,
            egui::Rect::from_center_size(
                center,
                egui::Vec2::splat(if glass { 23.0 } else { REMINDER_ICON_DP }),
            ),
            if glass {
                scheme.primary
            } else {
                scheme.on_primary_container
            },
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
}

fn minutes_field(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, state: &mut BeforeClassState) {
    ui.horizontal(|ui| {
        // ReminderScreen.kt:679-713 整行垂直居中(上下各留 8); 标签与输入框共用行中线。
        // 输入框实际高度 = BodyLarge 行高 + inner_margin 上下各 16(Margin::symmetric(12, 16)),
        // 先量出两者高度取较大值定行高, 再各自按行中线摆放, 不依赖 ui.horizontal 默认的
        // "边加边按已见最大高度居中"(后加入的更高部件不会回头纠正先加入部件的居中)。
        let label_galley = styled_galley(
            ui,
            "reminder_before_minutes_label",
            TypeToken::BodyMedium,
            scheme.on_surface,
        );
        let edit_text_h = text_format(TypeToken::BodyLarge)
            .line_height
            .unwrap_or(24.0);
        let edit_h = edit_text_h + 32.0;
        let row_h = label_galley.size().y.max(edit_h);
        let (label_rect, _) = ui.allocate_exact_size(
            egui::vec2(label_galley.size().x, row_h),
            egui::Sense::hover(),
        );
        ui.painter().galley(
            egui::pos2(
                label_rect.left(),
                label_rect.center().y - label_galley.size().y / 2.0,
            ),
            label_galley,
            scheme.on_surface,
        );
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), row_h),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let mut input = state.minutes.clone();
                let unit = egui::RichText::new(resolve_string("reminder_before_minutes_unit"))
                    .font(text_format(TypeToken::BodyMedium).font_id)
                    .color(scheme.on_surface_variant);
                let field = egui::Frame::new()
                    .fill(scheme.surface_container_highest)
                    .corner_radius(12)
                    .inner_margin(egui::Margin::symmetric(12, 16));
                let edit = egui::TextEdit::singleline(&mut input)
                    .id_salt("before_minutes")
                    .frame(field)
                    .font(text_format(TypeToken::BodyLarge).font_id)
                    .text_color(scheme.on_surface)
                    .suffix(unit)
                    .desired_width(120.0);
                if !ui.add(edit).changed() {
                    return;
                }
                if let MinutesAccept::Accepted(filtered) =
                    filter_minutes_input(&input, &state.minutes)
                {
                    if filtered != state.minutes {
                        state.deadline = (!filtered.is_empty()).then(|| ui.input(|i| i.time) + 0.5);
                        state.minutes = filtered;
                    }
                }
                ui.ctx().request_repaint();
            },
        );
    });
}

fn mode_selector(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    fluid: &mut bool,
    state: &mut BeforeClassState,
) {
    styled_label(
        ui,
        "reminder_mode_label",
        TypeToken::BodyMedium,
        scheme.on_surface,
    );
    ui.add_space(8.0);
    let current = if *fluid {
        BEFORE_CLASS_MODE_FLUID
    } else {
        BEFORE_CLASS_MODE_BANNER
    };
    let options = mode_options()
        .map(|(id, _)| SegmentOption::new(id, resolve_string(&format!("reminder_mode_{id}"))));
    if let Some(next) = show_segmented_at(
        ui,
        scheme,
        style.is_glasmio(),
        "before_mode",
        &options,
        &current,
        ui.available_width(),
        None,
        Some(scheme.surface_container_highest),
    ) {
        if let ModeSelection::Changed {
            persist_mode,
            fluid_enabled,
            ..
        } = select_mode(current, next)
        {
            *fluid = fluid_enabled;
            state.mode_change = Some(persist_mode);
            state.test_failed = false;
            ui.ctx().request_repaint();
        }
    }
    ui.add_space(8.0);
    if *fluid {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            styled_bold_label(
                ui,
                "reminder_fluid_title",
                TypeToken::BodySmall,
                scheme.on_surface_variant,
            );
            egui::Frame::new()
                .corner_radius(20)
                .inner_margin(egui::Margin::symmetric(6, 2))
                .fill(crate::render::theme::with_alpha(scheme.primary, 0.12))
                .show(ui, |ui| {
                    styled_label(
                        ui,
                        "reminder_experimental_tag",
                        TypeToken::LabelSmall,
                        scheme.primary,
                    );
                });
        });
        ui.add_space(4.0);
    }
    let key = if *fluid {
        "reminder_mode_fluid_sub"
    } else {
        "reminder_mode_banner_sub"
    };
    styled_label(ui, key, TypeToken::BodySmall, scheme.on_surface_variant);
}

fn fluid_fields(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &mut BeforeClassState,
) {
    styled_label(
        ui,
        "reminder_fluid_fields",
        TypeToken::BodyMedium,
        scheme.on_surface,
    );
    ui.add_space(6.0);
    let options = FLUID_FIELD_OPTIONS.map(|(id, _)| {
        ChoiceOption::new(id, resolve_string(&format!("reminder_fluid_field_{id}")))
    });
    let label = options
        .iter()
        .find(|option| option.id == state.primary)
        .map(|option| option.label.clone())
        .unwrap_or_else(|| resolve_string("reminder_fluid_field_room"));
    if let Some(chosen) = settings_dropdown(
        ui,
        scheme,
        style,
        "fluid_primary_menu",
        &mut state.menu,
        &resolve_string("reminder_fluid_fields_hint"),
        &label,
        &options,
        &state.primary,
    ) {
        state.primary = chosen;
        ui.ctx().request_repaint();
    }
    ui.add_space(6.0);
    styled_label(
        ui,
        "reminder_fluid_note",
        TypeToken::BodySmall,
        scheme.on_surface_variant,
    );
}

pub(super) fn show(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    gates: &mut ReminderGatesSnapshot,
    state: &mut BeforeClassState,
) -> bool {
    let width = ui.available_width() - 2.0 * f32::from(REMINDER_CARD_PADDING_DP);
    let mut test = false;
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(if style.liquid_glass {
            26
        } else {
            REMINDER_CARD_RADIUS_DP
        })
        .inner_margin(egui::Margin::same(REMINDER_CARD_PADDING_DP))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            header(ui, scheme, style, &mut gates.before_class_enabled);
            let mode = if gates.fluid_enabled {
                BEFORE_CLASS_MODE_FLUID
            } else {
                BEFORE_CLASS_MODE_BANNER
            };
            for row in before_class_card_rows(gates.before_class_enabled, mode, gates.fluid_enabled)
                .into_iter()
                .skip(1)
            {
                if row.key != "reminder_fluid_test" {
                    reminder_sub_divider(ui, scheme, style);
                    ui.add_space(8.0);
                }
                match row.key {
                    "reminder_before_minutes" => minutes_field(ui, scheme, state),
                    "reminder_before_class_preview" => styled_label(
                        ui,
                        &state.preview,
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    ),
                    "reminder_mode" => {
                        mode_selector(ui, scheme, style, &mut gates.fluid_enabled, state)
                    }
                    "reminder_fluid_fields" => fluid_fields(ui, scheme, style, state),
                    "reminder_fluid_test" => {
                        ui.add_space(12.0);
                        styled_label(
                            ui,
                            "settings_reminder_test_compatibility",
                            TypeToken::TitleSmall,
                            scheme.on_surface,
                        );
                        ui.add_space(10.0);
                        test = tonal_action_button(ui, scheme, "reminder_fluid_test_button");
                        if state.test_failed {
                            styled_label(
                                ui,
                                "reminder_fluid_test_start_failed",
                                TypeToken::BodySmall,
                                scheme.error,
                            );
                        }
                    }
                    _ => {}
                }
                if row.key != "reminder_fluid_fields" {
                    ui.add_space(8.0);
                }
            }
        });
    test
}
