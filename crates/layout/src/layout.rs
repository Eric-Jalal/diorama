use crate::View;
use crate::color::{hue, tone};
use diorama_model::{Arrange, Entity, Fit, Key, Kind, Line, Shape, Status, World};
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::f32::consts::{SQRT_2, TAU};

const DEPTH: u8 = 24;
const OPEN_AT: f32 = 0.1;
/// How many units a column of a rack holds before a second column is begun.
const TALL: usize = 8;
/// More children than this are not packed one by one but set on rings: packing looks at every
/// pair for every child.
const CROWD: usize = 120;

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
    /// How tall it is with everything that hovers over it.
    pub tall: f32,
    /// The piece of ground that marks off the network this stands in, if any: itself, if it is one.
    pub zone: Option<usize>,
    /// Open ground: it holds its things together and is not drawn, never shut and not pointed at.
    pub bare: bool,
    offset: Vec3,
    /// The part of its floor things hover over, and how far behind its middle that part's middle is.
    inner: Vec2,
    shift: f32,
    /// How high above its foot the lowest of what hovers begins.
    over: f32,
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

    /// The radius of the circle it stands on: its widest side if it is round, its corners if it
    /// is a box.
    pub fn footing(&self) -> f32 {
        match self.shape.round() {
            true => self.radius(),
            false => Vec2::new(self.size.x, self.size.z).length() / 2.0,
        }
    }

    pub fn distance(&self, point: Vec3) -> f32 {
        point.clamp(self.min(), self.max()).distance(point)
    }
}

#[derive(Default)]
pub struct Layout {
    revision: u64,
    shape: u64,
    view: View,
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
    inner: Vec2,
    shift: f32,
    over: f32,
    tall: f32,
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
    /// Round ground: what stands on it stays inside a circle, a rim's width from its edge.
    Round(Fit, f32),
}

impl Layout {
    /// Lays a world out as a city.
    pub fn build(world: &World) -> Layout {
        Layout::build_as(world, View::City)
    }

