#[path = "support/p10.rs"]
mod p10;

use egui::{Event, Modifiers, PointerButton, RawInput, Rect};
use sleepy_app::render::manage::{show_period_tables, PeriodsPageAction};
use sleepy_core::{model::PeriodTable, prefs::store::UiStyle};

#[test]
fn period_glass_row_and_prominent_create_keep_separate_pointer_actions() {
    for create in [false, true] {
        let ctx = egui::Context::default();
        sleepy_app::theme::fonts::install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let periods = [PeriodTable {
            id: 9,
            name: "Period A".to_owned(),
            ..Default::default()
        }];
        let mut target = egui::Pos2::ZERO;
        let mut action = None;
        for phase in 0..4 {
            let events = match phase {
                1 | 3 => vec![
                    Event::PointerMoved(target),
                    Event::PointerButton {
                        pos: target,
                        button: PointerButton::Primary,
                        pressed: phase == 1,
                        modifiers: Modifiers::NONE,
                    },
                ],
                2 => vec![Event::PointerMoved(target + egui::vec2(1.0, 0.0))],
                _ => vec![],
            };
            let output = p10::run_ui(
                &ctx,
                RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(600.0, 900.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let result =
                        show_period_tables(ui, &scheme, UiStyle::LiquidGlass, &periods, &[]);
                    if result.is_some() {
                        action = result;
                    }
                },
            );
            if phase == 0 {
                let label = if create {
                    sleepy_app::render::strings::resolve_string("period_table_new")
                } else {
                    periods[0].name.clone()
                };
                target = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.pos + text.galley.size() / 2.0)
                        }
                        _ => None,
                    })
                    .unwrap();
            }
        }
        assert_eq!(
            action,
            Some(if create {
                PeriodsPageAction::CreateNew
            } else {
                PeriodsPageAction::Edit(9)
            })
        );
    }
}

#[test]
fn classic_period_rows_keep_surface_container_and_have_no_gpu_callbacks() {
    let ctx = egui::Context::default();
    let scheme = sleepy_app::theme::palette::light_scheme();
    let output = p10::run_ui(&ctx, Default::default(), |ui| {
        show_period_tables(
            ui,
            &scheme,
            UiStyle::Classic,
            &[PeriodTable {
                id: 9,
                name: "Period A".to_owned(),
                ..Default::default()
            }],
            &[],
        );
    });
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(rect) if rect.fill == scheme.surface_container && rect.corner_radius.nw == 16)));
    assert!(output
        .shapes
        .iter()
        .all(|shape| !matches!(shape.shape, egui::Shape::Callback(_))));
}
