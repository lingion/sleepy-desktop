//! 色相滑杆(对应安卓 ColorPickerDialog.kt 的 HueSlider), 只含控件与绘制, 暂未接入页面。
//! 经典: 整框彩虹渐变, 直角; 白圆加当前色圆作指示器; 原值幽灵为满高双竖条。
//! 玻璃: 尺寸与 value_slider.rs 的玻璃分支一致, 常量在本文件自行声明, 不依赖该文件。

use crate::render::edit_paint::paint_hue_strip_gradient;
use crate::render::theme::with_alpha;
use crate::screens::mine::settings::layout::SettingsStyle;
use crate::theme::custom::CustomSchemeDeriver;
use crate::theme::palette::WakeUpColorScheme;
use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

const HEIGHT_DP: f32 = 48.0;
const HUE_MAX: f32 = 360.0;
const GHOST_EPSILON: f32 = 0.5;
const DRAG_START_THRESHOLD_DP: f32 = 24.0;
const CLASSIC_THUMB_OUTER_RADIUS_DP: f32 = 10.0;
const CLASSIC_THUMB_INNER_RADIUS_DP: f32 = 8.0;
const CLASSIC_GHOST_BLACK_WIDTH_DP: f32 = 4.0;
const CLASSIC_GHOST_WHITE_WIDTH_DP: f32 = 2.0;
const GLASS_END_CORNER_DP: u8 = 4;

mod glass {
    pub const THUMB_W_DP: f32 = 37.0;
    pub const THUMB_H_DP: f32 = 24.0;
    pub const INSET_DP: f32 = THUMB_W_DP / 2.0;
    pub const LIFT_SCALE: f32 = 1.55;
    pub const TRACK_HEIGHT_DP: f32 = 8.0;
    pub const TICK_COUNT: usize = 11;
    pub const TICK_DIAMETER_DP: f32 = 2.0;
    pub const TICK_OFFSET_DP: f32 = 14.0;
}

pub struct HueSliderOutcome {
    pub hue: f32,
    pub changed: bool,
    pub released: bool,
}

#[derive(Clone, Copy)]
struct DragAnchor {
    anchor_x: f32,
    anchor_hue: f32,
}

pub fn hue_slider(
    ui: &mut egui::Ui,
    style: SettingsStyle,
    scheme: &WakeUpColorScheme,
    id_salt: &str,
    hue: f32,
    baseline: Option<f32>,
) -> HueSliderOutcome {
    let glasmio = style.is_glasmio();
    let width_avail = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width_avail, HEIGHT_DP), Sense::hover());
    let id = ui.make_persistent_id(id_salt);
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let width = rect.width();
    let anchor_id = resp.id.with("hue_slider_anchor");

    let mut out_hue = hue;
    let mut released = false;

    if glasmio {
        if resp.drag_started() {
            let press = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| resp.interact_pointer_pos());
            if let Some(press) = press {
                let press_x = press.x - rect.left();
                let on_thumb =
                    (press_x - glass_thumb_x(width, hue)).abs() <= DRAG_START_THRESHOLD_DP;
                let anchor_hue = if on_thumb {
                    hue
                } else {
                    glass_hue_at_x(width, press_x)
                };
                ui.data_mut(|d| {
                    d.insert_temp(
                        anchor_id,
                        DragAnchor {
                            anchor_x: press_x,
                            anchor_hue,
                        },
                    )
                });
                if let Some(pos) = resp.interact_pointer_pos() {
                    out_hue = glass_drag_hue(anchor_hue, press_x, pos.x - rect.left(), width);
                }
            }
        } else if resp.dragged() {
            if let (Some(pos), Some(anchor)) = (
                resp.interact_pointer_pos(),
                ui.data(|d| d.get_temp::<DragAnchor>(anchor_id)),
            ) {
                out_hue = glass_drag_hue(
                    anchor.anchor_hue,
                    anchor.anchor_x,
                    pos.x - rect.left(),
                    width,
                );
            }
        }
    } else if resp.dragged() || resp.drag_started() {
        if let Some(pos) = resp.interact_pointer_pos() {
            out_hue = classic_hue_at_x(width, pos.x - rect.left());
        }
    }

    if resp.drag_stopped() {
        released = true;
        ui.data_mut(|d| d.remove::<DragAnchor>(anchor_id));
    }

    if resp.clicked() && !resp.dragged() && !resp.drag_started() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let click_x = pos.x - rect.left();
            out_hue = if glasmio {
                glass_hue_at_x(width, click_x)
            } else {
                classic_hue_at_x(width, click_x)
            };
            released = true;
        }
    }

    if resp.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                resp.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
        let left = ui.input(|i| i.key_pressed(egui::Key::ArrowLeft));
        let right = ui.input(|i| i.key_pressed(egui::Key::ArrowRight));
        if left || right {
            let delta = if right { 1.0 } else { -1.0 };
            let next = (out_hue + delta).clamp(0.0, HUE_MAX);
            if next != out_hue {
                out_hue = next;
                released = true;
            }
        }
    }

    let changed = out_hue != hue;
    resp.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), out_hue as f64, ""));

    if ui.is_rect_visible(rect) {
        let ghost = visible_ghost(out_hue, baseline);
        if glasmio {
            paint_glass(
                ui,
                rect,
                scheme,
                out_hue,
                ghost,
                resp.dragged() || resp.drag_started(),
            );
        } else {
            paint_classic(ui, rect, out_hue, ghost);
        }
    }

    HueSliderOutcome {
        hue: out_hue,
        changed,
        released,
    }
}

