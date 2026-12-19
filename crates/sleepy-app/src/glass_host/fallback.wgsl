// glass-3 降级档合成 shader(BlurVibrancy/TintOnly)。
// 真源: LiquidGlassEffect.kt:59-74 与 :206-226(API<33/shader 抛错同回退):
// standard 坍缩 + 剩余高斯 blur(纹理已含)+ vibrancy(sat1.5)+ tint drawRect;
// kyant ColorFilter.kt:41-75 vibrancy 矩阵(brightness=0,contrast=1,saturation=1.5,
// 系数 0.213/0.715/0.072 与 shader kLuma 不同源,逐字保留);
// GlassControlModifier.kt:266-278 CPU 0.5dp 发丝 + tint。
// 渐变发丝的 side/corner/flat alpha 来自材质 rim(形状批消费面),本 pass 画
// 实色发丝,宽度 params.y(px)。TintOnly 档走纯 CPU 色块绘制
// (pipeline.rs tint_only_pane_shape),不进本 shader;params.x=0 仅保留
// 数据装配语义(wire::fallback_uniform)。

struct FallbackUniforms {
  frame: vec4f,       // −origin/density, 1/density(物理 px → pane dp)
  sample: vec4f,      // uSample(clear 槽映射)
  clamp_: vec4f,      // uClamp(槽像素中心钳位)
  size_shape: vec4f,  // xy=纹理 px 尺寸, zw=pane dp 尺寸
  tint: vec4f,        // 直 alpha
  corners: vec4f,     // TL/TR/BR/BL(dp)
  border: vec4f,      // 直 alpha 发丝色
  params: vec4f,      // x=blurEnabled(1/0), y=hairlinePx, zw 保留
}

@group(0) @binding(0) var<uniform> f: FallbackUniforms;
@group(0) @binding(1) var srcTex: texture_2d<f32>;
@group(0) @binding(2) var srcSampler: sampler;

// kyant ColorFilter.kt:47-75 矩阵式(saturation=1.5,brightness=0,contrast=1)。
fn vibrancy(c: vec3f) -> vec3f {
  let inv = 1.0 - 1.5;
  let r = 0.213 * inv;
  let g = 0.715 * inv;
  let b = 0.072 * inv;
  let m = mat3x3f(
    vec3f(r + 1.5, r, r),
    vec3f(g, g + 1.5, g),
    vec3f(b, b, b + 1.5),
  );
  return m * c;
}

// 圆角矩形 SDF 有符号距离(四角独立半径,dp;负=轮廓内,正=轮廓外)。
fn rounded_sdf(p: vec2f, size: vec2f, corners: vec4f) -> f32 {
  let half = size * 0.5;
  let q = p - half;
  // 象限选角:TL/TR/BR/BL。
  var r = select(select(corners.w, corners.z, q.x >= 0.0), select(corners.x, corners.y, q.x >= 0.0), q.y < 0.0);
  r = min(r, min(half.x, half.y));
  let d = abs(q) - (half - vec2f(r));
  return length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

@fragment
fn fs_main(@builtin(position) frag_coord: vec4f) -> @location(0) vec4f {
  let dp = frag_coord.xy * f.frame.zw + f.frame.xy;
  let size = f.size_shape.zw;
  let sdf = rounded_sdf(dp, size, f.corners);
  // 0.5dp 发丝中心线跨轮廓内外各 0.25dp(GlassControlModifier.kt:266-272
  // Stroke 语义),外半带也要画,早退域放宽到发丝半宽。
  let hair_dp = f.params.y * f.frame.z;
  let cover = clamp(0.5 - sdf, 0.0, 1.0);
  if (cover <= 0.0 && sdf >= hair_dp * 0.5) {
    return vec4f(0.0);
  }
  // 填充直色与含覆盖率的填充 alpha(分开持有,发丝合成在预乘域做)。
  var fill_rgb = f.tint.rgb;
  var fill_alpha = f.tint.a * cover;
  if (f.params.x > 0.5) {
    // sampleGlass 同构:pane dp → 纹理 px → 归一化(clamp 槽像素中心)。
    let px = (dp - f.sample.xy) / f.sample.zw;
    let p = clamp(px, f.clamp_.xy, min(f.clamp_.zw, f.size_shape.xy - vec2f(0.5)));
    let behind = textureSampleLevel(srcTex, srcSampler, p / f.size_shape.xy, 0.0);
    let ba = max(behind.a, 1e-4);
    let sat = clamp(vibrancy(behind.rgb / ba), vec3f(0.0), vec3f(1.0));
    // tint SRC_OVER 直 alpha 合成(GlassControlModifier.kt:275-278 drawRect)。
    fill_rgb = f.tint.rgb * f.tint.a + sat * (1.0 - f.tint.a);
    fill_alpha = cover;
  }
  // 0.5dp 发丝(实色,渐变 alpha 属形状批):Stroke 中心线语义
  // (GlassControlModifier.kt:266-272 Stroke(width=0.5f*density)),
  // |sdf| < hairlinePx 折 dp 的一半,跨轮廓内外各 0.25dp。
  // N1:发丝合成必须在预乘域 SRC_OVER——填充 rgb 先乘 fill_alpha 再被
  // 覆盖。外半带 fill_alpha=0,输出恰为 border.rgb*ha / ha(纯发丝色),
  // 零 alpha 填充色不得污染外环。与 wire::fallback_hairline_over 同式。
  let hair_coverage = clamp(0.5 - (abs(sdf) - hair_dp * 0.5), 0.0, 1.0);
  let ha = f.border.a * hair_coverage;
  let out_rgb = f.border.rgb * ha + fill_rgb * fill_alpha * (1.0 - ha);
  let out_alpha = ha + fill_alpha * (1.0 - ha);
  // 预乘输出(egui/wgpu One,OneMinusSrcAlpha 契约;rgb/alpha 均已在预乘域)。
  return vec4f(out_rgb, out_alpha);
}
