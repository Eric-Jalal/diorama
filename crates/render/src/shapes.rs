//! The shapes, each built once for any size. Sizes below are in units: parts of the smallest side
//! the thing's kind declares.

use crate::mesh::paint::*;
use crate::mesh::{Mesh, P, Toward, Vertex, geodesic, hoop, p, ring, rounded};
use crate::{Board, Label, roles};
use diorama_model::Shape;
use glam::Vec3;
use std::ops::Range;

/// Every shape, closed and open, in one vertex buffer: for each, what is solid, and after it the
/// panes one sees through.
pub struct Shapes {
    pub vertices: Vec<Vertex>,
    ranges: Vec<Range<u32>>,
    panes: Vec<Range<u32>>,
}

/// How many meshes there are: each shape closed and open.
pub const MESHES: usize = Shape::ALL.len() * 2;

/// The mesh a shape is drawn with.
pub fn mesh_of(shape: Shape, open: bool) -> usize {
    shape as usize * 2 + open as usize
}

impl Shapes {
    pub fn build() -> Shapes {
        let mut shapes = Shapes { vertices: Vec::new(), ranges: Vec::new(), panes: Vec::new() };
        for shape in Shape::ALL {
            shapes.add(|mesh| closed(shape, mesh));
            shapes.add(|mesh| opened(shape, mesh));
        }
        shapes
    }

    /// The solid part of a mesh.
    pub fn range(&self, mesh: usize) -> Range<u32> {
        self.ranges[mesh].clone()
    }

    /// The part of a mesh one sees through; for most shapes, nothing.
    pub fn panes(&self, mesh: usize) -> Range<u32> {
        self.panes[mesh].clone()
    }

    fn add(&mut self, build: impl FnOnce(&mut Mesh)) {
        let mut mesh = Mesh::default();
        build(&mut mesh);
        let sheer = |triangle: &&[Vertex]| triangle[0].paint & 255 == SHELL;
        let (panes, solid): (Vec<&[Vertex]>, Vec<&[Vertex]>) = mesh.vertices.chunks(3).partition(sheer);
        for (part, ranges) in [(solid, &mut self.ranges), (panes, &mut self.panes)] {
            let start = self.vertices.len() as u32;
            self.vertices.extend(part.into_iter().flatten());
            ranges.push(start..self.vertices.len() as u32);
        }
    }
}

const LOW: P = p([-0.5, -0.5, -0.5], [0.0; 3]);
const HIGH: P = p([0.5, 0.5, 0.5], [0.0; 3]);

fn closed(shape: Shape, mesh: &mut Mesh) {
    match shape {
        Shape::Box => block(mesh),
        Shape::Cylinder => prism(mesh, 32, true),
        Shape::Sphere => {
            mesh.paint(BODY | SCALED).ball();
        }
        Shape::Octahedron => {
            mesh.paint(BODY | SCALED).gem();
        }
        Shape::Hexagon => prism(mesh, 6, false),
        Shape::Rack => cabinet(mesh, Seat::WHOLE),
        Shape::Station => {
            plinth(mesh);
            cabinet(mesh, Seat::STATION);
        }
        Shape::Unit => unit(mesh),
        Shape::Crate => container(mesh),
        Shape::Clip => clip(mesh),
        Shape::Card => card(mesh),
        Shape::Hall => lid(mesh, FLOOR, Marked::Line),
        Shape::Hub => hub(mesh),
        Shape::Gate => gate(mesh),
        Shape::Plot => lid(mesh, GROUND, Marked::Wall),
        Shape::Plaza => lid(mesh, GROUND, Marked::Dashes),
        Shape::Isle => lid(mesh, GROUND, Marked::Line),
        Shape::Dome => dome(mesh, Shape::LID),
        Shape::Tower => tower(mesh),
        Shape::Globe => globe(mesh),
        Shape::Drum => drum(mesh),
        Shape::Laptop => laptop(mesh),
        Shape::Cloud => cloud(mesh),
        Shape::Server => roles::server(mesh),
        Shape::Bolt => roles::bolt(mesh),
        Shape::Clock => roles::clock(mesh),
        Shape::Dish => roles::dish(mesh),
        Shape::Shield => roles::shield(mesh),
        Shape::Chip => roles::chip(mesh),
        Shape::Bucket => roles::bucket(mesh),
        Shape::Disk => roles::disk(mesh),
        Shape::Silo => roles::silo(mesh),
        Shape::Belt => roles::belt(mesh),
        Shape::Mast => roles::mast(mesh),
        Shape::Shelf => roles::shelf(mesh),
        Shape::Lock => roles::lock(mesh),
        Shape::Sheet => roles::sheet(mesh),
        Shape::Badge => roles::badge(mesh),
        Shape::Pawn => roles::pawn(mesh),
        Shape::Dial => roles::dial(mesh),
        Shape::Plan => roles::plan(mesh),
    }
}

fn opened(shape: Shape, mesh: &mut Mesh) {
    match shape {
        Shape::Rack => frame(mesh, Seat::WHOLE),
        Shape::Station => {
            plinth(mesh);
            frame(mesh, Seat::STATION);
        }
        Shape::Unit => unit_open(mesh),
        Shape::Hall => ground(mesh, FLOOR, Marked::Line),
        Shape::Plot => ground(mesh, GROUND, Marked::Wall),
        Shape::Plaza => ground(mesh, GROUND, Marked::Dashes),
        Shape::Isle => ground(mesh, GROUND, Marked::Line),
        Shape::Dome => dome(mesh, 0.5),
        _ => floor(mesh),
    }
}

/// A plain block: cut edges, a lamp across the top of its face, a gauge under it.
fn block(mesh: &mut Mesh) {
    mesh.paint(BODY).bevel(LOW, HIGH, 0.045);
    mesh.paint(LAMP).slab(p([-0.5, 0.5, 0.5], [0.1, -0.2, 0.0]), p([0.5, 0.5, 0.5], [-0.1, -0.12, 0.014]));
    mesh.paint(GAUGE).along(0).slab(p([-0.5, 0.5, 0.5], [0.1, -0.31, 0.0]), p([0.5, 0.5, 0.5], [-0.1, -0.25, 0.012]));
}

/// The floor of a plain thing that is open. It is drawn the size of the floor itself, and its unit
/// is the floor's thickness.
fn floor(mesh: &mut Mesh) {
    mesh.paint(TRAY).bevel(LOW, HIGH, 0.22);
}

fn prism(mesh: &mut Mesh, sides: usize, smooth: bool) {
    let (low, high) = (ring(sides, -0.5, 0.0, 0.0), ring(sides, 0.5, 0.0, 0.0));
    mesh.paint(BODY | SCALED).band(&low, &high, smooth).cap(&low, false).cap(&high, true);
}

