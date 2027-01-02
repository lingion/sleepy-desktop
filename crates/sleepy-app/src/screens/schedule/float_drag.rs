//! 浮卡拖拽纯决策层(screens-1) — 冻结基线 b356e2349:
//! FloatDragGeometry.kt(边缘判向/页组合判据) + FloatOccurrence.kt(CourseFloatState
//! 状态机/scrim/blur) + EdgePeek.kt(常量与 peek 公式) + CourseTableView.kt
//! :681-1010(浮起几何/吸附投影/松手提交/边缘驻留/纵向自动滚动) +
//! :1314-1317(dragDimmed) + :1492(末列浮框竖排)。
//!
//! 移植边界(报告记录):
//! - Compose modifier/协程/Animatable 渲染接线不移植, 只移决策; 弹簧归位以
//!   return_tick 计数接缝表达(宿主渲染层消费)。
//! - FLOAT_PAGE_EASING 只保存 CubicBezier 四控制点, 曲线求值归渲染层。
//! - Kotlin `course === anchored` 引用相等在 Rust 无对应, 归位门闩由宿主按
//!   身份(id)+dragging 判定(本层不持协程)。
//! - 几何复用 grid.rs GridGeometry/long_break_card_height_dp, 不复制实现。

use std::collections::HashMap;

use sleepy_core::model::Course;

use super::grid::{long_break_card_height_dp, GridGeometry};

// ---- EdgePeek.kt:44-62 常量单一真源 ----

pub const FLOAT_EDGE_ZONE_DP: f32 = 10.0;
pub const FLOAT_EDGE_DWELL_MS: i64 = 500;
pub const FLOAT_EDGE_DWELL_STEP_MS: i64 = 50;
pub const FLOAT_PAGE_ANIM_MS: i64 = 300;
pub const FLOAT_SNAP_ANIM_MS: i64 = 150;
pub const FLOAT_PEEK_FADE_START: f32 = 0.35;
pub const FLOAT_PEEK_ENTER_SCALE: f32 = 1.10;
pub const FLOAT_EDGE_SLOP_DP: f32 = 8.0;

/// CubicBezierEasing(0.1,0.1,0,1)(EdgePeek.kt:62) — 控制点快照, 求值归渲染层。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierEasing {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

pub const FLOAT_PAGE_EASING: CubicBezierEasing = CubicBezierEasing {
    x1: 0.1,
    y1: 0.1,
    x2: 0.0,
    y2: 1.0,
};

/// SleepyTheme.Alpha.dragDim(Theme.kt:400)。
pub const FLOAT_DRAG_DIM_ALPHA: f32 = 0.38;

/// 末列竖排浮框上下留白(CourseTableView.kt:1498 popupOffset=d(36f))。
pub const FLOAT_MENU_POPUP_OFFSET_DP: f32 = 36.0;

// ---- FloatDragGeometry.kt 纯函数 ----

/// floatEdgeDirection(:31-39): 手指/中心取向外值(Launcher3 语义), 非卡片边界。
/// |center-origin| < slop(8dp) 恒 0 — 防原地长按/纵向移动误翻。
pub fn float_edge_direction(
    center_x: f32,
    finger_x: Option<f32>,
    origin_x: f32,
    width: f32,
) -> i32 {
    if (center_x - origin_x).abs() < FLOAT_EDGE_SLOP_DP {
        return 0;
    }
    let pointer = finger_x.unwrap_or(center_x);
    if pointer.min(center_x) < FLOAT_EDGE_ZONE_DP {
        -1
    } else if pointer.max(center_x) > width - FLOAT_EDGE_ZONE_DP {
        1
    } else {
        0
    }
}

/// shouldComposeFloatDragPage(:42-43): 视口邻页或拖拽来源页才运行重网格。
pub fn should_compose_float_drag_page(
    page_week: i32,
    viewport_week: i32,
    dragging: bool,
    drag_host_week: i32,
) -> bool {
    (page_week - viewport_week).abs() <= 1 || (dragging && page_week == drag_host_week)
}

// ---- FloatOccurrence.kt:296-300 scrim/blur ----

/// scrimAlphaFor: API 31+ 高斯模糊可用 → 遮罩 0.12, 否则 0.35 兜底。
pub fn scrim_alpha_for(sdk_int: i32) -> f32 {
    if sdk_int >= 31 {
        0.12
    } else {
        0.35
    }
}

