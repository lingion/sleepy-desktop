//! 关于页卡片结构契约: 更新 banner 带前导与尾部图标, 自动检查开关与版本卡、反馈卡
//! 都画在 InfoCard 容器里(surfaceContainer + 大圆角 + padding 20), 版本卡与反馈卡
//! 带 24dp 前导图标且没有右箭头。纯 CPU 无头 egui Context, 断言输出形状的几何与颜色。
//! 依据 AboutScreen.kt 的 UpdateBanner、InfoCard 与各卡片的结构。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Color32, Context, RawInput, Rect, Shape};
use sleepy_app::render::settings::{show_about_page, AboutUpdateUi};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const PANE_W: f32 = 412.0;
const CARD_RADIUS: u8 = 16;
const CARD_PADDING: f32 = 20.0;
/// 图标网格外框上限 = 标称尺寸 + 1.0(两侧各半像素羽化) + 0.5(原有余量)。
const ICON_BBOX_MAX_20: f32 = 21.5;
const ICON_BBOX_MAX_18: f32 = 19.5;
const ICON_BBOX_MAX_24: f32 = 25.5;

fn frame_w(ctx: &Context, update: Option<&str>, pane_w: f32) -> Vec<ClippedShape> {
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(pane_w, 1400.0));
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1600.0))),
        ..Default::default()
    };
    let mut ui_state = AboutUpdateUi {
        update_version: update.map(str::to_string),
        update_check_enabled: true,
        checking: false,
    };
    let scheme = light_scheme();
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            show_about_page(
                ui,
                &scheme,
                CLASSIC,
                "版本 1.1.0（构建 10100）",
                &mut ui_state,
            );
        });
    });
    output.textures_delta.clear();
    output.shapes
}

fn frame(ctx: &Context, update: Option<&str>) -> Vec<ClippedShape> {
    frame_w(ctx, update, PANE_W)
}

fn new_ctx() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx
}

fn cards<'a>(
    shapes: &'a [ClippedShape],
    scheme: &WakeUpColorScheme,
) -> Vec<&'a egui::epaint::RectShape> {
    let mut v: Vec<_> = shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == scheme.surface_container && r.rect.width() > 200.0 => {
                Some(r)
            }
            _ => None,
        })
        .collect();
    v.sort_by(|a, b| a.rect.min.y.total_cmp(&b.rect.min.y));
    v
}

/// 图标网格: (包围盒, 着色)。
fn icons(shapes: &[ClippedShape]) -> Vec<(Rect, Color32)> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Mesh(m) if !m.vertices.is_empty() => {
                Some((m.calc_bounds(), m.vertices[0].color))
            }
            _ => None,
        })
        .collect()
}

fn text_rect(shapes: &[ClippedShape], needle: &str) -> Option<Rect> {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.text().contains(needle) => {
            Some(Rect::from_min_size(t.pos, t.galley.size()))
        }
        _ => None,
    })
}

#[test]
fn update_banner_has_leading_and_trailing_icons() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, Some("9.9.9"));
    let label = text_rect(&shapes, "v9.9.9").expect("banner label");
    let tinted: Vec<Rect> = icons(&shapes)
        .into_iter()
        .filter(|(r, c)| *c == scheme.primary && (r.center().y - label.center().y).abs() < 14.0)
        .map(|(r, _)| r)
        .collect();
    let leading = tinted
        .iter()
        .find(|r| r.max.x <= label.min.x + 0.5)
        .expect("leading NewReleases icon left of the label");
    assert!(
        leading.width() <= ICON_BBOX_MAX_20 && leading.width() >= 14.0,
        "leading icon {:?}",
        leading.size()
    );
    assert!(
        label.min.x - leading.max.x >= 8.0,
        "gap between icon and label"
    );
    let trailing = tinted
        .iter()
        .find(|r| r.min.x >= label.max.x - 0.5)
        .expect("trailing OpenInNew icon right of the label");
    assert!(
        trailing.width() <= ICON_BBOX_MAX_18 && trailing.width() >= 12.0,
        "trailing icon {:?}",
        trailing.size()
    );
}

