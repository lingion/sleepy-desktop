use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect};
use sleepy_app::render::pages::{render_schedule_topbar, ScheduleTopbarClicks};
use sleepy_app::render::pages::{show_week_pager, week_page_fraction, WeekPager};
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
fn p07_week_tween_samples_start_middle_end_and_keeps_settled_models() {
    let mut pager = WeekPager::new(3);
    assert!(pager.request(4, 20, 0.0));
    assert_eq!(pager.position, 3.0);
    assert_eq!(pager.settled(), None);
    pager.advance(0.150);
    assert!((pager.position - 3.77556).abs() < 0.0001);
    assert_eq!(pager.settled_week, 3);
    pager.advance(0.300);
    assert_eq!(pager.position, 4.0);
    assert_eq!(pager.settled(), Some(4));
    assert_eq!(week_page_fraction(0.0), 0.0);
    assert_eq!(week_page_fraction(1.0), 1.0);
}

#[test]
fn p07_rapid_requests_continue_from_current_position_and_last_target_wins() {
    let mut pager = WeekPager::new(3);
    pager.request(4, 20, 0.0);
    pager.advance(0.1);
    let before = pager.position;
    pager.request(5, 20, 0.1);
    assert_eq!(pager.position, before);
    pager.request(2, 20, 0.2);
    assert_eq!(pager.settled_week, 3);
    pager.advance(0.5);
    assert_eq!(pager.settled(), Some(2));
    assert!(!pager.request(0, 20, 0.6));
    assert!(!pager.request(21, 20, 0.6));
    assert_eq!(pager.target_week, 2);
}

fn pager_frame(ctx: &Context, pager: &mut WeekPager, time: f64, events: Vec<Event>) {
    let mut output = ctx.run_ui(
        RawInput {
            time: Some(time),
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0))),
            ..Default::default()
        },
        |ui| {
            show_week_pager(ui, pager, 20, true, |ui, _, _| {
                ui.painter()
                    .rect_filled(ui.max_rect(), 0.0, egui::Color32::WHITE);
            })
        },
    );
    output.textures_delta.clear();
}

#[test]
fn p07_vertical_pointer_drag_does_not_start_week_page_motion() {
    let ctx = Context::default();
    let mut pager = WeekPager::new(3);
    pager_frame(&ctx, &mut pager, 0.0, vec![]);
    let down = egui::pos2(200.0, 100.0);
    pager_frame(
        &ctx,
        &mut pager,
        0.01,
        vec![Event::PointerMoved(down), pointer(down, true)],
    );
    pager_frame(
        &ctx,
        &mut pager,
        0.02,
        vec![Event::PointerMoved(egui::pos2(202.0, 140.0))],
    );
    assert_eq!(pager.settled(), Some(3));
    let up = egui::pos2(204.0, 300.0);
    pager_frame(&ctx, &mut pager, 0.03, vec![Event::PointerMoved(up)]);
    pager_frame(&ctx, &mut pager, 0.04, vec![pointer(up, false)]);
    assert_eq!(pager.position, 3.0);
    assert_eq!(pager.settled(), Some(3));
}

