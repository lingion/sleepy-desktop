//! host-runtime 义务 13: 真实手势输入平台面 — 浮卡长按/拖拽/贴边判定
//! 接 egui 输入, 驱动已接线 FloatReturnHost 三件套。
//! 基线(b356e2349): FloatOccurrence.kt:367-457 continuousFloatLift
//! (长按 400ms 浮起 → 2×touchSlop 死区 → 不松手即拖, 早松且位移不超
//! slop = 轻点; 超时前越 slop = 滚动劫走全程静默); :489-509 浮卡自身
//! detectDragGestures(单 slop 认领, 首帧补齐位移扣 overSlop);
//! CourseTableView.kt:1283-1301 onDragStart 锚点快照/onDrag 逐帧
//! delta+applyFloatSnap/onDrop=commitFloatDrop; :857-908 边缘驻留
//! 50ms 步进 500ms 翻页。桌面缝: egui 逻辑点对位 dp(density 只用于
//! 手指 root 换算), 长按/驻留计时由指针样本时间驱动(帧粒度)。

use std::collections::{HashMap, HashSet};

use egui::pos2;
use sleepy_app::host::float_gestures::{
    FloatGestureHost, GestureEffect, GridCardHit, PointerSample, TOUCH_SLOP_DP,
};
use sleepy_app::screens::schedule::float_drag::{CourseFloatState, FloatGridContext, FloatLift};
use sleepy_app::screens::schedule::grid::GridGeometry;
use sleepy_core::model::Course;

fn course() -> Course {
    Course {
        id: 7,
        group_id: "g7".to_owned(),
        table_id: 1,
        course_name: "高等数学".to_owned(),
        day: 2,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        ..Course::default()
    }
}

struct Fixture {
    days: Vec<i32>,
    nodes: Vec<i32>,
    row_of: HashMap<i32, usize>,
    geometry: GridGeometry,
}

impl Fixture {
    fn new() -> Self {
        let nodes: Vec<i32> = (1..=12).collect();
        let row_of = nodes.iter().enumerate().map(|(i, n)| (*n, i)).collect();
        Self {
            days: vec![1, 2, 3, 4, 5, 6, 7],
            nodes,
            row_of,
            geometry: GridGeometry::new(&[1.0; 12], &HashSet::new()),
        }
    }

    fn ctx(&self) -> FloatGridContext<'_> {
        FloatGridContext {
            time_w: 0.0,
            gap_w: 0.0,
            col_w: 40.0,
            anchor_root_left_px: 0.0,
            max_width: 280.0,
            density: 1.0,
            sorted_days: &self.days,
            visible_nodes: &self.nodes,
            row_index_of: &self.row_of,
            geometry: &self.geometry,
            row_h: 56.0,
            meal_gap_extra: 0.0,
            gap_h: 4.0,
        }
    }
}

fn hit() -> GridCardHit {
    GridCardHit {
        course: course(),
        lift: FloatLift {
            day: 2,
            week: 1,
            start_node: 1,
            end_node: 2,
            x: 40.0,
            y: 0.0,
            width: 40.0,
            height: 108.0,
            is_grey: false,
        },
    }
}

fn down(x: f32, y: f32, t: f64) -> PointerSample {
    PointerSample {
        pos: pos2(x, y),
        time_ms: t,
        pressed: true,
        hit: Some(hit()),
    }
}

fn mv(x: f32, y: f32, t: f64) -> PointerSample {
    PointerSample {
        pos: pos2(x, y),
        time_ms: t,
        pressed: true,
        hit: None,
    }
}

fn up(x: f32, y: f32, t: f64) -> PointerSample {
    PointerSample {
        pos: pos2(x, y),
        time_ms: t,
        pressed: false,
        hit: None,
    }
}

