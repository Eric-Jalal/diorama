use crate::lettering::{Inks, letter, line, most, room};
use diorama_layout::{Item, Layout, Lod, Scene, View};
use diorama_model::{Arrange, Key, Line as Drawn, Reach, Shape, Single, Status, World, reach, single_points};
use diorama_render::{Board, Frame, Lies, Line, Painter, Script, Solid, hex, hung, linear, plate};

/// The colours of a lamp: well, moving toward being so, unwell, failing.
pub const WELL: u32 = 0x35D07F;
pub const MOVING: u32 = 0x4DA3FF;
pub const UNWELL: u32 = 0xFFB020;
pub const FAILING: u32 = 0xFF4433;
/// The colour of what is chosen.
pub const CHOSEN: u32 = 0xDDFD02;
use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};

/// The fewest and the most straight pieces a cable is drawn in, and the sharpest turn, in
/// degrees, it may make from one piece to the next if more pieces can prevent it.
const PIECES: (usize, usize) = (12, 72);
const TURN: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edges {
    All,
    Chosen,
    Hidden,
}

/// Ground whose own name is too small to read, and so wants a sign: where the sign stands, how
/// many pixels across the ground is, and how strongly the sign is wanted.
struct Wanted {
    item: usize,
    /// The middle of the ground, at the height of the tallest thing on it.
    at: Vec3,
    across: f32,
    alpha: f32,
}

/// A name that hangs in the air over its thing, to be written if there is room for it.
struct Aloft {
    item: usize,
    board: Board,
    inks: Inks,
    /// How far from the eye it hangs.
    far: f32,
}

/// How large the letters of a name that hangs in the air may be on the screen, in pixels at
/// scale one: as large as a sign's. Nearer than that, the name keeps its size and the thing grows.
const ALOFT: f32 = 13.0;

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

impl Sight {
    /// Where a place in the world is on the screen, in pixels right of and above its middle;
    /// nothing for a place behind the eye.
    pub fn pixel(&self, place: Vec3) -> Option<[f32; 2]> {
        let from = place - self.eye;
        let depth = from.dot(self.up.cross(self.right));
        (depth > 1e-3).then(|| [from.dot(self.right) / depth * self.focal, from.dot(self.up) / depth * self.focal])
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
    /// What passes between the things that are drawn, as it is drawn: see `Passing`.
    passing: HashMap<(usize, usize, usize), Passing>,
    /// The links of the scene that `passing` stands for, so that they are not drawn twice.
    carried: HashSet<(usize, usize, usize)>,
    /// The greatest rate among `passing`: the measure the others are drawn against.
    busiest: f32,
    pulsed: u64,
    /// The single points of failure of the world as it was last laid out.
    singles: Vec<Single>,
    /// What can be reached from outside in that world, and in how many steps.
    reach: Reach,
    /// The view the world is to be laid out in.
    view: View,
    /// How many times the world was laid out.
    laid: u64,
}

/// What passes along one drawn line: the links it stands for have their rates added and the
/// pressure of the hardest pressed. An end that is a unit of a rack is drawn at the rack.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Passing {
    pub rate: f32,
    pub pressure: f32,
    racked: [bool; 2],
}

/// The colour of what is wrong with how a world is built, as against how it runs: a link nobody
/// declared, a thing there is only one of. Health is the lamps, load is the heat of the lines,
/// and this is the third: a cold colour beside the warm ones of load. It is the bright colour
/// that stays furthest from every colour a line may have for an eye without one kind of cone
/// (see `vision`), which the magenta it was first was not.
pub const BUILT: u32 = 0x44EEDD;

/// The colours of a link by its pressure: from each pressure up, a colour and how bright.
pub const HEAT: [(f32, u32, f32); 4] =
    [(0.5, 0x6FA8DC, 1.3), (PRESSED, 0xFFD23F, 2.0), (0.9, 0xFF8A1F, 2.7), (1.0, 0xFF3B2F, 3.4)];

/// From this pressure up a link counts as pressed: where its colour has left calm for good.
pub const PRESSED: f32 = 0.75;
/// How strongly a wall is drawn: no other line is drawn at just this strength, so a wall can be
/// told from every other line.
const WALL: f32 = 0.91;
/// How strongly a broken link is drawn: its own strength, as a wall has, so it can be told.
const SEVERED: f32 = 0.93;

/// The colour of a link by how hard it is pressed, as light: calm up to half, yellow at three
/// quarters, orange at nine tenths, red at all it can take; and brighter the hotter, so that
/// what is pressed is what glows.
pub fn heat(pressure: f32) -> [f32; 3] {
    let stops = HEAT;
    let light = |(_, colour, bright): (f32, u32, f32)| Vec3::from(hex(colour)) * bright;
    let after = stops.iter().position(|stop| pressure < stop.0).unwrap_or(stops.len());
    match after {
        0 => light(stops[0]).into(),
        last if last == stops.len() => light(stops[last - 1]).into(),
        _ => {
            let (low, high) = (stops[after - 1], stops[after]);
            light(low).lerp(light(high), (pressure - low.0) / (high.0 - low.0)).into()
        }
    }
}

pub fn tint(status: Status) -> Option<[f32; 3]> {
    match status {
        Status::Error => Some(hex(FAILING)),
        Status::Warn => Some(hex(UNWELL)),
        Status::Progressing => Some(hex(MOVING)),
        Status::Unknown | Status::Done | Status::Ok => None,
    }
}

/// How far the foot of a thing reaches from its middle: half its width if it stands on a
/// circle, half the way between opposite corners if not.
fn foot(item: &Item, size: Vec3) -> f32 {
    match item.shape.round() {
        true => size.x.max(size.z) / 2.0,
        false => size.x.hypot(size.z) / 2.0,
    }
}

/// Crowds the pulses of a line toward its far end, the more the harder it is pressed: the
/// distances its pieces count their pulses by are bent, so that a pulse covers less of the line
/// the nearer it is to the end, and so moves slower there. Up to half pressed nothing is bent.
fn crowd(pieces: &mut [Line], pressed: f32) {
    let part = ((pressed - 0.5) / 0.5).clamp(0.0, 1.0);
    let bend = 3.0 * part * part * (3.0 - 2.0 * part);
    let Some(whole) = pieces.last().map(|piece| piece.to).filter(|whole| *whole > 0.0 && bend > 0.0) else {
        return;
    };
    let bent = |along: f32| {
        let part = along / whole;
        whole * (part + bend * part * part) / (1.0 + bend)
    };
    for piece in pieces {
        (piece.from, piece.to) = (bent(piece.from), bent(piece.to));
    }
}

