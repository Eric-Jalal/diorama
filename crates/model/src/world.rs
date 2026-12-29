use crate::{Check, Delta, Entity, FALLBACK, FAULT, FRAME, Flow, Key, Kind, Relation, Standing, Traffic};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct World {
    kinds: BTreeMap<String, Kind>,
    entities: BTreeMap<Key, Entity>,
    children: BTreeMap<Key, BTreeSet<Key>>,
    relations: BTreeSet<Relation>,
    traffic: BTreeMap<Relation, Traffic>,
    /// What is known of each link that was checked: one check for a rung, the lowest first.
    proofs: BTreeMap<Relation, Vec<Check>>,
    revision: u64,
    /// Counts the changes that alter what there is or how it stands. See `World::shape`.
    shape: u64,
    /// The things of which only a number changed since they were last asked for.
    touched: BTreeSet<Key>,
    pulse: u64,
    /// The faults, and the calls of faults, that came for a thing that is not in the world, by
    /// the thing each waits for. See `World::waiting`.
    waiting: BTreeMap<Key, BTreeMap<Key, Entity>>,
}

/// The attributes that something is reckoned by, whatever kind a thing is: how many copies of
/// it there are, and whether its ground trusts anybody.
const RECKONED: [&str; 2] = ["copies", "trust"];

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Counts the changes that alter what there is or how it stands: a thing that comes, goes,
    /// moves, or changes its kind, its name or its status; an attribute that things are set
    /// out or reckoned by; a link that comes or goes; a kind. A changed load, or any other
    /// attribute, is a revision and not one of these: it is a number, and a number moves
    /// nothing. What was laid out and worked out for one shape holds until the next.
    pub fn shape(&self) -> u64 {
        self.shape
    }

    /// The things of which only a number changed since this was last asked: their keys, once
    /// each. Whoever shows numbers brings just these up to date.
    pub fn touched(&mut self) -> Vec<Key> {
        std::mem::take(&mut self.touched).into_iter().collect()
    }

    /// Counts the changes to what passes along links. Such a change moves nothing, so it does
    /// not count as a revision.
    pub fn pulse(&self) -> u64 {
        self.pulse
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    pub fn apply(&mut self, delta: Delta) -> bool {
        // Whether anything changed, and whether it changed the shape of the world.
        let both = |changed: bool| (changed, changed);
        let (changed, shaped) = match delta {
            Delta::Kind(kind) => both(self.define(kind)),
            Delta::Put(entity) => self.put(entity),
            Delta::Remove { key } => both(self.remove(&key)),
            Delta::Link(relation) => both(self.relations.insert(relation)),
            Delta::Unlink(relation) => both(self.relations.remove(&relation)),
            Delta::Flow(flow) => return self.flow(flow),
            Delta::Check(check) => return self.check(check),
            Delta::Clear { prefix } => both(self.clear(&prefix)),
        };
        if changed {
            self.revision += 1;
            self.shape += shaped as u64;
            // What passes along a link is kept as long as the link is, as a link is kept though
            // an end of it is not there yet: another source may bring it.
            let before = self.traffic.len();
            let relations = &self.relations;
            self.traffic.retain(|relation, _| relations.contains(relation));
            self.proofs.retain(|relation, _| relations.contains(relation));
            self.pulse += (before != self.traffic.len()) as u64;
        }
        changed
    }

    /// Takes in one thing known of a link. A later check of a rung takes the place of the one
    /// before; one that says what is known already changes nothing; one that fails takes away
    /// what was known of the rungs above it.
    fn check(&mut self, check: Check) -> bool {
        let relation = check.relation();
        let linked = self.relations.insert(relation.clone());
        let known = self.proofs.entry(relation).or_default();
        // A rung that fails voids what was known above it: that stood on it.
        let before = known.len();
        if !check.ok {
            known.retain(|other| other.rung <= check.rung);
        }
        let voided = known.len() != before;
        let changed = voided
            | match known.iter_mut().find(|other| other.rung == check.rung) {
                Some(other) if *other == check => false,
                Some(other) => {
                    *other = check;
                    true
                }
                None => {
                    known.push(check);
                    known.sort_by_key(|check| check.rung);
                    true
                }
            };
        self.revision += (linked || changed) as u64;
        self.shape += linked as u64;
        linked || changed
    }

    /// What is known of a link, the lowest rung first.
    /// How many faults wait for a thing that is not in the world. A fault is of something: one
    /// that is read out of the logs of a thing that is gone, or that was never here, has no
    /// place to stand, and is kept until the thing comes.
    pub fn waiting(&self) -> usize {
        self.waiting.values().flat_map(BTreeMap::values).filter(|held| held.kind == FAULT).count()
    }

    pub fn checks(&self, relation: &Relation) -> &[Check] {
        self.proofs.get(relation).map_or(&[], Vec::as_slice)
    }

    /// How a link stands, from all that is known of it.
    pub fn standing(&self, relation: &Relation) -> Standing {
        Standing::of(self.checks(relation))
    }

    /// The links a check fails on, each with the lowest check that fails.
    pub fn broken(&self) -> impl Iterator<Item = (&Relation, &Check)> {
        self.proofs.iter().filter_map(|(relation, checks)| Some((relation, checks.iter().find(|check| !check.ok)?)))
    }

    fn flow(&mut self, flow: Flow) -> bool {
        let relation = flow.relation();
        let traffic = Traffic { rate: flow.rate.max(0.0), pressure: flow.pressure.map(|pressure| pressure.max(0.0)) };
        let linked = self.relations.insert(relation.clone());
        self.revision += linked as u64;
        self.shape += linked as u64;
        let moved = self.traffic.insert(relation, traffic) != Some(traffic);
        self.pulse += moved as u64;
        linked || moved
    }

    pub fn apply_all(&mut self, deltas: impl IntoIterator<Item = Delta>) -> bool {
        deltas.into_iter().fold(false, |changed, delta| self.apply(delta) | changed)
    }

    pub fn get(&self, key: &str) -> Option<&Entity> {
        self.entities.get(key)
    }

    pub fn kind(&self, name: &str) -> &Kind {
        self.kinds.get(name).unwrap_or(&FALLBACK)
    }

    /// What is written on a thing of the kind called `name`: the kind's label, or its name where
    /// it has none or nobody defined it.
    pub fn title<'a>(&'a self, name: &'a str) -> &'a str {
        self.kinds.get(name).and_then(|kind| kind.label.as_deref()).unwrap_or(name)
    }

    pub fn kinds(&self) -> impl Iterator<Item = &Kind> {
        self.kinds.values()
    }

    pub fn entities(&self) -> impl Iterator<Item = &Entity> {
        self.entities.values()
    }

    pub fn roots(&self) -> impl Iterator<Item = &Entity> {
        self.entities.values().filter(|entity| self.parent(&entity.key).is_none())
    }

    pub fn children(&self, key: &str) -> impl Iterator<Item = &Entity> {
        self.children.get(key).into_iter().flatten().filter_map(|child| self.entities.get(child))
    }

    pub fn child_count(&self, key: &str) -> usize {
        self.children.get(key).map_or(0, BTreeSet::len)
    }

    pub fn parent(&self, key: &str) -> Option<&Entity> {
        self.entities.get(self.entities.get(key)?.parent.as_deref()?)
    }

    pub fn ancestors(&self, key: &str) -> impl Iterator<Item = &Entity> {
        std::iter::successors(self.parent(key), |entity| self.parent(&entity.key))
    }

    pub fn relations(&self) -> impl Iterator<Item = &Relation> {
        self.relations.iter()
    }

    /// What passes along a link, where a source has said.
    pub fn traffic(&self, relation: &Relation) -> Option<Traffic> {
        self.traffic.get(relation).copied()
    }

    /// Every link that something is known to pass along, with how much and how hard it presses:
    /// the pressure its source gave, or else the load of its far end, or else none.
    pub fn flows(&self) -> impl Iterator<Item = (&Relation, f32, f32)> {
        self.traffic.iter().map(|(relation, traffic)| {
            let far = || self.entities.get(&relation.to).and_then(|entity| entity.load);
            (relation, traffic.rate, traffic.pressure.or_else(far).unwrap_or(0.0))
        })
    }

    pub fn relations_of(&self, key: &str) -> impl Iterator<Item = &Relation> {
        self.relations.iter().filter(move |relation| relation.touches(key))
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<&Entity> {
        let query = query.trim().to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        if words.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<(u8, usize, &Entity)> = self
            .entities
            .values()
            .filter_map(|entity| {
                let found = rank(entity, self.title(&entity.kind), &query, &words)?;
                Some((found, self.ancestors(&entity.key).count(), entity))
            })
            .collect();
        found.sort_by(|a, b| (a.0, a.1, a.2.name.len(), &a.2.key).cmp(&(b.0, b.1, b.2.name.len(), &b.2.key)));
        found.into_iter().take(limit).map(|(_, _, entity)| entity).collect()
    }

    pub fn toward<'a>(&'a self, wanted: &'a World) -> Vec<Delta> {
        let mut deltas: Vec<Delta> =
            wanted.kinds().filter(|kind| self.kinds.get(&kind.name) != Some(*kind)).cloned().map(Delta::Kind).collect();
        // What waits for its holder is told as what stands is: the world that hears it may
        // have the holder, from another source, where this one has not.
        let waits = |world: &'a World| -> BTreeMap<&'a Key, &'a Entity> {
            world.waiting.values().flat_map(|held| held.iter()).collect()
        };
        let (mine, theirs) = (waits(self), waits(wanted));
        let here = self.entities.keys().chain(mine.keys().copied());
        let gone = here.filter(|key| !wanted.entities.contains_key(*key) && !theirs.contains_key(*key));
        deltas.extend(gone.map(|key| Delta::remove(key.clone())));
        let known = |key: &Key| self.entities.get(key).or(mine.get(key).copied());
        let there = wanted.entities.values().chain(theirs.values().copied());
        deltas.extend(there.filter(|entity| known(&entity.key) != Some(*entity)).cloned().map(Delta::Put));
        deltas.extend(self.relations.difference(&wanted.relations).cloned().map(Delta::Unlink));
        deltas.extend(wanted.relations.difference(&self.relations).cloned().map(Delta::Link));
        let moved = wanted.traffic.iter().filter(|(relation, traffic)| self.traffic.get(*relation) != Some(*traffic));
        deltas.extend(moved.map(|(relation, traffic)| {
            Delta::Flow(Flow { pressure: traffic.pressure, ..Flow::new(relation, traffic.rate) })
        }));
        // What is known of a link is told again where it is not known the same way here.
        let known = |check: &&Check| !self.checks(&check.relation()).contains(check);
        deltas.extend(wanted.proofs.values().flatten().filter(known).cloned().map(Delta::Check));
        deltas
    }

    fn define(&mut self, kind: Kind) -> bool {
        if self.kinds.get(&kind.name) == Some(&kind) {
            return false;
        }
        self.kinds.insert(kind.name.clone(), kind);
        true
    }

    /// Takes a thing in. Says whether anything changed, and whether the shape of the world did.
    fn put(&mut self, mut entity: Entity) -> (bool, bool) {
        // A fault is of something, and a call is of a fault. Where that is not in the world,
        // as a pod that is gone while its logs are still read, they wait for it: they are no
        // part of the world, and take their place if it comes.
        let leans = entity.kind == FAULT || entity.kind == FRAME;
        let absent = |holder: &Key| leans && !self.entities.contains_key(holder);
        if let Some(holder) = entity.parent.clone().filter(absent) {
            self.waiting.entry(holder).or_default().insert(entity.key.clone(), entity);
            return (false, false);
        }
        if entity.parent.as_deref().is_some_and(|parent| self.reaches(parent, &entity.key)) {
            entity.parent = None;
        }
        let old = self.entities.get(&entity.key);
        if old == Some(&entity) {
            return (false, false);
        }
        let shaped = match old {
            None => true,
            Some(old) => {
                let differs = |name: &str| old.attrs.get(name) != entity.attrs.get(name);
                let grouped = self.kinds.get(&entity.kind).and_then(|kind| kind.group_by.as_deref());
                let stands = (&old.parent, &old.kind, old.status, &old.name)
                    != (&entity.parent, &entity.kind, entity.status, &entity.name);
                stands || grouped.is_some_and(differs) || RECKONED.iter().any(|name| differs(name))
            }
        };
        if !shaped {
            self.touched.insert(entity.key.clone());
        }
        let left = old.and_then(|old| old.parent.clone()).filter(|parent| Some(parent) != entity.parent.as_ref());
        if let Some(parent) = left {
            self.detach(&parent, &entity.key);
        }
        if let Some(parent) = &entity.parent {
            self.children.entry(parent.clone()).or_default().insert(entity.key.clone());
        }
        let key = entity.key.clone();
        self.entities.insert(key.clone(), entity);
        for waited in self.waiting.remove(&key).into_iter().flat_map(BTreeMap::into_values) {
            self.put(waited);
        }
        (true, shaped)
    }

    fn reaches(&self, from: &str, target: &str) -> bool {
        let mut at = Some(from);
        while let Some(key) = at {
            if key == target {
                return true;
            }
            at = self.entities.get(key).and_then(|entity| entity.parent.as_deref());
        }
        false
    }

    fn remove(&mut self, key: &str) -> bool {
        // What waited for it waits no longer; and it may itself be one that waits.
        self.waiting.remove(key);
        self.waiting.retain(|_, held| {
            held.remove(key);
            !held.is_empty()
        });
        let Some(entity) = self.entities.remove(key) else {
            return false;
        };
        if let Some(parent) = &entity.parent {
            self.detach(parent, key);
        }
        let mut pending: Vec<Key> = self.children.remove(key).into_iter().flatten().collect();
        while let Some(child) = pending.pop() {
            self.waiting.remove(&child);
            self.entities.remove(&child);
            pending.extend(self.children.remove(&child).into_iter().flatten());
        }
        true
    }

    fn detach(&mut self, parent: &str, key: &str) {
        if let Some(siblings) = self.children.get_mut(parent) {
            siblings.remove(key);
            if siblings.is_empty() {
                self.children.remove(parent);
            }
        }
    }

    fn clear(&mut self, prefix: &str) -> bool {
        let keys: Vec<Key> = self
            .entities
            .range(prefix.to_string()..)
            .take_while(|(key, _)| key.starts_with(prefix))
            .map(|(key, _)| key.clone())
            .collect();
        self.waiting.retain(|_, held| {
            held.retain(|key, _| !key.starts_with(prefix));
            !held.is_empty()
        });
        let before = self.relations.len();
        self.relations.retain(|relation| !(relation.from.starts_with(prefix) && relation.to.starts_with(prefix)));
        let mut changed = before != self.relations.len();
        for key in keys {
            changed |= self.remove(&key);
        }
        changed
    }
}

fn rank(entity: &Entity, title: &str, query: &str, words: &[&str]) -> Option<u8> {
    let name = entity.name.to_lowercase();
    if name.starts_with(query) {
        return Some(0);
    }
    if name.contains(query) {
        return Some(1);
    }
    let mut text = format!("{name} {} {title} {}", entity.kind, entity.key).to_lowercase();
    for value in entity.attrs.values() {
        text.push(' ');
        text.push_str(&value.to_lowercase());
    }
    words.iter().all(|word| text.contains(word)).then_some(2)
}
