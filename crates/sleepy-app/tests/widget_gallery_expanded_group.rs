//! 展开组这一步新增契约: 组头点击收起回传, 变体点击回传 receiver,
//! 奇数变体最后一行左列宽度与前一行一致。
//! 命中判断用上一帧位置, 第一次点击前先空画两帧(与
//! tests/render_pages.rs 既有 warm→press→release 三段式同口径, 本层多加
//! 一次 warm 以满足「先空画两帧」要求)。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::gallery::{build_gallery_rows, GalleryInteraction};
use sleepy_app::screens::widgets::ui::{show_gallery, show_gallery_interactive};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::widgets::gallery::build_groups;

fn style() -> SettingsStyle {
    SettingsStyle::resolve(false, false)
}

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 3000.0),
        )),
        ..Default::default()
    }
}

fn find_group(
    predicate: impl Fn(&sleepy_app::widgets::gallery::WidgetGalleryGroup) -> bool,
) -> sleepy_app::widgets::gallery::WidgetGalleryGroup {
    build_groups()
        .into_iter()
        .find(predicate)
        .expect("应能找到满足条件的组")
}

/// 点组标题能收起: 已展开时点标题行应回传该组 key(外层据此收起)。
#[test]
fn expanded_group_header_click_returns_group_key_to_collapse() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let groups = build_groups();
    let target = find_group(|g| g.is_multi_size);
    let key = target.key.clone();

    let paint = |ui: &mut egui::Ui, interaction: &GalleryInteraction| -> Option<String> {
        let rows = build_gallery_rows(&groups, Some(key.as_str()));
        show_gallery(ui, &scheme, &groups, &rows, interaction, style())
    };

    let interaction = GalleryInteraction::default();

    // 先空画两帧, 让命中判断依赖的「上一帧位置」稳定下来。
    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            paint(ui, &interaction);
        });
        warm.textures_delta.clear();
    }

    let mut probe = ctx.run_ui(base_input(), |ui| {
        paint(ui, &interaction);
    });
    probe.textures_delta.clear();

    let full_title =
        sleepy_app::render::strings::resolve_string(target.primary_variant.display_name_res);
    let header_title =
        sleepy_app::screens::widgets::gallery::expanded_display_name(&target, &full_title);
    let pos = probe
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text == header_title => {
                Some(t.pos + t.galley.size() / 2.0)
            }
            _ => None,
        })
        .expect("应能画出展开组头标题文字");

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
    let mut mid = ctx.run_ui(press, |ui| {
        paint(ui, &interaction);
    });
    mid.textures_delta.clear();

    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let mut clicked = None;
    let mut out = ctx.run_ui(release, |ui| {
        clicked = paint(ui, &interaction);
    });
    out.textures_delta.clear();

    assert_eq!(clicked, Some(key), "点展开组标题应回传该组 key, 供外层收起");
}

/// 变体卡预览图纹理矩形: Image::paint_at 最终落地为
/// RectShape::filled(rect, corner_radius, tint).with_texture(id, uv)
/// (egui-0.38.0 src/widgets/image.rs::paint_texture_at), 即带 brush 的
/// Shape::Rect; 组展开底板背景矩形没有纹理, brush 为 None, 据此过滤。
fn textured_rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Rect> {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.brush.is_some() => Some(r.rect),
            _ => None,
        })
        .collect()
}

/// 点变体卡能传回 receiver 名。
#[test]
fn expanded_group_variant_click_returns_receiver_name() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let target = find_group(|g| g.is_multi_size);
    let key = target.key.clone();
    let variant = target.all_variants[0];
    // 只用目标组一个元素的切片去建行/绘制, 避免把其他收起组的预览图也
    // 算进来(收起卡也会画真实预览图纹理, 不止展开组里的变体卡)。
    let only_target = std::slice::from_ref(&target);

    // 跨帧点击与生产路由一样写回按压态, 让松手帧保留按下卡片的归属。
    let paint = |ui: &mut egui::Ui, interaction: &mut GalleryInteraction| -> Option<String> {
        let rows = build_gallery_rows(only_target, Some(key.as_str()));
        show_gallery_interactive(ui, &scheme, only_target, &rows, interaction, style())
    };

    let mut interaction = GalleryInteraction::default();

    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            paint(ui, &mut interaction);
        });
        warm.textures_delta.clear();
    }

    let mut probe = ctx.run_ui(base_input(), |ui| {
        paint(ui, &mut interaction);
    });
    probe.textures_delta.clear();

    // widget_preview_images::preview_texture 能正常解码内置预览图, 变体卡
    // 画的是带纹理的 Image, 不再落到兜底底色块; 取第一张预览图纹理矩形的
    // 中心作为点击位置(行排布保证它就是 all_variants[0] 的卡, 且已用
    // only_target 排除了其他组的预览图纹理)。
    let rects = textured_rects(&probe.shapes);
    let rect = rects
        .first()
        .copied()
        .expect("变体卡应画出带纹理的预览图矩形");
    let pos = rect.center();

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
    let mut mid = ctx.run_ui(press, |ui| {
        paint(ui, &mut interaction);
    });
    mid.textures_delta.clear();
    assert!(
        interaction.active_pressed_card.is_some(),
        "按下变体卡应保留按压归属, 供下一帧松手判定"
    );

    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let mut clicked = None;
    let mut out = ctx.run_ui(release, |ui| {
        clicked = paint(ui, &mut interaction);
    });
    out.textures_delta.clear();
    assert!(
        interaction.active_pressed_card.is_none(),
        "松手应清除变体卡的按压归属"
    );

    assert_eq!(
        clicked,
        Some(variant.receiver_name.to_string()),
        "点变体卡应回传该变体 receiver 名"
    );
}

