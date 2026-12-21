//! The kit shapes are built with.
//!
//! A shape is drawn at any size, so each of its points has two parts: an `anchor` inside the unit
//! cube, which is stretched to the size of the thing, and an `offset` in units, which is not. A post
//! at a corner is anchored to the corner and offset inward by its thickness: however wide the rack
//! becomes, the post stays as thick.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// What a surface is made of. The numbers are the ones `solid.wgsl` switches on.
pub mod paint {
    /// The thing's own colour.
    pub const BODY: u32 = 0;
    /// Brushed metal.
    pub const METAL: u32 = 2;
    /// A lamp in the colour of the thing's status.
    pub const LAMP: u32 = 3;
    /// A bar that fills with the thing's load.
    pub const GAUGE: u32 = 4;
    /// The thing's colour, corrugated.
    pub const RIB: u32 = 5;
    /// Dark slats.
    pub const VENT: u32 = 6;
    /// Dark and glossy.
    pub const GLASS: u32 = 7;
    /// The thing's colour, tiled.
    pub const FLOOR: u32 = 8;
    /// A matt black plate, for a name.
    pub const PLATE: u32 = 9;
    /// A light in the thing's own colour.
    pub const ACCENT: u32 = 10;
    /// The thing's colour, darker.
    pub const TRAY: u32 = 11;
    /// The thing's colour as ground: matt, with a sparse grid of dots.
    pub const GROUND: u32 = 12;
    /// A light in the thing's own colour, in dashes along the strip.
    pub const DASH: u32 = 13;
    /// Dark, with lines of latitude and longitude lit in the thing's own colour.
    pub const GLOBE: u32 = 14;
    /// Set on a vertex whose normal must follow the thing's size (round shapes that are stretched).
    pub const SCALED: u32 = 256;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub anchor: [f32; 3],
    pub offset: [f32; 3],
    pub normal: [f32; 3],
    pub along: [f32; 2],
    pub paint: u32,
}

#[cfg(test)]
impl Vertex {
    /// Where the vertex is for a thing of this size and unit, from the thing's centre.
    pub fn at(&self, size: Vec3, unit: f32) -> Vec3 {
        Vec3::from(self.anchor) * size + Vec3::from(self.offset) * unit
    }
}

/// A point of a shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct P {
    pub anchor: Vec3,
    pub offset: Vec3,
}

/// A point anchored at `anchor` (each part between -0.5 and 0.5) and moved by `offset` units.
pub const fn p(anchor: [f32; 3], offset: [f32; 3]) -> P {
    P { anchor: Vec3::from_array(anchor), offset: Vec3::from_array(offset) }
}

/// The size normals and windings are worked out at: a thing far larger than any of its details,
/// as things are. (A walled plot keeps a mat six units deep; a thing six units deep would have
/// its walls the wrong way round.)
const REFERENCE: Vec3 = Vec3::splat(40.0);

impl P {
    fn at(self) -> Vec3 {
        self.anchor * REFERENCE + self.offset
    }

    /// Where the point is for a thing of this size and unit, from the thing's middle.
    pub fn place(self, size: Vec3, unit: f32) -> Vec3 {
        self.anchor * size + self.offset * unit
    }

    fn moved(self, by: Vec3) -> P {
        P { anchor: self.anchor, offset: self.offset + by }
    }

    /// The same point, `by` units higher.
    pub fn lifted(self, by: f32) -> P {
        self.moved(Vec3::Y * by)
    }
}

/// Which way the surface between two rings faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Toward {
    Out,
    In,
    Up,
}

#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    paint: u32,
    /// The axis a gauge fills along, and dashes run along.
    axis: usize,
    /// That axis as it is written into the vertices of the slab being built; 3 for what runs
    /// round the upright axis.
    strip: f32,
}

impl Mesh {
    pub fn paint(&mut self, paint: u32) -> &mut Mesh {
        self.paint = paint;
        self
    }

    pub fn along(&mut self, axis: usize) -> &mut Mesh {
        self.axis = axis;
        self
    }

