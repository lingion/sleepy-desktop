//! render-1 义务3: wide_layout 宿主壳(基线 b356e2349 WeekGridWideRenderer.kt
//! :139-224)。几何与文本排版全部消费 widgets/wide_layout 已锁模型;
//! 本层只做:
//! - 灰日判定(按 card.date 查 day.isGrey, :198)与配色 alpha 矩阵(:200-206);
//! - 卡片圆角 min(6d, h/4)(:203) 与删除线开关(:207);
//! - 背景/表头/分隔线/卡片文字落 Painter(:148-222)。
//!   文字度量以闭包注入(对位 TextPaint.fontMetrics)。
//!   像素级验证归 CI 金像轨; 本机只过 cargo check。

use egui::{pos2, Align2, Color32, FontFamily, FontId, Painter, Rect, Stroke, StrokeKind};

use crate::widgets::models::WeekData;
use crate::widgets::wide_layout::{FontMetrics, WideCard, WideGridLayout, WideText};

/// 卡片底色 alpha(:200-202): colorless → 灰153/正常255; 否则 grey 120/220。
pub fn wide_card_alpha(colorless: bool, is_grey: bool) -> i32 {
    if colorless {
        if is_grey {
            153
        } else {
            255
        }
    } else if is_grey {
        120
    } else {
        220
    }
}

/// 卡片文字色(:204-205): 亮度 < 145(0-255 口径) → 白, 否则 RGB(29,27,32)。
pub fn wide_ink_color(base_color: u32) -> u32 {
    let r = ((base_color >> 16) & 0xFF) as f32;
    let g = ((base_color >> 8) & 0xFF) as f32;
    let b = (base_color & 0xFF) as f32;
    if r * 0.299 + g * 0.587 + b * 0.114 < 145.0 {
        0xFFFF_FFFF
    } else {
        0xFF1D_1B20
    }
}

/// 卡片文字 alpha(:206): 灰日 153, 正常 255。
pub fn wide_ink_alpha(is_grey: bool) -> i32 {
    if is_grey {
        153
    } else {
        255
    }
}

/// 卡片圆角(:203): min(6dp, 卡高/4)。
pub fn wide_card_radius(dp6: f32, card_h: f32) -> f32 {
    dp6.min(card_h / 4.0)
}

/// 删除线(:207): isGrey 且 holidayStyle=="strikethrough"。
pub fn wide_strike_thru(is_grey: bool, holiday_style: &str) -> bool {
    is_grey && holiday_style == "strikethrough"
}

fn argb_with_alpha(color: u32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        ((color >> 16) & 0xFF) as u8,
        ((color >> 8) & 0xFF) as u8,
        (color & 0xFF) as u8,
        alpha,
    )
}

/// 单卡已决议配色(底色/文字色/删除线), 由 base_color 取色结果派生。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WideCardPaint {
    pub fill: Color32,
    pub ink: Color32,
    pub strike: bool,
}

impl WideCardPaint {
    pub fn new(base_color: u32, is_grey: bool, colorless: bool, holiday_style: &str) -> Self {
        Self {
            fill: argb_with_alpha(base_color, wide_card_alpha(colorless, is_grey) as u8),
            ink: argb_with_alpha(wide_ink_color(base_color), wide_ink_alpha(is_grey) as u8),
            strike: wide_strike_thru(is_grey, holiday_style),
        }
    }
}

/// 宿主壳绘制环境(px 已折算, 颜色由主题决议层供给)。
#[derive(Clone, Copy, Debug)]
pub struct WideShellEnv<'a> {
    pub density: f32,
    pub vertical: bool,
    pub label_left: bool,
    pub has_table: bool,
    pub bg: u32,
    pub on_surface: u32,
    pub on_surface_variant: u32,
    pub separator: u32,
    pub show_separators: bool,
    pub holiday_style: &'a str,
    pub colorless: bool,
}

/// 背景圆角容器(:148-149): 16dp。
pub fn paint_wide_background(painter: &Painter, rect: Rect, density: f32, bg: u32) {
    painter.rect_filled(
        rect,
        16.0 * density,
        crate::widgets::scheme_host::argb_to_color32(bg),
    );
}

