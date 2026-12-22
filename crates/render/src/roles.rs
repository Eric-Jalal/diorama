//! The shapes of things by what they do: a store, a queue, a secret, a person. Each is built once
//! for any size, as in `shapes`; sizes are in units, parts of the smallest side its kind declares.
//! A shape fills its box, so one whose box is far from the proportions it was drawn for is
//! stretched: a clock in a wide box is an oval.

use crate::mesh::paint::*;
use crate::mesh::{Mesh, P, Toward, Way, circle, hoop, p, ring};
use crate::shapes::strip;
use glam::Vec3;
use std::f32::consts::PI;

const LOW: P = p([-0.5; 3], [0.0; 3]);
const HIGH: P = p([0.5; 3], [0.0; 3]);
const FRONT: Vec3 = Vec3::Z;
const BACK: Vec3 = Vec3::NEG_Z;
const FLAT: [Vec3; 2] = [Vec3::ZERO; 2];

/// A low round foot, `reach` of the box wide and `tall` units high, with a lamp round its top.
fn foot(mesh: &mut Mesh, reach: f32, tall: f32) {
    let (low, high) = (hoop(24, reach, -0.5, 0.0, 0.0), hoop(24, reach, -0.5, tall - 0.035, 0.0));
    mesh.paint(TRAY | SCALED).cap(&low, false).band(&low, &high, true).cap(&high, true);
    let (under, over) = (hoop(24, reach, -0.5, tall - 0.035, -0.06), hoop(24, reach, -0.5, tall, -0.06));
    mesh.paint(LAMP | SCALED).band(&under, &over, true).cap(&over, true);
}

/// A slab for a foot, the width of the box across and `wide` of it along, `tall` units high.
fn stand(mesh: &mut Mesh, wide: f32, tall: f32) {
    mesh.paint(TRAY).bevel(p([-wide, -0.5, -0.5], [0.0; 3]), p([wide, -0.5, 0.5], [0.0, tall, 0.0]), 0.03);
}

/// A machine that stands alone: a case on feet, a plate for its name, three bays, a lamp and a
/// gauge beside them, a grille below.
pub fn server(mesh: &mut Mesh) {
    const FOOT: f32 = 0.07;
    mesh.paint(METAL);
    for x in [-1.0, 1.0] {
        mesh.slab(p([0.5 * x, -0.5, -0.5], [-x * 0.08, 0.0, 0.12]), p([0.5 * x, -0.5, 0.5], [-x * 0.24, FOOT, -0.12]));
    }
    mesh.paint(BODY).bevel(LOW.lifted(FOOT), HIGH, 0.05);
    mesh.paint(PLATE).slab(p([-0.5, 0.5, 0.5], [0.08, -0.42, 0.0]), p([0.5, 0.5, 0.5], [-0.08, -0.08, 0.014]));
    for bay in 0..3 {
        let top = -0.5 - 0.13 * bay as f32;
        mesh.paint(TRAY).slab(p([-0.5, 0.5, 0.5], [0.08, top - 0.1, 0.0]), p([0.5, 0.5, 0.5], [-0.32, top, 0.014]));
        mesh.paint(METAL)
            .slab(p([-0.5, 0.5, 0.5], [0.14, top - 0.065, 0.014]), p([-0.5, 0.5, 0.5], [0.34, top - 0.035, 0.024]));
    }
    mesh.paint(LAMP).slab(p([0.5, 0.5, 0.5], [-0.24, -0.62, 0.0]), p([0.5, 0.5, 0.5], [-0.1, -0.5, 0.02]));
    mesh.paint(GAUGE).along(1).slab(p([0.5, 0.5, 0.5], [-0.2, -0.86, 0.0]), p([0.5, 0.5, 0.5], [-0.14, -0.66, 0.014]));
    mesh.paint(VENT).slab(p([-0.5, -0.5, 0.5], [0.08, FOOT + 0.08, 0.0]), p([0.5, 0.5, 0.5], [-0.08, -0.94, 0.012]));
    mesh.paint(VENT).slab(p([-0.5, -0.5, -0.5], [0.08, FOOT + 0.08, -0.012]), p([0.5, 0.5, -0.5], [-0.08, -0.08, 0.0]));
}

/// A bolt of lightning standing on a foot.
pub fn bolt(mesh: &mut Mesh) {
    const FOOT: f32 = 0.12;
    const THICK: f32 = 0.11;
    foot(mesh, 0.5, FOOT);
    let at = |x: f32, y: f32, side: f32| p([x, y, 0.0], [0.0, FOOT * (0.5 - y), side * THICK]);
    mesh.paint(BODY | SCALED);
    for piece in [
        [(-0.02, 0.5), (0.34, 0.5), (0.1, 0.08), (-0.34, -0.08)],
        [(0.1, 0.08), (0.34, 0.08), (-0.16, -0.5), (-0.04, -0.08)],
    ] {
        mesh.hull(piece.map(|(x, y)| at(x, y, -1.0)), piece.map(|(x, y)| at(x, y, 1.0)));
    }
}

