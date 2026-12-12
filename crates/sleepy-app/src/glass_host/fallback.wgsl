// glass-3 降级档合成 shader(BlurVibrancy/TintOnly)。
// 真源: LiquidGlassEffect.kt:59-74 与 :206-226(API<33/shader 抛错同回退):
// standard 坍缩 + 剩余高斯 blur(纹理已含)+ vibrancy(sat1.5)+ tint drawRect;
// kyant ColorFilter.kt:41-75 vibrancy 矩阵(brightness=0,contrast=1,saturation=1.5,
// 系数 0.213/0.715/0.072 与 shader kLuma 不同源,逐字保留);
// GlassControlModifier.kt:266-278 CPU 0.5dp 发丝 + tint。
// 渐变发丝的 side/corner/flat alpha 来自材质 rim(形状批消费面),本 pass 画
// 实色发丝,宽度 params.y(px);TintOnly 档 params.x=0 不采样。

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

// 圆角矩形 SDF 覆盖率(四角独立半径,dp)。
fn rounded_coverage(p: vec2f, size: vec2f, corners: vec4f) -> f32 {
  let half = size * 0.5;
  let q = p - half;
  // 象限选角:TL/TR/BR/BL。
  var r = select(select(corners.w, corners.z, q.x >= 0.0), select(corners.x, corners.y, q.x >= 0.0), q.y < 0.0);
  r = min(r, min(half.x, half.y));
  let d = abs(q) - (half - vec2f(r));
  let dist = length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0) - r;
  return clamp(0.5 - dist, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) frag_coord: vec4f) -> @location(0) vec4f {
  let dp = frag_coord.xy * f.frame.zw + f.frame.xy;
  let size = f.size_shape.zw;
  let cover = rounded_coverage(dp, size, f.corners);
  if (cover <= 0.0) {
    return vec4f(0.0);
  }
  var rgb = f.tint.rgb;
  var alpha = f.tint.a;
  if (f.params.x > 0.5) {
    // sampleGlass 同构:pane dp → 纹理 px → 归一化(clamp 槽像素中心)。
    let px = (dp - f.sample.xy) / f.sample.zw;
    let p = clamp(px, f.clamp_.xy, min(f.clamp_.zw, f.size_shape.xy - vec2f(0.5)));
    let behind = textureSampleLevel(srcTex, srcSampler, p / f.size_shape.xy, 0.0);
    let ba = max(behind.a, 1e-4);
    let sat = clamp(vibrancy(behind.rgb / ba), vec3f(0.0), vec3f(1.0));
    // tint SRC_OVER 直 alpha 合成(GlassControlModifier.kt:275-278 drawRect)。
    rgb = f.tint.rgb * f.tint.a + sat * (1.0 - f.tint.a);
    alpha = 1.0;
  }
  // 0.5dp 发丝(实色,渐变 alpha 属形状批):距边缘 hairlinePx 折 dp 内。
  let hair_dp = f.params.y * f.frame.z;
  let edge = min(min(dp.x, size.x - dp.x), min(dp.y, size.y - dp.y));
  let inner = rounded_coverage(dp, size, f.corners);
  if (edge < hair_dp && inner > 0.0) {
    rgb = f.border.rgb * f.border.a + rgb * (1.0 - f.border.a);
    alpha = f.border.a + alpha * (1.0 - f.border.a);
  }
  // 预乘输出(egui/wgpu One,OneMinusSrcAlpha 契约)。
  return vec4f(rgb * alpha * cover, alpha * cover);
}