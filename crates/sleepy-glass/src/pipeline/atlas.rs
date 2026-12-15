//! haze 双图谱槽位布局。
//! 真源(基线 b356e2349):
//! - LiquidGlassShader.kt:66-103 HazeAtlas/hazeAtlas:一张纹理装 clear+高斯预模糊
//!   两个不相交槽位,槽沿短轴排列;padding=ceil(max(短边×0.5, 剩余blur×3, minimumPadding))。
//! - LiquidGlassShader.kt:52-64 HAZE_ATLAS_SHADER:槽内裁剪,越界返回透明。
//! - LiquidGlassShader.kt:221-229 sampling:uSample=pane 原点折 dp 取负+每纹理px dp,
//!   uClamp=槽位像素中心钳位。
//! - BackdropAwareForeground.kt:73-96:前景 scene/mask 双槽,无 padding,同一短轴规则。

use crate::shape::Rect2;

/// LiquidGlassShader.kt:66-73 HazeAtlas 数据类。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HazeAtlas {
    pub padding_px: f32,
    pub size_px: [f32; 2],
    pub source_origin_px: [f32; 2],
    pub clear_bounds_px: Rect2,
    pub haze_bounds_px: Rect2,
    pub remaining_blur_px: f32,
}

/// LiquidGlassShader.kt:76-103 hazeAtlas 逐式直译(f32 运算序保持)。
pub fn haze_atlas(
    size_px: [f32; 2],
    effect_origin_px: [f32; 2],
    haze_blur_px: f32,
    sampled_blur_px: f32,
    minimum_padding_px: f32,
) -> HazeAtlas {
    // :83-85 require。
    assert!(
        size_px[0].is_finite() && size_px[1].is_finite() && size_px[0].min(size_px[1]) > 0.0,
        "hazeAtlas size 须有限且短边>0"
    );
    assert!(haze_blur_px.is_finite() && haze_blur_px >= 0.0);
    assert!(sampled_blur_px.is_finite() && sampled_blur_px >= 0.0);
    let width = size_px[0].ceil(); // :86
    let height = size_px[1].ceil(); // :87
    let horizontal = width <= height; // :88
    let short_span = if horizontal { width } else { height }; // :89
                                                              // :90 remainingBlur=√max(haze²−sampled²,0)。
    let remaining_blur = (haze_blur_px * haze_blur_px - sampled_blur_px * sampled_blur_px)
        .max(0.0)
        .sqrt();
    // :93 padding=ceil(max(max(shortSpan×0.5, remaining×3), minimumPadding))。
    let padding = (short_span * 0.5)
        .max(remaining_blur * 3.0)
        .max(minimum_padding_px)
        .ceil();
    HazeAtlas {
        padding_px: padding,
        // :96 sizePx=ceil(w+2p), ceil(h+2p)。
        size_px: [
            (size_px[0] + padding * 2.0).ceil(),
            (size_px[1] + padding * 2.0).ceil(),
        ],
        // :97 sourceOrigin = effectOrigin + (p,p)。
        source_origin_px: [effect_origin_px[0] + padding, effect_origin_px[1] + padding],
        clear_bounds_px: Rect2::new(0.0, 0.0, width, height), // :98
        // :99-100 槽沿短轴:horizontal 时第二槽在右,否则在下。
        haze_bounds_px: if horizontal {
            Rect2::new(width, 0.0, width * 2.0, height)
        } else {
            Rect2::new(0.0, height, width, height * 2.0)
        },
        remaining_blur_px: remaining_blur,
    }
}

/// LiquidGlassShader.kt:56-62 HAZE_ATLAS_SHADER 槽内裁剪:
/// local=point−slot.xy;local<0 或 >=slot.zw → 透明(不覆盖)。
/// slot=(left, top, width, height)(Effect.kt:258 setFloatUniform 顺序)。
pub fn haze_slot_covered(slot: [f32; 4], point: [f32; 2]) -> bool {
    let local = [point[0] - slot[0], point[1] - slot[1]];
    !(local[0] < 0.0 || local[1] < 0.0 || local[0] >= slot[2] || local[1] >= slot[3])
}

/// LiquidGlassShader.kt:221-229 sampling:
/// uSample=(−origin×perDp, perDp, perDp),uClamp=像素中心 [l+.5,t+.5,r−.5,b−.5]。
pub fn sampling(origin_px: [f32; 2], texels_per_dp: f32, clamp_px: Rect2) -> [f32; 8] {
    let per_dp = 1.0 / texels_per_dp;
    [
        -origin_px[0] * per_dp,
        -origin_px[1] * per_dp,
        per_dp,
        per_dp,
        clamp_px.left + 0.5,
        clamp_px.top + 0.5,
        clamp_px.right - 0.5,
        clamp_px.bottom - 0.5,
    ]
}

/// BackdropAwareForeground.kt:73-78 前景双槽(scene/mask,无 padding)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForegroundAtlas {
    pub content_size_px: [i32; 2],
    pub atlas_size_px: [i32; 2],
    pub scene_slot: Rect2,
    pub mask_slot: Rect2,
}

/// BackdropAwareForeground.kt:80-95 create:ceil 后 int,horizontal=w<=h,
/// mask 槽沿短轴翻倍;溢出 require(:84)。
pub fn foreground_atlas(size_px: [f32; 2]) -> ForegroundAtlas {
    assert!(
        size_px[0].is_finite() && size_px[1].is_finite() && size_px[0] > 0.0 && size_px[1] > 0.0,
        "foreground atlas size 须有限且>0"
    );
    let width = size_px[0].ceil() as i64;
    let height = size_px[1].ceil() as i64;
    assert!(width <= i32::MAX as i64 / 2 && height <= i32::MAX as i64 / 2);
    let w = width as i32;
    let h = height as i32;
    let horizontal = w <= h;
    ForegroundAtlas {
        content_size_px: [w, h],
        atlas_size_px: if horizontal { [w * 2, h] } else { [w, h * 2] },
        scene_slot: Rect2::new(0.0, 0.0, w as f32, h as f32),
        mask_slot: if horizontal {
            Rect2::new(w as f32, 0.0, (w * 2) as f32, h as f32)
        } else {
            Rect2::new(0.0, h as f32, w as f32, (h * 2) as f32)
        },
    }
}
