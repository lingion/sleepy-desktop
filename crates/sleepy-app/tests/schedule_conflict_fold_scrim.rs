//! 第 3 步补齐测试(折角真裁角/拼条多折角/虚线圆角/选课弹窗遮罩):
//! 用真实 run_ui 跑网格或弹窗并查 FullOutput::shapes, 不解析内部函数,
//! 与仓库既有叠层测试同一手法(schedule_conflict_layers.rs)。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Rect, Shape};
use sleepy_app::render::conflict_paint::{ConflictHitKind, ConflictPaintConfig};
use sleepy_app::render::conflict_picker::{show_conflict_course_picker, ConflictPickerAction};
use sleepy_app::render::pages::{show_schedule_page_dated, ScheduleCardStyle, SchedulePageEnv};
use sleepy_app::screens::schedule::ScheduleOverrideSession;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;

const TJ: &str = sleepy_core::time_table::DEFAULT_TIME_JSON;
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

fn fold_cfg() -> ConflictPaintConfig {
    ConflictPaintConfig {
        style: "fold".to_string(),
        stack_inset: 7.0,
        rail_inset: 7.0,
        fold_size: 16.0,
        session: ScheduleOverrideSession::default(),
        default_top: std::collections::HashMap::new(),
    }
}

/// 无头跑一帧课表页(折角配置版), 返回(手势快照, 全部画出的图元)。
fn paint_fold_frame(
    courses: &[Course],
) -> (sleepy_app::render::pages::ScheduleGridSnapshot, Vec<Shape>) {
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
    let cfg = fold_cfg();
    let courses = courses.to_vec();
    let mut snapshot = None;
    // 首帧前先空画两帧暖身(字形纹理装载/布局稳定, 与现存测试同口径)。
    for _ in 0..2 {
        let mut warm = ctx.run_ui(RawInput::default(), |_ui| {});
        warm.textures_delta.clear();
    }
    let mut output = ctx.run_ui(input, |ui| {
        snapshot = show_schedule_page_dated(
            ui,
            &scheme,
            &courses,
            Some(TJ),
            &[1],
            &SchedulePageEnv::default(),
            &ScheduleCardStyle::default(),
            &[],
            false,
            None,
            Some(&cfg),
            |_| COURSE_ARGB,
        );
    });
    output.textures_delta.clear();
    (
        snapshot.expect("折角配置课程非空时快照必须非空"),
        output.shapes.into_iter().map(|c| c.shape).collect(),
    )
}

