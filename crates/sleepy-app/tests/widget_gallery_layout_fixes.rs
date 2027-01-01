//! 修复这一步新增契约: 画廊卡片标题(含箭头时连箭头一起)的布局范围中心
//! 对齐卡片中心; 展开组标题到第一行 10dp、行与行之间 12dp, 不被外层
//! item_spacing 叠加。
//!
//! 命中/布局判断前先空画两帧, 让字体图集与几何稳定下来; 每帧用完先清
//! textures_delta; 关动画走 ctx.all_styles_mut(animation_time = 0.0)。

use egui::{Context, RawInput, Shape};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::gallery::build_gallery_rows;
use sleepy_app::screens::widgets::ui::show_gallery;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::widgets::gallery::{build_groups, WidgetGalleryGroup};

#[path = "support/widget_gallery.rs"]
mod widget_gallery_fixture;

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

fn new_context() -> Context {
    let ctx = Context::default();
    install_fonts(&ctx);
    // 关动画: chevron/展开态等若带 animate_bool 插值, 几何测量要用稳定终值。
    ctx.all_styles_mut(|s| s.animation_time = 0.0);
    ctx
}

fn find_group(predicate: impl Fn(&WidgetGalleryGroup) -> bool) -> WidgetGalleryGroup {
    build_groups()
        .into_iter()
        .find(predicate)
        .expect("应能找到满足条件的组")
}

/// 单色块组(折叠行只渲染一个 group, 第二槽留空), 避免同一行两张卡的形状
/// 互相干扰, 便于从画出来的形状里精确定位这一张卡。
fn paint_single_collapsed_group(ctx: &Context, group: &WidgetGalleryGroup) -> egui::FullOutput {
    let scheme = light_scheme();
    let groups = vec![group.clone()];
    let rows = build_gallery_rows(&groups, None);
    let interaction = sleepy_app::screens::widgets::gallery::GalleryInteraction::default();
    // 先空画两帧, 让字体布局与图集稳定。
    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), |ui| {
            show_gallery(ui, &scheme, &groups, &rows, &interaction, style());
        });
        warm.textures_delta.clear();
    }
    let mut out = ctx.run_ui(base_input(), |ui| {
        show_gallery(ui, &scheme, &groups, &rows, &interaction, style());
    });
    out.textures_delta.clear();
    out
}

/// 按 y 轴是否重叠把控件矩形聚成行, 同行两列取并集。
fn y_bands(rects: &[egui::Rect]) -> Vec<egui::Rect> {
    let mut sorted = rects.to_vec();
    sorted.sort_by(|a, b| a.min.y.partial_cmp(&b.min.y).unwrap());
    let mut bands: Vec<egui::Rect> = Vec::new();
    for r in sorted {
        if let Some(last) = bands.last_mut() {
            if r.min.y <= last.max.y {
                *last = last.union(r);
                continue;
            }
        }
        bands.push(r);
    }
    bands
}

fn y_overlaps(a: &egui::Rect, b: &egui::Rect) -> bool {
    a.min.y < b.max.y && b.min.y < a.max.y
}

fn single_card_rect(ctx: &Context) -> egui::Rect {
    let cards = ctx.interactive_rects_last_pass();
    assert_eq!(cards.len(), 1, "夹具应恰好画出一张可点击卡片");
    cards[0]
}

fn title_layout_rect(out: &egui::FullOutput) -> egui::Rect {
    let titles: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Text(text) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(titles.len(), 1, "夹具应恰好画出一个卡片标题");
    let title = titles[0];
    assert!(title.galley.mesh_bounds.is_positive(), "标题必须画出字形");
    // Android WidgetGalleryScreen.kt:392-413 居中的是 Text 布局盒, 不是墨迹。
    // epaint 0.38 TextShape::visual_bounding_rect 用 mesh_bounds, 全角右括号
    // 等字形的左右留白并不对称; 排版边界应使用 galley.rect 再平移到绘制位置。
    title.galley.rect.translate(title.pos.to_vec2())
}

/// 不带箭头的单尺寸组折叠卡: 标题文字的布局范围中心应与卡片中心对齐,
/// 相差不超过 1 像素(job.halign=Center 的绘制锚点是行中心, 不是行左)。
#[test]
fn gallery_card_title_without_chevron_centers_on_card() {
    let ctx = new_context();
    let group = widget_gallery_fixture::single_size_group(find_group(|g| g.is_multi_size));
    let out = paint_single_collapsed_group(&ctx, &group);

    let text_rect = title_layout_rect(&out);
    let card_rect = single_card_rect(&ctx);

    // 卡片图区: 本组无箭头, 标题行只有文字, 文字之外的其余形状(图纹理网格
    // 或兜底矩形)都属于图区。Fit 图片可能小于卡片, 仍须与实际卡片中心对齐。
    let image_rect = out
        .shapes
        .iter()
        .filter(|c| !matches!(c.shape, Shape::Text(_)))
        .map(|c| c.shape.visual_bounding_rect())
        .reduce(|a, b| a.union(b))
        .expect("应能画出预览图区域");

    assert!(
        (image_rect.center().x - card_rect.center().x).abs() <= 1.0,
        "预览图中心应与卡片中心对齐: {} vs {}",
        image_rect.center().x,
        card_rect.center().x
    );
    assert!(
        (text_rect.center().x - card_rect.center().x).abs() <= 1.0,
        "标题中心应与卡片中心对齐: {} vs {}",
        text_rect.center().x,
        card_rect.center().x
    );
}

