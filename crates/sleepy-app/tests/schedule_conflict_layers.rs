//! 冲突叠层绘制第 1 步取形测试(基线 CourseTableView.kt:1150-1260 聚簇 +
//! ConflictCard.kt:433-760 叠层量测): 用真实 run_ui 跑网格并查
//! ScheduleGridSnapshot::conflict_hits, 不解析 Shape::Rect 填色(叠层卡多了
//! 1px 描边, 按填色匹配会漏卡)。本步只验证绘制几何, 不接点击。

use egui::{Context, RawInput, Rect, Shape};
use sleepy_app::render::conflict_paint::{ConflictHitKind, ConflictPaintConfig};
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

fn conflict_cfg(style: &str, stack_inset: f32, rail_inset: f32) -> ConflictPaintConfig {
    ConflictPaintConfig {
        style: style.to_string(),
        stack_inset,
        rail_inset,
        fold_size: 16.0,
        session: ScheduleOverrideSession::default(),
        default_top: std::collections::HashMap::new(),
    }
}

/// 无头跑一帧课表页(叠层配置版), 返回手势快照(第 1 步恒 Some, 课程非空)。
fn paint_and_snapshot(
    courses: &[Course],
    visible_days: &[i32],
    cfg: &ConflictPaintConfig,
) -> sleepy_app::render::pages::ScheduleGridSnapshot {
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
    let mut snapshot = None;
    // 首帧前先空画两帧暖身(字形纹理装载/布局稳定, 与现存测试同口径的保守做法)。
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
            &visible_days,
            &SchedulePageEnv::default(),
            &ScheduleCardStyle::default(),
            &[],
            false,
            None,
            Some(cfg),
            |_| COURSE_ARGB,
        );
    });
    output.textures_delta.clear();
    snapshot.expect("第 1 步配置非空时课表页快照必须非空(可见天非空)")
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.intersects(b)
}

/// 同 paint_and_snapshot, 额外带回全部画出的图元(FullOutput::shapes),
/// 供「标记区域不画任何东西」一类断言直接查图元几何, 不解析内部函数。
fn paint_and_snapshot_with_shapes(
    courses: &[Course],
    visible_days: &[i32],
    cfg: &ConflictPaintConfig,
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
    let courses = courses.to_vec();
    let visible_days = visible_days.to_vec();
    let mut snapshot = None;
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
            &visible_days,
            &SchedulePageEnv::default(),
            &ScheduleCardStyle::default(),
            &[],
            false,
            None,
            Some(cfg),
            |_| COURSE_ARGB,
        );
    });
    output.textures_delta.clear();
    (
        snapshot.expect("第 1 步配置非空时课表页快照必须非空(可见天非空)"),
        output.shapes.into_iter().map(|c| c.shape).collect(),
    )
}

/// 两矩形是否近似相等(角点误差容在 0.5dp 内, 覆盖浮点折算)。
fn approx_eq_rect(a: Rect, b: Rect, eps: f32) -> bool {
    (a.min - b.min).length() < eps && (a.max - b.max).length() < eps
}

#[test]
fn same_slot_courses_overlap_instead_of_side_by_side() {
    // 两门同日同节次课: 走叠层, 两张卡矩形重叠而不是分栏左右各半。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let cfg = conflict_cfg("rail", 7.0, 7.0);
    let snapshot = paint_and_snapshot(&courses, &[1], &cfg);
    let hits: Vec<_> = snapshot
        .conflict_hits
        .iter()
        .filter(|h| {
            matches!(
                h.kind,
                ConflictHitKind::FrontCard | ConflictHitKind::BackCard
            )
        })
        .collect();
    assert_eq!(hits.len(), 2, "两门冲突课都应产出卡矩形命中");
    let r0 = hits[0].rect;
    let r1 = hits[1].rect;
    assert!(
        rects_overlap(r0, r1),
        "冲突课叠层应重叠, 实得 {r0:?} vs {r1:?}"
    );
}

#[test]
fn rail_and_stack_offsets_match_configured_inset() {
    // 顶卡右缘收窄量应等于配置的 topInset(rail/stack 各自一套),
    // 验证偏好收窄量真被叠层几何消费, 不是写死常量。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    for (style, inset) in [("rail", 12.0_f32), ("stack", 9.0_f32)] {
        let cfg = conflict_cfg(style, inset, inset);
        let snapshot = paint_and_snapshot(&courses, &[1], &cfg);
        let front = snapshot
            .conflict_hits
            .iter()
            .find(|h| matches!(h.kind, ConflictHitKind::FrontCard))
            .expect("必有一张顶卡");
        // 顶卡右缘 = 列右缘(outer 内缩) - top_inset(outer 对两种样式一致,
        // 故差值即 top_inset, 容差 1dp 覆盖浮点折算)。
        // conflict_hits 矩形已按 pages.rs 同口径转换成局部域(减去
        // rect.left_top()), cols_left 在同一局部域内恰为 time_w+gap_w
        // (两者都已减去同一 origin), 故右缘公式不再叠加 origin。
        let full_width_right = snapshot.time_w + snapshot.gap_w + snapshot.col_w - 2.0; // outer
        let gap = full_width_right - front.rect.right();
        assert!(
            (gap - inset).abs() < 1.5,
            "{style} 顶卡右缘收窄量应约等于配置 inset={inset}, 实得 {gap}"
        );
    }
}

