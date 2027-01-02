//! render-1 义务: 底部弹层通用外壳(安卓 ModalBottomSheet 折算,
//! GlassOverlays.kt:346-404)。只管遮罩/点外关闭/把手/玻璃外形四角,
//! 内容仍由各调用方闭包绘制, 零第二份决策。

use egui::{Color32, Context, Id, Ui};
use sleepy_core::prefs::store::UiStyle;
use sleepy_glass::control::{Component, GlassControl, GlassMaterialRole};
use sleepy_glass::pipeline::decide::PipelineTier;

use crate::render::sheets::{sheet_bottom_corner, sheet_top_corner};
use crate::theme::mode::ThemeResolution;
use crate::theme::palette::WakeUpColorScheme;

/// 玻璃主题底边距(GlassOverlays.kt 弹层离视口底 8dp 悬空);经典贴底 0。
const BOTTOM_MARGIN_GLASS: f32 = 8.0;
const BOTTOM_MARGIN_CLASSIC: f32 = 0.0;

/// 遮罩不透明度: 玻璃亮色 0.2 / 玻璃暗色 0.48, 经典 0.32(均黑色)。
const BACKDROP_ALPHA_GLASS_LIGHT: f32 = 0.2;
const BACKDROP_ALPHA_GLASS_DARK: f32 = 0.48;
const BACKDROP_ALPHA_CLASSIC: f32 = 0.32;

/// 玻璃外形左右各让 8dp, 经典贴满宽; 两者再与 640 取最小。
const GLASS_SIDE_INSET: f32 = 8.0;
const MAX_SHEET_WIDTH: f32 = 640.0;

/// 把手行高(占满整行)。
const GRABBER_ROW_HEIGHT: f32 = 48.0;
/// 把手横条尺寸与圆角。
const GRABBER_SIZE: egui::Vec2 = egui::Vec2::new(32.0, 4.0);
const GRABBER_CORNER: f32 = 2.0;

/// 拖把手下拉超过此阈值(px)松手即收弹(GlassModalBottomSheet 折算值)。
const DISMISS_DRAG_THRESHOLD: f32 = 56.0;
/// 松手时纵向速度超过此值(px/s)即收弹, 即使拖动距离不足阈值(快速下甩)。
const DISMISS_FLING_VELOCITY: f32 = 125.0;
/// 回弹速率(越大回弹越快), 每帧按 `exp(-SPRING_BACK_RATE * dt)` 衰减。
const SPRING_BACK_RATE: f32 = 18.0;
/// 回弹偏移小于此值时直接归零, 避免无限小数残留触发无谓的 repaint。
const SPRING_BACK_EPSILON: f32 = 0.5;

/// `show_bottom_sheet` 的返回值: 内容闭包结果 + 是否应收弹。
pub struct SheetShellResponse<T> {
    pub inner: T,
    pub dismissed: bool,
}

fn backdrop_color(style: UiStyle, dark: bool) -> Color32 {
    let alpha = match style {
        UiStyle::LiquidGlass if dark => BACKDROP_ALPHA_GLASS_DARK,
        UiStyle::LiquidGlass => BACKDROP_ALPHA_GLASS_LIGHT,
        UiStyle::Classic => BACKDROP_ALPHA_CLASSIC,
    };
    Color32::from_black_alpha((alpha * 255.0).round() as u8)
}

fn bottom_margin(style: UiStyle) -> f32 {
    match style {
        UiStyle::LiquidGlass => BOTTOM_MARGIN_GLASS,
        UiStyle::Classic => BOTTOM_MARGIN_CLASSIC,
    }
}

fn sheet_width(ctx: &Context, style: UiStyle) -> f32 {
    let mut available = ctx.content_rect().width();
    if style == UiStyle::LiquidGlass {
        available -= GLASS_SIDE_INSET * 2.0;
    }
    available.min(MAX_SHEET_WIDTH)
}

/// 把手(整宽, 高 48, 正中 32x4 圆角 2 横条, 色 onSurfaceVariant)。
fn paint_grabber(ui: &mut Ui, scheme: &WakeUpColorScheme) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, GRABBER_ROW_HEIGHT), egui::Sense::drag());
    let bar = egui::Rect::from_center_size(rect.center(), GRABBER_SIZE);
    ui.painter()
        .rect_filled(bar, GRABBER_CORNER, scheme.on_surface_variant);
    response
}

fn drag_offset_id(id: Id) -> Id {
    id.with("drag_offset")
}

fn read_drag_offset(ctx: &Context, id: Id) -> f32 {
    ctx.data_mut(|data| data.get_temp::<f32>(drag_offset_id(id)).unwrap_or(0.0))
}

