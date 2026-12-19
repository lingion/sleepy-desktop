//! 磁吸浮卡 peek 圆角取侧(float_drag.rs:132 渲染层义务)。
//! 基线 EdgePeek.kt:86-90: onLeft(dir<0) 外缘(左)直角、内缘(右)圆角 16×scale;
//! 右侧镜像。半径值消费 float_edge_peek_corner_dp 单一真源, 本层只取侧。

use crate::screens::schedule::float_drag::float_edge_peek_corner_dp;

/// 四角半径(dp), 顺序对位 egui CornerRadius{nw, ne, se, sw}。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeekCorners {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

/// dir<0 → 左 peek(内缘右侧圆角); 否则右 peek(内缘左侧圆角)。
/// dir==0 与右侧同分支, 对位 float_edge_peek_origin_x 的 else 分支。
pub fn peek_corner_radii(dir: i32, scale: f32) -> PeekCorners {
    let r = float_edge_peek_corner_dp(scale);
    if dir < 0 {
        PeekCorners {
            top_left: 0.0,
            top_right: r,
            bottom_right: r,
            bottom_left: 0.0,
        }
    } else {
        PeekCorners {
            top_left: r,
            top_right: 0.0,
            bottom_right: 0.0,
            bottom_left: r,
        }
    }
}

/// PeekCorners → egui CornerRadius(像素域, egui 角序 nw/ne/se/sw 同序)。
pub fn to_egui_corner_radius(c: &PeekCorners) -> egui::CornerRadius {
    let q = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    egui::CornerRadius {
        nw: q(c.top_left),
        ne: q(c.top_right),
        se: q(c.bottom_right),
        sw: q(c.bottom_left),
    }
}

// ==================== FloatEdgePeek 预览条绘制(host-runtime 义务 12) ====================
// 基线 EdgePeek.kt:78-135。纯装饰层无交互; alpha/shrink/宽/圆角全部消费
// float_drag.rs 已锁公式单点, 本层只落形。

use crate::screens::schedule::float_drag::{
    float_edge_peek_alpha, float_edge_peek_origin_x, float_edge_peek_shrink,
    float_edge_peek_width_dp, CourseFloatState,
};

/// 单侧预览条候选(基线 CourseTableView.kt:1469-1484 调用参数的物化)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgePeekCandidate {
    pub dir: i32,
    pub progress: f32,
    pub target_week: i32,
    pub blocked: bool,
}

/// 挂点判据(:1468): dragging && max_week>0 && current_week==state.week。
/// 左右各一候选; progress 按 edgeDir/edgeBlocked 取侧(:1471/:1479),
/// targetWeek 钳 [1, max_week], blocked = 学期边界(week<=1 / week>=max)。
pub fn edge_peek_candidates(
    state: &CourseFloatState,
    current_week: i32,
    max_week: i32,
) -> Option<(EdgePeekCandidate, EdgePeekCandidate)> {
    if !state.dragging || max_week <= 0 || current_week != state.week {
        return None;
    }
    let left_progress = if state.edge_dir < 0 || state.edge_blocked < 0 {
        state.peek_progress
    } else {
        0.0
    };
    let right_progress = if state.edge_dir > 0 || state.edge_blocked > 0 {
        state.peek_progress
    } else {
        0.0
    };
    Some((
        EdgePeekCandidate {
            dir: -1,
            progress: left_progress,
            target_week: (state.week - 1).max(1),
            blocked: state.week <= 1,
        },
        EdgePeekCandidate {
            dir: 1,
            progress: right_progress,
            target_week: (state.week + 1).min(max_week),
            blocked: state.week >= max_week,
        },
    ))
}

/// schedule_week_prefix 周文案(values-zh-rCN strings.xml:856 "第 %1$d 周")。
pub fn week_label(week: i32) -> String {
    crate::render::strings::resolve_string("schedule_week_prefix")
        .replace("%1$d", &week.to_string())
}

