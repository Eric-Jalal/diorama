const PROBES: i32 = 12;

@fragment
fn fragment(in: Screen) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.clip.xy * 2.0);
    let here = seen(pixel);
    if here.w >= 0.999999 {
        return vec4<f32>(1.0);
    }
    let eye = view.eye.xyz;
    let range = distance(here.xyz, eye);
    let east = seen(pixel + vec2<i32>(1, 0));
    let west = seen(pixel - vec2<i32>(1, 0));
    let south = seen(pixel + vec2<i32>(0, 1));
    let north = seen(pixel - vec2<i32>(0, 1));
    let across = select(here.xyz - west.xyz, east.xyz - here.xyz, abs(east.w - here.w) < abs(west.w - here.w));
    let down = select(here.xyz - north.xyz, south.xyz - here.xyz, abs(south.w - here.w) < abs(north.w - here.w));
    var normal = normalize(cross(down, across));
    if dot(normal, eye - here.xyz) < 0.0 {
        normal = -normal;
    }
    let other = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(normal.x) > 0.8);
    let side = normalize(cross(normal, other));
    let lift = cross(normal, side);
    let radius = clamp(range * 0.055, 0.05, 8.0);
    let bounds = vec2<f32>(textureDimensions(depth_map));
    let turn = fract(52.9829189 * fract(dot(in.clip.xy, vec2<f32>(0.06711056, 0.00583715)))) * 6.2831853;
    var blocked = 0.0;
    for (var probe = 0; probe < PROBES; probe++) {
        let part = (f32(probe) + 0.5) / f32(PROBES);
        let angle = turn + f32(probe) * 2.399963;
        let toward = (side * cos(angle) + lift * sin(angle)) * sqrt(part) + normal * sqrt(1.0 - part);
        let point = here.xyz + normal * radius * 0.03 + toward * radius * mix(0.2, 1.0, part);
        let clip = view.project * vec4<f32>(point, 1.0);
        if clip.w <= 1e-5 {
            continue;
        }
        let spot = (clip.xy / clip.w * vec2<f32>(0.5, -0.5) + 0.5) * bounds;
        if spot.x < 0.0 || spot.y < 0.0 || spot.x >= bounds.x || spot.y >= bounds.y {
            continue;
        }
        let there = seen(vec2<i32>(spot));
        let reach = distance(there.xyz, eye);
        let near = smoothstep(0.0, 1.0, radius / max(abs(range - reach), 1e-4));
        blocked += select(0.0, near, reach < distance(point, eye) - radius * 0.04);
    }
    return vec4<f32>(pow(1.0 - blocked / f32(PROBES), 1.6));
}
