use crate::color::{hue, tone};
use diorama_model::{Entity, Key, Kind, Shape, Status, World};
use glam::{Vec2, Vec3};
use std::collections::HashMap;

const DEPTH: u8 = 24;
const OPEN_AT: f32 = 0.1;

#[derive(Clone, Debug)]
pub struct Item {
    pub key: Key,
    pub label: String,
    pub kind: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub depth: u8,
    pub plane: u8,
    pub shape: Shape,
    pub color: [f32; 3],
    pub status: Status,
    pub worst: Status,
    pub load: Option<f32>,
    pub inside: u32,
    pub open_at: f32,
    pub center: Vec3,
    pub size: Vec3,
    pub floor: f32,
    offset: Vec3,
    pad: f32,
}

impl Item {
    pub fn min(&self) -> Vec3 {
        self.center - self.size / 2.0
    }

    pub fn max(&self) -> Vec3 {
        self.center + self.size / 2.0
    }

    pub fn base(&self) -> Vec3 {
        self.center - Vec3::Y * self.size.y / 2.0
    }

    pub fn radius(&self) -> f32 {
        self.size.x.max(self.size.z) / 2.0
    }

    pub fn distance(&self, point: Vec3) -> f32 {
        point.clamp(self.min(), self.max()).distance(point)
    }
}

#[derive(Default)]
pub struct Layout {
    revision: u64,
    items: Vec<Item>,
    index: HashMap<Key, usize>,
    roots: Vec<usize>,
    links: Vec<(usize, usize)>,
    near: Vec<Vec<usize>>,
    placed: Vec<bool>,
    min: Vec3,
    max: Vec3,
}

struct Plan {
    size: Vec3,
    floor: f32,
    pad: f32,
}

