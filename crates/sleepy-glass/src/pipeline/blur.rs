//! 分离高斯核与剩余 blur。
//! Android RenderEffect/Compose BlurEffect 的 radius 经 HWUI convertRadiusToSigma
//! (0.57735r+0.5, LiquidGlassInputBlur.kt:8-26, AOSP Blur.cpp)得 Skia 高斯 sigma;
//! haze 第二槽的高斯 = 两趟一维离散高斯,权重归一化,CLAMP 边缘
//! (Effect.kt:275-277 TileMode.CLAMP)。
//! 桌面落地:Skia 内部核不可逐位复刻,离散高斯 exp(−i²/2σ²) 半径 ceil(3σ)
//! 是与 Android 高斯语义对位的显式核(σ 换算逐字保留,见 fallback.rs)。

/// LiquidGlassInputBlur.kt:42-52:additional=√max(req²−held²,0) 在 f64 完成后转 f32;
/// additional≤0.5 → (0, sampled);否则 (additional, input)。
pub fn input_blur(sampled_blur_px: f32, input_blur_px: f32) -> InputBlur {
    assert!(sampled_blur_px.is_finite() && sampled_blur_px >= 0.0);
    assert!(input_blur_px.is_finite() && input_blur_px >= 0.0);
    let sampled = sampled_blur_px as f64; // :45
    let requested = input_blur_px as f64; // :46
    let additional = (requested * requested - sampled * sampled).max(0.0).sqrt() as f32; // :47
                                                                                         // :48-50 亚半像素余量跳过,held 报真实输入 sigma。
    if additional <= 0.5 {
        return InputBlur {
            additional_blur_px: 0.0,
            held_blur_px: sampled_blur_px,
        };
    }
    InputBlur {
        additional_blur_px: additional,
        held_blur_px: input_blur_px,
    }
}

/// LiquidGlassInputBlur.kt:29-40。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputBlur {
    pub additional_blur_px: f32,
    pub held_blur_px: f32,
}

impl InputBlur {
    /// LiquidGlassInputBlur.kt:34-39:ceil(3.0×(additional+following)),f64 求和后 ceil。
    pub fn capture_padding_px(&self, following_blur_px: f32) -> f32 {
        assert!(following_blur_px.is_finite() && following_blur_px >= 0.0);
        let required = (3.0 * (self.additional_blur_px as f64 + following_blur_px as f64)).ceil();
        assert!(required <= f32::MAX as f64, "Input blur padding overflows");
        required as f32
    }
}

/// 一维离散高斯核:半径 ceil(3σ),权重 exp(−i²/(2σ²)),归一化到和为 1(f64 累加)。
/// σ≤0 返回空核(恒等,pass 跳过;kyant Blur.kt:14 radius<=0 return)。
pub fn gaussian_kernel_1d(sigma_px: f32) -> Vec<f32> {
    if sigma_px.is_nan() || sigma_px <= 0.0 || !sigma_px.is_finite() {
        return Vec::new();
    }
    let radius = (3.0 * sigma_px).ceil() as i32;
    let two_sigma_sq = 2.0 * (sigma_px as f64) * (sigma_px as f64);
    let raw: Vec<f64> = (-radius..=radius)
        .map(|i| (-((i * i) as f64) / two_sigma_sq).exp())
        .collect();
    let total: f64 = raw.iter().sum();
    raw.iter().map(|w| (w / total) as f32).collect()
}

/// CPU 参考:对 RGBA f32 像素(行主序,width×height×4)做一维核卷积,
/// 边缘 CLAMP(坐标夹到 [0,n−1]);horizontal=true 沿 x,否则沿 y。
/// 空核 = 恒等拷贝。供契约测试对位 GPU 两趟分离结果。
pub fn blur_axis(
    pixels: &[f32],
    width: usize,
    height: usize,
    kernel: &[f32],
    horizontal: bool,
) -> Vec<f32> {
    assert_eq!(pixels.len(), width * height * 4);
    if kernel.is_empty() {
        return pixels.to_vec();
    }
    let radius = (kernel.len() / 2) as i64;
    let (n, outer) = if horizontal {
        (width, height)
    } else {
        (height, width)
    };
    let mut out = vec![0.0f32; pixels.len()];
    for o in 0..outer {
        for i in 0..n {
            let mut acc = [0.0f64; 4];
            for (k, w) in kernel.iter().enumerate() {
                let src = (i as i64 + k as i64 - radius).clamp(0, n as i64 - 1) as usize;
                let (x, y) = if horizontal { (src, o) } else { (o, src) };
                let base = (y * width + x) * 4;
                for c in 0..4 {
                    acc[c] += pixels[base + c] as f64 * *w as f64;
                }
            }
            let (x, y) = if horizontal { (i, o) } else { (o, i) };
            let base = (y * width + x) * 4;
            for c in 0..4 {
                out[base + c] = acc[c] as f32;
            }
        }
    }
    out
}
