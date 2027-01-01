//! 冲突叠层第 2 步(接点击/长按)逻辑取形测试: 不经 ShellApp(main.rs 私有
//! 手势状态机), 直接验证 route_seam 装配前就该成立的契约 —
//! 前层卡命中路径与普通单卡一致/后层卡不进 snapshot.cards、两层簇置顶
//! 切换、三层簇轮换周期还原、会话重置恢复默认置顶。

use egui::{Context, RawInput, Rect};
use sleepy_app::render::conflict_paint::rev_find_hit;
use sleepy_app::render::conflict_paint::{ConflictHitKind, ConflictPaintConfig};
use sleepy_app::render::pages::{show_schedule_page_dated, ScheduleCardStyle, SchedulePageEnv};
use sleepy_app::screens::schedule::conflict::{default_layer_id_order, layout_for_with_session};
use sleepy_app::screens::schedule::ScheduleOverrideSession;
use sleepy_app::screens::schedule::{
    ConflictMarkPressTracker, ConflictPressOutcome, ConflictTapTarget,
};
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

fn conflict_cfg(session: ScheduleOverrideSession) -> ConflictPaintConfig {
    ConflictPaintConfig {
        style: "rail".to_string(),
        stack_inset: 7.0,
        rail_inset: 7.0,
        fold_size: 16.0,
        session,
        default_top: std::collections::HashMap::new(),
    }
}

fn paint_and_snapshot(
    courses: &[Course],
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
    let mut snapshot = None;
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
            Some(cfg),
            |_| COURSE_ARGB,
        );
    });
    output.textures_delta.clear();
    snapshot.expect("第 2 步配置非空时课表页快照必须非空")
}

#[test]
fn front_card_and_back_card_both_in_cards_front_after_back() {
    // 后层卡为了支持长按浮起, 现在也登记进 snapshot.cards(与前层卡同
    // 一条长按入口); 命中判定靠绘制顺序区分 —— 前层卡后画, 必须排在
    // snapshot.cards 里后层卡之后, 命中判定才能从后往前取到最上层。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let cfg = conflict_cfg(ScheduleOverrideSession::default());
    let snapshot = paint_and_snapshot(&courses, &cfg);
    let front = snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::FrontCard))
        .expect("两课冲突簇必有一张顶卡");
    let back = snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::BackCard))
        .expect("两课冲突簇必有一张后层卡");
    let front_idx = snapshot
        .cards
        .iter()
        .position(|(c, _)| c.id == front.course_id)
        .expect("顶卡应出现在 snapshot.cards(长按浮起入口)");
    let back_idx = snapshot
        .cards
        .iter()
        .position(|(c, _)| c.id == back.course_id)
        .expect("后层卡也应出现在 snapshot.cards(长按浮起入口)");
    assert!(
        front_idx > back_idx,
        "前层卡应排在后层卡之后(绘制顺序最后, 命中判定取最上层): front_idx={front_idx} back_idx={back_idx}"
    );
}

