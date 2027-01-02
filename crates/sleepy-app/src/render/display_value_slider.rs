//! GlassGestureOwnership.kt:48-106: retain the raw pointer value across echoes.
use crate::screens::mine::settings::display::DisplaySliderState;
use crate::theme::palette::WakeUpColorScheme;

pub const NEAR_THUMB_DP: f32 = 24.0;
pub const DRAG_SLOP_DP: f32 = 8.0;

#[derive(Clone)]
struct Gesture {
    down: egui::Pos2,
    last: egui::Pos2,
    raw: f32,
    down_value: f32,
    near: bool,
    moved: bool,
    horizontal: bool,
}

pub struct SliderOutput {
    pub response: egui::Response,
    pub finished: bool,
}

/// All distances are logical dp. A far press is a pending tap until horizontal motion.
pub fn show(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut DisplaySliderState,
    continuous: bool,
) -> SliderOutput {
    ui.horizontal(|ui| {
        super::styled_label(
            ui,
            &crate::render::strings::resolve_string(state.config.label),
            crate::theme::type_scale::TypeToken::BodyMedium,
            scheme.on_surface,
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(state.value_text());
        });
    });
    let id = ui
        .scope_id()
        .with(("display_value_slider", state.config.key));
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::hover());
    let mut response = ui.interact(rect, id, egui::Sense::drag());
    let track = rect.shrink2(egui::vec2(2.0, 0.0));
    let start = state.config.range_start;
    let span = state.config.range_end - start;
    let x_of = |value: f32| track.left() + ((value - start) / span).clamp(0.0, 1.0) * track.width();
    let mut gesture = ui.ctx().data(|d| d.get_temp::<Gesture>(id));
    let pointer = ui.input(|i| i.pointer.clone());
    if !ui.is_enabled() || !ui.input(|i| i.focused) {
        gesture = None;
    }
    if ui.is_enabled() && pointer.primary_pressed() && response.is_pointer_button_down_on() {
        response.request_focus();
        if let Some(pos) = pointer.interact_pos() {
            let down_value = state.config.range_start
                + ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0) * span;
            let near = (pos.x - x_of(state.value)).abs() <= NEAR_THUMB_DP;
            gesture = Some(Gesture {
                down: pos,
                last: pos,
                raw: if near { state.value } else { down_value },
                down_value,
                near,
                moved: false,
                horizontal: false,
            });
        }
    }
    let before = state.value;
    let mut finished = false;
    if let Some(active) = gesture.as_mut() {
        if let Some(pos) = pointer.interact_pos() {
            active.moved |= pos.distance(active.down) > DRAG_SLOP_DP;
            let dx = pos.x - active.last.x;
            if dx != 0.0 {
                active.horizontal = true;
                active.raw = (active.raw + dx / track.width().max(1.0) * span)
                    .clamp(state.config.range_start, state.config.range_end);
                state.drag(active.raw, continuous);
            }
            active.last = pos;
        }
        if pointer.primary_released() {
            if !active.moved && !active.horizontal && !active.near {
                state.drag(active.down_value, continuous);
            }
            state.release(continuous);
            finished = true;
            gesture = None;
        } else if !pointer.primary_down() {
            gesture = None;
        }
    }
    if response.has_focus() {
        let delta = ui.input(|i| {
            i.key_pressed(egui::Key::ArrowRight) as i32 - i.key_pressed(egui::Key::ArrowLeft) as i32
        });
        if delta != 0 {
            state.drag(
                (state.value
                    + delta as f32
                        * if state.config.scale_quantization {
                            0.05
                        } else {
                            1.0
                        })
                .clamp(state.config.range_start, state.config.range_end),
                continuous,
            );
            state.release(continuous);
            finished = true;
        }
    }
    ui.ctx().data_mut(|d| {
        if let Some(gesture) = gesture {
            d.insert_temp(id, gesture);
        } else {
            d.remove::<Gesture>(id);
        }
    });
    if before != state.value {
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::slider(
            ui.is_enabled(),
            state.value as f64,
            crate::render::strings::resolve_string(state.config.label),
        )
    });
    let y = rect.center().y;
    ui.painter().line_segment(
        [egui::pos2(track.left(), y), egui::pos2(track.right(), y)],
        egui::Stroke::new(4.0, scheme.surface_container_highest),
    );
    ui.painter().line_segment(
        [
            egui::pos2(track.left(), y),
            egui::pos2(x_of(state.value), y),
        ],
        egui::Stroke::new(4.0, scheme.primary),
    );
    if state.ghost_visible() {
        let x = x_of(state.baseline);
        ui.painter().vline(
            x,
            y - 7.0..=y + 7.0,
            egui::Stroke::new(1.0, scheme.on_surface_variant),
        );
    }
    ui.painter()
        .circle_filled(egui::pos2(x_of(state.value), y), 8.0, scheme.primary);
    SliderOutput { response, finished }
}
