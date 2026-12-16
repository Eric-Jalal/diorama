use crate::color::{hue, tone};
use diorama_model::{Arrange, Entity, Fit, Key, Kind, Line, Shape, Status, World};
use glam::{Vec2, Vec3};
use std::collections::HashMap;

const DEPTH: u8 = 24;
const OPEN_AT: f32 = 0.1;
/// How many units a column of a rack holds before a second column is begun.
const TALL: usize = 8;

#[derive(Clone, Debug)]
pub struct Item {
    pub key: Key,
    pub label: String,
    pub kind: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub depth: u8,
    pub plane: u8,
    pub order: i32,
    pub shape: Shape,
    pub arrange: Arrange,
    /// The measure the shape's details are drawn to: the smallest side its kind declares.
    pub unit: f32,
    pub color: [f32; 3],
    pub status: Status,
    pub worst: Status,
    pub load: Option<f32>,
    pub inside: u32,
    pub open_at: f32,
    pub center: Vec3,
    pub size: Vec3,
    pub floor: f32,
    /// The piece of ground that marks off the network this stands in, if any: itself, if it is one.
    pub zone: Option<usize>,
    offset: Vec3,
    pad: f32,
    apron: f32,
}

/// How the links of one kind are drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    pub kind: String,
    pub line: Line,
    pub color: Option<[f32; 3]>,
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
    wires: Vec<Wire>,
    links: Vec<(usize, usize, usize)>,
    near: Vec<Vec<usize>>,
    placed: Vec<bool>,
    min: Vec3,
    max: Vec3,
}

struct Plan {
    size: Vec3,
    floor: f32,
    pad: f32,
    apron: f32,
}

