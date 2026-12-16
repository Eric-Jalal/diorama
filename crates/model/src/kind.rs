use serde::{Deserialize, Serialize};

/// What a kind of thing looks like. The plain solids come first; the rest are things one knows on sight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    #[default]
    Box,
    Cylinder,
    Sphere,
    Octahedron,
    Hexagon,
    /// A cabinet that holds units: closed, a door with lamps; open, a frame one sees into.
    Rack,
    /// A drawer of a rack, with a bezel and a lamp on its face; open, a tray.
    Unit,
    /// A shipping container: ribbed walls, a door with lock bars.
    Crate,
    /// A small module hitched to the side of its neighbour.
    Clip,
    /// A thin card that stood in its slot once and is done.
    Card,
    /// A floor of tiles with a lit border, on which racks stand.
    Hall,
    /// A six-sided hub with a ring of light.
    Hub,
    /// A gate: two posts and a lintel, lit inside.
    Gate,
}

/// The room a shape keeps around what stands inside it, each as a part of the kind's smallest side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fit {
    /// How thick the floor under its children is.
    pub floor: f32,
    /// The margin between its edge and its children.
    pub rim: f32,
    /// The room above its children, for a header.
    pub head: f32,
    /// The room in front of its children, for a name on the floor.
    pub apron: f32,
}

impl Shape {
    pub const ALL: [Shape; 13] = [
        Shape::Box,
        Shape::Cylinder,
        Shape::Sphere,
        Shape::Octahedron,
        Shape::Hexagon,
        Shape::Rack,
        Shape::Unit,
        Shape::Crate,
        Shape::Clip,
        Shape::Card,
        Shape::Hall,
        Shape::Hub,
        Shape::Gate,
    ];

    /// The shapes whose open form spans their whole box (a frame, a tray, a floor with a border).
    /// The others are drawn open as a plain floor under their children.
    pub const fn fit(self) -> Option<Fit> {
        match self {
            Shape::Rack => Some(Fit { floor: 0.06, rim: 0.1, head: 0.46, apron: 0.0 }),
            Shape::Unit => Some(Fit { floor: 0.07, rim: 0.07, head: 0.34, apron: 0.0 }),
            Shape::Hall => Some(Fit { floor: 0.5, rim: 3.0, head: 0.0, apron: 3.6 }),
            _ => None,
        }
    }

    /// Where a link meets this shape, as a part of its size from its centre: its face for what sits
    /// in a rack, its top for the rest.
    pub const fn port(self) -> [f32; 3] {
        match self {
            Shape::Unit | Shape::Crate | Shape::Clip | Shape::Card => [0.0, 0.0, 0.5],
            _ => [0.0, 0.5, 0.0],
        }
    }
}

/// How a kind sets out what is inside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arrange {
    /// Side by side on the floor, in shelves; the tall ones get an aisle in front of them.
    #[default]
    Floor,
    /// One above the other in columns, all made the same size: the units of a rack.
    Stack,
    /// In one row, left to right, faces flush.
    Row,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kind {
    pub name: String,
    #[serde(default)]
    pub shape: Shape,
    #[serde(default)]
    pub arrange: Arrange,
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
        Kind {
            name,
            shape: Shape::Box,
            arrange: Arrange::Floor,
            size: [1.0; 3],
            color: None,
            group_by: None,
            plane: 0,
            order: 0,
            open_at: 0.0,
        }
    }

    pub fn new(name: impl Into<String>) -> Self {
        Kind::plain(name.into())
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    pub fn arrange(mut self, arrange: Arrange) -> Self {
        self.arrange = arrange;
        self
    }

    /// The smallest side of the kind's size: the measure its details are drawn to.
    pub fn unit(&self) -> f32 {
        self.size.iter().copied().fold(f32::MAX, f32::min).max(0.01)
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
