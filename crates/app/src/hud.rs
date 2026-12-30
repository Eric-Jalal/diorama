use crate::feeds::Feeds;
use crate::stage::{Stage, tint};
use diorama_model::{Detail, FAULT, FRAME, Key, Section, SourceState, Status, Tally, clock, utc};
use diorama_render::{Painter, hex};

use std::collections::HashSet;

const SHOWN: usize = 12;

/// The ground of every panel. It is solid: text is read over a ground that does not change.
const GROUND: u32 = 0x161A21;
/// How much light a row gains while the pointer is over it.
const HOVER: f32 = 0.03;
/// The inks a panel is written in, from the strongest to the faintest: a name; what is said;
/// longer text; the name of a value; and what stands aside, heads and kinds.
const BRIGHT: u32 = 0xFFFFFF;
const PLAIN: u32 = 0xECEEF2;
const SOFT: u32 = 0xB9C0CC;
const QUIET: u32 = 0x9BA3B0;
const FAINT: u32 = 0x7F8897;
/// The inks that say something by their colour: the program's own mark, a source that is
/// live, coming or failed, a count of the unwell, of findings about how the world is built,
/// and of what is pressed.
const OWN: u32 = 0xDDFD02;
const LIVE: u32 = 0x38D39F;
const COMING: u32 = 0x4DA3FF;
const FAILED: u32 = 0xFF4433;
const UNWELL: u32 = 0xFFB020;
const FINDING: u32 = 0x5CEBDF;
const PRESSED: u32 = 0xFF8A1F;
const FOUND: usize = 8;

enum Row {
    Gap,
    Kind(String),
    Name(String),
    State(Status, String),
    /// The head of a part of the card that folds: its name, what is written, and whether it
    /// is folded now.
    Part(String, String, bool),
    /// The last row of a list that is longer than is shown, or that is shown whole: a press on
    /// it unfolds the list, or folds it again. It carries the part's name and what is written.
    More(String, String),
    Pair(String, String),
    Link(String, String, Key, Status),
    Text(String),
}

pub struct Pointer {
    pub screen: [f32; 2],
    pub scale: f32,
    pub cursor: [f32; 2],
}

#[derive(Default)]
pub struct Hud {
    pub search: Option<String>,
    pub detail: Option<(Key, Detail)>,
    pub first: Option<Key>,
    scroll: f32,
    zones: Vec<([f32; 4], Key)>,
    /// Where a press folds or unfolds something, and what.
    folds: Vec<([f32; 4], Fold)>,
    /// The parts of the card that are folded away, by name, and the lists that are shown whole.
    folded: HashSet<String>,
    whole: HashSet<String>,
    panels: Vec<[f32; 4]>,
    tally: (u64, usize, usize, usize),
    /// How many faults there are in the world the tally was taken of.
    faults: usize,
}

/// What a press on the card may fold: a whole part, or the tail of a long list.
#[derive(Clone, Debug, PartialEq)]
enum Fold {
    Part(String),
    List(String),
}

/// The counts of a tally step by step: of all that was counted, and of what is chosen. What
/// is chosen has its own counts if it is one of the things found (a fault: the times it was
/// seen); else it has the counts of all it holds (a namespace: the lines of its pods).
pub fn counts(tally: &Tally, stage: &Stage) -> (Vec<u64>, Vec<u64>) {
    let steps = tally.len();
    let (mut all, mut chosen) = (vec![0u64; steps], vec![0u64; steps]);
    let selected = stage.selected.as_deref();
    let found = |key: &str| tally.found.iter().find(|(found, _)| found == key);
    for (key, series) in &tally.of {
        let within = selected
            .is_some_and(|selected| key == selected || stage.world.ancestors(key).any(|above| above.key == selected));
        for (step, count) in series.iter().take(steps).enumerate() {
            all[step] += u64::from(*count);
            chosen[step] += u64::from(*count) * u64::from(within);
        }
    }
    if let Some((_, series)) = selected.and_then(found) {
        chosen = series.iter().take(steps).map(|count| u64::from(*count)).collect();
        chosen.resize(steps, 0);
    }
    (all, chosen)
}

/// The stretch of time a step back or on from the one a tally shows, half its length at a
/// time, or the one that ends now: from when, and to when if it stands still. A step on
/// that would pass now is the stretch that ends now, and moves on with it.
pub fn moved(tally: &Tally, way: i8, now: i64) -> (i64, Option<i64>) {
    let (from, to) = tally.stretch;
    let span = to.saturating_sub(from).max(1000);
    let by = i64::from(way).saturating_mul(span / 2);
    let (from, to) = (from.saturating_add(by), to.saturating_add(by));
    match way <= 0 || to < now {
        true if way != 0 => (from, Some(to)),
        _ => (now.saturating_sub(span), None),
    }
}

fn ink(color: u32, alpha: f32) -> [f32; 4] {
    let [red, green, blue] = hex(color);
    [red, green, blue, alpha]
}

fn inside(area: [f32; 4], point: [f32; 2]) -> bool {
    point[0] >= area[0] && point[1] >= area[1] && point[0] < area[0] + area[2] && point[1] < area[1] + area[3]
}

pub fn wrap(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(8);
    let mut lines = Vec::new();
    for line in text.lines() {
        let mut rest: Vec<char> = line.chars().collect();
        while rest.len() > columns {
            let gap = rest[..=columns].iter().rposition(|&letter| letter == ' ').filter(|&gap| gap > columns / 2);
            let (cut, skip) = gap.map_or((columns, 0), |gap| (gap, 1));
            lines.push(rest[..cut].iter().collect());
            rest.drain(..cut + skip);
        }
        lines.push(rest.into_iter().collect());
    }
    lines
}

pub fn fit(text: &str, columns: usize) -> String {
    if text.chars().count() <= columns {
        return text.to_string();
    }
    let mut short: String = text.chars().take(columns.saturating_sub(1)).collect();
    short.push('…');
    short
}

fn label(columns: usize) -> usize {
    17.min(columns / 2)
}

fn pairs(name: &str, value: &str, columns: usize) -> Vec<Row> {
    let lines = wrap(value, columns.saturating_sub(label(columns)));
    let named = |(at, line): (usize, String)| Row::Pair(if at == 0 { name.to_string() } else { String::new() }, line);
    lines.into_iter().enumerate().map(named).collect()
}

