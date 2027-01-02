//! P05 真实帧与指针回归；执行由 CI 完成。
use egui::{Context, Event, FullOutput, Pos2, RawInput, Rect, Shape};
use sleepy_app::render::dialog_shell::DialogTheme;
use sleepy_app::render::import_confirm::{show_pure_period_dialog, ImportConfirmAction};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::shell::nav::UiStyle;
use sleepy_app::theme::palette::light_scheme;

fn context() -> Context {
    let ctx = Context::default();
    sleepy_app::theme::fonts::install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    ctx
}

fn theme(style: UiStyle) -> DialogTheme {
    DialogTheme {
        style,
        dark: false,
        tier: None,
    }
}

fn frame<T>(
    ctx: &Context,
    events: Vec<Event>,
    mut paint: impl FnMut(&mut egui::Ui) -> T,
) -> (FullOutput, T) {
    let mut value = None;
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 960.0))),
            // 按每秒 60 帧推进时间，按下到松开必须短于 egui 的 0.8 秒点击上限。
            time: Some(ctx.cumulative_frame_nr() as f64 / 60.0),
            events,
            ..Default::default()
        },
        |ui| {
            value = Some(paint(ui));
        },
    );
    output.textures_delta.clear();
    (output, value.expect("frame rendered"))
}

fn texts(output: &FullOutput) -> Vec<(String, Rect)> {
    fn walk(shape: &Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(text) => out.push((
                text.galley.job.text.clone(),
                Rect::from_min_size(text.pos, text.galley.size()),
            )),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for shape in &output.shapes {
        let mut items = Vec::new();
        walk(&shape.shape, &mut items);
        out.extend(
            items
                .into_iter()
                .filter(|(_, rect)| shape.clip_rect.contains(rect.center())),
        );
    }
    out
}

fn reveal<T>(
    ctx: &Context,
    mut output: FullOutput,
    prefix: &str,
    body_pos: Pos2,
    mut paint: impl FnMut(&mut egui::Ui) -> T,
) -> FullOutput {
    for _ in 0..12 {
        if texts(&output)
            .iter()
            .any(|(text, _)| text.starts_with(prefix))
        {
            return output;
        }
        let _ = frame(
            ctx,
            vec![
                Event::PointerMoved(body_pos),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -80.0),
                    modifiers: Default::default(),
                    source: egui::MouseWheelSource::Unknown,
                    phase: egui::TouchPhase::Move,
                },
            ],
            &mut paint,
        );
        output = warm(ctx, &mut paint);
    }
    panic!("scrolling did not reveal {prefix}");
}

fn warm<T>(ctx: &Context, mut paint: impl FnMut(&mut egui::Ui) -> T) -> FullOutput {
    let mut output = FullOutput::default();
    for _ in 0..3 {
        output = frame(ctx, vec![], &mut paint).0;
    }
    output
}

fn click<T>(
    ctx: &Context,
    output: &FullOutput,
    label: &str,
    mut paint: impl FnMut(&mut egui::Ui) -> T,
) -> (FullOutput, T) {
    let pos = texts(output)
        .into_iter()
        .find(|(text, _)| text == label)
        .unwrap_or_else(|| panic!("missing {label}"))
        .1
        .center();
    let button = |pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(
        ctx,
        vec![Event::PointerMoved(pos), button(true)],
        &mut paint,
    );
    frame(ctx, vec![button(false)], paint)
}

#[test]
fn g05_014_pure_period_validates_name_and_keeps_cancel_reachable_in_both_themes() {
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        let ctx = context();
        let scheme = light_scheme();
        let names = vec!["Existing".to_owned()];
        let mut name = " Existing ".to_owned();
        let mut paint = |ui: &mut egui::Ui| {
            show_pure_period_dialog(ui.ctx(), &scheme, theme(style), &mut name, &names, false)
        };
        let output = warm(&ctx, &mut paint);
        assert!(texts(&output)
            .iter()
            .any(|(text, _)| text == &resolve_string("period_table_name_taken")));
        let (output, action) = click(
            &ctx,
            &output,
            &resolve_string("period_table_import_confirm"),
            &mut paint,
        );
        assert_eq!(action, None, "duplicate name cannot confirm");
        let (_, action) = click(&ctx, &output, &resolve_string("cancel"), paint);
        assert_eq!(action, Some(ImportConfirmAction::Dismiss));
    }
}

