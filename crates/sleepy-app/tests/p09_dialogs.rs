use egui::{Context, Pos2, RawInput, Rect, Shape};
use sleepy_app::render::dialog_actions::{show_dialog_actions, DialogActionSpec};
use sleepy_app::render::dialog_shell::dialog_shell;
use sleepy_app::shell::nav::UiStyle;
use sleepy_app::theme::{fonts::install_fonts, palette::light_scheme};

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
    ctx.run_ui(raw, |ui| {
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
            ctx.run_ui(input(time), |ui| {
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
