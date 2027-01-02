//! screens-1 float_drag: CourseTableView.kt 浮卡拖拽纯决策层逐条直译
//! (FloatDragGeometry.kt / FloatOccurrence.kt / EdgePeek.kt / CourseTableView.kt
//! :650-1010 / FloatLayerMotionContractTest.kt / FloatMenuEdgeColumnTest.kt)。
//! 基线 b356e2349; 几何黄金值独立字面量, f32 用 to_bits 位相等。
//!
//! 基线缺陷/语义记录(报告):
//! - FLOAT_PAGE_EASING = CubicBezierEasing(0.1,0.1,0,1) 属 Compose 缓动对象,
//!   Rust 侧只保存四控制点, 曲线求值归渲染层。
//! - commitFloatDrop 的「原位松手」比较 sortedDays[drop.dayIndex]==state.day
//!   (显示位置快照), 而不是课程 day 字段之外的任何推算。
//! - FloatMenuEdgeColumnTest 是 Robolectric UI 测试; 纯决策面只有
//!   「本周最右列 → 竖排」这一条, 布局坐标归渲染层。

use std::collections::{HashMap, HashSet};

use sleepy_app::screens::schedule::float_drag::{
    apply_float_snap, commit_float_drop, drag_dimmed, edge_dwell_step, float_blur_radius_dp,
    float_edge_direction, float_edge_peek_alpha, float_edge_peek_corner_dp,
    float_edge_peek_origin_x, float_edge_peek_shrink, float_edge_peek_width_dp,
    float_lift_placement, float_menu_layout, float_scrim_visible, float_scroll_decision,
    project_float_drop, record_drag_direction, scrim_alpha_for, should_compose_float_drag_page,
    CourseFloatState, DragDimTarget, EdgeDwell, FloatCommitDecision, FloatGridContext, FloatLift,
    FloatMenuLayout, FloatRect, FloatScrollViewport, PendingResizeOutcome, FLOAT_DRAG_DIM_ALPHA,
    FLOAT_EDGE_DWELL_MS, FLOAT_EDGE_DWELL_STEP_MS, FLOAT_EDGE_SLOP_DP, FLOAT_EDGE_ZONE_DP,
    FLOAT_MENU_POPUP_OFFSET_DP, FLOAT_PAGE_ANIM_MS, FLOAT_PAGE_EASING, FLOAT_PEEK_ENTER_SCALE,
    FLOAT_PEEK_FADE_START, FLOAT_SNAP_ANIM_MS,
};
use sleepy_app::screens::schedule::grid::GridGeometry;
use sleepy_core::model::Course;

fn c(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: format!("课{id}"),
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 16,
        ..Course::default()
    }
}

fn geometry() -> GridGeometry {
    GridGeometry::new(&[1.0; 12], &HashSet::new())
}

struct Fixture {
    days: Vec<i32>,
    nodes: Vec<i32>,
    row_of: HashMap<i32, usize>,
    geometry: GridGeometry,
}