/// Where a rack stands in the box of its shape: `margin` units in from the sides of the box,
/// `lift` units over its foot. A rack fills its box; the rack of a station stands on a plinth
/// that reaches beyond it.
#[derive(Clone, Copy)]
struct Seat {
    margin: f32,
    lift: f32,
}

impl Seat {
    const WHOLE: Seat = Seat { margin: 0.0, lift: 0.0 };
    const STATION: Seat = Seat { margin: Shape::MARGIN, lift: Shape::PLINTH };

    /// A point of the rack: one anchored to a side of the box is moved in by the margin, one
    /// anchored to its foot is lifted.
    fn at(self, anchor: [f32; 3], offset: [f32; 3]) -> P {
        let inward = |side: f32| if side == 0.0 { 0.0 } else { -side.signum() * self.margin };
        let lift = if anchor[1] < 0.0 { self.lift } else { 0.0 };
        p(anchor, [offset[0] + inward(anchor[0]), offset[1] + lift, offset[2] + inward(anchor[2])])
    }
}

/// A closed cabinet: a slatted door between a lamp and a gauge, and a plate for its name above.
fn cabinet(mesh: &mut Mesh, seat: Seat) {
    let at = |anchor: [f32; 3], offset: [f32; 3]| seat.at(anchor, offset);
    mesh.paint(BODY).bevel(at([-0.5; 3], [0.0; 3]), at([0.5; 3], [0.0; 3]), 0.03);
    mesh.paint(TRAY).slab(at([-0.5, -0.5, 0.5], [0.08, 0.07, 0.0]), at([0.5, 0.5, 0.5], [-0.08, -0.48, 0.012]));
    mesh.paint(VENT).slab(at([-0.5, -0.5, -0.5], [0.08, 0.07, -0.012]), at([0.5, 0.5, -0.5], [-0.08, -0.07, 0.0]));
    mesh.paint(PLATE).slab(at([-0.5, 0.5, 0.5], [0.05, -0.43, 0.0]), at([0.5, 0.5, 0.5], [-0.05, -0.05, 0.014]));
    mesh.paint(PLATE).slab(at([-0.5, 0.5, -0.5], [0.05, -0.43, -0.014]), at([0.5, 0.5, -0.5], [-0.05, -0.05, 0.0]));
    mesh.paint(LAMP).slab(at([-0.5, -0.5, 0.5], [0.025, 0.07, 0.0]), at([-0.5, 0.5, 0.5], [0.055, -0.48, 0.02]));
    mesh.paint(GAUGE)
        .along(1)
        .slab(at([0.5, -0.5, 0.5], [-0.055, 0.07, 0.0]), at([0.5, 0.5, 0.5], [-0.025, -0.48, 0.02]));
}

/// An open rack: a floor, four posts and a top frame, with the name plate front and back. The
/// floor is 0.06 thick, the posts stand inside a rim of 0.1, and the plate fills a head of 0.46.
fn frame(mesh: &mut Mesh, seat: Seat) {
    const POST: f32 = 0.055;
    let at = |anchor: [f32; 3], offset: [f32; 3]| seat.at(anchor, offset);
    mesh.paint(TRAY).bevel(at([-0.5; 3], [0.0; 3]), at([0.5, -0.5, 0.5], [0.0, 0.06, 0.0]), 0.012);
    mesh.paint(BODY);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        mesh.slab(at([0.5 * x, -0.5, 0.5 * z], [-x * POST, 0.06, -z * POST]), at([0.5 * x, 0.5, 0.5 * z], [0.0; 3]));
    }
    for z in [-1.0, 1.0] {
        mesh.slab(at([-0.5, 0.5, 0.5 * z], [POST, -POST, -z * POST]), at([0.5, 0.5, 0.5 * z], [-POST, 0.0, 0.0]));
    }
    for x in [-1.0, 1.0] {
        mesh.slab(at([0.5 * x, 0.5, -0.5], [-x * POST, -POST, POST]), at([0.5 * x, 0.5, 0.5], [0.0, 0.0, -POST]));
    }
    mesh.paint(PLATE);
    for z in [-1.0, 1.0] {
        let ends =
            (at([-0.5, 0.5, 0.5 * z], [POST, -0.44, -z * 0.03]), at([0.5, 0.5, 0.5 * z], [-POST, -POST, z * 0.006]));
        mesh.slab(ends.0, ends.1);
    }
    mesh.paint(LAMP).slab(at([-0.5, 0.5, 0.5], [0.085, -0.36, 0.006]), at([-0.5, 0.5, 0.5], [0.155, -0.14, 0.022]));
    mesh.paint(GAUGE)
        .along(0)
        .slab(at([-0.5, 0.5, 0.5], [0.2, -0.425, 0.006]), at([0.5, 0.5, 0.5], [-0.085, -0.395, 0.016]));
}

/// The plinth of a station: a slab with round corners that reaches beyond the rack on every
/// side, with a line of light round its top.
fn plinth(mesh: &mut Mesh) {
    const ROUND: f32 = 0.34;
    let edge = |lift: f32, inset: f32| rounded(-0.5, lift, inset, ROUND);
    let (foot, side, top) = (edge(0.0, 0.03), edge(Shape::PLINTH - 0.03, 0.0), edge(Shape::PLINTH, 0.03));
    mesh.paint(TRAY).band(&foot, &side, false).band(&side, &top, false).cap(&top, true);
    let (outer, inner) = (edge(Shape::PLINTH + 0.012, 0.07), edge(Shape::PLINTH + 0.012, 0.115));
    mesh.paint(ACCENT).span(&outer, &inner, Toward::Up);
}

/// A unit of a rack: a plate for its name on its face, a lamp at the left, a gauge under the
/// plate, a handle at the right, slats at the back.
fn unit(mesh: &mut Mesh) {
    mesh.paint(BODY).bevel(LOW, HIGH, 0.045);
    mesh.paint(PLATE).slab(p([-0.5, -0.5, 0.5], [0.3, 0.09, 0.0]), p([0.5, 0.5, 0.5], [-0.17, -0.09, 0.012]));
    mesh.paint(LAMP).slab(p([-0.5, -0.5, 0.5], [0.09, 0.14, 0.0]), p([-0.5, 0.5, 0.5], [0.21, -0.14, 0.024]));
    mesh.paint(GAUGE)
        .along(0)
        .slab(p([-0.5, -0.5, 0.5], [0.3, 0.09, 0.012]), p([0.5, -0.5, 0.5], [-0.17, 0.165, 0.02]));
    mesh.paint(METAL).slab(p([0.5, -0.5, 0.5], [-0.115, 0.15, 0.0]), p([0.5, 0.5, 0.5], [-0.065, -0.15, 0.05]));
    mesh.paint(VENT).slab(p([-0.5, -0.5, -0.5], [0.08, 0.08, -0.01]), p([0.5, 0.5, -0.5], [-0.08, -0.08, 0.0]));
}

