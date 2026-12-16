use diorama_layout::{Item, Layout, Lod, Scene};
use diorama_model::{Key, Status, World};
use diorama_render::{Frame, Line, Painter, Solid, hex, linear};
use glam::{Mat4, Vec3};
use std::collections::{HashMap, HashSet};

const TAGS: usize = 140;
const PIECES: usize = 14;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edges {
    All,
    Chosen,
    Hidden,
}

#[derive(Clone, Copy)]
pub struct Shown {
    pub item: usize,
    pub center: Vec3,
    pub size: Vec3,
    pub open: bool,
}

pub struct Sight {
    pub eye: Vec3,
    pub project: Mat4,
    pub screen: [f32; 2],
    pub focal: f32,
    pub scale: f32,
}

impl Sight {
    pub fn pixel(&self, point: Vec3) -> Option<[f32; 2]> {
        let seen = self.project * point.extend(1.0);
        (seen.w > 1e-4)
            .then(|| [(seen.x / seen.w * 0.5 + 0.5) * self.screen[0], (0.5 - seen.y / seen.w * 0.5) * self.screen[1]])
    }
}

pub struct Stage {
    pub world: World,
    pub selected: Option<Key>,
    pub hovered: Option<Key>,
    pub edges: Edges,
    layout: Layout,
    lod: Lod,
    scene: Scene,
    shown: Vec<Shown>,
    motion: HashMap<Key, (Vec3, Vec3, u64)>,
    pins: HashSet<Key>,
    beat: u64,
    stale: f32,
    dirty: bool,
}

pub fn tint(status: Status) -> Option<[f32; 3]> {
    match status {
        Status::Error => Some(hex(0xFF4433)),
        Status::Warn => Some(hex(0xFFB020)),
        Status::Progressing => Some(hex(0x4DA3FF)),
        Status::Unknown | Status::Done | Status::Ok => None,
    }
}

fn faded(color: [f32; 3], alpha: f32) -> [f32; 4] {
    [color[0], color[1], color[2], alpha]
}

impl Stage {
    pub fn new() -> Stage {
        Stage {
            world: World::new(),
            selected: None,
            hovered: None,
            edges: Edges::All,
            layout: Layout::default(),
            lod: Lod::new(),
            scene: Scene::default(),
            shown: Vec::new(),
            motion: HashMap::new(),
            pins: HashSet::new(),
            beat: 0,
            stale: 1.0,
            dirty: false,
        }
    }

    pub fn update(&mut self, dt: f32, eye: Vec3) {
        self.stale += dt;
        if self.layout.revision() != self.world.revision() && self.stale > 0.08 {
            self.layout = Layout::build(&self.world);
            self.stale = 0.0;
            self.dirty = true;
            let world = &self.world;
            self.selected.take_if(|key| world.get(key).is_none());
            self.hovered.take_if(|key| world.get(key).is_none());
            self.pins.retain(|key| world.get(key).is_some());
        }
        let mut pinned = self.pins.clone();
        if let Some(key) = &self.selected {
            pinned.extend(self.world.ancestors(key).map(|entity| entity.key.clone()));
        }
        self.dirty |= self.lod.update(&self.layout, eye, &pinned);
        if std::mem::take(&mut self.dirty) {
            self.scene = Scene::build(&self.layout, &self.lod);
        }
        self.animate(dt);
    }

    fn animate(&mut self, dt: f32) {
        self.beat += 1;
        let ease = 1.0 - (-dt * 12.0).exp();
        self.shown.clear();
        for solid in &self.scene.solids {
            let key = &self.layout.item(solid.item).key;
            let (center, size) = match self.motion.get_mut(key) {
                Some(motion) => {
                    *motion = (motion.0.lerp(solid.center, ease), motion.1.lerp(solid.size, ease), self.beat);
                    (motion.0, motion.1)
                }
                None => {
                    let small = solid.size * 0.2;
                    self.motion.insert(key.clone(), (solid.center, small, self.beat));
                    (solid.center, small)
                }
            };
            self.shown.push(Shown { item: solid.item, center, size, open: solid.open });
        }
        let beat = self.beat;
        self.motion.retain(|_, motion| motion.2 == beat);
    }

    pub fn is_empty(&self) -> bool {
        self.layout.is_empty()
    }

