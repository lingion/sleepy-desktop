use egui::{Context, Pos2, RawInput, Rect, Shape};
use sleepy_app::render::dialog_actions::{show_dialog_actions, DialogActionSpec};
use sleepy_app::render::dialog_shell::dialog_shell;
use sleepy_app::shell::nav::UiStyle;
use sleepy_app::theme::{fonts::install_fonts, palette::light_scheme};

// Shape-only assertions intentionally discard texture work; screenshot scenes
// keep and merge every delta in the golden harness instead.
fn run(ctx: &Context, raw: RawInput, draw: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
    let mut output = ctx.run_ui(raw, draw);
    output.textures_delta.clear();
    output
}

fn context() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    ctx
}

fn input(time: f64) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 800.0))),
        time: Some(time),
        ..Default::default()
    }
}

fn paint(ctx: &Context, raw: RawInput, style: UiStyle, confirm: &str) -> egui::FullOutput {
    let scheme = light_scheme();
    run(ctx, raw, |ui| {
        dialog_shell(
            ui.ctx(),
            &scheme,
            style,
            false,
            None,
            "p09_actions",
            "title",
            |ui, _| {
                ui.button("body button").clicked();
            },
            |ui, width| {
                show_dialog_actions(
                    ui,
                    &scheme,
                    &DialogActionSpec {
                        dismiss: Some("Cancel"),
                        third: None,
                        confirm,
                        destructive: false,
                        third_destructive: false,
                    },
                    width,
                );
            },
        );
    })
}

#[test]
fn g097_glass_actions_have_native_type_and_body_keeps_its_style() {
    let ctx = context();
    for index in 0..3 {
        let _ = paint(&ctx, input(f64::from(index)), UiStyle::LiquidGlass, "Save");
    }
    let out = paint(&ctx, input(3.0), UiStyle::LiquidGlass, "Save");
    for text in ["Cancel", "Save"] {
        let text = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(t) if t.galley.job.text == text => Some(t),
                _ => None,
            })
            .unwrap();
        assert_eq!(text.galley.job.sections[0].format.font_id.size, 17.0);
        assert_eq!(text.galley.job.sections[0].format.line_height, Some(21.0));
    }
    let body = out
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Text(t) if t.galley.job.text == "body button" => Some(t),
            _ => None,
        })
        .unwrap();
    assert_ne!(body.galley.job.sections[0].format.font_id.size, 17.0);
}

#[test]
fn g114_date_overlay_uses_360_pane_34_corners_and_keeps_window_margins() {
    use sleepy_app::render::date_time_pickers::{show_glass_date_picker, DatePickerState};
    use sleepy_app::render::dialog_shell::DialogTheme;
    for width in [300.0, 700.0] {
        let ctx = context();
        let mut state = DatePickerState::new(chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap());
        for frame in 0..5 {
            let mut raw = input(f64::from(frame));
            raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 800.0)));
            let out = run(&ctx, raw, |ui| {
                show_glass_date_picker(
                    ui.ctx(),
                    &light_scheme(),
                    &mut state,
                    DialogTheme {
                        style: UiStyle::LiquidGlass,
                        dark: false,
                        tier: None,
                    },
                    egui::Id::unique("p09_date"),
                    &|_| true,
                );
            });
            if frame == 4 {
                let panel = out
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        Shape::Rect(rect)
                            if rect.fill == light_scheme().surface_container_high
                                && rect.corner_radius.nw == 34 =>
                        {
                            Some(rect)
                        }
                        _ => None,
                    })
                    .unwrap();
                assert!(panel.rect.width() <= 360.5);
                assert!(panel.rect.left() >= 16.0);
                assert!(panel.rect.right() <= width - 16.0);
                assert!(panel.rect.bottom() <= 784.0);
            }
        }
        assert_eq!(state.confirm_text().as_deref(), Some("2026-12-07"));
    }
}

