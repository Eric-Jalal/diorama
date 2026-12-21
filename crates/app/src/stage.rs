use crate::lettering::{Inks, letter, most};
use diorama_layout::{Item, Layout, Lod, Scene};
use diorama_model::{Arrange, Key, Line as Drawn, Shape, Status, World};
use diorama_render::{Frame, Lies, Line, Painter, Script, Solid, hex, linear, plate};

const CALM: u32 = 0x35D07F;
use glam::Vec3;
use std::collections::{HashMap, HashSet};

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

/// How the eye sees: where it is, which way is right and up for it, how many pixels a thing one
/// unit long covers at one unit's distance, and the scale of the screen.
pub struct Sight {
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub focal: f32,
    pub scale: f32,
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

    /// The lamp of a thing: its colour and strength, how fast it beats, and how far it stains the
    /// body. A thing that is well shows a calm lamp and keeps its own colour; trouble takes the
    /// body over. A closed thing shows the worst of what is inside it.
    fn lamp(&self, item: &Item, open: bool) -> ([f32; 4], f32, f32) {
        let own = tint(item.status).map(|color| (color, item.status, 1.0));
        let inside = || tint(item.worst).filter(|_| !open).map(|color| (color, item.worst, 0.55));
        match own.or_else(inside) {
            Some((color, status, stain)) => {
                let (pulse, deep) = match status {
                    Status::Error => (5.0, 1.0),
                    Status::Progressing => (3.0, 0.6),
                    _ => (0.0, 0.8),
                };
                (faded(color, 1.0), pulse, stain * deep)
            }
            None if item.status == Status::Ok => (faded(hex(CALM), 0.4), 0.0, 0.0),
            None => ([0.0; 4], 0.0, 0.0),
        }
    }

    /// The box a thing is drawn in. A shape with a frame is drawn whole when open; a plain thing
    /// that is open is only its floor, and the floor's thickness is the unit of its details.
    /// Round ground that is shut is a low disc at its foot.
    fn drawn(item: &Item, shown: &Shown) -> (Vec3, Vec3, f32) {
        let low = |thick: f32| {
            let thick = thick.min(shown.size.y);
            let center = shown.center - Vec3::Y * (shown.size.y - thick) / 2.0;
            (center, Vec3::new(shown.size.x, thick, shown.size.z))
        };
        match (shown.open, item.shape.ground(), item.shape.fit().is_some()) {
            (false, true, _) => {
                let (center, size) = low(Shape::LID * item.unit);
                (center, size, item.unit)
            }
            (false, false, _) | (true, _, true) => (shown.center, shown.size, item.unit),
            (true, _, false) => {
                let (center, size) = low(item.floor);
                (center, size, size.y)
            }
        }
    }

    pub fn draw(&self, frame: &mut Frame, painter: &mut Painter, script: &Script, sight: &Sight) {
        for shown in &self.shown {
            let item = self.layout.item(shown.item);
            let (center, size, unit) = Stage::drawn(item, shown);
            let (glow, pulse, stain) = self.lamp(item, shown.open);
            let (chosen, pointed) = self.marked(item);
            let rim = if chosen { 1.0 } else { pointed as u8 as f32 * 0.35 };
            let pale = if item.status == Status::Done && !shown.open { 0.45 } else { 1.0 };
            let solid = Solid {
                center: center.into(),
                unit,
                size: size.into(),
                load: if shown.open { -1.0 } else { item.load.unwrap_or(-1.0) },
                color: faded(linear(item.color).map(|part| part * pale), 1.0),
                glow,
                mark: [rim, (item.plane > 0) as u8 as f32, pulse, stain],
            };
            frame.solid(item.shape, shown.open, solid);
        }
        self.names(frame, script, sight);
        self.lines(frame, sight);
        self.brackets(frame, sight);
        self.tags(painter, sight);
    }

