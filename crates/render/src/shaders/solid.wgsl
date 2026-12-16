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
    @location(7) mark: vec4<f32>,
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
    out.color = vec4<f32>(solid.color.rgb, solid.mark.x);
    out.glow = solid.glow;
    out.gauge = vec2<f32>(solid.center.w, solid.size.w);
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let normal = normalize(in.normal);
    let gaze = normalize(view.eye.xyz - in.world);

    let face = (0.5 - abs(in.local)) * in.size.xyz;
    let edge = max(min(face.x, face.y), min(max(face.x, face.y), face.z));
    let thin = edge / max(fwidth(edge), 1e-6);
    let line = (1.0 - smoothstep(0.5, 1.6, thin)) * in.size.w;

    var tint = in.color.rgb;
    var lamp = vec3<f32>(0.0);
    let load = in.gauge.x;
    if load >= 0.0 && abs(normal.y) < 0.5 {
        let height = in.local.y + 0.5;
        let filled = 1.0 - smoothstep(load - 0.01, load + 0.01, height);
        let mark = 1.0 - smoothstep(0.0, 0.035, abs(height - load));
        let hot = vec3<f32>(0.85, 0.2, 0.05);
        tint = mix(tint * 0.42, mix(tint * 1.12, hot, smoothstep(0.82, 0.97, load) * 0.75), filled);
        lamp += vec3<f32>(0.3) * mark;
    }

    let beat = select(1.0, 0.55 + 0.45 * sin(view.eye.w * in.gauge.y), in.gauge.y > 0.0);
    let strength = in.glow.a * beat;
    tint = mix(tint, in.glow.rgb, 0.55 * strength);
    lamp += in.glow.rgb * strength * (0.3 + 4.0 * line);

    var color = shaded(tint, normal, gaze, in.world, 0.55, 0.0) * (1.0 + 0.35 * line) + lamp;

    let chosen = step(0.5, in.color.a);
    let rim = pow(1.0 - max(dot(normal, gaze), 0.0), 2.0);
    let outline = (1.0 - smoothstep(1.6, 3.4, thin)) * in.size.w;
    color = mix(color, scene.accent.rgb * 1.8, chosen * max(outline, rim * 0.35));
    return vec4<f32>(hazed(color, in.world), 1.0);
}
