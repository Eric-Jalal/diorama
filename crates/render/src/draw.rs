use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

pub const SHAPES: usize = 5;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Solid {
    pub center: [f32; 3],
    pub load: f32,
    pub size: [f32; 3],
    pub pulse: f32,
    pub color: [f32; 4],
    pub glow: [f32; 4],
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

#[derive(Default)]
pub struct Frame {
    pub solids: [Vec<Solid>; SHAPES],
    pub lines: Vec<Line>,
    pub quads: Vec<Quad>,
}

impl Frame {
    pub fn clear(&mut self) {
        self.solids.iter_mut().for_each(Vec::clear);
        self.lines.clear();
        self.quads.clear();
    }

    pub fn curve(&mut self, start: Vec3, end: Vec3, lift: f32, pieces: usize, style: Line) {
        let peak = (start + end) / 2.0 + Vec3::Y * lift;
        let along = |step: usize| {
            let part = step as f32 / pieces as f32;
            start.lerp(peak, part).lerp(peak.lerp(end, part), part)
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub haze: [f32; 3],
    pub deep: [f32; 3],
    pub accent: [f32; 3],
    pub grid: f32,
}

impl Default for Look {
    fn default() -> Self {
        Look { haze: hex(0x1B1E25), deep: hex(0x08090B), accent: hex(0xDDFD02), grid: 0.55 }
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
    haze: [f32; 4],
    deep: [f32; 4],
    accent: [f32; 4],
}

impl ViewBlock {
    pub(crate) fn of(eye: &Eye, look: &Look) -> ViewBlock {
        let wide = |color: [f32; 3], last: f32| [color[0], color[1], color[2], last];
        ViewBlock {
            project: eye.project.to_cols_array_2d(),
            unproject: eye.project.inverse().to_cols_array_2d(),
            eye: eye.position.extend(eye.time).into(),
            screen: [eye.screen[0], eye.screen[1], eye.haze, 0.0],
            haze: wide(look.haze, 1.0),
            deep: wide(look.deep, look.grid),
            accent: wide(look.accent, 1.0),
        }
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
    fn colours_are_given_as_they_look_and_stored_as_light() {
        assert_eq!(hex(0x000000), [0.0; 3]);
        assert!(hex(0xFFFFFF).iter().all(|part| (part - 1.0).abs() < 1e-5));
        assert!((hex(0x808080)[0] - 0.2158).abs() < 1e-3);
    }
}
