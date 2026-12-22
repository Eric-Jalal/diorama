//! The shapes of things by what they do: a store, a queue, a secret, a person. Each is a token:
//! a low tile in its own colour with a sign drawn on its top, round if it holds data and square
//! if it does not. Sizes are in units, as in `shapes`: parts of the smallest side a kind
//! declares, which for a token is its height.

use crate::mesh::paint::*;
use crate::mesh::{Mesh, P, Toward, circle, p, ring, rounded};
use glam::Vec3;
use std::f32::consts::PI;

const LOW: P = p([-0.5; 3], [0.0; 3]);
const HIGH: P = p([0.5; 3], [0.0; 3]);
const FLAT: [Vec3; 2] = [Vec3::ZERO; 2];

/// How round the corners of a square token are, how tall its dark foot is and how tall the
/// band of lamp over it, in units.
const CORNER: f32 = 0.6;
const FOOT: f32 = 0.3;
const BAND: f32 = 0.2;

/// A square token: a low tile with round corners. Its foot is dark, a band of lamp runs all
/// round it over the foot, and the rest is its own colour with a cut edge at the top.
fn tile(mesh: &mut Mesh) {
    let edge = |anchor: f32, lift: f32, inset: f32| rounded(anchor, lift, inset, CORNER);
    let (low, foot) = (edge(-0.5, 0.0, 0.04), edge(-0.5, FOOT, 0.0));
    mesh.paint(TRAY).cap(&low, false).band(&low, &foot, false);
    let (under, over) = (edge(-0.5, FOOT, 0.05), edge(-0.5, FOOT + BAND, 0.05));
    mesh.paint(TRAY).span(&foot, &under, Toward::Up);
    mesh.paint(LAMP).band(&under, &over, false);
    let (side, cut, top) = (edge(-0.5, FOOT + BAND, 0.0), edge(0.5, -0.07, 0.0), edge(0.5, 0.0, 0.07));
    let down = Vec3::NEG_Y;
    mesh.paint(BODY).skin(&side, &over, down, false).band(&side, &cut, false).band(&cut, &top, false).cap(&top, true);
}

/// A round token: the same, on a circle. What holds data is round.
fn disc(mesh: &mut Mesh) {
    let edge = |anchor: f32, lift: f32, out: f32| ring(48, anchor, lift, out);
    let (low, foot) = (edge(-0.5, 0.0, -0.04), edge(-0.5, FOOT, 0.0));
    mesh.paint(TRAY | SCALED).cap(&low, false).band(&low, &foot, true);
    let (under, over) = (edge(-0.5, FOOT, -0.05), edge(-0.5, FOOT + BAND, -0.05));
    mesh.paint(TRAY | SCALED).span(&foot, &under, Toward::Up);
    mesh.paint(LAMP | SCALED).band(&under, &over, true);
    let (side, cut, top) = (edge(-0.5, FOOT + BAND, 0.0), edge(0.5, -0.07, 0.0), edge(0.5, 0.0, -0.07));
    let down = Vec3::NEG_Y;
    mesh.paint(BODY | SCALED)
        .skin(&side, &over, down, false)
        .band(&side, &cut, true)
        .band(&cut, &top, false)
        .cap(&top, true);
}

/// A bar on the top of a token, along its front, that fills with its load.
fn fill(mesh: &mut Mesh) {
    mesh.paint(GAUGE).along(0).slab(p([-0.25, 0.5, 0.31], [0.0; 3]), p([0.25, 0.5, 0.38], [0.0, 0.014, 0.0]));
}

/// The pen that draws the sign on the top of a token. A place is given as parts of the top:
/// to the right of its middle, and up, which is away from one who stands before the token.
struct Pen<'a> {
    mesh: &'a mut Mesh,
}

/// How wide a stroke of a sign is, as a part of the token.
const STROKE: f32 = 0.055;

