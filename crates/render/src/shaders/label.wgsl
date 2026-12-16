struct Label {
    @location(0) corner: vec4<f32>,
    @location(1) right: vec4<f32>,
    @location(2) up: vec4<f32>,
    @location(3) window: vec4<f32>,
    @location(4) color: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) texel: vec2<f32>,
    @location(1) spot: vec2<f32>,
    @location(2) world: vec3<f32>,
    @location(3) @interpolate(flat) size: vec3<f32>,
    @location(4) @interpolate(flat) color: vec4<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, label: Label) -> Out {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let corner = corners[index];
    let size = vec2<f32>(label.corner.w, label.right.w);
    var out: Out;
    out.spot = corner * size;
    out.world = label.corner.xyz + label.right.xyz * out.spot.x + label.up.xyz * out.spot.y;
    // A hair toward the eye, so that writing is not lost in the surface it is written on.
    let lifted = out.world + (view.eye.xyz - out.world) * 0.002;
    out.clip = view.project * vec4<f32>(lifted, 1.0);
    out.texel = vec2<f32>(mix(label.window.x, label.window.z, corner.x), mix(label.window.w, label.window.y, corner.y));
    out.size = vec3<f32>(size, label.up.w);
    out.color = label.color;
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // A letter: the field is 0.5 on its edge.
    let field = textureSample(script, atlas_sampler, in.texel).r - 0.5;
    let letter = smoothstep(-0.75, 0.75, field / max(fwidth(field), 1e-5));
    // A plate: a box with round corners.
    let radius = min(max(in.size.z, 0.0), min(in.size.x, in.size.y) * 0.5);
    let reach = abs(in.spot - in.size.xy * 0.5) - (in.size.xy * 0.5 - radius);
    let away = length(max(reach, vec2<f32>(0.0))) + min(max(reach.x, reach.y), 0.0) - radius;
    let plate = 1.0 - smoothstep(-0.5, 0.5, away / max(fwidth(away), 1e-6));
    let shown = select(plate, letter, in.size.z < 0.0);
    return vec4<f32>(hazed(in.color.rgb, in.world), in.color.a * shown);
}