fn write_drag_offset(ctx: &Context, id: Id, offset: f32) {
    ctx.data_mut(|data| data.insert_temp(drag_offset_id(id), offset));
}

/// 底部弹层通用外壳: egui::Modal 承遮罩与点外/Esc 关闭, 本函数只补
/// 玻璃/经典外形四角、把手与宽度折算。旧宿主没有传入管线能力，保留实色
/// 回退；有能力信息的宿主使用 `show_bottom_sheet_with_material`。
/// 拖把手下拉超过阈值或快速下甩收弹, 否则回弹; 内容过高时在把手下方
/// 独立滚动(把手始终可见、不随内容滚走)。
pub fn show_bottom_sheet<T>(
    ctx: &Context,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    dark: bool,
    id: Id,
    content: impl FnOnce(&mut Ui) -> T,
) -> SheetShellResponse<T> {
    show_bottom_sheet_with_material(ctx, scheme, style, dark, None, id, content)
}

/// 复用公共 Sheet 角色和位置采样。遮罩、几何、拖动及内容滚动与兼容入口共用。
pub fn show_bottom_sheet_with_material<T>(
    ctx: &Context,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    dark: bool,
    tier: Option<PipelineTier>,
    id: Id,
    content: impl FnOnce(&mut Ui) -> T,
) -> SheetShellResponse<T> {
    let theme = ThemeResolution {
        scheme: *scheme,
        dark,
        ui_style: style,
    };
    let optical = style == UiStyle::LiquidGlass
        && crate::glass_host::availability::glass_pipeline_available(tier);
    // Modal 在面板同层先画全屏遮罩。必须在 show 之前冻结下层场景，
    // 排除本面板，避免把遮罩、把手、正文再次采进材质。
    let scene = if optical {
        let background = egui::LayerId::background();
        let panel = egui::LayerId::new(egui::Order::Foreground, id);
        let mut layers = vec![background];
        ctx.memory(|memory| {
            layers.extend(memory.layer_ids().filter(|layer| {
                *layer != background && *layer != panel && layer.order <= egui::Order::Foreground
            }));
        });
        crate::glass_host::dock_frame::scene_capture_shapes(ctx, &layers, egui::Pos2::ZERO)
    } else {
        Vec::new()
    };
    let offset = read_drag_offset(ctx, id);
    let mut area = egui::Modal::default_area(id).anchor(
        egui::Align2::CENTER_BOTTOM,
        egui::vec2(0.0, -bottom_margin(style) + offset),
    );
    if offset > 0.0 {
        // 正在被拖下屏幕外: 关掉约束, 否则 egui 会把面板推回视口内,
        // 拖动效果就看不出来了; offset 归零后恢复默认约束。
        area = area.constrain(false);
    }
    let corner = egui::CornerRadius {
        nw: sheet_top_corner(style) as u8,
        ne: sheet_top_corner(style) as u8,
        sw: sheet_bottom_corner(style) as u8,
        se: sheet_bottom_corner(style) as u8,
    };
    let frame = egui::Frame::new()
        .fill(if optical {
            Color32::TRANSPARENT
        } else {
            scheme.surface_container_low
        })
        .corner_radius(corner)
        .inner_margin(egui::Margin::ZERO);
    let modal = egui::Modal::new(id)
        .area(area)
        .backdrop_color(backdrop_color(style, dark))
        .frame(frame);
    let width = sheet_width(ctx, style);
    let scroll_max_height =
        (ctx.content_rect().height() - bottom_margin(style) - GRABBER_ROW_HEIGHT).max(0.0);
    let mut grabber_response = None;
    let response = modal.show(ctx, |ui| {
        let material_index = ui.painter().add(egui::Shape::Noop);
        ui.set_width(width);
        let saved_spacing = ui.spacing().item_spacing;
        ui.spacing_mut().item_spacing.y = 0.0;
        grabber_response = Some(paint_grabber(ui, scheme));
        let inner = egui::ScrollArea::vertical()
            .id_salt(id.with("scroll"))
            .max_height(scroll_max_height)
            .min_scrolled_height(scroll_max_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = saved_spacing;
                content(ui)
            })
            .inner;
        if optical {
            // min_rect 已包含把手和正文，且随 Area 的拖动偏移移动。
            // 采样原点用本帧真实位置，不能用未拖动时的底部锚点。
            if let Some(material) = sheet_material(ctx, &theme, tier, ui.min_rect(), &scene) {
                ui.painter().set(material_index, material.into_shape());
            }
        }
        inner
    });
    let mut dismissed = response.should_close();

    let grabber_response = grabber_response.expect("把手在 modal 内容闭包中必定被画出");
    let mut next_offset = offset;
    if grabber_response.dragged() {
        next_offset = (offset + grabber_response.drag_delta().y).max(0.0);
    } else if grabber_response.drag_stopped() {
        let fling = ctx.input(|i| i.pointer.velocity().y);
        if offset > DISMISS_DRAG_THRESHOLD || fling > DISMISS_FLING_VELOCITY {
            dismissed = true;
        }
        // 松手未达阈值: 不在此分支改 next_offset, 留给下面回弹处理
        // (drag_stopped 当帧 dragged()==false, 会落入 else 分支回弹)。
    } else if offset > 0.0 {
        let dt = ctx.input(|i| i.stable_dt);
        next_offset = offset * (-SPRING_BACK_RATE * dt).exp();
        if next_offset < SPRING_BACK_EPSILON {
            next_offset = 0.0;
        } else {
            ctx.request_repaint();
        }
    }
    if dismissed {
        next_offset = 0.0;
    }
    write_drag_offset(ctx, id, next_offset);

    SheetShellResponse {
        inner: response.inner,
        dismissed,
    }
}

