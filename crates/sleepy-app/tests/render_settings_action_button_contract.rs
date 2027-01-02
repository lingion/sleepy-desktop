//! 小组件页「刷新所有小组件」契约: 画成整宽 tonal 动作按钮(secondaryContainer 底、
//! onSecondaryContainer 内容、大圆角), 不再是带右箭头的设置行; 已放置实例为空时不出现。
//! 纯 CPU 无头 egui Context, 断言输出形状几何与颜色, 不出图、不碰 GPU。
//! 依据 Material3 FilledTonalButton 默认: 最小高 40, 形状取 SleepyTheme.Buttons.shape(large 16)。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, Event, PointerButton, RawInput, Rect, Shape};
use sleepy_app::render::settings::show_widget_page;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::widget::GlobalCardState;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const PANE_W: f32 = 412.0;
const BUTTON_H: f32 = 40.0;
const BUTTON_RADIUS: u8 = 16;

fn pane_input(events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1200.0))),
        events,
        ..Default::default()
    }
}

fn frame(
    ctx: &Context,
    scheme: &WakeUpColorScheme,
    items_non_empty: bool,
    events: Vec<Event>,
) -> (Vec<ClippedShape>, Option<&'static str>) {
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, 900.0));
    let (mut colorless, mut separator, mut vert_punct) = (false, false, false);
    let mut card_state = GlobalCardState::default();
    let mut clicked = None;
    let mut output = ctx.run_ui(pane_input(events), |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            clicked = show_widget_page(
                ui,
                scheme,
                CLASSIC,
                items_non_empty,
                &mut card_state,
                &mut colorless,
                &mut separator,
                &mut vert_punct,
            );
        });
    });
    output.textures_delta.clear();
    (output.shapes, clicked)
}

fn tonal_rects<'a>(
    shapes: &'a [ClippedShape],
    scheme: &WakeUpColorScheme,
) -> Vec<&'a egui::epaint::RectShape> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == scheme.secondary_container => Some(r),
            _ => None,
        })
        .collect()
}

fn new_ctx() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx
}

#[test]
fn refresh_is_a_full_width_tonal_button() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let (shapes, _) = frame(&ctx, &scheme, true, vec![]);
    let rects = tonal_rects(&shapes, &scheme);
    assert_eq!(rects.len(), 1, "want one tonal button background");
    let r = rects[0];
    assert!(
        (r.rect.width() - PANE_W).abs() < 1.0,
        "button width {}",
        r.rect.width()
    );
    assert!(
        (r.rect.height() - BUTTON_H).abs() < 0.6,
        "button height {}",
        r.rect.height()
    );
    assert_eq!(r.corner_radius.nw, BUTTON_RADIUS, "button corner radius");
}

#[test]
fn refresh_button_is_absent_without_placed_widgets() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let (shapes, _) = frame(&ctx, &scheme, false, vec![]);
    assert!(tonal_rects(&shapes, &scheme).is_empty());
}

#[test]
fn clicking_the_tonal_button_reports_the_refresh_key() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let (shapes, _) = frame(&ctx, &scheme, true, vec![]);
    let center = tonal_rects(&shapes, &scheme)
        .first()
        .expect("tonal button present")
        .rect
        .center();
    let press = |pressed| Event::PointerButton {
        pos: center,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let (_, clicked) = frame(
        &ctx,
        &scheme,
        true,
        vec![Event::PointerMoved(center), press(true), press(false)],
    );
    assert_eq!(clicked, Some("mine_refresh_widgets"));
}
