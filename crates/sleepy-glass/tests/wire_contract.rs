//! 接线层纯数据契约:uniform 字节化与 haze 高斯 pass 参数装配(不触 GPU)。
//! 真源: haze_blur.wgsl BlurUniforms 布局(direction_size/origin/weights[16]);
//! LiquidGlassEffect.kt:275-277 TileMode.CLAMP 两趟分离;glass-2 uniform 布局契约。

use bytemuck::Zeroable;
use sleepy_glass::pipeline::atlas::haze_atlas;
use sleepy_glass::pipeline::blur::gaussian_kernel_1d;
use sleepy_glass::pipeline::wire::{
    blur_uniform, blur_uniform_bytes, fallback_uniform, fallback_uniform_bytes,
    haze_blur_pass_pair, haze_sampling_pair, uniform_bytes, FallbackInput, MAX_BLUR_RADIUS,
};
use sleepy_glass::shader::{uniform_size_bytes, GlassUniforms};

#[test]
fn uniform_bytes_round_trips_and_preserves_padding() {
    let mut u = GlassUniforms::zeroed();
    u.u_size = [640.0, 480.0];
    u.u_frame = [-0.0, -0.0, 0.5, 0.5];
    u.u_haze = 12.0;
    let bytes = uniform_bytes(&u);
    assert_eq!(bytes.len(), uniform_size_bytes());
    // u_size 在偏移 0,u_frame 在偏移 16(shader/mod.rs 布局)。
    assert_eq!(
        &bytes[0..8],
        &[640.0f32, 480.0].map(f32::to_le_bytes).concat()[..]
    );
    let frame: [f32; 4] = [
        f32::from_le_bytes(bytes[16..20].try_into().unwrap()),
        f32::from_le_bytes(bytes[20..24].try_into().unwrap()),
        f32::from_le_bytes(bytes[24..28].try_into().unwrap()),
        f32::from_le_bytes(bytes[28..32].try_into().unwrap()),
    ];
    assert_eq!(
        frame[0].to_bits(),
        (-0.0f32).to_bits(),
        "负零怪癖必须逐位保留"
    );
    // pad0(偏移 8..16)保持零。
    assert!(bytes[8..16].iter().all(|&b| b == 0));
    let back: GlassUniforms = bytemuck::pod_read_unaligned(&bytes);
    assert_eq!(back.u_size, u.u_size);
    assert_eq!(back.u_haze, 12.0);
}

#[test]
fn blur_uniform_packs_symmetric_weights_center_first() {
    let kernel = gaussian_kernel_1d(1.0); // 半径 ceil(3)=3,7 权重。
    assert_eq!(kernel.len(), 7);
    let b = blur_uniform(&kernel, [100.0, 60.0], [40.0, 60.0], [100.0, 60.0], false);
    assert_eq!(b.direction_size, [0.0, 3.0, 100.0, 60.0]);
    assert_eq!(b.origin, [40.0, 60.0, 100.0, 60.0]);
    // 中心在 index 0;±j 共用 weights[j/4][j%4]。
    assert_eq!(b.weights[0][0], kernel[3]);
    assert_eq!(b.weights[0][1], kernel[4]);
    assert_eq!(b.weights[0][3], kernel[6]);
    assert_eq!(b.weights[1][0], 0.0, "半径外权重必须为 0");
    assert_eq!(b.weights[15][3], 0.0);
}

#[test]
fn blur_uniform_bytes_layout_is_288() {
    let kernel = gaussian_kernel_1d(2.0);
    let b = blur_uniform(&kernel, [10.0, 20.0], [0.0, 0.0], [10.0, 20.0], true);
    let bytes = blur_uniform_bytes(&b);
    assert_eq!(bytes.len(), 288); // 2×vec4 + 16×vec4,16 对齐。
    assert_eq!(&bytes[0..4], &1.0f32.to_le_bytes(), "horizontal 标志在 x");
}

#[test]
fn max_radius_63_is_accepted_and_64_panics() {
    // 半径 63:核长 127。
    let kernel = vec![1.0 / 127.0; 2 * MAX_BLUR_RADIUS + 1];
    let b = blur_uniform(&kernel, [8.0, 8.0], [0.0, 0.0], [8.0, 8.0], true);
    assert_eq!(b.direction_size[1], 63.0);
}

#[test]
#[should_panic]
fn radius_beyond_63_panics() {
    let kernel = vec![0.0; 2 * (MAX_BLUR_RADIUS + 1) + 1];
    let _ = blur_uniform(&kernel, [8.0, 8.0], [0.0, 0.0], [8.0, 8.0], true);
}