impl Pen<'_> {
    fn on(mesh: &mut Mesh) -> Pen<'_> {
        mesh.paint(SIGN);
        Pen { mesh }
    }

    fn at(place: [f32; 2]) -> P {
        p([place[0], 0.5, -place[1]], [0.0, 0.014, 0.0])
    }

    /// A filled area between corners that bulge all round.
    fn area(&mut self, corners: &[[f32; 2]]) -> &mut Self {
        let ring: Vec<P> = corners.iter().map(|corner| Pen::at(*corner)).collect();
        self.mesh.face(&ring, Vec3::Y);
        self
    }

    /// A filled upright rectangle about a middle.
    fn block(&mut self, middle: [f32; 2], wide: f32, tall: f32) -> &mut Self {
        let (x, y, w, t) = (middle[0], middle[1], wide / 2.0, tall / 2.0);
        self.area(&[[x - w, y - t], [x + w, y - t], [x + w, y + t], [x - w, y + t]])
    }

    /// A stroke from one place to another.
    fn stroke(&mut self, from: [f32; 2], to: [f32; 2], wide: f32) -> &mut Self {
        let along = glam::Vec2::from(to) - glam::Vec2::from(from);
        let across = along.perp().normalize() * wide / 2.0;
        let (from, to) = (glam::Vec2::from(from), glam::Vec2::from(to));
        self.area(&[(from - across).into(), (to - across).into(), (to + across).into(), (from + across).into()])
    }

    fn round(middle: [f32; 2], reach: [f32; 2]) -> Vec<P> {
        circle(28, Pen::at(middle), [Vec3::X * reach[0], Vec3::NEG_Z * reach[1]], FLAT)
    }

    /// A filled dot.
    fn dot(&mut self, middle: [f32; 2], reach: f32) -> &mut Self {
        self.mesh.face(&Pen::round(middle, [reach; 2]), Vec3::Y);
        self
    }

    /// A circle drawn with a stroke.
    fn ring(&mut self, middle: [f32; 2], reach: f32, wide: f32) -> &mut Self {
        let (outer, inner) = (Pen::round(middle, [reach; 2]), Pen::round(middle, [reach - wide; 2]));
        self.mesh.skin(&outer, &inner, Vec3::Y, false);
        self
    }

    /// The upper half of a circle drawn with a stroke.
    fn arch(&mut self, middle: [f32; 2], reach: f32, wide: f32) -> &mut Self {
        let half = |reach: f32| -> Vec<P> {
            let at = |step: usize| {
                let (sin, cos) = (PI * step as f32 / 16.0).sin_cos();
                Pen::at([middle[0] + reach * cos, middle[1] + reach * sin])
            };
            (0..=16).map(at).collect()
        };
        self.mesh.ribbon(&half(reach), &half(reach - wide), Vec3::Y, false);
        self
    }
}

/// A machine that stands alone: a plain case with a plate for its name, a lamp, a gauge and a
/// grille. What runs is tall; this is the smallest thing that is.
pub fn server(mesh: &mut Mesh) {
    mesh.paint(BODY).bevel(LOW, HIGH, 0.05);
    mesh.paint(PLATE).slab(p([-0.5, 0.5, 0.5], [0.08, -0.42, 0.0]), p([0.5, 0.5, 0.5], [-0.08, -0.08, 0.014]));
    mesh.paint(LAMP).slab(p([-0.5, 0.5, 0.5], [0.08, -0.62, 0.0]), p([-0.5, 0.5, 0.5], [0.24, -0.5, 0.02]));
    mesh.paint(GAUGE).along(0).slab(p([-0.5, 0.5, 0.5], [0.3, -0.59, 0.0]), p([0.5, 0.5, 0.5], [-0.08, -0.53, 0.014]));
    mesh.paint(VENT).slab(p([-0.5, -0.5, 0.5], [0.08, 0.1, 0.0]), p([0.5, 0.5, 0.5], [-0.08, -0.7, 0.012]));
    mesh.paint(VENT).slab(p([-0.5, -0.5, -0.5], [0.08, 0.1, -0.012]), p([0.5, 0.5, -0.5], [-0.08, -0.08, 0.0]));
}