#[test]
fn p07_pointer_drag_can_reverse_and_release_back_to_original_page() {
    let ctx = Context::default();
    let mut pager = WeekPager::new(3);
    pager_frame(&ctx, &mut pager, 0.0, vec![]);
    let down = egui::pos2(300.0, 200.0);
    pager_frame(
        &ctx,
        &mut pager,
        0.01,
        vec![Event::PointerMoved(down), pointer(down, true)],
    );
    pager_frame(
        &ctx,
        &mut pager,
        0.02,
        vec![Event::PointerMoved(egui::pos2(270.0, 200.0))],
    );
    pager_frame(
        &ctx,
        &mut pager,
        0.03,
        vec![Event::PointerMoved(egui::pos2(70.0, 200.0))],
    );
    assert!(pager.position > 3.5);
    pager_frame(
        &ctx,
        &mut pager,
        0.04,
        vec![Event::PointerMoved(egui::pos2(280.0, 200.0))],
    );
    assert!(pager.position < 3.5);
    pager_frame(
        &ctx,
        &mut pager,
        0.05,
        vec![pointer(egui::pos2(280.0, 200.0), false)],
    );
    pager_frame(&ctx, &mut pager, 0.35, vec![]);
    assert_eq!(pager.settled(), Some(3));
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
    for (selected, settled) in [(3, None), (4, None), (4, Some(3))] {
        state.sync_settled_week(selected, settled);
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

#[test]
fn p07_nested_tab_week_content_keeps_native_click_and_wheel_routing() {
    use sleepy_app::render::subpage_shell::show_tab_content;
    let ctx = Context::default();
    let mut pager = WeekPager::new(3);
    let mut render = |time, events| {
        let mut button = Rect::NOTHING;
        let mut clicked = false;
        let mut offset = 0.0;
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0))),
                ..Default::default()
            },
            |ui| {
                show_tab_content(
                    ui,
                    egui::Id::unique("p07-nested-tab"),
                    egui::Id::unique(0),
                    egui::Color32::BLACK,
                    |ui| {
                        show_week_pager(ui, &mut pager, 20, true, |ui, _, _| {
                            let scroll = egui::ScrollArea::vertical()
                                .max_height(240.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    let response = ui.button(
                                        sleepy_app::render::strings::resolve_string("course_name"),
                                    );
                                    button = response.rect;
                                    clicked = response.clicked();
                                    ui.add_space(1000.0);
                                });
                            offset = scroll.state.clamped_offset().y;
                        });
                    },
                );
            },
        );
        out.textures_delta.clear();
        (button, clicked, offset)
    };
    let pos = render(0.0, vec![]).0.center();
    render(0.01, vec![Event::PointerMoved(pos), pointer(pos, true)]);
    assert!(render(0.02, vec![pointer(pos, false)]).1);
    render(
        0.03,
        vec![
            Event::PointerMoved(egui::pos2(200.0, 150.0)),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -100.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Default::default(),
            },
        ],
    );
    assert!(render(0.5, vec![]).2 > 0.0);
}

#[test]
fn p07_push_and_pop_use_symmetric_fixed_time_content_poses() {
    use sleepy_app::render::subpage_shell::{page_enter_pose, page_exit_pose, PagePose};
    for _direction in ["push", "pop"] {
        let entry = page_enter_pose(0.0, false);
        let exit = page_exit_pose(0.0, 1.0);
        assert_eq!(
            (entry.scale, entry.alpha, entry.translation_y),
            (0.97, 1.0, 0.0)
        );
        assert_eq!((exit.scale, exit.alpha), (1.0, 1.0));
        let middle_in = page_enter_pose(0.04, false);
        let middle_out = page_exit_pose(0.04, 1.0);
        assert!(middle_in.scale > entry.scale && middle_in.scale < 1.0);
        assert!(middle_out.scale < exit.scale && middle_out.scale > 0.97);
        assert!(middle_out.alpha > 0.0 && middle_out.alpha < 1.0);
        assert_eq!(middle_in.alpha, 1.0);
        assert_eq!(page_enter_pose(1.0, false), PagePose::REST);
        let end = page_exit_pose(1.0, 1.0);
        assert_eq!((end.scale, end.alpha, end.running), (0.97, 0.0, false));
    }
}

#[test]
fn p07_subpage_snapshot_is_inert_and_rapid_pop_restores_opaque_target() {
    use sleepy_app::render::subpage_shell::show_subpage_transition;
    let ctx = Context::default();
    let render = |target, time| {
        let mut calls = 0;
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ui| {
                show_subpage_transition(
                    ui,
                    egui::Id::unique("p07-subpage-slot"),
                    egui::Id::unique(target),
                    egui::Color32::BLACK,
                    |ui| {
                        calls += 1;
                        ui.painter().rect_filled(
                            ui.max_rect().shrink(24.0),
                            0.0,
                            if target == 0 {
                                egui::Color32::RED
                            } else {
                                egui::Color32::GREEN
                            },
                        );
                    },
                );
            },
        );
        out.textures_delta.clear();
        assert_eq!(calls, 1, "only the current page executes");
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill.r() > 0 || r.fill.g() > 0 => Some(r.fill),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(render(0, 0.0), [egui::Color32::RED]);
    assert_eq!(render(1, 1.0), [egui::Color32::RED, egui::Color32::GREEN]);
    let middle = render(1, 1.04);
    assert!(middle[0].a() > 0 && middle[0].a() < 255);
    assert_eq!(middle[1], egui::Color32::GREEN);
    assert_eq!(render(0, 1.05), [egui::Color32::GREEN, egui::Color32::RED]);
    assert_eq!(render(0, 2.05), [egui::Color32::RED]);
}

