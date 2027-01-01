//! 撤回卡片点击契约(screens-4/C11a 批): 三段点击产出的
//! `GeneralPageOutcome::undo_persist_depth` 与输入框可见性, 对照
//! GeneralSettingsScreen.kt:116-158(:125-131 selected/onSelect, :134 输入框
//! 可见性)。纯 CPU 无头 egui Context, 断言输出形状与回传决策, 不出图、不碰 GPU。
//! egui 的命中测试与动画吃上一帧的部件位置, 首次点击前先空画两帧占位(见
//! `Harness::settle`), 与批次纪律"第一次点击前要先空画两帧"对齐。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape};
use sleepy_app::render::choice_menu::ChoiceSession;
use sleepy_app::render::settings::{show_general_page, GeneralPageOutcome};
use sleepy_app::screens::mine::settings::general::UndoState;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const PANE_W: f32 = 412.0;

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1600.0))),
        ..Default::default()
    }
}

fn new_ctx() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx
}

struct Harness {
    high_refresh: bool,
    menu: ChoiceSession,
    undo: UndoState,
}

impl Harness {
    fn new(depth: i32) -> Self {
        Self {
            high_refresh: false,
            menu: ChoiceSession::idle(),
            undo: UndoState::initial(depth),
        }
    }

    fn frame(
        &mut self,
        ctx: &Context,
        input: RawInput,
        scheme: &WakeUpColorScheme,
    ) -> (Vec<ClippedShape>, GeneralPageOutcome) {
        let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, 900.0));
        let mut outcome = GeneralPageOutcome {
            selected_language: None,
            undo_persist_depth: None,
        };
        let mut output = ctx.run_ui(input, |ui| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
                ui.set_clip_rect(pane);
                outcome = show_general_page(
                    ui,
                    scheme,
                    CLASSIC,
                    "zh-CN",
                    &mut self.menu,
                    &mut self.high_refresh,
                    &mut self.undo,
                );
            });
        });
        output.textures_delta.clear();
        (output.shapes, outcome)
    }

    /// egui 的命中测试/弹簧动画吃上一帧状态: 首次交互前先空画两帧占位。
    fn settle(&mut self, ctx: &Context, scheme: &WakeUpColorScheme) {
        self.frame(ctx, base_input(), scheme);
        self.frame(ctx, base_input(), scheme);
    }
}

/// 三段切换轨道: 两态都显式传 `containerColor = surfaceContainerHighest`
/// (GeneralSettingsScreen.kt:132), 按该底色唯一定位。
fn track_rect(shapes: &[ClippedShape], scheme: &WakeUpColorScheme) -> Rect {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r)
                if r.fill == scheme.surface_container_highest && r.rect.width() > 100.0 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .next()
        .expect("undo segmented track rect")
}

fn segment_center(track: Rect, index: usize) -> Pos2 {
    let pitch = track.width() / 3.0;
    pos2(track.min.x + pitch * (index as f32 + 0.5), track.center().y)
}

fn click(
    ctx: &Context,
    h: &mut Harness,
    scheme: &WakeUpColorScheme,
    pos: Pos2,
) -> GeneralPageOutcome {
    let press = RawInput {
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    h.frame(ctx, press, scheme);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    h.frame(ctx, release, scheme).1
}

fn has_text_containing(shapes: &[ClippedShape], needle: &str) -> bool {
    shapes.iter().any(|c| match &c.shape {
        Shape::Text(t) => t.galley.text().contains(needle),
        _ => false,
    })
}

/// 撤回保留步数输入框的标签文案(settings_undo_depth_label), 仅输入框出现时才会画出。
const FIELD_LABEL: &str = "撤回保留步数输入框";

#[test]
fn selecting_each_segment_persists_zero_positive_or_minus_one() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut h = Harness::new(5);
    h.settle(&ctx, &scheme);
    let (shapes, _) = h.frame(&ctx, base_input(), &scheme);
    let track = track_rect(&shapes, &scheme);

    // 关闭(index 0): 持久化 0, 输入框消失。
    let outcome = click(&ctx, &mut h, &scheme, segment_center(track, 0));
    assert_eq!(outcome.undo_persist_depth, Some(0));
    assert_eq!(h.undo.depth, 0);
    let (shapes, _) = h.frame(&ctx, base_input(), &scheme);
    assert!(!has_text_containing(&shapes, FIELD_LABEL));

    // 无限(index 2): 持久化 -1, 输入框仍不出现。
    let outcome = click(&ctx, &mut h, &scheme, segment_center(track, 2));
    assert_eq!(outcome.undo_persist_depth, Some(-1));
    assert_eq!(h.undo.depth, -1);
    let (shapes, _) = h.frame(&ctx, base_input(), &scheme);
    assert!(!has_text_containing(&shapes, FIELD_LABEL));

    // 指定步数(index 1): 回到上一次的正数(5), 输入框重新出现。
    let outcome = click(&ctx, &mut h, &scheme, segment_center(track, 1));
    assert_eq!(outcome.undo_persist_depth, Some(5));
    assert_eq!(h.undo.depth, 5);
    let (shapes, _) = h.frame(&ctx, base_input(), &scheme);
    assert!(has_text_containing(&shapes, FIELD_LABEL));
}

#[test]
fn field_visible_only_in_limited_mode_from_initial_state() {
    let scheme = light_scheme();
    let ctx = new_ctx();

    let mut off = Harness::new(0);
    off.settle(&ctx, &scheme);
    let (shapes, _) = off.frame(&ctx, base_input(), &scheme);
    assert!(!has_text_containing(&shapes, FIELD_LABEL));

    let mut unlimited = Harness::new(-1);
    unlimited.settle(&ctx, &scheme);
    let (shapes, _) = unlimited.frame(&ctx, base_input(), &scheme);
    assert!(!has_text_containing(&shapes, FIELD_LABEL));

    let mut limited = Harness::new(7);
    limited.settle(&ctx, &scheme);
    let (shapes, _) = limited.frame(&ctx, base_input(), &scheme);
    assert!(has_text_containing(&shapes, FIELD_LABEL));
}

#[test]
fn state_survives_reentering_the_page_across_frames() {
    // 对照"重新进入页面后状态保持": 同一个 UndoState 跨多帧重绘(模拟多次重新
    // 进入通用设置页), 选中段与自定义步数文本不漂移, 静态重绘也不产出新的
    // 持久化决策(不写偏好)。
    let scheme = light_scheme();
    let ctx = new_ctx();
    let mut h = Harness::new(12);
    h.settle(&ctx, &scheme);
    for _ in 0..3 {
        let (_, outcome) = h.frame(&ctx, base_input(), &scheme);
        assert_eq!(
            outcome.undo_persist_depth, None,
            "静态重绘不应产出新的持久化决策"
        );
        assert_eq!(h.undo.depth, 12);
        assert_eq!(h.undo.custom_depth, "12");
    }
}
