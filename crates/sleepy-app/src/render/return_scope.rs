//! 归位动画作用域宿主(screens-1 报告 §7 F1 宿主接线)。
//!
//! 对位基线 CourseTableView.kt:655 LaunchedEffect(floatState.returnTick):
//! 每次 launch 凭据变化即取消旧作用域, 启动新归位动画。
//! 逐帧写回 x/y/snap 前必须过 return_animation_admits 四条件门闩
//! (非拖拽 + 代次相符 + tick 相符 + 同 id 浮起), 拒绝即静默丢弃该帧。
//! 仅比 id+dragging 或仅比 return_tick 都会在 tick 1→0→1 碰撞时误放行。

use crate::screens::schedule::float_drag::{CourseFloatState, ReturnAnimationLaunch};

/// 宿主侧归位动画作用域: 持最近一次同步的 launch 凭据。
/// 宿主每帧先 sync(state) 刷新作用域, 再按动画进度调 try_write_frame。
#[derive(Debug, Clone, Default)]
pub struct ReturnAnimationScope {
    active: Option<ReturnAnimationLaunch>,
}

impl ReturnAnimationScope {
    /// 每帧同步: 凭据出现/变化 → 取代旧作用域(LaunchedEffect 重启等价);
    /// 凭据消失(lift 归零 tick / dismiss) → 作用域取消。
    pub fn sync(&mut self, state: &CourseFloatState) {
        let launch = state.return_animation_launch();
        if self.active != launch {
            self.active = launch;
        }
    }

    pub fn active_launch(&self) -> Option<&ReturnAnimationLaunch> {
        self.active.as_ref()
    }

    /// 逐帧写回: launch 必须是当前作用域凭据且过 admits 门闩;
    /// 任一不满足静默丢弃该帧, 返回 false。x/y/height 写当前位置
    /// (调用方传插值后的吸附目标; 模型 x/y/height 即渲染取值的单一真源)。
    pub fn try_write_frame(
        &mut self,
        state: &mut CourseFloatState,
        launch: &ReturnAnimationLaunch,
        x: f32,
        y: f32,
        height: f32,
    ) -> bool {
        if self.active.as_ref() != Some(launch) {
            return false;
        }
        if !state.return_animation_admits(launch) {
            return false;
        }
        state.x = x;
        state.y = y;
        state.height = height;
        true
    }

    /// 动画播完: 落回拉起原位并关闭作用域(须同样过门闩, 过期完成回调丢弃)。
    pub fn complete(&mut self, state: &mut CourseFloatState, launch: &ReturnAnimationLaunch) {
        if self.active.as_ref() != Some(launch) {
            return;
        }
        if !state.return_animation_admits(launch) {
            return;
        }
        state.x = state.origin_x;
        state.y = state.origin_y;
        state.height = state.origin_height;
        self.active = None;
    }
}