/// floatBlurRadiusDp: 宿主页浮起且未拖拽时网格内容层为 20dp, 其余 0。
/// glass_host::neutral_blur 消费此判据，捕获网格后复用高斯通道并中性合成。
/// 半径先乘像素密度，再经 HWUI radius-to-sigma；详见 docs/float-card-rest.md。
pub fn float_blur_radius_dp(active: bool, dragging: bool) -> f32 {
    if active && !dragging {
        20.0
    } else {
        0.0
    }
}

/// 浮起遮罩显隐判据(批次 2 G07-059 接线: 对位 CourseTableView.kt:1403-1416
/// `AnimatedVisibility(visible = floatState.active && !floatState.dragging &&
/// currentWeek == floatState.week)`)。glass_host::neutral_blur 负责同一 effects
/// 弹簧的半径与遮罩过渡，拖拽立即归零；本函数保留未动画化的目标判据。
pub fn float_scrim_visible(state: &CourseFloatState, current_week: i32) -> bool {
    state.active() && !state.dragging && state.week == current_week
}

// ---- EdgePeek.kt:78-103 peek 公式 ----

/// alpha(:79-84): progress<=0 恒 0(#274); blocked 静止 0.35;
/// <35% 透明; 否则 (progress-0.35)/0.65 钳 0..1。
pub fn float_edge_peek_alpha(progress: f32, blocked: bool) -> f32 {
    if progress <= 0.0 {
        0.0
    } else if blocked {
        0.35
    } else if progress < FLOAT_PEEK_FADE_START {
        0.0
    } else {
        ((progress - FLOAT_PEEK_FADE_START) / (1.0 - FLOAT_PEEK_FADE_START)).clamp(0.0, 1.0)
    }
}

/// shrink(:85): blocked 恒 1; 否则 1.10 - 0.10×clamp(progress)。
pub fn float_edge_peek_shrink(progress: f32, blocked: bool) -> f32 {
    if blocked {
        1.0
    } else {
        FLOAT_PEEK_ENTER_SCALE - (FLOAT_PEEK_ENTER_SCALE - 1.0) * progress.clamp(0.0, 1.0)
    }
}

/// 宽 56×scale(:94)。
pub fn float_edge_peek_width_dp(scale: f32) -> f32 {
    56.0 * scale
}

/// 外缘侧直角、内缘侧圆角 16×scale(:86-90) — 返回圆角半径, 左右取哪侧归渲染层。
pub fn float_edge_peek_corner_dp(scale: f32) -> f32 {
    16.0 * scale
}

/// transformOrigin x(:98): 左 peek 锚 0, 右 peek 锚 1。
pub fn float_edge_peek_origin_x(dir: i32) -> f32 {
    if dir < 0 {
        0.0
    } else {
        1.0
    }
}

// ---- 矩形(Compose Rect 语义: 右/下边半开) ----

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloatRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl FloatRect {
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Compose Rect.contains: left<=x<right && top<=y<bottom。
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

// ---- 落点/浮起参数 ----

/// OccurrenceDropTarget(FloatOccurrence.kt:70): 列下标(对 sortedDays)+起始节次+跨度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OccurrenceDropTarget {
    pub day_index: usize,
    pub start_node: i32,
    pub step: i32,
}

/// lift 参数包(FloatOccurrence.kt:244-255)。
#[derive(Debug, Clone, Copy)]
pub struct FloatLift {
    pub day: i32,
    pub week: i32,
    pub start_node: i32,
    pub end_node: i32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub is_grey: bool,
}

/// liftCourse 几何产物(CourseTableView.kt:691-701)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloatPlacement {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// D 契约分派结果(FloatOccurrence.kt:157-166): 无浮卡 Noop;
/// 无 pending 拉伸直接 Dismiss; 有 pending → Submit(走移动管线 resizeOnly)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingResizeOutcome {
    Noop,
    Dismiss,
    Submit { day: i32, node: i32, step: i32 },
}

