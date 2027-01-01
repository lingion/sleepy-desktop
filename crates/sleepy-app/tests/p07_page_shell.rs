use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect};
use sleepy_app::render::pages::{render_schedule_topbar, ScheduleTopbarClicks};
use sleepy_app::theme::{fonts::install_fonts, palette::light_scheme};
use sleepy_core::prefs::store::UiStyle;

fn pointer(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

fn topbar_frame(
    ctx: &Context,
    time: f64,
    width: f32,
    events: Vec<Event>,
) -> (ScheduleTopbarClicks, [Rect; 3]) {
    let mut clicks = ScheduleTopbarClicks::default();
    let mut rects = [Rect::NOTHING; 3];
    let mut output = ctx.run_ui(
        RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 300.0))),
            events,
            ..Default::default()
        },
        |ui| {
            clicks = render_schedule_topbar(
                ui,
                &light_scheme(),
                true,
                true,
                true,
                4,
                4,
                "4",
                "4",
                "4",
                UiStyle::Classic,
                None,
            );
            for (slot, key) in
                rects
                    .iter_mut()
                    .zip(["schedule_undo", "schedule_redo", "schedule_scale_keep"])
            {
                *slot = ctx.read_response(ui.scope_id().with(key)).unwrap().rect;
            }
        },
    );
    output.textures_delta.clear();
    (clicks, rects)
}

#[test]
fn p07_history_keep_hit_regions_follow_capsule_at_every_width() {
    for width in [320.0, 412.0, 640.0] {
        let ctx = Context::default();
        install_fonts(&ctx);
        topbar_frame(&ctx, 0.0, width, vec![]);
        let (_, rects) = topbar_frame(&ctx, 1.0, width, vec![]);
        assert!(rects[0].right() <= rects[1].left());
        assert!(rects[1].right() < rects[2].left());
        for (i, rect) in rects.into_iter().enumerate() {
            let pos = rect.center();
            let time = 2.0 + i as f64;
            topbar_frame(
                &ctx,
                time,
                width,
                vec![Event::PointerMoved(pos), pointer(pos, true)],
            );
            topbar_frame(
                &ctx,
                time + 0.05,
                width,
                vec![Event::PointerMoved(pos + egui::vec2(0.5, 0.0))],
            );
            let (click, _) = topbar_frame(&ctx, time + 0.1, width, vec![pointer(pos, false)]);
            assert_eq!(
                [click.undo, click.redo, click.scale_keep],
                [i == 0, i == 1, i == 2]
            );
        }
    }
}
