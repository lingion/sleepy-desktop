//! 降级阶梯决策(骨架)。
//! 真源: Effect.kt:59-74(API<33)与 :206-226(shader 抛错,同实现);
//! GlassControlModifier.kt:275-278(tint drawRect)+:249-272(CPU 0.5dp 描边);
//! LiquidGlassNavigationBar.kt:561-571(API<31 Dock 半透明色块+1dp 边框);
//! DockLensShader.kt:16-18(lens shader 创建失败置 null → 无 shader 分支)。

/// 管线阶梯(DESIGN.md 降级契约,glass-2 fallback.rs 常量对位)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineTier {
    /// 满血 WGSL 光学 pass。
    Full,
    /// standard 坍缩 + 剩余高斯 blur + vibrancy(sat1.5) + tint + 0.5dp 描边。
    BlurVibrancy,
    /// 仅 tint + 描边;Dock 半透明色块 α.72/.88 + 1dp 边框。
    TintOnly,
}

/// 管线初始化/shader 编译失败信号。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineFailure {
    pub shader_compile_failed: bool,
    pub pipeline_init_failed: bool,
    /// 高斯预模糊 pass 也不可用(对位 API<31 RenderEffect 整体不可用)。
    pub blur_unavailable: bool,
}

/// 决策纯函数(可单测,不触 GPU)。
/// blur 能力缺失优先(对位 Platform.kt:7 API<31 gate,RenderEffect 整体不可用);
/// fallback 管线初始化失败 → TintOnly(该档纯 CPU 色块绘制,不依赖任何
/// GPU 管线;裁到 BlurVibrancy 会选中失败的 fallback_pipeline,paint 必然
/// 崩溃/漏画,违背「不黑屏不崩溃」降级契约);
/// 仅 glass shader 编译失败且 fallback 健康 → BlurVibrancy(Effect.kt:206-226
/// catch 同 :59-74 API<33 分支);全健康 → Full。
pub fn decide_tier(failure: PipelineFailure) -> PipelineTier {
    if failure.blur_unavailable || failure.pipeline_init_failed {
        return PipelineTier::TintOnly;
    }
    if failure.shader_compile_failed {
        return PipelineTier::BlurVibrancy;
    }
    PipelineTier::Full
}

/// Dock 背板是否退化为半透明色块(NavigationBar:561-571 gate S)。
/// BlurVibrancy 档背板仍走 blur+tint(色块 α.72/.88 是 S 以下才有的形态)。
pub fn dock_backing_degrades(tier: PipelineTier) -> bool {
    tier == PipelineTier::TintOnly
}

/// Dock lens shader 失败置 null(DockLensShader.kt:16-18),绘制走无 shader 分支
/// (NavigationBar:801 老设备微晶拟物)。lens 与主材质共用 RuntimeShader 能力,
/// Full 以下一律无 shader。
pub fn dock_lens_uses_no_shader_branch(tier: PipelineTier) -> bool {
    tier != PipelineTier::Full
}