#[test]
fn g046_table_delete_and_course_save_error_use_scoped_glass_shell() {
    use sleepy_app::render::dialog_shell::{with_dialog_theme, DialogTheme};
    use sleepy_app::render::edit_paint::{show_delete_table_confirm, show_save_error_dialog};
    for save_error in [false, true] {
        let ctx = context();
        let mut out = None;
        for frame in 0..4 {
            out = Some(run(&ctx, input(f64::from(frame)), |ui| {
                with_dialog_theme(
                    &ui.ctx().clone(),
                    DialogTheme {
                        style: UiStyle::LiquidGlass,
                        dark: false,
                        tier: None,
                    },
                    || {
                        if save_error {
                            show_save_error_dialog(ui, &light_scheme(), "error");
                        } else {
                            show_delete_table_confirm(ui, &light_scheme(), "delete message");
                        }
                    },
                );
            }));
        }
        let out = out.unwrap();
        assert!(out.shapes.iter().any(|shape| matches!(&shape.shape, Shape::Rect(r) if r.corner_radius.nw == 34 && (r.rect.width() - 320.0).abs() < 0.5)));
        if !save_error {
            let positions: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    Shape::Text(t)
                        if ["cancel", "delete"].iter().any(|key| {
                            sleepy_app::render::strings::resolve_string(key) == t.galley.job.text
                        }) =>
                    {
                        Some(t.pos)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(positions.len(), 2);
            assert!(positions[0].x < positions[1].x || positions[0].y < positions[1].y);
        }
    }
}

#[test]
fn period_dialogs_share_the_alert_shell_and_copy_preserves_draft() {
    use sleepy_app::render::dialog_shell::DialogTheme;
    use sleepy_app::render::period_edit::{
        show_period_copy_dialog, show_period_delete_dialog, show_period_preview_dialog,
    };
    let source = sleepy_core::model::PeriodTable {
        id: 1,
        name: "source".into(),
        nodes_per_day: 12,
        time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.into(),
        smart_config_json: String::new(),
        combo_schedule_json: String::new(),
        created_at: 0,
        updated_at: 0,
    };
    let preview = sleepy_core::time_table::PeriodTablePreview {
        changed_courses: vec![],
        unchanged_count: 2,
    };
    for mode in 0..3 {
        let ctx = context();
        let mut name = "copy".to_string();
        let mut output = None;
        for frame in 0..4 {
            output = Some(run(&ctx, input(f64::from(frame)), |ui| {
                let theme = DialogTheme {
                    style: UiStyle::LiquidGlass,
                    dark: false,
                    tier: None,
                };
                let id = egui::Id::unique("p09_period");
                let action = match mode {
                    0 => show_period_preview_dialog(
                        ui.ctx(),
                        &light_scheme(),
                        theme,
                        id,
                        1,
                        &preview,
                    ),
                    1 => show_period_delete_dialog(
                        ui.ctx(),
                        &light_scheme(),
                        theme,
                        id,
                        &source,
                        &[],
                        false,
                    ),
                    _ => show_period_copy_dialog(
                        ui.ctx(),
                        &light_scheme(),
                        theme,
                        id,
                        &mut name,
                        &source,
                        &[],
                        std::slice::from_ref(&source),
                    ),
                };
                assert!(action.is_none());
            }));
        }
        assert!(output.unwrap().shapes.iter().any(|shape| matches!(&shape.shape, Shape::Rect(rect) if rect.corner_radius.nw == 34 && (rect.rect.width() - 320.0).abs() < 0.5)));
        assert_eq!(name, "copy");
    }
}

fn classic_period_frame(
    ctx: &Context,
    raw: RawInput,
    mode: usize,
    name: &mut String,
) -> (
    egui::FullOutput,
    Option<sleepy_app::render::period_edit::PeriodEditAction>,
) {
    use sleepy_app::render::dialog_shell::DialogTheme;
    use sleepy_app::render::period_edit::{
        show_period_copy_dialog, show_period_delete_dialog, show_period_preview_dialog,
    };
    let source = sleepy_core::model::PeriodTable {
        id: 1,
        name: "source".into(),
        nodes_per_day: 12,
        time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.into(),
        smart_config_json: String::new(),
        combo_schedule_json: String::new(),
        created_at: 0,
        updated_at: 0,
    };
    let preview = sleepy_core::time_table::PeriodTablePreview {
        changed_courses: vec![],
        unchanged_count: 2,
    };
    let mut action = None;
    let output = run(ctx, raw, |ui| {
        let theme = DialogTheme {
            style: UiStyle::Classic,
            dark: false,
            tier: None,
        };
        let id = egui::Id::unique("p09_classic_period");
        action = match mode {
            0 => show_period_preview_dialog(ui.ctx(), &light_scheme(), theme, id, 1, &preview),
            1 => {
                show_period_delete_dialog(ui.ctx(), &light_scheme(), theme, id, &source, &[], false)
            }
            _ => show_period_copy_dialog(
                ui.ctx(),
                &light_scheme(),
                theme,
                id,
                name,
                &source,
                &[],
                std::slice::from_ref(&source),
            ),
        };
    });
    (output, action)
}

fn period_text<'a>(output: &'a egui::FullOutput, label: &str) -> &'a egui::epaint::TextShape {
    output
        .shapes
        .iter()
        .find_map(|entry| match &entry.shape {
            Shape::Text(text) if text.galley.job.text == label => Some(text),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing period dialog text: {label}"))
}

fn assert_classic_period_title_and_actions(mode: usize, title_key: &str, confirm_key: &str) {
    use sleepy_app::render::strings::resolve_string;
    let ctx = context();
    let mut name = "copy".to_string();
    for frame in 0..6 {
        let (output, action) = classic_period_frame(&ctx, input(f64::from(frame)), mode, &mut name);
        assert!(action.is_none());
        if frame != 5 {
            continue;
        }
        let scheme = light_scheme();
        let title = period_text(&output, &resolve_string(title_key));
        assert_eq!(title.galley.job.sections[0].format.color, scheme.on_surface);
        let cancel = period_text(&output, &resolve_string("cancel"));
        let confirm = period_text(&output, &resolve_string(confirm_key));
        assert!(cancel.pos.x + cancel.galley.size().x < confirm.pos.x);
        assert!((cancel.pos.y - confirm.pos.y).abs() < 0.5);
        let body_top = if mode == 2 {
            output
                .shapes
                .iter()
                .find_map(|entry| match &entry.shape {
                    Shape::Rect(rect) if rect.fill == scheme.surface_container_highest => {
                        Some(rect.rect.top())
                    }
                    _ => None,
                })
                .expect("copy name field")
        } else {
            let body = output
                .shapes
                .iter()
                .find_map(|entry| match &entry.shape {
                    Shape::Text(text)
                        if text.galley.job.sections[0].format.color
                            == scheme.on_surface_variant =>
                    {
                        Some(text)
                    }
                    _ => None,
                })
                .expect("period body uses on_surface_variant");
            body.pos.y
        };
        let expected_gap = if mode == 2 { 20.0 } else { 8.0 };
        assert!((body_top - title.pos.y - title.galley.size().y - expected_gap).abs() < 0.5);
        if mode == 1 {
            assert_eq!(
                confirm.galley.job.sections[0].format.color,
                scheme.on_error_container
            );
            assert!(output
                .shapes
                .iter()
                .any(|entry| matches!(&entry.shape, Shape::Rect(rect)
                if rect.fill == scheme.error_container && rect.rect.contains(confirm.pos))));
        }
    }
}

#[test]
fn classic_period_preview_has_title_and_cancel_before_confirm() {
    assert_classic_period_title_and_actions(
        0,
        "period_table_save_preview_title",
        "period_table_preview_confirm",
    );
}

#[test]
fn classic_period_delete_has_title_and_cancel_before_destructive_confirm() {
    assert_classic_period_title_and_actions(1, "period_table_delete_confirm", "delete");
}

#[test]
fn classic_period_copy_has_title_and_cancel_before_confirm() {
    assert_classic_period_title_and_actions(2, "period_table_copy_dialog_title", "ok");
}

#[test]
fn classic_period_copy_disables_blank_and_duplicate_names() {
    use sleepy_app::render::period_edit::PeriodEditAction;
    use sleepy_app::render::strings::resolve_string;
    for draft in ["   ", "source", "copy"] {
        let ctx = context();
        let mut name = draft.to_string();
        let mut position = Pos2::ZERO;
        for frame in 0..6 {
            let (output, action) =
                classic_period_frame(&ctx, input(f64::from(frame)), 2, &mut name);
            assert!(action.is_none());
            if frame == 5 {
                let confirm = period_text(&output, &resolve_string("ok"));
                position = confirm.pos + confirm.galley.size() / 2.0;
                if draft != "copy" {
                    let scheme = light_scheme();
                    assert_eq!(
                        confirm.galley.job.sections[0].format.color,
                        scheme.on_surface.gamma_multiply(0.38)
                    );
                    assert_eq!(confirm.opacity_factor, 1.0);
                    assert!(output.shapes.iter().any(|entry| matches!(&entry.shape, Shape::Rect(rect)
                        if rect.fill == scheme.on_surface.gamma_multiply(0.12) && rect.rect.contains(position))));
                }
            }
        }
        for (step, pressed) in [None, Some(true), None, Some(false)]
            .into_iter()
            .enumerate()
        {
            // egui's click duration cap (max_click_duration) is 0.8 seconds; step spacing must stay well under it so press and release count as a click.
            let mut raw = input(6.0 + step as f64 * 0.05);
            raw.events.push(egui::Event::PointerMoved(position));
            if let Some(pressed) = pressed {
                raw.events.push(egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                });
            }
            let (_, action) = classic_period_frame(&ctx, raw, 2, &mut name);
            let expected = (step == 3 && draft == "copy").then_some(PeriodEditAction::ConfirmCopy);
            assert_eq!(action, expected, "draft={draft:?}, step={step}");
        }
    }
}

