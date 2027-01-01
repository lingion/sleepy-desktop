// liquid_glass.wgsl — Sleepy 桌面液态玻璃光学 pass。
// 真源: 参照基线 b356e2349 `libraries/liquid-glass/runtime/src/androidMain/assets/shaders/liquid_glass.agsl`
// (1233 行, FLClash `shaders/liquid_glass.frag` 的 1:1 AGSL 移植, GPL-3.0;
//  本文件为其 WGSL 全译, 同许可, GPL 正文见仓库 LICENSE / third-party notices)。
//
// AGSL→WGSL 机械映射(数学/分支/常量/循环体逐行对齐, 休眠面除外):
//   float2/3/4 → vec2/3/4f; half4 → vec4f(桌面 f32 管线, 无 half 精度档)
//   uniform shader uTexture + .eval(px) → texture_2d<f32> + textureSampleLevel(..., 0.0)
//     桌面等价替换: backdrop 是已渲染 RT(无 mip), 显式 lod 0 使采样可进非均匀控制流
//     (WGSL textureSample 的隐式导数要求 uniform control flow, 与本 shader 的分支冲突)。
//     坐标: AGSL eval 以局部像素坐标求值, 像素中心在半整数; 归一化 uv = px / uSize
//     恰好把半整数像素中心映到 texel 中心, clamp 语义(uClamp 像素中心钳位)逐字保留。
//   main(float2 fragCoord) → @fragment fn fs_main(@builtin(position) frag_coord: vec4f)
//     uFrame 契约不变: point = uFrame.xy + fragCoord * uFrame.zw(原点+每单位缩放,
//     桌面侧由管线把 framebuffer 物理 px 折回 pane 本地 dp)。
//   atan(y,x) → atan2(y,x); mod(x,y) → x - y*floor(x/y)(GLSL/AGSL 语义, 非 WGSL %)
//   out/inout 参数 → ptr<function, T> 出参; 三元 → select(假值, 真值, 条件) 或 if/else
//     (分母可能为 0 的除法用 if/else 短路, 对齐 SkSL 三元惰性求值)。
//   uniform 按名字绑定(AGSL) → @group(0) @binding(0) struct GlassUniforms
//     (uniform 地址空间 16 字节对齐, 数组 vec4f 步进; 每字段注释标 agsl 原行号)。
//
// 休眠面裁决(task-glass-2-brief, 沿用 glass-1 dormant 清单, grep 全仓核验无生产构造点):
//   Dock tone/bright/dark/low-tone 响应与 bright/dark rim 全家族、base rim shoulder
//   (agsl :91-116 的 20 个 Dock 前缀 uniform, 名单见 task-glass-2-report 核验表)
//   及其消费段(:740-767 sRGB/logit 助手、:776-859 headroom/signed rim、
//   :999-1000 权重、:1003-1060 tone 分支、:1104-1108 base rim shoulder、:1111-1168 rim 分支)不译。
//   dockOneMinusExp(:771-774)保留: shine floor 反射(:1207)在生产启用
//   (GlassControlModifier.kt:145 screenMinimumShine=true)。
//
// 绑定组: group(0) binding(0) = GlassUniforms; binding(1) = backdrop RT texture_2d<f32>;
//         binding(2) = 线性钳位 sampler(glass-3 管线装配)。

struct GlassUniforms {
  uSize: vec2f,                    // agsl:37 纹理 px 尺寸
  _pad0: vec2f,
  uFrame: vec4f,                   // agsl:40 fragCoord→pane 本地 dp 的原点+缩放
  uSample: vec4f,                  // agsl:42 clear 槽位采样映射
  uClamp: vec4f,                   // agsl:45 clear 槽位像素中心钳位
  uTexels: vec2f,                  // agsl:48 dp/设备px, 纹理已含 frost sigma(纹理px)
  _pad1: vec2f,
  uHazeSample: vec4f,              // agsl:52 haze 槽位采样映射
  uHazeClamp: vec4f,               // agsl:53 haze 槽位钳位
  uHaze: f32,                      // agsl:54 haze 份额
  _pad2: f32,
  _pad3: vec2f,
  uVeil: vec4f,                    // agsl:58 直 alpha 均匀遮罩
  uShape: vec4f,                   // agsl:60 宽/高/bevel/frost sigma(dp)
  uFrostRadiusMode: f32,           // agsl:62 HWUI radius 模式开关
  _pad4: f32,
  _pad5: vec2f,
  uCorners: vec4f,                 // agsl:64 TL/TR/BR/BL 圆角(dp)
  uCircularCorners: f32,           // agsl:66 精确圆弧角开关
  _pad6: f32,
  _pad7: vec2f,
  uCurves: array<vec4f, 12>,       // agsl:71 每角 3 个 vec4 的超椭圆八分弧参数
  uOptics: vec3f,                  // agsl:74 折射深度/饱和度/亮度
  _padOptics: f32,
  uRefractionLimit: f32,           // agsl:76 正折射上限(短边一半的倍数)
  uRefractionProfilePower: f32,    // agsl:78 正折射剖面幂
  _pad8: vec2f,
  uRefractionShoulder: vec2f,      // agsl:80 二次采样肩 宽/blend
  _padRS: vec2f,
  uFrostBand: vec4f,               // agsl:81 局部雾化带 start/end/feather/blur
  uFrostBandBlend: f32,            // agsl:82
  uLateralRefractionGain: f32,     // agsl:84 横向折射增益
  _padEF: vec2f,
  uEdgeFrost: vec2f,               // agsl:86 窄轮廓雾化 支持宽/附加半径(dp)
  _padCS: vec2f,
  uContourStroke: vec4f,           // agsl:88 side/corner/flat 不透明度+水平角份额
  // agsl:91-116 Dock 响应面休眠, 布局自此连续重排。
  uTint: vec4f,                    // agsl:118 直 alpha 染色
  uLight: vec3f,                   // agsl:121 顶底高光/衰减宽(dp)/端部压暗
  _pad9: f32,
  uGlow: vec4f,                    // agsl:124 光心/强度/(w=clash 可读性, 见 Shader.kt:420-424)
  uGlowSpread: vec2f,              // agsl:126 光 reach/满板份额
  _pad10: vec2f,
  uEdge: vec3f,                    // agsl:130 暗线强度/色散间距(dp)/边缘附加 frost
  _pad11: f32,
  uDispersionProfile: vec2f,       // agsl:131 窄色散剖面 宽/blend
  _pad12: vec2f,
  uRim: vec4f,                     // agsl:135 尾份额/端部聚焦/加光份额/(w=hairlineSide)
  uOutlined: f32,                  // agsl:138 轮廓模式 0..5
  _pad13: f32,
  _pad14: vec2f,
  uProfile: array<vec4f, 16>,      // agsl:141 64 转角径向轮廓
  uProfile2: array<vec4f, 16>,     // agsl:145 第二轮廓(语言菜单 morph)
  uProfileCenters: vec4f,          // agsl:146 两轮廓各自中心
  uExact1: array<vec4f, 36>,       // agsl:151 精确 CPU 轮廓 1(头 2 + 17 段×2)
  uExact2: array<vec4f, 36>,       // agsl:152 精确 CPU 轮廓 2
  uShineTurns: array<vec4f, 2>,    // agsl:156 高光 8 转角
  uShineLit: array<vec4f, 2>,      // agsl:157 8 转角亮度
  uShineFloorLit: array<vec4f, 2>, // agsl:160 反射式亮度下限(生产: screenMinimumShine)
  uShineEnds: array<vec4f, 3>,     // agsl:161 深度带端点(dp)
  uShineShares: array<vec4f, 3>,   // agsl:162 深度带份额
  uPills: array<vec4f, 6>,         // agsl:165 goo 药丸 中心+半尺寸
  uGoo: array<vec4f, 2>,           // agsl:169 数量/融合距离/首颗圆角
  uPillCurves: array<vec4f, 6>,    // agsl:172 每颗药丸长边超椭圆八分弧
  uPillCenters: array<vec4f, 3>,   // agsl:176 float2[6] 的 12 float 恢复 FLClash float4[3]
                                   // 打包(值序不变): 第 i 颗圆心 = [i/2] 的 .xy(i偶)/.zw(i奇)。
                                   // WGSL uniform 数组步进必须 16 字节, float2[6] 不可直译。
}