impl Fixture {
    fn new(days: &[i32], nodes: &[i32]) -> Self {
        let row_of = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (*n, i))
            .collect::<HashMap<_, _>>();
        Self {
            days: days.to_vec(),
            nodes: nodes.to_vec(),
            row_of,
            geometry: geometry(),
        }
    }

    fn ctx(&self) -> FloatGridContext<'_> {
        FloatGridContext {
            time_w: 0.0,
            gap_w: 0.0,
            col_w: 40.0,
            anchor_root_left_px: 0.0,
            max_width: 360.0,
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

fn standard_fixture() -> Fixture {
    Fixture::new(
        &[1, 2, 3, 4, 5, 6, 7],
        &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
    )
}

fn lifted_state() -> CourseFloatState {
    let mut state = CourseFloatState::default();
    state.lift(
        c(7, 2, 1, 2),
        FloatLift {
            day: 2,
            week: 1,
            start_node: 1,
            end_node: 2,
            x: 100.0,
            y: 0.0,
            width: 40.0,
            height: 108.0,
            is_grey: false,
        },
    );
    state
}

// ===== 常量(FloatDragGeometry/EdgePeek/FloatOccurrence/Theme 单一真源) =====

#[test]
fn edge_and_animation_constants_match_frozen_baseline() {
    assert_eq!(FLOAT_EDGE_ZONE_DP.to_bits(), 10.0f32.to_bits());
    assert_eq!(FLOAT_EDGE_SLOP_DP.to_bits(), 8.0f32.to_bits());
    assert_eq!(FLOAT_EDGE_DWELL_MS, 500);
    assert_eq!(FLOAT_EDGE_DWELL_STEP_MS, 50);
    assert_eq!(FLOAT_PAGE_ANIM_MS, 300);
    assert_eq!(FLOAT_SNAP_ANIM_MS, 150);
    assert_eq!(FLOAT_PEEK_FADE_START.to_bits(), 0.35f32.to_bits());
    assert_eq!(FLOAT_PEEK_ENTER_SCALE.to_bits(), 1.10f32.to_bits());
    assert_eq!(FLOAT_DRAG_DIM_ALPHA.to_bits(), 0.38f32.to_bits());
    assert_eq!(FLOAT_MENU_POPUP_OFFSET_DP.to_bits(), 36.0f32.to_bits());
}

#[test]
fn page_easing_keeps_cubic_bezier_control_points() {
    assert_eq!(FLOAT_PAGE_EASING.x1.to_bits(), 0.1f32.to_bits());
    assert_eq!(FLOAT_PAGE_EASING.y1.to_bits(), 0.1f32.to_bits());
    assert_eq!(FLOAT_PAGE_EASING.x2.to_bits(), 0.0f32.to_bits());
    assert_eq!(FLOAT_PAGE_EASING.y2.to_bits(), 1.0f32.to_bits());
}

// ===== floatEdgeDirection(FloatDragGeometry.kt:19-28) =====

#[test]
fn edge_direction_uses_outermost_of_finger_and_center() {
    // 手指压左缘、中心在中间 → 左缘(取 min)。
    assert_eq!(-1, float_edge_direction(300.0, Some(5.0), 100.0, 360.0));
    // 手指压右缘、中心在中间 → 右缘(取 max)。
    assert_eq!(1, float_edge_direction(300.0, Some(355.0), 100.0, 360.0));
    // 无手指值时退回中心。
    assert_eq!(-1, float_edge_direction(5.0, None, 100.0, 360.0));
    assert_eq!(1, float_edge_direction(355.0, None, 100.0, 360.0));
}

#[test]
fn edge_direction_trigger_lines_are_mirror_symmetric_with_zone_10() {
    // 左线: 中心 < 10; 右线: 中心 > width-10。
    assert_eq!(0, float_edge_direction(10.0, None, 100.0, 360.0));
    assert_eq!(-1, float_edge_direction(9.9, None, 100.0, 360.0));
    assert_eq!(0, float_edge_direction(350.0, None, 100.0, 360.0));
    assert_eq!(1, float_edge_direction(350.1, None, 100.0, 360.0));
}

#[test]
fn horizontal_slop_of_8_short_circuits_zone_detection() {
    // |center-origin| < 8 → 恒 0, 即便手指在缘带内(防原地长按误翻)。
    assert_eq!(0, float_edge_direction(5.0, Some(0.0), 12.0, 360.0));
    assert_eq!(0, float_edge_direction(355.0, Some(359.0), 350.0, 360.0));
    // 差 8 恰好越界 → 判缘。
    assert_eq!(-1, float_edge_direction(5.0, Some(0.0), 13.0, 360.0));
}

// ===== shouldComposeFloatDragPage(:31-32) =====

#[test]
fn pager_composes_neighbour_pages_and_dragging_host() {
    assert!(should_compose_float_drag_page(3, 3, false, 1));
    assert!(should_compose_float_drag_page(2, 3, false, 1));
    assert!(should_compose_float_drag_page(4, 3, false, 1));
    assert!(!should_compose_float_drag_page(1, 3, false, 1));
    assert!(!should_compose_float_drag_page(5, 3, false, 1));
    // 拖拽来源页即使已离开视口邻域也要运行。
    assert!(should_compose_float_drag_page(1, 3, true, 1));
    assert!(!should_compose_float_drag_page(1, 3, false, 1));
}

// ===== scrimAlphaFor / floatBlurRadiusDp(FloatOccurrence.kt:296-300) =====

#[test]
fn scrim_alpha_switches_at_api_31() {
    assert_eq!(0.35f32.to_bits(), scrim_alpha_for(26).to_bits());
    assert_eq!(0.35f32.to_bits(), scrim_alpha_for(30).to_bits());
    assert_eq!(0.12f32.to_bits(), scrim_alpha_for(31).to_bits());
    assert_eq!(0.12f32.to_bits(), scrim_alpha_for(35).to_bits());
}

#[test]
fn blur_radius_only_while_lifted_and_not_dragging() {
    assert_eq!(
        20.0f32.to_bits(),
        float_blur_radius_dp(true, false).to_bits()
    );
    assert_eq!(0.0f32.to_bits(), float_blur_radius_dp(true, true).to_bits());
    assert_eq!(
        0.0f32.to_bits(),
        float_blur_radius_dp(false, false).to_bits()
    );
    assert_eq!(
        0.0f32.to_bits(),
        float_blur_radius_dp(false, true).to_bits()
    );
}

// ===== EdgePeek alpha/shrink/几何(EdgePeek.kt:72-103) =====

#[test]
fn peek_alpha_is_zero_before_entering_the_zone() {
    assert_eq!(
        0.0f32.to_bits(),
        float_edge_peek_alpha(0.0, false).to_bits()
    );
    assert_eq!(
        0.0f32.to_bits(),
        float_edge_peek_alpha(-0.5, true).to_bits()
    );
}

#[test]
fn peek_alpha_blocked_holds_fixed_low_opacity() {
    assert_eq!(
        0.35f32.to_bits(),
        float_edge_peek_alpha(0.2, true).to_bits()
    );
    assert_eq!(
        0.35f32.to_bits(),
        float_edge_peek_alpha(1.0, true).to_bits()
    );
    // 未 blocking 时 35% 之前恒透明。
    assert_eq!(
        0.0f32.to_bits(),
        float_edge_peek_alpha(0.2, false).to_bits()
    );
    assert_eq!(
        0.0f32.to_bits(),
        float_edge_peek_alpha(0.35, false).to_bits()
    );
}

#[test]
fn peek_alpha_grows_from_fade_start_to_one() {
    assert_eq!(
        1.0f32.to_bits(),
        float_edge_peek_alpha(1.0, false).to_bits()
    );
    assert_eq!(
        1.0f32.to_bits(),
        float_edge_peek_alpha(2.0, false).to_bits()
    );
    let mid = float_edge_peek_alpha(0.675, false);
    assert!(mid > 0.45 && mid < 0.55, "mid alpha = {mid}");
}

#[test]
fn peek_shrink_starts_at_110_percent_and_converges_to_one() {
    assert_eq!(
        FLOAT_PEEK_ENTER_SCALE.to_bits(),
        float_edge_peek_shrink(0.0, false).to_bits()
    );
    assert!((float_edge_peek_shrink(1.0, false) - 1.0).abs() < 1e-6);
    assert!((float_edge_peek_shrink(0.5, false) - 1.05).abs() < 1e-5);
    // 学期边界: 恒定 1.0, 不随进度生长。
    assert_eq!(
        1.0f32.to_bits(),
        float_edge_peek_shrink(0.0, true).to_bits()
    );
    assert_eq!(
        1.0f32.to_bits(),
        float_edge_peek_shrink(1.0, true).to_bits()
    );
}

#[test]
fn peek_geometry_scales_and_anchors_at_the_outer_edge() {
    assert_eq!(28.0f32.to_bits(), float_edge_peek_width_dp(0.5).to_bits());
    assert_eq!(112.0f32.to_bits(), float_edge_peek_width_dp(2.0).to_bits());
    assert_eq!(8.0f32.to_bits(), float_edge_peek_corner_dp(0.5).to_bits());
    assert_eq!(32.0f32.to_bits(), float_edge_peek_corner_dp(2.0).to_bits());
    // 左 peek 锚左缘 0, 右 peek 锚右缘 1。
    assert_eq!(0.0f32.to_bits(), float_edge_peek_origin_x(-1).to_bits());
    assert_eq!(1.0f32.to_bits(), float_edge_peek_origin_x(1).to_bits());
    assert_eq!(1.0f32.to_bits(), float_edge_peek_origin_x(0).to_bits());
}

// ===== CourseFloatState 状态契约(FloatOccurrence.kt:73-300) =====

#[test]
fn fresh_state_is_inactive_with_step_one() {
    let state = CourseFloatState::default();
    assert!(!state.active());
    assert_eq!(1, state.step());
    assert!(!state.span_changed());
    assert_eq!(1, state.week);
    assert_eq!(1, state.day);
    assert_eq!(1, state.origin_week);
    assert_eq!(1, state.drag_host_week);
}

#[test]
fn lift_snapshots_origin_and_clears_transient_drag_state() {
    let mut state = CourseFloatState {
        dragging: true,
        edge_dir: 1,
        edge_blocked: 1,
        peek_progress: 1.0,
        last_drag_dir_y: -1,
        drop_target: Some(
            sleepy_app::screens::schedule::float_drag::OccurrenceDropTarget {
                day_index: 2,
                start_node: 3,
                step: 2,
            },
        ),
        ..Default::default()
    };
    state.lift(
        c(9, 3, 4, 2),
        FloatLift {
            day: 3,
            week: 5,
            start_node: 4,
            end_node: 5,
            x: 120.0,
            y: 200.0,
            width: 40.0,
            height: 108.0,
            is_grey: true,
        },
    );
    assert!(state.active());
    assert!(!state.dragging);
    assert_eq!(2, state.step());
    assert!(!state.span_changed());
    assert_eq!(120.0f32.to_bits(), state.origin_x.to_bits());
    assert_eq!(200.0f32.to_bits(), state.origin_y.to_bits());
    assert_eq!(4, state.origin_start_node);
    assert_eq!(5, state.origin_end_node);
    assert_eq!(5, state.origin_week);
    assert_eq!(5, state.drag_host_week);
    assert_eq!(0, state.edge_dir);
    assert_eq!(0, state.edge_blocked);
    assert_eq!(0.0f32.to_bits(), state.peek_progress.to_bits());
    assert_eq!(0, state.last_drag_dir_y);
    assert!(state.drop_target.is_none());
    // 未拖拽: snap 与卡位一致。
    assert_eq!(120.0f32.to_bits(), state.snap_x.to_bits());
    assert_eq!(200.0f32.to_bits(), state.snap_y.to_bits());
    assert_eq!(108.0f32.to_bits(), state.snap_height.to_bits());
}

#[test]
fn span_changed_tracks_resize_against_lift_snapshot() {
    let mut state = lifted_state();
    assert!(!state.span_changed());
    state.end_node = 3;
    assert_eq!(3, state.step());
    assert!(state.span_changed());
    state.start_node = 2;
    state.end_node = 2;
    assert!(state.span_changed());
    state.start_node = 1;
    state.end_node = 2;
    assert!(!state.span_changed());
}

#[test]
fn dismiss_clears_lift_but_keeps_return_bookkeeping() {
    let mut state = lifted_state();
    state.dragging = true;
    state.edge_dir = -1;
    state.peek_progress = 0.5;
    state.drop_target = Some(
        sleepy_app::screens::schedule::float_drag::OccurrenceDropTarget {
            day_index: 0,
            start_node: 1,
            step: 1,
        },
    );
    let tick = state.return_tick;
    state.dismiss();
    assert!(!state.active());
    assert!(!state.dragging);
    assert_eq!(0, state.edge_dir);
    assert_eq!(0.0f32.to_bits(), state.peek_progress.to_bits());
    assert!(state.drop_target.is_none());
    assert_eq!(tick, state.return_tick);
    // 原位快照保留, 下一张卡 lift 时会重写。
    assert_eq!(1, state.origin_start_node);
}

#[test]
fn revert_span_restores_lift_snapshot_and_snap_projection() {
    let mut state = lifted_state();
    state.start_node = 2;
    state.end_node = 4;
    state.y = 300.0;
    state.height = 200.0;
    state.snap_y = 300.0;
    state.snap_height = 200.0;
    state.revert_span();
    assert_eq!(1, state.start_node);
    assert_eq!(2, state.end_node);
    assert_eq!(2, state.step());
    assert_eq!(0.0f32.to_bits(), state.y.to_bits());
    assert_eq!(108.0f32.to_bits(), state.height.to_bits());
    assert_eq!(0.0f32.to_bits(), state.snap_y.to_bits());
    assert_eq!(108.0f32.to_bits(), state.snap_height.to_bits());
    assert!(!state.span_changed());
}

#[test]
fn pending_resize_decision_follows_d_contract() {
    let state = CourseFloatState::default();
    assert_eq!(PendingResizeOutcome::Noop, state.pending_resize_outcome());
    let mut state = lifted_state();
    assert_eq!(
        PendingResizeOutcome::Dismiss,
        state.pending_resize_outcome()
    );
    state.end_node = 4;
    assert_eq!(
        PendingResizeOutcome::Submit {
            day: 2,
            node: 1,
            step: 4
        },
        state.pending_resize_outcome()
    );
}

#[test]
fn spring_float_back_clears_dragging_and_requests_return() {
    let mut state = lifted_state();
    state.dragging = true;
    state.last_drag_dir_y = 1;
    state.drop_target = Some(
        sleepy_app::screens::schedule::float_drag::OccurrenceDropTarget {
            day_index: 1,
            start_node: 1,
            step: 2,
        },
    );
    assert_eq!(0, state.return_tick);
    state.spring_float_back();
    assert!(!state.dragging);
    assert_eq!(0, state.last_drag_dir_y);
    assert!(state.drop_target.is_none());
    assert_eq!(1, state.return_tick);
    state.spring_float_back();
    assert_eq!(2, state.return_tick);
}

#[test]
fn drag_direction_records_only_beyond_half_pixel_threshold() {
    let mut state = lifted_state();
    record_drag_direction(&mut state, 0.5);
    assert_eq!(0, state.last_drag_dir_y);
    record_drag_direction(&mut state, 0.6);
    assert_eq!(1, state.last_drag_dir_y);
    record_drag_direction(&mut state, -0.5);
    assert_eq!(1, state.last_drag_dir_y);
    record_drag_direction(&mut state, -0.6);
    assert_eq!(-1, state.last_drag_dir_y);
    record_drag_direction(&mut state, 0.0);
    assert_eq!(-1, state.last_drag_dir_y);
}

// ===== popupBounds 并集/半开区间命中 =====

#[test]
fn popup_bounds_union_is_reduced_bounding_box() {
    let mut state = lifted_state();
    assert!(state.popup_bounds().is_none());
    state.popup_row_bounds = Some(FloatRect::new(0.0, 0.0, 10.0, 10.0));
    state.popup_edit_bounds = Some(FloatRect::new(0.0, 20.0, 10.0, 30.0));
    state.popup_delete_bounds = Some(FloatRect::new(0.0, 40.0, 10.0, 50.0));
    let union = state.popup_bounds().unwrap();
    assert_eq!(0.0f32.to_bits(), union.left.to_bits());
    assert_eq!(0.0f32.to_bits(), union.top.to_bits());
    assert_eq!(10.0f32.to_bits(), union.right.to_bits());
    assert_eq!(50.0f32.to_bits(), union.bottom.to_bits());
    assert_eq!(3, state.popup_bounds_list().len());
}

#[test]
fn rect_contains_is_half_open_on_right_and_bottom() {
    let rect = FloatRect::new(0.0, 0.0, 10.0, 10.0);
    assert!(rect.contains(0.0, 0.0));
    assert!(rect.contains(9.999, 9.999));
    assert!(!rect.contains(10.0, 5.0));
    assert!(!rect.contains(5.0, 10.0));
    assert!(!rect.contains(-0.001, 5.0));
}

#[test]
fn clear_popup_bounds_removes_all_slots() {
    let mut state = lifted_state();
    state.popup_row_bounds = Some(FloatRect::new(0.0, 0.0, 1.0, 1.0));
    state.clear_popup_bounds();
    assert!(state.popup_bounds_list().is_empty());
    assert!(state.popup_bounds().is_none());
}

// ===== 浮起几何 liftCourse(CourseTableView.kt:681-703) =====

#[test]
fn lift_placement_uses_column_rhythm_and_full_slot_height() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    let placement = float_lift_placement(2, 3, 2, &ctx);
    // x = timeW + gapW + (colW + gapW) × dayIdx = 0 + 0 + 40×2
    assert_eq!(80.0f32.to_bits(), placement.x.to_bits());
    // y = yOfRows(3) = 56×3
    assert_eq!(168.0f32.to_bits(), placement.y.to_bits());
    assert_eq!(40.0f32.to_bits(), placement.width.to_bits());
    // naturalSpan(5)-naturalSpan(3) = 2 → 2×56-4
    assert_eq!(108.0f32.to_bits(), placement.height.to_bits());
}

