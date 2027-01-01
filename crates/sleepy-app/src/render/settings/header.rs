//! PeriodHeaderSettingsScreen.kt: preview, flat choices, conditional controls and hanging draft.
use super::{mine_separator_color, padded_settings_toggle_row, styled_galley, styled_label};
use crate::render::expandable_card::{card_corner_dp, CardStyle};
use crate::render::pages::SchedulePageEnv;
use crate::render::period_header_paint::{column_width_dp, paint_column, HeaderCard};
use crate::render::segmented::{show_segmented_at, SegmentOption};
use crate::render::strings::resolve_string;
use crate::screens::mine::settings::layout::{
    flat_card_choice_layout, ChoiceLayout, SettingsStyle,
};
use crate::screens::schedule::header::adaptive_font_for_preview;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::TypeToken;

pub const HEADER_STYLES: [(&str, &str); 5] = [
    ("arabic", "1  2  3"),
    ("chinese", "一  二  三"),
    ("financial", "壹  贰  叁"),
    ("circled", "①  ②  ③"),
    ("roman", "Ⅰ  Ⅱ  Ⅲ"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HeaderAction {
    Style(&'static str),
    Layout(&'static str),
    ShowX(bool),
    HideTime(bool),
    Hanging(f32),
    Alignment(&'static str),
}

pub struct HeaderState {
    pub baseline: f32,
    pub hanging: f32,
    /// The actual slider response rectangle, also used to position the decorative baseline.
    pub slider_rect: Option<egui::Rect>,
}

impl HeaderState {
    pub fn new(hanging: f32) -> Self {
        Self {
            baseline: hanging,
            hanging,
            slider_rect: None,
        }
    }
}

pub fn show_content(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    env: &SchedulePageEnv,
    state: &mut HeaderState,
) -> Vec<HeaderAction> {
    let mut actions = Vec::new();
    let mut env = SchedulePageEnv {
        header_hanging: state.hanging,
        ..*env
    };
    ui.spacing_mut().item_spacing.y = 12.0;
    if let Some(value) = previews(ui, scheme, &env) {
        actions.push(HeaderAction::Style(value));
    }
    if let Some(value) = choice_card(
        ui,
        scheme,
        style,
        "appearance_header_layout",
        &[
            ("legacy", "appearance_layout_legacy"),
            ("three_line", "appearance_layout_three_line"),
        ],
        env.header_layout,
    ) {
        env.header_layout = value;
        actions.push(HeaderAction::Layout(value));
    }
    let three_line = env.header_layout == "three_line";
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(card_corner_dp(CardStyle::resolve(style)) as u8)
        .inner_margin(egui::Margin::symmetric(16, 4))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if toggle(
                ui,
                scheme,
                style,
                "appearance_header_show_x",
                None,
                &mut env.header_show_x,
            ) {
                actions.push(HeaderAction::ShowX(env.header_show_x));
            }
            if !three_line {
                if style.is_glasmio() {
                    separator(ui, scheme, style);
                }
                if toggle(
                    ui,
                    scheme,
                    style,
                    "appearance_header_hide_time",
                    Some("appearance_header_hide_time_sub"),
                    &mut env.header_hide_time,
                ) {
                    actions.push(HeaderAction::HideTime(env.header_hide_time));
                }
            } else {
                if style.is_glasmio() {
                    separator(ui, scheme, style);
                }
                let label = resolve_string("appearance_header_hanging")
                    .replace("%1$s", &format!("{:+.1}", state.hanging));
                styled_label(ui, &label, TypeToken::BodyMedium, scheme.on_surface_variant);
                let before = state.hanging;
                let response = hanging_slider(ui, scheme, style, state);
                state.slider_rect = Some(response.rect);
                let released = response.drag_stopped()
                    || (response.hovered() && ui.input(|input| input.pointer.any_released()));
                let keyboard = response.changed() && !ui.input(|input| input.pointer.any_down());
                if released || keyboard {
                    state.hanging = (state.hanging * 10.0).round() / 10.0;
                    actions.push(HeaderAction::Hanging(state.hanging));
                }
                if state.hanging != before {
                    ui.ctx().request_repaint();
                }
            }
        });
    if !three_line {
        state.slider_rect = None;
    }
    if !three_line && !env.header_hide_time {
        if let Some(value) = choice_card(
            ui,
            scheme,
            style,
            "appearance_header_time_alignment",
            &[
                ("dash", "appearance_header_alignment_dash"),
                ("center", "appearance_header_alignment_center"),
            ],
            env.header_time_alignment,
        ) {
            actions.push(HeaderAction::Alignment(value));
        }
    }
    actions
}

/// Keep egui's keyboard, accessibility and pointer handling; skin only this slider.
/// GlassSlider.kt:95-123, SliderVisuals.kt:38-49,85-197 supply the two appearances.
fn hanging_slider(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &mut HeaderState,
) -> egui::Response {
    use sleepy_glass::geometry::slider as metrics;
    let glass = style.is_glasmio();
    let (thumb_width, thumb_height, track_height) = if glass {
        (
            metrics::THUMB_WIDTH,
            metrics::THUMB_HEIGHT,
            metrics::TRACK_HEIGHT,
        )
    } else {
        (
            metrics::GHOST_HANDLE_WIDTH,
            metrics::GHOST_HANDLE_HEIGHT,
            metrics::GHOST_TRACK_HEIGHT,
        )
    };
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width();
            ui.spacing_mut().interact_size.y = metrics::TOUCH_HEIGHT;
            // SliderGeometry's radius is rect.height / 2.5. Match its horizontal
            // value travel to the visible thumb while keeping the full 48dp hit area.
            let aspect_ratio = thumb_width * 2.5 / (2.0 * metrics::TOUCH_HEIGHT);
            let mut slider = egui::Slider::new(&mut state.hanging, -1.0..=1.0)
                .show_value(false)
                .smart_aim(false)
                .handle_shape(egui::style::HandleShape::Rect { aspect_ratio });
            if !glass {
                slider = slider.step_by(0.1);
            }
            ui.set_opacity(0.0);
            ui.add(slider)
        })
        .inner;
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Slider,
            true,
            resolve_string("appearance_header_hanging")
                .replace("%1$s", &format!("{:+.1}", state.hanging)),
        )
    });
    let rect = response.rect;
    let travel = rect.shrink2(egui::vec2(thumb_width / 2.0, 0.0));
    let x = |value: f32| travel.left() + travel.width() * (value.clamp(-1.0, 1.0) + 1.0) / 2.0;
    let center = egui::pos2(x(state.hanging), rect.center().y);
    let track = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), track_height));
    ui.painter().rect_filled(
        track,
        (track_height / 2.0) as u8,
        if glass {
            scheme.on_surface.linear_multiply(0.12)
        } else {
            scheme.secondary_container
        },
    );
    let active = egui::Rect::from_min_max(track.min, egui::pos2(center.x, track.bottom()));
    ui.painter()
        .rect_filled(active, (track_height / 2.0) as u8, scheme.primary);
    let tick_count = ((travel.width() / 12.0).floor() as usize + 1).clamp(2, 21);
    for index in 0..tick_count {
        let fraction = (index as f32 * 20.0 / (tick_count - 1) as f32).round() / 20.0;
        ui.painter().circle_filled(
            egui::pos2(
                x(fraction * 2.0 - 1.0),
                rect.center().y + if glass { metrics::TICK_OFFSET } else { 0.0 },
            ),
            metrics::TICK_DIAMETER / 2.0,
            if glass {
                scheme.on_surface.linear_multiply(0.18)
            } else if fraction <= (state.hanging + 1.0) / 2.0 {
                scheme.on_primary
            } else {
                scheme.on_secondary_container
            },
        );
    }
    let ghost = (state.hanging - state.baseline).abs() > 0.05;
    let animate = ui.style().animation_time > 0.0;
    let alpha = if animate {
        ui.ctx().animate_bool_with_time(
            response.id.with(("baseline", state.baseline.to_bits())),
            ghost,
            0.18,
        )
    } else if ghost {
        1.0
    } else {
        0.0
    };
    if alpha > 0.0 {
        let ghost = egui::Rect::from_center_size(
            egui::pos2(x(state.baseline), center.y),
            egui::vec2(thumb_width, thumb_height),
        );
        ui.painter().rect_filled(
            ghost,
            (thumb_height / 2.0) as u8,
            if glass {
                egui::Color32::WHITE.linear_multiply(0.4 * alpha)
            } else {
                scheme
                    .primary
                    .linear_multiply(metrics::GHOST_HANDLE_ALPHA * alpha)
            },
        );
        if glass {
            ui.painter().rect_stroke(
                ghost,
                (thumb_height / 2.0) as u8,
                egui::Stroke::new(1.0, scheme.primary.linear_multiply(0.3 * alpha)),
                egui::StrokeKind::Inside,
            );
        }
    }
    let thumb = egui::Rect::from_center_size(center, egui::vec2(thumb_width, thumb_height));
    ui.painter().rect_filled(
        thumb,
        (thumb_height / 2.0) as u8,
        if glass {
            egui::Color32::WHITE
        } else {
            scheme.primary
        },
    );
    if glass {
        ui.painter().rect_stroke(
            thumb,
            (thumb_height / 2.0) as u8,
            egui::Stroke::new(1.0, scheme.outline_variant),
            egui::StrokeKind::Inside,
        );
    }
    response
}

