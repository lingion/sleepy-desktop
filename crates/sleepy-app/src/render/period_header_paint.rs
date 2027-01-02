//! Shared live timetable and settings-preview header painter.
//! The column geometry is extracted from pages.rs and consumes the existing header model.
use crate::render::pages::SchedulePageEnv;
use crate::screens::schedule::grid::min_time_width_dp;
use crate::theme::palette::WakeUpColorScheme;
use egui::{Align2, FontId, Rect};

pub struct HeaderCard<'a> {
    pub slot: &'a sleepy_core::time_table::TimeSlot,
    pub rect: Rect,
}

/// 时间列宽(基线 CourseTableView.kt:343-374 timeW): three_line 走 threeLineWidthDp(全部行,
/// 悬挂量), 其余走 legacyTimeWidthDp(不传 centerTime, 对齐方式不改列宽; 隐藏时间时取全部行的
/// 最长标签, 否则取非占位行的 dash 轴列宽), 都不小于 46 x scale。行取网格实际画出的行(安卓
/// renderSlots)。墨迹宽按基准字号实测(PeriodHeaderCellContent.kt:31-40: 时间 11 x scale, 标签
/// 12 x scale SemiBold, 桌面对应 medium_family); 安卓 measure().size 是整数 px, 这里同样换成
/// 设备像素后向上取整。字号与课程块文字一样按点取, 不另乘 font_scale。
pub fn column_width_dp(
    painter: &egui::Painter,
    slots: &[sleepy_core::time_table::TimeSlot],
    env: &SchedulePageEnv,
    center_time: bool,
) -> f32 {
    use crate::render::measure::{PainterMeasurer, TextMeasurer};
    use crate::screens::schedule::header::{
        header_label_text, legacy_time_width_dp, three_line_width_dp, LegacyDashRowInk,
        PeriodHeaderMetrics, BASE_LABEL_SP, BASE_TIME_SP, MAX_LABEL_SP,
    };
    let time_m = PainterMeasurer::new(painter, egui::FontFamily::Proportional);
    let label_m = PainterMeasurer::new(painter, crate::theme::fonts::medium_family());
    let time_size = BASE_TIME_SP * env.scale;
    let label_size = BASE_LABEL_SP * env.scale;
    let time_px = |text: &str| (time_m.text_width(text, time_size) * env.density).ceil();
    let label_px = |slot: &sleepy_core::time_table::TimeSlot| {
        let text = header_label_text(
            slot.node_start,
            slot.node_end,
            env.header_style,
            env.header_show_x,
        );
        (label_m.text_width(&text, label_size) * env.density).ceil()
    };
    let width = if env.header_layout == "three_line" {
        let rows: Vec<PeriodHeaderMetrics> = slots
            .iter()
            .map(|slot| PeriodHeaderMetrics {
                start_width: time_px(&slot.display_start),
                end_width: time_px(&slot.display_end),
                label_width: label_px(slot),
                show_x: env.header_show_x && slot.node_start == slot.node_end,
            })
            .collect();
        // threeLineWidthDp 的 targetLabelSp 默认 16, 即自适应标签字号上限。
        three_line_width_dp(
            &rows,
            env.header_hanging,
            MAX_LABEL_SP,
            env.scale,
            env.density,
        )
    } else {
        let rows: Vec<LegacyDashRowInk> = slots
            .iter()
            .filter(|slot| !slot.is_placeholder())
            .map(|slot| LegacyDashRowInk {
                label_px: label_px(slot),
                time_left_px: time_px(&slot.display_start),
                dash_px: time_px("-"),
                time_right_px: time_px(&slot.display_end),
                label_height_px: 0.0,
                time_height_px: 0.0,
            })
            .collect();
        let label_widths: Vec<f32> = slots.iter().map(label_px).collect();
        legacy_time_width_dp(
            &label_widths,
            &rows,
            env.scale,
            env.density,
            env.header_hide_time,
            center_time,
        )
    };
    width.max(min_time_width_dp(env.scale))
}