/// 带箭头的多尺寸组折叠卡: 「文字+箭头」整块的布局范围中心应与卡片中心
/// 对齐, 相差不超过 1 像素。
#[test]
fn gallery_card_title_with_chevron_centers_whole_block_on_card() {
    let ctx = new_context();
    let group = find_group(|g| g.is_multi_size);
    let out = paint_single_collapsed_group(&ctx, &group);

    let text_rect = title_layout_rect(&out);
    let card_rect = single_card_rect(&ctx);

    let non_text: Vec<egui::Rect> = out
        .shapes
        .iter()
        .filter(|c| !matches!(c.shape, Shape::Text(_)))
        .map(|c| c.shape.visual_bounding_rect())
        .collect();
    assert!(
        non_text.len() >= 2,
        "多尺寸组折叠卡应同时画出图区与箭头, 实得 {} 个非文字形状",
        non_text.len()
    );

    // 箭头与标题文字同属标题行, y 范围与文字重叠; 图区在标题行上方, y 范围
    // 不与文字重叠。按此区分, 不依赖箭头是 Mesh 还是别的形状类型。
    let chevron_rect = non_text
        .iter()
        .filter(|r| y_overlaps(r, &text_rect))
        .copied()
        .reduce(|a, b| a.union(b))
        .expect("应能画出箭头(与标题文字同一标题行)");
    let image_rect = non_text
        .iter()
        .filter(|r| !y_overlaps(r, &text_rect))
        .copied()
        .reduce(|a, b| a.union(b))
        .expect("应能画出预览图区域");

    // Android AccordionControls.kt:88 的箭头占 24dp 图标盒, 路径不铺满盒子。
    // 用原点处的同尺寸图标网格反推实际图标盒的位置, 保留路径留白和抗锯齿羽化。
    // 同时检查网格尺寸, 防止把缩小的图标也当成完整的 24dp 图标。
    let icon_box = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(24.0, 24.0));
    let icon_bounds = sleepy_app::render::icons::icon_mesh_scaled(
        &sleepy_app::render::icons::EXPAND_MORE_OUTLINED,
        icon_box,
        egui::Color32::WHITE,
        ctx.pixels_per_point(),
    )
    .calc_bounds();
    assert!((chevron_rect.width() - icon_bounds.width()).abs() <= 1.0);
    assert!((chevron_rect.height() - icon_bounds.height()).abs() <= 1.0);
    let chevron_layout = icon_box.translate(chevron_rect.min - icon_bounds.min);
    assert!(
        (chevron_layout.min.x - text_rect.max.x - 8.0).abs() <= 1.0,
        "标题与箭头图标盒之间应为 8dp"
    );
    assert!(
        (image_rect.center().x - card_rect.center().x).abs() <= 1.0,
        "预览图中心应与卡片中心对齐: {} vs {}",
        image_rect.center().x,
        card_rect.center().x
    );
    let block = text_rect.union(chevron_layout);
    assert!(
        (block.center().x - card_rect.center().x).abs() <= 1.0,
        "文字+箭头整块中心应与卡片中心对齐: {} vs {}",
        block.center().x,
        card_rect.center().x
    );
}

/// 展开组标题到第一行 10dp、行与行之间 12dp, 不受外层 item_spacing(12) 叠加。
#[test]
fn expanded_group_header_and_row_gaps_match_android_baseline() {
    let ctx = new_context();
    let scheme = light_scheme();
    let target = find_group(|g| g.all_variants.len() >= 3);
    // 只画一个展开组, 避免把其他组的折叠卡聚入本组的行。
    let groups = std::slice::from_ref(&target);
    let key = target.key.clone();
    let interaction = sleepy_app::screens::widgets::gallery::GalleryInteraction::default();

    let paint = |ui: &mut egui::Ui| {
        let rows = build_gallery_rows(groups, Some(key.as_str()));
        show_gallery(ui, &scheme, groups, &rows, &interaction, style());
    };

    for _ in 0..2 {
        let mut warm = ctx.run_ui(base_input(), paint);
        warm.textures_delta.clear();
    }
    let mut out = ctx.run_ui(base_input(), paint);
    out.textures_delta.clear();

    // egui 0.38 context.rs:1686-1724: 取最后完整帧实际参与命中的控件矩形。
    // 字形/箭头的 ink 小于组头的 48dp 高度, Fit 图像也可能在卡片内留白;
    // 它们的可见边界不是布局间距的起止点。
    let rects = ctx.interactive_rects_last_pass();
    assert_eq!(
        rects.len(),
        target.all_variants.len() + 1,
        "应恰有一个组头和每个变体各一个完整点击区"
    );
    let bands = y_bands(&rects);
    assert_eq!(
        bands.len(),
        1 + target.all_variants.len().div_ceil(2),
        "必须精确分离标题头与每行变体的完整布局边界: {bands:?}"
    );
    let header = bands[0];
    let row1 = bands[1];
    let row2 = bands[2];

    // 安卓 AccordionControls.kt:190 组头最小高 48dp;
    // WidgetGalleryScreen.kt:459/:465 的 Spacer 分别是 10dp/12dp。
    assert!((header.height() - 48.0).abs() <= 0.5);
    let header_to_row1 = row1.min.y - header.max.y;
    let row1_to_row2 = row2.min.y - row1.max.y;
    assert!(
        (header_to_row1 - 10.0).abs() <= 0.5,
        "标题到第一行应为 10dp, 实得 {header_to_row1}"
    );
    assert!(
        (row1_to_row2 - 12.0).abs() <= 0.5,
        "行与行之间应为 12dp, 实得 {row1_to_row2}"
    );
}

