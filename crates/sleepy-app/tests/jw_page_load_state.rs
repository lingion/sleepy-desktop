use sleepy_app::jw_login::page_load::PageLoadState;
use sleepy_app::render::strings::resolve_string_locale;

#[test]
fn loading_tracks_real_events_and_ignores_previous_navigation_finish() {
    let mut state = PageLoadState::default();
    assert!(!state.is_loading());
    state.started("https://example.invalid/a");
    assert!(state.is_loading());
    state.started("https://example.invalid/b");
    state.finished("https://example.invalid/a");
    assert!(state.is_loading());
    state.navigated("https://example.invalid/redirect");
    state.finished("https://example.invalid/redirect");
    assert!(!state.is_loading());
}

#[test]
fn real_loading_indicator_uses_existing_resources_in_all_six_locales() {
    for locale in ["zh", "zh-CN", "zh-TW", "en", "es", "ja"] {
        assert_ne!(resolve_string_locale("loading", locale), "loading");
    }
    let main = include_str!("../src/main.rs");
    assert!(main.contains("host.page_loading_rect()"));
    let toolbar = include_str!("../src/render/jw_login_glass_toolbar.rs");
    let indicator = toolbar
        .split("pub fn paint_page_load_indicator")
        .nth(1)
        .unwrap()
        .split("pub fn toolbar_height")
        .next()
        .unwrap();
    assert!(!indicator.contains("glass_progress"));
    assert!(!indicator.contains("format!("));
}
