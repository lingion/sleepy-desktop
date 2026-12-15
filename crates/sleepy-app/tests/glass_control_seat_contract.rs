//! G10 glasmio 周导航玻璃座(修复批 B2 单元 4): ScheduleScreen.kt:903-914
//! WeekNavButton 的 glasmio 分支是 36dp glassControl 圆形座 + 20dp 图标;
//! 桌面此前恒走 32dp 经典圆底或无底形态, glasmio 玻璃座缺位。
//! 本锁纯 CPU: 锁座位尺寸/圆角/生产装配调用点(光学像素归 CI 金像)。

use sleepy_app::glass_host::pipeline::{
    assemble_full_pane_uniforms, tint_only_pane_shape, GlassPaneCallback,
};
use sleepy_app::render::nav::glass_control_seat;
use sleepy_app::theme::palette::{dark_scheme, light_scheme};
use sleepy_glass::pipeline::decide::PipelineTier;
use sleepy_glass::pipeline::wire::fallback_uniform;

#[test]
fn glass_control_seat_uniforms_cover_36dp_circle() {
    // 36dp 圆形座 = corners 18dp; tint/rim 走 LiquidGlassStyle.regular(colors, dark)。
    let scheme = light_scheme();
    let seat = glass_control_seat(&scheme, false, 1.0, 1.0, PipelineTier::Full);
    let f = &seat.fallback;
    assert_eq!(f.corners, [18.0; 4], "36dp 座圆角 = 半径 18dp");
    // TintOnly 档 pane 形状: 座矩形 + 中心线发丝, 纯 CPU 可验。
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(36.0, 36.0));
    let shape = tint_only_pane_shape(rect, f, 1.0);
    assert_eq!(shape.rect, rect);
    assert_eq!(shape.corner_radius.nw, 18);
    assert_eq!(shape.stroke.width, 0.5, "GlassControlModifier 0.5dp 发丝");
}

#[test]
fn glass_control_seat_dark_and_light_differ() {
    let light = glass_control_seat(&light_scheme(), false, 1.0, 1.0, PipelineTier::Full);
    let dark = glass_control_seat(&dark_scheme(), true, 1.0, 1.0, PipelineTier::Full);
    // regular 材质 tint 随深浅分叉(基线 LiquidGlassStyle.regular 暗色档不同 tint)。
    assert_ne!(
        light.fallback.tint, dark.fallback.tint,
        "深浅材质 tint 应分叉"
    );
}

#[test]
fn glass_control_seat_callback_carries_pane_uniforms() {
    // 生产装配面: Full/BlurVibrancy 档装 GlassPaneCallback(光学管线已就位,
    // 本批只做接线); 回调携完整 uniforms 供 prepare uniform_bytes 上传。
    let seat = glass_control_seat(&light_scheme(), false, 1.0, 1.0, PipelineTier::Full);
    let cb = GlassPaneCallback::new(seat.uniforms, seat.fallback, 1);
    assert_eq!(cb.source_capture, 1, "场景捕获源");
    let _ = assemble_full_pane_uniforms; // 装配函数链接入, 无新造光学路径。
}

#[test]
fn glass_control_seat_tint_only_falls_back_without_sampling() {
    // TintOnly 纯 CPU: blurEnabled=0(fallback params.x), 采样字段不参与。
    let seat = glass_control_seat(&light_scheme(), false, 1.0, 1.0, PipelineTier::TintOnly);
    assert_eq!(seat.fallback.params[0], 0.0, "TintOnly 不采样");
    let _ = fallback_uniform; // 单点复用, 不手算降级面。
}

// ===== ⚠️-2(修复轮1): 座捕获/座 uniform 密度域一致性(先核验后修, 核验属实) =====

#[test]
fn seat_capture_rt_size_multiplies_density_like_dock() {
    // dock_frame.rs:66-67 carrier = rect_dp × density; seat 捕获 RT 必须同域,
    // 否则 density=2 时 tessellate(ppp=2) 场景 72px 落 36px RT, 只覆盖左上四分之一。
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(36.0, 36.0));
    assert_eq!(
        sleepy_app::glass_host::seat_frame::seat_capture_size_px(rect, 1.0),
        [36.0, 36.0]
    );
    assert_eq!(
        sleepy_app::glass_host::seat_frame::seat_capture_size_px(rect, 2.0),
        [72.0, 72.0]
    );
}

#[test]
fn seat_uniform_atlas_and_sampling_follow_density() {
    // glass_control_seat 撤 d=1.0 硬编码: density=2 时 atlas_size=72px,
    // 采样步长 1/d=0.5 dp/texel, clamp 右/下 = 71.5(72-0.5), 与捕获 RT 同域。
    let seat = glass_control_seat(&light_scheme(), false, 1.0, 2.0, PipelineTier::BlurVibrancy);
    let f = &seat.fallback;
    assert_eq!(
        f.size_shape,
        [72.0, 72.0, 36.0, 36.0],
        "atlas px = dp×density, pane 恒 dp"
    );
    assert_eq!(f.sample[2], 0.5, "1/density dp/texel");
    assert_eq!(f.sample[3], 0.5);
    assert_eq!(f.clamp[2], 71.5, "clamp 右 = atlas-0.5");
    assert_eq!(f.clamp[3], 71.5);
    // density=1 保持既有值(回归)。
    let one = glass_control_seat(&light_scheme(), false, 1.0, 1.0, PipelineTier::BlurVibrancy);
    assert_eq!(one.fallback.size_shape, [36.0, 36.0, 36.0, 36.0]);
    assert_eq!(one.fallback.sample[2], 1.0);
}
