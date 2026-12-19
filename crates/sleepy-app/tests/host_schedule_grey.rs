//! host-runtime 义务 11 (数据管线之灰日接缝): 基线灰显是逐日语义
//! (ScheduleScreen.kt:397-403 greyDays → CourseTableView isGrey =
//! course.day in greyDays), render-1 交付的单 is_grey bool 无法表达
//! 「周六灰、周一不灰」。本批把 show_schedule_page 灰参改成 grey_days
//! 日集合(接缝微调记档), 快照携带 grey_days 供浮起 lift 逐卡判灰。
//! 取形方式与 render_schedule_lanes 同款: egui 纯内存 ctx.run_ui 录制,
//! 零窗口零 GPU。

use egui::{Context, RawInput, Rect, Shape};
use sleepy_app::render::pages::{show_schedule_page, ScheduleCardStyle, SchedulePageEnv};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;

const TJ: &str = sleepy_core::time_table::DEFAULT_TIME_JSON;
const ARGB: u32 = 0xFFE57373;

fn course(id: i64, day: i32) -> Course {
    Course {
        id,
        day,
        start_node: 1,
        step: 1,
        start_week: 1,
        end_week: 20,
        course_name: format!("课程{id}"),
        ..Course::default()
    }
}

fn run(courses: Vec<Course>, days: Vec<i32>, grey: Vec<i32>) -> egui::FullOutput {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1400.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        show_schedule_page(
            ui,
            &scheme,
            &courses,
            Some(TJ),
            &days,
            &SchedulePageEnv::default(),
            &ScheduleCardStyle::default(),
            &grey,
            false,
            |_| ARGB,
        );
    });
    output.textures_delta.clear();
    output
}

#[test]
fn grey_applies_only_to_courses_on_grey_days() {
    let output = run(vec![course(1, 1), course(2, 6)], vec![1, 6], vec![6]);
    let mut alphas: Vec<(f32, u8)> = Vec::new();
    for clipped in &output.shapes {
        if let Shape::Rect(r) = &clipped.shape {
            // Color32 内部预乘: 反预乘 8bit 取整会漂移(229→228), 容差 ±2 比 RGB。
            let [rr, gg, bb, a] = r.fill.to_srgba_unmultiplied();
            let near = |v: u8, want: u8| (v as i32 - want as i32).abs() <= 2;
            if near(rr, 0xE5) && near(gg, 0x73) && near(bb, 0x73) && a > 0 {
                alphas.push((r.rect.left(), a));
            }
        }
    }
    alphas.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(alphas.len(), 2, "两列各一张卡");
    assert_eq!(alphas[0].1, 255, "周一不灰全不透明");
    assert_eq!(
        alphas[1].1,
        (255.0f32 * 0.6).round() as u8,
        "周六灰 alpha inactive"
    );
}

#[test]
fn snapshot_carries_grey_days_for_per_card_lift() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1400.0),
        )),
        ..Default::default()
    };
    let courses = vec![course(1, 1), course(2, 6)];
    let mut snapshot = None;
    let mut output = ctx.run_ui(input, |ui| {
        snapshot = show_schedule_page(
            ui,
            &scheme,
            &courses,
            Some(TJ),
            &[1, 6],
            &SchedulePageEnv::default(),
            &ScheduleCardStyle::default(),
            &[6],
            false,
            |_| ARGB,
        );
    });
    output.textures_delta.clear();
    let snap = snapshot.expect("有课有作息应产快照");
    assert_eq!(snap.grey_days, vec![6], "快照携带灰日集合供 lift 逐卡判灰");
    assert_eq!(snap.cards.len(), 2);
}

#[test]
fn empty_grey_days_paints_all_cards_opaque() {
    let output = run(vec![course(1, 1), course(2, 6)], vec![1, 6], vec![]);
    for clipped in &output.shapes {
        if let Shape::Rect(r) = &clipped.shape {
            let [rr, gg, bb, a] = r.fill.to_srgba_unmultiplied();
            let near = |v: u8, want: u8| (v as i32 - want as i32).abs() <= 2;
            if near(rr, 0xE5) && near(gg, 0x73) && near(bb, 0x73) && a > 0 {
                assert_eq!(a, 255, "无灰日全不透明");
            }
        }
    }
}