// ===== projectFloatDrop(CourseTableView.kt:714-737) =====

fn dragging_state(day: i32, start: i32, step: i32, x: f32, y: f32) -> CourseFloatState {
    let mut state = CourseFloatState::default();
    state.lift(
        c(1, day, start, step),
        FloatLift {
            day,
            week: 1,
            start_node: start,
            end_node: start + step - 1,
            x,
            y,
            width: 40.0,
            height: 56.0 * step as f32 - 4.0,
            is_grey: false,
        },
    );
    state.dragging = true;
    // 起拖锚固定在中心 120(模拟从第 3 列起拖), 位移超 slop 后边缘判据才生效。
    state.drag_origin_cx = 120.0;
    state
}

#[test]
fn projection_picks_column_from_center_ratio() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    // center=120 → ratio=3.0 → 当周第 4 列(下标 3)。
    let state = dragging_state(1, 1, 1, 100.0, 0.0);
    let drop = project_float_drop(&state, &ctx).unwrap();
    assert_eq!(3, drop.day_index);
    assert_eq!(1, drop.start_node);
    assert_eq!(1, drop.step);
}

#[test]
fn projection_snaps_start_node_to_nearest_row_top() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    // y=112 正对第 3 行(下标 2, node=3)。
    let state = dragging_state(1, 1, 1, 100.0, 112.0);
    assert_eq!(3, project_float_drop(&state, &ctx).unwrap().start_node);
}

