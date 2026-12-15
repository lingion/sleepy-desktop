//! WeekGrid 竖排课名 egui 接线:CJK 直立 + Latin≥2/标点顺时针 90° 旋转 mesh。
//!
//! 纯逻辑(token 化/统一字号/截断/极矮卡/堆叠几何)在 sleepy-glass
//! `vertical/`;本文件只负责把 `NameLayout` 落到 egui Painter。
//!
//! 基线 b356e2349 WeekGridWidgetProvider.kt :745-753, :845-881。
//!
//! egui 0.38 实际 API(读 ~/.cargo/registry/src vendored 源,禁旧教程):
//! - `Painter::layout_no_wrap(text, FontId, Color32) -> Arc<Galley>`
//!   (egui-0.38.0/src/painter.rs:503),内部 `FontsView::layout`(INFINITY wrap);
//! - `Painter::text(pos, Align2, ..)` 只有 CENTER_TOP/LEFT_TOP 等 9 锚
//!   (emath align.rs:163-171,无 CENTER_BASELINE),直立基线必须手动定位;
//! - `Painter::galley(pos, galley, fallback)`(painter.rs:529),
//!   pos=galley 原点(首字符行左上角);
//! - `Painter::pixels_per_point()`(painter.rs:134)与 `Painter::fonts_mut`
//!   内 `FontsView::font_image_resolution()`(epaint fonts.rs:348)喂
//!   `Tessellator::new(ppp, options, font_tex_size, prepared_discs=[])`
//!   (epaint tessellator.rs:1446);
//! - `Tessellator::tessellate_text(&TextShape, &mut Mesh)`(:2240):逐 row
//!   取 `row.visuals.mesh`(已光栅化,texel UV),做
//!   `pos: final_row_pos + pos.to_vec2()`,`uv: uv*uv_normalizer`
//!   (:2327-2373),PLACEHOLDER 色落 fallback(:2336);
//! - `emath::Rot2::from_angle` 屏幕坐标系(y 向下)顺时针为正
//!   (rot2.rs:38-46,+90° 把 X 轴转到 Y 轴),与 Android
//!   `Canvas.rotate(90)` 同向(:860/:870);
//! - `Mesh::default().texture_id` = `TextureId::Managed(0)` = 字体图集
//!   (epaint lib.rs:117-122);`Shape::mesh`(shapes/shape.rs:391)提交;
//! - `Painter::rect_filled/rect_stroke`(painter.rs:397/406)。
//!
//! 像素级验证归 CI 金像轨;本机 GuC 固件缺陷禁 GPU 实跑,本文件只过
//! `cargo check -p sleepy-app`(几何/决策纯逻辑在 sleepy-glass 有契约锁)。

use egui::epaint::{Galley, Mesh, TessellationOptions, Tessellator, TextShape};
use egui::text::LayoutJob;
use egui::{
    pos2, Color32, FontFamily, FontId, Painter, Pos2, Shape, Stroke, StrokeKind, TextFormat,
};
use sleepy_glass::vertical::fit::Measure;
use sleepy_glass::vertical::layout::NameLayout;
use sleepy_glass::vertical::tokenize::TokenType;

/// 旋转 tessellation 选项:关像素吸附。
///
/// 基线 Canvas.rotate(90) 旋转后不做像素吸附(:859-862);egui 默认
/// `round_text_to_pixels=true` 会把 galley 原点吸附到物理像素,旋转前
/// 多一次量化会让中心偏移,与基线不符,故关闭。其余保持默认
/// (行包围盒剔除只影响不可见行,不改可见顶点)。
fn rotation_tessellation_options() -> TessellationOptions {
    TessellationOptions {
        round_text_to_pixels: false,
        ..Default::default()
    }
}