@group(0) @binding(0) var<uniform> u: GlassUniforms;
@group(0) @binding(1) var uTexture: texture_2d<f32>;
@group(0) @binding(2) var uSampler: sampler;

// ===== 常量(agsl :179-207 逐字保留) =====
const kLuma = vec3f(0.2126, 0.7152, 0.0722);   // :179
const kTau: f32 = 6.28318530718;               // :180
const kTurns: f32 = 64.0;                      // :181
const kFrostTaps: i32 = 64;                    // :186
const kGoldenAngle: f32 = 2.39996322973;       // :187
const kFrostReach: f32 = 2.07846096908;        // :190 = 1.2×√3
const kLine: f32 = 0.67;                       // :193 暗线宽(dp)
const kLineCap: f32 = 0.298;                   // :194 单通道最大扣减
const kCornerGap: f32 = 0.03;                  // :197 超椭圆-圆角最大内缩份额
const kEndShade: f32 = 3.0;                    // :199 端部压暗深度(dp)
const kPartReach: f32 = 10.0;                  // :202 色散作用域(dp)
const kPartHold: f32 = 7.0;                    // :203 色散收拢起点(dp)
const kRimTail: f32 = 4.5;                     // :205 高光尾长(dp)
const kSteadyFrost: f32 = 8.0;                 // :207 宽雾化单读阈值(dp)

// ===== 采样原语(agsl :209-228) =====

// agsl :209-211
fn veiled(color: vec4f) -> vec4f {
  return color * (1.0 - u.uVeil.a) + vec4f(u.uVeil.rgb * u.uVeil.a, u.uVeil.a);
}

// agsl :213-217。eval(px)→textureSampleLevel(px/uSize): 半整数像素中心↔texel 中心。
fn texel(pixel: vec2f) -> vec4f {
  let p = clamp(pixel, u.uClamp.xy, min(u.uClamp.zw, u.uSize - vec2f(0.5)));
  return textureSampleLevel(uTexture, uSampler, p / u.uSize, 0.0);
}

// agsl :219-221
fn sampleGlass(point: vec2f) -> vec4f {
  return texel((point - u.uSample.xy) / u.uSample.zw);
}

// agsl :223-228
fn sampleHaze(point: vec2f) -> vec4f {
  let pixel = (point - u.uHazeSample.xy) / u.uHazeSample.zw;
  let p = clamp(pixel, u.uHazeClamp.xy, min(u.uHazeClamp.zw, u.uSize - vec2f(0.5)));
  return textureSampleLevel(uTexture, uSampler, p / u.uSize, 0.0);
}

// ===== Vogel 黄金角盘(agsl :230-279, 宏展开三函数, 循环界字面量) =====

// agsl :230-245
fn frostDisc16(center: vec2f, reach: vec2f, falloff: f32) -> vec4f {
  let decay = exp(-falloff / 16.0);
  var weight = sqrt(decay);
  let turn = vec2f(cos(kGoldenAngle), sin(kGoldenAngle));
  var ray = vec2f(1.0, 0.0);
  var sum = vec4f(0.0);
  var total = 0.0;
  for (var i = 0; i < 16; i++) {
    let spread = sqrt((f32(i) + 0.5) / 16.0);
    sum += texel(center + ray * reach * spread) * weight;
    total += weight;
    weight *= decay;
    ray = vec2f(ray.x * turn.x - ray.y * turn.y, ray.x * turn.y + ray.y * turn.x);
  }
  return sum / total;
}

// agsl :247-262
fn frostDisc32(center: vec2f, reach: vec2f, falloff: f32) -> vec4f {
  let decay = exp(-falloff / 32.0);
  var weight = sqrt(decay);
  let turn = vec2f(cos(kGoldenAngle), sin(kGoldenAngle));
  var ray = vec2f(1.0, 0.0);
  var sum = vec4f(0.0);
  var total = 0.0;
  for (var i = 0; i < 32; i++) {
    let spread = sqrt((f32(i) + 0.5) / 32.0);
    sum += texel(center + ray * reach * spread) * weight;
    total += weight;
    weight *= decay;
    ray = vec2f(ray.x * turn.x - ray.y * turn.y, ray.x * turn.y + ray.y * turn.x);
  }
  return sum / total;
}