/// An open unit: a drawer with its front off, so what it holds is seen, under a rail that carries
/// its name and its lamp. The floor is 0.07 thick and the rail fills a head of 0.34.
fn unit_open(mesh: &mut Mesh) {
    const WALL: f32 = 0.03;
    mesh.paint(BODY).bevel(LOW, p([0.5, -0.5, 0.5], [0.0, 0.07, 0.0]), 0.015);
    mesh.slab(p([-0.5, -0.5, -0.5], [0.0, 0.07, 0.0]), p([-0.5, 0.5, 0.5], [WALL, 0.0, 0.0]));
    mesh.slab(p([0.5, -0.5, -0.5], [-WALL, 0.07, 0.0]), p([0.5, 0.5, 0.5], [0.0; 3]));
    mesh.slab(p([-0.5, -0.5, -0.5], [WALL, 0.07, 0.0]), p([0.5, 0.5, -0.5], [-WALL, 0.0, WALL]));
    mesh.paint(TRAY).slab(p([-0.5, -0.5, 0.5], [WALL, 0.07, -WALL]), p([0.5, -0.5, 0.5], [-WALL, 0.12, 0.0]));
    mesh.paint(PLATE).slab(p([-0.5, 0.5, 0.5], [WALL, -0.3, -WALL]), p([0.5, 0.5, 0.5], [-WALL, 0.0, 0.0]));
    mesh.paint(LAMP).slab(p([-0.5, 0.5, 0.5], [0.09, -0.24, 0.0]), p([-0.5, 0.5, 0.5], [0.21, -0.06, 0.016]));
}

/// A shipping container: ribbed walls in a frame, a door with two lock bars, a lamp at the top left.
fn container(mesh: &mut Mesh) {
    const FRAME: f32 = 0.075;
    mesh.paint(RIB).bevel(LOW, HIGH, 0.03);
    mesh.paint(TRAY);
    for x in [-1.0, 1.0] {
        let post =
            (p([0.5 * x, -0.5, 0.5], [-x * FRAME, 0.0, -FRAME]), p([0.5 * x, 0.5, 0.5], [x * 0.006, 0.0, 0.012]));
        mesh.slab(post.0, post.1);
    }
    mesh.slab(p([-0.5, 0.5, 0.5], [FRAME, -FRAME, -FRAME]), p([0.5, 0.5, 0.5], [-FRAME, 0.006, 0.012]));
    mesh.slab(p([-0.5, -0.5, 0.5], [FRAME, -0.006, -FRAME]), p([0.5, -0.5, 0.5], [-FRAME, FRAME, 0.012]));
    mesh.paint(PLATE).slab(p([-0.5, -0.5, 0.5], [FRAME, FRAME, 0.0]), p([0.5, 0.5, 0.5], [-FRAME, -FRAME, 0.006]));
    mesh.paint(METAL);
    for from_right in [0.2, 0.33] {
        mesh.rod(
            p([0.5, -0.5, 0.5], [-from_right, 0.05, 0.022]),
            p([0.5, 0.5, 0.5], [-from_right, -0.05, 0.022]),
            0.016,
            8,
        );
    }
    mesh.paint(LAMP).slab(p([-0.5, 0.5, 0.5], [0.13, -0.27, 0.006]), p([-0.5, 0.5, 0.5], [0.26, -0.14, 0.02]));
}

/// A sidecar: a small plain module with slats on top, and a bar that hitches it to its neighbour.
fn clip(mesh: &mut Mesh) {
    mesh.paint(BODY).bevel(LOW, HIGH, 0.06);
    mesh.paint(VENT).slab(p([-0.5, 0.5, -0.5], [0.12, 0.0, 0.12]), p([0.5, 0.5, 0.5], [-0.12, 0.01, -0.12]));
    mesh.paint(PLATE).slab(p([-0.5, -0.5, 0.5], [0.1, 0.1, 0.0]), p([0.5, 0.5, 0.5], [-0.1, -0.1, 0.008]));
    mesh.paint(LAMP).slab(p([0.5, 0.5, 0.5], [-0.3, -0.3, 0.008]), p([0.5, 0.5, 0.5], [-0.16, -0.16, 0.024]));
    mesh.paint(METAL).slab(p([-0.5, 0.0, 0.5], [-0.6, -0.08, -0.34]), p([-0.5, 0.0, 0.5], [0.04, 0.08, -0.18]));
}

/// An init container: a thin card with a lamp near its top.
fn card(mesh: &mut Mesh) {
    mesh.paint(BODY).bevel(LOW, HIGH, 0.1);
    mesh.paint(PLATE).slab(p([-0.5, -0.5, 0.5], [0.18, 0.18, 0.0]), p([0.5, 0.5, 0.5], [-0.18, -0.18, 0.012]));
    mesh.paint(LAMP).slab(p([-0.5, 0.5, 0.5], [0.3, -0.75, 0.012]), p([0.5, 0.5, 0.5], [-0.3, -0.4, 0.04]));
}

/// How round ground marks its edge.
#[derive(Clone, Copy, PartialEq)]
enum Marked {
    /// A line of light: things that belong together.
    Line,
    /// Dashes: ground anyone may stand on.
    Dashes,
    /// A low wall with a line of light along its top: ground one must be let into.
    Wall,
    /// The foot of a shell: a ring of metal with a line of light on it.
    Ring,
}

/// How many sides a disc of ground has.
pub(crate) const SIDES: usize = 96;
/// How high the wall of walled ground stands over its floor.
const WALL: f32 = 2.4;

/// Round ground that things stand on, half a unit thick. Its edge is marked a part of its
/// radius in from its rim (`Shape::SHORE`); outside the mark lies the shore its name is written
/// round.
fn ground(mesh: &mut Mesh, top: u32, marked: Marked) {
    disc(mesh, top, marked, 0.5);
}