/// The room a thing keeps around its children.
#[derive(Clone, Copy)]
enum Room {
    /// The ground itself: no floor, no margin, and wide gaps between worlds.
    Ground,
    /// A plain thing: a floor and a margin in proportion to the smallest child.
    Plain,
    /// A shape that says what it keeps, in parts of its unit.
    Fitted(Fit, f32),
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
        layout.spread(&roots);
        layout.min = layout.items.iter().map(Item::min).fold(Vec3::ZERO, Vec3::min);
        layout.max = layout.items.iter().map(Item::max).fold(Vec3::ZERO, Vec3::max);
        layout
    }

    /// Sets the worlds out on the ground. Roots of one order are packed together, and the orders
    /// stand side by side from left to right with their fronts in line: the public internet, then
    /// the network behind it, then the one behind that. With one order, it is one packed block.
    fn spread(&mut self, roots: &[usize]) {
        let mut orders: Vec<i32> = roots.iter().map(|&root| self.items[root].order).collect();
        orders.sort_unstable();
        orders.dedup();
        let blocks: Vec<(Vec<usize>, Plan)> = orders
            .iter()
            .map(|&order| {
                let block: Vec<usize> = roots.iter().copied().filter(|&root| self.items[root].order == order).collect();
                let plan = self.arrange(&block, Arrange::Floor, Room::Ground);
                (block, plan)
            })
            .collect();
        let widest = blocks.iter().map(|(_, plan)| plan.size.x).fold(0.0, f32::max);
        let deepest = blocks.iter().map(|(_, plan)| plan.size.z).fold(0.0, f32::max);
        let gap = (0.16 * widest).max(2.0);
        let across =
            blocks.iter().map(|(_, plan)| plan.size.x).sum::<f32>() + gap * blocks.len().saturating_sub(1) as f32;
        let mut left = -across / 2.0;
        for (block, plan) in blocks {
            let base = Vec3::new(left + plan.size.x / 2.0, 0.0, (deepest - plan.size.z) / 2.0);
            self.settle(&block, base, plan.size, plan.pad, plan.apron);
            left += plan.size.x + gap;
        }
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

    /// Every link: the thing it leaves, the thing it reaches, and its wire.
    pub fn links(&self) -> &[(usize, usize, usize)] {
        &self.links
    }

    pub fn wire(&self, index: usize) -> &Wire {
        &self.wires[index]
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
            order: kind.order,
            shape: kind.shape,
            arrange: kind.arrange,
            unit: kind.unit(),
            color: color(kind, entity),
            status: entity.status,
            worst: entity.status,
            load: entity.load,
            inside: 0,
            open_at: if kind.open_at > 0.0 { kind.open_at } else { OPEN_AT },
            center: Vec3::ZERO,
            size: Vec3::from(kind.size).max(Vec3::splat(0.01)),
            floor: 0.0,
            zone: if kind.shape.bounds() { Some(index) } else { parent.and_then(|parent| self.items[parent].zone) },
            offset: Vec3::ZERO,
            pad: 0.0,
            apron: 0.0,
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
        let room = kind.shape.fit().map_or(Room::Plain, |fit| Room::Fitted(fit, kind.unit()));
        let plan = self.arrange(&kids, kind.arrange, room);
        let worst = kids.iter().fold(entity.status, |worst, &kid| worst.worst(self.items[kid].worst));
        let inside = kids.iter().map(|&kid| self.items[kid].inside + 1).sum();
        let item = &mut self.items[index];
        (item.size, item.floor, item.pad, item.apron) = (plan.size, plan.floor, plan.pad, plan.apron);
        (item.worst, item.inside, item.children) = (worst, inside, kids);
        index
    }

    fn connect(&mut self, world: &World) {
        self.near = vec![Vec::new(); self.items.len()];
        for relation in world.relations() {
            if let (Some(from), Some(to)) = (self.find(&relation.from), self.find(&relation.to)) {
                let known = self.wires.iter().position(|wire| wire.kind == relation.kind);
                let wire = known.unwrap_or_else(|| {
                    let kind = world.kind(&relation.kind);
                    self.wires.push(Wire { kind: relation.kind.clone(), line: kind.line, color: kind.color });
                    self.wires.len() - 1
                });
                self.links.push((from, to, wire));
                self.near[from].push(to);
                self.near[to].push(from);
            }
        }
        self.links.sort_unstable();
        self.links.dedup();
    }

    fn arrange(&mut self, kids: &[usize], how: Arrange, room: Room) -> Plan {
        let unit = kids.iter().map(|&kid| self.items[kid].size.x.min(self.items[kid].size.z)).fold(f32::MAX, f32::min);
        let widest = kids.iter().map(|&kid| self.items[kid].radius()).fold(0.0, f32::max);
        let (floor, pad, head, apron) = match room {
            Room::Ground => (0.0, 0.0, 0.0, 0.0),
            Room::Plain => (0.06 * unit, 0.4 * unit, 0.0, 0.0),
            Room::Fitted(fit, unit) => (fit.floor * unit, fit.rim * unit, fit.head * unit, fit.apron * unit),
        };
        let gap = match room {
            Room::Ground => (0.3 * unit).max(0.3 * widest),
            Room::Plain => 0.3 * unit,
            Room::Fitted(fit, _) => 0.3 * unit * fit.apart,
        };
        let ground = self.on_plane(kids, 0);
        let (mut inner, height) = match how {
            Arrange::Floor => self.shelve(&ground, gap, floor),
            Arrange::Stack => self.stack(&ground, floor),
            Arrange::Row => self.row(&ground, floor),
        };
        for &kid in &ground {
            self.items[kid].offset.z -= apron / 2.0;
        }
        for plane in self.planes(kids) {
            let members = self.on_plane(kids, plane);
            let cell = self.cell(&members);
            while columns(inner.x, cell.x) * columns(inner.y, cell.y) < members.len() {
                if inner.x <= inner.y { inner.x += cell.x } else { inner.y += cell.y }
            }
        }
        let size = Vec3::new(inner.x + 2.0 * pad, floor + height + head, inner.y + 2.0 * pad + apron);
        Plan { size, floor, pad, apron }
    }

    /// Side by side in shelves. Racks in one hall are made as tall as the tallest, and what is
    /// taller than it is deep gets an aisle in front of it, so a row does not hide the next.
    fn shelve(&mut self, kids: &[usize], gap: f32, floor: f32) -> (Vec2, f32) {
        if kids.is_empty() {
            return (Vec2::ZERO, 0.0);
        }
        let stacked = |layout: &Layout, kid: usize| layout.items[kid].arrange == Arrange::Stack;
        let tallest =
            kids.iter().filter(|&&kid| stacked(self, kid)).map(|&kid| self.items[kid].size.y).fold(0.0, f32::max);
        for &kid in kids {
            if stacked(self, kid) {
                self.items[kid].size.y = tallest;
            }
        }
        let sizes: Vec<Vec3> = kids.iter().map(|&kid| self.items[kid].size).collect();
        let aisle = sizes.iter().filter(|size| size.y > 1.2 * size.z).map(|size| 0.8 * size.y).fold(0.0, f32::max);
        let gaps = Vec2::new(gap, gap.max(aisle));
        let area: f32 = sizes.iter().map(|size| (size.x + gaps.x) * (size.z + gaps.y)).sum();
        let widest = sizes.iter().map(|size| size.x).fold(0.0, f32::max);
        let waste = |extent: Vec2| extent.x * extent.y * (1.0 + 0.6 * (extent.x / extent.y).ln().abs());
        let (_, extent, places) = [0.7, 0.85, 1.0, 1.15, 1.3, 1.5, 1.8]
            .into_iter()
            .map(|stretch| {
                let (extent, places) = shelves(&sizes, gaps, (area.sqrt() * stretch).max(widest));
                (waste(extent), extent, places)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("there is a shelf width to try");
        for (&kid, place) in kids.iter().zip(places) {
            self.items[kid].offset = Vec3::new(place.x - extent.x / 2.0, floor, place.y - extent.y / 2.0);
        }
        (extent, sizes.iter().map(|size| size.y).fold(0.0, f32::max))
    }

    /// One above the other, in as many columns as keep a column from growing too tall. Every
    /// child is made the size of the largest, as the units of a rack are.
    fn stack(&mut self, kids: &[usize], floor: f32) -> (Vec2, f32) {
        if kids.is_empty() {
            return (Vec2::ZERO, 0.0);
        }
        let cell = kids.iter().fold(Vec3::ZERO, |cell, &kid| cell.max(self.items[kid].size));
        let across = kids.len().div_ceil(TALL);
        let rows = kids.len().div_ceil(across);
        let (between, above) = (0.16 * cell.y, 0.14 * cell.y);
        let pitch = Vec2::new(cell.x + between, cell.y + above);
        for (at, &kid) in kids.iter().enumerate() {
            let (column, row) = ((at / rows) as f32, (at % rows) as f32);
            let item = &mut self.items[kid];
            item.size = cell;
            item.offset = Vec3::new((column - (across - 1) as f32 / 2.0) * pitch.x, floor + row * pitch.y, 0.0);
        }
        (Vec2::new(across as f32 * pitch.x - between, cell.z), rows as f32 * pitch.y)
    }

    /// In one row from left to right, each its own size, standing on the floor with faces flush.
    fn row(&mut self, kids: &[usize], floor: f32) -> (Vec2, f32) {
        if kids.is_empty() {
            return (Vec2::ZERO, 0.0);
        }
        let cell = kids.iter().fold(Vec3::ZERO, |cell, &kid| cell.max(self.items[kid].size));
        let gap = 0.16 * cell.y;
        let wide = kids.iter().map(|&kid| self.items[kid].size.x).sum::<f32>() + gap * (kids.len() - 1) as f32;
        let mut left = -wide / 2.0;
        for &kid in kids {
            let item = &mut self.items[kid];
            item.offset = Vec3::new(left + item.size.x / 2.0, floor, (cell.z - item.size.z) / 2.0);
            left += item.size.x + gap;
        }
        (Vec2::new(wide, cell.z), cell.y)
    }

    fn settle(&mut self, kids: &[usize], base: Vec3, size: Vec3, pad: f32, apron: f32) {
        for kid in self.on_plane(kids, 0) {
            self.put(kid, base + self.items[kid].offset);
        }
        let inner = Vec2::new(size.x - 2.0 * pad, size.z - 2.0 * pad - apron);
        let base = base - Vec3::Z * apron / 2.0;
        let clear = (0.08 * size.x.max(size.z)).max(1.2);
        let mut level = base.y + size.y;
        for plane in self.planes(kids) {
            let members = self.on_plane(kids, plane);
            let cell = self.cell(&members);
            level += clear;
            let (across, deep) = (columns(inner.x, cell.x), columns(inner.y, cell.y));
            let slots: Vec<Vec2> = (0..across * deep)
                .map(|slot| Vec2::new(spread(slot % across, across, inner.x), spread(slot / across, deep, inner.y)))
                .collect();
            let mut taken = vec![false; slots.len()];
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
            level += members.iter().map(|&member| self.items[member].size.y).fold(0.0, f32::max);
        }
    }

    fn put(&mut self, index: usize, base: Vec3) {
        let item = &mut self.items[index];
        item.center = base + Vec3::Y * item.size.y / 2.0;
        self.placed[index] = true;
        let (kids, size, pad, apron) = (std::mem::take(&mut item.children), item.size, item.pad, item.apron);
        if !kids.is_empty() {
            self.settle(&kids, base, size, pad, apron);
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
        Vec2::new(size.x * 1.4, size.z * 1.7)
    }
}

fn shelves(sizes: &[Vec3], gaps: Vec2, limit: f32) -> (Vec2, Vec<Vec2>) {
    let (mut x, mut z, mut depth, mut width) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut places = Vec::with_capacity(sizes.len());
    for size in sizes {
        if x > 0.0 && x + size.x > limit {
            z += depth + gaps.y;
            (x, depth) = (0.0, 0.0);
        }
        places.push(Vec2::new(x + size.x / 2.0, z + size.z / 2.0));
        x += size.x + gaps.x;
        width = width.max(x - gaps.x);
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
