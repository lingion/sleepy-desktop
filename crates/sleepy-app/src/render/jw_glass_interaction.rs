//! 教务登录页液态玻璃抓取条手势接线层(批五/七): 跨帧保存的交互状态与
//! 每帧处理函数,把批二长按/拖拽纯判定(`jw_glass.rs`)、批四弹簧消费
//! (`jw_glass_motion_host.rs`)、批三折叠语义(`jw_glass_toolbar_motion.rs`)
//! 接成一个可独立于 egui 测试的状态机;egui 取值留给本文件末尾的薄适配层。
//!
//! 真源: `JwImportGlassChrome.kt:255-300`(长按/拖拽逐帧判定与消费顺序)、
//! `:409-410`(`effectiveCollapsed = collapsed && !editingUrl`)、
//! `:558-559`(折叠按钮点击 `collapsed = !effectiveCollapsed`),
//! 基线 b356e2349f2faa35fb760a9d76a66e573ba207dc。
//!
//! 移植边界: 本文件只做手势状态机与帧推进,不绘制、不持有 egui::Ui 引用、
//! 不重写已冻结的纯函数(`evaluate_long_press_window`/`clamp_offset`/
//! `toggle_collapsed` 等一律直接调用,不另造等价逻辑)。

use std::collections::HashMap;

use crate::render::jw_glass::{
    evaluate_long_press_window, GlassOffset, GlassSize, JwGlassControlId, JwGlassDragHostState,
    LongPressOutcome, LONG_PRESS_TIMEOUT_MS, TOUCH_SLOP_PX,
};
use crate::render::jw_glass_motion_host::{JwGlassLiftMotion, JwGlassToolbarMotion};
use crate::render::jw_glass_toolbar_motion::{effective_collapsed, toggle_collapsed};

/// 控件矩形: 原点取容器内相对坐标(对位 `baseTopLeft`),尺寸同
/// `onGloballyPositioned` 取到的 `coords.size`。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassRect {
    pub origin: GlassOffset,
    pub size: GlassSize,
}

impl GlassRect {
    pub fn new(origin: GlassOffset, size: GlassSize) -> Self {
        Self { origin, size }
    }

    /// 点是否落入矩形(闭区间,边界计入命中)。
    pub fn contains(&self, point: GlassOffset) -> bool {
        point.x >= self.origin.x
            && point.x <= self.origin.x + self.size.width as f32
            && point.y >= self.origin.y
            && point.y <= self.origin.y + self.size.height as f32
    }
}

/// 单帧输入: 指针位置/是否按住/当前时刻(毫秒)、各控件矩形、容器尺寸与
/// 安全区。不含任何 egui 类型,便于单元测试直接构造。
#[derive(Debug, Clone)]
pub struct JwGlassFrameInput {
    /// 容器内相对坐标;`None` 表示本帧指针不在视口内(如离开窗口)。
    pub pointer_pos: Option<GlassOffset>,
    pub pointer_down: bool,
    pub now_ms: u64,
    pub control_rects: Vec<(JwGlassControlId, GlassRect)>,
    pub container_size: GlassSize,
    pub safe_top: f32,
    pub safe_bottom: f32,
    pub safe_start: f32,
    pub safe_end: f32,
}

/// 单帧处理结果: 本帧是否命中一次"点击"(未越界长按阈值、原地释放)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JwGlassFrameOutcome {
    pub clicked: Option<JwGlassControlId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GesturePhase {
    /// 已按下,长按阈值未到,也未越界 — 对位 kotlin `withTimeoutOrNull` 轮询中。
    Waiting,
    /// 长按已触发,正在拖拽 — 对位 `dragHost.setDragging(id, true)` 之后。
    Dragging,
}

#[derive(Debug, Clone)]
struct ActiveGesture {
    id: JwGlassControlId,
    /// 按下时的容器内坐标,对位 `downRoot`。
    down_pos: GlassOffset,
    /// 按下时取到的控件布局原点,对位 `baseTopLeft`。
    base_top_left: GlassOffset,
    control_size: GlassSize,
    down_at_ms: u64,
    /// 上一帧坐标,对位 `lastRoot`/`currentRoot`。
    last_pos: GlassOffset,
    phase: GesturePhase,
}