#[test]
fn g099_equal_cells_use_widest_label_and_three_actions_stack() {
    use sleepy_app::render::dialog_actions::{glass_action_layout, DialogActionLayout};
    assert_eq!(
        glass_action_layout(&[40.0, 90.0], 208.0),
        DialogActionLayout::Horizontal(vec![100.0, 100.0])
    );
    assert_eq!(
        glass_action_layout(&[40.0, 101.0], 208.0),
        DialogActionLayout::Vertical(208.0)
    );
    assert_eq!(
        glass_action_layout(&[40.0, 40.0, 40.0], 500.0),
        DialogActionLayout::Vertical(500.0)
    );
}

#[test]
fn g102_course_save_uses_shared_glass_geometry_and_classic_keeps_its_shell() {
    use sleepy_app::render::dialog_shell::{with_dialog_theme, DialogTheme};
    use sleepy_app::render::edit_paint::show_save_dialog;
    use sleepy_app::screens::edit::save_dialogs::Question;
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        let ctx = context();
        let q = Question {
            title: "save title".into(),
            message: "message".into(),
            choices: vec!["Save".into()],
            destructive: false,
        };
        let draw = |time| {
            run(&ctx, input(time), |ui| {
                let dialog_ctx = ui.ctx().clone();
                with_dialog_theme(
                    &dialog_ctx,
                    DialogTheme {
                        style,
                        dark: false,
                        tier: None,
                    },
                    || {
                        show_save_dialog(ui, &light_scheme(), &q);
                    },
                );
            })
        };
        let _ = draw(0.0);
        let _ = draw(1.0);
        let out = draw(2.0);
        let panel = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Rect(rect) if rect.fill == light_scheme().surface_container_high => {
                    Some(rect)
                }
                _ => None,
            })
            .unwrap();
        let expected = if style == UiStyle::LiquidGlass {
            320.0
        } else {
            560.0
        };
        assert!((panel.rect.width() - expected).abs() < 0.5);
        assert_eq!(
            panel.corner_radius.nw,
            if style == UiStyle::LiquidGlass {
                34
            } else {
                28
            }
        );
    }
}

