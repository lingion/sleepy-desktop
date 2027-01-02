//! 教务登录页液态玻璃抓取条手势接线层(批五/七)逐帧契约锁。
//! 基线(b356e2349) JwImportGlassChrome.kt:255-300(长按/拖拽)、
//! :409-410(effectiveCollapsed)、:558-559(折叠按钮点击)。

use sleepy_app::render::jw_glass::{GlassOffset, GlassSize, JwGlassControlId};
use sleepy_app::render::jw_glass_interaction::{
    GlassRect, JwGlassFrameInput, JwGlassInteractionState,
};

fn rects(
    id: JwGlassControlId,
    origin: GlassOffset,
    size: GlassSize,
) -> Vec<(JwGlassControlId, GlassRect)> {
    vec![(id, GlassRect::new(origin, size))]
}

fn frame(
    pointer_pos: Option<GlassOffset>,
    pointer_down: bool,
    now_ms: u64,
    control_rects: Vec<(JwGlassControlId, GlassRect)>,
) -> JwGlassFrameInput {
    JwGlassFrameInput {
        pointer_pos,
        pointer_down,
        now_ms,
        control_rects,
        container_size: GlassSize::new(400, 800),
        safe_top: 0.0,
        safe_bottom: 0.0,
        safe_start: 0.0,
        safe_end: 0.0,
    }
}

#[test]
fn android_default_collapsed_is_true() {
    // JwImportGlassChrome.kt:408 `rememberSaveable { mutableStateOf(true) }`。
    let state = JwGlassInteractionState::new();
    assert!(state.collapsed);
    assert!(!state.editing_url);
    assert!(state.effective_collapsed());
}

#[test]
fn release_outside_control_does_not_click_even_inside_touch_slop() {
    let mut state = JwGlassInteractionState::new();
    let controls = rects(
        JwGlassControlId::Back,
        GlassOffset::new(100.0, 100.0),
        GlassSize::new(4, 4),
    );
    state.process_frame(&frame(
        Some(GlassOffset::new(101.0, 101.0)),
        true,
        0,
        controls.clone(),
    ));
    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(108.0, 101.0)),
        false,
        100,
        controls,
    ));
    assert_eq!(outcome.clicked, None);
}

#[test]
fn pointer_cancel_ends_drag_without_click_or_restarting_same_press() {
    let mut state = JwGlassInteractionState::new();
    let id = JwGlassControlId::Back;
    let controls = rects(id, GlassOffset::new(10.0, 10.0), GlassSize::new(40, 40));
    for time in [0, 500] {
        state.process_frame(&frame(
            Some(GlassOffset::new(20.0, 20.0)),
            true,
            time,
            controls.clone(),
        ));
    }
    assert!(state.is_dragging(id));
    assert_eq!(
        state
            .process_frame(&frame(None, true, 510, controls.clone()))
            .clicked,
        None
    );
    assert!(!state.is_dragging(id));
    assert_eq!(
        state
            .process_frame(&frame(
                Some(GlassOffset::new(20.0, 20.0)),
                true,
                1100,
                controls.clone()
            ))
            .clicked,
        None
    );
    assert!(!state.is_dragging(id));
    assert_eq!(
        state
            .process_frame(&frame(
                Some(GlassOffset::new(20.0, 20.0)),
                false,
                1120,
                controls
            ))
            .clicked,
        None
    );
}

#[test]
fn parked_control_hits_new_position_and_repeated_drag_uses_nominal_origin() {
    let mut state = JwGlassInteractionState::new();
    let id = JwGlassControlId::Back;
    let controls = rects(id, GlassOffset::new(10.0, 10.0), GlassSize::new(40, 40));
    state.drag_host.set_offset(id, GlassOffset::new(50.0, 0.0));
    state.process_frame(&frame(
        Some(GlassOffset::new(70.0, 20.0)),
        true,
        0,
        controls.clone(),
    ));
    assert_eq!(
        state
            .process_frame(&frame(
                Some(GlassOffset::new(70.0, 20.0)),
                false,
                100,
                controls.clone()
            ))
            .clicked,
        Some(id)
    );
    state.process_frame(&frame(
        Some(GlassOffset::new(70.0, 20.0)),
        true,
        200,
        controls.clone(),
    ));
    state.process_frame(&frame(
        Some(GlassOffset::new(70.0, 20.0)),
        true,
        700,
        controls.clone(),
    ));
    state.process_frame(&frame(
        Some(GlassOffset::new(3000.0, 20.0)),
        true,
        720,
        controls,
    ));
    assert_eq!(state.drag_host.offset_of(id).x, 350.0);
}