/// commitFloatDrop 决策(CourseTableView.kt:790-843)。
/// Submit 由调用方先 begin_move_submit 收拖拽钉吸附位, 再走落库回调:
/// saved → dismiss, 否则 spring_float_back(C 契约)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatCommitDecision {
    Noop,
    Dismiss,
    SpringBack,
    Submit {
        day_index: usize,
        day: i32,
        start_node: i32,
        step: i32,
    },
}

/// 末列浮框布局(FloatMenuEdgeColumnTest / :1492)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatMenuLayout {
    Row,
    Stacked,
}

// ---- CourseFloatState(FloatOccurrence.kt:79-292) ----

/// 归位动画启动凭据(修复轮1 F1): 宿主渲染批以此为动画作用域取消键。
/// generation 单调递增, lift/spring_float_back/dismiss 都会翻新;
/// 旧凭据在 return_animation_admits 下必被拒, 即使 tick 数值回到同值(1→0→1)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReturnAnimationLaunch {
    pub generation: u64,
    pub return_tick: i32,
    pub course_id: i64,
}

/// 长按浮起状态容器 — 调用方持有, 翻页/周切换不丢。
/// Compose 专属字段(overlayDragOwner/Animatable/cardBounds 订阅)以值字段/计数接缝表达。
#[derive(Debug, Clone)]
pub struct CourseFloatState {
    pub course: Option<Course>,
    pub day: i32,
    pub week: i32,
    pub start_node: i32,
    pub end_node: i32,
    pub is_grey: bool,
    pub dragging: bool,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub origin_start_node: i32,
    pub origin_end_node: i32,
    pub origin_height: f32,
    pub origin_week: i32,
    pub edge_blocked: i32,
    pub edge_dir: i32,
    pub peek_progress: f32,
    pub anchor_root_left_px: f32,
    pub drag_origin_cx: f32,
    pub drag_pointer_root_x: Option<f32>,
    pub drag_host_week: i32,
    pub anchor_scroll_dp: f32,
    pub last_drag_dir_y: i32,
    pub chip_pending: bool,
    pub drop_target: Option<OccurrenceDropTarget>,
    pub snap_x: f32,
    pub snap_y: f32,
    pub snap_height: f32,
    pub return_tick: i32,
    /// 动画代次键(修复轮1 F1): 每次 lift/spring_float_back/dismiss 单调递增。
    /// 基线用 lift 归零 returnTick 重启 LaunchedEffect(CourseTableView.kt:655)取消旧
    /// 归位协程; 纯逻辑层无协程, 以代次键把「旧动画作废」落进接缝 — tick 序列 1→0→1
    /// 碰撞时仅比 tick 会误放行, 代次键仍拒绝。宿主渲染批以本键做取消判据。
    pub return_animation_gen: u64,
    pub card_bounds: Option<FloatRect>,
    pub popup_row_bounds: Option<FloatRect>,
    pub popup_edit_bounds: Option<FloatRect>,
    pub popup_delete_bounds: Option<FloatRect>,
}

impl Default for CourseFloatState {
    fn default() -> Self {
        Self {
            course: None,
            day: 1,
            week: 1,
            start_node: 1,
            end_node: 1,
            is_grey: false,
            dragging: false,
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
            origin_x: 0.0,
            origin_y: 0.0,
            origin_start_node: 1,
            origin_end_node: 1,
            origin_height: 0.0,
            origin_week: 1,
            edge_blocked: 0,
            edge_dir: 0,
            peek_progress: 0.0,
            anchor_root_left_px: 0.0,
            drag_origin_cx: 0.0,
            drag_pointer_root_x: None,
            drag_host_week: 1,
            anchor_scroll_dp: 0.0,
            last_drag_dir_y: 0,
            chip_pending: false,
            drop_target: None,
            snap_x: 0.0,
            snap_y: 0.0,
            snap_height: 0.0,
            return_tick: 0,
            return_animation_gen: 0,
            card_bounds: None,
            popup_row_bounds: None,
            popup_edit_bounds: None,
            popup_delete_bounds: None,
        }
    }
}

impl CourseFloatState {
    /// step(:100): (end-start+1) 至少 1。
    pub fn step(&self) -> i32 {
        (self.end_node - self.start_node + 1).max(1)
    }

    pub fn active(&self) -> bool {
        self.course.is_some()
    }

