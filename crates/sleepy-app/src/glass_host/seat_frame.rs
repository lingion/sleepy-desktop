//! G10 周导航 glasmio 玻璃座执行器(修复批 B2 单元 4): 单控件圆形座的
//! 场景捕获 → 光学 pane 管线接线, 复用 glass_host 既有 RT/capture/pane 单点
//! (DockFrameExecutor 的 dock 专用变体不适用于本座, 此处为最小单座等价实现)。
//! 本机禁 GPU 实跑; 帧装配与 uniform 形状由 tests/glass_control_seat_contract.rs
//! 纯 CPU 锁, 真实像素归 CI 金像。

use std::sync::Mutex;

use egui::epaint::PaintCallbackInfo;
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use sleepy_glass::pipeline::decide::PipelineTier;
use sleepy_glass::pipeline::frame::{rt_spec, RtKind};
use sleepy_glass::pipeline::wire::{fallback_uniform_bytes, uniform_bytes, FallbackUniform};
use sleepy_glass::shader::GlassUniforms;

use super::component::{component_pane, material, resolve_component, Backdrop};
use super::pipeline::{create_rt, GlassHostState, RenderTarget};
use super::plan::{CaptureRequest, CaptureRole};
use crate::theme::mode::ThemeResolution;
use crate::theme::palette::WakeUpColorScheme;
use sleepy_glass::control::{Component, ComponentMaterial, GlassControl};

/// 场景捕获源 id: 本座自有 id 域, 与 dock 既有 1..=7 共存于不同宿主段;
/// 为避免与 dock 的 1 号 backdrop 在 GlassHostState.targets 中撞键, 取 0x100。
pub const SEAT_BACKDROP_ID: u32 = 0x100;
const COMPONENT_BACKDROP_ID: u32 = 0x102;

/// ⚠️-2(修复轮1): 座捕获 RT 物理 px = rect_dp × density(dock_frame.rs:66-67
/// carrier 同口径)。纯函数供契约锁; prepare 消费同一单点。
pub fn seat_capture_size_px(rect_dp: egui::Rect, density: f32) -> [f32; 2] {
    [rect_dp.width() * density, rect_dp.height() * density]
}

/// 单座光学执行器。prepare: RT 就绪 → 场景捕获 → 座 pane 的 uniform 上传;
/// paint: 按 tier 画 Full/BlurVibrancy pane(TintOnly 走纯 CPU 色块, 不进本回调)。
pub struct SeatFrameExecutor {
    pub ctx: egui::Context,
    pub rect_dp: egui::Rect,
    pub seat_scale: f32,
    pub scheme: WakeUpColorScheme,
    pub dark: bool,
    pub density: f32,
    pub tier: PipelineTier,
    /// 玻璃下方内容快照(载体本地; ui 期录, prepare 读不到本帧 graphics)。
    pub scene: Vec<egui::epaint::ClippedShape>,
    component: Option<(ComponentMaterial, [f32; 4], bool)>,
    prepared: Mutex<Option<wgpu::BindGroup>>,
}

impl SeatFrameExecutor {
    pub fn new(
        ctx: egui::Context,
        rect_dp: egui::Rect,
        seat_scale: f32,
        scheme: WakeUpColorScheme,
        dark: bool,
        density: f32,
        tier: PipelineTier,
        scene: Vec<egui::epaint::ClippedShape>,
    ) -> Self {
        Self {
            ctx,
            rect_dp,
            seat_scale,
            scheme,
            dark,
            density,
            tier,
            scene,
            component: None,
            prepared: Mutex::new(None),
        }
    }

    /// The caller supplies the scene below this component, in local coordinates.
    /// None leaves the classic fill or the resting solid thumb in place.
    pub fn for_component(
        ctx: egui::Context,
        rect_dp: egui::Rect,
        theme: &ThemeResolution,
        tier: Option<PipelineTier>,
        backdrop: Backdrop,
        component: Component,
        corners_dp: [f32; 4],
        circular_corners: bool,
        scene: Vec<egui::epaint::ClippedShape>,
    ) -> Option<Self> {
        let selected = resolve_component(theme, tier, backdrop, component)?;
        let density = ctx.pixels_per_point();
        if !rect_dp.is_positive() || !rect_dp.is_finite() || !density.is_finite() || density <= 0.0
        {
            return None;
        }
        let mut executor = Self::new(
            ctx,
            rect_dp,
            1.0,
            theme.scheme,
            theme.dark,
            density,
            tier?,
            scene,
        );
        executor.component = Some((selected, corners_dp, circular_corners));
        Some(executor)
    }