#[test]
fn g05_014_pure_period_confirms_once_and_busy_blocks_actions() {
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        for busy in [false, true] {
            let ctx = context();
            let scheme = light_scheme();
            let mut name = "New period".to_owned();
            let mut paint = |ui: &mut egui::Ui| {
                show_pure_period_dialog(ui.ctx(), &scheme, theme(style), &mut name, &[], busy)
            };
            let output = warm(&ctx, &mut paint);
            let (_, action) = click(
                &ctx,
                &output,
                &resolve_string("period_table_import_confirm"),
                &mut paint,
            );
            assert_eq!(action, (!busy).then_some(ImportConfirmAction::Confirm));
        }
    }
}

fn preview_fixture() -> sleepy_jw::pipeline::preview::ImportPreview {
    let parsed = sleepy_core::format::schedule_parser::parse(
        r#"{"name":"Term","startDate":"2026-09-07","courses":[{"name":"Math","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
        1, "#FF6750A4",
    ).unwrap();
    sleepy_jw::pipeline::preview::create_import_preview(parsed, 1, "Term", &[], Vec::new(), "")
}

#[test]
fn g05_023_preview_pins_options_and_dispatches_the_selected_decision() {
    use sleepy_app::render::import::{
        show_import_preview_dialog, ImportPreviewContent, PreviewPaintAction,
    };
    use sleepy_app::screens::import::preview_ui::PreviewDialogState;
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        let ctx = context();
        let scheme = light_scheme();
        let preview = preview_fixture();
        let mut state = PreviewDialogState::new(1);
        state.set_backup_original(false);
        state.set_append_conflicts(true);
        let content = ImportPreviewContent {
            preview: &preview,
            target_table_name: "Term",
            parser_warning: Some("Parser warning"),
            has_export_hook: true,
        };
        let mut paint = |ui: &mut egui::Ui| {
            show_import_preview_dialog(ui.ctx(), &scheme, theme(style), &content, &mut state)
        };
        let output = warm(&ctx, &mut paint);
        let items = texts(&output);
        let backup = items
            .iter()
            .find(|(text, _)| text == &resolve_string("import_backup_original"))
            .unwrap()
            .1;
        let append = items
            .iter()
            .find(|(text, _)| text == &resolve_string("import_append_conflicts_option"))
            .unwrap()
            .1;
        let confirm = items
            .iter()
            .find(|(text, _)| text == &resolve_string("import_confirm"))
            .unwrap()
            .1;
        assert!(backup.top() < append.top() && append.top() < confirm.top());
        assert!(confirm.bottom() < 960.0, "actions remain visible");
        let (_, action) = click(&ctx, &output, &resolve_string("import_confirm"), paint);
        assert_eq!(
            action,
            Some(PreviewPaintAction::Apply {
                backup_original: false,
                append_conflicts: true
            })
        );
    }
}

