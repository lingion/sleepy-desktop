// FLClash 衍生玻璃物理(A 级直译,GPL-3.0)。
// 真源: Sleepy Android v1.1.0(基线 b356e2349)
//   libraries/liquid-glass/runtime/.../LiquidGlassPhysics.kt
//   libraries/liquid-glass/runtime/.../BackdropAppearanceHysteresis.kt
// 许可: FLClash = GPL-3.0; 本仓库同许可(参照树 liquid_glass.agsl 头注 1-4 行的写法)。

//! 弹簧/jelly 物理积分器与全部常数,逐值对 Kotlin 源。
//!
//! 坐标与时间单位均为标准物理量(距离: dp,时间: 秒)。
//! Compose 状态宿主改为纯 Rust 状态机:每帧调用 [`SpringState::tick_delta`]。

use serde::{Deserialize, Serialize};

/// 物理弹簧定义,100% 逐字对齐 Flutter 的 `SpringDescription`。
/// 对位 LiquidGlassPhysics.kt:23-68。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpringDescription {
    pub mass: f64,
    pub stiffness: f64,
    pub damping: f64,
}

impl SpringDescription {
    /// Flutter `SpringDescription.withDampingRatio`(LiquidGlassPhysics.kt:33-46):
    /// damping = ratio * 2.0 * sqrt(mass * stiffness)。
    /// Kotlin 的 require 语义在此映射为 Err。
    pub fn with_damping_ratio(mass: f64, stiffness: f64, ratio: f64) -> Result<Self, &'static str> {
        if mass.is_nan() || mass <= 0.0 {
            return Err("Mass must be positive");
        }
        if stiffness.is_nan() || stiffness <= 0.0 {
            return Err("Stiffness must be positive");
        }
        if ratio.is_nan() || ratio < 0.0 {
            return Err("Damping ratio must be non-negative");
        }
        Ok(Self {
            mass,
            stiffness,
            damping: ratio * 2.0 * (mass * stiffness).sqrt(),
        })
    }

    /// Flutter `SpringDescription.withDurationAndBounce`(LiquidGlassPhysics.kt:55-66):
    /// stiffness = (4 * pi^2 * mass) / durationSec^2;
    /// dampingRatio = if (bounce > 0) 1 - bounce else 1 / (bounce + 1)。
    pub fn with_duration_and_bounce(duration_ms: i64, bounce: f64) -> Result<Self, &'static str> {
        if duration_ms <= 0 {
            return Err("Duration must be positive");
        }
        let duration_sec = duration_ms as f64 / 1000.0;
        let mass = 1.0;
        let stiffness = (4.0 * std::f64::consts::PI * std::f64::consts::PI * mass)
            / (duration_sec * duration_sec);
        let damping_ratio = if bounce > 0.0 {
            1.0 - bounce
        } else {
            1.0 / (bounce + 1.0)
        };
        let damping = damping_ratio * 2.0 * (mass * stiffness).sqrt();
        Ok(Self {
            mass,
            stiffness,
            damping,
        })
    }
}

/// 模拟收敛判定公差。对位 LiquidGlassPhysics.kt:71-78。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpringTolerance {
    pub distance: f64,
    pub velocity: f64,
}

impl Default for SpringTolerance {
    fn default() -> Self {
        Self {
            distance: 1e-3,
            velocity: 1e-3,
        }
    }
}

/// 三种阻尼解析解,对位 LiquidGlassPhysics.kt:80-143。
#[derive(Debug, Clone, Copy)]
enum SpringSolution {
    /// 临界阻尼解 (zeta == 1),:86-101。
    Critical { r: f64, c1: f64, c2: f64 },
    /// 欠阻尼解 (zeta < 1,存在振荡),:104-125。
    Underdamped { w: f64, r: f64, c1: f64, c2: f64 },
    /// 过阻尼解 (zeta > 1,无振荡),:128-143。
    Overdamped { r1: f64, r2: f64, c1: f64, c2: f64 },
}

impl SpringSolution {
    fn x(&self, time: f64) -> f64 {
        match *self {
            Self::Critical { r, c1, c2 } => (c1 + c2 * time) * (r * time).exp(),
            Self::Underdamped { w, r, c1, c2 } => {
                (r * time).exp() * (c1 * (w * time).cos() + c2 * (w * time).sin())
            }
            Self::Overdamped { r1, r2, c1, c2 } => c1 * (r1 * time).exp() + c2 * (r2 * time).exp(),
        }
    }