// agsl :264-279
fn frostDisc64(center: vec2f, reach: vec2f, falloff: f32) -> vec4f {
  let decay = exp(-falloff / f32(kFrostTaps));
  var weight = sqrt(decay);
  let turn = vec2f(cos(kGoldenAngle), sin(kGoldenAngle));
  var ray = vec2f(1.0, 0.0);
  var sum = vec4f(0.0);
  var total = 0.0;
  for (var i = 0; i < 64; i++) {
    let spread = sqrt((f32(i) + 0.5) / f32(kFrostTaps));
    sum += texel(center + ray * reach * spread) * weight;
    total += weight;
    weight *= decay;
    ray = vec2f(ray.x * turn.x - ray.y * turn.y, ray.x * turn.y + ray.y * turn.x);
  }
  return sum / total;
}

// agsl :281-307。引擎高斯 sigma(设备px)扣纹理已含模糊后上 Vogel 盘。
fn sampleFrosted(point: vec2f, frost: f32) -> vec4f {
  var sigma = vec2f(frost) / u.uSample.zw;
  if (u.uFrostRadiusMode > 0.5) {
    // HWUI 把 Java RenderEffect radius 换算成物理像素 sigma(agsl :286-289)。
    sigma = vec2f(
      select(0.0, 0.57735 * sigma.x + 0.5, sigma.x > 0.0),
      select(0.0, 0.57735 * sigma.y + 0.5, sigma.y > 0.0));
  }
  sigma = sqrt(max(sigma * sigma - vec2f(u.uTexels.y * u.uTexels.y), vec2f(0.0)));
  let reach = max(sigma - vec2f(0.5), vec2f(0.0)) * kFrostReach;
  if (reach.x <= 0.0 || reach.y <= 0.0) {
    return sampleGlass(point);
  }
  let ratio = reach / sigma;
  let falloff = 0.5 * ratio.x * ratio.y;
  let center = (point - u.uSample.xy) / u.uSample.zw;
  let widest = max(sigma.x, sigma.y);
  if (widest <= 2.0) {
    return frostDisc16(center, reach, falloff);
  }
  if (widest <= 3.5) {
    return frostDisc32(center, reach, falloff);
  }
  return frostDisc64(center, reach, falloff);
}

// agsl :309-329。tint 可读性参考: 抽头相隔一个 frost sigma, 宽雾化/haze 单读。
fn sampleBehind(point: vec2f) -> vec4f {
  if (u.uHaze > 0.0) {
    return sampleHaze(point);
  }
  if (u.uFrostRadiusMode > 0.5) {
    return sampleFrosted(point, u.uShape.w);
  }
  if (u.uShape.w >= kSteadyFrost) {
    return sampleGlass(point);
  }
  let spread = vec2f(u.uShape.w, -u.uShape.w);
  return 0.25 * (sampleGlass(point + spread.xx)
      + sampleGlass(point + spread.yy)
      + sampleGlass(point + spread.xy)
      + sampleGlass(point + spread.yx));
}
// ===== SDF 与超椭圆内缩(agsl :331-391) =====