#[test]
fn g05_028_confirmation_uses_live_editor_and_rejects_incomplete_added_row() {
    use sleepy_app::render::import_confirm::{
        show_new_table_confirm_dialog, ImportConfirmationContent, ImportConfirmationState,
    };
    use sleepy_app::screens::manage::edit_table::TimeSlotEditorMode;
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        let ctx = context();
        let scheme = light_scheme();
        let preview = preview_fixture();
        let content = ImportConfirmationContent {
            preview: &preview,
            period_tables: &[],
            parser_warning: None,
            dated_calendar: false,
        };
        let mut state = ImportConfirmationState::from_preview(&preview, false);
        let output = warm(&ctx, |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        assert_eq!(state.form.rows.len(), 1);
        let body_pos = texts(&output)
            .into_iter()
            .find(|(text, _)| text == &resolve_string("import_week_start"))
            .unwrap()
            .1
            .center();
        assert!(
            !output.shapes.iter().any(|shape| match &shape.shape {
                Shape::Mesh(mesh) => mesh
                    .vertices
                    .iter()
                    .any(|vertex| vertex.color == scheme.error),
                _ => false,
            }),
            "a single row has no delete control"
        );
        let output = reveal(&ctx, output, &resolve_string("mode_auto"), body_pos, |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        click(&ctx, &output, &resolve_string("mode_auto"), |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        assert_eq!(state.editor.mode, TimeSlotEditorMode::Auto);
        assert_eq!(
            state.form.stored_config.as_ref().unwrap().derive(),
            state.form.rows
        );
        let output = warm(&ctx, |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        click(&ctx, &output, &resolve_string("mode_manual"), |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        let output = warm(&ctx, |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        let output = reveal(
            &ctx,
            output,
            &resolve_string("add_period"),
            body_pos,
            |ui| {
                show_new_table_confirm_dialog(
                    ui.ctx(),
                    &scheme,
                    theme(style),
                    &content,
                    &mut state,
                    false,
                )
            },
        );
        click(&ctx, &output, &resolve_string("add_period"), |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        assert_eq!(state.form.rows.len(), 2);
        let output = warm(&ctx, |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        let (_, action) = click(&ctx, &output, &resolve_string("import_confirm"), |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        assert_eq!(action, None);
        assert!(state.error.is_some());
    }
}

#[test]
fn g05_051_jw_selects_synthetic_period_and_preserves_edited_config_in_request() {
    use sleepy_app::render::import_confirm::{
        show_new_table_confirm_dialog, ImportConfirmationContent, ImportConfirmationState,
    };
    use sleepy_app::screens::manage::edit_table::TimeSlotEditorMode;
    use sleepy_core::time_table::{build_time_json_from_rows, parse_time_slot_rows};
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        let ctx = context();
        let scheme = light_scheme();
        let preview = preview_fixture();
        let mut state = ImportConfirmationState::from_preview(&preview, true);
        assert_eq!(state.selected_bind, Some(-1));
        state.form.name = "Renamed".into();
        state.form.max_week_text = "20".into();
        state.form.stored_config.as_mut().unwrap().period_minutes = 50;
        state.form.rows = state.form.stored_config.as_ref().unwrap().derive();
        let mut bound_rows = state.form.rows.clone();
        bound_rows[0].start = "10:00".into();
        bound_rows[0].end = "10:45".into();
        let periods = [sleepy_core::model::PeriodTable {
            id: 7,
            name: "Bound".into(),
            nodes_per_day: 1,
            time_json: build_time_json_from_rows(&bound_rows),
            ..Default::default()
        }];
        let content = ImportConfirmationContent {
            preview: &preview,
            period_tables: &periods,
            parser_warning: None,
            dated_calendar: false,
        };
        state.editor.mode = TimeSlotEditorMode::PeriodTable;
        let output = warm(&ctx, |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        assert!(texts(&output)
            .iter()
            .any(|(text, _)| text.starts_with("Renamed")));
        let body_pos = texts(&output)
            .into_iter()
            .find(|(text, _)| text == &resolve_string("import_week_start"))
            .unwrap()
            .1
            .center();
        let (confirmed, request) = state.confirmed_import(&content).unwrap();
        assert_eq!(confirmed.parse_result.max_week, 20);
        assert_eq!(state.selected_bind, Some(-1));
        assert_eq!(request.bind_period_table_id, None);
        let period = confirmed.parse_result.period_table.as_ref().unwrap();
        assert_eq!(period.source_id, 0);
        assert_eq!(period.name, "Renamed");
        assert_eq!(period.time_json, request.confirmed_time_json);
        let config: sleepy_jw::pipeline::smart_config::SmartPeriodConfig =
            serde_json::from_str(&request.confirmed_smart_config_json).unwrap();
        assert_eq!(config.period_minutes, 50);
        assert_eq!(
            parse_time_slot_rows(&request.confirmed_time_json),
            config.derive()
        );
        let output = reveal(
            &ctx,
            output,
            &resolve_string("period_table_unbound"),
            body_pos,
            |ui| {
                show_new_table_confirm_dialog(
                    ui.ctx(),
                    &scheme,
                    theme(style),
                    &content,
                    &mut state,
                    false,
                )
            },
        );
        click(
            &ctx,
            &output,
            &resolve_string("period_table_unbound"),
            |ui| {
                show_new_table_confirm_dialog(
                    ui.ctx(),
                    &scheme,
                    theme(style),
                    &content,
                    &mut state,
                    false,
                )
            },
        );
        let (confirmed, request) = state.confirmed_import(&content).unwrap();
        assert_eq!(request.bind_period_table_id, None);
        assert!(confirmed.parse_result.period_table.is_none());
        let output = warm(&ctx, |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        let output = reveal(&ctx, output, "Bound", body_pos, |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        let bound_label = texts(&output)
            .into_iter()
            .find(|(text, _)| text.starts_with("Bound"))
            .unwrap()
            .0;
        click(&ctx, &output, &bound_label, |ui| {
            show_new_table_confirm_dialog(
                ui.ctx(),
                &scheme,
                theme(style),
                &content,
                &mut state,
                false,
            )
        });
        let (confirmed, request) = state.confirmed_import(&content).unwrap();
        assert_eq!(request.bind_period_table_id, Some(7));
        assert!(confirmed.parse_result.period_table.is_none());
        assert_eq!(
            parse_time_slot_rows(&request.confirmed_time_json),
            bound_rows
        );
        let mut file = ImportConfirmationState::from_preview(&preview, false);
        assert_eq!(file.selected_bind, None);
        assert!(!file
            .period_options(&periods)
            .iter()
            .any(|(id, _, _)| *id == -1));
        assert!(file
            .confirmed_import(&content)
            .unwrap()
            .1
            .confirmed_smart_config_json
            .is_empty());
    }
}

#[test]
fn g05_052_jw_combo_schedule_validates_before_committing_rows() {
    use sleepy_app::render::import_confirm::{ImportConfirmationContent, ImportConfirmationState};
    use sleepy_core::format::native_parser::ParsedPeriodTable;
    use sleepy_core::time_table::{build_time_json_from_rows, parse_time_slot_rows};

    let mut preview = preview_fixture();
    // 与 sleepy-core 的 effective_period_resolver_tests 使用相同的规则格式。
    preview.parse_result.combo_schedule_json = serde_json::json!({
        "publicSchedules": [{
            "name": "source rule",
            "startDate": "2026-05-01",
            "endDate": "2026-10-07",
            "timeSlots": [{
                "number": 1,
                "startTime": "08:10",
                "endTime": "08:55"
            }]
        }]
    })
    .to_string();
    preview.parse_result.period_table = Some(ParsedPeriodTable {
        source_id: 23,
        name: "Source".into(),
        nodes_per_day: 1,
        time_json: preview.parse_result.time_json.clone(),
    });
    let mut bound_rows = parse_time_slot_rows(&preview.parse_result.time_json);
    bound_rows[0].start = "10:00".into();
    bound_rows[0].end = "10:45".into();
    let periods = [sleepy_core::model::PeriodTable {
        id: 7,
        name: "Bound".into(),
        nodes_per_day: 1,
        time_json: build_time_json_from_rows(&bound_rows),
        ..Default::default()
    }];
    let content = ImportConfirmationContent {
        preview: &preview,
        period_tables: &periods,
        parser_warning: None,
        dated_calendar: false,
    };
    let mut state = ImportConfirmationState::from_preview(&preview, true);
    assert_eq!(state.selected_bind, Some(-1));
    let (confirmed, request) = state.confirmed_import(&content).unwrap();
    assert_eq!(request.bind_period_table_id, None);
    assert_eq!(
        request.confirmed_combo_schedule_json,
        preview.parse_result.combo_schedule_json
    );
    assert_eq!(
        confirmed.parse_result.period_table.unwrap().name,
        state.form.name
    );

    state.selected_bind = Some(7);
    let original_rows = state.form.rows.clone();
    assert_ne!(original_rows, bound_rows);
    assert!(state.confirmed_import(&content).is_none());
    assert_eq!(
        state.error,
        Some(resolve_string("jw_combo_schedule_bind_conflict"))
    );
    assert_eq!(state.form.rows, original_rows);

    let mut broken_preview = preview.clone();
    broken_preview.parse_result.combo_schedule_json = "{".into();
    let broken_content = ImportConfirmationContent {
        preview: &broken_preview,
        period_tables: &periods,
        parser_warning: None,
        dated_calendar: false,
    };
    assert!(state.confirmed_import(&broken_content).is_none());
    assert_eq!(
        state.error,
        Some(resolve_string("jw_combo_schedule_bind_conflict"))
    );
    assert_eq!(state.form.rows, original_rows);
    state.selected_bind = Some(-1);
    assert!(state.confirmed_import(&broken_content).is_none());
    assert!(state.error.as_ref().unwrap().starts_with("组合作息无效："));
    assert_eq!(state.form.rows, original_rows);

    for content in [&content, &broken_content] {
        let mut file = ImportConfirmationState::from_preview(content.preview, false);
        file.selected_bind = Some(7);
        let (confirmed, request) = file.confirmed_import(content).unwrap();
        assert!(file.error.is_none());
        assert_eq!(request.bind_period_table_id, Some(7));
        assert_eq!(file.form.rows, bound_rows);
        assert_eq!(
            confirmed.parse_result.period_table,
            content.preview.parse_result.period_table
        );
    }
}

#[test]
fn jw_confirm_shows_source_suggestions_only_for_jw_imports() {
    use sleepy_app::render::import_confirm::{
        show_new_table_confirm_dialog, ImportConfirmationContent, ImportConfirmationState,
    };
    let mut preview = preview_fixture();
    preview.parse_result.import_source_json = r#"{"schemaVersion":1,"config":{"defaultClassDuration":45,"defaultBreakDuration":10,"firstDayOfWeek":1},"adapter":{"name":"Portal"}}"#.into();
    let expected = [
        resolve_string("jw_source_entry").replacen("%1$s", "Portal", 1),
        resolve_string("jw_source_suggestions"),
        resolve_string("jw_source_class_minutes").replacen("%1$s", "45", 1),
        resolve_string("jw_source_break_minutes").replacen("%1$s", "10", 1),
    ];
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        for from_jw in [true, false] {
            let ctx = context();
            let scheme = light_scheme();
            let content = ImportConfirmationContent {
                preview: &preview,
                period_tables: &[],
                parser_warning: None,
                dated_calendar: false,
            };
            let mut state = ImportConfirmationState::from_preview(&preview, from_jw);
            let output = warm(&ctx, |ui| {
                show_new_table_confirm_dialog(
                    ui.ctx(),
                    &scheme,
                    theme(style),
                    &content,
                    &mut state,
                    false,
                )
            });
            let items = texts(&output);
            for line in &expected {
                assert_eq!(
                    items.iter().any(|(text, _)| text == line),
                    from_jw,
                    "{style:?} {line}"
                );
            }
        }
    }
}

#[test]
fn g05_060_error_dialog_keeps_progress_in_body_and_dispatches_both_actions() {
    use sleepy_app::render::import::{show_jw_error_dialog_themed, JwErrorDialogAction};
    use sleepy_app::screens::import::diag_progress::{DiagDumpProgress, DumpStage};
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        for tier in [
            None,
            Some(sleepy_glass::pipeline::decide::PipelineTier::TintOnly),
        ] {
            for (key, expected) in [
                ("jw_diag_export_btn", JwErrorDialogAction::ExportDiagnostics),
                ("jw_err_dismiss", JwErrorDialogAction::Dismiss),
            ] {
                let ctx = context();
                let scheme = light_scheme();
                let mut theme = theme(style);
                theme.tier = tier;
                let progress = DiagDumpProgress {
                    stage: DumpStage::ZipAssembly,
                    steps_done: 7,
                };
                let mut paint = |ui: &mut egui::Ui| {
                    show_jw_error_dialog_themed(
                        ui.ctx(),
                        &scheme,
                        theme,
                        "Parse failed",
                        Some(progress),
                        "zh-CN",
                    )
                };
                let output = warm(&ctx, &mut paint);
                let texts = texts(&output);
                let stage = texts
                    .iter()
                    .find(|(text, _)| text == &progress.stage.label("zh-CN"))
                    .unwrap()
                    .1;
                let action = texts
                    .iter()
                    .find(|(text, _)| text == &resolve_string(key))
                    .unwrap()
                    .1;
                if style == UiStyle::LiquidGlass {
                    assert!(stage.bottom() < action.top());
                } else {
                    assert!(action.bottom() < stage.top());
                }
                let (_, action) = click(&ctx, &output, &resolve_string(key), paint);
                assert_eq!(action, Some(expected));
            }
        }
    }
}

#[test]
fn g05_122_busy_frame_precedes_single_apply_and_locks_decision_until_finished() {
    use sleepy_app::render::import::{
        show_staged_import_preview_dialog, ImportPreviewContent, PreviewPaintAction,
    };
    use sleepy_app::screens::import::preview_ui::PreviewDialogState;
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        let ctx = context();
        let scheme = light_scheme();
        let preview = preview_fixture();
        let content = ImportPreviewContent {
            preview: &preview,
            target_table_name: "Term",
            parser_warning: None,
            has_export_hook: false,
        };
        let mut state = PreviewDialogState::new(1);
        let output = warm(&ctx, |ui| {
            show_staged_import_preview_dialog(ui.ctx(), &scheme, theme(style), &content, &mut state)
        });
        let (_, action) = click(&ctx, &output, &resolve_string("import_confirm"), |ui| {
            show_staged_import_preview_dialog(ui.ctx(), &scheme, theme(style), &content, &mut state)
        });
        assert_eq!(
            action, None,
            "click announces without synchronously applying"
        );
        assert!(state.is_applying());
        assert!(!state.announce_apply(ctx.cumulative_frame_nr()));
        state.set_backup_original(false);
        state.set_append_conflicts(true);
        assert!(state.backup_original());
        assert!(!state.append_conflicts());
        assert_eq!(state.dismiss(), None);
        let (_, action) = frame(&ctx, vec![], |ui| {
            show_staged_import_preview_dialog(ui.ctx(), &scheme, theme(style), &content, &mut state)
        });
        assert_eq!(action, None, "one disabled frame must be presented");
        let (_, action) = frame(&ctx, vec![], |ui| {
            show_staged_import_preview_dialog(ui.ctx(), &scheme, theme(style), &content, &mut state)
        });
        assert_eq!(
            action,
            Some(PreviewPaintAction::Apply {
                backup_original: true,
                append_conflicts: false
            })
        );
        let (_, action) = frame(&ctx, vec![], |ui| {
            show_staged_import_preview_dialog(ui.ctx(), &scheme, theme(style), &content, &mut state)
        });
        assert_eq!(action, None);
        state.set_applying(false);
        state.set_append_conflicts(true);
        assert_eq!(state.apply(), Some((true, true)));
        assert_eq!(state.dismiss(), Some(()));
    }
}

#[test]
fn p05_38_entry_page_has_one_title_twenty_side_insets_and_routes_back_and_rows() {
    use sleepy_app::render::import::{
        show_import_entry_page, EntryPaintAction, ImportEntryPageAction,
    };
    use sleepy_app::screens::import::entry::{EntryContext, EntryKind, ImportEntryState};
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        for adding in [false, true] {
            let ctx = context();
            let scheme = light_scheme();
            let mut state = ImportEntryState::new(EntryContext {
                adding_courses: adding,
                target_table_id: 1,
                has_target_table: true,
            });
            let mut input = String::new();
            let mut paint = |ui: &mut egui::Ui| {
                show_import_entry_page(
                    ui,
                    &scheme,
                    theme(style),
                    &mut state,
                    &mut input,
                    adding,
                    true,
                )
            };
            let output = warm(&ctx, &mut paint);
            let painted = texts(&output);
            let title = resolve_string(if adding {
                "add_course_title"
            } else {
                "create_table_title"
            });
            assert_eq!(painted.iter().filter(|(text, _)| text == &title).count(), 1);
            let jw = painted
                .iter()
                .find(|(text, _)| text == &resolve_string("import_jw"))
                .unwrap()
                .1;
            let expected_x = if style == UiStyle::LiquidGlass {
                20.0 + 12.0 + 4.0 + 40.0 + 14.0
            } else {
                20.0 + 4.0 + 40.0 + 14.0
            };
            assert!((jw.left() - expected_x).abs() < 0.5);
            let (_, action) = click(&ctx, &output, &resolve_string("import_jw"), &mut paint);
            assert_eq!(
                action,
                Some(ImportEntryPageAction::Entry(EntryPaintAction::Row(
                    EntryKind::JwDirect
                )))
            );
            let pos = egui::pos2(26.0, 32.0);
            frame(
                &ctx,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: Default::default(),
                    },
                ],
                &mut paint,
            );
            let (_, action) = frame(
                &ctx,
                vec![Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                }],
                paint,
            );
            assert_eq!(action, Some(ImportEntryPageAction::Back));
        }
    }
}

#[test]
fn g11_128_glass_info_uses_primary_circle_and_exact_forty_four_hit_area() {
    use sleepy_app::render::import::show_supported_formats_card;
    use sleepy_app::screens::import::format_card::ImportFormat;
    let ctx = context();
    ctx.all_styles_mut(|style| style.interaction.interact_radius = 0.0);
    let scheme = light_scheme();
    let mut paint = |ui: &mut egui::Ui| show_supported_formats_card(ui, &scheme, true);
    let output = warm(&ctx, &mut paint);
    fn info_circle(shape: &Shape, tint: egui::Color32) -> Option<Pos2> {
        match shape {
            Shape::Circle(circle)
                if (circle.radius - 10.0).abs() < 0.1 && circle.stroke.color == tint =>
            {
                Some(circle.center)
            }
            Shape::Vec(shapes) => shapes.iter().find_map(|shape| info_circle(shape, tint)),
            _ => None,
        }
    }
    let center = output
        .shapes
        .iter()
        .find_map(|shape| info_circle(&shape.shape, scheme.primary))
        .expect("22pt info.circle outline");
    for (offset, expected) in [(22.5, None), (21.5, Some(ImportFormat::ALL[0]))] {
        let pos = center + egui::vec2(offset, 0.0);
        frame(
            &ctx,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
            &mut paint,
        );
        let (_, action) = frame(
            &ctx,
            vec![Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
            &mut paint,
        );
        assert_eq!(action, expected);
    }
}

#[test]
fn p05_classic_confirm_actions_share_one_row() {
    let ctx = context();
    let scheme = light_scheme();
    let mut name = "秋季作息".to_owned();
    let mut paint = |ui: &mut egui::Ui| {
        show_pure_period_dialog(
            ui.ctx(),
            &scheme,
            theme(UiStyle::Classic),
            &mut name,
            &[],
            false,
        )
    };
    let output = warm(&ctx, &mut paint);
    let rect_of = |label: &str| {
        texts(&output)
            .into_iter()
            .find(|(text, _)| text == label)
            .map(|(_, rect)| rect)
            .unwrap_or_else(|| panic!("{label} is rendered"))
    };
    let cancel = rect_of(&resolve_string("cancel"));
    let confirm = rect_of(&resolve_string("period_table_import_confirm"));
    assert!((cancel.center().y - confirm.center().y).abs() < 0.5);
    assert!(cancel.right() < confirm.left());
}
