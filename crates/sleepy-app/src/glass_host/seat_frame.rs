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
use sleepy_glass::pipeline::neutral::NeutralBlurPlan;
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

/// 片元坐标为屏幕像素: 返回把屏幕像素映射到本地 dp 的 frame 原点与缩放。
fn screen_frame(rect_dp: egui::Rect, density: f32) -> [f32; 4] {
    [
        -rect_dp.left(),
        -rect_dp.top(),
        1.0 / density,
        1.0 / density,
    ]
}

/// 绘制范围可能被页面过渡平移或缩放(viewport 与 rect_dp 不同), 但座内坐标仍按原始 dp。
/// 返回把屏幕像素映射到座内 dp 的 frame: 原点取 viewport 左上角, 缩放取 rect_dp 与 viewport 之比。
fn screen_frame_in_viewport(rect_dp: egui::Rect, viewport: egui::Rect, density: f32) -> [f32; 4] {
    let sx = rect_dp.width() / viewport.width();
    let sy = rect_dp.height() / viewport.height();
    [
        -viewport.left() * sx,
        -viewport.top() * sy,
        sx / density,
        sy / density,
    ]
}

/// 座的绑定组与其 uniform buffer: prepare 产出, paint 在绘制前按实际视口重写 uniform。
struct PreparedSeat {
    bind_group: wgpu::BindGroup,
    buffer: wgpu::Buffer,
    queue: wgpu::Queue,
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
    prepared: Mutex<Option<PreparedSeat>>,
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
    /// Use `into_shape` to select GPU material or the explicit TintOnly CPU path.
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
        let tier = tier?;
        let selected = if tier == PipelineTier::TintOnly {
            // An explicit CPU material does not enable optical navigation or
            // settings chrome. Preserve the shared source/grouping contract.
            let has_source = backdrop == Backdrop::Host
                || (backdrop == Backdrop::Override && matches!(component, Component::Control(_)));
            if !theme.glass_host_enabled() || !has_source {
                return None;
            }
            material(component, &theme.scheme, theme.dark, tier)?
        } else {
            resolve_component(theme, Some(tier), backdrop, component)?
        };
        let density = ctx.pixels_per_point();
        if !rect_dp.is_positive()
            || !rect_dp.is_finite()
            || !density.is_finite()
            || density <= 0.0
            || corners_dp.iter().any(|v| !v.is_finite() || *v < 0.0)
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
            tier,
            scene,
        );
        executor.component = Some((selected, corners_dp, circular_corners));
        Some(executor)
    }

    /// One paint entry for controls, menus, dialogs and sheets. GPU tiers
    /// capture the supplied backdrop; TintOnly never installs a GPU callback.
    /// Full uses a front hairline only for rims absent from the analytic shader.
    pub fn into_shape(self) -> egui::Shape {
        if self.tier == PipelineTier::TintOnly {
            return super::pipeline::tint_only_pane_shapes(
                self.rect_dp,
                &self.pane().fallback,
                self.density,
            );
        }
        let front_rim = self.component.as_ref().and_then(|(selected, _, _)| {
            let rim = selected.rim?;
            if self.tier != PipelineTier::Full
                || rim.analytic_stroke
                || (rim.side == 0.0 && rim.corner == 0.0 && rim.flat == 0.0)
            {
                return None;
            }
            let mut fallback = self.pane().fallback;
            fallback.tint = [0.0; 4];
            Some(super::pipeline::tint_only_pane_shapes(
                self.rect_dp,
                &fallback,
                self.density,
            ))
        });
        let callback =
            egui::Shape::Callback(egui_wgpu::Callback::new_paint_callback(self.rect_dp, self));
        match front_rim {
            Some(rim) => egui::Shape::Vec(vec![callback, rim]),
            None => callback,
        }
    }

    fn component_blur_plan(&self) -> Option<NeutralBlurPlan> {
        if self.tier != PipelineTier::BlurVibrancy {
            return None;
        }
        let (selected, _, _) = self.component.as_ref()?;
        NeutralBlurPlan::new(
            [self.rect_dp.width(), self.rect_dp.height()],
            selected.style.blur as f32,
            self.density,
        )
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
            return self.with_screen_origin(pane);
        }
        let side = 36.0 * self.seat_scale;
        let selected = material(
            Component::Control(GlassControl::default()),
            &self.scheme,
            self.dark,
            self.tier,
        )
        .expect("regular controls always have a body");
        self.with_screen_origin(component_pane(
            &selected,
            [side; 2],
            [side / 2.0; 4],
            true,
            self.density,
            self.tier,
        ))
    }

    fn with_screen_origin(
        &self,
        mut pane: crate::render::nav::GlassControlSeat,
    ) -> crate::render::nav::GlassControlSeat {
        // Fragment positions remain in screen pixels after set_viewport.
        // The captured scene and sampling fields are pane-local.
        let frame = screen_frame(self.rect_dp, self.density);
        pane.uniforms.u_frame = frame;
        pane.fallback.frame = frame;
        pane
    }

    /// 座 uniform 字节单点装配。frame 为 Some 时覆盖屏幕到座内的映射(视口与原始 rect 不同时)。
    /// TintOnly 不上传 uniform, 返回 None。
    fn uniform_upload(&self, frame: Option<[f32; 4]>) -> Option<Vec<u8>> {
        let mut seat = self.pane();
        if let Some(frame) = frame {
            seat.uniforms.u_frame = frame;
            seat.fallback.frame = frame;
        }
        match self.tier {
            PipelineTier::Full => Some(uniform_bytes(&seat.uniforms).to_vec()),
            PipelineTier::BlurVibrancy => Some(fallback_uniform_bytes(&seat.fallback).to_vec()),
            PipelineTier::TintOnly => None,
        }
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
        // All callbacks prepare before any paints. Each seat or component
        // must retain its own texture even if the next has identical bounds.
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
        state.sync_capture_fonts(&self.ctx, device, queue);
        let extra = state
            .render_capture(device, queue, encoder, capture_id, &primitives, &screen)
            .unwrap_or_else(|e| panic!("seat capture {capture_id} unresolved: {e:?}"));
        // 座 uniforms 装配(单点) + 上传(与 GlassPaneCallback::prepare 同式)。
        let Some(bytes) = self.uniform_upload(None) else {
            return extra;
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("seat-uniform"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &bytes);
        let view = if let Some(plan) = self.component_blur_plan() {
            // Fallback WGSL expects a prefiltered source, unlike Full's own
            // optical sampling. Reuse the existing separable Gaussian passes.
            let temp = create_rt(device, RtKind::BlurTemp, size_px, "component-blur-temp");
            let output = create_rt(device, RtKind::Backdrop, size_px, "component-blurred");
            state.pipeline.compose_neutral_blur(
                device,
                queue,
                encoder,
                [&state.targets[&capture_id], &temp, &output],
                &plan,
            );
            output.view
        } else {
            state.targets[&capture_id].view.clone()
        };
        state.targets.remove(&capture_id);
        let bg = state.pipeline.bind_group(device, &buffer, &view);
        *self.prepared.lock().unwrap() = Some(PreparedSeat {
            bind_group: bg,
            buffer,
            queue: queue.clone(),
        });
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
        let prepared = guard
            .as_ref()
            .expect("seat frame paint before prepare produced a bind group");
        // 过渡中视口可能平移或缩放: 按实际绘制范围重写本座 uniform, 静止帧(两者相等)不写。
        if info.viewport != self.rect_dp && info.viewport.is_positive() {
            let frame = screen_frame_in_viewport(self.rect_dp, info.viewport, self.density);
            if let Some(bytes) = self.uniform_upload(Some(frame)) {
                prepared.queue.write_buffer(&prepared.buffer, 0, &bytes);
            }
        }
        let bg = &prepared.bind_group;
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
        mut uniforms: GlassUniforms,
        mut fallback: FallbackUniform,
        scene: Vec<egui::epaint::ClippedShape>,
    ) -> Self {
        // 装配函数按局部坐标给原点; 片元坐标是屏幕像素, 这里换成屏幕原点。
        let frame = screen_frame(rect_dp, density);
        uniforms.u_frame = frame;
        fallback.frame = frame;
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
        state.sync_capture_fonts(&self.ctx, device, queue);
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

    #[test]
    fn component_shape_supports_all_tiers_and_maps_screen_pixels_to_local_dp() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(160.0, 80.0));
        for dark in [false, true] {
            let theme = ThemeResolution {
                scheme: if dark {
                    crate::theme::palette::dark_scheme()
                } else {
                    crate::theme::palette::light_scheme()
                },
                dark,
                ui_style: UiStyle::LiquidGlass,
            };
            for tier in [
                PipelineTier::Full,
                PipelineTier::BlurVibrancy,
                PipelineTier::TintOnly,
            ] {
                for density in [1.0, 2.75] {
                    let mut executor = SeatFrameExecutor::for_component(
                        egui::Context::default(),
                        rect,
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
                    .expect("explicit TintOnly must retain a CPU material");
                    executor.density = density;
                    let pane = executor.pane();
                    let expected = [-10.0, -20.0, 1.0 / density, 1.0 / density];
                    assert_eq!(pane.uniforms.u_frame, expected);
                    assert_eq!(pane.fallback.frame, expected);
                    assert_eq!(
                        pane.fallback.size_shape,
                        [160.0 * density, 80.0 * density, 160.0, 80.0]
                    );
                    assert_eq!(pane.fallback.params[1] / density, 0.5);
                    let blur = executor.component_blur_plan();
                    if tier == PipelineTier::BlurVibrancy {
                        let plan = blur.expect("raw fallback capture needs Gaussian blur");
                        assert_eq!(
                            plan.size_px,
                            [(160.0 * density) as u32, (80.0 * density) as u32]
                        );
                        assert!((plan.sigma_px - (0.57735 * 12.0 * density + 0.5)).abs() < 1e-5);
                    } else {
                        assert!(blur.is_none());
                    }
                    match (tier, executor.into_shape()) {
                        (PipelineTier::TintOnly, egui::Shape::Path(path)) => {
                            assert_eq!(path.stroke.width, 0.5);
                            assert!(path.fill.a() > 0);
                        }
                        (PipelineTier::BlurVibrancy, egui::Shape::Callback(callback)) => {
                            assert_eq!(callback.rect, rect);
                        }
                        (PipelineTier::Full, egui::Shape::Vec(shapes)) => {
                            assert_eq!(shapes.len(), 2);
                            assert!(matches!(shapes[0], egui::Shape::Callback(_)));
                            let egui::Shape::Path(rim) = &shapes[1] else {
                                panic!("nonanalytic Full rim must overlay the callback")
                            };
                            assert_eq!(rim.fill, egui::Color32::TRANSPARENT);
                            assert_eq!(rim.stroke.width, 0.5);
                        }
                        _ => panic!("material selected the wrong rendering path"),
                    }
                }
            }
        }
    }

    #[test]
    fn control_seat_maps_screen_pixels_to_local_dp() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(36.0, 36.0));
        for density in [1.0, 2.75] {
            for tier in [PipelineTier::Full, PipelineTier::BlurVibrancy] {
                let executor = SeatFrameExecutor::new(
                    egui::Context::default(),
                    rect,
                    1.0,
                    crate::theme::palette::light_scheme(),
                    false,
                    density,
                    tier,
                    Vec::new(),
                );
                let pane = executor.pane();
                let expected = [-10.0, -20.0, 1.0 / density, 1.0 / density];
                assert_eq!(pane.uniforms.u_frame, expected);
                assert_eq!(pane.fallback.frame, expected);
            }
        }
    }

    #[test]
    fn attached_nav_maps_screen_pixels_to_local_dp() {
        let bar = egui::Rect::from_min_size(egui::pos2(0.0, 700.0), egui::vec2(400.0, 80.0));
        for density in [1.0, 2.75] {
            for tier in [PipelineTier::Full, PipelineTier::BlurVibrancy] {
                let backing =
                    crate::render::nav::glass_attached_nav_backing(bar, true, density, tier);
                let executor = AttachedNavBackingExecutor::new(
                    egui::Context::default(),
                    backing.rect_dp,
                    density,
                    tier,
                    backing.uniforms,
                    backing.fallback,
                    Vec::new(),
                );
                assert_eq!(executor.rect_dp.min, egui::pos2(8.0, 700.0));
                let expected = [-8.0, -700.0, 1.0 / density, 1.0 / density];
                assert_eq!(executor.uniforms.u_frame, expected);
                assert_eq!(executor.fallback.frame, expected);
            }
        }
    }

    #[test]
    fn cpu_component_preserves_theme_source_and_grouping_gates() {
        let mut theme = ThemeResolution {
            scheme: crate::theme::palette::light_scheme(),
            dark: false,
            ui_style: UiStyle::LiquidGlass,
        };
        let control = Component::Control(GlassControl::default());
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(36.0, 36.0));
        let make = |theme: &ThemeResolution, tier, source, component, rect, corners| {
            SeatFrameExecutor::for_component(
                egui::Context::default(),
                rect,
                theme,
                tier,
                source,
                component,
                corners,
                true,
                Vec::new(),
            )
        };
        for source in [Backdrop::Host, Backdrop::Override] {
            assert!(make(
                &theme,
                Some(PipelineTier::TintOnly),
                source,
                control,
                rect,
                [18.0; 4]
            )
            .is_some());
        }
        for source in [Backdrop::Grouped, Backdrop::Missing] {
            assert!(make(
                &theme,
                Some(PipelineTier::TintOnly),
                source,
                control,
                rect,
                [18.0; 4]
            )
            .is_none());
        }
        assert!(make(&theme, None, Backdrop::Host, control, rect, [18.0; 4]).is_none());
        assert!(make(
            &theme,
            Some(PipelineTier::TintOnly),
            Backdrop::Override,
            Component::Slider { lift: 1.0 },
            rect,
            [18.0; 4]
        )
        .is_none());
        assert!(make(
            &theme,
            Some(PipelineTier::TintOnly),
            Backdrop::Host,
            Component::Slider { lift: 0.0 },
            rect,
            [18.0; 4]
        )
        .is_none());
        assert!(make(
            &theme,
            Some(PipelineTier::Full),
            Backdrop::Host,
            control,
            rect,
            [f32::NAN; 4]
        )
        .is_none());
        assert!(make(
            &theme,
            Some(PipelineTier::TintOnly),
            Backdrop::Host,
            control,
            egui::Rect::NOTHING,
            [18.0; 4]
        )
        .is_none());
        theme.ui_style = UiStyle::Classic;
        assert!(make(
            &theme,
            Some(PipelineTier::TintOnly),
            Backdrop::Host,
            control,
            rect,
            [18.0; 4]
        )
        .is_none());
    }

    #[test]
    fn full_component_does_not_duplicate_analytic_or_absent_hairlines() {
        let theme = ThemeResolution {
            scheme: crate::theme::palette::light_scheme(),
            dark: false,
            ui_style: UiStyle::LiquidGlass,
        };
        for role in [
            GlassMaterialRole::Regular,
            GlassMaterialRole::Alert,
            GlassMaterialRole::Sheet,
        ] {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(160.0, 80.0));
            let executor = SeatFrameExecutor::for_component(
                egui::Context::default(),
                rect,
                &theme,
                Some(PipelineTier::Full),
                Backdrop::Host,
                Component::Control(GlassControl {
                    role,
                    ..Default::default()
                }),
                [24.0; 4],
                false,
                Vec::new(),
            )
            .unwrap();
            let egui::Shape::Callback(callback) = executor.into_shape() else {
                panic!("analytic, absent and zero-alpha rims need no extra stroke");
            };
            assert_eq!(callback.rect, rect);
        }
    }
}

