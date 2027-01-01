use egui::{Context, Event, FullOutput, Pos2, Rect, Shape};
use sleepy_app::render::dialog_shell::DialogTheme;
use sleepy_app::render::import_selection::{show_import_selection, ImportSelectionAction};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::shell::nav::UiStyle;
use sleepy_app::theme::palette::{dark_scheme, light_scheme};
use sleepy_jw::pipeline::selection::{group_courses_for_import_selection, ImportCourseGroup};

fn groups() -> Vec<ImportCourseGroup> {
    let parsed = sleepy_core::format::schedule_parser::parse(r#"{"name":"Term","courses":[{"name":"Alpha","teacher":" \t","room":"A101","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":16,"type":0},{"name":"Alpha","teacher":" \t","room":"B202","day":2,"startNode":1,"step":1,"startWeek":1,"endWeek":16,"type":0},{"name":"Beta","teacher":"Teacher","room":"C303","day":3,"startNode":1,"step":1,"startWeek":1,"endWeek":16,"type":0}]}"#, 1, "#FF6750A4").unwrap();
    group_courses_for_import_selection(&parsed.courses)
}

fn context() -> Context {
    let ctx = Context::default();
    sleepy_app::theme::fonts::install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    ctx
}

fn frame(
    ctx: &Context,
    theme: DialogTheme,
    groups: &[ImportCourseGroup],
    selected: &mut Vec<String>,
    events: Vec<Event>,
) -> (FullOutput, Option<ImportSelectionAction>) {
    let scheme = if theme.dark {
        dark_scheme()
    } else {
        light_scheme()
    };
    let mut action = None;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 960.0))),
            // 每帧 0.05 秒: 按下与松开必须相隔短于 egui 的 max_click_duration (0.8 秒), 否则 clicked() 为假。
            time: Some(ctx.cumulative_frame_nr() as f64 * 0.05),
            predicted_dt: 0.05,
            events,
            ..Default::default()
        },
        |ui| {
            action = show_import_selection(ui.ctx(), &scheme, theme, groups, selected);
        },
    );
    output.textures_delta.clear();
    (output, action)
}

fn warm(
    ctx: &Context,
    theme: DialogTheme,
    groups: &[ImportCourseGroup],
    selected: &mut Vec<String>,
) -> FullOutput {
    let mut output = FullOutput::default();
    for _ in 0..3 {
        output = frame(ctx, theme, groups, selected, vec![]).0;
    }
    output
}

fn texts(output: &FullOutput) -> Vec<(String, Rect)> {
    fn walk(shape: &Shape, result: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(text) => result.push((
                text.galley.job.text.clone(),
                Rect::from_min_size(text.pos, text.galley.size()),
            )),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, result)),
            _ => {}
        }
    }
    let mut result = Vec::new();
    for shape in &output.shapes {
        walk(&shape.shape, &mut result);
    }
    result
}

fn text_pos(output: &FullOutput, label: &str) -> Pos2 {
    texts(output)
        .into_iter()
        .find(|(text, _)| text == label)
        .unwrap_or_else(|| panic!("missing {label}"))
        .1
        .center()
}

fn click(
    ctx: &Context,
    theme: DialogTheme,
    groups: &[ImportCourseGroup],
    selected: &mut Vec<String>,
    pos: Pos2,
) -> Option<ImportSelectionAction> {
    for pressed in [true, false] {
        let result = frame(
            ctx,
            theme,
            groups,
            selected,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        )
        .1;
        if !pressed {
            return result;
        }
    }
    unreachable!()
}

