//! 批次 7 契约: 关于页更新检查开关轨道色、反馈卡两个独立图标按钮、QQ 群卡整行 + 尾部
//! 复制按钮。纯 CPU 无头 egui Context, 断言输出形状的几何、着色与点击回传。
//! 依据 AboutScreen.kt:437-442(自动检查开关 SwitchDefaults.colors)、:449-499(反馈卡
//! GitHub/邮件两个 IconButton)、:504-546(QQ 群卡整行 noRippleClickable + 尾部 ContentCopy
//! IconButton, 两者都调 joinQqGroup)。

use egui::epaint::ClippedShape;
use egui::{
    pos2, vec2, Color32, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape,
};
use sleepy_app::render::settings::{show_about_page, AboutPageAction, AboutUpdateUi};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);
const PANE_W: f32 = 412.0;
/// 图标网格外框上限 = 标称尺寸 + 1.0(两侧各半像素羽化) + 0.5(原有余量)。
const ICON_BBOX_MAX_24: f32 = 25.5;

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1600.0))),
        ..Default::default()
    }
}

fn new_ctx() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx
}

fn run(ctx: &Context, input: RawInput) -> (Vec<ClippedShape>, Option<AboutPageAction>) {
    run_with_update_check(ctx, input, true)
}

fn run_with_update_check(
    ctx: &Context,
    input: RawInput,
    update_check_enabled: bool,
) -> (Vec<ClippedShape>, Option<AboutPageAction>) {
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(PANE_W, 1400.0));
    let scheme = light_scheme();
    let mut action = None;
    let mut ui_state = AboutUpdateUi {
        update_version: None,
        update_check_enabled,
        checking: false,
    };
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            action = show_about_page(
                ui,
                &scheme,
                CLASSIC,
                "版本 1.1.0（构建 10100）",
                &mut ui_state,
            );
        });
    });
    output.textures_delta.clear();
    (output.shapes, action)
}

fn click(ctx: &Context, pos: Pos2) -> Option<AboutPageAction> {
    let press = RawInput {
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    run(ctx, press);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    run(ctx, release).1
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

fn text_rect(shapes: &[ClippedShape], needle: &str) -> Option<Rect> {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.text().contains(needle) => {
            Some(Rect::from_min_size(t.pos, t.galley.size()))
        }
        _ => None,
    })
}

/// 图标网格: (包围盒, 着色), 按包围盒左缘从左到右排序。
fn icons_sorted(shapes: &[ClippedShape], tint: Color32) -> Vec<Rect> {
    let mut v: Vec<Rect> = shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Mesh(m) if !m.vertices.is_empty() && m.vertices[0].color == tint => {
                Some(m.calc_bounds())
            }
            _ => None,
        })
        .collect();
    v.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
    v
}

// ── G10-003: 自动检查更新开关未选中轨道色 ──────────────────────────────

#[test]
fn update_check_switch_unchecked_track_is_surface_variant() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let (shapes, _) = run_with_update_check(&ctx, base_input(), false);
    let track = shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Rect(r)
                if (r.rect.width() - 52.0).abs() < 0.6 && (r.rect.height() - 32.0).abs() < 0.6 =>
            {
                Some(r)
            }
            _ => None,
        })
        .expect("switch track");
    assert_eq!(
        track.fill, scheme.surface_variant,
        "AboutScreen.kt:441 uncheckedTrackColor = surfaceVariant"
    );
    assert_eq!(
        track.stroke.color, scheme.outline,
        "unchecked outline color"
    );
}

// ── G10-005: 反馈卡两个独立图标按钮 ──────────────────────────────────

#[test]
fn feedback_card_has_two_separate_trailing_icon_buttons() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let (shapes, _) = run(&ctx, base_input());
    let title = text_rect(&shapes, "反馈与建议").expect("feedback title");
    let card = cards(&shapes, &scheme)
        .into_iter()
        .find(|c| c.rect.contains_rect(title))
        .expect("feedback card container");
    let primary_icons = icons_sorted(&shapes, scheme.primary);
    let trailing: Vec<&Rect> = primary_icons
        .iter()
        .filter(|r| card.rect.contains_rect(**r) && r.min.x >= title.max.x - 0.5)
        .collect();
    assert_eq!(
        trailing.len(),
        2,
        "want GitHub + Email trailing icons, got {trailing:?}"
    );
    // GitHub(OpenInNew) 在前(偏左), 邮件在后(偏右), 与 AboutScreen.kt:462-497 Row 序一致。
    assert!(
        trailing[0].min.x < trailing[1].min.x,
        "github left of email"
    );
}