    /// ScheduleWeekPager.kt:42-54. An edge drop can precede pager settlement.
    pub fn sync_settled_week(&mut self, selected_week: i32, settled_week: Option<i32>) {
        if self.dragging {
            return;
        }
        if self.chip_pending {
            if settled_week != Some(selected_week) {
                return;
            }
            self.chip_pending = false;
        }
        if self.active() && self.week != selected_week {
            self.dismiss();
        }
    }

    /// spanChanged(:104): 当前跨度与拉起快照不同。
    pub fn span_changed(&self) -> bool {
        self.course.is_some()
            && (self.start_node != self.origin_start_node || self.end_node != self.origin_end_node)
    }

    /// lift(:244-280): 快照原位并清全部瞬态拖拽字段; returnTick 归零取消归位任务。
    /// 代次键递增: 归位中同 id 重 lift, 旧归位动画立即作废(基线靠协程取消, 此处落接缝)。
    pub fn lift(&mut self, course: Course, lift: FloatLift) {
        self.return_tick = 0;
        self.return_animation_gen += 1;
        self.course = Some(course);
        self.day = lift.day;
        self.week = lift.week;
        self.start_node = lift.start_node;
        self.end_node = lift.end_node;
        self.x = lift.x;
        self.y = lift.y;
        self.width = lift.width;
        self.height = lift.height;
        self.is_grey = lift.is_grey;
        self.origin_x = lift.x;
        self.origin_y = lift.y;
        self.origin_start_node = lift.start_node;
        self.origin_end_node = lift.end_node;
        self.origin_height = lift.height;
        self.origin_week = lift.week;
        self.drag_host_week = lift.week;
        self.dragging = false;
        self.edge_dir = 0;
        self.edge_blocked = 0;
        self.peek_progress = 0.0;
        self.last_drag_dir_y = 0;
        self.drop_target = None;
        self.snap_x = lift.x;
        self.snap_y = lift.y;
        self.snap_height = lift.height;
        self.card_bounds = None;
        self.clear_popup_bounds();
    }

    /// dismiss(:283-293): 收层清瞬态; 原位快照保留(下一张卡 lift 重写)。
    /// 代次键递增: 在途归位动画作废(基线 course===anchored 门闩翻 false 的等价物)。
    pub fn dismiss(&mut self) {
        self.return_animation_gen += 1;
        self.course = None;
        self.dragging = false;
        self.chip_pending = false;
        self.edge_dir = 0;
        self.edge_blocked = 0;
        self.peek_progress = 0.0;
        self.last_drag_dir_y = 0;
        self.drop_target = None;
        self.card_bounds = None;
        self.clear_popup_bounds();
    }

    /// revertSpan(:139-148): 位置/高度回拉起原样, snap 投影同步回原位。
    pub fn revert_span(&mut self) {
        self.start_node = self.origin_start_node;
        self.end_node = self.origin_end_node;
        self.y = self.origin_y;
        self.height = self.origin_height;
        self.snap_y = self.origin_y;
        self.snap_height = self.origin_height;
    }

    /// confirmPendingResizeBeforeDismiss 的决策部分(:157-166)。
    /// Submit 的落库回调: saved → dismiss, 否决 → revert_span(D 契约)。
    pub fn pending_resize_outcome(&self) -> PendingResizeOutcome {
        let Some(lifted) = &self.course else {
            return PendingResizeOutcome::Noop;
        };
        if !self.span_changed() {
            return PendingResizeOutcome::Dismiss;
        }
        PendingResizeOutcome::Submit {
            day: lifted.day,
            node: self.start_node,
            step: self.step(),
        }
    }

    /// springFloatBack(CourseTableView.kt:783-788): 收拖拽 + returnTick 自增唤醒宿主弹簧归位。
    /// 代次键递增: 新归位动画取代任何在途旧动画。
    pub fn spring_float_back(&mut self) {
        self.dragging = false;
        self.last_drag_dir_y = 0;
        self.drop_target = None;
        self.return_tick += 1;
        self.return_animation_gen += 1;
    }

