use crate::{Item, Layout, Lod};
use diorama_model::Shape;
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;

const HIDDEN: u32 = u32::MAX;

/// A thing as it is shown: its whole box, and whether it is open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub item: usize,
    pub center: Vec3,
    pub size: Vec3,
    pub open: bool,
    floor: f32,
    /// Round ground: a ray meets a disc, and a link meets its edge.
    ground: bool,
    /// Shut, it is a low disc at its foot.
    low: bool,
    unit: f32,
    /// Open ground: nothing of it is drawn, and a ray passes through it.
    pub bare: bool,
}

impl Solid {
    fn of(index: usize, item: &Item, open: bool) -> Solid {
        Solid {
            item: index,
            center: item.center,
            size: item.size,
            open,
            floor: item.floor,
            ground: item.shape.ground(),
            low: item.shape.low(),
            unit: item.unit,
            bare: item.bare,
        }
    }

    /// The box a ray can meet. A closed thing is met anywhere on it. An open one only on its
    /// floor, so that what is inside it can be reached. Round ground that is shut is a low disc,
    /// however tall what stands on it is.
    pub fn grip(&self) -> (Vec3, Vec3) {
        let thick = match (self.open, self.low) {
            (true, _) => self.floor,
            (false, true) => (Shape::LID * self.unit).min(self.size.y),
            (false, false) => return (self.center, self.size),
        };
        let low = self.center.y - self.size.y / 2.0;
        (Vec3::new(self.center.x, low + thick / 2.0, self.center.z), Vec3::new(self.size.x, thick, self.size.z))
    }

    /// Where a link that comes from `toward` meets it: the middle of what floats; on open round
    /// ground, the line that marks its edge, on the side the link comes from; the floor of
    /// another open thing; and otherwise the port its shape names (the face of a unit in a
    /// rack, the top of most things).
    pub fn anchor(&self, item: &Item, toward: Vec3) -> Vec3 {
        if item.plane > 0 {
            return self.center;
        }
        let (center, size) = self.grip();
        let top = center + Vec3::Y * size.y / 2.0;
        match (self.open, self.ground) {
            (true, true) => {
                let way = Vec2::new(toward.x - center.x, toward.z - center.z).try_normalize().unwrap_or(Vec2::Y);
                let reach = size.x.min(size.z) / 2.0 * (1.0 - Shape::SHORE);
                top + Vec3::new(way.x, 0.0, way.y) * reach
            }
            (true, false) => top,
            (false, true) if self.low => top,
            (false, _) => self.center + Vec3::from(item.shape.port()) * self.size,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub start: Vec3,
    pub end: Vec3,
    pub count: u32,
    /// How it is drawn: an index for `Layout::wire`.
    pub wire: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub item: usize,
    pub distance: f32,
    pub point: Vec3,
}

#[derive(Default)]
pub struct Scene {
    pub solids: Vec<Solid>,
    pub edges: Vec<Edge>,
    slots: Vec<u32>,
}

impl Scene {
    pub fn build(layout: &Layout, lod: &Lod) -> Scene {
        let mut solids = Vec::new();
        let mut slots = vec![HIDDEN; layout.len()];
        let mut pending: Vec<usize> = layout.roots().iter().rev().copied().collect();
        while let Some(index) = pending.pop() {
            let item = layout.item(index);
            let open = !item.children.is_empty() && lod.is_open(&item.key);
            slots[index] = solids.len() as u32;
            solids.push(Solid::of(index, item, open));
            if open {
                pending.extend(item.children.iter().rev());
            }
        }
        let mut scene = Scene { solids, edges: Vec::new(), slots };
        let mut merged: BTreeMap<(usize, usize, usize), u32> = BTreeMap::new();
        for &(from, to, wire) in layout.links() {
            let ends = (scene.shown(layout, from), scene.shown(layout, to));
            if ends.0 != ends.1 {
                *merged.entry((ends.0, ends.1, wire)).or_default() += 1;
            }
        }
        scene.edges = merged
            .into_iter()
            .map(|((from, to, wire), count)| {
                let (one, other) = (&scene.solids[scene.slots[from] as usize], &scene.solids[scene.slots[to] as usize]);
                Edge {
                    from,
                    to,
                    start: one.anchor(layout.item(from), other.center),
                    end: other.anchor(layout.item(to), one.center),
                    count,
                    wire,
                }
            })
            .collect();
        scene
    }

    pub fn index(&self, item: usize) -> Option<usize> {
        self.slots.get(item).filter(|&&slot| slot != HIDDEN).map(|&slot| slot as usize)
    }

    pub fn solid(&self, item: usize) -> Option<&Solid> {
        self.index(item).map(|slot| &self.solids[slot])
    }

    pub fn shown(&self, layout: &Layout, mut item: usize) -> usize {
        while self.slots[item] == HIDDEN {
            match layout.item(item).parent {
                Some(parent) => item = parent,
                None => break,
            }
        }
        item
    }

    pub fn hides(&self, eye: Vec3, point: Vec3, own: usize) -> bool {
        let reach = eye.distance(point);
        let direction = (point - eye) / reach.max(1e-6);
        let nearer = |solid: &Solid| cross(eye, direction, solid).is_some_and(|distance| distance < reach * 0.995);
        self.solids.iter().any(|solid| solid.item != own && nearer(solid))
    }

    pub fn pick(&self, origin: Vec3, direction: Vec3) -> Option<Hit> {
        self.solids
            .iter()
            .filter(|solid| !solid.bare)
            .filter_map(|solid| Some((cross(origin, direction, solid)?, solid.item)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(distance, item)| Hit { item, distance, point: origin + direction * distance })
    }
}

/// How far along a ray it meets a solid: its box, or its disc if it is round ground.
fn cross(origin: Vec3, direction: Vec3, solid: &Solid) -> Option<f32> {
    let (center, size) = solid.grip();
    // Measured in half sizes, the box is the cube from -1 to 1 and the disc the circle of radius 1.
    let half = (size / 2.0).max(Vec3::splat(1e-6));
    let (from, way) = ((origin - center) / half, direction / half);
    let inverse = way.recip();
    let (low, high) = ((Vec3::NEG_ONE - from) * inverse, (Vec3::ONE - from) * inverse);
    let (mut enter, mut leave) = (low.min(high).max_element().max(0.0), low.max(high).min_element());
    if solid.ground {
        let (flat, heading) = (Vec2::new(from.x, from.z), Vec2::new(way.x, way.z));
        let (turn, lean, outside) = (heading.length_squared(), flat.dot(heading), flat.length_squared() - 1.0);
        if turn < 1e-12 {
            return (outside <= 0.0 && leave >= enter).then_some(enter);
        }
        let inside = lean * lean - turn * outside;
        if inside < 0.0 {
            return None;
        }
        enter = enter.max((-lean - inside.sqrt()) / turn);
        leave = leave.min((-lean + inside.sqrt()) / turn);
    }
    (leave >= enter).then_some(enter)
}
