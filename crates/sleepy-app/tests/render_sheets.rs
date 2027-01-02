//! render-1 义务4: detail/share 弹层绘制接线纯逻辑锁。
//! 真源: screens-2 detail.rs/share.rs 决策 + 基线 CourseDetailSheet.kt /
//! ShareScheduleSheet.kt / ExportScreen.kt ExportItem 视觉常量。
//! 只锁形状/底色/分隔线档位, 绘制面 cargo check 编译验证。
//! UiStyle 只有 Classic/LiquidGlass 两值(core 已锁), 基线 Glasmio 语义
//! = LiquidGlass && glass_host 在场, 由 header_background 的 host 入参表达。

use egui::Shape;
use sleepy_app::render::sheets::{
    header_background, share_divider_color, share_divider_count, sheet_bottom_corner,
    sheet_top_corner, show_course_detail_sheet, time_chip_corner,
};
use sleepy_app::screens::today::detail::{CourseDetailSheet, DefaultTopRow, DefaultTopSection};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::prefs::store::UiStyle;

#[test]
fn classic_sheet_has_28dp_top_corners_and_liquid_glass_delegates_to_glass() {
    // CourseDetailSheet.kt:102-103: LiquidGlass → shape=null(玻璃回调画,
    // sheet_shell 外壳折合上 36/下 20), 否则 topStart/topEnd 28dp。
    assert_eq!(sheet_top_corner(UiStyle::Classic), 28.0);
    assert_eq!(sheet_top_corner(UiStyle::LiquidGlass), 36.0);
}

#[test]
fn sheet_bottom_corner_classic_zero_glass_20() {
    assert_eq!(sheet_bottom_corner(UiStyle::Classic), 0.0);
    assert_eq!(sheet_bottom_corner(UiStyle::LiquidGlass), 20.0);
}

#[test]
fn header_background_transparent_only_with_native_glass() {
    // CourseDetailSheet.kt:254-259: LiquidGlass && host → 透明, 否则 surfaceContainer。
    let scheme = light_scheme();
    assert_eq!(
        header_background(&scheme, UiStyle::LiquidGlass, true),
        egui::Color32::TRANSPARENT
    );
    assert_eq!(
        header_background(&scheme, UiStyle::LiquidGlass, false),
        scheme.surface_container
    );
    assert_eq!(
        header_background(&scheme, UiStyle::Classic, true),
        scheme.surface_container
    );
}

#[test]
fn time_chip_uses_medium_shape() {
    // CourseDetailSheet.kt:283: clip(SleepyTheme.shapes.medium) = 12dp。
    assert_eq!(time_chip_corner(), 12.0);
}

#[test]
fn share_dividers_sit_between_five_entries() {
    // ShareScheduleSheet.kt:92/117/141/163: 五入口之间 4 条分隔线。
    assert_eq!(share_divider_count(), 4);
}

#[test]
fn share_divider_is_outline_variant_at_hairline_alpha() {
    // :94-95 thickness 0.5dp, outlineVariant.copy(alpha = Alpha.hairline=0.3)。
    let scheme = light_scheme();
    let color = share_divider_color(&scheme);
    // Color32 内部预乘: r()/g()/b() 返回预乘值, 与 to_srgba_unmultiplied 比较
    // 须先把 scheme 色也走同一预乘往返。
    let rgba = color.to_srgba_unmultiplied();
    let base = scheme.outline_variant.to_srgba_unmultiplied();
    // 预乘存储的整数量化: alpha=77 往返最多引入 1 单位 RGB 偏差, 属存储层
    // 量化而非取色决策偏差; RGB 锁 1 单位容差, alpha 精确锁。
    assert!((rgba[0] as i16 - base[0] as i16).abs() <= 1);
    assert!((rgba[1] as i16 - base[1] as i16).abs() <= 1);
    assert!((rgba[2] as i16 - base[2] as i16).abs() <= 1);
    assert_eq!(rgba[3], (0.3f32 * 255.0).round() as u8);
}

fn record_detail(sheet: &CourseDetailSheet) -> egui::FullOutput {
    let c = egui::Context::default();
    install_fonts(&c);
    let scheme = light_scheme();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 700.0),
        )),
        ..Default::default()
    };
    let mut out = c.run_ui(input, |ui| {
        show_course_detail_sheet(ui, &scheme, UiStyle::Classic, false, sheet);
    });
    out.textures_delta.clear();
    out
}

fn base_sheet(title: &str) -> CourseDetailSheet {
    CourseDetailSheet {
        visible: true,
        title: title.to_string(),
        time_chip: None,
        rows: vec![],
        default_top: None,
        edit_action: None,
    }
}

#[test]
fn sheet_header_title_clamps_to_three_lines_with_ellipsis() {
    // CourseDetailSheet.kt:266-269 titleLarge maxLines = 3, overflow = Ellipsis。
    let long_title = "高等数学".repeat(200);
    let out = record_detail(&base_sheet(&long_title));
    let rows = out
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text.starts_with("高等数学") => {
                Some(t.galley.rows.len())
            }
            _ => None,
        })
        .expect("头部标题应被绘制");
    assert_eq!(rows, 3, "标题最多 3 行, 实际 {rows}");
}

#[test]
fn default_top_row_radio_sits_flush_with_body_padding() {
    // CourseDetailSheet.kt:209-226 行只有 padding(vertical = 8.dp), 无水平内边距:
    // RadioButton 左缘 = Body 水平 pad 20, 20dp 方框中心 x = 30。
    let mut sheet = base_sheet("课程");
    sheet.default_top = Some(DefaultTopSection {
        cluster_key: "k".to_string(),
        rows: vec![DefaultTopRow {
            rep_id: 1,
            label: "高等数学".to_string(),
            selected: false,
        }],
    });
    let out = record_detail(&sheet);
    let center_x = out
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Circle(circle) if (circle.radius - 9.0).abs() < 0.01 => Some(circle.center.x),
            _ => None,
        })
        .expect("单选环应被绘制");
    assert!(
        (center_x - 30.0).abs() < 0.01,
        "单选环中心 x 应为 30, 实际 {center_x}"
    );
}