    /// A triangle that faces `toward`; `normals` are given for a smooth surface.
    fn triangle(&mut self, corners: [(P, f32); 3], toward: Vec3, normals: Option<[Vec3; 3]>) {
        let [a, mut b, mut c] = corners;
        let mut normals = normals;
        let mut face = (b.0.at() - a.0.at()).cross(c.0.at() - a.0.at());
        if face.length_squared() < 1e-12 {
            return;
        }
        if face.dot(toward) < 0.0 {
            (b, c) = (c, b);
            face = -face;
            normals = normals.map(|[first, second, third]| [first, third, second]);
        }
        let normals = normals.unwrap_or([face.normalize(); 3]);
        for ((point, along), normal) in [a, b, c].into_iter().zip(normals) {
            self.vertices.push(Vertex {
                anchor: point.anchor.into(),
                offset: point.offset.into(),
                normal: normal.into(),
                along: [along, self.strip],
                paint: self.paint,
            });
        }
    }

    fn quad(&mut self, corners: [(P, f32); 4], toward: Vec3, normals: Option<[Vec3; 4]>) {
        let [a, b, c, d] = corners;
        self.triangle([a, b, c], toward, normals.map(|[na, nb, nc, _]| [na, nb, nc]));
        self.triangle([a, c, d], toward, normals.map(|[na, _, nc, nd]| [na, nc, nd]));
    }

    /// A box with square edges between two points, given in either order.
    pub fn slab(&mut self, one: P, other: P) -> &mut Mesh {
        let (low, high) = ordered(one, other);
        let filled = self.axis;
        let corner = |pick: [usize; 3]| {
            let part = |axis: usize, of: fn(P) -> Vec3| [of(low)[axis], of(high)[axis]][pick[axis]];
            let point = P {
                anchor: Vec3::new(part(0, |p| p.anchor), part(1, |p| p.anchor), part(2, |p| p.anchor)),
                offset: Vec3::new(part(0, |p| p.offset), part(1, |p| p.offset), part(2, |p| p.offset)),
            };
            (point, pick[filled] as f32)
        };
        self.strip = filled as f32;
        for axis in 0..3 {
            let (second, third) = ((axis + 1) % 3, (axis + 2) % 3);
            for side in 0..2 {
                let at = |one: usize, other: usize| {
                    let mut pick = [0; 3];
                    (pick[axis], pick[second], pick[third]) = (side, one, other);
                    pick
                };
                let corners = [at(0, 0), at(1, 0), at(1, 1), at(0, 1)].map(corner);
                let mut toward = Vec3::ZERO;
                toward[axis] = if side == 0 { -1.0 } else { 1.0 };
                self.quad(corners, toward, None);
            }
        }
        self
    }

    /// A box whose edges are cut off by `cut` units, so that every edge catches the light.
    pub fn bevel(&mut self, one: P, other: P, cut: f32) -> &mut Mesh {
        let (low, high) = ordered(one, other);
        let filled = self.axis;
        let sign = |pick: usize| if pick == 0 { -1.0 } else { 1.0 };
        // The corner `pick` as it lies on the face across `axis`: moved inward along the other two.
        let on = |pick: [usize; 3], axis: usize| {
            let part = |at: usize, of: fn(P) -> Vec3| [of(low)[at], of(high)[at]][pick[at]];
            let mut point = P {
                anchor: Vec3::new(part(0, |p| p.anchor), part(1, |p| p.anchor), part(2, |p| p.anchor)),
                offset: Vec3::new(part(0, |p| p.offset), part(1, |p| p.offset), part(2, |p| p.offset)),
            };
            for other in (0..3).filter(|&other| other != axis) {
                point.offset[other] -= sign(pick[other]) * cut;
            }
            (point, pick[filled] as f32)
        };
        let picks = |fixed: &[(usize, usize)]| {
            let mut found = Vec::new();
            for bits in 0..8usize {
                let pick = [bits & 1, (bits >> 1) & 1, (bits >> 2) & 1];
                if fixed.iter().all(|&(axis, side)| pick[axis] == side) {
                    found.push(pick);
                }
            }
            found
        };
        for axis in 0..3 {
            for side in 0..2 {
                let around = picks(&[(axis, side)]);
                let corners = [around[0], around[1], around[3], around[2]].map(|pick| on(pick, axis));
                let mut toward = Vec3::ZERO;
                toward[axis] = sign(side);
                self.quad(corners, toward, None);
            }
        }
        for (first, second) in [(0, 1), (1, 2), (0, 2)] {
            for bits in 0..4usize {
                let sides = [(first, bits & 1), (second, bits >> 1)];
                let ends = picks(&sides);
                let corners = [on(ends[0], first), on(ends[1], first), on(ends[1], second), on(ends[0], second)];
                let mut toward = Vec3::ZERO;
                (toward[first], toward[second]) = (sign(sides[0].1), sign(sides[1].1));
                self.quad(corners, toward, None);
            }
        }
        for pick in picks(&[]) {
            let toward = Vec3::new(sign(pick[0]), sign(pick[1]), sign(pick[2]));
            self.triangle([on(pick, 0), on(pick, 1), on(pick, 2)], toward, None);
        }
        self
    }

