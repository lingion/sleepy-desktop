//! 义务5: Dock 四层执行器 + DockFrame RT 管理(控制器裁决 A 第二案)。
//! 真源 LiquidGlassNavigationBar.kt(基线 b356e2349)四层:
//!   层1 platter(:530-616, bg/border/沉底 + pill 光学)
//!   层2 外部字形(:620-664, Difference 裁剪由字形捕获域承担)
//!   层3 lens(:664-855, lensBackdrop=combine(backdrop, platterBackdrop) :180)
//!   层4 lensContent(:857-953, 字形二次光学, glow 恒 None :913)
//!
//! 纯 CPU 指令日志(execute_dock_steps)是契约锁面: 锁编码指令序列/RT 尺寸/
//! viewport/scissor; DockFrameExecutor 把同一日志映射成真实 wgpu 编码。
//! 本机 GuC 固件缺陷禁 GPU 实跑, 执行路径只过 cargo check/test(日志层),
//! 真渲染验证归 CI xvfb+llvmpipe(desktop-2 矩阵)。
//!
//! egui-wgpu 0.38 prepare 时序(registry 源码 renderer.rs:1167-1187 已核):
//! 全部 callback 的 prepare 先于 egui 主 pass 逐一执行(:1169 循环), 之后
//! finish_prepare(:1181), paint 在主 pass 内。捕获/合成/platter 光学 pass
//! 全在 prepare 编码提交; lens/lensContent 主屏 pass 在 paint 内绘制
//! (viewport=载体 px, scissor=lens px, 与指令日志同值)。
//! 只有 Callback::new_paint_callback 一个入口(lib.rs:33), 执行器搭载体
//! 矩形的 paint callback 进场。独立 capture_renderer 的字体纹理由
//! sync_capture_fonts 同步完整图集，render_capture 单独提交每次捕获。

use std::sync::{Arc, Mutex};

use egui::epaint::{ClippedShape, PaintCallbackInfo};
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use sleepy_glass::physics::dock::BAR_HEIGHT;
use sleepy_glass::pipeline::decide::PipelineTier;
use sleepy_glass::pipeline::frame::RtKind;
use sleepy_glass::pipeline::wire::{fallback_uniform_bytes, haze_blur_pass_pair, uniform_bytes};

use super::pipeline::{create_rt, GlassHostState};
use super::plan::{CaptureRole, DrawTarget, PaneRequest, PlanError, Step};
use crate::render::nav::{
    platter_haze_atlas, DockFrame, DockFrameInput, DockPaneSpec, DOCK_BACKDROP_ID,
    DOCK_BLUR_TEMP_ID, DOCK_GLYPHS_ID, DOCK_HAZE_ID, DOCK_LENS_BACKDROP_ID, DOCK_PLATTER_ID,
    DOCK_PLATTER_SOURCE_ID, DOCK_SHADOW_ROOM_DP,
};

/// lens 光学 pass 闸(:751/:893 lift>0.001)。
const LIFT_GATE: f32 = 0.001;

/// 一条字形(窗口坐标 shape + clip), 捕获时平移到载体本地域。
#[derive(Debug, Clone)]
pub struct DockGlyph {
    pub shape: egui::epaint::Shape,
    pub clip_rect: egui::Rect,
}

/// 字形捕获域平移: 窗口坐标 → 载体 RT 本地(减载体原点), clip 同步平移。
pub fn glyph_capture_shapes(glyphs: &[DockGlyph], carrier_origin: egui::Pos2) -> Vec<ClippedShape> {
    let delta = -carrier_origin.to_vec2();
    glyphs
        .iter()
        .map(|g| {
            let mut shape = g.shape.clone();
            shape.translate(delta);
            ClippedShape::new(g.clip_rect.translate(delta), shape)
        })
        .collect()
}

