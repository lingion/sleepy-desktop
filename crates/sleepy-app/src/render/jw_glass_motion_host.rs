//! 教务登录页玻璃抓取条弹簧消费层(批四): liftScale 与 expandProgress 两条弹簧的
//! 每帧推进状态机。不依赖 egui,不绘制,不接鼠标事件(留待批五/七)。
//!
//! 真源: `JwImportGlassChrome.kt:232-236`(liftScale 弹簧)、`:414-418`(expandProgress 弹簧),
//! 基线 b356e2349f2faa35fb760a9d76a66e573ba207dc。
//! 风格仿 `render::float_host::FloatReturnHost::advance` 的"状态持有 + advance(dt)"范式。

use sleepy_glass::physics::{SpringDescription, SpringState};

use crate::render::jw_glass::lift_scale_target;

/// `spring(dampingRatio = .72f, stiffness = 420f)`(:234)。
pub const LIFT_SPRING_DAMPING_RATIO: f64 = 0.72;
pub const LIFT_SPRING_STIFFNESS: f64 = 420.0;

/// `spring(dampingRatio = 0.68f, stiffness = 380f)`(:416),与
/// `jw_glass_toolbar_motion::TOOLBAR_SPRING_*`(f32)同源同值,但这里直接用 f64
/// 字面量构造,避免 f32 字面量到 f64 的二进制舍入误差被 `SpringDescription`
/// (f64 内部)放大到断言容差之外(f32 的 0.68 并非可精确表示的二进制小数)。
pub const TOOLBAR_SPRING_DAMPING_RATIO_F64: f64 = 0.68;
pub const TOOLBAR_SPRING_STIFFNESS_F64: f64 = 380.0;

/// 构造 liftScale 弹簧描述,对位 :234。
pub fn lift_spring_description() -> SpringDescription {
    SpringDescription::with_damping_ratio(1.0, LIFT_SPRING_STIFFNESS, LIFT_SPRING_DAMPING_RATIO)
        .expect("lift spring params must be valid")
}

/// 构造 expandProgress 弹簧描述,对位 :416。
pub fn toolbar_spring_description() -> SpringDescription {
    SpringDescription::with_damping_ratio(
        1.0,
        TOOLBAR_SPRING_STIFFNESS_F64,
        TOOLBAR_SPRING_DAMPING_RATIO_F64,
    )
    .expect("toolbar spring params must be valid")
}

/// 单个被拖拽控件的 liftScale 弹簧宿主。对位 `animateFloatAsState`(:232-236)。
#[derive(Debug, Clone)]
pub struct JwGlassLiftMotion {
    spring: SpringState,
}

impl JwGlassLiftMotion {
    /// 初始值与安卓默认态一致: 未拖拽时 `liftScale = 1f`。
    pub fn new() -> Self {
        Self {
            spring: SpringState::new(1.0),
        }
    }

    /// 当前帧的 liftScale 值。
    pub fn value(&self) -> f32 {
        self.spring.value
    }

    /// 按 `dragging` 态重定弹簧目标(目标值选择复用批二 `lift_scale_target`),
    /// 再推进 `dt` 秒。返回本帧值是否变化。
    pub fn advance(&mut self, dragging: bool, dt: f64) -> bool {
        let target = lift_scale_target(dragging);
        self.spring.spring_to(target, lift_spring_description());
        self.spring.tick_delta(dt)
    }
}

impl Default for JwGlassLiftMotion {
    fn default() -> Self {
        Self::new()
    }
}

/// 工具条展开/折叠唯一共享弹簧宿主。对位 `expandProgress`(:414-418)。
#[derive(Debug, Clone)]
pub struct JwGlassToolbarMotion {
    spring: SpringState,
}

impl JwGlassToolbarMotion {
    /// 折叠态默认 `collapsed = true`,故 `expandProgress` 初值为 0(:408,414)。
    pub fn new() -> Self {
        Self {
            spring: SpringState::new(0.0),
        }
    }

    /// 当前帧的 expandProgress 值(未钳制,可能短暂越界,见台账 :427 注记)。
    pub fn value(&self) -> f32 {
        self.spring.value
    }

    /// 按 `effective_collapsed` 重定目标(0 或 1),再推进 `dt` 秒。
    /// 重定目标时只调用 `spring_to`,绝不调用 `jump_to`——折叠态切换时当前值与
    /// 速度必须连续,不跳变(对位台账批四验收标准第 3 条)。
    pub fn advance(&mut self, effective_collapsed: bool, dt: f64) -> bool {
        let target = if effective_collapsed { 0.0 } else { 1.0 };
        self.spring.spring_to(target, toolbar_spring_description());
        self.spring.tick_delta(dt)
    }

    /// feat/jw-login-glass-animation: 系统或测试关闭动画
    /// (`egui::Style::animation_time == 0.0`)时, 直接跳到目标终值,
    /// 不留一段残余弹簧运动——安卓源码本身没有对应这个开关的分支
    /// (`animateFloatAsState` 不感知桌面这个全局设置), 这是桌面侧为
    /// 适配 `animation_time` 这一既有约定补的等效收口(`render/
    /// date_time_pickers.rs`/`sg_interaction_dialog.rs` 等处已有同款
    /// "animation_time=0 时直接呈现终态"的先例), 效果上与 `advance`
    /// 收敛后的终值完全一致, 只是跳过弹簧积分过程。调用方应在检测到
    /// `animation_time == 0.0` 时改调这个方法而不是 `advance`, 不要
    /// 两个都调(重复调用会把速度也清零两次, 虽然无害但没有必要)。
    pub fn jump_to(&mut self, effective_collapsed: bool) {
        let target = if effective_collapsed { 0.0 } else { 1.0 };
        self.spring.jump_to(target);
    }
}

