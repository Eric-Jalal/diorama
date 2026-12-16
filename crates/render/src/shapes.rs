//! The shapes, each built once for any size. Sizes below are in units: parts of the smallest side
//! the thing's kind declares.

use crate::Board;
use crate::mesh::paint::*;
use crate::mesh::{Mesh, P, Vertex, hoop, p, ring};
use diorama_model::Shape;
use glam::Vec3;
use std::ops::Range;

/// Every shape, closed and open, in one vertex buffer.
pub struct Shapes {
    pub vertices: Vec<Vertex>,
    ranges: Vec<Range<u32>>,
}

/// How many meshes there are: each shape closed and open.
pub const MESHES: usize = Shape::ALL.len() * 2;

/// The mesh a shape is drawn with.
pub fn mesh_of(shape: Shape, open: bool) -> usize {
    shape as usize * 2 + open as usize
}

impl Shapes {
    pub fn build() -> Shapes {
        let mut shapes = Shapes { vertices: Vec::new(), ranges: Vec::new() };
        for shape in Shape::ALL {
            shapes.add(|mesh| closed(shape, mesh));
            shapes.add(|mesh| opened(shape, mesh));
        }
        shapes
    }

    pub fn range(&self, mesh: usize) -> Range<u32> {
        self.ranges[mesh].clone()
    }

    fn add(&mut self, build: impl FnOnce(&mut Mesh)) {
        let mut mesh = Mesh::default();
        build(&mut mesh);
        let start = self.vertices.len() as u32;
        self.vertices.extend(mesh.vertices);
        self.ranges.push(start..self.vertices.len() as u32);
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
        Shape::Rack => rack(mesh),
        Shape::Unit => unit(mesh),
        Shape::Crate => container(mesh),
        Shape::Clip => clip(mesh),
        Shape::Card => card(mesh),
        Shape::Hall => hall(mesh),
        Shape::Hub => hub(mesh),
        Shape::Gate => gate(mesh),
        Shape::Plot => land(mesh, true, true),
        Shape::Plaza => land(mesh, true, false),
        Shape::Tower => tower(mesh),
        Shape::Globe => globe(mesh),
        Shape::Drum => drum(mesh),
        Shape::Laptop => laptop(mesh),
        Shape::Cloud => cloud(mesh),
    }
}

