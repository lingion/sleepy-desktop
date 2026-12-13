//! render-1 修复轮 P2-8: 归位动画宿主循环契约。
//! 三件套(ReturnAnimationScope / return_animation_admits / evaluate_bezier)
//! 接进宿主帧循环: 凭据翻新取消旧作用域, 逐帧写回前必过 admits,
//! 插值走 FLOAT_PAGE_EASING 贝塞尔(非线性), 播完 complete 落回原位。
//! 真实手势输入平台面归 host-runtime(修复报告记档)。

use sleepy_app::render::float_host::{FloatReturnHost, RETURN_ANIM_SECONDS};
use sleepy_app::screens::schedule::float_drag::{CourseFloatState, FloatLift};
use sleepy_core::model::Course;

fn lifted_state() -> CourseFloatState {
    let mut state = CourseFloatState::default();
    state.lift(
        Course { id: 7, course_name: "高等数学".to_owned(), ..Course::default() },
        FloatLift {
            day: 1,
            week: 3,
            start_node: 1,
            end_node: 2,
            x: 10.0,
            y: 20.0,
            width: 80.0,
            height: 40.0,
            is_grey: false,
        },
    );
    state
}

#[test]
fn spring_then_frames_interpolate_with_bezier_and_complete_at_origin() {
    let mut state = lifted_state();
    let mut host = FloatReturnHost::new();
    // 拖离原位后松手: springFloatBack 唤醒归位。
    state.x = 110.0;
    state.y = 220.0;
    state.height = 60.0;
    state.spring_float_back();
    // 首帧 dt=0: 作用域建立, 起点快照, 位置不动。
    host.advance(&mut state, 0.0);
    assert!(host.scope().active_launch().is_some(), "凭据应建立作用域");
    assert_eq!(state.x, 110.0);
    // 半程: 贝塞尔(0.1,0.1,0,1) 前快后慢, eased(0.5)≈0.895 > 线性 0.5。
    host.advance(&mut state, RETURN_ANIM_SECONDS / 2.0);
    let progress = (110.0 - state.x) / (110.0 - 10.0);
    assert!(progress > 0.6, "半程应走贝塞尔前快段, 实际线性进度 {progress}");
    assert!(state.x > 10.0, "半程不得越过原位: {}", state.x);
    // 播完: complete 落回原位并关闭作用域。
    host.advance(&mut state, RETURN_ANIM_SECONDS);
    assert_eq!(state.x, 10.0);
    assert_eq!(state.y, 20.0);
    assert_eq!(state.height, 40.0);
    assert!(host.scope().active_launch().is_none(), "播完作用域应关闭");
}

#[test]
fn relift_cancels_inflight_return_scope() {
    let mut state = lifted_state();
    let mut host = FloatReturnHost::new();
    state.x = 110.0;
    state.spring_float_back();
    host.advance(&mut state, RETURN_ANIM_SECONDS / 4.0);
    let old = *host.scope().active_launch().expect("在途凭据");
    // 归位中同 id 重 lift: returnTick 归零 + 代次翻新 → 旧作用域取消。
    let course = state.course.clone().unwrap();
    state.lift(
        course,
        FloatLift {
            day: 1, week: 3, start_node: 1, end_node: 2,
            x: 30.0, y: 50.0, width: 80.0, height: 40.0, is_grey: false,
        },
    );
    host.advance(&mut state, RETURN_ANIM_SECONDS / 4.0);
    assert!(host.scope().active_launch().is_none(), "重 lift 应取消旧作用域");
    assert_eq!(state.x, 30.0, "取消后不得再写回旧插值");
    // 旧凭据直接写回必被拒。
    assert!(!host.scope_mut().try_write_frame(&mut state, &old, 999.0, 999.0, 999.0));
}