    /// Lays a world out in a view.
    pub fn build_as(world: &World, view: View) -> Layout {
        let mut layout = Layout { revision: world.revision(), shape: world.shape(), view, ..Default::default() };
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
            self.settle(&block, base, plan.size, plan.inner, plan.shift, plan.over);
            left += plan.size.x + gap;
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The shape of the world it was laid out for.
    pub fn shape(&self) -> u64 {
        self.shape
    }

    /// Brings the numbers of some things up to date where they stand: nothing is set out again.
    /// For a world whose shape is the one this was laid out for.
    pub fn refresh(&mut self, world: &World, touched: impl IntoIterator<Item = Key>) {
        for key in touched {
            if let (Some(&index), Some(entity)) = (self.index.get(&key), world.get(&key)) {
                self.items[index].load = entity.load;
            }
        }
        self.revision = world.revision();
    }

    /// The view it was laid out in.
    pub fn view(&self) -> View {
        self.view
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

    /// The index of the way links of a kind are drawn, if there is a link of that kind.
    pub fn wire_of(&self, kind: &str) -> Option<usize> {
        self.wires.iter().position(|wire| wire.kind == kind)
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
        let (shape, bare) = (self.view.shape(kind.shape), self.view.open(kind.shape));
        self.items.push(Item {
            key: entity.key.clone(),
            label: entity.label().to_string(),
            kind: world.title(&entity.kind).to_string(),
            parent,
            children: Vec::new(),
            depth,
            plane: kind.plane,
            order: kind.order,
            shape,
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
            tall: kind.size[1].max(0.01),
            zone: if kind.shape.bounds() { Some(index) } else { parent.and_then(|parent| self.items[parent].zone) },
            bare,
            offset: Vec3::ZERO,
            inner: Vec2::ZERO,
            shift: 0.0,
            over: 0.0,
        });
        self.index.insert(entity.key.clone(), index);
        // Ground under a shell has its shell even when nothing stands on it.
        if let Some(fit) = shape.fit().filter(|fit| fit.roof > 0.0) {
            let item = &mut self.items[index];
            let mark = item.size.x.min(item.size.z) / 2.0 * (1.0 - fit.shore);
            item.size.y = fit.floor * kind.unit() + fit.roof * mark;
            item.tall = item.size.y;
        }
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
        let room = match shape.fit() {
            // Open ground has no floor of its own: what is on it stands on the ground under it.
            Some(fit) if bare => Room::Round(Fit { floor: 0.0, ..fit }, kind.unit()),
            Some(fit) if shape.ground() => Room::Round(fit, kind.unit()),
            Some(fit) => Room::Fitted(fit, kind.unit()),
            None => Room::Plain,
        };
        let plan = self.arrange(&kids, kind.arrange, room);
        let worst = kids.iter().fold(entity.status, |worst, &kid| worst.worst(self.items[kid].worst));
        let inside = kids.iter().map(|&kid| self.items[kid].inside + 1).sum();
        let item = &mut self.items[index];
        (item.size, item.floor, item.tall) = (plan.size, plan.floor, plan.tall);
        (item.inner, item.shift, item.over) = (plan.inner, plan.shift, plan.over);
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
            Room::Fitted(fit, unit) | Room::Round(fit, unit) => {
                (fit.floor * unit, fit.rim * unit, fit.head * unit, fit.apron * unit)
            }
        };
        let gap = match room {
            Room::Ground => (0.3 * unit).max(0.3 * widest),
            Room::Plain => 0.3 * unit,
            Room::Fitted(fit, _) => 0.3 * unit * fit.apart,
            // On round ground the gap is the ground's own measure, not its smallest child's: an
            // island of islands would else keep them a whole island apart.
            Room::Round(fit, measure) => measure * fit.apart,
        };
        let ground = self.on_plane(kids, 0);
        let (mut inner, height) = match how {
            Arrange::Floor => self.shelve(&ground, gap, floor),
            Arrange::Stack => self.stack(&ground, floor),
            Arrange::Row => self.row(&ground, floor),
            Arrange::Pack => self.pack(&ground, gap, floor),
        };
        for &kid in &ground {
            self.items[kid].offset.z -= apron / 2.0;
        }
        // On round ground everything stays inside a circle: round what was packed, and round the
        // corners of what was set out in rows. What hovers stays over the square inside it.
        let round = matches!(room, Room::Round(..));
        let packed = how == Arrange::Pack;
        let mut reach = if packed { inner.x / 2.0 } else { inner.length() / 2.0 };
        if round && packed {
            inner = Vec2::splat(reach * SQRT_2);
        }
        for plane in self.planes(kids) {
            let members = self.on_plane(kids, plane);
            let cell = self.cell(&members);
            while columns(inner.x, cell.x) * columns(inner.y, cell.y) < members.len() {
                if inner.x <= inner.y { inner.x += cell.x } else { inner.y += cell.y }
            }
        }
        reach = reach.max(inner.length() / 2.0);
        let size = match room {
            Room::Round(fit, _) => {
                let (mark, rise) = self.roofed(&ground, reach + pad, fit.roof);
                let across = 2.0 * mark / (1.0 - fit.shore);
                Vec3::new(across, floor + rise.unwrap_or(height + head), across)
            }
            _ => Vec3::new(inner.x + 2.0 * pad, floor + height + head, inner.y + 2.0 * pad + apron),
        };
        let lifted = ground.iter().map(|&kid| self.items[kid].tall).fold(0.0, f32::max);
        let over = size.y.max(floor + lifted);
        let mut tall = over;
        for plane in self.planes(kids) {
            let highest = self.on_plane(kids, plane).iter().map(|&member| self.items[member].tall).fold(0.0, f32::max);
            tall += clearance(size) + highest;
        }
        Plan { size, floor, inner, shift: -apron / 2.0, over, tall }
    }

    /// The shell over round ground whose marked circle has the radius `mark`: how high it must
    /// rise for everything on the ground, and everything that hovers over that, to be under it.
    /// A shell is half an egg: it is lower toward its rim. It is never higher than it is wide;
    /// if it would have to be, the ground is made wider. Returns the radius of the marked
    /// circle, and the rise if there is a shell.
    fn roofed(&self, kids: &[usize], mark: f32, roof: f32) -> (f32, Option<f32>) {
        if roof <= 0.0 {
            return (mark, None);
        }
        let rise = |mark: f32| {
            let under = |&kid: &usize| {
                let item = &self.items[kid];
                let out = (Vec2::new(item.offset.x, item.offset.z).length() + item.footing()) / mark;
                item.tall / (0.94 * (1.0 - out.min(0.98).powi(2)).sqrt())
            };
            kids.iter().map(under).fold(roof * mark, f32::max)
        };
        let mut mark = mark;
        for _ in 0..24 {
            if rise(mark) <= mark {
                break;
            }
            mark *= 1.06;
        }
        (mark, Some(rise(mark)))
    }

    /// Makes a thing this tall: what hovers over it rises with its top.
    fn raise(&mut self, kid: usize, height: f32) {
        let item = &mut self.items[kid];
        let before = item.over.max(item.size.y);
        item.size.y = height;
        item.over = before.max(height);
        item.tall = (item.tall + item.over - before).max(height);
    }

    /// Round a middle: each child takes the free place nearest the middle that touches two
    /// already set down, as islands lie in a sea. Each stands on a circle with half the gap
    /// around it. Returns the square around the circle that holds them all.
    fn pack(&mut self, kids: &[usize], gap: f32, floor: f32) -> (Vec2, f32) {
        if kids.is_empty() {
            return (Vec2::ZERO, 0.0);
        }
        // In a view where things stand apart, each keeps a circle larger than its own. Ground
        // does not: the room is for what stands on it, and room given at every level would be
        // multiplied into emptiness. Open ground keeps a little, so that its groups can be told.
        let apart = |item: &Item| match (item.bare, item.shape.ground()) {
            (true, _) => 1.0 + (self.view.apart() - 1.0) / 3.0,
            (false, true) => 1.0,
            (false, false) => self.view.apart(),
        };
        let rounds: Vec<f32> =
            kids.iter().map(|&kid| self.items[kid].footing() * apart(&self.items[kid]) + gap / 2.0).collect();
        let places = if rounds.len() > CROWD { rings(&rounds) } else { tightened(packed(&rounds), &rounds) };
        let (middle, reach) = enclosing(&places, &rounds);
        for (&kid, place) in kids.iter().zip(&places) {
            self.items[kid].offset = Vec3::new(place.x - middle.x, floor, place.y - middle.y);
        }
        let height = kids.iter().map(|&kid| self.items[kid].size.y).fold(0.0, f32::max);
        (Vec2::splat(2.0 * (reach - gap / 2.0).max(0.0)), height)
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
                self.raise(kid, tallest);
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
            self.raise(kid, cell.y);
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

    /// Puts children where they were set out, and what hovers over them above: each plane higher
    /// than the last, its members over the part of the floor `inner` wide whose middle lies
    /// `shift` behind the middle, each as near as it can be to what it is tied to.
    fn settle(&mut self, kids: &[usize], base: Vec3, size: Vec3, inner: Vec2, shift: f32, over: f32) {
        for kid in self.on_plane(kids, 0) {
            self.put(kid, base + self.items[kid].offset);
        }
        let middle = base + Vec3::Z * shift;
        let clear = clearance(size);
        let mut level = base.y + over;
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
                let wish = self.pull(member).map(|pull| pull - Vec2::new(middle.x, middle.z));
                let slot = (0..slots.len())
                    .filter(|&slot| !taken[slot])
                    .min_by(|&a, &b| match wish {
                        Some(wish) => slots[a].distance_squared(wish).total_cmp(&slots[b].distance_squared(wish)),
                        None => a.cmp(&b),
                    })
                    .unwrap_or(0);
                taken[slot] = true;
                self.put(member, Vec3::new(middle.x + slots[slot].x, level, middle.z + slots[slot].y));
            }
            level += members.iter().map(|&member| self.items[member].tall).fold(0.0, f32::max);
        }
    }

