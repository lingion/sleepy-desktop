//! 背景不透明度滑杆(widgets-3 本批, 单拇指, 替换 ui.rs 里裸的
//! egui::Slider)。依据(只读源码核对):
//! - WidgetEditAppearanceSection.kt:225-260 — 标题(带当前百分比)+
//!   GlassSlider(valueRange 0..100, steps = 99, initialValue = 基线,
//!   ghostEpsilon = 0.5, 松手走 onValueChangeFinished)。
//! - liquidglass/GlassSlider.kt:86-108 — !liquidGlassControlsEnabled() 时
//!   退化成平台 Material3 Slider + MaterialSliderGhost(原值幽灵: 4x44 竖
//!   条, primary alpha .40, 用 materialSliderGhostX 定位); 本文件的"经典"
//!   分支按 Material3 Slider 的标准几何(轨道高 16、两端圆角、拇指 4x44)
//!   重画这一退化路径的视觉, 幽灵完全照抄 MaterialSliderGhost。
//! - liquidglass/SliderVisuals.kt — 玻璃分支的真实自绘几何
//!   (GlassSliderThumbMetrics: 单拇指 37x24、轨道高 8、inset = 拇指半宽
//!   18.5、TOUCH_HEIGHT 48、LIFT_SCALE 1.55; AppSliderTrack 的轨道/刻度/
//!   幽灵画法)。
//! - IntRangeSlider.kt:133 materialSliderGhostX — 经典拇指中心(以及幽灵)
//!   的 x 坐标公式, 对靠近两端的档位做圆角修正。
//!
//! 不引用其它分支/模块里已有的滑杆代码(gallery/wide_shell 等), 本文件
//! 自成一体。

use crate::screens::mine::settings::layout::SettingsStyle;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};
use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Vec2};

/// 经典几何(Material3 Slider 标准档, WidgetEditAppearanceSection 退化路径)。
mod classic {
    pub const HEIGHT_DP: f32 = 44.0;
    pub const TRACK_HEIGHT_DP: f32 = 16.0;
    pub const THUMB_W_DP: f32 = 4.0;
    pub const THUMB_H_DP: f32 = 44.0;
    pub const THUMB_CORNER_DP: f32 = 2.0;
    pub const THUMB_GAP_DP: f32 = 8.0;
    pub const TICK_DIAMETER_DP: f32 = 4.0;
    pub const GHOST_W_DP: f32 = 4.0;
    pub const GHOST_H_DP: f32 = 44.0;
}

/// 玻璃几何(GlassSliderThumbMetrics, 单拇指 range=false 档)。
mod glass {
    pub const TOUCH_HEIGHT_DP: f32 = 48.0;
    pub const THUMB_W_DP: f32 = 37.0;
    pub const THUMB_H_DP: f32 = 24.0;
    pub const LIFT_SCALE: f32 = 1.55;
    pub const TRACK_HEIGHT_DP: f32 = 8.0;
    pub const TICK_COUNT: usize = 11;
    pub const TICK_DIAMETER_DP: f32 = 2.0;
    pub const TICK_OFFSET_DP: f32 = 14.0;
}

const DRAG_START_THRESHOLD_DP: f32 = 24.0;
const TITLE_SLIDER_GAP_DP: f32 = 8.0;

/// 本次绘制/交互的结果: 当前显示值(已钳 0..100)、是否较上一帧变化(走
/// opacity_slider_change)、是否本帧松手(走 opacity_slider_finish)。
pub struct ValueSliderOutcome {
    pub value: i32,
    pub changed: bool,
    pub released: bool,
}

