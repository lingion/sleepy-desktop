#[path = "support/p10.rs"]
mod p10;

use egui::{Event, Modifiers, PointerButton, RawInput};
use sleepy_app::render::settings::show_display_mode_option;
use sleepy_app::screens::mine::settings::display::{select_week_mode, week_mode_value, week_rows};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

#[test]
fn mode_rows_select_and_write_back_with_real_pointer_events() {
    let ctx = egui::Context::default();
    let scheme = sleepy_app::theme::palette::light_scheme();
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    let row = week_rows(true)
        .into_iter()
        .find(|r| r.key == "settings_week_two_column_balance")
        .unwrap();
    let mut rect = egui::Rect::NOTHING;
    for pressed in [None, Some(true), Some(false)] {
        let events = pressed
            .map(|pressed| {
                vec![
                    Event::PointerMoved(rect.center()),
                    Event::PointerButton {
                        pos: rect.center(),
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]
            })
            .unwrap_or_default();
        let _ = p10::run_ui(
            &ctx,
            RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let selected =
                    week_mode_value(row.key) == Some(prefs.get_week_two_column_mode().as_str());
                let response = show_display_mode_option(
                    ui,
                    &scheme,
                    SettingsStyle::resolve(false, false),
                    &row,
                    selected,
                );
                rect = response.rect;
                if response.clicked() {
                    assert!(select_week_mode(&mut prefs, row.key));
                }
            },
        );
    }
    assert_eq!(prefs.get_week_two_column_mode(), "balance");
    assert!(select_week_mode(
        &mut prefs,
        "settings_week_two_column_days"
    ));
    assert_eq!(prefs.get_week_two_column_mode(), "days");
    assert!(!select_week_mode(&mut prefs, "settings_grid_sub_info"));
}