    /// 归位动画启动凭据(CourseTableView.kt:655-659 LaunchedEffect(returnTick) 的纯逻辑面):
    /// returnTick>0 且有浮起卡时发出, 携代次+tick+课程身份快照。
    /// 宿主渲染批以此为动画作用域键: 每次凭据变化即取消旧作用域(LaunchedEffect 等价物)。
    pub fn return_animation_launch(&self) -> Option<ReturnAnimationLaunch> {
        let course = self.course.as_ref()?;
        if self.return_tick <= 0 {
            return None;
        }
        Some(ReturnAnimationLaunch {
            generation: self.return_animation_gen,
            return_tick: self.return_tick,
            course_id: course.id,
        })
    }

    /// 归位动画逐帧写回门闩(FloatOccurrence.kt:225/:231 `!dragging && course === anchored`
    /// 的纯逻辑等价): 代次相符(未被 lift/dismiss/新 spring 作废) + tick 相符 +
    /// 同 id 浮起 + 非拖拽, 四者同时成立才准写 x/y。
    pub fn return_animation_admits(&self, launch: &ReturnAnimationLaunch) -> bool {
        !self.dragging
            && self.return_animation_gen == launch.generation
            && self.return_tick == launch.return_tick
            && self.course.as_ref().map(|c| c.id) == Some(launch.course_id)
    }

    /// commitFloatDrop 提交前收拖拽(:826-833, issue #276):
    /// 松手瞬间退出拖拽与边缘指示, 卡片钉到吸附位等待落库回调。
    pub fn begin_move_submit(&mut self) {
        self.dragging = false;
        self.edge_dir = 0;
        self.edge_blocked = 0;
        self.peek_progress = 0.0;
        self.last_drag_dir_y = 0;
        self.x = self.snap_x;
        self.y = self.snap_y;
    }

    /// 边缘协程入口清场分支(:860-865): 非拖拽/无周界 → 清指示, 不启动计时。
    pub fn stop_edge_paging(&mut self) {
        self.edge_dir = 0;
        self.edge_blocked = 0;
        self.peek_progress = 0.0;
    }

    /// popupBoundsList(:186-187): listOfNotNull(row, edit, delete) 保序。
    pub fn popup_bounds_list(&self) -> Vec<FloatRect> {
        [
            self.popup_row_bounds,
            self.popup_edit_bounds,
            self.popup_delete_bounds,
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// popupBounds(:194-200): 槽位并集包围盒。
    pub fn popup_bounds(&self) -> Option<FloatRect> {
        self.popup_bounds_list()
            .into_iter()
            .reduce(|acc, r| FloatRect {
                left: acc.left.min(r.left),
                top: acc.top.min(r.top),
                right: acc.right.max(r.right),
                bottom: acc.bottom.max(r.bottom),
            })
    }

    pub fn clear_popup_bounds(&mut self) {
        self.popup_row_bounds = None;
        self.popup_edit_bounds = None;
        self.popup_delete_bounds = None;
    }
}

/// onDrag 纵向倾向记录(:1289-1291): |dy|>0.5 才改向。
pub fn record_drag_direction(state: &mut CourseFloatState, delta_y: f32) {
    if delta_y > 0.5 {
        state.last_drag_dir_y = 1;
    } else if delta_y < -0.5 {
        state.last_drag_dir_y = -1;
    }
}

// ---- 网格上下文(宿主几何注入; 全部 dp, density 只用于 px 口径换算) ----

pub struct FloatGridContext<'a> {
    pub time_w: f32,
    pub gap_w: f32,
    pub col_w: f32,
    pub anchor_root_left_px: f32,
    pub max_width: f32,
    pub density: f32,
    pub sorted_days: &'a [i32],
    /// floatGridNodes(:668-670): 可见非占位行的 nodeStart, 保持行序。
    pub visible_nodes: &'a [i32],
    pub row_index_of: &'a HashMap<i32, usize>,
    pub geometry: &'a GridGeometry,
    pub row_h: f32,
    pub meal_gap_extra: f32,
    pub gap_h: f32,
}

impl FloatGridContext<'_> {
    fn y_of_node_row(&self, row_idx: usize) -> f32 {
        self.geometry
            .y_of_rows(row_idx as f32, self.row_h, self.meal_gap_extra)
    }

