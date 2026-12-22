struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) local: vec3<f32>,
    @location(3) along: vec2<f32>,
    @location(4) @interpolate(flat) paint: u32,
    @location(5) @interpolate(flat) color: vec4<f32>,
    @location(6) @interpolate(flat) glow: vec4<f32>,
    @location(7) @interpolate(flat) mark: vec4<f32>,
    @location(8) @interpolate(flat) state: vec2<f32>,
    @location(9) @interpolate(flat) size: vec3<f32>,
}

const METAL: u32 = 2u;
const LAMP: u32 = 3u;
const GAUGE: u32 = 4u;
const RIB: u32 = 5u;
const VENT: u32 = 6u;
const GLASS: u32 = 7u;
const FLOOR: u32 = 8u;
const PLATE: u32 = 9u;
const ACCENT: u32 = 10u;
const TRAY: u32 = 11u;
const GROUND: u32 = 12u;
const DASH: u32 = 13u;
const GLOBE: u32 = 14u;
const SHELL: u32 = 15u;
const SIGN: u32 = 16u;
const SCALED: u32 = 256u;

@vertex
fn vertex(corner: Corner, solid: Solid) -> Out {
    var out: Out;
    out.local = reach(corner, solid);
    out.world = solid.center.xyz + out.local;
    out.clip = view.project * vec4<f32>(out.world, 1.0);
    out.normal = corner.normal;
    if (corner.paint & SCALED) != 0u {
        out.normal = corner.normal / max(solid.size.xyz, vec3<f32>(1e-5));
    }
    out.along = corner.along;
    out.paint = corner.paint & 255u;
    out.color = solid.color;
    out.glow = solid.glow;
    out.mark = solid.mark;
    out.state = vec2<f32>(solid.size.w, solid.center.w);
    out.size = solid.size.xyz;
    return out;
}

// How much of a pattern of this pitch can be shown: all of it when it is wide on the screen,
// none when it would only shimmer.
fn shown(grain: f32, pitch: f32) -> f32 {
    return 1.0 - smoothstep(0.22, 0.55, grain / pitch);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    var normal = normalize(in.normal);
    let gaze = normalize(view.eye.xyz - in.world);
    let grain = fwidth(in.local);
    let ground = fwidth(in.world.xz);
    let load = in.state.x;
    let unit = in.state.y;
    let beat = select(1.0, 0.55 + 0.45 * sin(view.eye.w * in.mark.z), in.mark.z > 0.0);
    let own = in.color.rgb;
    let status = in.glow.rgb;

    var tint = own;
    var rough = 0.55;
    var metal = 0.0;
    var lamp = vec3<f32>(0.0);
    var stained = 1.0;
    switch in.paint {
        case METAL: {
            tint = vec3<f32>(0.6, 0.62, 0.65);
            rough = 0.3;
            metal = 0.9;
            stained = 0.0;
        }
        case LAMP: {
            tint = vec3<f32>(0.012);
            rough = 0.2;
            lamp = status * in.glow.a * beat * 3.6;
            stained = 0.0;
        }
        case GAUGE: {
            tint = vec3<f32>(0.01);
            rough = 0.3;
            stained = 0.0;
            if load >= 0.0 {
                let hot = mix(vec3<f32>(0.12, 0.7, 1.0), vec3<f32>(1.0, 0.22, 0.04), smoothstep(0.6, 0.95, load));
                let lit = 1.0 - step(load, in.along.x);
                lamp = hot * lit * 1.9;
                tint = mix(hot * 0.05, tint, lit);
            }
        }
        case RIB: {
            let sideways = abs(normal.x) > 0.5;
            let place = select(in.local.x, in.local.z, sideways);
            let run = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), sideways);
            let pitch = 0.105 * unit;
            let fine = shown(select(grain.x, grain.z, sideways), pitch);
            let turn = place / pitch * 6.2831853;
            normal = normalize(normal + run * sin(turn) * 0.6 * fine);
            tint = own * (1.0 - 0.16 * fine * (0.5 - 0.5 * cos(turn)));
        }
        case VENT: {
            let flat = abs(normal.y) > 0.5;
            let place = select(in.local.y, in.local.z, flat);
            let pitch = 0.085 * unit;
            let fine = shown(select(grain.y, grain.z, flat), pitch);
            let slat = step(0.5, fract(place / pitch));
            tint = mix(vec3<f32>(0.016), mix(vec3<f32>(0.004), vec3<f32>(0.032), slat), fine);
            rough = 0.45;
            stained = 0.0;
        }
        case GLASS: {
            tint = mix(vec3<f32>(0.01), own, 0.2);
            rough = 0.06;
            stained = 0.3;
        }
        case FLOOR: {
            rough = 0.7;
            stained = 0.0;
            if normal.y > 0.5 {
                let pitch = 2.0 * unit;
                let cell = in.world.xz / pitch;
                let wide = ground / pitch;
                let near = abs(fract(cell - 0.5) - 0.5) / max(wide, vec2<f32>(1e-6));
                let line = (1.0 - min(min(near.x, near.y), 1.0)) * (1.0 - smoothstep(0.15, 0.5, max(wide.x, wide.y)));
                tint = own * (1.0 - 0.4 * line);
            }
        }
        case PLATE: {
            tint = own * 0.16 + vec3<f32>(0.004);
            rough = 0.6;
            stained = 0.35;
        }
        case ACCENT: {
            let bright = mix(own / max(max(own.r, own.g), max(own.b, 1e-4)), vec3<f32>(1.0), 0.25);
            let shone = mix(bright, status, min(in.glow.a * in.mark.w, 1.0));
            tint = shone * 0.2;
            lamp = shone * 1.5;
            stained = 0.0;
        }
        case TRAY: {
            tint = own * 0.5;
            rough = 0.6;
        }
        case GROUND: {
            rough = 0.85;
            stained = 0.0;
            tint = own * 0.42;
            if normal.y > 0.5 {
                let pitch = 4.0 * unit;
                let cell = fract(in.world.xz / pitch) - 0.5;
                let fine = shown(max(ground.x, ground.y) * 6.0, pitch);
                let dot = (1.0 - smoothstep(0.035, 0.06, length(cell))) * fine;
                tint = own * (0.62 + 0.9 * dot);
            }
        }
        case DASH: {
            let bright = mix(own / max(max(own.r, own.g), max(own.b, 1e-4)), vec3<f32>(1.0), 0.25);
            let deep = in.along.y > 1.5;
            var place = select(in.local.x, in.local.z, deep);
            var across = select(grain.x, grain.z, deep);
            let pitch = 3.2 * unit;
            if in.along.y > 2.5 {
                // Round a circle: as many dashes as go round it whole, so the last meets the first.
                let count = max(round(3.1415927 * min(in.size.x, in.size.z) / pitch), 4.0);
                place = atan2(in.local.z, in.local.x) / 6.2831853 * count * pitch;
                across = max(grain.x, grain.z);
            }
            let fine = shown(across, pitch);
            let lit = mix(0.55, step(0.45, fract(place / pitch)), fine);
            tint = bright * 0.15;
            lamp = bright * 1.3 * lit;
            stained = 0.0;
        }
        case SIGN: {
            // A pale shade of the thing's own colour, a little lit so that it reads in shadow.
            tint = mix(own, vec3<f32>(1.0), 0.78);
            rough = 0.5;
            lamp = tint * 0.22;
            stained = 0.0;
        }
        case GLOBE: {
            let bright = mix(own / max(max(own.r, own.g), max(own.b, 1e-4)), vec3<f32>(1.0), 0.25);
            let across = atan2(normal.z, normal.x) / 0.5235988;
            let up = asin(clamp(normal.y, -1.0, 1.0)) / 0.5235988;
            let wide = vec2<f32>(fwidth(across), fwidth(up));
            let near = abs(fract(vec2<f32>(across, up) - 0.5) - 0.5) / max(wide, vec2<f32>(1e-5));
            let line = (1.0 - min(min(near.x, near.y), 1.0)) * (1.0 - smoothstep(0.2, 0.6, max(wide.x, wide.y)));
            tint = own * 0.22;
            rough = 0.3;
            lamp = bright * line * 1.4;
        }
        default: {
        }
    }
    let strength = in.glow.a * in.mark.w * beat * stained;
    tint = mix(tint, status, 0.5 * strength);
    lamp += status * strength * 0.22;

    var color = shaded(tint, normal, gaze, in.world, rough, metal) + lamp;
    let rim = pow(1.0 - max(dot(normal, gaze), 0.0), 2.5);
    color += scene.accent.rgb * rim * in.mark.x * 0.45;
    return vec4<f32>(hazed(color, in.world), 1.0);
}