/// Whether two areas of the screen, each given by its low and its high corner, lie over each other.
fn overlap(one: &[f32; 4], other: &[f32; 4]) -> bool {
    one[0] < other[2] && other[0] < one[2] && one[1] < other[3] && other[1] < one[3]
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
            passing: HashMap::new(),
            carried: HashSet::new(),
            busiest: 0.0,
            pulsed: 0,
            singles: Vec::new(),
            reach: Reach::default(),
            view: View::default(),
            laid: 0,
        }
    }

    /// How many times the world was laid out: once for each shape it took, and not for a number.
    pub fn laid(&self) -> u64 {
        self.laid
    }

    /// The view the world is laid out in, or is about to be.
    pub fn view(&self) -> View {
        self.view
    }

    /// Asks for the world to be laid out in another view. It is the same world: every thing
    /// moves from where it stood to where it stands now.
    pub fn look(&mut self, view: View) {
        if view != self.view {
            self.view = view;
            self.stale = 1.0;
        }
    }

    /// Whether the world stands as the view that was asked for has it.
    pub fn settled(&self) -> bool {
        self.layout.view() == self.view
    }

    pub fn update(&mut self, dt: f32, eye: Vec3) {
        self.stale += dt;
        // The world is laid out again only when its shape changed. A number that changed (a
        // load, a count) moves nothing: it is brought up to date where it stands.
        let behind = self.layout.shape() != self.world.shape() || self.layout.view() != self.view;
        if !behind && self.layout.revision() != self.world.revision() {
            let touched = self.world.touched();
            self.layout.refresh(&self.world, touched);
        }
        if behind && self.stale > 0.08 {
            self.layout = Layout::build_as(&self.world, self.view);
            self.world.touched();
            self.laid += 1;
            self.singles = single_points(&self.world);
            self.reach = reach(&self.world);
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
        let rebuilt = std::mem::take(&mut self.dirty);
        if rebuilt {
            self.scene = Scene::build(&self.layout, &self.lod);
        }
        if rebuilt || self.pulsed != self.world.pulse() {
            self.gather();
        }
        self.animate(dt);
    }

    /// Works out what passes along each line that is drawn, from what passes along each link.
    fn gather(&mut self) {
        self.pulsed = self.world.pulse();
        self.passing.clear();
        self.carried.clear();
        for (relation, rate, pressure) in self.world.flows() {
            let ends = (self.layout.find(&relation.from), self.layout.find(&relation.to));
            let (Some(from), Some(to), Some(wire)) = (ends.0, ends.1, self.layout.wire_of(&relation.kind)) else {
                continue;
            };
            let shown = (self.scene.shown(&self.layout, from), self.scene.shown(&self.layout, to));
            if shown.0 == shown.1 {
                continue;
            }
            self.carried.insert((shown.0, shown.1, wire));
            let (Some(start), Some(end)) = (self.feed(shown.0), self.feed(shown.1)) else {
                continue;
            };
            if start == end {
                continue;
            }
            let held = self.passing.entry((start, end, wire)).or_default();
            held.rate += rate;
            held.pressure = held.pressure.max(pressure);
            held.racked = [start != shown.0, end != shown.1];
        }
        self.busiest = self.passing.values().map(|passing| passing.rate).fold(0.0, f32::max);
    }

    /// The single points of failure, the one with the most to lose first.
    pub fn singles(&self) -> &[Single] {
        &self.singles
    }

    /// What would be lost with a thing, if it is a single point of failure.
    pub fn single(&self, key: &str) -> Option<&Single> {
        self.singles.iter().find(|single| single.key == key)
    }

    /// How few steps from outside a thing is, and the way in to it. A thing no way leads to,
    /// but that holds things a way does lead to, is as near as the nearest of all that is
    /// under it, and its way is the way to that one.
    pub fn reached(&self, key: &str) -> Option<(u32, Vec<Key>)> {
        if let Some(steps) = self.reach.steps(key) {
            return Some((steps, self.reach.way(key)));
        }
        let mut nearest: Option<(u32, &Key)> = None;
        let mut pending: Vec<&Key> = self.world.children(key).map(|child| &child.key).collect();
        while let Some(under) = pending.pop() {
            match self.reach.steps(under) {
                // What is under a thing that is reached is no nearer than the thing.
                Some(steps) if nearest.is_none_or(|known| (steps, under) < known) => nearest = Some((steps, under)),
                Some(_) => {}
                None => pending.extend(self.world.children(under).map(|child| &child.key)),
            }
        }
        nearest.map(|(steps, under)| (steps, self.reach.way(under)))
    }

    /// Whether a thing keeps what is worth taking: a store of data, or a secret.
    pub fn keeps(&self, key: &str) -> bool {
        self.world.get(key).is_some_and(|thing| self.world.kind(&thing.kind).shape.keeps())
    }

    /// The things that stand on every way in to a thing, the outermost first.
    pub fn guards(&self, key: &str) -> Vec<Key> {
        self.reach.guards(key)
    }

    /// The stores and secrets that can be reached only through a thing.
    pub fn guarded(&self, key: &str) -> Vec<Key> {
        self.reach.behind(key).into_iter().filter(|behind| self.keeps(behind)).cloned().collect()
    }

    /// The ways in: every thing one step from outside. What keeps something worth taking comes
    /// first, then the rest by name.
    pub fn ways_in(&self) -> Vec<Key> {
        let keeps = |key: &Key| self.keeps(key);
        let mut doors: Vec<&Key> =
            self.reach.reached().into_iter().filter(|(_, steps)| *steps == 1).map(|(key, _)| key).collect();
        doors.sort_by_key(|key| (!keeps(key), (*key).clone()));
        doors.into_iter().cloned().collect()
    }

    /// The keys of the things pressure gathers at, the hardest pressed first.
    pub fn pressure_points(&self) -> Vec<Key> {
        self.points().into_iter().map(|(item, _)| self.layout.item(item).key.clone()).collect()
    }

    /// How many of the lines that are drawn are pressed.
    pub fn pressed(&self) -> usize {
        self.passing.values().filter(|passing| passing.rate > 0.0 && passing.pressure >= PRESSED).count()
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
            None if item.status == Status::Ok => (faded(hex(WELL), 0.4), 0.0, 0.0),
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
        match (shown.open, item.shape.low(), item.shape.fit().is_some()) {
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
            // Open ground is not drawn: what stands on it is.
            if item.bare {
                continue;
            }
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
        let (mut wanted, mut written_on, mut aloft) = (Vec::new(), Vec::new(), Vec::new());
        for shown in &self.shown {
            let item = self.layout.item(shown.item);
            let (center, size, unit) = Stage::drawn(item, shown);
            // Open ground has nothing to write on: a sign over its middle names it, once it is
            // large enough on the screen to be worth naming.
            if item.bare {
                let across = size.x.max(size.z) * sight.focal / (center - sight.eye).length().max(1e-4);
                let need = ((across - 34.0 * sight.scale) / (16.0 * sight.scale)).clamp(0.0, 1.0);
                let at = Vec3::new(center.x, shown.center.y + shown.size.y / 2.0, center.z);
                if need > 0.02 && !self.marked(item).0 {
                    wanted.push(Wanted { item: shown.item, at, across, alpha: need });
                }
                continue;
            }
            let plate = plate(item.shape, shown.open);
            let floats = matches!(plate.lies, Lies::Board | Lies::Beyond);
            let mut board = plate.board(center, size, unit, sight.eye, sight.right, sight.up);
            let away = board.middle() - sight.eye;
            let distance = away.length().max(1e-4);
            let facing = board.facing().dot(-away / distance);
            let alone = plate.lies != Lies::Face;
            let most = most(alone, board.wide, board.tall);
            let mut letters = most * board.tall * sight.focal / distance;
            // A name in the air is never larger than one can read at ease: from nearer, the
            // board is made smaller where it hangs, so that it does not cover what is behind.
            if floats && letters > ALOFT * sight.scale {
                let (foot, by) = (board.at(board.wide / 2.0, 0.0), ALOFT * sight.scale / letters);
                let (wide, tall) = (board.wide * by, board.tall * by);
                board = Board { corner: foot - board.right * wide / 2.0, wide, tall, ..board };
                letters = ALOFT * sight.scale;
            }
            let clear = |low: f32, high: f32, value: f32| ((value - low) / (high - low)).clamp(0.0, 1.0);
            // The name of ground is written on it once its letters are as large as a sign's;
            // until then a sign stands for it, so that the one gives way to the other.
            let ground = matches!(plate.lies, Lies::Rim | Lies::Top);
            let (least, full) = if ground { (11.0 * sight.scale, 14.0 * sight.scale) } else { (least, full) };
            let alpha = clear(least, full, letters) * clear(0.08, 0.3, facing);
            // Ground whose name is too small to read gets a sign, if the ground itself is large
            // enough on the screen to be worth naming and is not named by a tag already.
            let (chosen, pointed) = self.marked(item);
            if ground && !chosen && !pointed {
                let across = size.x.max(size.z) * sight.focal / (center - sight.eye).length().max(1e-4);
                let need = (1.0 - clear(least, full, letters)) * clear(34.0 * sight.scale, 50.0 * sight.scale, across);
                let at = Vec3::new(center.x, shown.center.y + shown.size.y / 2.0, center.z);
                if need > 0.02 {
                    wanted.push(Wanted { item: shown.item, at, across, alpha: need });
                }
            }
            if alpha <= 0.02 {
                continue;
            }
            // Where the name of ground is written on it, no sign may lie.
            if ground && alpha > 0.3 {
                let corners = [(0.0, 0.0), (board.wide, 0.0), (0.0, board.tall), (board.wide, board.tall)];
                let seen: Vec<[f32; 2]> = corners.iter().filter_map(|&(x, y)| sight.pixel(board.at(x, y))).collect();
                if seen.len() == 4 {
                    let low = seen.iter().fold([f32::MAX; 2], |low, at| [low[0].min(at[0]), low[1].min(at[1])]);
                    let high = seen.iter().fold([f32::MIN; 2], |high, at| [high[0].max(at[0]), high[1].max(at[1])]);
                    written_on.push([low[0], low[1], high[0], high[1]]);
                }
            }
            let body = linear(item.color);
            let bright = 0.5 / body.iter().copied().fold(0.08, f32::max);
            let chip =
                if self.marked(item).0 { hex(CHOSEN) } else { body.map(|part| (part * bright.max(1.0)).min(1.0)) };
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
            if floats {
                aloft.push(Aloft { item: shown.item, board, inks, far: distance });
                continue;
            }
            let written = frame.labels.len();
            letter(frame, script, &board, &item.kind.to_uppercase(), &item.label, &inks);
            if let Some(bend) = bend {
                frame.labels[written..].iter_mut().for_each(|label| bend.seat(&board, label));
            }
        }
        let taken = self.signs(frame, script, sight, wanted, written_on);
        self.aloft(frame, script, sight, aloft, taken);
    }

    /// Writes the names that hang in the air, each only where no sign and no other such name
    /// lies on the screen. What is chosen or pointed at comes first, then what is unwell, the
    /// worst first, then the rest from the nearest to the furthest. A name whose place is taken
    /// is lifted clear of what lies there, and left out if that would take it further from its
    /// thing than a line and a half: one moves nearer, or points at the thing, to read it. What
    /// is chosen or pointed at is always named.
    fn aloft(
        &self,
        frame: &mut Frame,
        script: &Script,
        sight: &Sight,
        mut aloft: Vec<Aloft>,
        mut taken: Vec<[f32; 4]>,
    ) {
        let rank = |name: &Aloft| {
            let item = self.layout.item(name.item);
            let (chosen, pointed) = self.marked(item);
            let unwell = if item.status.severity() >= Status::Warn.severity() { item.status.severity() } else { 0 };
            (!(chosen || pointed), u8::MAX - unwell)
        };
        aloft.sort_by(|one, other| rank(one).cmp(&rank(other)).then(one.far.total_cmp(&other.far)));
        for name in aloft {
            let item = self.layout.item(name.item);
            let kind = item.kind.to_uppercase();
            let room = room(script, &name.board, &kind, &item.label, &name.inks);
            let depth = (name.board.middle() - sight.eye).dot(sight.up.cross(sight.right)).max(1e-3);
            // The name where it hangs, or `lifted` pixels higher, and the area it takes on the screen.
            let place = |lifted: f32| {
                let corner = name.board.corner + name.board.up * lifted * depth / sight.focal;
                let board = Board { corner, ..name.board };
                let low = sight.pixel(board.at(room[0], room[1]))?;
                let high = sight.pixel(board.at(room[0] + room[2], room[1] + room[3]))?;
                let gap = 2.0 * sight.scale;
                let (left, right) = (low[0].min(high[0]) - gap, low[0].max(high[0]) + gap);
                Some((board, [left, low[1].min(high[1]) - gap, right, low[1].max(high[1]) + gap]))
            };
            // It is lifted clear of what lies where it would hang, but never further from its
            // thing than a line and a half of its own.
            let mut lifted = 0.0;
            let mut found = None;
            while let Some((board, area)) = place(lifted) {
                let highest = taken.iter().filter(|other| overlap(&area, other)).map(|other| other[3]).reduce(f32::max);
                let Some(highest) = highest else {
                    found = Some((board, area));
                    break;
                };
                lifted += highest - area[1] + 1.0;
                if lifted > 1.5 * (area[3] - area[1]) {
                    break;
                }
            }
            let forced = !rank(&name).0;
            let Some((board, area)) = found.or_else(|| place(0.0).filter(|_| forced)) else {
                continue;
            };
            taken.push(area);
            letter(frame, script, &board, &kind, &item.label, &name.inks);
        }
    }

    /// A name one can read for ground whose own is too small: its kind and its name on a board
    /// that hangs over the middle of the ground, above what stands on it, faces the eye, and is
    /// as large on the screen from any distance. Nothing hides it. The largest ground is served
    /// first; a sign that would lie over one already set is lifted clear of it, or left out.
    fn signs(
        &self,
        frame: &mut Frame,
        script: &Script,
        sight: &Sight,
        mut wanted: Vec<Wanted>,
        mut taken: Vec<[f32; 4]>,
    ) -> Vec<[f32; 4]> {
        const MOST: f32 = 0.72;
        wanted.sort_by(|one, other| other.across.total_cmp(&one.across));
        let ahead = sight.up.cross(sight.right);
        let letters = 13.0 * sight.scale;
        for sign in wanted.into_iter().take(64) {
            let item = self.layout.item(sign.item);
            let (kind, name) = (item.kind.to_uppercase(), script.fitted(&item.label, 22.0));
            let long = line(script, &kind, &name);
            // It hangs over the middle of its ground, clear of what stands there; if another
            // sign is in its place it is lifted clear of that, by no more than a line and a half.
            let depth = (sign.at - sight.eye).dot(ahead);
            if depth <= 1e-3 {
                continue;
            }
            let em = letters * depth / sight.focal;
            let (wide, tall) = (em * long, em / MOST);
            let place = |lifted: f32| {
                let foot = sign.at + sight.up * (0.5 * em + lifted * depth / sight.focal);
                let corner = foot - sight.right * wide / 2.0;
                let board = Board { corner, right: sight.right, up: sight.up, wide, tall };
                // Where it lies on the screen, in pixels from the middle, with the margin of its backing.
                let [x, y] = sight.pixel(board.middle())?;
                let half = [(long / 2.0 + 0.9) * letters, (0.5 / MOST + 0.3) * letters];
                Some((board, [x - half[0], y - half[1], x + half[0], y + half[1]]))
            };
            let (mut lifted, mut hung) = (0.0, None);
            while let Some((board, area)) = place(lifted) {
                let highest = taken.iter().filter(|other| overlap(&area, other)).map(|other| other[3]).reduce(f32::max);
                let Some(highest) = highest else {
                    hung = Some((board, area));
                    break;
                };
                lifted += highest - area[1] + 1.0;
                if lifted > 1.5 * (area[3] - area[1]) {
                    break;
                }
            }
            let Some((board, area)) = hung else {
                continue;
            };
            taken.push(area);
            let body = linear(item.color);
            let bright = 0.5 / body.iter().copied().fold(0.08, f32::max);
            let inks = Inks {
                name: [0.93, 0.95, 0.97, sign.alpha],
                chip: faded(body.map(|part| (part * bright.max(1.0)).min(1.0)), sign.alpha),
                kind: [0.012, 0.014, 0.02, sign.alpha],
                backing: Some([0.012, 0.014, 0.02, 0.8 * sign.alpha]),
                centred: false,
                most: MOST,
                bare: false,
            };
            let written = frame.labels.len();
            letter(frame, script, &board, &kind, &name, &inks);
            let drawn: Vec<_> = frame.labels.drain(written..).collect();
            frame.signs.extend(drawn);
        }
        taken
    }

    /// Corner brackets around what is chosen and, fainter, around what is pointed at.
    fn brackets(&self, frame: &mut Frame, sight: &Sight) {
        for shown in &self.shown {
            let (chosen, pointed) = self.marked(self.layout.item(shown.item));
            if !chosen && !pointed {
                continue;
            }
            let color = if chosen { faded(hex(CHOSEN).map(|part| part * 2.6), 1.0) } else { [1.0, 1.0, 1.0, 0.55] };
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
        let bright = faded(hex(CHOSEN).map(|part| part * 2.4), 0.95);
        let alarm = faded(hex(BUILT).map(|part| part * 2.6), 0.97);
        let mut drawn = HashSet::new();
        let mut lit = Vec::new();
        self.traffic(frame, sight);
        self.alone(frame, sight);
        self.outside(frame, sight);
        self.walls(frame, sight);
        // The links a check fails on, as they are drawn: between the things that are shown.
        let shown = |key: &Key| self.layout.find(key).map(|item| self.scene.shown(&self.layout, item));
        let severed: HashSet<(usize, usize, usize)> = self
            .world
            .broken()
            .filter_map(|(link, _)| Some((shown(&link.from)?, shown(&link.to)?, self.layout.wire_of(&link.kind)?)))
            .collect();
        for edge in &self.scene.edges {
            // A link that is broken is drawn as broken whatever else it is: red, in dashes that
            // do not move, with a cross where it does not arrive.
            if severed.contains(&(edge.from, edge.to, edge.wire)) && self.edges != Edges::Hidden {
                if let Some((start, end)) = self.ends(edge.from, edge.to) {
                    let color = faded(hex(FAILING).map(|part| part * 2.6), SEVERED);
                    let dash = 0.02 * ((start.0 + end.0) / 2.0).distance(sight.eye);
                    Stage::cable(
                        frame,
                        start,
                        end,
                        Line { color, width: 3.0 * sight.scale, dash, ..Default::default() },
                    );
                    let reach = 0.012 * end.0.distance(sight.eye);
                    for turn in [1.0, -1.0] {
                        let arm = (sight.right + sight.up * turn) * reach;
                        let (from, to) = ((end.0 - arm).into(), (end.0 + arm).into());
                        let stroke = Line {
                            start: from,
                            end: to,
                            to: 2.0 * arm.length(),
                            color,
                            width: 3.4 * sight.scale,
                            ..Default::default()
                        };
                        frame.lines.push(stroke);
                    }
                }
                continue;
            }
            let chosen = [edge.from, edge.to]
                .iter()
                .any(|&end| self.within(end, &self.selected) || self.within(end, &self.hovered));
            let wire = self.layout.wire(edge.wire);
            let strays = wire.line == Drawn::Thread && self.strays(edge.from, edge.to, edge.wire);
            if self.carried.contains(&(edge.from, edge.to, edge.wire)) && !strays {
                continue;
            }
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

    /// Draws what passes. How much is how wide the line is and how close its pulses follow each
    /// other, against the busiest line in view; how hard it presses is its colour, and its
    /// pulses slow and crowd toward the far end as a queue does where it cannot get through.
    fn traffic(&self, frame: &mut Frame, sight: &Sight) {
        if self.edges == Edges::Hidden {
            return;
        }
        // With only the links of what is chosen shown, only what passes to and from it is.
        let only = self.edges == Edges::Chosen;
        let mut gathers: HashMap<usize, f32> = HashMap::new();
        for (&(from, to, wire), passing) in &self.passing {
            let wire = self.layout.wire(wire);
            if wire.line == Drawn::Thread && self.layout.item(from).zone != self.layout.item(to).zone {
                continue;
            }
            let met = self.ends(from, to);
            let end = |racked: bool, at: usize| if racked { self.top(at) } else { None };
            let start = end(passing.racked[0], from).or(met.map(|met| met.0));
            let finish = end(passing.racked[1], to).or(met.map(|met| met.1));
            let (Some(start), Some(finish)) = (start, finish) else {
                continue;
            };
            let chosen =
                [from, to].iter().any(|&end| self.within(end, &self.selected) || self.within(end, &self.hovered));
            if only && !chosen {
                continue;
            }
            if passing.rate > 0.0 && passing.pressure >= PRESSED {
                let held = gathers.entry(to).or_default();
                *held = held.max(passing.pressure);
            }
            let share = if self.busiest > 0.0 { (passing.rate / self.busiest).sqrt() } else { 0.0 };
            let pressed = passing.pressure.clamp(0.0, 1.0);
            let moving = passing.rate > 0.0;
            let far = ((start.0 + finish.0) / 2.0).distance(sight.eye);
            let color = faded(heat(passing.pressure), if moving { 0.94 } else { 0.3 });
            let slowed = 1.0 - 0.8 * pressed;
            let style = match wire.line {
                Drawn::Pipe | Drawn::Tunnel => {
                    let tunnel = wire.line == Drawn::Tunnel;
                    let dash = if tunnel { 0.9 } else { 3.2 - 1.6 * share };
                    let speed = if moving { (if tunnel { 0.5 } else { 2.6 }) * slowed } else { 0.0 };
                    Line {
                        color,
                        width: 0.3 + 0.2 * share,
                        dash,
                        speed,
                        form: if tunnel { 2.0 } else { 1.0 },
                        ..Default::default()
                    }
                }
                _ => {
                    let width = (1.5 + 3.5 * share + if chosen { 1.2 } else { 0.0 }) * sight.scale;
                    let dash = if moving { far * (0.075 - 0.045 * share) } else { 0.0 };
                    Line { color, width, dash, speed: dash * 2.6 * slowed, ..Default::default() }
                }
            };
            let drawn = frame.lines.len();
            Stage::cable(frame, start, finish, style);
            crowd(&mut frame.lines[drawn..], pressed);
        }
        // Where the pressure is: a ring in its colour round the foot of the thing at the far
        // end of each pressed line, so that the place is found from where the lines are thin.
        for (item, pressure) in gathers {
            let Some(shown) = self.scene.index(item).and_then(|slot| self.shown.get(slot)) else {
                continue;
            };
            let (center, size) = self.seen(shown);
            let color = faded(heat(pressure), 0.95);
            let width = (2.0 + 3.0 * (pressure.min(1.0) - PRESSED) / (1.0 - PRESSED)) * sight.scale;
            Stage::ring(frame, center - Vec3::Y * (size.y / 2.0 - 0.04), foot(self.layout.item(item), size) * 1.22, {
                Line { color, width, ..Default::default() }
            });
        }
    }

    /// Marks the single points of failure: a ring of dashes round the foot of each, wider the
    /// more would be lost with it. A thing that is shut with single points inside it has a
    /// fainter one for them. Round what would be lost with the one that is chosen lies a thin
    /// ring, so that choosing a single point shows how far its failure reaches.
    fn alone(&self, frame: &mut Frame, sight: &Sight) {
        if self.edges == Edges::Hidden {
            return;
        }
        let light = hex(BUILT).map(|part| part * 2.4);
        let place = |item: usize| {
            let shown = self.scene.index(item).and_then(|slot| self.shown.get(slot))?;
            let (center, size) = self.seen(shown);
            Some((center - Vec3::Y * (size.y / 2.0 - 0.04), foot(self.layout.item(item), size)))
        };
        let mut marks: HashMap<usize, (usize, bool)> = HashMap::new();
        for single in &self.singles {
            let Some(item) = self.layout.find(&single.key) else {
                continue;
            };
            let shown = self.scene.shown(&self.layout, item);
            let mark = marks.entry(shown).or_default();
            *mark = (mark.0 + single.cut.len(), mark.1 || shown == item);
        }
        for (item, (lost, itself)) in marks {
            let Some((middle, reach)) = place(item) else {
                continue;
            };
            let dash = 0.028 * middle.distance(sight.eye);
            let width = (1.6 + 0.8 * (1.0 + lost as f32).ln()).min(5.0) * sight.scale;
            let color = faded(light, if itself { 0.95 } else { 0.5 });
            let style = Line { color, width, dash, speed: dash * 0.5, ..Default::default() };
            Stage::ring(frame, middle, reach * 1.45, style);
        }
        let chosen = self.selected.as_ref().and_then(|key| self.single(key));
        let lost: HashSet<usize> = chosen
            .iter()
            .flat_map(|single| &single.cut)
            .filter_map(|key| self.layout.find(key))
            .map(|item| self.scene.shown(&self.layout, item))
            .collect();
        for item in lost {
            if let Some((middle, reach)) = place(item) {
                let style = Line { color: faded(light, 0.8), width: 1.5 * sight.scale, ..Default::default() };
                Stage::ring(frame, middle, reach * 1.32, style);
            }
        }
    }

    /// Marks the ways in: a ring of dots, which do not move, round the foot of each thing that
    /// is one step from outside, outside the ring of a single point. A thing that is shut with
    /// ways in inside it has a fainter one. And for the thing that is chosen, the way in to it:
    /// each step from outside drawn in the same colour, its dashes running inward.
    fn outside(&self, frame: &mut Frame, sight: &Sight) {
        if self.edges == Edges::Hidden {
            return;
        }
        let light = hex(BUILT).map(|part| part * 2.4);
        let mut marks: HashMap<usize, bool> = HashMap::new();
        for key in self.ways_in() {
            let Some(item) = self.layout.find(&key) else {
                continue;
            };
            let shown = self.scene.shown(&self.layout, item);
            *marks.entry(shown).or_default() |= shown == item;
        }
        for (item, itself) in marks {
            let Some(shown) = self.scene.index(item).and_then(|slot| self.shown.get(slot)) else {
                continue;
            };
            let (center, size) = self.seen(shown);
            let middle = center - Vec3::Y * (size.y / 2.0 - 0.04);
            let dash = 0.011 * middle.distance(sight.eye);
            let color = faded(light, if itself { 0.95 } else { 0.5 });
            let style = Line { color, width: 2.6 * sight.scale, dash, ..Default::default() };
            Stage::ring(frame, middle, foot(self.layout.item(item), size) * 1.68, style);
        }
        let way = self.selected.as_ref().and_then(|key| self.reached(key)).map_or(Vec::new(), |(_, way)| way);
        for step in way.windows(2) {
            let ends = (self.layout.find(&step[0]), self.layout.find(&step[1]));
            let (Some(from), Some(to)) = ends else {
                continue;
            };
            let (from, to) = (self.scene.shown(&self.layout, from), self.scene.shown(&self.layout, to));
            let Some((start, end)) = self.ends(from, to).filter(|_| from != to) else {
                continue;
            };
            let dash = 0.035 * ((start.0 + end.0) / 2.0).distance(sight.eye);
            let style = Line {
                color: faded(light, 0.97),
                width: 3.4 * sight.scale,
                dash,
                speed: dash * 1.4,
                ..Default::default()
            };
            Stage::cable(frame, start, end, style);
        }
        // And what stands on every way in to it: a double ring round each of its guards.
        let guards = self.selected.as_ref().map_or(Vec::new(), |key| self.guards(key));
        let found = guards.iter().filter_map(|key| self.layout.find(key));
        let mut ringed: Vec<usize> = found.map(|item| self.scene.shown(&self.layout, item)).collect();
        ringed.sort_unstable();
        ringed.dedup();
        for item in ringed {
            let Some(shown) = self.scene.index(item).and_then(|slot| self.shown.get(slot)) else {
                continue;
            };
            let (center, size) = self.seen(shown);
            let middle = center - Vec3::Y * (size.y / 2.0 - 0.04);
            let reach = foot(self.layout.item(item), size);
            // Round a thing the rings lie outside those of a single point and a way in; round
            // ground they lie just off its rim.
            let on = self.world.get(&self.layout.item(item).key);
            let ground = on.is_some_and(|on| self.world.kind(&on.kind).shape.ground());
            let rings = if ground { [1.03, 1.07] } else { [1.86, 1.98] };
            let style = Line { color: faded(light, 0.88), width: 1.5 * sight.scale, ..Default::default() };
            for ring in rings {
                Stage::ring(frame, middle, reach * ring, style);
            }
        }
    }

    /// The things pressure gathers at: the far end of every pressed line that is drawn, each
    /// with the hardest pressure that reaches it, the hardest pressed first.
    pub fn points(&self) -> Vec<(usize, f32)> {
        let mut found: HashMap<usize, f32> = HashMap::new();
        for (&(_, to, _), passing) in &self.passing {
            if passing.rate > 0.0 && passing.pressure >= PRESSED {
                let held = found.entry(to).or_default();
                *held = held.max(passing.pressure);
            }
        }
        let mut points: Vec<(usize, f32)> = found.into_iter().collect();
        points.sort_by(|one, other| other.1.total_cmp(&one.1).then(one.0.cmp(&other.0)));
        points
    }

    /// A ring that lies flat about a place, drawn as a line.
    /// The outermost network a thing stands in that another thing does not stand in: the one
    /// a line from the other has to get into.
    fn fence(&self, of: usize, other: usize) -> Option<usize> {
        let holds = |ground: usize| {
            let mut at = Some(other);
            while let Some(item) = at {
                if item == ground {
                    return true;
                }
                at = self.layout.item(item).parent;
            }
            false
        };
        let mut found = None;
        let mut at = self.layout.item(of).zone;
        while let Some(zone) = at.filter(|&zone| !holds(zone)) {
            found = Some(zone);
            at = self.layout.item(zone).parent.and_then(|parent| self.layout.item(parent).zone);
        }
        found
    }

    /// In the country a connection between networks is a wall with a gate in it. Where a
    /// tunnel or a pipe crosses into a network, a stretch of that network's rim is walled in
    /// the colour of the connection, and the line passes through the gate. A tunnel walls the
    /// network it leads into; a pipe joins two networks as equals and walls both. Lines that
    /// cross at one place share one wall.
    fn walls(&self, frame: &mut Frame, sight: &Sight) {
        if self.layout.view() != View::Country || self.edges == Edges::Hidden {
            return;
        }
        let mut built: HashSet<(usize, i32)> = HashSet::new();
        for edge in &self.scene.edges {
            let wire = self.layout.wire(edge.wire);
            let sides: &[(usize, usize)] = match wire.line {
                Drawn::Tunnel => &[(edge.to, edge.from)],
                Drawn::Pipe => &[(edge.to, edge.from), (edge.from, edge.to)],
                _ => continue,
            };
            let Some((start, end)) = self.ends(edge.from, edge.to) else {
                continue;
            };
            for &(inside, outside) in sides {
                let Some(ground) = self.fence(inside, outside) else {
                    continue;
                };
                let Some(shown) = self.scene.index(ground).and_then(|slot| self.shown.get(slot)) else {
                    continue;
                };
                let (item, (center, size)) = (self.layout.item(ground), self.seen(shown));
                let shore = item.shape.fit().map_or(0.0, |fit| fit.shore);
                let reach = size.x.max(size.z) / 2.0 * (1.0 - shore);
                let (near, far) = if inside == edge.to { (end.0, start.0) } else { (start.0, end.0) };
                // Where the straight way from the far end to the near one first meets the rim.
                let flat = |point: Vec3| Vec2::new(point.x - center.x, point.z - center.z);
                let (from, along) = (flat(far), flat(near) - flat(far));
                let (a, b, c) = (along.length_squared(), 2.0 * from.dot(along), from.length_squared() - reach * reach);
                let root = b * b - 4.0 * a * c;
                let met = (a > 1e-6 && root >= 0.0)
                    .then(|| (-b - root.sqrt()) / (2.0 * a))
                    .filter(|part| (0.0..=1.0).contains(part));
                let at =
                    met.map_or(if flat(near).length() > 1e-3 { flat(near) } else { from }, |part| from + along * part);
                let turn = at.y.atan2(at.x);
                if !built.insert((ground, (turn / 0.25).round() as i32)) {
                    continue;
                }
                let own = wire.color.map_or(hex(0x9FB0CC), linear);
                let base = Vec3::new(center.x, center.y - size.y / 2.0 + item.floor + 0.04, center.z);
                Stage::wall(frame, base, reach, turn, faded(own.map(|part| part * 1.5), WALL), sight.scale);
            }
        }
    }

    /// A stretch of wall along a circle, with a gate in its middle: three rails and posts
    /// between them on each side, two taller posts at the gate and a lintel across it.
    fn wall(frame: &mut Frame, base: Vec3, reach: f32, turn: f32, color: [f32; 4], scale: f32) {
        let tall = (0.11 * reach).clamp(1.4, 7.0);
        let half = (9.0 * tall / reach).min(0.6);
        let gate = half * 0.16;
        let at = |turn: f32, up: f32| base + Vec3::new(turn.cos(), 0.0, turn.sin()) * reach + Vec3::Y * up;
        let mut line = |start: Vec3, end: Vec3, width: f32| {
            let to = start.distance(end);
            frame.lines.push(Line {
                start: start.into(),
                end: end.into(),
                to,
                color,
                width: width * scale,
                ..Default::default()
            });
        };
        let pieces = ((half - gate) / 0.035).ceil().max(1.0) as usize;
        let posts = ((half - gate) * reach / (tall / 2.0)).round().max(1.0) as usize;
        for side in [-1.0, 1.0] {
            let along = |part: f32| turn + side * (gate + (half - gate) * part);
            for up in [0.0, tall / 2.0, tall] {
                for piece in 0..pieces {
                    let (one, other) = (piece as f32 / pieces as f32, (piece + 1) as f32 / pieces as f32);
                    line(at(along(one), up), at(along(other), up), 2.2);
                }
            }
            for post in 1..=posts {
                let turn = along(post as f32 / posts as f32);
                line(at(turn, 0.0), at(turn, tall), 1.3);
            }
            line(at(along(0.0), 0.0), at(along(0.0), tall * 1.4), 2.6);
        }
        for piece in 0..4 {
            let across = |piece: usize| turn - gate + 2.0 * gate * piece as f32 / 4.0;
            line(at(across(piece), tall * 1.4), at(across(piece + 1), tall * 1.4), 2.6);
        }
    }

    fn ring(frame: &mut Frame, middle: Vec3, reach: f32, style: Line) {
        const PIECES: usize = 48;
        let at = |step: usize| {
            let (sin, cos) = (step as f32 / PIECES as f32 * std::f32::consts::TAU).sin_cos();
            middle + Vec3::new(cos, 0.0, sin) * reach
        };
        let piece = std::f32::consts::TAU * reach / PIECES as f32;
        for step in 0..PIECES {
            let (from, to) = (step as f32 * piece, (step + 1) as f32 * piece);
            frame.lines.push(Line { start: at(step).into(), from, end: at(step + 1).into(), to, ..style });
        }
    }

    /// A cable hangs from what is above it and comes a short way out of a face before it turns.
    /// It is drawn in as many straight pieces as keep its turns round: a long cable turns
    /// within a small part of its length, and needs more.
    fn cable(frame: &mut Frame, start: (Vec3, Vec3), end: (Vec3, Vec3), style: Line) {
        let apart = start.0.distance(end.0);
        let slack = |way: Vec3| {
            if way.y.abs() > 0.5 {
                (0.3 * apart + 0.15).min(0.12 * apart + 2.2)
            } else {
                (0.1 * apart).clamp(0.25, 0.8)
            }
        };
        let (leave, arrive) = (start.1 * slack(start.1), end.1 * slack(end.1));
        let sharpest = |pieces: usize| {
            let at = |step: usize| hung(start.0, leave, end.0, arrive, step as f32 / pieces as f32);
            let way = |step: usize| (at(step + 1) - at(step)).normalize_or_zero();
            (1..pieces).map(|step| way(step - 1).angle_between(way(step))).fold(0.0, f32::max).to_degrees()
        };
        let mut pieces = PIECES.0;
        while pieces < PIECES.1 && sharpest(pieces) > TURN {
            pieces = (pieces * 3 / 2).min(PIECES.1);
        }
        frame.cable(start.0, leave, end.0, arrive, pieces, style);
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
                true => ([0.0, 0.0, 0.0, 1.0], faded(hex(CHOSEN), 0.95)),
                false => (faded(hex(0xF2F4F7), 1.0), faded(hex(0x0C0E12), 0.86)),
            };
            painter.tag(self.pin_of(shown, sight.eye), 9.0 * sight.scale, &text, size, ink, paper);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diorama_model::{Delta, Entity, Kind};
    use diorama_render::{Atlas, Field};

    /// Two islands side by side, three hosts on each.
    fn islands() -> Stage {
        let mut stage = Stage::new();
        stage.world.apply_all([
            Delta::Kind(
                Kind::new("island").shape(Shape::Isle).arrange(Arrange::Pack).size(6.0, 0.4, 6.0).open_at(1e-4),
            ),
            Delta::Kind(Kind::new("host").size(1.2, 1.0, 1.2)),
        ]);
        for island in ["east", "west"] {
            stage.world.apply(Delta::Put(Entity::new(island, "island")));
            for host in 0..3 {
                stage.world.apply(Delta::Put(Entity::new(format!("{island}/h{host}"), "host").inside(island)));
            }
        }
        stage
    }

    /// What is drawn for an eye that looks at a place from a way off, on a screen where a thing
    /// one unit long at one unit's distance covers a thousand pixels.
    fn sight(eye: Vec3, target: Vec3) -> Sight {
        let ahead = (target - eye).normalize();
        let right = ahead.cross(Vec3::Y).normalize();
        Sight { eye, right, up: right.cross(ahead), focal: 1000.0, scale: 1.0 }
    }

    fn seen(stage: &mut Stage, eye: Vec3, target: Vec3) -> Frame {
        let sight = sight(eye, target);
        (0..90).for_each(|_| stage.update(0.1, eye));
        let mut frame = Frame::default();
        let mut painter = Painter::new(Atlas::build(13.0).font);
        stage.draw(&mut frame, &mut painter, &Field::build().script, &sight);
        frame
    }

    fn plates(labels: &[diorama_render::Label]) -> usize {
        labels.iter().filter(|label| label.round >= 0.0 && label.color[0] < 0.02).count()
    }

    #[test]
    fn a_sign_stands_for_ground_until_its_own_name_can_be_read() {
        let mut stage = islands();
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        let (east, reach) = stage.place("east").unwrap();
        let (west, _) = stage.place("west").unwrap();
        let (between, up) = ((east + west) / 2.0, Vec3::new(0.0, 0.6, 0.8));
        let written = |frame: &Frame| frame.labels.iter().filter(|label| label.round < 0.0).count();

        let far = seen(&mut stage, between + up * reach * 24.0, between);
        assert_eq!(plates(&far.signs), 2, "each island has a sign");
        assert_eq!(written(&far), 0, "and neither carries its own name: the letters would be too small");
        let letters: Vec<f32> = far.signs.iter().filter(|label| label.round < 0.0).map(|label| label.tall).collect();
        assert_eq!(letters.len(), "ISLANDeast".len() * 2, "a sign says what the thing is and what it is called");

        let near = seen(&mut stage, east + up * reach * 2.2, east);
        assert!(written(&near) >= "ISLAND east".len() - 1, "from near, an island carries its own name round its shore");
        assert!(plates(&near.signs) <= 1, "and has no sign; the other island may still have one");

        stage.selected = Some("west".to_string());
        let chosen = seen(&mut stage, between + up * reach * 24.0, between);
        assert_eq!(plates(&chosen.signs), 1, "what is chosen has a tag, and so no sign");

        stage.selected = None;
        let lost = seen(&mut stage, between + up * reach * 400.0, between);
        assert!(lost.signs.is_empty(), "an island a few pixels across is not worth a sign");
    }

    #[test]
    fn a_long_cable_turns_as_gently_as_a_short_one() {
        let sharpest = |apart: f32| {
            let mut frame = Frame::default();
            let (start, end) = ((Vec3::ZERO, Vec3::Y), (Vec3::new(apart, 0.0, apart * 0.3), Vec3::Y));
            Stage::cable(&mut frame, start, end, Line::default());
            let ways: Vec<Vec3> =
                frame.lines.iter().map(|line| (Vec3::from(line.end) - Vec3::from(line.start)).normalize()).collect();
            let turn = ways.windows(2).map(|pair| pair[0].angle_between(pair[1])).fold(0.0, f32::max);
            (frame.lines.len(), turn.to_degrees())
        };
        let (few, _) = sharpest(1.0);
        let (many, _) = sharpest(140.0);
        assert!(few < many && many <= PIECES.1, "a long cable is drawn in more pieces than a short one: {few}, {many}");
        for apart in [1.0, 6.0, 14.0, 24.0, 35.0, 60.0, 90.0, 140.0] {
            let (pieces, turn) = sharpest(apart);
            assert!(turn <= TURN, "a cable {apart} long turns gently in {pieces} pieces: {turn} degrees");
        }
    }

    #[test]
    fn a_sign_hangs_over_the_middle_of_the_ground_it_names_and_is_as_large_from_any_distance() {
        let mut stage = islands();
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        let (east, reach) = stage.place("east").unwrap();
        let up = Vec3::new(0.0, 0.6, 0.8);
        let mut tall = |times: f32| {
            let eye = east + up * reach * times;
            let ahead = (east - eye).normalize();
            let right = ahead.cross(Vec3::Y).normalize();
            let sight = Sight { eye, right, up: right.cross(ahead), focal: 1000.0, scale: 1.0 };
            let frame = seen(&mut stage, eye, east);
            // The two islands lie one behind the other from here; the one looked at is the
            // further, so its sign is the higher on the screen.
            let height =
                |plate: &&diorama_render::Label| sight.pixel(Vec3::from(plate.corner)).map_or(f32::MIN, |at| at[1]);
            let plates = frame.signs.iter().filter(|label| label.round >= 0.0 && label.color[0] < 0.02);
            let plate = plates.max_by(|one, other| height(one).total_cmp(&height(other))).unwrap();
            let (low, high) = (Vec3::from(plate.corner), Vec3::from(plate.corner) + Vec3::from(plate.up) * plate.tall);
            let across = Vec3::from(plate.corner) + Vec3::from(plate.right) * plate.wide;
            let (left, right) = (sight.pixel(low).unwrap(), sight.pixel(across).unwrap());
            let (low, high) = (sight.pixel(low).unwrap(), sight.pixel(high).unwrap());
            let middle = sight.pixel(east).unwrap();
            assert!(((left[0] + right[0]) / 2.0 - middle[0]).abs() < 2.0, "the sign is centred over its island");
            assert!(low[1] > middle[1], "over its middle, above what stands on it");
            let shores = [reach, -reach].map(|out| sight.pixel(east + Vec3::X * out * 0.9).unwrap()[0]);
            assert!(left[0] > shores[1].min(shores[0]) - 60.0 && right[0] < shores[0].max(shores[1]) + 60.0);
            high[1] - low[1]
        };
        let (near, far) = (tall(16.0), tall(30.0));
        assert!((near - far).abs() < 0.5, "a sign is as tall on the screen from near and from far: {near} and {far}");
        assert!(near > 20.0, "tall enough to read: {near} pixels");
    }

    /// A floor with things on it whose names hang in the air: `hovering` of them one over the
    /// other above its middle, and `standing` on it.
    fn hubs(hovering: &[(&str, Status)], standing: usize) -> Stage {
        let mut stage = Stage::new();
        // They stand in a plain box, not on ground: ground would have a sign, and a sign takes
        // the place of a name.
        stage.world.apply(Delta::Kind(Kind::new("island").size(6.0, 0.4, 6.0).open_at(1e-4)));
        stage.world.apply(Delta::Kind(Kind::new("hub").shape(Shape::Hub).size(1.5, 0.55, 1.5)));
        stage.world.apply(Delta::Put(Entity::new("isle", "island")));
        for (plane, (name, status)) in hovering.iter().enumerate() {
            let kind = format!("hub{plane}");
            stage
                .world
                .apply(Delta::Kind(Kind::new(&kind).shape(Shape::Hub).size(1.5, 0.55, 1.5).plane(plane as u8 + 1)));
            let mut hub = Entity::new(format!("isle/{name}"), kind).inside("isle").named(*name);
            hub.status = *status;
            stage.world.apply(Delta::Put(hub));
        }
        for hub in 0..standing {
            stage.world.apply(Delta::Put(Entity::new(format!("isle/s{hub}"), "hub").inside("isle").named("s")));
        }
        stage
    }

    /// Where the dark plates behind names lie on the screen, each by its low and high corner.
    fn backings(frame: &Frame, sight: &Sight) -> Vec<[f32; 4]> {
        let dark = |label: &&diorama_render::Label| label.round >= 0.0 && label.color[0] < 0.02 && label.color[3] > 0.0;
        let area = |label: &diorama_render::Label| {
            let corner = Vec3::from(label.corner);
            let far = corner + Vec3::from(label.right) * label.wide + Vec3::from(label.up) * label.tall;
            let (low, high) = (sight.pixel(corner).unwrap(), sight.pixel(far).unwrap());
            [low[0].min(high[0]), low[1].min(high[1]), low[0].max(high[0]), low[1].max(high[1])]
        };
        frame.labels.iter().filter(dark).map(area).collect()
    }

    #[test]
    fn names_in_the_air_do_not_lie_over_each_other() {
        let mut stage = hubs(&[], 7);
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        let (middle, reach) = stage.place("isle").unwrap();
        for (toward, least) in
            [(Vec3::new(0.0, 1.0, 0.02), 7), (Vec3::new(0.0, 0.12, 1.0), 2), (Vec3::new(1.0, 0.3, 0.4), 2)]
        {
            let eye = middle + toward.normalize() * reach * 2.4;
            let frame = seen(&mut stage, eye, middle);
            let names = backings(&frame, &sight(eye, middle));
            assert!(names.len() >= least && names.len() <= 7, "{} names from {toward}", names.len());
            for (at, one) in names.iter().enumerate() {
                for other in &names[at + 1..] {
                    assert!(!overlap(one, other), "two names lie over each other from {toward}: {one:?} {other:?}");
                }
            }
        }
    }

    #[test]
    fn a_name_in_the_air_stops_growing_once_it_can_be_read_at_ease() {
        let mut stage = hubs(&[], 1);
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        let (hub, _) = stage.place("isle/s0").unwrap();
        let tall = |stage: &mut Stage, far: f32| {
            let eye = hub + Vec3::new(0.0, 0.5, 1.0).normalize() * far;
            let frame = seen(stage, eye, hub);
            let names = backings(&frame, &sight(eye, hub));
            assert_eq!(names.len(), 1, "from {far}");
            names[0][3] - names[0][1]
        };
        let (far, near, nearer) = (tall(&mut stage, 60.0), tall(&mut stage, 6.0), tall(&mut stage, 3.0));
        assert!(far < 0.7 * near, "from far off a name is as small as its thing: {far} and {near}");
        assert!((near - nearer).abs() < 0.03 * near, "from near it keeps its size on the screen: {near} and {nearer}");
        let letters = ALOFT / 0.72;
        assert!(near > letters && near < 2.4 * letters, "and its letters are a sign's: a plate {near} pixels tall");
    }

    #[test]
    fn of_names_that_would_lie_over_each_other_the_unwell_and_the_near_are_written() {
        // Three hover one over the other; seen from above, their names fall on one place, where
        // there is room for one and for another a line higher.
        let ink = |frame: &Frame| frame.labels.iter().filter(|label| label.round < 0.0 && label.color[3] > 0.0).count();
        let from_above = |stage: &mut Stage| {
            stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
            let (middle, _) = stage.place("isle").unwrap();
            let eye = middle + Vec3::new(0.0, 1.0, 0.02).normalize() * 30.0;
            (seen(stage, eye, middle), sight(eye, middle))
        };
        // The floor they hover over is named too, on itself.
        let floor = "ISLAND".len() + "isle".len();
        let (frame, sight) = from_above(&mut hubs(&[("a", Status::Ok), ("bb", Status::Ok), ("cccc", Status::Ok)], 0));
        let names = backings(&frame, &sight);
        assert_eq!(names.len(), 2, "one where it hangs, one a line higher, and no third");
        assert!(!overlap(&names[0], &names[1]));
        assert_eq!(
            ink(&frame) - floor,
            "HUB2".len() + "bb".len() + "HUB3".len() + "cccc".len(),
            "the two nearest the eye are written"
        );

        let (frame, _) = from_above(&mut hubs(&[("a", Status::Error), ("bb", Status::Ok), ("cccc", Status::Ok)], 0));
        assert_eq!(
            ink(&frame) - floor,
            "HUB1".len() + "a".len() + "HUB3".len() + "cccc".len(),
            "what is unwell comes before the near"
        );

        let mut stage = hubs(&[("a", Status::Ok), ("bb", Status::Ok), ("cccc", Status::Ok)], 0);
        stage.hovered = Some("isle/a".to_string());
        let (frame, _) = from_above(&mut stage);
        assert_eq!(
            ink(&frame) - floor,
            "HUB1".len() + "a".len() + "HUB3".len() + "cccc".len(),
            "and what is pointed at before all"
        );
    }

    /// Two islands with three hosts each, and two links between them along which things pass:
    /// a quiet one that is calm and a busy one that is pressed. `open_at` says from how near the
    /// islands open.
    fn passing(open_at: f32) -> Stage {
        use diorama_model::{Flow, Line as How, Relation};
        let mut stage = Stage::new();
        stage.world.apply_all([
            Delta::Kind(
                Kind::new("island").shape(Shape::Isle).arrange(Arrange::Pack).size(6.0, 0.4, 6.0).open_at(open_at),
            ),
            Delta::Kind(Kind::new("host").size(1.2, 1.0, 1.2)),
            Delta::Kind(Kind::new("calls").line(How::Cable)),
        ]);
        for island in ["east", "west"] {
            stage.world.apply(Delta::Put(Entity::new(island, "island")));
            for host in 0..3 {
                stage.world.apply(Delta::Put(Entity::new(format!("{island}/h{host}"), "host").inside(island)));
            }
        }
        stage.world.apply(Delta::Flow(Flow::new(&Relation::new("east/h0", "west/h0", "calls"), 100.0).pressed(0.2)));
        stage.world.apply(Delta::Flow(Flow::new(&Relation::new("east/h1", "west/h1", "calls"), 400.0).pressed(0.95)));
        stage
    }

    /// The lines of a frame that are drawn in the colour of a pressure.
    fn heated(frame: &Frame, pressure: f32, alpha: f32) -> Vec<Line> {
        let wanted = faded(heat(pressure), alpha);
        let same = |line: &&Line| line.color.iter().zip(wanted).all(|(one, other)| (one - other).abs() < 1e-4);
        frame.lines.iter().filter(same).copied().collect()
    }

    #[test]
    fn the_hotter_a_link_the_redder_and_the_brighter_it_is() {
        let at: Vec<Vec3> =
            [0.0, 0.5, 0.75, 0.9, 1.0, 1.6].iter().map(|pressure| Vec3::from(heat(*pressure))).collect();
        assert_eq!(at[0], at[1], "up to half it is calm");
        assert_eq!(at[4], at[5], "past all it can take it is as red as it gets");
        for pair in at[1..5].windows(2) {
            let red = |light: Vec3| light.x / (light.y + light.z);
            assert!(pair[1].x > pair[0].x && red(pair[1]) > red(pair[0]), "more red, and redder: {pair:?}");
            assert!(pair[1].max_element() > pair[0].max_element(), "and brighter: {pair:?}");
        }
        assert!(at[1].z > at[1].x, "calm is a blue");
        assert!(at[4].x > 4.0 * at[4].z, "pressed is a red");
    }

    #[test]
    fn a_busy_line_is_wider_and_its_pulses_closer_and_a_pressed_one_is_hot_and_crowds_at_its_far_end() {
        let mut stage = passing(1e-4);
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        let (middle, reach) = stage.place("east").unwrap();
        let frame = seen(&mut stage, middle + Vec3::new(0.0, 0.7, 0.7) * reach * 5.0, middle);
        let (quiet, busy) = (heated(&frame, 0.2, 0.94), heated(&frame, 0.95, 0.94));
        assert!(quiet.len() >= 12 && busy.len() >= 12, "each is drawn, in the colour of its pressure");
        assert!(
            busy[0].width > 1.5 * quiet[0].width,
            "four times the rate is twice the share: {} and {}",
            busy[0].width,
            quiet[0].width
        );
        assert!((busy[0].width - 5.0).abs() < 1e-3, "the busiest is as wide as a line gets");
        assert!(busy[0].dash < quiet[0].dash && busy[0].dash > 0.0, "and its pulses follow closer");
        let pace = |line: &Line| line.speed / line.dash;
        assert!(pace(&busy[0]) < 0.5 * pace(&quiet[0]), "what is pressed moves slower");
        // How much of the count of pulses a piece covers for each unit of its length.
        let dense = |line: &Line| (line.to - line.from) / Vec3::from(line.start).distance(Vec3::from(line.end));
        let (first, last) = (dense(&busy[0]), dense(busy.last().unwrap()));
        assert!(last > 3.0 * first, "pulses crowd toward the far end of a pressed line: {first} and {last}");
        assert!(
            (busy.last().unwrap().to
                - busy.iter().map(|line| Vec3::from(line.start).distance(Vec3::from(line.end))).sum::<f32>())
            .abs()
                < 1e-2,
            "as many as before over its whole length"
        );
        assert!(
            (dense(&quiet[0]) - 1.0).abs() < 1e-4 && (dense(quiet.last().unwrap()) - 1.0).abs() < 1e-4,
            "a calm line's are even"
        );
    }

    #[test]
    fn a_ring_marks_where_pressure_gathers() {
        let mut stage = passing(1e-4);
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        let (middle, reach) = stage.place("east").unwrap();
        let frame = seen(&mut stage, middle + Vec3::new(0.0, 0.7, 0.7) * reach * 5.0, middle);
        assert_eq!(stage.pressed(), 1, "one line is pressed");
        assert_eq!(stage.pressure_points(), ["west/h1".to_string()], "and the pressure is at its far end");
        let ring = heated(&frame, 0.95, 0.95);
        assert_eq!(ring.len(), 48, "a ring in the colour of the pressure");
        let (host, _) = stage.place("west/h1").unwrap();
        for piece in &ring {
            let at = Vec3::from(piece.start);
            let out = Vec3::new(at.x - host.x, 0.0, at.z - host.z).length();
            assert!(out > 0.84 && out < 1.2, "round the foot of the thing, outside it: {out}");
            assert!(at.y < host.y - 0.4, "on the ground it stands on");
        }
        assert!(heated(&frame, 0.2, 0.95).is_empty(), "what is calm has none");
    }

    #[test]
    fn lines_drawn_as_one_add_their_rates_and_take_the_hardest_pressure() {
        let mut stage = passing(1e9);
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        let (middle, reach) = stage.place("east").unwrap();
        let frame = seen(&mut stage, middle + Vec3::new(0.0, 0.7, 0.7) * reach * 5.0, middle);
        let all: Vec<&Passing> = stage.passing.values().collect();
        assert_eq!(all.len(), 1, "shut, the islands have one line between them");
        assert_eq!((all[0].rate, all[0].pressure), (500.0, 0.95));
        assert!(!heated(&frame, 0.95, 0.94).is_empty() && heated(&frame, 0.2, 0.94).is_empty());
        assert_eq!(
            stage.pressure_points(),
            ["west".to_string()],
            "and the pressure is at the island that holds its far end"
        );
        stage.edges = Edges::Hidden;
        let hidden = seen(&mut stage, middle + Vec3::new(0.0, 0.7, 0.7) * reach * 5.0, middle);
        assert!(heated(&hidden, 0.95, 0.94).is_empty(), "with links hidden, nothing passes on the screen");
    }

    /// The lines of a frame in the colour of what is wrong with how a world is built.
    fn built(frame: &Frame, alpha: f32) -> Vec<Line> {
        let wanted = faded(hex(BUILT).map(|part| part * 2.4), alpha);
        let same = |line: &&Line| line.color.iter().zip(wanted).all(|(one, other)| (one - other).abs() < 1e-4);
        frame.lines.iter().filter(same).copied().collect()
    }

    #[test]
    fn a_single_point_has_a_ring_of_dashes_and_choosing_it_rings_what_would_be_lost() {
        use diorama_model::{Line as How, Relation};
        let mut stage = islands();
        stage.world.apply(Delta::Kind(Kind::new("calls").line(How::Cable)));
        for (from, to) in [("east/h0", "east/h1"), ("east/h1", "west/h0"), ("east/h2", "west/h0")] {
            stage.world.apply(Delta::Link(Relation::new(from, to, "calls")));
        }
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        let keys: Vec<&str> = stage.singles().iter().map(|single| single.key.as_str()).collect();
        assert_eq!(keys, ["west/h0", "east/h1"], "the one with the most to lose first");
        assert_eq!(stage.single("west/h0").map(|single| single.cut.len()), Some(3));
        assert!(stage.single("east/h0").is_none(), "nothing rests on this one");

        let (middle, reach) = stage.place("east").unwrap();
        let eye = middle + Vec3::new(0.0, 0.7, 0.7) * reach * 6.0;
        let frame = seen(&mut stage, eye, middle);
        let rings = built(&frame, 0.95);
        assert_eq!(rings.len(), 2 * 48, "a ring round each of the two");
        assert!(rings.iter().all(|piece| piece.dash > 0.0 && piece.speed > 0.0), "of dashes that move");
        let widths: HashSet<u32> = rings.iter().map(|piece| piece.width.to_bits()).collect();
        assert_eq!(widths.len(), 2, "wider where more would be lost");
        assert!(built(&frame, 0.8).is_empty(), "nothing is chosen: nothing shows what would be lost");

        stage.selected = Some("west/h0".to_string());
        let chosen = seen(&mut stage, eye, middle);
        let lost = built(&chosen, 0.8);
        assert_eq!(lost.len(), 3 * 48, "a thin ring round each of the three that would be lost");
        assert!(lost.iter().all(|piece| piece.dash == 0.0));

        stage.edges = Edges::Hidden;
        assert!(built(&seen(&mut stage, eye, middle), 0.95).is_empty(), "with links hidden the marks are too");
    }

    #[test]
    fn single_points_shut_inside_a_thing_show_as_one_fainter_ring_round_it() {
        use diorama_model::{Line as How, Relation};
        let mut stage = passing(1e9);
        stage.world.apply(Delta::Kind(Kind::new("uses").line(How::Tie)));
        stage.world.apply(Delta::Link(Relation::new("east/h2", "west/h2", "uses")));
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        assert_eq!(stage.singles().len(), 3, "the far end of each of the three links");
        let (middle, reach) = stage.place("east").unwrap();
        let frame = seen(&mut stage, middle + Vec3::new(0.0, 0.7, 0.7) * reach * 5.0, middle);
        assert!(built(&frame, 0.95).is_empty(), "none of them is in sight");
        assert_eq!(built(&frame, 0.5).len(), 48, "the island that holds them has one ring for all three");
    }

    #[test]
    fn a_way_in_has_a_ring_of_dots_and_choosing_a_thing_draws_the_way_in_to_it() {
        use diorama_model::{Line as How, Relation};
        let mut stage = Stage::new();
        stage.world.apply_all([
            Delta::Kind(
                Kind::new("internet").shape(Shape::Plaza).arrange(Arrange::Pack).size(6.0, 0.4, 6.0).open_at(1e-4),
            ),
            Delta::Kind(
                Kind::new("island").shape(Shape::Isle).arrange(Arrange::Pack).size(6.0, 0.4, 6.0).open_at(1e-4),
            ),
            Delta::Kind(Kind::new("host").size(1.2, 1.0, 1.2)),
            Delta::Kind(Kind::new("store").shape(Shape::Drum).size(1.2, 1.2, 1.2)),
            Delta::Kind(Kind::new("calls").line(How::Cable)),
        ]);
        for (key, kind) in [("net", "internet"), ("net/people", "host"), ("in", "island"), ("in/front", "host")] {
            let thing = Entity::new(key, kind);
            let thing = if let Some((above, _)) = key.rsplit_once('/') { thing.inside(above) } else { thing };
            stage.world.apply(Delta::Put(thing));
        }
        for (key, kind) in [("in/app", "host"), ("in/db", "store"), ("in/open", "store")] {
            stage.world.apply(Delta::Put(Entity::new(key, kind).inside("in")));
        }
        for (from, to) in
            [("net/people", "in/front"), ("in/front", "in/app"), ("in/app", "in/db"), ("net/people", "in/open")]
        {
            stage.world.apply(Delta::Link(Relation::new(from, to, "calls")));
        }
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        assert_eq!(stage.ways_in(), ["in/open".to_string(), "in/front".to_string()], "the store first, then the rest");
        assert_eq!(stage.reached("in/db").map(|(steps, way)| (steps, way.len())), Some((3, 4)));
        assert!(stage.reached("net/people").is_none(), "what is outside is not reached");

        let (middle, reach) = stage.place("in").unwrap();
        let eye = middle + Vec3::new(0.0, 0.7, 0.7) * reach * 6.0;
        let frame = seen(&mut stage, eye, middle);
        let rings = built(&frame, 0.95);
        let dots: Vec<&Line> = rings.iter().filter(|piece| piece.speed == 0.0 && piece.dash > 0.0).collect();
        assert_eq!(dots.len(), 2 * 48, "a ring of dots that do not move round each way in");
        assert!(built(&frame, 0.97).is_empty(), "nothing is chosen: no way in is drawn");

        stage.selected = Some("in/db".to_string());
        let chosen = seen(&mut stage, eye, middle);
        let way = built(&chosen, 0.97);
        assert!(way.len() >= 3 * 12, "three steps, each a cable: {}", way.len());
        assert!(way.iter().all(|piece| piece.speed > 0.0), "whose dashes run inward");
        let (people, _) = stage.place("net/people").unwrap();
        let (store, _) = stage.place("in/db").unwrap();
        let nearest = |to: Vec3| way.iter().map(|piece| Vec3::from(piece.start).distance(to)).fold(f32::MAX, f32::min);
        assert!(
            nearest(people) < 1.5 && way.iter().any(|piece| Vec3::from(piece.end).distance(store) < 1.5),
            "from outside to the thing"
        );

        assert_eq!(stage.guards("in/db"), ["in/front".to_string(), "in/app".to_string()], "the outermost first");
        assert_eq!(stage.guarded("in/front"), ["in/db".to_string()], "the open store is not behind it");
        assert_eq!(built(&chosen, 0.88).len(), 2 * 2 * 48, "a double ring round each of its two guards");
        assert!(built(&frame, 0.88).is_empty(), "and none while nothing is chosen");
        stage.selected = Some("in/open".to_string());
        assert!(built(&seen(&mut stage, eye, middle), 0.88).is_empty(), "a store with no guard has no such ring");
    }

    /// Two networks side by side with a host in each, and one link of a kind drawn this way
    /// from the first host to the second.
    fn joined(line: diorama_model::Line, view: View) -> (Stage, Frame) {
        use diorama_model::Relation;
        let mut stage = Stage::new();
        stage.world.apply_all([
            Delta::Kind(
                Kind::new("network").shape(Shape::Dome).arrange(Arrange::Pack).size(12.0, 0.5, 12.0).open_at(1e-4),
            ),
            Delta::Kind(Kind::new("host").size(1.2, 1.0, 1.2)),
            Delta::Kind(Kind::new("joins").line(line).color(0x59E699)),
        ]);
        for key in ["a", "b"] {
            stage.world.apply(Delta::Put(Entity::new(key, "network")));
            stage.world.apply(Delta::Put(Entity::new(format!("{key}/h"), "host").inside(key)));
        }
        stage.world.apply(Delta::Link(Relation::new("a/h", "b/h", "joins")));
        stage.look(view);
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        let (low, high) = (stage.place("a").unwrap().0, stage.place("b").unwrap().0);
        let middle = (low + high) / 2.0;
        let frame = seen(&mut stage, middle + Vec3::new(0.0, 0.7, 0.7) * 60.0, middle);
        (stage, frame)
    }

    /// The pieces of wall in a frame, and how far each stands from the middle of a thing.
    fn walled(stage: &Stage, frame: &Frame, key: &str) -> Vec<f32> {
        let middle = stage.place(key).unwrap().0;
        let flat = |at: [f32; 3]| Vec3::new(at[0] - middle.x, 0.0, at[2] - middle.z).length();
        frame.lines.iter().filter(|line| (line.color[3] - WALL).abs() < 1e-4).map(|line| flat(line.start)).collect()
    }

    #[test]
    fn in_the_country_a_tunnel_is_a_wall_with_a_gate_round_the_network_it_leads_into() {
        use diorama_model::Line as How;
        let (stage, frame) = joined(How::Tunnel, View::Country);
        let rim = stage.layout.get("b").unwrap();
        let reach = rim.radius() * (1.0 - rim.shape.fit().unwrap().shore);
        let pieces = walled(&stage, &frame, "b");
        assert!(pieces.len() > 40, "a wall is rails, posts and a gate: {}", pieces.len());
        assert!(pieces.iter().all(|far| (far - reach).abs() < 0.02 * reach), "all of it on the rim of the network");
        // It stands on the side the tunnel comes from, and no further round than a third of the rim.
        let (here, there) = (stage.place("b").unwrap().0, stage.place("a").unwrap().0);
        let toward = (there - here).normalize();
        let wall = frame.lines.iter().filter(|line| (line.color[3] - WALL).abs() < 1e-4);
        let faces = |line: &Line| (Vec3::from(line.start) - here).normalize().dot(toward);
        assert!(wall.clone().all(|line| faces(line) > 0.5), "on the side the tunnel comes from");
        let tallest = wall.map(|line| line.end[1].max(line.start[1])).fold(0.0, f32::max);
        assert!(tallest > 1.3 * (0.11 * reach).clamp(1.4, 7.0), "and its gate stands taller than the wall");

        let (city, plain) = joined(How::Tunnel, View::City);
        assert!(walled(&city, &plain, "b").is_empty(), "in the city a tunnel is a tunnel and nothing more");
        let (stage, both) = joined(How::Pipe, View::Country);
        let near = |key: &str| {
            let rim = stage.layout.get(key).unwrap();
            let reach = rim.radius() * (1.0 - rim.shape.fit().unwrap().shore);
            walled(&stage, &both, key).iter().filter(|far| (**far - reach).abs() < 0.02 * reach).count()
        };
        assert!(near("a") > 40 && near("b") > 40, "a pipe joins two networks as equals: both are walled");
        let (stage, quiet) = joined(How::Cable, View::Country);
        assert!(walled(&stage, &quiet, "b").is_empty(), "a cable is no connection between networks");
    }

    #[test]
    fn a_link_a_check_fails_on_is_drawn_broken_with_a_cross_where_it_does_not_arrive() {
        use diorama_model::{Check, Line as How, Relation, Rung};
        let mut stage = Stage::new();
        stage.world.apply_all([
            Delta::Kind(
                Kind::new("island").shape(Shape::Isle).arrange(Arrange::Pack).size(6.0, 0.4, 6.0).open_at(1e-4),
            ),
            Delta::Kind(Kind::new("host").size(1.2, 1.0, 1.2)),
            Delta::Kind(Kind::new("calls").line(How::Cable)),
        ]);
        stage.world.apply(Delta::Put(Entity::new("in", "island")));
        for key in ["in/a", "in/b"] {
            stage.world.apply(Delta::Put(Entity::new(key, "host").inside("in")));
        }
        let link = Relation::new("in/a", "in/b", "calls");
        stage.world.apply(Delta::Check(Check::new(&link, Rung::Declared, true)));
        stage.update(1.0, Vec3::new(0.0, 500.0, 500.0));
        let (middle, reach) = stage.place("in").unwrap();
        let eye = middle + Vec3::new(0.0, 0.7, 0.7) * reach * 4.0;
        let severed = |frame: &Frame| frame.lines.iter().filter(|line| (line.color[3] - SEVERED).abs() < 1e-4).count();
        assert_eq!(severed(&seen(&mut stage, eye, middle)), 0, "a link that holds is drawn as it always was");

        stage.world.apply(Delta::Check(Check::new(&link, Rung::Seen, false).says("connection refused")));
        let frame = seen(&mut stage, eye, middle);
        let broken: Vec<&Line> = frame.lines.iter().filter(|line| (line.color[3] - SEVERED).abs() < 1e-4).collect();
        assert!(broken.len() > 4, "the link in dashes, and a cross: {}", broken.len());
        assert!(broken.iter().all(|piece| piece.speed == 0.0), "nothing moves along it");
        let far = stage.place("in/b").unwrap().0;
        let strokes = broken.iter().filter(|piece| piece.dash == 0.0).count();
        assert_eq!(strokes, 2, "the two strokes of the cross are not dashed");
        let cross =
            broken.iter().filter(|piece| piece.dash == 0.0).all(|piece| Vec3::from(piece.start).distance(far) < 2.0);
        assert!(cross, "and it stands at the end the link does not arrive at");
        stage.edges = Edges::Hidden;
        assert_eq!(severed(&seen(&mut stage, eye, middle)), 0, "with links hidden a broken one is hidden too");
    }

    #[test]
    fn a_number_that_changes_is_shown_and_the_world_is_not_laid_out_again() {
        let mut stage = Stage::new();
        stage.world.apply(Delta::Kind(Kind::new("host").size(1.2, 1.0, 1.2)));
        for at in 0..40 {
            stage.world.apply(Delta::Put(Entity::new(format!("h{at:02}"), "host").load(0.1)));
        }
        let eye = Vec3::new(0.0, 60.0, 60.0);
        stage.update(1.0, eye);
        let (laid, stood) = (stage.laid(), stage.place("h07").unwrap().0);
        assert_eq!(laid, 1);
        // A thousand changes of a load and of a count, with time passing between them.
        for round in 0..1000 {
            let thing = Entity::new(format!("h{:02}", round % 40), "host").load(round as f32 / 1000.0);
            stage.world.apply(Delta::Put(thing.attr("times", round.to_string())));
            stage.update(0.1, eye);
        }
        assert_eq!(stage.laid(), laid, "a thousand numbers changed and nothing was laid out again");
        assert_eq!(stage.place("h07").unwrap().0, stood, "nothing moved");
        let shown = stage.layout.get("h39").unwrap().load;
        assert_eq!(shown, Some(0.999), "and what is drawn of the number is the number");
        assert_eq!(stage.world.revision(), stage.layout.revision(), "the map is as new as the world");
        // A status is not a number: it is how a thing stands.
        stage.world.apply(Delta::Put(Entity::new("h07", "host").status(Status::Error)));
        stage.update(0.1, eye);
        assert_eq!(stage.laid(), laid + 1, "a change of status lays the world out again");
    }
}