#[test]
fn p07_outgoing_snapshot_retains_image_until_exit_finishes() {
    use sleepy_app::render::subpage_shell::show_subpage_transition;
    let ctx = Context::default();
    let texture = ctx.load_texture(
        "p07-route-image",
        egui::ColorImage::filled([2, 2], egui::Color32::WHITE),
        Default::default(),
    );
    let image_id = texture.id();
    let render = |target, time| {
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ui| {
                show_subpage_transition(
                    ui,
                    egui::Id::unique("p07-image-slot"),
                    egui::Id::unique(target),
                    egui::Color32::BLACK,
                    |ui| {
                        if target == 0 {
                            ui.painter().image(
                                image_id,
                                ui.max_rect(),
                                Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
                                egui::Color32::WHITE,
                            );
                        }
                    },
                );
            },
        );
        out.textures_delta.clear();
    };
    render(0, 0.0);
    drop(texture);
    assert!(ctx.tex_manager().read().meta(image_id).is_some());
    render(1, 1.0);
    assert!(ctx.tex_manager().read().meta(image_id).is_some());
    render(1, 2.0);
    assert!(ctx.tex_manager().read().meta(image_id).is_none());
}

#[test]
fn p07_tab_entry_fixed_clock_starts_rises_and_settles_without_fading() {
    use sleepy_app::render::subpage_shell::{page_enter_pose, PagePose};
    let start = page_enter_pose(0.0, true);
    assert_eq!(start.scale, 0.97);
    assert_eq!(start.translation_y, 8.0);
    let middle = page_enter_pose(0.04, true);
    assert!((middle.scale - 0.98165).abs() < 0.0001);
    assert!(middle.translation_y > 0.0 && middle.translation_y < 8.0);
    for sample in [start, middle, page_enter_pose(1.0, true)] {
        assert_eq!(sample.alpha, 1.0);
    }
    assert_eq!(page_enter_pose(1.0, true), PagePose::REST);
}

fn tab_frame(
    ctx: &Context,
    selected: &mut usize,
    time: f64,
    events: Vec<Event>,
) -> ([Rect; 3], f32, usize) {
    use sleepy_app::render::subpage_shell::show_tab_content;
    let mut buttons = [Rect::NOTHING; 3];
    let mut scale = 0.0;
    let mut calls = 0;
    let mut out = ctx.run_ui(
        RawInput {
            time: Some(time),
            events,
            ..Default::default()
        },
        |ui| {
            for (index, key) in ["tab_schedule", "tab_manage", "tab_mine"]
                .iter()
                .enumerate()
            {
                let response = ui.button(sleepy_app::render::strings::resolve_string(key));
                buttons[index] = response.rect;
                if response.clicked() {
                    *selected = index;
                }
            }
            let response = show_tab_content(
                ui,
                egui::Id::unique("p07-tab-slot"),
                egui::Id::unique(*selected),
                egui::Color32::BLACK,
                |ui| {
                    calls += 1;
                    ui.label(sleepy_app::render::strings::resolve_string("course_name"));
                },
            );
            scale = response.pose.scale;
        },
    );
    out.textures_delta.clear();
    (buttons, scale, calls)
}

