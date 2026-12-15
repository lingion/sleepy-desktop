//! render-1 义务1: 归位动画作用域取消状态机(LaunchedEffect 等价物)。
//! 契约真源: screens-1 报告 §7 — 以 launch 凭据变化作为动画作用域取消键;
//! 逐帧写回 x/y/snap 前必须过 return_animation_admits, 拒绝即静默丢弃该帧;
//! 不得只比 id+dragging, 也不得只比 return_tick 数值。
//! tick 序列 1→0→1 碰撞: 仅比 tick 会误放行, 代次键仍拒绝。

use sleepy_app::render::return_scope::ReturnAnimationScope;
use sleepy_app::screens::schedule::float_drag::{
    CourseFloatState, FloatLift, ReturnAnimationLaunch,
};
use sleepy_core::model::Course;

fn course(id: i64) -> Course {
    Course {
        id,
        course_name: format!("课{id}"),
        ..Default::default()
    }
}

fn lift() -> FloatLift {
    FloatLift {
        day: 1,
        week: 1,
        start_node: 1,
        end_node: 2,
        x: 100.0,
        y: 200.0,
        width: 60.0,
        height: 120.0,
        is_grey: false,
    }
}

#[test]
fn no_launch_no_active_scope() {
    let mut state = CourseFloatState::default();
    let mut scope = ReturnAnimationScope::default();
    scope.sync(&state);
    assert!(scope.active_launch().is_none());
}

#[test]
fn spring_back_launches_scope_with_credentials() {
    let mut state = CourseFloatState::default();
    state.lift(course(7), lift());
    state.spring_float_back();
    let mut scope = ReturnAnimationScope::default();
    scope.sync(&state);
    let active = scope.active_launch().expect("spring back 必须启动作用域");
    assert_eq!(active.course_id, 7);
    assert_eq!(active.return_tick, 1);
    assert_eq!(active.generation, state.return_animation_gen);
}

#[test]
fn frame_write_requires_admits_and_lands_values() {
    let mut state = CourseFloatState::default();
    state.lift(course(7), lift());
    state.dragging = true;
    state.x = 300.0;
    state.y = 400.0;
    state.spring_float_back();
    let mut scope = ReturnAnimationScope::default();
    scope.sync(&state);
    let launch = *scope.active_launch().unwrap();
    // 拖拽中拒绝写回, 值不动。
    state.dragging = true;
    assert!(!scope.try_write_frame(&mut state, &launch, 150.0, 250.0, 120.0));
    assert_eq!(state.x, 300.0);
    // 松手后放行, 写回吸附目标。
    state.dragging = false;
    assert!(scope.try_write_frame(&mut state, &launch, 150.0, 250.0, 120.0));
    assert_eq!(state.x, 150.0);
    assert_eq!(state.y, 250.0);
    assert_eq!(state.height, 120.0);
}

#[test]
fn relift_cancels_old_scope_even_with_same_course_id() {
    let mut state = CourseFloatState::default();
    state.lift(course(7), lift());
    state.spring_float_back();
    let mut scope = ReturnAnimationScope::default();
    scope.sync(&state);
    let old = *scope.active_launch().unwrap();
    // 归位中同 id 重 lift: 旧作用域必须取消。
    state.lift(course(7), lift());
    scope.sync(&state);
    assert!(
        scope.active_launch().is_none(),
        "lift 后不得残留旧动画作用域"
    );
    assert!(!scope.try_write_frame(&mut state, &old, 1.0, 2.0, 3.0));
}

#[test]
fn dismiss_cancels_scope() {
    let mut state = CourseFloatState::default();
    state.lift(course(7), lift());
    state.spring_float_back();
    let mut scope = ReturnAnimationScope::default();
    scope.sync(&state);
    let old = *scope.active_launch().unwrap();
    state.dismiss();
    scope.sync(&state);
    assert!(scope.active_launch().is_none());
    assert!(!scope.try_write_frame(&mut state, &old, 1.0, 2.0, 3.0));
}

#[test]
fn new_spring_supersedes_in_flight_scope() {
    let mut state = CourseFloatState::default();
    state.lift(course(7), lift());
    state.spring_float_back();
    let mut scope = ReturnAnimationScope::default();
    scope.sync(&state);
    let old = *scope.active_launch().unwrap();
    // 旧动画在途时再次 spring: 新凭据取代, 旧帧被拒。
    state.spring_float_back();
    scope.sync(&state);
    let fresh = scope.active_launch().copied().expect("新作用域");
    assert_ne!(fresh.generation, old.generation);
    assert_eq!(fresh.return_tick, 2);
    assert!(!scope.try_write_frame(&mut state, &old, 1.0, 2.0, 3.0));
    assert!(scope.try_write_frame(&mut state, &fresh, 1.0, 2.0, 3.0));
}

#[test]
fn tick_collision_one_zero_one_still_rejected_by_generation() {
    let mut state = CourseFloatState::default();
    state.lift(course(7), lift());
    state.spring_float_back(); // tick=1 gen=2
    let mut scope = ReturnAnimationScope::default();
    scope.sync(&state);
    let old = *scope.active_launch().unwrap();
    // lift 归零 tick(gen=3), 再 spring 回 tick=1(gen=4): tick 数值碰撞。
    state.lift(course(7), lift());
    state.spring_float_back();
    scope.sync(&state);
    let fresh = scope.active_launch().copied().unwrap();
    assert_eq!(old.return_tick, fresh.return_tick);
    assert_eq!(old.course_id, fresh.course_id);
    assert_ne!(old.generation, fresh.generation);
    let x_before = state.x;
    assert!(!scope.try_write_frame(&mut state, &old, 999.0, 999.0, 999.0));
    assert_eq!(state.x, x_before);
    assert!(scope.try_write_frame(&mut state, &fresh, 1.0, 2.0, 3.0));
}

#[test]
fn stale_launch_argument_is_dropped_silently() {
    let mut state = CourseFloatState::default();
    state.lift(course(7), lift());
    state.spring_float_back();
    let mut scope = ReturnAnimationScope::default();
    scope.sync(&state);
    let forged = ReturnAnimationLaunch {
        generation: 999,
        return_tick: 1,
        course_id: 7,
    };
    assert!(!scope.try_write_frame(&mut state, &forged, 1.0, 2.0, 3.0));
}

#[test]
fn completion_at_target_snaps_and_closes_scope() {
    let mut state = CourseFloatState::default();
    state.lift(course(7), lift());
    state.spring_float_back();
    let mut scope = ReturnAnimationScope::default();
    scope.sync(&state);
    let launch = *scope.active_launch().unwrap();
    // 动画播完: progress=1 落回原位并关闭作用域。
    scope.complete(&mut state, &launch);
    assert_eq!(state.x, state.origin_x);
    assert_eq!(state.y, state.origin_y);
    assert_eq!(state.height, state.origin_height);
    assert!(scope.active_launch().is_none());
}