    /// Writes on every thing what kind of thing it is and its name, on the plate its shape gives
    /// it. A name whose letters would be too small to read is left out: one is too far away.
    fn names(&self, frame: &mut Frame, script: &Script, sight: &Sight) {
        let (least, full) = (7.0 * sight.scale, 10.0 * sight.scale);
        for shown in &self.shown {
            let item = self.layout.item(shown.item);
            let (center, size, unit) = Stage::drawn(item, shown);
            let plate = plate(item.shape, shown.open);
            let board = plate.board(center, size, unit, sight.eye, sight.right, sight.up);
            let away = board.middle() - sight.eye;
            let distance = away.length().max(1e-4);
            let facing = board.facing().dot(-away / distance);
            let alone = plate.lies != Lies::Face;
            let most = most(alone, board.wide, board.tall);
            let letters = most * board.tall * sight.focal / distance;
            let clear = |low: f32, high: f32, value: f32| ((value - low) / (high - low)).clamp(0.0, 1.0);
            let alpha = clear(least, full, letters) * clear(0.08, 0.3, facing);
            if alpha <= 0.02 {
                continue;
            }
            let body = linear(item.color);
            let bright = 0.5 / body.iter().copied().fold(0.08, f32::max);
            let chip =
                if self.marked(item).0 { hex(0xDDFD02) } else { body.map(|part| (part * bright.max(1.0)).min(1.0)) };
            let floats = plate.lies == Lies::Board;
            let bend = plate.bend(center, size, unit);
            let inks = Inks {
                name: [0.93, 0.95, 0.97, alpha],
                chip: faded(chip, alpha),
                kind: [0.012, 0.014, 0.02, alpha],
                backing: floats.then_some([0.012, 0.014, 0.02, 0.74 * alpha]),
                centred: alone,
                most,
                bare: bend.is_some(),
            };
            // Without a chip behind it, the kind is written in a pale shade of the thing's colour.
            let inks = match bend {
                Some(_) => Inks { chip: faded(chip.map(|part| part * 0.45 + 0.5), 0.8 * alpha), ..inks },
                None => inks,
            };
            let written = frame.labels.len();
            letter(frame, script, &board, &item.kind.to_uppercase(), &item.label, &inks);
            if let Some(bend) = bend {
                frame.labels[written..].iter_mut().for_each(|label| bend.seat(&board, label));
            }
        }
    }