#[test]
fn p07_pointer_tab_changes_draw_one_new_tree_and_latest_key_wins() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let mut selected = 0;
    let (buttons, first, calls) = tab_frame(&ctx, &mut selected, 0.0, vec![]);
    assert_eq!((first, calls), (1.0, 1));
    for (at, target) in [(1.0, 1), (1.02, 2), (1.04, 0)] {
        let pos = buttons[target].center();
        tab_frame(
            &ctx,
            &mut selected,
            at,
            vec![Event::PointerMoved(pos), pointer(pos, true)],
        );
        let (_, start, calls) =
            tab_frame(&ctx, &mut selected, at + 0.001, vec![pointer(pos, false)]);
        assert_eq!(selected, target);
        assert_eq!(calls, 1);
        assert_eq!(start, 0.97);
    }
    let (_, middle, calls) = tab_frame(&ctx, &mut selected, 1.081, vec![]);
    assert!(middle > 0.97 && middle < 1.0);
    assert_eq!(calls, 1);
    assert_eq!(tab_frame(&ctx, &mut selected, 2.0, vec![]).1, 1.0);
}

#[test]
fn p07_course_editor_uses_shared_chrome_and_title_keys_for_every_mode_and_locale() {
    use sleepy_app::render::strings::{resolve_string_locale, set_ui_locale};
    use sleepy_app::render::subpage_shell::{course_editor_title_key, show_course_editor_scaffold};
    use sleepy_app::screens::mine::settings::layout::SettingsStyle;
    for locale in ["zh-CN", "zh-TW", "en", "es", "ja"] {
        set_ui_locale(locale);
        for (full, editing, key) in [
            (false, false, "occurrence_add_title"),
            (true, false, "create_course"),
            (true, true, "edit_course"),
        ] {
            assert_eq!(course_editor_title_key(full, editing), key);
            assert_ne!(resolve_string_locale(key, locale), key);
            for glass in [false, true] {
                let ctx = Context::default();
                install_fonts(&ctx);
                let mut back = Rect::NOTHING;
                let mut out = ctx.run_ui(RawInput::default(), |ui| {
                    let response = show_course_editor_scaffold(
                        ui,
                        &light_scheme(),
                        SettingsStyle::resolve(glass, glass),
                        glass.then_some(sleepy_glass::pipeline::decide::PipelineTier::Full),
                        full,
                        editing,
                        |ui| {
                            ui.label(resolve_string_locale("course_name", locale));
                        },
                    );
                    back = response.back.rect;
                });
                out.textures_delta.clear();
                assert_eq!(back.width(), if glass { 44.0 } else { 48.0 });
                assert!(out
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.shape, egui::Shape::Text(t)
                    if t.galley.job.text == resolve_string_locale(key, locale))));
            }
        }
    }
    set_ui_locale("zh-CN");
}

#[test]
fn p07_pinned_back_hit_target_survives_scroll_and_title_is_one_line() {
    use sleepy_app::render::subpage_shell::show_pinned_subpage;
    use sleepy_app::screens::mine::settings::layout::SettingsStyle;
    let ctx = Context::default();
    install_fonts(&ctx);
    let frame = |time, events| {
        let mut back = Rect::NOTHING;
        let mut clicked = false;
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(240.0, 400.0))),
                ..Default::default()
            },
            |ui| {
                let response = show_pinned_subpage(
                    ui,
                    &light_scheme(),
                    SettingsStyle::resolve(false, false),
                    "settings_reminder_permissions",
                    None,
                    egui::Id::unique("p07-fixed-header"),
                    |ui| {
                        ui.allocate_space(egui::vec2(100.0, 1600.0));
                    },
                );
                back = response.back.rect;
                clicked = response.back.clicked();
            },
        );
        out.textures_delta.clear();
        for shape in &out.shapes {
            if let egui::Shape::Text(text) = &shape.shape {
                assert!(text.galley.rows.len() <= 1);
                assert!(text.pos.x + text.galley.size().x <= 240.0);
            }
        }
        (back, clicked)
    };
    let (back, _) = frame(0.0, vec![]);
    frame(
        0.01,
        vec![
            Event::PointerMoved(egui::pos2(120.0, 200.0)),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -180.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Default::default(),
            },
        ],
    );
    let (after, _) = frame(1.0, vec![]);
    assert_eq!(back, after);
    let pos = back.center();
    frame(1.01, vec![Event::PointerMoved(pos), pointer(pos, true)]);
    frame(1.02, vec![Event::PointerMoved(pos + egui::vec2(0.5, 0.0))]);
    assert!(frame(1.03, vec![pointer(pos, false)]).1);
}