#[test]
fn custom_time_cluster_uses_lanes_and_does_not_overlap() {
    // 簇内含自定时间课(own_time=true): 走分道模式, 矩形不重叠。
    let mut lane_course = course(2, 1, 1, 1);
    lane_course.own_time = true;
    lane_course.start_time = "08:10".to_string();
    lane_course.end_time = "08:55".to_string();
    let courses = vec![course(1, 1, 1, 1), lane_course];
    let cfg = conflict_cfg("rail", 7.0, 7.0);
    let snapshot = paint_and_snapshot(&courses, &[1], &cfg);
    let hits: Vec<_> = snapshot
        .conflict_hits
        .iter()
        .filter(|h| {
            matches!(
                h.kind,
                ConflictHitKind::FrontCard | ConflictHitKind::BackCard
            )
        })
        .collect();
    assert_eq!(hits.len(), 2, "分道簇两张卡都应产出矩形命中");
    assert!(
        !rects_overlap(hits[0].rect, hits[1].rect),
        "分道模式矩形不应重叠, 实得 {:?} vs {:?}",
        hits[0].rect,
        hits[1].rect
    );
}

#[test]
fn non_conflicting_course_still_occupies_full_column_width() {
    // 不冲突课仍走普通单卡, 占满列宽(第 1 步未改这条路径)。
    let courses = vec![course(1, 1, 1, 1)];
    let cfg = conflict_cfg("rail", 7.0, 7.0);
    let snapshot = paint_and_snapshot(&courses, &[1], &cfg);
    assert!(
        snapshot.conflict_hits.is_empty(),
        "不冲突课不产出冲突命中矩形"
    );
    let (course_out, rect) = snapshot
        .cards
        .first()
        .expect("不冲突课仍应产出命中矩形供宿主长按浮起");
    assert_eq!(course_out.id, 1);
    let outer = 2.0;
    assert!(
        (rect.width() - (snapshot.col_w - 2.0 * outer)).abs() < 1.0,
        "不冲突课应占满列宽, 实得 {}",
        rect.width()
    );
}

#[test]
fn plain_course_alongside_conflict_cluster_all_three_register_in_cards() {
    // 修复轮回归: 同一天一门不冲突课 + 一组两门冲突课, 三门课都应在
    // snapshot.cards 各出现一次且矩形非空(此前 paint_single_card 不返回
    // 矩形, 不冲突课整条漏登记, 点不开也不能长按浮起); 不冲突课不应
    // 出现在 conflict_hits(点击要走详情, 不是切换)。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 3, 1), course(3, 1, 3, 1)];
    let cfg = conflict_cfg("rail", 7.0, 7.0);
    let snapshot = paint_and_snapshot(&courses, &[1], &cfg);

    for id in [1_i64, 2, 3] {
        let hits: Vec<_> = snapshot.cards.iter().filter(|(c, _)| c.id == id).collect();
        assert_eq!(hits.len(), 1, "课程 {id} 应在 cards 里恰好出现一次");
        let rect = hits[0].1;
        assert!(
            rect.width() > 0.0 && rect.height() > 0.0,
            "课程 {id} 的命中矩形不应退化, 实得 {rect:?}"
        );
    }
    assert!(
        !snapshot.conflict_hits.iter().any(|h| h.course_id == 1),
        "不冲突课不应出现在 conflict_hits"
    );
}

#[test]
fn three_layer_cluster_shows_badge_with_core_formula_value() {
    // 三层簇(layerCount=3): conflict_show_badge 应为真, 徽标文案「+N」的
    // N 用 hidden_layer_count(core 公式 max(layerCount-2,0)=1), 不是随口
    // 猜的「+2」。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1), course(3, 1, 1, 1)];
    let cfg = conflict_cfg("rail", 7.0, 7.0);
    let snapshot = paint_and_snapshot(&courses, &[1], &cfg);
    let badge = snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::Badge))
        .expect("三层簇应产出徽标命中");
    let data = badge.badge.as_ref().expect("Badge 命中应携带弹窗数据");
    assert_eq!(data.courses.len(), 3, "弹窗列表应覆盖三层全部课程");
    assert_eq!(
        sleepy_app::screens::schedule::conflict::hidden_layer_count(data.layer_count),
        1,
        "三层簇 hidden_layer_count 应为 1(卡注释「三层 +1」)"
    );
}

