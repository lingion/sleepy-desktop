//! wgpu 接线:backdrop/haze/lensContent RT、glass-2 光学 pass、两趟高斯、
//! 降级阶梯。所有 RT mip_level_count=1、sample_count=1(pipeline::frame 契约,
//! glass-2 textureSampleLevel(lod 0) 的前提)。本机禁 GPU 实跑,验证只有 cargo check。
//!
//! egui-wgpu 0.38 实物 API(registry 源码已核):
//! - `CallbackTrait: Send + Sync`;prepare(device,queue,screen,encoder,&mut resources)
//!   在 egui 主 pass 之前,paint(info,RenderPass<'static>,&resources) 在主 pass 内。
//! - egui 无保留场景纹理:玻璃下方内容必须由宿主显式录进 offscreen RT
//!   (`render_capture`),callback 只采样已就绪的 RT,不能凭空取「之前画过的」。
//! - callback paint 前 renderer 已设 viewport,scissor 由 renderer 管理;
//!   自定义 pass(haze 槽)自己设 scissor。

use std::sync::{Arc, Mutex};

use super::plan::PlanError;
use egui::epaint::PaintCallbackInfo;
use egui_wgpu::{
    Callback, CallbackResources, CallbackTrait, Renderer, RendererOptions, ScreenDescriptor,
};
use sleepy_glass::pipeline::atlas::HazeAtlas;
use sleepy_glass::pipeline::decide::{decide_tier, PipelineFailure, PipelineTier};
use sleepy_glass::pipeline::frame::{rt_spec, RtKind};
use sleepy_glass::pipeline::neutral::{NeutralBlurPlan, NEUTRAL_BLUR_WGSL};
use sleepy_glass::pipeline::wire::{
    blur_uniform_bytes, fallback_uniform_bytes, haze_blur_pass_pair, uniform_bytes, BlurUniform,
    FallbackUniform,
};
use sleepy_glass::shader::{GlassUniforms, LIQUID_GLASS_WGSL};

use super::{BLIT_WGSL, FALLBACK_WGSL, FULLSCREEN_WGSL, HAZE_BLUR_WGSL};

/// gamma 空间格式(sRGB 直 alpha 语义,AGSL 无色彩管理对位);离屏 RT 与
/// capture 渲染器共用。硬约束(desktop-2 消费批必须遵守,不是建议):
/// egui-wgpu 0.38 的 Renderer 只偏好 gamma 格式(Rgba8Unorm/Bgra8Unorm);
/// 主屏 target 若是 sRGB 格式(如 Rgba8UnormSrgb),egui 会警告并改走 linear
/// 入口(renderer.rs:441-448),玻璃色域会整体漂移。desktop-2 必须二选一:
/// 主屏 surface 统一用本 gamma 格式,或在主屏合成处显式加 gamma 转换,
/// 禁止让 sRGB target 与本 RT 直接混接。
pub const RT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// 一块离屏 RT(纹理+整图 view)。
pub struct RenderTarget {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

/// 按 pipeline::frame::rt_spec 创建 RT(mip=1、sample=1,尺寸 ceil 且至少 1)。
pub fn create_rt(
    device: &wgpu::Device,
    kind: RtKind,
    size_px: [f32; 2],
    label: &str,
) -> RenderTarget {
    let spec = rt_spec(kind, size_px);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: spec.width,
            height: spec.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: spec.mip_level_count,
        sample_count: spec.sample_count,
        dimension: wgpu::TextureDimension::D2,
        format: RT_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    RenderTarget { texture, view }
}

/// 管线初始化结果(成功路径 + 失败信号,decide_tier 唯一裁决点)。
pub struct GlassPipeline {
    pub tier: PipelineTier,
    /// Full 档光学 pipeline(glass-2 fragment + 全屏三角形 vertex)。
    pub glass_pipeline: Option<wgpu::RenderPipeline>,
    /// 降级档合成 pipeline(BlurVibrancy/TintOnly)。
    pub fallback_pipeline: Option<wgpu::RenderPipeline>,
    /// haze 两趟高斯 pipeline;None=blur 能力缺失(TintOnly 优先信号)。
    blur_pipeline: Option<wgpu::RenderPipeline>,
    /// lensBackdrop 合成 blit pipeline(SRC_OVER 叠图)。
    blit_pipeline: Option<wgpu::RenderPipeline>,
    /// 内容层的中性输出，仅做采样与圆角裁切，不使用玻璃材质。
    pub neutral_pipeline: Option<wgpu::RenderPipeline>,
    /// uniform/texture/sampler 三 binding 布局(glass/blur/fallback 同构)。
    bind_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

fn make_bind_layout(device: &wgpu::Device, label: &str) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// 预乘 SRC_OVER(egui renderer.rs:448 同构,glass-2 输出预乘对位)。
fn premultiplied_over() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::OneMinusDstAlpha,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

/// 直写(blur 趟源与目标不相交,无需混合)。
fn replace_blend() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::Zero,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::Zero,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

impl GlassPipeline {
    /// 创建三条 pipeline;Validation error scope 捕获编译/初始化失败后走 decide_tier。
    /// blur pipeline 失败 = blur 能力缺失(对位 API<31 RenderEffect 整体不可用)。
    pub fn new(device: &wgpu::Device) -> Self {
        Self::new_for_target(device, RT_FORMAT)
    }