#[test]
fn g06_01b_fullscreen_toggle_confirm_and_back_work_in_four_themes() {
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        for dark in [false, true] {
            let ctx = context();
            let theme = DialogTheme {
                style,
                dark,
                tier: Some(sleepy_glass::pipeline::decide::PipelineTier::TintOnly),
            };
            let groups = groups();
            let mut selected = groups.iter().map(|group| group.id.clone()).collect();
            let output = warm(&ctx, theme, &groups, &mut selected);
            let confirm = text_pos(&output, &resolve_string("import_confirm"));
            assert!(
                confirm.x > 450.0 && confirm.y < 64.0,
                "actions use the viewport topbar"
            );
            click(
                &ctx,
                theme,
                &groups,
                &mut selected,
                text_pos(&output, &resolve_string("select_courses_none")),
            );
            assert!(selected.is_empty());
            let output = warm(&ctx, theme, &groups, &mut selected);
            assert_eq!(
                click(
                    &ctx,
                    theme,
                    &groups,
                    &mut selected,
                    text_pos(&output, &resolve_string("import_confirm"))
                ),
                None
            );
            click(
                &ctx,
                theme,
                &groups,
                &mut selected,
                text_pos(&output, &resolve_string("select_courses_all")),
            );
            assert_eq!(selected.len(), groups.len());
            let output = warm(&ctx, theme, &groups, &mut selected);
            assert_eq!(
                click(
                    &ctx,
                    theme,
                    &groups,
                    &mut selected,
                    text_pos(&output, &resolve_string("import_confirm"))
                ),
                Some(ImportSelectionAction::Confirm)
            );
            assert_eq!(
                click(&ctx, theme, &groups, &mut selected, egui::pos2(26.0, 32.0)),
                Some(ImportSelectionAction::Dismiss)
            );
        }
    }
}

#[test]
fn g06_01c_group_metadata_and_checkbox_keep_android_layout_and_hit_behavior() {
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        let ctx = context();
        let theme = DialogTheme {
            style,
            dark: false,
            tier: None,
        };
        let groups = groups();
        let mut selected: Vec<_> = groups.iter().map(|group| group.id.clone()).collect();
        let output = warm(&ctx, theme, &groups, &mut selected);
        let painted = texts(&output);
        let get = |label: &str| {
            painted
                .iter()
                .find(|(text, _)| text == label)
                .unwrap_or_else(|| panic!("missing {label}"))
                .1
        };
        let alpha = get("Alpha");
        let first_room = get("A101");
        let second_room = get("B202");
        let arrangements =
            get(&resolve_string("course_list_arrangements").replacen("%1$d", "2", 1));
        assert!(alpha.bottom() < first_room.top());
        assert!(first_room.bottom() < second_room.top());
        assert!(second_room.bottom() < arrangements.top());
        assert_eq!(first_room.left(), second_room.left());
        assert!(
            (first_room.left() - alpha.left() - 20.0).abs() < 0.5,
            "14 icon plus 6 gap"
        );
        assert!(!painted
            .iter()
            .any(|(text, _)| sleepy_core::format::kotlin_is_blank(text)));
        assert_eq!(
            painted.iter().filter(|(text, _)| text == "Teacher").count(),
            1
        );
        fn cards(shape: &Shape, fill: egui::Color32, result: &mut Vec<Rect>) {
            match shape {
                Shape::Rect(rect) if rect.fill == fill => result.push(rect.rect),
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| cards(shape, fill, result)),
                _ => {}
            }
        }
        let mut rects = Vec::new();
        for shape in &output.shapes {
            cards(&shape.shape, light_scheme().surface_container, &mut rects);
        }
        rects.sort_by(|a, b| a.top().total_cmp(&b.top()));
        assert_eq!(rects.len(), 2);
        let card = rects[0];
        assert!((card.left() - 16.0).abs() < 0.5);
        assert!((card.right() - 584.0).abs() < 0.5);
        assert!((alpha.left() - card.left() - 4.0 - 48.0).abs() < 0.5);
        assert!((alpha.top() - card.top() - 12.0).abs() < 0.5);
        assert!((rects[1].top() - card.bottom() - 12.0).abs() < 0.5);
        let before = selected.clone();
        click(&ctx, theme, &groups, &mut selected, alpha.center());
        assert_eq!(selected, before, "metadata is not a second checkbox");
        click(
            &ctx,
            theme,
            &groups,
            &mut selected,
            egui::pos2(card.left() + 4.0 + 24.0, card.center().y),
        );
        assert_eq!(selected.len(), before.len() - 1);
        assert!(!selected.contains(&groups[0].id));
    }
}
