//! P16 导航动效。安卓基线 b356e2349。
//! 镜片来源在 libraries/liquid-glass/runtime/src/androidMain/kotlin/
//! com/lingion/sleepy/ui/component/liquidglass/{GlassDockMotion,LiquidGlassPhysics}.kt。

use super::super::icons::{Icon, IconPath};
use crate::shell::tabs::Tab;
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

/// NavIconMotion.kt:29、137-175：四个激活剧本均为 150ms。
pub const ICON_ACTIVATION_SECONDS: f64 = 0.15;

/// Compose FastOutSlowInEasing = cubic-bezier(.4, 0, .2, 1)。
pub fn fast_out_slow_in(progress: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    if progress == 0.0 || progress == 1.0 {
        return progress;
    }
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..30 {
        let t = (lo + hi) / 2.0;
        let x = 1.2 * (1.0 - t).powi(2) * t + 0.6 * (1.0 - t) * t * t + t.powi(3);
        if x < f64::from(progress) {
            lo = t;
        } else {
            hi = t;
        }
    }
    let t = (lo + hi) / 2.0;
    (3.0 * (1.0 - t) * t * t + t.powi(3)) as f32
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct IconPhase {
    pub pulse: f32,
    pub spin_rad: f32,
}

#[derive(Debug, Clone)]
struct IconDriver {
    was_selected: bool,
    phase: IconPhase,
    pulse_time: Option<f64>,
    spin_tween: Option<(f32, f32, f64)>,
    press_spring: Option<(f32, f64)>,
}

impl IconDriver {
    fn new(selected: bool) -> Self {
        Self {
            was_selected: selected,
            phase: IconPhase::default(),
            pulse_time: None,
            spin_tween: None,
            press_spring: None,
        }
    }

    fn advance(&mut self, tab: Tab, selected: bool, dt: f64, animations: bool) {
        if let Some(time) = self.pulse_time {
            let time = time + dt;
            if !animations || time >= ICON_ACTIVATION_SECONDS {
                self.pulse_time = None;
                self.phase.pulse = 0.0;
            } else {
                self.pulse_time = Some(time);
                // 第一个 0→50ms 段未声明 easing，Compose keyframes 默认为线性。
                self.phase.pulse = if tab == Tab::Schedule && time < 0.05 {
                    (time / 0.05) as f32
                } else {
                    let progress = if tab == Tab::Schedule {
                        (time - 0.05) / 0.1
                    } else {
                        time / ICON_ACTIVATION_SECONDS
                    };
                    1.0 - fast_out_slow_in(progress as f32)
                };
            }
        }
        if let Some((start, target, time)) = self.spin_tween {
            let time = time + dt;
            if !animations || time >= ICON_ACTIVATION_SECONDS {
                self.phase.spin_rad = target;
                self.spin_tween = None;
            } else {
                self.phase.spin_rad = start
                    + (target - start) * fast_out_slow_in((time / ICON_ACTIVATION_SECONDS) as f32);
                self.spin_tween = Some((start, target, time));
            }
        }
        if let Some((start, time)) = self.press_spring {
            if animations {
                // NavIconMotion.kt:186-196：每段 +PI/6，NoBouncy=1、VeryLow=50。
                // FloatSpringSpec 以默认位移阈值 .01 估计单段完成时间。
                let time = time + dt;
                let omega = 50.0_f64.sqrt();
                let decay = (-omega * time).exp();
                let step = std::f64::consts::PI / 6.0;
                let remaining = step * (1.0 + omega * time) * decay;
                self.phase.spin_rad = start + (step - remaining) as f32;
                self.press_spring = if remaining < 0.01 {
                    self.phase.spin_rad = start + step as f32;
                    Some((self.phase.spin_rad, 0.0))
                } else {
                    Some((start, time))
                };
            } else {
                // 关闭动画时结束当前有限段，不再启动下一轮按住循环。
                self.phase.spin_rad = start + std::f32::consts::FRAC_PI_6;
                self.press_spring = None;
            }
        }
        if selected && !self.was_selected {
            if tab == Tab::Manage {
                let start = self.phase.spin_rad;
                let target = start + std::f32::consts::FRAC_PI_2;
                self.press_spring = None;
                if animations {
                    self.spin_tween = Some((start, target, 0.0));
                } else {
                    self.phase.spin_rad = target;
                }
            } else if animations && self.pulse_time.is_none() {
                self.pulse_time = Some(0.0);
                self.phase.pulse = if tab == Tab::Schedule { 0.0 } else { 1.0 };
            }
        }
        self.was_selected = selected;
    }
}

const TABS: [Tab; 4] = [Tab::Schedule, Tab::Today, Tab::Manage, Tab::Mine];
fn slot(tab: Tab) -> usize {
    match tab {
        Tab::Schedule => 0,
        Tab::Today => 1,
        Tab::Manage => 2,
        Tab::Mine => 3,
    }
}

/// NavIconMotion.kt:213-286、326-341：按语义键保存状态，首帧不触发激活。
#[derive(Debug, Clone)]
pub struct IconMotion {
    drivers: [IconDriver; 4],
    animations: bool,
    gear_pressed: bool,
}

impl IconMotion {
    pub fn new(selected: Tab) -> Self {
        Self {
            drivers: TABS.map(|tab| IconDriver::new(tab == selected)),
            animations: true,
            gear_pressed: false,
        }
    }

    pub fn advance(&mut self, selected: Tab, dt: f32, animations: bool) {
        self.animations = animations;
        for (tab, driver) in TABS.into_iter().zip(&mut self.drivers) {
            driver.advance(tab, tab == selected, frame_delta(dt), animations);
        }
    }

    pub fn set_pressed(&mut self, tab: Tab, pressed: bool) {
        if tab != Tab::Manage {
            return;
        }
        let driver = &mut self.drivers[slot(tab)];
        if !pressed || !self.animations {
            driver.press_spring = None;
        } else if !self.gear_pressed {
            driver.spin_tween = None;
            driver.press_spring = Some((driver.phase.spin_rad, 0.0));
        }
        self.gear_pressed = pressed;
    }

    pub fn phase(&self, tab: Tab) -> IconPhase {
        self.drivers[slot(tab)].phase
    }

    pub fn needs_frame(&self) -> bool {
        self.drivers
            .iter()
            .any(|d| d.pulse_time.is_some() || d.spin_tween.is_some() || d.press_spring.is_some())
    }
}

#[derive(Clone)]
struct IconHost {
    motion: IconMotion,
    frame: Option<u64>,
}

pub(super) struct IconFrame {
    host: IconHost,
    id: egui::Id,
}

impl IconFrame {
    pub fn begin(ui: &egui::Ui, selected: Tab, form: crate::shell::nav::NavForm) -> Self {
        let frame = ui.ctx().cumulative_frame_nr();
        let id = ui.scope_id().with(("nav-icon-motion", form as u8));
        let mut host = ui
            .ctx()
            .data_mut(|data| data.get_temp::<IconHost>(id))
            .filter(|host| {
                host.frame
                    .is_none_or(|last| last.saturating_add(1) >= frame)
            })
            .unwrap_or_else(|| IconHost {
                motion: IconMotion::new(selected),
                frame: None,
            });
        if host.frame != Some(frame) {
            host.motion.advance(
                selected,
                ui.input(|i| i.stable_dt),
                ui.style().animation_time > 0.0,
            );
            host.frame = Some(frame);
        }
        Self { host, id }
    }

    pub fn observe(&mut self, ui: &egui::Ui, tab: Tab, pressed: bool) -> IconPhase {
        self.host
            .motion
            .set_pressed(tab, pressed && ui.input(|i| i.focused));
        self.host.motion.phase(tab)
    }

    pub fn finish(self, ui: &egui::Ui) {
        if self.host.motion.needs_frame() {
            ui.ctx().request_repaint();
        }
        ui.ctx()
            .data_mut(|data| data.insert_temp(self.id, self.host));
    }
}

/// NavIconParts.kt:36-43。缩放和旋转围绕部件自己的 pivot。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartTransform {
    pub scale: [f32; 2],
    pub translation: [f32; 2],
    pub rotation_rad: f32,
    pub alpha: f32,
}