/// egui 水平 advance 度量,注入 sleepy-glass `Measure`(对位 Paint.measureText)。
///
/// 取 `layout_no_wrap` galley 的 `size().x`(全行 advance 含 kerning,
/// Galley::size,text_layout_types.rs:1096)。
///
/// 双字重注入点(基线 :688 vs :142/:782):
/// - 预算单位高: `EguiMeasure::new(painter, FontFamily::Proportional)`,
///   text_size=1(NORMAL,measurePaint 无 typeface);
/// - 绘制截断: `EguiMeasure::new(painter, bold_family())`,text_size=charSize。
///   已知偏差(报告记录):egui 字号/行宽经 GUI_ROUNDING 量化,与 Android
///   亚像素 advance 有亚像素差;契约锁走固定度量表,像素级对照归 CI 金像轨。
pub struct EguiMeasure<'a> {
    painter: &'a Painter,
    family: FontFamily,
}

impl<'a> EguiMeasure<'a> {
    pub fn new(painter: &'a Painter, family: FontFamily) -> Self {
        Self { painter, family }
    }
}

impl Measure for EguiMeasure<'_> {
    fn measure_text(&self, text: &str, text_size: f32) -> f32 {
        self.painter
            .layout_no_wrap(
                text.to_string(),
                FontId::new(text_size, self.family.clone()),
                Color32::WHITE,
            )
            .size()
            .x
    }
}

/// 行基线偏移:首行首 glyph 的 `pos.y` 即行顶到基线距离
/// (Glyph.pos 注释 "pos.y is the same for all chars of the same
/// TextFormat",text_layout_types.rs:955-957)。无像素的空 galley 返回 0。
fn first_baseline_offset(galley: &egui::Galley) -> f32 {
    galley
        .rows
        .first()
        .and_then(|r| r.row.glyphs.first())
        .map(|g| g.pos.y)
        .unwrap_or(0.0)
}

/// 直立 CJK/省略号(:851/:880):基线 cy+size×0.82,Paint.Align.CENTER。
/// galley 原点=左上角 → (center_x-行宽/2, baseline-ascent)。
/// `strike` = 灰日删除线(:762-764 STRIKE_THRU_TEXT_FLAG), None 不画线。
pub fn paint_upright(
    painter: &Painter,
    text: &str,
    center_x: f32,
    baseline_y: f32,
    font_id: FontId,
    color: Color32,
    strike: Option<Stroke>,
) {
    let galley = layout_with_strike(painter, text, font_id, color, strike);
    let ascent = first_baseline_offset(&galley);
    let origin = pos2(center_x - galley.size().x / 2.0, baseline_y - ascent);
    painter.galley(origin, galley, color);
}

/// 带可选删除线的单行 galley:对位 Paint.flags OR STRIKE_THRU_TEXT_FLAG。
/// egui 在 TextFormat.strikethrough 内画线, 宽度/位置由字体行几何决定。
fn layout_with_strike(
    painter: &Painter,
    text: &str,
    font_id: FontId,
    color: Color32,
    strike: Option<Stroke>,
) -> std::sync::Arc<Galley> {
    let Some(strike) = strike else {
        return painter.layout_no_wrap(text.to_string(), font_id, color);
    };
    let format = TextFormat {
        font_id,
        color,
        strikethrough: strike,
        ..Default::default()
    };
    let mut job = LayoutJob::single_section(text.to_string(), format);
    job.wrap.max_width = f32::INFINITY;
    painter.layout_job(job)
}