/// A clock on a foot: a round case, and on each side a face of glass, two hands, a lamp where
/// they turn.
pub fn clock(mesh: &mut Mesh) {
    const DEEP: f32 = 0.16;
    const MIDDLE: [f32; 3] = [0.0, 0.07, 0.0];
    const REACH: f32 = 0.43;
    stand(mesh, 0.3, 0.1);
    mesh.paint(METAL).slab(p([0.0, -0.5, 0.0], [-0.07, 0.1, -0.07]), p([0.0, -0.3, 0.0], [0.07, 0.0, 0.07]));
    let round =
        |reach: f32, forth: f32| circle(48, p(MIDDLE, [0.0, 0.0, forth]), [Vec3::X * reach, Vec3::Y * reach], FLAT);
    mesh.paint(BODY | SCALED).skin(&round(REACH, -DEEP), &round(REACH, DEEP), Way::Out, true);
    for side in [1.0, -1.0] {
        let forth = |sunk: f32| side * (DEEP - sunk);
        let (rim, inner, glass) =
            (round(REACH, forth(0.0)), round(REACH * 0.86, forth(0.0)), round(REACH * 0.86, forth(0.03)));
        mesh.paint(BODY | SCALED).skin(&rim, &inner, Way::To(FRONT * side), false).skin(&inner, &glass, Way::In, true);
        mesh.paint(GLASS).face(&glass, FRONT * side);
        mesh.paint(ACCENT);
        mesh.slab(p(MIDDLE, [-0.03, 0.0, forth(0.03)]), p([0.0, 0.07 + 0.3, 0.0], [0.03, 0.0, forth(0.01)]));
        mesh.slab(p(MIDDLE, [0.0, -0.03, forth(0.03)]), p([0.2 * side, 0.07, 0.0], [0.0, 0.03, forth(0.01)]));
        mesh.paint(LAMP).slab(p(MIDDLE, [-0.06, -0.06, forth(0.03)]), p(MIDDLE, [0.06, 0.06, forth(0.0)]));
        mesh.paint(METAL);
        for (x, y) in [(0.0f32, 1.0f32), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)] {
            let at = [x * REACH * 0.74, 0.07 + y * REACH * 0.74, 0.0];
            let (wide, tall) = (0.025 + 0.035 * x.abs(), 0.025 + 0.035 * y.abs());
            mesh.slab(p(at, [-wide, -tall, forth(0.03)]), p(at, [wide, tall, forth(0.015)]));
        }
    }
}

/// A dish on a mast, turned up and to the front, a lamp where it gathers.
pub fn dish(mesh: &mut Mesh) {
    foot(mesh, 0.3, 0.1);
    let (low, high) = (hoop(8, 0.05, -0.5, 0.1, 0.0), hoop(8, 0.05, 0.0, 0.0, 0.0));
    mesh.paint(METAL | SCALED).band(&low, &high, true);
    let (axis, aside) = (Vec3::new(0.0, 0.55, 0.835), Vec3::new(0.0, 0.835, -0.55));
    let hub = Vec3::new(0.0, 0.02, 0.0);
    let bowl = |step: usize| {
        let part = step as f32 / 4.0;
        let middle = P { anchor: hub + axis * 0.21 * part * part, offset: Vec3::ZERO };
        let reach = 0.05 + 0.38 * part;
        circle(32, middle, [Vec3::X * reach, aside * reach], FLAT)
    };
    let rings: Vec<Vec<P>> = (0..=4).map(bowl).collect();
    for (paint, toward) in [(BODY, -axis), (TRAY, axis)] {
        mesh.paint(paint | SCALED).face(&rings[0], toward);
        for pair in rings.windows(2) {
            mesh.skin(&pair[0], &pair[1], Way::To(toward), true);
        }
    }
    let focus = hub + axis * 0.4;
    let point = |anchor: Vec3| P { anchor, offset: Vec3::ZERO };
    mesh.paint(METAL).rod(point(hub), point(focus), 0.035, 8);
    mesh.paint(LAMP | SCALED).orb(focus, 0.065);
}

