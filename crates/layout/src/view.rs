//! The ways one world can be laid out. The world is the same in each; what differs is what
//! is allowed to enclose, and how far apart things stand.

use diorama_model::Shape;

/// A way of laying a world out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    /// Dense, and built by what belongs to what: a cluster is a floor, a namespace an island on
    /// it, a workload a rack on the island. It answers what runs where.
    #[default]
    City,
    /// Wide, and built by what can talk to what: only a network encloses. A network that owns
    /// its addresses is a sphere, a part of one is a circle, and everything else stands apart
    /// on open ground. It answers what is fenced in by what.
    Country,
}

impl View {
    pub const ALL: [View; 2] = [View::City, View::Country];

    /// How far apart things stand in the country: each keeps a circle this many times its own
    /// around it.
    const APART: f32 = 1.7;

    pub fn name(self) -> &'static str {
        match self {
            View::City => "city",
            View::Country => "country",
        }
    }

    pub fn named(name: &str) -> Option<View> {
        View::ALL.into_iter().find(|view| view.name() == name)
    }

    /// The view after this one, and round again.
    pub fn next(self) -> View {
        match self {
            View::City => View::Country,
            View::Country => View::City,
        }
    }

    /// The shape a thing of some shape is given in this view. In the country a hall, the floor
    /// of a cluster, is a network of its own and so a sphere.
    pub fn shape(self, shape: Shape) -> Shape {
        match (self, shape) {
            (View::Country, Shape::Hall) => Shape::Dome,
            _ => shape,
        }
    }

    /// Whether ground of some shape is open ground in this view: it holds what belongs to it
    /// together, but it is not drawn, it is never shut, and it cannot be pointed at. In the
    /// country an island is: it groups by purpose, and fences nothing in.
    pub fn open(self, shape: Shape) -> bool {
        self == View::Country && shape == Shape::Isle
    }

    /// How many times its own circle a thing keeps around it where things are packed round a
    /// middle.
    pub fn apart(self) -> f32 {
        match self {
            View::City => 1.0,
            View::Country => View::APART,
        }
    }
}