impl Default for PartTransform {
    fn default() -> Self {
        Self {
            scale: [1.0; 2],
            translation: [0.0; 2],
            rotation_rad: 0.0,
            alpha: 1.0,
        }
    }
}

/// 生产走 NavPartIcon 的部件剧本，不能把 fallback 的整图变换套在外面。
/// NavIconParts.kt:68-120、148-175；NavIconMotion.kt:241-286 共用同一相位。
pub fn part_transform(tab: Tab, part: usize, phase: IconPhase) -> PartTransform {
    let mut t = PartTransform::default();
    let p = phase.pulse;
    match tab {
        Tab::Schedule if part > 0 && p > 0.0 => {
            let progress = (1.0 - p).clamp(0.0, 1.0);
            let start = (part - 1) as f32 * 0.08;
            let u = ((progress - start) / (1.0 - start)).clamp(0.0, 1.0);
            let scale = u + 0.18 * (u * std::f32::consts::PI).sin();
            t.scale = [scale; 2];
            t.alpha = (u * 2.5).clamp(0.0, 1.0);
        }
        Tab::Today if part == 1 && p > 0.0 => {
            let progress = (1.0 - p).clamp(0.0, 1.0);
            let scale = progress + 0.35 * (progress * std::f32::consts::PI).sin();
            t.scale = [scale; 2];
            t.alpha = (progress * 2.5).clamp(0.0, 1.0);
        }
        Tab::Manage if part == 0 => t.rotation_rad = phase.spin_rad,
        Tab::Manage if part == 1 => {
            t.scale = [1.0 + 0.12 * (p * std::f32::consts::PI).sin(); 2];
        }
        Tab::Mine if part == 0 && p > 0.0 => {
            let wave = p * ((1.0 - p).clamp(0.0, 1.0) * 4.0 * std::f32::consts::PI).sin();
            t.rotation_rad = (18.0 * wave).to_radians();
            t.translation[0] = 1.2 * wave;
        }
        _ => {}
    }
    t
}