#[test]
fn version_card_is_an_info_card_with_a_24dp_icon_and_no_chevron() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, None);
    let all = cards(&shapes, &scheme);
    let card = all.first().expect("version info card");
    assert_eq!(card.corner_radius.nw, CARD_RADIUS, "card radius");
    assert!((card.rect.width() - PANE_W).abs() < 1.0, "card width");
    let text = text_rect(&shapes, "版本 1.1.0").expect("version text");
    assert!(card.rect.contains_rect(text), "text inside card");
    assert!(
        text.min.x - card.rect.min.x >= CARD_PADDING + 24.0,
        "text starts after padding and a 24dp icon, got {}",
        text.min.x - card.rect.min.x
    );
    let inside: Vec<Rect> = icons(&shapes)
        .into_iter()
        .filter(|(r, _)| card.rect.contains_rect(*r))
        .map(|(r, c)| {
            assert_eq!(c, scheme.primary, "icon tint");
            r
        })
        .collect();
    assert_eq!(
        inside.len(),
        1,
        "exactly one icon, no trailing chevron: {inside:?}"
    );
    assert!(inside[0].width() <= ICON_BBOX_MAX_24 && inside[0].width() >= 16.0);
}

#[test]
fn auto_check_switch_sits_inside_an_info_card_with_padding_20() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, None);
    let title = text_rect(&shapes, "自动检查更新").expect("auto check title");
    let all = cards(&shapes, &scheme);
    let card = all
        .iter()
        .find(|c| c.rect.contains_rect(title))
        .expect("auto check card container");
    assert_eq!(card.corner_radius.nw, CARD_RADIUS, "card radius");
    assert!(
        (title.min.x - card.rect.min.x - CARD_PADDING).abs() < 1.0,
        "left padding {}",
        title.min.x - card.rect.min.x
    );
    let track = shapes.iter().find_map(|c| match &c.shape {
        Shape::Rect(r)
            if (r.rect.width() - 52.0).abs() < 0.6 && (r.rect.height() - 32.0).abs() < 0.6 =>
        {
            Some(r.rect)
        }
        _ => None,
    });
    let track = track.expect("switch track");
    assert!(card.rect.contains_rect(track), "switch inside card");
    assert!(
        (card.rect.max.x - track.max.x - CARD_PADDING).abs() < 1.0,
        "right padding {}",
        card.rect.max.x - track.max.x
    );
}

#[test]
fn auto_check_detail_text_does_not_overlap_switch_at_narrow_width_360() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame_w(&ctx, None, 360.0);
    let title = text_rect(&shapes, "自动检查更新").expect("auto check title");
    let detail = text_rect(&shapes, "启动时自动检查").expect("auto check detail");
    let all = cards(&shapes, &scheme);
    let card = all
        .iter()
        .find(|c| c.rect.contains_rect(title))
        .expect("auto check card container");
    let track = shapes.iter().find_map(|c| match &c.shape {
        Shape::Rect(r)
            if (r.rect.width() - 52.0).abs() < 0.6 && (r.rect.height() - 32.0).abs() < 0.6 =>
        {
            Some(r.rect)
        }
        _ => None,
    });
    let track = track.expect("switch track");
    assert!(
        detail.max.x <= track.min.x + 0.5,
        "detail text right edge {} overlaps switch left edge {}",
        detail.max.x,
        track.min.x
    );
    assert!(
        (card.rect.max.x - track.max.x - CARD_PADDING).abs() < 1.0,
        "right padding {}",
        card.rect.max.x - track.max.x
    );
}

#[test]
fn feedback_card_has_bug_icon_title_and_detail() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, None);
    let title = text_rect(&shapes, "反馈与建议").expect("feedback title");
    let detail = text_rect(&shapes, "提交 Bug 或新想法").expect("feedback detail");
    let all = cards(&shapes, &scheme);
    let card = all
        .iter()
        .find(|c| c.rect.contains_rect(title))
        .expect("feedback card container");
    assert!(card.rect.contains_rect(detail), "detail inside card");
    assert!(
        title.min.x - card.rect.min.x >= CARD_PADDING + 24.0,
        "title after padding and icon"
    );
    let leading = icons(&shapes)
        .into_iter()
        .any(|(r, c)| c == scheme.primary && card.rect.contains_rect(r) && r.max.x <= title.min.x);
    assert!(leading, "leading BugReport icon");
}