/// 预览条落形(EdgePeek.kt:78-135): 宽 56*scale 全高, graphicsLayer
/// alpha/shrink 锚外缘(x=origin_x, y=0.5), clip 16*scale 取侧在缩放层内
/// (落形半径 = 锁函数半径 × shrink), 底 surfaceContainerHigh@0.94×alpha;
/// 内容列距 6*scale 横 padding 8*scale 靠内缘对齐: 周文案 11*scale
/// SemiBold primary(blocked→onSurfaceVariant)×alpha + 三根课列剪影
/// 30*scale*[0.9,0.6,0.75] 高 4*scale 圆角 2*scale primary@0.25×alpha。
/// alpha=0 恒隐藏(#274)。
pub fn paint_edge_peek(
    ui: &mut egui::Ui,
    container: egui::Rect,
    c: &EdgePeekCandidate,
    scale: f32,
    scheme: &crate::theme::palette::WakeUpColorScheme,
) {
    let alpha = float_edge_peek_alpha(c.progress, c.blocked);
    if alpha <= 0.0 {
        return;
    }
    let shrink = float_edge_peek_shrink(c.progress, c.blocked);
    let on_left = c.dir < 0;
    let w = float_edge_peek_width_dp(scale) * shrink;
    let h = container.height() * shrink;
    let x = if on_left {
        container.left()
    } else {
        container.right() - w
    };
    // transformOrigin y=0.5: 垂直居中缩放; x 锚外缘由 float_edge_peek_origin_x 单点。
    debug_assert_eq!(
        float_edge_peek_origin_x(c.dir),
        if on_left { 0.0 } else { 1.0 }
    );
    let bar = egui::Rect::from_min_size(
        egui::pos2(x, container.center().y - h / 2.0),
        egui::vec2(w, h),
    );
    let radii = peek_corner_radii(c.dir, scale);
    let scaled = PeekCorners {
        top_left: radii.top_left * shrink,
        top_right: radii.top_right * shrink,
        bottom_right: radii.bottom_right * shrink,
        bottom_left: radii.bottom_left * shrink,
    };
    let painter = ui.painter();
    painter.rect_filled(
        bar,
        to_egui_corner_radius(&scaled),
        crate::render::theme::with_alpha(scheme.surface_container_high, 0.94 * alpha),
    );
    // 内容列: 文案 + 三剪影, 列距 6*scale, 整体垂直居中。
    let gap = 6.0 * scale;
    let pad = 8.0 * scale;
    let week_color = if c.blocked {
        scheme.on_surface_variant
    } else {
        scheme.primary
    };
    // EdgePeek.kt:118-121 labelMedium.copy(fontSize = 11*scale): copy 只改字号,
    // letterSpacing 0.5 与 lineHeight 16 沿用 labelMedium 且不随 scale 缩放。
    let mut week_format =
        crate::theme::type_scale::text_format(crate::theme::type_scale::TypeToken::LabelMedium);
    week_format.font_id.size = 11.0 * scale;
    week_format.color = crate::render::theme::with_alpha(week_color, alpha);
    let week_galley = painter.layout_job(egui::text::LayoutJob::single_section(
        week_label(c.target_week),
        week_format,
    ));
    let sil_h = 4.0 * scale;
    let sil_widths = [0.9_f32, 0.6, 0.75].map(|f| 30.0 * scale * f);
    let content_w = week_galley.size().x.max(sil_widths[0]);
    let total_h = week_galley.size().y + gap * 3.0 + sil_h * 3.0;
    let content_left = if on_left {
        bar.left() + pad
    } else {
        bar.right() - pad - content_w
    };
    let mut y = bar.center().y - total_h / 2.0;
    painter.galley(egui::pos2(content_left, y), week_galley.clone(), week_color);
    y += week_galley.size().y + gap;
    let sil_color = crate::render::theme::with_alpha(scheme.primary, 0.25 * alpha);
    let sil_corner = (2.0 * scale * shrink).round().clamp(0.0, 255.0) as u8;
    for sw in sil_widths {
        let sx = if on_left {
            content_left
        } else {
            bar.right() - pad - sw
        };
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(sx, y), egui::vec2(sw, sil_h)),
            sil_corner,
            sil_color,
        );
        y += sil_h + gap;
    }
}