#[test]
fn haze_pass_pair_reads_atlas_then_temp_writes_haze_slot() {
    // 100×60 效果域,haze 12σ、sampled 0:padding=ceil(max(30,36,0))=36。
    let atlas = haze_atlas([100.0, 60.0], [10.0, 20.0], 12.0, 0.0, 0.0);
    let pair = haze_blur_pass_pair(&atlas, 12.0).expect("σ=12 半径 36 ≤63");
    let [h, v] = pair;
    let content = [
        atlas.clear_bounds_px.width(),
        atlas.clear_bounds_px.height(),
    ];
    // 第一趟:src=atlas,CLAMP 域=clear 槽内容尺寸(越槽采样会吸到空槽,
    // 对位 Android 只对内容位图做 CLAMP 高斯);uv 归一化用 atlas 整图尺寸。
    assert_eq!(h.direction_size[0], 1.0);
    assert_eq!(&h.direction_size[2..4], &content);
    assert_eq!(h.origin, [0.0, 0.0, atlas.size_px[0], atlas.size_px[1]]);
    // 第二趟:src=BlurTemp(内容尺寸),frag_coord−haze 槽原点→temp 像素;
    // CLAMP 域与 uv 归一化都是内容尺寸。
    assert_eq!(v.direction_size[0], 0.0);
    assert_eq!(&v.direction_size[2..4], &content);
    assert_eq!(v.origin[0], atlas.haze_bounds_px.left);
    assert_eq!(v.origin[1], atlas.haze_bounds_px.top);
    assert_eq!(&v.origin[2..4], &content);
    // 两趟同核(半径 ceil(3×12)=36)。
    assert_eq!(h.direction_size[1], 36.0);
    assert_eq!(v.direction_size[1], 36.0);
    assert_eq!(h.weights, v.weights);
}

#[test]
fn haze_pass_pair_skips_identity_kernel() {
    let atlas = haze_atlas([100.0, 60.0], [0.0, 0.0], 0.0, 0.0, 0.0);
    assert!(
        haze_blur_pass_pair(&atlas, 0.0).is_none(),
        "σ≤0 恒等,pass 跳过"
    );
}
#[test]
fn haze_sampling_pair_offsets_slots_in_dp() {
    // 100×60 内容,12σ,padding 36;density=2(纹理 px per dp=2)。
    let atlas = haze_atlas([100.0, 60.0], [0.0, 0.0], 12.0, 0.0, 0.0);
    let (clear, haze) = haze_sampling_pair(&atlas, 2.0);
    // 基线 Effect.kt:133-144 调用方语义:clear originPx=Offset.Zero、
    // haze originPx=hazeBoundsPx.topLeft(不含 sourceOrigin;padding 折 dp
    // 由 uFrame 的 paneOrigin=sourceOriginPx 单独承担,禁双重偏移)。
    assert_eq!(&clear[0..4], &[0.0, 0.0, 0.5, 0.5]);
    // 100×60:width>height → horizontal=false,haze 槽在下(0,60) → 0,−30 dp。
    assert_eq!(haze[0], 0.0);
    assert_eq!(haze[1], -30.0);
    // clamp 是槽像素中心 [l+.5,t+.5,r−.5,b−.5]。
    assert_eq!(&clear[4..8], &[0.5, 0.5, 99.5, 59.5]);
    assert_eq!(&haze[4..8], &[0.5, 60.5, 99.5, 119.5]);
}