fn part_pivot(tab: Tab, part: usize) -> egui::Pos2 {
    match (tab, part) {
        (Tab::Schedule, 1..=6) => egui::pos2(
            8.0 + ((part - 1) % 3) as f32 * 4.0,
            13.0 + ((part - 1) / 3) as f32 * 4.0,
        ),
        (Tab::Today, 1) => egui::pos2(9.5, 13.5),
        (Tab::Mine, 0) => egui::pos2(12.0, 10.0),
        (Tab::Mine, 1) => egui::pos2(12.0, 20.0),
        _ => egui::pos2(12.0, 12.0),
    }
}

/// 静置返回 None，让调用点原样走已有图标绘制，保持基线与高分屏羽化。
/// 玻璃内外两遍复用这个 Shape，不再另起一个动画时钟。
pub fn animated_icon_shape(
    tab: Tab,
    rect: egui::Rect,
    tint: egui::Color32,
    phase: IconPhase,
    pixels_per_point: f32,
) -> Option<egui::Shape> {
    if phase == IconPhase::default() {
        return None;
    }
    let paths: &'static [IconPath] = match tab {
        Tab::Schedule => super::tab_icon(tab).paths,
        Tab::Today => &TODAY_PARTS,
        Tab::Manage => &GEAR_PARTS,
        Tab::Mine => &PERSON_PARTS,
    };
    let scale = rect.width().min(rect.height()) / 24.0;
    let pixels_per_point = pixels_per_point.max(1e-6);
    let pixel_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, rect.size() * pixels_per_point);
    let mut shapes = Vec::with_capacity(paths.len());
    for (part, path) in paths.iter().enumerate() {
        let t = part_transform(tab, part, phase);
        if t.alpha <= 0.0 {
            continue;
        }
        let icon = Icon {
            name: "nav-motion-part",
            viewport_width: 24.0,
            viewport_height: 24.0,
            transform: None,
            paths: std::slice::from_ref(path),
        };
        // 现有 mesh 入口固定 1ppp，先在物理像素域生成再还原，沿用原羽化宽度。
        let mut mesh =
            super::super::icons::icon_mesh(&icon, pixel_rect, tint.gamma_multiply(t.alpha));
        let pivot = rect.min + part_pivot(tab, part).to_vec2() * scale;
        let (sin, cos) = t.rotation_rad.sin_cos();
        for vertex in &mut mesh.vertices {
            let v = rect.min + vertex.pos.to_vec2() / pixels_per_point - pivot;
            let v = egui::vec2(v.x * t.scale[0], v.y * t.scale[1]);
            vertex.pos = pivot
                + egui::vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
                + egui::vec2(t.translation[0], t.translation[1]) * scale;
        }
        shapes.push(egui::Shape::mesh(mesh));
    }
    Some(egui::Shape::Vec(shapes))
}

