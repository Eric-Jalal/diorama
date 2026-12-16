@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

fn tap(spot: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(source, source_sampler, spot, 0.0).rgb;
}

fn boxed(spot: vec2<f32>) -> vec3<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source));
    return (tap(spot + texel * vec2<f32>(-1.0, -1.0)) + tap(spot + texel * vec2<f32>(1.0, -1.0))
        + tap(spot + texel * vec2<f32>(-1.0, 1.0)) + tap(spot + texel * vec2<f32>(1.0, 1.0))) * 0.25;
}

// Only what is brighter than paper white glares.
@fragment
fn first(in: Screen) -> @location(0) vec4<f32> {
    let color = boxed(in.spot);
    let peak = max(color.r, max(color.g, color.b));
    let kept = smoothstep(0.9, 2.2, peak);
    return vec4<f32>(min(color * kept, vec3<f32>(30.0)), 1.0);
}

@fragment
fn down(in: Screen) -> @location(0) vec4<f32> {
    return vec4<f32>(boxed(in.spot), 1.0);
}

@fragment
fn up(in: Screen) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source));
    var sum = tap(in.spot) * 4.0;
    sum += (tap(in.spot + texel * vec2<f32>(-1.0, 0.0)) + tap(in.spot + texel * vec2<f32>(1.0, 0.0))
        + tap(in.spot + texel * vec2<f32>(0.0, -1.0)) + tap(in.spot + texel * vec2<f32>(0.0, 1.0))) * 2.0;
    sum += tap(in.spot + texel * vec2<f32>(-1.0, -1.0)) + tap(in.spot + texel * vec2<f32>(1.0, -1.0))
        + tap(in.spot + texel * vec2<f32>(-1.0, 1.0)) + tap(in.spot + texel * vec2<f32>(1.0, 1.0));
    return vec4<f32>(sum / 16.0, 1.0);
}