/// 表头标签(:154-179): 竖排=左侧节次号, 横排=顶部星期/日期 + 节次号/起止时间。
/// 文案由调用方供给(星期标签消费 screens::today::model::localized_day)。
pub fn paint_wide_headers(
    painter: &Painter,
    origin: egui::Pos2,
    width_px: f32,
    geometry: &WideGridLayout,
    env: &WideShellEnv<'_>,
    day_label: impl Fn(chrono::NaiveDate) -> String,
    time_label: impl Fn(Option<i32>) -> String,
) {
    let d = env.density;
    let color = argb_with_alpha(env.on_surface_variant, 255);
    let body = shifted(geometry.body, origin);
    if !env.vertical {
        for (i, date) in geometry.dates.iter().enumerate() {
            // 修复轮 P2-7: 基线位图坐标原点 0(WeekGridWideRenderer.kt:157-160),
            // 宿主壳 body 已平移, 左标签 = origin.x + 未平移 body.left/2。
            let x = if env.label_left {
                origin.x + geometry.body.left / 2.0
            } else {
                origin.x + (geometry.body.right + width_px) / 2.0
            };
            let y = body.top() + (i as f32 + 0.5) * geometry.day_extent;
            painter.text(
                pos2(x, y - 2.0 * d),
                Align2::CENTER_CENTER,
                day_label(*date),
                FontId::new(9.0 * d, FontFamily::Proportional),
                color,
            );
            painter.text(
                pos2(x, y + 9.0 * d),
                Align2::CENTER_CENTER,
                format!("{}/{}", date.format("%-m"), date.format("%-d")),
                FontId::new(8.0 * d, FontFamily::Proportional),
                color,
            );
        }
    }
    for i in 0..geometry.window.count {
        let period = geometry.periods[geometry.window.start_index as usize + i as usize];
        if env.vertical {
            painter.text(
                // 修复轮 P2-7: 竖排节次 x 同样补 origin 折算(基线 :167)。
                pos2(
                    origin.x + geometry.body.left / 2.0,
                    body.top() + (i as f32 + 0.5) * geometry.period_extent + 3.0 * d,
                ),
                Align2::CENTER_CENTER,
                period.node.to_string(),
                FontId::new(9.0 * d, FontFamily::Proportional),
                color,
            );
        } else {
            let x = body.left() + (i as f32 + 0.5) * geometry.period_extent;
            painter.text(
                pos2(x, origin.y + 15.0 * d),
                Align2::CENTER_CENTER,
                period.node.to_string(),
                FontId::new(9.0 * d, FontFamily::Proportional),
                color,
            );
            let small = (7.0 * d).min(geometry.period_extent / 3.3);
            painter.text(
                pos2(x, origin.y + 24.0 * d),
                Align2::CENTER_CENTER,
                time_label(period.start_minute),
                FontId::new(small, FontFamily::Proportional),
                color,
            );
            painter.text(
                pos2(x, origin.y + 33.0 * d),
                Align2::CENTER_CENTER,
                time_label(period.end_minute),
                FontId::new(small, FontFamily::Proportional),
                color,
            );
        }
    }
}

/// 网格分隔线(:180-192): .5dp 发丝, 只在开关打开时。
pub fn paint_wide_separators(
    painter: &Painter,
    origin: egui::Pos2,
    geometry: &WideGridLayout,
    env: &WideShellEnv<'_>,
) {
    if !env.show_separators {
        return;
    }
    let stroke = Stroke::new(0.5 * env.density, argb_with_alpha(env.separator, 255));
    let body = shifted(geometry.body, origin);
    for i in 1..geometry.dates.len() {
        if env.vertical {
            let x = body.left() + i as f32 * geometry.day_extent;
            painter.line_segment([pos2(x, body.top()), pos2(x, body.bottom())], stroke);
        } else {
            let y = body.top() + i as f32 * geometry.day_extent;
            painter.line_segment([pos2(body.left(), y), pos2(body.right(), y)], stroke);
        }
    }
}

/// 卡片(:195-217): 圆角底 + 标题/教室双行文本(逐行 clip, 基线递增),
/// 删除线随灰日样式。metrics 由调用方注入(对位 TextPaint.fontMetrics)。
pub fn paint_wide_card(
    painter: &Painter,
    origin: egui::Pos2,
    card: &WideCard,
    paint: &WideCardPaint,
    env: &WideShellEnv<'_>,
    metrics_of: impl Fn(f32) -> FontMetrics,
) {
    let rect = shifted(card.bounds, origin);
    let radius = wide_card_radius(6.0 * env.density, rect.height());
    painter.rect_filled(rect, radius, paint.fill);
    for line in [&card.title, &card.room] {
        paint_wide_text_line(painter, origin, line, paint, metrics_of(line.size));
    }
}

fn paint_wide_text_line(
    painter: &Painter,
    origin: egui::Pos2,
    line: &WideText,
    paint: &WideCardPaint,
    metrics: FontMetrics,
) {
    let bounds = shifted(line.bounds, origin);
    let advance = metrics.descent - metrics.ascent;
    let strike = paint
        .strike
        .then(|| Stroke::new(line.size / 20.0, paint.ink));
    let clip = painter.with_clip_rect(bounds);
    for (index, text) in line.text.split('\n').enumerate() {
        let baseline = origin.y + line.baseline + index as f32 * advance;
        paint_baseline_centered(
            &clip,
            text,
            bounds.center().x,
            baseline,
            line.size,
            paint.ink,
            strike,
        );
    }
}

