// glass-3 Dock lensBackdrop 合成 blit:把一块 capture RT 按像素对位 SRC_OVER
// 叠进另一块 RT(外部 backdrop × platterBackdrop,LiquidGlassNavigationBar.kt
// lensBackdrop = combine(externalBackdrop, platterBackdrop))。
// 预乘语义:输入输出都是预乘(egui renderer 契约),混合在 pipeline blend state
// (One, OneMinusSrcAlpha)完成,本 shader 只透传。

struct BlitUniforms {
  src_size: vec4f,  // xy=源纹理 px 尺寸, zw 保留
}

@group(0) @binding(0) var<uniform> b: BlitUniforms;
@group(0) @binding(1) var srcTex: texture_2d<f32>;
@group(0) @binding(2) var srcSampler: sampler;

@fragment
fn fs_main(@builtin(position) frag_coord: vec4f) -> @location(0) vec4f {
  // 像素对位:目标物理 px 即源 px(两块 RT 同尺寸域)。
  let uv = frag_coord.xy / b.src_size.xy;
  return textureSampleLevel(srcTex, srcSampler, uv, 0.0);
}