/// 捕获 id → RT 物理 px 尺寸表(域约定见 dock_four_layer_contract.rs 文件头):
/// 载体域四块(backdrop/platter 输出/lensBackdrop/glyphs)= 载体 px;
/// platter 源裁剪 = 载体宽 × BAR_HEIGHT; haze 双图谱/中间趟走 atlas 单点。
pub fn plan_dock_capture_ids(input: &DockFrameInput) -> Vec<(u32, [f32; 2])> {
    let d = input.density;
    let carrier = [
        input.carrier_rect.width() * d,
        input.carrier_rect.height() * d,
    ];
    let mut sizes: Vec<(u32, [f32; 2])> = vec![
        (DOCK_BACKDROP_ID, carrier),
        (DOCK_PLATTER_SOURCE_ID, [carrier[0], BAR_HEIGHT * d]),
        (DOCK_PLATTER_ID, carrier),
        (DOCK_LENS_BACKDROP_ID, carrier),
        (DOCK_GLYPHS_ID, carrier),
    ];
    if let Some(atlas) = platter_haze_atlas(input) {
        sizes.push((DOCK_HAZE_ID, atlas.size_px));
        sizes.push((
            DOCK_BLUR_TEMP_ID,
            [
                atlas.clear_bounds_px.width(),
                atlas.clear_bounds_px.height(),
            ],
        ));
    }
    sizes
}

/// 执行器编码指令(契约锁面; 真实 wgpu 编码是本序列的薄映射)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DockCommand {
    /// egui 场景录进捕获 RT(haze/中间趟是纯 GPU 合成目标, 不录场景)。
    RenderCapture {
        id: u32,
    },
    CopyTexture {
        from: u32,
        to: u32,
    },
    BlurPass {
        from: u32,
        to: u32,
        horizontal: bool,
        sigma_px: f32,
    },
    /// 预乘 SRC_OVER 叠图(lensBackdrop = backdrop × platterBackdrop)。
    BlitOver {
        from: u32,
        to: u32,
    },
    GlassPass {
        source: u32,
        target: DrawTarget,
        viewport_px: [f32; 4],
        scissor_px: [u32; 4],
    },
}

