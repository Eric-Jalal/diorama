@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var depth_map: texture_depth_multisampled_2d;

// The place in the world a pixel of the drawn frame shows, and its depth.
fn seen(pixel: vec2<i32>) -> vec4<f32> {
    let bounds = vec2<i32>(textureDimensions(depth_map));
    let held = clamp(pixel, vec2<i32>(0), bounds - vec2<i32>(1));
    let depth = textureLoad(depth_map, held, 0);
    let spot = (vec2<f32>(held) + 0.5) / vec2<f32>(bounds) * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let place = view.unproject * vec4<f32>(spot, depth, 1.0);
    return vec4<f32>(place.xyz / place.w, depth);
}