#[test]
fn projection_tie_picks_first_visible_node_in_order() {
    // 可见行 [1,3] → 行顶 0 与 56; y=28 等距 → minByOrNull 取先出现者(node=1)。
    let fixture = Fixture::new(&[1, 2, 3], &[1, 3]);
    let ctx = fixture.ctx();
    let mut state = dragging_state(1, 1, 1, 40.0, 0.0);
    state.y = 28.0;
    let drop = project_float_drop(&state, &ctx).unwrap();
    assert_eq!(1, drop.start_node);
}

#[test]
fn projection_rejects_edge_zone_instead_of_snapping_to_sunday() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    // 中心 355 → 右缘触发区 → null(卡留指下, 不吸附周日列)。
    let state = dragging_state(1, 1, 1, 335.0, 0.0);
    assert!(project_float_drop(&state, &ctx).is_none());
}

#[test]
fn projection_rejects_out_of_band_center_even_without_edge_direction() {
    let fixture = standard_fixture();
    // 中心落在时间列内(ratio<0)但不压外壳缘: timeW=30, center=20 → dir=0。
    let ctx = FloatGridContext {
        time_w: 30.0,
        ..fixture.ctx()
    };
    let mut state = dragging_state(1, 1, 1, 0.0, 0.0);
    state.drag_origin_cx = 20.0;
    assert!(project_float_drop(&state, &ctx).is_none());
    // 中心越过末列(ratio>=dayCount): 3 天列, center=140 → ratio 3.5 >= 3, dir=0。
    let fixture3 = Fixture::new(&[1, 2, 3], &[1, 2, 3]);
    let ctx3 = fixture3.ctx();
    let state3 = dragging_state(1, 1, 1, 120.0, 0.0);
    assert!(project_float_drop(&state3, &ctx3).is_none());
}

