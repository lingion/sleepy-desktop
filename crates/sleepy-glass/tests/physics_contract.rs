//! 弹簧/jelly 物理契约锁(对安卓 v1.1.0 基线 b356e2349)。
//!
//! 移植源测试:
//! - app/src/test/.../liquidglass/LiquidGlassPhysicsTest.kt(8 用例逐条)
//! - libraries/.../androidHostTest/.../BackdropAppearanceHysteresisTest.kt(4 用例逐条)
//! - GlassDockMotionTest.kt 的 dragRetargetsConsumeTheirFrameTimeWithoutRestartingTheOrigin
//!   中与 SpringState 有关的不变量(重定目标不清零时间轴、值/速度连续)。
//!
//! 锁的不变量: 解析解轨迹与安卓期望值一致;弹簧预设常数逐值;
//! 滞回阈值 223.5/255 与 153.5/255 的边界语义(enterLight 严格小于才翻亮,
//! enterDark 小于等于即翻暗);非法样本保持历史。

use sleepy_glass::physics::{
    self, dock, BackdropAppearanceHysteresis, SpringDescription, SpringSimulation, SpringState,
    ENTER_DARK_LUMA, ENTER_LIGHT_LUMA,
};

fn close(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "actual={actual} expected={expected} tol={tol}"
    );
}

fn close_f32(actual: f32, expected: f32, tol: f32) {
    assert!(
        (actual - expected).abs() <= tol,
        "actual={actual} expected={expected} tol={tol}"
    );
}

// ---------------------------------------------------------------------
// LiquidGlassPhysicsTest.kt 逐条移植
// ---------------------------------------------------------------------

#[test]
fn spring_description_with_duration_and_bounce_critically_damped() {
    // LiquidGlassPhysicsTest.kt:12-21
    let spring = SpringDescription::with_duration_and_bounce(500, 0.0).unwrap();
    close(spring.mass, 1.0, 1e-6);
    let expected_k = 16.0 * std::f64::consts::PI * std::f64::consts::PI;
    close(spring.stiffness, expected_k, 1e-5);
    let expected_c = 8.0 * std::f64::consts::PI;
    close(spring.damping, expected_c, 1e-5);
}

#[test]
fn spring_description_with_duration_and_bounce_bouncy() {
    // LiquidGlassPhysicsTest.kt:24-33
    let spring = SpringDescription::with_duration_and_bounce(400, 0.15).unwrap();
    close(spring.mass, 1.0, 1e-6);
    let duration_sec = 0.4;
    let expected_k =
        (4.0 * std::f64::consts::PI * std::f64::consts::PI) / (duration_sec * duration_sec);
    close(spring.stiffness, expected_k, 1e-5);
    let damping_ratio = 1.0 - 0.15;
    let expected_c = damping_ratio * 2.0 * expected_k.sqrt();
    close(spring.damping, expected_c, 1e-5);
}

#[test]
fn spring_simulation_critically_damped_trajectory() {
    // LiquidGlassPhysicsTest.kt:36-52
    let spring = SpringDescription::with_duration_and_bounce(500, 0.0).unwrap();
    let sim = SpringSimulation::new(spring, 0.0, 100.0, 0.0);
    close(sim.x(0.0), 0.0, 1e-6);
    close(sim.dx(0.0), 0.0, 1e-6);
    assert!(!sim.is_done(0.0));
    let x_at_500ms = sim.x(0.5);
    assert!(
        x_at_500ms > 90.0,
        "At 500ms should be near 100, got {x_at_500ms}"
    );
    assert!(sim.is_done(1.5));
    close(sim.x(1.5), 100.0, 1e-3);
}

#[test]
fn spring_simulation_underdamped_oscillates_and_converges() {
    // LiquidGlassPhysicsTest.kt:55-76
    let spring = SpringDescription::with_duration_and_bounce(400, 0.15).unwrap();
    let sim = SpringSimulation::new(spring, 0.0, 1.0, 0.0);
    close(sim.x(0.0), 0.0, 1e-6);
    close(sim.dx(0.0), 0.0, 1e-6);
    let mut overshot = false;
    for step in 1..=200 {
        let t = step as f64 * 0.005;
        if sim.x(t) > 1.0 {
            overshot = true;
            break;
        }
    }
    assert!(overshot, "Bouncy spring must overshoot target");
    assert!(sim.is_done(2.0));
    close(sim.x(2.0), 1.0, 1e-3);
}

