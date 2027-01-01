//! 色相滑杆控件(render/hue_slider.rs)契约测试: 点按、拖动、原值幽灵, 以及玻璃拇指的相对拖动。

use egui::{
    Color32, Context, Event, FullOutput, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape,
};
use sleepy_app::render::hue_slider::{hue_slider, HueSliderOutcome};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const WIDTH: f32 = 360.0;
const HEIGHT: f32 = 48.0;
const GLASS_THUMB_W: f32 = 37.0;
const GLASS_INSET: f32 = GLASS_THUMB_W / 2.0;

fn classic_style() -> SettingsStyle {
    SettingsStyle::resolve(false, false)
}

fn glass_style() -> SettingsStyle {
    SettingsStyle::resolve(true, true)
}

fn input(events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(WIDTH, 200.0))),
        events,
        ..Default::default()
    }
}

fn frame(
    c: &Context,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    hue: f32,
    baseline: Option<f32>,
    events: Vec<Event>,
) -> (FullOutput, HueSliderOutcome) {
    let mut outcome = None;
    let mut output = c.run_ui(input(events), |ui| {
        outcome = Some(hue_slider(ui, style, scheme, "hue-contract", hue, baseline));
    });
    output.textures_delta.clear();
    (output, outcome.expect("色相滑杆应返回结果"))
}

fn warm(c: &Context, scheme: &WakeUpColorScheme, style: SettingsStyle, pos: Pos2) {
    for _ in 0..3 {
        frame(c, scheme, style, 0.0, None, vec![Event::PointerMoved(pos)]);
    }
}

fn press(pos: Pos2) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::default(),
    }
}

fn release(pos: Pos2) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::default(),
    }
}

fn black_ghost_count(output: &FullOutput) -> usize {
    output
        .shapes
        .iter()
        .filter(|s| matches!(&s.shape, Shape::Rect(r) if r.fill == Color32::from_black_alpha(217)))
        .count()
}

fn glass_ghost_count(output: &FullOutput) -> usize {
    output
        .shapes
        .iter()
        .filter(|s| match &s.shape {
            Shape::Rect(r) => {
                (r.rect.width() - GLASS_THUMB_W).abs() < 0.5
                    && (r.rect.height() - 24.0).abs() < 0.5
                    && r.stroke.width > 0.0
            }
            _ => false,
        })
        .count()
}

#[test]
fn classic_click_at_center_sets_half_hue() {
    let c = Context::default();
    let scheme = light_scheme();
    let style = classic_style();
    let center = Pos2::new(WIDTH / 2.0, HEIGHT / 2.0);
    warm(&c, &scheme, style, center);
    frame(
        &c,
        &scheme,
        style,
        0.0,
        None,
        vec![Event::PointerMoved(center), press(center)],
    );
    let (_, out) = frame(&c, &scheme, style, 0.0, None, vec![release(center)]);
    assert!(
        (out.hue - 180.0).abs() <= 1.0,
        "点按中心应得 180 度, 实际 {}",
        out.hue
    );
    assert!(out.changed, "点按后应报告 changed");
    assert!(out.released, "点按后应报告 released");
}

#[test]
fn classic_drag_from_quarter_to_three_quarters_releases_on_mouse_up() {
    let c = Context::default();
    let scheme = light_scheme();
    let style = classic_style();
    let quarter = Pos2::new(WIDTH * 0.25, HEIGHT / 2.0);
    let half = Pos2::new(WIDTH * 0.5, HEIGHT / 2.0);
    let three_quarters = Pos2::new(WIDTH * 0.75, HEIGHT / 2.0);
    warm(&c, &scheme, style, quarter);
    frame(
        &c,
        &scheme,
        style,
        0.0,
        None,
        vec![Event::PointerMoved(quarter), press(quarter)],
    );
    let (_, step) = frame(
        &c,
        &scheme,
        style,
        0.0,
        None,
        vec![Event::PointerMoved(half)],
    );
    assert!(!step.released, "拖动途中不应 released");
    let (_, step) = frame(
        &c,
        &scheme,
        style,
        step.hue,
        None,
        vec![Event::PointerMoved(three_quarters)],
    );
    assert!(!step.released, "拖动途中不应 released");
    let (_, done) = frame(
        &c,
        &scheme,
        style,
        step.hue,
        None,
        vec![release(three_quarters)],
    );
    assert!(done.released, "松手那一帧应 released");
    assert!(
        (done.hue - 270.0).abs() <= 1.0,
        "最终应为 270 度, 实际 {}",
        done.hue
    );
}

#[test]
fn glass_thumb_drag_moves_by_relative_distance() {
    let c = Context::default();
    let scheme = light_scheme();
    let style = glass_style();
    let travel = WIDTH - GLASS_THUMB_W;
    let start_hue = 90.0;
    let thumb_x = GLASS_INSET + travel * start_hue / 360.0;
    let press_pos = Pos2::new(thumb_x, HEIGHT / 2.0);
    let drag_pos = Pos2::new(thumb_x + travel / 4.0, HEIGHT / 2.0);
    warm(&c, &scheme, style, press_pos);
    frame(
        &c,
        &scheme,
        style,
        start_hue,
        None,
        vec![Event::PointerMoved(press_pos), press(press_pos)],
    );
    let (_, moved) = frame(
        &c,
        &scheme,
        style,
        start_hue,
        None,
        vec![Event::PointerMoved(drag_pos)],
    );
    assert!(
        (moved.hue - (start_hue + 90.0)).abs() <= 1.0,
        "按住拇指右移 travel/4 应增加 90 度, 实际 {}",
        moved.hue
    );
}

#[test]
fn classic_ghost_only_drawn_when_more_than_half_degree_away() {
    let c = Context::default();
    let scheme = light_scheme();
    let style = classic_style();
    let (equal, _) = frame(&c, &scheme, style, 100.0, Some(100.5), vec![]);
    assert_eq!(black_ghost_count(&equal), 0, "相差 0.5 不应画幽灵");
    let (far, _) = frame(&c, &scheme, style, 100.0, Some(101.0), vec![]);
    assert_eq!(black_ghost_count(&far), 1, "相差 1 应画幽灵");
}

#[test]
fn glass_ghost_only_drawn_when_more_than_half_degree_away() {
    let c = Context::default();
    let scheme = light_scheme();
    let style = glass_style();
    let (equal, _) = frame(&c, &scheme, style, 100.0, Some(100.5), vec![]);
    assert_eq!(glass_ghost_count(&equal), 0, "相差 0.5 不应画幽灵");
    let (far, _) = frame(&c, &scheme, style, 100.0, Some(101.0), vec![]);
    assert_eq!(glass_ghost_count(&far), 1, "相差 1 应画幽灵");
}