    /// A round bar between two points, `radius` units thick.
    pub fn rod(&mut self, start: P, end: P, radius: f32, sides: usize) -> &mut Mesh {
        let axis = (end.at() - start.at()).normalize();
        let aside = axis.any_orthonormal_vector();
        let across = axis.cross(aside);
        let spoke = |side: usize| {
            let (sin, cos) = (side as f32 / sides as f32 * TAU).sin_cos();
            aside * cos + across * sin
        };
        for side in 0..sides {
            let (here, next) = (spoke(side), spoke(side + 1));
            let rim = |point: P, out: Vec3| (point.moved(out * radius), 0.0);
            let corners = [rim(start, here), rim(start, next), rim(end, next), rim(end, here)];
            self.quad(corners, here + next, Some([here, next, next, here]));
            self.triangle([(start, 0.0), rim(start, here), rim(start, next)], -axis, None);
            self.triangle([(end, 0.0), rim(end, here), rim(end, next)], axis, None);
        }
        self
    }

    /// The wall between two rings.
    pub fn band(&mut self, low: &[P], high: &[P], smooth: bool) -> &mut Mesh {
        let out = |point: P| Vec3::new(point.anchor.x, 0.0, point.anchor.z).normalize();
        for side in 0..low.len() {
            let next = (side + 1) % low.len();
            let corners = [low[side], low[next], high[next], high[side]];
            let normals = smooth.then(|| corners.map(out));
            self.quad(corners.map(|corner| (corner, 0.0)), out(low[side]) + out(low[next]), normals);
        }
        self
    }

    /// Marks what is built next as running round the upright axis: dashes on it follow the circle.
    pub fn around(&mut self) -> &mut Mesh {
        self.strip = 3.0;
        self
    }

    /// The surface between two rings of as many points, facing one way all round: the top of a
    /// strip that runs round, or its inner wall.
    pub fn span(&mut self, one: &[P], other: &[P], toward: Toward) -> &mut Mesh {
        let out = |point: P| Vec3::new(point.anchor.x, 0.0, point.anchor.z).normalize();
        for side in 0..one.len() {
            let next = (side + 1) % one.len();
            let way = match toward {
                Toward::Out => out(one[side]) + out(one[next]),
                Toward::In => -out(one[side]) - out(one[next]),
                Toward::Up => Vec3::Y,
            };
            let corners = [one[side], one[next], other[next], other[side]];
            self.quad(corners.map(|corner| (corner, 0.0)), way, None);
        }
        self
    }

    /// The flat end of a ring.
    pub fn cap(&mut self, ring: &[P], up: bool) -> &mut Mesh {
        let sum = ring.iter().fold((Vec3::ZERO, Vec3::ZERO), |sum, point| (sum.0 + point.anchor, sum.1 + point.offset));
        let middle = P { anchor: sum.0 / ring.len() as f32, offset: sum.1 / ring.len() as f32 };
        for side in 0..ring.len() {
            let corners = [middle, ring[side], ring[(side + 1) % ring.len()]];
            self.triangle(corners.map(|corner| (corner, 0.0)), if up { Vec3::Y } else { Vec3::NEG_Y }, None);
        }
        self
    }

    /// A ball that fills the box.
    pub fn ball(&mut self) -> &mut Mesh {
        self.orb(Vec3::ZERO, 0.5)
    }

    /// A ball in a part of the box: its middle at `middle` of the box, `reach` of the box across.
    pub fn orb(&mut self, middle: Vec3, reach: f32) -> &mut Mesh {
        let (rings, sides) = (16, 32);
        // The poles are given exactly, so that the slivers that meet there have no area at all.
        let point = |ring: usize, side: usize| {
            let (tilt, turn) = (ring as f32 / rings as f32 * PI, side as f32 / sides as f32 * TAU);
            match ring {
                0 => Vec3::Y,
                last if last == rings => Vec3::NEG_Y,
                _ => Vec3::new(tilt.sin() * turn.cos(), tilt.cos(), tilt.sin() * turn.sin()),
            }
        };
        for ring in 0..rings {
            for side in 0..sides {
                let corners =
                    [point(ring, side), point(ring, side + 1), point(ring + 1, side + 1), point(ring + 1, side)];
                let outward = corners.iter().sum::<Vec3>();
                let placed = corners.map(|corner| (P { anchor: middle + corner * reach, offset: Vec3::ZERO }, 0.0));
                self.quad(placed, outward, Some(corners));
            }
        }
        self
    }

