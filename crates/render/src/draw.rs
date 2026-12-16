use crate::shapes::{MESHES, mesh_of};
use bytemuck::{Pod, Zeroable};
use diorama_model::Shape;
use glam::{Mat4, Vec3};

/// One thing to draw: a shape at a place, in a colour, with a lamp.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Solid {
    pub center: [f32; 3],
    /// The measure the shape's details are drawn to.
    pub unit: f32,
    pub size: [f32; 3],
    /// How full its gauge is, from 0 to 1; below 0, the gauge is dark.
    pub load: f32,
    pub color: [f32; 4],
    /// The colour of its lamp, and how strongly it is lit.
    pub glow: [f32; 4],
    /// `[chosen, floats, pulse, stain]`: a chosen solid has a lit rim; one that floats casts no
    /// shadow; a pulse above zero makes the lamp beat at that rate; stain is how far the lamp's
    /// colour takes over the body.
    pub mark: [f32; 4],
}

impl Solid {
    pub fn new(center: [f32; 3], size: [f32; 3], color: [f32; 3]) -> Solid {
        let unit = size[0].min(size[1]).min(size[2]);
        Solid {
            center,
            unit,
            size,
            load: -1.0,
            color: [color[0], color[1], color[2], 1.0],
            glow: [0.0; 4],
            mark: [0.0; 4],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Line {
    pub start: [f32; 3],
    pub from: f32,
    pub end: [f32; 3],
    pub to: f32,
    pub color: [f32; 4],
    pub width: f32,
    pub dash: f32,
    pub speed: f32,
    pub spare: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Quad {
    pub anchor: [f32; 3],
    pub pinned: f32,
    pub frame: [f32; 4],
    pub window: [f32; 4],
    pub color: [f32; 4],
    pub radius: f32,
    pub spare: [f32; 3],
}

/// Where the key light is asked to fall: shadows are cast around `focus`, out to `reach`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub focus: Vec3,
    pub reach: f32,
}

impl Default for Light {
    fn default() -> Self {
        Light { focus: Vec3::ZERO, reach: 40.0 }
    }
}

/// What is to be drawn: the solids of each mesh, lines, and quads.
pub struct Frame {
    pub solids: Vec<Vec<Solid>>,
    pub lines: Vec<Line>,
    pub quads: Vec<Quad>,
    pub light: Light,
}

impl Default for Frame {
    fn default() -> Self {
        Frame { solids: vec![Vec::new(); MESHES], lines: Vec::new(), quads: Vec::new(), light: Light::default() }
    }
}

impl Frame {
    /// Adds a thing of this shape, drawn closed or open.
    pub fn solid(&mut self, shape: Shape, open: bool, solid: Solid) {
        self.solids[mesh_of(shape, open)].push(solid);
    }

    pub fn clear(&mut self) {
        self.solids.iter_mut().for_each(Vec::clear);
        self.lines.clear();
        self.quads.clear();
    }

    pub fn curve(&mut self, start: Vec3, end: Vec3, lift: f32, pieces: usize, style: Line) {
        let peak = (start + end) / 2.0 + Vec3::Y * lift;
        self.cable(start, (peak - start) * (2.0 / 3.0), end, (peak - end) * (2.0 / 3.0), pieces, style);
    }

    /// A line that leaves `start` heading `leave` and arrives at `end` from `arrive`, as a cable
    /// leaves one socket and enters another.
    pub fn cable(&mut self, start: Vec3, leave: Vec3, end: Vec3, arrive: Vec3, pieces: usize, style: Line) {
        let (first, second) = (start + leave, end + arrive);
        let along = |step: usize| {
            let part = step as f32 / pieces as f32;
            let (a, b, c) = (start.lerp(first, part), first.lerp(second, part), second.lerp(end, part));
            a.lerp(b, part).lerp(b.lerp(c, part), part)
        };
        let mut travelled = 0.0;
        for step in 0..pieces {
            let (from, to) = (along(step), along(step + 1));
            let reach = travelled + from.distance(to);
            self.lines.push(Line { start: from.into(), from: travelled, end: to.into(), to: reach, ..style });
            travelled = reach;
        }
    }
}

/// The colours and strengths a frame is lit and finished with. Colours are light, not paint: see `hex`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
    pub ground: [f32; 3],
    pub sun: [f32; 3],
    pub sky: [f32; 3],
    pub bounce: [f32; 3],
    pub accent: [f32; 3],
    pub sunward: Vec3,
    pub grid: f32,
    pub exposure: f32,
    pub glare: f32,
    pub vignette: f32,
    pub occlusion: f32,
}

impl Default for Look {
    fn default() -> Self {
        let strong = |color: [f32; 3], by: f32| color.map(|part| part * by);
        Look {
            zenith: hex(0x08090B),
            horizon: hex(0x1B1D22),
            ground: hex(0x2A2B2F),
            sun: strong([1.0, 0.96, 0.9], 1.5),
            sky: strong([0.88, 0.92, 1.0], 0.8),
            bounce: strong([0.6, 0.57, 0.54], 0.36),
            accent: hex(0xDDFD02),
            sunward: Vec3::new(-0.45, 0.8, 0.42),
            grid: 0.55,
            exposure: 1.0,
            glare: 0.09,
            vignette: 0.32,
            occlusion: 0.85,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub project: Mat4,
    pub position: Vec3,
    pub time: f32,
    pub screen: [f32; 2],
    pub haze: f32,
}

impl Eye {
    pub fn lens(field: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
        glam::camera::rh::proj::directx::perspective(field, aspect, near, far)
    }

    pub fn toward(position: Vec3, target: Vec3) -> Mat4 {
        glam::camera::rh::view::look_at_mat4(position, target, Vec3::Y)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct ViewBlock {
    project: [[f32; 4]; 4],
    unproject: [[f32; 4]; 4],
    eye: [f32; 4],
    screen: [f32; 4],
}

impl ViewBlock {
    pub(crate) fn of(eye: &Eye) -> ViewBlock {
        ViewBlock {
            project: eye.project.to_cols_array_2d(),
            unproject: eye.project.inverse().to_cols_array_2d(),
            eye: eye.position.extend(eye.time).into(),
            screen: [eye.screen[0], eye.screen[1], eye.haze, 0.0],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct SceneBlock {
    cast: [[f32; 4]; 4],
    sunward: [f32; 4],
    sun: [f32; 4],
    sky: [f32; 4],
    bounce: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    ground: [f32; 4],
    accent: [f32; 4],
    focus: [f32; 4],
    tune: [f32; 4],
}

impl SceneBlock {
    pub(crate) fn of(look: &Look, sun: &Sun) -> SceneBlock {
        let wide = |color: [f32; 3], last: f32| [color[0], color[1], color[2], last];
        SceneBlock {
            cast: sun.cast.to_cols_array_2d(),
            sunward: sun.toward.extend(sun.texel).into(),
            sun: wide(look.sun, 1.0),
            sky: wide(look.sky, 1.0),
            bounce: wide(look.bounce, 1.0),
            zenith: wide(look.zenith, 1.0),
            horizon: wide(look.horizon, look.grid),
            ground: wide(look.ground, 1.0),
            accent: wide(look.accent, 1.0),
            focus: sun.focus.extend(sun.reach).into(),
            tune: [look.exposure, look.glare, look.vignette, look.occlusion],
        }
    }
}

/// The key light as the shadow pass sees it: a box around the lit region, looked at from the sun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sun {
    pub cast: Mat4,
    pub toward: Vec3,
    pub focus: Vec3,
    pub reach: f32,
    pub texel: f32,
}

impl Sun {
    /// The region grows in steps and moves by whole texels, so shadows hold still while the eye moves.
    pub(crate) fn over(light: &Light, toward: Vec3, texels: u32) -> Sun {
        let toward = toward.try_normalize().unwrap_or(Vec3::Y);
        let reach = 2f32.powf((light.reach.clamp(1.0, 4000.0).log2() * 2.0).ceil() / 2.0);
        let back = reach * 2.0 + 120.0;
        let up = if toward.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let look = glam::camera::rh::view::look_at_mat4(light.focus + toward * back, light.focus, up);
        let lens = glam::camera::rh::proj::directx::orthographic(-reach, reach, -reach, reach, 1.0, back * 2.0);
        let cast = lens * look;
        let origin = cast.project_point3(Vec3::ZERO);
        let step = 2.0 / texels as f32;
        let snap =
            Vec3::new((origin.x / step).round() * step - origin.x, (origin.y / step).round() * step - origin.y, 0.0);
        Sun { cast: Mat4::from_translation(snap) * cast, toward, focus: light.focus, reach, texel: 1.0 / texels as f32 }
    }
}

pub fn linear(color: [f32; 3]) -> [f32; 3] {
    color.map(|part| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) })
}

pub fn hex(color: u32) -> [f32; 3] {
    linear([16, 8, 0].map(|shift| ((color >> shift) & 0xff) as f32 / 255.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_runs_from_start_to_end_and_counts_its_length() {
        let mut frame = Frame::default();
        frame.curve(Vec3::ZERO, Vec3::X * 10.0, 4.0, 16, Line { width: 2.0, ..Default::default() });
        assert_eq!(frame.lines.len(), 16);
        assert_eq!(frame.lines[0].start, [0.0; 3]);
        assert!(Vec3::from(frame.lines[15].end).distance(Vec3::X * 10.0) < 1e-5);
        assert!(frame.lines.windows(2).all(|pair| pair[0].end == pair[1].start && pair[0].to == pair[1].from));
        assert!(frame.lines[15].to > 10.0 && frame.lines[15].to < 14.0);
        assert!(frame.lines[7].end[1] > 1.9);
        frame.clear();
        assert!(frame.lines.is_empty());
    }

    #[test]
    fn the_sun_looks_at_the_lit_region_and_moves_by_whole_texels() {
        let toward = Vec3::new(-0.5, 0.78, 0.42);
        let sun = Sun::over(&Light { focus: Vec3::new(3.0, 0.0, -2.0), reach: 37.0 }, toward, 1024);
        assert!((sun.toward.length() - 1.0).abs() < 1e-5);
        assert!(sun.reach >= 37.0 && sun.reach < 37.0 * 1.42, "the region grows in steps: {}", sun.reach);
        let middle = sun.cast.project_point3(Vec3::new(3.0, 0.0, -2.0));
        assert!(middle.x.abs() < 0.01 && middle.y.abs() < 0.01 && middle.z > 0.0 && middle.z < 1.0);
        let edge = sun.cast.project_point3(Vec3::new(3.0 + sun.reach, 0.0, -2.0));
        assert!(edge.x.abs() <= 1.01 && edge.y.abs() <= 1.01);
        let nearer = sun.cast.project_point3(Vec3::new(3.0, 5.0, -2.0));
        assert!(nearer.z < middle.z, "what is higher is nearer the sun");
        let origin = sun.cast.project_point3(Vec3::ZERO);
        let texel = 2.0 / 1024.0;
        assert!(((origin.x / texel).round() * texel - origin.x).abs() < 1e-4);
        let moved = Sun::over(&Light { focus: Vec3::new(3.013, 0.0, -2.0), reach: 37.0 }, toward, 1024);
        let shift = (moved.cast.project_point3(Vec3::ZERO) - origin) / texel;
        assert!((shift.x - shift.x.round()).abs() < 1e-2 && (shift.y - shift.y.round()).abs() < 1e-2);
    }

    #[test]
    fn colours_are_given_as_they_look_and_stored_as_light() {
        assert_eq!(hex(0x000000), [0.0; 3]);
        assert!(hex(0xFFFFFF).iter().all(|part| (part - 1.0).abs() < 1e-5));
        assert!((hex(0x808080)[0] - 0.2158).abs() < 1e-3);
    }
}