pub fn paint_column(
    painter: &egui::Painter,
    scheme: &WakeUpColorScheme,
    env: &SchedulePageEnv,
    cards: &[HeaderCard<'_>],
    preview_font: Option<crate::screens::schedule::header::AdaptiveFont>,
) {
    let Some(row_h) = cards
        .iter()
        .filter(|card| !card.slot.is_placeholder())
        .map(|card| card.rect.height())
        .reduce(f32::min)
    else {
        return;
    };
    // 节次卡(基线 SingleTimeHeadCell CourseTableView.kt:1643-1697: 8×scale×min(cornerRatio,1)
    // 圆角、surfaceContainerLow 底、3×scale 内边距; PeriodHeaderCellContent.kt 三类内容:
    // three_line 三行(:255-386 列级字号 + 列级排布 + 行内守卫 + ink union 居中),
    // legacy hideTime 单行缩字(:408-427), legacy 两行(:432-500 dash 轴 + 列级 union 垂直)。
    use crate::render::measure::{PainterMeasurer, TextMeasurer};
    use crate::screens::schedule::header::{
        adaptive_font_for_column, header_label_text, hide_time_font_scale, ink_union_placement,
        legacy_column_vertical_fit, legacy_dash_column_px, legacy_row_offsets,
        solve_column_placement, three_line_guard_scale, LegacyDashRowInk, PeriodHeaderMetrics,
        RowConstraint, BASE_LABEL_SP, BASE_TIME_SP, MAX_LABEL_SP, PERIOD_HEADER_CARD_PAD_DP,
    };
    let time_measurer = PainterMeasurer::new(painter, egui::FontFamily::Proportional);
    let label_measurer = PainterMeasurer::new(painter, crate::theme::fonts::medium_family());
    let time_size = BASE_TIME_SP * env.scale;
    let label_size = BASE_LABEL_SP * env.scale;
    let px = |w: f32| (w * env.density).ceil();
    let card_pad = PERIOD_HEADER_CARD_PAD_DP * env.scale;
    let card_corner = 8.0 * env.scale * env.corner_ratio.min(1.0);
    // The supplied card rectangles already exclude the row gap.
    let content_h_dp = (row_h - 2.0 * card_pad).max(1.0);
    let content_h_px = content_h_dp * env.density;
    let rows: Vec<(&sleepy_core::time_table::TimeSlot, String)> = cards
        .iter()
        .map(|card| card.slot)
        .filter(|slot| !slot.is_placeholder())
        .map(|slot| {
            let label = header_label_text(
                slot.node_start,
                slot.node_end,
                env.header_style,
                env.header_show_x,
            );
            (slot, label)
        })
        .collect();
    let is_three_line = env.header_layout == "three_line";
    // 三行列级字号(:523-564, 卡宽 240 固定)与列级排布(:600-621, 基准字号宽 × 16/12)。
    let (column_font, placements) = if is_three_line {
        let projection = MAX_LABEL_SP / BASE_LABEL_SP;
        let mut constraints: Vec<RowConstraint> = Vec::with_capacity(rows.len());
        let mut metrics: Vec<PeriodHeaderMetrics> = Vec::with_capacity(rows.len());
        for (slot, label) in &rows {
            let start_px = px(time_measurer.text_width(&slot.display_start, time_size));
            let end_px = px(time_measurer.text_width(&slot.display_end, time_size));
            let label_px = px(label_measurer.text_width(label, label_size));
            let time_max_px = start_px.max(end_px);
            constraints.push(RowConstraint {
                ink_width_sp: (time_max_px + label_px) / env.density,
                time_max_width_sp: time_max_px / env.density,
                label_width_sp: label_px / env.density,
            });
            metrics.push(PeriodHeaderMetrics {
                start_width: start_px * projection,
                end_width: end_px * projection,
                label_width: label_px * projection,
                show_x: env.header_show_x && slot.node_start == slot.node_end,
            });
        }
        let font = preview_font
            .unwrap_or_else(|| adaptive_font_for_column(240.0, content_h_dp, &constraints));
        (
            Some(font),
            solve_column_placement(&metrics, env.header_hanging),
        )
    } else {
        (None, Vec::new())
    };
    // legacy 两行列级几何(:565-590 dash 轴、:396-449 行墨迹与列级 union 垂直)。
    // 行高取样式 lineHeight(headerLabelStyle 14×scale、headerTimeStyle 13×scale)。
    let legacy_rows: Vec<LegacyDashRowInk> = rows
        .iter()
        .map(|(slot, label)| LegacyDashRowInk {
            label_px: px(label_measurer.text_width(label, label_size)),
            time_left_px: px(time_measurer.text_width(&slot.display_start, time_size)),
            dash_px: px(time_measurer.text_width("-", time_size)),
            time_right_px: px(time_measurer.text_width(&slot.display_end, time_size)),
            label_height_px: 14.0 * env.scale * env.density,
            time_height_px: 13.0 * env.scale * env.density,
        })
        .collect();
    let legacy_column = legacy_dash_column_px(&legacy_rows, 0.0);
    let legacy_vertical = legacy_column_vertical_fit(
        &legacy_rows,
        content_h_px,
        0.6,
        2.0 * env.scale * env.density,
    );
    let label_font = crate::theme::fonts::medium_family();
    let center_time = env.header_time_alignment == "center";
    for (row_i, card) in cards
        .iter()
        .filter(|card| !card.slot.is_placeholder())
        .enumerate()
    {
        let slot = card.slot;
        let label_text = &rows[row_i].1;
        // 卡体(:1661-1670): 行高 rowHeightAt − gapH, 圆角裁剪, surfaceContainerLow 底, 内边距。
        let card_rect = card.rect;
        painter.rect_filled(card_rect, card_corner, scheme.surface_container_low);
        let content = card_rect.shrink(card_pad);
        let card_painter = &painter.with_clip_rect(card_rect);
        if let Some(font0) = column_font {
            // 三行(:275-386): 自适应字号 → 行内不重叠守卫 → 实测宽 → 列级排布 + ink union 居中。
            let placement = placements[row_i];
            let mut font = font0;
            let mut start_size = font.time_size * env.scale;
            let mut label_size_scaled = font.label_size * env.scale;
            let mut start_w = px(time_measurer.text_width(&slot.display_start, start_size));
            let mut end_w = px(time_measurer.text_width(&slot.display_end, start_size));
            let mut label_w = px(label_measurer.text_width(label_text, label_size_scaled));
            let mut start_h = font.time_size * 1.25 * env.scale * env.density;
            let mut label_h = font.label_size * 1.25 * env.scale * env.density;
            let guard = three_line_guard_scale(content_h_px, start_h + label_h + start_h);
            if guard < 1.0 {
                font.time_size = (font.time_size * guard).max(0.1);
                font.label_size = (font.label_size * guard).max(0.1);
                start_size = font.time_size * env.scale;
                label_size_scaled = font.label_size * env.scale;
                start_w = px(time_measurer.text_width(&slot.display_start, start_size));
                end_w = px(time_measurer.text_width(&slot.display_end, start_size));
                label_w = px(label_measurer.text_width(label_text, label_size_scaled));
                start_h = font.time_size * 1.25 * env.scale * env.density;
                label_h = font.label_size * 1.25 * env.scale * env.density;
            }
            let ink = ink_union_placement(&placement, start_w.max(end_w), label_w);
            let total_h = start_h + label_h + start_h;
            let center = content.center();
            let content_top = center.y - total_h / env.density / 2.0;
            let content_left = center.x - ink.width / env.density / 2.0;
            let time_left = content_left + ink.time_left / env.density;
            card_painter.text(
                egui::pos2(time_left, content_top),
                Align2::LEFT_TOP,
                &slot.display_start,
                FontId::proportional(start_size),
                scheme.on_surface_variant,
            );
            card_painter.text(
                egui::pos2(content_left + ink.label_left / env.density, center.y),
                Align2::LEFT_CENTER,
                label_text,
                FontId::new(label_size_scaled, label_font.clone()),
                scheme.on_surface,
            );
            card_painter.text(
                egui::pos2(time_left, content_top + total_h / env.density),
                Align2::LEFT_BOTTOM,
                &slot.display_end,
                FontId::proportional(start_size),
                scheme.on_surface_variant,
            );
            continue;
        }
        if env.header_hide_time {
            // hideTime(:408-427): 单行只画节次号, 卡高装不下标签行高时按卡高/标签行高缩字,
            // 下限 0.6; 在卡内容框内水平垂直居中。
            let font_scale = hide_time_font_scale(content_h_px, 14.0 * env.scale * env.density);
            card_painter.text(
                content.center(),
                Align2::CENTER_CENTER,
                label_text,
                FontId::new(BASE_LABEL_SP * env.scale * font_scale, label_font.clone()),
                scheme.on_surface,
            );
            continue;
        }
        // legacy 两行(:432-500): 列级 dash 轴 + 列级 union 垂直(字号 × fontScale), 标签
        // 以轴居中、时间串 dash 坐轴, 两行按 union 解绝对定位。
        let row_ink = &legacy_rows[row_i];
        let axis = if center_time {
            content.width() * env.density / 2.0
        } else {
            legacy_column.dash_center_x
        };
        let (label_left_px, time_left_px) = legacy_row_offsets(row_ink, axis, center_time);
        let effective = env.scale * legacy_vertical.font_scale;
        let top = content.top();
        card_painter.text(
            egui::pos2(
                content.left() + label_left_px / env.density,
                top + legacy_vertical.label_top_px / env.density,
            ),
            Align2::LEFT_TOP,
            label_text,
            FontId::new(BASE_LABEL_SP * effective, label_font.clone()),
            scheme.on_surface,
        );
        let time_text = format!("{}-{}", slot.display_start, slot.display_end);
        card_painter.text(
            egui::pos2(
                content.left() + time_left_px / env.density,
                top + legacy_vertical.time_top_px / env.density,
            ),
            Align2::LEFT_TOP,
            &time_text,
            FontId::proportional(BASE_TIME_SP * effective),
            scheme.on_surface_variant,
        );
        // 长课间带不画任何东西(基线 CourseTableView.kt:1057 起只在 showSeparators 打开时给竖线
        // 断段、画带上缘横线, 没有对带区的填充; 桌面没有分隔线), 带里露出网格底色。
    }
}
