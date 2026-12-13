//! 归位动画宿主循环(修复轮 P2-8, screens-1 报告 §7 F1 宿主接线)。
//! 对位基线 CourseTableView.kt:655-659 LaunchedEffect(returnTick):
//! springFloatBack 翻新凭据 → 每帧 sync 取代旧作用域 → 贝塞尔插值 →
//! try_write_frame 过 return_animation_admits 四条件门闩 → 播完 complete。
//! 缓动走 FLOAT_PAGE_EASING(EdgePeek.kt:62 CubicBezier(0.1,0.1,0,1));
//! 基线 returnSpec = motionScheme.defaultSpatialSpec(弹簧), 桌面以同一
//! 浮卡贝塞尔近似, 时长 RETURN_ANIM_SECONDS 为桌面标定值(CI 标定清单)。
//! 真实长按/拖拽手势输入平台面归 host-runtime 批(修复报告记档)。

use crate::render::easing::evaluate_bezier;
use crate::render::return_scope::ReturnAnimationScope;
use crate::screens::schedule::float_drag::{
    CourseFloatState, ReturnAnimationLaunch, FLOAT_PAGE_EASING,
};

/// 归位动画时长(秒)。桌面标定值: 基线 defaultSpatialSpec 弹簧无固定
/// 时长, 取 0.35s 对位 M3 spatial 默认档; 列入 CI 标定清单。
pub const RETURN_ANIM_SECONDS: f32 = 0.35;

/// 在途动画: 凭据 + 起点快照 + 已播秒数。
#[derive(Debug, Clone)]
struct Running {
    launch: ReturnAnimationLaunch,
    from_x: f32,
    from_y: f32,
    from_height: f32,
    elapsed: f32,
}

/// 宿主侧浮卡归位循环: ShellApp 每帧 advance(state, dt)。
#[derive(Debug, Clone, Default)]
pub struct FloatReturnHost {
    scope: ReturnAnimationScope,
    running: Option<Running>,
}

impl FloatReturnHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn scope(&self) -> &ReturnAnimationScope {
        &self.scope
    }

    pub fn scope_mut(&mut self) -> &mut ReturnAnimationScope {
        &mut self.scope
    }

    /// 每帧推进(基线 LaunchedEffect + Animatable.animateTo 的宿主等价):
    /// 1. sync: 凭据出现/变化即取消旧作用域(LaunchedEffect 重启);
    /// 2. 新凭据快照当前位置为插值起点(基线 animateTo 从当前值出发);
    /// 3. 贝塞尔求进度, try_write_frame 过 admits(拖拽中帧静默丢弃,
    ///    时钟不回拨, 松手续播);
    /// 4. fraction>=1 时 complete 落回原位并关闭作用域。
    pub fn advance(&mut self, state: &mut CourseFloatState, dt_seconds: f32) {
        self.scope.sync(state);
        let Some(launch) = self.scope.active_launch().copied() else {
            self.running = None;
            return;
        };
        let fresh = self.running.as_ref().map(|r| r.launch) != Some(launch);
        if fresh {
            self.running = Some(Running {
                launch,
                from_x: state.x,
                from_y: state.y,
                from_height: state.height,
                elapsed: 0.0,
            });
        }
        let running = self.running.as_mut().expect("刚建立");
        running.elapsed += dt_seconds.max(0.0);
        let fraction = (running.elapsed / RETURN_ANIM_SECONDS).clamp(0.0, 1.0);
        let eased = evaluate_bezier(&FLOAT_PAGE_EASING, fraction);
        let lerp = |a: f32, b: f32| a + (b - a) * eased;
        let x = lerp(running.from_x, state.origin_x);
        let y = lerp(running.from_y, state.origin_y);
        let height = lerp(running.from_height, state.origin_height);
        // 逐帧写回必过门闩; 拒绝即静默丢弃该帧(基线协程内 if 守卫)。
        self.scope.try_write_frame(state, &launch, x, y, height);
        if fraction >= 1.0 {
            self.scope.complete(state, &launch);
            // complete 可能被门闩拒(过期完成回调), 以作用域实况收敛。
            if self.scope.active_launch().is_none() {
                self.running = None;
            }
        }
    }
}

/// 浮卡绘制面(P2-8 peek 宿主消费): 拖拽贴边时圆角走 peek_corner_radii
/// 取侧单点(EdgePeek.kt:86-90 外缘直角内缘 16×scale), 非贴边恒 16 圆角。
/// 位置/尺寸取 CourseFloatState x/y/width/height(归位循环写回的同一真源)。
/// 卡内课程文本/编辑弹窗绘制归 host-runtime 手势批, 本层只落卡体。
pub fn paint_float_card(
    ui: &mut egui::Ui,
    state: &CourseFloatState,
    scheme: &crate::theme::palette::WakeUpColorScheme,
) {
    if !state.active() {
        return;
    }
    let rect = egui::Rect::from_min_size(
        egui::pos2(state.x, state.y),
        egui::vec2(state.width, state.height),
    );
    let corner = if state.dragging && state.edge_dir != 0 {
        crate::render::peek::to_egui_corner_radius(&crate::render::peek::peek_corner_radii(
            state.edge_dir,
            state.peek_progress,
        ))
    } else {
        // 非贴边恒 16dp(基线浮卡 RoundedCornerShape(16.dp))。
        egui::CornerRadius::same(16)
    };
    ui.painter().rect_filled(rect, corner, scheme.surface_container_high);
}