fn dot(status: Status) -> [f32; 4] {
    match tint(status) {
        Some([red, green, blue]) => [red, green, blue, 1.0],
        None if status == Status::Ok => ink(LIVE, 1.0),
        None => ink(FAINT, 1.0),
    }
}

impl Hud {
    pub fn covers(&self, point: [f32; 2]) -> bool {
        self.panels.iter().any(|&panel| inside(panel, point))
    }

    pub fn click(&self, point: [f32; 2]) -> Option<Key> {
        self.zones.iter().find(|(zone, _)| inside(*zone, point)).map(|(_, key)| key.clone())
    }

    /// Folds or unfolds what lies under a press, if anything there folds. A part of the card
    /// folds away under its head; a long list unfolds to its whole length and back. What is
    /// folded stays so for the next thing that is chosen: one who does not want the links of
    /// one thing does not want them of the next.
    pub fn fold(&mut self, point: [f32; 2]) -> bool {
        let Some((_, fold)) = self.folds.iter().find(|(zone, _)| inside(*zone, point)).cloned() else {
            return false;
        };
        let (set, name) = match fold {
            Fold::Part(name) => (&mut self.folded, name),
            Fold::List(name) => (&mut self.whole, name),
        };
        if !set.remove(&name) {
            set.insert(name);
        }
        true
    }

    /// Folds a part of the card by the name on its head, written in any case.
    pub fn fold_part(&mut self, name: &str) {
        self.folded.insert(name.to_uppercase());
    }

    pub fn wheel(&mut self, down: f32) {
        self.scroll = (self.scroll + down).max(0.0);
    }

    pub fn forget(&mut self) {
        self.detail = None;
        self.scroll = 0.0;
    }

    pub fn paint(&mut self, painter: &mut Painter, stage: &Stage, feeds: &Feeds, pointer: &Pointer, note: &str) {
        self.zones.clear();
        self.folds.clear();
        self.panels.clear();
        self.first = None;
        let unit = pointer.scale;
        let (margin, pad) = (14.0 * unit, 16.0 * unit);
        let step = (painter.font.line * 1.12).round();
        let [wide, tall] = pointer.screen;

        let title = self.title(painter, stage, feeds, [margin, margin], pad, step);
        painter.text(margin, tall - margin - step, note, 0.85, ink(FAINT, 1.0));
        self.strips(painter, stage, feeds, pointer, tall - margin - step * 1.6, pad, step);

        let mut room = wide;
        if let Some(key) = stage.selected.clone() {
            let width = (46.0 * painter.font.advance + 2.0 * pad).min(wide * 0.46);
            // The title grows with what it has to count; where it would run under the card, the
            // card starts below it.
            let left = wide - width - margin;
            let top = if title[0] + title[2] > left - margin { title[1] + title[3] + margin / 2.0 } else { margin };
            let area = [left, top, width, tall - top - margin];
            room = area[0];
            self.card(painter, stage, pointer, &key, area, pad, step);
        }
        if let Some(query) = self.search.clone() {
            self.finder(painter, stage, pointer, &query, step, room);
        }
    }

    /// Paints the counts through time that sources told, each as a strip of bars over the
    /// note at the foot of the screen: a bar for every step of the stretch, as high as there
    /// was much in it, and over it in the program's own colour what of that is the chosen
    /// thing's. Under the pointer a bar says when it was and how much.
    #[allow(clippy::too_many_arguments)]
    fn strips(
        &mut self,
        painter: &mut Painter,
        stage: &Stage,
        feeds: &Feeds,
        pointer: &Pointer,
        foot: f32,
        pad: f32,
        step: f32,
    ) {
        let unit = pointer.scale;
        let wide = pointer.screen[0];
        let (high, small) = (step * 2.2, 0.82);
        let mut foot = foot;
        for (source, tally) in feeds.tallies.iter().filter(|(_, tally)| !tally.is_empty()).take(2) {
            let steps = tally.len();
            let bar = ((wide * 0.42 - 2.0 * pad) / steps as f32).clamp(2.0 * unit, 8.0 * unit).floor();
            let (inner, tall) = (bar * steps as f32, pad + step * 2.0 + high);
            let area = [14.0 * unit, foot - tall, inner + 2.0 * pad, tall];
            painter.rect(area, 12.0 * unit, ink(GROUND, 1.0));
            self.panels.push(area);
            let (x, top) = (area[0] + pad, area[1] + pad / 2.0);
            let base = top + step + high;
            let (all, chosen) = counts(tally, stage);
            let most = all.iter().copied().max().unwrap_or(0).max(1) as f32;
            // The bar under the pointer, if it is over the bars.
            let over = [x, top + step, inner, high + step * 0.3];
            let under = inside(over, pointer.cursor).then(|| (((pointer.cursor[0] - x) / bar) as usize).min(steps - 1));
            let columns = (inner / (painter.font.advance * small)) as usize;
            let head = match under {
                Some(at) => {
                    let begins = tally.from.saturating_add(tally.step.saturating_mul(at as i64));
                    let of_chosen = if stage.selected.is_some() {
                        format!(", {} of what is chosen", chosen[at])
                    } else {
                        String::new()
                    };
                    format!("{} to {}: {}{of_chosen}", clock(begins), clock(begins.saturating_add(tally.step)), all[at])
                }
                None => format!("{source} · {} · {}", tally.what, tally.note),
            };
            painter.text(x, top, &fit(&head, columns), small, ink(if under.is_some() { PLAIN } else { QUIET }, 1.0));
            for at in 0..steps {
                let height = |count: u64| match count {
                    0 => 0.0,
                    count => (count as f32 / most * high).max(1.5 * unit).round(),
                };
                let (whole, own) = (height(all[at]), height(chosen[at].min(all[at].max(chosen[at]))));
                let left = x + bar * at as f32;
                let width = (bar - unit).max(unit);
                if under == Some(at) {
                    painter.rect([left, top + step, width, high], 0.0, ink(BRIGHT, HOVER * 2.0));
                }
                painter.rect([left, base - whole, width, whole], 0.0, ink(UNWELL, 0.55));
                painter.rect([left, base - own.min(high), width, own.min(high)], 0.0, ink(OWN, 1.0));
            }
            painter.rect([x, base, inner, unit], 0.0, ink(FAINT, 0.5));
            // When the stretch begins and ends: the day once, then the time of day.
            let (begins, ends) = tally.stretch;
            let ends = format!("{} UTC{}", clock(ends), if tally.follows { " · now" } else { "" });
            painter.text(x, base + step * 0.2, &utc(begins)[..16], small, ink(FAINT, 1.0));
            let right = x + inner - painter.font.width(&ends, small);
            painter.text(right, base + step * 0.2, &ends, small, ink(FAINT, 1.0));
            // The keys that move through time, said where the time is.
            let keys = "[ earlier · later ] · \\ now";
            let middle = x + (inner - painter.font.width(keys, small)) / 2.0;
            if middle > x + painter.font.width(&utc(begins)[..16], small) + pad {
                painter.text(middle, base + step * 0.2, keys, small, ink(FAINT, 1.0));
            }
            foot = area[1] - 6.0 * unit;
        }
    }