/// A shield on a foot: a field inside its border, a bar of light across it.
pub fn shield(mesh: &mut Mesh) {
    const FOOT: f32 = 0.1;
    const THICK: f32 = 0.09;
    const EDGE: [(f32, f32); 9] = [
        (-0.42, 0.5),
        (0.42, 0.5),
        (0.42, 0.1),
        (0.36, -0.1),
        (0.22, -0.3),
        (0.0, -0.44),
        (-0.22, -0.3),
        (-0.36, -0.1),
        (-0.42, 0.1),
    ];
    stand(mesh, 0.3, FOOT);
    let outline = |scale: f32, forth: f32| -> Vec<P> {
        let at = |&(x, y): &(f32, f32)| {
            let (x, y) = (x * scale, 0.1 + (y - 0.1) * scale);
            p([x, y, 0.0], [0.0, FOOT * (0.5 - y), forth])
        };
        EDGE.iter().map(at).collect()
    };
    let (back, front) = (outline(1.0, -THICK), outline(1.0, THICK));
    mesh.paint(BODY | SCALED).skin(&back, &front, Way::Out, false).face(&back, BACK).face(&front, FRONT);
    mesh.paint(TRAY).face(&outline(0.78, THICK + 0.012), FRONT).face(&outline(0.78, -THICK - 0.012), BACK);
    mesh.paint(LAMP);
    mesh.slab(p([-0.3, 0.1, 0.0], [0.0, -0.05, THICK + 0.012]), p([0.3, 0.1, 0.0], [0.0, 0.13, THICK + 0.03]));
    mesh.slab(p([-0.3, 0.1, 0.0], [0.0, -0.05, -THICK - 0.03]), p([0.3, 0.1, 0.0], [0.0, 0.13, -THICK - 0.012]));
}

/// A chip lying flat: a dark package with pins on four sides, and on it a lid in its own colour
/// that carries a lamp at one corner and a gauge along the front.
pub fn chip(mesh: &mut Mesh) {
    const PIN: f32 = 0.14;
    const LID: f32 = 0.18;
    mesh.paint(PLATE).bevel(p([-0.5, -0.5, -0.5], [PIN, 0.08, PIN]), p([0.5, 0.5, 0.5], [-PIN, -0.1, -PIN]), 0.04);
    let inset = PIN + LID;
    mesh.paint(BODY).bevel(p([-0.5, 0.5, -0.5], [inset, -0.1, inset]), p([0.5, 0.5, 0.5], [-inset, 0.0, -inset]), 0.03);
    mesh.paint(LAMP).slab(p([-0.34, 0.5, 0.2], [0.0; 3]), p([-0.2, 0.5, 0.34], [0.0, 0.014, 0.0]));
    mesh.paint(GAUGE).along(0).slab(p([-0.14, 0.5, 0.24], [0.0; 3]), p([0.34, 0.5, 0.31], [0.0, 0.012, 0.0]));
    mesh.paint(METAL);
    for pin in 0..5 {
        let at = -0.32 + 0.16 * pin as f32;
        for side in [-1.0, 1.0] {
            let reach = side * (PIN + 0.02);
            mesh.slab(p([at, -0.5, 0.5 * side], [-0.04, 0.0, -reach]), p([at, -0.5, 0.5 * side], [0.04, 0.14, 0.0]));
            mesh.slab(p([0.5 * side, -0.5, at], [-reach, 0.0, -0.04]), p([0.5 * side, -0.5, at], [0.0, 0.14, 0.04]));
        }
    }
}

/// A pail: wider at the top, a lip of metal, a band of light, a handle over it.
pub fn bucket(mesh: &mut Mesh) {
    const RIM: f32 = 0.18;
    let (foot, top) = (hoop(32, 0.36, -0.5, 0.0, 0.0), hoop(32, 0.5, RIM, 0.0, -0.03));
    mesh.paint(BODY | SCALED).cap(&foot, false).skin(&foot, &top, Way::Out, true);
    let lip = [
        hoop(32, 0.5, RIM, -0.03, 0.0),
        hoop(32, 0.5, RIM, 0.08, 0.0),
        hoop(32, 0.5, RIM, 0.08, -0.09),
        hoop(32, 0.5, RIM, -0.14, -0.09),
    ];
    mesh.paint(METAL | SCALED)
        .cap(&lip[0], false)
        .band(&lip[0], &lip[1], true)
        .span(&lip[1], &lip[2], Toward::Up)
        .span(&lip[2], &lip[3], Toward::In);
    mesh.paint(GLASS | SCALED).cap(&lip[3], true);
    let band = [hoop(32, 0.428, -0.17, 0.0, 0.018), hoop(32, 0.449, -0.07, 0.0, 0.018)];
    mesh.paint(LAMP | SCALED).skin(&band[0], &band[1], Way::Out, true);
    let handle = |step: usize| {
        let (sin, cos) = (PI * step as f32 / 14.0).sin_cos();
        p([0.47 * cos, RIM + (0.5 - RIM) * sin, 0.0], [0.0, 0.04 - 0.09 * sin, 0.0])
    };
    mesh.paint(METAL).pipe(&(0..=14).map(handle).collect::<Vec<P>>(), 0.035, 8);
}