/// 旋转 token(Latin≥2 整组 / 单字标点)(:854-874)。
///
/// 基线同序:translate(nameCenterX, cy+h/2) → rotate(90) →
/// drawText(text, 0, size×0.35)。本实现:
/// 1. `tessellate_text` 以 TextShape.pos=(0, baseline-ascent) 产出局部
///    顶点(galley 原点=行左上角,drawText y 参数是基线,故原点 y=基线-ascent);
/// 2. 全部顶点绕局部原点 Rot2(+90°)(屏幕系顺时针)再平移绝对旋转中心
///    ——与 Canvas translate→rotate→drawText 复合变换逐式对位;
/// 3. UV 已由 tessellator 归一化(texel→[0,1]),纹理=字体图集
///    (Mesh::default().texture_id=Managed(0))。
fn paint_rotated(
    painter: &Painter,
    text: &str,
    center: Pos2,
    local_baseline: f32,
    font_id: FontId,
    color: Color32,
    strike: Option<Stroke>,
) {
    let galley = layout_with_strike(painter, text, font_id, color, strike);
    if galley.is_empty() {
        return;
    }
    let ascent = first_baseline_offset(&galley);
    let ppp = painter.pixels_per_point();
    let font_tex_size = painter.fonts_mut(|f| f.font_image_resolution());
    let mut tess = Tessellator::new(
        ppp,
        rotation_tessellation_options(),
        font_tex_size,
        Vec::new(),
    );
    let shape = TextShape::new(pos2(0.0, local_baseline - ascent), galley, color);
    let mut mesh = Mesh::default();
    tess.tessellate_text(&shape, &mut mesh);
    let rot = egui::emath::Rot2::from_angle(std::f32::consts::FRAC_PI_2);
    for v in &mut mesh.vertices {
        v.pos = center + rot * v.pos.to_vec2();
    }
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// 整个课名块落 Painter:直立 CJK + 旋转 Latin/PUNCT + 省略号(:845-881)。
///
/// `center_x` = cardRect.centerX()(:779);`bold=true` 用 NotoSansSC-Bold
/// 族(:782 BOLD);省略号同字重(:879 只改 textSize 不改 typeface)。
pub fn paint_vertical_name(
    painter: &Painter,
    layout: &NameLayout,
    center_x: f32,
    bold: bool,
    color: Color32,
    strikethrough: bool,
) {
    let family = if bold {
        crate::theme::fonts::bold_family()
    } else {
        FontFamily::Proportional
    };
    // Android Paint STRIKE_THRU_TEXT_FLAG 线宽 = textSize/20, 随 token 字号。
    let strike_of = |size: f32| strikethrough.then(|| Stroke::new(size / 20.0, color));
    for tok in &layout.tokens {
        let strike = strike_of(tok.size);
        let font_id = FontId::new(tok.size, family.clone());
        match tok.kind {
            TokenType::Cjk => {
                paint_upright(
                    painter,
                    &tok.text,
                    center_x,
                    tok.baseline,
                    font_id,
                    color,
                    strike,
                );
            }
            TokenType::Latin | TokenType::Punct => {
                let (cx, cy) = tok
                    .rotation_center
                    .expect("旋转 token 必有中心(layout :856/:867)");
                paint_rotated(
                    painter,
                    &tok.text,
                    pos2(cx, cy),
                    tok.baseline, // 局部基线=size×0.35(:861/:872)
                    font_id,
                    color,
                    strike,
                );
            }
        }
    }
    if let Some(e) = &layout.ellipsis {
        let font_id = FontId::new(e.size, family);
        paint_upright(
            painter,
            &e.character.to_string(),
            center_x,
            e.baseline,
            font_id,
            color,
            strike_of(e.size),
        );
    }
}

/// 色带模式(:455-483):无文字圆角色条。调用方在
/// `week_grid_color_band(slotH, density)` 为 true 时走此分支,
/// 半径 = `color_band_radius(barH, dp4)`。
pub fn paint_color_band(painter: &Painter, rect: egui::Rect, radius: f32, fill: Color32) {
    painter.rect_filled(rect, radius, fill);
}

/// 卡片底+描边(:745-753):圆角填充 + 同色描边。入参已是 px,
/// 半径/线宽/颜色/alpha 由调用方按基线常量表填好
/// (sleepy_glass::vertical::layout::CARD_* / 灰显 colorless alpha 决策)。
/// 基线 Paint.Style.STROKE 描边中心对齐路径,0.5dp 细线在 egui
/// StrokeKind::Middle 语义最接近(Outside 会整体外扩半线宽)。
pub fn paint_card(
    painter: &Painter,
    rect: egui::Rect,
    radius: f32,
    stroke_width: f32,
    fill: Color32,
    stroke: Color32,
) {
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(stroke_width, stroke),
        StrokeKind::Middle,
    );
}