#[test]
fn p07_topbar_color_fixed_time_has_start_middle_end_and_continuous_reversal() {
    use sleepy_app::render::subpage_shell::TopbarColorMotion;
    let start = egui::Color32::TRANSPARENT;
    let end = sleepy_app::render::theme::with_alpha(light_scheme().surface_container, 0.65);
    let mut motion = TopbarColorMotion::new(start, 0.0);
    assert_eq!(motion.sample(end, 0.0), start);
    let middle = motion.sample(end, 0.05);
    assert!(middle.a() > start.a() && middle.a() < end.a());
    assert_eq!(motion.sample(end, 1.0), end);
    assert_eq!(motion.sample(start, 1.0), end);
    let reverse = motion.sample(start, 1.05);
    assert!(reverse.a() > 0 && reverse.a() < end.a());
    assert_eq!(motion.sample(start, 2.0), start);
}

#[test]
fn p07_topbar_fade_has_android_three_vertical_stops() {
    let rect = Rect::from_min_size(egui::pos2(16.0, 24.0), egui::vec2(300.0, 100.0));
    let color = egui::Color32::from_rgba_unmultiplied(80, 100, 120, 200);
    let mesh = sleepy_app::render::subpage_shell::topbar_fade_mesh(rect, color);
    assert_eq!(mesh.vertices.len(), 6);
    assert_eq!(mesh.indices.len(), 12);
    assert_eq!(mesh.vertices[0].pos.y, 24.0);
    assert_eq!(mesh.vertices[2].pos.y, 96.0);
    assert_eq!(mesh.vertices[4].pos.y, 124.0);
    assert_eq!(mesh.vertices[0].color.a(), 200);
    assert_eq!(mesh.vertices[2].color.a(), 156);
    assert_eq!(mesh.vertices[4].color.a(), 0);
    assert_eq!(mesh.vertices[0].color, color);
    assert_eq!(
        mesh.vertices[2].color,
        sleepy_app::render::theme::multiply_alpha(color, 0.78)
    );
    assert_eq!(mesh.vertices[4].color, egui::Color32::TRANSPARENT);
}

#[test]
fn p07_scroll_overlap_selects_real_container_roles_for_both_themes() {
    use sleepy_app::render::subpage_shell::topbar_backing_target;
    let scheme = light_scheme();
    assert_eq!(
        topbar_backing_target(&scheme, false, false, 0.0),
        scheme.background
    );
    assert_eq!(
        topbar_backing_target(&scheme, false, false, 1.0),
        scheme.surface_container
    );
    assert_eq!(
        topbar_backing_target(&scheme, true, false, 0.0),
        egui::Color32::TRANSPARENT
    );
    assert_eq!(
        topbar_backing_target(&scheme, true, false, 1.0),
        sleepy_app::render::theme::with_alpha(scheme.surface_container, 0.65)
    );
    assert_eq!(
        topbar_backing_target(&scheme, true, true, 1.0),
        sleepy_app::render::theme::with_alpha(scheme.surface_container, 0.72)
    );
}

#[test]
fn p07_subpage_topbar_stays_fixed_when_body_scrolls_and_reports_offset() {
    use sleepy_app::render::subpage_shell::show_pinned_subpage;
    use sleepy_app::screens::mine::settings::layout::SettingsStyle;
    for glass in [false, true] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let frame = |time, events| {
            let mut header = Rect::NOTHING;
            let mut offset = 0.0;
            let mut out = ctx.run_ui(
                RawInput {
                    time: Some(time),
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(412.0, 500.0))),
                    ..Default::default()
                },
                |ui| {
                    let response = show_pinned_subpage(
                        ui,
                        &light_scheme(),
                        SettingsStyle::resolve(glass, glass),
                        "create_course",
                        glass.then_some(sleepy_glass::pipeline::decide::PipelineTier::TintOnly),
                        egui::Id::unique("p07-pinned"),
                        |ui| {
                            ui.allocate_space(egui::vec2(100.0, 1600.0));
                        },
                    );
                    header = response.header_rect;
                    offset = response.scroll_offset;
                },
            );
            out.textures_delta.clear();
            (header, offset)
        };
        let (header, offset) = frame(0.0, vec![]);
        assert_eq!(offset, 0.0);
        frame(
            0.01,
            vec![
                Event::PointerMoved(egui::pos2(200.0, 250.0)),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -180.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: Default::default(),
                },
            ],
        );
        let (scrolled_header, scrolled) = frame(1.0, vec![]);
        assert_eq!(scrolled_header, header);
        assert!(scrolled > 0.01);
    }
}