#[test]
fn g099_painted_short_actions_are_equal_and_long_pair_wraps_together() {
    for confirm in [
        "Save",
        "A very long translated confirmation action which must wrap",
    ] {
        let ctx = context();
        let _ = paint(&ctx, input(0.0), UiStyle::LiquidGlass, confirm);
        let _ = paint(&ctx, input(1.0), UiStyle::LiquidGlass, confirm);
        let out = paint(&ctx, input(2.0), UiStyle::LiquidGlass, confirm);
        let primary = light_scheme().primary;
        let fill = egui::Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 31);
        let buttons: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Rect(rect) if rect.fill == fill => Some(rect.rect),
                _ => None,
            })
            .collect();
        assert_eq!(buttons.len(), 2);
        assert!((buttons[0].width() - buttons[1].width()).abs() < 0.5);
        assert!((buttons[0].height() - buttons[1].height()).abs() < 0.5);
        if confirm == "Save" {
            assert!((buttons[0].top() - buttons[1].top()).abs() < 0.5);
            assert!((buttons[1].left() - buttons[0].right() - 8.0).abs() < 0.5);
        } else {
            assert!((buttons[1].top() - buttons[0].bottom() - 8.0).abs() < 0.5);
            assert!(buttons[1].height() > 48.0);
        }
    }
}