/// 居中基线文本(对位 Canvas.drawText(text, CenterX, baseline, p))。
fn paint_baseline_centered(
    painter: &Painter,
    text: &str,
    center_x: f32,
    baseline_y: f32,
    size: f32,
    color: Color32,
    strike: Option<Stroke>,
) {
    use egui::text::LayoutJob;
    use egui::TextFormat;
    let mut format = TextFormat {
        font_id: FontId::new(size, FontFamily::Proportional),
        color,
        ..Default::default()
    };
    if let Some(strike) = strike {
        format.strikethrough = strike;
    }
    let mut job = LayoutJob::single_section(text.to_string(), format);
    job.wrap.max_width = f32::INFINITY;
    let galley = painter.layout_job(job);
    let ascent = galley
        .rows
        .first()
        .and_then(|r| r.row.glyphs.first())
        .map(|g| g.pos.y)
        .unwrap_or(0.0);
    painter.galley(
        pos2(center_x - galley.size().x / 2.0, baseline_y - ascent),
        galley,
        color,
    );
}

/// P3-4: 字体度量真实测量(基线 WeekGridWideRenderer.kt:214-217
/// Paint.fontMetrics)。ascent = 负 galley 首字基线偏移(与
/// paint_baseline_centered 同口径); descent - ascent = Fonts::row_height
/// (ascent-descent+line_gap, 与 Android fontMetrics 行距同源)。
pub fn measured_font_metrics(
    painter: &Painter,
    size: f32,
) -> crate::widgets::wide_layout::FontMetrics {
    let galley = painter.layout_no_wrap(
        "高".to_string(),
        FontId::new(size, FontFamily::Proportional),
        Color32::WHITE,
    );
    let ascent = galley
        .rows
        .first()
        .and_then(|r| r.row.glyphs.first())
        .map(|g| g.pos.y)
        .unwrap_or(0.0);
    let row_height =
        painter.fonts_mut(|f| f.row_height(&FontId::new(size, FontFamily::Proportional)));
    crate::widgets::wide_layout::FontMetrics {
        ascent: -ascent,
        descent: row_height - ascent,
    }
}

/// 无课表占位(:219-222): 居中 12dp 点题。
pub fn paint_wide_empty_hint(
    painter: &Painter,
    origin: egui::Pos2,
    width_px: f32,
    height_px: f32,
    env: &WideShellEnv<'_>,
    hint: &str,
) {
    // P2-4: hint 可为资源键(widget_wide_grid_empty 等), 绘制前过单点;
    // 已解析中文/数据面文本原样透传。
    painter.text(
        pos2(origin.x + width_px / 2.0, origin.y + height_px / 2.0),
        Align2::CENTER_CENTER,
        crate::render::strings::resolve_string(hint),
        FontId::new(12.0 * env.density, FontFamily::Proportional),
        argb_with_alpha(env.on_surface, 255),
    );
}

/// 整壳入口: 背景 → 表头 → 分隔线 → 卡片 → 空态。
/// 取色与灰日判定由调用方按 WideCardPaint::new 逐卡决议后传入。
pub fn paint_wide_shell(
    painter: &Painter,
    origin: egui::Pos2,
    width_px: f32,
    height_px: f32,
    geometry: &WideGridLayout,
    data: &WeekData,
    env: &WideShellEnv<'_>,
    card_paints: &[WideCardPaint],
    day_label: impl Fn(chrono::NaiveDate) -> String,
    time_label: impl Fn(Option<i32>) -> String,
    metrics_of: impl Fn(f32) -> FontMetrics,
    empty_hint: &str,
) {
    let rect = Rect::from_min_size(origin, egui::vec2(width_px, height_px));
    paint_wide_background(painter, rect, env.density, env.bg);
    paint_wide_headers(
        painter,
        origin,
        width_px,
        geometry,
        env,
        &day_label,
        &time_label,
    );
    paint_wide_separators(painter, origin, geometry, env);
    for (card, paint) in geometry.cards.iter().zip(card_paints) {
        paint_wide_card(painter, origin, card, paint, env, &metrics_of);
    }
    // 修复轮 P3-5: 基线 :219 只判 !data.hasTable; 有课表空周只画网格,
    // 不叠空态点题(发明条件删除)。
    if !data.has_table {
        paint_wide_empty_hint(painter, origin, width_px, height_px, env, empty_hint);
    }
}

/// RectF → egui::Rect 平移(壳坐标系原点 = widget 位图左上)。
fn shifted(r: crate::widgets::wide_layout::RectF, origin: egui::Pos2) -> Rect {
    Rect::from_min_max(
        pos2(origin.x + r.left, origin.y + r.top),
        pos2(origin.x + r.right, origin.y + r.bottom),
    )
}

// StrokeKind 在背景/卡片填充路径不参与; 保留导入以对齐 egui 0.38 描边语义单点。
const _: StrokeKind = StrokeKind::Middle;