/// A function: a bolt of lightning.
pub fn bolt(mesh: &mut Mesh) {
    tile(mesh);
    Pen::on(mesh).area(&[[-0.012, 0.31], [0.21, 0.31], [0.062, 0.05], [-0.21, -0.05]]).area(&[
        [0.062, 0.05],
        [0.21, 0.05],
        [-0.1, -0.31],
        [-0.025, -0.05],
    ]);
}

/// A schedule: a clock face.
pub fn clock(mesh: &mut Mesh) {
    tile(mesh);
    Pen::on(mesh).ring([0.0, 0.0], 0.29, STROKE).stroke([0.0, -0.02], [0.0, 0.19], STROKE).stroke(
        [-0.02, 0.0],
        [0.14, 0.0],
        STROKE,
    );
}

/// What is handed out at the edge: a middle and four places round it.
pub fn dish(mesh: &mut Mesh) {
    tile(mesh);
    let mut pen = Pen::on(mesh);
    pen.dot([0.0, 0.0], 0.085);
    for (x, y) in [(-0.23, -0.23), (0.23, -0.23), (0.23, 0.23), (-0.23, 0.23)] {
        pen.stroke([0.0, 0.0], [x, y], 0.04).dot([x, y], 0.065);
    }
}

/// Rules about what may pass: a shield.
pub fn shield(mesh: &mut Mesh) {
    tile(mesh);
    let edge = [[-0.25, 0.29], [0.25, 0.29], [0.25, 0.05], [0.21, -0.08], [0.13, -0.2], [0.0, -0.3]];
    let mut whole: Vec<[f32; 2]> = edge.to_vec();
    whole.extend(edge[2..5].iter().rev().map(|[x, y]| [-x, *y]));
    Pen::on(mesh).area(&whole);
}

/// What is kept in memory: a chip with its pins.
pub fn chip(mesh: &mut Mesh) {
    disc(mesh);
    let mut pen = Pen::on(mesh);
    pen.block([0.0, 0.04], 0.3, 0.3);
    for at in [-0.09, 0.0, 0.09] {
        pen.block([at, 0.225], 0.04, 0.07).block([at, -0.145], 0.04, 0.07);
        pen.block([-0.185, 0.04 + at], 0.07, 0.04).block([0.185, 0.04 + at], 0.07, 0.04);
    }
    fill(mesh);
}

/// A store things are put into whole: a folder.
pub fn bucket(mesh: &mut Mesh) {
    disc(mesh);
    Pen::on(mesh).area(&[[-0.27, 0.1], [-0.01, 0.1], [-0.05, 0.25], [-0.27, 0.25]]).block([0.0, -0.035], 0.54, 0.35);
}

/// A volume that is mounted: a platter and its arm.
pub fn disk(mesh: &mut Mesh) {
    disc(mesh);
    Pen::on(mesh).ring([-0.03, 0.06], 0.24, STROKE).dot([-0.03, 0.06], 0.07).stroke([0.27, -0.2], [0.1, -0.05], STROKE);
    fill(mesh);
}

/// A great store that is asked questions: bars that rise.
pub fn silo(mesh: &mut Mesh) {
    disc(mesh);
    Pen::on(mesh).block([-0.19, -0.07], 0.12, 0.2).block([0.0, 0.0], 0.12, 0.34).block([0.19, 0.05], 0.12, 0.44);
    fill(mesh);
}

/// What waits its turn, or moves from step to step: three in a line and the way they go.
pub fn belt(mesh: &mut Mesh) {
    tile(mesh);
    let mut pen = Pen::on(mesh);
    for at in [-0.25, -0.08, 0.09] {
        pen.block([at, 0.04], 0.12, 0.12);
    }
    pen.area(&[[0.2, 0.15], [0.32, 0.04], [0.2, -0.07]]);
    fill(mesh);
}

