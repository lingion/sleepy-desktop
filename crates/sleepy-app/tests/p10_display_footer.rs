#[path = "support/p10.rs"]
mod p10;

use sleepy_app::render::settings::{show_display_group, show_settings_footer};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;

struct RestoreLocale(String);

impl Drop for RestoreLocale {
    fn drop(&mut self) {
        sleepy_app::render::strings::set_ui_locale(&self.0);
    }
}

#[test]
fn display_help_is_visible_localized_text_in_all_resource_locales() {
    let _restore_locale = RestoreLocale(sleepy_app::render::strings::current_ui_locale());
    let keys = [
        "settings_visible_days_sub",
        "settings_display_shared_footer",
        "settings_appearance_advanced_experimental",
        "settings_holiday_workday_sub",
        "settings_holiday_style",
    ];
    for locale in ["zh", "zh-CN", "zh-TW", "en", "ja", "es"] {
        sleepy_app::render::strings::set_ui_locale(locale);
        let ctx = egui::Context::default();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = SettingsStyle::resolve(true, true);
        let output = p10::run_ui(&ctx, Default::default(), |ui| {
            show_settings_footer(ui, &scheme, style, keys[0]);
            show_display_group(ui, &scheme, style, |ui| {
                for key in &keys[1..] {
                    show_settings_footer(ui, &scheme, style, key);
                }
            });
        });
        for key in keys {
            let text = sleepy_app::render::strings::resolve_string_locale(key, locale);
            assert_ne!(text, key);
            assert!(
                output
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == text)),
                "footer must paint real text: {key}"
            );
        }
    }
}

#[test]
fn visible_days_help_only_appears_inside_the_expanded_card() {
    use sleepy_app::render::expandable_card::ExpandableCardState;
    use sleepy_app::render::settings::show_display_days_card;
    let scheme = sleepy_app::theme::palette::light_scheme();
    let help = sleepy_app::render::strings::resolve_string("settings_visible_days_sub");
    for glass in [false, true] {
        for expanded in [false, true] {
            let ctx = egui::Context::default();
            let mut state = ExpandableCardState::new(expanded);
            let mut days = (1..=7).collect();
            let output = p10::run_ui(&ctx, Default::default(), |ui| {
                assert!(!show_display_days_card(
                    ui,
                    &scheme,
                    SettingsStyle::resolve(glass, glass),
                    &mut state,
                    &mut days
                ));
            });
            assert_eq!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == help)), expanded);
        }
    }
}

fn display_days_frame(
    ctx: &egui::Context,
    time: f64,
    events: Vec<egui::Event>,
    glass: bool,
    state: &mut sleepy_app::render::expandable_card::ExpandableCardState,
    days: &mut std::collections::BTreeSet<i32>,
) -> (egui::FullOutput, bool) {
    use sleepy_app::render::settings::show_display_days_card;
    let scheme = sleepy_app::theme::palette::light_scheme();
    let style = SettingsStyle::resolve(glass, glass);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(600.0, 1000.0),
        )),
        time: Some(time),
        events,
        ..Default::default()
    };
    let mut changed = false;
    let output = p10::run_ui(ctx, input, |ui| {
        changed = show_display_days_card(ui, &scheme, style, state, days);
    });
    (output, changed)
}

fn pointer_events(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

fn day_row_center(output: &egui::FullOutput, text: &str) -> egui::Pos2 {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.job.text == text => {
                Some(t.pos + t.galley.size() / 2.0)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("day row text must be painted: {text}"))
}

fn tap_day_row(glass: bool, days: &mut std::collections::BTreeSet<i32>, day: i32) -> bool {
    use sleepy_app::render::expandable_card::ExpandableCardState;
    use sleepy_app::screens::today::model::current_day_name;
    let ctx = egui::Context::default();
    let mut state = ExpandableCardState::new(true);
    let label = current_day_name(day);
    display_days_frame(&ctx, 0.0, vec![], glass, &mut state, days);
    display_days_frame(&ctx, 0.016, vec![], glass, &mut state, days);
    let (output, _) = display_days_frame(&ctx, 0.032, vec![], glass, &mut state, days);
    let pos = day_row_center(&output, &label);
    display_days_frame(
        &ctx,
        0.048,
        pointer_events(pos, true),
        glass,
        &mut state,
        days,
    );
    let (_, changed) = display_days_frame(
        &ctx,
        0.098,
        pointer_events(pos, false),
        glass,
        &mut state,
        days,
    );
    changed
}

#[test]
fn display_days_are_switch_rows_and_last_day_is_kept() {
    use sleepy_app::render::expandable_card::ExpandableCardState;
    use sleepy_app::screens::today::model::current_day_name;
    use std::collections::BTreeSet;
    let all_days: BTreeSet<i32> = (1..=7).collect();
    for glass in [false, true] {
        let ctx = egui::Context::default();
        let mut state = ExpandableCardState::new(true);
        let mut days = all_days.clone();
        display_days_frame(&ctx, 0.0, vec![], glass, &mut state, &mut days);
        display_days_frame(&ctx, 0.016, vec![], glass, &mut state, &mut days);
        let (output, _) = display_days_frame(&ctx, 0.032, vec![], glass, &mut state, &mut days);
        for day in 1..=7 {
            let name = current_day_name(day);
            assert!(
                output
                    .shapes
                    .iter()
                    .any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == name)),
                "day row must paint {name} (glass: {glass})"
            );
        }
    }

    let mut days = all_days.clone();
    assert!(!tap_day_row(false, &mut days, 3));
    assert_eq!(days, all_days);

    let mut days = all_days.clone();
    assert!(tap_day_row(true, &mut days, 3));
    assert!(!days.contains(&3));
    assert_eq!(days.len(), 6);

    let mut days = BTreeSet::from([3]);
    assert!(!tap_day_row(true, &mut days, 3));
    assert_eq!(days, BTreeSet::from([3]));
}