#[test]
fn long_press_timeout_lifts_then_deadzone_then_drag_then_drop_dismisses_at_origin() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let mut state = CourseFloatState::default();
    let mut host = FloatGestureHost::new();
    // 按下卡心, 400ms 内小抖动(不超 slop)不浮起。
    let mut effects = host.on_pointer(&mut state, &ctx, 16, down(60.0, 50.0, 0.0));
    assert!(effects.is_empty());
    effects = host.on_pointer(&mut state, &ctx, 16, mv(62.0, 51.0, 200.0));
    assert!(effects.is_empty());
    assert!(state.course.is_none(), "超时前禁浮起");
    // 400ms 到达 → 浮起(lift 快照原位)。
    let effects = host.on_pointer(&mut state, &ctx, 16, mv(62.0, 51.0, 400.0));
    assert!(effects.contains(&GestureEffect::Lifted));
    assert_eq!(state.course.as_ref().map(|c| c.id), Some(7));
    assert!(!state.dragging);
    // 死区 2×slop=16: 累计 10 不拖。
    let effects = host.on_pointer(&mut state, &ctx, 16, mv(72.0, 51.0, 450.0));
    assert!(effects.is_empty(), "死区内禁入拖拽");
    assert!(!state.dragging);
    // 越死区: DragStart + 首帧补齐累计位移(锚 = 浮起时刻位置)。
    let effects = host.on_pointer(&mut state, &ctx, 16, mv(82.0, 51.0, 500.0));
    assert!(effects.contains(&GestureEffect::DragStarted));
    assert!(state.dragging);
    assert_eq!(state.x, 40.0 + 20.0, "首帧 drag(accumulated)=+20");
    // 逐帧 delta。
    host.on_pointer(&mut state, &ctx, 16, mv(86.0, 51.0, 550.0));
    assert_eq!(state.x, 64.0);
    // 拖回原位松手 → commitFloatDrop 原位收层 Dismiss。
    host.on_pointer(&mut state, &ctx, 16, mv(62.0, 51.0, 600.0));
    let effects = host.on_pointer(&mut state, &ctx, 16, up(62.0, 51.0, 650.0));
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, GestureEffect::Dropped(_))),
        "松手必走落点判定"
    );
    assert!(state.course.is_none(), "原位松手 dismiss");
}

#[test]
fn early_release_within_slop_is_tap_not_lift() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let mut state = CourseFloatState::default();
    let mut host = FloatGestureHost::new();
    host.on_pointer(&mut state, &ctx, 16, down(60.0, 50.0, 0.0));
    let effects = host.on_pointer(&mut state, &ctx, 16, up(61.0, 50.0, 120.0));
    assert_eq!(effects, vec![GestureEffect::Tap]);
    assert!(state.course.is_none());
}

#[test]
fn move_beyond_slop_before_timeout_aborts_silently_to_scroll() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let mut state = CourseFloatState::default();
    let mut host = FloatGestureHost::new();
    host.on_pointer(&mut state, &ctx, 16, down(60.0, 50.0, 0.0));
    // 超时前位移越 slop(8) → 滚动劫走, 全程静默。
    let effects = host.on_pointer(&mut state, &ctx, 16, mv(60.0, 70.0, 100.0));
    assert!(effects.is_empty());
    let effects = host.on_pointer(&mut state, &ctx, 16, mv(60.0, 90.0, 500.0));
    assert!(effects.is_empty(), "被劫走后超时也不浮起");
    assert!(state.course.is_none());
    let effects = host.on_pointer(&mut state, &ctx, 16, up(60.0, 90.0, 600.0));
    assert!(effects.is_empty(), "被劫走后松手不算轻点");
}

#[test]
fn lifted_card_drag_claims_at_single_slop_with_over_slop_compensation() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let mut state = CourseFloatState::default();
    state.lift(course(), hit().lift);
    let mut host = FloatGestureHost::new();
    // 按在浮卡上(卡矩形 40..80 × 0..108)。
    let d = PointerSample {
        pos: pos2(60.0, 50.0),
        time_ms: 0.0,
        pressed: true,
        hit: None,
    };
    let effects = host.on_pointer(&mut state, &ctx, 16, d);
    assert!(effects.is_empty(), "浮卡上按下不 dismiss");
    // 位移 12 越单 slop(8): 首帧位移 = 累计 - overSlop = 恰好 slop 分量。
    let effects = host.on_pointer(&mut state, &ctx, 16, mv(72.0, 50.0, 60.0));
    assert!(effects.contains(&GestureEffect::DragStarted));
    assert!(state.dragging);
    assert_eq!(state.x, 40.0 + TOUCH_SLOP_DP, "首帧扣 overSlop 保持抓取点");
    // 后续逐帧 delta 不扣。
    host.on_pointer(&mut state, &ctx, 16, mv(76.0, 50.0, 120.0));
    assert_eq!(state.x, 40.0 + TOUCH_SLOP_DP + 4.0);
    // 松手走落点判定。
    let effects = host.on_pointer(&mut state, &ctx, 16, up(76.0, 50.0, 180.0));
    assert!(effects
        .iter()
        .any(|e| matches!(e, GestureEffect::Dropped(_))));
}