    fn pane(&self) -> crate::render::nav::GlassControlSeat {
        if let Some((selected, corners, circular)) = &self.component {
            let size = [self.rect_dp.width(), self.rect_dp.height()];
            let mut pane =
                component_pane(selected, size, *corners, *circular, self.density, self.tier);
            if let Some(rim) = &selected.rim {
                let radius = if *circular {
                    size[0].min(size[1]) * 0.5
                } else {
                    corners[0]
                };
                pane.fallback =
                    sleepy_glass::fallback::with_hairline_gradient(pane.fallback, rim, radius);
            }
            return pane;
        }
        let side = 36.0 * self.seat_scale;
        let selected = material(
            Component::Control(GlassControl::default()),
            &self.scheme,
            self.dark,
            self.tier,
        )
        .expect("regular controls always have a body");
        component_pane(
            &selected,
            [side; 2],
            [side / 2.0; 4],
            true,
            self.density,
            self.tier,
        )
    }
}

impl CallbackTrait for SeatFrameExecutor {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let state = resources
            .get_mut::<GlassHostState>()
            .expect("GlassHostState must be inserted into callback_resources before seat frame");
        // P1-5: 判档收敛 self.tier 单源(原 prepare 用 state.pipeline.tier、
        // paint 用 self.tier, 两源不一致时行为分叉; 构造入参即本座唯一档位真源)。
        if self.tier == PipelineTier::TintOnly {
            return Vec::new();
        }
        // RT 就绪: 尺寸漂移即重建(与 dock_frame 同口径)。
        // ⚠️-2: 捕获 RT = dp×density(dock_frame carrier 同域); 原未乘 density,
        // 高密度屏 tessellate(ppp) 场景只落 RT 左上角, atlas/uniform 域不一致。
        let size_px = seat_capture_size_px(self.rect_dp, self.density);
        let spec = rt_spec(RtKind::Backdrop, size_px);
        let capture_id = if self.component.is_some() {
            COMPONENT_BACKDROP_ID
        } else {
            SEAT_BACKDROP_ID
        };
        let stale = state.targets.get(&capture_id).map(|rt: &RenderTarget| {
            rt.texture.width() != spec.width || rt.texture.height() != spec.height
        });
        // All callbacks prepare before any paints. A component must retain
        // its own texture even if the next component has identical bounds.
        if stale != Some(false) {
            state.targets.insert(
                capture_id,
                create_rt(device, RtKind::Backdrop, size_px, "seat-capture"),
            );
        }
        let ppp = self.density;
        let primitives = self.ctx.tessellate(self.scene.clone(), ppp);
        let screen = ScreenDescriptor {
            size_in_pixels: [size_px[0].ceil() as u32, size_px[1].ceil() as u32],
            pixels_per_point: ppp,
        };
        let extra = state
            .render_capture(device, queue, encoder, capture_id, &primitives, &screen)
            .unwrap_or_else(|e| panic!("seat capture {capture_id} unresolved: {e:?}"));
        // 座 uniforms 装配(单点) + 上传(与 GlassPaneCallback::prepare 同式)。
        let seat = self.pane();
        let bytes = match self.tier {
            PipelineTier::Full => uniform_bytes(&seat.uniforms).to_vec(),
            PipelineTier::BlurVibrancy => fallback_uniform_bytes(&seat.fallback).to_vec(),
            PipelineTier::TintOnly => return extra,
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("seat-uniform"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &bytes);
        let view = state.targets[&capture_id].view.clone();
        if self.component.is_some() {
            state.targets.remove(&capture_id);
        }
        let bg = state.pipeline.bind_group(device, &buffer, &view);
        *self.prepared.lock().unwrap() = Some(bg);
        extra
    }

