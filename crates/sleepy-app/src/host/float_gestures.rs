//! host-runtime 义务 13: 真实手势输入平台面 — 浮卡长按/拖拽/贴边判定。
//! 基线(b356e2349) FloatOccurrence.kt:367-457 continuousFloatLift:
//! 长按等待段不消费(越 slop = 滚动劫走全程静默), 超时浮起; 浮起死区
//! 2×touchSlop(自锚点累计), 越区首帧一次性补齐累计位移; 早松且位移
//! 不超 slop = 轻点。浮卡自身 detectDragGestures(:495-509): 单 slop
//! 认领, 首帧位移扣 overSlop 保持最初抓取点。onDragStart 锚点快照
//! (CourseTableView.kt:1284-1291), onDrag 逐帧 delta + applyFloatSnap,
//! onDrop = commitFloatDrop(:790-843), Submit 前 begin_move_submit
//! 收拖拽钉吸附位(issue #276)。边缘驻留 50ms 步进(:857-908)消费
//! edge_dwell_step 单点。空档按下 dismissFloatOnOutsidePress(:330-345)。
//! 桌面缝: egui 逻辑点对位 dp; 长按/驻留计时由 egui 帧输入时间驱动
//! (帧粒度, 真机手感归 CI 冒烟)。常量: longPressTimeoutMillis=400 /
//! touchSlop=8dp 为 Android ViewConfiguration 默认档。

use crate::screens::schedule::float_drag::{
    apply_float_snap, commit_float_drop, edge_dwell_step, float_edge_direction,
    record_drag_direction, CourseFloatState, EdgeDwell, FloatCommitDecision, FloatGridContext,
    FloatLift, FLOAT_EDGE_DWELL_STEP_MS,
};
use sleepy_core::model::Course;

/// Android ViewConfiguration 默认长按超时(ms)。
pub const LONG_PRESS_TIMEOUT_MS: f64 = 400.0;
/// Android ViewConfiguration scaledTouchSlop 默认档(dp)。
pub const TOUCH_SLOP_DP: f32 = 8.0;

/// 网格卡命中(长按浮起入口): 课程 + liftCourse 几何产物。
#[derive(Debug, Clone)]
pub struct GridCardHit {
    pub course: Course,
    pub lift: FloatLift,
}

/// 宿主从 egui 输入采出的一拍指针样本(逻辑点 = dp 对位)。
/// hit 仅在按下拍供给(命中判定归宿主绘制层)。
#[derive(Debug, Clone)]
pub struct PointerSample {
    pub pos: egui::Pos2,
    pub time_ms: f64,
    pub pressed: bool,
    pub hit: Option<GridCardHit>,
}

/// 手势副产物(落库/编辑页回调归数据管线批, 本层只报事件)。
#[derive(Debug, Clone, PartialEq)]
pub enum GestureEffect {
    /// 轻点课程卡(onTap → 课程详情, 消费归宿主)。
    Tap,
    /// 长按超时浮起。
    Lifted,
    /// 入拖拽(锚点已快照)。
    DragStarted,
    /// 松手落点判定产物(Submit 已 begin_move_submit 钉吸附位)。
    Dropped(FloatCommitDecision),
    /// 空档按下收层。
    Dismissed,
    /// 边缘驻留翻页(dir = 周增量)。
    WeekBumped(i32),
}

/// 一次按下的手势阶段。
#[derive(Debug, Clone)]
enum Phase {
    Idle,
    /// 长按等待段(网格卡起手): 不消费, 越 slop 即让位滚动。
    WaitLongPress {
        down: egui::Pos2,
        down_ms: f64,
        last: egui::Pos2,
        // 装箱: 该变体内联时至少 384 字节(GridCardHit 带整条 Course), 其余变体最多
        // 32 字节, Phase 的每个值都要按最大变体占位; 装箱只改存放位置, 取值不变。
        hit: Box<GridCardHit>,
    },
    /// 浮起死区段: 已认领, 累计越 2×slop 入拖拽并补齐位移。
    LiftDeadzone {
        anchor: egui::Pos2,
    },
    /// 浮卡起手待认领: 单 slop, 首帧扣 overSlop。
    CardPending {
        down: egui::Pos2,
    },
    /// 拖拽中: 逐帧 delta + 驻留计时。
    Dragging {
        last: egui::Pos2,
        last_dwell_ms: f64,
        dwell: EdgeDwell,
    },
    /// 被滚动/他方劫走: 全程静默直到松手。
    Stolen,
}