/// A drive standing on its edge: a platter on its face, a plate for its name, a gauge that says
/// how full it is.
pub fn disk(mesh: &mut Mesh) {
    mesh.paint(BODY).bevel(LOW, HIGH, 0.05);
    for side in [1.0, -1.0] {
        let round = |reach: f32, proud: f32| {
            let middle = p([0.0, 0.14, 0.5 * side], [0.0, 0.0, side * proud]);
            circle(40, middle, [Vec3::X * 0.36 * reach, Vec3::Y * 0.3 * reach], FLAT)
        };
        mesh.paint(ACCENT).face(&round(1.0, 0.008), FRONT * side);
        mesh.paint(METAL).face(&round(0.9, 0.016), FRONT * side);
        mesh.paint(TRAY).face(&round(0.24, 0.024), FRONT * side);
        // A point of the face seen from `side`: `x` is -1 at its left and 1 at its right.
        let at = |x: f32, y: f32, inset: f32, lift: f32, proud: f32| {
            p([0.5 * x * side, y, 0.5 * side], [-x * side * inset, lift, side * proud])
        };
        mesh.paint(PLATE).slab(at(-1.0, -0.5, 0.08, 0.08, 0.0), at(1.0, -0.5, 0.08, 0.62, 0.012));
        mesh.paint(GAUGE).along(0).slab(at(-1.0, -0.5, 0.08, 0.66, 0.0), at(1.0, -0.5, 0.08, 0.74, 0.014));
        mesh.paint(LAMP).slab(at(1.0, 0.5, 0.2, -0.2, 0.0), at(1.0, 0.5, 0.08, -0.08, 0.02));
    }
}

/// A silo: a ribbed wall on a base, a roof that comes to a point, a lamp under the eave, a
/// glass up its front that says how full it is.
pub fn silo(mesh: &mut Mesh) {
    const ROOF: f32 = 0.55;
    let base = [ring(32, -0.5, 0.0, 0.0), ring(32, -0.5, 0.12, 0.0)];
    mesh.paint(TRAY | SCALED).cap(&base[0], false).band(&base[0], &base[1], true).cap(&base[1], true);
    let wall = [ring(32, -0.5, 0.12, -0.05), ring(32, 0.5, -ROOF, -0.05)];
    mesh.paint(RIB | SCALED).band(&wall[0], &wall[1], true);
    let roof = [ring(32, 0.5, -ROOF, 0.0), hoop(32, 0.1, 0.5, -0.05, 0.0)];
    mesh.paint(METAL | SCALED).cap(&roof[0], false).skin(&roof[0], &roof[1], Way::Out, true).cap(&roof[1], true);
    let lamp = [ring(32, 0.5, -ROOF - 0.14, -0.035), ring(32, 0.5, -ROOF - 0.05, -0.035)];
    mesh.paint(LAMP | SCALED).band(&lamp[0], &lamp[1], true);
    mesh.paint(GAUGE)
        .along(1)
        .slab(p([0.0, -0.5, 0.5], [-0.07, 0.22, -0.08]), p([0.0, 0.5, 0.5], [0.07, -ROOF - 0.22, -0.03]));
}

/// A belt on legs with three parcels in line on it, a roller at each end, a gauge along its
/// side that says how much waits.
pub fn belt(mesh: &mut Mesh) {
    const BED: f32 = 0.2;
    mesh.paint(METAL);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (foot, head) = ([-x * 0.14, 0.0, -z * 0.1], [-x * 0.24, -BED, -z * 0.2]);
        mesh.slab(p([0.5 * x, -0.5, 0.5 * z], foot), p([0.5 * x, 0.0, 0.5 * z], head));
    }
    for x in [-0.5, 0.5] {
        mesh.rod(p([x, 0.0, -0.5], [0.0, -BED / 2.0, 0.08]), p([x, 0.0, 0.5], [0.0, -BED / 2.0, -0.08]), BED / 2.0, 12);
    }
    mesh.paint(TRAY).slab(p([-0.5, 0.0, -0.5], [0.0, -BED, 0.06]), p([0.5, 0.0, 0.5], [0.0, -0.02, -0.06]));
    mesh.paint(VENT).slab(p([-0.5, 0.0, -0.5], [0.0, -0.02, 0.12]), p([0.5, 0.0, 0.5], [0.0, 0.0, -0.12]));
    mesh.paint(BODY);
    for (x, tall) in [(-0.3, 0.5), (0.0, 0.36), (0.3, 0.44)] {
        mesh.bevel(p([x - 0.08, 0.0, -0.26], [0.0; 3]), p([x + 0.08, tall, 0.26], [0.0; 3]), 0.03);
    }
    mesh.paint(GAUGE)
        .along(0)
        .slab(p([-0.5, 0.0, 0.5], [0.1, -BED + 0.05, -0.06]), p([0.5, 0.0, 0.5], [-0.32, -0.06, -0.045]));
    mesh.paint(LAMP).slab(p([0.5, 0.0, 0.5], [-0.25, -BED + 0.05, -0.06]), p([0.5, 0.0, 0.5], [-0.1, -0.06, -0.04]));
}