#[test]
fn spring_simulation_with_initial_velocity() {
    // LiquidGlassPhysicsTest.kt:79-85
    let spring = SpringDescription::with_damping_ratio(1.0, 1024.0, 0.9).unwrap();
    let sim = SpringSimulation::new(spring, 10.0, 50.0, 120.0);
    close(sim.x(0.0), 10.0, 1e-6);
    close(sim.dx(0.0), 120.0, 1e-5);
}

#[test]
fn rubber_band_symmetry_and_bounding() {
    // LiquidGlassPhysicsTest.kt:88-95
    close_f32(dock::rubber_band(0.0, 20.0), 0.0, 1e-6);
    let positive = dock::rubber_band(50.0, 20.0);
    let negative = dock::rubber_band(-50.0, 20.0);
    close_f32(positive, -negative, 1e-6);
    assert!(positive < 20.0, "Must be less than limit");
    assert!(positive > 0.0, "Must be positive for positive overshoot");
}

#[test]
fn dock_layout_distribution_matches_flclash() {
    // LiquidGlassPhysicsTest.kt:98-112
    let layout = dock::dock_layout(360.0, 4);
    close_f32(layout.pitch, 88.0, 1e-4);
    close_f32(layout.lens, 96.0, 1e-4);
    close_f32(layout.inset, 4.0, 1e-4);

    let constrained = dock::dock_layout(240.0, 4);
    close_f32(constrained.pitch, 146.0 / 3.0, 1e-4);
    close_f32(constrained.lens, 94.0, 1e-4);
    close_f32(constrained.inset, (94.0 - 146.0 / 3.0) / 2.0, 1e-4);
}

#[test]
fn dock_matches_native_three_and_four_destination_fitting_geometry() {
    // LiquidGlassPhysicsTest.kt:115-123
    let three = dock::dock_layout(274.0 - 8.0, 3);
    close_f32(three.pitch, 86.0, 1e-4);
    close_f32(three.lens, 94.0, 1e-4);
    let four = dock::dock_layout(309.0 - 8.0, 4);
    close_f32(four.pitch, 69.0, 1e-4);
    close_f32(four.lens, 94.0, 1e-4);
}

#[test]
fn lens_rect_geometry_scales_with_stretch_and_lift() {
    // LiquidGlassPhysicsTest.kt:126-153
    let base = dock::lens_rect(1.0, 0.0, 88.0, 96.0, 62.0, 0.0, None);
    close_f32(base.left, 84.0, 1e-4);
    close_f32(base.right, 180.0, 1e-4);
    close_f32(base.top, 0.0, 1e-4);
    close_f32(base.bottom, 62.0, 1e-4);

    let lifted = dock::lens_rect(1.0, 0.0, 88.0, 96.0, 62.0, 1.0, None);
    close_f32(lifted.width(), 112.0, 1e-4);
    close_f32(lifted.height(), 78.0, 1e-4);
}

// ---------------------------------------------------------------------
// FlClashDockPhysics 常数逐值(LiquidGlassPhysics.kt:374-408)
// ---------------------------------------------------------------------

