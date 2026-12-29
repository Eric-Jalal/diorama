use crate::feeds::Feeds;
use crate::stage::{Stage, tint};
use diorama_model::{Detail, Key, Section, SourceState, Status};
use diorama_render::{Painter, hex};

const SHOWN: usize = 12;
const FOUND: usize = 8;

enum Row {
    Gap,
    Kind(String),
    Name(String),
    State(Status, String),
    Head(String),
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
    panels: Vec<[f32; 4]>,
    tally: (u64, usize, usize, usize),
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
        None if status == Status::Ok => ink(0x38D39F, 1.0),
        None => ink(0x626A78, 1.0),
    }
}

impl Hud {
    pub fn covers(&self, point: [f32; 2]) -> bool {
        self.panels.iter().any(|&panel| inside(panel, point))
    }

    pub fn click(&self, point: [f32; 2]) -> Option<Key> {
        self.zones.iter().find(|(zone, _)| inside(*zone, point)).map(|(_, key)| key.clone())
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
        self.panels.clear();
        self.first = None;
        let unit = pointer.scale;
        let (margin, pad) = (14.0 * unit, 16.0 * unit);
        let step = (painter.font.line * 1.12).round();
        let [wide, tall] = pointer.screen;

        let title = self.title(painter, stage, feeds, [margin, margin], pad, step);
        painter.text(margin, tall - margin - step, note, 0.85, ink(0x626A78, 1.0));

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
        if self.tally.0 != stage.world.revision() || stage.world.revision() == 0 {
            let count = |status| stage.world.entities().filter(|entity| entity.status == status).count();
            self.tally = (stage.world.revision(), count(Status::Error), count(Status::Warn), stage.stray());
        }
        let told = |state: &SourceState| match state {
            SourceState::Connecting => ("connecting".to_string(), ink(0x4DA3FF, 1.0)),
            SourceState::Live => ("live".to_string(), ink(0x38D39F, 1.0)),
            SourceState::Failed { reason } => (fit(reason, 60), ink(0xFF4433, 1.0)),
        };
        let mut parts: Vec<(String, [f32; 4])> = vec![("diorama".into(), ink(0xDDFD02, 1.0))];
        let named: usize = feeds.states.iter().map(|(name, _)| name.chars().count() + 12).sum();
        if named > 46 {
            let worst = |state: &&(String, SourceState)| match state.1 {
                SourceState::Failed { .. } => 0,
                SourceState::Connecting => 1,
                SourceState::Live => 2,
            };
            let (word, color) =
                feeds.states.iter().min_by_key(worst).map_or(("".into(), [0.0; 4]), |found| told(&found.1));
            parts.push((format!("   {} sources ", feeds.states.len()), ink(0xECEEF2, 1.0)));
            parts.push((format!("● {word}"), color));
        } else {
            for (name, state) in &feeds.states {
                let (word, color) = told(state);
                parts.push((format!("   {name} "), ink(0xECEEF2, 1.0)));
                parts.push((format!("● {word}"), color));
            }
        }
        parts.push((format!("   {} things", stage.world.len()), ink(0x9BA3B0, 1.0)));
        if self.tally.1 > 0 {
            parts.push((format!("   {} failing", self.tally.1), ink(0xFF4433, 1.0)));
        }
        if self.tally.2 > 0 {
            parts.push((format!("   {} unwell", self.tally.2), ink(0xFFB020, 1.0)));
        }
        if self.tally.3 > 0 {
            let what = if self.tally.3 == 1 { "stray link" } else { "stray links" };
            parts.push((format!("   {} {what}", self.tally.3), ink(0x5CEBDF, 1.0)));
        }
        let singles = stage.singles().len();
        if singles > 0 {
            let what = if singles == 1 { "single point" } else { "single points" };
            parts.push((format!("   {singles} {what}"), ink(0x5CEBDF, 1.0)));
        }
        let doors = stage.ways_in().len();
        if doors > 0 {
            let what = if doors == 1 { "way in" } else { "ways in" };
            parts.push((format!("   {doors} {what}"), ink(0x5CEBDF, 1.0)));
        }
        let pressed = stage.pressed();
        if pressed > 0 {
            parts.push((format!("   {pressed} pressed"), ink(0xFF8A1F, 1.0)));
        }
        let length: f32 = parts.iter().map(|(text, _)| painter.font.width(text, 1.0)).sum();
        let area = [at[0], at[1], length + 2.0 * pad, step + pad];
        painter.rect(area, area[3] / 2.0, ink(0x161A21, 0.94));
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
        painter.rect(area, 14.0 * unit, ink(0x161A21, 0.97));
        self.panels.push(area);
        let (x, mut y) = (area[0] + pad, area[1] + pad);
        let end = painter.text(x, y, "/ ", 1.0, ink(0xDDFD02, 1.0));
        let end = painter.text(end, y, query, 1.0, ink(0xECEEF2, 1.0));
        painter.rect([end + 2.0 * unit, y + step * 0.12, 2.0 * unit, step * 0.76], 0.0, ink(0xDDFD02, 1.0));
        self.first = found.first().map(|entity| entity.key.clone());
        for entity in found {
            y += step;
            let zone = [area[0] + pad / 2.0, y, area[2] - pad, step];
            if inside(zone, pointer.cursor) {
                painter.rect(zone, 6.0 * unit, ink(0xFFFFFF, 0.07));
            }
            let home = stage.world.parent(&entity.key).map_or(String::new(), |parent| format!(" · {}", parent.label()));
            let aside = fit(&format!("{}{home}", stage.world.title(&entity.kind).to_lowercase()), 22);
            painter.text(x, y, "●", 1.0, dot(entity.status));
            painter.text(
                x + 2.0 * painter.font.advance,
                y,
                &fit(entity.label(), columns - 27),
                1.0,
                ink(0xECEEF2, 1.0),
            );
            let right = area[0] + area[2] - pad - painter.font.width(&aside, 1.0);
            painter.text(right, y, &aside, 1.0, ink(0x626A78, 1.0));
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
        let above: Vec<Row> = stage.world.ancestors(key).map(|parent| link(parent, "")).collect();
        if !above.is_empty() {
            rows.extend([Row::Gap, Row::Head("IN".into())]);
            rows.extend(above);
        }
        if !entity.attrs.is_empty() {
            rows.extend([Row::Gap, Row::Head("ATTRIBUTES".into())]);
            rows.extend(entity.attrs.iter().flat_map(|(name, value)| pairs(name, value, columns)));
        }
        let held = stage.world.child_count(key);
        if held > 0 {
            rows.extend([Row::Gap, Row::Head(format!("INSIDE · {held}"))]);
            rows.extend(stage.world.children(key).take(SHOWN).map(|child| link(child, "")));
            if held > SHOWN {
                rows.push(Row::Text(format!("… {} more", held - SHOWN)));
            }
        }
        let linked: Vec<Row> = stage
            .world
            .relations_of(key)
            .filter_map(|relation| {
                let other = stage.world.get(relation.other(key))?;
                Some(link(other, if relation.from == key { "→ " } else { "← " }))
            })
            .collect();
        if !linked.is_empty() {
            let total = linked.len();
            rows.extend([Row::Gap, Row::Head(format!("LINKS · {total}"))]);
            rows.extend(linked.into_iter().take(SHOWN));
            if total > SHOWN {
                rows.push(Row::Text(format!("… {} more", total - SHOWN)));
            }
        }
        if let Some((steps, way)) = stage.reached(key) {
            let what = if steps == 1 { "step" } else { "steps" };
            rows.extend([Row::Gap, Row::Head(format!("FROM OUTSIDE · {steps} {what}"))]);
            let before = way.len().saturating_sub(1);
            rows.extend(way.iter().take(before).filter_map(|on| stage.world.get(on)).map(|on| link(on, "→ ")));
        }
        if let Some(single) = stage.single(key) {
            let total = single.cut.len();
            rows.extend([Row::Gap, Row::Head(format!("IF IT FAILS · {total}"))]);
            rows.extend(
                single.cut.iter().filter_map(|lost| stage.world.get(lost)).take(SHOWN).map(|lost| link(lost, "")),
            );
            if total > SHOWN {
                rows.push(Row::Text(format!("… {} more", total - SHOWN)));
            }
        }
        if let Some((_, detail)) = self.detail.as_ref().filter(|(owner, _)| owner == key) {
            for section in &detail.sections {
                rows.push(Row::Gap);
                match section {
                    Section::Fields { title, rows: pairs } => {
                        rows.push(Row::Head(title.to_uppercase()));
                        rows.extend(pairs.iter().flat_map(|(name, value)| self::pairs(name, value, columns)));
                    }
                    Section::Text { title, body } => {
                        rows.push(Row::Head(title.to_uppercase()));
                        rows.extend(wrap(body, columns).into_iter().map(Row::Text));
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
        painter.rect(area, 16.0 * unit, ink(0x161A21, 0.94));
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
                    Row::Kind(text) | Row::Head(text) => {
                        painter.text(x, y, text, 0.82, ink(0x626A78, 1.0));
                    }
                    Row::Name(text) => {
                        painter.text(x, y, text, 1.3, ink(0xFFFFFF, 1.0));
                    }
                    Row::State(status, text) => {
                        let end = painter.text(x, y, "● ", 1.0, dot(*status));
                        painter.text(end, y, text, 1.0, ink(0xECEEF2, 1.0));
                    }
                    Row::Pair(name, value) => {
                        let label = label(columns);
                        painter.text(x, y, &fit(name, label - 1), 1.0, ink(0x9BA3B0, 1.0));
                        painter.text(
                            x + label as f32 * advance,
                            y,
                            &fit(value, columns - label),
                            1.0,
                            ink(0xECEEF2, 1.0),
                        );
                    }
                    Row::Link(text, aside, target, status) => {
                        let zone = [area[0] + pad / 2.0, y, area[2] - pad, step];
                        if inside(zone, pointer.cursor) && inside(view, pointer.cursor) {
                            painter.rect(zone, 6.0 * unit, ink(0xFFFFFF, 0.07));
                        }
                        let aside = fit(aside, 12);
                        painter.text(x, y, "●", 1.0, dot(*status));
                        let room = columns.saturating_sub(aside.chars().count() + 4);
                        painter.text(x + 2.0 * advance, y, &fit(text, room), 1.0, ink(0xECEEF2, 1.0));
                        let right = area[0] + area[2] - pad - painter.font.width(&aside, 1.0);
                        painter.text(right, y, &aside, 1.0, ink(0x626A78, 1.0));
                        if inside(view, [zone[0], zone[1] + step / 2.0]) {
                            self.zones.push((zone, target.clone()));
                        }
                    }
                    Row::Text(text) => {
                        painter.text(x, y, text, 1.0, ink(0xB9C0CC, 1.0));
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
}