#[test]
fn g109_press_spring_has_fixed_start_middle_end_and_continuous_release() {
    use sleepy_app::render::dialog_shell::PanePressMotion;
    let mut motion = PanePressMotion::default();
    assert_eq!(motion.advance(1.0, false), 1.0);
    assert_eq!(motion.advance(2.0, true), 1.0);
    let middle = motion.advance(2.12, true);
    assert!(middle > 1.0 && middle < 1.014, "{middle}");
    assert!((motion.advance(4.0, true) - 1.0125).abs() < 0.00001);
    assert!((motion.advance(4.0, false) - 1.0125).abs() < 0.00001);
    assert!(motion.advance(4.12, false) < 1.0125);
    assert_eq!(motion.advance(6.0, false), 1.0);
    let mut motion = PanePressMotion::default();
    motion.advance(1.0, true);
    let before = motion.advance(1.05, true);
    assert_eq!(motion.advance(1.05, false), before);
}

#[test]
fn g100_each_action_press_move_release_scales_the_whole_panel() {
    use egui::{Event, Modifiers, PointerButton};
    for label in ["Cancel", "Save"] {
        let ctx = context();
        let _ = paint(&ctx, input(0.0), UiStyle::LiquidGlass, "Save");
        let _ = paint(&ctx, input(0.1), UiStyle::LiquidGlass, "Save");
        let stable = paint(&ctx, input(0.2), UiStyle::LiquidGlass, "Save");
        let pos = stable
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == label => {
                    Some(text.pos + text.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap();
        let mut down = input(1.0);
        down.events = vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ];
        let _ = paint(&ctx, down, UiStyle::LiquidGlass, "Save");
        let mut moved = input(1.12);
        moved.events = vec![Event::PointerMoved(pos + egui::vec2(2.0, 0.0))];
        let _ = paint(&ctx, moved, UiStyle::LiquidGlass, "Save");
        let layer = egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("dialog_shell_panel").with("p09_actions"),
        );
        assert!(ctx.layer_transform_to_global(layer).unwrap().scaling > 1.0);
        let mut up = input(1.3);
        up.events = vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }];
        let _ = paint(&ctx, up, UiStyle::LiquidGlass, "Save");
        let _ = paint(&ctx, input(3.3), UiStyle::LiquidGlass, "Save");
        assert!(ctx.layer_transform_to_global(layer).is_none());
    }
}

