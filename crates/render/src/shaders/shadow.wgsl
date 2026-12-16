struct Beam {
    beam: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> light: Beam;

struct Solid {
    @location(3) center: vec4<f32>,
    @location(4) size: vec4<f32>,
    @location(7) mark: vec4<f32>,
}

@vertex
fn vertex(@location(0) position: vec3<f32>, solid: Solid) -> @builtin(position) vec4<f32> {
    if solid.mark.y > 0.5 {
        return vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    return light.beam * vec4<f32>(solid.center.xyz + position * solid.size.xyz, 1.0);
}