    pub fn new_for_target(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let bind_layout = make_bind_layout(device, "glass-bind");
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("glass-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("glass-layout"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });
        let vs = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glass-vs"),
            source: wgpu::ShaderSource::Wgsl(FULLSCREEN_WGSL.into()),
        });

        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let glass_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glass-fs"),
            source: wgpu::ShaderSource::Wgsl(LIQUID_GLASS_WGSL.into()),
        });
        let glass_pipeline = build_pipeline(
            device,
            &layout,
            &vs,
            &glass_module,
            "fs_main",
            premultiplied_over(),
        );
        let glass_err = poll_scope(device, scope);

        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let fallback_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glass-fallback"),
            source: wgpu::ShaderSource::Wgsl(FALLBACK_WGSL.into()),
        });
        let fallback_pipeline = build_pipeline(
            device,
            &layout,
            &vs,
            &fallback_module,
            "fs_main",
            premultiplied_over(),
        );
        let fallback_err = poll_scope(device, scope);

        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let blur_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glass-haze-blur"),
            source: wgpu::ShaderSource::Wgsl(HAZE_BLUR_WGSL.into()),
        });
        let blur_pipeline = build_pipeline(
            device,
            &layout,
            &vs,
            &blur_module,
            "fs_main",
            replace_blend(),
        );
        let blur_err = poll_scope(device, scope);

        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let blit_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glass-blit"),
            source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()),
        });
        let blit_pipeline = build_pipeline(
            device,
            &layout,
            &vs,
            &blit_module,
            "fs_main",
            premultiplied_over(),
        );
        let blit_err = poll_scope(device, scope);

        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let neutral_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("neutral-content"),
            source: wgpu::ShaderSource::Wgsl(NEUTRAL_BLUR_WGSL.into()),
        });
        let neutral_pipeline = build_pipeline_for_format(
            device,
            &layout,
            &vs,
            &neutral_module,
            if target_format.is_srgb() {
                "fs_main_srgb"
            } else {
                "fs_main"
            },
            premultiplied_over(),
            target_format,
        );
        let neutral_err = poll_scope(device, scope);

        let failure = PipelineFailure {
            shader_compile_failed: glass_err.is_some(),
            pipeline_init_failed: fallback_err.is_some(),
            blur_unavailable: blur_err.is_some(),
        };
        let tier = decide_tier(failure);
        GlassPipeline {
            tier,
            glass_pipeline: if failure.shader_compile_failed {
                None
            } else {
                Some(glass_pipeline)
            },
            fallback_pipeline: if failure.pipeline_init_failed {
                None
            } else {
                Some(fallback_pipeline)
            },
            blur_pipeline: if failure.blur_unavailable {
                None
            } else {
                Some(blur_pipeline)
            },
            blit_pipeline: if blit_err.is_some() {
                None
            } else {
                Some(blit_pipeline)
            },
            neutral_pipeline: neutral_err.is_none().then_some(neutral_pipeline),
            bind_layout,
            sampler,
        }
    }

    pub fn neutral_available(&self) -> bool {
        self.blur_pipeline.is_some() && self.neutral_pipeline.is_some()
    }

    /// 复用 haze 的高斯 pass：source → temp → output。高密度时重复
    /// 同一对 pass，方差相加到请求值，保留全分辨率，不截断高斯半径。
    pub fn compose_neutral_blur(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        targets: [&RenderTarget; 3],
        plan: &NeutralBlurPlan,
    ) {
        let Some(pipeline) = &self.blur_pipeline else {
            return;
        };
        let [source, temp, output] = targets;
        let scissor = [0, 0, plan.size_px[0], plan.size_px[1]];
        for pair in 0..plan.pairs {
            let input = if pair == 0 {
                &source.view
            } else {
                &output.view
            };
            self.blur_pass(
                device,
                queue,
                encoder,
                pipeline,
                &plan.passes[0],
                input,
                &temp.view,
                scissor,
            );
            self.blur_pass(
                device,
                queue,
                encoder,
                pipeline,
                &plan.passes[1],
                &temp.view,
                &output.view,
                scissor,
            );
        }
    }

    pub fn bind_group(
        &self,
        device: &wgpu::Device,
        uniform: &wgpu::Buffer,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass-bg"),
            layout: &self.bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    /// haze 双图谱合成:clear 槽 copy + 两趟分离高斯写第二槽。
    /// 编码进调用方 encoder(在 egui 主 pass 之前提交);blur 缺失档只 copy clear 槽
    /// (此时 uHaze 应喂 NO_HAZE,shader 不采第二槽)。
    pub fn compose_haze_atlas(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        source: &RenderTarget,
        atlas_rt: &RenderTarget,
        blur_temp: &RenderTarget,
        atlas: &HazeAtlas,
        sigma_px: f32,
    ) {
        let content_w = atlas.clear_bounds_px.width().ceil() as u32;
        let content_h = atlas.clear_bounds_px.height().ceil() as u32;
        // clear 槽:copy 源内容到 (0,0)(Effect.kt:260 Offset 的桌面等价)。
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &source.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &atlas_rt.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: content_w,
                height: content_h,
                depth_or_array_layers: 1,
            },
        );
        if let (Some(pipeline), Some([h, v])) =
            (&self.blur_pipeline, haze_blur_pass_pair(atlas, sigma_px))
        {
            // 第一趟:atlas(clear 槽)→ BlurTemp,水平;第二趟:BlurTemp → haze 槽,垂直。
            self.blur_pass(
                device,
                queue,
                encoder,
                pipeline,
                &h,
                &atlas_rt.view,
                &blur_temp.view,
                [0, 0, content_w, content_h],
            );
            let hx = atlas.haze_bounds_px.left.ceil() as u32;
            let hy = atlas.haze_bounds_px.top.ceil() as u32;
            self.blur_pass(
                device,
                queue,
                encoder,
                pipeline,
                &v,
                &blur_temp.view,
                &atlas_rt.view,
                [hx, hy, content_w, content_h],
            );
        }
    }

    /// Dock lensBackdrop 合成(NavigationBar: lensBackdrop=combine(external,platter)):
    /// 先 copy 外部 backdrop 到目标,再把 platterBackdrop 以预乘 SRC_OVER 叠上。
    /// 两块源 RT 须与目标同尺寸域;编码进调用方 encoder(主 pass 之前提交)。
    pub fn compose_lens_backdrop(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        external: &RenderTarget,
        platter: &RenderTarget,
        dst: &RenderTarget,
        size_px: [u32; 2],
    ) {
        let extent = wgpu::Extent3d {
            width: size_px[0],
            height: size_px[1],
            depth_or_array_layers: 1,
        };
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &external.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &dst.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            extent,
        );
        let Some(pipeline) = &self.blit_pipeline else {
            return;
        };
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&(size_px[0] as f32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(size_px[1] as f32).to_le_bytes());
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blit-uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &bytes);
        let bg = self.bind_group(device, &buffer, &platter.view);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lens-backdrop-compose"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &dst.view,
                depth_slice: None,
                resolve_target: None,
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
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }

    #[allow(clippy::too_many_arguments)]
    fn blur_pass(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        uniform: &BlurUniform,
        src: &wgpu::TextureView,
        dst: &wgpu::TextureView,
        scissor: [u32; 4],
    ) {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blur-uniform"),
            size: 288,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &blur_uniform_bytes(uniform));
        let bg = self.bind_group(device, &buffer, src);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("haze-blur-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst,
                depth_slice: None,
                resolve_target: None,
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
        // scissor 限输出槽:全屏三角形铺满 RT,槽外像素被裁掉(不覆盖 clear 槽)。
        pass.set_scissor_rect(scissor[0], scissor[1], scissor[2], scissor[3]);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn build_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    vs: &wgpu::ShaderModule,
    fs: &wgpu::ShaderModule,
    entry: &str,
    blend: wgpu::BlendState,
) -> wgpu::RenderPipeline {
    build_pipeline_for_format(device, layout, vs, fs, entry, blend, RT_FORMAT)
}