    fn dx(&self, time: f64) -> f64 {
        match *self {
            Self::Critical { r, c1, c2 } => {
                let power = (r * time).exp();
                c2 * power + (c1 + c2 * time) * r * power
            }
            Self::Underdamped { w, r, c1, c2 } => {
                let power = (r * time).exp();
                let cos_wt = (w * time).cos();
                let sin_wt = (w * time).sin();
                power * ((r * c1 + w * c2) * cos_wt + (r * c2 - w * c1) * sin_wt)
            }
            Self::Overdamped { r1, r2, c1, c2 } => {
                c1 * r1 * (r1 * time).exp() + c2 * r2 * (r2 * time).exp()
            }
        }
    }
}

/// 阻尼二阶常微分方程解析解器,100% 对齐 Flutter `SpringSimulation`。
/// m * x''(t) + c * x'(t) + k * (x(t) - end) = 0。
/// 对位 LiquidGlassPhysics.kt:150-204。
#[derive(Debug, Clone, Copy)]
pub struct SpringSimulation {
    pub spring: SpringDescription,
    pub start: f64,
    pub end: f64,
    pub initial_velocity: f64,
    pub tolerance: SpringTolerance,
    solution: SpringSolution,
}

impl SpringSimulation {
    pub fn new(spring: SpringDescription, start: f64, end: f64, initial_velocity: f64) -> Self {
        Self::with_tolerance(
            spring,
            start,
            end,
            initial_velocity,
            SpringTolerance::default(),
        )
    }

    pub fn with_tolerance(
        spring: SpringDescription,
        start: f64,
        end: f64,
        initial_velocity: f64,
        tolerance: SpringTolerance,
    ) -> Self {
        // LiquidGlassPhysics.kt:159-192
        let m = spring.mass;
        let k = spring.stiffness;
        let c = spring.damping;
        let cmk = c * c - 4.0 * m * k;
        let x0 = start - end;
        let v0 = initial_velocity;

        let solution = if cmk.abs() < 1e-5 {
            let r = -c / (2.0 * m);
            let c1 = x0;
            let c2 = v0 - r * c1;
            SpringSolution::Critical { r, c1, c2 }
        } else if cmk < 0.0 {
            let w = (4.0 * m * k - c * c).sqrt() / (2.0 * m);
            let r = -c / (2.0 * m);
            let c1 = x0;
            let c2 = (v0 - r * c1) / w;
            SpringSolution::Underdamped { w, r, c1, c2 }
        } else {
            let d = cmk.sqrt() / (2.0 * m);
            let r = -c / (2.0 * m);
            let r1 = r + d;
            let r2 = r - d;
            let c2 = (v0 - r1 * x0) / (r2 - r1);
            let c1 = x0 - c2;
            SpringSolution::Overdamped { r1, r2, c1, c2 }
        };
        Self {
            spring,
            start,
            end,
            initial_velocity,
            tolerance,
            solution,
        }
    }

    /// 给定时间 t(秒)下的位置(绝对坐标)。:195
    pub fn x(&self, time: f64) -> f64 {
        self.end + self.solution.x(time)
    }

    /// 给定时间 t(秒)下的速度(dp/s)。:198
    pub fn dx(&self, time: f64) -> f64 {
        self.solution.dx(time)
    }

    /// 模拟是否已完全静止于目标位置。:201-203
    pub fn is_done(&self, time: f64) -> bool {
        self.solution.x(time).abs() < self.tolerance.distance
            && self.solution.dx(time).abs() < self.tolerance.velocity
    }
}

/// FLClash `_Spring` 的状态封装,支持每帧动态重定目标而无初动静止顿挫。
/// 对位 LiquidGlassPhysics.kt:212-299;Compose 状态改为普通字段,
/// 由调用方的帧循环驱动 [`Self::tick_delta`]。
#[derive(Debug, Clone)]
pub struct SpringState {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub is_running: bool,
    /// FlClash `_Spring` 的 rest 阈值(:214,jelly 用 JELLY_REST=3e-3)。
    pub rest: f64,
    simulation: Option<SpringSimulation>,
    spring: Option<SpringDescription>,
    start_sec: f64,
    now_sec: f64,
}

impl SpringState {
    pub fn new(initial_value: f32) -> Self {
        Self::with_rest(initial_value, 1e-3)
    }

    pub fn with_rest(initial_value: f32, rest: f64) -> Self {
        Self {
            value: initial_value,
            target: initial_value,
            velocity: 0.0,
            is_running: false,
            rest,
            simulation: None,
            spring: None,
            start_sec: 0.0,
            now_sec: 0.0,
        }
    }