#[test]
fn projection_rejects_span_running_past_last_visible_node() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    let state = dragging_state(1, 12, 2, 100.0, 616.0);
    assert!(project_float_drop(&state, &ctx).is_none());
}

// ===== applyFloatSnap(:738-760) =====

#[test]
fn snap_uses_column_rhythm_and_long_break_height() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    let mut state = dragging_state(1, 1, 2, 100.0, 112.0);
    let drop = apply_float_snap(&mut state, &ctx).unwrap();
    assert_eq!(3, drop.start_node);
    assert_eq!(120.0f32.to_bits(), state.snap_x.to_bits());
    assert_eq!(112.0f32.to_bits(), state.snap_y.to_bits());
    // span 2 → natural 112 - gap 4
    assert_eq!(108.0f32.to_bits(), state.snap_height.to_bits());
}

#[test]
fn snap_falls_back_to_follow_position_when_projection_is_illegal() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    let mut state = dragging_state(1, 1, 1, 335.0, 200.0);
    assert!(apply_float_snap(&mut state, &ctx).is_none());
    assert!(state.drop_target.is_none());
    assert_eq!(335.0f32.to_bits(), state.snap_x.to_bits());
    assert_eq!(200.0f32.to_bits(), state.snap_y.to_bits());
    assert_eq!(52.0f32.to_bits(), state.snap_height.to_bits());
}

// ===== commitFloatDrop(:790-843) =====

#[test]
fn commit_noop_unless_dragging_and_lifted() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    let mut state = CourseFloatState::default();
    assert_eq!(
        FloatCommitDecision::Noop,
        commit_float_drop(&mut state, &ctx)
    );
    let mut state = lifted_state();
    assert_eq!(
        FloatCommitDecision::Noop,
        commit_float_drop(&mut state, &ctx)
    );
}

#[test]
fn commit_at_origin_position_dismisses_immediately() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    let mut state = lifted_state();
    state.dragging = true;
    // 原位 = 第 2 列(index 1): x=40, 中心 60 → ratio 1.5 → dayIndex 1 → day 2。
    state.drag_origin_cx = 60.0;
    state.x = 40.0;
    state.y = 0.0;
    assert_eq!(
        FloatCommitDecision::Dismiss,
        commit_float_drop(&mut state, &ctx)
    );
}

#[test]
fn commit_on_new_column_submits_move_with_mapped_day() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    let mut state = lifted_state();
    state.dragging = true;
    state.drag_origin_cx = 100.0;
    state.x = 100.0; // 中心 120 → 列 3 → day 4
    state.y = 0.0;
    assert_eq!(
        FloatCommitDecision::Submit {
            day_index: 3,
            day: 4,
            start_node: 1,
            step: 2
        },
        commit_float_drop(&mut state, &ctx)
    );
    // Submit 前调用方负责收拖拽并钉到 snap 位。
    state.begin_move_submit();
    assert!(!state.dragging);
    assert_eq!(0, state.edge_dir);
    assert_eq!(0, state.edge_blocked);
    assert_eq!(0.0f32.to_bits(), state.peek_progress.to_bits());
    assert_eq!(0, state.last_drag_dir_y);
    assert_eq!(120.0f32.to_bits(), state.x.to_bits());
    assert_eq!(0.0f32.to_bits(), state.y.to_bits());
}

#[test]
fn commit_clamps_horizontal_overflow_to_last_column() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    let mut state = lifted_state();
    state.dragging = true;
    state.drag_origin_cx = 100.0;
    state.x = 400.0; // 中心 420 → 出界, 但松手必须落末列而不是静默弹回
    state.y = 0.0;
    assert_eq!(
        FloatCommitDecision::Submit {
            day_index: 6,
            day: 7,
            start_node: 1,
            step: 2
        },
        commit_float_drop(&mut state, &ctx)
    );
}

#[test]
fn commit_vertical_out_of_grid_springs_back() {
    let fixture = standard_fixture();
    let ctx = fixture.ctx();
    let mut state = lifted_state();
    state.dragging = true;
    state.drag_origin_cx = 100.0;
    state.x = 100.0;
    state.y = 10_000.0;
    assert_eq!(
        FloatCommitDecision::SpringBack,
        commit_float_drop(&mut state, &ctx)
    );
}

// ===== 边缘驻留(EdgePeek 循环 :857-908) =====

#[test]
fn dwell_accumulates_and_flips_only_after_full_500ms() {
    let mut state = lifted_state();
    state.dragging = true;
    let mut dwell = EdgeDwell::default();
    for i in 1..=9 {
        assert_eq!(None, edge_dwell_step(&mut state, &mut dwell, 1, 16));
        assert_eq!((i * 50) as u64, dwell.elapsed);
        assert_eq!((i as f32 * 50.0 / 500.0), state.peek_progress);
        assert_eq!(1, state.week);
    }
    assert_eq!(Some(1), edge_dwell_step(&mut state, &mut dwell, 1, 16));
    assert_eq!(2, state.week);
    assert!(state.chip_pending);
    assert_eq!(0, dwell.elapsed);
    assert_eq!(0, dwell.held);
    assert_eq!(0.0f32.to_bits(), state.peek_progress.to_bits());
}