/// What is told to all who listen: one place and three it tells.
pub fn mast(mesh: &mut Mesh) {
    tile(mesh);
    let mut pen = Pen::on(mesh);
    pen.dot([-0.23, 0.0], 0.08);
    for y in [-0.23, 0.0, 0.23] {
        pen.stroke([-0.23, 0.0], [0.23, y], 0.04).dot([0.23, y], 0.06);
    }
}

/// A store of things that were built: four boxes.
pub fn shelf(mesh: &mut Mesh) {
    disc(mesh);
    let mut pen = Pen::on(mesh);
    for (x, y) in [(-0.13, -0.13), (0.13, -0.13), (0.13, 0.13), (-0.13, 0.13)] {
        pen.block([x, y], 0.19, 0.19);
    }
}

/// What is kept secret: a padlock.
pub fn lock(mesh: &mut Mesh) {
    tile(mesh);
    Pen::on(mesh).block([0.0, -0.1], 0.4, 0.3).arch([0.0, 0.05], 0.16, STROKE);
}

/// Settings that are read: three sliders.
pub fn sheet(mesh: &mut Mesh) {
    tile(mesh);
    let mut pen = Pen::on(mesh);
    for (y, knob) in [(0.19, -0.1), (0.0, 0.14), (-0.19, -0.02)] {
        pen.stroke([-0.28, y], [0.28, y], 0.04).dot([knob, y], 0.07);
    }
}

/// Who a thing is: a card with a face on it.
pub fn badge(mesh: &mut Mesh) {
    tile(mesh);
    let (wide, tall) = (0.3, 0.2);
    let mut pen = Pen::on(mesh);
    pen.stroke([-wide, tall], [wide, tall], 0.045).stroke([-wide, -tall], [wide, -tall], 0.045);
    pen.stroke([-wide, -tall], [-wide, tall], 0.045).stroke([wide, -tall], [wide, tall], 0.045);
    pen.dot([-0.13, 0.0], 0.085).stroke([0.03, 0.06], [0.2, 0.06], 0.04).stroke([0.03, -0.06], [0.2, -0.06], 0.04);
}

/// A person: a head and shoulders.
pub fn pawn(mesh: &mut Mesh) {
    tile(mesh);
    let shoulders: Vec<[f32; 2]> = (0..=12)
        .map(|step| {
            let (sin, cos) = (PI * step as f32 / 12.0).sin_cos();
            [0.25 * cos, -0.27 + 0.26 * sin]
        })
        .collect();
    Pen::on(mesh).dot([0.0, 0.16], 0.115).area(&shoulders);
}

/// What measures, and acts on what it measures: a gauge and its needle.
pub fn dial(mesh: &mut Mesh) {
    tile(mesh);
    Pen::on(mesh).arch([0.0, -0.08], 0.29, 0.065).stroke([0.0, -0.08], [0.13, 0.11], STROKE).dot([0.0, -0.08], 0.055);
    fill(mesh);
}

/// How things are meant to be: a branch, as a history of changes is drawn.
pub fn plan(mesh: &mut Mesh) {
    tile(mesh);
    Pen::on(mesh)
        .stroke([-0.13, -0.22], [-0.13, 0.22], STROKE)
        .stroke([-0.13, -0.06], [0.15, 0.1], STROKE)
        .dot([-0.13, -0.22], 0.08)
        .dot([-0.13, 0.22], 0.08)
        .dot([0.15, 0.1], 0.08);
}

#[cfg(test)]
mod tests {
    use super::*;

    type Build = fn(&mut Mesh);

    /// Each token, and whether it is round.
    const TOKENS: [(&str, Build, bool); 17] = [
        ("bolt", bolt, false),
        ("clock", clock, false),
        ("dish", dish, false),
        ("shield", shield, false),
        ("chip", chip, true),
        ("bucket", bucket, true),
        ("disk", disk, true),
        ("silo", silo, true),
        ("belt", belt, false),
        ("mast", mast, false),
        ("shelf", shelf, true),
        ("lock", lock, false),
        ("sheet", sheet, false),
        ("badge", badge, false),
        ("pawn", pawn, false),
        ("dial", dial, false),
        ("plan", plan, false),
    ];