// A shell one sees through. The film shows little face on and more at a glancing angle. On it
// is a lattice of cells, worked out from how near each corner of the pane a place is: a place
// belongs to the corner it is nearest, and the lines run where two corners are as near. On a
// ball of nearly equal triangles those cells are six-sided.
@fragment
fn glass(in: Out, @builtin(front_facing) outside: bool) -> @location(0) vec4<f32> {
    let normal = normalize(in.normal) * select(-1.0, 1.0, outside);
    let gaze = normalize(view.eye.xyz - in.world);
    let own = in.color.rgb;
    let bright = mix(own / max(max(own.r, own.g), max(own.b, 1e-4)), vec3<f32>(1.0), 0.3);
    let shone = mix(bright, in.glow.rgb, min(in.glow.a * in.mark.w, 1.0));
    let near = vec3<f32>(in.along.x, in.along.y, 1.0 - in.along.x - in.along.y);
    let most = max(near.x, max(near.y, near.z));
    let least = min(near.x, min(near.y, near.z));
    let gap = 2.0 * most + least - 1.0;
    // The lattice fades as its cells near the size of a few pixels, is fainter on the far side
    // of the shell, and fainter face on than toward the rim, where it gives the shell its form.
    let grain = max(fwidth(gap), 1e-6);
    let fine = 1.0 - smoothstep(0.05, 0.2, grain);
    let facing = abs(dot(normal, gaze));
    let strength = select(0.1, 0.4, outside) * (0.45 + 0.55 * pow(1.0 - facing, 1.5));
    let lattice = (1.0 - smoothstep(0.4, 1.4, gap / grain)) * fine * strength;
    let glance = pow(1.0 - facing, 2.5);
    let film = 0.025 + 0.17 * glance;
    let alpha = clamp(film + lattice, 0.0, 1.0);
    let color = mix(own * 0.7, shone * 1.9, lattice / max(alpha, 1e-4));
    return vec4<f32>(hazed(color, in.world), alpha);
}