fn build_pipeline_for_format(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    vs: &wgpu::ShaderModule,
    fs: &wgpu::ShaderModule,
    entry: &str,
    blend: wgpu::BlendState,
    target_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("glass-pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: vs,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: fs,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: Some(blend),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// ErrorScopeGuard 不是 Send/Sync,不能进 CallbackResources;pop 后同步 poll 取结果
/// (初始化路径一次性,非每帧)。wgpu 原生端 future 由 device.poll 驱动完成。
fn poll_scope(device: &wgpu::Device, scope: wgpu::ErrorScopeGuard) -> Option<wgpu::Error> {
    let result = Arc::new(Mutex::new(None));
    let mut fut = std::pin::pin!(scope.pop());
    use std::future::Future as _;
    let waker = std::task::Waker::noop();
    let mut cx = std::task::Context::from_waker(waker);
    loop {
        if let std::task::Poll::Ready(err) = fut.as_mut().poll(&mut cx) {
            *result.lock().unwrap() = err;
            break;
        }
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
    }
    let out = result.lock().unwrap().take();
    out
}

/// 宿主共享状态(放进 egui Renderer::callback_resources;类型须 Send+Sync)。
pub struct GlassHostState {
    pub pipeline: GlassPipeline,
    /// capture id → RT(plan.rs CaptureRequest 的落地)。
    pub targets: std::collections::HashMap<u32, RenderTarget>,
    /// 离屏场景渲染器(gamma RT_FORMAT;egui 无保留场景纹理,须显式录制)。
    pub capture_renderer: Renderer,
    capture_fonts_key: Option<(egui::ViewportId, u64)>,
    capture_fonts_image: Option<egui::ColorImage>,
}

impl GlassHostState {
    pub fn new(device: &wgpu::Device) -> Self {
        Self::new_for_target(device, RT_FORMAT)
    }

    pub fn new_for_target(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        GlassHostState {
            pipeline: GlassPipeline::new_for_target(device, target_format),
            targets: std::collections::HashMap::new(),
            capture_renderer: Renderer::new(device, RT_FORMAT, RendererOptions::default()),
            capture_fonts_key: None,
            capture_fonts_image: None,
        }
    }

    /// 字体纹理表属于各自 Renderer，按 viewport/pass 同步完整图集，
    /// 不消费主 Renderer 的纹理增量；图像不变时只记录同步键。
    pub fn sync_capture_fonts(
        &mut self,
        ctx: &egui::Context,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        let key = (ctx.viewport_id(), ctx.cumulative_pass_nr());
        if self.capture_fonts_key == Some(key) {
            return;
        }
        let image = ctx.fonts(|f| f.image());
        if self.capture_fonts_image.as_ref() != Some(&image) {
            let delta = egui::epaint::ImageDelta::full(
                image.clone(),
                egui::epaint::TextureAtlas::texture_options(),
            );
            self.capture_renderer
                .update_texture(device, queue, egui::TextureId::default(), &delta);
            self.capture_fonts_image = Some(image);
        }
        self.capture_fonts_key = Some(key);
    }

    /// capture id 必须已注册(plan.rs 同一不变量的执行层):缺失显式报
    /// MissingCapture,不静默——漏一层 = 整块玻璃采样错背景。
    pub fn resolve_capture(ids: &[u32], capture_id: u32) -> Result<(), PlanError> {
        if ids.contains(&capture_id) {
            Ok(())
        } else {
            Err(PlanError::MissingCapture(capture_id))
        }
    }

    /// 已注册 capture id 视图(resolve_capture / prepare / paint 收紧路径共用)。
    pub fn capture_target(&self, capture_id: u32) -> Result<(), PlanError> {
        let ids: Vec<u32> = self.targets.keys().copied().collect();
        Self::resolve_capture(&ids, capture_id)
    }

    /// 把玻璃下方内容(egui ClippedPrimitive)录进 capture RT。
    /// 捕获使用独立 encoder，并立即提交 update_buffers 返回的命令与捕获 pass，
    /// 避免同一 Renderer 的后续 queue.write_buffer 覆盖前一次捕获的缓冲。
    /// 调用方 encoder 中的模糊和光学 pass 提交更晚，仍按捕获后消费的顺序执行。
    /// 字体纹理由调用方先用 sync_capture_fonts 同步；本函数不产生纹理增量。
    /// 返回空命令列表，保持调用接口不变。
    /// capture id 缺失返回 Err(MissingCapture),与 plan_frame 同一不变量。
    pub fn render_capture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
        capture_id: u32,
        primitives: &[egui::epaint::ClippedPrimitive],
        screen: &ScreenDescriptor,
    ) -> Result<Vec<wgpu::CommandBuffer>, PlanError> {
        self.capture_target(capture_id)?;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("glass-capture"),
        });
        let rt = &self.targets[&capture_id];
        let extra =
            self.capture_renderer
                .update_buffers(device, queue, &mut encoder, primitives, screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glass-capture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &rt.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // forget_lifetime:RT 由 GlassHostState 持有,存活期覆盖本 pass 提交。
            let mut pass = pass.forget_lifetime();
            self.capture_renderer.render(&mut pass, primitives, screen);
        }
        queue.submit(extra.into_iter().chain(std::iter::once(encoder.finish())));
        Ok(Vec::new())
    }
}