#[test]
fn dock_physics_constants_match_kotlin_source() {
    close_f32(dock::BAR_HEIGHT, 62.0, 0.0); // :374
    close_f32(dock::BAR_PADDING, 4.0, 0.0); // :375
    close_f32(dock::EDGE_MARGIN, 21.0, 0.0); // :376
    close_f32(dock::SHADOW_ROOM, 8.0, 0.0); // :377
    close_f32(dock::HIT_SLOP, 8.0, 0.0); // :378
    close_f32(dock::MAX_ITEM_EXTENT, 86.0, 0.0); // :379
    close_f32(dock::MIN_LENS_WIDTH, 94.0, 0.0); // :381
    assert_eq!(dock::FULL_WIDTH_COUNT, 5); // :382
    close_f32(dock::ICON_SIZE, 28.0, 0.0); // :383
    close_f32(dock::LABEL_GAP, 2.0, 0.0); // :384
    close_f32(dock::LABEL_INSET, 2.0, 0.0); // :385
    close_f32(dock::LABEL_SIZE, 10.0, 0.0); // :386
    close_f32(dock::LABEL_LEADING, 14.5, 0.0); // :387
    close_f32(dock::MIN_LABEL_SIZE, 9.0, 0.0); // :388
    close_f32(dock::PRESS_GROWTH, 1.0 / 8.0, 0.0); // :389
    close_f32(dock::MAX_PRESS_GROWTH, 16.0, 0.0); // :390
    close_f32(dock::LENS_GROWTH, 8.0, 0.0); // :391
    close_f32(dock::LENS_MAGNIFY, 0.16, 0.0); // :392
    close_f32(dock::LIFT_SNAP, 0.975, 0.0); // :393
    close_f32(dock::LIFT_RELEASE, 0.04, 0.0); // :394
    close_f32(dock::JELLY_SPEED, 2.4, 0.0); // :395
    close_f32(dock::JELLY_STRETCH, 0.24, 0.0); // :396
    close_f32(dock::JELLY_BRAKE, 25.0, 0.0); // :397
    close_f32(dock::JELLY_SQUASH, 0.16, 0.0); // :398
    close_f32(dock::JELLY_ASPECT, 1.35, 0.0); // :399
    close(dock::JELLY_REST, 3e-3, 0.0); // :400
    close_f32(dock::GLOW_REACH, 28.0, 0.0); // :401
    close_f32(dock::GLOW_GROWTH, 3.0, 0.0); // :402
    close_f32(dock::GLOW_PEAK, 0.06, 0.0); // :403
    close_f32(dock::GLOW_WASH, 0.7, 0.0); // :404
    close_f32(dock::OVERDRAG, 0.35, 0.0); // :405
    close_f32(dock::PULL_LIMIT, 7.0 / 32.0, 0.0); // :406
    close_f32(dock::PULL_STRETCH, 0.5, 0.0); // :407
    close(dock::FLING_PROJECTION_SEC, 0.1, 0.0); // :408
}

#[test]
fn jelly_wobble_and_press_growth_match_source_formulas() {
    // LiquidGlassPhysics.kt:459-467
    // 静止: 速度 0 → sign=0 → braking=0 → wobble=0。
    close_f32(dock::wobble_target(0.0, 0.0), 0.0, 0.0);
    // 匀速前进(无制动): JELLY_STRETCH * saturate(|v|/JELLY_SPEED)。
    let v = 2.4f32;
    let expected = dock::JELLY_STRETCH * dock::saturate(v.abs() / dock::JELLY_SPEED);
    close_f32(dock::wobble_target(v, 0.0), expected, 0.0);
    // 制动(加速度与速度反号)叠加压扁项。
    let braking = 25.0f32;
    let expected = dock::JELLY_STRETCH * dock::saturate(v / dock::JELLY_SPEED)
        - dock::JELLY_SQUASH * dock::saturate(braking / dock::JELLY_BRAKE);
    close_f32(dock::wobble_target(v, -braking), expected, 0.0);
    // saturate(0)=0,奇对称双曲正切形。
    close_f32(dock::saturate(0.0), 0.0, 0.0);
    close_f32(dock::saturate(1.0), -dock::saturate(-1.0), 1e-7);
    // pressGrowthOf: min(PRESS_GROWTH*2, maxGrowth/side)。
    close_f32(dock::press_growth_of(1000.0, 16.0), 0.016, 0.0); // 16/1000 封顶
    close_f32(dock::press_growth_of(8.0, 16.0), 0.25, 0.0); // 0.25 封顶
    close_f32(dock::press_growth_of(64.0, 16.0), 0.25, 0.0); // 两界相等
}

