//! render-1 义务1: TextMeasurer 注入(topbar 宽度预算 / 节次头 metrics)。
//! 真源: topbar.rs 宽度预算入参 full_text_width/number_text_width 与
//! header.rs PeriodHeaderMetrics 均为「实测宽注入」接缝;
//! 渲染层以 TextMeasurer trait 注入, 决策公式零第二份。

use sleepy_app::render::measure::{period_header_metrics, toolbar_budget_from_texts, TextMeasurer};
use sleepy_app::screens::schedule::topbar::toolbar_width_budget;

/// 假度量器: 每字符宽 = 字号×0.6(确定性, 供纯逻辑断言)。
struct FakeMeasure;
impl TextMeasurer for FakeMeasure {
    fn text_width(&self, text: &str, size: f32) -> f32 {
        text.chars().count() as f32 * size * 0.6
    }
}

#[test]
fn toolbar_budget_consumes_measured_label_widths() {
    let m = FakeMeasure;
    let budget = toolbar_budget_from_texts(&m, 48.0, "第 3 周", "3", 16.0, 14.0, true, false);
    let full_w = "第 3 周".chars().count() as f32 * 16.0 * 0.6;
    let num_w = 1.0 * 14.0 * 0.6;
    assert_eq!(
        budget,
        toolbar_width_budget(48.0, full_w, num_w, true, false)
    );
}

#[test]
fn toolbar_budget_without_history_and_scale() {
    let m = FakeMeasure;
    let budget = toolbar_budget_from_texts(&m, 36.0, "第 12 周", "12", 16.0, 14.0, false, false);
    let full_w = "第 12 周".chars().count() as f32 * 16.0 * 0.6;
    let num_w = 2.0 * 14.0 * 0.6;
    assert_eq!(
        budget,
        toolbar_width_budget(36.0, full_w, num_w, false, false)
    );
}

#[test]
fn header_metrics_measure_label_by_header_label_text() {
    let m = FakeMeasure;
    // show_x 且单节 → fullLabel「第3节」; 时间宽用 time 字号。
    let metrics = period_header_metrics(&m, 3, 3, "arabic", true, 11.0, 12.0, "08:00", "08:50");
    let label = "第3节";
    assert_eq!(
        metrics.label_width,
        label.chars().count() as f32 * 12.0 * 0.6
    );
    assert_eq!(metrics.start_width, 5.0 * 11.0 * 0.6);
    assert_eq!(metrics.end_width, 5.0 * 11.0 * 0.6);
    assert!(metrics.show_x);
}

#[test]
fn header_metrics_range_without_show_x() {
    let m = FakeMeasure;
    let metrics = period_header_metrics(&m, 1, 2, "arabic", false, 10.0, 12.0, "08:00", "09:50");
    // header_label_text: 非单节 → range「1-2节」。
    let label = "1-2节";
    assert_eq!(
        metrics.label_width,
        label.chars().count() as f32 * 12.0 * 0.6
    );
    assert!(!metrics.show_x);
}