#[test]
fn g101_drawing_halo_reserves_scaled_edges_inside_narrow_viewport() {
    use sleepy_app::render::dialog_shell::{glass_drawing_halo, glass_safe_width};
    for viewport in [180.0, 280.0, 340.0, 900.0] {
        let width = glass_safe_width(viewport, 320.0);
        let center = egui::pos2(viewport / 2.0, 400.0);
        let pane = Rect::from_center_size(center, egui::vec2(width, 300.0));
        let halo = glass_drawing_halo(width);
        let visual =
            egui::emath::TSTransform::new(center.to_vec2() * (1.0 - 1.014), 1.014).mul_rect(pane);
        assert!(pane.expand(halo).contains_rect(visual));
        assert!(visual.left() >= 16.0);
        assert!(visual.right() <= viewport - 16.0);
    }
}

fn editor_frame(
    ctx: &Context,
    time: f64,
    editor: &mut sleepy_app::screens::edit::course_editor::CourseEditor,
) -> egui::FullOutput {
    use sleepy_app::render::dialog_shell::{with_dialog_theme, DialogTheme};
    run(ctx, input(time), |ui| {
        let dialog_ctx = ui.ctx().clone();
        with_dialog_theme(
            &dialog_ctx,
            DialogTheme {
                style: UiStyle::LiquidGlass,
                dark: false,
                tier: None,
            },
            || {
                sleepy_app::render::edit_paint::show_course_editor(
                    ui,
                    &light_scheme(),
                    editor,
                    false,
                    false,
                    "",
                    sleepy_core::time_table::DEFAULT_TIME_JSON,
                    16,
                    true,
                );
            },
        );
    })
}

fn assert_glass_editor_panel(
    ctx: &Context,
    editor: &mut sleepy_app::screens::edit::course_editor::CourseEditor,
    title: &str,
) {
    let _ = editor_frame(ctx, 0.0, editor);
    let _ = editor_frame(ctx, 0.1, editor);
    let out = editor_frame(ctx, 0.2, editor);
    assert!(out.shapes.iter().any(|shape| matches!(&shape.shape, Shape::Rect(rect) if rect.corner_radius.nw == 34 && (rect.rect.width() - 320.0).abs() < 0.5)));
    let title = out
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Text(t) if t.galley.job.text == title => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(title.galley.job.sections[0].format.font_id.size, 17.0);
}

#[test]
fn m208_delete_course_uses_shared_glass_shell() {
    let mut editor =
        sleepy_app::screens::edit::course_editor::CourseEditor::new(None, None, None, 12);
    editor.delete_confirm = true;
    assert_glass_editor_panel(
        &context(),
        &mut editor,
        &sleepy_app::render::strings::resolve_string("confirm_delete"),
    );
}

#[test]
fn group_color_confirmation_uses_glass_shell_without_changing_picker_state() {
    let mut editor =
        sleepy_app::screens::edit::course_editor::CourseEditor::new(None, None, None, 12);
    editor.pending_group_color_hex = Some("#336699".into());
    assert_glass_editor_panel(
        &context(),
        &mut editor,
        &sleepy_app::render::strings::resolve_string("group_color_confirm_title"),
    );
    assert_eq!(editor.pending_group_color_hex.as_deref(), Some("#336699"));
    assert!(editor.group_picker.is_none());
}

