struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) spot: vec2<f32>,
}

struct Drawn {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Out {
    let spot = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    return Out(vec4<f32>(spot, 1.0, 1.0), spot);
}

fn ruled(place: vec2<f32>, pitch: f32) -> f32 {
    let scaled = place / pitch;
    let width = fwidth(scaled);
    let near = abs(fract(scaled - 0.5) - 0.5) / max(width, vec2<f32>(1e-6));
    let strength = 1.0 - min(min(near.x, near.y), 1.0);
    return strength * (1.0 - smoothstep(0.15, 0.6, max(width.x, width.y)));
}

@fragment
fn fragment(in: Out) -> Drawn {
    let near = view.unproject * vec4<f32>(in.spot, 0.0, 1.0);
    let far = view.unproject * vec4<f32>(in.spot, 1.0, 1.0);
    let origin = near.xyz / near.w;
    let ray = normalize(far.xyz / far.w - origin);
    let glow = exp(-abs(ray.y) * 5.0);
    var color = mix(scene.zenith.rgb, scene.horizon.rgb, glow);
    var depth = 1.0;
    if ray.y < -1e-4 && origin.y > 0.0 {
        let reach = -origin.y / ray.y;
        let place = origin + ray * reach;
        let pitch = pow(10.0, floor(log(max(view.eye.y, 0.5)) / log(10.0)));
        let rule = max(ruled(place.xz, pitch) * 0.45, ruled(place.xz, pitch * 10.0));
        let floor_tint = scene.ground.rgb * (1.0 + 2.2 * rule * scene.horizon.a);
        let lit = shaded(floor_tint, vec3<f32>(0.0, 1.0, 0.0), -ray, place, 0.92, 0.0);
        color = hazed(lit, place);
        let seen = view.project * vec4<f32>(place, 1.0);
        depth = clamp(seen.z / seen.w, 0.0, 1.0);
    }
    return Drawn(vec4<f32>(color, 1.0), depth);
}