    fn put(&mut self, index: usize, base: Vec3) {
        let item = &mut self.items[index];
        item.center = base + Vec3::Y * item.size.y / 2.0;
        self.placed[index] = true;
        let kids = std::mem::take(&mut item.children);
        let (size, inner, shift, over) = (item.size, item.inner, item.shift, item.over);
        if !kids.is_empty() {
            self.settle(&kids, base, size, inner, shift, over);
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

/// How far above a thing the lowest of what hovers over it begins.
fn clearance(size: Vec3) -> f32 {
    (0.08 * size.x.max(size.z)).max(0.5)
}

/// Sets circles down one after the other: the first in the middle, the second beside it, and
/// each after that in the free place nearest the middle that touches two already there.
fn packed(rounds: &[f32]) -> Vec<Vec2> {
    let mut places: Vec<Vec2> = Vec::with_capacity(rounds.len());
    for (at, &round) in rounds.iter().enumerate() {
        let place = match at {
            0 => Vec2::ZERO,
            1 => Vec2::X * (rounds[0] + round),
            _ => beside(&places, rounds, round),
        };
        places.push(place);
    }
    places
}

/// The free place nearest the middle where a circle touches two of those set down.
fn beside(places: &[Vec2], rounds: &[f32], round: f32) -> Vec2 {
    let free = |place: Vec2, but: (usize, usize)| {
        let clear = |(other, at): (usize, &Vec2)| {
            other == but.0 || other == but.1 || at.distance(place) >= rounds[other] + round - 1e-4
        };
        places.iter().enumerate().all(clear)
    };
    let mut best: Option<(f32, Vec2)> = None;
    for one in 0..places.len() {
        for other in one + 1..places.len() {
            let (from, to) = (places[one], places[other]);
            let (near, far) = (rounds[one] + round, rounds[other] + round);
            let apart = from.distance(to);
            if apart > near + far || apart < 1e-6 {
                continue;
            }
            let along = (apart * apart + near * near - far * far) / (2.0 * apart);
            let aside = (near * near - along * along).max(0.0).sqrt();
            let way = (to - from) / apart;
            for side in [1.0, -1.0] {
                let place = from + way * along + way.perp() * aside * side;
                let score = place.length_squared();
                if best.is_none_or(|(least, _)| score < least - 1e-6) && free(place, (one, other)) {
                    best = Some((score, place));
                }
            }
        }
    }
    let beyond = || {
        let edge = places.iter().zip(rounds).map(|(place, round)| place.x + round).fold(f32::MIN, f32::max);
        Vec2::X * (edge + round)
    };
    best.map_or_else(beyond, |(_, place)| place)
}

/// Draws packed circles together. Each is pulled a little toward the middle of them all, less
/// each time, and pushed off whatever it then overlaps. What comes out is as round a group as
/// the circles allow. Should they not come apart again, they are left as they were packed.
fn tightened(packed: Vec<Vec2>, rounds: &[f32]) -> Vec<Vec2> {
    const STEPS: usize = 120;
    let weigh = |at: usize| rounds[at] * rounds[at];
    let whole: f32 = (0..rounds.len()).map(weigh).sum();
    let mut places = packed.clone();
    for step in 0..STEPS {
        let middle = places.iter().enumerate().map(|(at, place)| *place * weigh(at)).sum::<Vec2>() / whole;
        let pull = 0.08 * (1.0 - step as f32 / STEPS as f32);
        places.iter_mut().for_each(|place| *place += (middle - *place) * pull);
        parted(&mut places, rounds, 6);
    }
    if parted(&mut places, rounds, 400) { places } else { packed }
}

/// Pushes circles that overlap apart, the smaller of two the further, up to `times` times
/// over. Says whether none overlaps any more.
fn parted(places: &mut [Vec2], rounds: &[f32], times: usize) -> bool {
    for _ in 0..times {
        let mut worst = 0.0f32;
        for one in 0..places.len() {
            for other in one + 1..places.len() {
                let between = places[other] - places[one];
                let overlap = rounds[one] + rounds[other] - between.length();
                if overlap <= 0.0 {
                    continue;
                }
                worst = worst.max(overlap);
                let way = between.try_normalize().unwrap_or(Vec2::from_angle((one * 7 + other) as f32));
                let (heavy, light) = (rounds[one] * rounds[one], rounds[other] * rounds[other]);
                places[one] -= way * overlap * light / (heavy + light);
                places[other] += way * overlap * heavy / (heavy + light);
            }
        }
        if worst < 1e-4 {
            return true;
        }
    }
    false
}

/// Circles set on the rings of a honeycomb, each in a cell the size of the largest: for a
/// crowd, where packing one by one would take too long.
fn rings(rounds: &[f32]) -> Vec<Vec2> {
    let cell = 2.0 * rounds.iter().copied().fold(0.0, f32::max);
    let corner = |ring: usize, side: usize| Vec2::from_angle(side as f32 / 6.0 * TAU) * (ring as f32 * cell);
    let mut places = vec![Vec2::ZERO];
    let mut ring = 1;
    while places.len() < rounds.len() {
        for side in 0..6 {
            for step in 0..ring {
                places.push(corner(ring, side).lerp(corner(ring, side + 1), step as f32 / ring as f32));
            }
        }
        ring += 1;
    }
    places.truncate(rounds.len());
    places
}

/// A circle round all of the circles, nearly the smallest: its middle and its radius.
fn enclosing(places: &[Vec2], rounds: &[f32]) -> (Vec2, f32) {
    let reach = |middle: Vec2, at: usize| places[at].distance(middle) + rounds[at];
    let furthest =
        |middle: Vec2| (0..places.len()).max_by(|&a, &b| reach(middle, a).total_cmp(&reach(middle, b))).unwrap_or(0);
    let mut middle = places.iter().sum::<Vec2>() / places.len().max(1) as f32;
    for step in 0..160 {
        let far = furthest(middle);
        let away = (places[far] - middle).normalize_or_zero();
        let edge = places[far] + away * rounds[far];
        middle += (edge - middle) / (step + 2) as f32;
    }
    (middle, reach(middle, furthest(middle)))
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