/// 单个玻璃 pane 的 paint callback。uniform buffer 与 bind group 在 prepare 预备
/// (paint 拿不到 device/queue),存放在自己的 Arc<Mutex> 里;paint 只读。
pub struct GlassPaneCallback {
    pub uniforms: GlassUniforms,
    pub fallback: FallbackUniform,
    pub source_capture: u32,
    prepared: Arc<Mutex<Option<wgpu::BindGroup>>>,
}

impl GlassPaneCallback {
    pub fn new(uniforms: GlassUniforms, fallback: FallbackUniform, source_capture: u32) -> Self {
        GlassPaneCallback {
            uniforms,
            fallback,
            source_capture,
            prepared: Arc::new(Mutex::new(None)),
        }
    }
}

impl CallbackTrait for GlassPaneCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        // plan.rs 不变量执行层收紧:资源/RT 缺失是宿主接线错误,显式暴露不静默。
        let state = resources
            .get::<GlassHostState>()
            .expect("GlassHostState must be inserted into callback_resources before glass panes");
        // TintOnly 是纯 CPU 色块档(tint_only_pane_shape),消费批不装
        // callback;即便误装也立即空操作,不取 capture、不创建 GPU 资源。
        if state.pipeline.tier == PipelineTier::TintOnly {
            return Vec::new();
        }
        state
            .capture_target(self.source_capture)
            .unwrap_or_else(|e| {
                panic!(
                    "glass pane {} source capture unresolved: {e:?}",
                    self.source_capture
                )
            });
        let rt = &state.targets[&self.source_capture];
        let (bytes, _size) = match state.pipeline.tier {
            PipelineTier::Full => (uniform_bytes(&self.uniforms).to_vec(), 0),
            PipelineTier::BlurVibrancy => (fallback_uniform_bytes(&self.fallback).to_vec(), 0),
            PipelineTier::TintOnly => unreachable!("TintOnly returned above"),
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pane-uniform"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &bytes);
        let bg = state.pipeline.bind_group(device, &buffer, &rt.view);
        *self.prepared.lock().unwrap() = Some(bg);
        Vec::new()
    }

    fn paint(
        &self,
        info: PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        // prepare/paint 由 egui 同帧成对调用;走到这里缺资源/缺 bind group
        // 都是宿主接线错误,显式暴露不静默。TintOnly 纯 CPU 档不进 wgpu
        // callback,误装也空操作(N2 裁决:自产降级路径永不 panic)。
        let state = resources
            .get::<GlassHostState>()
            .expect("GlassHostState must be inserted into callback_resources before glass panes");
        if state.pipeline.tier == PipelineTier::TintOnly {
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
            .expect("glass pane paint before prepare produced a bind group");
        let pipeline = match state.pipeline.tier {
            PipelineTier::Full => &state.pipeline.glass_pipeline,
            PipelineTier::BlurVibrancy => &state.pipeline.fallback_pipeline,
            PipelineTier::TintOnly => unreachable!("TintOnly returned above"),
        };
        // decide_tier 保证:Full ⇒ glass 在位;BlurVibrancy ⇒ fallback 在位。
        // 走到这里管线缺失只可能是宿主在 decide 之外改坏了状态,属接线错误。
        let p = pipeline.as_ref().unwrap_or_else(|| {
            panic!(
                "tier {:?} selected but matching pipeline missing",
                state.pipeline.tier
            )
        });
        render_pass.set_viewport(viewport[0], viewport[1], viewport[2], viewport[3], 0.0, 1.0);
        render_pass.set_pipeline(p);
        render_pass.set_bind_group(0, bg, &[]);
        render_pass.draw(0..3, 0..1);
    }
}

