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
    /// A round floor of tiles with a lit border, on which racks stand.
    Hall,
    /// A six-sided hub with a ring of light.
    Hub,
    /// A gate: two posts and a lintel, lit inside.
    Gate,
    /// A round piece of ground inside a low wall: a network one must be let into.
    Plot,
    /// A round piece of open ground with a dashed edge: a network anyone stands on.
    Plaza,
    /// A keep with battlements: the one guarded way in.
    Tower,
    /// A globe on a stand: somewhere out in the world.
    Globe,
    /// Three discs, one on the other: a store of data.
    Drum,
    /// A laptop, open: a person's own machine.
    Laptop,
    /// A cloud: something somebody else runs.
    Cloud,
    /// An island: round ground with a shore, on which things that belong together stand.
    Isle,
    /// A rack on a plinth of its own: the place of one group of things that are alike.
    Station,
    /// Round ground under a shell one sees through: a network one must be let into, with all
    /// that is in it under one roof.
    Dome,
    /// A machine that stands alone: a plain case with a grille.
    Server,
    /// The rest are tokens: a low tile in the thing's colour with a sign on its top, round if
    /// the thing holds data. This one's sign is a bolt of lightning: what runs only when called.
    Bolt,
    /// A clock face: what happens by the hour.
    Clock,
    /// A middle and four places round it: what is handed out at the edge.
    Dish,
    /// A shield: rules about what may pass.
    Shield,
    /// Round, a chip with its pins: what is kept in memory.
    Chip,
    /// Round, a folder: a store that things are put into whole.
    Bucket,
    /// Round, a platter and its arm: a volume that is mounted.
    Disk,
    /// Round, bars that rise: a great store that is asked questions.
    Silo,
    /// Three in a line and the way they go: what waits its turn.
    Belt,
    /// One place and three it tells: what is told to all who listen.
    Mast,
    /// Round, four boxes: a store of things that were built.
    Shelf,
    /// A padlock: what is kept secret.
    Lock,
    /// Three sliders: settings that are read.
    Sheet,
    /// A card with a face on it: who a thing is.
    Badge,
    /// A head and shoulders: a person.
    Pawn,
    /// A gauge and its needle: what measures, and acts on what it measures.
    Dial,
    /// A branch: how things are meant to be.
    Plan,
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
    /// How far apart its children stand: a multiple of the usual gap, or on round ground of
    /// its unit.
    pub apart: f32,
    /// The part of its radius that round ground keeps free at its rim: a shore for its name,
    /// outside the line that marks its edge. It grows with the ground, so the name of a large
    /// thing is large.
    pub shore: f32,
    /// The least height of the shell over round ground, as a part of the radius it rises from;
    /// nothing for ground under the open sky. The shell is made higher, and then wider, until
    /// everything under it is inside.
    pub roof: f32,
}

impl Fit {
    const fn framed(floor: f32, rim: f32, head: f32) -> Fit {
        Fit { floor, rim, head, apron: 0.0, apart: 1.0, shore: 0.0, roof: 0.0 }
    }

    const fn ground(apart: f32) -> Fit {
        Fit { floor: 0.5, rim: 1.2, head: 0.0, apron: 0.0, apart, shore: Shape::SHORE, roof: 0.0 }
    }
}

impl Shape {
    pub const ALL: [Shape; 41] = [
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
        Shape::Plot,
        Shape::Plaza,
        Shape::Tower,
        Shape::Globe,
        Shape::Drum,
        Shape::Laptop,
        Shape::Cloud,
        Shape::Isle,
        Shape::Station,
        Shape::Dome,
        Shape::Server,
        Shape::Bolt,
        Shape::Clock,
        Shape::Dish,
        Shape::Shield,
        Shape::Chip,
        Shape::Bucket,
        Shape::Disk,
        Shape::Silo,
        Shape::Belt,
        Shape::Mast,
        Shape::Shelf,
        Shape::Lock,
        Shape::Sheet,
        Shape::Badge,
        Shape::Pawn,
        Shape::Dial,
        Shape::Plan,
    ];

    /// Whether the shape is a piece of ground that marks off a network: what is inside it is in one
    /// zone, and a link that leaves it crosses a boundary.
    pub const fn bounds(self) -> bool {
        matches!(self, Shape::Plot | Shape::Plaza | Shape::Dome)
    }

    /// Whether the shape is round ground: a disc that things stand on, inside a circle. Seen from
    /// far off it is a low disc with its name across it, however tall what stands on it is.
    pub const fn ground(self) -> bool {
        matches!(self, Shape::Hall | Shape::Plot | Shape::Plaza | Shape::Isle | Shape::Dome)
    }

    /// Whether the shape, shut, is drawn as a low disc at its foot. Ground under the open sky
    /// is; ground under a shell keeps its shell, and so its whole height.
    pub const fn low(self) -> bool {
        self.ground() && !matches!(self, Shape::Dome)
    }