// NavIconParts.kt:89-110、125-142 的原始路径，仅动态帧消费。
static TODAY_PARTS: [IconPath; 2] = [
    IconPath { d: concat!(
        "M19,3h-1V1h-2v2H8V1H6v2H5c-1.11,0 -2,0.9 -2,2v14c0,1.1 0.89,2 2,2h14c1.1,0 2,-0.9 2,-2V5c0,-1.1 -0.9,-2 -2,-2z",
        "M19,19H5V9h14v10z",
        "M19,7H5V5h14v2z",
    ), fill_rule: "nonzero", alpha: 1.0 },
    IconPath { d: "M7,11h5v5H7z", fill_rule: "nonzero", alpha: 1.0 },
];
static GEAR_PARTS: [IconPath; 2] = [
    IconPath { d: concat!(
        "M19.43,12.98c0.04,-0.32 0.07,-0.64 0.07,-0.98 0,-0.34 -0.03,-0.66 -0.07,-0.98l2.11,-1.65c0.19,-0.15 0.24,-0.42 0.12,-0.64",
        "l-2,-3.46c-0.09,-0.16 -0.26,-0.25 -0.44,-0.25 -0.06,0 -0.12,0.01 -0.17,0.03l-2.49,1c-0.52,-0.4 -1.08,-0.73 -1.69,-0.98l-0.38,-2.65",
        "C14.46,2.18 14.25,2 14,2h-4c-0.25,0 -0.46,0.18 -0.49,0.42l-0.38,2.65c-0.61,0.25 -1.17,0.59 -1.69,0.98l-2.49,-1c-0.06,-0.02 -0.12,-0.03",
        " -0.18,-0.03 -0.17,0 -0.34,0.09 -0.43,0.25l-2,3.46c-0.13,0.22 -0.07,0.49 0.12,0.64l2.11,1.65c-0.04,0.32 -0.07,0.65 -0.07,0.98",
        " 0,0.33 0.03,0.66 0.07,0.98l-2.11,1.65c-0.19,0.15 -0.24,0.42 -0.12,0.64l2,3.46c0.09,0.16 0.26,0.25 0.44,0.25 0.06,0 0.12,-0.01",
        " 0.17,0.03l2.49,-1c0.52,0.4 1.08,0.73 1.69,0.98l0.38,2.65c0.03,0.24 0.24,0.42 0.49,0.42h4c0.25,0 0.46,-0.18 0.49,-0.42l0.38,-2.65",
        "c0.61,-0.25 1.17,-0.59 1.69,-0.98l2.49,1c0.06,0.02 0.12,0.03 0.18,0.03 0.17,0 0.34,-0.09 0.43,-0.25l2,-3.46c0.12,-0.22 0.07,-0.49",
        " -0.12,-0.64l-2.11,-1.65z",
        "M17.45,11.27c0.04,0.31 0.05,0.52 0.05,0.73 0,0.21 -0.02,0.43 -0.05,0.73l-0.14,1.13 0.89,0.7 1.08,0.84",
        " -0.7,1.21 -1.27,-0.51 -1.04,-0.42 -0.9,0.68c-0.43,0.32 -0.84,0.56 -1.25,0.73l-1.06,0.43 -0.16,1.13 -0.2,1.35h-1.4l-0.19,-1.35",
        " -0.16,-1.13 -1.06,-0.43c-0.43,-0.18 -0.83,-0.41 -1.23,-0.71l-0.91,-0.7 -1.06,0.43 -1.27,0.51 -0.7,-1.21 1.08,-0.84 0.89,-0.7",
        " -0.14,-1.13c-0.03,-0.31 -0.05,-0.54 -0.05,-0.74s0.02,-0.43 0.05,-0.73l0.14,-1.13 -0.89,-0.7 -1.08,-0.84 0.7,-1.21 1.27,0.51",
        " 1.04,0.42 0.9,-0.68c0.43,-0.32 0.84,-0.56 1.25,-0.73l1.06,-0.43 0.16,-1.13 0.2,-1.35h1.39l0.19,1.35 0.16,1.13 1.06,0.43",
        "c0.43,0.18 0.83,0.41 1.23,0.71l0.91,0.7 1.06,-0.43 1.27,-0.51 0.7,1.21 -1.07,0.85 -0.89,0.7 0.14,1.13z",
    ), fill_rule: "nonzero", alpha: 1.0 },
    IconPath { d: concat!(
        "M12,8c-2.21,0 -4,1.79 -4,4s1.79,4 4,4 4,-1.79 4,-4 -1.79,-4 -4,-4z",
        "M12,14c-1.1,0 -2,-0.9 -2,-2s0.9,-2 2,-2 2,0.9 2,2 -0.9,2 -2,2z",
    ), fill_rule: "nonzero", alpha: 1.0 },
];
static PERSON_PARTS: [IconPath; 2] = [
    IconPath {
        d: concat!(
            "M12,4C9.79,4 8,5.79 8,8s1.79,4 4,4 4,-1.79 4,-4 -1.79,-4 -4,-4z",
            "M12,6c1.1,0 2,0.9 2,2s-0.9,2 -2,2 -2,-0.9 -2,-2 0.9,-2 2,-2z",
        ),
        fill_rule: "nonzero",
        alpha: 1.0,
    },
    IconPath {
        d: concat!(
            "M12,14c-2.67,0 -8,1.34 -8,4v2h16v-2c0,-2.66 -5.33,-4 -8,-4z",
            "M12,16c2.7,0 5.8,1.29 6,2L6,18c0.23,-0.72 3.31,-2 6,-2z",
        ),
        fill_rule: "nonzero",
        alpha: 1.0,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::nav::{show_bottom_nav, NavStyle};
    use crate::shell::nav::NavForm;
    use crate::theme::{fonts::install_fonts, palette::light_scheme};
    use sleepy_glass::physics::{SpringSimulation, SpringTolerance};
    use std::time::Duration;

    #[derive(Debug)]
    struct FrameTrace {
        frame: usize,
        time: f64,
        dt: f32,
        position: f32,
        velocity: f32,
        lift: f32,
        lens_running: bool,
        icons_running: bool,
        repaint_delay: Duration,
        causes: Vec<egui::RepaintCause>,
    }

    fn draw_trace(ctx: &egui::Context, selected: Tab, frame: usize) -> FrameTrace {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(420.0, 800.0),
            )),
            time: Some(frame as f64 * 0.025),
            predicted_dt: 0.025,
            ..Default::default()
        };
        let mut trace = None;
        let mut output = ctx.run_ui(input, |ui| {
            ui.visuals_mut().dark_mode = false;
            show_bottom_nav(
                ui,
                egui::Rect::from_min_size(egui::pos2(0.0, 600.0), egui::vec2(420.0, 80.0)),
                NavForm::GlassDock,
                selected,
                false,
                false,
                &NavStyle {
                    scheme: light_scheme(),
                    tier: Some(sleepy_glass::pipeline::decide::PipelineTier::Full),
                    locale: "zh",
                },
            );
            let lens = ctx
                .data_mut(|data| data.get_temp::<LensHost>(ui.scope_id().with("dock-lens-motion")))
                .unwrap()
                .motion;
            let icons = ctx
                .data_mut(|data| {
                    data.get_temp::<IconHost>(
                        ui.scope_id()
                            .with(("nav-icon-motion", NavForm::GlassDock as u8)),
                    )
                })
                .unwrap()
                .motion;
            trace = Some(FrameTrace {
                frame,
                time: ui.input(|input| input.time),
                dt: ui.input(|input| input.stable_dt),
                position: lens.position.value,
                velocity: lens.position.velocity,
                lift: lens.lift(),
                lens_running: lens.needs_frame(),
                icons_running: icons.needs_frame(),
                repaint_delay: Duration::MAX,
                causes: ctx.repaint_causes(),
            });
        });
        let mut trace = trace.unwrap();
        trace.repaint_delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        output.textures_delta.clear();
        trace
    }

    #[test]
    fn dock_fixed_25ms_trace_separates_icon_completion_from_lens_travel_and_stops() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut trace = vec![draw_trace(&ctx, Tab::Today, 0)];
        let spring = springs::travel();
        let reference = SpringSimulation::with_tolerance(
            spring,
            1.0,
            0.0,
            0.0,
            SpringTolerance {
                distance: 1e-3,
                velocity: 1e-3 * spring.stiffness.sqrt(),
            },
        );
        let mut elapsed = 0.0;
        let mut stopped = false;
        let mut first_stopped = None;
        let mut first_quiet = None;
        for frame in 1..=40 {
            let current = draw_trace(&ctx, Tab::Schedule, frame);
            elapsed += f64::from(0.025_f32);
            if !stopped && reference.is_done(elapsed) {
                stopped = true;
            }
            let expected_position = if stopped {
                0.0
            } else {
                reference.x(elapsed) as f32
            };
            let expected_velocity = if stopped {
                0.0
            } else {
                reference.dx(elapsed) as f32
            };
            trace.push(current);
            let current = trace.last().unwrap();
            assert_eq!(current.frame, frame);
            assert_eq!(current.time, frame as f64 * 0.025);
            assert_eq!(current.dt, 0.025);
            assert!(
                (current.position - expected_position).abs() < 0.000_01,
                "{trace:#?}"
            );
            assert!(
                (current.velocity - expected_velocity).abs() < 0.000_01,
                "{trace:#?}"
            );
            assert_eq!(current.lens_running, !stopped, "{trace:#?}");
            assert_eq!(current.lift, 0.0, "外部选择只平移镜片：{trace:#?}");
            if stopped {
                assert_eq!(current.position, 0.0, "收敛后必须提交精确终值：{trace:#?}");
                assert_eq!(current.velocity, 0.0, "{trace:#?}");
            }
            if !current.lens_running && first_stopped.is_none() {
                first_stopped = Some(frame);
            }
            if current.repaint_delay > Duration::ZERO && first_quiet.is_none() {
                first_quiet = Some(frame);
            }
            if frame >= 7 {
                assert!(!current.icons_running, "150ms 图标剧本应已结束：{trace:#?}");
            }
            if frame == 19 {
                assert!(current.lens_running, "475ms 时 travel 尚未收敛：{trace:#?}");
                assert!(current.position.abs() > 0.001, "{trace:#?}");
                assert!(
                    f64::from(current.velocity.abs()) > reference.tolerance.velocity,
                    "{trace:#?}"
                );
                assert_eq!(
                    current.repaint_delay,
                    Duration::ZERO,
                    "镜片仍需下一帧：{trace:#?}"
                );
                assert!(
                    current
                        .causes
                        .iter()
                        .any(|cause| cause.file.ends_with("nav_motion.rs")),
                    "重绘来源应为导航镜片，图标已在第 7 帧结束：{trace:#?}"
                );
            }
            if frame >= 24 {
                assert!(!current.lens_running, "600ms 内应收敛：{trace:#?}");
                assert!(
                    current.repaint_delay > Duration::ZERO,
                    "egui 尾帧后必须停止重绘：{trace:#?}"
                );
                assert!(
                    current
                        .causes
                        .iter()
                        .all(|cause| !cause.file.ends_with("nav_motion.rs")),
                    "导航不得继续请求帧：{trace:#?}"
                );
            }
        }
        // 固定 25ms 输入：575ms 达到两个 rest 阈值，egui 再保留一尾帧。
        assert_eq!(first_stopped, Some(23), "{trace:#?}");
        assert_eq!(first_quiet, Some(24), "{trace:#?}");
    }
}