    /// 当前弹簧力平衡下的加速度。对位 :230-235。
    pub fn acceleration(&self) -> f32 {
        let Some(sp) = self.spring else { return 0.0 };
        if self.simulation.is_none() {
            return 0.0;
        }
        // Kotlin :234 `target - value` 两操作数均为 Float, 先在 f32 中相减,
        // 再被 Double stiffness 提升为 f64; 先提升再减会少一次 f32 舍入。
        ((sp.stiffness * (self.target - self.value) as f64 - sp.damping * self.velocity as f64)
            / sp.mass) as f32
    }

    /// 重定目标。对位 :237-262。
    /// 关键对齐 FLClash:动画运行中重设目标时,仅将物理基准起点设为上一帧
    /// now_sec,绝不冲刷时间轴,避免 time 被持续清零卡顿。
    pub fn spring_to(&mut self, new_target: f32, new_spring: SpringDescription) {
        if self.target == new_target && self.spring == Some(new_spring) && self.is_running {
            return;
        }
        let current_vel = self.velocity as f64;
        let tol = SpringTolerance {
            distance: self.rest,
            velocity: self.rest * (new_spring.stiffness / new_spring.mass).sqrt(),
        };
        self.simulation = Some(SpringSimulation::with_tolerance(
            new_spring,
            self.value as f64,
            new_target as f64,
            current_vel,
            tol,
        ));
        self.spring = Some(new_spring);
        self.target = new_target;
        if self.is_running {
            self.start_sec = self.now_sec;
            return;
        }
        self.now_sec = 0.0;
        self.start_sec = 0.0;
        self.is_running = true;
    }

    /// 立即钉到给定值并停止。对位 :264-270。
    pub fn jump_to(&mut self, new_value: f32) {
        self.simulation = None;
        self.value = new_value;
        self.target = new_value;
        self.velocity = 0.0;
        self.is_running = false;
    }

    /// 每帧推进物理模拟,dt 为该帧与上一帧的实际物理时间增量(秒)。
    /// 返回本帧值是否变化。对位 :273-293。
    pub fn tick_delta(&mut self, dt: f64) -> bool {
        if !self.is_running {
            return false;
        }
        let Some(sim) = self.simulation else {
            self.is_running = false;
            return false;
        };
        self.now_sec += dt;
        let time = (self.now_sec - self.start_sec).max(0.0);
        if sim.is_done(time) {
            let changed = self.value != self.target || self.velocity != 0.0;
            self.value = self.target;
            self.velocity = 0.0;
            self.simulation = None;
            self.is_running = false;
            return changed;
        }
        let prev = self.value;
        self.value = sim.x(time) as f32;
        self.velocity = sim.dx(time) as f32;
        prev != self.value
    }

    /// 兼容单参数连续调用接口(固定 16ms 帧)。对位 :296-298。
    pub fn tick(&mut self, _current_sec: f64) -> bool {
        self.tick_delta(0.016)
    }
}

/// FLClash 导航栏全部弹簧预设(逐字对齐 `navigation_dock.dart:59-100`)。
/// 对位 LiquidGlassPhysics.kt:304-368(FlClashSprings)。
pub mod springs {
    use super::SpringDescription;

    /// 120ms 弹性追踪过拖(:306-308)。
    pub fn track() -> SpringDescription {
        SpringDescription::with_duration_and_bounce(120, 0.0).expect("constant spring")
    }

    /// 按压缩放弹簧 mass=1, k=311, zeta=0.593(:311-315)。
    pub fn press() -> SpringDescription {
        SpringDescription::with_damping_ratio(1.0, 311.0, 0.593).expect("constant spring")
    }

    /// 跟手移动弹簧 mass=1, k=1024, zeta=0.9(:318-322)。
    pub fn follow() -> SpringDescription {
        SpringDescription::with_damping_ratio(1.0, 1024.0, 0.9).expect("constant spring")
    }

    /// 镜片升起/落下弹簧 250ms(:325-327)。
    pub fn lift() -> SpringDescription {
        SpringDescription::with_duration_and_bounce(250, 0.0).expect("constant spring")
    }

    /// 镜片换项弹簧 400ms, bounce=0.15(:330-333)。
    pub fn travel() -> SpringDescription {
        SpringDescription::with_duration_and_bounce(400, 0.15).expect("constant spring")
    }

    /// 果冻弹性 mass=1, k=100, zeta=0.4(:336-340)。
    pub fn jelly() -> SpringDescription {
        SpringDescription::with_damping_ratio(1.0, 100.0, 0.4).expect("constant spring")
    }