#[test]
fn p07_subpage_topbar_has_glass_only_on_back_button() {
    use sleepy_app::render::subpage_shell::show_subpage_header_material;
    use sleepy_app::screens::mine::settings::layout::SettingsStyle;
    for glass in [false, true] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            show_subpage_header_material(
                ui,
                &light_scheme(),
                SettingsStyle::resolve(glass, glass),
                "create_course",
                glass.then_some(sleepy_glass::pipeline::decide::PipelineTier::Full),
            );
        });
        out.textures_delta.clear();
        let shapes = flatten_shapes(out.shapes.iter().map(|s| &s.shape));
        let rects = callback_rects(&shapes);
        if glass {
            assert_eq!(rects.len(), 1, "玻璃顶栏只允许返回键一处玻璃");
            let rect = rects[0];
            assert!((rect.width() - 44.0).abs() < 0.1, "{rect:?}");
            assert!((rect.height() - 44.0).abs() < 0.1, "{rect:?}");
            let callback = shapes
                .iter()
                .position(|s| matches!(s, egui::Shape::Callback(_)))
                .unwrap();
            let text = shapes
                .iter()
                .position(|s| matches!(s, egui::Shape::Text(_)))
                .unwrap();
            assert!(callback < text);
        } else {
            assert!(rects.is_empty());
        }
    }
}

#[test]
fn p07_scrolled_glass_topbar_adds_no_glass_slab() {
    use sleepy_app::render::subpage_shell::show_subpage_header_scrolled;
    use sleepy_app::screens::mine::settings::layout::SettingsStyle;
    let ctx = Context::default();
    install_fonts(&ctx);
    let mut out = ctx.run_ui(RawInput::default(), |ui| {
        show_subpage_header_scrolled(
            ui,
            &light_scheme(),
            SettingsStyle::resolve(true, true),
            "create_course",
            Some(sleepy_glass::pipeline::decide::PipelineTier::Full),
            40.0,
        );
    });
    out.textures_delta.clear();
    let shapes = flatten_shapes(out.shapes.iter().map(|s| &s.shape));
    let rects = callback_rects(&shapes);
    assert_eq!(rects.len(), 1, "滚动后的玻璃顶栏不得额外画整条玻璃底");
    assert!(rects[0].width() <= 44.1, "{:?}", rects[0]);
}

fn flatten_shapes<'a>(shapes: impl Iterator<Item = &'a egui::Shape>) -> Vec<&'a egui::Shape> {
    fn walk<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::Shape>) {
        out.push(shape);
        if let egui::Shape::Vec(children) = shape {
            for child in children {
                walk(child, out);
            }
        }
    }
    let mut out = Vec::new();
    for shape in shapes {
        walk(shape, &mut out);
    }
    out
}

fn callback_rects(shapes: &[&egui::Shape]) -> Vec<egui::Rect> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            egui::Shape::Callback(callback) => Some(callback.rect),
            _ => None,
        })
        .collect()
}

#[test]
fn p07_manage_view_all_shows_state_layer_only_while_pressed_and_keeps_action() {
    use sleepy_app::render::pages::{show_manage_tab_styled, ManageTabAction};
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let frame = |time, events| {
        let mut action = None;
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 800.0))),
                ..Default::default()
            },
            |ui| {
                action = show_manage_tab_styled(ui, &scheme, None, 1, 0, UiStyle::Classic);
            },
        );
        out.textures_delta.clear();
        let label = sleepy_app::render::strings::resolve_string("manage_view_all_tables");
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == label => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap();
        let held = out.shapes.iter().any(|s| {
            matches!(&s.shape, egui::Shape::Rect(r)
            if r.fill == sleepy_app::render::theme::with_alpha(scheme.primary, 0.1))
        });
        (action, pos, held)
    };
    let (_, pos, held) = frame(0.0, vec![]);
    assert!(!held);
    let (_, _, held) = frame(0.01, vec![Event::PointerMoved(pos), pointer(pos, true)]);
    assert!(held);
    frame(0.02, vec![Event::PointerMoved(pos + egui::vec2(0.5, 0.0))]);
    let (action, _, held) = frame(0.03, vec![pointer(pos, false)]);
    assert_eq!(action, Some(ManageTabAction::AllTables));
    assert!(!held);
}

