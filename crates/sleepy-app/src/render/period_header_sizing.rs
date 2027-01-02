//! 左侧节次栏的列宽与字号取舍 (grid-text)。
//! 安卓源: app/src/main/java/com/lingion/sleepy/ui/component/PeriodHeaderColumnSizing.kt (v1.1.3, 6def7b5)。
//! 本层只移植纯计算 solve 与 max_text_scale; 依赖 TextMeasurer 的 periodHeaderColumnSize、
//! threeLineColumn、legacyHeaderAxis、headerLabel 未移植, 见回报。

use crate::screens::schedule::header::{label_sp_for_height, BASE_LABEL_SP, BASE_TIME_SP};

pub const MIN_WIDTH_DP: f32 = 46.0;
pub const MIN_TEXT_SCALE: f32 = 0.55;
pub const MAX_WIDTH_FRACTION: f32 = 0.35;
pub const LEGACY_ROW_GAP_DP: f32 = 2.0;

const LEGACY_LABEL_LINE_SP: f32 = BASE_LABEL_SP * 1.25;
const LEGACY_TIME_LINE_SP: f32 = BASE_TIME_SP * 1.25;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SizingResult {
    pub width_dp: f32,
    pub text_scale: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnSolveInput {
    pub font_scale: f32,
    pub width_scale: f32,
    pub max_text_scale: f32,
    pub min_width_dp: f32,
    pub horizontal_pad_dp: f32,
    pub total_width_dp: f32,
}

pub fn solve(
    input: &ColumnSolveInput,
    drawn_width_at: Option<&dyn Fn(f32) -> f32>,
    reserved_width_at: &dyn Fn(f32) -> f32,
) -> SizingResult {
    let font_scale = input.font_scale;
    let max_text_scale = input.max_text_scale;
    let min_width_dp = input.min_width_dp;
    let horizontal_pad_dp = input.horizontal_pad_dp;
    let fitting = if max_text_scale >= 0.999 {
        1.0
    } else {
        max_text_scale
    };
    let drawn = (fitting * font_scale).min(fitting.max(max_text_scale));
    let drawn_width = match drawn_width_at {
        Some(measure) => measure(drawn),
        None => reserved_width_at(drawn),
    };
    let reserve_scale = if font_scale <= 1.0 {
        font_scale
    } else {
        drawn.max(1.0)
    };
    let reserved = reserved_width_at(reserve_scale)
        .max(drawn_width)
        .max(min_width_dp);
    let default_width = if reserve_scale == 1.0 {
        reserved
    } else {
        reserved_width_at(1.0)
    }
    .max(min_width_dp);
    let widest = (input.total_width_dp * MAX_WIDTH_FRACTION).max(default_width);
    let text = (drawn_width - horizontal_pad_dp).max(0.0);
    let narrowest = horizontal_pad_dp + text * 1.0f32.min(MIN_TEXT_SCALE / drawn);
    let width = (reserved * input.width_scale).min(widest).max(narrowest);
    let room = width - horizontal_pad_dp;
    let shrink = if room < text { room / text } else { 1.0 };
    SizingResult {
        width_dp: width,
        text_scale: drawn * shrink,
    }
}

pub fn max_text_scale(
    content_height_dp: f32,
    scale: f32,
    system_font_scale: f32,
    three_line_label_sp: Option<f32>,
    hide_time: bool,
) -> f32 {
    let sp_per_dp = scale * system_font_scale;
    match three_line_label_sp {
        Some(label) => label_sp_for_height(content_height_dp / sp_per_dp) / label,
        None if hide_time => content_height_dp / (LEGACY_LABEL_LINE_SP * sp_per_dp),
        None => {
            let lines = (LEGACY_LABEL_LINE_SP + LEGACY_TIME_LINE_SP) * sp_per_dp;
            let with_gap = (content_height_dp - LEGACY_ROW_GAP_DP * scale) / lines;
            if with_gap >= 1.0 {
                with_gap
            } else {
                1.0f32.min(content_height_dp / lines)
            }
        }
    }
}