#[test]
fn outside_press_dismisses_lifted_card() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let mut state = CourseFloatState::default();
    state.lift(course(), hit().lift);
    let mut host = FloatGestureHost::new();
    let d = PointerSample {
        pos: pos2(200.0, 300.0),
        time_ms: 0.0,
        pressed: true,
        hit: None,
    };
    let effects = host.on_pointer(&mut state, &ctx, 16, d);
    assert!(effects.contains(&GestureEffect::Dismissed));
    assert!(state.course.is_none(), "空档按下收层");
}

#[test]
fn drag_start_snapshots_edge_anchors_and_direction_reset() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let mut state = CourseFloatState::default();
    let mut host = FloatGestureHost::new();
    host.on_pointer(&mut state, &ctx, 16, down(60.0, 50.0, 0.0));
    host.on_pointer(&mut state, &ctx, 16, mv(60.0, 50.0, 400.0));
    state.last_drag_dir_y = 1;
    host.on_pointer(&mut state, &ctx, 16, mv(90.0, 50.0, 450.0));
    assert!(state.dragging);
    assert_eq!(
        state.drag_origin_cx,
        40.0 + 20.0,
        "锚 = 起拖时刻卡中心(位移应用前)"
    );
    assert_eq!(state.anchor_root_left_px, ctx.anchor_root_left_px);
    assert_eq!(state.last_drag_dir_y, 0, "起拖清纵向倾向");
}

#[test]
fn edge_dwell_steps_every_50ms_and_bumps_week_at_500ms() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let mut state = CourseFloatState::default();
    let mut host = FloatGestureHost::new();
    host.on_pointer(&mut state, &ctx, 16, down(60.0, 50.0, 0.0));
    host.on_pointer(&mut state, &ctx, 16, mv(60.0, 50.0, 400.0));
    // 越死区入拖拽并把卡推到右缘带(max_width=280, 触发线 270)。
    host.on_pointer(&mut state, &ctx, 16, mv(300.0, 50.0, 450.0));
    assert!(state.dragging);
    // 驻留: 每 50ms 一拍, 500ms 翻页。
    let mut bumped = None;
    for i in 1..=10 {
        let t = 450.0 + 50.0 * i as f64;
        let effects = host.on_pointer(&mut state, &ctx, 16, mv(300.0, 50.0, t));
        for e in effects {
            if let GestureEffect::WeekBumped(dir) = e {
                bumped = Some((dir, t));
            }
        }
    }
    assert_eq!(bumped, Some((1, 950.0)), "500ms 驻留翻下一周");
    assert_eq!(state.week, 2);
    assert!(state.chip_pending);
    assert_eq!(state.peek_progress, 0.0, "翻页后清形");
}

#[test]
fn edge_dwell_at_semester_boundary_shows_blocked_and_never_bumps() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let mut state = CourseFloatState::default();
    let mut host = FloatGestureHost::new();
    host.on_pointer(&mut state, &ctx, 1, down(60.0, 50.0, 0.0));
    host.on_pointer(&mut state, &ctx, 1, mv(60.0, 50.0, 400.0));
    host.on_pointer(&mut state, &ctx, 1, mv(300.0, 50.0, 450.0));
    for i in 1..=20 {
        let effects = host.on_pointer(
            &mut state,
            &ctx,
            1,
            mv(300.0, 50.0, 450.0 + 50.0 * i as f64),
        );
        assert!(
            !effects
                .iter()
                .any(|e| matches!(e, GestureEffect::WeekBumped(_))),
            "末周禁翻页"
        );
    }
    assert_eq!(state.week, 1);
    assert_eq!(state.edge_blocked, 1, "学期边界示形");
    assert_eq!(state.peek_progress, 1.0);
}