/// IntRangeSlider.kt:133 materialSliderGhostX 原样口径: 两端 steps>0 且不在
/// 0/1 时按轨道两端圆角修正, 否则线性。用于经典拇指中心与幽灵定位。
fn material_slider_ghost_x(
    node_width_px: f32,
    frac: f32,
    steps: i32,
    thumb_width_px: f32,
    track_height_px: f32,
) -> f32 {
    let f = frac.clamp(0.0, 1.0);
    let track_width = node_width_px - thumb_width_px;
    let corner = track_height_px / 2.0;
    let offset = if steps > 0 && f != 0.0 && f != 1.0 {
        ((track_width - 2.0 * corner) * f).round() + corner
    } else {
        (track_width * f).round()
    };
    thumb_width_px / 2.0 + offset
}

/// 经典拇指中心 x(相对矩形左边); steps 固定 99(0..100 整数档, 对齐安卓
/// `steps = if (continuousGlassInput) 0 else 99`的非连续档)。
fn classic_thumb_x(width: f32, value: i32) -> f32 {
    material_slider_ghost_x(
        width,
        value as f32 / 100.0,
        99,
        classic::THUMB_W_DP,
        classic::TRACK_HEIGHT_DP,
    )
}

/// 玻璃拇指中心 x(相对矩形左边); inset = 拇指半宽 18.5(单拇指 37/2)。
fn glass_thumb_x(width: f32, value: i32) -> f32 {
    let inset = glass::THUMB_W_DP / 2.0;
    let travel = (width - 2.0 * inset).max(0.0);
    inset + travel * (value as f32 / 100.0)
}

/// 由指针 x 坐标线性反解取值(点击跳值用, 经典/玻璃各自 inset 不同); 不复刻
/// materialSliderGhostX 两端圆角修正的精确反函数, 跳值只要落在拖动起点即可,
/// 后续拖动再用相对位移连续纠正。
fn classic_value_at_x(width: f32, x: f32) -> i32 {
    let track_width = (width - classic::THUMB_W_DP).max(1.0);
    let frac = ((x - classic::THUMB_W_DP / 2.0) / track_width).clamp(0.0, 1.0);
    (frac * 100.0).round() as i32
}

fn glass_value_at_x(width: f32, x: f32) -> i32 {
    let inset = glass::THUMB_W_DP / 2.0;
    let travel = (width - 2.0 * inset).max(1.0);
    let frac = ((x - inset) / travel).clamp(0.0, 1.0);
    (frac * 100.0).round() as i32
}

/// 拖动基线(相对位移锚点): 按下帧确定一次, 后续帧按 (当前指针x - 锚点x) /
/// 每值像素 折算相对变化; 不是逐帧累加 drag_delta, 避免浮点漂移。
#[derive(Clone, Copy)]
struct DragAnchor {
    anchor_x: f32,
    anchor_value: f32,
}

fn pixels_per_value(width: f32, glasmio: bool) -> f32 {
    let travel = if glasmio {
        (width - glass::THUMB_W_DP).max(1.0)
    } else {
        (width - classic::THUMB_W_DP).max(1.0)
    };
    travel / 100.0
}