/// TintOnly 档 pane 的纯 CPU 色块绘制(N2 裁决:该档不依赖任何 GPU 管线,
/// paint 不进 wgpu callback)。真源 GlassControlModifier.kt:266-278:
/// tint drawRect + Stroke(width=0.5f*density) 中心线发丝。
/// RectShape 是 epaint 纯数据,消费批把它加进 tessellation 即可;
/// StrokeKind::Middle 对位基线 Stroke 中心线(跨轮廓内外各 0.25dp)。
pub fn tint_only_pane_shape(
    rect: egui::Rect,
    f: &FallbackUniform,
    density: f32,
) -> egui::epaint::RectShape {
    let to_u8 = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    let tint = egui::Color32::from_rgba_unmultiplied(
        to_u8(f.tint[0]),
        to_u8(f.tint[1]),
        to_u8(f.tint[2]),
        to_u8(f.tint[3]),
    );
    let border = egui::Color32::from_rgba_unmultiplied(
        to_u8(f.border[0]),
        to_u8(f.border[1]),
        to_u8(f.border[2]),
        to_u8(f.border[3]),
    );
    let corner = |dp: f32| dp.clamp(0.0, 255.0).round() as u8;
    egui::epaint::RectShape::new(
        rect,
        egui::CornerRadius {
            nw: corner(f.corners[0]), // TL
            ne: corner(f.corners[1]), // TR
            se: corner(f.corners[2]), // BR
            sw: corner(f.corners[3]), // BL
        },
        tint,
        // params.y=hairlinePx;折回 dp(0.5dp),epaint 按 points_per_pixel 放大。
        egui::Stroke::new(f.params[1] / density, border),
        egui::epaint::StrokeKind::Middle,
    )
}