fn opened(shape: Shape, mesh: &mut Mesh) {
    match shape {
        Shape::Rack => rack_open(mesh),
        Shape::Unit => unit_open(mesh),
        Shape::Hall => hall_open(mesh),
        Shape::Plot => land(mesh, false, true),
        Shape::Plaza => land(mesh, false, false),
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

/// A closed cabinet: a slatted door between a lamp and a gauge, and a plate for its name above.
fn rack(mesh: &mut Mesh) {
    mesh.paint(BODY).bevel(LOW, HIGH, 0.03);
    mesh.paint(TRAY).slab(p([-0.5, -0.5, 0.5], [0.08, 0.07, 0.0]), p([0.5, 0.5, 0.5], [-0.08, -0.48, 0.012]));
    mesh.paint(VENT).slab(p([-0.5, -0.5, -0.5], [0.08, 0.07, -0.012]), p([0.5, 0.5, -0.5], [-0.08, -0.07, 0.0]));
    mesh.paint(PLATE).slab(p([-0.5, 0.5, 0.5], [0.05, -0.43, 0.0]), p([0.5, 0.5, 0.5], [-0.05, -0.05, 0.014]));
    mesh.paint(PLATE).slab(p([-0.5, 0.5, -0.5], [0.05, -0.43, -0.014]), p([0.5, 0.5, -0.5], [-0.05, -0.05, 0.0]));
    mesh.paint(LAMP).slab(p([-0.5, -0.5, 0.5], [0.025, 0.07, 0.0]), p([-0.5, 0.5, 0.5], [0.055, -0.48, 0.02]));
    mesh.paint(GAUGE)
        .along(1)
        .slab(p([0.5, -0.5, 0.5], [-0.055, 0.07, 0.0]), p([0.5, 0.5, 0.5], [-0.025, -0.48, 0.02]));
}

/// An open rack: a plinth, four posts and a top frame, with the name plate front and back. The
/// floor is 0.06 thick, the posts stand inside a rim of 0.1, and the plate fills a head of 0.46.
fn rack_open(mesh: &mut Mesh) {
    const POST: f32 = 0.055;
    mesh.paint(TRAY).bevel(LOW, p([0.5, -0.5, 0.5], [0.0, 0.06, 0.0]), 0.012);
    mesh.paint(BODY);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        mesh.slab(p([0.5 * x, -0.5, 0.5 * z], [-x * POST, 0.06, -z * POST]), p([0.5 * x, 0.5, 0.5 * z], [0.0; 3]));
    }
    for z in [-1.0, 1.0] {
        mesh.slab(p([-0.5, 0.5, 0.5 * z], [POST, -POST, -z * POST]), p([0.5, 0.5, 0.5 * z], [-POST, 0.0, 0.0]));
    }
    for x in [-1.0, 1.0] {
        mesh.slab(p([0.5 * x, 0.5, -0.5], [-x * POST, -POST, POST]), p([0.5 * x, 0.5, 0.5], [0.0, 0.0, -POST]));
    }
    mesh.paint(PLATE);
    for z in [-1.0, 1.0] {
        mesh.slab(p([-0.5, 0.5, 0.5 * z], [POST, -0.44, -z * 0.03]), p([0.5, 0.5, 0.5 * z], [-POST, -POST, z * 0.006]));
    }
    mesh.paint(LAMP).slab(p([-0.5, 0.5, 0.5], [0.085, -0.36, 0.006]), p([-0.5, 0.5, 0.5], [0.155, -0.14, 0.022]));
    mesh.paint(GAUGE)
        .along(0)
        .slab(p([-0.5, 0.5, 0.5], [0.2, -0.425, 0.006]), p([0.5, 0.5, 0.5], [-0.085, -0.395, 0.016]));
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

/// A hall seen from far off: a slab with a tiled top and a line of light around it.
fn hall(mesh: &mut Mesh) {
    mesh.paint(BODY).bevel(LOW, HIGH, 0.12);
    mesh.paint(FLOOR).slab(p([-0.5, 0.5, -0.5], [0.5, 0.0, 0.5]), p([0.5, 0.5, 0.5], [-0.5, 0.012, -0.5]));
    border(mesh, 0.5, 0.012);
}

/// The floor of a hall, 0.5 thick: tiles, and a line of light set in from its edge.
fn hall_open(mesh: &mut Mesh) {
    mesh.paint(FLOOR).bevel(LOW, p([0.5, -0.5, 0.5], [0.0, 0.5, 0.0]), 0.1);
    border(mesh, -0.5, 0.5);
}

/// A line of light around a floor: `anchor` and `lift` say how high the floor's top is.
fn border(mesh: &mut Mesh, anchor: f32, lift: f32) {
    const INSET: f32 = 0.7;
    const WIDE: f32 = 0.09;
    let (low, high) = (lift, lift + 0.025);
    mesh.paint(ACCENT);
    for z in [-1.0, 1.0] {
        let ends = (
            p([-0.5, anchor, 0.5 * z], [INSET, low, -z * (INSET + WIDE)]),
            p([0.5, anchor, 0.5 * z], [-INSET, high, -z * INSET]),
        );
        mesh.slab(ends.0, ends.1);
    }
    for x in [-1.0, 1.0] {
        let ends = (
            p([0.5 * x, anchor, -0.5], [-x * (INSET + WIDE), low, INSET + WIDE]),
            p([0.5 * x, anchor, 0.5], [-x * INSET, high, -INSET - WIDE]),
        );
        mesh.slab(ends.0, ends.1);
    }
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

/// A piece of ground that marks off a network, 0.5 thick. Walled, it is a network one must be let
/// into: a low wall with a line of light along its top, and a mat in front of it for its name.
/// Open, it has only a dashed line round it.
/// From far off (`shut`) it is the block of everything in it, with its top marked the same way.
fn land(mesh: &mut Mesh, shut: bool, walled: bool) {
    const WALL: f32 = 0.6;
    const TALL: f32 = 3.6;
    /// The wall at the front stands this far back, behind the mat the name is written on.
    const MAT: f32 = 6.0;
    let (anchor, top) = if shut { (0.5, 0.0) } else { (-0.5, 0.5) };
    if shut {
        mesh.paint(TRAY).bevel(LOW, HIGH, 0.12);
        mesh.paint(GROUND).slab(p([-0.5, 0.5, -0.5], [0.3, 0.0, 0.3]), p([0.5, 0.5, 0.5], [-0.3, 0.012, -0.3]));
    } else {
        mesh.paint(GROUND).bevel(LOW, p([0.5, -0.5, 0.5], [0.0, 0.5, 0.0]), 0.1);
    }
    if walled && !shut {
        let mut wall = |inner: P, outer: P| {
            mesh.paint(TRAY).slab(inner, outer);
            mesh.paint(ACCENT).slab(inner.lifted(TALL - 0.5), outer.lifted(0.16));
        };
        wall(p([-0.5, -0.5, -0.5], [0.0, 0.5, 0.0]), p([0.5, -0.5, -0.5], [0.0, TALL, WALL]));
        wall(p([-0.5, -0.5, 0.5], [0.0, 0.5, -MAT - WALL]), p([0.5, -0.5, 0.5], [0.0, TALL, -MAT]));
        for x in [-1.0, 1.0] {
            let inner = p([0.5 * x, -0.5, -0.5], [-x * WALL, 0.5, WALL]);
            wall(inner, p([0.5 * x, -0.5, 0.5], [0.0, TALL, -MAT - WALL]));
        }
        return;
    }
    let (inset, wide) = (if walled { 0.9 } else { 1.1 }, 0.24);
    mesh.paint(if walled { ACCENT } else { DASH });
    for z in [-1.0, 1.0] {
        let near = p([-0.5, anchor, 0.5 * z], [inset, top + 0.012, -z * (inset + wide)]);
        mesh.along(0).slab(near, p([0.5, anchor, 0.5 * z], [-inset, top + 0.04, -z * inset]));
    }
    for x in [-1.0, 1.0] {
        let near = p([0.5 * x, anchor, -0.5], [-x * (inset + wide), top + 0.012, inset + wide]);
        mesh.along(2).slab(near, p([0.5 * x, anchor, 0.5], [-x * inset, top + 0.04, -inset - wide]));
    }
    mesh.along(0);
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
}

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

const fn ground(low: P, high: P) -> Plate {
    Plate { low, high, lies: Lies::Floor, upright: false }
}

/// Where the shape, closed or open, carries its name. The plates lie on the parts the shapes
/// above paint as plates.
pub fn plate(shape: Shape, open: bool) -> Plate {
    let board = Plate { low: LOW, high: HIGH, lies: Lies::Board, upright: false };
    match (shape, open) {
        (Shape::Rack, false) => face(p([-0.5, 0.5, 0.5], [0.1, -0.4, 0.014]), p([0.5, 0.5, 0.5], [-0.1, -0.08, 0.014])),
        (Shape::Rack, true) => {
            face(p([-0.5, 0.5, 0.5], [0.2, -0.375, 0.006]), p([0.5, 0.5, 0.5], [-0.085, -0.08, 0.006]))
        }
        (Shape::Unit, false) => {
            face(p([-0.5, -0.5, 0.5], [0.33, 0.19, 0.012]), p([0.5, 0.5, 0.5], [-0.2, -0.11, 0.012]))
        }
        (Shape::Unit, true) => face(p([-0.5, 0.5, 0.5], [0.27, -0.26, 0.0]), p([0.5, 0.5, 0.5], [-0.07, -0.05, 0.0])),
        (Shape::Hall, false) => ground(p([-0.5, 0.5, 0.5], [1.2, 0.03, -3.3]), p([0.5, 0.5, 0.5], [-1.2, 0.03, -1.0])),
        (Shape::Hall, true) => ground(p([-0.5, -0.5, 0.5], [1.2, 0.53, -3.3]), p([0.5, -0.5, 0.5], [-1.2, 0.53, -1.0])),
        (Shape::Plot | Shape::Plaza, false) => {
            ground(p([-0.5, 0.5, 0.5], [2.4, 0.03, -5.9]), p([0.5, 0.5, 0.5], [-2.4, 0.03, -1.9]))
        }
        (Shape::Plot | Shape::Plaza, true) => {
            ground(p([-0.5, -0.5, 0.5], [1.2, 0.53, -5.2]), p([0.5, -0.5, 0.5], [-1.2, 0.53, -0.9]))
        }
        (Shape::Crate, _) => face(p([-0.5, -0.5, 0.5], [0.33, 0.11, 0.006]), p([0.5, 0.5, 0.5], [-0.4, -0.11, 0.006])),
        (Shape::Clip, _) => face(p([-0.5, -0.5, 0.5], [0.13, 0.13, 0.008]), p([0.5, 0.5, 0.5], [-0.13, -0.13, 0.008])),
        (Shape::Card, _) => Plate {
            upright: true,
            ..face(p([-0.5, -0.5, 0.5], [0.22, 0.22, 0.012]), p([0.5, 0.5, 0.5], [-0.22, -0.85, 0.012]))
        },
        (Shape::Gate, _) => face(p([-0.5, 0.5, 0.5], [0.4, -0.4, 0.068]), p([0.5, 0.5, 0.5], [-0.12, -0.1, 0.068])),
        (Shape::Box, false) => face(p([-0.5, -0.5, 0.5], [0.1, 0.1, 0.0]), p([0.5, 0.5, 0.5], [-0.1, -0.38, 0.0])),
        (Shape::Box, true) | (_, true) => {
            ground(p([-0.5, 0.5, 0.5], [1.2, 0.0, -5.4]), p([0.5, 0.5, 0.5], [-1.2, 0.0, -1.0]))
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
                let wide = size.x.max(size.z) * 1.3;
                let tall = wide * 0.32;
                let middle = center + Vec3::Y * (size.y / 2.0 + tall * 0.66);
                Board { corner: middle - right * wide / 2.0 - up * tall / 2.0, right, up, wide, tall }
            }
        }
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
        let plate = plate(Shape::Hall, true);
        let size = Vec3::new(30.0, 4.0, 24.0);
        let ahead = plate.board(Vec3::ZERO, size, 0.4, Vec3::new(0.0, 20.0, 40.0), Vec3::X, Vec3::Y);
        assert_eq!((ahead.right, ahead.up, ahead.facing()), (Vec3::X, Vec3::NEG_Z, Vec3::Y));
        assert!((ahead.corner.y - (-2.0 + 0.53 * 0.4)).abs() < 1e-5, "just over the floor");
        assert!(ahead.corner.z < 12.0 && ahead.at(0.0, ahead.tall).z > 12.0 - 3.6 * 0.4, "inside the apron");
        let behind = plate.board(Vec3::ZERO, size, 0.4, Vec3::new(0.0, 20.0, -40.0), Vec3::X, Vec3::Y);
        assert_eq!((behind.right, behind.up, behind.facing()), (Vec3::NEG_X, Vec3::Z, Vec3::Y));
        assert!((behind.middle() - ahead.middle()).length() < 1e-4, "the same place, turned round");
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
