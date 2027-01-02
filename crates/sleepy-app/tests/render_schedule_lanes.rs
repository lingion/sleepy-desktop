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
/// 卡 = fill 精确等于 COURSE_ARGB 的 RGB(主课表卡全不透明, 基线 background(effectiveBg));
/// 日头 = fill 等于 surface(基线 CourseTableView.kt:1826 DayHeadCell: bg = isToday
/// ? primaryContainer : colors.surface; 本夹具不传锚日, isToday 恒假, 落 surface 分支,
/// 与网格底色 surface_container_high 不同)。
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
            &sleepy_app::render::pages::ScheduleCardStyle::default(),
            &[],
            false,
            |_| COURSE_ARGB,
        );
    });
    // 纯内存录制: 字形纹理增量无需应用到任何 GPU 纹理, 显式清空防 Drop 哨兵。
    output.textures_delta.clear();
    let card_fill = egui::Color32::from_rgb(
        ((COURSE_ARGB >> 16) & 0xFF) as u8,
        ((COURSE_ARGB >> 8) & 0xFF) as u8,
        (COURSE_ARGB & 0xFF) as u8,
    );
    let mut cards = Vec::new();
    let mut heads = Vec::new();
    for clipped in &output.shapes {
        if let Shape::Rect(r) = &clipped.shape {
            if r.fill == card_fill {
                cards.push(r.rect);
            } else if r.fill == scheme.surface {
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
        // 卡矩形含外 padding sd(2f)=2px(基线 :1761), 全宽卡 = 列宽 - 4。
        let full = head.width() - 4.0;
        assert!(
            (card.width() - full).abs() < 0.5,
            "卡宽 {} 应占满日列宽扣外距 {}(跨天课程被并簇会错成半宽)",
            card.width(),
            full
        );
        assert!(
            (card.left() - (head.left() + 2.0)).abs() < 0.5,
            "卡左缘 {} 应为日头左缘+外距 {}",
            card.left(),
            head.left() + 2.0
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
            (card.width() - (day_w / 2.0 - 4.0)).abs() < 0.5,
            "同日冲突卡宽 {} 应为半列宽扣外距 {}",
            card.width(),
            day_w / 2.0 - 4.0
        );
    }
    assert!(
        (cards[0].left() - (heads[0].left() + 2.0)).abs() < 0.5,
        "第一栏贴日头左缘+外距"
    );
    assert!(
        (cards[1].left() - (heads[0].left() + day_w / 2.0 + 2.0)).abs() < 0.5,
        "第二栏起于半宽+外距处"
    );
}
// ==================== 修复轮 P2-2: 课卡文字/前景色/圆角基线 ====================

mod card_paint_fix {
    use super::*;
    use egui::Shape;
    use sleepy_app::render::pages::{show_schedule_page, ScheduleCardStyle, SchedulePageEnv};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;

    const DARK_ARGB: u32 = 0xFF303F9F; // 深课色: textColorOn 应切白字
    const LIGHT_ARGB: u32 = 0xFFFFF8EB; // 浅课色: textColorOn 应回 onSurface

    fn named_course(id: i64, day: i32, name: &str) -> Course {
        Course {
            id,
            day,
            start_node: 1,
            step: 4,
            start_week: 1,
            end_week: 20,
            course_name: name.to_owned(),
            room: "A101".to_owned(),
            ..Course::default()
        }
    }

    struct Rec {
        texts: Vec<(String, egui::Color32, egui::FontId, f32)>, // 文本/色/字体/中心x
        cards: Vec<(Rect, u8)>,
    }

    fn record(
        courses: &[Course],
        argb: u32,
        style: ScheduleCardStyle,
        env: SchedulePageEnv,
    ) -> Rec {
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
        let mut output = ctx.run_ui(input, |ui| {
            show_schedule_page(
                ui,
                &scheme,
                &courses,
                Some(TJ),
                &[1],
                &env,
                &style,
                &[],
                false,
                |_| argb,
            );
        });
        output.textures_delta.clear();
        let mut rec = Rec {
            texts: Vec::new(),
            cards: Vec::new(),
        };
        for clipped in &output.shapes {
            match &clipped.shape {
                Shape::Text(t) => {
                    let f = &t.galley.job.sections[0].format;
                    rec.texts.push((
                        t.galley.job.text.clone(),
                        f.color,
                        f.font_id.clone(),
                        t.pos.x + t.galley.size().x / 2.0,
                    ));
                }
                Shape::Rect(r) => {
                    let [rr, gg, bb, a] = r.fill.to_array();
                    let same_rgb = rr == ((argb >> 16) & 0xFF) as u8
                        && gg == ((argb >> 8) & 0xFF) as u8
                        && bb == (argb & 0xFF) as u8;
                    if same_rgb && a > 0 {
                        rec.cards.push((r.rect, r.corner_radius.nw));
                    }
                }
                _ => {}
            }
        }
        rec
    }

    #[test]
    fn dark_course_bg_switches_text_to_white() {
        let rec = record(
            &[named_course(1, 1, "高等数学")],
            DARK_ARGB,
            ScheduleCardStyle::default(),
            SchedulePageEnv::default(),
        );
        let name = rec
            .texts
            .iter()
            .find(|(t, ..)| t.contains("高等数学"))
            .expect("课名文本");
        assert_eq!(
            name.1,
            egui::Color32::WHITE,
            "深课色底应切白字(textColorOn)"
        );
    }

    #[test]
    fn light_course_bg_keeps_on_surface_text() {
        let scheme = light_scheme();
        let rec = record(
            &[named_course(1, 1, "高等数学")],
            LIGHT_ARGB,
            ScheduleCardStyle::default(),
            SchedulePageEnv::default(),
        );
        let name = rec
            .texts
            .iter()
            .find(|(t, ..)| t.contains("高等数学"))
            .expect("课名文本");
        assert_eq!(name.1, scheme.on_surface, "浅课色底应回 onSurface");
    }

    #[test]
    fn long_name_wraps_multiline_with_ellipsis_not_char_cut() {
        // 40 字长课名: 基线 maxLines6 逐行换行 + 末行省略号, 不是单行拦腰截断。
        let long = "数据结构与算法分析课程设计实践".repeat(40);
        let rec = record(
            &[named_course(1, 1, &long)],
            LIGHT_ARGB,
            ScheduleCardStyle::default(),
            SchedulePageEnv::default(),
        );
        let name_lines: Vec<_> = rec
            .texts
            .iter()
            .filter(|(t, ..)| {
                t != "A101"
                    && !t.starts_with("周")
                    && !t.contains(':')
                    && !t.chars().all(|c| c.is_ascii_digit())
            })
            .collect();
        assert!(
            name_lines.len() >= 2,
            "长课名应多行换行, 实际 {} 行",
            name_lines.len()
        );
        assert!(name_lines.len() <= 6, "maxLines 6 上限");
        assert!(
            name_lines.last().unwrap().0.ends_with('…'),
            "溢出应以省略号收尾"
        );
        assert!(
            !name_lines
                .iter()
                .any(|(t, ..)| t.chars().count() == long.chars().count()),
            "不应整名塞一行"
        );
    }

    #[test]
    fn name_font_is_10_scale_and_corner_consumes_locked_dp() {
        let env = SchedulePageEnv {
            scale: 1.5,
            corner_ratio: 0.8,
            ..Default::default()
        };
        let rec = record(
            &[named_course(1, 1, "高等数学")],
            LIGHT_ARGB,
            ScheduleCardStyle::default(),
            env,
        );
        let name = rec
            .texts
            .iter()
            .find(|(t, ..)| t.contains("高等数学"))
            .unwrap();
        assert!(
            (name.2.size - 15.0).abs() < 0.01,
            "课名字号 = 10×scale = 15, 实际 {}",
            name.2.size
        );
        let expected_corner = (12.0f32 * 1.5 * 0.8).round() as u8;
        assert_eq!(
            rec.cards[0].1, expected_corner,
            "圆角消费 course_card_corner_dp(12×scale×cornerRatio)"
        );
    }

    #[test]
    fn sub_info_room_drawn_at_high_content_alpha() {
        let style = ScheduleCardStyle {
            sub_info: "room".to_owned(),
            ..Default::default()
        };
        let scheme = light_scheme();
        let rec = record(
            &[named_course(1, 1, "高等数学")],
            LIGHT_ARGB,
            style,
            SchedulePageEnv::default(),
        );
        let room = rec
            .texts
            .iter()
            .find(|(t, ..)| t == "A101")
            .expect("副信息教室行");
        let expected = sleepy_app::render::theme::with_alpha(scheme.on_surface, 0.8);
        assert_eq!(room.1, expected, "副信息色 = fg@highContent(0.8)");
        assert!((room.2.size - 9.0).abs() < 0.01, "副信息字号 9×scale");
    }

    #[test]
    fn grey_day_card_dims_and_strikes_when_holiday_strikethrough() {
        let style = ScheduleCardStyle {
            holiday_style: "strikethrough".to_owned(),
            ..Default::default()
        };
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
        let courses = vec![named_course(1, 1, "高等数学")];
        let mut output = ctx.run_ui(input, |ui| {
            show_schedule_page(
                ui,
                &scheme,
                &courses,
                Some(TJ),
                &[1],
                &SchedulePageEnv::default(),
                &style,
                &[1],
                false,
                |_| LIGHT_ARGB,
            );
        });
        output.textures_delta.clear();
        let name = output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text.contains("高等数学") => {
                    Some(t.galley.clone())
                }
                _ => None,
            })
            .expect("灰日课名");
        let f = &name.job.sections[0].format;
        assert!(
            f.strikethrough.width > 0.0,
            "灰日 strikethrough 样式应画删除线"
        );
        let expected_alpha = (255.0f32 * 0.6).round() as u8;
        assert_eq!(f.color.a(), expected_alpha, "灰日文字 alpha inactive 0.6");
        // 网格底色 surface_container_high(基线 CourseTableView.kt:406)整块铺在课程卡之前,
        // 节次卡 surface_container_low(CourseTableView.kt:1663)与日头一样不是卡底, 先排除。
        let card = output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Rect(r)
                    if r.fill != scheme.surface
                        && r.fill != scheme.surface_container
                        && r.fill != scheme.surface_container_low
                        && r.fill != scheme.surface_container_high
                        && r.fill.a() > 0 =>
                {
                    Some(r.fill)
                }
                _ => None,
            })
            .expect("灰日卡底");
        assert_eq!(card.a(), expected_alpha, "灰日卡底 alpha inactive 0.6");
    }
}
