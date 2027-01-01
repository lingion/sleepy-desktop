//! 外观页"课程配色"段(对位安卓 AppearanceScreen.kt 的 CourseColorSection): 四段档位、
//! 基准色相滑杆(仅自定义档可见)、预览胶囊与重新编排按钮。本文件只绘制并上报动作,
//! 宿主分派在后续提交接入。
use super::custom_theme::action_button;
use super::styled_label;
use crate::render::hue_slider::hue_slider;
use crate::render::segmented::{show_segmented_at, SegmentOption};
use crate::render::strings::resolve_string;
use crate::screens::mine::settings::appearance::{
    course_color_options, course_color_selected, hue_commit, hue_drag, merge_preview_hues,
    plan_preview_hues, preview_items, preview_recalc_visible, seed_row_visible, seed_text,
};
use crate::screens::mine::settings::layout::SettingsStyle;
use crate::theme::course_color::{
    hsl_to_color, is_palette_dark, resolve_anchor, text_color_on_color, to_argb_color,
    GoldenAngleColor,
};
use crate::theme::fonts::medium_family;
use crate::theme::palette::{
    dark_course_palette_primary, light_course_palette_primary, WakeUpColorScheme,
};
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use egui::{Color32, Sense};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct CourseColorState<'a> {
    pub colorless: bool,
    pub mode: i32,
    pub seed: f32,
    pub preview_groups: &'a [(String, String)],
    pub persisted_hues: &'a [(String, f32)],
}

#[derive(Debug, Clone, PartialEq)]
pub enum CourseColorAction {
    Uniform,
    Mode(i32),
    SeedCommit(f32),
    Recalc,
}

#[derive(Clone, Copy)]
struct SeedLocal {
    hue: f32,
    baseline: f32,
    seen_seed: f32,
    last_pass: u64,
}

fn seed_local_id() -> egui::Id {
    egui::Id::unique("course_color_seed_local")
}

pub fn show_course_color_section(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &CourseColorState,
) -> Option<CourseColorAction> {
    egui::Frame::new()
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
            let mut action = None;

            let options: Vec<SegmentOption<Option<i32>>> = course_color_options()
                .into_iter()
                .map(|(value, label)| SegmentOption::new(value, resolve_string(label)))
                .collect();
            let selected = course_color_selected(state.colorless, state.mode);
            let width = ui.available_width();
            if let Some(picked) = show_segmented_at(
                ui,
                scheme,
                style.liquid_glass,
                "course_color_segment",
                &options,
                &selected,
                width,
                None,
                Some(scheme.surface_container_highest),
            ) {
                action = Some(match picked {
                    None => CourseColorAction::Uniform,
                    Some(mode) => CourseColorAction::Mode(mode),
                });
            }

            if seed_row_visible(state.colorless, state.mode) {
                let id = seed_local_id();
                let pass = ui.ctx().cumulative_pass_nr();
                let mut local = ui
                    .data(|d| d.get_temp::<SeedLocal>(id))
                    .filter(|stored| stored.last_pass + 1 >= pass)
                    .unwrap_or(SeedLocal {
                        hue: state.seed.max(0.0),
                        baseline: state.seed.max(0.0),
                        seen_seed: state.seed,
                        last_pass: pass,
                    });
                if local.seen_seed != state.seed {
                    local.seen_seed = state.seed;
                    if state.seed >= 0.0 {
                        local.hue = state.seed;
                    }
                }
                let label = layout_text(
                    ui,
                    &resolve_string("course_color_seed_label"),
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                    false,
                );
                let (row, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), label.size().y),
                    Sense::hover(),
                );
                let outcome = egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(8, 0))
                    .show(ui, |ui| {
                        hue_slider(
                            ui,
                            style,
                            scheme,
                            "course_color_seed_slider",
                            local.hue,
                            Some(local.baseline),
                        )
                    })
                    .inner;
                if outcome.changed {
                    local.hue = hue_drag(outcome.hue, style.is_glasmio());
                }
                if outcome.released {
                    let accepted = hue_commit(outcome.hue, style.is_glasmio());
                    local.hue = accepted;
                    action = Some(CourseColorAction::SeedCommit(accepted));
                }
                let value = layout_text(
                    ui,
                    &seed_text(local.hue),
                    TypeToken::BodySmall,
                    scheme.on_surface,
                    true,
                );
                let painter = ui.painter();
                painter.galley(
                    egui::pos2(row.left() + 8.0, row.top()),
                    label,
                    scheme.on_surface_variant,
                );
                painter.galley(
                    egui::pos2(row.right() - 8.0 - value.size().x, row.top()),
                    value,
                    scheme.on_surface,
                );
                local.last_pass = pass;
                ui.data_mut(|d| d.insert_temp(id, local));
            } else {
                ui.data_mut(|d| d.remove::<SeedLocal>(seed_local_id()));
            }

            // 安卓 Column spacedBy(4) 下 Spacer 也占一项, 上下各一份 4; egui 的 add_space 不带
            // item_spacing, 这里 8 加段内 item_spacing 的 4, 合计 12。
            ui.add_space(8.0);
            styled_label(
                ui,
                "course_color_preview",
                TypeToken::LabelMedium,
                scheme.on_surface_variant,
            );

            let dark = scheme.background.r() < 128;
            let palette_dark = is_palette_dark(if dark {
                dark_course_palette_primary()
            } else {
                light_course_palette_primary()
            });
            let items = preview_items(state.preview_groups, &resolve_string("format_help_example"));
            let anchor = resolve_anchor(state.mode, to_argb_color(scheme.primary), state.seed);
            let hues = merge_preview_hues(&plan_preview_hues(anchor, &items), state.persisted_hues);
            egui::ScrollArea::horizontal()
                .id_salt("course_color_preview_row")
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for (gid, name) in &items {
                            let Some((_, hue)) = hues.iter().find(|(g, _)| g == gid) else {
                                continue;
                            };
                            let (s, l) = GoldenAngleColor::hsl(*hue, palette_dark);
                            let fill = if state.colorless {
                                scheme.secondary_container
                            } else {
                                hsl_to_color(*hue, s, l)
                            };
                            let text_color =
                                text_color_on_color(fill, palette_dark, scheme.on_surface);
                            let mut format = text_format(TypeToken::LabelSmall);
                            format.color = text_color;
                            let job = egui::text::LayoutJob::single_section(name.clone(), format);
                            egui::Frame::new()
                                .fill(fill)
                                .corner_radius(egui::CornerRadius::same(corner_radius(
                                    ShapeToken::Small,
                                )
                                    as u8))
                                .inner_margin(egui::Margin::symmetric(12, 6))
                                .show(ui, |ui| {
                                    ui.add(egui::Label::new(job).extend());
                                });
                        }
                    });
                });

            if preview_recalc_visible(state.colorless) {
                // 同上换算: 12 加段内 item_spacing 的 4, 合计 16。
                ui.add_space(12.0);
                if action_button(
                    ui,
                    scheme.secondary_container,
                    scheme.on_secondary_container,
                    style,
                    "course_color_recalc",
                ) {
                    action = Some(CourseColorAction::Recalc);
                }
            }
            action
        })
        .inner
}

fn layout_text(
    ui: &egui::Ui,
    text: &str,
    token: TypeToken,
    color: Color32,
    medium: bool,
) -> Arc<egui::Galley> {
    let mut format = text_format(token);
    format.color = color;
    if medium {
        format.font_id.family = medium_family();
    }
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = f32::INFINITY;
    job.wrap.max_rows = 1;
    ui.painter().layout_job(job)
}
