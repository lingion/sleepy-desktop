//! P16 导航动效。安卓基线 b356e2349。
//! 镜片来源在 libraries/liquid-glass/runtime/src/androidMain/kotlin/
//! com/lingion/sleepy/ui/component/liquidglass/{GlassDockMotion,LiquidGlassPhysics}.kt。

use sleepy_glass::physics::{dock, springs, SpringDescription, SpringState};

/// ActiveFrameLoop.kt:16 的 50ms 上限；零增量不凭空推进时间。
pub fn frame_delta(dt: f32) -> f64 {
    if dt.is_finite() {
        f64::from(dt.clamp(0.0, 0.05))
    } else {
        0.0
    }
}

/// GlassDockMotion.kt:23-24、117-127、143-173、237-259。
/// 只承载本包的镜片位置与抬升，不接管父载体的膨胀、光晕或形变。
#[derive(Debug, Clone)]
pub struct LensMotion {
    position: SpringState,
    lift: SpringState,
    held: bool,
    dropping: bool,
}

impl LensMotion {
    pub fn new(position: f32) -> Self {
        Self {
            position: SpringState::new(position),
            lift: SpringState::new(0.0),
            held: false,
            dropping: false,
        }
    }

    pub fn position(&self) -> f32 {
        self.position.value
    }

    pub fn lift(&self) -> f32 {
        self.lift.value
    }

    pub fn needs_frame(&self) -> bool {
        self.dropping || self.position.is_running || self.lift.is_running
    }

    /// 按下帧建立时间原点；松开后先升到位并靠近目标，再降回底盘。
    pub fn advance(&mut self, selected: f32, pressed: Option<f32>, dt: f32, animations: bool) {
        let held = pressed.is_some();
        let target = pressed.unwrap_or(selected);
        let new_press = held && !self.held;
        if new_press {
            self.dropping = false;
            self.lift.spring_to(1.0, springs::lift());
            self.position.spring_to(target, springs::travel());
        } else if self.held && !held {
            self.dropping = true;
            self.position.spring_to(target, springs::travel());
        } else if self.position.target != target {
            let spring = if held {
                // GlassDockMotion.kt:11-18、137 的 NativeDockPosition。
                SpringDescription::with_damping_ratio(1.0, 325.36, 0.78158)
                    .expect("constant dock follow spring")
            } else {
                self.dropping = false;
                self.lift.spring_to(0.0, springs::lift());
                springs::travel()
            };
            self.position.spring_to(target, spring);
        }
        self.held = held;
        if !animations {
            self.position.jump_to(target);
            self.lift.jump_to(if held { 1.0 } else { 0.0 });
            self.dropping = false;
            return;
        }
        let dt = if new_press { 0.0 } else { frame_delta(dt) };
        self.position.tick_delta(dt);
        self.lift.tick_delta(dt);
        if self.dropping
            && (self.position.target - self.position.value).abs() <= dock::LIFT_RELEASE
            && (self.lift.value >= dock::LIFT_SNAP
                || !self.lift.is_running && self.lift.value > 0.0)
        {
            self.dropping = false;
            self.lift.spring_to(0.0, springs::lift());
        }
    }

    pub fn cancel(&mut self, selected: f32) {
        self.held = false;
        self.dropping = false;
        self.position.spring_to(selected, springs::travel());
        self.lift.spring_to(0.0, springs::lift());
    }
}

#[derive(Clone)]
struct LensHost {
    motion: LensMotion,
    frame: Option<u64>,
}

/// 每个容器一份状态；同帧多遍布局只推进一次，离开导航后重建为静置态。
pub(super) fn lens_frame(ui: &egui::Ui, selected: f32, pressed: Option<f32>) -> LensMotion {
    let ctx = ui.ctx();
    let frame = ctx.cumulative_frame_nr();
    let id = ui.scope_id().with("dock-lens-motion");
    let mut host = ctx
        .data_mut(|data| data.get_temp::<LensHost>(id))
        .filter(|host| {
            host.frame
                .is_none_or(|last| last.saturating_add(1) >= frame)
        })
        .unwrap_or_else(|| LensHost {
            motion: LensMotion::new(selected),
            frame: None,
        });
    if host.frame != Some(frame) {
        let (dt, focused) = ui.input(|input| (input.stable_dt, input.focused));
        if !focused {
            host.motion.cancel(selected);
        }
        host.motion.advance(
            selected,
            pressed.filter(|_| focused),
            dt,
            ui.style().animation_time > 0.0,
        );
        host.frame = Some(frame);
    }
    if host.motion.needs_frame() {
        ctx.request_repaint();
    }
    let motion = host.motion.clone();
    ctx.data_mut(|data| data.insert_temp(id, host));
    motion
}
