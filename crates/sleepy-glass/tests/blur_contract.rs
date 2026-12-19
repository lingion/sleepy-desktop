//! 分离高斯核与剩余 blur 契约。
//! 真源: LiquidGlassInputBlur.kt:8-52(HWUI 换算/f64 求差/≤0.5 跳过/3σ padding);
//! Effect.kt:63-65 与 :270-277(remainder 与 CLAMP 高斯);
//! kyant Blur.kt:9-28(radius<=0 恒等)。

use sleepy_glass::pipeline::blur::{blur_axis, gaussian_kernel_1d, input_blur};

fn bits(x: f32) -> u32 {
    x.to_bits()
}

#[test]
fn input_blur_subtracts_in_f64_and_casts_once() {
    // :45-47 f64 求差再转 f32:requested=5,sampled=3 → √16=4(精确)。
    let r = input_blur(3.0, 5.0);
    assert_eq!(bits(r.additional_blur_px), bits(4.0));
    assert_eq!(bits(r.held_blur_px), bits(5.0));
}

#[test]
fn input_blur_skips_sub_half_sigma_remainder() {
    // :50 additional<=0.5 → (0, sampled):requested=3.2,sampled=3 →
    // √(10.24−9)=√1.24≈1.113>0.5 保留;requested=3.04,sampled=3 → √0.2416≈0.4915≤0.5 跳过。
    let kept = input_blur(3.0, 3.2);
    assert!(kept.additional_blur_px > 0.5);
    assert_eq!(bits(kept.held_blur_px), bits(3.2));
    let skipped = input_blur(3.0, 3.04);
    assert_eq!(bits(skipped.additional_blur_px), bits(0.0));
    assert_eq!(bits(skipped.held_blur_px), bits(3.0));
    // sampled>requested → 差钳 0 → 跳过,held=sampled(不能移除已有模糊)。
    let held = input_blur(9.0, 2.0);
    assert_eq!(bits(held.additional_blur_px), bits(0.0));
    assert_eq!(bits(held.held_blur_px), bits(9.0));
}

#[test]
fn capture_padding_is_three_sigma_sum_ceiled_in_f64() {
    // :36 ceil(3.0×(additional+following)) f64。additional=4,following=2.5 →
    // 3×6.5=19.5 → 20。following=0 → 12。
    let r = input_blur(3.0, 5.0);
    assert_eq!(bits(r.capture_padding_px(2.5)), bits(20.0));
    assert_eq!(bits(r.capture_padding_px(0.0)), bits(12.0));
}

#[test]
fn gaussian_kernel_is_normalized_symmetric_three_sigma() {
    let k = gaussian_kernel_1d(2.0);
    // 半径 ceil(3σ)=6 → 13 taps。
    assert_eq!(k.len(), 13);
    let sum: f32 = k.iter().sum();
    assert!((sum - 1.0).abs() < 1e-6, "sum={sum}");
    for i in 0..k.len() {
        assert_eq!(bits(k[i]), bits(k[k.len() - 1 - i]), "asym at {i}");
    }
    // 中心权重 = exp(0)/Σexp(−j²/8):对位离散高斯定义。
    let radius = 6i32;
    let raw: Vec<f64> = (-radius..=radius)
        .map(|j| (-((j * j) as f64) / (2.0 * 4.0)).exp())
        .collect();
    let total: f64 = raw.iter().sum();
    for (i, w) in k.iter().enumerate() {
        let expect = (raw[i] / total) as f32;
        assert!((w - expect).abs() < 1e-7, "tap {i}: {w} vs {expect}");
    }
}

#[test]
fn zero_sigma_kernel_is_empty_identity() {
    assert!(gaussian_kernel_1d(0.0).is_empty());
    assert!(gaussian_kernel_1d(-1.0).is_empty());
}

#[test]
fn blur_axis_clamps_edges_and_preserves_constant() {
    // 常量图卷积后仍常量(CLAMP 边缘不引暗边)。3×1 行,全 0.5 alpha1。
    let px: Vec<f32> = vec![0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0];
    let k = gaussian_kernel_1d(1.0);
    let out = blur_axis(&px, 3, 1, &k, true);
    for (i, v) in out.iter().enumerate() {
        assert!((v - px[i]).abs() < 1e-6, "pixel {i} changed: {v}");
    }
}

#[test]
fn blur_axis_impulse_spreads_as_kernel() {
    // 5×1 中央脉冲 1,其余 0;σ=1 核半径 3。水平卷积输出=核本身(截断到边界,CLAMP 复制 0)。
    let mut px = vec![0.0f32; 5 * 4];
    px[2 * 4] = 1.0;
    px[2 * 4 + 3] = 1.0;
    let k = gaussian_kernel_1d(1.0);
    let out = blur_axis(&px, 5, 1, &k, true);
    let center = 3usize;
    for x in 0..5usize {
        let expect = k[center + x - 2];
        assert!((out[x * 4] - expect).abs() < 1e-7, "x={x}");
    }
}

#[test]
fn blur_axis_vertical_matches_transposed_horizontal() {
    // 分离性:竖卷积(x,y) = 横卷积转置(y,x)。4×3 渐变图。
    let w = 4usize;
    let h = 3usize;
    let px: Vec<f32> = (0..w * h)
        .flat_map(|i| {
            let v = i as f32 / 12.0;
            [v, 1.0 - v, 0.25, 1.0]
        })
        .collect();
    let k = gaussian_kernel_1d(1.2);
    let vert = blur_axis(&px, w, h, &k, false);
    let mut transposed = vec![0.0f32; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                transposed[(x * h + y) * 4 + c] = px[(y * w + x) * 4 + c];
            }
        }
    }
    let horiz_t = blur_axis(&transposed, h, w, &k, true);
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                let a = vert[(y * w + x) * 4 + c];
                let b = horiz_t[(x * h + y) * 4 + c];
                assert!((a - b).abs() < 1e-6, "({x},{y},{c}): {a} vs {b}");
            }
        }
    }
}