/// 浮卡手势宿主: ShellApp 每拍指针样本喂 on_pointer,
/// 状态真源 = CourseFloatState(归位循环写回的同一容器)。
#[derive(Debug, Clone)]
pub struct FloatGestureHost {
    phase: Phase,
    max_week: i32,
}

impl Default for FloatGestureHost {
    fn default() -> Self {
        Self::new()
    }
}

impl FloatGestureHost {
    pub fn new() -> Self {
        Self {
            phase: Phase::Idle,
            max_week: 0,
        }
    }

    /// 学期最大周(数据管线注入; 边界判定消费 edge_dwell_step 单点)。
    pub fn set_max_week(&mut self, max_week: i32) {
        self.max_week = max_week;
    }

    /// 没有指针事件的帧也重采样按压位置, 时间只读 egui 输入。
    pub fn frame_sample(
        &self,
        input: &egui::InputState,
        origin: egui::Pos2,
    ) -> Option<PointerSample> {
        if !matches!(
            self.phase,
            Phase::WaitLongPress { .. } | Phase::Dragging { .. }
        ) {
            return None;
        }
        Some(PointerSample {
            pos: input.pointer.interact_pos()? - origin.to_vec2(),
            time_ms: input.time * 1000.0,
            pressed: input.pointer.primary_down(),
            hit: None,
        })
    }

    /// 挂起期间请求下一次计时帧; 松手、收层后停止请求。
    pub fn repaint_after(
        &self,
        state: &CourseFloatState,
        now_ms: f64,
    ) -> Option<std::time::Duration> {
        let remaining = match self.phase {
            Phase::WaitLongPress { down_ms, .. } => LONG_PRESS_TIMEOUT_MS - (now_ms - down_ms),
            Phase::Dragging { last_dwell_ms, .. } if state.active() && state.dragging => {
                FLOAT_EDGE_DWELL_STEP_MS as f64 - (now_ms - last_dwell_ms)
            }
            _ => return None,
        };
        Some(std::time::Duration::from_secs_f64(
            remaining.max(0.0) / 1000.0,
        ))
    }