    /// A token as its kind would declare it: broad and low.
    const SIZE: Vec3 = Vec3::new(1.5, 0.34, 1.5);

    fn painted(build: Build, paint: u32) -> Vec<crate::mesh::Vertex> {
        let mut mesh = Mesh::default();
        build(&mut mesh);
        mesh.vertices.into_iter().filter(|vertex| vertex.paint & 255 == paint).collect()
    }

    #[test]
    fn every_token_has_its_own_colour_a_sign_on_its_top_and_a_lamp_all_round() {
        for (name, build, _) in TOKENS {
            assert!(!painted(build, BODY).is_empty(), "{name} shows none of its own colour");
            let sign = painted(build, SIGN);
            assert!(sign.len() >= 6, "{name} has no sign");
            for vertex in &sign {
                let place = vertex.at(SIZE, 0.34);
                assert!((Vec3::from(vertex.normal) - Vec3::Y).length() < 1e-5, "{name}: its sign lies flat");
                assert!(place.y > 0.17 && place.y < 0.18, "{name}: on its top: {}", place.y);
                assert!(place.x.hypot(place.z) < 0.4 * 1.5, "{name}: and well inside its edge");
            }
            let lamp = painted(build, LAMP);
            let ways: Vec<Vec3> = lamp.iter().map(|vertex| Vec3::from(vertex.normal)).collect();
            for way in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                assert!(ways.iter().any(|normal| normal.dot(way) > 0.9), "{name}: no lamp toward {way}");
            }
            assert!(
                lamp.iter().all(|vertex| vertex.at(SIZE, 0.34).y < 1e-4),
                "{name}: the lamp is a band round its side"
            );
        }
        assert!(!painted(server, LAMP).is_empty() && painted(server, SIGN).is_empty(), "a machine is no token");
    }

    #[test]
    fn what_holds_data_is_round_and_the_rest_square() {
        for (name, build, round) in TOKENS {
            let mut mesh = Mesh::default();
            build(&mut mesh);
            let reach = |vertex: &crate::mesh::Vertex| {
                let place = vertex.at(SIZE, 0.34);
                place.x.hypot(place.z)
            };
            let furthest = mesh.vertices.iter().map(reach).fold(0.0, f32::max);
            match round {
                true => assert!(furthest < 0.75 + 1e-4, "{name} is a disc: {furthest}"),
                false => assert!(furthest > 0.9, "{name} has corners: {furthest}"),
            }
            let tall = mesh.vertices.iter().map(|vertex| vertex.at(SIZE, 0.34).y).fold(f32::MIN, f32::max);
            assert!(tall < 0.17 + 0.02 * 0.34, "{name} is low: nothing stands on it but its sign and its gauge");
        }
    }

    #[test]
    fn what_fills_has_a_gauge_along_its_front_and_what_does_not_has_none() {
        let filled = ["chip", "disk", "silo", "belt", "dial"];
        for (name, build, _) in TOKENS {
            let gauge = painted(build, GAUGE);
            assert_eq!(!gauge.is_empty(), filled.contains(&name), "{name}");
            if !gauge.is_empty() {
                let ends = |full: f32| {
                    let at =
                        gauge.iter().filter(|vertex| vertex.along[0] == full).map(|vertex| vertex.at(SIZE, 0.34).x);
                    at.fold(f32::MAX, f32::min)
                };
                assert!(ends(1.0) - ends(0.0) > 0.5, "{name}: it fills from left to right");
                assert!(gauge.iter().all(|vertex| vertex.at(SIZE, 0.34).z > 0.4), "{name}: along its front");
            }
        }
        assert!(!painted(server, GAUGE).is_empty(), "a machine has one on its face");
    }
}