/// A mast on a foot, rings of light round its top that widen downward, a lamp at its tip.
pub fn mast(mesh: &mut Mesh) {
    foot(mesh, 0.3, 0.1);
    let (low, high) = (hoop(4, 0.11, -0.5, 0.1, 0.0), hoop(4, 0.03, 0.44, 0.0, 0.0));
    mesh.paint(BODY | SCALED).band(&low, &high, false);
    for (reach, height) in [(0.24, 0.38), (0.37, 0.26), (0.5, 0.14)] {
        strip(mesh, ACCENT, (height, 0.0), 0.04, (reach, 0.0), 0.05);
    }
    mesh.paint(LAMP | SCALED).orb(Vec3::new(0.0, 0.44, 0.0), 0.06);
}

/// Shelves between four posts, with ribbed boxes on them, under a head that carries the name.
pub fn shelf(mesh: &mut Mesh) {
    const POST: f32 = 0.06;
    const HEAD: f32 = 0.36;
    mesh.paint(BODY);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        mesh.slab(p([0.5 * x, -0.5, 0.5 * z], [0.0; 3]), p([0.5 * x, 0.5, 0.5 * z], [-x * POST, -HEAD, -z * POST]));
    }
    mesh.bevel(p([-0.5, 0.5, -0.5], [0.0, -HEAD, 0.0]), HIGH, 0.03);
    mesh.paint(TRAY).slab(p([-0.5, -0.5, -0.5], [POST, 0.0, 0.0]), p([0.5, 0.5, -0.5], [-POST, -HEAD, 0.03]));
    for level in [-0.5, -0.2, 0.1] {
        mesh.slab(p([-0.5, level, -0.5], [0.0; 3]), p([0.5, level, 0.5], [0.0, 0.05, 0.0]));
    }
    mesh.paint(RIB);
    for (level, x) in [(-0.5, -0.3), (-0.5, 0.0), (-0.5, 0.3), (-0.2, -0.3), (-0.2, 0.3), (0.1, -0.3), (0.1, 0.0)] {
        mesh.bevel(p([x - 0.11, level, -0.3], [0.0, 0.05, 0.0]), p([x + 0.11, level + 0.2, 0.3], [0.0; 3]), 0.02);
    }
    for side in [1.0, -1.0] {
        let at = |x: f32, inset: f32, down: f32, proud: f32| {
            p([0.5 * x * side, 0.5, 0.5 * side], [-x * side * inset, down, side * proud])
        };
        mesh.paint(PLATE).slab(at(-1.0, 0.06, -HEAD + 0.05, 0.0), at(1.0, 0.06, -0.05, 0.012));
        mesh.paint(LAMP).slab(at(-1.0, 0.1, -HEAD + 0.11, 0.012), at(-1.0, 0.22, -0.11, 0.026));
    }
}

/// A padlock: a body, a shackle of metal over it, a keyhole that is its lamp.
pub fn lock(mesh: &mut Mesh) {
    const TOP: f32 = 0.06;
    mesh.paint(BODY).bevel(LOW, p([0.5, TOP, 0.5], [0.0; 3]), 0.07);
    let mut path = vec![p([-0.27, TOP, 0.0], [0.0, -0.05, 0.0])];
    for step in 0..=12 {
        let (sin, cos) = (PI * step as f32 / 12.0).sin_cos();
        path.push(p([-0.27 * cos, 0.2 + 0.3 * sin, 0.0], [0.0, -0.12 * sin, 0.0]));
    }
    path.push(p([0.27, TOP, 0.0], [0.0, -0.05, 0.0]));
    mesh.paint(METAL).pipe(&path, 0.11, 12);
    mesh.paint(LAMP);
    for side in [1.0, -1.0] {
        let hole = p([0.0, -0.18, 0.5 * side], [0.0, 0.0, 0.02 * side]);
        mesh.face(&circle(16, hole, FLAT, [Vec3::X * 0.11, Vec3::Y * 0.11]), FRONT * side);
        mesh.slab(
            p([0.0, -0.18, 0.5 * side], [-0.045, -0.26, 0.0]),
            p([0.0, -0.18, 0.5 * side], [0.045, 0.0, 0.02 * side]),
        );
    }
}

