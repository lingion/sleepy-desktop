//! 设置分组标题契约: 液态玻璃无玻璃宿主时标题是不内缩、与卡零间距的 SectionHeader;
//! glasmio 标题左右各内缩 16、底部留 9。纯 CPU 无头 egui Context 单帧。
//! 依据 SettingsLayout.kt:256-283(SettingsSectionTitle)、SettingsCards.kt:65-80(SectionHeader)、
//! MineScreen.kt:364-387(MineSettingsSection)。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, RawInput, Rect, Shape};
use sleepy_app::render::settings::{show_appearance_sections, show_mine_page};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::model::{build_mine_view_model, MineInput};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const GLASS_NO_HOST: SettingsStyle = SettingsStyle::resolve(true, false);
const GLASMIO: SettingsStyle = SettingsStyle::resolve(true, true);

fn run_in_pane(mut page: impl FnMut(&mut egui::Ui)) -> Vec<ClippedShape> {
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(412.0, 1400.0));
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1600.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            page(ui);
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

/// 第一个标题之后最近的整宽 surfaceContainer 卡。
fn card_below(shapes: &[ClippedShape], scheme: &WakeUpColorScheme, y: f32) -> Rect {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r)
                if r.fill == scheme.surface_container
                    && r.rect.width() > 300.0
                    && r.rect.min.y >= y - 0.5 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .min_by(|a, b| a.min.y.total_cmp(&b.min.y))
        .expect("card below title")
}

fn mine_title_and_card(style: SettingsStyle) -> (Rect, Rect) {
    let scheme = light_scheme();
    let view = build_mine_view_model(&MineInput {
        liquid_glass: style.liquid_glass,
        ..MineInput::default()
    });
    let shapes = run_in_pane(|ui| {
        let _ = show_mine_page(ui, &scheme, style, &view);
    });
    let title = text_rect(&shapes, &resolve_string(&view.sections[0].title)).expect("title");
    let card = card_below(&shapes, &scheme, title.min.y);
    (title, card)
}

#[test]
fn classic_mine_title_is_flush_with_the_card_and_8dp_above_it() {
    let (title, card) = mine_title_and_card(CLASSIC);
    assert!(
        (title.min.x - card.min.x).abs() < 1.0,
        "inset {}",
        title.min.x - card.min.x
    );
    assert!(
        (card.min.y - title.max.y - 8.0).abs() < 1.0,
        "gap {}",
        card.min.y - title.max.y
    );
}

#[test]
fn glass_without_host_mine_title_has_no_inset_and_no_gap() {
    let (title, card) = mine_title_and_card(GLASS_NO_HOST);
    assert!(
        (title.min.x - card.min.x).abs() < 1.0,
        "inset {}",
        title.min.x - card.min.x
    );
    assert!(
        (card.min.y - title.max.y).abs() < 1.5,
        "gap {}",
        card.min.y - title.max.y
    );
}

#[test]
fn glasmio_mine_title_is_inset_16_with_9_below() {
    let (title, card) = mine_title_and_card(GLASMIO);
    assert!(
        (title.min.x - card.min.x - 16.0).abs() < 1.0,
        "inset {}",
        title.min.x - card.min.x
    );
    assert!(
        (card.min.y - title.max.y - 9.0).abs() < 1.5,
        "gap {}",
        card.min.y - title.max.y
    );
}

#[test]
fn glasmio_appearance_title_is_inset_16_with_no_extra_gap_to_the_card() {
    let scheme = light_scheme();
    let shapes = run_in_pane(|ui| {
        show_appearance_sections(ui, &scheme, GLASMIO, |ui, key| {
            ui.set_min_width(ui.available_width());
            ui.label(key);
        });
    });
    let first = sleepy_app::screens::mine::settings::appearance::appearance_sections()
        .into_iter()
        .map(|s| s.key)
        .find(|key| *key == "appearance_section_dock_theme")
        .expect("dock theme section");
    let title = text_rect(&shapes, &sleepy_app::render::strings::resolve_string(first))
        .expect("appearance title");
    let card = card_below(&shapes, &scheme, title.min.y);
    assert!(
        (title.min.x - card.min.x - 16.0).abs() < 1.0,
        "inset {}",
        title.min.x - card.min.x
    );
    assert!(
        (card.min.y - title.max.y - 9.0).abs() < 1.5,
        "gap {}",
        card.min.y - title.max.y
    );
}