/// 纯 CPU 指令日志: 与真实编码同序。漏 RT 显式 panic(plan.rs 同一不变量
/// 的执行层, 不静默)。TintOnly 不装光学/高斯 pass。
pub fn execute_dock_steps(
    input: &DockFrameInput,
    frame: &DockFrame,
    steps: &[Step],
    sizes: &[(u32, [f32; 2])],
) -> Vec<DockCommand> {
    // 全部捕获 id 必须已有 RT 尺寸(漏一块 = 整层采样错背景)。
    for c in &frame.captures {
        if !sizes.iter().any(|(id, _)| *id == c.id) {
            panic!("dock RT missing: {:?}", PlanError::MissingCapture(c.id));
        }
    }
    let d = input.density;
    let carrier_vp = [
        input.carrier_rect.min.x * d,
        input.carrier_rect.min.y * d,
        input.carrier_rect.width() * d,
        input.carrier_rect.height() * d,
    ];
    let platter_vp = [0.0, DOCK_SHADOW_ROOM_DP * d, carrier_vp[2], BAR_HEIGHT * d];
    let platter_sc = [
        platter_vp[0] as u32,
        platter_vp[1] as u32,
        platter_vp[2] as u32,
        platter_vp[3] as u32,
    ];
    let lens_origin =
        crate::render::nav::lens_carrier_origin_px(input, frame.layout, frame.lens_rect);
    let lens_sc = [
        (carrier_vp[0] + lens_origin[0]) as u32,
        (carrier_vp[1] + lens_origin[1]) as u32,
        (frame.lens_rect.width() * d) as u32,
        (frame.lens_rect.height() * d) as u32,
    ];
    let mut log: Vec<DockCommand> = Vec::new();
    let mut haze_composed = false;
    let mut lens_backdrop_composed = false;
    for step in steps {
        match *step {
            Step::Capture(i) => {
                let c = frame.captures[i];
                // haze 双图谱/中间趟与 lensBackdrop 由 GPU 合成填充
                // (copy+高斯 / copy+blit), 不录 egui 场景; platter RT 录
                // bg/border/沉底场景, 光学 pass 以 Load 叠上。
                if c.role != CaptureRole::HazeSource && c.id != DOCK_LENS_BACKDROP_ID {
                    log.push(DockCommand::RenderCapture { id: c.id });
                }
            }
            Step::Pane(i) => {
                // platter 消费前: haze 双图谱合成(clear copy + 两趟高斯)。
                if !haze_composed {
                    haze_composed = true;
                    if let Some(atlas) = &frame.platter_atlas {
                        log.push(DockCommand::CopyTexture {
                            from: DOCK_PLATTER_SOURCE_ID,
                            to: DOCK_HAZE_ID,
                        });
                        // 旧图谱路径喂 Android radius 单位(Effect.kt:251 注释),
                        // createBlurEffect 内部 HWUI radius→sigma(:270-277);
                        // 桌面显式走同一换算单点再进离散核。σ≤0 恒等不编码。
                        let sigma = sleepy_glass::fallback::android_blur_radius_to_sigma(
                            atlas.remaining_blur_px,
                        );
                        if haze_blur_pass_pair(atlas, sigma).is_some() {
                            log.push(DockCommand::BlurPass {
                                from: DOCK_HAZE_ID,
                                to: DOCK_BLUR_TEMP_ID,
                                horizontal: true,
                                sigma_px: sigma,
                            });
                            log.push(DockCommand::BlurPass {
                                from: DOCK_BLUR_TEMP_ID,
                                to: DOCK_HAZE_ID,
                                horizontal: false,
                                sigma_px: sigma,
                            });
                        }
                    }
                }
                let pane = frame.panes[i];
                if input.tier != PipelineTier::TintOnly {
                    match pane.target {
                        DrawTarget::Capture(_) => {
                            log.push(DockCommand::GlassPass {
                                source: pane.source,
                                target: pane.target,
                                viewport_px: platter_vp,
                                scissor_px: platter_sc,
                            });
                            // 层1 主屏可见面(:575-586 drawPlainBackdrop 画在
                            // 自身 bg/border/沉底之上): 同一 uniforms 在屏幕
                            // platter 域再画一遍, 不随 lift 闸(静置也要可见)。
                            let screen_vp = [
                                carrier_vp[0],
                                carrier_vp[1] + DOCK_SHADOW_ROOM_DP * d,
                                platter_vp[2],
                                platter_vp[3],
                            ];
                            log.push(DockCommand::GlassPass {
                                source: pane.source,
                                target: DrawTarget::Screen,
                                viewport_px: screen_vp,
                                scissor_px: [
                                    screen_vp[0] as u32,
                                    screen_vp[1] as u32,
                                    screen_vp[2] as u32,
                                    screen_vp[3] as u32,
                                ],
                            });
                        }
                        DrawTarget::Screen => {
                            // lensBackdrop 合成先于首个主屏 pane(:180 combine)。
                            if !lens_backdrop_composed {
                                lens_backdrop_composed = true;
                                log.push(DockCommand::CopyTexture {
                                    from: DOCK_BACKDROP_ID,
                                    to: DOCK_LENS_BACKDROP_ID,
                                });
                                log.push(DockCommand::BlitOver {
                                    from: DOCK_PLATTER_ID,
                                    to: DOCK_LENS_BACKDROP_ID,
                                });
                            }
                            // lift 闸(:751/:893): 静置不画 lens/lensContent。
                            if input.lift > LIFT_GATE {
                                log.push(DockCommand::GlassPass {
                                    source: pane.source,
                                    target: DrawTarget::Screen,
                                    viewport_px: carrier_vp,
                                    scissor_px: lens_sc,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    log
}

/// GlassPass → pane 索引映射(prepare 消费; 纯 CPU 可测面)。
/// 严格 (source,target) 命中优先; 层1 主屏可见面(execute_dock_steps 在
/// platter Capture pass 后额外发射的同源 Screen pass, panes 无对应条目)
/// 按 source 回退匹配 Capture 目标 pane — 该 pass 与 platter 光学 pass
/// 共用同一 spec/uniforms(:575-586 drawPlainBackdrop 同材质画两域)。
/// 评审修复轮1 P1-1: 原严格反查对 (HAZE|PLATTER_SOURCE, Screen) 必 panic。
pub fn resolve_glass_pass_pane(
    panes: &[PaneRequest],
    source: u32,
    target: DrawTarget,
) -> Option<usize> {
    panes
        .iter()
        .position(|p| p.source == source && p.target == target)
        .or_else(|| {
            if target == DrawTarget::Screen {
                panes
                    .iter()
                    .position(|p| p.source == source && matches!(p.target, DrawTarget::Capture(_)))
            } else {
                None
            }
        })
}

/// 主屏 pass 的片元坐标是整屏像素，捕获 pass 是 RT 局部像素；主屏要再减去载体左上角。
pub fn pane_for_target(
    spec: &DockPaneSpec,
    target: DrawTarget,
    carrier_min: egui::Pos2,
) -> DockPaneSpec {
    let mut spec = *spec;
    if target == DrawTarget::Screen {
        let (uniforms, fallback) = match &mut spec {
            DockPaneSpec::Platter { uniforms, fallback }
            | DockPaneSpec::Lens { uniforms, fallback }
            | DockPaneSpec::LensContent { uniforms, fallback } => (uniforms, fallback),
        };
        for frame in [&mut uniforms.u_frame, &mut fallback.frame] {
            frame[0] -= carrier_min.x;
            frame[1] -= carrier_min.y;
        }
    }
    spec
}

/// RT kind 按捕获角色分派(rt_spec 对 kind 只差 label 语义, mip/sample 同)。
fn rt_kind_for(role: CaptureRole, id: u32) -> RtKind {
    match role {
        CaptureRole::HazeSource => {
            if id == DOCK_BLUR_TEMP_ID {
                RtKind::BlurTemp
            } else {
                RtKind::HazeAtlas
            }
        }
        CaptureRole::LensContent => RtKind::LensContent,
        CaptureRole::Backdrop | CaptureRole::LensBackdrop => RtKind::Backdrop,
    }
}

/// paint 阶段主屏 pass 的预备 bind group(lens + lensContent)与 scissor。
struct PreparedPass {
    bind: wgpu::BindGroup,
    viewport_px: [f32; 4],
    scissor_px: [u32; 4],
    lens: bool,
}

/// LiquidGlassNavigationBar.kt:692-720：镜片独立投影，单位为逻辑点。
/// offsetY=8*lift、blur=8、黑色 alpha=dark .35/light .18，沿用安卓截断。
pub fn dock_lens_shadow(
    input: &DockFrameInput,
    frame: &DockFrame,
) -> Option<egui::epaint::RectShape> {
    let alpha = (if input.dark { 0.35 } else { 0.18 }) * input.lift.clamp(0.0, 1.0);
    if input.lift <= LIFT_GATE || alpha <= 0.001 {
        return None;
    }
    let origin = crate::render::nav::lens_carrier_origin_px(input, frame.layout, frame.lens_rect);
    let rect = egui::Rect::from_min_size(
        input.carrier_rect.min
            + egui::vec2(
                origin[0] / input.density,
                origin[1] / input.density + 8.0 * input.lift,
            ),
        egui::vec2(frame.lens_rect.width(), frame.lens_rect.height()),
    );
    Some(
        egui::epaint::RectShape::filled(
            rect,
            rect.height() / 2.0,
            egui::Color32::from_black_alpha((alpha * 255.0) as u8),
        )
        .with_blur_width(8.0),
    )
}

/// 底盘 callback 写入 platter_slot(图标之前), 镜片 callback 追加在末尾(图标之后)；
/// 抬升时两者之间夹镜片投影；两段共享一次 prepare 和字形捕获。
pub fn paint_dock_frame(
    painter: &egui::Painter,
    platter_slot: egui::layers::ShapeIdx,
    input: DockFrameInput,
    frame: DockFrame,
    scene: Vec<ClippedShape>,
    glyphs: Vec<ClippedShape>,
) {
    let carrier = input.carrier_rect;
    let shadow = dock_lens_shadow(&input, &frame);
    let executor = Arc::new(DockFrameExecutor::new(
        painter.ctx().clone(),
        input,
        frame,
        scene,
        glyphs,
    ));
    painter.set(
        platter_slot,
        egui_wgpu::Callback::new_paint_callback(
            carrier,
            DockPaintPart {
                executor: executor.clone(),
                lens: false,
            },
        ),
    );
    if let Some(shadow) = shadow {
        painter.add(shadow);
    }
    painter.add(egui_wgpu::Callback::new_paint_callback(
        carrier,
        DockPaintPart {
            executor,
            lens: true,
        },
    ));
}

struct DockPaintPart {
    executor: Arc<DockFrameExecutor>,
    lens: bool,
}

impl CallbackTrait for DockPaintPart {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if self.lens {
            Vec::new()
        } else {
            self.executor
                .prepare(device, queue, screen, encoder, resources)
        }
    }

    fn paint(
        &self,
        _info: PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        self.executor.paint_passes(pass, resources, Some(self.lens));
    }
}

/// ui 阶段场景快照(载体本地坐标; 层序保持)。必须在 Dock 自身元素
/// (沉底/字形/callback)绘制之前调用 — egui end_pass 会清空 graphics,
/// prepare 阶段读不到本帧图形, 快照只能落在 ui 期。PaintCallback 形状
/// 剔出(防递归采样; 基线 backdrop 只录 DrawScope 内容)。
pub fn scene_capture_shapes(
    ctx: &egui::Context,
    layers: &[egui::LayerId],
    carrier_origin: egui::Pos2,
) -> Vec<ClippedShape> {
    ctx.graphics(|g| {
        let mut out = Vec::new();
        for layer in layers {
            if let Some(list) = g.get(*layer) {
                for entry in list.all_entries() {
                    if matches!(entry.shape, egui::epaint::Shape::Callback(_)) {
                        continue;
                    }
                    let mut shape = entry.shape.clone();
                    shape.translate(-carrier_origin.to_vec2());
                    out.push(ClippedShape {
                        clip_rect: entry.clip_rect.translate(-carrier_origin.to_vec2()),
                        shape,
                        transform_after_tessellation: entry.transform_after_tessellation,
                    });
                }
            }
        }
        out
    })
}

/// 四层执行器(搭载体矩形 paint callback 进场)。prepare 完成捕获/合成/
/// platter 光学 pass 与主屏 bind group 预备; paint 画 lens/lensContent。
pub struct DockFrameExecutor {
    pub ctx: egui::Context,
    pub input: DockFrameInput,
    pub frame: DockFrame,
    /// 玻璃下方内容快照(ui 期录, 载体本地; 不含 Dock 自身元素)。
    pub scene: Vec<ClippedShape>,
    /// 字形捕获快照(层2 外部字形, 载体本地)。
    pub glyphs: Vec<ClippedShape>,
    prepared: Mutex<Vec<PreparedPass>>,
}

impl DockFrameExecutor {
    pub fn new(
        ctx: egui::Context,
        input: DockFrameInput,
        frame: DockFrame,
        scene: Vec<ClippedShape>,
        glyphs: Vec<ClippedShape>,
    ) -> Self {
        Self {
            ctx,
            input,
            frame,
            scene,
            glyphs,
            prepared: Mutex::new(Vec::new()),
        }
    }

    /// platter 域读回(:530-616 层1): 场景 + bg/border + 沉底底盘, 上移
    /// 阴影房使 platter 左上即 RT 原点(与 haze clear 槽零原点采样一致)。
    fn platter_scene_shapes(&self) -> Vec<ClippedShape> {
        let up = egui::vec2(0.0, -DOCK_SHADOW_ROOM_DP);
        let mut out: Vec<ClippedShape> = self
            .scene
            .iter()
            .map(|s| {
                let mut shape = s.shape.clone();
                shape.translate(up);
                ClippedShape {
                    clip_rect: s.clip_rect.translate(up),
                    shape,
                    transform_after_tessellation: s.transform_after_tessellation,
                }
            })
            .collect();
        // platter bg(:562 surfaceContainer α 深.72/浅.88) + border(:565-566)。
        let platter = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(self.input.carrier_rect.width(), BAR_HEIGHT),
        );
        let sc = self.input.scheme.surface_container;
        let bg = crate::render::theme::with_alpha(
            sc,
            sleepy_glass::fallback::dock_backing_alpha(self.input.dark),
        );
        let radius = BAR_HEIGHT / 2.0;
        out.push(ClippedShape::new(
            platter,
            egui::epaint::RectShape::filled(platter, radius, bg),
        ));
        let b = sleepy_glass::fallback::dock_border_color(self.input.dark);
        let to_u8 = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        let border = egui::Color32::from_rgba_unmultiplied(
            to_u8(b[0]),
            to_u8(b[1]),
            to_u8(b[2]),
            to_u8(b[3]),
        );
        out.push(ClippedShape::new(
            platter,
            egui::epaint::RectShape::stroke(
                platter,
                radius,
                egui::Stroke::new(1.0, border),
                egui::epaint::StrokeKind::Middle,
            ),
        ));
        // 沉底底盘(:594-616)画在 platter padding 内; 窗口坐标 → platter 域。
        if let Some(rest) = crate::render::nav::resting_platter_paint(&self.input) {
            let local = rest
                .rect
                .translate(-self.input.carrier_rect.min.to_vec2())
                .translate(up);
            out.push(ClippedShape::new(
                local,
                egui::epaint::RectShape::filled(local, rest.radius, rest.color),
            ));
        }
        out
    }

    /// pane uniform 上传 + bind group(Full=光学 2784B, 降级=128B)。
    fn pane_bind_group(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        state: &GlassHostState,
        spec: &DockPaneSpec,
        source: u32,
    ) -> wgpu::BindGroup {
        let bytes = match state.pipeline.tier {
            PipelineTier::Full => uniform_bytes(spec.uniforms()).to_vec(),
            PipelineTier::BlurVibrancy => fallback_uniform_bytes(spec.fallback()).to_vec(),
            PipelineTier::TintOnly => unreachable!("TintOnly prepare returned above"),
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dock-pane-uniform"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &bytes);
        state
            .pipeline
            .bind_group(device, &buffer, &state.targets[&source].view)
    }
}

impl CallbackTrait for DockFrameExecutor {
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
            .expect("GlassHostState must be inserted into callback_resources before dock frame");
        if state.pipeline.tier == PipelineTier::TintOnly {
            return Vec::new();
        }
        let steps = super::plan::plan_frame(&self.frame.captures, &self.frame.panes)
            .unwrap_or_else(|e| panic!("dock frame plan invalid: {e:?}"));
        let sizes = plan_dock_capture_ids(&self.input);
        // RT 就绪(尺寸漂移即重建; mip=1/sample=1 走 rt_spec 单点)。
        for c in &self.frame.captures {
            let (_, size) = sizes
                .iter()
                .find(|(id, _)| *id == c.id)
                .expect("size table covers captures");
            let spec = sleepy_glass::pipeline::frame::rt_spec(rt_kind_for(c.role, c.id), *size);
            let stale = state
                .targets
                .get(&c.id)
                .map(|rt| rt.texture.width() != spec.width || rt.texture.height() != spec.height);
            if stale != Some(false) {
                state.targets.insert(
                    c.id,
                    create_rt(device, rt_kind_for(c.role, c.id), *size, "dock-capture"),
                );
            }
        }
        let log = execute_dock_steps(&self.input, &self.frame, &steps, &sizes);
        let ppp = self.input.density;
        let scene = &self.scene;
        let platter_scene = self.platter_scene_shapes();
        let glyphs = &self.glyphs;
        state.sync_capture_fonts(&self.ctx, device, queue);
        let mut staging = Vec::new();
        let mut i = 0;
        while i < log.len() {
            match log[i] {
                DockCommand::RenderCapture { id } => {
                    let shapes = if id == DOCK_GLYPHS_ID {
                        glyphs.clone()
                    } else if id == DOCK_PLATTER_SOURCE_ID {
                        // platter 域源裁剪(仅玻璃下方内容, 无 bg/沉底)。
                        let up = egui::vec2(0.0, -DOCK_SHADOW_ROOM_DP);
                        scene
                            .iter()
                            .map(|s| {
                                let mut shape = s.shape.clone();
                                shape.translate(up);
                                ClippedShape {
                                    clip_rect: s.clip_rect.translate(up),
                                    shape,
                                    transform_after_tessellation: s.transform_after_tessellation,
                                }
                            })
                            .collect()
                    } else if id == DOCK_PLATTER_ID {
                        // platter RT: bg/border/沉底场景, 光学 pass Load 叠上。
                        platter_scene.clone()
                    } else {
                        scene.clone()
                    };
                    let primitives = self.ctx.tessellate(shapes, ppp);
                    let size = sizes.iter().find(|(sid, _)| *sid == id).unwrap().1;
                    let screen = ScreenDescriptor {
                        size_in_pixels: [size[0].ceil() as u32, size[1].ceil() as u32],
                        pixels_per_point: ppp,
                    };
                    staging.extend(
                        state
                            .render_capture(device, queue, encoder, id, &primitives, &screen)
                            .unwrap_or_else(|e| panic!("dock capture {id} unresolved: {e:?}")),
                    );
                }
                DockCommand::CopyTexture { from, to } => {
                    // haze copy + 两趟高斯 = compose_haze_atlas 单点(同序编码)。
                    if to == DOCK_HAZE_ID
                        && matches!(log.get(i + 1), Some(DockCommand::BlurPass { .. }))
                    {
                        let atlas = self.frame.platter_atlas.expect("haze copy implies atlas");
                        let sigma = sleepy_glass::fallback::android_blur_radius_to_sigma(
                            atlas.remaining_blur_px,
                        );
                        state.pipeline.compose_haze_atlas(
                            device,
                            queue,
                            encoder,
                            &state.targets[&DOCK_PLATTER_SOURCE_ID],
                            &state.targets[&DOCK_HAZE_ID],
                            &state.targets[&DOCK_BLUR_TEMP_ID],
                            &atlas,
                            sigma,
                        );
                        i += 3;
                        continue;
                    }
                    if to == DOCK_HAZE_ID {
                        // σ≤0: 只 copy clear 槽(compose 单点内 blur pair None 同义)。
                        let atlas = self.frame.platter_atlas.expect("haze copy implies atlas");
                        let sigma = sleepy_glass::fallback::android_blur_radius_to_sigma(
                            atlas.remaining_blur_px,
                        );
                        state.pipeline.compose_haze_atlas(
                            device,
                            queue,
                            encoder,
                            &state.targets[&DOCK_PLATTER_SOURCE_ID],
                            &state.targets[&DOCK_HAZE_ID],
                            &state.targets[&DOCK_BLUR_TEMP_ID],
                            &atlas,
                            sigma,
                        );
                        i += 1;
                        continue;
                    }
                    // lensBackdrop copy + blit = compose_lens_backdrop 单点。
                    if from == DOCK_BACKDROP_ID
                        && to == DOCK_LENS_BACKDROP_ID
                        && matches!(log.get(i + 1), Some(DockCommand::BlitOver { .. }))
                    {
                        let size = sizes.iter().find(|(sid, _)| *sid == to).unwrap().1;
                        state.pipeline.compose_lens_backdrop(
                            device,
                            queue,
                            encoder,
                            &state.targets[&DOCK_BACKDROP_ID],
                            &state.targets[&DOCK_PLATTER_ID],
                            &state.targets[&DOCK_LENS_BACKDROP_ID],
                            [size[0].ceil() as u32, size[1].ceil() as u32],
                        );
                        i += 2;
                        continue;
                    }
                    let size = sizes.iter().find(|(sid, _)| *sid == to).unwrap().1;
                    encoder.copy_texture_to_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &state.targets[&from].texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::TexelCopyTextureInfo {
                            texture: &state.targets[&to].texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::Extent3d {
                            width: size[0].ceil() as u32,
                            height: size[1].ceil() as u32,
                            depth_or_array_layers: 1,
                        },
                    );
                }
                DockCommand::BlurPass { .. } => {
                    // 日志不变量: BlurPass 只出现在 CopyTexture→HAZE 之后,
                    // prepare 已把三连折叠进 compose_haze_atlas 单点消费。
                    unreachable!("blur passes are folded into compose_haze_atlas");
                }
                DockCommand::BlitOver { .. } => {
                    // 日志不变量: BlitOver 只跟在 CopyTexture BACKDROP→
                    // LENS_BACKDROP 之后, 已折叠进 compose_lens_backdrop。
                    unreachable!("blit is folded into compose_lens_backdrop");
                }
                DockCommand::GlassPass {
                    source,
                    target,
                    viewport_px,
                    scissor_px,
                } => {
                    // 层1 主屏可见面在 panes 无 (source,Screen) 条目,
                    // 映射按 source 回退到 platter Capture pane(P1-1)。
                    let pane_index = resolve_glass_pass_pane(&self.frame.panes, source, target)
                        .expect("glass pass belongs to a planned pane");
                    let spec = pane_for_target(
                        &self.frame.specs[pane_index],
                        target,
                        self.input.carrier_rect.min,
                    );
                    let bg = self.pane_bind_group(device, queue, state, &spec, source);
                    match target {
                        DrawTarget::Capture(id) => {
                            let pipeline = match state.pipeline.tier {
                                PipelineTier::Full => state.pipeline.glass_pipeline.as_ref(),
                                PipelineTier::BlurVibrancy => {
                                    state.pipeline.fallback_pipeline.as_ref()
                                }
                                PipelineTier::TintOnly => unreachable!(),
                            }
                            .expect("decide_tier guarantees matching pipeline");
                            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("dock-platter-optical"),
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &state.targets[&id].view,
                                    depth_slice: None,
                                    resolve_target: None,
                                    // Load 叠已捕获 bg/border/沉底(域约定)。
                                    ops: wgpu::Operations {
                                        load: wgpu::LoadOp::Load,
                                        store: wgpu::StoreOp::Store,
                                    },
                                })],
                                depth_stencil_attachment: None,
                                timestamp_writes: None,
                                occlusion_query_set: None,
                                multiview_mask: None,
                            });
                            pass.set_viewport(
                                viewport_px[0],
                                viewport_px[1],
                                viewport_px[2],
                                viewport_px[3],
                                0.0,
                                1.0,
                            );
                            pass.set_scissor_rect(
                                scissor_px[0],
                                scissor_px[1],
                                scissor_px[2],
                                scissor_px[3],
                            );
                            pass.set_pipeline(pipeline);
                            pass.set_bind_group(0, &bg, &[]);
                            pass.draw(0..3, 0..1);
                        }
                        DrawTarget::Screen => {
                            // 主屏 pass 依日志序预备(platter 可见面 → lens →
                            // lensContent), paint 同序重放。
                            self.prepared.lock().unwrap().push(PreparedPass {
                                bind: bg,
                                viewport_px,
                                scissor_px,
                                lens: matches!(
                                    &spec,
                                    DockPaneSpec::Lens { .. } | DockPaneSpec::LensContent { .. }
                                ),
                            });
                        }
                    }
                }
            }
            i += 1;
        }
        staging
    }

    fn paint(
        &self,
        _info: PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        self.paint_passes(render_pass, resources, None);
    }
}

impl DockFrameExecutor {
    fn paint_passes(
        &self,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
        lens: Option<bool>,
    ) {
        let state = resources
            .get::<GlassHostState>()
            .expect("GlassHostState must be inserted before dock frame paint");
        if state.pipeline.tier == PipelineTier::TintOnly {
            return;
        }
        let guard = self.prepared.lock().unwrap();
        if guard.is_empty() {
            return;
        }
        let pipeline = match state.pipeline.tier {
            PipelineTier::Full => state.pipeline.glass_pipeline.as_ref(),
            PipelineTier::BlurVibrancy => state.pipeline.fallback_pipeline.as_ref(),
            PipelineTier::TintOnly => unreachable!(),
        }
        .expect("decide_tier guarantees matching pipeline");
        render_pass.set_pipeline(pipeline);
        // 日志同序重放: platter 可见面(不受 lift 闸)→ lens → lensContent。
        // 每 pass 自带 viewport/scissor(prepare 已按载体/lens px 算好)。
        for pass in guard.iter() {
            if lens.is_some_and(|lens| lens != pass.lens) {
                continue;
            }
            render_pass.set_viewport(
                pass.viewport_px[0],
                pass.viewport_px[1],
                pass.viewport_px[2],
                pass.viewport_px[3],
                0.0,
                1.0,
            );
            render_pass.set_scissor_rect(
                pass.scissor_px[0],
                pass.scissor_px[1],
                pass.scissor_px[2],
                pass.scissor_px[3],
            );
            render_pass.set_bind_group(0, &pass.bind, &[]);
            render_pass.draw(0..3, 0..1);
        }
    }
}
