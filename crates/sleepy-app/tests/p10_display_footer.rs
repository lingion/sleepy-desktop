use sleepy_app::render::settings::{show_display_group, show_settings_footer};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;

#[test]
fn display_help_is_visible_localized_text_in_all_resource_locales() {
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
        let output = ctx.run_ui(Default::default(), |ui| {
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