fn sheet_material(
    ctx: &Context,
    theme: &ThemeResolution,
    tier: Option<PipelineTier>,
    rect: egui::Rect,
    scene: &[egui::epaint::ClippedShape],
) -> Option<crate::glass_host::seat_frame::SeatFrameExecutor> {
    let mut local_scene = scene.to_vec();
    for shape in &mut local_scene {
        shape.shape.translate(-rect.min.to_vec2());
        shape.clip_rect = shape.clip_rect.translate(-rect.min.to_vec2());
    }
    crate::glass_host::seat_frame::SeatFrameExecutor::for_component(
        ctx.clone(),
        rect,
        theme,
        tier,
        crate::glass_host::component::Backdrop::Host,
        Component::Control(GlassControl {
            role: GlassMaterialRole::Sheet,
            enabled: false,
            ..Default::default()
        }),
        [
            sheet_top_corner(theme.ui_style),
            sheet_top_corner(theme.ui_style),
            sheet_bottom_corner(theme.ui_style),
            sheet_bottom_corner(theme.ui_style),
        ],
        false,
        local_scene,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        // 关动画: 第二帧起颜色/尺寸即终值, 不改生产代码(sg_interaction_dialog
        // 测试同例)。
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        ctx
    }

    fn base_input(width: f32, height: f32) -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(width, height),
            )),
            ..Default::default()
        }
    }

    /// 画一帧并取 `show_bottom_sheet` 的 dismissed(闭包内写回, run_ui 的
    /// 闭包本身必须返回 ()); 返回 dismissed 与本帧 FullOutput。
    fn paint_frame(ctx: &Context, style: UiStyle, input: RawInput) -> (bool, egui::FullOutput) {
        let scheme_v = scheme();
        let mut dismissed = false;
        let mut output = ctx.run_ui(input, |ui| {
            dismissed = show_bottom_sheet(
                ui.ctx(),
                &scheme_v,
                style,
                false,
                Id::unique("test_sheet"),
                |ui| {
                    ui.label("内容");
                },
            )
            .dismissed;
        });
        output.textures_delta.clear();
        (dismissed, output)
    }

    /// 预热一帧(首帧 sizing pass 不可见), 结果不回传。
    fn warm_frame(ctx: &Context, style: UiStyle, input: RawInput) {
        let scheme_v = scheme();
        let mut output = ctx.run_ui(input, |ui| {
            let _ = show_bottom_sheet(
                ui.ctx(),
                &scheme_v,
                style,
                false,
                Id::unique("test_sheet"),
                |ui| {
                    ui.label("内容");
                },
            );
        });
        output.textures_delta.clear();
    }

    /// 跑两帧(首帧 sizing pass 不可见), 返回第二帧的 dismissed 与外框矩形。
    fn run_two_frames(
        ctx: &Context,
        style: UiStyle,
        input: RawInput,
    ) -> (bool, Option<egui::Rect>) {
        warm_frame(ctx, style, input.clone());
        let settled = RawInput {
            time: Some(10.0),
            ..input
        };
        let scheme_v = scheme();
        let (dismissed, output) = paint_frame(ctx, style, settled);
        let rect = output
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill == scheme_v.surface_container_low => {
                    Some((r.rect.area(), r.rect))
                }
                _ => None,
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, rect)| rect);
        (dismissed, rect)
    }

    /// 点击探针: 先一帧把指针移到目标点(PointerMoved), 再一帧按下, 再一帧
    /// 抬起; 三帧的 dismissed 用「或」累计(egui::Modal 的收弹落点可能落在
    /// 按下或抬起帧, 不只认抬起那一帧)。
    fn click_at(ctx: &Context, style: UiStyle, pos: egui::Pos2, base: RawInput) -> bool {
        let move_input = RawInput {
            events: vec![Event::PointerMoved(pos)],
            ..base.clone()
        };
        let (d1, _) = paint_frame(ctx, style, move_input);
        let press_input = RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            }],
            ..base.clone()
        };
        let (d2, _) = paint_frame(ctx, style, press_input);
        let release_input = RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            }],
            ..base
        };
        let (d3, _) = paint_frame(ctx, style, release_input);
        d1 || d2 || d3
    }

    fn esc_input(base: RawInput) -> RawInput {
        RawInput {
            events: vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::default(),
            }],
            ..base
        }
    }

    /// 与 `paint_frame` 同构, 但 id 由调用方传入并在多帧间复用(拖拽偏移
    /// 按 id 存在 ctx 临时数据里, 每帧都用 `Id::unique` 现生成会导致偏移
    /// 读不到上一帧写的值)。
    fn paint_frame_with_id(
        ctx: &Context,
        style: UiStyle,
        id: Id,
        input: RawInput,
    ) -> (bool, egui::FullOutput) {
        let scheme_v = scheme();
        let mut dismissed = false;
        let mut output = ctx.run_ui(input, |ui| {
            dismissed = show_bottom_sheet(ui.ctx(), &scheme_v, style, false, id, |ui| {
                ui.label("内容");
            })
            .dismissed;
        });
        output.textures_delta.clear();
        (dismissed, output)
    }

    /// 预热一帧, 与 `paint_frame_with_id` 共用固定 id。
    fn warm_frame_with_id(ctx: &Context, style: UiStyle, id: Id, input: RawInput) {
        let scheme_v = scheme();
        let mut output = ctx.run_ui(input, |ui| {
            let _ = show_bottom_sheet(ui.ctx(), &scheme_v, style, false, id, |ui| {
                ui.label("内容");
            });
        });
        output.textures_delta.clear();
    }

    /// 内容区画一块固定高度的空白(测试超高滚动用), id 固定、可多帧复用。
    fn paint_tall_frame_with_id(
        ctx: &Context,
        style: UiStyle,
        id: Id,
        input: RawInput,
        content_height: f32,
    ) -> (bool, egui::FullOutput) {
        let scheme_v = scheme();
        let mut dismissed = false;
        let mut output = ctx.run_ui(input, |ui| {
            dismissed = show_bottom_sheet(ui.ctx(), &scheme_v, style, false, id, |ui| {
                ui.allocate_space(egui::vec2(ui.available_width(), content_height));
            })
            .dismissed;
        });
        output.textures_delta.clear();
        (dismissed, output)
    }

    /// 从一帧的画面里取外框矩形(填色为 `surface_container_low` 的最大矩形),
    /// 与 `run_two_frames` 里的取法一致, 抽出来给拖拽测试复用。
    fn outer_rect_of(
        output: &egui::FullOutput,
        scheme_v: &WakeUpColorScheme,
    ) -> Option<egui::Rect> {
        output
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill == scheme_v.surface_container_low => {
                    Some((r.rect.area(), r.rect))
                }
                _ => None,
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, rect)| rect)
    }

    /// 把手横条矩形(填色为 `on_surface_variant`, 32x4)。
    fn grabber_bar_of(
        output: &egui::FullOutput,
        scheme_v: &WakeUpColorScheme,
    ) -> Option<egui::Rect> {
        output.shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Rect(r) if r.fill == scheme_v.on_surface_variant => Some(r.rect),
            _ => None,
        })
    }

    /// 按下 -> 移动 -> 停住几帧(耗尽历史窗口, 让速度归零) -> 抬起; 返回
    /// 抬起那一帧的 dismissed 与 FullOutput, 以及抬起前(停住后)的那帧
    /// FullOutput, 供调用方需要时取外框矩形。时间戳每帧递增, 停住阶段
    /// 累计跨度 > 0.1s(History 的时间窗口), 保证速度确实衰减到 0。
    fn drag_grabber_and_release(
        ctx: &Context,
        style: UiStyle,
        id: Id,
        base: &RawInput,
        grabber_center: egui::Pos2,
        drag_delta_y: f32,
        start_time: f64,
    ) -> (bool, egui::FullOutput) {
        let mut t = start_time;
        let press_input = RawInput {
            events: vec![Event::PointerButton {
                pos: grabber_center,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            }],
            time: Some(t),
            ..base.clone()
        };
        let _ = paint_frame_with_id(ctx, style, id, press_input);

        let dragged_pos = egui::pos2(grabber_center.x, grabber_center.y + drag_delta_y);
        t += 0.02;
        let move_input = RawInput {
            events: vec![Event::PointerMoved(dragged_pos)],
            time: Some(t),
            ..base.clone()
        };
        let _ = paint_frame_with_id(ctx, style, id, move_input);

        // 停住: 不再发指针事件, 只推进时间, 让 `History` 的 0.1s 窗口把
        // 旧的移动样本冲掉, 速度随之归零。
        for _ in 0..5 {
            t += 0.05;
            let idle_input = RawInput {
                time: Some(t),
                ..base.clone()
            };
            let _ = paint_frame_with_id(ctx, style, id, idle_input);
        }

        t += 0.02;
        let release_input = RawInput {
            events: vec![Event::PointerButton {
                pos: dragged_pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            }],
            time: Some(t),
            ..base.clone()
        };
        paint_frame_with_id(ctx, style, id, release_input)
    }

    #[test]
    fn click_outside_sheet_dismisses() {
        let ctx = app_ctx();
        let base = base_input(600.0, 900.0);
        // 遮罩点(左上角远离弹层外框): 先跑两帧装上外框, 再发点击。
        let (_, rect) = run_two_frames(&ctx, UiStyle::Classic, base.clone());
        let outer = rect.expect("弹层外框矩形");
        let outside = egui::pos2(outer.min.x - 20.0, outer.min.y - 20.0).max(egui::pos2(1.0, 1.0));
        let dismissed = click_at(&ctx, UiStyle::Classic, outside, base);
        assert!(dismissed, "点遮罩应收弹");
    }

    #[test]
    fn click_inside_sheet_does_not_dismiss() {
        let ctx = app_ctx();
        let base = base_input(600.0, 900.0);
        let (_, rect) = run_two_frames(&ctx, UiStyle::Classic, base.clone());
        let outer = rect.expect("弹层外框矩形");
        let dismissed = click_at(&ctx, UiStyle::Classic, outer.center(), base);
        assert!(!dismissed, "点面板内部不应收弹");
    }

    #[test]
    fn escape_key_dismisses() {
        let ctx = app_ctx();
        let base = base_input(600.0, 900.0);
        let _ = run_two_frames(&ctx, UiStyle::Classic, base.clone());
        let input = esc_input(base);
        let (dismissed, _) = paint_frame(&ctx, UiStyle::Classic, input);
        assert!(dismissed, "按 Esc 应收弹");
    }

    #[test]
    fn glass_sheet_outer_frame_insets_at_600x900() {
        let ctx = app_ctx();
        let base = base_input(600.0, 900.0);
        let (_, rect) = run_two_frames(&ctx, UiStyle::LiquidGlass, base);
        let outer = rect.expect("弹层外框矩形");
        assert!(
            (outer.min.x - 8.0).abs() < 1.0,
            "左边应为 8, 实际 {}",
            outer.min.x
        );
        assert!(
            (outer.max.x - 592.0).abs() < 1.0,
            "右边应为 592, 实际 {}",
            outer.max.x
        );
        assert!(
            (outer.max.y - 892.0).abs() < 1.0,
            "底边应为 892, 实际 {}",
            outer.max.y
        );
    }

    #[test]
    fn classic_sheet_outer_frame_at_600x900() {
        let ctx = app_ctx();
        let base = base_input(600.0, 900.0);
        let (_, rect) = run_two_frames(&ctx, UiStyle::Classic, base);
        let outer = rect.expect("弹层外框矩形");
        assert!(
            (outer.min.x - 0.0).abs() < 1.0,
            "左边应为 0, 实际 {}",
            outer.min.x
        );
        assert!(
            (outer.max.x - 600.0).abs() < 1.0,
            "右边应为 600, 实际 {}",
            outer.max.x
        );
        assert!(
            (outer.max.y - 900.0).abs() < 1.0,
            "底边应为 900, 实际 {}",
            outer.max.y
        );
    }

    #[test]
    fn sheet_width_is_640_when_viewport_1200() {
        let ctx = app_ctx();
        let base = base_input(1200.0, 900.0);
        let (_, rect) = run_two_frames(&ctx, UiStyle::LiquidGlass, base);
        let outer = rect.expect("弹层外框矩形");
        assert!(
            (outer.width() - 640.0).abs() < 1.0,
            "视口 1200 时面板宽应为 640, 实际 {}",
            outer.width()
        );
    }

    #[test]
    fn drag_grabber_past_threshold_then_release_dismisses() {
        let ctx = app_ctx();
        let id = Id::unique("drag_sheet_a");
        let base = base_input(600.0, 900.0);
        warm_frame_with_id(&ctx, UiStyle::Classic, id, base.clone());
        let settled = RawInput {
            time: Some(10.0),
            ..base.clone()
        };
        let (_, out0) = paint_frame_with_id(&ctx, UiStyle::Classic, id, settled);
        let outer = outer_rect_of(&out0, &scheme()).expect("弹层外框矩形");
        let grabber_center = egui::pos2(outer.center().x, outer.min.y + GRABBER_ROW_HEIGHT / 2.0);

        let (dismissed, _) = drag_grabber_and_release(
            &ctx,
            UiStyle::Classic,
            id,
            &base,
            grabber_center,
            120.0,
            10.1,
        );
        assert!(dismissed, "下拉超过阈值松手应收弹");
    }

    #[test]
    fn drag_grabber_below_threshold_springs_back() {
        let ctx = app_ctx();
        let id = Id::unique("drag_sheet_b");
        let base = base_input(600.0, 900.0);
        warm_frame_with_id(&ctx, UiStyle::Classic, id, base.clone());
        let settled = RawInput {
            time: Some(10.0),
            ..base.clone()
        };
        let (_, out0) = paint_frame_with_id(&ctx, UiStyle::Classic, id, settled);
        let outer_before = outer_rect_of(&out0, &scheme()).expect("弹层外框矩形");
        let grabber_center = egui::pos2(
            outer_before.center().x,
            outer_before.min.y + GRABBER_ROW_HEIGHT / 2.0,
        );

        let (dismissed, _) = drag_grabber_and_release(
            &ctx,
            UiStyle::Classic,
            id,
            &base,
            grabber_center,
            20.0,
            10.1,
        );
        assert!(!dismissed, "下拉不足阈值松手不应收弹");

        let mut t = 11.0;
        let mut last_output = None;
        for _ in 0..60 {
            t += 1.0 / 60.0;
            let frame_input = RawInput {
                time: Some(t),
                ..base.clone()
            };
            let (_, out) = paint_frame_with_id(&ctx, UiStyle::Classic, id, frame_input);
            last_output = Some(out);
        }
        let outer_after =
            outer_rect_of(&last_output.expect("至少画过一帧"), &scheme()).expect("弹层外框矩形");
        assert!(
            (outer_after.min.y - outer_before.min.y).abs() <= 0.6,
            "回弹 60 帧后外框顶边应回到原位: 原 {}, 现 {}",
            outer_before.min.y,
            outer_after.min.y
        );
    }

    #[test]
    fn drag_grabber_upward_does_not_move_sheet() {
        let ctx = app_ctx();
        let id = Id::unique("drag_sheet_c");
        let base = base_input(600.0, 900.0);
        warm_frame_with_id(&ctx, UiStyle::Classic, id, base.clone());
        let settled = RawInput {
            time: Some(10.0),
            ..base.clone()
        };
        let (_, out0) = paint_frame_with_id(&ctx, UiStyle::Classic, id, settled);
        let outer_before = outer_rect_of(&out0, &scheme()).expect("弹层外框矩形");
        let grabber_center = egui::pos2(
            outer_before.center().x,
            outer_before.min.y + GRABBER_ROW_HEIGHT / 2.0,
        );

        let (dismissed, release_out) = drag_grabber_and_release(
            &ctx,
            UiStyle::Classic,
            id,
            &base,
            grabber_center,
            -80.0,
            10.1,
        );
        assert!(!dismissed, "往上拖不应收弹");
        let outer_after = outer_rect_of(&release_out, &scheme()).expect("弹层外框矩形");
        assert!(
            (outer_after.min.y - outer_before.min.y).abs() <= 0.6,
            "往上拖外框位置应不变: 原 {}, 现 {}",
            outer_before.min.y,
            outer_after.min.y
        );
    }

    #[test]
    fn tall_content_scrolls_and_keeps_grabber_in_view() {
        let ctx = app_ctx();
        let id = Id::unique("drag_sheet_d");
        let base = base_input(600.0, 500.0);
        let _ = paint_tall_frame_with_id(&ctx, UiStyle::Classic, id, base.clone(), 2000.0);
        let settled = RawInput {
            time: Some(10.0),
            ..base
        };
        let (_, out) = paint_tall_frame_with_id(&ctx, UiStyle::Classic, id, settled, 2000.0);
        let scheme_v = scheme();
        let outer = outer_rect_of(&out, &scheme_v).expect("弹层外框矩形");
        assert!(
            outer.min.y >= -0.1,
            "外框顶边不应小于 0, 实际 {}",
            outer.min.y
        );
        assert!(
            outer.height() <= 500.0 + 0.6,
            "外框高度不应超过视口高 500, 实际 {}",
            outer.height()
        );
        let grabber_bar = grabber_bar_of(&out, &scheme_v).expect("把手横条矩形");
        assert!(
            grabber_bar.min.x >= -0.1
                && grabber_bar.max.x <= 600.0 + 0.1
                && grabber_bar.min.y >= -0.1
                && grabber_bar.max.y <= 500.0 + 0.1,
            "把手横条应始终在视口内, 实际 {:?}",
            grabber_bar
        );
    }

    fn material_frame(
        ctx: &Context,
        style: UiStyle,
        dark: bool,
        tier: Option<PipelineTier>,
        id: Id,
        time: f64,
    ) -> egui::FullOutput {
        let scheme = if dark {
            crate::theme::palette::dark_scheme()
        } else {
            scheme()
        };
        ctx.run_ui(
            RawInput {
                time: Some(time),
                ..base_input(600.0, 900.0)
            },
            |ui| {
                ui.painter().rect_filled(ui.max_rect(), 0, Color32::BLUE);
                let _ = show_bottom_sheet_with_material(
                    ui.ctx(),
                    &scheme,
                    style,
                    dark,
                    tier,
                    id,
                    |ui| {
                        ui.label(crate::render::strings::resolve_string("occurrence_adjust"));
                    },
                );
            },
        )
    }

    fn settled_material_sheet(
        ctx: &Context,
        style: UiStyle,
        dark: bool,
        tier: Option<PipelineTier>,
        id: Id,
    ) -> egui::FullOutput {
        let mut output = egui::FullOutput::default();
        for time in [0.0, 1.0, 2.0] {
            output.append(material_frame(ctx, style, dark, tier, id, time));
        }
        output
    }

    fn flat_shapes(output: &egui::FullOutput) -> Vec<&egui::Shape> {
        fn append<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::Shape>) {
            match shape {
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        append(shape, out);
                    }
                }
                shape => out.push(shape),
            }
        }
        let mut shapes = Vec::new();
        for clipped in &output.shapes {
            append(&clipped.shape, &mut shapes);
        }
        shapes
    }

    fn material_rect(output: &egui::FullOutput) -> egui::Rect {
        let callbacks: Vec<_> = flat_shapes(output)
            .into_iter()
            .filter_map(|shape| match shape {
                egui::Shape::Callback(callback) => Some(callback.rect),
                _ => None,
            })
            .collect();
        assert_eq!(callbacks.len(), 1, "整板只安装一个公共材质回调");
        callbacks[0]
    }

    #[test]
    fn glass_sheet_material_preserves_scrim_geometry_and_paint_order() {
        for dark in [false, true] {
            for tier in [PipelineTier::Full, PipelineTier::BlurVibrancy] {
                let ctx = app_ctx();
                let mut output = settled_material_sheet(
                    &ctx,
                    UiStyle::LiquidGlass,
                    dark,
                    Some(tier),
                    Id::unique("sheet_material"),
                );
                let rect = material_rect(&output);
                assert!((rect.width() - 584.0).abs() < 0.5);
                assert!((rect.bottom() - 892.0).abs() < 0.5);
                assert!((rect.left() - 8.0).abs() < 0.5);
                let shapes = flat_shapes(&output);
                let scrim = shapes.iter().position(|shape| matches!(shape, egui::Shape::Rect(r) if r.rect == ctx.content_rect() && r.fill == backdrop_color(UiStyle::LiquidGlass, dark))).expect("保留原主题遮罩");
                let material = shapes
                    .iter()
                    .position(|shape| matches!(shape, egui::Shape::Callback(_)))
                    .unwrap();
                let grabber = shapes.iter().position(|shape| matches!(shape, egui::Shape::Rect(r) if r.rect.size() == GRABBER_SIZE)).expect("把手仍在整板材质上方");
                let label = shapes.iter().position(|shape| matches!(shape, egui::Shape::Text(t) if t.galley.job.text == crate::render::strings::resolve_string("occurrence_adjust"))).expect("测量帧之后应有可见正文");
                assert!(scrim < material && material < grabber && material < label);
                assert!(!shapes.iter().any(|shape| matches!(shape, egui::Shape::Rect(r) if r.fill == scheme().surface_container_low && r.rect == rect)));
                assert!(
                    output
                        .textures_delta
                        .set
                        .values()
                        .flatten()
                        .any(|delta| delta.pos.is_none()),
                    "首帧字形纹理必须保留"
                );
                output.textures_delta.clear();
            }
        }
    }

    #[test]
    fn classic_and_unavailable_sheet_keep_existing_fill() {
        for (style, tier) in [
            (UiStyle::Classic, Some(PipelineTier::Full)),
            (UiStyle::LiquidGlass, None),
            (UiStyle::LiquidGlass, Some(PipelineTier::TintOnly)),
        ] {
            let ctx = app_ctx();
            let mut output =
                settled_material_sheet(&ctx, style, false, tier, Id::unique("sheet_fallback"));
            let shapes = flat_shapes(&output);
            assert!(!shapes
                .iter()
                .any(|shape| matches!(shape, egui::Shape::Callback(_))));
            assert!(outer_rect_of(&output, &scheme()).is_some());
            output.textures_delta.clear();
        }
    }

    #[test]
    fn sheet_sampling_uses_current_carrier_position() {
        let ctx = app_ctx();
        let theme = ThemeResolution {
            scheme: scheme(),
            dark: false,
            ui_style: UiStyle::LiquidGlass,
        };
        let source = egui::Rect::from_min_size(egui::pos2(50.0, 300.0), egui::vec2(20.0, 40.0));
        let clip = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 900.0));
        let scene = vec![egui::epaint::ClippedShape::new(
            clip,
            egui::epaint::RectShape::filled(source, 0, Color32::RED),
        )];
        for y in [200.0, 256.0] {
            let carrier = egui::Rect::from_min_size(egui::pos2(8.0, y), egui::vec2(584.0, 300.0));
            let material = sheet_material(&ctx, &theme, Some(PipelineTier::Full), carrier, &scene)
                .expect("公共 Sheet 材质");
            assert_eq!(material.rect_dp, carrier);
            assert_eq!(material.scene.len(), 1, "只平移事先冻结的场景");
            assert_eq!(
                material.scene[0].shape.visual_bounding_rect().min,
                source.min - carrier.min.to_vec2()
            );
            assert_eq!(
                material.scene[0].clip_rect,
                clip.translate(-carrier.min.to_vec2())
            );
        }
    }

    #[test]
    fn glass_sheet_callback_follows_drag_offset() {
        let ctx = app_ctx();
        let id = Id::unique("sheet_material_drag");
        let tier = Some(PipelineTier::Full);
        let mut output = settled_material_sheet(&ctx, UiStyle::LiquidGlass, false, tier, id);
        let rest = material_rect(&output);
        write_drag_offset(&ctx, id, 28.0);
        output.append(material_frame(
            &ctx,
            UiStyle::LiquidGlass,
            false,
            tier,
            id,
            3.0,
        ));
        let moved = material_rect(&output);
        assert!((moved.top() - rest.top() - 28.0).abs() < 0.5);
        assert_eq!(moved.size(), rest.size());
        assert!(read_drag_offset(&ctx, id) < 28.0, "原有松手回弹继续推进");
        output.textures_delta.clear();
    }

    #[test]
    fn repainting_after_dismiss_leaves_no_residual_offset() {
        let ctx = app_ctx();
        let id = Id::unique("drag_sheet_e");
        let base = base_input(600.0, 900.0);
        warm_frame_with_id(&ctx, UiStyle::Classic, id, base.clone());
        let settled = RawInput {
            time: Some(10.0),
            ..base.clone()
        };
        let (_, out0) = paint_frame_with_id(&ctx, UiStyle::Classic, id, settled);
        let outer_before = outer_rect_of(&out0, &scheme()).expect("弹层外框矩形");
        let grabber_center = egui::pos2(
            outer_before.center().x,
            outer_before.min.y + GRABBER_ROW_HEIGHT / 2.0,
        );

        let (dismissed, _) = drag_grabber_and_release(
            &ctx,
            UiStyle::Classic,
            id,
            &base,
            grabber_center,
            120.0,
            10.1,
        );
        assert!(dismissed, "下拉超过阈值松手应收弹(回归前置条件)");

        let mut t = 11.0;
        let mut last_output = None;
        for _ in 0..2 {
            t += 1.0 / 60.0;
            let frame_input = RawInput {
                time: Some(t),
                ..base.clone()
            };
            let (_, out) = paint_frame_with_id(&ctx, UiStyle::Classic, id, frame_input);
            last_output = Some(out);
        }
        let outer_after = outer_rect_of(&last_output.expect("至少画过一帧"), &scheme())
            .expect("收弹后再次打开, 弹层外框矩形");
        assert!(
            (outer_after.min.y - outer_before.min.y).abs() <= 0.6,
            "收弹后重新打开不应残留偏移: 原 {}, 现 {}",
            outer_before.min.y,
            outer_after.min.y
        );
    }
}
