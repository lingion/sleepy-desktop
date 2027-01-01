#[path = "support/p10.rs"]
mod p10;

use sleepy_app::render::settings::{option_row_inset, show_display_group};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;

#[test]
fn rich_parent_owns_padding_and_option_rows_do_not_double_inset() {
    for glass in [false, true] {
        let ctx = egui::Context::default();
        let _ = p10::run_ui(&ctx, Default::default(), |ui| {
            assert_eq!(option_row_inset(ui), 16.0);
            let outer = ui.cursor().min;
            show_display_group(
                ui,
                &sleepy_app::theme::palette::light_scheme(),
                SettingsStyle::resolve(glass, glass),
                |ui| {
                    assert_eq!(option_row_inset(ui), 0.0);
                    assert_eq!(
                        ui.cursor().left() - outer.x,
                        if glass { 20.0 } else { 16.0 }
                    );
                    assert_eq!(ui.cursor().top() - outer.y, 16.0);
                    ui.label("content");
                },
            );
            assert_eq!(
                option_row_inset(ui),
                16.0,
                "rich content state must not leak to siblings"
            );
        });
    }
}
