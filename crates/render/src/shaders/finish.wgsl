@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var lit_map: texture_2d<f32>;
@group(0) @binding(2) var shade_map: texture_2d<f32>;
@group(0) @binding(3) var glare_map: texture_2d<f32>;
@group(0) @binding(4) var smooth_sampler: sampler;

// Colours below paper white keep their hue; only what is brighter is pressed toward white.
fn toned(light: vec3<f32>) -> vec3<f32> {
    let start = 0.76;
    let low = min(light.r, min(light.g, light.b));
    let lifted = select(0.04, low - 6.25 * low * low, low < 0.08);
    var color = light - lifted;
    let peak = max(color.r, max(color.g, color.b));
    if peak < start {
        return color;
    }
    let room = 1.0 - start;
    let pressed = 1.0 - room * room / (peak + room - start);
    color = color * (pressed / peak);
    let pale = 1.0 - 1.0 / (0.15 * (peak - pressed) + 1.0);
    return mix(color, vec3<f32>(pressed), pale);
}

@fragment
fn fragment(in: Screen) -> @location(0) vec4<f32> {
    var color = textureSampleLevel(lit_map, smooth_sampler, in.spot, 0.0).rgb;
    let shade = textureSampleLevel(shade_map, smooth_sampler, in.spot, 0.0).r;
    color = color * mix(1.0, shade, scene.tune.w);
    color += textureSampleLevel(glare_map, smooth_sampler, in.spot, 0.0).rgb * scene.tune.y;
    let rim = length(in.spot * 2.0 - 1.0);
    color = toned(color * scene.tune.x * (1.0 - scene.tune.z * smoothstep(0.55, 1.5, rim)));
    let grain = fract(52.9829189 * fract(dot(in.clip.xy, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    let coded = pow(max(color, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)) + grain / 255.0;
    return vec4<f32>(pow(max(coded, vec3<f32>(0.0)), vec3<f32>(2.2)), 1.0);
}
