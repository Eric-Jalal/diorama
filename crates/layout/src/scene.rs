use crate::{Item, Layout, Lod};
use glam::Vec3;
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
}

impl Solid {
    fn of(index: usize, item: &Item, open: bool) -> Solid {
        Solid { item: index, center: item.center, size: item.size, open, floor: item.floor }
    }

    /// The box a ray can meet: all of it when closed, only its floor when open, so that what is
    /// inside an open thing can be reached.
    pub fn grip(&self) -> (Vec3, Vec3) {
        if !self.open {
            return (self.center, self.size);
        }
        let low = self.center.y - self.size.y / 2.0;
        (
            Vec3::new(self.center.x, low + self.floor / 2.0, self.center.z),
            Vec3::new(self.size.x, self.floor, self.size.z),
        )
    }

    /// Where a link meets it: the middle of what floats, the floor of what is open, and otherwise
    /// the port its shape names (the face of a unit in a rack, the top of most things).
    pub fn anchor(&self, item: &Item) -> Vec3 {
        if item.plane > 0 {
            return self.center;
        }
        if self.open {
            let (center, size) = self.grip();
            return center + Vec3::Y * size.y / 2.0;
        }
        self.center + Vec3::from(item.shape.port()) * self.size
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
            .map(|((from, to, wire), count)| Edge {
                from,
                to,
                start: scene.solids[scene.slots[from] as usize].anchor(layout.item(from)),
                end: scene.solids[scene.slots[to] as usize].anchor(layout.item(to)),
                count,
                wire,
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
            .filter_map(|solid| Some((cross(origin, direction, solid)?, solid.item)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(distance, item)| Hit { item, distance, point: origin + direction * distance })
    }
}

fn cross(origin: Vec3, direction: Vec3, solid: &Solid) -> Option<f32> {
    let inverse = direction.recip();
    let (center, size) = solid.grip();
    let low = (center - size / 2.0 - origin) * inverse;
    let high = (center + size / 2.0 - origin) * inverse;
    let enter = low.min(high).max_element().max(0.0);
    let leave = low.max(high).min_element();
    (leave >= enter).then_some(enter)
}
