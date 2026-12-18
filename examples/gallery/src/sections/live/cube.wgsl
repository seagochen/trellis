// The gallery's cube: each face lit by one light, shaded in linear light and written
// sRGB-encoded, as the live view's Rgba8Unorm target wants.

struct Uniforms {
    // Clip from model.
    mvp: mat4x4<f32>,
    // World from model, for the normals.
    model: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec3<f32>,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) colour: vec3<f32>,
};

@vertex
fn vs(vertex: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip = uniforms.mvp * vec4<f32>(vertex.position, 1.0);
    out.normal = (uniforms.model * vec4<f32>(vertex.normal, 0.0)).xyz;
    out.colour = vertex.colour;
    return out;
}

@fragment
fn fs(in: VertexOut) -> @location(0) vec4<f32> {
    let light = normalize(vec3<f32>(0.4, 0.7, 0.6));
    let lambert = max(dot(normalize(in.normal), light), 0.0);
    // The face colours are sRGB-encoded: shade in linear light, then encode again.
    let linear = pow(in.colour, vec3<f32>(2.2)) * (0.3 + 0.7 * lambert);
    return vec4<f32>(pow(linear, vec3<f32>(1.0 / 2.2)), 1.0);
}