    fn slot_span_height(&self, row_idx: usize, steps: i32) -> f32 {
        // grid.rs natural_span 是权重域; Kotlin naturalSpan 已含 rowH → 此处乘 row_h 还原 dp。
        let natural = (self.geometry.natural_span((row_idx as i32 + steps) as f32)
            - self.geometry.natural_span(row_idx as f32))
            * self.row_h;
        long_break_card_height_dp(natural, self.gap_h, 0.0)
    }

    /// currentFloatEdgeDirection(:706-713): 手指 root X 换算网格 dp 后与中心取向外值。
    fn edge_direction(&self, state: &CourseFloatState) -> i32 {
        let pointer_x = state
            .drag_pointer_root_x
            .map(|px| (px - self.anchor_root_left_px) / self.density);
        float_edge_direction(
            state.x + state.width / 2.0,
            pointer_x,
            state.drag_origin_cx,
            self.max_width,
        )
    }

    /// 顶边最近节次(:731-734): minByOrNull 距离, 平局取先出现者(Rust min_by_key 同语义)。
    fn nearest_start_node(&self, card_top_dp: f32) -> Option<i32> {
        let card_top_px = card_top_dp * self.density;
        self.visible_nodes.iter().copied().min_by_key(|node| {
            let dist = match self.row_index_of.get(node) {
                Some(&idx) => (self.y_of_node_row(idx) * self.density - card_top_px).abs(),
                None => f32::MAX,
            };
            dist.to_bits()
        })
    }
}

/// liftCourse 几何(:691-701): 列节奏 x、yOfRows(nodeIdx)、整格口径卡高(非 ownTime frac)。
pub fn float_lift_placement(
    day_index: usize,
    node_index: usize,
    steps: usize,
    ctx: &FloatGridContext<'_>,
) -> FloatPlacement {
    FloatPlacement {
        x: ctx.time_w + ctx.gap_w + (ctx.col_w + ctx.gap_w) * day_index as f32,
        y: ctx.y_of_node_row(node_index),
        width: ctx.col_w,
        height: ctx.slot_span_height(node_index, steps as i32),
    }
}

/// projectFloatDrop(:714-737): 中心比例 floor 钳列; 边缘带/外界不投影(退回跟手);
/// 顶边最近节次; 跨度越末节 → null。
pub fn project_float_drop(
    state: &CourseFloatState,
    ctx: &FloatGridContext<'_>,
) -> Option<OccurrenceDropTarget> {
    let center_ratio =
        (state.x + state.width / 2.0 - ctx.time_w - ctx.gap_w) / (ctx.col_w + ctx.gap_w);
    let in_edge_zone = ctx.edge_direction(state) != 0
        || center_ratio < 0.0
        || center_ratio >= ctx.sorted_days.len() as f32;
    if in_edge_zone {
        return None;
    }
    let day_index =
        (center_ratio.floor() as i32).clamp(0, ctx.sorted_days.len() as i32 - 1) as usize;
    let start_node = ctx.nearest_start_node(state.y)?;
    let max_node = ctx.visible_nodes.iter().copied().max()?;
    let end_node = start_node + state.step() - 1;
    if end_node > max_node {
        return None;
    }
    Some(OccurrenceDropTarget {
        day_index,
        start_node,
        step: state.step(),
    })
}

/// applyFloatSnap(:738-760): 合法投影 → snap 跳格; null → snap 退回跟手位。
pub fn apply_float_snap(
    state: &mut CourseFloatState,
    ctx: &FloatGridContext<'_>,
) -> Option<OccurrenceDropTarget> {
    let drop = project_float_drop(state, ctx);
    state.drop_target = drop;
    match drop {
        None => {
            state.snap_x = state.x;
            state.snap_y = state.y;
            state.snap_height = state.height;
            None
        }
        Some(drop) => {
            let node_idx = *ctx.row_index_of.get(&drop.start_node)?;
            state.snap_x = ctx.time_w + ctx.gap_w + (ctx.col_w + ctx.gap_w) * drop.day_index as f32;
            state.snap_y = ctx.y_of_node_row(node_idx);
            state.snap_height = ctx.slot_span_height(node_idx, drop.step);
            Some(drop)
        }
    }
}

