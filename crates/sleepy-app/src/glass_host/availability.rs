//! 管线档位到宿主玻璃能力闸的接线(render-1 义务2)。
//! 基线 SleepyNavHost.kt:826 glasmioChromeEnabled = API>=31 且 LiquidGlass;
//! 桌面 API 门槛换 wgpu 管线能力(nav.rs:8-9)。TintOnly 是纯 CPU 色块档
//! (Ruling 255),不具备玻璃 Dock/attached 光学能力,落同分支经典形态;
//! wgpu 渲染状态缺失(非 wgpu 后端)同降级。设置族 glass_host_present
//! 消费同一能力值,与 liquid_glass 样式输入分离(SettingsLayout.kt:75-76)。

use sleepy_glass::pipeline::decide::PipelineTier;

use crate::screens::mine::settings::layout::SettingsStyle;

/// 宿主玻璃能力: Full 光学档与 BlurVibrancy 降级档都承载玻璃形态;
/// TintOnly 纯 CPU 档与渲染器缺失一律降级经典形态(不黑屏)。
pub fn glass_pipeline_available(tier: Option<PipelineTier>) -> bool {
    matches!(tier, Some(PipelineTier::Full | PipelineTier::BlurVibrancy))
}

/// 设置族风格: liquid_glass 样式 × 管线宿主能力。
pub fn glass_settings_style(liquid_glass: bool, tier: Option<PipelineTier>) -> SettingsStyle {
    SettingsStyle::resolve(liquid_glass, glass_pipeline_available(tier))
}
