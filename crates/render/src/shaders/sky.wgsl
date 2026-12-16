struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) spot: vec2<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Out {
    let spot = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    return Out(vec4<f32>(spot, 1.0, 1.0), spot);
}

fn lines(place: vec2<f32>, pitch: f32) -> f32 {
    let scaled = place / pitch;
    let width = fwidth(scaled);
    let near = abs(fract(scaled - 0.5) - 0.5) / max(width, vec2<f32>(1e-6));
    let strength = 1.0 - min(min(near.x, near.y), 1.0);
    return strength * (1.0 - smoothstep(0.15, 0.6, max(width.x, width.y)));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let near = view.unproject * vec4<f32>(in.spot, 0.0, 1.0);
    let far = view.unproject * vec4<f32>(in.spot, 1.0, 1.0);
    let origin = near.xyz / near.w;
    let ray = normalize(far.xyz / far.w - origin);
    let rise = clamp(ray.y * 0.5 + 0.5, 0.0, 1.0);
    var color = mix(view.deep.rgb, view.haze.rgb, exp(-abs(ray.y) * 3.5));
    color = mix(color, view.deep.rgb, smoothstep(0.55, 1.0, rise) * 0.6);
    if ray.y < -1e-4 && origin.y > 0.0 {
        let reach = -origin.y / ray.y;
        let place = origin.xz + ray.xz * reach;
        let pitch = pow(10.0, floor(log(max(view.eye.y, 0.5)) / log(10.0)));
        let grid = max(lines(place, pitch) * 0.5, lines(place, pitch * 10.0));
        let fade = exp(-reach * view.screen.z * 1.5);
        color = mix(color, view.haze.rgb * 2.6 + vec3<f32>(0.01), grid * fade * view.deep.a);
    }
    let rim = length(in.spot);
    return vec4<f32>(color * (1.0 - 0.25 * smoothstep(0.7, 1.6, rim)), 1.0);
}