#[test]
fn pair_plus_fill_head_matches_baseline_caller_sampling() {
    // 组合契约(FINDING 1):pair 产物 + fill_head(origin=sourceOrigin)组合后,
    // pane 左上 dp(0,0) 的采样点必须落 clear 槽(0,0)与 haze 槽 topLeft——
    // 与基线 Effect.kt:125-144 调用方语义逐值一致,任何双重 padding 偏移都会破。
    use sleepy_glass::material::{Color, LiquidGlassStyle};
    use sleepy_glass::pipeline::uniforms::{fill_head, HeadInput};
    let atlas = haze_atlas([100.0, 60.0], [10.0, 20.0], 12.0, 0.0, 0.0);
    let (clear, haze) = haze_sampling_pair(&atlas, 2.0);
    let mut u = GlassUniforms::zeroed();
    let input = HeadInput {
        size_dp: [50.0, 30.0],
        origin_px: atlas.source_origin_px, // Effect.kt:125 paneOrigin=sourceOriginPx。
        density: 2.0,
        stretch: 1.0,
        atlas_size_px: atlas.size_px,
        sampling: clear,
        haze_sampling: Some(haze),
        held_frost_texel_px: 0.0,
        frost_radius_sampling: false,
        veil: [0.0; 4],
        corners_dp: [0.0; 4],
        circular_corners: false,
    };
    let style = LiquidGlassStyle::new(Color::TRANSPARENT);
    fill_head(&mut u, &input, &style);
    // 基线 fragCoord 空间 = atlas 纹理 px(packed() 的 OffsetEffect 把 shader 放进
    // 图谱坐标);pane 左上 = sourceOriginPx。uFrame 折 dp → 0。
    let dp = [
        atlas.source_origin_px[0] * u.u_frame[2] + u.u_frame[0],
        atlas.source_origin_px[1] * u.u_frame[3] + u.u_frame[1],
    ];
    assert_eq!(dp, [0.0, 0.0]);
    // agsl sampleGlass: px=(point−uSample.xy)/uSample.zw。
    let clear_px = [
        (dp[0] - u.u_sample[0]) / u.u_sample[2],
        (dp[1] - u.u_sample[1]) / u.u_sample[3],
    ];
    assert_eq!(
        clear_px,
        [0.0, 0.0],
        "clear 采样点=槽(0,0),无 padding 双偏移"
    );
    let haze_px = [
        (dp[0] - u.u_haze_sample[0]) / u.u_haze_sample[2],
        (dp[1] - u.u_haze_sample[1]) / u.u_haze_sample[3],
    ];
    assert_eq!(
        haze_px,
        [atlas.haze_bounds_px.left, atlas.haze_bounds_px.top],
        "haze 采样点=槽 topLeft"
    );
}

#[test]
fn fallback_uniform_bytes_layout_is_128_and_tier_drives_blur_flag() {
    let input = FallbackInput {
        origin_px: [0.0, 0.0],
        density: 2.0,
        sampling: [0.0, 0.0, 0.5, 0.5, 0.5, 0.5, 99.5, 59.5],
        atlas_size_px: [100.0, 60.0],
        pane_size_dp: [50.0, 30.0],
        tint: [1.0, 1.0, 1.0, 0.5],
        corners_dp: [12.0, 12.0, 12.0, 12.0],
        border: [1.0, 1.0, 1.0, 0.12],
    };
    let v = fallback_uniform(
        &input,
        sleepy_glass::pipeline::decide::PipelineTier::BlurVibrancy,
    );
    assert_eq!(v.params[0], 1.0, "BlurVibrancy 档采样+vibrancy");
    assert_eq!(v.params[1], 1.0, "0.5dp×density=1px 发丝");
    let t = fallback_uniform(
        &input,
        sleepy_glass::pipeline::decide::PipelineTier::TintOnly,
    );
    assert_eq!(t.params[0], 0.0, "TintOnly 不采样");
    let bytes = fallback_uniform_bytes(&v);
    assert_eq!(bytes.len(), 128);
    // frame 在偏移 0:0 原点负零怪癖。
    let x = f32::from_le_bytes(bytes[0..4].try_into().unwrap());
    assert_eq!(x.to_bits(), (-0.0f32).to_bits());
}