/// A sheet of writing on a foot: a corner turned down, a plate for its name, lines under it.
/// Its back is written like its front.
pub fn sheet(mesh: &mut Mesh) {
    const FOOT: f32 = 0.12;
    const HALF: f32 = 0.1;
    stand(mesh, 0.5, FOOT);
    mesh.paint(BODY).bevel(p([-0.5, -0.5, 0.0], [0.1, FOOT, -HALF]), p([0.5, 0.5, 0.0], [-0.1, 0.0, HALF]), 0.02);
    for side in [1.0, -1.0] {
        // A point of the face seen from `side`: `x` is -1 at its left and 1 at its right.
        let at = |x: f32, inset: f32, down: f32, proud: f32| {
            p([0.5 * x * side, 0.5, 0.0], [-x * side * inset, down, side * (HALF + proud)])
        };
        mesh.paint(TRAY).slab(at(1.0, 0.52, -0.42, 0.0), at(1.0, 0.1, 0.0, 0.014));
        mesh.paint(LAMP).slab(at(-1.0, 0.24, -0.42, 0.0), at(-1.0, 0.7, -0.2, 0.016));
        mesh.paint(PLATE).slab(at(-1.0, 0.22, -1.95, 0.0), at(1.0, 0.22, -0.55, 0.012));
        mesh.paint(TRAY);
        for (line, short) in [0.0, 1.3, 0.0, 2.0].into_iter().enumerate() {
            let top = -2.3 - 0.5 * line as f32;
            mesh.slab(at(-1.0, 0.24, top - 0.14, 0.0), at(1.0, 0.24 + short, top, 0.012));
        }
    }
}

/// A badge on a foot: a clip at its top, a face behind glass, a lamp and two lines beside it, a
/// plate for its name below. Its back is the same.
pub fn badge(mesh: &mut Mesh) {
    const FOOT: f32 = 0.12;
    const HALF: f32 = 0.1;
    stand(mesh, 0.5, FOOT);
    mesh.paint(BODY).bevel(p([-0.5, -0.5, 0.0], [0.1, FOOT, -HALF]), p([0.5, 0.5, 0.0], [-0.1, -0.14, HALF]), 0.05);
    mesh.paint(METAL)
        .slab(p([0.0, 0.5, 0.0], [-0.32, -0.3, -HALF - 0.03]), p([0.0, 0.5, 0.0], [0.32, 0.0, HALF + 0.03]));
    for side in [1.0, -1.0] {
        let at = |x: f32, inset: f32, down: f32, proud: f32| {
            p([0.5 * x * side, 0.5, 0.0], [-x * side * inset, down, side * (HALF + proud)])
        };
        mesh.paint(GLASS).slab(at(-1.0, 0.24, -1.9, 0.0), at(-1.0, 1.34, -0.5, 0.012));
        let head = circle(16, at(-1.0, 0.79, -0.98, 0.02), FLAT, [Vec3::X * 0.24, Vec3::Y * 0.24]);
        let chest = at(-1.0, 0.79, -1.86, 0.02);
        let shoulder = |step: usize| {
            let (sin, cos) = (PI * step as f32 / 10.0).sin_cos();
            P { offset: chest.offset + Vec3::new(cos * 0.42, sin * 0.52, 0.0), ..chest }
        };
        let shoulders: Vec<P> = (0..=10).map(shoulder).collect();
        mesh.paint(ACCENT).face(&head, FRONT * side).face(&shoulders, FRONT * side);
        mesh.paint(LAMP).slab(at(1.0, 0.7, -0.8, 0.0), at(1.0, 0.24, -0.5, 0.016));
        mesh.paint(TRAY);
        for line in 0..2 {
            let top = -1.15 - 0.4 * line as f32;
            mesh.slab(at(-1.0, 1.5, top - 0.14, 0.0), at(1.0, 0.24, top, 0.012));
        }
        let low = p([-0.5 * side, -0.5, 0.0], [side * 0.22, FOOT + 0.2, side * HALF]);
        mesh.paint(PLATE).slab(low, at(1.0, 0.22, -2.15, 0.012));
    }
}