    /// A box with eight free corners. `low` is its bottom and `high` its top, each given round
    /// the same way.
    pub fn hull(&mut self, low: [P; 4], high: [P; 4]) -> &mut Mesh {
        let all = low.iter().chain(&high).fold(Vec3::ZERO, |sum, point| sum + point.at()) / 8.0;
        let mut sides = vec![low, high];
        sides.extend((0..4).map(|at| [low[at], low[(at + 1) % 4], high[(at + 1) % 4], high[at]]));
        for corners in sides {
            let middle = corners.iter().fold(Vec3::ZERO, |sum, point| sum + point.at()) / 4.0;
            self.quad(corners.map(|corner| (corner, 0.0)), middle - all, None);
        }
        self
    }

    /// Eight faces, a point on each axis.
    pub fn gem(&mut self) -> &mut Mesh {
        for x in [-0.5, 0.5] {
            for y in [-0.5, 0.5] {
                for z in [-0.5, 0.5] {
                    let corners = [Vec3::X * x, Vec3::Y * y, Vec3::Z * z];
                    let placed = corners.map(|corner| (P { anchor: corner, offset: Vec3::ZERO }, 0.0));
                    self.triangle(placed, Vec3::new(x, y, z), None);
                }
            }
        }
        self
    }
}

/// Two opposite corners of a box as its low corner and its high corner.
fn ordered(one: P, other: P) -> (P, P) {
    let (first, second) = (one.at(), other.at());
    let corner = |low: bool| {
        let mut point = one;
        for axis in 0..3 {
            if (first[axis] <= second[axis]) != low {
                (point.anchor[axis], point.offset[axis]) = (other.anchor[axis], other.offset[axis]);
            }
        }
        point
    };
    (corner(true), corner(false))
}

/// A ring of points around the upright axis: at height `anchor` of the box plus `lift` units, on the
/// rim of the box moved outward by `out` units.
pub fn ring(sides: usize, anchor: f32, lift: f32, out: f32) -> Vec<P> {
    hoop(sides, 0.5, anchor, lift, out)
}

/// A ring that reaches `reach` of the box from the axis (0.5 is the rim). A ring whose sides come
/// in fours is turned so that a flat side, not a corner, faces the front.
pub fn hoop(sides: usize, reach: f32, anchor: f32, lift: f32, out: f32) -> Vec<P> {
    let turned = if sides.is_multiple_of(4) { 0.5 } else { 0.0 };
    (0..sides)
        .map(|side| {
            let (sin, cos) = ((side as f32 + turned) / sides as f32 * TAU).sin_cos();
            P { anchor: Vec3::new(cos * reach, anchor, sin * reach), offset: Vec3::new(cos * out, lift, sin * out) }
        })
        .collect()
}

