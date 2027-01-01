//! 网格内容层录制。复用共享捕获器和高斯通道，RT 只属于本帧 callback。
use super::pipeline::{create_rt, GlassHostState};
use crate::screens::schedule::float_drag::{
    float_blur_radius_dp, scrim_alpha_for, CourseFloatState,
};
use crate::screens::schedule::grid::GRID_BG_CORNER_DP;
use crate::theme::palette::WakeUpColorScheme;
use egui::epaint::{ClippedShape, PaintCallbackInfo, Shape};
use egui_wgpu::{Callback, CallbackResources, CallbackTrait, ScreenDescriptor};
use sleepy_glass::physics::{SpringDescription, SpringState};
use sleepy_glass::pipeline::frame::RtKind;
use sleepy_glass::pipeline::neutral::NeutralBlurPlan;
use std::sync::{Arc, Mutex};

const GRID_CAPTURE_ID: u32 = 0x200;
type CaptureRenderer = Arc<Mutex<Option<egui_wgpu::Renderer>>>;

#[derive(Clone)]
pub struct FloatGridEffects {
    max_texture_side: Option<u32>,
    scope: Option<(Option<i64>, i32)>,
    last_time: Option<f64>,
    fade: SpringState,
    capture: Option<CaptureRenderer>,
}
impl Default for FloatGridEffects {
    fn default() -> Self {
        Self {
            max_texture_side: None,
            scope: None,
            last_time: None,
            fade: SpringState::new(0.0),
            capture: None,
        }
    }
}
impl FloatGridEffects {
    /// 只能由实际 wgpu RenderState 和中性管线能力开启，逻辑环境默认关闭。
    pub fn set_gpu_limit(&mut self, limit: Option<u32>) {
        self.max_texture_side = limit;
    }
    pub fn reset(&mut self) {
        self.scope = None;
        self.last_time = None;
        self.fade.jump_to(0.0);
        self.capture = None;
    }
    /// CourseTableView.kt:660-666，expressive fastEffects：阻尼 1、刚度 3800；拖拽 snap。
    pub fn frame(
        &mut self,
        state: &CourseFloatState,
        table: Option<i64>,
        week: i32,
        now: f64,
    ) -> FloatGridEffectFrame {
        if self.scope != Some((table, week)) {
            self.reset();
            self.scope = Some((table, week));
        }
        let dt = self
            .last_time
            .replace(now)
            .map_or(0.0, |last| (now - last).max(0.0));
        if dt.is_finite() {
            self.fade.tick_delta(dt);
        }
        let target =
            float_blur_radius_dp(state.active() && state.week == week, state.dragging) / 20.0;
        if state.dragging || (state.active() && state.week != week) {
            self.fade.jump_to(0.0);
        } else if self.fade.target != target {
            self.fade.spring_to(
                target,
                SpringDescription {
                    mass: 1.0,
                    stiffness: 3800.0,
                    damping: 2.0 * 3800.0_f64.sqrt(),
                },
            );
        }
        let radius_dp = self.fade.value.clamp(0.0, 1.0) * 20.0;
        if radius_dp > 0.0 && self.max_texture_side.is_some() {
            self.capture
                .get_or_insert_with(|| Arc::new(Mutex::new(None)));
        } else {
            self.capture = None;
        }
        FloatGridEffectFrame {
            radius_dp,
            repaint: self.fade.is_running,
            max_texture_side: self.max_texture_side,
            capture: self.capture.clone(),
        }
    }
}
#[derive(Clone)]
pub struct FloatGridEffectFrame {
    pub radius_dp: f32,
    pub repaint: bool,
    max_texture_side: Option<u32>,
    capture: Option<CaptureRenderer>,
}
impl FloatGridEffectFrame {
    pub fn plan(&self, size: egui::Vec2, density: f32) -> Option<NeutralBlurPlan> {
        let limit = self.max_texture_side?;
        let plan = NeutralBlurPlan::new([size.x, size.y], self.radius_dp, density)?;
        plan.size_px.into_iter().all(|v| v <= limit).then_some(plan)
    }
    pub fn scrim_alpha(&self, blurred: bool) -> f32 {
        self.radius_dp / 20.0 * scrim_alpha_for(if blurred { 31 } else { 30 })
    }
}
pub struct GridBlurCapture {
    layer: egui::LayerId,
    start: usize,
}
pub struct RecordedGrid {
    pub rect: egui::Rect,
    pub scene: Vec<ClippedShape>,
}
impl GridBlurCapture {
    /// 在顶栏之后、网格背景之前登记边界，不插入图元，不分配 RT。
    pub fn begin(ui: &egui::Ui) -> Self {
        let layer = ui.layer_id();
        let start = ui
            .ctx()
            .graphics(|g| g.get(layer).map_or(0, |list| list.next_idx().0));
        Self { layer, start }
    }
    pub fn read(&self, ctx: &egui::Context) -> Option<RecordedGrid> {
        ctx.graphics(|g| {
            let list = g.get(self.layer)?;
            let mut entries = list
                .all_entries()
                .skip(self.start)
                .filter(|e| !matches!(e.shape, Shape::Noop));
            // 共享网格绘制的第一笔是实际分配的背景矩形，不复制行高或 padding 算法。
            let first = entries.next()?;
            let Shape::Rect(background) = &first.shape else {
                return None;
            };
            let rect = background.rect;
            let mut scene = std::iter::once(first)
                .chain(entries)
                .map(|entry| {
                    let mut local = entry.clone();
                    local.clip_rect = local
                        .clip_rect
                        .intersect(rect)
                        .translate(-rect.min.to_vec2());
                    local.shape.translate(-rect.min.to_vec2());
                    local
                })
                .collect::<Vec<_>>();
            // Android 的 Column 先画无圆角的 surface，再在效果层裁圆角。
            // 只改录制副本，避免把透明圆角卷进高斯后透出下方清晰网格。
            if let Shape::Rect(background) = &mut scene[0].shape {
                background.corner_radius = egui::CornerRadius::ZERO;
            }
            Some(RecordedGrid { rect, scene })
        })
    }
    /// 源网格 → 中性真模糊 → 遮罩。浮卡、菜单和导航在此之后绘制。
    pub fn paint(
        self,
        ui: &egui::Ui,
        frame: FloatGridEffectFrame,
        scheme: &WakeUpColorScheme,
    ) -> bool {
        if frame.repaint {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
        if frame.radius_dp <= 0.0 {
            return false;
        }
        let Some(grid) = self.read(ui.ctx()) else {
            return false;
        };
        let plan = frame.plan(grid.rect.size(), ui.ctx().pixels_per_point());
        let blurred = if let Some((plan, capture)) = plan
            .filter(|_| grid.scene.iter().all(|s| capturable(&s.shape)))
            .zip(frame.capture.clone())
        {
            ui.painter().add(Callback::new_paint_callback(
                grid.rect,
                NeutralBlurCallback {
                    ctx: ui.ctx().clone(),
                    rect: grid.rect,
                    density: ui.ctx().pixels_per_point(),
                    plan,
                    scene: grid.scene,
                    capture,
                    prepared: Mutex::new(None),
                },
            ));
            true
        } else {
            false
        };
        crate::render::float_host::paint_float_scrim_alpha(
            ui.painter(),
            grid.rect,
            scheme,
            frame.scrim_alpha(blurred),
        );
        blurred
    }
}
fn capturable(shape: &Shape) -> bool {
    match shape {
        Shape::Callback(_) => false,
        Shape::Mesh(mesh) => mesh.texture_id == egui::TextureId::default(),
        Shape::Rect(rect) => rect
            .brush
            .as_ref()
            .is_none_or(|brush| brush.fill_texture_id == egui::TextureId::default()),
        Shape::Vec(shapes) => shapes.iter().all(capturable),
        _ => true,
    }
}
struct NeutralBlurCallback {
    ctx: egui::Context,
    rect: egui::Rect,
    density: f32,
    plan: NeutralBlurPlan,
    scene: Vec<ClippedShape>,
    prepared: Mutex<Option<wgpu::BindGroup>>,
    capture: CaptureRenderer,
}
impl CallbackTrait for NeutralBlurCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(state) = resources.get_mut::<GlassHostState>() else {
            return Vec::new();
        };
        if !state.pipeline.neutral_available()
            || self
                .plan
                .size_px
                .into_iter()
                .any(|v| v > device.limits().max_texture_dimension_2d)
        {
            return Vec::new();
        }
        let primitives = self.ctx.tessellate(self.scene.clone(), self.density);
        let Ok(mut capture) = self.capture.lock() else {
            return Vec::new();
        };
        let renderer = capture.get_or_insert_with(|| {
            egui_wgpu::Renderer::new(
                device,
                super::pipeline::RT_FORMAT,
                egui_wgpu::RendererOptions::default(),
            )
        });
        // render_capture 仍是唯一录制入口。临时换入本浮卡的 Renderer，避免
        // 后续导航捕获上传缓冲时改写本次已编码的顶点和 uniform。
        std::mem::swap(&mut state.capture_renderer, renderer);
        // 纹理表属于各自 Renderer。上传完整字体图集，不消费主 Renderer 的增量。
        let font = self.ctx.fonts(|f| {
            egui::epaint::ImageDelta::full(f.image(), egui::epaint::TextureAtlas::texture_options())
        });
        state
            .capture_renderer
            .update_texture(device, queue, egui::TextureId::default(), &font);
        let size = self.plan.size_px.map(|v| v as f32);
        state.targets.insert(
            GRID_CAPTURE_ID,
            create_rt(device, RtKind::Backdrop, size, "float-grid-capture"),
        );
        let screen = ScreenDescriptor {
            size_in_pixels: self.plan.size_px,
            pixels_per_point: self.density,
        };
        let result = state.render_capture(
            device,
            queue,
            encoder,
            GRID_CAPTURE_ID,
            &primitives,
            &screen,
        );
        // 全部 callback prepare 先于 paint，输出不可留在会被后续 callback 覆写的共享槽。
        let source = state.targets.remove(&GRID_CAPTURE_ID);
        std::mem::swap(&mut state.capture_renderer, renderer);
        drop(capture);
        let (Ok(extra), Some(source)) = (result, source) else {
            return Vec::new();
        };
        let temp = create_rt(device, RtKind::BlurTemp, size, "float-grid-temp");
        let output = create_rt(device, RtKind::Backdrop, size, "float-grid-blurred");
        state.pipeline.compose_neutral_blur(
            device,
            queue,
            encoder,
            [&source, &temp, &output],
            &self.plan,
        );
        let bytes = self
            .plan
            .composite_bytes([self.rect.min.x, self.rect.min.y], GRID_BG_CORNER_DP);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("neutral-content-uniform"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform, 0, &bytes);
        let bind = state.pipeline.bind_group(device, &uniform, &output.view);
        if let Ok(mut prepared) = self.prepared.lock() {
            *prepared = Some(bind);
        }
        extra
    }
    fn paint(
        &self,
        info: PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(state) = resources.get::<GlassHostState>() else {
            return;
        };
        let Some(pipeline) = &state.pipeline.neutral_pipeline else {
            return;
        };
        let Ok(prepared) = self.prepared.lock() else {
            return;
        };
        let Some(bind) = prepared.as_ref() else {
            return;
        };
        let vp = info.viewport_in_pixels();
        pass.set_viewport(
            vp.left_px as f32,
            vp.top_px as f32,
            vp.width_px as f32,
            vp.height_px as f32,
            0.0,
            1.0,
        );
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    }
}
