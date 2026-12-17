//! 提醒页顶部两块的契约: 总开关画成带前导图标盒、标题加副标题的卡片(ReminderCard),
//! 权限提示画成整宽 tonal 动作按钮而不是红字。纯 CPU 无头 egui Context,
//! 断言输出形状的几何、颜色与文案, 不出图、不碰 GPU。
//! 依据 ReminderScreen.kt 总开关卡片与权限提示按钮、ReminderCard、IconBox 的结构:
//! 卡片 surfaceContainer + 大圆角 + padding 16, 图标盒 36dp primaryContainer,
//! 标题 titleSmall onSurface, 副标题 bodySmall onSurfaceVariant。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, RawInput, Rect, Shape};
use sleepy_app::render::settings::show_reminder_page;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::reminder::ReminderGatesSnapshot;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const PANE_W: f32 = 412.0;
const CARD_RADIUS: u8 = 16;
const ICON_BOX: f32 = 36.0;
const BUTTON_H: f32 = 40.0;

fn gates() -> ReminderGatesSnapshot {
    ReminderGatesSnapshot {
        master_enabled: true,
        before_class_enabled: false,
        fluid_enabled: false,
        daily_enabled: false,
        date_rules_enabled: false,
    }
}

fn frame(ctx: &Context, scheme: &WakeUpColorScheme, attention: bool) -> Vec<ClippedShape> {
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, 900.0));
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1200.0))),
        ..Default::default()
    };
    let mut master = true;
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            show_reminder_page(ui, scheme, CLASSIC, &gates(), attention, &mut master);
        });
    });
    output.textures_delta.clear();
    output.shapes
}

fn new_ctx() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx
}

fn rects_with_fill<'a>(
    shapes: &'a [ClippedShape],
    fill: egui::Color32,
) -> Vec<&'a egui::epaint::RectShape> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == fill => Some(r),
            _ => None,
        })
        .collect()
}

fn texts(shapes: &[ClippedShape]) -> Vec<(String, egui::Color32)> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Text(t) => {
                let color = t
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|s| s.format.color)
                    .unwrap_or(t.fallback_color);
                Some((t.galley.text().to_string(), color))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn master_is_a_card_with_icon_box_title_and_subtitle() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, &scheme, false);

    let cards = rects_with_fill(&shapes, scheme.surface_container);
    let card = cards
        .iter()
        .min_by(|a, b| a.rect.min.y.total_cmp(&b.rect.min.y))
        .expect("master card container");
    assert!(
        (card.rect.width() - PANE_W).abs() < 1.0,
        "card width {}",
        card.rect.width()
    );
    assert_eq!(card.corner_radius.nw, CARD_RADIUS, "card corner radius");

    let boxes = rects_with_fill(&shapes, scheme.primary_container);
    let icon_box = boxes.first().expect("leading icon box");
    assert!(
        (icon_box.rect.width() - ICON_BOX).abs() < 0.6
            && (icon_box.rect.height() - ICON_BOX).abs() < 0.6,
        "icon box {:?}",
        icon_box.rect.size()
    );
    assert!(
        card.rect.contains_rect(icon_box.rect),
        "icon box inside card"
    );

    let all = texts(&shapes);
    let title = all
        .iter()
        .find(|(t, _)| t == "开启提醒")
        .expect("master title text");
    assert_eq!(title.1, scheme.on_surface, "title colour");
    let sub = all
        .iter()
        .find(|(t, _)| t == "允许 Sleepy 发送课程通知")
        .expect("master subtitle text");
    assert_eq!(sub.1, scheme.on_surface_variant, "subtitle colour");
}

#[test]
fn attention_is_a_full_width_tonal_button_not_error_text() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, &scheme, true);

    let tonal = rects_with_fill(&shapes, scheme.secondary_container);
    assert_eq!(tonal.len(), 1, "want one tonal button background");
    let r = tonal[0];
    assert!(
        (r.rect.width() - PANE_W).abs() < 1.0,
        "button width {}",
        r.rect.width()
    );
    assert!(
        (r.rect.height() - BUTTON_H).abs() < 0.6,
        "button height {}",
        r.rect.height()
    );
    let all = texts(&shapes);
    let label = all
        .iter()
        .find(|(t, _)| t == "提醒权限需要处理")
        .expect("attention label");
    assert_eq!(label.1, scheme.on_secondary_container, "label colour");
    assert!(
        all.iter().all(|(_, c)| *c != scheme.error),
        "no error-coloured text left"
    );
}

#[test]
fn attention_button_is_absent_when_permissions_are_fine() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let shapes = frame(&ctx, &scheme, false);
    assert!(rects_with_fill(&shapes, scheme.secondary_container).is_empty());
}