/// 跨帧保存的交互状态: 拖拽宿主、各控件抬起动画、工具条折叠动画、
/// `collapsed`(初值 `true`,对位 `rememberSaveable { mutableStateOf(true) }`,
/// `JwImportGlassChrome.kt:408`)、`editingUrl`。
#[derive(Debug, Clone)]
pub struct JwGlassInteractionState {
    pub drag_host: JwGlassDragHostState,
    lift_motions: HashMap<JwGlassControlId, JwGlassLiftMotion>,
    pub toolbar_motion: JwGlassToolbarMotion,
    pub collapsed: bool,
    pub editing_url: bool,
    gesture: Option<ActiveGesture>,
    /// 上一帧指针按住态,用于只在"新按下"沿触发手势,避免取消/拖拽结束后
    /// 指针仍按住时在同一次物理按压中误开新手势(对位 `awaitFirstDown`
    /// 只在上一轮 `awaitEachGesture` 迭代结束后的新按下事件才会再次命中)。
    was_pointer_down: bool,
}

impl JwGlassInteractionState {
    pub fn new() -> Self {
        Self {
            drag_host: JwGlassDragHostState::new(),
            lift_motions: HashMap::new(),
            toolbar_motion: JwGlassToolbarMotion::new(),
            collapsed: true,
            editing_url: false,
            gesture: None,
            was_pointer_down: false,
        }
    }

    /// `JwImportGlassChrome.kt:409` `effectiveCollapsed = collapsed && !editingUrl`。
    pub fn effective_collapsed(&self) -> bool {
        effective_collapsed(self.collapsed, self.editing_url)
    }

    /// 当前控件是否处于拖拽中,转调 `drag_host.is_dragging`。
    pub fn is_dragging(&self, id: JwGlassControlId) -> bool {
        self.drag_host.is_dragging(id)
    }

    /// 当前控件的 liftScale 值;未出现过的控件按安卓默认 1f 取值
    /// (`JwImportGlassChrome.kt:232` 初值)。
    pub fn lift_value(&self, id: JwGlassControlId) -> f32 {
        self.lift_motions.get(&id).map(|m| m.value()).unwrap_or(1.0)
    }

    /// 当前工具条 expandProgress 值。
    pub fn toolbar_progress(&self) -> f32 {
        self.toolbar_motion.value()
    }

    /// 推进所有弹簧 `dt` 秒: 已出现过的控件按 `is_dragging` 重定 liftScale
    /// 目标,工具条按 `effective_collapsed` 重定 expandProgress 目标。
    /// 不在本帧手势涉及的控件也会推进(抬起动画松手后仍需回落到 1f)。
    pub fn advance_motions(&mut self, dt: f64) {
        for (id, motion) in self.lift_motions.iter_mut() {
            motion.advance(self.drag_host.is_dragging(*id), dt);
        }
        let effective = self.effective_collapsed();
        self.toolbar_motion.advance(effective, dt);
    }

    /// 确保某控件存在 liftScale 弹簧宿主(未拖拽过的控件按需惰性创建,
    /// 初值与 `JwGlassLiftMotion::new()` 一致,对位安卓 `liftScale` 初值 1f)。
    pub fn ensure_lift_motion(&mut self, id: JwGlassControlId) {
        self.lift_motions.entry(id).or_default();
    }