#[test]
fn flclash_spring_presets_match_navigation_dock_source() {
    // LiquidGlassPhysics.kt:304-368(FlClashSprings,逐字对齐 navigation_dock.dart:59-100)
    let track = physics::springs::track();
    close(
        track.stiffness,
        SpringDescription::with_duration_and_bounce(120, 0.0)
            .unwrap()
            .stiffness,
        0.0,
    );
    let press = physics::springs::press();
    close(press.mass, 1.0, 0.0);
    close(press.stiffness, 311.0, 0.0);
    close(press.damping, 0.593 * 2.0 * 311.0f64.sqrt(), 1e-12);
    let follow = physics::springs::follow();
    close(follow.stiffness, 1024.0, 0.0);
    close(follow.damping, 0.9 * 2.0 * 1024.0f64.sqrt(), 1e-12);
    let lift = physics::springs::lift();
    close(
        lift.stiffness,
        SpringDescription::with_duration_and_bounce(250, 0.0)
            .unwrap()
            .stiffness,
        0.0,
    );
    let travel = physics::springs::travel();
    let travel_expected = SpringDescription::with_duration_and_bounce(400, 0.15).unwrap();
    close(travel.stiffness, travel_expected.stiffness, 0.0);
    close(travel.damping, travel_expected.damping, 0.0);
    let jelly = physics::springs::jelly();
    close(jelly.stiffness, 100.0, 0.0);
    close(jelly.damping, 0.4 * 2.0 * 100.0f64.sqrt(), 1e-12);
    let settle = physics::springs::settle();
    let settle_expected = SpringDescription::with_duration_and_bounce(500, 0.32).unwrap();
    close(settle.stiffness, settle_expected.stiffness, 0.0);
    close(settle.damping, settle_expected.damping, 0.0);
    let hover = physics::springs::hover();
    let hover_expected = SpringDescription::with_duration_and_bounce(260, 0.18).unwrap();
    close(hover.stiffness, hover_expected.stiffness, 0.0);
    close(hover.damping, hover_expected.damping, 0.0);
    let fade = physics::springs::fade();
    close(
        fade.stiffness,
        SpringDescription::with_duration_and_bounce(200, 0.0)
            .unwrap()
            .stiffness,
        0.0,
    );
    let glow_in = physics::springs::glow_in();
    close(
        glow_in.stiffness,
        SpringDescription::with_duration_and_bounce(100, 0.0)
            .unwrap()
            .stiffness,
        0.0,
    );
    let glow_out = physics::springs::glow_out();
    close(
        glow_out.stiffness,
        SpringDescription::with_duration_and_bounce(500, 0.0)
            .unwrap()
            .stiffness,
        0.0,
    );
}

// ---------------------------------------------------------------------
// SpringState 重定目标连续性(GlassDockMotionTest.kt:206-225 的 SpringState 不变量)
// ---------------------------------------------------------------------

#[test]
fn spring_state_retarget_consumes_frame_time_without_restarting_the_origin() {
    let mut state = SpringState::new(0.0);
    let mut expected = SpringState::new(0.0);
    state.spring_to(2.0, physics::springs::travel());
    expected.spring_to(2.0, physics::springs::travel());
    state.tick_delta(0.009);
    expected.tick_delta(0.009);
    assert!(state.value > 0.0);

    for index in 0..8 {
        let target = 1.8 - index as f32 * 0.1;
        let dt = 0.006 + index as f64 * 0.0007;
        // 重定目标瞬间值与速度必须连续(FLClash 对齐: startSec=nowSec,不冲刷时间轴)。
        let before_value = state.value;
        let before_velocity = state.velocity;
        state.spring_to(target, physics::springs::follow());
        expected.spring_to(target, physics::springs::follow());
        close_f32(state.value, before_value, 0.0);
        close_f32(state.velocity, before_velocity, 0.0);
        state.tick_delta(dt);
        expected.tick_delta(dt);
        close_f32(state.value, expected.value, 1e-6);
        close_f32(state.velocity, expected.velocity, 1e-6);
    }
}

#[test]
fn spring_state_settles_exactly_on_target_and_reports_change_once() {
    let mut state = SpringState::new(0.0);
    state.spring_to(1.0, physics::springs::lift());
    assert!(state.is_running);
    let mut settled = false;
    for _ in 0..1000 {
        let changed = state.tick_delta(0.016);
        if !state.is_running {
            // 收敛帧把 value 钉到 target、velocity 清零,并如实报告最后一帧变化。
            assert!(changed);
            close_f32(state.value, 1.0, 0.0);
            close_f32(state.velocity, 0.0, 0.0);
            settled = true;
            break;
        }
    }
    assert!(settled);
    assert!(!state.tick_delta(0.016));
}

#[test]
fn spring_state_jump_to_stops_everything() {
    let mut state = SpringState::new(0.0);
    state.spring_to(5.0, physics::springs::travel());
    state.tick_delta(0.016);
    state.jump_to(3.0);
    close_f32(state.value, 3.0, 0.0);
    close_f32(state.target, 3.0, 0.0);
    close_f32(state.velocity, 0.0, 0.0);
    assert!(!state.is_running);
    assert!(!state.tick_delta(0.016));
}

#[test]
fn spring_state_acceleration_matches_spring_force_balance() {
    // LiquidGlassPhysics.kt:230-235
    let mut state = SpringState::new(0.0);
    close_f32(state.acceleration(), 0.0, 0.0);
    let spring = physics::springs::press();
    state.spring_to(1.0, spring);
    state.tick_delta(0.016);
    let expected = ((spring.stiffness * (state.target - state.value) as f64
        - spring.damping * state.velocity as f64)
        / spring.mass) as f32;
    close_f32(state.acceleration(), expected, 1e-3);
}