#[cfg(test)]
mod viewport_frame_tests {
    use super::*;

    const DENSITY: f32 = 2.0;

    fn seat_rect() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(160.0, 80.0))
    }

    /// 与片元着色器同式: 屏幕像素乘缩放再加原点, 得到座内 dp。
    fn pixel_to_local(frame: [f32; 4], px: egui::Pos2) -> egui::Pos2 {
        egui::pos2(px.x * frame[2] + frame[0], px.y * frame[3] + frame[1])
    }

    fn assert_viewport_maps_to_seat(rect: egui::Rect, viewport: egui::Rect) {
        let frame = screen_frame_in_viewport(rect, viewport, DENSITY);
        let top_left = pixel_to_local(
            frame,
            egui::pos2(viewport.min.x * DENSITY, viewport.min.y * DENSITY),
        );
        let bottom_right = pixel_to_local(
            frame,
            egui::pos2(viewport.max.x * DENSITY, viewport.max.y * DENSITY),
        );
        assert!(
            top_left.x.abs() < 1e-3 && top_left.y.abs() < 1e-3,
            "{top_left:?}"
        );
        assert!(
            (bottom_right.x - rect.width()).abs() < 1e-3,
            "{bottom_right:?}"
        );
        assert!(
            (bottom_right.y - rect.height()).abs() < 1e-3,
            "{bottom_right:?}"
        );
    }

    #[test]
    fn viewport_equal_to_rect_matches_screen_frame() {
        let rect = seat_rect();
        let expected = screen_frame(rect, DENSITY);
        let actual = screen_frame_in_viewport(rect, rect, DENSITY);
        for (a, e) in actual.iter().zip(expected.iter()) {
            assert!((a - e).abs() < 1e-6, "{actual:?} != {expected:?}");
        }
    }

    #[test]
    fn pan_only_viewport_maps_corners_to_seat_bounds() {
        let rect = seat_rect();
        assert_viewport_maps_to_seat(rect, rect.translate(egui::vec2(30.0, 12.0)));
    }

    #[test]
    fn scaled_and_panned_viewport_maps_corners_to_seat_bounds() {
        let rect = seat_rect();
        let viewport =
            egui::Rect::from_min_size(rect.min + egui::vec2(30.0, 12.0), rect.size() * 0.9);
        assert_viewport_maps_to_seat(rect, viewport);
    }
}