#[test]
fn android_release_before_timeout_without_movement_is_a_click() {
    // :270-271 窗口内释放 → 点击,不触发拖拽,不移动。
    let mut state = JwGlassInteractionState::new();
    let id = JwGlassControlId::Refresh;
    let control = rects(id, GlassOffset::new(100.0, 100.0), GlassSize::new(40, 40));

    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(110.0, 110.0)),
        true,
        0,
        control.clone(),
    ));
    assert_eq!(outcome.clicked, None);
    assert!(!state.is_dragging(id));

    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(110.0, 110.0)),
        false,
        200,
        control,
    ));
    assert_eq!(outcome.clicked, Some(id));
    assert!(!state.is_dragging(id));
    assert_eq!(state.drag_host.offset_of(id), GlassOffset::ZERO);
}

#[test]
fn android_slop_exceeded_before_timeout_cancels_without_click_or_drag() {
    // :272-276 窗口内越界 → 取消,不拖拽也不算点击;松开后依旧无点击。
    let mut state = JwGlassInteractionState::new();
    let id = JwGlassControlId::Refresh;
    let control = rects(id, GlassOffset::new(100.0, 100.0), GlassSize::new(40, 40));

    state.process_frame(&frame(
        Some(GlassOffset::new(110.0, 110.0)),
        true,
        0,
        control.clone(),
    ));
    // 位移 20px,远超 TOUCH_SLOP_PX(8.0),且在 LONG_PRESS_TIMEOUT_MS(500)之前。
    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(130.0, 110.0)),
        true,
        100,
        control.clone(),
    ));
    assert_eq!(outcome.clicked, None);
    assert!(!state.is_dragging(id));

    // 手势已结束,此后即便原地松开也不再补发点击。
    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(130.0, 110.0)),
        false,
        150,
        control,
    ));
    assert_eq!(outcome.clicked, None);
    assert!(!state.is_dragging(id));
    assert_eq!(state.drag_host.offset_of(id), GlassOffset::ZERO);
}

#[test]
fn android_long_press_timeout_triggers_drag_bring_to_front_and_follows_moves() {
    // :278 自然超时触发长按;:284-285 置顶 + 置拖拽态;:296-306 位移跟随钳制。
    let mut state = JwGlassInteractionState::new();
    let id = JwGlassControlId::Refresh;
    let control = rects(id, GlassOffset::new(100.0, 100.0), GlassSize::new(40, 40));

    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(110.0, 110.0)),
        true,
        0,
        control.clone(),
    ));
    assert_eq!(outcome.clicked, None);
    assert!(!state.is_dragging(id));

    // 到达长按阈值(500ms),原地未动: 触发拖拽。
    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(110.0, 110.0)),
        true,
        500,
        control.clone(),
    ));
    assert_eq!(outcome.clicked, None);
    assert!(state.is_dragging(id));
    assert_eq!(state.drag_host.z_order_of(id), 1.0);

    // 拖拽阶段位移跟随(容器 400x800 内,控件 40x40,安全区为 0,移动 50px 不触边)。
    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(160.0, 110.0)),
        true,
        520,
        control.clone(),
    ));
    assert_eq!(outcome.clicked, None);
    assert_eq!(state.drag_host.offset_of(id), GlassOffset::new(50.0, 0.0));

    // 松开结束拖拽,该次释放不算点击(:308,:261 只在等待阶段生效)。
    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(160.0, 110.0)),
        false,
        540,
        control,
    ));
    assert_eq!(outcome.clicked, None);
    assert!(!state.is_dragging(id));
    assert_eq!(state.drag_host.offset_of(id), GlassOffset::new(50.0, 0.0));
}