#[test]
fn tick_collision_1_0_1_old_credential_still_rejected() {
    let mut state = lifted_state();
    let mut host = FloatReturnHost::new();
    state.spring_float_back(); // tick 1, gen 1
    host.advance(&mut state, 0.0);
    let old = *host.scope().active_launch().expect("tick1 凭据");
    assert_eq!(old.return_tick, 1);
    // lift 归零 tick(1→0), 再 spring(0→1): tick 数值回到 1, 代次已翻新。
    let course = state.course.clone().unwrap();
    state.lift(
        course,
        FloatLift {
            day: 1, week: 3, start_node: 1, end_node: 2,
            x: 10.0, y: 20.0, width: 80.0, height: 40.0, is_grey: false,
        },
    );
    state.spring_float_back(); // tick 1, gen 3
    host.advance(&mut state, 0.0);
    let new = *host.scope().active_launch().expect("新凭据");
    assert_eq!(new.return_tick, 1);
    assert_ne!(new.generation, old.generation);
    // 旧凭据(tick 同值)写回必拒: 仅比 tick 会在 1→0→1 碰撞时误放行。
    let before = (state.x, state.y);
    assert!(!host.scope_mut().try_write_frame(&mut state, &old, 500.0, 500.0, 500.0));
    assert_eq!((state.x, state.y), before);
}

#[test]
fn dragging_frames_are_dropped_silently() {
    let mut state = lifted_state();
    let mut host = FloatReturnHost::new();
    state.x = 110.0;
    state.spring_float_back();
    host.advance(&mut state, 0.0);
    // 归位中重新拖拽: admits 门闩拒写, 位置保持拖拽值。
    state.dragging = true;
    state.x = 150.0;
    host.advance(&mut state, RETURN_ANIM_SECONDS / 2.0);
    assert_eq!(state.x, 150.0, "拖拽中帧必被静默丢弃");
    // 松手(非拖拽)后动画继续写回。
    state.dragging = false;
    host.advance(&mut state, RETURN_ANIM_SECONDS);
    assert_eq!(state.x, 10.0, "播完仍应落回原位");
}

#[test]
fn idle_host_without_lift_is_noop() {
    let mut state = CourseFloatState::default();
    let mut host = FloatReturnHost::new();
    host.advance(&mut state, 1.0);
    assert!(host.scope().active_launch().is_none());
    assert_eq!(state.x, 0.0);
}
// ==================== peek 圆角宿主消费(义务1 三件套之 peek) ====================

#[test]
fn float_card_paint_consumes_peek_corner_side_on_edge_drag() {
    // 基线 EdgePeek.kt:86-90: 左 peek 外缘直角内缘圆角 16×scale。
    // 浮卡绘制面必须消费 peek_corner_radii 取侧, 不是恒 16 圆角。
    use egui::{Context, RawInput, Shape};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    let scheme = light_scheme();
    let mut state = lifted_state();
    state.dragging = true;
    state.edge_dir = -1;
    state.peek_progress = 1.0;
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        sleepy_app::render::float_host::paint_float_card(ui, &state, &scheme);
    });
    output.textures_delta.clear();
    let card = output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if (r.rect.width() - 80.0).abs() < 0.5 => Some(r.corner_radius),
            _ => None,
        })
        .next()
        .expect("浮卡矩形应被绘制");
    assert_eq!(card.nw, 0, "左 peek 外缘(左上)直角: {card:?}");
    assert_eq!(card.sw, 0, "左 peek 外缘(左下)直角: {card:?}");
    assert_eq!(card.ne, 16, "左 peek 内缘(右上)圆角 16×scale: {card:?}");
    assert_eq!(card.se, 16, "左 peek 内缘(右下)圆角: {card:?}");
}

#[test]
fn float_card_paint_idle_uses_uniform_corner() {
    use egui::{Context, RawInput, Shape};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    let scheme = light_scheme();
    let state = lifted_state();
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        sleepy_app::render::float_host::paint_float_card(ui, &state, &scheme);
    });
    output.textures_delta.clear();
    let card = output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if (r.rect.width() - 80.0).abs() < 0.5 => Some(r.corner_radius),
            _ => None,
        })
        .next()
        .expect("浮卡矩形应被绘制");
    assert_eq!(card.nw, 16);
    assert_eq!(card.ne, 16);
    assert_eq!(card.se, 16);
    assert_eq!(card.sw, 16);
}