    /// 处理一帧指针输入,推进手势状态机,返回本帧是否命中点击。
    ///
    /// 消费顺序逐一对位 `JwImportGlassChrome.kt:261-300`:
    /// 1. 等待长按阶段: 先查释放(`evaluate_long_press_window(true, _)` 恒
    ///    `CancelledByRelease`,对位 :270-271 先于 :272-276 的判定顺序)→ 算一次
    ///    点击,不移动,手势结束;
    /// 2. 仍按住但越过 `touchSlop`(:272-276)→ `CancelledBySlop`,手势结束,
    ///    不拖拽也不算点击;
    /// 3. 仍按住且到达长按阈值(:278 自然超时)→ `Triggered`,置顶
    ///    (`bringToFront`,:284)、置拖拽态(:285)、转入拖拽阶段;
    /// 4. 拖拽阶段: 位移按 `clampOffset` 钳制跟随(:296-306);释放结束拖拽
    ///    (:308)且该次释放不算点击(:261 判定只在等待阶段生效,拖拽阶段的
    ///    `pointerInput` 循环消费了后续事件,:292 `it.consume()`,不会再触发
    ///    外层 `clickable`)。
    ///
    /// 折叠按钮(`ToggleCollapse`)命中点击时按 `toggle_collapsed` 语义翻转
    /// `collapsed`(:558-559)。
    pub fn process_frame(&mut self, input: &JwGlassFrameInput) -> JwGlassFrameOutcome {
        self.drag_host.container_size = input.container_size;
        self.drag_host.safe_top = input.safe_top;
        self.drag_host.safe_bottom = input.safe_bottom;
        self.drag_host.safe_start = input.safe_start;
        self.drag_host.safe_end = input.safe_end;
        // 布局或窗口变化后重新钳制驻留位置，控件之间不互相挤占布局。
        for (id, rect) in &input.control_rects {
            let offset = self.drag_host.offset_of(*id);
            if offset != GlassOffset::ZERO {
                let clamped = self.drag_host.clamp_offset(offset, rect.origin, rect.size);
                self.drag_host.set_offset(*id, clamped);
            }
        }
        if input.pointer_pos.is_none() {
            self.cancel_gesture();
            self.was_pointer_down = input.pointer_down;
            return JwGlassFrameOutcome { clicked: None };
        }

        let mut clicked = None;
        let mut gesture = self.gesture.take();

        match gesture.take() {
            None => {
                if input.pointer_down && !self.was_pointer_down {
                    if let Some(pos) = input.pointer_pos {
                        if let Some((id, rect)) = hit_test(&input.control_rects, pos, self) {
                            self.ensure_lift_motion(id);
                            gesture = Some(ActiveGesture {
                                id,
                                down_pos: pos,
                                base_top_left: rect.origin,
                                control_size: rect.size,
                                down_at_ms: input.now_ms,
                                last_pos: pos,
                                phase: GesturePhase::Waiting,
                            });
                        }
                    }
                }
            }
            Some(mut g) => match g.phase {
                GesturePhase::Waiting => {
                    if !input.control_rects.iter().any(|(id, _)| *id == g.id) {
                        // 控件卸载、禁用拖拽或进入地址编辑态时终止等待。
                    } else if !input.pointer_down {
                        debug_assert_eq!(
                            evaluate_long_press_window(true, false),
                            LongPressOutcome::CancelledByRelease
                        );
                        clicked = input.pointer_pos.and_then(|pos| {
                            hit_test(&input.control_rects, pos, self)
                                .filter(|(id, _)| *id == g.id)
                                .map(|(id, _)| id)
                        });
                    } else {
                        let pos = input.pointer_pos.unwrap_or(g.last_pos);
                        g.last_pos = pos;
                        let dx = pos.x - g.down_pos.x;
                        let dy = pos.y - g.down_pos.y;
                        let slop_exceeded = (dx * dx + dy * dy).sqrt() > TOUCH_SLOP_PX;
                        if slop_exceeded {
                            debug_assert_eq!(
                                evaluate_long_press_window(false, true),
                                LongPressOutcome::CancelledBySlop
                            );
                        } else if input.now_ms.saturating_sub(g.down_at_ms) >= LONG_PRESS_TIMEOUT_MS
                        {
                            debug_assert_eq!(
                                evaluate_long_press_window(false, false),
                                LongPressOutcome::Triggered
                            );
                            self.drag_host.bring_to_front(g.id);
                            self.drag_host.set_dragging(g.id, true);
                            g.phase = GesturePhase::Dragging;
                            gesture = Some(g);
                        } else {
                            gesture = Some(g);
                        }
                    }
                }
                GesturePhase::Dragging => {
                    if let Some((_, base)) = input.control_rects.iter().find(|(id, _)| *id == g.id)
                    {
                        g.base_top_left = base.origin;
                        g.control_size = base.size;
                    }
                    if !input.pointer_down || !input.control_rects.iter().any(|(id, _)| *id == g.id)
                    {
                        self.drag_host.set_dragging(g.id, false);
                    } else {
                        let pos = input.pointer_pos.unwrap_or(g.last_pos);
                        let delta = GlassOffset::new(pos.x - g.last_pos.x, pos.y - g.last_pos.y);
                        g.last_pos = pos;
                        if delta.x != 0.0 || delta.y != 0.0 {
                            let current = self.drag_host.offset_of(g.id);
                            let updated = self.drag_host.clamp_offset(
                                GlassOffset::new(current.x + delta.x, current.y + delta.y),
                                g.base_top_left,
                                g.control_size,
                            );
                            self.drag_host.set_offset(g.id, updated);
                        }
                        gesture = Some(g);
                    }
                }
            },
        }

        self.gesture = gesture;
        self.was_pointer_down = input.pointer_down;

        if let Some(id) = clicked {
            if id == JwGlassControlId::ToggleCollapse {
                self.collapsed = toggle_collapsed(self.collapsed, self.editing_url);
            }
        }

        JwGlassFrameOutcome { clicked }
    }