#[test]
fn p07_capsule_spring_scales_whole_group_and_returns_after_release() {
    let ctx = Context::default();
    let pos = egui::pos2(30.0, 30.0);
    let frame = |time, events| {
        let mut value = 0.0;
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 100.0))),
                ..Default::default()
            },
            |ui| {
                let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(60.0, 60.0));
                let response =
                    ui.interact(rect, egui::Id::unique("p07-capsule"), egui::Sense::click());
                value = sleepy_app::render::subpage_shell::schedule_capsule_scale(
                    ui,
                    response.id,
                    response.is_pointer_button_down_on(),
                );
            },
        );
        out.textures_delta.clear();
        value
    };
    assert_eq!(frame(0.0, vec![]), 1.0);
    frame(0.01, vec![Event::PointerMoved(pos), pointer(pos, true)]);
    let middle = frame(0.06, vec![Event::PointerMoved(pos + egui::vec2(1.0, 0.0))]);
    assert!(middle > 1.0 && middle < 1.08);
    assert!((frame(1.0, vec![]) - 1.08).abs() < 0.001);
    frame(1.01, vec![pointer(pos, false)]);
    assert!((frame(2.0, vec![]) - 1.0).abs() < 0.001);
}

#[test]
fn p07_glass_foreground_alpha_follows_lift_and_recovers_after_pointer_release() {
    use sleepy_app::render::subpage_shell::{control_press_lift, glass_control_content_alpha};
    assert_eq!(glass_control_content_alpha(0.5, 0.0), 1.0);
    assert_eq!(glass_control_content_alpha(0.5, 0.5), 0.75);
    assert_eq!(glass_control_content_alpha(0.5, 1.0), 0.5);
    assert_eq!(glass_control_content_alpha(0.8, 1.0), 0.8);
    let ctx = Context::default();
    let pos = egui::pos2(30.0, 30.0);
    let frame = |time, events| {
        let mut alpha = 0.0;
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 100.0))),
                ..Default::default()
            },
            |ui| {
                let response = ui.interact(
                    Rect::from_min_size(Pos2::ZERO, egui::vec2(60.0, 60.0)),
                    egui::Id::unique("p07-lift"),
                    egui::Sense::click(),
                );
                alpha = glass_control_content_alpha(0.5, control_press_lift(ui, &response));
            },
        );
        out.textures_delta.clear();
        alpha
    };
    assert_eq!(frame(0.0, vec![]), 1.0);
    assert_eq!(
        frame(0.01, vec![Event::PointerMoved(pos), pointer(pos, true)]),
        1.0
    );
    let held = frame(0.51, vec![Event::PointerMoved(pos + egui::vec2(1.0, 0.0))]);
    assert!((held - 0.5).abs() < 0.01);
    frame(0.52, vec![pointer(pos, false)]);
    assert!((frame(1.02, vec![]) - 1.0).abs() < 0.01);
}

fn switch_frame(
    ctx: &Context,
    time: f64,
    events: Vec<Event>,
    selected: sleepy_app::screens::schedule::topbar::ViewMode,
) -> (
    Option<sleepy_app::screens::schedule::topbar::ViewMode>,
    [Rect; 2],
    f32,
) {
    let mut value = None;
    let mut rects = [Rect::NOTHING; 2];
    let scheme = light_scheme();
    let mut out = ctx.run_ui(
        RawInput {
            time: Some(time),
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(412.0, 300.0))),
            ..Default::default()
        },
        |ui| {
            value = sleepy_app::render::pages::show_view_switcher_material(
                ui,
                &scheme,
                selected,
                true,
                Some(sleepy_glass::pipeline::decide::PipelineTier::TintOnly),
            );
            for (i, rect) in rects.iter_mut().enumerate() {
                *rect = ctx
                    .read_response(
                        ui.scope_id()
                            .with("schedule-view-motion")
                            .with(("view_segment", i)),
                    )
                    .unwrap()
                    .rect;
            }
        },
    );
    out.textures_delta.clear();
    let x = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.fill == scheme.secondary_container => Some(r.rect.center().x),
            _ => None,
        })
        .unwrap();
    (value, rects, x)
}

