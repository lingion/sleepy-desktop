//! 我的页纵向节奏契约: 页面各块之间是统一的 sectionGap 24dp。
//! 纯 CPU 无头 egui Context 单帧, 断言输出形状几何, 不出图、不碰 GPU。
//! 依据安卓 MineScreen: 页面是 LazyColumn(spacedBy(sectionGap)), 每个分组、统计卡、关于卡
//! 都是独立 item, 块与块之间只有这一个 24dp, 没有额外的顶部留白。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, RawInput, Rect, Shape};
use sleepy_app::render::settings::show_mine_page;
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::model::{build_mine_view_model, MineInput};
use sleepy_app::screens::mine::settings::layout::{SettingsStyle, SECTION_GAP_DP};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const GLASS_NO_HOST: SettingsStyle = SettingsStyle::resolve(true, false);
const GLASMIO: SettingsStyle = SettingsStyle::resolve(true, true);

fn run_in_pane(pane: Rect, mut page: impl FnMut(&mut egui::Ui)) -> Vec<ClippedShape> {
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1200.0))),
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

/// 整卡宽(412 - 2*16)的 surfaceContainer 填充矩形, 自上而下: 统计卡、各分组卡、关于卡。
fn card_rects(shapes: &[ClippedShape], scheme: &WakeUpColorScheme) -> Vec<Rect> {
    let mut cards: Vec<Rect> = shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == scheme.surface_container && r.rect.width() > 370.0 => {
                Some(r.rect)
            }
            _ => None,
        })
        .collect();
    cards.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
    cards.dedup_by(|a, b| (a.min.y - b.min.y).abs() < 0.01 && (a.max.y - b.max.y).abs() < 0.01);
    cards
}

fn assert_block_gaps_are_section_gap(style: SettingsStyle) {
    let scheme = light_scheme();
    let view = build_mine_view_model(&MineInput {
        liquid_glass: style.liquid_glass,
        ..MineInput::default()
    });
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(412.0, 1400.0));
    let shapes = run_in_pane(pane, |ui| {
        let _ = show_mine_page(ui, &scheme, style, &view);
    });
    let cards = card_rects(&shapes, &scheme);
    // 统计卡 + 每个分组卡 + 关于卡。
    assert_eq!(cards.len(), view.sections.len() + 2, "cards: {cards:?}");
    let stats = cards[0];
    let about = *cards.last().unwrap();

    // 统计卡到第一个分组标题: 只有一个 sectionGap。
    let first_title =
        text_rect(&shapes, &resolve_string(&view.sections[0].title)).expect("first title");
    let gap = first_title.min.y - stats.max.y;
    assert!(
        (gap - SECTION_GAP_DP).abs() < 0.6,
        "stats -> first section title gap {gap}, want {SECTION_GAP_DP}"
    );

    // 上一分组卡到下一分组标题: 只有一个 sectionGap。
    for index in 1..view.sections.len() {
        let prev_card = cards[index];
        let title = text_rect(&shapes, &resolve_string(&view.sections[index].title))
            .expect("section title");
        let gap = title.min.y - prev_card.max.y;
        assert!(
            (gap - SECTION_GAP_DP).abs() < 0.6,
            "section {} -> section {index} title gap {gap}, want {SECTION_GAP_DP}",
            index - 1
        );
    }

    // 最后一个分组卡到关于卡(无标题): 只有一个 sectionGap。
    let last_section_card = cards[cards.len() - 2];
    let gap = about.min.y - last_section_card.max.y;
    assert!(
        (gap - SECTION_GAP_DP).abs() < 0.6,
        "last section -> about card gap {gap}, want {SECTION_GAP_DP}"
    );
}

#[test]
fn classic_mine_blocks_are_one_section_gap_apart() {
    assert_block_gaps_are_section_gap(CLASSIC);
}

#[test]
fn glass_without_host_mine_blocks_are_one_section_gap_apart() {
    assert_block_gaps_are_section_gap(GLASS_NO_HOST);
}

#[test]
fn glasmio_mine_blocks_are_one_section_gap_apart() {
    assert_block_gaps_are_section_gap(GLASMIO);
}