fn separator(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, style: SettingsStyle) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        0.0,
        mine_separator_color(scheme, style, scheme.background.r() < 128),
    );
}

fn toggle(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    key: &str,
    subtitle: Option<&str>,
    value: &mut bool,
) -> bool {
    let before = *value;
    let row = ui.scope(|ui| padded_settings_toggle_row(ui, scheme, style, key, subtitle, value));
    let response = ui.interact(
        row.response.rect,
        egui::Id::unique(("header-toggle", key)),
        egui::Sense::click(),
    );
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Switch, true, resolve_string(key)));
    if response.clicked() && *value == before {
        *value = !*value;
    }
    before != *value
}

pub fn choice_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &'static str,
    options: &[(&'static str, &'static str)],
    selected: &str,
) -> Option<&'static str> {
    choice_card_with_subtitle(ui, scheme, style, title, None, options, selected)
}

pub fn choice_card_with_subtitle(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &'static str,
    subtitle: Option<&'static str>,
    options: &[(&'static str, &'static str)],
    selected: &str,
) -> Option<&'static str> {
    let mut changed = None;
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(card_corner_dp(CardStyle::resolve(style)) as u8)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            let choices: Vec<_> = options
                .iter()
                .map(|(value, key)| SegmentOption::new(*value, resolve_string(key)))
                .collect();
            let selected_value = options
                .iter()
                .find(|(value, _)| *value == selected)
                .map_or("", |(value, _)| *value);
            let widths: Vec<_> = options
                .iter()
                .map(|(_, key)| {
                    styled_galley(ui, key, TypeToken::LabelLarge, scheme.on_surface).size()
                })
                .collect();
            let max_width = widths.iter().map(|size| size.x).fold(0.0, f32::max);
            let max_height = widths.iter().map(|size| size.y).fold(0.0, f32::max);
            let title_width = styled_galley(ui, title, TypeToken::TitleSmall, scheme.on_surface)
                .size()
                .x;
            let layout = flat_card_choice_layout(
                title_width,
                max_width,
                options.len(),
                ui.available_width(),
                style,
            );
            let tab_width = (max_width + 32.0) * options.len() as f32 + 8.0;
            let height = (max_height + 16.0).max(if style.liquid_glass { 48.0 } else { 44.0 });
            let mut segments = |ui: &mut egui::Ui, width: f32| {
                changed = show_segmented_at(
                    ui,
                    scheme,
                    style.liquid_glass,
                    title,
                    &choices,
                    &selected_value,
                    width,
                    Some(height),
                    Some(scheme.surface_container_highest),
                );
            };
            if layout == ChoiceLayout::ClassicInline {
                let row_height = height.max(52.0);
                let (row, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), row_height),
                    egui::Sense::hover(),
                );
                let title_size =
                    styled_galley(ui, title, TypeToken::TitleSmall, scheme.on_surface).size();
                let segment_rect = egui::Rect::from_min_size(
                    egui::pos2(row.right() - tab_width, row.center().y - height / 2.0),
                    egui::vec2(tab_width, height),
                );
                let title_rect = egui::Rect::from_min_size(
                    egui::pos2(row.left(), row.center().y - title_size.y / 2.0),
                    egui::vec2(segment_rect.left() - 12.0 - row.left(), title_size.y),
                );
                let mut title_ui = ui.new_child(egui::UiBuilder::new().max_rect(title_rect));
                styled_label(
                    &mut title_ui,
                    title,
                    TypeToken::TitleSmall,
                    scheme.on_surface,
                );
                let mut segment_ui = ui.new_child(egui::UiBuilder::new().max_rect(segment_rect));
                segments(&mut segment_ui, tab_width);
            } else {
                styled_label(ui, title, TypeToken::TitleSmall, scheme.on_surface);
                if let Some(subtitle) = subtitle.filter(|_| style.is_glasmio()) {
                    styled_label(
                        ui,
                        subtitle,
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                }
                ui.add_space(if style.is_glasmio() { 12.0 } else { 8.0 });
                if matches!(
                    layout,
                    ChoiceLayout::GlasmioStackedRows | ChoiceLayout::ClassicStackedRows
                ) {
                    for option in &choices {
                        if ui
                            .add_sized(
                                egui::vec2(ui.available_width(), 52.0),
                                egui::RadioButton::new(option.value == selected, &option.label),
                            )
                            .clicked()
                        {
                            changed = Some(option.value);
                        }
                    }
                } else {
                    segments(ui, ui.available_width());
                }
            }
            if let Some(subtitle) = subtitle.filter(|_| !style.is_glasmio()) {
                ui.add_space(4.0);
                styled_label(
                    ui,
                    subtitle,
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                );
            }
        });
    changed
}

