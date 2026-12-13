//! render-1 修复轮 P1-1: 课表页分栏必须按单日调用 grid_day_lanes。
//! 反例: 周一/周二各一门同节次课, 若把全部可见天课程收进同一
//! grid_day_lanes 调用, merge_overlapping 不看 day 会把跨天课程并成
//! 同 region, lane_width_fraction 错成 1/2; 正确行为 = 每列先过滤
//! 当日课程, 两张卡都占满各自日列宽(基线 CourseTableView.kt:2365-2394
//! 按列冲突簇消费)。取形方式 = egui 纯内存 ctx.run_ui 录制 RectShape,
//! 不开窗口不建渲染上下文。

use egui::{Context, RawInput, Rect, Shape};
use sleepy_app::render::pages::{show_schedule_page, SchedulePageEnv};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;

const TJ: &str = sleepy_core::time_table::DEFAULT_TIME_JSON;
/// 课程底色(不透明域), 卡 fill = 此 RGB + card_alpha(false,false)。
const COURSE_ARGB: u32 = 0xFFE57373;

fn course(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        course_name: format!("课程{id}"),
        ..Course::default()
    }
}

/// 无头跑一帧课表页, 返回 (课程卡矩形集, 日头矩形集)。
/// 卡 = fill 精确等于 COURSE_ARGB 的 RGB + alpha 200;
/// 日头 = fill 等于 surface_container(与背景 surface/餐带色不同)。
fn paint_and_collect(courses: &[Course], visible_days: &[i32]) -> (Vec<Rect>, Vec<Rect>) {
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
    let courses = courses.to_vec();
    let visible_days = visible_days.to_vec();
    let mut output = ctx.run_ui(input, |ui| {
        show_schedule_page(
            ui,
            &scheme,
            &courses,
            Some(TJ),
            &visible_days,
            &SchedulePageEnv::default(),
            |_| COURSE_ARGB,
        );
    });
    // 纯内存录制: 字形纹理增量无需应用到任何 GPU 纹理, 显式清空防 Drop 哨兵。
    output.textures_delta.clear();
    let card_fill = egui::Color32::from_rgba_unmultiplied(
        ((COURSE_ARGB >> 16) & 0xFF) as u8,
        ((COURSE_ARGB >> 8) & 0xFF) as u8,
        (COURSE_ARGB & 0xFF) as u8,
        200,
    );
    let mut cards = Vec::new();
    let mut heads = Vec::new();
    for clipped in &output.shapes {
        if let Shape::Rect(r) = &clipped.shape {
            if r.fill == card_fill {
                cards.push(r.rect);
            } else if r.fill == scheme.surface_container {
                heads.push(r.rect);
            }
        }
    }
    cards.sort_by(|a, b| a.left().total_cmp(&b.left()));
    heads.sort_by(|a, b| a.left().total_cmp(&b.left()));
    (cards, heads)
}

#[test]
fn cross_day_same_slot_courses_each_take_full_column_width() {
    // 周一/周二各一门 1-2 节课: 两卡都必须占满各自日列宽,
    // 且分别落在对应日头正下方(x 对齐), 而非被跨天并簇挤成半宽。
    let courses = [course(1, 1, 1, 2), course(2, 2, 1, 2)];
    let (cards, heads) = paint_and_collect(&courses, &[1, 2]);
    assert_eq!(2, cards.len(), "两天各一张卡");
    assert_eq!(2, heads.len(), "两个日头");
    for (card, head) in cards.iter().zip(heads.iter()) {
        assert!(
            (card.width() - head.width()).abs() < 0.5,
            "卡宽 {} 应占满日列宽 {}(跨天课程被并簇会错成半宽)",
            card.width(),
            head.width()
        );
        assert!(
            (card.left() - head.left()).abs() < 0.5,
            "卡左缘 {} 应对齐日头左缘 {}",
            card.left(),
            head.left()
        );
    }
}

#[test]
fn same_day_overlap_still_splits_half_width_lanes() {
    // 同日同节次两门课 = 真冲突, 仍应各占半宽(单日分栏语义不被削弱)。
    let courses = [course(1, 1, 1, 2), course(2, 1, 1, 2)];
    let (cards, heads) = paint_and_collect(&courses, &[1]);
    assert_eq!(2, cards.len());
    let day_w = heads[0].width();
    for card in &cards {
        assert!(
            (card.width() - day_w / 2.0).abs() < 0.5,
            "同日冲突卡宽 {} 应为日列宽一半 {}",
            card.width(),
            day_w / 2.0
        );
    }
    assert!(
        (cards[0].left() - heads[0].left()).abs() < 0.5,
        "第一栏贴日头左缘"
    );
    assert!(
        (cards[1].left() - (heads[0].left() + day_w / 2.0)).abs() < 0.5,
        "第二栏起于半宽处"
    );
}