    pub fn solids(&self) -> usize {
        self.shown.len()
    }

    pub fn reach(&self) -> (Vec3, f32) {
        let (low, high) = self.layout.bounds();
        let ground = Vec3::new((low.x + high.x) / 2.0, 0.0, (low.z + high.z) / 2.0);
        (ground, ((high - low).length() / 2.0).max(1.0))
    }

    pub fn place(&self, key: &str) -> Option<(Vec3, f32)> {
        let item = self.layout.get(key)?;
        Some((item.center, item.size.length() / 2.0))
    }

    pub fn pick(&self, origin: Vec3, direction: Vec3) -> Option<(Key, Vec3)> {
        let hit = self.scene.pick(origin, direction)?;
        Some((self.layout.item(hit.item).key.clone(), hit.point))
    }

    pub fn pin(&mut self, key: &str) {
        if self.world.child_count(key) > 0 {
            self.pins.insert(key.to_string());
        }
    }

    pub fn unpin(&mut self, key: &str) {
        self.pins.remove(key);
    }

    pub fn troubles(&self) -> Vec<Key> {
        let mut troubled: Vec<(u8, &Key)> = self
            .world
            .entities()
            .filter(|entity| entity.status.severity() >= 2)
            .map(|entity| (3 - entity.status.severity(), &entity.key))
            .collect();
        troubled.sort();
        troubled.into_iter().map(|(_, key)| key.clone()).collect()
    }

    fn marked(&self, item: &Item) -> (bool, bool) {
        (self.selected.as_deref() == Some(&item.key), self.hovered.as_deref() == Some(&item.key))
    }

    fn within(&self, mut item: usize, key: &Option<Key>) -> bool {
        let Some(key) = key else {
            return false;
        };
        loop {
            if &self.layout.item(item).key == key {
                return true;
            }
            match self.layout.item(item).parent {
                Some(parent) => item = parent,
                None => return false,
            }
        }
    }

    fn glow(&self, item: &Item, open: bool) -> ([f32; 4], f32) {
        let (_, pointed) = self.marked(item);
        let own = tint(item.status).map(|color| (color, 1.0, item.status));
        let inside = || tint(item.worst).filter(|_| !open).map(|color| (color, 0.75, item.worst));
        match own.or_else(inside) {
            Some((color, strength, status)) => {
                let pulse = match status {
                    Status::Error => 5.0,
                    Status::Progressing => 3.0,
                    _ => 0.0,
                };
                (faded(color, strength), pulse)
            }
            None if pointed => ([1.0, 1.0, 1.0, 0.22], 0.0),
            None => ([0.0; 4], 0.0),
        }
    }

    pub fn draw(&self, frame: &mut Frame, painter: &mut Painter, sight: &Sight) {
        for shown in &self.shown {
            let item = self.layout.item(shown.item);
            let shade = match (shown.open, item.status) {
                (true, _) => 0.7,
                (false, Status::Done) => 0.45,
                (false, _) => 1.0,
            };
            let (glow, pulse) = self.glow(item, shown.open);
            let shape = if shown.open { 0 } else { item.shape as usize };
            let chosen = self.marked(item).0 as u8 as f32;
            let floats = (item.plane > 0) as u8 as f32;
            frame.solids[shape].push(Solid {
                center: shown.center.into(),
                load: if shown.open { -1.0 } else { item.load.unwrap_or(-1.0) },
                size: shown.size.into(),
                pulse,
                color: faded(linear(item.color).map(|part| part * shade), 1.0),
                glow,
                mark: [chosen, floats, 0.0, 0.0],
            });
        }
        self.lines(frame, sight);
        self.tags(painter, sight);
    }

    fn anchor(&self, item: usize) -> Option<Vec3> {
        let shown = self.shown.get(self.scene.index(item)?)?;
        let lift = if self.layout.item(item).plane > 0 { 0.0 } else { shown.size.y / 2.0 };
        Some(shown.center + Vec3::Y * lift)
    }