impl Layout {
    pub fn build(world: &World) -> Layout {
        let mut layout = Layout { revision: world.revision(), ..Default::default() };
        let mut roots: Vec<&Entity> = world.roots().collect();
        sort(world, &mut roots);
        layout.roots = roots.iter().map(|root| layout.measure(world, root, None, 0)).collect();
        layout.connect(world);
        layout.placed = vec![false; layout.items.len()];
        let roots = layout.roots.clone();
        if !roots.is_empty() {
            let plan = layout.arrange(&roots, false);
            layout.settle(&roots, Vec3::ZERO, plan.size, plan.pad);
        }
        layout.min = layout.items.iter().map(Item::min).fold(Vec3::ZERO, Vec3::min);
        layout.max = layout.items.iter().map(Item::max).fold(Vec3::ZERO, Vec3::max);
        layout
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn item(&self, index: usize) -> &Item {
        &self.items[index]
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn find(&self, key: &str) -> Option<usize> {
        self.index.get(key).copied()
    }

    pub fn get(&self, key: &str) -> Option<&Item> {
        self.find(key).map(|index| &self.items[index])
    }

    pub fn roots(&self) -> &[usize] {
        &self.roots
    }

    pub fn links(&self) -> &[(usize, usize)] {
        &self.links
    }

    pub fn near(&self, index: usize) -> &[usize] {
        &self.near[index]
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        (self.min, self.max)
    }

    fn measure(&mut self, world: &World, entity: &Entity, parent: Option<usize>, depth: u8) -> usize {
        let kind = world.kind(&entity.kind);
        let index = self.items.len();
        self.items.push(Item {
            key: entity.key.clone(),
            label: entity.label().to_string(),
            kind: entity.kind.clone(),
            parent,
            children: Vec::new(),
            depth,
            plane: kind.plane,
            shape: kind.shape,
            color: color(kind, entity),
            status: entity.status,
            worst: entity.status,
            load: entity.load,
            inside: 0,
            open_at: if kind.open_at > 0.0 { kind.open_at } else { OPEN_AT },
            center: Vec3::ZERO,
            size: Vec3::from(kind.size).max(Vec3::splat(0.01)),
            floor: 0.0,
            offset: Vec3::ZERO,
            pad: 0.0,
        });
        self.index.insert(entity.key.clone(), index);
        if depth >= DEPTH {
            return index;
        }
        let mut children: Vec<&Entity> = world.children(&entity.key).collect();
        if children.is_empty() {
            return index;
        }
        sort(world, &mut children);
        let kids: Vec<usize> =
            children.iter().map(|child| self.measure(world, child, Some(index), depth + 1)).collect();
        let plan = self.arrange(&kids, true);
        let worst = kids.iter().fold(entity.status, |worst, &kid| worst.worst(self.items[kid].worst));
        let inside = kids.iter().map(|&kid| self.items[kid].inside + 1).sum();
        let item = &mut self.items[index];
        (item.size, item.floor, item.pad) = (plan.size, plan.floor, plan.pad);
        (item.worst, item.inside, item.children) = (worst, inside, kids);
        index
    }

    fn connect(&mut self, world: &World) {
        self.near = vec![Vec::new(); self.items.len()];
        for relation in world.relations() {
            if let (Some(from), Some(to)) = (self.find(&relation.from), self.find(&relation.to)) {
                self.links.push((from, to));
                self.near[from].push(to);
                self.near[to].push(from);
            }
        }
        self.links.sort_unstable();
        self.links.dedup();
    }

    fn arrange(&mut self, kids: &[usize], floored: bool) -> Plan {
        let unit = kids.iter().map(|&kid| self.items[kid].size.x.min(self.items[kid].size.z)).fold(f32::MAX, f32::min);
        let widest = kids.iter().map(|&kid| self.items[kid].radius()).fold(0.0, f32::max);
        let gap = if floored { 0.3 * unit } else { (0.3 * unit).max(0.3 * widest) };
        let pad = 0.4 * unit;
        let floor = if floored { 0.06 * unit } else { 0.0 };
        let ground = self.on_plane(kids, 0);
        let (mut inner, height) = self.shelve(&ground, gap, floor);
        for plane in self.planes(kids) {
            let members = self.on_plane(kids, plane);
            let cell = self.cell(&members);
            while columns(inner.x, cell.x) * columns(inner.y, cell.y) < members.len() {
                if inner.x <= inner.y { inner.x += cell.x } else { inner.y += cell.y }
            }
        }
        Plan { size: Vec3::new(inner.x + 2.0 * pad, floor + height, inner.y + 2.0 * pad), floor, pad }
    }

    fn shelve(&mut self, kids: &[usize], gap: f32, floor: f32) -> (Vec2, f32) {
        if kids.is_empty() {
            return (Vec2::ZERO, 0.0);
        }
        let sizes: Vec<Vec3> = kids.iter().map(|&kid| self.items[kid].size).collect();
        let area: f32 = sizes.iter().map(|size| (size.x + gap) * (size.z + gap)).sum();
        let widest = sizes.iter().map(|size| size.x).fold(0.0, f32::max);
        let waste = |extent: Vec2| extent.x * extent.y * (1.0 + 0.6 * (extent.x / extent.y).ln().abs());
        let (_, extent, places) = [0.7, 0.85, 1.0, 1.15, 1.3, 1.5, 1.8]
            .into_iter()
            .map(|stretch| {
                let (extent, places) = shelves(&sizes, gap, (area.sqrt() * stretch).max(widest));
                (waste(extent), extent, places)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("there is a shelf width to try");
        for (&kid, place) in kids.iter().zip(places) {
            self.items[kid].offset = Vec3::new(place.x - extent.x / 2.0, floor, place.y - extent.y / 2.0);
        }
        (extent, sizes.iter().map(|size| size.y).fold(0.0, f32::max))
    }

    fn settle(&mut self, kids: &[usize], base: Vec3, size: Vec3, pad: f32) {
        for kid in self.on_plane(kids, 0) {
            self.put(kid, base + self.items[kid].offset);
        }
        let inner = Vec2::new(size.x - 2.0 * pad, size.z - 2.0 * pad);
        let hover = (0.2 * size.x.max(size.z)).max(3.0 * size.y);
        for plane in self.planes(kids) {
            let members = self.on_plane(kids, plane);
            let cell = self.cell(&members);
            let (across, deep) = (columns(inner.x, cell.x), columns(inner.y, cell.y));
            let slots: Vec<Vec2> = (0..across * deep)
                .map(|slot| Vec2::new(spread(slot % across, across, inner.x), spread(slot / across, deep, inner.y)))
                .collect();
            let mut taken = vec![false; slots.len()];
            let level = base.y + size.y + plane as f32 * hover;
            let (tied, free): (Vec<usize>, Vec<usize>) =
                members.iter().partition(|&&member| self.pull(member).is_some());
            for member in tied.into_iter().chain(free) {
                let wish = self.pull(member).map(|pull| pull - Vec2::new(base.x, base.z));
                let slot = (0..slots.len())
                    .filter(|&slot| !taken[slot])
                    .min_by(|&a, &b| match wish {
                        Some(wish) => slots[a].distance_squared(wish).total_cmp(&slots[b].distance_squared(wish)),
                        None => a.cmp(&b),
                    })
                    .unwrap_or(0);
                taken[slot] = true;
                self.put(member, Vec3::new(base.x + slots[slot].x, level, base.z + slots[slot].y));
            }
        }
    }

    fn put(&mut self, index: usize, base: Vec3) {
        let item = &mut self.items[index];
        item.center = base + Vec3::Y * item.size.y / 2.0;
        self.placed[index] = true;
        let (kids, size, pad) = (std::mem::take(&mut item.children), item.size, item.pad);
        if !kids.is_empty() {
            self.settle(&kids, base, size, pad);
        }
        self.items[index].children = kids;
    }

    fn pull(&self, index: usize) -> Option<Vec2> {
        let placed: Vec<Vec3> = self.near[index]
            .iter()
            .filter(|&&other| self.placed[other])
            .map(|&other| self.items[other].center)
            .collect();
        let sum = placed.iter().fold(Vec3::ZERO, |sum, &center| sum + center);
        (!placed.is_empty()).then(|| Vec2::new(sum.x, sum.z) / placed.len() as f32)
    }

    fn on_plane(&self, kids: &[usize], plane: u8) -> Vec<usize> {
        kids.iter().copied().filter(|&kid| self.items[kid].plane == plane).collect()
    }

    fn planes(&self, kids: &[usize]) -> Vec<u8> {
        let mut planes: Vec<u8> = kids.iter().map(|&kid| self.items[kid].plane).filter(|&plane| plane > 0).collect();
        planes.sort_unstable();
        planes.dedup();
        planes
    }

    fn cell(&self, members: &[usize]) -> Vec2 {
        let size = members.iter().fold(Vec3::ZERO, |size, &member| size.max(self.items[member].size));
        Vec2::new(size.x, size.z) * 1.6
    }
}

fn shelves(sizes: &[Vec3], gap: f32, limit: f32) -> (Vec2, Vec<Vec2>) {
    let (mut x, mut z, mut depth, mut width) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut places = Vec::with_capacity(sizes.len());
    for size in sizes {
        if x > 0.0 && x + size.x > limit {
            z += depth + gap;
            (x, depth) = (0.0, 0.0);
        }
        places.push(Vec2::new(x + size.x / 2.0, z + size.z / 2.0));
        x += size.x + gap;
        width = width.max(x - gap);
        depth = depth.max(size.z);
    }
    (Vec2::new(width, z + depth), places)
}

fn columns(extent: f32, cell: f32) -> usize {
    ((extent / cell).floor() as usize).max(1)
}

fn spread(slot: usize, count: usize, extent: f32) -> f32 {
    ((slot as f32 + 0.5) / count as f32 - 0.5) * extent
}

fn sort(world: &World, entities: &mut [&Entity]) {
    entities.sort_by_cached_key(|entity| {
        let kind = world.kind(&entity.kind);
        let group = kind.group_by.as_ref().and_then(|attr| entity.attrs.get(attr)).cloned().unwrap_or_default();
        (kind.plane, kind.order, group, entity.key.clone())
    });
}

fn color(kind: &Kind, entity: &Entity) -> [f32; 3] {
    let group = kind.group_by.as_ref().and_then(|attr| entity.attrs.get(attr));
    match (group, kind.color) {
        (Some(group), _) => tone(hue(group), 0.36, 0.54),
        (None, Some(color)) => color,
        (None, None) => tone(hue(&entity.kind), 0.22, 0.5),
    }
}