/// 背景不透明度滑杆: 标题(带当前百分比)+ 下方滑杆本体; 原值标记(基线)画在
/// 拇指下层。返回当前显示值与变化/松手标志, 调用方据此走
/// opacity_slider_change/opacity_slider_finish。
pub fn opacity_value_slider(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    value: i32,
    baseline: i32,
) -> ValueSliderOutcome {
    let glasmio = style.is_glasmio();
    let mut out_value = value;
    let mut changed = false;
    let mut released = false;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = TITLE_SLIDER_GAP_DP;

        // 标题: widget_background_opacity 模板是 "...%1$d%%", 先填值再把
        // 剩下的字面 %% 折成一个 %(参照 diag_progress.rs 同款处理)。
        let title_template = crate::render::strings::resolve_string("widget_background_opacity");
        let title = title_template
            .replace("%1$d", &value.to_string())
            .replace("%%", "%");
        let mut title_format = text_format(TypeToken::BodyMedium);
        title_format.color = scheme.on_surface;
        ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
            title,
            title_format,
        )));

        let height = if glasmio {
            glass::TOUCH_HEIGHT_DP
        } else {
            classic::HEIGHT_DP
        };
        let desired = Vec2::new(ui.available_width(), height);
        let (rect, resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());
        let width = rect.width();

        let anchor_id = resp.id.with("value_slider_anchor");

        if resp.drag_started() {
            // 按下瞬间到判定为"拖动"之间指针已经移动了几个像素(egui 的拖动
            // 阈值), interact_pointer_pos() 这里拿到的是当前位置而非按下
            // 位置, 直接当 press_x 用会丢掉这段位移、拇指命中判断也会偏。
            // 改用按下时的位置做锚点, 取不到再退回当前位置。
            let press_pos = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| resp.interact_pointer_pos());
            if let Some(press_pos) = press_pos {
                let press_x = press_pos.x - rect.left();
                let thumb_x = if glasmio {
                    glass_thumb_x(width, value)
                } else {
                    classic_thumb_x(width, value)
                };
                let on_thumb = (press_x - thumb_x).abs() <= DRAG_START_THRESHOLD_DP;
                let anchor_value = if on_thumb {
                    value as f32
                } else {
                    let jumped = if glasmio {
                        glass_value_at_x(width, press_x)
                    } else {
                        classic_value_at_x(width, press_x)
                    };
                    jumped as f32
                };
                ui.data_mut(|d| {
                    d.insert_temp(
                        anchor_id,
                        DragAnchor {
                            anchor_x: press_x,
                            anchor_value,
                        },
                    )
                });
                // 锚点定在按下位置, 但同一帧指针可能已经移动到别处(拖动阈值
                // 吃掉的那段位移), 这里用当前位置相对锚点的位移再折算一次,
                // 不能只用 anchor_value, 否则这一帧会跳回按下时的值。
                let cur_x = resp
                    .interact_pointer_pos()
                    .map(|p| p.x - rect.left())
                    .unwrap_or(press_x);
                let per_value = pixels_per_value(width, glasmio);
                let delta_value = (cur_x - press_x) / per_value;
                let next = (anchor_value + delta_value).round().clamp(0.0, 100.0) as i32;
                if next != value {
                    out_value = next;
                    changed = true;
                }
            }
        } else if resp.dragged() {
            if let (Some(pos), Some(anchor)) = (
                resp.interact_pointer_pos(),
                ui.data(|d| d.get_temp::<DragAnchor>(anchor_id)),
            ) {
                let cur_x = pos.x - rect.left();
                let per_value = pixels_per_value(width, glasmio);
                let delta_value = (cur_x - anchor.anchor_x) / per_value;
                let next = (anchor.anchor_value + delta_value)
                    .round()
                    .clamp(0.0, 100.0) as i32;
                if next != value {
                    out_value = next;
                    changed = true;
                }
            }
        }

        if resp.drag_stopped() {
            released = true;
            ui.data_mut(|d| d.remove::<DragAnchor>(anchor_id));
        }

        if resp.clicked() && !resp.dragged() && !resp.drag_started() {
            // 单纯点击(未触发 drag_started, 比如极短按下立即松开)也按轨道
            // 跳值处理, 与 GlassSlider 的 pointerInput 落点一致。
            if let Some(pos) = resp.interact_pointer_pos() {
                let click_x = pos.x - rect.left();
                let next = if glasmio {
                    glass_value_at_x(width, click_x)
                } else {
                    classic_value_at_x(width, click_x)
                };
                if next != value {
                    out_value = next;
                    changed = true;
                }
                released = true;
            }
        }

        if resp.has_focus() {
            // 照 egui 自带 Slider(slider_core::keyboard_steps)的写法: 锁住
            // 水平方向键, 按左右方向键时不把焦点移到下一个控件。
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
                let delta = if right { 1 } else { -1 };
                let next = (out_value + delta).clamp(0, 100);
                if next != out_value {
                    out_value = next;
                    changed = true;
                    released = true;
                }
            }
        }

        resp.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), out_value as f64, ""));

        if ui.is_rect_visible(rect) {
            if glasmio {
                paint_glass(ui, rect, scheme, out_value, baseline, &resp);
            } else {
                paint_classic(ui, rect, scheme, out_value, baseline);
            }
        }
    });

    ValueSliderOutcome {
        value: out_value,
        changed,
        released,
    }
}