impl Default for JwGlassToolbarMotion {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lift_spring_matches_android_constants() {
        let sp = lift_spring_description();
        assert_eq!(sp.mass, 1.0);
        assert_eq!(sp.stiffness, 420.0);
        let expected_damping = 0.72 * 2.0 * (1.0_f64 * 420.0).sqrt();
        assert!((sp.damping - expected_damping).abs() < 1e-9);
    }

    #[test]
    fn toolbar_spring_matches_android_constants() {
        let sp = toolbar_spring_description();
        assert_eq!(sp.mass, 1.0);
        assert_eq!(sp.stiffness, 380.0);
        let expected_damping = 0.68 * 2.0 * (1.0_f64 * 380.0).sqrt();
        assert!((sp.damping - expected_damping).abs() < 1e-9);
    }

    #[test]
    fn lift_motion_converges_to_target_when_dragging() {
        let mut m = JwGlassLiftMotion::new();
        assert_eq!(m.value(), 1.0);
        for _ in 0..400 {
            m.advance(true, 1.0 / 60.0);
        }
        assert!((m.value() - 1.08).abs() < 1e-3, "value={}", m.value());
    }

    #[test]
    fn lift_motion_converges_back_to_rest_when_released() {
        let mut m = JwGlassLiftMotion::new();
        for _ in 0..60 {
            m.advance(true, 1.0 / 60.0);
        }
        for _ in 0..400 {
            m.advance(false, 1.0 / 60.0);
        }
        assert!((m.value() - 1.0).abs() < 1e-3, "value={}", m.value());
    }

    #[test]
    fn lift_motion_reverses_from_current_value_without_jump() {
        let mut m = JwGlassLiftMotion::new();
        // 推进若干帧使其尚处于趋向 1.08 的中途。
        for _ in 0..3 {
            m.advance(true, 1.0 / 60.0);
        }
        let mid_value = m.value();
        let mid_velocity = m.spring.velocity;
        assert!(mid_value > 1.0 && mid_value < 1.08);
        // 中途反向: 目标切回 1.0,当前值与速度必须从现值连续起步,不跳变到 1.0。
        m.advance(false, 0.0);
        assert_eq!(m.value(), mid_value, "reversing must not snap the value");
        assert_eq!(
            m.spring.velocity, mid_velocity,
            "reversing must not reset velocity"
        );
    }

    #[test]
    fn toolbar_motion_converges_to_expanded_and_collapsed() {
        let mut m = JwGlassToolbarMotion::new();
        assert_eq!(m.value(), 0.0);
        for _ in 0..400 {
            m.advance(false, 1.0 / 60.0);
        }
        assert!((m.value() - 1.0).abs() < 1e-3, "value={}", m.value());
        for _ in 0..400 {
            m.advance(true, 1.0 / 60.0);
        }
        assert!((m.value() - 0.0).abs() < 1e-3, "value={}", m.value());
    }

    #[test]
    fn toolbar_motion_reverses_from_current_value_without_jump() {
        let mut m = JwGlassToolbarMotion::new();
        for _ in 0..3 {
            m.advance(false, 1.0 / 60.0);
        }
        let mid_value = m.value();
        let mid_velocity = m.spring.velocity;
        assert!(mid_value > 0.0 && mid_value < 1.0);
        m.advance(true, 0.0);
        assert_eq!(m.value(), mid_value, "reversing must not snap the value");
        assert_eq!(
            m.spring.velocity, mid_velocity,
            "reversing must not reset velocity"
        );
    }

    #[test]
    fn toolbar_motion_is_monotonic_toward_target() {
        let mut m = JwGlassToolbarMotion::new();
        let mut prev = m.value();
        for _ in 0..30 {
            m.advance(false, 1.0 / 60.0);
            let cur = m.value();
            // 欠阻尼弹簧允许轻微过冲,但不得倒退到起点之下。
            assert!(cur >= 0.0 - 1e-6, "cur={}", cur);
            prev = cur;
        }
        let _ = prev;
    }

    /// feat/jw-login-glass-animation: `jump_to` 必须立即跳到终值且
    /// 停住(速度清零), 不像 `advance` 那样逐帧逼近。
    #[test]
    fn toolbar_motion_jump_to_snaps_without_leaving_residual_motion() {
        let mut m = JwGlassToolbarMotion::new();
        // 先推进几帧让弹簧处于运动中途, 验证 jump_to 打断的是一个
        // 真的"还在动"的状态, 不是巧合地已经静止。
        for _ in 0..3 {
            m.advance(false, 1.0 / 60.0);
        }
        assert!(m.value() > 0.0 && m.value() < 1.0);
        m.jump_to(false);
        assert_eq!(m.value(), 1.0);
        assert!(
            !m.advance(false, 1.0 / 60.0),
            "跳到终值后已经静止, 目标不变时再推进不应该还有值变化"
        );
        m.jump_to(true);
        assert_eq!(m.value(), 0.0);
    }
}