/// 展开组头箭头按钮框 48dp 见方、右边贴组头右边缘: 不论经典(EXPAND_MORE_OUTLINED
/// 24dp 旋转 180°)还是玻璃(KEYBOARD_ARROW_UP_ROUNDED 20dp 不旋转), 箭头网格的
/// 包围盒中心到组头右边缘都应是 GALLERY_HEADER_BUTTON_DP/2=24dp(按钮框居中);
/// 两种主题画出来的网格顶点应不同(不同图标/不同尺寸)。
#[test]
fn expanded_group_header_chevron_button_is_centered_24dp_from_right_edge() {
    fn probe(style: SettingsStyle) -> (f32, Vec<egui::Pos2>) {
        let ctx = new_context();
        let scheme = light_scheme();
        let groups = build_groups();
        let target = groups
            .iter()
            .find(|g| g.is_multi_size)
            .expect("需要至少一个多尺寸组")
            .clone();
        let key = target.key.clone();
        let interaction = sleepy_app::screens::widgets::gallery::GalleryInteraction::default();

        let paint = |ui: &mut egui::Ui| {
            let rows = build_gallery_rows(&groups, Some(key.as_str()));
            show_gallery(ui, &scheme, &groups, &rows, &interaction, style);
        };
        for _ in 0..2 {
            let mut warm = ctx.run_ui(base_input(), paint);
            warm.textures_delta.clear();
        }
        let mut out = ctx.run_ui(base_input(), paint);
        out.textures_delta.clear();

        let full_title =
            sleepy_app::render::strings::resolve_string(target.primary_variant.display_name_res);
        let header_title =
            sleepy_app::screens::widgets::gallery::expanded_display_name(&target, &full_title);
        let text_rect = out
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == header_title => {
                    Some(c.shape.visual_bounding_rect())
                }
                _ => None,
            })
            .expect("应能画出展开组头标题文字");

        // 组底板背景矩形(fill = surface_container, 无纹理), 右边缘减去
        // GALLERY_GROUP_CARD_INSET_DP(16) 就是组头内容区的右边缘。
        let group_rect = out
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Rect(r) if r.fill == scheme.surface_container && r.brush.is_none() => {
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("应能画出组底板背景");
        let row_right_edge = group_rect.max.x - 16.0;

        let meshes: Vec<Vec<egui::Pos2>> = out
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Mesh(mesh) if !mesh.vertices.is_empty() => {
                    let bounds = mesh.calc_bounds();
                    if y_overlaps(&bounds, &text_rect) {
                        Some(mesh.vertices.iter().map(|v| v.pos).collect())
                    } else {
                        None
                    }
                }
                _ => None,
            })
            .collect();
        assert_eq!(meshes.len(), 1, "组头标题行应只画出一枚箭头网格");
        let positions = meshes.into_iter().next().unwrap();
        let bounds = egui::Rect::from_points(&positions);
        (row_right_edge - bounds.center().x, positions)
    }

    let classic = SettingsStyle::resolve(false, false);
    let glass = SettingsStyle::resolve(true, true);
    let (classic_dist, classic_positions) = probe(classic);
    let (glass_dist, glass_positions) = probe(glass);
    assert!(
        (classic_dist - 24.0).abs() <= 1.0,
        "经典主题箭头网格中心到组头右边缘应为 24dp, 实得 {classic_dist}"
    );
    assert!(
        (glass_dist - 24.0).abs() <= 1.0,
        "玻璃主题箭头网格中心到组头右边缘应为 24dp, 实得 {glass_dist}"
    );
    assert_ne!(
        classic_positions, glass_positions,
        "经典/玻璃两种主题应画出不同的箭头网格(不同图标/不同尺寸)"
    );
}