fn ghost_visible(value: i32, baseline: i32) -> bool {
    (value as f32 - baseline as f32).abs() > 0.5
}

/// 经典几何(Material3 Slider 标准档): 轨道高 16, 左右端圆角 8、靠拇指一侧
/// 圆角 2; 拇指两侧各空 8 不画轨道; 左段 primary、右段 secondary_container;
/// 档位点离拇指中心 8 以内不画, 左段用 secondary_container、右段用 primary。
fn paint_classic(
    ui: &mut egui::Ui,
    rect: Rect,
    scheme: &WakeUpColorScheme,
    value: i32,
    baseline: i32,
) {
    let painter = ui.painter();
    let center_y = rect.center().y;
    let track_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, center_y),
        Vec2::new(rect.width(), classic::TRACK_HEIGHT_DP),
    );
    let thumb_x = rect.left() + classic_thumb_x(rect.width(), value);
    let gap_left = (thumb_x - classic::THUMB_GAP_DP).max(track_rect.left());
    let gap_right = (thumb_x + classic::THUMB_GAP_DP).min(track_rect.right());
    let half_track = classic::TRACK_HEIGHT_DP / 2.0;

    // 左段: primary, 左端圆角 8(= 半轨道高, 近似"端圆角"), 靠拇指一侧圆角 2。
    if gap_left > track_rect.left() {
        let left_rect = Rect::from_min_max(
            Pos2::new(track_rect.left(), track_rect.top()),
            Pos2::new(gap_left, track_rect.bottom()),
        );
        painter.rect_filled(
            left_rect,
            CornerRadius {
                nw: half_track as u8,
                sw: half_track as u8,
                ne: 2,
                se: 2,
            },
            scheme.primary,
        );
    }
    // 右段: secondary_container, 右端圆角 8, 靠拇指一侧圆角 2。
    if gap_right < track_rect.right() {
        let right_rect = Rect::from_min_max(
            Pos2::new(gap_right, track_rect.top()),
            Pos2::new(track_rect.right(), track_rect.bottom()),
        );
        painter.rect_filled(
            right_rect,
            CornerRadius {
                ne: half_track as u8,
                se: half_track as u8,
                nw: 2,
                sw: 2,
            },
            scheme.secondary_container,
        );
    }

    // 档位点: 直径 4, 离拇指中心 8 以内不画。
    for i in 0..=100 {
        let x = rect.left() + classic_thumb_x(rect.width(), i);
        if (x - thumb_x).abs() <= classic::THUMB_GAP_DP {
            continue;
        }
        let color = if x < thumb_x {
            scheme.secondary_container
        } else {
            scheme.primary
        };
        painter.circle_filled(
            Pos2::new(x, center_y),
            classic::TICK_DIAMETER_DP / 2.0,
            color,
        );
    }

    // 原值标记(拇指下层): 4x44 竖条, primary alpha .40。
    if ghost_visible(value, baseline) {
        let ghost_x = rect.left() + classic_thumb_x(rect.width(), baseline);
        let ghost_rect = Rect::from_center_size(
            Pos2::new(ghost_x, center_y),
            Vec2::new(classic::GHOST_W_DP, classic::GHOST_H_DP),
        );
        painter.rect_filled(
            ghost_rect,
            CornerRadius::same(classic::THUMB_CORNER_DP as u8),
            scheme.primary.gamma_multiply(0.40),
        );
    }

    // 拇指: 4x44 圆角 2, primary。
    let thumb_rect = Rect::from_center_size(
        Pos2::new(thumb_x, center_y),
        Vec2::new(classic::THUMB_W_DP, classic::THUMB_H_DP),
    );
    painter.rect_filled(
        thumb_rect,
        CornerRadius::same(classic::THUMB_CORNER_DP as u8),
        scheme.primary,
    );
}