#[test]
fn feedback_card_whole_body_is_not_clickable() {
    let ctx = new_ctx();
    let (shapes, _) = run(&ctx, base_input());
    let scheme = light_scheme();
    let title = text_rect(&shapes, "反馈与建议").expect("feedback title");
    let _card = cards(&shapes, &scheme)
        .into_iter()
        .find(|c| c.rect.contains_rect(title))
        .expect("feedback card container");
    // 点标题正上方、两个尾部按钮之前的空白: 应不触发任何动作(AboutScreen.kt:449-499 整卡无 clickable)。
    let pos = pos2(title.center().x, title.center().y);
    let action = click(&ctx, pos);
    assert_eq!(action, None, "clicking the feedback card body must no-op");
}

#[test]
fn feedback_card_github_and_email_buttons_report_distinct_keys() {
    let ctx = new_ctx();
    let (shapes, _) = run(&ctx, base_input());
    let scheme = light_scheme();
    let title = text_rect(&shapes, "反馈与建议").expect("feedback title");
    let card = cards(&shapes, &scheme)
        .into_iter()
        .find(|c| c.rect.contains_rect(title))
        .expect("feedback card container");
    let primary_icons = icons_sorted(&shapes, scheme.primary);
    let trailing: Vec<Rect> = primary_icons
        .into_iter()
        .filter(|r| card.rect.contains_rect(*r) && r.min.x >= title.max.x - 0.5)
        .collect();
    assert_eq!(trailing.len(), 2, "want two trailing icon buttons");
    let github_action = click(&ctx, trailing[0].center());
    assert_eq!(
        github_action,
        Some(AboutPageAction::Card("about_feedback_github"))
    );
    let email_action = click(&ctx, trailing[1].center());
    assert_eq!(
        email_action,
        Some(AboutPageAction::Card("about_feedback_email"))
    );
}

// ── G10-006: QQ 群卡整行点击 + 尾部复制按钮 ───────────────────────────

#[test]
fn qq_card_has_leading_icon_title_detail_and_trailing_copy_icon() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let (shapes, _) = run(&ctx, base_input());
    let title = text_rect(&shapes, "QQ 交流群").expect("qq title");
    let detail = text_rect(&shapes, "1063407652").expect("qq detail with group number");
    let card = cards(&shapes, &scheme)
        .into_iter()
        .find(|c| c.rect.contains_rect(title))
        .expect("qq card container");
    assert!(card.rect.contains_rect(detail), "detail inside card");
    let primary_icons = icons_sorted(&shapes, scheme.primary);
    let leading = primary_icons
        .iter()
        .find(|r| card.rect.contains_rect(**r) && r.max.x <= title.min.x)
        .expect("leading Groups icon");
    assert!(leading.width() <= ICON_BBOX_MAX_24 && leading.width() >= 16.0);
    let trailing: Vec<&Rect> = primary_icons
        .iter()
        .filter(|r| card.rect.contains_rect(**r) && r.min.x >= title.max.x - 0.5)
        .collect();
    assert_eq!(
        trailing.len(),
        1,
        "want exactly one trailing ContentCopy icon"
    );
}

#[test]
fn qq_card_body_and_copy_button_report_distinct_keys() {
    let scheme = light_scheme();
    let ctx = new_ctx();
    let (shapes, _) = run(&ctx, base_input());
    let title = text_rect(&shapes, "QQ 交流群").expect("qq title");
    let card = cards(&shapes, &scheme)
        .into_iter()
        .find(|c| c.rect.contains_rect(title))
        .expect("qq card container");
    let primary_icons = icons_sorted(&shapes, scheme.primary);
    let copy_icon = *primary_icons
        .iter()
        .find(|r| card.rect.contains_rect(**r) && r.min.x >= title.max.x - 0.5)
        .expect("trailing copy icon");
    let copy_action = click(&ctx, copy_icon.center());
    assert_eq!(copy_action, Some(AboutPageAction::Card("about_qq_copy")));
    // 主体空白(标题正上方)点击回传另一个 key, 两种可点区不互相吞噬。
    let body_action = click(&ctx, pos2(title.center().x, title.center().y));
    assert_eq!(body_action, Some(AboutPageAction::Card("about_qq_group")));
}