/// commitFloatDrop(:790-843) 决策部分。回调(saved→dismiss/否决→spring)归调用方。
pub fn commit_float_drop(
    state: &mut CourseFloatState,
    ctx: &FloatGridContext<'_>,
) -> FloatCommitDecision {
    if state.course.is_none() || !state.dragging {
        return FloatCommitDecision::Noop;
    }
    apply_float_snap(state, ctx);
    let drop = match state.drop_target {
        Some(drop) => drop,
        None => {
            // 水平出界钳首/末列重算(:806-822); 纵向出格/越末节 → 弹回。
            let center_ratio =
                (state.x + state.width / 2.0 - ctx.time_w - ctx.gap_w) / (ctx.col_w + ctx.gap_w);
            let clamped_day =
                (center_ratio.floor() as i32).clamp(0, ctx.sorted_days.len() as i32 - 1) as usize;
            let Some(start_node) = ctx.nearest_start_node(state.y) else {
                state.spring_float_back();
                return FloatCommitDecision::SpringBack;
            };
            let Some(max_node) = ctx.visible_nodes.iter().copied().max() else {
                state.spring_float_back();
                return FloatCommitDecision::SpringBack;
            };
            if start_node + state.step() - 1 > max_node {
                state.spring_float_back();
                return FloatCommitDecision::SpringBack;
            }
            OccurrenceDropTarget {
                day_index: clamped_day,
                start_node,
                step: state.step(),
            }
        }
    };
    // 原位松手直接收层(:824-831): 显示位置快照判等(调休/自定义时间课同口径)。
    if state.week == state.origin_week
        && ctx.sorted_days[drop.day_index] == state.day
        && drop.start_node == state.origin_start_node
        && drop.step == state.origin_end_node - state.origin_start_node + 1
    {
        state.dismiss();
        return FloatCommitDecision::Dismiss;
    }
    FloatCommitDecision::Submit {
        day_index: drop.day_index,
        day: ctx.sorted_days[drop.day_index],
        start_node: drop.start_node,
        step: drop.step,
    }
}

// ---- 边缘驻留循环(:857-908): 50ms 步进决策 ----

/// 驻留计时器(effect 局部变量 held/elapsed; week bump 重启即重建本结构)。
#[derive(Debug, Default, Clone, Copy)]
pub struct EdgeDwell {
    pub held: i32,
    pub elapsed: u64,
}

/// 单步驻留(:869-906)。返回 Some(dir) = 本步翻页(dir 即周增量);
/// 学期边界不计时, peek 静止示形; dir==0 停表清形。
pub fn edge_dwell_step(
    state: &mut CourseFloatState,
    dwell: &mut EdgeDwell,
    dir: i32,
    float_max_week: i32,
) -> Option<i32> {
    if dir != dwell.held {
        dwell.held = dir;
        dwell.elapsed = 0;
    }
    state.edge_dir = dir;
    if dir == 0 {
        state.edge_blocked = 0;
        state.peek_progress = 0.0;
        return None;
    }
    let at_boundary = (dir < 0 && state.week <= 1) || (dir > 0 && state.week >= float_max_week);
    state.edge_blocked = if at_boundary { dir } else { 0 };
    if at_boundary {
        state.peek_progress = 1.0;
        return None;
    }
    dwell.elapsed += FLOAT_EDGE_DWELL_STEP_MS as u64;
    state.peek_progress = (dwell.elapsed as f32 / FLOAT_EDGE_DWELL_MS as f32).clamp(0.0, 1.0);
    if dwell.elapsed >= FLOAT_EDGE_DWELL_MS as u64 {
        state.week += dir;
        state.chip_pending = true;
        dwell.elapsed = 0;
        dwell.held = 0;
        state.peek_progress = 0.0;
        return Some(dir);
    }
    None
}

// ---- 纵向自动滚动(:910-990) ----