#[test]
fn no_blur_pipeline_implies_u_haze_zero() {
    // FINDING 5 组合契约:compose_haze_atlas 的 blur_pipeline=None ⇒ 两趟
    // blur 不跑,haze 槽是垃圾;此时 pane uniform 必须走 fill_head
    // haze_sampling=None 分支 ⇒ u_haze==0(shader 不采 haze)。
    // 把「注释约定」升级为纯逻辑锁:None 进,None 出的映射 + fill_head 落地。
    use sleepy_glass::material::{Color, LiquidGlassStyle};
    use sleepy_glass::pipeline::uniforms::{fill_head, HeadInput, NO_HAZE_CLAMP, NO_HAZE_SAMPLE};
    let atlas = haze_atlas([100.0, 60.0], [10.0, 20.0], 12.0, 0.0, 0.0);
    let (clear, haze) = haze_sampling_pair(&atlas, 2.0);
    // style 默认 haze=0 会让对照组失去判别力,显式启用 haze(基线 :439 值)。
    let style = {
        let mut s = LiquidGlassStyle::new(Color::TRANSPARENT);
        s.haze = 0.72;
        s.haze_blur = 15.6;
        s
    };
    // 执行层映射:blur_pipeline 缺席 ⇒ pane 不传 haze_sampling。
    let blur_pipeline_present = false;
    let haze_sampling = blur_pipeline_present.then_some(haze);
    let mut u = GlassUniforms::zeroed();
    fill_head(
        &mut u,
        &HeadInput {
            size_dp: [50.0, 30.0],
            origin_px: atlas.source_origin_px,
            density: 2.0,
            stretch: 1.0,
            atlas_size_px: atlas.size_px,
            sampling: clear,
            haze_sampling,
            held_frost_texel_px: 0.0,
            frost_radius_sampling: false,
            veil: [0.0; 4],
            corners_dp: [0.0; 4],
            circular_corners: false,
        },
        &style,
    );
    assert_eq!(u.u_haze, 0.0, "blur 缺席时 u_haze 必须为 0");
    assert_eq!(u.u_haze_sample, NO_HAZE_SAMPLE);
    assert_eq!(u.u_haze_clamp, NO_HAZE_CLAMP);
    // 对照:blur 在位 ⇒ 同一装配 u_haze=style.haze,证明映射真的开关了 haze。
    let haze_sampling = true.then_some(haze);
    let mut v = GlassUniforms::zeroed();
    fill_head(
        &mut v,
        &HeadInput {
            size_dp: [50.0, 30.0],
            origin_px: atlas.source_origin_px,
            density: 2.0,
            stretch: 1.0,
            atlas_size_px: atlas.size_px,
            sampling: clear,
            haze_sampling,
            held_frost_texel_px: 0.0,
            frost_radius_sampling: false,
            veil: [0.0; 4],
            corners_dp: [0.0; 4],
            circular_corners: false,
        },
        &style,
    );
    assert_ne!(v.u_haze, 0.0, "blur 在位时 haze 必须启用(对照组)");
}

#[test]
fn hairline_over_fill_premul_outer_ring_is_pure_border() {
    // N1(修复轮 2):外半带 cover=0 ⇒ 填充 alpha=0,发丝合成必须在预乘域
    // 做 SRC_OVER(填充 rgb 先乘其 alpha),否则零 alpha 填充色污染外环。
    // 基线 Stroke 叠真实背景:外环预乘 rgb 恰为 border.rgb*border.a*cov、
    // alpha 恰为 border.a*cov。锁颜色通道,不只 alpha。
    use sleepy_glass::pipeline::wire::fallback_hairline_over;
    let border = [0.2, 0.4, 0.6, 0.12];
    // 外环:fill_alpha=0,任意 fill_rgb(污染色)都必须被完全消掉。
    let out = fallback_hairline_over([1.0, 0.0, 1.0], 0.0, border, 1.0);
    assert_eq!(out[3], 0.12);
    assert_eq!(&out[0..3], &[0.2 * 0.12, 0.4 * 0.12, 0.6 * 0.12]);
    // AA 半覆盖同构:cov=0.5 ⇒ ha=0.06,rgb=border.rgb*0.06。
    let out = fallback_hairline_over([1.0, 0.0, 1.0], 0.0, border, 0.5);
    assert_eq!(out[3], 0.06);
    assert_eq!(&out[0..3], &[0.2 * 0.06, 0.4 * 0.06, 0.6 * 0.06]);
}

#[test]
fn hairline_over_fill_premul_inner_matches_src_over() {
    // 内带:fill_alpha=1 ⇒ 标准直 alpha SRC_OVER 数学不受影响。
    use sleepy_glass::pipeline::wire::fallback_hairline_over;
    let border = [0.0, 0.0, 0.0, 0.5];
    let fill_rgb = [0.8, 0.2, 0.4];
    let out = fallback_hairline_over(fill_rgb, 1.0, border, 1.0);
    // ha=0.5:rgb=border*0.5+fill*0.5,预乘 alpha=1 ⇒ 输出 rgb 同直值。
    assert_eq!(out[3], 1.0);
    assert_eq!(&out[0..3], &[0.4, 0.1, 0.2]);
    // 半透明填充:fill_alpha=0.5,ha=0.5 ⇒ alpha=0.75,
    // 预乘 rgb=border*0.5+fill_rgb*0.5*0.5。
    let out = fallback_hairline_over(fill_rgb, 0.5, border, 1.0);
    assert_eq!(out[3], 0.75);
    assert_eq!(&out[0..3], &[0.8 * 0.25, 0.2 * 0.25, 0.4 * 0.25]);
}