pub fn preview_slot() -> sleepy_core::time_table::TimeSlot {
    sleepy_core::time_table::TimeSlot {
        label: "12".into(),
        start: chrono::NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        end: chrono::NaiveTime::from_hms_opt(8, 45, 0).unwrap(),
        display_start: "08:00".into(),
        display_end: "08:45".into(),
        node_start: 12,
        node_end: 12,
    }
}

fn previews(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    env: &SchedulePageEnv,
) -> Option<&'static str> {
    styled_label(
        ui,
        "appearance_header_preview",
        TypeToken::TitleSmall,
        scheme.on_surface,
    );
    let slot = preview_slot();
    let widths: Vec<_> = HEADER_STYLES
        .iter()
        .map(|(key, _)| {
            let sample = SchedulePageEnv {
                scale: 1.0,
                corner_ratio: 1.0,
                header_style: key,
                ..*env
            };
            column_width_dp(
                ui.painter(),
                std::slice::from_ref(&slot),
                &sample,
                env.header_time_alignment == "center",
            )
        })
        .collect();
    let shared_font = (env.header_layout == "three_line")
        .then(|| adaptive_font_for_preview(widths.iter().copied().fold(0.0, f32::max), 52.0));
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        ui.horizontal_wrapped(|ui| {
            for (index, (key, caption)) in HEADER_STYLES.iter().enumerate() {
                let selected = env.header_style == *key;
                let caption = styled_galley(
                    ui,
                    caption,
                    TypeToken::LabelSmall,
                    if selected {
                        scheme.on_primary_container
                    } else {
                        scheme.on_surface_variant
                    },
                );
                let width = widths[index].max(46.0);
                let size = egui::vec2(
                    (width + 12.0).max(76.0),
                    6.0 + 52.0 + 5.0 + caption.size().y + 6.0,
                );
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let response = ui.interact(
                    rect,
                    egui::Id::unique(("header-style", key)),
                    egui::Sense::click(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, HEADER_STYLES[index].1)
                });
                ui.painter().rect_filled(
                    rect,
                    12,
                    if selected {
                        scheme.primary_container
                    } else {
                        scheme.surface_container
                    },
                );
                let card = HeaderCard {
                    slot: &slot,
                    rect: egui::Rect::from_min_size(
                        egui::pos2(rect.center().x - width / 2.0, rect.top() + 6.0),
                        egui::vec2(width, 52.0),
                    ),
                };
                let sample = SchedulePageEnv {
                    scale: 1.0,
                    corner_ratio: 1.0,
                    header_style: key,
                    ..*env
                };
                paint_column(ui.painter(), scheme, &sample, &[card], shared_font);
                ui.painter().galley(
                    egui::pos2(rect.center().x - caption.size().x / 2.0, rect.top() + 63.0),
                    caption,
                    scheme.on_surface_variant,
                );
                if response.clicked() {
                    picked = Some(*key);
                }
            }
        });
    });
    picked
}
