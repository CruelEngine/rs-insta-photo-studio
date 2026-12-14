struct CameraUniform {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

struct VertexInput {
    @location(0) pos: vec2<f32>,
};

struct InstanceInput {
    @location(1) model_col0: vec4<f32>,
    @location(2) model_col1: vec4<f32>,
    @location(3) model_col2: vec4<f32>,
    @location(4) model_col3: vec4<f32>,
    @location(5) color: vec4<f32>,
    @location(6) params: vec4<f32>, // x: shape (0=rect, 1=circle), y: border_ratio, z: dash_freq, w: unused
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) local_pos: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) params: vec4<f32>,
};

@vertex
fn vs_main(vert: VertexInput, inst: InstanceInput) -> VertexOutput {
    let model = mat4x4<f32>(
        inst.model_col0,
        inst.model_col1,
        inst.model_col2,
        inst.model_col3,
    );
    var out: VertexOutput;
    out.clip_position = camera.view_proj * model * vec4<f32>(vert.pos, 0.0, 1.0);
    out.local_pos = vert.pos;
    out.color = inst.color;
    out.params = inst.params;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Evaluate derivative in uniform control flow before branching
    let d = length(in.local_pos) * 2.0;
    let aa = max(fwidth(d), 0.05);

    var alpha = in.color.a;
    if (in.params.x > 0.5) {
        alpha *= 1.0 - smoothstep(1.0 - aa, 1.0, d);
    } else if (in.params.z > 0.5) {
        let t = (in.local_pos.x + in.local_pos.y) * in.params.z;
        if (fract(t) > 0.55) {
            discard;
        }
    }
    if (alpha <= 0.001) {
        discard;
    }
    return vec4<f32>(in.color.rgb, alpha);
}