/// 玻璃几何(SliderVisuals.kt AppSliderTrack/GlassSliderThumbMetrics): 轨道高
/// 8 占满宽, 底色 on_surface@12%, 已选段 primary; 拇指中心两端各收 18.5;
/// 刻度 11 个, 直径 2, 轨道中心下方 14; 拇指静止 37x24 白色胶囊, 按住放大到
/// 1.55 倍。
fn paint_glass(
    ui: &mut egui::Ui,
    rect: Rect,
    scheme: &WakeUpColorScheme,
    value: i32,
    baseline: i32,
    resp: &egui::Response,
) {
    let painter = ui.painter();
    let center_y = rect.center().y;
    let inset = glass::THUMB_W_DP / 2.0;
    let thumb_x = rect.left() + glass_thumb_x(rect.width(), value);

    let track_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, center_y),
        Vec2::new(rect.width(), glass::TRACK_HEIGHT_DP),
    );
    let track_corner = CornerRadius::same((glass::TRACK_HEIGHT_DP / 2.0) as u8);
    painter.rect_filled(
        track_rect,
        track_corner,
        crate::render::theme::with_alpha(scheme.on_surface, 0.12),
    );
    if thumb_x > track_rect.left() {
        let active_rect = Rect::from_min_max(
            Pos2::new(track_rect.left(), track_rect.top()),
            Pos2::new(thumb_x, track_rect.bottom()),
        );
        painter.rect_filled(active_rect, track_corner, scheme.primary);
    }

    // 刻度: 固定 11 个, 直径 2, 轨道中心下方 14。
    for i in 0..glass::TICK_COUNT {
        let frac = i as f32 / (glass::TICK_COUNT as f32 - 1.0);
        let x = rect.left() + inset + (rect.width() - 2.0 * inset) * frac;
        painter.circle_filled(
            Pos2::new(x, center_y + glass::TICK_OFFSET_DP),
            glass::TICK_DIAMETER_DP / 2.0,
            crate::render::theme::with_alpha(scheme.on_surface, 0.18),
        );
    }

    // 原值标记(拇指下层): SliderVisuals.kt drawSliderGhost 同款(白 .4 底 +
    // primary .3 描边 1dp, 圆角 = 高度一半)。
    if ghost_visible(value, baseline) {
        let ghost_x = rect.left() + glass_thumb_x(rect.width(), baseline);
        let ghost_rect = Rect::from_center_size(
            Pos2::new(ghost_x, center_y),
            Vec2::new(glass::THUMB_W_DP, glass::THUMB_H_DP),
        );
        let corner = CornerRadius::same((glass::THUMB_H_DP / 2.0) as u8);
        painter.rect_filled(ghost_rect, corner, Color32::WHITE.gamma_multiply(0.4));
        painter.rect_stroke(
            ghost_rect,
            corner,
            egui::Stroke::new(1.0, scheme.primary.gamma_multiply(0.3)),
            egui::StrokeKind::Outside,
        );
    }

    // 拇指: 静止 37x24 白色胶囊, 按住放大到 1.55 倍(以中心缩放)。
    let scale = if resp.dragged() || resp.drag_started() {
        glass::LIFT_SCALE
    } else {
        1.0
    };
    let thumb_size = Vec2::new(glass::THUMB_W_DP * scale, glass::THUMB_H_DP * scale);
    let thumb_rect = Rect::from_center_size(Pos2::new(thumb_x, center_y), thumb_size);
    painter.rect_filled(
        thumb_rect,
        CornerRadius::same((thumb_size.y / 2.0) as u8),
        Color32::WHITE,
    );
}