/// A disc of ground `thick` units thick at the foot of its box, marked a part of its radius in
/// from its rim.
fn disc(mesh: &mut Mesh, top: u32, marked: Marked, thick: f32) {
    let rings = [ring(SIDES, -0.5, 0.0, -0.14), ring(SIDES, -0.5, thick - 0.14, 0.0), ring(SIDES, -0.5, thick, -0.12)];
    mesh.paint(TRAY | SCALED).band(&rings[0], &rings[1], false).band(&rings[1], &rings[2], false);
    mesh.paint(top | SCALED).cap(&rings[2], true);
    let edge = 0.5 * (1.0 - Shape::SHORE);
    match marked {
        Marked::Line => strip(mesh, ACCENT, (-0.5, thick), 0.04, (edge, 0.0), 0.24),
        Marked::Dashes => strip(mesh, DASH, (-0.5, thick), 0.04, (edge, 0.0), 0.3),
        Marked::Wall => {
            strip(mesh, TRAY, (-0.5, thick), WALL, (edge, 0.0), 0.5);
            strip(mesh, ACCENT, (-0.5, thick + WALL), 0.14, (edge, 0.0), 0.5);
        }
        Marked::Ring => {
            strip(mesh, METAL, (-0.5, thick), 0.34, (edge, 0.2), 0.62);
            strip(mesh, ACCENT, (-0.5, thick + 0.34), 0.07, (edge, 0.02), 0.26);
        }
    }
}

/// Ground under a shell: a disc `thick` units thick, and over it half an egg of panes that
/// rises from the marked circle to the top of the box. The panes are those of a ball of nearly
/// equal triangles; the lattice drawn on them is worked out in the shader.
fn dome(mesh: &mut Mesh, thick: f32) {
    disc(mesh, GROUND, Marked::Ring, thick);
    let foot = 0.5 * (1.0 - Shape::SHORE);
    let at = |place: Vec3| P {
        anchor: Vec3::new(place.x * foot, place.y - 0.5, place.z * foot),
        offset: Vec3::Y * thick * (1.0 - place.y),
    };
    mesh.paint(SHELL | SCALED);
    for pane in geodesic(6) {
        mesh.pane(pane.map(at), pane);
    }
}

/// Round ground from far off: a low disc, marked near its rim as it is marked when open, with
/// its top free for its name.
fn lid(mesh: &mut Mesh, top: u32, marked: Marked) {
    let rings = [ring(SIDES, -0.5, 0.0, -0.14), ring(SIDES, 0.5, -0.14, 0.0), ring(SIDES, 0.5, 0.0, -0.14)];
    mesh.paint(TRAY | SCALED).band(&rings[0], &rings[1], false).band(&rings[1], &rings[2], false);
    mesh.paint(top | SCALED).cap(&rings[2], true);
    match marked {
        Marked::Line => strip(mesh, ACCENT, (0.5, 0.0), 0.04, (0.5, -0.6), 0.26),
        Marked::Dashes => strip(mesh, DASH, (0.5, 0.0), 0.04, (0.5, -0.6), 0.3),
        Marked::Wall | Marked::Ring => {
            strip(mesh, TRAY, (0.5, 0.0), 0.46, (0.5, -0.3), 0.5);
            strip(mesh, ACCENT, (0.5, 0.46), 0.12, (0.5, -0.3), 0.5);
        }
    }
}

/// A strip that runs round, `wide` units wide and `tall` units high. Its foot is at `foot` (a
/// height of the box and a lift over it), its outer edge at `edge` (a part of the box from the
/// axis, 0.5 being the rim, and units outward from there).
pub(crate) fn strip(mesh: &mut Mesh, paint: u32, foot: (f32, f32), tall: f32, edge: (f32, f32), wide: f32) {
    let at = |lift: f32, out: f32| hoop(SIDES, edge.0, foot.0, foot.1 + lift, edge.1 + out);
    let (outer, inner) = ([at(0.0, 0.0), at(tall, 0.0)], [at(0.0, -wide), at(tall, -wide)]);
    mesh.paint(paint | SCALED).around();
    mesh.span(&outer[0], &outer[1], Toward::Out).span(&outer[1], &inner[1], Toward::Up).span(
        &inner[1],
        &inner[0],
        Toward::In,
    );
}

/// A hub: six sides, a ring of light around its middle, glass on top.
fn hub(mesh: &mut Mesh) {
    let rings = [
        ring(6, -0.5, 0.0, -0.1),
        ring(6, -0.5, 0.1, 0.0),
        ring(6, 0.0, -0.05, 0.0),
        ring(6, 0.0, -0.05, 0.03),
        ring(6, 0.0, 0.05, 0.03),
        ring(6, 0.0, 0.05, 0.0),
        ring(6, 0.5, -0.1, 0.0),
        ring(6, 0.5, 0.0, -0.1),
    ];
    mesh.paint(BODY | SCALED).cap(&rings[0], false).band(&rings[0], &rings[1], false).band(&rings[1], &rings[2], false);
    mesh.paint(LAMP | SCALED)
        .band(&rings[2], &rings[3], false)
        .band(&rings[3], &rings[4], false)
        .band(&rings[4], &rings[5], false);
    mesh.paint(BODY | SCALED).band(&rings[5], &rings[6], false).band(&rings[6], &rings[7], false);
    mesh.paint(GLASS | SCALED).cap(&rings[7], true);
}

/// A gate: two posts and a lintel, lit on the inside, with a lamp as its keystone.
fn gate(mesh: &mut Mesh) {
    const POST: f32 = 0.5;
    mesh.paint(BODY).bevel(LOW, p([-0.5, 0.5, 0.5], [POST, -POST, 0.0]), 0.04);
    mesh.bevel(p([0.5, -0.5, -0.5], [-POST, 0.0, 0.0]), p([0.5, 0.5, 0.5], [0.0, -POST, 0.0]), 0.04);
    mesh.bevel(p([-0.5, 0.5, -0.5], [-0.06, -POST, -0.06]), p([0.5, 0.5, 0.5], [0.06, 0.0, 0.06]), 0.04);
    mesh.paint(ACCENT);
    mesh.slab(p([-0.5, -0.5, -0.5], [POST, 0.04, 0.14]), p([-0.5, 0.5, 0.5], [POST + 0.03, -POST, -0.14]));
    mesh.slab(p([0.5, -0.5, -0.5], [-POST - 0.03, 0.04, 0.14]), p([0.5, 0.5, 0.5], [-POST, -POST, -0.14]));
    mesh.slab(p([-0.5, 0.5, -0.5], [POST, -POST - 0.03, 0.14]), p([0.5, 0.5, 0.5], [-POST, -POST, -0.14]));
    mesh.paint(PLATE).slab(p([-0.5, 0.5, 0.5], [0.06, -0.44, 0.06]), p([0.5, 0.5, 0.5], [-0.06, -0.06, 0.068]));
    mesh.paint(LAMP).slab(p([-0.5, 0.5, 0.5], [0.12, -0.36, 0.068]), p([-0.5, 0.5, 0.5], [0.3, -0.14, 0.09]));
}

