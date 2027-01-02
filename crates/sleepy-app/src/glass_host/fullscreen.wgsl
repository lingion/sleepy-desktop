// glass-3 接线层公共 vertex(glass-2 liquid_glass.wgsl 只有 fragment)。
// 全屏三角形:NDC (-1,-3)/(-1,1)/(3,1) 覆盖整屏,frag_coord 即物理 px,
// uFrame/haze origin 契约按物理 px 装配,无需 varyings。

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4f {
  var pos = array<vec2f, 3>(vec2f(-1.0, -3.0), vec2f(-1.0, 1.0), vec2f(3.0, 1.0));
  return vec4f(pos[idx], 0.0, 1.0);
}
