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
