//! 小组件设置页行副标题契约: 安卓 WidgetSettingsScreen.kt:176/187/201/212 的四行各带副标题,
//! 副标题位于标题之下、用次要色; 纯 CPU 无头 egui Context 单帧。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, RawInput, Rect, Shape};
use sleepy_app::render::settings::show_widget_page;
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::widget::GlobalCardState;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);

const ROWS: [(&str, &str); 4] = [
    ("settings_widget_colorless", "settings_widget_colorless_sub"),
    ("settings_widget_separator", "settings_widget_separator_sub"),
    (
        "settings_widget_shared_display",
        "settings_widget_shared_display_sub",
    ),
    (
        "settings_widget_vert_punct_experimental",
        "settings_vert_punct_sub",
    ),
];

fn render_page() -> Vec<ClippedShape> {
    let scheme = light_scheme();
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(412.0, 1400.0));
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1600.0))),
        ..Default::default()
    };
    let (mut colorless, mut separator, mut vert) = (false, true, false);
    let mut card_state = GlobalCardState::default();
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            let _ = show_widget_page(
                ui,
                &scheme,
                CLASSIC,
                false,
                &mut card_state,
                &mut colorless,
                &mut separator,
                &mut vert,
            );
        });
    });
    output.textures_delta.clear();
    output.shapes
}

fn text_rect(shapes: &[ClippedShape], text: &str) -> Option<Rect> {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.job.text == text => {
            Some(t.galley.rect.translate(t.pos.to_vec2()))
        }
        _ => None,
    })
}

#[test]
fn every_widget_row_carries_its_subtitle_below_the_title() {
    let shapes = render_page();
    let mut misses = Vec::new();
    for (title_key, sub_key) in ROWS {
        let title = text_rect(&shapes, &resolve_string(title_key));
        let sub_text = resolve_string(sub_key);
        let sub = text_rect(&shapes, &sub_text);
        match (title, sub) {
            (Some(t), Some(s)) => {
                if s.min.y < t.max.y - 0.5 {
                    misses.push(format!(
                        "{title_key}: 副标题应在标题之下, 标题 {t:?}, 副标题 {s:?}"
                    ));
                }
            }
            (None, _) => misses.push(format!("{title_key}: 缺标题")),
            (_, None) => misses.push(format!("{title_key}: 缺副标题 {sub_text:?}")),
        }
    }
    assert!(
        misses.is_empty(),
        "小组件页行副标题:\n{}",
        misses.join("\n")
    );
}

#[test]
fn subtitle_keys_resolve_to_real_copy_not_the_raw_key() {
    for (_, sub_key) in ROWS {
        assert_ne!(resolve_string(sub_key), sub_key, "{sub_key} 未登记文案");
    }
}
