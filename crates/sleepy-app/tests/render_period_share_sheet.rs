//! fix(sheet): 作息表分享面板标题加粗并清零行距(PeriodTableShareSheet.kt
//! 56-104: 标题 titleMedium SemiBold, 标题/条目/分隔线/条目紧挨着, 没有
//! 额外间距)。锁两点: 标题字体族走 bold_family; 分隔线与两侧条目图标底块
//! 的几何零间距(不凭空写死行高, 用同一函数实际画出的坐标反推)。

use egui::{Context, RawInput, Shape};
use sleepy_app::render::period_edit::draw_period_share_sheet;
use sleepy_app::theme::fonts::{bold_family, install_fonts};
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::prefs::store::UiStyle;

fn frame(
    ctx: &Context,
    scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
) -> egui::FullOutput {
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(400.0, 900.0),
        )),
        ..Default::default()
    };
    let mut pending_path = String::new();
    let status: Option<String> = None;
    let pending: Option<sleepy_app::render::period_edit::PendingShareExport> = None;
    let mut out = ctx.run_ui(input, |ui| {
        ui.set_width(400.0);
        let _ = draw_period_share_sheet(
            ui,
            scheme,
            UiStyle::Classic,
            false,
            &pending,
            &mut pending_path,
            &status,
        );
    });
    out.textures_delta.clear();
    out
}

#[test]
fn title_uses_bold_family() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let out = frame(&ctx, &scheme);
    let format = out
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text == "分享作息表" => {
                t.galley.job.sections.first().map(|s| s.format.clone())
            }
            _ => None,
        })
        .expect("找不到标题文本「分享作息表」");
    assert_eq!(
        format.font_id.family,
        bold_family(),
        "标题字体族必须是 bold_family"
    );
}

#[test]
fn divider_sits_flush_between_the_two_entry_icon_boxes() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let out = frame(&ctx, &scheme);

    let mut boxes: Vec<egui::Rect> = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r)
                if r.fill == scheme.primary_container
                    && (r.rect.width() - 44.0).abs() < 0.1
                    && (r.rect.height() - 44.0).abs() < 0.1 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect();
    boxes.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
    assert_eq!(boxes.len(), 2, "两条目各一个 44x44 图标底块");
    let (card1, card2) = (boxes[0], boxes[1]);

    // 分隔线(paint_item_divider): outline_variant 乘 hairline alpha(0.3), 高 0.5,
    // 水平缩进 16(不影响纵坐标), 不凭空写死颜色, 从真源同样的算法推导。
    let hairline_rgba = scheme.outline_variant.to_srgba_unmultiplied();
    let hairline_color = egui::Color32::from_rgba_unmultiplied(
        hairline_rgba[0],
        hairline_rgba[1],
        hairline_rgba[2],
        (hairline_rgba[3] as f32 * 0.3).round() as u8,
    );
    let divider = out
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill == hairline_color && (r.rect.height() - 0.5).abs() < 0.05 => {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("找不到条目间分隔线矩形");

    assert!(
        (card1.max.y + 14.0 - divider.min.y).abs() <= 0.6,
        "第一块底边加 14 应等于分隔线上边: 第一块底边 {}, 分隔线上边 {}",
        card1.max.y,
        divider.min.y
    );
    assert!(
        (divider.max.y + 14.0 - card2.min.y).abs() <= 0.6,
        "分隔线下边加 14 应等于第二块上边: 分隔线下边 {}, 第二块上边 {}",
        divider.max.y,
        card2.min.y
    );
}
