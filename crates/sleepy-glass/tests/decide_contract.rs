//! 降级阶梯决策契约(纯函数,不触 GPU)。
//! 真源: Effect.kt:59-74 与 :206-226(shader 抛错与 API<33 同回退);
//! NavigationBar:561-571(API<31 Dock 色块);DockLensShader.kt:16-18。

use sleepy_glass::pipeline::decide::{
    decide_tier, dock_backing_degrades, dock_lens_uses_no_shader_branch, PipelineFailure,
    PipelineTier,
};

fn ok() -> PipelineFailure {
    PipelineFailure {
        shader_compile_failed: false,
        pipeline_init_failed: false,
        blur_unavailable: false,
    }
}

#[test]
fn healthy_pipeline_stays_full() {
    assert_eq!(decide_tier(ok()), PipelineTier::Full);
}

#[test]
fn shader_compile_failure_falls_to_blur_vibrancy() {
    // Effect.kt:206-226:catch Throwable → standard+blur+vibrancy。
    let f = PipelineFailure {
        shader_compile_failed: true,
        ..ok()
    };
    assert_eq!(decide_tier(f), PipelineTier::BlurVibrancy);
}

#[test]
fn pipeline_init_failure_falls_to_tint_only_no_gpu_tier() {
    // N2 裁决(修复轮 2):fallback 管线不可用时必须裁到不依赖任何 GPU
    // 管线的档。BlurVibrancy 的 paint 选用的正是失败的 fallback_pipeline,
    // 裁到它 = 可达路径必然 panic/漏画,违背「不黑屏不崩溃」硬约束。
    // TintOnly 走纯 CPU 色块(pipeline.rs tint_only_pane_shape),无管线可执行。
    let f = PipelineFailure {
        pipeline_init_failed: true,
        ..ok()
    };
    assert_eq!(decide_tier(f), PipelineTier::TintOnly);
}

#[test]
fn shader_compile_failure_with_healthy_fallback_stays_blur_vibrancy() {
    // glass shader 失败但 fallback 管线健康:BlurVibrancy 可被 paint 执行。
    let f = PipelineFailure {
        shader_compile_failed: true,
        pipeline_init_failed: false,
        blur_unavailable: false,
    };
    assert_eq!(decide_tier(f), PipelineTier::BlurVibrancy);
}

#[test]
fn blur_unavailable_falls_to_tint_only_even_with_other_failures() {
    // API<31:RenderEffect 整体不可用,blur 空操作只剩 tint+描边。
    let f = PipelineFailure {
        blur_unavailable: true,
        ..ok()
    };
    assert_eq!(decide_tier(f), PipelineTier::TintOnly);
    let g = PipelineFailure {
        shader_compile_failed: true,
        pipeline_init_failed: true,
        blur_unavailable: true,
    };
    assert_eq!(decide_tier(g), PipelineTier::TintOnly);
}

#[test]
fn blur_unavailable_with_healthy_shader_still_tint_only() {
    // blur 不可用是环境能力缺失,优先于 shader 健康(对位 Platform.kt:7 gate)。
    let f = PipelineFailure {
        blur_unavailable: true,
        ..ok()
    };
    assert_eq!(decide_tier(f), PipelineTier::TintOnly);
}

#[test]
fn dock_backing_degrades_only_at_tint_only() {
    assert!(!dock_backing_degrades(PipelineTier::Full));
    assert!(!dock_backing_degrades(PipelineTier::BlurVibrancy));
    assert!(dock_backing_degrades(PipelineTier::TintOnly));
}

#[test]
fn dock_lens_no_shader_branch_below_full() {
    // DockLensShader 失败置 null → NavigationBar:801 无 shader 微晶分支;
    // BlurVibrancy 档 lens 着色器同样不可用(同一 RuntimeShader 能力)。
    assert!(!dock_lens_uses_no_shader_branch(PipelineTier::Full));
    assert!(dock_lens_uses_no_shader_branch(PipelineTier::BlurVibrancy));
    assert!(dock_lens_uses_no_shader_branch(PipelineTier::TintOnly));
}
