//! render-1 义务3: wide_layout 宿主壳纯逻辑锁(基线 b356e2349
//! WeekGridWideRenderer.kt :193-217 / WeekGridWidePreviewLoader)。
//! 只锁渲染接线行为: 灰日判定查 day.date、卡片 alpha 矩阵(灰 120/220 正常)、
//! 文字亮度阈值 145、圆角 min(6d, h/4)、灰显删除线开关、几何偏移消费。

use chrono::NaiveDate;
use sleepy_app::render::wide_shell::{
    wide_card_alpha, wide_card_radius, wide_ink_alpha, wide_ink_color, wide_strike_thru,
    WideCardPaint,
};
use sleepy_app::widgets::geometry::visible_dates;
use sleepy_app::widgets::geometry::{
    WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings,
};
use sleepy_app::widgets::models::{DayData, WeekData};
use sleepy_app::widgets::wide_layout::{layout, WideLayoutSettings};
use sleepy_core::model::Course;

fn day(date: &str, is_grey: bool) -> DayData {
    let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
    let mut d = DayData::new(date, 1, vec![], String::new());
    d.is_grey = is_grey;
    d
}

fn sample_course() -> Course {
    Course {
        course_name: "高等数学".to_string(),
        room: "A101".to_string(),
        start_node: 1,
        step: 2,
        start_time: "08:00".to_string(),
        end_time: "09:40".to_string(),
        ..Default::default()
    }
}

#[test]
fn wide_card_alpha_matrix_uses_120_and_220() {
    // :200-202 colorless → 153/255, 正常 → grey 120 / 220。
    assert_eq!(wide_card_alpha(true, false), 255);
    assert_eq!(wide_card_alpha(true, true), 153);
    assert_eq!(wide_card_alpha(false, false), 220);
    assert_eq!(wide_card_alpha(false, true), 120);
}

#[test]
fn wide_ink_switches_at_luma_145_and_alpha_follows_grey() {
    // :204-206 luminance<145 → 白, 否则 RGB(29,27,32); alpha = grey?153:255。
    assert_eq!(wide_ink_color(0xFF1D_1B20), 0xFFFF_FFFF);
    assert_eq!(wide_ink_color(0xFFFF_F8EB), 0xFF1D_1B20);
    assert_eq!(wide_ink_alpha(true), 153);
    assert_eq!(wide_ink_alpha(false), 255);
}

#[test]
fn wide_radius_is_min_of_6dp_and_quarter_height() {
    // :203 minOf(6f*d, bounds.height()/4)。
    assert_eq!(wide_card_radius(6.0, 100.0), 6.0);
    assert_eq!(wide_card_radius(6.0, 16.0), 4.0);
}

#[test]
fn wide_strike_only_on_grey_with_strikethrough_style() {
    // :207 grey && holidayStyle=="strikethrough"。
    assert!(wide_strike_thru(true, "strikethrough"));
    assert!(!wide_strike_thru(true, "dot"));
    assert!(!wide_strike_thru(false, "strikethrough"));
}

#[test]
fn wide_card_paint_resolves_grey_from_day_date_not_row_order() {
    // :198 grey = data.days.firstOrNull { it.date == card.date }?.isGrey。
    let days = vec![day("2026-12-07", false), day("2026-12-08", true)];
    let grey = days
        .iter()
        .find(|d| d.date == NaiveDate::parse_from_str("2026-12-08", "%Y-%m-%d").unwrap())
        .map(|d| d.is_grey);
    assert_eq!(grey, Some(true));
    let paint = WideCardPaint::new(0xFFFF_F8EB, grey.unwrap_or(false), false, "dot");
    assert_eq!(paint.fill.to_srgba_unmultiplied()[3], 120);
}

#[test]
fn layout_with_measure_injection_consumes_geometry_offset() {
    // 宿主壳消费 wide_layout::layout(测量闭包注入), 卡 bounds 相对 body 偏移。
    let mut course_day = day("2026-12-07", false);
    course_day.courses = vec![sample_course()];
    course_day.time_json = r#"[{"node":1,"start":"08:00","end":"08:50"},{"node":2,"start":"09:00","end":"09:50"},{"node":3,"start":"10:00","end":"10:50"}]"#.to_string();
    let mut data = WeekData::new(vec![course_day], true);
    data.nearest_busy_target_date = NaiveDate::parse_from_str("2026-12-07", "%Y-%m-%d").ok();
    let env = WideLayoutSettings {
        density: 2.0,
        font_scale: 1.0,
        settings: WeekGridWideSettings {
            mode: WeekGridWideMode::Vertical,
            label_side: WeekGridWideLabelSide::Left,
        },
        use_alias: false,
    };
    let dates = visible_dates(
        NaiveDate::parse_from_str("2026-12-07", "%Y-%m-%d").unwrap(),
        WeekGridWideMode::Vertical,
    );
    assert_eq!(dates.len(), 7);
    let now = NaiveDate::parse_from_str("2026-12-07", "%Y-%m-%d")
        .unwrap()
        .and_hms_opt(8, 30, 0)
        .unwrap();
    let geometry = layout(&data, &env, now, 700, 500);
    assert!(!geometry.cards.is_empty(), "窗口内需有卡");
    let card = &geometry.cards[0];
    // 竖排: 卡左界 = body.left + dayStart*dayExtent(周一 idx0 → body.left), inset d 后 +d。
    assert!((card.bounds.left - (geometry.body.left + env.density)).abs() < 1e-4);
    assert_eq!(card.title.text, "高等数学");
    assert!(!card.room.text.is_empty());
}