    /// Paints the title and says where it lies.
    fn title(
        &mut self,
        painter: &mut Painter,
        stage: &Stage,
        feeds: &Feeds,
        at: [f32; 2],
        pad: f32,
        step: f32,
    ) -> [f32; 4] {
        // What is counted here changes only with the shape of the world: a status, a thing, a link.
        if self.tally.0 != stage.world.shape() || stage.world.shape() == 0 {
            // A fault and its calls are counted as faults, not among the things that fail.
            let thing = |entity: &&diorama_model::Entity| entity.kind != FAULT && entity.kind != FRAME;
            let count = |status| stage.world.entities().filter(thing).filter(|entity| entity.status == status).count();
            self.tally = (stage.world.shape(), count(Status::Error), count(Status::Warn), stage.stray());
            self.faults = stage.world.entities().filter(|entity| entity.kind == FAULT).count();
        }
        let told = |state: &SourceState| match state {
            SourceState::Connecting => ("connecting".to_string(), ink(COMING, 1.0)),
            SourceState::Live => ("live".to_string(), ink(LIVE, 1.0)),
            SourceState::Failed { reason } => (fit(reason, 60), ink(FAILED, 1.0)),
        };
        let mut parts: Vec<(String, [f32; 4])> = vec![("diorama".into(), ink(OWN, 1.0))];
        parts.push((format!(" {}", stage.view().name()), ink(QUIET, 1.0)));
        let named: usize = feeds.states.iter().map(|(name, _)| name.chars().count() + 12).sum();
        if named > 46 {
            let worst = |state: &&(String, SourceState)| match state.1 {
                SourceState::Failed { .. } => 0,
                SourceState::Connecting => 1,
                SourceState::Live => 2,
            };
            let (word, color) =
                feeds.states.iter().min_by_key(worst).map_or(("".into(), [0.0; 4]), |found| told(&found.1));
            parts.push((format!("   {} sources ", feeds.states.len()), ink(PLAIN, 1.0)));
            parts.push((format!("● {word}"), color));
        } else {
            for (name, state) in &feeds.states {
                let (word, color) = told(state);
                parts.push((format!("   {name} "), ink(PLAIN, 1.0)));
                parts.push((format!("● {word}"), color));
            }
        }
        parts.push((format!("   {} things", stage.world.len()), ink(QUIET, 1.0)));
        if self.tally.1 > 0 {
            parts.push((format!("   {} failing", self.tally.1), ink(FAILED, 1.0)));
        }
        let severed = stage.world.broken().count();
        if severed > 0 {
            let what = if severed == 1 { "broken link" } else { "broken links" };
            parts.push((format!("   {severed} {what}"), ink(FAILED, 1.0)));
        }
        if self.faults > 0 {
            let what = if self.faults == 1 { "fault" } else { "faults" };
            parts.push((format!("   {} {what}", self.faults), ink(FAILED, 1.0)));
        }
        // Faults read out of the logs of things that are not in the world have nowhere to
        // stand: they are not drawn, and it is said that they are there.
        let waiting = stage.world.waiting();
        if waiting > 0 {
            let what = if waiting == 1 { "fault" } else { "faults" };
            parts.push((format!("   {waiting} {what} of what is not here"), ink(QUIET, 1.0)));
        }
        if self.tally.2 > 0 {
            parts.push((format!("   {} unwell", self.tally.2), ink(UNWELL, 1.0)));
        }
        if self.tally.3 > 0 {
            let what = if self.tally.3 == 1 { "stray link" } else { "stray links" };
            parts.push((format!("   {} {what}", self.tally.3), ink(FINDING, 1.0)));
        }
        let singles = stage.singles().len();
        if singles > 0 {
            let what = if singles == 1 { "single point" } else { "single points" };
            parts.push((format!("   {singles} {what}"), ink(FINDING, 1.0)));
        }
        let doors = stage.ways_in().len();
        if doors > 0 {
            let what = if doors == 1 { "way in" } else { "ways in" };
            parts.push((format!("   {doors} {what}"), ink(FINDING, 1.0)));
        }
        let pressed = stage.pressed();
        if pressed > 0 {
            parts.push((format!("   {pressed} pressed"), ink(PRESSED, 1.0)));
        }
        let length: f32 = parts.iter().map(|(text, _)| painter.font.width(text, 1.0)).sum();
        let area = [at[0], at[1], length + 2.0 * pad, step + pad];
        painter.rect(area, area[3] / 2.0, ink(GROUND, 1.0));
        self.panels.push(area);
        let mut x = at[0] + pad;
        for (text, color) in parts {
            x = painter.text(x, at[1] + pad / 2.0, &text, 1.0, color);
        }
        area
    }