    /// Corner brackets around what is chosen and, fainter, around what is pointed at.
    fn brackets(&self, frame: &mut Frame, sight: &Sight) {
        for shown in &self.shown {
            let (chosen, pointed) = self.marked(self.layout.item(shown.item));
            if !chosen && !pointed {
                continue;
            }
            let color = if chosen { faded(hex(0xDDFD02).map(|part| part * 2.6), 1.0) } else { [1.0, 1.0, 1.0, 0.55] };
            let width = if chosen { 2.4 } else { 1.4 } * sight.scale;
            let (center, size) = self.seen(shown);
            let grown = size + Vec3::splat(0.04 * size.min_element());
            let arm = grown * 0.16;
            for corner in 0..8u32 {
                let side = Vec3::new((corner & 1) as f32, ((corner >> 1) & 1) as f32, ((corner >> 2) & 1) as f32) - 0.5;
                let at = center + side * grown;
                for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                    let end = at - axis * side.signum() * arm;
                    frame.lines.push(Line { start: at.into(), end: end.into(), color, width, ..Default::default() });
                }
            }
        }
    }

    /// The box a thing takes up as it is seen: all of it, or the low disc of round ground that
    /// is shut.
    fn seen(&self, shown: &Shown) -> (Vec3, Vec3) {
        if shown.open {
            return (shown.center, shown.size);
        }
        let (center, size, _) = Stage::drawn(self.layout.item(shown.item), shown);
        (center, size)
    }

    /// Where a link that comes from `toward` meets a thing, and the way it leaves it: down from
    /// what floats, up from a floor or a top, out of the face of a unit that sits in a rack. It
    /// meets open round ground on the line that marks its edge, on the side it comes from.
    fn socket(&self, index: usize, toward: Vec3) -> Option<(Vec3, Vec3)> {
        let shown = self.shown.get(self.scene.index(index)?)?;
        let item = self.layout.item(index);
        if item.plane > 0 {
            return Some((shown.center, Vec3::NEG_Y));
        }
        if shown.open {
            let (center, size, _) = Stage::drawn(item, shown);
            let floor = if item.shape.fit().is_some() { item.floor } else { size.y };
            let top = center - Vec3::Y * (size.y / 2.0 - floor);
            if !item.shape.ground() {
                return Some((top, Vec3::Y));
            }
            let way = Vec3::new(toward.x - center.x, 0.0, toward.z - center.z).try_normalize().unwrap_or(Vec3::Z);
            let reach = size.x.min(size.z) / 2.0 * (1.0 - Shape::SHORE);
            return Some((top + way * reach, Vec3::Y));
        }
        let (center, size) = self.seen(shown);
        let port = Vec3::from(item.shape.port());
        Some((center + port * size, port.normalize_or_zero()))
    }

    /// Both ends of a link, each where it meets the thing as it comes from the other.
    fn ends(&self, from: usize, to: usize) -> Option<((Vec3, Vec3), (Vec3, Vec3))> {
        let middle = |index: usize| Some(self.shown.get(self.scene.index(index)?)?.center);
        Some((self.socket(from, middle(to)?)?, self.socket(to, middle(from)?)?))
    }

    /// Where a quiet link ends: at the top of the rack a unit sits in, so the faces of the racks
    /// stay clear. Only a link of what is chosen runs all the way to the unit.
    fn feed(&self, index: usize) -> Option<usize> {
        let mut rack = self.layout.item(index).parent;
        while let Some(at) = rack {
            let item = self.layout.item(at);
            if item.arrange == Arrange::Stack {
                return self.scene.index(at).map(|_| at);
            }
            rack = item.parent;
        }
        Some(index)
    }

    /// A quiet link's end at a rack: the middle of its top, leaving upward.
    fn top(&self, index: usize) -> Option<(Vec3, Vec3)> {
        let shown = self.shown.get(self.scene.index(index)?)?;
        Some((shown.center + Vec3::Y * shown.size.y / 2.0, Vec3::Y))
    }

    /// Whether a link leaves one network for another without being a connection anyone declared:
    /// its ends stand on different pieces of ground, and its kind says nothing of how it is drawn.
    fn strays(&self, from: usize, to: usize, wire: usize) -> bool {
        self.layout.wire(wire).line == Drawn::Thread && self.layout.item(from).zone != self.layout.item(to).zone
    }

    /// How many links stray across a boundary.
    pub fn stray(&self) -> usize {
        self.layout.links().iter().filter(|&&(from, to, wire)| self.strays(from, to, wire)).count()
    }

    fn lines(&self, frame: &mut Frame, sight: &Sight) {
        let quiet = faded(hex(0x8C9AB5), 0.22);
        let bright = faded(hex(0xDDFD02).map(|part| part * 2.4), 0.95);
        let alarm = faded(hex(0xFF5A1F).map(|part| part * 2.6), 0.97);
        let mut drawn = HashSet::new();
        let mut lit = Vec::new();
        for edge in &self.scene.edges {
            let chosen = [edge.from, edge.to]
                .iter()
                .any(|&end| self.within(end, &self.selected) || self.within(end, &self.hovered));
            let wire = self.layout.wire(edge.wire);
            let ends = || self.ends(edge.from, edge.to);
            let color = |fade: f32| {
                let own = wire.color.map_or(hex(0x9FB0CC), linear);
                faded(own.map(|part| part * if chosen { 2.6 } else { 1.5 }), fade)
            };
            match wire.line {
                Drawn::Thread if self.strays(edge.from, edge.to, edge.wire) => {
                    if let Some((start, end)) = ends() {
                        let dash = 0.03 * ((start.0 + end.0) / 2.0).distance(sight.eye);
                        let width = 3.4 * sight.scale;
                        let style = Line { color: alarm, width, dash, speed: dash * 0.8, ..Default::default() };
                        Stage::cable(frame, start, end, style);
                    }
                }
                Drawn::Thread if chosen => lit.extend(ends().map(|(start, end)| (start, end, edge.count))),
                Drawn::Thread if self.edges == Edges::All => {
                    let (Some(from), Some(to)) = (self.feed(edge.from), self.feed(edge.to)) else {
                        continue;
                    };
                    // An end that was moved to its rack's top meets the rack there; one that was
                    // not meets the thing itself.
                    let end = |at: usize, own: usize| if at == own { None } else { self.top(at) };
                    let met = self.ends(from, to);
                    let start = end(from, edge.from).or(met.map(|met| met.0));
                    let finish = end(to, edge.to).or(met.map(|met| met.1));
                    if let (Some(start), Some(finish), true) = (start, finish, from != to && drawn.insert((from, to))) {
                        let style = Line { color: quiet, width: 1.2 * sight.scale, ..Default::default() };
                        Stage::cable(frame, start, finish, style);
                    }
                }
                Drawn::Tie if chosen => lit.extend(ends().map(|(start, end)| (start, end, edge.count))),
                Drawn::Thread | Drawn::Tie => {}
                Drawn::Cable if self.edges != Edges::Hidden => {
                    if let Some((start, end)) = ends() {
                        let width = if chosen { 3.0 } else { 1.8 } * sight.scale;
                        Stage::cable(frame, start, end, Line { color: color(0.85), width, ..Default::default() });
                    }
                }
                Drawn::Pipe | Drawn::Tunnel if self.edges != Edges::Hidden => {
                    if let Some((start, end)) = ends() {
                        let tunnel = wire.line == Drawn::Tunnel;
                        let style = Line {
                            color: color(0.95),
                            width: if tunnel { 0.3 } else { 0.42 },
                            dash: if tunnel { 0.9 } else { 3.2 },
                            speed: if tunnel { 0.5 } else { 2.6 },
                            form: if tunnel { 2.0 } else { 1.0 },
                            ..Default::default()
                        };
                        Stage::cable(frame, start, end, style);
                    }
                }
                _ => {}
            }
        }
        for (start, end, count) in lit {
            let dash = ((start.0 + end.0) / 2.0).distance(sight.eye) * 0.04;
            let width = (2.2 + (count as f32).ln()) * sight.scale;
            let style = Line { color: bright, width, dash, speed: dash * 1.6, ..Default::default() };
            Stage::cable(frame, start, end, style);
        }
    }

    /// A cable hangs from what is above it and comes a short way out of a face before it turns.
    fn cable(frame: &mut Frame, start: (Vec3, Vec3), end: (Vec3, Vec3), style: Line) {
        let apart = start.0.distance(end.0);
        let slack = |way: Vec3| {
            if way.y.abs() > 0.5 {
                (0.3 * apart + 0.15).min(0.12 * apart + 2.2)
            } else {
                (0.1 * apart).clamp(0.25, 0.8)
            }
        };
        frame.cable(start.0, start.1 * slack(start.1), end.0, end.1 * slack(end.1), PIECES, style);
    }

    fn pin_of(&self, shown: &Shown, eye: Vec3) -> Vec3 {
        let (center, size) = self.seen(shown);
        let top = center + Vec3::Y * size.y / 2.0;
        if !shown.open {
            return top;
        }
        let toward = eye - shown.center;
        match toward.x.abs() > toward.z.abs() {
            true => top + Vec3::X * toward.x.signum() * shown.size.x / 2.0,
            false => top + Vec3::Z * toward.z.signum() * shown.size.z / 2.0,
        }
    }

    /// A tag on the screen for what is chosen and for what is pointed at, readable from any
    /// distance: its kind and its name.
    fn tags(&self, painter: &mut Painter, sight: &Sight) {
        let size = 0.82;
        for shown in &self.shown {
            let item = self.layout.item(shown.item);
            let (chosen, pointed) = self.marked(item);
            if !chosen && !pointed {
                continue;
            }
            let name: String = item.label.chars().take(40).collect();
            let text = format!("{} · {name}", item.kind);
            let (ink, paper) = match chosen {
                true => ([0.0, 0.0, 0.0, 1.0], faded(hex(0xDDFD02), 0.95)),
                false => (faded(hex(0xF2F4F7), 1.0), faded(hex(0x0C0E12), 0.86)),
            };
            painter.tag(self.pin_of(shown, sight.eye), 9.0 * sight.scale, &text, size, ink, paper);
        }
    }
}