fn visible_ghost(hue: f32, baseline: Option<f32>) -> Option<f32> {
    baseline.filter(|base| (hue - base).abs() > GHOST_EPSILON)
}

fn classic_hue_at_x(width: f32, x: f32) -> f32 {
    HUE_MAX * (x / width.max(1.0)).clamp(0.0, 1.0)
}

fn glass_travel(width: f32) -> f32 {
    (width - glass::THUMB_W_DP).max(1.0)
}

fn glass_thumb_x(width: f32, hue: f32) -> f32 {
    glass::INSET_DP + glass_travel(width) * hue / HUE_MAX
}

fn glass_hue_at_x(width: f32, x: f32) -> f32 {
    HUE_MAX * ((x - glass::INSET_DP) / glass_travel(width)).clamp(0.0, 1.0)
}

fn glass_drag_hue(anchor_hue: f32, anchor_x: f32, cur_x: f32, width: f32) -> f32 {
    (anchor_hue + (cur_x - anchor_x) * HUE_MAX / glass_travel(width)).clamp(0.0, HUE_MAX)
}

fn paint_classic(ui: &egui::Ui, rect: Rect, hue: f32, ghost: Option<f32>) {
    let painter = ui.painter();
    paint_hue_strip_gradient(painter, rect);
    let thumb_x = rect.left() + rect.width() * hue / HUE_MAX;
    let center = Pos2::new(thumb_x, rect.center().y);
    painter.circle_filled(center, CLASSIC_THUMB_OUTER_RADIUS_DP, Color32::WHITE);
    painter.circle_filled(
        center,
        CLASSIC_THUMB_INNER_RADIUS_DP,
        CustomSchemeDeriver::hsv_to_color(hue, 1.0, 1.0),
    );
    if let Some(base) = ghost {
        let ghost_x = rect.left() + rect.width() * base / HUE_MAX;
        let black_half = CLASSIC_GHOST_BLACK_WIDTH_DP / 2.0;
        let white_half = CLASSIC_GHOST_WHITE_WIDTH_DP / 2.0;
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(ghost_x - black_half, rect.top()),
                Pos2::new(ghost_x + black_half, rect.bottom()),
            ),
            CornerRadius::ZERO,
            Color32::from_black_alpha(217),
        );
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(ghost_x - white_half, rect.top()),
                Pos2::new(ghost_x + white_half, rect.bottom()),
            ),
            CornerRadius::ZERO,
            Color32::from_white_alpha(242),
        );
    }
}

fn paint_glass(
    ui: &egui::Ui,
    rect: Rect,
    scheme: &WakeUpColorScheme,
    hue: f32,
    ghost: Option<f32>,
    lifted: bool,
) {
    let painter = ui.painter();
    let center_y = rect.center().y;
    let left = rect.left();
    let right = rect.right();
    let track_top = center_y - glass::TRACK_HEIGHT_DP / 2.0;
    let track_bottom = center_y + glass::TRACK_HEIGHT_DP / 2.0;
    let mid_left = left + glass::INSET_DP;
    let mid_right = right - glass::INSET_DP;
    let end_red = CustomSchemeDeriver::hsv_to_color(0.0, 1.0, 1.0);

    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(left, track_top),
            Pos2::new(mid_left, track_bottom),
        ),
        CornerRadius {
            nw: GLASS_END_CORNER_DP,
            ne: 0,
            sw: GLASS_END_CORNER_DP,
            se: 0,
        },
        end_red,
    );
    paint_hue_strip_gradient(
        painter,
        Rect::from_min_max(
            Pos2::new(mid_left, track_top),
            Pos2::new(mid_right, track_bottom),
        ),
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(mid_right, track_top),
            Pos2::new(right, track_bottom),
        ),
        CornerRadius {
            nw: 0,
            ne: GLASS_END_CORNER_DP,
            sw: 0,
            se: GLASS_END_CORNER_DP,
        },
        end_red,
    );

    for index in 0..glass::TICK_COUNT {
        let frac = index as f32 / (glass::TICK_COUNT as f32 - 1.0);
        let x = mid_left + (mid_right - mid_left) * frac;
        painter.circle_filled(
            Pos2::new(x, center_y + glass::TICK_OFFSET_DP),
            glass::TICK_DIAMETER_DP / 2.0,
            with_alpha(scheme.on_surface, 0.18),
        );
    }

    if let Some(base) = ghost {
        let ghost_center = Pos2::new(left + glass_thumb_x(rect.width(), base), center_y);
        let ghost_rect = Rect::from_center_size(
            ghost_center,
            Vec2::new(glass::THUMB_W_DP, glass::THUMB_H_DP),
        );
        let corner = CornerRadius::same((glass::THUMB_H_DP / 2.0) as u8);
        painter.rect_filled(ghost_rect, corner, Color32::WHITE.gamma_multiply(0.4));
        painter.rect_stroke(
            ghost_rect,
            corner,
            Stroke::new(1.0, scheme.primary.gamma_multiply(0.3)),
            StrokeKind::Outside,
        );
    }

    let scale = if lifted { glass::LIFT_SCALE } else { 1.0 };
    let thumb_size = Vec2::new(glass::THUMB_W_DP * scale, glass::THUMB_H_DP * scale);
    let thumb_center = Pos2::new(left + glass_thumb_x(rect.width(), hue), center_y);
    painter.rect_filled(
        Rect::from_center_size(thumb_center, thumb_size),
        CornerRadius::same((thumb_size.y / 2.0) as u8),
        Color32::WHITE,
    );
}