#[test]
fn holding_the_edge_flips_one_page_per_full_dwell_in_both_directions() {
    let mut state = lifted_state();
    state.dragging = true;
    let mut dwell = EdgeDwell::default();
    let mut flips = Vec::new();
    for _ in 0..40 {
        if let Some(dir) = edge_dwell_step(&mut state, &mut dwell, 1, 16) {
            flips.push(dir);
        }
    }
    assert_eq!(vec![1, 1, 1, 1], flips);
    assert_eq!(5, state.week);

    // 方向切到左缘: 驻留从头计, 每满 500ms 退一周。
    let mut flips = Vec::new();
    for _ in 0..40 {
        if let Some(dir) = edge_dwell_step(&mut state, &mut dwell, -1, 16) {
            flips.push(dir);
        }
    }
    assert_eq!(vec![-1, -1, -1, -1], flips);
    assert_eq!(1, state.week);
}

#[test]
fn semester_head_blocks_left_flip_and_shows_static_peek() {
    let mut state = lifted_state();
    state.dragging = true;
    state.week = 1;
    let mut dwell = EdgeDwell::default();
    for _ in 0..20 {
        assert_eq!(None, edge_dwell_step(&mut state, &mut dwell, -1, 16));
    }
    assert_eq!(1, state.week);
    assert_eq!(-1, state.edge_blocked);
    assert_eq!(1.0f32.to_bits(), state.peek_progress.to_bits());
    assert_eq!(0, dwell.elapsed);
    assert!(!state.chip_pending);
}

#[test]
fn semester_tail_blocks_forward_flip() {
    let mut state = lifted_state();
    state.dragging = true;
    state.week = 16;
    let mut dwell = EdgeDwell::default();
    for _ in 0..20 {
        assert_eq!(None, edge_dwell_step(&mut state, &mut dwell, 1, 16));
    }
    assert_eq!(16, state.week);
    assert_eq!(1, state.edge_blocked);
    assert_eq!(1.0f32.to_bits(), state.peek_progress.to_bits());
}

#[test]
fn leaving_the_edge_stops_the_clock_and_clears_the_peek() {
    let mut state = lifted_state();
    state.dragging = true;
    let mut dwell = EdgeDwell::default();
    for _ in 0..3 {
        edge_dwell_step(&mut state, &mut dwell, 1, 16);
    }
    assert_eq!(150, dwell.elapsed);
    assert_eq!(None, edge_dwell_step(&mut state, &mut dwell, 0, 16));
    assert_eq!(0, dwell.elapsed);
    assert_eq!(0, state.edge_dir);
    assert_eq!(0, state.edge_blocked);
    assert_eq!(0.0f32.to_bits(), state.peek_progress.to_bits());
    // 再压缘: 重新计满整驻留才翻。
    for _ in 0..9 {
        assert_eq!(None, edge_dwell_step(&mut state, &mut dwell, 1, 16));
    }
    assert_eq!(1, state.week);
}

#[test]
fn direction_change_restarts_dwell_for_the_new_edge() {
    let mut state = lifted_state();
    state.dragging = true;
    // 从第 5 周起: 左缘不触学期头, 换向计时不被边界分支吞掉。
    state.week = 5;
    let mut dwell = EdgeDwell::default();
    for _ in 0..4 {
        edge_dwell_step(&mut state, &mut dwell, 1, 16);
    }
    assert_eq!(200, dwell.elapsed);
    assert_eq!(None, edge_dwell_step(&mut state, &mut dwell, -1, 16));
    assert_eq!(50, dwell.elapsed);
    assert_eq!(-1, state.edge_dir);
    assert_eq!((50.0f32 / 500.0), state.peek_progress);
}

#[test]
fn edge_paging_without_dragging_or_without_week_range_stays_idle() {
    let mut state = lifted_state();
    state.edge_dir = 1;
    state.edge_blocked = 1;
    state.peek_progress = 0.7;
    let dwell = EdgeDwell::default();
    // floatMaxWeek<=0 或非拖拽: 调用方直接清场, 不启动计时。
    state.stop_edge_paging();
    assert_eq!(0, state.edge_dir);
    assert_eq!(0, state.edge_blocked);
    assert_eq!(0.0f32.to_bits(), state.peek_progress.to_bits());
    assert_eq!(0, dwell.elapsed);
}

// ===== 纵向自动滚动(:910-990) =====

fn scroll_state(y: f32, height: f32, last_dir: i32) -> CourseFloatState {
    let mut state = lifted_state();
    state.dragging = true;
    state.y = y;
    state.height = height;
    state.last_drag_dir_y = last_dir;
    state
}

#[test]
fn vertical_scroll_down_uses_overflow_ratio_speed() {
    let viewport = FloatScrollViewport {
        max_height: 400.0,
        head_h: 0.0,
        gap_h: 0.0,
        cur_scroll: 0.0,
        max_scroll: 500.0,
    };
    // bottomThreshold=352; 卡底 356 → 溢出 4; edgeZone=48 → ratio 4/48。
    let state = scroll_state(220.0, 136.0, 0);
    let decision = float_scroll_decision(&state, &viewport);
    assert_eq!(1, decision.dir);
    assert!((decision.step_dp - (3.0 + 11.0 * 4.0 / 48.0)).abs() < 1e-6);
}

#[test]
fn vertical_scroll_up_when_card_crosses_top_threshold() {
    let viewport = FloatScrollViewport {
        max_height: 400.0,
        head_h: 0.0,
        gap_h: 0.0,
        cur_scroll: 120.0,
        max_scroll: 500.0,
    };
    // cardTop = y - curScroll = -100-120 = -220 → topThreshold 48 → 溢出 268 → ratio 1。
    let state = scroll_state(-100.0, 50.0, 0);
    let decision = float_scroll_decision(&state, &viewport);
    assert_eq!(-1, decision.dir);
    assert_eq!(14.0f32.to_bits(), decision.step_dp.to_bits());
}

#[test]
fn vertical_scroll_accelerates_to_max_step_with_deep_overflow() {
    let viewport = FloatScrollViewport {
        max_height: 400.0,
        head_h: 0.0,
        gap_h: 0.0,
        cur_scroll: 0.0,
        max_scroll: 500.0,
    };
    let state = scroll_state(500.0, 100.0, 0);
    let decision = float_scroll_decision(&state, &viewport);
    assert_eq!(1, decision.dir);
    assert_eq!(14.0f32.to_bits(), decision.step_dp.to_bits());
}