    pub fn cancel_gesture(&mut self) {
        if let Some(g) = self.gesture.take() {
            self.drag_host.set_dragging(g.id, false);
        }
    }

    pub fn pointer_was_down(&self) -> bool {
        self.was_pointer_down
    }

    pub fn advance_lift_motions(&mut self, dt: f64) {
        for (id, motion) in &mut self.lift_motions {
            motion.advance(self.drag_host.is_dragging(*id), dt);
        }
    }

    pub fn needs_repaint(&self) -> bool {
        self.gesture.is_some()
            || self.lift_motions.iter().any(|(id, motion)| {
                (motion.value() - crate::render::jw_glass::lift_scale_target(self.is_dragging(*id)))
                    .abs()
                    > 0.0001
            })
    }

    /// 布局矩形与指针都在容器坐标中；视觉放大和拖动后的区域共同参与命中。
    pub fn visual_rect(&self, id: JwGlassControlId, base: GlassRect) -> GlassRect {
        let lift = self.lift_value(id);
        let offset = self.drag_host.offset_of(id);
        GlassRect {
            origin: GlassOffset::new(
                base.origin.x + offset.x.round() - base.size.width as f32 * (lift - 1.0) / 2.0,
                base.origin.y + offset.y.round() - base.size.height as f32 * (lift - 1.0) / 2.0,
            ),
            size: GlassSize::new(
                (base.size.width as f32 * lift).round() as i32,
                (base.size.height as f32 * lift).round() as i32,
            ),
        }
    }
}

impl Default for JwGlassInteractionState {
    fn default() -> Self {
        Self::new()
    }
}

/// 命中测试: 返回命中矩形中 `z_order_of` 最大者;同分按给定顺序取最后一个
/// (调用方按自身绘制顺序声明 `control_rects`,后声明者在同分时视为更上层)。
fn hit_test(
    rects: &[(JwGlassControlId, GlassRect)],
    point: GlassOffset,
    state: &JwGlassInteractionState,
) -> Option<(JwGlassControlId, GlassRect)> {
    let mut best: Option<(JwGlassControlId, GlassRect, f32)> = None;
    for (id, rect) in rects {
        if state.visual_rect(*id, *rect).contains(point) {
            let z = state.drag_host.z_order_of(*id);
            let replace = match &best {
                None => true,
                Some((_, _, best_z)) => z >= *best_z,
            };
            if replace {
                best = Some((*id, *rect, z));
            }
        }
    }
    best.map(|(id, rect, _)| (id, rect))
}

/// 从 egui 输入取指针位置/按住态/当前时刻的薄适配层,不含任何手势判定逻辑。
///
/// `container_rect` 为容器在屏幕(或所在裁剪层)坐标系中的矩形,
/// `control_rects` 为各控件在同一坐标系下的矩形;本函数只做坐标平移到
/// 容器内相对坐标与单位换算(秒转毫秒),不触碰 `JwGlassInteractionState`。
pub fn frame_input_from_egui(
    ui: &egui::Ui,
    container_rect: egui::Rect,
    control_rects: &[(JwGlassControlId, egui::Rect)],
    safe_top: f32,
    safe_bottom: f32,
    safe_start: f32,
    safe_end: f32,
) -> JwGlassFrameInput {
    let (pointer_down, pointer_pos_screen, now_secs) = ui.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()),
            i.time,
        )
    });
    let pointer_pos = pointer_pos_screen
        .map(|p| GlassOffset::new(p.x - container_rect.min.x, p.y - container_rect.min.y));
    let rects = control_rects
        .iter()
        .map(|(id, rect)| {
            let origin = GlassOffset::new(
                rect.min.x - container_rect.min.x,
                rect.min.y - container_rect.min.y,
            );
            let size = GlassSize::new(rect.width().round() as i32, rect.height().round() as i32);
            (*id, GlassRect::new(origin, size))
        })
        .collect();
    JwGlassFrameInput {
        pointer_pos,
        pointer_down,
        now_ms: (now_secs * 1000.0).round() as u64,
        control_rects: rects,
        container_size: GlassSize::new(
            container_rect.width().round() as i32,
            container_rect.height().round() as i32,
        ),
        safe_top,
        safe_bottom,
        safe_start,
        safe_end,
    }
}
