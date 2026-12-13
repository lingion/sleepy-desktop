//! render-1 义务2: 管线档位到宿主玻璃能力闸的接线。
//! 基线 nav.rs: 安卓 API 31 门槛换成 wgpu 管线初始化成败;
//! TintOnly 是纯 CPU 色块档, 不具备玻璃 Dock/attached 光学能力,
//! 对位 glasmioChromeEnabled=false 落同分支经典形态, 不黑屏。
//! 设置族 SettingsStyle.glass_host_present 消费同一能力值。

use sleepy_app::glass_host::availability::{glass_pipeline_available, glass_settings_style};
use sleepy_glass::pipeline::decide::PipelineTier;

#[test]
fn full_and_blur_vibrancy_provide_glass_host() {
    assert!(glass_pipeline_available(Some(PipelineTier::Full)));
    assert!(glass_pipeline_available(Some(PipelineTier::BlurVibrancy)));
}

#[test]
fn tint_only_and_missing_renderer_degrade_to_classic_forms() {
    assert!(!glass_pipeline_available(Some(PipelineTier::TintOnly)));
    assert!(!glass_pipeline_available(None));
}

#[test]
fn settings_glasmio_requires_style_and_pipeline_host() {
    assert!(glass_settings_style(true, Some(PipelineTier::Full)).is_glasmio());
    assert!(glass_settings_style(true, Some(PipelineTier::BlurVibrancy)).is_glasmio());
    assert!(!glass_settings_style(true, Some(PipelineTier::TintOnly)).is_glasmio());
    assert!(!glass_settings_style(true, None).is_glasmio());
    assert!(!glass_settings_style(false, Some(PipelineTier::Full)).is_glasmio());
}
