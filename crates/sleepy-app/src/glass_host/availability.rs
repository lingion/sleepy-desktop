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

/// WeekNavButton 门径三分支(ScheduleScreen.kt:875-914) — 控制器裁决 6。
/// 基线三段(顺序即优先级):
/// 1) !liquidGlassControlsEnabled() → 经典 32dp 圆底(48dp 座);
/// 2) glasmioChromeEnabled() (仅 UiStyle==LiquidGlass, 不需 glassHost) → Glasmio 36dp 实体;
/// 3) 其余(liquidGlass 但无 host) → 36dp glassControl。
///    桌面把 glassHost 折算为管线能力 tier(Full/BlurVibrancy), glasmioChrome 只看
///    UiStyle 输入(不看 host), 因此 glass_tier=None 时 glasmio 不得落无底分支。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeekNavForm {
    /// 经典: 48dp 座 + 32dp surfaceContainerHigh 圆底。
    Classic,
    /// Glasmio 实体钮(仅 UiStyle=LiquidGlass, 与 host 无关)。
    Glasmio,
    /// 36dp glassControl 光学座(liquidGlass 但无 host)。
    GlassControl,
}

pub fn week_nav_form(ui_style_liquid_glass: bool, tier: Option<PipelineTier>) -> WeekNavForm {
    // 基线顺序即优先级(:875 先判, :893 次判, :903 兜底):
    // 1) !liquidGlassControlsEnabled(= LiquidGlass && host) → 经典 32dp 圆底。
    //    含"样式 liquid 但无 host/tier=None"情形 — 有底, 不落无底分支。
    if !(ui_style_liquid_glass && glass_pipeline_available(tier)) {
        return WeekNavForm::Classic;
    }
    // 2) glasmioChromeEnabled(GlasmioChromeBridge.kt:93-94): 仅 UiStyle==LiquidGlass,
    //    不需 glassHost → Glasmio 36dp 实体(桌面实体 = glass_control_seat 光学座, G10)。
    if ui_style_liquid_glass {
        return WeekNavForm::Glasmio;
    }
    // 3) 其余 → 36dp glassControl(基线该分支在 glasmio 恒真时不可达, 契约保留)。
    WeekNavForm::GlassControl
}
