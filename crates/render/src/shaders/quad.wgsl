struct Quad {
    @location(0) anchor: vec4<f32>,
    @location(1) frame: vec4<f32>,
    @location(2) window: vec4<f32>,
    @location(3) color: vec4<f32>,
    @location(4) style: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) texel: vec2<f32>,
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) size: vec2<f32>,
    @location(3) @interpolate(flat) color: vec4<f32>,
    @location(4) @interpolate(flat) style: vec4<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, quad: Quad) -> Out {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let corner = corners[index];
    var out: Out;
    out.texel = mix(quad.window.xy, quad.window.zw, corner);
    out.local = corner * quad.frame.zw;
    out.size = quad.frame.zw;
    out.color = quad.color;
    out.style = quad.style;
    var origin = quad.anchor.xy;
    var depth = 0.0;
    if quad.anchor.w > 0.5 {
        let toward = view.eye.xyz - quad.anchor.xyz;
        let lifted = quad.anchor.xyz + normalize(toward) * min(length(toward) * 0.04 + 0.05, length(toward) * 0.5);
        let spot = view.project * vec4<f32>(quad.anchor.xyz, 1.0);
        let front = view.project * vec4<f32>(lifted, 1.0);
        if spot.w <= 1e-4 {
            out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
            return out;
        }
        origin = round((spot.xy / spot.w * vec2<f32>(0.5, -0.5) + 0.5) * view.screen.xy);
        depth = clamp(front.z / front.w, 0.0, 1.0);
    }
    let pixel = origin + quad.frame.xy + out.local;
    out.clip = vec4<f32>(pixel.x / view.screen.x * 2.0 - 1.0, 1.0 - pixel.y / view.screen.y * 2.0, depth, 1.0);
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    var alpha = in.color.a * textureSample(atlas, atlas_sampler, in.texel).r;
    let radius = min(in.style.x, min(in.size.x, in.size.y) * 0.5);
    if radius > 0.0 {
        let reach = abs(in.local - in.size * 0.5) - (in.size * 0.5 - radius);
        let away = length(max(reach, vec2<f32>(0.0))) + min(max(reach.x, reach.y), 0.0) - radius;
        alpha = alpha * (1.0 - smoothstep(-0.5, 0.5, away));
    }
    return vec4<f32>(in.color.rgb, alpha);
}
