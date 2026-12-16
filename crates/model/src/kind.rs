use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    #[default]
    Box,
    Cylinder,
    Sphere,
    Octahedron,
    Hexagon,
}

impl Shape {
    pub const ALL: [Shape; 5] = [Shape::Box, Shape::Cylinder, Shape::Sphere, Shape::Octahedron, Shape::Hexagon];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kind {
    pub name: String,
    #[serde(default)]
    pub shape: Shape,
    #[serde(default = "unit")]
    pub size: [f32; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_by: Option<String>,
    #[serde(default)]
    pub plane: u8,
    #[serde(default)]
    pub order: i32,
    #[serde(default)]
    pub open_at: f32,
}

fn unit() -> [f32; 3] {
    [1.0; 3]
}

pub static FALLBACK: Kind = Kind::plain(String::new());

impl Kind {
    pub const fn plain(name: String) -> Self {
        Kind { name, shape: Shape::Box, size: [1.0; 3], color: None, group_by: None, plane: 0, order: 0, open_at: 0.0 }
    }

    pub fn new(name: impl Into<String>) -> Self {
        Kind::plain(name.into())
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    pub fn size(mut self, width: f32, height: f32, depth: f32) -> Self {
        self.size = [width, height, depth];
        self
    }

    pub fn color(mut self, hex: u32) -> Self {
        let channel = |shift: u32| ((hex >> shift) & 0xff) as f32 / 255.0;
        self.color = Some([channel(16), channel(8), channel(0)]);
        self
    }

    pub fn group_by(mut self, attr: impl Into<String>) -> Self {
        self.group_by = Some(attr.into());
        self
    }

    pub fn plane(mut self, plane: u8) -> Self {
        self.plane = plane;
        self
    }

    pub fn order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }

    pub fn open_at(mut self, open_at: f32) -> Self {
        self.open_at = open_at;
        self
    }
}