/// 射线法点在多边形内判定(多边形不要求闭合首尾重复点)。
fn point_in_polygon(p: egui::Pos2, poly: &[egui::Pos2]) -> bool {
    let n = poly.len();
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = (poly[i].x, poly[i].y);
        let (xj, yj) = (poly[j].x, poly[j].y);
        if ((yi > p.y) != (yj > p.y)) && (p.x < (xj - xi) * (p.y - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn rect_close(a: Rect, b: Rect, eps: f32) -> bool {
    (a.min - b.min).length() < eps && (a.max - b.max).length() < eps
}

/// 三课一簇: c1(1-4)/c2(5-8) 互不重叠, 各自与 c3(4-5, 搭桥重叠两者)
/// 冲突, 按 chain_groups 贪心打包 c1/c2 同层(链组, len2), c3 单独一层
/// (len1, step2 小于链组代表课 step4, 默认层序以 (-step,...) 升序排,
/// 链组以 -4 < -2 排在前, 即默认即为前层/拼条态, 不靠 override)。
/// c3 单层无法拼条, FOLD 样式下 fold_sink_to_dash 沉底为虚线轮廓。
fn chain_courses() -> Vec<Course> {
    vec![course(1, 1, 1, 4), course(2, 1, 5, 4), course(3, 1, 4, 2)]
}

#[test]
fn fold_cut_corner_has_no_fill_polygon_covering_it() {
    let (snapshot, shapes) = paint_fold_frame(&chain_courses());
    let top_hit = snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::FrontCard))
        .expect("应有顶卡命中");
    let card_rect = top_hit.rect;

    let fill_polys: Vec<&Vec<egui::Pos2>> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Path(path) if path.fill.a() > 0 && path.points.len() > 4 => {
                let bbox = egui::Rect::from_points(&path.points);
                if rect_close(bbox, card_rect, 1.0) {
                    Some(&path.points)
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect();
    assert_eq!(fill_polys.len(), 1, "顶卡底色应恰有一张裁角多边形");
    let poly = fill_polys[0];
    assert!(
        poly.len() > 4,
        "裁角多边形顶点数应远超矩形四角(圆角弧+折痕), 实得 {}",
        poly.len()
    );

    // 缺角三角区质心必不在底色多边形内(真裁角, 不是叠色覆盖)。
    let f = card_rect.width().min(card_rect.height()).min(16.0 * 1.0);
    let cut_point = egui::pos2(card_rect.right() - f / 3.0, card_rect.top() + f / 3.0);
    assert!(
        !point_in_polygon(cut_point, poly),
        "缺角处 {cut_point:?} 不应被顶卡底色多边形覆盖"
    );
    // 正对照: 卡中心必在多边形内, 排除测试本身取形有误。
    assert!(
        point_in_polygon(card_rect.center(), poly),
        "卡中心应在底色多边形内(排除取形有误)"
    );
}

#[test]
fn chain_front_members_each_get_one_fold_flap() {
    let (_snapshot, shapes) = paint_fold_frame(&chain_courses());
    // 折角翻片顶点数恒为 2(折痕两端) + 7(二次贝塞尔内凹角 6 段折线近似,
    // quad_bezier_polyline 产出 SEGMENTS+1=7 点) = 9, 与裁角多边形(>9 得多)
    // 区分不开用填色面积再卡一道: 翻片颜色是课色压暗 0.28, 面积远小于整卡。
    let flap_count = shapes
        .iter()
        .filter(|s| matches!(s, Shape::Path(path) if path.points.len() == 9 && path.fill.a() > 0))
        .count();
    assert_eq!(
        flap_count, 2,
        "拼条两个可见成员应各有一个折角翻片, 实得 {flap_count}"
    );
}

#[test]
fn dash_outline_segments_avoid_rect_sharp_corners() {
    let (snapshot, shapes) = paint_fold_frame(&chain_courses());
    let hidden_hit = snapshot
        .conflict_hits
        .iter()
        .find(|h| h.course_id == 3 && matches!(h.kind, ConflictHitKind::BackCard))
        .expect("c3 应沉底为虚线轮廓命中区");
    let card_rect = hidden_hit.rect;
    let inset = 2.0_f32;
    let outline_rect = card_rect.shrink(inset);
    let corners = [
        outline_rect.left_top(),
        outline_rect.right_top(),
        outline_rect.right_bottom(),
        outline_rect.left_bottom(),
    ];

    // dashed_line 产出 Shape::LineSegment{points,stroke}, 不是 Shape::Path;
    // 只收有描边宽度的线段, 且两端点都落在轮廓矩形(容 1.0 误差)内,
    // 用来把网格分隔线挡在外面。
    let dash_points: Vec<egui::Pos2> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::LineSegment { points, stroke } if stroke.width > 0.0 => Some(*points),
            _ => None,
        })
        .filter(|points| points.iter().all(|p| outline_rect.expand(1.0).contains(*p)))
        .flatten()
        .collect();
    assert!(!dash_points.is_empty(), "该隐藏课应画出虚线轮廓线段");
    assert!(
        dash_points.len() >= 8,
        "虚线段端点数应不少于 8(防止只取到零星网格线), 实得 {}",
        dash_points.len()
    );
    for p in dash_points {
        for corner in corners {
            assert!(
                (p - corner).length() > 0.5,
                "虚线段端点 {p:?} 不应落在矩形直角顶点 {corner:?}(圆角应已避开)"
            );
        }
    }
}

fn click_at(pos: egui::Pos2) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 400.0),
        )),
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            },
        ],
        ..Default::default()
    }
}

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 400.0),
        )),
        ..Default::default()
    }
}

#[test]
fn clicking_scrim_dismisses_and_blocks_course_card_beneath() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1), course(3, 1, 1, 1)];
    let layer_rep_of: std::collections::HashMap<i64, i64> =
        [(1, 1), (2, 2), (3, 3)].into_iter().collect();
    let bg_id = egui::Id::unique("fake_course_card_beneath");
    let bg_rect = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 400.0));

    // 首帧前先空画两帧暖身, 再跑一帧量尺寸(Area 首帧不可见, 与
    // jw_shsmu_start_date.rs 既有测试同一手法)。
    for _ in 0..2 {
        let mut warm = ctx.run_ui(RawInput::default(), |_ui| {});
        warm.textures_delta.clear();
    }
    // Area 首帧处于量尺寸阶段、不可交互, 点击命中用的是上一帧的控件表;
    // 这里连续跑两帧量尺寸/稳定, 再发点击, 命中才会落到遮罩上。
    for _ in 0..2 {
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = ui.interact(bg_rect, bg_id, egui::Sense::click());
            let _ = show_conflict_course_picker(
                ui.ctx(),
                &scheme,
                &courses,
                &layer_rep_of,
                1,
                true,
                "zh",
            );
        });
        primed.textures_delta.clear();
    }

    // 远离居中弹窗的角落点击: 必落在遮罩上。
    let outside_pos = egui::pos2(5.0, 5.0);
    let mut action = ConflictPickerAction::None;
    let mut bg_clicked = false;
    let mut frame2 = ctx.run_ui(click_at(outside_pos), |ui| {
        let resp = ui.interact(bg_rect, bg_id, egui::Sense::click());
        bg_clicked = resp.clicked();
        action =
            show_conflict_course_picker(ui.ctx(), &scheme, &courses, &layer_rep_of, 1, true, "zh");
    });
    frame2.textures_delta.clear();

    assert_eq!(action, ConflictPickerAction::Dismissed, "点遮罩应关闭弹窗");
    assert!(!bg_clicked, "遮罩之下的课程卡不应收到这次点击");
}