// ==================== 修复轮 P2-7: 非零 origin 折算 ====================

use egui::{Context, RawInput, Shape};
use sleepy_app::render::wide_shell::{paint_wide_headers, WideShellEnv};
use sleepy_app::theme::fonts::install_fonts;

fn shell_env(vertical: bool) -> WideShellEnv<'static> {
    WideShellEnv {
        density: 2.0,
        vertical,
        label_left: true,
        has_table: true,
        bg: 0xFFFF_F8EB,
        on_surface: 0xFF1D_1B20,
        on_surface_variant: 0xFF49_454F,
        separator: 0xFFCA_C4D0,
        show_separators: false,
        holiday_style: "dot",
        colorless: false,
    }
}

fn header_geometry(vertical: bool) -> sleepy_app::widgets::wide_layout::WideGridLayout {
    let mut course_day = day("2026-12-07", false);
    course_day.courses = vec![sample_course()];
    course_day.time_json = r#"[{"node":1,"start":"08:00","end":"08:50"},{"node":2,"start":"09:00","end":"09:50"},{"node":3,"start":"10:00","end":"10:50"}]"#.to_string();
    let mut data = WeekData::new(vec![course_day], true);
    data.nearest_busy_target_date = NaiveDate::parse_from_str("2026-12-07", "%Y-%m-%d").ok();
    let mode = if vertical {
        WeekGridWideMode::Vertical
    } else {
        WeekGridWideMode::Horizontal
    };
    let env = WideLayoutSettings {
        density: 2.0,
        font_scale: 1.0,
        settings: WeekGridWideSettings {
            mode,
            label_side: WeekGridWideLabelSide::Left,
        },
        use_alias: false,
    };
    let now = NaiveDate::parse_from_str("2026-12-07", "%Y-%m-%d")
        .unwrap()
        .and_hms_opt(8, 30, 0)
        .unwrap();
    layout(&data, &env, now, 700, 500)
}

/// 无头录制表头文本, 返回 (文本, 中心x)。origin 非零时左标签
/// 必须整体平移: x = origin.x + geometry.body.left/2(位图坐标原点 0)。
fn record_header_centers(vertical: bool, origin: egui::Pos2) -> Vec<(String, f32)> {
    let ctx = Context::default();
    install_fonts(&ctx);
    let geometry = header_geometry(vertical);
    let env = shell_env(vertical);
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1200.0, 900.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        paint_wide_headers(
            ui.painter(),
            origin,
            700.0,
            &geometry,
            &env,
            |_| "DAY".to_string(),
            |m| m.map(|v| v.to_string()).unwrap_or_default(),
        );
    });
    output.textures_delta.clear();
    let mut out = Vec::new();
    for clipped in &output.shapes {
        if let Shape::Text(t) = &clipped.shape {
            out.push((t.galley.job.text.clone(), t.pos.x + t.galley.size().x / 2.0));
        }
    }
    out
}

#[test]
fn wide_header_left_day_labels_shift_by_nonzero_origin() {
    let origin = egui::pos2(100.0, 50.0);
    let geometry = header_geometry(false);
    let expected = origin.x + geometry.body.left / 2.0;
    let centers = record_header_centers(false, origin);
    let day_labels: Vec<_> = centers.iter().filter(|(t, _)| t == "DAY").collect();
    assert!(!day_labels.is_empty(), "横排左标签应有星期文案");
    for (_, x) in day_labels {
        assert!(
            (x - expected).abs() < 0.5,
            "左标签中心 {x} 应为 origin.x + body.left/2 = {expected}(未折算 origin 会错)"
        );
    }
}

#[test]
fn wide_vertical_period_labels_shift_by_nonzero_origin() {
    let origin = egui::pos2(100.0, 50.0);
    let geometry = header_geometry(true);
    let expected = origin.x + geometry.body.left / 2.0;
    let centers = record_header_centers(true, origin);
    assert!(!centers.is_empty(), "竖排应有节次号标签");
    for (text, x) in &centers {
        assert!(
            (x - expected).abs() < 0.5,
            "竖排节次 {text} 中心 {x} 应为 origin.x + body.left/2 = {expected}"
        );
    }
}

