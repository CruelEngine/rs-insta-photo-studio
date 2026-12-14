struct CameraUniform {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

@group(1) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(1) @binding(1)
var s_diffuse: sampler;

struct VertexInput {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
};

struct InstanceInput {
    @location(2) model_col0: vec4<f32>,
    @location(3) model_col1: vec4<f32>,
    @location(4) model_col2: vec4<f32>,
    @location(5) model_col3: vec4<f32>,
    @location(6) uv_rect: vec4<f32>,
    @location(7) color_tint: vec4<f32>,
    @location(8) adj_a: vec4<f32>, // exposure, contrast, saturation, warmth
    @location(9) adj_b: vec4<f32>, // vignette, grain, border_radius, opacity
    @location(10) quad_info: vec4<f32>, // world_w, world_h, use_texture, is_placeholder
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) local_pos: vec2<f32>,
    @location(2) color_tint: vec4<f32>,
    @location(3) adj_a: vec4<f32>,
    @location(4) adj_b: vec4<f32>,
    @location(5) quad_info: vec4<f32>,
};

@vertex
fn vs_main(vert: VertexInput, inst: InstanceInput) -> VertexOutput {
    let model = mat4x4<f32>(
        inst.model_col0,
        inst.model_col1,
        inst.model_col2,
        inst.model_col3,
    );
    let world_pos = model * vec4<f32>(vert.pos, 0.0, 1.0);

    var out: VertexOutput;
    out.clip_position = camera.view_proj * world_pos;
    out.uv = mix(inst.uv_rect.xy, inst.uv_rect.zw, vert.uv);
    out.local_pos = vert.pos; // [-0.5, 0.5]
    out.color_tint = inst.color_tint;
    out.adj_a = inst.adj_a;
    out.adj_b = inst.adj_b;
    out.quad_info = inst.quad_info;
    return out;
}

fn rounded_box_sdf(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(half_size.x, half_size.y));
    let q = abs(p) - half_size + vec2<f32>(r, r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0, 0.0))) - r;
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sample & compute SDF derivatives in uniform control flow for WebGL2/WGSL compliance
    let sampled = textureSample(t_diffuse, s_diffuse, in.uv);
    let world_size = max(in.quad_info.xy, vec2<f32>(1.0, 1.0));
    let half_size = world_size * 0.5;
    let px_pos = in.local_pos * world_size;
    let radius = max(in.adj_b.z, 0.0);
    let sdf = rounded_box_sdf(px_pos, half_size, radius);
    let aa = max(fwidth(sdf), 0.75);

    let use_tex = in.quad_info.z;
    let is_placeholder = in.quad_info.w;

    var base = mix(in.color_tint, sampled * in.color_tint, step(0.5, use_tex));

    if (is_placeholder > 0.5) {
        let px = in.local_pos * world_size;
        let checker = step(0.0, sin(px.x * 0.04) * sin(px.y * 0.04));
        base = vec4<f32>(mix(base.rgb, base.rgb * 0.94, checker * 0.4), base.a);
    }

    var rgb = base.rgb;

    // Exposure
    rgb = rgb * exp2(in.adj_a.x);

    // Contrast
    rgb = (rgb - vec3<f32>(0.5)) * (1.0 + in.adj_a.y) + vec3<f32>(0.5);

    // Saturation
    let luma = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    rgb = mix(vec3<f32>(luma), rgb, 1.0 + in.adj_a.z);

    // Warmth
    let warmth = in.adj_a.w * 0.12;
    rgb.r += warmth;
    rgb.b -= warmth;

    // Vignette
    let vig = in.adj_b.x;
    if (vig > 0.001) {
        let dist = length(in.local_pos * 1.4142);
        let factor = 1.0 - smoothstep(0.45, 1.15, dist) * vig * 0.75;
        rgb *= factor;
    }

    // Film grain
    let grain = in.adj_b.y;
    if (grain > 0.001) {
        let noise = (hash12(in.uv * world_size * 0.5) - 0.5) * grain * 0.18;
        rgb += vec3<f32>(noise);
    }

    rgb = clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));

    let corner_alpha = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, sdf);
    let final_alpha = base.a * in.adj_b.w * corner_alpha;
    if (final_alpha <= 0.001) {
        discard;
    }

    return vec4<f32>(rgb, final_alpha);
}