    #[allow(clippy::too_many_arguments)]
    fn finder(&mut self, painter: &mut Painter, stage: &Stage, pointer: &Pointer, query: &str, step: f32, room: f32) {
        let unit = pointer.scale;
        let pad = 14.0 * unit;
        let columns = (((room - 4.0 * pad) / painter.font.advance) as usize).clamp(30, 56);
        let width = columns as f32 * painter.font.advance + 2.0 * pad;
        let found = stage.world.search(query, FOUND);
        let area = [((room - width) / 2.0).max(pad), 70.0 * unit, width, pad * 2.0 + step * (1 + found.len()) as f32];
        painter.rect(area, 14.0 * unit, ink(GROUND, 1.0));
        self.panels.push(area);
        let (x, mut y) = (area[0] + pad, area[1] + pad);
        let end = painter.text(x, y, "/ ", 1.0, ink(OWN, 1.0));
        let end = painter.text(end, y, query, 1.0, ink(PLAIN, 1.0));
        painter.rect([end + 2.0 * unit, y + step * 0.12, 2.0 * unit, step * 0.76], 0.0, ink(OWN, 1.0));
        self.first = found.first().map(|entity| entity.key.clone());
        for entity in found {
            y += step;
            let zone = [area[0] + pad / 2.0, y, area[2] - pad, step];
            if inside(zone, pointer.cursor) {
                painter.rect(zone, 6.0 * unit, ink(BRIGHT, HOVER));
            }
            let home = stage.world.parent(&entity.key).map_or(String::new(), |parent| format!(" · {}", parent.label()));
            let aside = fit(&format!("{}{home}", stage.world.title(&entity.kind).to_lowercase()), 22);
            painter.text(x, y, "●", 1.0, dot(entity.status));
            painter.text(x + 2.0 * painter.font.advance, y, &fit(entity.label(), columns - 27), 1.0, ink(PLAIN, 1.0));
            let right = area[0] + area[2] - pad - painter.font.width(&aside, 1.0);
            painter.text(right, y, &aside, 1.0, ink(FAINT, 1.0));
            self.zones.push((zone, entity.key.clone()));
        }
    }

    fn rows(&self, stage: &Stage, key: &str, columns: usize) -> Vec<Row> {
        let Some(entity) = stage.world.get(key) else {
            return Vec::new();
        };
        let mut rows = vec![Row::Kind(stage.world.title(&entity.kind).to_uppercase())];
        rows.extend(wrap(entity.label(), (columns as f32 / 1.3) as usize).into_iter().map(Row::Name));
        let load = entity.load.map_or(String::new(), |load| format!("   load {:.0}%", load * 100.0));
        rows.push(Row::State(entity.status, format!("{}{load}", entity.status.word())));

        let link = |other: &diorama_model::Entity, lead: &str| {
            let kind = stage.world.title(&other.kind).to_lowercase();
            Row::Link(format!("{lead}{}", other.label()), kind, other.key.clone(), other.status)
        };
        // A part of the card: a head that folds it, and under it its rows. A list longer than
        // `SHOWN` shows that many and a row that unfolds the rest.
        let part = |rows: &mut Vec<Row>, name: &str, count: Option<usize>, body: Vec<Row>, list: bool| {
            if body.is_empty() {
                return;
            }
            let folded = self.folded.contains(name);
            let title = count.map_or(name.to_string(), |count| format!("{name} · {count}"));
            rows.extend([Row::Gap, Row::Part(name.to_string(), title, folded)]);
            if folded {
                return;
            }
            let total = body.len();
            match (list && total > SHOWN, self.whole.contains(name)) {
                (true, false) => {
                    rows.extend(body.into_iter().take(SHOWN));
                    rows.push(Row::More(name.to_string(), format!("… {} more", total - SHOWN)));
                }
                (true, true) => {
                    rows.extend(body);
                    rows.push(Row::More(name.to_string(), "… fewer".to_string()));
                }
                (false, _) => rows.extend(body),
            }
        };
        let above: Vec<Row> = stage.world.ancestors(key).map(|parent| link(parent, "")).collect();
        part(&mut rows, "IN", None, above, false);
        let said: Vec<Row> = entity.attrs.iter().flat_map(|(name, value)| pairs(name, value, columns)).collect();
        part(&mut rows, "ATTRIBUTES", None, said, false);
        let mut held: Vec<Row> = stage.world.children(key).map(|child| link(child, "")).collect();
        if entity.kind == FAULT {
            // A stack is read from the call that threw down to the one that began it.
            held.reverse();
            part(&mut rows, "STACK", Some(held.len()), held, true);
        } else {
            part(&mut rows, "INSIDE", Some(held.len()), held, true);
            // Every fault under it, however deep: what was thrown, where, and in which thing.
            let mut found: Vec<&diorama_model::Entity> = Vec::new();
            let mut pending: Vec<&diorama_model::Entity> = stage.world.children(key).collect();
            while let Some(under) = pending.pop() {
                match under.kind == FAULT {
                    true => found.push(under),
                    false => pending.extend(stage.world.children(&under.key)),
                }
            }
            found.sort_by(|one, other| one.key.cmp(&other.key));
            let told = |fault: &&diorama_model::Entity| {
                let spot = fault.attrs.get("at").and_then(|at| at.split(" in ").next()).unwrap_or("");
                let holder = stage.world.parent(&fault.key).map_or("", |holder| holder.label());
                Row::Link(format!("{} · {spot}", fault.label()), holder.to_string(), fault.key.clone(), fault.status)
            };
            let faults: Vec<Row> = found.iter().map(told).collect();
            part(&mut rows, "FAULTS", Some(faults.len()), faults, true);
        }
        let linked: Vec<Row> = stage
            .world
            .relations_of(key)
            .filter_map(|relation| {
                let other = stage.world.get(relation.other(key))?;
                Some(link(other, if relation.from == key { "→ " } else { "← " }))
            })
            .collect();
        part(&mut rows, "LINKS", Some(linked.len()), linked, true);
        // What is known of each link that was checked: how it stands, and under it the rungs
        // that were climbed, each with what was read. A rung that fails says where that is from.
        let mut proofs: Vec<Row> = Vec::new();
        let mut proved = 0;
        // The links of the thing itself, and of what it holds: a rack is called through the
        // service that stands over it.
        let own = std::iter::once(key.to_string()).chain(stage.world.children(key).map(|child| child.key.clone()));
        for end in own {
            for relation in stage.world.relations_of(&end) {
                let (checks, Some(other)) = (stage.world.checks(relation), stage.world.get(relation.other(&end)))
                else {
                    continue;
                };
                if checks.is_empty() {
                    continue;
                }
                proved += 1;
                let stands = stage.world.standing(relation);
                let lead = if relation.from == end { "→ " } else { "← " };
                let sign =
                    if matches!(stands, diorama_model::Standing::Broken(_)) { Status::Error } else { Status::Ok };
                proofs.push(Row::Link(
                    format!("{lead}{}", other.label()),
                    stands.word().to_string(),
                    other.key.clone(),
                    sign,
                ));
                for check in checks {
                    let mark = if check.ok { "ok" } else { "NO" };
                    let line = format!("{mark} {}: {}", check.rung.word(), check.says);
                    let room = columns.saturating_sub(3);
                    proofs.extend(wrap(&line, room).into_iter().map(|text| Row::Text(format!("   {text}"))));
                    if !check.ok && !check.by.is_empty() {
                        let from = format!("from {}", check.by);
                        let room = columns.saturating_sub(6);
                        proofs.extend(wrap(&from, room).into_iter().map(|text| Row::Text(format!("      {text}"))));
                    }
                }
            }
        }
        part(&mut rows, "CONNECTIONS", Some(proved), proofs, true);
        // A fault and its calls are not part of how a world is built: nothing is said of the way
        // in to them or of what guards them.
        let built = entity.kind != FAULT && entity.kind != FRAME;
        if let Some((steps, way)) = stage.reached(key).filter(|_| built) {
            // Every step but the thing itself: for a thing that is reached through what it
            // holds, that is the whole way, down to the one it holds.
            let steps_in: Vec<Row> = way
                .iter()
                .filter(|on| on.as_str() != key)
                .filter_map(|on| stage.world.get(on))
                .map(|on| link(on, "→ "))
                .collect();
            part(&mut rows, "FROM OUTSIDE", Some(steps as usize), steps_in, false);
        }
        let guards: Vec<Row> = match built {
            true => stage.guards(key).iter().filter_map(|on| stage.world.get(on)).map(|on| link(on, "")).collect(),
            false => Vec::new(),
        };
        if !guards.is_empty() {
            part(&mut rows, "GUARDED BY", Some(guards.len()), guards, false);
        } else if stage.keeps(key) && stage.reached(key).is_some() {
            // Of a store it is worth saying that nothing guards it.
            let none = vec![Row::Text("no one thing stands on every way in".to_string())];
            part(&mut rows, "GUARDED BY", Some(0), none, false);
        }
        let guarded: Vec<Row> =
            stage.guarded(key).iter().filter_map(|on| stage.world.get(on)).map(|on| link(on, "")).collect();
        part(&mut rows, "GUARDS", Some(guarded.len()), guarded, true);
        if let Some(single) = stage.single(key) {
            let lost: Vec<Row> =
                single.cut.iter().filter_map(|lost| stage.world.get(lost)).map(|lost| link(lost, "")).collect();
            part(&mut rows, "IF IT FAILS", Some(single.cut.len()), lost, true);
        }
        if let Some((_, detail)) = self.detail.as_ref().filter(|(owner, _)| owner == key) {
            for section in &detail.sections {
                match section {
                    Section::Fields { title, rows: pairs } => {
                        let body: Vec<Row> =
                            pairs.iter().flat_map(|(name, value)| self::pairs(name, value, columns)).collect();
                        part(&mut rows, &title.to_uppercase(), None, body, false);
                    }
                    Section::Text { title, body } => {
                        let body: Vec<Row> = wrap(body, columns).into_iter().map(Row::Text).collect();
                        part(&mut rows, &title.to_uppercase(), None, body, false);
                    }
                }
            }
        }
        rows
    }