#[test]
fn android_drag_offset_is_clamped_inside_container() {
    // :296-306 `clampOffset` 钳制: 越出容器边界的位移被拉回安全区内。
    let mut state = JwGlassInteractionState::new();
    let id = JwGlassControlId::Refresh;
    let control = rects(id, GlassOffset::new(100.0, 100.0), GlassSize::new(40, 40));

    state.process_frame(&frame(
        Some(GlassOffset::new(110.0, 110.0)),
        true,
        0,
        control.clone(),
    ));
    state.process_frame(&frame(
        Some(GlassOffset::new(110.0, 110.0)),
        true,
        500,
        control.clone(),
    ));
    // 尝试拖到容器外(x=3000,远超 400 宽的容器)。
    state.process_frame(&frame(
        Some(GlassOffset::new(3000.0, 110.0)),
        true,
        520,
        control,
    ));

    let clamped = state.drag_host.offset_of(id);
    // 容器宽 400,控件宽 40,安全区 0 → maxX = 400 - 0 - 40 - 100 = 260。
    assert_eq!(clamped.x, 260.0);
    assert_eq!(clamped.y, 0.0);
}

#[test]
fn android_toggle_collapse_click_flips_collapsed_using_toggle_semantics() {
    // :558-559 `collapsed = !effectiveCollapsed`,非编辑态下即普通取反。
    let mut state = JwGlassInteractionState::new();
    let id = JwGlassControlId::ToggleCollapse;
    let control = rects(id, GlassOffset::new(10.0, 10.0), GlassSize::new(40, 40));

    assert!(state.collapsed);
    state.process_frame(&frame(
        Some(GlassOffset::new(20.0, 20.0)),
        true,
        0,
        control.clone(),
    ));
    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(20.0, 20.0)),
        false,
        50,
        control,
    ));
    assert_eq!(outcome.clicked, Some(id));
    assert!(!state.collapsed);
}

#[test]
fn android_toggle_collapse_click_while_editing_url_forces_collapsed_true() {
    // toggle_collapsed 语义: 编辑态下 effectiveCollapsed 恒为 false,
    // 点击将 collapsed 置为 true(非对 collapsed 自身取反)。
    let mut state = JwGlassInteractionState::new();
    state.collapsed = false;
    state.editing_url = true;
    let id = JwGlassControlId::ToggleCollapse;
    let control = rects(id, GlassOffset::new(10.0, 10.0), GlassSize::new(40, 40));

    state.process_frame(&frame(
        Some(GlassOffset::new(20.0, 20.0)),
        true,
        0,
        control.clone(),
    ));
    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(20.0, 20.0)),
        false,
        50,
        control,
    ));
    assert_eq!(outcome.clicked, Some(id));
    assert!(state.collapsed);
}

#[test]
fn android_click_on_non_toggle_control_does_not_change_collapsed() {
    let mut state = JwGlassInteractionState::new();
    let id = JwGlassControlId::Refresh;
    let control = rects(id, GlassOffset::new(10.0, 10.0), GlassSize::new(40, 40));

    state.process_frame(&frame(
        Some(GlassOffset::new(20.0, 20.0)),
        true,
        0,
        control.clone(),
    ));
    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(20.0, 20.0)),
        false,
        50,
        control,
    ));
    assert_eq!(outcome.clicked, Some(id));
    assert!(state.collapsed);
}

#[test]
fn android_new_gesture_does_not_restart_on_same_physical_press_after_slop_cancel() {
    // 越界取消后手势结束,只要指针仍持续按住(未经历一次真正的松开再按下),
    // 后续帧不应凭空重新命中并开始新一轮长按等待。
    let mut state = JwGlassInteractionState::new();
    let id = JwGlassControlId::Refresh;
    let control = rects(id, GlassOffset::new(100.0, 100.0), GlassSize::new(40, 40));

    state.process_frame(&frame(
        Some(GlassOffset::new(110.0, 110.0)),
        true,
        0,
        control.clone(),
    ));
    state.process_frame(&frame(
        Some(GlassOffset::new(130.0, 110.0)),
        true,
        100,
        control.clone(),
    ));
    assert!(!state.is_dragging(id));

    // 指针仍按住、原地不动,若重新命中会在后续到达超时后触发拖拽;
    // 断言不会发生: 继续推进到超过阈值的时刻,仍不应拖拽。
    let outcome = state.process_frame(&frame(
        Some(GlassOffset::new(130.0, 110.0)),
        true,
        700,
        control,
    ));
    assert_eq!(outcome.clicked, None);
    assert!(!state.is_dragging(id));
}
