struct Corner {
    @location(0) anchor: vec3<f32>,
    @location(1) offset: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) along: vec2<f32>,
    @location(4) paint: u32,
}

struct Solid {
    @location(5) center: vec4<f32>,
    @location(6) size: vec4<f32>,
    @location(7) color: vec4<f32>,
    @location(8) glow: vec4<f32>,
    @location(9) mark: vec4<f32>,
}

// Where a corner of a shape is, from the middle of the thing: its anchor is stretched to the
// thing's size, its offset is in the thing's units and is not.
fn reach(corner: Corner, solid: Solid) -> vec3<f32> {
    return corner.anchor * solid.size.xyz + corner.offset * solid.center.w;
}
