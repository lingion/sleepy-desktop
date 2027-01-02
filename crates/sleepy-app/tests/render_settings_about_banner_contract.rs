//! 关于页更新横幅的交互与间距契约: 整条横幅主体可点(不只是文字), 关闭控件是 Close 图标
//! 而不是文字叉号, 横幅之后与无横幅时顶部都有 24dp 间隔。纯 CPU 无头 egui Context。
//! 依据 AboutScreen.kt 的 UpdateBanner(:785-850)与页面顶部 Spacer(:304-319)。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape};
use sleepy_app::render::settings::{show_about_page, AboutPageAction, AboutUpdateUi};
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

fn run(
    ctx: &Context,
    input: RawInput,
    update: Option<&str>,
) -> (Vec<ClippedShape>, Option<AboutPageAction>) {
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, 1400.0));
    let scheme = light_scheme();
    let mut action = None;
    let mut ui_state = AboutUpdateUi {
        update_version: update.map(str::to_string),
        update_check_enabled: true,
        checking: false,
    };
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            action = show_about_page(
                ui,
                &scheme,
                CLASSIC,
                "版本 1.1.0（构建 10100）",
                &mut ui_state,
            );
        });
    });
    output.textures_delta.clear();
    (output.shapes, action)
}

fn new_ctx() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx
}

fn banner_rect(shapes: &[ClippedShape], scheme: &WakeUpColorScheme) -> Rect {
    shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Rect(r)
                if r.rect.width() > 300.0
                    && r.rect.height() < 80.0
                    && r.fill != scheme.surface_container
                    && r.fill.a() > 0 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("banner container")
}

fn first_card_top(shapes: &[ClippedShape], scheme: &WakeUpColorScheme) -> f32 {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == scheme.surface_container && r.rect.width() > 200.0 => {
                Some(r.rect.min.y)
            }
            _ => None,
        })
        .fold(f32::MAX, f32::min)
}

fn click(ctx: &Context, pos: Pos2, update: Option<&str>) -> Option<AboutPageAction> {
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
    run(ctx, press, update);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    run(ctx, release, update).1
}

#[test]
fn dismiss_control_is_an_icon_not_a_text_glyph() {
    let ctx = new_ctx();
    let (shapes, _) = run(&ctx, base_input(), Some("9.9.9"));
    let has_glyph = shapes.iter().any(|c| match &c.shape {
        Shape::Text(t) => t.galley.text().contains('✕'),
        _ => false,
    });
    assert!(
        !has_glyph,
        "dismiss must be a Close icon, not the text glyph"
    );
}

#[test]
fn whole_banner_body_opens_the_update_page() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let (shapes, _) = run(&ctx, base_input(), Some("9.9.9"));
    let banner = banner_rect(&shapes, &scheme);
    // 点前导图标左侧的内边距之内、文字之前的空白: 在主体里但不在文字上。
    let pos = pos2(banner.min.x + 20.0, banner.center().y);
    let action = click(&ctx, pos, Some("9.9.9"));
    assert_eq!(action, Some(AboutPageAction::OpenUpdatePage));
}

#[test]
fn page_top_keeps_a_24dp_spacer_after_the_banner_block() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let (with_banner, _) = run(&ctx, base_input(), Some("9.9.9"));
    let banner = banner_rect(&with_banner, &scheme);
    let gap = first_card_top(&with_banner, &scheme) - banner.max.y;
    // 横幅后 Spacer(8) + 无条件 Spacer(24) + 版本卡前 Spacer(8)。
    assert!(gap >= 32.0 - 0.5, "gap below banner {gap}");
    let (without, _) = run(&ctx, base_input(), None);
    let top = first_card_top(&without, &scheme);
    assert!(top >= 24.0 - 0.5, "first card top without banner {top}");
}
