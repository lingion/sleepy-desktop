//! P1-5(修复轮1): WeekNavButton 门径三分支(ScheduleScreen.kt:875-914, 控制器裁决 6)。
//! 基线顺序: !liquidGlassControlsEnabled → 经典 32dp; glasmioChromeEnabled(仅 UiStyle)
//! → Glasmio 36dp 实体; 其余 → 36dp glassControl。glass_tier=None 时不得落无底分支。

use sleepy_app::glass_host::availability::{week_nav_form, WeekNavForm};
use sleepy_glass::pipeline::decide::PipelineTier;

#[test]
fn non_liquid_style_always_classic() {
    for tier in [
        None,
        Some(PipelineTier::TintOnly),
        Some(PipelineTier::Full),
        Some(PipelineTier::BlurVibrancy),
    ] {
        assert_eq!(
            week_nav_form(false, tier),
            WeekNavForm::Classic,
            "非 liquid 样式恒经典 {tier:?}"
        );
    }
}

#[test]
fn liquid_without_host_falls_classic_with_base_not_seatless() {
    // tier=None(无 wgpu)与 TintOnly(纯 CPU 档): controls 不可用 → 经典 32dp 圆底,
    // 绝不落"36dp 无底"分支(控制器裁决 6)。
    assert_eq!(week_nav_form(true, None), WeekNavForm::Classic);
    assert_eq!(
        week_nav_form(true, Some(PipelineTier::TintOnly)),
        WeekNavForm::Classic
    );
}

#[test]
fn liquid_with_host_goes_glasmio_entity_before_glass_control() {
    // glasmioChromeEnabled 只看 UiStyle(GlasmioChromeBridge.kt:93-94), host 在场时
    // 第二分支先命中 → Glasmio 实体; glassControl 兜底分支不可达(契约保留)。
    assert_eq!(
        week_nav_form(true, Some(PipelineTier::Full)),
        WeekNavForm::Glasmio
    );
    assert_eq!(
        week_nav_form(true, Some(PipelineTier::BlurVibrancy)),
        WeekNavForm::Glasmio
    );
}
