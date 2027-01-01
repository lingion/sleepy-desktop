use egui::{Context, RawInput, Shape};
use sleepy_app::render::segmented::segment_response_id;
use sleepy_app::render::settings::header::choice_card_with_subtitle;
use sleepy_app::render::strings::{resolve_string, set_ui_locale};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const GLASMIO: SettingsStyle = SettingsStyle::resolve(true, true);
const TITLE: &str = "settings_appearance_default_view";
const SUBTITLE: &str = "settings_appearance_default_view_sub";
const OPTIONS: [(&str, &str); 3] = [
    ("full", "settings_start_view_full"),
    ("cards", "settings_start_view_cards"),
    ("today", "tab_today"),
];

fn render(style: SettingsStyle) -> (Context, egui::FullOutput) {
    set_ui_locale("zh-CN");
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 400.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        choice_card_with_subtitle(ui, &scheme, style, TITLE, Some(SUBTITLE), &OPTIONS, "cards");
    });
    output.textures_delta.clear();
    (ctx, output)
}

fn text_rect(output: &egui::FullOutput, text: &str) -> Option<egui::Rect> {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(shape) if shape.galley.text() == text => {
                Some(egui::Rect::from_min_size(shape.pos, shape.galley.size()))
            }
            _ => None,
        })
}

fn segment_zero_rect(ctx: &Context) -> egui::Rect {
    ctx.read_response(segment_response_id(TITLE, 0))
        .expect("分段第 0 段命中区")
        .rect
}

#[test]
fn classic_subtitle_sits_below_the_segments() {
    let (ctx, output) = render(CLASSIC);
    let subtitle = text_rect(&output, &resolve_string(SUBTITLE)).expect("经典副标题文字");
    let segment = segment_zero_rect(&ctx);
    assert!(
        subtitle.top() > segment.bottom(),
        "经典副标题应位于分段之下: 副标题顶 {} 分段底 {}",
        subtitle.top(),
        segment.bottom()
    );
}

#[test]
fn glasmio_subtitle_sits_between_title_and_segments() {
    let (ctx, output) = render(GLASMIO);
    let title = text_rect(&output, &resolve_string(TITLE)).expect("玻璃标题文字");
    let subtitle = text_rect(&output, &resolve_string(SUBTITLE)).expect("玻璃副标题文字");
    let segment = segment_zero_rect(&ctx);
    assert!(
        subtitle.top() >= title.bottom(),
        "玻璃副标题应位于标题之下: 标题底 {} 副标题顶 {}",
        title.bottom(),
        subtitle.top()
    );
    assert!(
        subtitle.bottom() < segment.top(),
        "玻璃副标题底应位于分段顶之上: 副标题底 {} 分段顶 {}",
        subtitle.bottom(),
        segment.top()
    );
}
