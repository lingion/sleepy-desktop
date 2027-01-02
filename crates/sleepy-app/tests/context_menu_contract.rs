//! 右键菜单外壳契约测试（render/context_menu.rs）：键盘导航、锚点定位、点外关闭与选中回传。

use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use sleepy_app::render::choice_menu::{self, ChoiceOption};
use sleepy_app::render::context_menu::{
    handle_keys, menu_rect, show, ContextMenuOutcome, ContextMenuState,
};
use sleepy_app::render::dialog_shell::self_closing_dialog_open;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::prefs::store::UiStyle;

const WIDTH: f32 = 800.0;
const HEIGHT: f32 = 600.0;
const EPS: f32 = 0.01;

fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, egui::vec2(WIDTH, HEIGHT))
}

fn options() -> Vec<ChoiceOption> {
    vec![
        ChoiceOption::new("alpha", "Alpha"),
        ChoiceOption::new("beta", "Beta"),
        ChoiceOption::new("gamma", "Gamma"),
    ]
}

fn key_press(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn pointer(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn raw(events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(screen()),
        events,
        ..Default::default()
    }
}

fn send(state: &mut ContextMenuState, events: Vec<Event>) -> (ContextMenuOutcome, Vec<Event>) {
    let ctx = egui::Context::default();
    let mut result = None;
    let _ = ctx.run_ui(raw(events), |ui| {
        result = Some(ui.ctx().input_mut(|input| {
            let outcome = handle_keys(state, input);
            (outcome, input.events.clone())
        }));
    });
    result.expect("handle_keys 应在一帧内执行")
}

fn show_frame(
    ctx: &egui::Context,
    style: UiStyle,
    state: &mut ContextMenuState,
    events: Vec<Event>,
) -> ContextMenuOutcome {
    let scheme = light_scheme();
    let mut outcome = ContextMenuOutcome::Open;
    let _ = ctx.run_ui(raw(events), |ui| {
        outcome = show(ui.ctx(), &scheme, style, state);
    });
    outcome
}

fn row_center(menu: Rect, index: usize, glass: bool) -> Pos2 {
    let (padding, row_height) = if glass {
        (
            choice_menu::GLASS_MENU_PADDING_DP,
            choice_menu::GLASS_ROW_MIN_HEIGHT_DP,
        )
    } else {
        (
            choice_menu::MENU_VERTICAL_PADDING_DP + choice_menu::GROUP_PADDING_V_DP,
            choice_menu::ITEM_MIN_HEIGHT_DP,
        )
    };
    Pos2::new(
        menu.center().x,
        menu.min.y + padding + row_height * (index as f32 + 0.5),
    )
}

#[test]
fn arrow_keys_wrap_around_the_list() {
    let mut state = ContextMenuState::new(options(), Pos2::ZERO);
    assert_eq!(state.focused(), None);
    let (outcome, _) = send(&mut state, vec![key_press(Key::ArrowDown)]);
    assert_eq!(outcome, ContextMenuOutcome::Open);
    assert_eq!(state.focused(), Some(0));
    send(&mut state, vec![key_press(Key::ArrowDown)]);
    send(&mut state, vec![key_press(Key::ArrowDown)]);
    assert_eq!(state.focused(), Some(2));
    send(&mut state, vec![key_press(Key::ArrowDown)]);
    assert_eq!(state.focused(), Some(0));
    send(&mut state, vec![key_press(Key::ArrowUp)]);
    assert_eq!(state.focused(), Some(2));
}

#[test]
fn arrow_up_without_focus_goes_to_last_option() {
    let mut state = ContextMenuState::new(options(), Pos2::ZERO);
    send(&mut state, vec![key_press(Key::ArrowUp)]);
    assert_eq!(state.focused(), Some(2));
}

#[test]
fn new_from_keyboard_focuses_first_option() {
    let state = ContextMenuState::new_from_keyboard(options(), Pos2::ZERO);
    assert_eq!(state.focused(), Some(0));
}

#[test]
fn home_and_end_jump_to_the_edges() {
    let mut state = ContextMenuState::new(options(), Pos2::ZERO);
    send(&mut state, vec![key_press(Key::End)]);
    assert_eq!(state.focused(), Some(2));
    send(&mut state, vec![key_press(Key::Home)]);
    assert_eq!(state.focused(), Some(0));
}

#[test]
fn enter_picks_the_focused_option() {
    let mut state = ContextMenuState::new_from_keyboard(options(), Pos2::ZERO);
    send(&mut state, vec![key_press(Key::ArrowDown)]);
    let (outcome, _) = send(&mut state, vec![key_press(Key::Enter)]);
    assert_eq!(outcome, ContextMenuOutcome::Picked("beta".to_string()));
}

#[test]
fn space_picks_the_focused_option() {
    let mut state = ContextMenuState::new_from_keyboard(options(), Pos2::ZERO);
    let (outcome, _) = send(&mut state, vec![key_press(Key::Space)]);
    assert_eq!(outcome, ContextMenuOutcome::Picked("alpha".to_string()));
}

#[test]
fn enter_without_focus_stays_open_and_consumes_the_key() {
    let mut state = ContextMenuState::new(options(), Pos2::ZERO);
    let (outcome, remaining) = send(&mut state, vec![key_press(Key::Enter)]);
    assert_eq!(outcome, ContextMenuOutcome::Open);
    assert_eq!(state.focused(), None);
    assert!(!remaining.iter().any(|event| matches!(
        event,
        Event::Key {
            key: Key::Enter,
            ..
        }
    )));
}

#[test]
fn escape_dismisses_and_consumes_the_key() {
    let mut state = ContextMenuState::new_from_keyboard(options(), Pos2::ZERO);
    let (outcome, remaining) = send(&mut state, vec![key_press(Key::Escape)]);
    assert_eq!(outcome, ContextMenuOutcome::Dismissed);
    assert!(!remaining.iter().any(|event| matches!(
        event,
        Event::Key {
            key: Key::Escape,
            ..
        }
    )));
}

#[test]
fn empty_list_dismisses() {
    let mut state = ContextMenuState::new(Vec::new(), Pos2::ZERO);
    let (outcome, _) = send(&mut state, Vec::new());
    assert_eq!(outcome, ContextMenuOutcome::Dismissed);
}

#[test]
fn menu_rect_keeps_corner_anchors_on_screen_and_next_to_anchor() {
    let bounds = screen().shrink(8.0);
    let anchors = [
        Pos2::new(10.0, 10.0),
        Pos2::new(WIDTH - 10.0, 10.0),
        Pos2::new(10.0, HEIGHT - 10.0),
        Pos2::new(WIDTH - 10.0, HEIGHT - 10.0),
    ];
    for glass in [false, true] {
        for anchor in anchors {
            let rect = menu_rect(anchor, 5, screen(), glass);
            assert!(rect.min.x >= bounds.min.x - EPS, "{anchor:?} {rect:?}");
            assert!(rect.min.y >= bounds.min.y - EPS, "{anchor:?} {rect:?}");
            assert!(rect.max.x <= bounds.max.x + EPS, "{anchor:?} {rect:?}");
            assert!(rect.max.y <= bounds.max.y + EPS, "{anchor:?} {rect:?}");
            assert!(rect.expand(1.0).contains(anchor), "{anchor:?} {rect:?}");
        }
    }
    assert_eq!(menu_rect(anchors[0], 5, screen(), false).min, anchors[0]);
}

#[test]
fn menu_rect_widths_and_heights_follow_style_and_cap() {
    let anchor = Pos2::new(10.0, 10.0);
    let classic = menu_rect(anchor, 3, screen(), false);
    let glass = menu_rect(anchor, 3, screen(), true);
    assert!((classic.width() - 200.0).abs() < EPS);
    assert!((glass.width() - 220.0).abs() < EPS);
    assert!((classic.height() - choice_menu::material_menu_estimated_height(3)).abs() < EPS);
    assert!((glass.height() - choice_menu::glass_menu_estimated_height(3)).abs() < EPS);
    for glass in [false, true] {
        let capped = menu_rect(anchor, 100, screen(), glass);
        assert!((capped.height() - (HEIGHT - 16.0)).abs() < EPS);
    }
}

#[test]
fn clicking_second_row_picks_its_id() {
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        let glass = matches!(style, UiStyle::LiquidGlass);
        let anchor = Pos2::new(100.0, 100.0);
        let menu = menu_rect(anchor, 3, screen(), glass);
        let pos = row_center(menu, 1, glass);
        let ctx = egui::Context::default();
        let mut state = ContextMenuState::new(options(), anchor);
        assert_eq!(
            show_frame(&ctx, style, &mut state, vec![Event::PointerMoved(pos)]),
            ContextMenuOutcome::Open
        );
        assert_eq!(
            show_frame(
                &ctx,
                style,
                &mut state,
                vec![
                    Event::PointerMoved(pos),
                    pointer(pos, PointerButton::Primary, true),
                ],
            ),
            ContextMenuOutcome::Open
        );
        assert_eq!(
            show_frame(
                &ctx,
                style,
                &mut state,
                vec![pointer(pos, PointerButton::Primary, false)],
            ),
            ContextMenuOutcome::Picked("beta".to_string())
        );
    }
}

fn assert_outside_click_dismisses(button: PointerButton) {
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        let anchor = Pos2::new(100.0, 100.0);
        let outside = Pos2::new(700.0, 500.0);
        let ctx = egui::Context::default();
        let mut state = ContextMenuState::new(options(), anchor);
        assert_eq!(
            show_frame(&ctx, style, &mut state, vec![Event::PointerMoved(outside)]),
            ContextMenuOutcome::Open
        );
        assert!(self_closing_dialog_open(&ctx));
        assert_eq!(
            show_frame(
                &ctx,
                style,
                &mut state,
                vec![Event::PointerMoved(outside), pointer(outside, button, true),],
            ),
            ContextMenuOutcome::Open
        );
        assert_eq!(
            show_frame(
                &ctx,
                style,
                &mut state,
                vec![pointer(outside, button, false)],
            ),
            ContextMenuOutcome::Dismissed
        );
        assert!(!self_closing_dialog_open(&ctx));
    }
}

#[test]
fn outside_primary_click_dismisses() {
    assert_outside_click_dismisses(PointerButton::Primary);
}

#[test]
fn outside_secondary_click_dismisses() {
    assert_outside_click_dismisses(PointerButton::Secondary);
}