// ==================== 修复轮 P3-5: 空态只判 hasTable ====================

use sleepy_app::render::wide_shell::paint_wide_shell;

/// 无头跑整壳, 返回是否出现空态点题文本。
fn shell_shows_empty_hint(data: &WeekData, hint: &str) -> bool {
    let ctx = Context::default();
    install_fonts(&ctx);
    let geometry = header_geometry(false);
    let env = shell_env(false);
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1200.0, 900.0),
        )),
        ..Default::default()
    };
    let data = data.clone();
    let mut output = ctx.run_ui(input, |ui| {
        paint_wide_shell(
            ui.painter(),
            egui::pos2(0.0, 0.0),
            700.0,
            500.0,
            &geometry,
            &data,
            &env,
            &[],
            |_| "DAY".to_string(),
            |m| m.map(|v| v.to_string()).unwrap_or_default(),
            |size| sleepy_app::widgets::wide_layout::FontMetrics {
                ascent: -0.8 * size,
                descent: 0.2 * size,
            },
            hint,
        );
    });
    output.textures_delta.clear();
    output.shapes.iter().any(|clipped| match &clipped.shape {
        Shape::Text(t) => t.galley.job.text == hint,
        _ => false,
    })
}

#[test]
fn wide_empty_hint_only_when_no_table_even_if_week_has_no_courses() {
    // 基线 WeekGridWideRenderer.kt:219 只判 !data.hasTable:
    // 有课表但本周无课 → 只画网格, 不叠"暂无课表"点题。
    let mut data = WeekData::new(vec![day("2026-12-07", false)], true);
    data.nearest_busy_target_date = NaiveDate::parse_from_str("2026-12-07", "%Y-%m-%d").ok();
    assert!(
        !shell_shows_empty_hint(&data, "暂无课表"),
        "有课表空周不应出现空态点题"
    );
    data.has_table = false;
    assert!(
        shell_shows_empty_hint(&data, "暂无课表"),
        "无课表必须出现空态点题"
    );
}

// ==================== 修复轮 P3-4: 宽壳字体度量真实测量 ====================

#[test]
fn wide_font_metrics_measured_from_installed_fonts_not_ratio_guess() {
    // 基线 WeekGridWideRenderer.kt:214-217 用 Paint.fontMetrics 真实值,
    // 禁 -0.8/+0.2 比例猜测。真实测量: ascent=负 galley 首字基线偏移,
    // descent-ascent=Fonts::row_height(同字体同字号)。
    use egui::FontFamily;
    let ctx = Context::default();
    install_fonts(&ctx);
    let size = 14.0f32;
    let metrics = ctx.fonts_mut(|f| {
        let galley = f.layout_no_wrap(
            "高".to_string(),
            egui::FontId::new(size, FontFamily::Proportional),
            egui::Color32::WHITE,
        );
        let ascent = galley
            .rows
            .first()
            .and_then(|r| r.row.glyphs.first())
            .map(|g| g.pos.y)
            .unwrap_or(0.0);
        let row_height = f.row_height(&egui::FontId::new(size, FontFamily::Proportional));
        sleepy_app::widgets::wide_layout::FontMetrics {
            ascent: -ascent,
            descent: row_height - ascent,
        }
    });
    assert!(
        metrics.ascent < 0.0,
        "ascent 应为负基线偏移: {}",
        metrics.ascent
    );
    let advance = metrics.descent - metrics.ascent;
    assert!(advance > 0.0);
    // 与比例猜测显著不同(NotoSansSC 行高约 1.4-1.5em, 非 1.0em)。
    assert!(
        (advance - size).abs() > 0.05 * size,
        "真实行距应偏离 1.0em 比例猜测: advance={advance}, size={size}"
    );
    // 单点函数与手工测量一致。
    let painter_ctx = Context::default();
    install_fonts(&painter_ctx);
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(400.0, 300.0),
        )),
        ..Default::default()
    };
    let mut output = painter_ctx.run_ui(input, |ui| {
        let m = sleepy_app::render::wide_shell::measured_font_metrics(ui.painter(), size);
        assert!(
            (m.ascent - metrics.ascent).abs() < 0.01,
            "ascent 单点应等于实测: {} vs {}",
            m.ascent,
            metrics.ascent
        );
        assert!(
            (m.descent - metrics.descent).abs() < 0.01,
            "descent 单点应等于实测: {} vs {}",
            m.descent,
            metrics.descent
        );
    });
    output.textures_delta.clear();
}
