//! TextMeasurer 注入(screens-1 报告 §7 宿主接线)。
//! topbar 宽度预算(full/number 文案宽)与节次头 PeriodHeaderMetrics
//! 都是「实测宽注入」接缝; 本层以 trait 注入度量, 决策公式零第二份。
//! egui 实现对位 glass_host::vertical_paint::EguiMeasure 的
//! layout_no_wrap galley.size().x 口径(全行 advance 含 kerning)。

use crate::screens::schedule::header::{header_label_text, PeriodHeaderMetrics};
use crate::screens::schedule::topbar::{toolbar_width_budget, ToolbarWidthBudget};

/// 文本 advance 宽(与字号同单位)。
pub trait TextMeasurer {
    fn text_width(&self, text: &str, size: f32) -> f32;
}

/// egui 实测宽: Painter::layout_no_wrap galley.size().x。
pub struct PainterMeasurer<'a> {
    painter: &'a egui::Painter,
    family: egui::FontFamily,
}

impl<'a> PainterMeasurer<'a> {
    pub fn new(painter: &'a egui::Painter, family: egui::FontFamily) -> Self {
        Self { painter, family }
    }
}

impl TextMeasurer for PainterMeasurer<'_> {
    fn text_width(&self, text: &str, size: f32) -> f32 {
        self.painter
            .layout_no_wrap(
                text.to_string(),
                egui::FontId::new(size, self.family.clone()),
                egui::Color32::WHITE,
            )
            .size()
            .x
    }
}

/// 顶栏宽度预算注入(ScheduleScreen.kt:703-716 文案实测宽):
/// full/number 文案由调用方给真源字符串, 度量后交 toolbar_width_budget 单点。
#[allow(clippy::too_many_arguments)]
pub fn toolbar_budget_from_texts(
    m: &dyn TextMeasurer,
    action_size: f32,
    full_text: &str,
    number_text: &str,
    full_size: f32,
    number_size: f32,
    history_present: bool,
    scale_uncommitted: bool,
) -> ToolbarWidthBudget {
    toolbar_width_budget(
        action_size,
        m.text_width(full_text, full_size),
        m.text_width(number_text, number_size),
        history_present,
        scale_uncommitted,
    )
}

/// 节次头一行 metrics 注入(PeriodHeaderCellContent 实测宽接缝):
/// 标签文案消费 header_label_text 单点, 时间串按 time 字号度量。
#[allow(clippy::too_many_arguments)]
pub fn period_header_metrics(
    m: &dyn TextMeasurer,
    start: i32,
    end: i32,
    style: &str,
    show_x: bool,
    time_size: f32,
    label_size: f32,
    start_time: &str,
    end_time: &str,
) -> PeriodHeaderMetrics {
    let label = header_label_text(start, end, style, show_x);
    PeriodHeaderMetrics {
        start_width: m.text_width(start_time, time_size),
        end_width: m.text_width(end_time, time_size),
        label_width: m.text_width(&label, label_size),
        show_x,
    }
}