#[test]
fn hit_test_prefers_topmost_card_over_exposed_back_area() {
    // rail 样式: 前层卡右缘收窄 cfg.rail_inset, 后层卡满列宽, 两卡
    // 同节次(起行/跨度相同), 重叠区域即前层卡矩形, 后层卡独有的露出
    // 区域是右侧那条窄边 —— 本测试用的布局确实有露出区, 下面先断言
    // 这一点, 不满足就让测试失败而不是悄悄跳过。main.rs 两处命中判定
    // (轻点用 conflict_hits, 长按用 snapshot.cards)都改调同一个
    // rev_find_hit, 这里直接验证该函数在两种数据上的行为, 等价于
    // main.rs 实际会算出的结果。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let cfg = conflict_cfg(ScheduleOverrideSession::default());
    let snapshot = paint_and_snapshot(&courses, &cfg);
    let front = snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::FrontCard))
        .expect("两课冲突簇必有一张顶卡")
        .clone();
    let back = snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::BackCard))
        .expect("两课冲突簇必有一张后层卡")
        .clone();
    assert!(
        back.rect.right() > front.rect.right() + 1.0,
        "本测试要求后层卡露出右侧窄边(否则换样式/课程长度), 实得 front={:?} back={:?}",
        front.rect,
        back.rect
    );

    let overlap_point = front.rect.center();
    let exposed_point = egui::pos2(
        (front.rect.right() + back.rect.right()) / 2.0,
        back.rect.center().y,
    );
    assert!(
        !front.rect.contains(exposed_point) && back.rect.contains(exposed_point),
        "取形点应只落在后层卡露出区, 不落在前层卡上: {exposed_point:?}"
    );

    // 重叠点: 轻点(conflict_hits)/长按(snapshot.cards)两种判定都应取前层卡。
    let tap_on_overlap = rev_find_hit(
        &snapshot.conflict_hits,
        overlap_point,
        |h| h.rect,
        |h| {
            matches!(
                h.kind,
                ConflictHitKind::FrontCard | ConflictHitKind::BackCard
            )
        },
    );
    assert_eq!(
        tap_on_overlap.map(|h| h.course_id),
        Some(front.course_id),
        "重叠点轻点判定应取前层卡"
    );
    let long_press_on_overlap = rev_find_hit(&snapshot.cards, overlap_point, |(_, r)| *r, |_| true);
    assert_eq!(
        long_press_on_overlap.map(|(c, _)| c.id),
        Some(front.course_id),
        "重叠点长按判定应取前层卡"
    );

    // 只属于后层卡的露出点: 两种判定都应取后层卡。
    let tap_on_exposed = rev_find_hit(
        &snapshot.conflict_hits,
        exposed_point,
        |h| h.rect,
        |h| {
            matches!(
                h.kind,
                ConflictHitKind::FrontCard | ConflictHitKind::BackCard
            )
        },
    );
    assert_eq!(
        tap_on_exposed.map(|h| h.course_id),
        Some(back.course_id),
        "后层卡露出点轻点判定应取后层卡"
    );
    let long_press_on_exposed = rev_find_hit(&snapshot.cards, exposed_point, |(_, r)| *r, |_| true);
    assert_eq!(
        long_press_on_exposed.map(|(c, _)| c.id),
        Some(back.course_id),
        "后层卡露出点长按判定应取后层卡"
    );
}

#[test]
fn two_layer_cluster_tap_back_switches_top() {
    // 两层簇(layerCount=2<3): 切换走 set_top_override, 不是轮换。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let key = sleepy_core::conflict::conflict_cluster_key_of(&course(1, 1, 1, 1));
    let defaults = std::collections::HashMap::new();

    let mut session = ScheduleOverrideSession::default();
    let before = layout_for_with_session(&courses, "rail", &session, &defaults, Some(TJ));
    let (_, laid_before) = before.iter().find(|(k, _)| k == &key).expect("有簇");
    let front_before = laid_before
        .iter()
        .find(|l| l.z_rank == 0)
        .expect("必有顶层")
        .course
        .id;

    // 把另一门(非默认顶层)置顶, 模拟轻点后层卡的切换出口。
    let other_id = if front_before == 1 { 2 } else { 1 };
    session.set_top_override(&key, Some(other_id));
    let after = layout_for_with_session(&courses, "rail", &session, &defaults, Some(TJ));
    let (_, laid_after) = after.iter().find(|(k, _)| k == &key).expect("有簇");
    let front_after = laid_after
        .iter()
        .find(|l| l.z_rank == 0)
        .expect("必有顶层")
        .course
        .id;
    assert_eq!(front_after, other_id, "置顶后顶层应换成点击目标");
    assert_ne!(front_after, front_before, "顶层应确实发生了切换");
}

#[test]
fn three_layer_cluster_three_taps_returns_to_original_order() {
    // 三层簇(layerCount=3): 切换走轮换(rotation_steps 加 1); 连点三次
    // (step=3)应回到基准序首位(基线「整周期步数产出值等价基准序」)。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1), course(3, 1, 1, 1)];
    let key = sleepy_core::conflict::conflict_cluster_key_of(&course(1, 1, 1, 1));
    let defaults = std::collections::HashMap::new();
    let default_order = default_layer_id_order(&courses);
    assert_eq!(default_order.len(), 3, "三门互冲课应各占一层");

    let mut session = ScheduleOverrideSession::default();
    let front_of = |session: &ScheduleOverrideSession| {
        let laid = layout_for_with_session(&courses, "rail", session, &defaults, Some(TJ));
        let (_, laid) = laid.iter().find(|(k, _)| k == &key).unwrap().clone();
        laid.iter().find(|l| l.z_rank == 0).unwrap().course.id
    };
    let front0 = front_of(&session);
    assert_eq!(front0, default_order[0], "默认序顶层=基准序首位");

    for step in 1..=3 {
        session.on_rotation_step(&key, step);
    }
    let front3 = front_of(&session);
    assert_eq!(front3, front0, "连点三次(三层整周期)应回到原顶层");
}

