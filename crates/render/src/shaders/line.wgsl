struct Line {
    @location(0) start: vec4<f32>,
    @location(1) end: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) style: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) side: f32,
    @location(1) along: f32,
    @location(2) world: vec3<f32>,
    @location(3) @interpolate(flat) color: vec4<f32>,
    @location(4) @interpolate(flat) style: vec4<f32>,
}

const NEAR: f32 = 1e-3;

@vertex
fn vertex(@builtin(vertex_index) index: u32, line: Line) -> Out {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
    );
    var out: Out;
    out.color = line.color;
    out.style = line.style;
    var first = view.project * vec4<f32>(line.start.xyz, 1.0);
    var second = view.project * vec4<f32>(line.end.xyz, 1.0);
    if first.w < NEAR && second.w < NEAR {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    if first.w < NEAR {
        first = mix(first, second, (NEAR - first.w) / (second.w - first.w));
    } else if second.w < NEAR {
        second = mix(second, first, (NEAR - second.w) / (first.w - second.w));
    }
    let head = first.xy / first.w * view.screen.xy * 0.5;
    let tail = second.xy / second.w * view.screen.xy * 0.5;
    let span = tail - head;
    let extent = length(span);
    let heading = select(vec2<f32>(1.0, 0.0), span / max(extent, 1e-6), extent > 1e-5);
    let half = line.style.x * 0.5 + 1.0;
    let corner = corners[index];
    let point = mix(first, second, corner.x);
    let push = vec2<f32>(-heading.y, heading.x) * corner.y * half;
    out.clip = vec4<f32>(point.xy + push * 2.0 / view.screen.xy * point.w, point.z, point.w);
    out.side = corner.y * half;
    out.along = mix(line.start.w, line.end.w, corner.x);
    out.world = mix(line.start.xyz, line.end.xyz, corner.x);
    if line.style.w > 0.5 {
        // A pipe: its width is a length in the world, and it is turned to face the eye.
        let run = normalize(line.end.xyz - line.start.xyz);
        let aside = normalize(cross(run, view.eye.xyz - out.world));
        out.clip = view.project * vec4<f32>(out.world + aside * corner.y * line.style.x * 0.5, 1.0);
        out.side = corner.y;
    }
    return out;
}

// A pipe is lit as a round thing; what flows in it shows as pulses. A tunnel is a pipe in dashes.
fn piped(in: Out) -> vec4<f32> {
    let round = sqrt(max(1.0 - in.side * in.side, 0.0));
    let edge = 1.0 - smoothstep(0.8, 1.0, abs(in.side));
    let phase = fract((in.along - view.eye.w * in.style.z) / max(in.style.y, 1e-4));
    var color = in.color.rgb * (0.28 + 0.72 * round);
    var alpha = in.color.a * edge;
    if in.style.w > 1.5 {
        alpha = alpha * step(0.42, phase);
    } else {
        let pulse = smoothstep(0.0, 0.08, phase) * (1.0 - smoothstep(0.22, 0.34, phase));
        color = color * (1.0 + 2.2 * pulse);
    }
    return vec4<f32>(hazed(color, in.world), alpha);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if in.style.w > 0.5 {
        return piped(in);
    }
    let half = in.style.x * 0.5;
    var alpha = in.color.a * (1.0 - smoothstep(half - 0.5, half + 0.5, abs(in.side)));
    if in.style.y > 0.0 {
        let phase = fract((in.along - view.eye.w * in.style.z) / in.style.y);
        let dash = smoothstep(0.0, 0.08, phase) * (1.0 - smoothstep(0.42, 0.5, phase));
        alpha = alpha * mix(0.3, 1.0, dash);
    }
    let far = length(in.world - view.eye.xyz);
    alpha = alpha * (1.0 - 0.75 * clamp(1.0 - exp(-far * view.screen.z), 0.0, 1.0));
    return vec4<f32>(in.color.rgb, alpha);
}