/// 奇数个变体时, 最后一行左列宽度应与上一行相同(维持两列表格对齐)。
#[test]
fn expanded_group_odd_variant_last_row_width_matches_previous_row() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let target = find_group(|g| g.all_variants.len() % 2 == 1 && g.all_variants.len() > 1);
    assert!(
        target.all_variants.len() >= 3,
        "需要至少 3 个变体的奇数组才能验证最后一行 vs 上一行"
    );
    let key = target.key.clone();
    // 只用目标组一个元素的切片去建行/绘制, 避免把其他收起组的预览图也
    // 算进来。
    let only_target = std::slice::from_ref(&target);

    let paint = |ui: &mut egui::Ui, interaction: &GalleryInteraction| -> Option<String> {
        let rows = build_gallery_rows(only_target, Some(key.as_str()));
        show_gallery(ui, &scheme, only_target, &rows, interaction, style())
    };
    let interaction = GalleryInteraction::default();

    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            paint(ui, &interaction);
        });
        warm.textures_delta.clear();
    }

    let mut probe = ctx.run_ui(base_input(), |ui| {
        paint(ui, &interaction);
    });
    probe.textures_delta.clear();

    // widget_preview_images::preview_texture 能正常解码内置预览图, 预览图
    // 纹理矩形按绘制顺序一一对应 all_variants 的行主序排布: 两列一行, 奇数组
    // 最后一行只画 1 张图(左列), 右列补空位不画。用 only_target 排除了其他
    // 组的预览图纹理, 剩下的带纹理矩形数就应恰等于该组变体数。
    let rects = textured_rects(&probe.shapes);
    assert_eq!(
        rects.len(),
        target.all_variants.len(),
        "预览图纹理矩形数应等于该组变体数(每个变体恰一张预览图)"
    );
    // egui 0.38 context.rs:1686-1724 返回完整帧的实际控件命中矩形。
    // 图片 Fit 后可能留白, 卡宽契约必须直接测卡片, 不能用图片中心代替。
    let mut controls = ctx.interactive_rects_last_pass();
    assert_eq!(controls.len(), target.all_variants.len() + 1);
    controls.sort_by(|a, b| {
        a.min
            .y
            .total_cmp(&b.min.y)
            .then(a.min.x.total_cmp(&b.min.x))
    });
    let first_card = controls[1]; // 第一个控件是整宽组头, 后面是逐行排布的卡片。
    let last_card = controls[controls.len() - 1];
    assert!(
        (first_card.width() - last_card.width()).abs() < 0.5,
        "奇数项最后一行的左卡必须与第一行左卡等宽"
    );
    assert!(
        (first_card.left() - last_card.left()).abs() < 0.5,
        "奇数项最后一行的左卡必须与第一行左卡左边缘一致"
    );
    let image_in_card = |card: egui::Rect| {
        let images: Vec<_> = rects
            .iter()
            .filter(|image| card.contains(image.center()))
            .collect();
        assert_eq!(images.len(), 1, "每张被测卡片必须恰有一张预览图");
        *images[0]
    };
    let first_row_left = image_in_card(first_card);
    let last_row_left = image_in_card(last_card);
    // 预览图按比例 Fit 居中在格子里, 不同变体宽高比不同, 不能再比较图的
    // 宽度/起点 x 本身; 改为比较同一列(左列)图的中心横坐标, 这仍能验证
    // 奇数组最后一行单图没有整体错位到别的列。
    assert!(
        (first_row_left.center().x - last_row_left.center().x).abs() < 0.5,
        "最后一行左列图中心横坐标应与上一行左列图中心横坐标一致: {} vs {}",
        first_row_left.center().x,
        last_row_left.center().x
    );
}