/// A keep: eight sides on a plinth, a crown with battlements, a band of light under the crown,
/// a door at the front.
fn tower(mesh: &mut Mesh) {
    let (foot, shaft, crown) = (0.12, -0.09, 0.42);
    let rings = [
        ring(8, -0.5, 0.0, 0.0),
        ring(8, -0.5, foot, 0.0),
        ring(8, -0.5, foot, shaft),
        ring(8, 0.5, -crown - 0.12, shaft),
        ring(8, 0.5, -crown - 0.12, shaft + 0.02),
        ring(8, 0.5, -crown, shaft + 0.02),
        ring(8, 0.5, -crown, 0.0),
        ring(8, 0.5, -0.17, 0.0),
    ];
    mesh.paint(TRAY | SCALED).cap(&rings[0], false).band(&rings[0], &rings[1], false).band(&rings[1], &rings[2], false);
    mesh.paint(BODY | SCALED).band(&rings[2], &rings[3], false);
    mesh.paint(LAMP | SCALED).band(&rings[3], &rings[4], false).band(&rings[4], &rings[5], false);
    mesh.paint(BODY | SCALED).band(&rings[5], &rings[6], false).band(&rings[6], &rings[7], false).cap(&rings[7], true);
    mesh.paint(BODY);
    const RIM: f32 = 0.462;
    for (x, z) in [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)] {
        let (across, deep) = (if x == 0.0 { 0.15 } else { 0.0 }, if z == 0.0 { 0.15 } else { 0.0 });
        let inner = p([RIM * x, 0.5, RIM * z], [-across - x * 0.16, -0.17, -deep - z * 0.16]);
        mesh.slab(inner, p([RIM * x, 0.5, RIM * z], [across, 0.0, deep]));
    }
    let door = shaft * 0.924;
    mesh.paint(PLATE)
        .slab(p([0.0, -0.5, RIM], [-0.15, foot, door - 0.01]), p([0.0, -0.5, RIM], [0.15, 0.62, door + 0.012]));
}

/// A globe on a stand, its lines of latitude and longitude lit.
fn globe(mesh: &mut Mesh) {
    let (base, top) = (hoop(24, 0.26, -0.5, 0.0, 0.0), hoop(24, 0.26, -0.5, 0.1, 0.0));
    mesh.paint(TRAY | SCALED).cap(&base, false).band(&base, &top, true).cap(&top, true);
    let (low, high) = (hoop(12, 0.06, -0.5, 0.1, 0.0), hoop(12, 0.06, -0.3, 0.0, 0.0));
    mesh.paint(METAL | SCALED).band(&low, &high, true);
    mesh.paint(GLOBE | SCALED).orb(Vec3::new(0.0, 0.09, 0.0), 0.41);
}

/// A store of data: three discs, one on the other, with light between them.
fn drum(mesh: &mut Mesh) {
    for disc in 0..3 {
        let (foot, head) = (-0.5 + disc as f32 / 3.0, -0.5 + (disc + 1) as f32 / 3.0);
        let (low, high) = (ring(32, foot, 0.05, 0.0), ring(32, head, -0.05, 0.0));
        mesh.paint(BODY | SCALED).cap(&low, false).band(&low, &high, true).cap(&high, true);
        if disc < 2 {
            let (under, over) = (hoop(32, 0.44, head, -0.05, 0.0), hoop(32, 0.44, head, 0.05, 0.0));
            mesh.paint(LAMP | SCALED).band(&under, &over, true);
        }
    }
}

/// A laptop, open: a base with its keys, a screen leaning back, a lamp at the front edge.
fn laptop(mesh: &mut Mesh) {
    const BASE: f32 = 0.07;
    mesh.paint(BODY).bevel(p([-0.5, -0.5, -0.5], [0.0, 0.0, 0.26]), p([0.5, -0.5, 0.5], [0.0, BASE, 0.0]), 0.012);
    mesh.paint(PLATE).slab(p([-0.5, -0.5, -0.5], [0.1, BASE, 0.4]), p([0.5, -0.5, 0.5], [-0.1, BASE + 0.006, -0.3]));
    mesh.paint(LAMP).slab(p([0.0, -0.5, 0.5], [-0.14, 0.02, 0.0]), p([0.0, -0.5, 0.5], [0.14, 0.05, 0.008]));
    let screen = |inset: f32, back: f32, front: f32| {
        let foot = |x: f32, z: f32| p([0.5 * x, -0.5, -0.5], [-x * inset, BASE + inset, 0.26 + z]);
        let head = |x: f32, z: f32| p([0.5 * x, 0.5, -0.5], [-x * inset, -inset, z]);
        let round = [(-1.0, back), (1.0, back), (1.0, front), (-1.0, front)];
        (round.map(|(x, z)| foot(x, z)), round.map(|(x, z)| head(x, z)))
    };
    let (low, high) = screen(0.0, 0.0, 0.05);
    mesh.paint(BODY).hull(low, high);
    let (low, high) = screen(0.07, 0.05, 0.056);
    mesh.paint(GLASS).hull(low, high);
}

/// Something somebody else runs: a cloud.
fn cloud(mesh: &mut Mesh) {
    mesh.paint(BODY | SCALED);
    for (x, y, z, reach) in
        [(-0.2, -0.13, 0.0, 0.26), (0.19, -0.15, 0.03, 0.28), (0.02, 0.12, -0.02, 0.3), (-0.02, -0.22, 0.12, 0.2)]
    {
        mesh.orb(Vec3::new(x, y, z), reach);
    }
}

/// How a shape carries its name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lies {
    /// On its face, and the same on its back.
    Face,
    /// Flat on its floor, along the front.
    Floor,
    /// On a board of its own over it, turned to the eye.
    Board,
    /// On a board of its own beyond its far edge, turned to the eye: for a flat thing whose top
    /// must stay seen. On the screen the name stands over the thing, never on it.
    Beyond,
    /// Round the shore of round ground, on the side the eye is on.
    Rim,
    /// Across the top of a low disc, turned to the eye.
    Top,
}

/// How much of a circle a name written round a shore may take, as an angle.
const ARC: f32 = 1.7;

/// The part of a shape its name is written on: a rectangle between two of the shape's points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    pub low: P,
    pub high: P,
    pub lies: Lies,
    /// The writing runs upward, on a thing too narrow to write across.
    pub upright: bool,
}

const fn face(low: P, high: P) -> Plate {
    Plate { low, high, lies: Lies::Face, upright: false }
}

const fn laid(low: P, high: P) -> Plate {
    Plate { low, high, lies: Lies::Floor, upright: false }
}