    pub fn on_pointer(
        &mut self,
        state: &mut CourseFloatState,
        ctx: &FloatGridContext<'_>,
        max_week: i32,
        sample: PointerSample,
    ) -> Vec<GestureEffect> {
        self.max_week = max_week;
        let mut effects = Vec::new();
        if !state.active()
            && matches!(
                self.phase,
                Phase::LiftDeadzone { .. } | Phase::CardPending { .. } | Phase::Dragging { .. }
            )
        {
            self.phase = Phase::Idle;
        }
        match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::Idle => {
                if sample.pressed {
                    self.begin_press(state, ctx, &sample, &mut effects);
                }
            }
            Phase::WaitLongPress {
                down,
                down_ms,
                last,
                hit,
            } => {
                if !sample.pressed {
                    // 早松: 位移不超 slop = 轻点, 否则静默(基线 releasedEarly)。
                    if (last - down).length() <= TOUCH_SLOP_DP {
                        effects.push(GestureEffect::Tap);
                    }
                } else if (sample.pos - down).length() > TOUCH_SLOP_DP {
                    // 超时前越 slop → 滚动劫走, 全程静默。
                    self.phase = Phase::Stolen;
                } else if sample.time_ms - down_ms >= LONG_PRESS_TIMEOUT_MS {
                    // 超时到达 = 浮起; 死区锚 = 浮起时刻位置(root 系对位)。
                    state.lift(hit.course.clone(), hit.lift);
                    effects.push(GestureEffect::Lifted);
                    self.phase = Phase::LiftDeadzone { anchor: sample.pos };
                } else {
                    self.phase = Phase::WaitLongPress {
                        down,
                        down_ms,
                        last: sample.pos,
                        hit,
                    };
                }
            }
            Phase::LiftDeadzone { anchor } => {
                if !sample.pressed {
                    // 浮起后未移动即松手 → 卡保持浮起(基线什么都不做)。
                } else {
                    let accumulated = sample.pos - anchor;
                    if accumulated.length() > TOUCH_SLOP_DP * 2.0 {
                        self.start_drag(state, ctx, accumulated, &sample, &mut effects);
                    } else {
                        self.phase = Phase::LiftDeadzone { anchor };
                    }
                }
            }
            Phase::CardPending { down } => {
                if !sample.pressed {
                    // 浮卡上轻点: 基线 detectDragGestures 无 tap 语义, 静默。
                } else {
                    let accumulated = sample.pos - down;
                    if accumulated.length() > TOUCH_SLOP_DP {
                        // 首帧扣 overSlop: 主轴钳到 slop, 副轴分量保留
                        // (Compose awaitTouchSlopOrCancellation 同口径)。
                        let first = clamp_dominant_to_slop(accumulated);
                        self.start_drag(state, ctx, first, &sample, &mut effects);
                    } else {
                        self.phase = Phase::CardPending { down };
                    }
                }
            }
            Phase::Dragging {
                last,
                last_dwell_ms,
                mut dwell,
            } => {
                if !sample.pressed {
                    // 抬手/终结 → commitFloatDrop(合法落点与弹回同一判定)。
                    let decision = commit_float_drop(state, ctx);
                    if matches!(decision, FloatCommitDecision::Submit { .. }) {
                        state.begin_move_submit();
                    }
                    effects.push(GestureEffect::Dropped(decision));
                } else {
                    let delta = sample.pos - last;
                    if delta != egui::Vec2::ZERO {
                        self.apply_drag(state, ctx, delta, &sample, &mut effects);
                    }
                    // 方向变化即清旧计时, 不把之前的空档算到新边缘上。
                    let mut last_dwell_ms = last_dwell_ms;
                    let dir = self.edge_dir(state, ctx, &sample);
                    if dir != dwell.held || dir == 0 || self.max_week <= 0 {
                        dwell = EdgeDwell {
                            held: dir,
                            elapsed: 0,
                        };
                        last_dwell_ms = sample.time_ms;
                        state.stop_edge_paging();
                    }
                    state.edge_dir = if self.max_week > 0 { dir } else { 0 };
                    // 50ms 重采样, 同一帧最多换一次宿主, 新页重新满驻留。
                    while dir != 0
                        && self.max_week > 0
                        && sample.time_ms - last_dwell_ms >= FLOAT_EDGE_DWELL_STEP_MS as f64
                    {
                        last_dwell_ms += FLOAT_EDGE_DWELL_STEP_MS as f64;
                        let bump = edge_dwell_step(state, &mut dwell, dir, self.max_week);
                        if let Some(bump) = bump {
                            effects.push(GestureEffect::WeekBumped(bump));
                        }
                        if bump.is_some() || state.edge_blocked != 0 {
                            dwell = EdgeDwell {
                                held: dir,
                                elapsed: 0,
                            };
                            last_dwell_ms = sample.time_ms;
                            break;
                        }
                    }
                    self.phase = Phase::Dragging {
                        last: sample.pos,
                        last_dwell_ms,
                        dwell,
                    };
                }
            }
            Phase::Stolen => {
                if sample.pressed {
                    self.phase = Phase::Stolen;
                }
            }
        }
        effects
    }

    /// 按下分派: 浮卡上 → 待认领; 空档 → 收层; 网格卡 → 长按等待。
    fn begin_press(
        &mut self,
        state: &mut CourseFloatState,
        _ctx: &FloatGridContext<'_>,
        sample: &PointerSample,
        effects: &mut Vec<GestureEffect>,
    ) {
        if state.course.is_some() {
            if state.dragging {
                return;
            }
            let on_card = sample.pos.x >= state.x
                && sample.pos.x < state.x + state.width
                && sample.pos.y >= state.y
                && sample.pos.y < state.y + state.height;
            let on_popup = state
                .popup_bounds_list()
                .iter()
                .any(|b| b.contains(sample.pos.x, sample.pos.y));
            if on_card {
                self.phase = Phase::CardPending { down: sample.pos };
            } else if !on_popup {
                // dismissFloatOnOutsidePress(:330-345): 空档按下收层。
                state.dismiss();
                effects.push(GestureEffect::Dismissed);
            }
            return;
        }
        if let Some(hit) = sample.hit.clone() {
            self.phase = Phase::WaitLongPress {
                down: sample.pos,
                down_ms: sample.time_ms,
                last: sample.pos,
                hit: Box::new(hit),
            };
        }
    }

    /// onDragStart 锚点快照(CourseTableView.kt:1284-1291)。
    fn start_drag(
        &mut self,
        state: &mut CourseFloatState,
        ctx: &FloatGridContext<'_>,
        delta: egui::Vec2,
        sample: &PointerSample,
        effects: &mut Vec<GestureEffect>,
    ) {
        state.dragging = true;
        state.last_drag_dir_y = 0;
        state.drag_origin_cx = state.x + state.width / 2.0;
        state.anchor_root_left_px = ctx.anchor_root_left_px;
        // 滚动量快照: 桌面课表页暂无滚动容器, 0 对位(滚动接缝归数据管线批)。
        state.anchor_scroll_dp = 0.0;
        self.apply_drag(state, ctx, delta, sample, effects);
        let dir = self.edge_dir(state, ctx, sample);
        self.phase = Phase::Dragging {
            last: sample.pos,
            last_dwell_ms: sample.time_ms,
            dwell: EdgeDwell {
                held: dir,
                elapsed: 0,
            },
        };
        effects.push(GestureEffect::DragStarted);
    }

    /// onDrag(:1288-1296): 纵向倾向 → 位移 → 吸附投影(卡随投影走)。
    fn apply_drag(
        &mut self,
        state: &mut CourseFloatState,
        ctx: &FloatGridContext<'_>,
        delta: egui::Vec2,
        sample: &PointerSample,
        _effects: &mut Vec<GestureEffect>,
    ) {
        record_drag_direction(state, delta.y);
        state.x += delta.x;
        state.y += delta.y;
        state.drag_pointer_root_x = Some(sample.pos.x);
        apply_float_snap(state, ctx);
    }

    /// currentFloatEdgeDirection(:706-713): 手指 root X 换算 dp 后取向外值。
    fn edge_dir(
        &self,
        state: &CourseFloatState,
        ctx: &FloatGridContext<'_>,
        sample: &PointerSample,
    ) -> i32 {
        let finger_dp = (sample.pos.x - ctx.anchor_root_left_px) / ctx.density;
        float_edge_direction(
            state.x + state.width / 2.0,
            Some(finger_dp),
            state.drag_origin_cx,
            ctx.max_width,
        )
    }
}

/// Compose overSlop 口径: 主轴(绝对值大者)钳到 ±slop, 副轴分量保留。
fn clamp_dominant_to_slop(v: egui::Vec2) -> egui::Vec2 {
    if v.x.abs() >= v.y.abs() {
        egui::vec2(v.x.signum() * TOUCH_SLOP_DP.min(v.x.abs()), v.y)
    } else {
        egui::vec2(v.x, v.y.signum() * TOUCH_SLOP_DP.min(v.y.abs()))
    }
}
