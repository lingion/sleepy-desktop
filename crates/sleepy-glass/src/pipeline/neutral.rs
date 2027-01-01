//! 不经过玻璃光学、振色或 tint 的内容层模糊入口。GPU 宿主复用现有
//! capture RT 和 haze 高斯通道；本模块只提供同一核的参数与中性合成 shader。

use super::blur::gaussian_kernel_1d;
use super::wire::{blur_uniform, BlurUniform, MAX_BLUR_RADIUS};
use crate::fallback::android_blur_radius_to_sigma;

pub const NEUTRAL_BLUR_WGSL: &str = include_str!("neutral.wgsl");

#[derive(Debug, Clone, PartialEq)]
pub struct NeutralBlurPlan {
    pub size_px: [u32; 2],
    pub sigma_px: f32,
    /// 高密度下用方差可加的多个高斯对，不能把半径截到 uniform 容量。
    pub pairs: u32,
    pub passes: [BlurUniform; 2],
    size_dp: [f32; 2],
    density: f32,
}

impl NeutralBlurPlan {
    /// Compose BlurEffect 的 radius 先从 dp 转物理像素，再经 HWUI
    /// convertRadiusToSigma。不能先把 dp 转 sigma 再乘 density（有 +0.5）。
    pub fn new(size_dp: [f32; 2], radius_dp: f32, density: f32) -> Option<Self> {
        if !size_dp
            .into_iter()
            .chain([radius_dp, density])
            .all(|v| v.is_finite() && v > 0.0)
        {
            return None;
        }
        let size = size_dp.map(|v| (v * density).ceil());
        let radius_px = radius_dp * density;
        if !radius_px.is_finite()
            || radius_px <= 0.0
            || size
                .into_iter()
                .any(|v| !v.is_finite() || v < 1.0 || v >= u32::MAX as f32)
        {
            return None;
        }
        let sigma_px = android_blur_radius_to_sigma(radius_px);
        let max_sigma = (MAX_BLUR_RADIUS - 1) as f32 / 3.0;
        let pairs = (sigma_px / max_sigma).powi(2).ceil().max(1.0);
        // 非正常缩放不允许产生无界 GPU 工作；调用方落低版本表现。
        if pairs > 64.0 {
            return None;
        }
        let pairs = pairs as u32;
        let kernel = gaussian_kernel_1d(sigma_px / (pairs as f32).sqrt());
        let h = blur_uniform(&kernel, size, [0.0; 2], size, true);
        let v = blur_uniform(&kernel, size, [0.0; 2], size, false);
        Some(Self {
            size_px: size.map(|v| v as u32),
            sigma_px,
            pairs,
            passes: [h, v],
            size_dp,
            density,
        })
    }

    /// 两个 vec4，与 neutral.wgsl 一致；只有位置、纹理大小和圆角，无材质参数。
    pub fn composite_bytes(&self, origin_dp: [f32; 2], corner_dp: f32) -> [u8; 32] {
        let values = [
            origin_dp[0] * self.density,
            origin_dp[1] * self.density,
            self.size_dp[0] * self.density,
            self.size_dp[1] * self.density,
            self.size_px[0] as f32,
            self.size_px[1] as f32,
            corner_dp * self.density,
            0.0,
        ];
        let mut bytes = [0; 32];
        for (chunk, value) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(values) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }
}