/// A pawn: a round foot, a body that narrows, a collar that is its lamp, a head.
pub fn pawn(mesh: &mut Mesh) {
    let foot = [hoop(24, 0.5, -0.5, 0.0, 0.0), hoop(24, 0.5, -0.5, 0.1, 0.0), hoop(24, 0.4, -0.5, 0.2, 0.0)];
    mesh.paint(TRAY | SCALED).cap(&foot[0], false).band(&foot[0], &foot[1], true).skin(
        &foot[1],
        &foot[2],
        Way::Out,
        true,
    );
    let body = [hoop(24, 0.34, -0.5, 0.2, 0.0), hoop(24, 0.2, -0.1, 0.0, 0.0), hoop(24, 0.13, 0.14, 0.0, 0.0)];
    mesh.paint(BODY | SCALED)
        .skin(&foot[2], &body[0], Way::To(Vec3::Y), false)
        .skin(&body[0], &body[1], Way::Out, true)
        .skin(&body[1], &body[2], Way::Out, true);
    let collar = [hoop(24, 0.27, 0.14, -0.04, 0.0), hoop(24, 0.27, 0.14, 0.05, 0.0)];
    mesh.paint(LAMP | SCALED).cap(&collar[0], false).band(&collar[0], &collar[1], true).cap(&collar[1], true);
    mesh.paint(BODY | SCALED).orb(Vec3::new(0.0, 0.32, 0.0), 0.18);
}

/// A gauge on a foot: half a round case, and on each side a face of glass, an arc of light, a
/// needle that is its lamp, and along the foot a bar that fills with its load.
pub fn dial(mesh: &mut Mesh) {
    const FOOT: f32 = 0.14;
    const DEEP: f32 = 0.13;
    const TURN: f32 = 1.05;
    stand(mesh, 0.5, FOOT);
    // A point of the face: `reach` of the way out from where the needle turns, `turn` round from
    // the right, `forth` units to the front.
    let at = |reach: f32, turn: f32, forth: f32| {
        let (sin, cos) = turn.sin_cos();
        let up = 0.97 * reach * sin;
        p([0.47 * reach * cos, -0.5 + up, 0.0], [0.0, FOOT * (1.0 - up), forth])
    };
    let arc =
        |reach: f32, forth: f32| -> Vec<P> { (0..=24).map(|step| at(reach, PI * step as f32 / 24.0, forth)).collect() };
    let (back, front) = (arc(1.0, -DEEP), arc(1.0, DEEP));
    mesh.paint(BODY | SCALED).skin(&back, &front, Way::Out, false).face(&back, BACK).face(&front, FRONT);
    for side in [1.0, -1.0] {
        let forth = |proud: f32| side * (DEEP + proud);
        mesh.paint(GLASS).face(&arc(0.88, forth(0.012)), FRONT * side);
        mesh.paint(ACCENT).ribbon(&arc(0.8, forth(0.022)), &arc(0.69, forth(0.022)), Way::To(FRONT * side), false);
        // From behind the needle points the same way for the eye, so the other way in the box.
        let turn = if side > 0.0 { TURN } else { PI - TURN };
        let across = Vec3::new(-turn.sin(), turn.cos(), 0.0) * 0.04;
        let needle = |forth: f32| {
            let (hub, tip) = (at(0.0, turn, forth), at(0.74, turn, forth));
            let moved = |point: P, by: Vec3| P { offset: point.offset + by, ..point };
            [moved(hub, -across), moved(hub, across), moved(tip, across * 0.35), moved(tip, -across * 0.35)]
        };
        mesh.paint(LAMP).hull(needle(forth(0.03)), needle(forth(0.05)));
        let hub = circle(16, at(0.0, 0.0, forth(0.055)), FLAT, [Vec3::X * 0.1, Vec3::Y * 0.1]);
        mesh.paint(METAL).face(&hub, FRONT * side);
        let foot = |x: f32, lift: f32, proud: f32| {
            p([0.5 * x * side, -0.5, 0.5 * side], [-x * side * 0.1, lift, side * proud])
        };
        mesh.paint(GAUGE).along(0).slab(foot(-1.0, 0.04, 0.0), foot(1.0, FOOT - 0.04, 0.014));
    }
}