#[test]
fn p07_segment_pointer_reversal_dispatches_latest_request_before_parent_ack() {
    use sleepy_app::screens::schedule::topbar::ViewMode::*;
    let ctx = Context::default();
    install_fonts(&ctx);
    let (_, rects, _) = switch_frame(&ctx, 0.0, vec![], Full);
    let left = rects[0].center();
    let right = rects[1].center();
    switch_frame(
        &ctx,
        0.01,
        vec![Event::PointerMoved(left), pointer(left, true)],
        Full,
    );
    let (next, _, _) = switch_frame(&ctx, 0.02, vec![Event::PointerMoved(right)], Full);
    assert_eq!(next, Some(Cards));
    let (reverse, _, _) = switch_frame(&ctx, 0.03, vec![Event::PointerMoved(left)], Full);
    assert_eq!(reverse, Some(Full));
    let (release, _, _) = switch_frame(&ctx, 0.04, vec![pointer(left, false)], Full);
    assert_eq!(release, None);
}

#[test]
fn p07_segment_fixed_clock_moves_lens_between_resting_seats() {
    use sleepy_app::screens::schedule::topbar::ViewMode::*;
    let ctx = Context::default();
    install_fonts(&ctx);
    let (_, _, start) = switch_frame(&ctx, 0.0, vec![], Full);
    let (_, _, request) = switch_frame(&ctx, 0.01, vec![], Cards);
    assert_eq!(request, start);
    let (_, _, middle) = switch_frame(&ctx, 0.05, vec![], Cards);
    let (_, rects, end) = switch_frame(&ctx, 1.0, vec![], Cards);
    assert!(start < middle && middle < end);
    assert!((end - rects[1].center().x).abs() < 0.01);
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
        assert!(rects[1].right() <= rects[2].left() + 0.01);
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

#[test]
fn p07_topbar_and_switcher_stack_without_extra_spacing() {
    use sleepy_app::render::pages::show_view_switcher_material;
    use sleepy_app::screens::schedule::topbar::ViewMode;
    for (ui_style, tier, optical, bar_expected, switch_expected) in [
        (UiStyle::Classic, None, false, 60.0, 120.0),
        (
            UiStyle::LiquidGlass,
            Some(sleepy_glass::pipeline::decide::PipelineTier::Full),
            true,
            48.0,
            88.0,
        ),
    ] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let mut measured = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut output = ctx.run_ui(
            RawInput {
                time: Some(0.0),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(412.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let top = ui.cursor().top();
                render_schedule_topbar(
                    ui,
                    &light_scheme(),
                    false,
                    false,
                    false,
                    4,
                    4,
                    "4",
                    "4",
                    "4",
                    ui_style,
                    tier,
                );
                let after_bar = ui.cursor().top() - top;
                show_view_switcher_material(ui, &light_scheme(), ViewMode::Cards, optical, tier);
                let after_switch = ui.cursor().top() - top;
                measured = (after_bar, after_switch, ui.spacing().item_spacing.y);
            },
        );
        output.textures_delta.clear();
        let (after_bar, after_switch, spacing) = measured;
        assert!(
            (after_bar - bar_expected).abs() < 0.01,
            "{ui_style:?}: topbar displacement {after_bar} != {bar_expected}"
        );
        assert!(
            (after_switch - switch_expected).abs() < 0.01,
            "{ui_style:?}: switcher displacement {after_switch} != {switch_expected}"
        );
        assert!(
            (spacing - 4.0).abs() < 0.01,
            "{ui_style:?}: spacing {spacing}"
        );
    }
}