#[test]
fn session_reset_restores_default_top() {
    // 会话重置(离开课表页 remember 生命周期等价)后, effective_top_override
    // 应退回持久化默认置顶, 不再是重置前的会话态覆盖值。
    let key = "1:1:1".to_string();
    let mut defaults = std::collections::HashMap::new();
    defaults.insert(key.clone(), 7_i64);

    let mut session = ScheduleOverrideSession::default();
    session.set_top_override(&key, Some(9));
    assert_eq!(session.effective_top_override(&key, &defaults), Some(9));

    session.reset();
    assert_eq!(
        session.effective_top_override(&key, &defaults),
        Some(7),
        "重置会话后应恢复持久化默认置顶"
    );
}

/// 下两条测试覆盖 ConflictMarkPressTracker 的轻点/长按判型(main.rs
/// apply_conflict_mark_outcome 据此分流: Tap 走原切换逻辑, LongPress 现在
/// 改为先开选课弹窗, 由用户在弹窗里选中具体课次, 都不直接改图层会话态)。
/// ShellApp 是 main.rs 的私有状态机, 集成测试拿不到, 这里只验证它依赖的
/// 判型产物与命中数据(Mark 命中现在必须带 badge 才能开弹窗)本身是对的。
fn mark_target(course_id: i64, layer_count: i32) -> ConflictTapTarget {
    ConflictTapTarget {
        cluster_key: "1:1:1".to_string(),
        course_id,
        course: course(course_id, 1, 1, 1),
        layer_count,
        layer_rep_id: course_id,
    }
}

#[test]
fn long_press_on_mark_yields_long_press_outcome_and_keeps_layer_hit_badged() {
    // 长按标记(静止按满 400ms): 判型产物应是 LongPress, 不是 Tap — main.rs
    // 只在 Tap 时调用 apply_conflict_tap 改图层会话态, LongPress 分支现在
    // 改走选课弹窗, 本身不触碰 schedule_override_session。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let cfg = conflict_cfg(ScheduleOverrideSession::default());
    let snapshot = paint_and_snapshot(&courses, &cfg);
    let mark = snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::Mark))
        .expect("两层簇应有隐藏标记命中");
    assert!(
        mark.badge.is_some(),
        "标记命中要带 badge 数据, 长按才能打开同一份选课弹窗"
    );

    let mut tracker = ConflictMarkPressTracker::default();
    let target = mark_target(mark.course_id, mark.layer_count);
    assert!(tracker
        .on_sample((0.0, 0.0), 0.0, true, Some(target.clone()))
        .is_none());
    let outcome = tracker.on_sample((0.0, 0.0), 450.0, true, None);
    let (outcome, got_target) = outcome.expect("静止按满 400ms 应产出判型结果");
    assert_eq!(outcome, ConflictPressOutcome::LongPress, "应判为长按");
    assert_eq!(got_target, target, "长按目标应是按下时命中的那门课");

    // 选中弹窗里的一门课(badge.courses 覆盖该簇全部课程), 只是数据校验:
    // main.rs 按选中 id 在这份列表里查课, 不走轮换/置顶那条会话态通道。
    let badge = mark.badge.as_ref().unwrap();
    assert!(
        badge.courses.iter().any(|c| c.id == mark.course_id),
        "弹窗列表应能查到长按命中的那门课"
    );
}

#[test]
fn quick_tap_on_mark_yields_tap_outcome_not_long_press() {
    // 轻点标记(早松): 判型产物仍是 Tap, main.rs 走原 switchTap/onPickTop
    // 逻辑切换图层, 不弹窗 — 本提交不改这条路径, 这里确认没有被长按分支
    // 误吞。
    let mut tracker = ConflictMarkPressTracker::default();
    let target = mark_target(2, 2);
    assert!(tracker
        .on_sample((0.0, 0.0), 0.0, true, Some(target.clone()))
        .is_none());
    let outcome = tracker.on_sample((0.0, 0.0), 120.0, false, None);
    let (outcome, got_target) = outcome.expect("松开应产出判型结果");
    assert_eq!(
        outcome,
        ConflictPressOutcome::Tap,
        "早松应判为轻点, 不是长按"
    );
    assert_eq!(got_target, target);
}
