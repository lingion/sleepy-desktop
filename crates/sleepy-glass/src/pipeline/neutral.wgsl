// 内容纹理透传与网格圆角裁切。无 tint、振色、折射、描边或亮度修改。
struct NeutralUniforms {
    origin_size: vec4f, // 窗口内原点和逻辑内容大小，均为物理 px
    texture_corner: vec4f, // 纹理大小 px、圆角 px、保留
}
@group(0) @binding(0) var<uniform> u: NeutralUniforms;
@group(0) @binding(1) var content: texture_2d<f32>;
@group(0) @binding(2) var contentSampler: sampler;

fn sample_content(position: vec2f) -> vec4f {
    let p = position - u.origin_size.xy;
    let half_size = u.origin_size.zw * 0.5;
    let radius = min(u.texture_corner.z, min(half_size.x, half_size.y));
    let q = abs(p - half_size) - (half_size - vec2f(radius));
    let distance = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    let coverage = 1.0 - smoothstep(-0.5, 0.5, distance);
    return textureSampleLevel(content, contentSampler, p / u.texture_corner.xy, 0.0) * coverage;
}

@fragment
fn fs_main(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return sample_content(position.xy);
}

// 与 egui 的 sRGB framebuffer 路径同域，避免硬件再编码一次导致发白。
@fragment
fn fs_main_srgb(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let color = sample_content(position.xy);
    let low = color.rgb / vec3f(12.92);
    let high = pow((color.rgb + vec3f(0.055)) / vec3f(1.055), vec3f(2.4));
    return vec4f(select(high, low, color.rgb < vec3f(0.04045)), color.a);
}