/// CPU material fill and centered rim. Legacy constant borders keep their
/// RectShape representation; gradient borders use epaint's native UV stroke.
pub fn tint_only_pane_shapes(rect: egui::Rect, f: &FallbackUniform, density: f32) -> egui::Shape {
    let solid = tint_only_pane_shape(rect, f, density);
    if f.params[3] <= 0.5 {
        return solid.into();
    }
    let corners = egui::epaint::CornerRadiusF32 {
        nw: f.corners[0],
        ne: f.corners[1],
        se: f.corners[2],
        sw: f.corners[3],
    };
    let mut outline = Vec::new();
    egui::epaint::tessellator::path::rounded_rectangle(
        &mut outline,
        egui::epaint::RoundedRect::new(rect, corners),
    );
    let across = f.params[2];
    let stops = [
        0.0,
        across / 4.0,
        across,
        1.0 - across,
        1.0 - across / 4.0,
        1.0,
    ];
    // UV colors are evaluated only at tessellation vertices. Split long edges
    // at each stop so the flat center never becomes a corner-to-corner ramp.
    let mut points = Vec::new();
    for (a, b) in outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .take(outline.len())
    {
        points.push(*a);
        if a.x == b.x {
            continue;
        }
        let mut cuts: Vec<f32> = stops
            .iter()
            .map(|stop| (rect.left() + stop * rect.width() - a.x) / (b.x - a.x))
            .filter(|t| *t > 0.0 && *t < 1.0)
            .collect();
        cuts.sort_by(f32::total_cmp);
        cuts.dedup();
        points.extend(cuts.into_iter().map(|t| a.lerp(*b, t)));
    }
    let payload = *f;
    let stroke = egui::epaint::PathStroke::new_uv(f.params[1] / density, move |_, pos| {
        let alpha = sleepy_glass::fallback::fallback_border_at(&payload, pos.x - rect.left())[3];
        egui::Color32::from_black_alpha((alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
    });
    egui::epaint::PathShape::convex_polygon(points, solid.fill, stroke).into()
}

/// 把 pane callback 装进 epaint::PaintCallback(pane 矩形 dp)。
pub fn pane_paint_callback(rect: egui::Rect, cb: GlassPaneCallback) -> egui::epaint::PaintCallback {
    Callback::new_paint_callback(rect, cb)
}

/// Full 档 pane uniforms 两段合成装配(glass-pane 批):
/// fill_head(坐标契约段)+ fill_contour(轮廓/外观段), 对位
/// LiquidGlassEffect.kt:146-167 的 build 调用(同一份 style/glow/outline/
/// exactContours 依次进入两段)。产物经 GlassPaneCallback::new 进 prepare
/// 的 uniform_bytes 上传路径(:573), Full 档光学 pane 由此可被生产装配。
/// Dock 四层(render/nav.rs)的具体消费归 app-closeout 批。
pub fn assemble_full_pane_uniforms(
    head: &sleepy_glass::pipeline::uniforms::HeadInput,
    contour: &sleepy_glass::pipeline::uniforms::ContourInput<'_>,
    style: &sleepy_glass::material::LiquidGlassStyle,
) -> GlassUniforms {
    let mut uniforms: GlassUniforms = unsafe { core::mem::zeroed() };
    sleepy_glass::pipeline::uniforms::fill_head(&mut uniforms, head, style);
    sleepy_glass::pipeline::uniforms::fill_contour(&mut uniforms, contour, style);
    uniforms
}