// agsl :331-334
fn roundedBoxDistance(p: vec2f, halfSize: vec2f, radius: f32) -> f32 {
  let q = abs(p) - halfSize + vec2f(radius);
  return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// agsl :336-342
fn roundedBoxNormal(p: vec2f, halfSize: vec2f, radius: f32) -> vec2f {
  let q = abs(p) - halfSize + vec2f(radius);
  var n: vec2f;
  if (q.x > 0.0 && q.y > 0.0) {
    n = normalize(q);
  } else if (q.x > q.y) {
    n = vec2f(1.0, 0.0);
  } else {
    n = vec2f(0.0, 1.0);
  }
  return n * vec2f(select(1.0, -1.0, p.x < 0.0), select(1.0, -1.0, p.y < 0.0));
}

// agsl :344-360。引擎圆角超椭圆一个八分弧内的近似内缩
// (impeller/geometry/round_superellipse_param.cc): 半长 a 的超椭圆到 J, 接圆弧。
fn octantInset(point: vec2f, a: f32, curve: vec4f, center: vec2f) -> f32 {
  let fromCenter = point - center;
  let toJoint = curve.yz - center;
  if (toJoint.x * fromCenter.y < toJoint.y * fromCenter.x) {
    return curve.w - length(fromCenter);
  }
  let n = curve.x;
  let s = max(point, vec2f(0.0)) / a;
  let major = max(max(s.x, s.y), 1e-4);
  let norm = major * pow(1.0 + pow(min(s.x, s.y) / major, n), 1.0 / n);
  let slope = pow(s / norm, vec2f(n - 1.0));
  return a * (1.0 - norm) / max(length(slope), 1e-4);
}

// agsl :362-391。角象限绕 pane 中心排布, 八分弧沿弧线交点对角线分界。
fn cornerInset(p: vec2f, halfSize: vec2f) -> f32 {
  let side = step(vec2f(0.0), p);
  let along = mix(
    mix(u.uCurves[0], u.uCurves[3], side.x),
    mix(u.uCurves[9], u.uCurves[6], side.x),
    side.y);
  let across = mix(
    mix(u.uCurves[1], u.uCurves[4], side.x),
    mix(u.uCurves[10], u.uCurves[7], side.x),
    side.y);
  let centers = mix(
    mix(u.uCurves[2], u.uCurves[5], side.x),
    mix(u.uCurves[11], u.uCurves[8], side.x),
    side.y);
  let q = abs(p);
  if (along.x < 2.0) {
    return min(halfSize.x - q.x, halfSize.y - q.y);
  }
  let c = halfSize.x - halfSize.y;
  if (q.y + c >= q.x) {
    return octantInset(vec2f(q.x, q.y + c), halfSize.x, along, centers.xy);
  }
  return octantInset(vec2f(q.y, q.x - c), halfSize.y, across, centers.zw);
}

// ===== 径向轮廓(agsl :393-475) =====

// agsl :393-406。Catmull-Rom(Keys)核把一颗轮廓样本加进 turn u 的半径与斜率。
fn addTurn(t: f32, index: f32, radius: f32, sum: ptr<function, vec2f>) {
  var x = t - index;
  x -= kTurns * floor(x / kTurns + 0.5);
  let d = abs(x);
  if (d >= 2.0) {
    return;
  }
  var weight: vec2f;
  if (d < 1.0) {
    weight = vec2f((1.5 * d - 2.5) * d * d + 1.0, (4.5 * d - 5.0) * d);
  } else {
    weight = vec2f(((-0.5 * d + 2.5) * d - 4.0) * d + 2.0, (-1.5 * d + 5.0) * d - 4.0);
  }
  *sum += radius * vec2f(weight.x, weight.y * sign(x));
}

// agsl :408-433。星形轮廓的内向距离与外法线, 取点的径向与轮廓交点处。
fn outlineGeometry(p: vec2f, inset: ptr<function, f32>, normal: ptr<function, vec2f>) {
  let len = length(p);
  // 奇数尺寸 pane 可让 fragment 恰落中心, 用与 signedProfileGeometry 相同的定义方向。
  let radial = select(vec2f(1.0, 0.0), p / len, len > 1e-3);
  let turn = atan2(radial.y, radial.x) / kTau;
  let t = (turn - floor(turn)) * kTurns;
  var sum = vec2f(0.0);
  for (var i = 0; i < 16; i++) {
    let radii = u.uProfile[i];
    let index = f32(i) * 4.0;
    addTurn(t, index, radii.x, &sum);
    addTurn(t, index + 1.0, radii.y, &sum);
    addTurn(t, index + 2.0, radii.z, &sum);
    addTurn(t, index + 3.0, radii.w, &sum);
  }
  let reach = max(sum.x, 1e-3);
  let slope = sum.y * kTurns / kTau / reach;
  let gradient = radial - slope * vec2f(-radial.y, radial.x);
  let stretch = max(length(gradient), 1e-3);
  *inset = (reach - len) / stretch;
  *normal = gradient / stretch;
}

// agsl :435-463。单凸轮廓的带符号距离: 外部保持负值直到 union 选择之后。
fn signedProfileGeometry(
  p: vec2f,
  second: bool,
  inset: ptr<function, f32>,
  normal: ptr<function, vec2f>
) {
  let len = length(p);
  let radial = select(vec2f(1.0, 0.0), p / len, len > 1e-3);
  let turn = atan2(radial.y, radial.x) / kTau;
  let t = (turn - floor(turn)) * kTurns;
  var sum = vec2f(0.0);
  for (var i = 0; i < 16; i++) {
    let radii = select(u.uProfile[i], u.uProfile2[i], second);
    let index = f32(i) * 4.0;
    addTurn(t, index, radii.x, &sum);
    addTurn(t, index + 1.0, radii.y, &sum);
    addTurn(t, index + 2.0, radii.z, &sum);
    addTurn(t, index + 3.0, radii.w, &sum);
  }
  let reach = max(sum.x, 1e-3);
  let slope = sum.y * kTurns / kTau / reach;
  let gradient = radial - slope * vec2f(-radial.y, radial.x);
  let stretch = max(length(gradient), 1e-3);
  *inset = (reach - len) / stretch;
  *normal = gradient / stretch;
}

// agsl :465-475。两条独立凸轮廓的并集(语言菜单 morph)。
fn dualOutlineGeometry(point: vec2f, inset: ptr<function, f32>, normal: ptr<function, vec2f>) {
  var firstInset: f32;
  var secondInset: f32;
  var firstNormal: vec2f;
  var secondNormal: vec2f;
  signedProfileGeometry(point - u.uProfileCenters.xy, false, &firstInset, &firstNormal);
  signedProfileGeometry(point - u.uProfileCenters.zw, true, &secondInset, &secondNormal);
  let first = firstInset >= secondInset;
  *inset = select(secondInset, firstInset, first);
  *normal = select(secondNormal, firstNormal, first);
}

// ===== 精确 CPU 轮廓(agsl :477-607) =====

// agsl :477-479
fn exactCross(a: vec2f, b: vec2f) -> f32 {
  return a.x * b.y - a.y * b.x;
}

// agsl :481-491。De Casteljau 用真实 CPU Float 控制点, 含单侧接头切线。
fn exactCubic(p0: vec2f, p1: vec2f, p2: vec2f, p3: vec2f, t: f32,
    position: ptr<function, vec2f>, tangent: ptr<function, vec2f>) {
  let a = mix(p0, p1, t);
  let b = mix(p1, p2, t);
  let c = mix(p2, p3, t);
  let d = mix(a, b, t);
  let e = mix(b, c, t);
  *position = mix(d, e, t);
  *tangent = 3.0 * (e - d);
}

// agsl :493-583。带符号径向法向投影深度(非深层欧氏 SDF), 零边界与法线来自真实三次/直线。
// 求解缺失/无效时显式返回 false, 调用方保留有限回退。
fn signedExactGeometry(point: vec2f, second: bool,
    inset: ptr<function, f32>, normal: ptr<function, vec2f>) -> bool {
  let origin = select(u.uExact1[0], u.uExact2[0], second);
  let header = select(u.uExact1[1], u.uExact2[1], second);
  let center = origin.zw;
  let p = point - center;
  let len = length(p);
  let radial = select(vec2f(1.0, 0.0), p / len, len > 1e-3);
  let angle = atan2(radial.y, radial.x);
  var p0 = origin.xy - center;
  var bestReach = -1.0;
  var bestNormal = vec2f(1.0, 0.0);
  var remainingLineMask = header.w;
  for (var i = 2; i < 36; i += 2) {
    let controls = select(u.uExact1[i], u.uExact2[i], second);
    let end = select(u.uExact1[i + 1], u.uExact2[i + 1], second);
    let p1 = controls.xy - center;
    let p2 = controls.zw - center;
    let p3 = end.xy - center;
    let segment = f32((i - 2) / 2);
    // 17 个 mask 位都是精确 float 整数, 每段消费一位(agsl :516-518)。
    // mod(remainingLineMask, 2.0) 的 GLSL 语义显式展开(WGSL % 对负数语义不同)。
    let lineBit = remainingLineMask - 2.0 * floor(remainingLineMask / 2.0);
    let line = select(segment == header.y, lineBit > 0.5, header.z > 1.5);
    remainingLineMask = floor(remainingLineMask * 0.5);
    let span = end.w - end.z;
    var delta = angle - end.z;
    delta -= kTau * floor(delta / kTau + 0.5);
    let candidate = segment < header.x && delta >= min(0.0, span) - 1e-5
        && delta <= max(0.0, span) + 1e-5;
    if (candidate) {
      var lowCross = exactCross(p0, radial);
      let highCross = exactCross(p3, radial);
      var t = 0.5;
      var valid = true;
      if (abs(lowCross) <= 1e-6) {
        t = 0.0;
      } else if (abs(highCross) <= 1e-6) {
        t = 1.0;
      } else if ((lowCross < 0.0) == (highCross < 0.0)) {
        valid = false;
      } else if (line) {
        t = lowCross / (lowCross - highCross);
      } else {
        var low = 0.0;
        var high = 1.0;
        // 有界基线(agsl :540-553), GPU Float 精度与开销独立核验。
        for (var step = 0; step < 16; step++) {
          var at: vec2f;
          var derivative: vec2f;
          exactCubic(p0, p1, p2, p3, t, &at, &derivative);
          let value = exactCross(at, radial);
          if ((value < 0.0) == (lowCross < 0.0)) {
            low = t;
            lowCross = value;
          } else {
            high = t;
          }
          t = (low + high) * 0.5;
        }
      }
      if (valid) {
        var at: vec2f;
        var tangent: vec2f;
        if (line) {
          at = mix(p0, p3, t);
          tangent = p3 - p0;
        } else {
          exactCubic(p0, p1, p2, p3, t, &at, &tangent);
        }
        let tangentLength = length(tangent);
        let reach = dot(at, radial);
        if (tangentLength > 1e-6 && tangentLength < 1e6 && reach >= 0.0
            && abs(exactCross(at, radial)) < 0.01) {
          let candidateNormal = vec2f(tangent.y, -tangent.x) / tangentLength;
          // 退化/反向的微小闭合修正不能定义径向深度(agsl :569-570)。
          if (dot(candidateNormal, radial) > 1e-5 && reach > bestReach) {
            bestReach = reach;
            bestNormal = candidateNormal;
          }
        }
      }
    }
    p0 = p3;
  }
  *normal = bestNormal;
  *inset = (bestReach - len) * dot(bestNormal, radial);
  return bestReach >= 0.0;
}

// agsl :585-607。精确模式与诊断 found 标志分离, 回退不冒充精确解。
fn exactOutlineGeometry(point: vec2f, dual: bool,
    inset: ptr<function, f32>, normal: ptr<function, vec2f>) -> bool {
  var firstInset: f32;
  var firstNormal: vec2f;
  let firstFound = signedExactGeometry(point, false, &firstInset, &firstNormal);
  if (!firstFound) {
    signedProfileGeometry(point - u.uProfileCenters.xy, false, &firstInset, &firstNormal);
  }
  if (!dual) {
    *inset = firstInset;
    *normal = firstNormal;
    return firstFound;
  }
  var secondInset: f32;
  var secondNormal: vec2f;
  let secondFound = signedExactGeometry(point, true, &secondInset, &secondNormal);
  if (!secondFound) {
    signedProfileGeometry(point - u.uProfileCenters.zw, true, &secondInset, &secondNormal);
  }
  let first = firstInset >= secondInset;
  *inset = select(secondInset, firstInset, first);
  *normal = select(secondNormal, firstNormal, first);
  return firstFound && secondFound;
}

// ===== goo 药丸融合(agsl :609-681) =====

// agsl :609-618。药丸长边超椭圆内缩, 端部是八分弧边长=半径的圆。
fn pillInset(q: vec2f, halfSize: vec2f, curve: vec4f, center: vec2f) -> f32 {
  let c = halfSize.x - halfSize.y;
  if (q.y + c < q.x) {
    return halfSize.y - length(q - vec2f(c, 0.0));
  }
  return octantInset(vec2f(q.x, q.y + c), halfSize.x, curve, center);
}

// agsl :620-681。药丸多项式光滑最小值融合; 未融合处边缘保持最近药丸的超椭圆。
fn gooGeometry(
  p: vec2f,
  traced: f32,
  inset: ptr<function, f32>,
  normal: ptr<function, vec2f>,
  edge: ptr<function, f32>
) {
  var d = 1e4;
  var n = vec2f(0.0, -1.0);
  var nearest = 1e4;
  var lost = 0.0;
  for (var i = 0; i < 6; i++) {
    if (f32(i) < u.uGoo[0].x) {
      let pill = u.uPills[i];
      let q = p - pill.xy;
      let rounded = i == 0 && u.uGoo[1].z > 0.0;
      let radius = select(
        min(pill.z, pill.w),
        min(u.uGoo[1].z, min(pill.z, pill.w)),
        rounded);
      let di = roundedBoxDistance(q, pill.zw, radius);
      let ni = roundedBoxNormal(q, pill.zw, radius);
      if (di < nearest) {
        nearest = di;
        lost = 0.0;
        if (traced > 0.0 && !rounded
            && -di < traced + u.uTexels.x + kCornerGap * radius) {
          // agsl :650-651 重述为"第 i 颗药丸自己的八分弧圆心"(float2[6]);
          // 本译恢复 FLClash float4[3] 打包: 圆心 = uPillCenters[i/2] 的 .xy(i偶)/.zw(i奇),
          // 12 个 float 值序与 Dart LiquidGlassGoo._uniforms 尾部逐位同序(头注①)。
          let wide = pill.z >= pill.w;
          let pillCenter = select(
            u.uPillCenters[i / 2].zw,
            u.uPillCenters[i / 2].xy,
            i % 2 == 0);
          lost = max(
            -di - pillInset(
              select(abs(q.yx), abs(q), wide),
              select(pill.wz, pill.zw, wide),
              u.uPillCurves[i],
              pillCenter),
            0.0);
        }
      }
      var k: f32;
      if (i == 1) {
        k = u.uGoo[0].y;
      } else if (i == 2) {
        k = u.uGoo[0].z;
      } else if (i == 3) {
        k = u.uGoo[0].w;
      } else if (i == 4) {
        k = u.uGoo[1].x;
      } else {
        k = u.uGoo[1].y;
      }
      k = max(k, 1e-3);
      let h = select(clamp(0.5 + 0.5 * (di - d) / k, 0.0, 1.0), 0.0, i == 0);
      d = mix(di, d, h) - k * h * (1.0 - h);
      let m = mix(ni, n, h);
      n = select(n, normalize(m), dot(m, m) > 1e-8);
    }
  }
  *inset = max(-d, 0.0);
  *normal = n;
  *edge = max(*inset - max(lost - (nearest - d), 0.0), 0.0);
}

// ===== 菜单高光(agsl :683-737) =====

// agsl :683-697。深度 a..b 内高光带的平均份额。
fn shineAcross(a: f32, b: f32) -> f32 {
  var sum = 0.0;
  var start = 0.0;
  for (var i = 0; i < 3; i++) {
    let ends = u.uShineEnds[i];
    let starts = vec4f(start, ends.xyz);
    sum += dot(
      u.uShineShares[i],
      max(min(vec4f(b), ends) - max(vec4f(a), starts), vec4f(0.0)));
    start = ends.w;
  }
  return sum / max(b - a, 1e-4);
}

// agsl :699-718。转角亮度, 按 fallback 绘制高光的扫掠布局。
fn shineAround(turn: f32) -> f32 {
  let startTurns = u.uShineTurns[0];
  let lastTurns = u.uShineTurns[1];
  let startLit = u.uShineLit[0];
  let lastLit = u.uShineLit[1];
  let firstEnds = vec4f(startTurns.yzw, lastTurns.x);
  let lastEnds = lastTurns.yzw;
  let firstRise = vec4f(startLit.yzw, lastLit.x) - startLit;
  let lastRise = lastLit.yzw - lastLit.xyz;
  return startLit.x
      + dot(firstRise, clamp(
          (vec4f(turn) - startTurns) / max(firstEnds - startTurns, vec4f(1e-5)),
          vec4f(0.0), vec4f(1.0)))
      + dot(lastRise, clamp(
          (vec3f(turn) - lastTurns.xyz) / max(lastEnds - lastTurns.xyz, vec3f(1e-5)),
          vec3f(0.0), vec3f(1.0)));
}

// agsl :720-737。反射式亮度下限(生产: GlassControlModifier.kt:145 screenMinimumShine)。
fn shineFloorAround(turn: f32) -> f32 {
  let startTurns = u.uShineTurns[0];
  let lastTurns = u.uShineTurns[1];
  let startLit = u.uShineFloorLit[0];
  let lastLit = u.uShineFloorLit[1];
  let firstEnds = vec4f(startTurns.yzw, lastTurns.x);
  let lastEnds = lastTurns.yzw;
  let firstRise = vec4f(startLit.yzw, lastLit.x) - startLit;
  let lastRise = lastLit.yzw - lastLit.xyz;
  return startLit.x
      + dot(firstRise, clamp(
          (vec4f(turn) - startTurns) / max(firstEnds - startTurns, vec4f(1e-5)),
          vec4f(0.0), vec4f(1.0)))
      + dot(lastRise, clamp(
          (vec3f(turn) - lastTurns.xyz) / max(lastEnds - lastTurns.xyz, vec3f(1e-5)),
          vec3f(0.0), vec3f(1.0)));
}

// agsl :739-767 dockSrgbDecode/dockSrgbEncode/dockCubicShoulder/dockLogitChannel 休眠不译
// (仅被 :1003-1060 tone 分支与 :1104-1168 Dock rim 分支消费, 生产无构造点)。

// agsl :769-774。AGSL 无 expm1, 四阶小 x 展开防抵消; 0.01 接缝可有 float 舍入差。
// 保留: shine floor 反射(:1207)消费, 生产启用。
fn dockOneMinusExp(x: f32) -> f32 {
  if (x < 0.01) {
    return x * (1.0 - x * (0.5 - x * (1.0 / 6.0 - x / 24.0)));
  }
  return 1.0 - exp(-x);
}

// agsl :776-859 dockHeadroomChannel/dockHeadroomRim/dockSignedRim 休眠不译。

// agsl :861-866。反向采样场: 每半侧向内读使源条纹在顶底缘外凸; 轮廓法线独立保留。
fn panelLateralShift(x: f32, halfWidth: f32, depth: f32, normalY: f32, gain: f32) -> f32 {
  return -clamp(x / max(halfWidth, 1e-3), -1.0, 1.0) * depth * normalY * normalY * gain;
}

// ===== 主入口(agsl :868-1233, 休眠段 :1003-1060/:1104-1108/:1111-1168 除外) =====
// main(float2 fragCoord) → fs_main(@builtin(position) vec4f): uFrame 契约把
// framebuffer 物理 px 折回 pane 本地 dp(glass-3 管线喂 uFrame=(−origin/density,...,1/density))。

@fragment
fn fs_main(@builtin(position) frag_coord: vec4f) -> @location(0) vec4f {
  let point = u.uFrame.xy + frag_coord.xy * u.uFrame.zw;   // agsl:869
  let halfSize = u.uShape.xy * 0.5;                        // agsl:870
  let halfMinor = min(halfSize.x, halfSize.y);             // agsl:871
  let centered = point - halfSize;                         // agsl:872
  var inset: f32;
  var normal: vec2f;
  // 线与高光必须跟随真实 CPU 轮廓; 正圆胶囊/圆盘全程用精确圆弧内缩与法线,
  // 只有连续超椭圆需要下面单独的近缘 inset(agsl :875-878)。
  var edge: f32;
  var mask: f32 = 1.0;
  // agsl :879-880 的 exactFound 仅供安卓侧几何诊断断言, 不参与像素输出;
  // 精确求解器自身的 found 分支(回退到 profile)在函数内部完整保留。
  let lit = u.uEdge.x > 0.0 || u.uRim.w > 0.0 || u.uLight.x > 0.0;  // agsl:881
  let traced = max(
    select(0.0, kLine + u.uLight.y, lit),
    select(0.0, u.uShineEnds[2].w, u.uShineLit[0].x > 0.0));        // agsl:882-885
  if (u.uOutlined > 3.5) {                                 // agsl:886
    let _exactFound = exactOutlineGeometry(point, u.uOutlined > 4.5, &inset, &normal);
    mask = clamp(0.5 + inset / max(u.uTexels.x, 1e-4), 0.0, 1.0);
    inset = max(inset, 0.0);
    edge = inset;
  } else if (u.uOutlined > 2.5) {                          // agsl:889
    dualOutlineGeometry(point, &inset, &normal);
    mask = clamp(0.5 + inset / max(u.uTexels.x, 1e-4), 0.0, 1.0);
    inset = max(inset, 0.0);
    edge = inset;
  } else if (u.uOutlined > 1.5) {                          // agsl:892
    gooGeometry(point, traced, &inset, &normal, &edge);
  } else if (u.uOutlined > 0.5) {                          // agsl:894
    outlineGeometry(centered, &inset, &normal);
    mask = clamp(0.5 + inset / max(u.uTexels.x, 1e-4), 0.0, 1.0);
    inset = max(inset, 0.0);
    edge = inset;
  } else {                                                 // agsl:897-913
    let side = step(vec2f(0.0), centered);
    let radius = min(
      mix(
        mix(u.uCorners.x, u.uCorners.y, side.x),
        mix(u.uCorners.w, u.uCorners.z, side.x),
        side.y),
      halfMinor);
    var signed: f32;
    if (u.uCircularCorners >= 0.5) {
      signed = -roundedBoxDistance(centered, halfSize, radius);
    } else {
      signed = cornerInset(centered, halfSize);
    }
    mask = clamp(0.5 + signed / max(u.uTexels.x, 1e-4), 0.0, 1.0);
    inset = max(-roundedBoxDistance(centered, halfSize, radius), 0.0);
    normal = roundedBoxNormal(centered, halfSize, radius);
    edge = inset;
    if (u.uCircularCorners < 0.5 && traced > 0.0
        && inset < traced + u.uTexels.x + kCornerGap * radius) {
      edge = max(cornerInset(centered, halfSize), 0.0);
    }
  }
  let lens = u.uOptics.x < 0.0;                            // agsl:915
  let bevel = max(min(u.uShape.z, halfMinor * 0.5), 1e-3); // agsl:916
  let rise = 1.0 - clamp(inset / bevel, 0.0, 1.0);         // agsl:917
  var shift: vec2f;
  if (lens) {                                              // agsl:919-925
    // iOS 27 实测: 凸透镜沿法线全周向外读, 缘处为零、一个 bevel 深处全深度,
    // 外带把缘正下方内容拉出; 深度随后向中心缓退。
    shift = normal * -u.uOptics.x * smoothstep(0.0, bevel, inset)
        * (1.0 - smoothstep(bevel, halfMinor, inset));
  } else {                                                 // agsl:926-949
    // 圆剖面 bevel, 拟合小 pane: 面处平坦、向缘变陡, 最外带显示挤压镜像内容。
    var depth = min(u.uOptics.x, max(u.uRefractionLimit, 0.0) * halfMinor)
        * (1.0 - sqrt(1.0 - rise * rise));                 // agsl:930
    // 幂 1 保持上式原样避免 pow 舍入变化; 宿主绑定严格正有限指数(agsl :931-936)。
    if (u.uRefractionProfilePower != 1.0) {
      let profile = 1.0 - sqrt(max(1.0 - rise * rise, 0.0));
      depth = min(u.uOptics.x, max(u.uRefractionLimit, 0.0) * halfMinor)
          * pow(profile, u.uRefractionProfilePower);
    }
    if (u.uRefractionShoulder.y > 0.0) {                   // agsl:937-944
      let width = max(min(u.uRefractionShoulder.x, halfMinor * 0.5), 1e-3);
      let remaining = max(1.0 - inset / width, 0.0);
      let shoulderDepth = min(u.uOptics.x, max(u.uRefractionLimit, 0.0) * halfMinor)
          * remaining * remaining;
      depth = select(mix(depth, shoulderDepth, u.uRefractionShoulder.y),
          shoulderDepth, u.uRefractionShoulder.y >= 1.0);
    }
    shift = -normal * depth;                               // agsl:945
    if (u.uLateralRefractionGain > 0.0) {                  // agsl:946-948
      shift.x += panelLateralShift(centered.x, halfSize.x, depth, normal.y,
          u.uLateralRefractionGain);
    }
  }

  var frost = u.uShape.w + u.uEdge.z * rise * rise;        // agsl:951
  if (u.uEdgeFrost.x > 0.0 && u.uEdgeFrost.y > 0.0 && inset < u.uEdgeFrost.x) {
    // 面保持清晰, 只有外三分之一承载完整轮廓响应(agsl :952-956)。
    frost += u.uEdgeFrost.y
        * (1.0 - smoothstep(u.uEdgeFrost.x / 3.0, u.uEdgeFrost.x, inset));
  }
  if (u.uFrostBandBlend > 0.0) {                           // agsl:957-963
    // 带内替换而非叠加继承半径; 带外保留清晰面与更锐的轮廓响应。
    let band = smoothstep(u.uFrostBand.x, u.uFrostBand.x + u.uFrostBand.z, inset)
        * (1.0 - smoothstep(u.uFrostBand.y - u.uFrostBand.z, u.uFrostBand.y, inset));
    frost = mix(frost, u.uFrostBand.w, band * u.uFrostBandBlend);
  }
  var base = sampleFrosted(point + shift, frost);          // agsl:964
  var partReach = kPartReach;                              // agsl:965-970
  if (u.uDispersionProfile.y >= 1.0) {
    partReach = u.uDispersionProfile.x;
  } else if (u.uDispersionProfile.y > 0.0) {
    partReach = max(kPartReach, u.uDispersionProfile.x);
  }
  if (u.uEdge.y > 0.0 && inset < partReach) {              // agsl:971-991
    // iOS 27 沿法线镜像分离红蓝: 侧边横越、角部顺沿; 顶底从缘向端部收窄。
    var part = normal.yx * 0.5 * u.uEdge.y
        * (0.6 + 0.4 * abs(normal.y) * max(1.0 - inset / kPartHold, 0.0))
        * (1.0 - smoothstep(kPartHold, kPartReach, inset));
    if (u.uDispersionProfile.y > 0.0) {                    // agsl:980-987
      // Slider 窄肩内分离: 位移与斜率都在清晰面之前连续归零。
      let remaining = max(1.0 - inset / u.uDispersionProfile.x, 0.0);
      let narrowPart = normal.yx * 0.5 * u.uEdge.y * remaining * remaining;
      part = select(mix(part, narrowPart, u.uDispersionProfile.y),
          narrowPart, u.uDispersionProfile.y >= 1.0);
    }
    let red = sampleFrosted(point + shift + part, frost);
    let blue = sampleFrosted(point + shift - part, frost);
    base = vec4f(red.r, base.g, blue.b, max(base.a, max(red.a, blue.a)));
  }
  if (u.uHaze > 0.0) {                                     // agsl:992-994
    base = mix(base, sampleHaze(point + shift), u.uHaze);
  }
  base = veiled(base);                                     // agsl:995
  let alpha = base.a;                                      // agsl:996
  var color = base.rgb / max(alpha, 1e-4);                 // agsl:997
  // agsl:998 sourceColor 仅被休眠 Dock rim 分支消费, 不译。
  // agsl :999-1000 dockBrightRimWeight/dockDarkRimWeight 与 :1003-1060 tone 分支休眠不译。
  var coverage: f32;
  var glass: vec3f;
  {                                                        // agsl:1061-1083 else 支(唯一存活支)
    color = mix(vec3f(dot(color, kLuma)), color, u.uOptics.y) * u.uOptics.z;
    color *= 1.0 - u.uLight.z * abs(normal.x) * exp(-inset / kEndShade);

    var clash = 0.0;
    if (u.uGlow.w != 0.0) {                                // agsl:1066-1079
      var behind = sampleBehind(halfSize)
          + sampleBehind(halfSize * vec2f(0.4, 0.6))
          + sampleBehind(halfSize * vec2f(1.6, 0.6))
          + sampleBehind(halfSize * vec2f(0.4, 1.4))
          + sampleBehind(halfSize * vec2f(1.6, 1.4));
      behind = veiled(behind * 0.2);
      let behindLuma = dot(behind.rgb / max(behind.a, 1e-4), kLuma);
      clash = clamp(
        (sign(u.uGlow.w) * (dot(u.uTint.rgb, kLuma) - behindLuma) - 0.3) / 0.5,
        0.0, 1.0);
    }
    let cover = u.uTint.a + (1.0 - u.uTint.a) * clash * abs(u.uGlow.w);  // agsl:1080
    coverage = alpha * (1.0 - cover) + cover;              // agsl:1081
    glass = color * alpha * (1.0 - cover) + u.uTint.rgb * cover;         // agsl:1082
  }

  // agsl :1085-1103。iOS 在玻璃顶底缘内侧打光, tab bar 沿圆端以法线上仰分量平方淡出,
  // controls 衰减快得多; 全部向白 screen, 淡 tint 否则会剪成平白环。
  let within = max(edge - kLine, 0.0);                     // agsl:1091
  var facing: f32;
  if (lens) {                                              // agsl:1093-1094
    facing = smoothstep(0.65, 0.95, abs(normal.y));
  } else {                                                 // agsl:1096-1099
    let rise2 = normal.y * normal.y;
    let rise4 = rise2 * rise2;
    let rise16 = rise4 * rise4 * rise4 * rise4;
    facing = mix(rise2, 0.5 * rise2 * abs(normal.y) * (1.0 + rise16), u.uRim.y);
  }
  let band = clamp(1.0 - within / max(u.uLight.y, 1e-3), 0.0, 1.0);      // agsl:1101
  let tail = clamp(1.0 - max(inset - kLine, 0.0) / kRimTail, 0.0, 1.0);  // agsl:1102
  let shine = min(u.uLight.x * facing * mix(band, tail, u.uRim.x), 1.0); // agsl:1103
  // agsl :1104-1108 Dock base rim shoulder 分支休眠不译。
  // agsl:1109 unlitGlass 仅被休眠 Dock rim 分支(:1111-1168)消费, 不译。
  glass += (vec3f(coverage) - (1.0 - u.uRim.z) * glass) * shine;         // agsl:1110

  // agsl :1170-1183。iOS 27 暗线画在界外 backdrop 上, 这里取最外圈像素;
  // 侧边最深, Dock 四周与顶部同样淡。
  let line = clamp((kLine - edge) / u.uTexels.x + 0.5, 0.0, 1.0);        // agsl:1175
  let across = abs(normal.x);                              // agsl:1176
  let darken = mix(u.uEdge.x, u.uRim.w, across * across * across);       // agsl:1177
  if ((u.uEdge.x > 0.0 || u.uRim.w > 0.0) && line > 0.0) { // agsl:1178-1183
    let under = veiled(sampleGlass(point));
    let dark = max(under.rgb - vec3f(kLineCap * under.a), 0.22 * under.rgb);
    glass = mix(glass, mix(under.rgb, dark, darken), line);
    coverage = mix(coverage, under.a, line);
  }

  let toGlow = point - u.uGlow.xy;                         // agsl:1185
  let reach = max(u.uGlowSpread.x * u.uGlowSpread.x, 1.0); // agsl:1186
  glass += u.uGlow.z * coverage
      * mix(exp(-dot(toGlow, toGlow) / reach), 1.0, u.uGlowSpread.y);    // agsl:1187-1188

  // agsl :1190-1218。缘跨像素取其覆盖的带, 其余由光栅化按覆盖率加权。
  if (u.uShineLit[0].x > 0.0 && edge < u.uShineEnds[2].w + u.uTexels.x) { // agsl:1192
    let turn = atan2(abs(centered.x), abs(centered.y));    // agsl:1193
    let pixel = 0.5 * u.uTexels.x;                         // agsl:1194
    if (u.uShineFloorLit[1].w > 0.0) {                     // agsl:1195
      let acrossBand = shineAcross(max(edge - pixel, 0.0), edge + pixel);
      let addedFloor = max(shineFloorAround(turn), 0.0) * acrossBand;
      if (addedFloor > 0.0) {                              // agsl:1198-1209
        // floor 是加性编码 RGB 光预算, 非 screen alpha; 按剩余加权 headroom 归一后反射,
        // 否则近白材质几乎丢掉全部请求提升。量化后不保证非剪切(agsl :1199-1202)。
        glass += coverage * (shineAround(turn) * acrossBand - addedFloor);
        let headroom = max(vec3f(coverage) - glass, vec3f(0.0));
        let availableLight = dot(headroom, vec3f(0.2126, 0.7152, 0.0722));
        if (availableLight > 0.0) {
          let reflected = dockOneMinusExp(coverage * addedFloor / availableLight);
          glass += reflected * headroom;
        }
      } else {                                             // agsl:1210-1213
        glass += coverage * shineAround(turn)
            * shineAcross(max(edge - pixel, 0.0), edge + pixel);
      }
    } else {                                               // agsl:1214-1217
      glass += coverage * shineAround(turn)
          * shineAcross(max(edge - pixel, 0.0), edge + pixel);
    }
  }

  // agsl :1220-1231。解析描边: 原 0.5dp 居中描边一半落在 CPU clip 内, 积分该区间。
  if (max(max(u.uContourStroke.x, u.uContourStroke.y), u.uContourStroke.z) > 0.0) {
    let along = min(point.x, u.uShape.x - point.x) / max(u.uShape.x, 1e-3);
    let acrossCorner = max(u.uContourStroke.w, 1e-4);
    var strokeAlpha: f32;
    if (along < acrossCorner * 0.25) {
      strokeAlpha = mix(u.uContourStroke.x, u.uContourStroke.y,
          clamp(along / (acrossCorner * 0.25), 0.0, 1.0));
    } else {
      strokeAlpha = mix(u.uContourStroke.y, u.uContourStroke.z,
          clamp((along - acrossCorner * 0.25) / (acrossCorner * 0.75), 0.0, 1.0));
    }
    let strokeCoverage = clamp((0.25 + u.uTexels.x * 0.5 - edge) / max(u.uTexels.x, 1e-4),
        0.0, 1.0);
    glass *= 1.0 - strokeAlpha * strokeCoverage;
  }
  return vec4f(min(glass, vec3f(coverage)) * mask, coverage * mask); // agsl:1232
}