#[test]
fn dual_edge_arbitration_prefers_gesture_direction_then_deeper_overflow() {
    // max_height=120 → edgeZone=min(48,40)=40; topThreshold=40, bottomThreshold=80。
    // cur_scroll=100 保证向上分支不被滚动上边界拦掉; cardTop=y-100。
    let viewport = FloatScrollViewport {
        max_height: 120.0,
        head_h: 0.0,
        gap_h: 0.0,
        cur_scroll: 100.0,
        max_scroll: 500.0,
    };
    // 对称同时触边: cardTop=30 → top=10; cardBottom=90 → bottom=10。
    let down = float_scroll_decision(&scroll_state(130.0, 60.0, 1), &viewport);
    assert_eq!(1, down.dir);
    let up = float_scroll_decision(&scroll_state(130.0, 60.0, -1), &viewport);
    assert_eq!(-1, up.dir);
    let still = float_scroll_decision(&scroll_state(130.0, 60.0, 0), &viewport);
    assert_eq!(0, still.dir);
    // 溢出更深一侧(双触): cardTop=35 → top=5, bottom=25 → 向下。
    let deeper_bottom = float_scroll_decision(&scroll_state(135.0, 70.0, 0), &viewport);
    assert_eq!(1, deeper_bottom.dir);
    // cardTop=20 → top=20, bottom=10 → 向上。
    let deeper_top = float_scroll_decision(&scroll_state(120.0, 70.0, 0), &viewport);
    assert_eq!(-1, deeper_top.dir);
}

#[test]
fn vertical_scroll_stops_at_scroll_boundaries() {
    let top = FloatScrollViewport {
        max_height: 400.0,
        head_h: 0.0,
        gap_h: 0.0,
        cur_scroll: 0.0,
        max_scroll: 500.0,
    };
    assert_eq!(
        0,
        float_scroll_decision(&scroll_state(-100.0, 50.0, 0), &top).dir
    );
    let bottom = FloatScrollViewport {
        max_height: 400.0,
        head_h: 0.0,
        gap_h: 0.0,
        cur_scroll: 500.0,
        max_scroll: 500.0,
    };
    // cardTop=900-500=400(不触顶), cardBottom=500 → bottom 溢出 148, 但已到滚动底。
    assert_eq!(
        0,
        float_scroll_decision(&scroll_state(900.0, 100.0, 0), &bottom).dir
    );
}

// ===== dragDimmed 置灰判定(:1314-1317) =====

#[test]
fn drag_dimmed_only_marks_the_original_placeholder_cell() {
    let state = lifted_state();
    let mut dragging = state.clone();
    dragging.dragging = true;
    let original = c(7, 2, 1, 2);
    assert!(drag_dimmed(&dragging, 1, &original));
    // 非拖拽期不置灰。
    assert!(!drag_dimmed(&state, 1, &original));
    // 翻到别的周: 目标页同 id/同日/同节次的周复课绝不置灰。
    assert!(!drag_dimmed(&dragging, 2, &original));
    // 同周但不同课。
    assert!(!drag_dimmed(&dragging, 1, &c(8, 2, 1, 2)));
    // 同日不同节次。
    assert!(!drag_dimmed(&dragging, 1, &c(7, 2, 3, 2)));
    // 同日起点但跨度不同(浮卡被拉伸) → 原占位判定仍按 originEndNode。
    assert!(!drag_dimmed(&dragging, 1, &c(7, 2, 1, 3)));
}

// ===== DragDimTarget(SchedulePageEnv 置灰目标身份, 从 CourseFloatState
// 摘出的值拷贝, 供渲染侧按课程身份比对) =====

#[test]
fn drag_dim_target_mirrors_drag_dimmed_identity_rule() {
    let state = lifted_state();
    let mut dragging = state.clone();
    dragging.dragging = true;
    let original = c(7, 2, 1, 2);
    let target = DragDimTarget::from_float_state(&dragging, 1).expect("拖拽中+起拖周应有置灰目标");
    assert!(target.matches(&original));
    assert!(!target.matches(&c(8, 2, 1, 2)));
    // 非拖拽期无置灰目标。
    assert!(DragDimTarget::from_float_state(&state, 1).is_none());
    // 翻到别的周无置灰目标。
    assert!(DragDimTarget::from_float_state(&dragging, 2).is_none());
}

// ===== 末列浮框竖排(FloatMenuEdgeColumnTest) =====

#[test]
fn menu_stacks_only_on_the_last_visible_column() {
    let days = [1, 2, 3, 4, 5, 6, 7];
    assert_eq!(FloatMenuLayout::Row, float_menu_layout(Some(1), &days));
    assert_eq!(FloatMenuLayout::Row, float_menu_layout(Some(6), &days));
    assert_eq!(FloatMenuLayout::Stacked, float_menu_layout(Some(7), &days));
    assert_eq!(FloatMenuLayout::Row, float_menu_layout(None, &days));
    // 单日课表: 唯一列就是最右列。
    assert_eq!(FloatMenuLayout::Stacked, float_menu_layout(Some(4), &[4]));
}

// ===== 浮框命中矩形并集与关闭空白判定接缝 =====

#[test]
fn popup_slots_keep_row_stack_and_vertical_order() {
    let mut state = lifted_state();
    state.popup_row_bounds = Some(FloatRect::new(10.0, 0.0, 30.0, 40.0));
    let slots = state.popup_bounds_list();
    assert_eq!(1, slots.len());
    state.popup_edit_bounds = Some(FloatRect::new(10.0, -40.0, 30.0, -4.0));
    state.popup_delete_bounds = Some(FloatRect::new(10.0, 44.0, 30.0, 80.0));
    let union = state.popup_bounds().unwrap();
    assert_eq!((-40.0f32).to_bits(), union.top.to_bits());
    assert_eq!(80.0f32.to_bits(), union.bottom.to_bits());
    // 空白判定: 卡矩形与任一 popup 槽命中都算「落在浮层上」。
    state.card_bounds = Some(FloatRect::new(0.0, 0.0, 40.0, 100.0));
    assert!(state.card_bounds.unwrap().contains(10.0, 10.0));
    assert!(slots_hit(&state, FloatRect::new(5.0, 5.0, 6.0, 6.0)));
}

