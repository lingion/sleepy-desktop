#[path = "support/p10.rs"]
mod p10;

use sleepy_app::render::settings::{
    with_settings_page_insets, ABOUT_PAGE_MARGIN, SUBPAGE_BODY_GAP_DP,
};

fn check_margin(margin: egui::Margin, expected_top: f32) {
    let ctx = egui::Context::default();
    let _ = p10::run_ui(&ctx, Default::default(), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let outer = ui.available_rect_before_wrap();
        let start = ui.cursor().top();
        let mut inner = egui::Rect::NOTHING;
        let mut bottom = 0.0;
        with_settings_page_insets(ui, margin, |ui| {
            inner = ui.available_rect_before_wrap();
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::hover());
            bottom = ui.cursor().top();
        });
        assert_eq!(inner.left() - outer.left(), 16.0);
        assert_eq!(outer.right() - inner.right(), 16.0);
        assert_eq!(inner.top() - start, expected_top);
        assert_eq!(ui.cursor().top() - bottom, 16.0);
    });
}

#[test]
fn about_preserves_existing_24_plus_8_and_32_end_spacer_with_one_outer_inset() {
    check_margin(ABOUT_PAGE_MARGIN, -8.0);
    assert_eq!(
        SUBPAGE_BODY_GAP_DP as f32 + ABOUT_PAGE_MARGIN.top as f32 + 24.0 + 8.0,
        32.0
    );
    let source = include_str!("../src/render/settings.rs");
    assert!(source.contains("ABOUT_TOP_SPACER_DP: f32 = 24.0"));
    assert!(source.contains("ABOUT_PAGE_BOTTOM_SPACER_DP: f32 = 32.0"));
}

#[test]
fn appearance_page_has_16_sides_and_16_total_after_shell() {
    let margin = sleepy_app::render::settings::APPEARANCE_PAGE_MARGIN;
    check_margin(margin, 8.0);
    assert_eq!(margin.top + SUBPAGE_BODY_GAP_DP, 16);
}

#[test]
fn holiday_page_owns_outer_16_without_reusing_card_padding() {
    let margin = sleepy_app::render::settings::HOLIDAY_PAGE_MARGIN;
    check_margin(margin, 8.0);
    assert_eq!(margin.top + SUBPAGE_BODY_GAP_DP, 16);
}

#[test]
fn reminder_page_insets_wrap_the_whole_list_once() {
    let margin = sleepy_app::render::settings::REMINDER_PAGE_MARGIN;
    check_margin(margin, 8.0);
    assert_eq!(margin.top + SUBPAGE_BODY_GAP_DP, 16);
}