    #[allow(clippy::too_many_arguments)]
    fn card(
        &mut self,
        painter: &mut Painter,
        stage: &Stage,
        pointer: &Pointer,
        key: &str,
        area: [f32; 4],
        pad: f32,
        step: f32,
    ) {
        let unit = pointer.scale;
        let advance = painter.font.advance;
        let columns = ((area[2] - 2.0 * pad) / advance) as usize;
        let rows = self.rows(stage, key, columns);
        painter.rect(area, 16.0 * unit, ink(GROUND, 1.0));
        self.panels.push(area);
        let view = [area[0], area[1] + pad, area[2], area[3] - 2.0 * pad];
        let height = |row: &Row| match row {
            Row::Name(_) => step * 1.4,
            Row::Gap => step * 0.7,
            _ => step,
        };
        let total: f32 = rows.iter().map(height).sum();
        self.scroll = self.scroll.min((total - view[3]).max(0.0));
        painter.clip(Some(view));
        let x = area[0] + pad;
        let mut y = view[1] - self.scroll;
        for row in &rows {
            let tall = height(row);
            if y + tall >= view[1] && y <= view[1] + view[3] {
                match row {
                    Row::Gap => {}
                    Row::Kind(text) => {
                        painter.text(x, y, text, 0.82, ink(FAINT, 1.0));
                    }
                    Row::Name(text) => {
                        painter.text(x, y, text, 1.3, ink(BRIGHT, 1.0));
                    }
                    Row::State(status, text) => {
                        let end = painter.text(x, y, "● ", 1.0, dot(*status));
                        painter.text(end, y, text, 1.0, ink(PLAIN, 1.0));
                    }
                    Row::Pair(name, value) => {
                        let label = label(columns);
                        painter.text(x, y, &fit(name, label - 1), 1.0, ink(QUIET, 1.0));
                        painter.text(x + label as f32 * advance, y, &fit(value, columns - label), 1.0, ink(PLAIN, 1.0));
                    }
                    Row::Link(text, aside, target, status) => {
                        let zone = [area[0] + pad / 2.0, y, area[2] - pad, step];
                        if inside(zone, pointer.cursor) && inside(view, pointer.cursor) {
                            painter.rect(zone, 6.0 * unit, ink(BRIGHT, HOVER));
                        }
                        let aside = fit(aside, 12);
                        painter.text(x, y, "●", 1.0, dot(*status));
                        let room = columns.saturating_sub(aside.chars().count() + 4);
                        painter.text(x + 2.0 * advance, y, &fit(text, room), 1.0, ink(PLAIN, 1.0));
                        let right = area[0] + area[2] - pad - painter.font.width(&aside, 1.0);
                        painter.text(right, y, &aside, 1.0, ink(FAINT, 1.0));
                        if inside(view, [zone[0], zone[1] + step / 2.0]) {
                            self.zones.push((zone, target.clone()));
                        }
                    }
                    Row::Text(text) => {
                        painter.text(x, y, text, 1.0, ink(SOFT, 1.0));
                    }
                    Row::Part(name, title, folded) => {
                        let zone = [area[0] + pad / 2.0, y, area[2] - pad, step];
                        let over = inside(zone, pointer.cursor) && inside(view, pointer.cursor);
                        let mark = if *folded { "+ " } else { "- " };
                        let end = painter.text(x, y, mark, 0.82, ink(QUIET, 1.0));
                        painter.text(end, y, title, 0.82, ink(if over { PLAIN } else { FAINT }, 1.0));
                        if inside(view, [zone[0], zone[1] + step / 2.0]) {
                            self.folds.push((zone, Fold::Part(name.clone())));
                        }
                    }
                    Row::More(name, text) => {
                        let zone = [area[0] + pad / 2.0, y, area[2] - pad, step];
                        let over = inside(zone, pointer.cursor) && inside(view, pointer.cursor);
                        if over {
                            painter.rect(zone, 6.0 * unit, ink(BRIGHT, HOVER));
                        }
                        painter.text(x, y, text, 1.0, ink(if over { PLAIN } else { QUIET }, 1.0));
                        if inside(view, [zone[0], zone[1] + step / 2.0]) {
                            self.folds.push((zone, Fold::List(name.clone())));
                        }
                    }
                }
            }
            y += tall;
        }
        painter.clip(None);
        if total > view[3] {
            let track = view[3] - 8.0 * unit;
            let thumb = (view[3] / total * track).max(24.0 * unit);
            let offset = self.scroll / (total - view[3]) * (track - thumb);
            let bar = [area[0] + area[2] - 7.0 * unit, view[1] + 4.0 * unit + offset, 3.0 * unit, thumb];
            painter.rect(bar, 1.5 * unit, ink(0xFFFFFF, 0.18));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_broken_and_short_text_is_kept() {
        assert_eq!(wrap("abcdefghij", 8), ["abcdefgh", "ij"]);
        assert_eq!(wrap("back-off restarting failed container", 20), ["back-off restarting", "failed container"]);
        assert_eq!(wrap("a verylongwordthatcannotbreak", 12), ["a verylongwo", "rdthatcannot", "break"]);
        assert_eq!(wrap("one\n\ntwo", 20), ["one", "", "two"]);
        assert_eq!(wrap("", 20).len(), 0);
        assert_eq!(fit("kube-system", 20), "kube-system");
        assert_eq!(fit("ingress-nginx-controller", 10), "ingress-n…");
        assert_eq!(fit("ingress", 0), "…");
    }

    #[test]
    fn a_point_is_inside_its_area_and_not_on_the_far_edge() {
        assert!(inside([10.0, 10.0, 5.0, 5.0], [10.0, 10.0]));
        assert!(inside([10.0, 10.0, 5.0, 5.0], [14.9, 14.9]));
        assert!(!inside([10.0, 10.0, 5.0, 5.0], [15.0, 12.0]));
        assert!(!inside([10.0, 10.0, 5.0, 5.0], [9.9, 12.0]));
    }

    /// A stage with one holder of twenty things, the first of which three others link to.
    fn crowded() -> Stage {
        use diorama_model::{Delta, Entity, Kind, Relation};
        let mut stage = Stage::new();
        stage.world.apply(Delta::Kind(Kind::new("holder").open_at(1e-4)));
        stage.world.apply(Delta::Put(Entity::new("all", "holder").attr("owner", "nobody")));
        for at in 0..20 {
            stage.world.apply(Delta::Put(Entity::new(format!("all/t{at:02}"), "thing").inside("all")));
        }
        for from in ["all/t01", "all/t02", "all/t03"] {
            stage.world.apply(Delta::Link(Relation::new(from, "all/t00", "uses")));
        }
        stage.update(1.0, glam::Vec3::new(0.0, 50.0, 50.0));
        stage
    }

    /// What the card of a thing says, row by row, as text.
    fn said(hud: &Hud, stage: &Stage, key: &str) -> Vec<String> {
        let text = |row: &Row| match row {
            Row::Gap => String::new(),
            Row::Kind(text) | Row::Name(text) | Row::Text(text) | Row::State(_, text) => text.clone(),
            Row::Part(_, title, folded) => format!("{} {title}", if *folded { "+" } else { "-" }),
            Row::More(_, text) => text.clone(),
            Row::Pair(name, value) => format!("{name}={value}"),
            Row::Link(text, ..) => text.clone(),
        };
        hud.rows(stage, key, 46).iter().map(text).filter(|row| !row.is_empty()).collect()
    }

    #[test]
    fn a_long_list_shows_its_first_and_unfolds_to_the_rest_and_back() {
        let stage = crowded();
        let mut hud = Hud::default();
        let rows = said(&hud, &stage, "all");
        assert!(rows.contains(&"- INSIDE · 20".to_string()), "{rows:?}");
        assert_eq!(rows.iter().filter(|row| row.starts_with('t')).count(), SHOWN, "the first twelve of twenty");
        assert_eq!(rows.last().map(String::as_str), Some("… 8 more"));

        hud.folds = vec![([0.0, 0.0, 10.0, 10.0], Fold::List("INSIDE".into()))];
        assert!(hud.fold([5.0, 5.0]), "a press on the last row unfolds the list");
        let whole = said(&hud, &stage, "all");
        assert_eq!(whole.iter().filter(|row| row.starts_with('t')).count(), 20);
        assert_eq!(whole.last().map(String::as_str), Some("… fewer"));
        hud.folds = vec![([0.0, 0.0, 10.0, 10.0], Fold::List("INSIDE".into()))];
        assert!(hud.fold([5.0, 5.0]) && said(&hud, &stage, "all").len() == rows.len(), "and another folds it again");
        assert!(!hud.fold([50.0, 50.0]), "a press elsewhere folds nothing");
    }

    #[test]
    fn a_part_of_the_card_folds_under_its_head_and_stays_folded_for_the_next_thing() {
        let stage = crowded();
        let mut hud = Hud::default();
        let open = said(&hud, &stage, "all");
        assert!(open.contains(&"- ATTRIBUTES".to_string()) && open.contains(&"owner=nobody".to_string()));
        hud.folds = vec![([0.0, 0.0, 10.0, 10.0], Fold::Part("INSIDE".into()))];
        assert!(hud.fold([1.0, 1.0]));
        let folded = said(&hud, &stage, "all");
        assert!(folded.contains(&"+ INSIDE · 20".to_string()), "the head stays, and says how much is under it");
        assert!(!folded.iter().any(|row| row.starts_with('t')), "the rows under it are gone");
        assert!(folded.contains(&"owner=nobody".to_string()), "the other parts are as they were");

        let first = said(&hud, &stage, "all/t00");
        assert!(first.contains(&"- LINKS · 3".to_string()) && first.contains(&"- IN".to_string()), "{first:?}");
        hud.folds = vec![([0.0, 0.0, 10.0, 10.0], Fold::Part("LINKS".into()))];
        hud.fold([1.0, 1.0]);
        assert!(said(&hud, &stage, "all/t00").contains(&"+ LINKS · 3".to_string()));
        assert!(
            said(&hud, &stage, "all").contains(&"+ INSIDE · 20".to_string()),
            "what was folded for one thing is folded for the next"
        );
        hud.forget();
        assert!(
            said(&hud, &stage, "all").contains(&"+ INSIDE · 20".to_string()),
            "and choosing another thing does not unfold it"
        );
        let mut named = Hud::default();
        named.fold_part("attributes");
        assert!(
            said(&named, &stage, "all").contains(&"+ ATTRIBUTES".to_string()),
            "a part folds by its name in any case"
        );
    }

    #[test]
    fn every_ink_can_be_read_on_a_panel() {
        use crate::vision::contrast;
        let ground = hex(GROUND);
        let inks = [BRIGHT, PLAIN, SOFT, QUIET, FAINT, OWN, LIVE, COMING, FAILED, UNWELL, FINDING, PRESSED];
        for ink in inks {
            let ratio = contrast(hex(ink), ground);
            assert!(ratio >= 4.5, "{ink:06X} on a panel is {ratio:.2} to one");
        }
        let faintest = inks.map(|ink| contrast(hex(ink), ground)).into_iter().fold(f32::MAX, f32::min);
        assert!((faintest - contrast(hex(FAINT), ground)).abs() < 1e-3, "the faint ink is the faintest");
        // Under the pointer a row is lighter; what is written there still holds three to one.
        let hovered = ground.map(|part| part * (1.0 - HOVER) + HOVER);
        for ink in inks {
            let ratio = contrast(hex(ink), hovered);
            assert!(ratio >= 3.0, "{ink:06X} on a row under the pointer is {ratio:.2} to one");
        }
        // What was measured before: the faint ink that was, and a panel white shows through.
        let was = contrast(hex(0x626A78), ground);
        assert!((3.1..3.3).contains(&was), "the faint ink that was: {was:.2}");
        let through = ground.map(|part| part * 0.94 + 0.06);
        let leaked = contrast(hex(0x626A78), through);
        assert!((1.5..1.7).contains(&leaked), "and with white showing through the panel: {leaked:.2}");
        assert!(contrast(hex(FAILED), through) < 3.0, "where red fell under three to one");
    }

    #[test]
    fn the_card_says_what_guards_a_thing_and_what_it_guards() {
        use diorama_model::{Arrange, Delta, Entity, Kind, Relation, Shape};
        let mut stage = Stage::new();
        stage.world.apply_all([
            Delta::Kind(Kind::new("internet").shape(Shape::Plaza).arrange(Arrange::Pack).open_at(1e-4)),
            Delta::Kind(Kind::new("store").shape(Shape::Drum)),
        ]);
        for (key, kind) in
            [("net", "internet"), ("front", "thing"), ("app", "thing"), ("db", "store"), ("open", "store")]
        {
            stage.world.apply(Delta::Put(Entity::new(key, kind)));
        }
        stage.world.apply(Delta::Put(Entity::new("net/people", "thing").inside("net")));
        for (from, to) in [("net/people", "front"), ("front", "app"), ("app", "db"), ("net/people", "open")] {
            stage.world.apply(Delta::Link(Relation::new(from, to, "calls")));
        }
        stage.update(1.0, glam::Vec3::new(0.0, 50.0, 50.0));
        let hud = Hud::default();
        let store = said(&hud, &stage, "db");
        assert!(store.contains(&"- FROM OUTSIDE · 3".to_string()), "{store:?}");
        let at = store.iter().position(|row| row == "- GUARDED BY · 2").expect("the store says what guards it");
        assert_eq!(store[at + 1..at + 3], ["front".to_string(), "app".to_string()], "the outermost first");
        let front = said(&hud, &stage, "front");
        let at = front.iter().position(|row| row == "- GUARDS · 1").expect("the front says what it guards");
        assert_eq!(front[at + 1], "db");
        assert!(!front.iter().any(|row| row.contains("GUARDED BY")), "nothing stands before the front");
        let open = said(&hud, &stage, "open");
        let at = open.iter().position(|row| row == "- GUARDED BY · 0").expect("a store says so when nothing guards it");
        assert_eq!(open[at + 1], "no one thing stands on every way in");
        assert!(
            !said(&hud, &stage, "net/people").iter().any(|row| row.contains("GUARD")),
            "what is outside has neither"
        );
    }

    #[test]
    fn a_fault_is_listed_under_what_holds_it_and_its_stack_is_read_from_the_throw_down() {
        use diorama_model::{Delta, Entity, fault_kinds, faults};
        let printed = "boom\njava.lang.IllegalStateException: no connection to the store\n\
\tat com.example.app.OrderService.reserve(OrderService.java:88)\n\
\tat com.example.app.OrderController.add(OrderController.java:41)\n\
\tat org.springframework.web.servlet.FrameworkServlet.service(FrameworkServlet.java:885)\n";
        let mut stage = Stage::new();
        stage.world.apply_all(fault_kinds().map(Delta::Kind));
        stage.world.apply(Delta::Put(Entity::new("rack", "thing")));
        stage.world.apply(Delta::Put(Entity::new("rack/pod", "thing").named("pod-1").inside("rack")));
        stage.world.apply_all(faults(printed).remove(0).deltas("rack/pod", "fault", None));
        stage.update(1.0, glam::Vec3::new(0.0, 50.0, 50.0));
        let hud = Hud::default();
        let rack = said(&hud, &stage, "rack");
        let at = rack.iter().position(|row| row == "- FAULTS · 1").expect("a fault two levels down is listed");
        assert_eq!(rack[at + 1], "IllegalStateException · OrderService.java:88", "what was thrown, and where");
        let fault = said(&hud, &stage, "rack/pod/fault");
        assert!(
            !fault.iter().any(|row| row.contains("GUARD") || row.contains("FROM OUTSIDE")),
            "a fault is not a place"
        );
        let at = fault.iter().position(|row| row == "- STACK · 3").expect("a fault lists its calls as a stack");
        assert_eq!(fault[at + 1], "com.example.app.OrderService.reserve", "the call that threw is read first");
        assert_eq!(fault[at + 3], "org.springframework.web.servlet.FrameworkServlet.service");
        assert!(!fault.iter().any(|row| row.contains("INSIDE") || row.contains("FAULTS")), "{fault:?}");
        assert!(fault.contains(&"message=no connection to the store".to_string()));
        let call = said(&hud, &stage, "rack/pod/fault/f02");
        assert!(
            call.contains(&"file=OrderService.java".to_string()) && call.contains(&"line=88".to_string()),
            "{call:?}"
        );
    }

    #[test]
    fn the_card_lists_what_is_known_of_each_link_rung_by_rung() {
        use diorama_model::{Check, Delta, Entity, Relation, Rung};
        let mut stage = Stage::new();
        for (key, name) in [("rack", "api"), ("rack/svc", "api"), ("db", "postgres")] {
            let thing = Entity::new(key, "thing").named(name);
            let thing = if key.contains('/') { thing.inside("rack") } else { thing };
            stage.world.apply(Delta::Put(thing));
        }
        let link = Relation::new("rack/svc", "db", "calls");
        let known = [
            Check::new(&link, Rung::Declared, true).by("ConfigMap shop/api, key DB_URL").says("postgres.data:5432"),
            Check::new(&link, Rung::Resolves, true).says("the name leads to a service with that port"),
            Check::new(&link, Rung::Served, false)
                .by("endpoints of data/postgres")
                .says("no endpoint is ready (0 of 1)"),
        ];
        stage.world.apply_all(known.map(Delta::Check));
        stage.update(1.0, glam::Vec3::new(0.0, 50.0, 50.0));
        let hud = Hud::default();
        for holder in ["rack/svc", "rack"] {
            let card = said(&hud, &stage, holder);
            let at =
                card.iter().position(|row| row == "- CONNECTIONS · 1").unwrap_or_else(|| panic!("{holder}: {card:?}"));
            assert_eq!(
                card[at + 1],
                "→ postgres",
                "{holder}: the link, and whether it is of the thing or of what it holds"
            );
            assert_eq!(card[at + 2], "   ok declared: postgres.data:5432");
            let failed = card.iter().position(|row| row == "   NO served: no endpoint is ready (0 of 1)");
            let failed = failed.expect("the rung that fails is listed");
            assert_eq!(card[failed + 1], "      from endpoints of data/postgres", "and says where that is from");
        }
        let other = said(&hud, &stage, "db");
        assert!(other.contains(&"← api".to_string()), "the far end lists it too, as coming in: {other:?}");
    }

    /// A count through a minute in six steps: two pods of a namespace, and a fault found in one.
    fn counted() -> Tally {
        Tally {
            what: "lines that may announce a fault".into(),
            from: 1_798_545_600_000,
            step: 10_000,
            steps: 6,
            of: vec![("shop/a".into(), vec![0, 4, 1, 0, 0, 2]), ("shop/b".into(), vec![3, 0, 0, 0, 0, 0])],
            found: vec![("shop/a/fault-0".into(), vec![0, 2, 1, 0, 0, 0])],
            stretch: (1_798_545_602_000, 1_798_545_657_000),
            ..Tally::default()
        }
    }

    #[test]
    fn the_strip_shows_all_that_was_counted_and_over_it_what_is_the_chosen_things() {
        use diorama_model::{Delta, Entity, fault_kinds};
        let mut stage = Stage::new();
        stage.world.apply_all(fault_kinds().map(Delta::Kind));
        stage.world.apply(Delta::Put(Entity::new("shop", "thing")));
        for pod in ["shop/a", "shop/b"] {
            stage.world.apply(Delta::Put(Entity::new(pod, "thing").inside("shop")));
        }
        stage.world.apply(Delta::Put(Entity::new("shop/a/fault-0", FAULT).inside("shop/a")));
        let tally = counted();
        let all = [3, 4, 1, 0, 0, 2];
        assert_eq!(counts(&tally, &stage), (all.to_vec(), vec![0; 6]), "with nothing chosen, all there is");
        // A pod has its own lines; what holds pods has theirs together.
        stage.selected = Some("shop/a".into());
        assert_eq!(counts(&tally, &stage).1, [0, 4, 1, 0, 0, 2]);
        stage.selected = Some("shop".into());
        assert_eq!(counts(&tally, &stage), (all.to_vec(), all.to_vec()));
        // A fault has the times it was seen, which are counts of another kind: they are shown
        // over the lines and not added to them.
        stage.selected = Some("shop/a/fault-0".into());
        assert_eq!(counts(&tally, &stage), (all.to_vec(), vec![0, 2, 1, 0, 0, 0]));
        stage.selected = Some("elsewhere".into());
        assert_eq!(counts(&tally, &stage).1, [0; 6]);
    }

    #[test]
    fn the_stretch_of_time_moves_by_half_its_length_and_ends_now_at_the_latest() {
        let tally = counted();
        let (from, to) = tally.stretch;
        let now = to + 3_600_000;
        // Back and on by half of the fifty-five seconds it is long, by the stretch itself and
        // not by the steps that cover it: moved there and back, it is where it was.
        assert_eq!(moved(&tally, -1, now), (from - 27_500, Some(to - 27_500)));
        assert_eq!(moved(&tally, 1, now), (from + 27_500, Some(to + 27_500)));
        // A step on that would pass now is the stretch that ends now, and moves on with it.
        assert_eq!(moved(&tally, 1, to + 10_000), (to + 10_000 - 55_000, None));
        assert_eq!(moved(&tally, 0, now), (now - 55_000, None), "and so is the stretch that is asked to end now");
        let following = Tally { follows: true, ..tally };
        assert_eq!(
            moved(&following, -1, now),
            (from - 27_500, Some(to - 27_500)),
            "going back, a stretch stops following"
        );
    }
}
