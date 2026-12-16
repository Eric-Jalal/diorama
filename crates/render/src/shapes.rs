//! The shapes, each built once for any size. Sizes below are in units: parts of the smallest side
//! the thing's kind declares.

use crate::mesh::paint::*;
use crate::mesh::{Mesh, P, Vertex, p, ring};
use diorama_model::Shape;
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
    }
}

fn opened(shape: Shape, mesh: &mut Mesh) {
    match shape {
        Shape::Rack => rack_open(mesh),
        Shape::Unit => unit_open(mesh),
        Shape::Hall => hall_open(mesh),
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

/// A closed cabinet: a slatted door between a lamp and a gauge, a plate for its name above.
fn rack(mesh: &mut Mesh) {
    mesh.paint(BODY).bevel(LOW, HIGH, 0.03);
    mesh.paint(VENT).slab(p([-0.5, -0.5, 0.5], [0.08, 0.07, 0.0]), p([0.5, 0.5, 0.5], [-0.08, -0.3, 0.012]));
    mesh.paint(VENT).slab(p([-0.5, -0.5, -0.5], [0.08, 0.07, -0.012]), p([0.5, 0.5, -0.5], [-0.08, -0.07, 0.0]));
    mesh.paint(PLATE).slab(p([-0.5, 0.5, 0.5], [0.05, -0.25, 0.0]), p([0.5, 0.5, 0.5], [-0.05, -0.05, 0.014]));
    mesh.paint(PLATE).slab(p([-0.5, 0.5, -0.5], [0.05, -0.25, -0.014]), p([0.5, 0.5, -0.5], [-0.05, -0.05, 0.0]));
    mesh.paint(LAMP).slab(p([-0.5, -0.5, 0.5], [0.025, 0.07, 0.0]), p([-0.5, 0.5, 0.5], [0.055, -0.3, 0.02]));
    mesh.paint(GAUGE).along(1).slab(p([0.5, -0.5, 0.5], [-0.055, 0.07, 0.0]), p([0.5, 0.5, 0.5], [-0.025, -0.3, 0.02]));
}

/// An open rack: a plinth, four posts and a top frame, with the name plate front and back. The
/// floor is 0.06 thick, the posts stand inside a rim of 0.1, and the plate fills a head of 0.27.
fn rack_open(mesh: &mut Mesh) {
    const POST: f32 = 0.055;
    mesh.paint(TRAY).bevel(LOW, p([0.5, -0.5, 0.5], [0.0, 0.06, 0.0]), 0.012);
    mesh.paint(BODY);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (inner, outer) =
            (p([0.5 * x, -0.5, 0.5 * z], [-x * POST, 0.06, -z * POST]), p([0.5 * x, 0.5, 0.5 * z], [0.0; 3]));
        mesh.slab(inner, outer);
    }
    for z in [-1.0, 1.0] {
        let (near, far) =
            (p([-0.5, 0.5, 0.5 * z], [POST, -POST, -z * POST]), p([0.5, 0.5, 0.5 * z], [-POST, 0.0, 0.0]));
        mesh.slab(near, far);
    }
    for x in [-1.0, 1.0] {
        let (near, far) =
            (p([0.5 * x, 0.5, -0.5], [-x * POST, -POST, POST]), p([0.5 * x, 0.5, 0.5], [0.0, 0.0, -POST]));
        mesh.slab(near, far);
    }
    for z in [-1.0, 1.0] {
        let plate =
            (p([-0.5, 0.5, 0.5 * z], [POST, -0.25, -z * 0.03]), p([0.5, 0.5, 0.5 * z], [-POST, -POST, z * 0.006]));
        mesh.paint(PLATE).slab(plate.0, plate.1);
    }
    mesh.paint(LAMP).slab(p([-0.5, 0.5, 0.5], [0.075, -0.2, 0.006]), p([-0.5, 0.5, 0.5], [0.135, -0.105, 0.022]));
    mesh.paint(GAUGE)
        .along(0)
        .slab(p([-0.5, 0.5, 0.5], [0.16, -0.24, 0.006]), p([0.5, 0.5, 0.5], [-0.075, -0.215, 0.016]));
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

/// An open unit: a drawer with its front off, so what it holds is seen. The floor is 0.07 thick.
fn unit_open(mesh: &mut Mesh) {
    const WALL: f32 = 0.03;
    mesh.paint(BODY).bevel(LOW, p([0.5, -0.5, 0.5], [0.0, 0.07, 0.0]), 0.015);
    mesh.slab(p([-0.5, -0.5, -0.5], [0.0, 0.07, 0.0]), p([-0.5, 0.5, 0.5], [WALL, 0.0, 0.0]));
    mesh.slab(p([0.5, -0.5, -0.5], [-WALL, 0.07, 0.0]), p([0.5, 0.5, 0.5], [0.0; 3]));
    mesh.slab(p([-0.5, -0.5, -0.5], [WALL, 0.07, 0.0]), p([0.5, 0.5, -0.5], [-WALL, 0.0, WALL]));
    mesh.paint(TRAY).slab(p([-0.5, -0.5, 0.5], [WALL, 0.07, -WALL]), p([0.5, -0.5, 0.5], [-WALL, 0.14, 0.0]));
    mesh.paint(LAMP).slab(p([-0.5, -0.5, 0.5], [0.06, 0.03, 0.0]), p([-0.5, -0.5, 0.5], [0.22, 0.11, 0.014]));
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
    mesh.paint(LAMP).slab(p([-0.5, 0.5, 0.5], [0.16, -0.36, 0.008]), p([-0.5, 0.5, 0.5], [0.32, -0.2, 0.024]));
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
    mesh.paint(LAMP).slab(p([0.0, 0.5, 0.5], [-0.22, -0.36, 0.06]), p([0.0, 0.5, 0.5], [0.22, -0.14, 0.085]));
}