const FRAME_ORIGIN: egui::Pos2 = pos2(37.0, 23.0);

fn input_frame(
    host: &mut FloatGestureHost,
    state: &mut CourseFloatState,
    grid: &FloatGridContext<'_>,
    ctx: &egui::Context,
    time: f64,
    events: Vec<egui::Event>,
) -> (Vec<GestureEffect>, std::time::Duration) {
    let mut effects = Vec::new();
    let mut output = ctx.run_ui(
        egui::RawInput {
            time: Some(time),
            events,
            ..Default::default()
        },
        |ui| {
            if let Some(sample) = ui.input(|input| host.frame_sample(input, FRAME_ORIGIN)) {
                effects = host.on_pointer(state, grid, 16, sample);
            }
            if let Some(delay) = host.repaint_after(state, ui.input(|input| input.time * 1000.0)) {
                ui.ctx().request_repaint_after(delay);
            }
        },
    );
    let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    output.textures_delta.clear();
    (effects, delay)
}

#[test]
fn stationary_frames_lift_then_keep_paging_from_egui_time_without_pointer_events() {
    let f = Fixture::new();
    let grid = f.ctx();
    let ctx = egui::Context::default();
    let mut state = CourseFloatState::default();
    let mut host = FloatGestureHost::new();
    assert_eq!(host.repaint_after(&state, 0.0), None);
    host.on_pointer(&mut state, &grid, 16, down(60.0, 50.0, 0.0));
    let pos = FRAME_ORIGIN + egui::vec2(60.0, 50.0);
    let (_, delay) = input_frame(
        &mut host,
        &mut state,
        &grid,
        &ctx,
        0.0,
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert!(delay <= std::time::Duration::from_millis(400));
    let (effects, _) = input_frame(&mut host, &mut state, &grid, &ctx, 0.4, vec![]);
    assert_eq!(effects, vec![GestureEffect::Lifted]);
    host.on_pointer(&mut state, &grid, 16, mv(300.0, 50.0, 500.0));
    input_frame(
        &mut host,
        &mut state,
        &grid,
        &ctx,
        0.5,
        vec![egui::Event::PointerMoved(
            FRAME_ORIGIN + egui::vec2(300.0, 50.0),
        )],
    );
    let (effects, delay) = input_frame(&mut host, &mut state, &grid, &ctx, 0.96, vec![]);
    assert!(effects.is_empty());
    assert_eq!(state.week, 1);
    assert!((state.peek_progress - 0.9).abs() < f32::EPSILON);
    assert!(delay <= std::time::Duration::from_millis(50));
    let (effects, _) = input_frame(&mut host, &mut state, &grid, &ctx, 1.0, vec![]);
    assert_eq!(effects, vec![GestureEffect::WeekBumped(1)]);
    assert_eq!(state.week, 2);
    let (effects, _) = input_frame(&mut host, &mut state, &grid, &ctx, 1.5, vec![]);
    assert_eq!(effects, vec![GestureEffect::WeekBumped(1)]);
    assert_eq!(state.week, 3);
}

#[test]
fn leaving_edge_resets_dwell_before_next_tick_and_reentry_needs_full_500ms() {
    let f = Fixture::new();
    let grid = f.ctx();
    let mut state = CourseFloatState::default();
    let mut host = FloatGestureHost::new();
    host.on_pointer(&mut state, &grid, 16, down(60.0, 50.0, 0.0));
    host.on_pointer(&mut state, &grid, 16, mv(60.0, 50.0, 400.0));
    host.on_pointer(&mut state, &grid, 16, mv(300.0, 50.0, 500.0));
    host.on_pointer(&mut state, &grid, 16, mv(300.0, 50.0, 900.0));
    assert!(state.peek_progress > 0.0);
    host.on_pointer(&mut state, &grid, 16, mv(160.0, 50.0, 925.0));
    assert_eq!(
        (state.edge_dir, state.edge_blocked, state.peek_progress),
        (0, 0, 0.0)
    );
    host.on_pointer(&mut state, &grid, 16, mv(300.0, 50.0, 950.0));
    assert!(host
        .on_pointer(&mut state, &grid, 16, mv(300.0, 50.0, 1449.0))
        .is_empty());
    assert_eq!(state.week, 1);
    let effects = host.on_pointer(&mut state, &grid, 16, mv(300.0, 50.0, 1450.0));
    assert_eq!(effects, vec![GestureEffect::WeekBumped(1)]);
    host.on_pointer(&mut state, &grid, 16, up(300.0, 50.0, 1451.0));
    assert_eq!(host.repaint_after(&state, 1451.0), None);
}

#[test]
fn delayed_frame_bumps_once_and_restarts_full_dwell_for_new_week() {
    let f = Fixture::new();
    let grid = f.ctx();
    let mut state = CourseFloatState::default();
    let mut host = FloatGestureHost::new();
    host.on_pointer(&mut state, &grid, 16, down(60.0, 50.0, 0.0));
    host.on_pointer(&mut state, &grid, 16, mv(60.0, 50.0, 400.0));
    host.on_pointer(&mut state, &grid, 16, mv(300.0, 50.0, 500.0));
    let effects = host.on_pointer(&mut state, &grid, 16, mv(300.0, 50.0, 2500.0));
    assert_eq!(effects, vec![GestureEffect::WeekBumped(1)]);
    assert_eq!(state.week, 2);
    assert!(host
        .on_pointer(&mut state, &grid, 16, mv(300.0, 50.0, 2999.0))
        .is_empty());
    assert_eq!(state.week, 2);
    let effects = host.on_pointer(&mut state, &grid, 16, mv(300.0, 50.0, 3000.0));
    assert_eq!(effects, vec![GestureEffect::WeekBumped(1)]);
    assert_eq!(state.week, 3);
}

#[test]
fn drop_on_other_cell_submits_and_pins_to_snap() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let mut state = CourseFloatState::default();
    let mut host = FloatGestureHost::new();
    host.on_pointer(&mut state, &ctx, 16, down(60.0, 50.0, 0.0));
    host.on_pointer(&mut state, &ctx, 16, mv(60.0, 50.0, 400.0));
    // 拖到第 4 列(day 4)第 3 节: 卡心 x=120+20=140 → ratio 3.5 → index 3, y=112。
    host.on_pointer(&mut state, &ctx, 16, mv(140.0, 162.0, 450.0));
    host.on_pointer(&mut state, &ctx, 16, mv(140.0, 162.0, 500.0));
    let effects = host.on_pointer(&mut state, &ctx, 16, up(140.0, 162.0, 550.0));
    let decision = effects
        .iter()
        .find_map(|e| match e {
            GestureEffect::Dropped(d) => Some(*d),
            _ => None,
        })
        .expect("落点判定");
    match decision {
        sleepy_app::screens::schedule::float_drag::FloatCommitDecision::Submit {
            day,
            start_node,
            step,
            ..
        } => {
            assert_eq!(day, 4);
            assert_eq!(start_node, 3);
            assert_eq!(step, 2);
        }
        other => panic!("应 Submit, 实际 {other:?}"),
    }
    assert!(!state.dragging, "Submit 前收拖拽钉吸附位");
    assert_eq!(state.x, state.snap_x);
    assert_eq!(state.y, state.snap_y);
    assert!(state.course.is_some(), "落库回调前卡保持(回调归数据管线)");
}

#[test]
fn main_wires_gesture_host_into_frame_loop() {
    let src = include_str!("../src/main.rs");
    assert!(
        src.contains("FloatGestureHost"),
        "手势宿主必须接进 ShellApp"
    );
    assert!(
        src.contains("float_gestures"),
        "输入源必须走 host::float_gestures"
    );
    assert!(src.contains("on_pointer("), "egui 指针样本必须喂给手势宿主");
    assert!(src.contains("float_gestures.frame_sample(input, origin)"));
    assert!(src.contains("request_repaint_after(delay)"));
}