pub struct FloatScrollViewport {
    pub max_height: f32,
    pub head_h: f32,
    pub gap_h: f32,
    pub cur_scroll: f32,
    pub max_scroll: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloatScrollDecision {
    pub dir: i32,
    pub step_dp: f32,
}

/// 单拍滚动决策(:924-988): edgeZone=min(48, 可用高/3); 双触按手势倾向仲裁,
/// 静止取深溢出侧; stepDp=3+11×ratio; 滚动边界处不滚(dir=0)。
/// 实际 scrollBy 消耗回写(y+=consumed, anchorScrollDp, applyFloatSnap)归宿主。
pub fn float_scroll_decision(
    state: &CourseFloatState,
    viewport: &FloatScrollViewport,
) -> FloatScrollDecision {
    let available_height = (viewport.max_height - viewport.head_h - viewport.gap_h).max(0.0);
    let edge_zone = 48.0f32.min(available_height / 3.0);
    let head_plus_gap = viewport.head_h + viewport.gap_h;
    let top_threshold = head_plus_gap + edge_zone;
    let bottom_threshold = viewport.max_height - edge_zone;

    let card_top = state.y + head_plus_gap - viewport.cur_scroll;
    let card_bottom = card_top + state.height;
    let top_overflow = (top_threshold - card_top).max(0.0);
    let bottom_overflow = (card_bottom - bottom_threshold).max(0.0);

    let scroll_dir = if top_overflow > 0.0 && bottom_overflow > 0.0 {
        if state.last_drag_dir_y > 0 {
            1
        } else if state.last_drag_dir_y < 0 {
            -1
        } else if bottom_overflow > top_overflow {
            1
        } else if top_overflow > bottom_overflow {
            -1
        } else {
            0
        }
    } else if top_overflow > 0.0 {
        -1
    } else if bottom_overflow > 0.0 {
        1
    } else {
        0
    };

    let zone_val = edge_zone.max(1.0);
    if scroll_dir < 0 && viewport.cur_scroll > 0.0 {
        let ratio = (top_overflow / zone_val).clamp(0.0, 1.0);
        FloatScrollDecision {
            dir: -1,
            step_dp: 3.0 + 11.0 * ratio,
        }
    } else if scroll_dir > 0 && viewport.cur_scroll < viewport.max_scroll {
        let ratio = (bottom_overflow / zone_val).clamp(0.0, 1.0);
        FloatScrollDecision {
            dir: 1,
            step_dp: 3.0 + 11.0 * ratio,
        }
    } else {
        FloatScrollDecision {
            dir: 0,
            step_dp: 0.0,
        }
    }
}

// ---- dragDimmed(:1314-1317) ----

/// 置灰目标身份(:1314-1317 等价量, 从 CourseFloatState 摘出的值拷贝):
/// 供渲染侧(SchedulePageEnv)按课程身份比对, 不必透传整份拖拽会话态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DragDimTarget {
    pub course_id: i64,
    pub day: i32,
    pub start_node: i32,
    pub end_node: i32,
}

impl DragDimTarget {
    /// 拖拽中 + 当前周等于起拖周才有置灰目标; 其余(未拖/其它周)None。
    pub fn from_float_state(state: &CourseFloatState, current_week: i32) -> Option<Self> {
        if !state.dragging || current_week != state.origin_week {
            return None;
        }
        let course = state.course.as_ref()?;
        Some(Self {
            course_id: course.id,
            day: state.day,
            start_node: state.origin_start_node,
            end_node: state.origin_end_node,
        })
    }

    /// 同 id/同日/同起止节次才算命中原占位格(:1763 graphicsLayer alpha 的
    /// 身份判等); 跨周后目标页的周复真实课卡绝不命中。
    pub fn matches(&self, course: &Course) -> bool {
        self.course_id == course.id
            && course.day == self.day
            && course.start_node == self.start_node
            && course.start_node + course.step.max(1) - 1 == self.end_node
    }
}

/// 置灰只认原占位格: 拖拽中 + 原起拖周 + 同 id/同日/同起止节次。
/// 跨周后目标页的周复真实课卡绝不置灰。
pub fn drag_dimmed(state: &CourseFloatState, current_week: i32, course: &Course) -> bool {
    DragDimTarget::from_float_state(state, current_week)
        .map(|target| target.matches(course))
        .unwrap_or(false)
}

// ---- 末列浮框(:1492 menuStackedEdge) ----

/// 本周最右列 → 竖排(调整卡上方居中/删除卡下方居中); 其余列横排。
/// 触发只看本周最右列, 不随浮起位置扩展。
pub fn float_menu_layout(lifted_day: Option<i32>, sorted_days: &[i32]) -> FloatMenuLayout {
    match (lifted_day, sorted_days.last()) {
        (Some(day), Some(&last)) if day == last => FloatMenuLayout::Stacked,
        _ => FloatMenuLayout::Row,
    }
}