/// A ring round the rim of the box with its corners rounded: at height `anchor` of the box plus
/// `lift` units, `inset` units in from the rim, each corner a quarter circle of `radius` units.
/// However the box is stretched, the corners stay as round.
pub fn rounded(anchor: f32, lift: f32, inset: f32, radius: f32) -> Vec<P> {
    const STEPS: usize = 6;
    let mut ring = Vec::with_capacity(4 * (STEPS + 1));
    for (corner, (x, z)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
        for step in 0..=STEPS {
            let (sin, cos) = ((corner as f32 + step as f32 / STEPS as f32) * FRAC_PI_2).sin_cos();
            let middle = inset + radius;
            ring.push(P {
                anchor: Vec3::new(0.5 * x, anchor, 0.5 * z),
                offset: Vec3::new(cos * radius - x * middle, lift, sin * radius - z * middle),
            });
        }
    }
    ring
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::{MESHES, Shapes};

    #[test]
    fn every_shape_faces_outward_at_any_size_and_keeps_to_its_box() {
        let shapes = Shapes::build();
        for mesh in 0..MESHES {
            let range = shapes.range(mesh);
            let vertices = &shapes.vertices[range.start as usize..range.end as usize];
            assert!(
                vertices.len() >= 24 && vertices.len().is_multiple_of(3),
                "mesh {mesh}: {} vertices",
                vertices.len()
            );
            for (size, unit) in
                [(Vec3::splat(24.0), 1.0), (Vec3::new(36.0, 12.0, 20.0), 0.5), (Vec3::new(8.0, 28.0, 12.0), 0.3)]
            {
                for triangle in vertices.chunks(3) {
                    let [a, b, c] = [0, 1, 2].map(|at| triangle[at].at(size, unit));
                    let face = (b - a).cross(c - a);
                    for vertex in triangle {
                        let stretched = vertex.paint & paint::SCALED != 0;
                        let normal = Vec3::from(vertex.normal) / if stretched { size } else { Vec3::ONE };
                        assert!(
                            (Vec3::from(vertex.normal).length() - 1.0).abs() < 1e-3,
                            "mesh {mesh}: a normal is not of length one"
                        );
                        assert!(
                            normal.dot(face) > 0.0,
                            "mesh {mesh}: a face looks inward at size {size}: {a} {b} {c}, normal {normal}, face {face}"
                        );
                        let reach = vertex.at(size, unit).abs() - size / 2.0;
                        assert!(reach.max_element() <= 0.65 * unit, "mesh {mesh}: a point is {reach} outside its box");
                    }
                }
            }
        }
    }

    #[test]
    fn a_detail_keeps_its_size_when_the_thing_is_stretched() {
        let mut mesh = Mesh::default();
        mesh.slab(p([-0.5, -0.5, -0.5], [0.0; 3]), p([-0.5, 0.5, -0.5], [0.1, 0.0, 0.1]));
        let wide = |size: Vec3| {
            let across: Vec<f32> = mesh.vertices.iter().map(|vertex| vertex.at(size, 2.0).x).collect();
            across.iter().copied().fold(f32::MIN, f32::max) - across.iter().copied().fold(f32::MAX, f32::min)
        };
        assert!((wide(Vec3::new(4.0, 4.0, 4.0)) - 0.2).abs() < 1e-5);
        assert!((wide(Vec3::new(40.0, 9.0, 4.0)) - 0.2).abs() < 1e-5, "a post is as thick in a wide rack");
        let tall =
            mesh.vertices.iter().map(|vertex| vertex.at(Vec3::new(4.0, 9.0, 4.0), 2.0).y).fold(f32::MIN, f32::max);
        assert_eq!(tall, 4.5, "and as tall as the rack");
    }

    #[test]
    fn the_corners_of_a_rounded_ring_stay_as_round_when_the_box_is_stretched() {
        let ring = rounded(-0.5, 0.1, 0.05, 0.3);
        assert_eq!(ring.len(), 28, "seven points a corner");
        for size in [Vec3::new(4.0, 2.0, 4.0), Vec3::new(30.0, 2.0, 6.0)] {
            let places: Vec<Vec3> = ring.iter().map(|point| point.place(size, 1.0)).collect();
            let wide = places.iter().map(|place| place.x).fold(f32::MIN, f32::max);
            let deep = places.iter().map(|place| place.z).fold(f32::MIN, f32::max);
            assert!((wide - (size.x / 2.0 - 0.05)).abs() < 1e-5 && (deep - (size.z / 2.0 - 0.05)).abs() < 1e-5);
            assert!(places.iter().all(|place| (place.y - (-size.y / 2.0 + 0.1)).abs() < 1e-5));
            let middle = Vec3::new(size.x / 2.0 - 0.35, places[0].y, size.z / 2.0 - 0.35);
            for place in &places[..7] {
                assert!((place.distance(middle) - 0.3).abs() < 1e-5, "the first corner is a quarter circle");
            }
            assert!((places[6] - places[7]).z.abs() < 1e-5, "and a straight side runs to the next corner");
        }
    }

    #[test]
    fn a_gauge_runs_from_nothing_to_full_along_its_axis() {
        let mut mesh = Mesh::default();
        mesh.along(1).slab(p([0.0, -0.5, 0.0], [0.0; 3]), p([0.0, 0.5, 0.0], [0.1, 0.0, 0.1]));
        for vertex in &mesh.vertices {
            assert_eq!(vertex.along[0], if vertex.anchor[1] < 0.0 { 0.0 } else { 1.0 });
        }
    }
}