    fn lines(&self, frame: &mut Frame, sight: &Sight) {
        if self.edges == Edges::Hidden {
            return;
        }
        let quiet = faded(hex(0x7C8AA5), 0.24);
        let bright = faded(hex(0xDDFD02).map(|part| part * 2.4), 0.95);
        let mut lit = Vec::new();
        for edge in &self.scene.edges {
            let (Some(start), Some(end)) = (self.anchor(edge.from), self.anchor(edge.to)) else {
                continue;
            };
            let chosen = [edge.from, edge.to]
                .iter()
                .any(|&end| self.within(end, &self.selected) || self.within(end, &self.hovered));
            let lift = Vec3::new(end.x - start.x, 0.0, end.z - start.z).length() * 0.18 + 0.2;
            if chosen {
                lit.push((start, end, lift, edge.count));
            } else if self.edges == Edges::All {
                let style = Line { color: quiet, width: 1.2 * sight.scale, ..Default::default() };
                frame.curve(start, end, lift, PIECES, style);
            }
        }
        for (start, end, lift, count) in lit {
            let dash = ((start + end) / 2.0).distance(sight.eye) * 0.04;
            let width = (2.2 + (count as f32).ln()) * sight.scale;
            frame.curve(
                start,
                end,
                lift,
                PIECES,
                Line { color: bright, width, dash, speed: dash * 1.6, ..Default::default() },
            );
        }
    }

    fn pin_of(&self, shown: &Shown, eye: Vec3) -> Vec3 {
        let top = shown.center + Vec3::Y * shown.size.y / 2.0;
        if !shown.open {
            return top;
        }
        let toward = eye - shown.center;
        match toward.x.abs() > toward.z.abs() {
            true => top + Vec3::X * toward.x.signum() * shown.size.x / 2.0,
            false => top + Vec3::Z * toward.z.signum() * shown.size.z / 2.0,
        }
    }

    fn tags(&self, painter: &mut Painter, sight: &Sight) {
        let mut wanted: Vec<(f32, usize)> = Vec::new();
        for (at, shown) in self.shown.iter().enumerate() {
            let (chosen, pointed) = self.marked(self.layout.item(shown.item));
            let wide = shown.size.x.max(shown.size.z) / shown.center.distance(sight.eye).max(1e-3) * sight.focal;
            if chosen || pointed {
                wanted.push((f32::MAX, at));
            } else if wide > 64.0 * sight.scale
                && !self.scene.hides(sight.eye, self.pin_of(shown, sight.eye), shown.item)
            {
                wanted.push((wide, at));
            }
        }
        wanted.sort_by(|a, b| b.0.total_cmp(&a.0));
        let size = 0.82;
        let mut taken: Vec<[f32; 4]> = Vec::new();
        for &(rank, at) in wanted.iter().take(TAGS) {
            let shown = &self.shown[at];
            let item = self.layout.item(shown.item);
            let (chosen, _) = self.marked(item);
            let mut text: String = item.label.chars().take(30).collect();
            if item.label.chars().count() > 30 {
                text.push('…');
            }
            if !item.children.is_empty() && !shown.open {
                text = format!("{text} ·{}", item.inside);
            }
            let (ink, paper) = match (chosen, shown.open) {
                (true, _) => ([0.0, 0.0, 0.0, 1.0], faded(hex(0xDDFD02), 0.95)),
                (false, true) => (faded(hex(0xAAB2C0), 1.0), faded(hex(0x0C0E12), 0.62)),
                (false, false) => (faded(hex(0xF2F4F7), 1.0), faded(hex(0x0C0E12), 0.8)),
            };
            let tall = painter.font.line * size;
            let rise = match shown.open {
                true => -(tall + 8.0 * sight.scale),
                false => 7.0 * sight.scale,
            };
            let pin = self.pin_of(shown, sight.eye);
            let Some(spot) = sight.pixel(pin) else {
                continue;
            };
            let wide = painter.font.width(&text, size) + painter.font.advance * 2.0;
            let area = [spot[0] - wide / 2.0, spot[1] - rise - tall * 1.2, wide, tall * 1.4];
            let crowded = |other: &[f32; 4]| {
                area[0] < other[0] + other[2]
                    && other[0] < area[0] + area[2]
                    && area[1] < other[1] + other[3]
                    && other[1] < area[1] + area[3]
            };
            if rank < f32::MAX && taken.iter().any(crowded) {
                continue;
            }
            taken.push(area);
            painter.tag(pin, rise, &text, size, ink, paper);
        }
    }
}
