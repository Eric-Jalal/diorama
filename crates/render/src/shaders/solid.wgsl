struct Corner {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) edged: f32,
}

struct Solid {
    @location(3) center: vec4<f32>,
    @location(4) size: vec4<f32>,
    @location(5) color: vec4<f32>,
    @location(6) glow: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) local: vec3<f32>,
    @location(3) @interpolate(flat) size: vec4<f32>,
    @location(4) @interpolate(flat) color: vec4<f32>,
    @location(5) @interpolate(flat) glow: vec4<f32>,
    @location(6) @interpolate(flat) gauge: vec2<f32>,
}

@vertex
fn vertex(corner: Corner, solid: Solid) -> Out {
    var out: Out;
    out.world = solid.center.xyz + corner.position * solid.size.xyz;
    out.clip = view.project * vec4<f32>(out.world, 1.0);
    out.normal = corner.normal / max(solid.size.xyz, vec3<f32>(1e-5));
    out.local = corner.position;
    out.size = vec4<f32>(solid.size.xyz, corner.edged);
    out.color = solid.color;
    out.glow = solid.glow;
    out.gauge = vec2<f32>(solid.center.w, solid.size.w);
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let normal = normalize(in.normal);
    let sun = max(dot(normal, normalize(vec3<f32>(0.35, 0.85, 0.4))), 0.0);
    let fill = max(dot(normal, normalize(vec3<f32>(-0.6, 0.2, -0.5))), 0.0);
    let light = 0.26 + 0.2 * (normal.y * 0.5 + 0.5) + 0.62 * sun + 0.14 * fill;
    var color = in.color.rgb * light;

    let face = (0.5 - abs(in.local)) * in.size.xyz;
    let edge = max(min(face.x, face.y), min(max(face.x, face.y), face.z));
    let line = (1.0 - smoothstep(0.5, 1.6, edge / max(fwidth(edge), 1e-6))) * in.size.w;

    let load = in.gauge.x;
    if load >= 0.0 && abs(normal.y) < 0.5 {
        let height = in.local.y + 0.5;
        let filled = 1.0 - smoothstep(load - 0.01, load + 0.01, height);
        let mark = 1.0 - smoothstep(0.0, 0.035, abs(height - load));
        let hot = vec3<f32>(0.85, 0.2, 0.05) * (0.3 + 0.7 * light);
        color = mix(color * 0.42, mix(color * 1.12, hot, smoothstep(0.82, 0.97, load) * 0.75), filled);
        color = color + vec3<f32>(0.1) * mark;
    }

    let beat = select(1.0, 0.55 + 0.45 * sin(view.eye.w * in.gauge.y), in.gauge.y > 0.0);
    let strength = in.glow.a * beat;
    color = color * (1.0 + 0.5 * line) + vec3<f32>(0.035) * line;
    color = mix(color, in.glow.rgb * (0.3 + 0.7 * light), 0.62 * strength);
    color = mix(color, in.glow.rgb, line * strength);

    let chosen = step(1.5, in.color.a);
    let gaze = normalize(view.eye.xyz - in.world);
    let rim = pow(1.0 - max(dot(normal, gaze), 0.0), 2.0);
    let outline = (1.0 - smoothstep(1.6, 3.4, edge / max(fwidth(edge), 1e-6))) * in.size.w;
    color = mix(color, view.accent.rgb, chosen * max(outline, rim * 0.6));
    return vec4<f32>(hazed(color, in.world), 1.0);
}
