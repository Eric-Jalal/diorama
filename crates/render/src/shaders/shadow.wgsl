struct Beam {
    beam: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> light: Beam;

@vertex
fn vertex(corner: Corner, solid: Solid) -> @builtin(position) vec4<f32> {
    if solid.mark.y > 0.5 {
        return vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    return light.beam * vec4<f32>(solid.center.xyz + reach(corner, solid), 1.0);
}