    /// 回弹稳定弹簧 500ms, bounce=0.32(:343-346)。
    pub fn settle() -> SpringDescription {
        SpringDescription::with_duration_and_bounce(500, 0.32).expect("constant spring")
    }

    /// 悬浮感应弹簧 260ms, bounce=0.18(:349-352)。
    pub fn hover() -> SpringDescription {
        SpringDescription::with_duration_and_bounce(260, 0.18).expect("constant spring")
    }

    /// 渐隐淡入弹簧 200ms(:355-357)。
    pub fn fade() -> SpringDescription {
        SpringDescription::with_duration_and_bounce(200, 0.0).expect("constant spring")
    }

    /// 触控光芒渐入弹簧 100ms(:360-362)。
    pub fn glow_in() -> SpringDescription {
        SpringDescription::with_duration_and_bounce(100, 0.0).expect("constant spring")
    }

    /// 触控光芒散去弹簧 500ms(:365-367)。
    pub fn glow_out() -> SpringDescription {
        SpringDescription::with_duration_and_bounce(500, 0.0).expect("constant spring")
    }
}

/// FLClash 导航栏动力学与几何公式常量。
/// 对位 LiquidGlassPhysics.kt:373-468(FlClashDockPhysics)。
pub mod dock {
    use crate::shape::Rect2;

    pub const BAR_HEIGHT: f32 = 62.0; // :374
    pub const BAR_PADDING: f32 = 4.0; // :375
    pub const EDGE_MARGIN: f32 = 21.0; // :376
    pub const SHADOW_ROOM: f32 = 8.0; // :377
    pub const HIT_SLOP: f32 = 8.0; // :378
    pub const MAX_ITEM_EXTENT: f32 = 86.0; // :379
                                           // iOS 26.5 natural fitting layout keeps a 94pt lens as destinations overlap.
    pub const MIN_LENS_WIDTH: f32 = 94.0; // :381
    pub const FULL_WIDTH_COUNT: i32 = 5; // :382
    pub const ICON_SIZE: f32 = 28.0; // :383
    pub const LABEL_GAP: f32 = 2.0; // :384
    pub const LABEL_INSET: f32 = 2.0; // :385
    pub const LABEL_SIZE: f32 = 10.0; // :386
    pub const LABEL_LEADING: f32 = 14.5; // :387
    pub const MIN_LABEL_SIZE: f32 = 9.0; // :388
    pub const PRESS_GROWTH: f32 = 1.0 / 8.0; // :389
    pub const MAX_PRESS_GROWTH: f32 = 16.0; // :390
    pub const LENS_GROWTH: f32 = 8.0; // :391
    pub const LENS_MAGNIFY: f32 = 0.16; // :392
    pub const LIFT_SNAP: f32 = 0.975; // :393
    pub const LIFT_RELEASE: f32 = 0.04; // :394
    pub const JELLY_SPEED: f32 = 2.4; // :395
    pub const JELLY_STRETCH: f32 = 0.24; // :396
    pub const JELLY_BRAKE: f32 = 25.0; // :397
    pub const JELLY_SQUASH: f32 = 0.16; // :398
    pub const JELLY_ASPECT: f32 = 1.35; // :399
    pub const JELLY_REST: f64 = 3e-3; // :400
    pub const GLOW_REACH: f32 = 28.0; // :401
    pub const GLOW_GROWTH: f32 = 3.0; // :402
    pub const GLOW_PEAK: f32 = 0.06; // :403
    pub const GLOW_WASH: f32 = 0.7; // :404
    pub const OVERDRAG: f32 = 0.35; // :405
    pub const PULL_LIMIT: f32 = 7.0 / 32.0; // :406
    pub const PULL_STRETCH: f32 = 0.5; // :407
    pub const FLING_PROJECTION_SEC: f64 = 0.1; // :408, 100ms

    /// 边缘橡皮筋阻尼拉伸公式 `_rubberBand`(navigation_dock.dart:102-105)。
    /// 对位 :411-414。
    pub fn rubber_band(overshoot: f32, limit: f32) -> f32 {
        let pull = 1.0 - 1.0 / (overshoot.abs() * 0.55 / limit + 1.0);
        limit * pull * overshoot.signum()
    }

    /// S 型平滑饱和函数 `_saturate`(navigation_dock.dart:107)。
    /// 对位 :417-419;中间量用 f64,与 Kotlin 的 Double 表达式一致。
    pub fn saturate(value: f32) -> f32 {
        let v = value as f64;
        (1.0 - 2.0 / ((2.0 * v).exp() + 1.0)) as f32
    }