    fn paint(
        &self,
        info: PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let state = resources
            .get::<GlassHostState>()
            .expect("GlassHostState must be inserted before seat frame paint");
        // P1-5: 与 prepare 同源 self.tier(单源判档)。
        if self.tier == PipelineTier::TintOnly {
            return;
        }
        let vp = info.viewport_in_pixels();
        let viewport = [
            vp.left_px as f32,
            vp.top_px as f32,
            vp.width_px as f32,
            vp.height_px as f32,
        ];
        let guard = self.prepared.lock().unwrap();
        let bg = guard
            .as_ref()
            .expect("seat frame paint before prepare produced a bind group");
        let pipeline = match self.tier {
            PipelineTier::Full => &state.pipeline.glass_pipeline,
            PipelineTier::BlurVibrancy => &state.pipeline.fallback_pipeline,
            PipelineTier::TintOnly => unreachable!("TintOnly returned above"),
        };
        let p = pipeline.as_ref().unwrap_or_else(|| {
            panic!(
                "tier {:?} selected but matching pipeline missing",
                self.tier
            )
        });
        render_pass.set_viewport(viewport[0], viewport[1], viewport[2], viewport[3], 0.0, 1.0);
        render_pass.set_pipeline(p);
        render_pass.set_bind_group(0, bg, &[]);
        render_pass.draw(0..3, 0..1);
    }
}

/// 捕获请求表: 本座仅一条场景捕获(CaptureRole::Backdrop)。
pub fn seat_capture_requests() -> Vec<CaptureRequest> {
    vec![CaptureRequest {
        id: SEAT_BACKDROP_ID,
        role: CaptureRole::Backdrop,
    }]
}

/// 贴底玻璃导航条背板捕获源 id: 与 dock(1..=7)、座(0x100)各自独立键域,
/// 避免同帧 WeekNavButton 座与贴底栏背板在 GlassHostState.targets 撞键。
pub const ATTACHED_NAV_BACKDROP_ID: u32 = 0x101;

/// 背板捕获 RT 物理 px = rect_dp × density(与座/dock 同口径)。
pub fn attached_nav_backdrop_size_px(rect_dp: egui::Rect, density: f32) -> [f32; 2] {
    [rect_dp.width() * density, rect_dp.height() * density]
}

/// 贴底玻璃导航条单层背板执行器: 与 [`SeatFrameExecutor`] 同结构(单 RT 场景
/// 捕获 → uniform 上传 → Full/BlurVibrancy pane 绘制), 唯一差异是 uniforms/
/// fallback 由调用方(render::nav::glass_attached_nav_backing, role=Sheet)
/// 预装配传入, 不在本执行器内重算座形状; 复用同一 GlassHostState/RT 管线,
/// 不新造第二套。
pub struct AttachedNavBackingExecutor {
    pub ctx: egui::Context,
    pub rect_dp: egui::Rect,
    pub density: f32,
    pub tier: PipelineTier,
    pub uniforms: GlassUniforms,
    pub fallback: FallbackUniform,
    /// 玻璃下方内容快照(载体本地; ui 期录, prepare 读不到本帧 graphics)。
    pub scene: Vec<egui::epaint::ClippedShape>,
    prepared: Mutex<Option<wgpu::BindGroup>>,
}

impl AttachedNavBackingExecutor {
    pub fn new(
        ctx: egui::Context,
        rect_dp: egui::Rect,
        density: f32,
        tier: PipelineTier,
        uniforms: GlassUniforms,
        fallback: FallbackUniform,
        scene: Vec<egui::epaint::ClippedShape>,
    ) -> Self {
        Self {
            ctx,
            rect_dp,
            density,
            tier,
            uniforms,
            fallback,
            scene,
            prepared: Mutex::new(None),
        }
    }
}

