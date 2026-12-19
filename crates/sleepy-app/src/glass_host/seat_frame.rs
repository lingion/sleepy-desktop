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
use sleepy_glass::pipeline::wire::{fallback_uniform_bytes, uniform_bytes};

use super::pipeline::{create_rt, GlassHostState, RenderTarget};
use super::plan::{CaptureRequest, CaptureRole};
use crate::render::nav::glass_control_seat;
use crate::theme::palette::WakeUpColorScheme;

/// 场景捕获源 id: 本座自有 id 域, 与 dock 既有 1..=7 共存于不同宿主段;
/// 为避免与 dock 的 1 号 backdrop 在 GlassHostState.targets 中撞键, 取 0x100。
pub const SEAT_BACKDROP_ID: u32 = 0x100;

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
            prepared: Mutex::new(None),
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
        let stale = state
            .targets
            .get(&SEAT_BACKDROP_ID)
            .map(|rt: &RenderTarget| {
                rt.texture.width() != spec.width || rt.texture.height() != spec.height
            });
        if stale != Some(false) {
            state.targets.insert(
                SEAT_BACKDROP_ID,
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
            .render_capture(
                device,
                queue,
                encoder,
                SEAT_BACKDROP_ID,
                &primitives,
                &screen,
            )
            .unwrap_or_else(|e| panic!("seat capture {SEAT_BACKDROP_ID} unresolved: {e:?}"));
        // 座 uniforms 装配(单点) + 上传(与 GlassPaneCallback::prepare 同式)。
        let seat = glass_control_seat(
            &self.scheme,
            self.dark,
            self.seat_scale,
            self.density,
            self.tier,
        );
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
        let view = state.targets[&SEAT_BACKDROP_ID].view.clone();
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