    /// Whether the shape stands on a circle and not on a rectangle: it is set out by its widest
    /// side, where a box is set out by its corners. A station counts: the corners of its plinth
    /// are round.
    pub const fn round(self) -> bool {
        const ROUND: [Shape; 12] = [
            Shape::Cylinder,
            Shape::Sphere,
            Shape::Hub,
            Shape::Tower,
            Shape::Globe,
            Shape::Drum,
            Shape::Station,
            Shape::Chip,
            Shape::Bucket,
            Shape::Disk,
            Shape::Silo,
            Shape::Shelf,
        ];
        let mut at = 0;
        while at < ROUND.len() {
            if ROUND[at] as u8 == self as u8 {
                return true;
            }
            at += 1;
        }
        self.ground()
    }

    /// Whether the shape is that of a thing that keeps what is worth taking: a store of data,
    /// or a secret. A drum is one, and so is every token that is round; and a padlock.
    pub const fn keeps(self) -> bool {
        matches!(
            self,
            Shape::Drum | Shape::Chip | Shape::Bucket | Shape::Disk | Shape::Silo | Shape::Shelf | Shape::Lock
        )
    }

    /// How thick round ground is drawn when it is shut, in units.
    pub const LID: f32 = 1.6;

    /// How far the plinth of a station reaches beyond its rack on every side, and how thick it
    /// is, in units.
    pub const MARGIN: f32 = 0.3;
    pub const PLINTH: f32 = 0.1;

    /// The least height of a dome's shell, as a part of the radius it rises from.
    pub const ROOF: f32 = 0.45;

    /// The part of its radius, in from its rim, at which round ground is marked: its shore lies
    /// outside the mark, and links meet it on the mark.
    pub const SHORE: f32 = 0.09;

    /// The shapes whose open form spans their whole box (a frame, a tray, a floor with a border).
    /// The others are drawn open as a plain floor under their children.
    pub const fn fit(self) -> Option<Fit> {
        match self {
            Shape::Rack => Some(Fit::framed(0.06, 0.1, 0.46)),
            Shape::Station => Some(Fit::framed(0.06 + Shape::PLINTH, 0.1 + Shape::MARGIN, 0.46)),
            Shape::Unit => Some(Fit::framed(0.07, 0.07, 0.34)),
            Shape::Hall => Some(Fit::ground(1.0)),
            Shape::Plot | Shape::Plaza => Some(Fit::ground(4.0)),
            Shape::Isle => Some(Fit::ground(1.5)),
            Shape::Dome => Some(Fit { rim: 2.4, roof: Shape::ROOF, ..Fit::ground(4.0) }),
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

/// How the links of a kind are drawn. A relation's kind is looked up like any other kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Line {
    /// A thin quiet thread, lit when one of its ends is chosen.
    #[default]
    Thread,
    /// A cable in the kind's colour, always drawn.
    Cable,
    /// A thick pipe with something flowing in it: a connection between networks.
    Pipe,
    /// A dashed pipe: a tunnel through a network that is not one's own.
    Tunnel,
    /// Nothing, until one of its ends is chosen: a tie one asks about, such as the machine a
    /// thing runs on.
    Tie,
}

/// How many of a thing of this kind there are to do its work: what a failure of one of them
/// takes away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Copies {
    /// One: when it fails, nothing stands in for it.
    #[default]
    One,
    /// As many as it has members: a group, whose members stand in for each other.
    Members,
    /// Many, kept by whoever runs it: nothing of its own to fail alone.
    Many,
}

impl Copies {
    fn is_one(&self) -> bool {
        *self == Copies::One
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
    /// Round a middle, each in the free place nearest it, as islands lie in a sea.
    Pack,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kind {
    pub name: String,
    /// What is written on a thing of this kind, where that is not its name: a kind named as its
    /// maker's records name it (`AWS::S3::Bucket`) is written as people say it (`S3 bucket`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub shape: Shape,
    #[serde(default)]
    pub arrange: Arrange,
    #[serde(default)]
    pub line: Line,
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
    /// How many of a thing of this kind there are. A thing may say otherwise of itself, in an
    /// attribute `copies`: a number, or `many`.
    #[serde(default, skip_serializing_if = "Copies::is_one")]
    pub copies: Copies,
}

fn unit() -> [f32; 3] {
    [1.0; 3]
}

pub static FALLBACK: Kind = Kind::plain(String::new());

impl Kind {
    pub const fn plain(name: String) -> Self {
        Kind {
            name,
            label: None,
            shape: Shape::Box,
            arrange: Arrange::Floor,
            line: Line::Thread,
            size: [1.0; 3],
            color: None,
            group_by: None,
            plane: 0,
            order: 0,
            open_at: 0.0,
            copies: Copies::One,
        }
    }

    pub fn new(name: impl Into<String>) -> Self {
        Kind::plain(name.into())
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    pub fn arrange(mut self, arrange: Arrange) -> Self {
        self.arrange = arrange;
        self
    }

    pub fn line(mut self, line: Line) -> Self {
        self.line = line;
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

    pub fn copies(mut self, copies: Copies) -> Self {
        self.copies = copies;
        self
    }
}
