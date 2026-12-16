struct View {
    project: mat4x4<f32>,
    unproject: mat4x4<f32>,
    eye: vec4<f32>,
    screen: vec4<f32>,
    haze: vec4<f32>,
    deep: vec4<f32>,
    accent: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;

fn hazed(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let far = length(world - view.eye.xyz);
    return mix(color, view.haze.rgb, clamp(1.0 - exp(-far * view.screen.z), 0.0, 0.92));
}
