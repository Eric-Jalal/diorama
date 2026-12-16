@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> scene: Scene;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var atlas_sampler: sampler;
@group(0) @binding(4) var shadow_map: texture_depth_2d;
@group(0) @binding(5) var shadow_sampler: sampler_comparison;
@group(0) @binding(6) var script: texture_2d<f32>;

fn hazed(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let far = length(world - view.eye.xyz);
    return mix(color, scene.horizon.rgb, clamp(1.0 - exp(-far * view.screen.z), 0.0, 0.94));
}

// How much of the key light reaches a place: 1 in the open, 0 in full shadow.
fn sunlit(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let lean = 1.0 - max(dot(normal, scene.sunward.xyz), 0.0);
    let grain = scene.focus.w * scene.sunward.w * 2.0;
    let place = scene.beam * vec4<f32>(world + normal * grain * (1.0 + 2.0 * lean), 1.0);
    let spot = place.xy * vec2<f32>(0.5, -0.5) + 0.5;
    var sum = 0.0;
    for (var across = -1; across <= 1; across++) {
        for (var down = -1; down <= 1; down++) {
            let aside = vec2<f32>(f32(across), f32(down)) * scene.sunward.w * 1.25;
            sum += textureSampleCompareLevel(shadow_map, shadow_sampler, spot + aside, place.z);
        }
    }
    let rim = max(abs(place.x), abs(place.y));
    return mix(1.0, sum / 9.0, 1.0 - smoothstep(0.86, 1.0, rim));
}

fn skylight(up: f32) -> vec3<f32> {
    return mix(scene.bounce.rgb, scene.sky.rgb, up * 0.5 + 0.5);
}

// A surface under the key light, the sky and what the ground throws back.
fn shaded(tint: vec3<f32>, normal: vec3<f32>, gaze: vec3<f32>, world: vec3<f32>, rough: f32, metal: f32) -> vec3<f32> {
    let sun = scene.sunward.xyz;
    let direct = scene.sun.rgb * max(dot(normal, sun), 0.0) * sunlit(world, normal);
    let around = skylight(normal.y);
    let facing = max(dot(normal, gaze), 0.0);
    let glance = pow(1.0 - facing, 5.0);
    let mirror = mix(vec3<f32>(0.04), tint, metal);
    let sheen = mirror + (vec3<f32>(1.0) - mirror) * glance;
    let tight = mix(220.0, 6.0, sqrt(rough));
    let spark = pow(max(dot(normal, normalize(sun + gaze)), 0.0), tight) * (tight + 8.0) / 25.0;
    let bounced = skylight(reflect(-gaze, normal).y) * (1.0 - rough * 0.8);
    let matte = tint * (1.0 - metal) * (around + direct);
    return matte + sheen * (direct * spark * (1.0 - rough * 0.7) + bounced * (0.25 + 0.75 * metal));
}
