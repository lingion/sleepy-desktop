use sleepy_app::screens::mine::settings::display::{
    display_content_sliders, read_slider, slider_config, write_slider, DisplaySection,
    DisplaySliderState,
};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

#[test]
fn all_six_sliders_use_typed_prefs_ranges_and_release_quantization() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    for (key, value, start, end) in [
        ("grid_scale", 1.15, 0.7, 1.3),
        ("week_scale", 0.9, 0.7, 1.3),
        ("corner_ratio", 1.3, 0.0, 2.0),
        ("conflict_stack_inset", 14.0, 4.0, 20.0),
        ("conflict_rail_inset", 7.0, 4.0, 20.0),
        ("conflict_fold_size", 17.0, 8.0, 28.0),
    ] {
        let config = slider_config(key).unwrap();
        assert_eq!((config.range_start, config.range_end), (start, end));
        write_slider(&mut prefs, key, value);
        assert_eq!(read_slider(&mut prefs, key), Some(value));
        let mut slider = DisplaySliderState::enter(value, config);
        slider.drag(value + 0.01, true);
        assert_eq!(slider.baseline, value);
        slider.release(true);
        assert!((slider.value - value).abs() < 0.0001);
    }
    assert_eq!(
        slider_config("week_scale_slider").unwrap().key,
        "week_scale"
    );
    assert!(slider_config("unknown").is_none());
}

#[test]
fn conflict_style_switch_exposes_only_its_own_parameter_and_all_six_locales_have_labels() {
    for style in ["stack", "fold", "rail"] {
        let configs = display_content_sliders(DisplaySection::Conflict, style);
        assert_eq!(configs.len(), 1);
        assert!(configs[0].key.contains(style));
        for locale in ["zh", "zh-CN", "zh-TW", "en", "ja", "es"] {
            let label =
                sleepy_app::render::strings::resolve_string_locale(configs[0].label, locale);
            assert_ne!(label, configs[0].label, "missing {locale} resource");
        }
    }
}