#[test]
fn badge_hit_takes_priority_over_cards_and_marks_underneath() {
    // 义务 13 命中序: 徽标优先于其下的卡片与标记 — 徽标矩形与顶卡矩形
    // 若有重叠, 命中序(conflict_hits 里的位置)应以徽标更靠后(主程倒序
    // 查找时先命中它)。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1), course(3, 1, 1, 1)];
    let cfg = conflict_cfg("rail", 7.0, 7.0);
    let snapshot = paint_and_snapshot(&courses, &[1], &cfg);
    let badge_pos = snapshot
        .conflict_hits
        .iter()
        .position(|h| matches!(h.kind, ConflictHitKind::Badge))
        .expect("应有徽标命中");
    assert_eq!(
        badge_pos,
        snapshot.conflict_hits.len() - 1,
        "徽标应是本列冲突命中里最后产出的那个(倒序查找最先命中它)"
    );
}

#[test]
fn custom_time_lane_cards_are_equal_width_front_cards_only() {
    // 分道模式(第 4 步): 两张卡左右并排、宽度相等, 命中都是 FrontCard,
    // 不登记 Mark/Badge(分道态不画折角/虚线轮廓/标记/徽标)。
    let mut lane_course = course(2, 1, 1, 1);
    lane_course.own_time = true;
    lane_course.start_time = "08:10".to_string();
    lane_course.end_time = "08:40".to_string();
    let courses = vec![course(1, 1, 1, 1), lane_course];
    let cfg = conflict_cfg("rail", 7.0, 7.0);
    let snapshot = paint_and_snapshot(&courses, &[1], &cfg);

    assert!(
        snapshot
            .conflict_hits
            .iter()
            .all(|h| matches!(h.kind, ConflictHitKind::FrontCard)),
        "分道模式所有命中都应是 FrontCard"
    );
    assert_eq!(
        snapshot.conflict_hits.len(),
        2,
        "两门课各产出一个 FrontCard 命中, 没有 Mark/Badge"
    );
    let r0 = snapshot.conflict_hits[0].rect;
    let r1 = snapshot.conflict_hits[1].rect;
    assert!(
        !rects_overlap(r0, r1),
        "分道模式矩形不应重叠, 实得 {r0:?} vs {r1:?}"
    );
    assert!(
        (r0.width() - r1.width()).abs() < 0.5,
        "分道模式两张卡宽度应相等, 实得 {} vs {}",
        r0.width(),
        r1.width()
    );
}

#[test]
fn stack_mark_hit_exists_but_draws_no_extra_primitives() {
    // 隐藏层标记(STACK/RAIL)改为只是一块透明点击区: 命中矩形仍登记,
    // 但不应有任何图元恰好画在这块矩形上(此前 paint_hidden_mark 会在
    // 这里补一块课色边条 rect_filled+rect_stroke, 现在应该完全消失)。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let cfg = conflict_cfg("stack", 7.0, 7.0);
    let (snapshot, shapes) = paint_and_snapshot_with_shapes(&courses, &[1], &cfg);
    let mark = snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::Mark))
        .expect("两层簇应有一个隐藏标记命中");
    assert!(
        mark.badge.is_some(),
        "标记命中应带上选课弹窗数据(长按才能打开弹窗)"
    );
    let drawn_exactly_at_mark = shapes.iter().any(|s| {
        let bbox = s.visual_bounding_rect();
        bbox.width() > 0.0 && bbox.height() > 0.0 && approx_eq_rect(bbox, mark.rect, 0.5)
    });
    assert!(
        !drawn_exactly_at_mark,
        "STACK 标记区域不应有任何图元恰好落在命中矩形上, 实得 {:?}",
        mark.rect
    );
}

#[test]
fn rail_hidden_mark_rect_uses_stack_formula() {
    // RAIL 标记的命中矩形改为复用 STACK 公式计算(不再走 RAIL 自己的公式):
    // 同一组课分别用 rail/stack 样式跑, 两边隐藏标记的命中矩形应完全相等
    // (conflict_mark_rect_frac 的 cluster_h/top_inset 两个参数本就未使用,
    // 两种样式差的只是传入的 variant, 这里验证 variant 已被统一改传 Stack)。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let rail_cfg = conflict_cfg("rail", 7.0, 7.0);
    let stack_cfg = conflict_cfg("stack", 7.0, 7.0);
    let rail_snapshot = paint_and_snapshot(&courses, &[1], &rail_cfg);
    let stack_snapshot = paint_and_snapshot(&courses, &[1], &stack_cfg);
    let rail_mark = rail_snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::Mark))
        .expect("rail 两层簇应有隐藏标记");
    let stack_mark = stack_snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::Mark))
        .expect("stack 两层簇应有隐藏标记");
    assert!(
        approx_eq_rect(rail_mark.rect, stack_mark.rect, 0.01),
        "rail 标记命中矩形应与 stack 公式算出的矩形相等, 实得 {:?} vs {:?}",
        rail_mark.rect,
        stack_mark.rect
    );
}
