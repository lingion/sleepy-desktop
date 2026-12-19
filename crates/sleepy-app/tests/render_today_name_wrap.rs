//! host-runtime 义务 18: 今日课名 maxLines2 真两行换行 + 省略号。
//! 基线 TodayScreen.kt:615-619: Text(course.courseName, titleMedium SemiBold,
//! maxLines = 2) — Compose Text 默认 softWrap=true + TextOverflow.Ellipsis。
//! 原实现 Label.truncate() 是单行截断(maxLines1), 偏离基线。
//! egui 原生对位 = LayoutJob wrap.max_width 有限 + max_rows=2 +
//! overflow_character='…'(epaint TextWrapping 语义: 达行限截断加省略符)。
//! 断行字形级差异(Compose 行断算法 vs egui)归 CI 金像标定, 行为契约锁此处。

use chrono::NaiveDate;
use egui::{Context, RawInput, Shape};
use sleepy_app::render::pages::show_today_page;
use sleepy_app::screens::today::model::{build_today_view_model, TodayInput};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::{Course, TimeTable};

const LONG_NAME: &str =
    "海洋科学导论与海洋技术综合实验实践课程进阶研讨专题暨跨学科海洋工程前沿讲座系列课程";

fn model_with_name(name: &str) -> sleepy_app::screens::today::model::TodayViewModel {
    let course = Course {
        id: 1,
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 20,
        course_name: name.to_owned(),
        teacher: "张三".to_owned(),
        room: "A101".to_owned(),
        ..Course::default()
    };
    let input = TodayInput {
        today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
        current_table: Some(TimeTable {
            id: 1,
            name: "大三上".to_owned(),
            start_date: "2026-09-07".to_owned(),
            max_week: 20,
            ..TimeTable::default()
        }),
        current_week: 14,
        courses: vec![course],
        time_json: Some(sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned()),
        ..TodayInput::default()
    };
    build_today_view_model(&input)
}

struct NameRec {
    rows: usize,
    elided: bool,
    text: String,
    line_height_finite: bool,
}

fn record_name(name: &str, width: f32) -> NameRec {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let m = model_with_name(name);
    let now = NaiveDate::from_ymd_opt(2026, 12, 7)
        .unwrap()
        .and_hms_opt(7, 0, 0)
        .unwrap();
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(width, 1200.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        show_today_page(
            ui,
            &scheme,
            &m,
            now,
            false,
            sleepy_app::render::pages::TodayContainer::Compact,
            |_| 0xFF303F9F,
        );
    });
    output.textures_delta.clear();
    let mut found: Option<NameRec> = None;
    for clipped in &output.shapes {
        if let Shape::Text(t) = &clipped.shape {
            let job = &t.galley.job;
            if job.text == name {
                found = Some(NameRec {
                    rows: t.galley.rows.len(),
                    elided: t.galley.elided,
                    text: job.text.clone(),
                    line_height_finite: job.wrap.max_width.is_finite(),
                });
            }
        }
    }
    found.expect("课名 TextShape 必须存在")
}

#[test]
fn long_today_name_wraps_to_two_rows_with_ellipsis_not_single_line_truncate() {
    let rec = record_name(LONG_NAME, 360.0);
    assert_eq!(rec.rows, 2, "长课名必须两行换行, 禁单行截断");
    assert!(
        rec.elided,
        "两行放不下必须省略号收尾 (Compose TextOverflow.Ellipsis)"
    );
    assert!(
        rec.line_height_finite,
        "wrap.max_width 必须有限(真实换行), 禁 INFINITY+truncate"
    );
}

#[test]
fn short_today_name_stays_single_row_without_elision() {
    let rec = record_name("高等数学", 600.0);
    assert_eq!(rec.rows, 1);
    assert!(!rec.elided);
    assert_eq!(rec.text, "高等数学");
}