fn slots_hit(state: &CourseFloatState, point: FloatRect) -> bool {
    state
        .card_bounds
        .map(|r| r.contains(point.left, point.top))
        .unwrap_or(false)
        || state
            .popup_bounds_list()
            .iter()
            .any(|r| r.contains(point.left, point.top))
}
// ===== 修复轮1 F1: 归位动画取消键(FloatOccurrence.kt:215-235/:259 + CourseTableView.kt:653-658) =====
// 基线靠 lift 归零 returnTick 重启 LaunchedEffect 取消旧归位协程; 纯逻辑接缝以
// 单调动画代次键 return_animation_gen 表达取消: 归位中同 id 重 lift, 旧协程写回必须被拒。

#[test]
fn relift_same_course_during_return_voids_the_old_return_animation() {
    let mut state = lifted_state();
    state.dragging = true;
    state.spring_float_back();
    let launch = state.return_animation_launch().expect("归位请求已发出");
    assert!(state.return_animation_admits(&launch));
    // 归位途中同 id 重 lift: returnTick 归零 + 代次递增, 旧协程作废。
    let gen_before = state.return_animation_gen;
    state.lift(
        c(7, 2, 1, 2),
        FloatLift {
            day: 2,
            week: 1,
            start_node: 1,
            end_node: 2,
            x: 140.0,
            y: 20.0,
            width: 40.0,
            height: 108.0,
            is_grey: false,
        },
    );
    assert_eq!(0, state.return_tick);
    assert!(state.return_animation_gen > gen_before);
    assert!(state.return_animation_launch().is_none());
    assert!(!state.return_animation_admits(&launch));
}

#[test]
fn animation_generation_survives_the_one_zero_one_tick_collision() {
    // tick 序列 1→0→1: 仅比 tick 会误放行旧协程, 代次键必须仍然拒绝。
    let mut state = lifted_state();
    state.spring_float_back();
    let stale = state.return_animation_launch().unwrap();
    assert_eq!(1, stale.return_tick);
    state.lift(
        c(7, 2, 1, 2),
        FloatLift {
            day: 2,
            week: 1,
            start_node: 1,
            end_node: 2,
            x: 100.0,
            y: 0.0,
            width: 40.0,
            height: 108.0,
            is_grey: false,
        },
    );
    state.spring_float_back();
    assert_eq!(1, state.return_tick);
    assert_eq!(stale.return_tick, state.return_tick);
    assert!(!state.return_animation_admits(&stale));
    let fresh = state.return_animation_launch().unwrap();
    assert!(state.return_animation_admits(&fresh));
}

#[test]
fn relift_different_course_voids_return_by_identity_and_generation() {
    let mut state = lifted_state();
    state.spring_float_back();
    let launch = state.return_animation_launch().unwrap();
    state.lift(
        c(8, 3, 3, 1),
        FloatLift {
            day: 3,
            week: 1,
            start_node: 3,
            end_node: 3,
            x: 80.0,
            y: 112.0,
            width: 40.0,
            height: 52.0,
            is_grey: false,
        },
    );
    state.spring_float_back();
    assert!(!state.return_animation_admits(&launch));
}

#[test]
fn dragging_blocks_return_animation_writes() {
    let mut state = lifted_state();
    state.spring_float_back();
    let launch = state.return_animation_launch().unwrap();
    state.dragging = true;
    assert!(!state.return_animation_admits(&launch));
    state.dragging = false;
    assert!(state.return_animation_admits(&launch));
}

#[test]
fn dismiss_voids_inflight_return_animation() {
    let mut state = lifted_state();
    state.spring_float_back();
    let launch = state.return_animation_launch().unwrap();
    state.dismiss();
    assert!(!state.return_animation_admits(&launch));
    assert!(state.return_animation_launch().is_none());
}

#[test]
fn generation_is_monotonic_across_lift_spring_and_dismiss() {
    let mut state = lifted_state();
    let g0 = state.return_animation_gen;
    state.spring_float_back();
    let g1 = state.return_animation_gen;
    state.dismiss();
    let g2 = state.return_animation_gen;
    state.lift(
        c(7, 2, 1, 2),
        FloatLift {
            day: 2,
            week: 1,
            start_node: 1,
            end_node: 2,
            x: 100.0,
            y: 0.0,
            width: 40.0,
            height: 108.0,
            is_grey: false,
        },
    );
    let g3 = state.return_animation_gen;
    assert!(g1 > g0 && g2 > g1 && g3 > g2);
}

#[test]
fn no_launch_without_pending_return_or_active_course() {
    let state = CourseFloatState::default();
    assert!(state.return_animation_launch().is_none());
    let mut state = lifted_state();
    assert!(state.return_animation_launch().is_none());
    state.spring_float_back();
    let launch = state.return_animation_launch().unwrap();
    assert_eq!(1, launch.return_tick);
    assert_eq!(7, launch.course_id);
}

// ===== G07-059 浮起遮罩接线: float_scrim_visible 显隐判据 =====

#[test]
fn scrim_visible_when_active_not_dragging_same_week() {
    let state = lifted_state();
    assert!(!state.dragging);
    assert_eq!(state.week, 1);
    assert!(float_scrim_visible(&state, 1));
}

#[test]
fn scrim_hidden_while_dragging() {
    let mut state = lifted_state();
    state.dragging = true;
    assert!(!float_scrim_visible(&state, state.week));
}

#[test]
fn scrim_hidden_on_other_week_page() {
    let state = lifted_state();
    assert!(!float_scrim_visible(&state, state.week + 1));
}

#[test]
fn scrim_hidden_when_not_active() {
    let state = CourseFloatState::default();
    assert!(!state.active());
    assert!(!float_scrim_visible(&state, state.week));
}
