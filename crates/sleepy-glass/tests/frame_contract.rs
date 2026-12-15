//! RT 创建参数与 uFrame 契约。
//! 控制器派单注记 1:backdrop/haze/lensContent 全部 RT mip_level_count=1
//! (glass-2 textureSampleLevel(lod 0) 前提)。
//! uFrame 真源: LiquidGlassShader.kt build put("uFrame")。

use sleepy_glass::pipeline::frame::{frame_uniform, rt_spec, RtKind};

fn bits(x: f32) -> u32 {
    x.to_bits()
}

#[test]
fn every_glass_rt_has_single_mip_and_single_sample() {
    for kind in [
        RtKind::Backdrop,
        RtKind::HazeAtlas,
        RtKind::LensContent,
        RtKind::BlurTemp,
    ] {
        let s = rt_spec(kind, [300.0, 156.0]);
        assert_eq!(s.mip_level_count, 1, "{kind:?} 禁 mip 链");
        assert_eq!(s.sample_count, 1, "{kind:?}");
        assert_eq!((s.width, s.height), (300, 156));
    }
}

#[test]
fn rt_spec_ceils_fractional_sizes_and_floors_at_one() {
    let s = rt_spec(RtKind::HazeAtlas, [100.2, 0.4]);
    assert_eq!((s.width, s.height), (101, 1));
    let z = rt_spec(RtKind::Backdrop, [0.0, 0.0]);
    assert_eq!((z.width, z.height), (1, 1));
}

#[test]
fn frame_uniform_folds_device_px_back_to_pane_dp() {
    // put("uFrame", −origin.x/density, −origin.y/density, 1/density, 1/density)。
    let f = frame_uniform([94.0, 47.0], 2.0);
    assert_eq!(f.map(bits), [-47.0f32, -23.5, 0.5, 0.5].map(bits));
    // 基线怪癖保留:Kotlin `-originPx.x / density` 对 0 产出 −0.0f(负零),
    // 逐字直译不做「顺手修正」;数值上 −0.0 == 0.0,位级锁定负零。
    let g = frame_uniform([0.0, 0.0], 1.0);
    assert_eq!(g.map(bits), [-0.0f32, -0.0, 1.0, 1.0].map(bits));
}