impl CallbackTrait for AttachedNavBackingExecutor {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let state = resources.get_mut::<GlassHostState>().expect(
            "GlassHostState must be inserted into callback_resources before attached-nav frame",
        );
        // 单源判档(SeatFrameExecutor 同式): prepare/paint 共用 self.tier,
        // TintOnly 由调用方走 tint_only_pane_shape 纯 CPU 色块, 不进本回调。
        if self.tier == PipelineTier::TintOnly {
            return Vec::new();
        }
        let size_px = attached_nav_backdrop_size_px(self.rect_dp, self.density);
        let spec = rt_spec(RtKind::Backdrop, size_px);
        let stale = state
            .targets
            .get(&ATTACHED_NAV_BACKDROP_ID)
            .map(|rt: &RenderTarget| {
                rt.texture.width() != spec.width || rt.texture.height() != spec.height
            });
        if stale != Some(false) {
            state.targets.insert(
                ATTACHED_NAV_BACKDROP_ID,
                create_rt(device, RtKind::Backdrop, size_px, "attached-nav-capture"),
            );
        }
        let ppp = self.density;
        let primitives = self.ctx.tessellate(self.scene.clone(), ppp);
        let screen = ScreenDescriptor {
            size_in_pixels: [size_px[0].ceil() as u32, size_px[1].ceil() as u32],
            pixels_per_point: ppp,
        };
        let extra = state
            .render_capture(
                device,
                queue,
                encoder,
                ATTACHED_NAV_BACKDROP_ID,
                &primitives,
                &screen,
            )
            .unwrap_or_else(|e| {
                panic!("attached-nav capture {ATTACHED_NAV_BACKDROP_ID} unresolved: {e:?}")
            });
        let bytes = match self.tier {
            PipelineTier::Full => uniform_bytes(&self.uniforms).to_vec(),
            PipelineTier::BlurVibrancy => fallback_uniform_bytes(&self.fallback).to_vec(),
            PipelineTier::TintOnly => return extra,
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("attached-nav-uniform"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &bytes);
        let view = state.targets[&ATTACHED_NAV_BACKDROP_ID].view.clone();
        let bg = state.pipeline.bind_group(device, &buffer, &view);
        *self.prepared.lock().unwrap() = Some(bg);
        extra
    }

    fn paint(
        &self,
        info: PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let state = resources
            .get::<GlassHostState>()
            .expect("GlassHostState must be inserted before attached-nav frame paint");
        if self.tier == PipelineTier::TintOnly {
            return;
        }
        let vp = info.viewport_in_pixels();
        let viewport = [
            vp.left_px as f32,
            vp.top_px as f32,
            vp.width_px as f32,
            vp.height_px as f32,
        ];
        let guard = self.prepared.lock().unwrap();
        let bg = guard
            .as_ref()
            .expect("attached-nav frame paint before prepare produced a bind group");
        let pipeline = match self.tier {
            PipelineTier::Full => &state.pipeline.glass_pipeline,
            PipelineTier::BlurVibrancy => &state.pipeline.fallback_pipeline,
            PipelineTier::TintOnly => unreachable!("TintOnly returned above"),
        };
        let p = pipeline.as_ref().unwrap_or_else(|| {
            panic!(
                "tier {:?} selected but matching pipeline missing",
                self.tier
            )
        });
        render_pass.set_viewport(viewport[0], viewport[1], viewport[2], viewport[3], 0.0, 1.0);
        render_pass.set_pipeline(p);
        render_pass.set_bind_group(0, bg, &[]);
        render_pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
#[path = "material_scenes.rs"]
mod material_scenes;

#[cfg(test)]
mod fallback_tests {
    use super::*;
    use sleepy_core::prefs::store::UiStyle;
    use sleepy_glass::control::GlassMaterialRole;

    #[test]
    fn component_menu_keeps_side_corner_and_flat_rim_in_fallback_payload() {
        let theme = ThemeResolution {
            scheme: crate::theme::palette::light_scheme(),
            dark: false,
            ui_style: UiStyle::LiquidGlass,
        };
        for tier in [PipelineTier::Full, PipelineTier::BlurVibrancy] {
            let executor = SeatFrameExecutor::for_component(
                egui::Context::default(),
                egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(160.0, 80.0)),
                &theme,
                Some(tier),
                Backdrop::Host,
                Component::Control(GlassControl {
                    role: GlassMaterialRole::Menu,
                    ..Default::default()
                }),
                [24.0; 4],
                false,
                Vec::new(),
            )
            .unwrap();
            let f = executor.pane().fallback;
            assert_eq!(f.border, [0.0, 0.25, 0.15, 0.09]);
            assert_eq!(&f.params[2..], &[0.15, 1.0]);
        }
    }
}
