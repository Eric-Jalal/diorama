use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::f32::consts::{PI, TAU};
use std::ops::Range;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    edged: f32,
}

#[derive(Default)]
pub struct Meshes {
    pub vertices: Vec<Vertex>,
    pub ranges: Vec<Range<u32>>,
}

impl Meshes {
    pub fn build() -> Meshes {
        let mut meshes = Meshes::default();
        meshes.shape(cuboid);
        meshes.shape(|mesh| prism(mesh, 28, true));
        meshes.shape(sphere);
        meshes.shape(octahedron);
        meshes.shape(|mesh| prism(mesh, 6, false));
        meshes
    }

    fn shape(&mut self, build: impl FnOnce(&mut Meshes)) {
        let start = self.vertices.len() as u32;
        build(self);
        self.ranges.push(start..self.vertices.len() as u32);
    }

    fn triangle(&mut self, corners: [Vec3; 3], smooth: Option<[Vec3; 3]>, edged: f32) {
        let [a, mut b, mut c] = corners;
        let mut normals = smooth;
        let mut face = (b - a).cross(c - a);
        if face.length_squared() < 1e-12 {
            return;
        }
        if face.dot(a + b + c) < 0.0 {
            (b, c) = (c, b);
            face = -face;
            normals = normals.map(|[first, second, third]| [first, third, second]);
        }
        let flat = face.normalize();
        let normals = normals.unwrap_or([flat; 3]);
        for (position, normal) in [a, b, c].into_iter().zip(normals) {
            self.vertices.push(Vertex { position: position.into(), normal: normal.into(), edged });
        }
    }

    fn quad(&mut self, corners: [Vec3; 4], smooth: Option<[Vec3; 4]>, edged: f32) {
        let [a, b, c, d] = corners;
        self.triangle([a, b, c], smooth.map(|[na, nb, nc, _]| [na, nb, nc]), edged);
        self.triangle([a, c, d], smooth.map(|[na, _, nc, nd]| [na, nc, nd]), edged);
    }
}

fn cuboid(mesh: &mut Meshes) {
    for (normal, across, up) in [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::NEG_X, Vec3::Y, Vec3::Z),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::NEG_Y, Vec3::Z, Vec3::X),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::X, Vec3::Y),
    ] {
        let corner = |x: f32, y: f32| (normal + across * x + up * y) * 0.5;
        mesh.quad([corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], None, 1.0);
    }
}

fn prism(mesh: &mut Meshes, sides: usize, round: bool) {
    let rim = |side: usize, y: f32| {
        let angle = side as f32 / sides as f32 * TAU;
        Vec3::new(angle.cos() * 0.5, y, angle.sin() * 0.5)
    };
    let outward = |side: usize| rim(side, 0.0).normalize();
    for side in 0..sides {
        let next = (side + 1) % sides;
        let smooth = round.then(|| [outward(side), outward(next), outward(next), outward(side)]);
        mesh.quad([rim(side, -0.5), rim(next, -0.5), rim(next, 0.5), rim(side, 0.5)], smooth, 0.0);
        for y in [-0.5, 0.5] {
            mesh.triangle([Vec3::Y * y, rim(side, y), rim(next, y)], None, 0.0);
        }
    }
}

fn sphere(mesh: &mut Meshes) {
    let (rings, sides) = (14, 28);
    let point = |ring: usize, side: usize| {
        let (tilt, turn) = (ring as f32 / rings as f32 * PI, side as f32 / sides as f32 * TAU);
        Vec3::new(tilt.sin() * turn.cos(), tilt.cos(), tilt.sin() * turn.sin()) * 0.5
    };
    for ring in 0..rings {
        for side in 0..sides {
            let corners = [point(ring, side), point(ring, side + 1), point(ring + 1, side + 1), point(ring + 1, side)];
            mesh.quad(corners, Some(corners.map(|corner| corner.normalize())), 0.0);
        }
    }
}

fn octahedron(mesh: &mut Meshes) {
    for x in [-0.5, 0.5] {
        for y in [-0.5, 0.5] {
            for z in [-0.5, 0.5] {
                mesh.triangle([Vec3::X * x, Vec3::Y * y, Vec3::Z * z], None, 0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_is_closed_fits_the_unit_cube_and_faces_outward() {
        let meshes = Meshes::build();
        assert_eq!(meshes.ranges.len(), 5);
        for range in &meshes.ranges {
            let vertices = &meshes.vertices[range.start as usize..range.end as usize];
            assert!(vertices.len() >= 24 && vertices.len().is_multiple_of(3));
            for triangle in vertices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|at| Vec3::from(triangle[at].position));
                assert!((b - a).cross(c - a).dot(a + b + c) > 0.0);
                for vertex in triangle {
                    assert!(Vec3::from(vertex.position).abs().max_element() <= 0.5 + 1e-5);
                    assert!((Vec3::from(vertex.normal).length() - 1.0).abs() < 1e-4);
                    assert!(Vec3::from(vertex.normal).dot((b - a).cross(c - a)) > 0.0);
                }
            }
        }
        assert_eq!(meshes.ranges[0].len(), 36);
    }
}