/// Where the shape, closed or open, carries its name. The plates lie on the parts the shapes
/// above paint as plates.
pub fn plate(shape: Shape, open: bool) -> Plate {
    let board = Plate { low: LOW, high: HIGH, lies: Lies::Board, upright: false };
    let token = |shape: Shape| shape as usize > Shape::Server as usize;
    let over = p([0.0, 0.5, 0.0], [0.0, 0.03, 0.0]);
    match (shape, open) {
        (shape, true) if shape.ground() => Plate {
            low: p([0.0, -0.5, 0.5 * (1.0 - 0.9 * Shape::SHORE)], [0.0, 0.53, 0.0]),
            high: p([0.0, -0.5, 0.5 * (1.0 - 0.14 * Shape::SHORE)], [0.0, 0.53, 0.0]),
            lies: Lies::Rim,
            upright: false,
        },
        (Shape::Dome, false) => {
            let floor = p([0.0, -0.5, 0.0], [0.0, Shape::LID + 0.03, 0.0]);
            Plate { low: floor, high: floor, lies: Lies::Top, upright: false }
        }
        (shape, false) if shape.ground() => Plate { low: over, high: over, lies: Lies::Top, upright: false },
        (Shape::Rack | Shape::Station, _) => {
            let seat = if shape == Shape::Station { Seat::STATION } else { Seat::WHOLE };
            match open {
                false => {
                    face(seat.at([-0.5, 0.5, 0.5], [0.1, -0.4, 0.014]), seat.at([0.5, 0.5, 0.5], [-0.1, -0.08, 0.014]))
                }
                true => face(
                    seat.at([-0.5, 0.5, 0.5], [0.2, -0.375, 0.006]),
                    seat.at([0.5, 0.5, 0.5], [-0.085, -0.08, 0.006]),
                ),
            }
        }
        (Shape::Unit, false) => {
            face(p([-0.5, -0.5, 0.5], [0.33, 0.19, 0.012]), p([0.5, 0.5, 0.5], [-0.2, -0.11, 0.012]))
        }
        (Shape::Unit, true) => face(p([-0.5, 0.5, 0.5], [0.27, -0.26, 0.0]), p([0.5, 0.5, 0.5], [-0.07, -0.05, 0.0])),
        (Shape::Crate, _) => face(p([-0.5, -0.5, 0.5], [0.33, 0.11, 0.006]), p([0.5, 0.5, 0.5], [-0.4, -0.11, 0.006])),
        (Shape::Clip, _) => face(p([-0.5, -0.5, 0.5], [0.13, 0.13, 0.008]), p([0.5, 0.5, 0.5], [-0.13, -0.13, 0.008])),
        (Shape::Card, _) => Plate {
            upright: true,
            ..face(p([-0.5, -0.5, 0.5], [0.22, 0.22, 0.012]), p([0.5, 0.5, 0.5], [-0.22, -0.85, 0.012]))
        },
        (Shape::Gate, _) => face(p([-0.5, 0.5, 0.5], [0.4, -0.4, 0.068]), p([0.5, 0.5, 0.5], [-0.12, -0.1, 0.068])),
        (Shape::Box, false) => face(p([-0.5, -0.5, 0.5], [0.1, 0.1, 0.0]), p([0.5, 0.5, 0.5], [-0.1, -0.38, 0.0])),
        (Shape::Server, false) => {
            face(p([-0.5, 0.5, 0.5], [0.12, -0.4, 0.014]), p([0.5, 0.5, 0.5], [-0.12, -0.1, 0.014]))
        }
        (shape, false) if token(shape) => Plate { lies: Lies::Beyond, ..board },
        (Shape::Box, true) | (_, true) => {
            laid(p([-0.5, 0.5, 0.5], [1.2, 0.0, -5.4]), p([0.5, 0.5, 0.5], [-1.2, 0.0, -1.0]))
        }
        _ => board,
    }
}

impl Plate {
    /// The board to write on for a thing at `center` of this size and unit, seen from `eye`. A
    /// name on a face is written on the face the eye is in front of, and one on a floor is turned
    /// to read from the eye's side. `right` and `up` are the eye's own, for a board that faces it.
    pub fn board(&self, center: Vec3, size: Vec3, unit: f32, eye: Vec3, right: Vec3, up: Vec3) -> Board {
        let (low, high) = (self.low.place(size, unit), self.high.place(size, unit));
        let ahead = eye.z >= center.z;
        let turned = if ahead { Vec3::ONE } else { Vec3::new(-1.0, 1.0, -1.0) };
        match self.lies {
            Lies::Face if self.upright => Board {
                corner: center + Vec3::new(high.x, low.y, low.z) * turned,
                right: Vec3::Y,
                up: Vec3::NEG_X * turned,
                wide: high.y - low.y,
                tall: high.x - low.x,
            },
            Lies::Face => Board {
                corner: center + Vec3::new(low.x, low.y, low.z) * turned,
                right: Vec3::X * turned,
                up: Vec3::Y,
                wide: high.x - low.x,
                tall: high.y - low.y,
            },
            Lies::Floor => {
                let corner = if ahead { Vec3::new(low.x, low.y, high.z) } else { Vec3::new(high.x, low.y, low.z) };
                Board {
                    corner: center + corner,
                    right: Vec3::X * turned,
                    up: Vec3::NEG_Z * turned,
                    wide: high.x - low.x,
                    tall: high.z - low.z,
                }
            }
            Lies::Board => {
                // As wide as the thing is broad: by the mean of its two sides, so that a long
                // thing does not get a board that shouts over its neighbours'.
                let wide = (size.x * size.z).sqrt() * 1.3;
                let tall = wide * 0.32;
                let middle = center + Vec3::Y * (size.y / 2.0 + tall * 0.66);
                Board { corner: middle - right * wide / 2.0 - up * tall / 2.0, right, up, wide, tall }
            }
            Lies::Beyond => {
                let wide = (size.x * size.z).sqrt() * 1.3;
                let level = |way: Vec3| Vec3::new(way.x, 0.0, way.z).try_normalize();
                let away = level(center - eye).or(level(up)).unwrap_or(Vec3::NEG_Z);
                let foot = center + away * size.x.max(size.z) / 2.0 + Vec3::Y * size.y / 2.0;
                Board { corner: foot - right * wide / 2.0, right, up, wide, tall: wide * 0.32 }
            }
            Lies::Rim => {
                // The board touches the shore where it is nearest the eye; `bend` then seats the
                // writing round the circle.
                let toward = Vec3::new(eye.x - center.x, 0.0, eye.z - center.z).try_normalize().unwrap_or(Vec3::Z);
                let along = Vec3::new(toward.z, 0.0, -toward.x);
                let (reach, tall) = self.shore(size, unit);
                let wide = (reach - tall / 2.0) * ARC;
                let corner = center + Vec3::Y * low.y + toward * reach - along * wide / 2.0;
                Board { corner, right: along, up: -toward, wide, tall }
            }
            Lies::Top => {
                let along = Vec3::new(right.x, 0.0, right.z).try_normalize().unwrap_or(Vec3::X);
                let away = Vec3::Y.cross(along);
                let radius = size.x.min(size.z) / 2.0;
                let (wide, tall) = (1.5 * radius, 0.56 * radius);
                let corner = center + Vec3::Y * low.y - along * wide / 2.0 - away * tall / 2.0;
                Board { corner, right: along, up: away, wide, tall }
            }
        }
    }

