use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect};
use sleepy_app::render::pages::{render_schedule_topbar, ScheduleTopbarClicks};
use sleepy_app::screens::schedule::float_drag::CourseFloatState;
use sleepy_app::theme::{fonts::install_fonts, palette::light_scheme};
use sleepy_core::model::Course;
use sleepy_core::prefs::store::UiStyle;

fn active_float(week: i32) -> CourseFloatState {
    CourseFloatState {
        course: Some(Course::default()),
        week,
        ..Default::default()
    }
}

#[test]
fn p07_manual_week_change_dismisses_old_float() {
    let mut state = active_float(3);
    state.sync_settled_week(4, Some(4));
    assert!(!state.active());
}

#[test]
fn p07_edge_drop_waits_for_selected_and_settled_to_agree() {
    let mut state = active_float(4);
    state.chip_pending = true;
    for settled in [None, Some(3)] {
        state.sync_settled_week(3, settled);
        assert!(state.active() && state.chip_pending);
    }
    state.sync_settled_week(4, Some(4));
    assert!(state.active());
    assert!(!state.chip_pending);
    state.sync_settled_week(5, Some(5));
    assert!(!state.active());
}

#[test]
fn p07_drag_keeps_float_across_week_then_dismisses_after_release() {
    let mut state = active_float(3);
    state.dragging = true;
    state.sync_settled_week(4, Some(4));
    assert!(state.active());
    state.dragging = false;
    state.sync_settled_week(4, Some(4));
    assert!(!state.active());
}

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