    /// 镜片几何包围盒 `_lensRect`(navigation_dock.dart:110-127)。
    /// 对位 :422-440;stretch_y 缺省 = -stretch * JELLY_ASPECT。
    pub fn lens_rect(
        position: f32,
        stretch: f32,
        pitch: f32,
        width: f32,
        height: f32,
        lift: f32,
        stretch_y: Option<f32>,
    ) -> Rect2 {
        let stretch_y = stretch_y.unwrap_or(-stretch * JELLY_ASPECT);
        let growth = LENS_GROWTH * 2.0 * lift;
        let lens_width = (width + growth) * (1.0 + stretch);
        let lens_height = (height + growth) * (1.0 + stretch_y);
        Rect2 {
            left: (position + 0.5) * pitch - lens_width / 2.0,
            top: (height - lens_height) / 2.0,
            right: (position + 0.5) * pitch + lens_width / 2.0,
            bottom: (height + lens_height) / 2.0,
        }
    }

    /// 底栏排版布局计算 `_dockLayout`(navigation_dock.dart:131-145)。
    /// 对位 :443-456。
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct DockLayout {
        pub pitch: f32,
        pub lens: f32,
        pub inset: f32,
    }

    pub fn dock_layout(span: f32, count: i32) -> DockLayout {
        if count <= 1 {
            return DockLayout {
                pitch: span - BAR_PADDING * 2.0,
                lens: span,
                inset: BAR_PADDING,
            };
        }
        let pitch = (span - BAR_PADDING * 2.0) / count as f32;
        if pitch + BAR_PADDING * 2.0 >= MIN_LENS_WIDTH {
            return DockLayout {
                pitch,
                lens: pitch + BAR_PADDING * 2.0,
                inset: BAR_PADDING,
            };
        }
        let lens = MIN_LENS_WIDTH.min(span);
        let closed = (span - lens) / (count - 1) as f32;
        DockLayout {
            pitch: closed,
            lens,
            inset: (lens - closed) / 2.0,
        }
    }

    /// 果冻弹性目标计算 `_wobble`(navigation_dock.dart:974-983)。
    /// 对位 :459-463。
    pub fn wobble_target(velocity: f32, acceleration: f32) -> f32 {
        let braking = (-acceleration * velocity.signum()).max(0.0);
        JELLY_STRETCH * saturate(velocity.abs() / JELLY_SPEED)
            - JELLY_SQUASH * saturate(braking / JELLY_BRAKE)
    }

    /// 按压缩放比例计算 `growthOf`(navigation_dock.dart:454-455)。
    /// 对位 :466-467。
    pub fn press_growth_of(side: f32, max_growth: f32) -> f32 {
        (PRESS_GROWTH * 2.0).min(max_growth / side)
    }
}

/// 生产 Dock 的明暗滞回阈值(LiquidGlassNavigationBar.kt:170)。
pub const ENTER_LIGHT_LUMA: f32 = 223.5 / 255.0;
pub const ENTER_DARK_LUMA: f32 = 153.5 / 255.0;

/// 在两个显式源亮度阈值之间保持调用方选定的外观。
/// 工程策略而非 UIKit 分类器;替换源或其外观上下文时须重建本对象。
/// 对位 BackdropAppearanceHysteresis.kt:8-27。
#[derive(Debug, Clone, Copy)]
pub struct BackdropAppearanceHysteresis {
    pub enter_light_luma: f32,
    pub enter_dark_luma: f32,
    pub dark: bool,
}

impl BackdropAppearanceHysteresis {
    /// Kotlin init require(:13-16):阈值有限、0 <= dark < light <= 1。
    pub fn new(
        initial_dark: bool,
        enter_light_luma: f32,
        enter_dark_luma: f32,
    ) -> Result<Self, &'static str> {
        if !(enter_dark_luma.is_finite()
            && enter_light_luma.is_finite()
            && enter_dark_luma >= 0.0
            && enter_dark_luma < enter_light_luma
            && enter_light_luma <= 1.0)
        {
            return Err("thresholds must be finite, ordered and normalized");
        }
        Ok(Self {
            enter_light_luma,
            enter_dark_luma,
            dark: initial_dark,
        })
    }

    /// 非法或失败样本保持上一次接受的状态(:21-26)。
    /// 暗态下 luma < enterLight 才翻亮;亮态下 luma <= enterDark 即翻暗。
    pub fn accept(&mut self, luma: f32) -> bool {
        if !luma.is_finite() || !(0.0..=1.0).contains(&luma) {
            return self.dark;
        }
        self.dark = if self.dark {
            luma < self.enter_light_luma
        } else {
            luma <= self.enter_dark_luma
        };
        self.dark
    }
}
