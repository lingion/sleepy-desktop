//! 通用设置页「桌面」分组契约: 两个开关各自只翻转自己的值, 互不影响。
//! 纯 CPU 无头 egui Context, 先一帧布局取得开关轨道位置, 再按 按下/抬起 两帧模拟点击。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, RawInput, Rect, Shape};
use sleepy_app::render::settings::{show_general_desktop_rows, DesktopSwitches};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const TRACK_W: f32 = 52.0;
const TRACK_H: f32 = 32.0;

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1200.0))),
        ..Default::default()
    }
}

fn frame(ctx: &Context, input: RawInput, switches: &mut DesktopSwitches) -> Vec<ClippedShape> {
    let scheme = light_scheme();
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(412.0, 900.0));
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            show_general_desktop_rows(ui, &scheme, CLASSIC, switches);
        });
    });
    output.textures_delta.clear();
    output.shapes
}

fn track_rects(shapes: &[ClippedShape]) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r)
                if (r.rect.width() - TRACK_W).abs() < 0.6
                    && (r.rect.height() - TRACK_H).abs() < 0.6 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

fn click_at(ctx: &Context, pos: egui::Pos2, switches: &mut DesktopSwitches) {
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
    frame(ctx, press, switches);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    frame(ctx, release, switches);
}

fn fresh_context() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx
}

#[test]
fn first_desktop_switch_flips_only_close_to_tray() {
    let ctx = fresh_context();
    let mut switches = DesktopSwitches {
        close_to_tray: true,
        autostart: false,
    };
    let probe = frame(&ctx, base_input(), &mut switches);
    let tracks = track_rects(&probe);
    assert_eq!(tracks.len(), 2, "want two 52x32 desktop switch tracks");
    click_at(&ctx, tracks[0].center(), &mut switches);
    assert_eq!(
        switches,
        DesktopSwitches {
            close_to_tray: false,
            autostart: false,
        },
        "点第一个开关只翻转 close_to_tray"
    );
}

#[test]
fn second_desktop_switch_flips_only_autostart() {
    let ctx = fresh_context();
    let mut switches = DesktopSwitches {
        close_to_tray: true,
        autostart: false,
    };
    let probe = frame(&ctx, base_input(), &mut switches);
    let tracks = track_rects(&probe);
    assert_eq!(tracks.len(), 2, "want two 52x32 desktop switch tracks");
    click_at(&ctx, tracks[1].center(), &mut switches);
    assert_eq!(
        switches,
        DesktopSwitches {
            close_to_tray: true,
            autostart: true,
        },
        "点第二个开关只翻转 autostart"
    );
}
