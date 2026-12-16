@group(0) @binding(2) var shade_map: texture_2d<f32>;

fn range_at(pixel: vec2<i32>) -> f32 {
    return distance(seen(pixel * 2 + vec2<i32>(1)).xyz, view.eye.xyz);
}

@fragment
fn fragment(in: Screen) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.clip.xy);
    let bounds = vec2<i32>(textureDimensions(shade_map));
    let range = range_at(pixel);
    var sum = 0.0;
    var weight = 0.0;
    for (var tap = -4; tap <= 4; tap++) {
        let at = clamp(pixel + ALONG * tap, vec2<i32>(0), bounds - vec2<i32>(1));
        let alike = exp(-abs(range_at(at) - range) / (range * 0.015 + 1e-3));
        let bell = exp(-f32(tap * tap) / 9.0) * alike;
        sum += textureLoad(shade_map, at, 0).r * bell;
        weight += bell;
    }
    return vec4<f32>(sum / max(weight, 1e-5));
}