#[test]
fn m200_candidate_picker_uses_shared_glass_shell() {
    let mut editor =
        sleepy_app::screens::edit::course_editor::CourseEditor::new(None, None, None, 12);
    editor.edge_pick_target = Some(editor.blocks[0].id);
    assert_glass_editor_panel(
        &context(),
        &mut editor,
        &sleepy_app::render::strings::resolve_string("irregular_node_pick"),
    );
}

#[test]
fn m201_new_slot_uses_shared_shell_and_preserves_entered_times() {
    let mut editor =
        sleepy_app::screens::edit::course_editor::CourseEditor::new(None, None, None, 12);
    let candidate = editor
        .edge_candidates(Some(sleepy_core::time_table::DEFAULT_TIME_JSON))
        .into_iter()
        .find(|candidate| !candidate.exists)
        .unwrap();
    let node = candidate.node;
    editor.new_slot_target = Some((editor.blocks[0].id, candidate));
    editor.new_slot_target.as_mut().unwrap().1.start = "07:00".into();
    editor.new_slot_target.as_mut().unwrap().1.end = "07:45".into();
    let title = sleepy_app::render::strings::resolve_string("irregular_node_new_title")
        .replace("%1$d", &node.to_string());
    assert_glass_editor_panel(&context(), &mut editor, &title);
    assert_eq!(editor.new_slot_target.as_ref().unwrap().1.start, "07:00");
    assert_eq!(editor.new_slot_target.as_ref().unwrap().1.end, "07:45");
}

#[test]
fn m202_edit_slot_uses_shared_shell_and_preserves_entered_times() {
    let mut editor =
        sleepy_app::screens::edit::course_editor::CourseEditor::new(None, None, None, 12);
    editor.slot_edit_target = Some((0, "07:00".into(), "07:45".into()));
    let title = sleepy_app::render::strings::resolve_string("irregular_slot_edit_title")
        .replace("%1$d", "0");
    assert_glass_editor_panel(&context(), &mut editor, &title);
    assert_eq!(editor.slot_edit_target.as_ref().unwrap().1, "07:00");
    assert_eq!(editor.slot_edit_target.as_ref().unwrap().2, "07:45");
}

#[test]
fn g106_time_field_uses_glass_scrim_and_cancel_keeps_original_value() {
    use sleepy_app::render::dialog_shell::{with_dialog_theme, DialogTheme};
    use sleepy_app::render::time_picker_field::time_dialog_for_field;
    let ctx = context();
    let mut value = "08:30".to_string();
    let draw = |raw: RawInput, value: &mut String, open: bool| {
        run(&ctx, raw, |ui| {
            let dialog_ctx = ui.ctx().clone();
            with_dialog_theme(
                &dialog_ctx,
                DialogTheme {
                    style: UiStyle::LiquidGlass,
                    dark: true,
                    tier: None,
                },
                || {
                    time_dialog_for_field(
                        ui,
                        &light_scheme(),
                        egui::Id::unique("p09_time_field"),
                        value,
                        open,
                    );
                },
            );
        })
    };
    let _ = draw(input(0.0), &mut value, true);
    let _ = draw(input(0.1), &mut value, false);
    let out = draw(input(0.2), &mut value, false);
    assert!(out.shapes.iter().any(|shape| matches!(&shape.shape, Shape::Rect(rect) if rect.fill == egui::Color32::from_black_alpha(122))));
    let cancel = sleepy_app::render::strings::resolve_string("cancel");
    let pos = out
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Text(t) if t.galley.job.text == cancel => Some(t.pos + t.galley.size() / 2.0),
            _ => None,
        })
        .unwrap();
    for (time, pressed) in [(0.3, true), (0.5, false)] {
        let mut raw = input(time);
        raw.events = vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            },
        ];
        let _ = draw(raw, &mut value, false);
    }
    assert_eq!(value, "08:30");
    let closed = draw(input(2.0), &mut value, false);
    assert!(!closed
        .shapes
        .iter()
        .any(|shape| matches!(&shape.shape, Shape::Text(t) if t.galley.job.text == cancel)));
}
