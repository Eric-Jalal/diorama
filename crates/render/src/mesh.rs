//! The kit shapes are built with.
//!
//! A shape is drawn at any size, so each of its points has two parts: an `anchor` inside the unit
//! cube, which is stretched to the size of the thing, and an `offset` in units, which is not. A post
//! at a corner is anchored to the corner and offset inward by its thickness: however wide the rack
//! becomes, the post stays as thick.

use bytemuck::{Pod, Zeroable};
#[cfg(test)]
use glam::Vec2;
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
    /// A shell one sees through: a film, and a lattice of cells in the thing's own colour. It
    /// is drawn after everything solid, and casts no shadow.
    pub const SHELL: u32 = 15;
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

/// Which way a surface between two rings round any axis faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// Away from the middle of each ring.
    Out,
    /// Toward it.
    In,
    /// One way all round: the flat of a ring, or one side of a bowl.
    To(Vec3),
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

    /// One pane of a shell, with the way each corner faces. Its corners are marked so that the
    /// shader knows, at every place on the pane, how near each corner is: that is what the
    /// lattice of a shell is drawn from.
    pub fn pane(&mut self, corners: [P; 3], normals: [Vec3; 3]) -> &mut Mesh {
        let face = (corners[1].at() - corners[0].at()).cross(corners[2].at() - corners[0].at());
        let order = if face.dot(normals[0] + normals[1] + normals[2]) < 0.0 { [0, 2, 1] } else { [0, 1, 2] };
        for (at, along) in order.into_iter().zip([[1.0, 0.0], [0.0, 1.0], [0.0, 0.0]]) {
            self.vertices.push(Vertex {
                anchor: corners[at].anchor.into(),
                offset: corners[at].offset.into(),
                normal: normals[at].into(),
                along,
                paint: self.paint,
            });
        }
        self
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

    /// The surface between two rings of as many points, round any axis. Smooth, its normals
    /// follow the surface, so a cone or a bowl is lit as one.
    pub fn skin(&mut self, one: &[P], other: &[P], way: Way, smooth: bool) -> &mut Mesh {
        self.sheet(one, other, way, smooth, true)
    }

    /// The same between two rows of points that do not close: a part of the way round.
    pub fn ribbon(&mut self, one: &[P], other: &[P], way: Way, smooth: bool) -> &mut Mesh {
        self.sheet(one, other, way, smooth, false)
    }

    fn sheet(&mut self, one: &[P], other: &[P], way: Way, smooth: bool, closed: bool) -> &mut Mesh {
        let count = one.len();
        let middle = |ring: &[P]| ring.iter().fold(Vec3::ZERO, |sum, point| sum + point.at()) / ring.len() as f32;
        let middles = (middle(one), middle(other));
        let facing = |at: usize| match way {
            Way::Out => one[at].at() - middles.0 + other[at].at() - middles.1,
            Way::In => middles.0 - one[at].at() + middles.1 - other[at].at(),
            Way::To(toward) => toward,
        };
        let normal = |at: usize| {
            let (before, after) = match closed {
                true => ((at + count - 1) % count, (at + 1) % count),
                false => (at.saturating_sub(1), (at + 1).min(count - 1)),
            };
            let round = one[after].at() - one[before].at() + other[after].at() - other[before].at();
            let found = round.cross(other[at].at() - one[at].at()).normalize_or_zero();
            let toward = facing(at);
            match found.dot(toward) {
                turned if turned < 0.0 => -found,
                turned if turned > 0.0 => found,
                _ => toward.normalize(),
            }
        };
        for side in 0..if closed { count } else { count - 1 } {
            let next = (side + 1) % count;
            let corners = [one[side], one[next], other[next], other[side]];
            let normals = smooth.then(|| [normal(side), normal(next), normal(next), normal(side)]);
            self.quad(corners.map(|corner| (corner, 0.0)), facing(side) + facing(next), normals);
        }
        self
    }

    /// The flat end of a ring round any axis, facing `toward`. The ring must bulge all round.
    pub fn face(&mut self, ring: &[P], toward: Vec3) -> &mut Mesh {
        let sum = ring.iter().fold((Vec3::ZERO, Vec3::ZERO), |sum, point| (sum.0 + point.anchor, sum.1 + point.offset));
        let middle = P { anchor: sum.0 / ring.len() as f32, offset: sum.1 / ring.len() as f32 };
        for side in 0..ring.len() {
            let corners = [middle, ring[side], ring[(side + 1) % ring.len()]];
            self.triangle(corners.map(|corner| (corner, 0.0)), toward, None);
        }
        self
    }

    /// A round pipe that follows a path, `radius` units thick, closed at both ends: a handle, a
    /// shackle.
    pub fn pipe(&mut self, path: &[P], radius: f32, sides: usize) -> &mut Mesh {
        let places: Vec<Vec3> = path.iter().map(|point| point.at()).collect();
        let last = path.len() - 1;
        let heading = |at: usize| (places[(at + 1).min(last)] - places[at.saturating_sub(1)]).normalize();
        let mut aside = heading(0).any_orthonormal_vector();
        let mut rings: Vec<Vec<(P, Vec3)>> = Vec::with_capacity(path.len());
        for (at, point) in path.iter().enumerate() {
            let ahead = heading(at);
            aside = (aside - ahead * aside.dot(ahead)).normalize();
            let across = ahead.cross(aside);
            let spoke = |side: usize| {
                let (sin, cos) = (side as f32 / sides as f32 * TAU).sin_cos();
                let out = aside * cos + across * sin;
                (point.moved(out * radius), out)
            };
            rings.push((0..sides).map(spoke).collect());
        }
        for pair in rings.windows(2) {
            for side in 0..sides {
                let next = (side + 1) % sides;
                let corners = [pair[0][side], pair[0][next], pair[1][next], pair[1][side]];
                let toward = corners[0].1 + corners[1].1;
                self.quad(corners.map(|(point, _)| (point, 0.0)), toward, Some(corners.map(|(_, out)| out)));
            }
        }
        for (end, toward) in [(0, -heading(0)), (last, heading(last))] {
            for side in 0..sides {
                let corners = [path[end], rings[end][side].0, rings[end][(side + 1) % sides].0];
                self.triangle(corners.map(|corner| (corner, 0.0)), toward, None);
            }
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

/// A ring of points round any axis: about `middle`, the point it starts at lying `reach[0]` of
/// the box from it and the point a quarter turn on `reach[1]`, each then moved outward by as
/// much of `out`, in units.
pub fn circle(sides: usize, middle: P, reach: [Vec3; 2], out: [Vec3; 2]) -> Vec<P> {
    (0..sides)
        .map(|side| {
            let (sin, cos) = (side as f32 / sides as f32 * TAU).sin_cos();
            P {
                anchor: middle.anchor + reach[0] * cos + reach[1] * sin,
                offset: middle.offset + out[0] * cos + out[1] * sin,
            }
        })
        .collect()
}

/// The upper half of a ball made of nearly equal triangles, of radius one about the origin: a
/// twenty-sided solid with a corner at each pole, each side cut into `steps` squared triangles
/// and pushed out onto the ball. With an even number of steps the cut at the equator runs along
/// edges, so the half ends in a clean rim.
pub fn geodesic(steps: usize) -> Vec<[Vec3; 3]> {
    let (high, wide) = (1.0 / 5f32.sqrt(), 2.0 / 5f32.sqrt());
    let around = |fifth: f32, height: f32| {
        let (sin, cos) = (fifth * TAU / 5.0).sin_cos();
        Vec3::new(cos * wide, height, sin * wide)
    };
    let mut faces = Vec::new();
    for side in 0..5 {
        let (here, next) = (side as f32, side as f32 + 1.0);
        let (upper, after) = (around(here, high), around(next, high));
        let (lower, beyond) = (around(here + 0.5, -high), around(next + 0.5, -high));
        faces.extend([[Vec3::Y, upper, after], [upper, lower, after], [lower, beyond, after]]);
    }
    let mut panes = Vec::new();
    for [first, second, third] in faces {
        let at = |across: usize, up: usize| {
            let flat = first
                + (second - first) * (across as f32 / steps as f32)
                + (third - first) * (up as f32 / steps as f32);
            let place = flat.normalize();
            if place.y.abs() < 1e-6 { Vec3::new(place.x, 0.0, place.z).normalize() } else { place }
        };
        for across in 0..steps {
            for up in 0..steps - across {
                panes.push([at(across, up), at(across + 1, up), at(across, up + 1)]);
                if across + up + 1 < steps {
                    panes.push([at(across + 1, up), at(across + 1, up + 1), at(across, up + 1)]);
                }
            }
        }
    }
    panes.retain(|pane| pane.iter().all(|corner| corner.y >= 0.0) && pane.iter().any(|corner| corner.y > 1e-6));
    panes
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
    fn half_a_ball_of_nearly_equal_triangles_ends_in_a_clean_rim() {
        let panes = geodesic(6);
        assert_eq!(panes.len(), 360, "half of twenty sides of thirty-six triangles");
        let mut rim = 0;
        let (mut least, mut most) = (f32::MAX, 0.0f32);
        for pane in &panes {
            assert!(pane.iter().all(|corner| (corner.length() - 1.0).abs() < 1e-5 && corner.y >= 0.0));
            let on_rim = pane.iter().filter(|corner| corner.y == 0.0).count();
            assert!(on_rim < 3, "no pane lies flat on the rim");
            rim += (on_rim == 2) as usize;
            let area = (pane[1] - pane[0]).cross(pane[2] - pane[0]).length() / 2.0;
            (least, most) = (least.min(area), most.max(area));
        }
        assert_eq!(rim, 30, "thirty panes stand on the rim, six for each fifth of the way round");
        assert!(most < 2.2 * least, "the panes are nearly equal: {least} to {most}");
        assert!(panes.iter().any(|pane| pane.contains(&Vec3::Y)), "the pole is a corner");
        assert!(geodesic(4).len() == 160 && geodesic(2).len() == 40);
    }

    #[test]
    fn the_panes_of_a_shell_are_kept_apart_from_what_is_solid() {
        use diorama_model::Shape;
        let shapes = Shapes::build();
        for shape in Shape::ALL {
            for open in [false, true] {
                let mesh = crate::shapes::mesh_of(shape, open);
                let (solid, panes) = (shapes.range(mesh), shapes.panes(mesh));
                let solid = &shapes.vertices[solid.start as usize..solid.end as usize];
                assert!(
                    solid.iter().all(|vertex| vertex.paint & 255 != paint::SHELL),
                    "{shape:?}: a pane among the solid"
                );
                assert_eq!(panes.is_empty(), shape != Shape::Dome, "{shape:?}: only a dome has panes");
                let panes = &shapes.vertices[panes.start as usize..panes.end as usize];
                assert!(panes.len() == 360 * 3 || panes.is_empty());
                for pane in panes.chunks(3) {
                    assert!(pane.iter().all(|vertex| vertex.paint == paint::SHELL | paint::SCALED));
                    let marks: Vec<[f32; 2]> = pane.iter().map(|vertex| vertex.along).collect();
                    assert_eq!(marks, [[1.0, 0.0], [0.0, 1.0], [0.0, 0.0]], "each corner is marked as itself");
                    let (size, unit) = (Vec3::new(30.0, 12.0, 30.0), 0.5);
                    let [a, b, c] = [0, 1, 2].map(|at| pane[at].at(size, unit));
                    let out = Vec3::from(pane[0].normal) / size;
                    assert!((b - a).cross(c - a).dot(out) > 0.0, "{shape:?}: a pane is wound to face outward");
                    for place in [a, b, c] {
                        let reach = Vec2::new(place.x, place.z).length();
                        assert!(reach <= 15.0 * (1.0 - Shape::SHORE) + 1e-3, "the shell rises from the marked circle");
                        assert!(
                            place.y <= 6.0 + 1e-4 && place.y >= -6.0 + 0.5 * if open { 0.5 } else { Shape::LID } - 1e-4
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_surface_round_any_axis_faces_the_way_it_is_told() {
        let round = |reach: f32, forth: f32| {
            circle(12, p([0.0, 0.0, forth], [0.0; 3]), [Vec3::X * reach, Vec3::Y * reach], [Vec3::ZERO; 2])
        };
        let (back, front) = (round(0.4, -0.2), round(0.2, 0.2));
        let built = |build: &dyn Fn(&mut Mesh)| {
            let mut mesh = Mesh::default();
            build(&mut mesh);
            mesh.vertices
        };
        let size = Vec3::splat(10.0);
        let outward = |vertex: &Vertex| {
            let place = vertex.at(size, 1.0);
            Vec3::from(vertex.normal).dot(Vec3::new(place.x, place.y, 0.0))
        };
        let out = built(&|mesh| {
            mesh.skin(&back, &front, Way::Out, true);
        });
        assert_eq!(out.len(), 12 * 6, "two triangles a side, all the way round");
        assert!(out.iter().all(|vertex| outward(vertex) > 0.0), "a cone's wall faces away from its axis");
        assert!(out.iter().all(|vertex| vertex.normal[2] > 0.1), "and leans the way the cone narrows");
        let inward = built(&|mesh| {
            mesh.skin(&back, &front, Way::In, true);
        });
        assert!(inward.iter().all(|vertex| outward(vertex) < 0.0));
        let flat = built(&|mesh| {
            mesh.skin(&round(0.4, 0.0), &round(0.3, 0.0), Way::To(Vec3::NEG_Z), false);
        });
        let faces = |vertex: &Vertex, way: Vec3| Vec3::from(vertex.normal).distance(way) < 1e-5;
        assert!(flat.iter().all(|vertex| faces(vertex, Vec3::NEG_Z)), "the flat of a ring faces one way");
        let open = built(&|mesh| {
            mesh.ribbon(&back, &front, Way::Out, false);
        });
        assert_eq!(open.len(), 11 * 6, "a ribbon does not close");
        let end = built(&|mesh| {
            mesh.face(&front, Vec3::Z);
        });
        assert_eq!(end.len(), 12 * 3);
        assert!(end.iter().all(|vertex| faces(vertex, Vec3::Z) && (vertex.at(size, 1.0).z - 2.0).abs() < 1e-5));
        for triangle in out.chunks(3).chain(inward.chunks(3)).chain(flat.chunks(3)).chain(end.chunks(3)) {
            let [a, b, c] = [0, 1, 2].map(|at| triangle[at].at(size, 1.0));
            assert!((b - a).cross(c - a).dot(Vec3::from(triangle[0].normal)) > 0.0, "wound to face as its normal says");
        }
    }

    #[test]
    fn a_pipe_keeps_its_thickness_round_a_bend_and_is_closed_at_its_ends() {
        let path: Vec<P> = (0..=8)
            .map(|step| {
                let (sin, cos) = (PI * step as f32 / 8.0).sin_cos();
                p([0.4 * cos, 0.4 * sin, 0.0], [0.0; 3])
            })
            .collect();
        let mut mesh = Mesh::default();
        mesh.pipe(&path, 0.5, 8);
        assert_eq!(mesh.vertices.len(), 8 * 8 * 6 + 2 * 8 * 3, "eight sides along eight pieces, and two ends");
        let size = Vec3::splat(40.0);
        let places: Vec<Vec3> = path.iter().map(|point| point.place(size, 1.0)).collect();
        for vertex in &mesh.vertices {
            let place = vertex.at(size, 1.0);
            let nearest = places.iter().map(|on| on.distance(place)).fold(f32::MAX, f32::min);
            assert!(nearest < 0.5 + 1e-3, "no point is further from the path than the pipe is thick: {nearest}");
        }
        let across = mesh.vertices.iter().map(|vertex| vertex.at(size, 1.0).z.abs()).fold(0.0, f32::max);
        assert!(across > 0.45 && across < 0.5 + 1e-3, "it is as thick across the bend as along it: {across}");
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