    /// For a name round a shore: how far from the middle its outer edge is, and how deep it is.
    fn shore(&self, size: Vec3, unit: f32) -> (f32, f32) {
        let (low, high) = (self.low.place(size, unit), self.high.place(size, unit));
        let scale = size.x.min(size.z) / size.z.max(1e-6);
        ((high.z * scale).max(1e-4), (high.z - low.z) * scale)
    }

    /// How writing set on the board is bent, if the name lies round a shore.
    pub fn bend(&self, center: Vec3, size: Vec3, unit: f32) -> Option<Bend> {
        (self.lies == Lies::Rim).then(|| {
            let (reach, _) = self.shore(size, unit);
            Bend { middle: center + Vec3::Y * self.low.place(size, unit).y, reach }
        })
    }
}

/// A circle that writing is bent round: its middle, and how far out the foot of the writing is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub middle: Vec3,
    pub reach: f32,
}

impl Bend {
    /// Seats a quad that was set on a flat board touching the circle: it keeps its distance
    /// along the writing as a distance along the circle, and its height as a distance inward.
    pub fn seat(&self, board: &Board, label: &mut Label) {
        let from = Vec3::from(label.corner) - board.corner;
        let (across, above) = (from.dot(board.right), from.dot(board.up));
        let turn = (across + label.wide / 2.0 - board.wide / 2.0) / (self.reach - board.tall / 2.0);
        let outward = -board.up;
        let out = outward * turn.cos() + board.right * turn.sin();
        let along = board.right * turn.cos() - outward * turn.sin();
        let middle = self.middle + out * (self.reach - above - label.tall / 2.0);
        label.corner = (middle - along * label.wide / 2.0 + out * label.tall / 2.0).into();
        label.right = along.into();
        label.up = (-out).into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec3 = Vec3::new(4.0, 2.0, 3.0);

    #[test]
    fn a_name_on_a_face_is_written_on_the_side_the_eye_is_on() {
        let plate = plate(Shape::Unit, false);
        let center = Vec3::new(10.0, 5.0, -2.0);
        let front = plate.board(center, SIZE, 0.5, center + Vec3::Z * 9.0, Vec3::X, Vec3::Y);
        assert_eq!((front.right, front.up, front.facing()), (Vec3::X, Vec3::Y, Vec3::Z));
        assert!(front.corner.z > center.z + SIZE.z / 2.0, "it lies proud of the face");
        assert!(front.corner.x > center.x - 2.0 && front.at(front.wide, front.tall).x < center.x + 2.0);
        assert!(front.corner.y > center.y - 1.0 && front.at(front.wide, front.tall).y < center.y + 1.0);
        let back = plate.board(center, SIZE, 0.5, center - Vec3::Z * 9.0, Vec3::X, Vec3::Y);
        assert_eq!((back.right, back.facing()), (Vec3::NEG_X, Vec3::NEG_Z), "from behind it reads the other way round");
        assert_eq!((back.wide, back.tall), (front.wide, front.tall));
        assert!((back.middle().z - center.z + (front.middle().z - center.z)).abs() < 1e-5);
        assert!((back.middle().x - center.x + (front.middle().x - center.x)).abs() < 1e-5);
    }

    #[test]
    fn a_name_on_a_floor_lies_flat_and_reads_from_the_eyes_side() {
        let plate = plate(Shape::Box, true);
        let size = Vec3::new(30.0, 0.4, 24.0);
        let ahead = plate.board(Vec3::ZERO, size, 0.4, Vec3::new(0.0, 20.0, 40.0), Vec3::X, Vec3::Y);
        assert_eq!((ahead.right, ahead.up, ahead.facing()), (Vec3::X, Vec3::NEG_Z, Vec3::Y));
        assert!((ahead.corner.y - 0.2).abs() < 1e-5, "on the floor");
        assert!(ahead.corner.z < 12.0 && ahead.at(0.0, ahead.tall).z > 12.0 - 5.5 * 0.4, "along its front");
        let behind = plate.board(Vec3::ZERO, size, 0.4, Vec3::new(0.0, 20.0, -40.0), Vec3::X, Vec3::Y);
        assert_eq!((behind.right, behind.up, behind.facing()), (Vec3::NEG_X, Vec3::Z, Vec3::Y));
        assert!((behind.middle() - ahead.middle()).length() < 1e-4, "the same place, turned round");
    }

    #[test]
    fn the_name_of_round_ground_lies_round_its_shore_on_the_side_the_eye_is_on() {
        let plate = plate(Shape::Isle, true);
        assert_eq!(plate.lies, Lies::Rim);
        let (center, size) = (Vec3::new(5.0, 3.0, -2.0), Vec3::new(40.0, 6.0, 40.0));
        let bend = plate.bend(center, size, 0.5).unwrap();
        assert!(bend.middle.distance(Vec3::new(5.0, 0.53 * 0.5, -2.0)) < 1e-5, "the writing lies just over the floor");
        assert!(bend.reach < 20.0 && bend.reach > 20.0 * (1.0 - Shape::SHORE), "outside the mark, inside the rim");
        for eye in [Vec3::new(5.0, 30.0, 80.0), Vec3::new(-90.0, 20.0, -2.0), Vec3::new(60.0, 10.0, -50.0)] {
            let board = plate.board(center, size, 0.5, eye, Vec3::X, Vec3::Y);
            let toward = Vec3::new(eye.x - center.x, 0.0, eye.z - center.z).normalize();
            assert!((board.facing() - Vec3::Y).length() < 1e-5, "it lies flat");
            assert!((board.up + toward).length() < 1e-5, "its letters stand away from the eye");
            let out = board.at(board.wide / 2.0, 0.0) - bend.middle;
            assert!((out - toward * bend.reach).length() < 1e-3, "it touches the shore where the eye is nearest");
            assert!(board.tall < 20.0 * Shape::SHORE && board.wide < bend.reach * 2.0);
            let mut letters = [0.0, 0.5, 1.0].map(|part| Label {
                corner: board.at(part * (board.wide - 0.4), 0.1).into(),
                wide: 0.4,
                right: board.right.into(),
                tall: 0.6,
                up: board.up.into(),
                ..Default::default()
            });
            letters.iter_mut().for_each(|letter| bend.seat(&board, letter));
            for letter in &letters {
                let foot = Vec3::from(letter.corner) + Vec3::from(letter.right) * 0.2 - bend.middle;
                assert!((foot.length() - (bend.reach - 0.1)).abs() < 1e-3, "every letter keeps its distance in");
                assert!((Vec3::from(letter.up) + foot.normalize()).length() < 1e-3, "and stands toward the middle");
                assert!(Vec3::from(letter.right).cross(Vec3::from(letter.up)).distance(Vec3::Y) < 1e-4);
            }
            let (first, last) = (Vec3::from(letters[0].up), Vec3::from(letters[2].up));
            let turned = first.dot(last).clamp(-1.0, 1.0).acos();
            let wanted = (board.wide - 0.4) / (bend.reach - board.tall / 2.0);
            assert!((turned - wanted).abs() < 1e-3, "the length of the writing is a length of the circle");
            assert!((Vec3::from(letters[1].up) - board.up).length() < 1e-4, "the middle of it stays where it was");
        }
    }

    #[test]
    fn round_ground_that_is_shut_carries_its_name_across_its_top_turned_to_the_eye() {
        let plate = plate(Shape::Plot, false);
        assert_eq!(plate.lies, Lies::Top);
        let (center, size) = (Vec3::new(3.0, 0.4, 7.0), Vec3::new(20.0, 0.8, 20.0));
        assert!(plate.bend(center, size, 0.5).is_none());
        let right = Vec3::new(0.6, 0.0, -0.8);
        let board = plate.board(center, size, 0.5, Vec3::new(40.0, 30.0, 40.0), right, Vec3::Y);
        assert_eq!((board.right, board.facing()), (right, Vec3::Y), "it reads level, whichever way the eye looks");
        assert!((board.middle() - Vec3::new(3.0, 0.8 + 0.03 * 0.5, 7.0)).length() < 1e-4, "across its middle");
        assert!(Vec3::new(board.wide, 0.0, board.tall).length() / 2.0 < 10.0, "and stays on the disc");
        let tilted = plate.board(center, size, 0.5, Vec3::ZERO, Vec3::new(0.0, 0.6, 0.8), Vec3::Y);
        assert_eq!(tilted.right, Vec3::Z, "a right that leans is laid flat");
    }

    #[test]
    fn a_card_is_written_upward_and_what_floats_has_a_board_that_faces_the_eye() {
        let card = plate(Shape::Card, false).board(
            Vec3::ZERO,
            Vec3::new(0.15, 0.3, 0.6),
            0.15,
            Vec3::Z * 5.0,
            Vec3::X,
            Vec3::Y,
        );
        assert_eq!((card.right, card.up, card.facing()), (Vec3::Y, Vec3::NEG_X, Vec3::Z));
        assert!(card.wide > card.tall, "the long way of the writing is the tall way of the card");
        let (right, up) = (Vec3::new(0.8, 0.0, -0.6), Vec3::new(0.0, 1.0, 0.0));
        let hub = plate(Shape::Hub, false).board(Vec3::Y * 9.0, Vec3::new(1.5, 0.55, 1.5), 0.55, Vec3::ZERO, right, up);
        assert_eq!((hub.right, hub.up), (right, up));
        assert!(hub.middle().y > 9.0 + 0.275, "over the hub");
        assert!((hub.middle().x).abs() < 1e-5 && hub.wide > 1.5);
    }

    #[test]
    fn a_machine_is_named_on_its_face_and_a_token_on_a_board_as_wide_as_it_is_broad() {
        let size = Vec3::new(1.2, 1.5, 0.4);
        let plate_of = plate(Shape::Server, false);
        assert_eq!(plate_of.lies, Lies::Face);
        for eye in [Vec3::Z * 9.0, Vec3::NEG_Z * 9.0] {
            let board = plate_of.board(Vec3::ZERO, size, 0.4, eye, Vec3::X, Vec3::Y);
            let (low, high) = (board.corner, board.at(board.wide, board.tall));
            assert!(low.x.min(high.x) > -0.6 && low.x.max(high.x) < 0.6, "across its face");
            assert!(low.y > -0.75 && high.y < 0.75 && board.tall > 0.05);
            assert_eq!(board.facing().z, eye.z.signum(), "on the side the eye is on");
        }
        let tokens = [Shape::Bolt, Shape::Clock, Shape::Dish, Shape::Shield, Shape::Chip, Shape::Bucket, Shape::Disk];
        let more = [Shape::Silo, Shape::Belt, Shape::Mast, Shape::Shelf, Shape::Lock, Shape::Sheet, Shape::Badge];
        for shape in tokens.into_iter().chain(more).chain([Shape::Pawn, Shape::Dial, Shape::Plan]) {
            assert_eq!(plate(shape, false).lies, Lies::Beyond, "{shape:?}");
        }
        // The name of a token stands beyond its far edge and over its top, wherever the eye is.
        let token = Vec3::new(1.5, 0.34, 1.5);
        for eye in [Vec3::new(0.0, 6.0, 9.0), Vec3::new(-9.0, 4.0, 0.0), Vec3::new(5.0, 9.0, -5.0)] {
            let ahead = (Vec3::ZERO - eye).normalize();
            let right = ahead.cross(Vec3::Y).normalize();
            let board = plate(Shape::Bucket, false).board(Vec3::ZERO, token, 0.34, eye, right, right.cross(ahead));
            let away = Vec3::new(-eye.x, 0.0, -eye.z).normalize();
            let foot = board.at(board.wide / 2.0, 0.0);
            assert!((foot - (away * 0.75 + Vec3::Y * 0.17)).length() < 1e-4, "from {eye}: its foot is on the far edge");
            assert!(board.at(board.wide / 2.0, board.tall).y > foot.y, "and it stands up from there");
        }
        let over = |size: Vec3| plate(Shape::Hub, false).board(Vec3::ZERO, size, 0.9, Vec3::Z, Vec3::X, Vec3::Y);
        let (long, square) = (over(Vec3::new(4.0, 0.9, 1.0)), over(Vec3::new(2.0, 0.9, 2.0)));
        assert!((long.wide - square.wide).abs() < 1e-5, "a long thing's board is no wider than a square one's");
        assert!((square.wide - 2.6).abs() < 1e-5 && long.wide < 4.0);
    }

    #[test]
    fn every_shape_has_a_plate_with_room_to_write() {
        for shape in Shape::ALL {
            for open in [false, true] {
                let kind_size = Vec3::new(1.6, 1.2, 1.4);
                let board =
                    plate(shape, open).board(Vec3::ZERO, kind_size, 0.2, Vec3::new(3.0, 4.0, 9.0), Vec3::X, Vec3::Y);
                assert!(
                    board.wide > 0.05 && board.tall > 0.02,
                    "{shape:?} open {open}: {} by {}",
                    board.wide,
                    board.tall
                );
            }
        }
    }
}