/// A drawing board on four legs, leaning to the front, with a plan drawn on its sheet in light
/// and a lamp along its lower edge.
pub fn plan(mesh: &mut Mesh) {
    const THICK: f32 = 0.08;
    const TOP: f32 = -0.02;
    // A point of the board: `x` across the box, `back` from its front edge (0) to its back edge
    // (1), `lift` units over its top.
    let on = |x: f32, back: f32, lift: f32| p([x, -0.05 + 0.55 * back, 0.5 - back], [0.0, TOP + lift, 0.0]);
    let mut lay = |paint: u32, x: [f32; 2], back: [f32; 2], lift: [f32; 2]| {
        let ring = |lift: f32| {
            [on(x[0], back[0], lift), on(x[1], back[0], lift), on(x[1], back[1], lift), on(x[0], back[1], lift)]
        };
        mesh.paint(paint | SCALED).hull(ring(lift[0]), ring(lift[1]));
    };
    lay(TRAY, [-0.5, 0.5], [0.0, 1.0], [-THICK, 0.0]);
    lay(BODY, [-0.42, 0.42], [0.1, 0.92], [0.0, 0.015]);
    for (x, back) in [
        ([-0.3, 0.3], [0.24, 0.265]),
        ([-0.3, 0.3], [0.775, 0.8]),
        ([-0.3, -0.285], [0.24, 0.8]),
        ([0.285, 0.3], [0.24, 0.8]),
        ([-0.03, -0.015], [0.24, 0.56]),
        ([-0.03, 0.3], [0.545, 0.57]),
    ] {
        lay(ACCENT, x, back, [0.015, 0.03]);
    }
    mesh.paint(LAMP).slab(p([-0.5, -0.05, 0.5], [0.1, TOP, -0.07]), p([0.5, -0.05, 0.5], [-0.1, TOP + 0.09, 0.0]));
    mesh.paint(METAL);
    for x in [-1.0, 1.0] {
        mesh.slab(
            p([0.5 * x, -0.5, 0.5], [-x * 0.08, 0.0, -0.08]),
            p([0.5 * x, -0.05, 0.5], [-x * 0.18, TOP - THICK, -0.18]),
        );
        mesh.slab(
            p([0.5 * x, -0.5, -0.5], [-x * 0.08, 0.0, 0.08]),
            p([0.5 * x, 0.5, -0.5], [-x * 0.18, TOP - THICK - 0.3, 0.18]),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Build = fn(&mut Mesh);

    const ALL: [(&str, Build); 18] = [
        ("server", server),
        ("bolt", bolt),
        ("clock", clock),
        ("dish", dish),
        ("shield", shield),
        ("chip", chip),
        ("bucket", bucket),
        ("disk", disk),
        ("silo", silo),
        ("belt", belt),
        ("mast", mast),
        ("shelf", shelf),
        ("lock", lock),
        ("sheet", sheet),
        ("badge", badge),
        ("pawn", pawn),
        ("dial", dial),
        ("plan", plan),
    ];

    fn painted(build: Build, paint: u32) -> Vec<crate::mesh::Vertex> {
        let mut mesh = Mesh::default();
        build(&mut mesh);
        mesh.vertices.into_iter().filter(|vertex| vertex.paint & 255 == paint).collect()
    }

    #[test]
    fn every_one_has_a_lamp_for_its_status_and_its_own_colour() {
        for (name, build) in ALL {
            assert!(!painted(build, LAMP).is_empty(), "{name} has no lamp");
            let own = [BODY, RIB, ACCENT].iter().map(|paint| painted(build, *paint).len()).sum::<usize>();
            assert!(own > 0, "{name} shows none of its own colour");
        }
    }

    #[test]
    fn what_fills_has_a_gauge_and_what_does_not_has_none() {
        let filled = ["server", "chip", "disk", "silo", "belt", "dial"];
        for (name, build) in ALL {
            assert_eq!(!painted(build, GAUGE).is_empty(), filled.contains(&name), "{name}");
        }
        let run = |build: Build, axis: usize| {
            let gauge = painted(build, GAUGE);
            let size = Vec3::new(3.0, 2.0, 1.5);
            let ends = |full: f32| {
                let at = gauge.iter().filter(|vertex| vertex.along[0] == full).map(|vertex| vertex.at(size, 0.5)[axis]);
                at.fold(f32::MAX, f32::min)
            };
            ends(1.0) - ends(0.0)
        };
        assert!(run(silo, 1) > 0.5 && run(server, 1) > 0.05, "a store fills upward");
        assert!(run(belt, 0) > 1.0 && run(chip, 0) > 0.5, "a queue fills along its length");
    }

    #[test]
    fn what_stands_on_edge_reads_the_same_from_behind() {
        for (name, build) in
            [("clock", clock as Build), ("disk", disk), ("sheet", sheet), ("badge", badge), ("dial", dial)]
        {
            for paint in [LAMP, PLATE, GLASS, ACCENT, GAUGE] {
                let faces = painted(build, paint);
                let toward = |way: f32| faces.iter().filter(|vertex| vertex.normal[2] * way > 0.9).count();
                assert_eq!(toward(1.0), toward(-1.0), "{name}: paint {paint} differs front and back");
            }
        }
    }
}