#[test]
fn spring_state_acceleration_subtracts_in_f32_before_f64_promotion() {
    // LiquidGlassPhysics.kt:234: target 与 value 都是 Float，Kotlin 先执行
    // Float 减法，再由 Double stiffness 把差值提升为 Double。
    // 2^25 的 f32 ULP 为 4，target-value 的真实值 33554427 在 f32 中
    // 舍入为 33554428；先提升 f64 再减则保留 33554427。
    let mut state = SpringState::new(5.0);
    state.spring_to(33_554_432.0, physics::springs::press());
    // mass=1, stiffness=311, velocity=0:
    // (311 * 33554428) as f32 = 10435427328。
    close_f32(state.acceleration(), 10_435_427_328.0, 0.0);
}

// ---------------------------------------------------------------------
// BackdropAppearanceHysteresisTest.kt 逐条移植
// ---------------------------------------------------------------------

fn candidate(dark: bool) -> BackdropAppearanceHysteresis {
    BackdropAppearanceHysteresis::new(dark, 223.5 / 255.0, 153.5 / 255.0).unwrap()
}

#[test]
fn hysteresis_default_thresholds_match_navigation_bar_source() {
    // LiquidGlassNavigationBar.kt:170
    close_f32(ENTER_LIGHT_LUMA, 223.5 / 255.0, 0.0);
    close_f32(ENTER_DARK_LUMA, 153.5 / 255.0, 0.0);
}

#[test]
fn same_gray_retains_different_states_on_the_measured_rise_and_return_paths() {
    // BackdropAppearanceHysteresisTest.kt:13-20
    let mut state = candidate(true);
    let gray = [179.0, 204.0, 217.0, 230.0, 204.0, 179.0, 128.0, 77.0, 26.0];
    let expected = [true, true, true, false, false, false, true, true, true];
    for (g, e) in gray.iter().zip(expected.iter()) {
        assert_eq!(state.accept((g / 255.0) as f32), *e, "gray={g}");
    }
}

#[test]
fn dead_band_retains_history_and_invalid_samples_cannot_change_it() {
    // BackdropAppearanceHysteresisTest.kt:22-31
    let mut dark = candidate(true);
    let mut light = candidate(false);
    for it in [0.61f32, 0.7, 0.8, 0.87, f32::NAN, f32::INFINITY, -1.0, 2.0] {
        assert!(dark.accept(it), "sample={it}");
        assert!(!light.accept(it), "sample={it}");
    }
    assert!(!dark.accept(1.0));
    assert!(light.accept(0.0));
}

#[test]
fn transitions_include_their_explicit_boundary_and_new_owner_resets_history() {
    // BackdropAppearanceHysteresisTest.kt:33-39
    let mut state = candidate(true);
    assert!(!state.accept(state.enter_light_luma));
    assert!(state.accept(state.enter_dark_luma));
    state.accept(1.0);
    assert!(candidate(true).dark);
}

#[test]
fn thresholds_must_be_finite_ordered_and_normalized() {
    // BackdropAppearanceHysteresisTest.kt:41-49
    for (low, high) in [
        (0.0f32, 0.0f32),
        (0.7, 0.6),
        (-0.1, 0.8),
        (0.2, 1.1),
        (f32::NAN, 0.8),
    ] {
        assert!(BackdropAppearanceHysteresis::new(true, high, low).is_err());
    }
}

#[test]
fn spring_description_factories_reject_invalid_inputs() {
    // LiquidGlassPhysics.kt:38-40,59(require 语义)
    assert!(SpringDescription::with_damping_ratio(0.0, 100.0, 1.0).is_err());
    assert!(SpringDescription::with_damping_ratio(1.0, 0.0, 1.0).is_err());
    assert!(SpringDescription::with_damping_ratio(1.0, 100.0, -0.1).is_err());
    assert!(SpringDescription::with_duration_and_bounce(0, 0.0).is_err());
    // 负 bounce 走 1/(bounce+1) 分支(:63)。
    let s = SpringDescription::with_duration_and_bounce(500, -0.5).unwrap();
    let ratio = 1.0 / (-0.5 + 1.0);
    close(s.damping, ratio * 2.0 * s.stiffness.sqrt(), 1e-12);
}
