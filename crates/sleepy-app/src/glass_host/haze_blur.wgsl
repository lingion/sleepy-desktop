// haze 第二槽分离高斯(glass-3 接线层 shader)。
// 真源: LiquidGlassEffect.kt:275-277 createBlurEffect(TileMode.CLAMP) 的桌面等价物;
// 核 = pipeline::blur::gaussian_kernel_1d(exp(−i²/2σ²), 半径 ceil(3σ), 归一化),
// uniform 上传(中心在 index 0,±j 对称共 radius+1 个权重),最多支持半径 63。
// 两趟: horizontal=true 沿 x(源→BlurTemp),horizontal=false 沿 y(BlurTemp→haze 槽)。
// 边缘 CLAMP:像素坐标夹到 [0, size−1](对应 Android TileMode.CLAMP)。

struct BlurUniforms {
  direction_size: vec4f,  // x=horizontal(1/0), y=radius, zw=CLAMP 域尺寸(内容域)
  origin: vec4f,          // xy=输出槽原点(atlas 像素), zw=源纹理整图尺寸(uv 归一化)
  weights: array<vec4f, 16>,
}

@group(0) @binding(0) var<uniform> b: BlurUniforms;
@group(0) @binding(1) var srcTex: texture_2d<f32>;
@group(0) @binding(2) var srcSampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4f {
  // 全屏三角形。
  var pos = array<vec2f, 3>(vec2f(-1.0, -3.0), vec2f(-1.0, 1.0), vec2f(3.0, 1.0));
  return vec4f(pos[idx], 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) frag_coord: vec4f) -> @location(0) vec4f {
  let horizontal = b.direction_size.x > 0.5;
  let radius = i32(b.direction_size.y);
  let size = b.direction_size.zw;
  // frag_coord 是整个 RT 的物理 px;减去输出槽原点得槽内像素索引。
  var center = vec2i(frag_coord.xy) - vec2i(b.origin.xy);
  var acc = vec4f(0.0);
  for (var i = -radius; i <= radius; i = i + 1) {
    var p = center;
    if (horizontal) {
      p.x = clamp(p.x + i, 0, i32(size.x) - 1);
    } else {
      p.y = clamp(p.y + i, 0, i32(size.y) - 1);
    }
    let w = b.weights[u32(abs(i) / 4)][u32(abs(i) % 4)];
    // CLAMP 域(size)是内容尺寸;uv 归一化用源纹理整图尺寸(origin.zw),
    // 第一趟源是 atlas 整图(clear 槽在 (0,0)),第二趟源是 BlurTemp(内容尺寸)。
    let uv = (vec2f(p) + vec2f(0.5)) / b.origin.zw;
    acc += textureSampleLevel(srcTex, srcSampler, uv, 0.0) * w;
  }
  return acc;
}
