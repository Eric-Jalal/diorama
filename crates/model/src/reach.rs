//! What can be reached from outside, and in how many steps.
//!
//! Outside is ground nobody is kept out of (a plaza), or ground that says of itself that it
//! trusts nobody (`trust` is `none`), with all that stands on it. From there a step is taken
//! along a link, in its direction: what may call, send to, read or run on a thing can be used
//! to reach it. Reaching a place is reaching nothing in it yet: each thing on it is one step
//! further. Reaching a thing that is not a place is reaching what is inside it.
//!
//! The steps to a thing are how many things an intruder has to get through to stand on it. They
//! say nothing of how hard each is to get through: that a way is there, not that it is open.

use crate::{Entity, Key, Shape, World};
use std::collections::{BTreeMap, HashMap, VecDeque};

/// For each thing that can be reached from outside: in how few steps, and from which thing the
/// last step is taken. What is outside itself has no steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reach {
    steps: BTreeMap<Key, u32>,
    via: BTreeMap<Key, Key>,
    /// For each thing reached, the nearest thing that stands on every way in to it, where
    /// there is one that is not itself outside.
    guard: BTreeMap<Key, Key>,
}

impl Reach {
    /// How few steps from outside a thing is; nothing for what is outside, and for what no way
    /// leads to.
    pub fn steps(&self, key: &str) -> Option<u32> {
        self.steps.get(key).copied()
    }

    /// The way in to a thing: from the thing outside it starts at to the thing itself.
    pub fn way(&self, key: &str) -> Vec<Key> {
        if !self.steps.contains_key(key) {
            return Vec::new();
        }
        let mut way = vec![key.to_string()];
        while let Some(before) = self.via.get(way.last().map(String::as_str).unwrap_or(key)) {
            way.push(before.clone());
        }
        way.reverse();
        way
    }

    /// The things that stand on every way in to a thing, the outermost first: unless each of
    /// them is got through, it cannot be reached. None, where two ways in share nothing.
    pub fn guards(&self, key: &str) -> Vec<Key> {
        let mut all = Vec::new();
        let mut at = key;
        while let Some(guard) = self.guard.get(at) {
            all.push(guard.clone());
            at = guard;
        }
        all.reverse();
        all
    }

    /// All that can be reached only through a thing: what it stands guard before.
    pub fn behind(&self, key: &str) -> Vec<&Key> {
        let through = |from: &Key| {
            let mut at = from;
            while let Some(guard) = self.guard.get(at) {
                if guard == key {
                    return true;
                }
                at = guard;
            }
            false
        };
        self.guard.keys().filter(|from| through(from)).collect()
    }

    /// Everything that can be reached, the nearest to outside first.
    pub fn reached(&self) -> Vec<(&Key, u32)> {
        let mut all: Vec<(&Key, u32)> = self.steps.iter().map(|(key, steps)| (key, *steps)).collect();
        all.sort_by(|one, other| one.1.cmp(&other.1).then_with(|| one.0.cmp(other.0)));
        all
    }
}

/// Works out what can be reached from outside. If a world has no outside at all, its ways in
/// (things shaped as a gate that nothing links to) are taken to stand one step from it.
pub fn reach(world: &World) -> Reach {
    let things: Vec<&Entity> = world.entities().collect();
    let index: HashMap<&str, usize> = things.iter().enumerate().map(|(at, thing)| (thing.key.as_str(), at)).collect();
    let count = things.len();
    let parent: Vec<Option<usize>> =
        things.iter().map(|thing| thing.parent.as_deref().and_then(|key| index.get(key).copied())).collect();
    let mut children = vec![Vec::new(); count];
    for (at, above) in parent.iter().enumerate() {
        if let Some(above) = above {
            children[*above].push(at);
        }
    }
    let shape = |at: usize| world.kind(&things[at].kind).shape;
    let open =
        |at: usize| shape(at) == Shape::Plaza || things[at].attrs.get("trust").is_some_and(|trust| trust == "none");
    // What is outside: ground that is open, and all that is under it.
    let mut outside = vec![false; count];
    for at in (0..count).filter(|&at| open(at)) {
        let mut pending = vec![at];
        while let Some(at) = pending.pop() {
            if !std::mem::replace(&mut outside[at], true) {
                pending.extend(&children[at]);
            }
        }
    }
    let mut links = vec![Vec::new(); count];
    let mut linked_to = vec![false; count];
    for link in world.relations() {
        if let (Some(&from), Some(&to)) = (index.get(link.from.as_str()), index.get(link.to.as_str())) {
            links[from].push(to);
            linked_to[to] = true;
        }
    }
    let mut steps: Vec<Option<u32>> = vec![None; count];
    let mut via: Vec<Option<usize>> = vec![None; count];
    let mut next: VecDeque<usize> = VecDeque::new();
    let from_outside = outside.iter().any(|out| *out);
    let starts: Vec<usize> = match from_outside {
        true => (0..count).filter(|&at| outside[at]).collect(),
        false => (0..count).filter(|&at| shape(at) == Shape::Gate && !linked_to[at]).collect(),
    };
    for &at in &starts {
        steps[at] = Some(if from_outside { 0 } else { 1 });
        next.push_back(at);
    }
    // Steps cost one or nothing, so a thing reached at no cost goes to the front of the line.
    while let Some(at) = next.pop_front() {
        let here = steps[at].unwrap_or(0);
        let ground = shape(at).ground();
        let inside = children[at].iter().map(|&child| (child, if ground { 1 } else { 0 }));
        let along = links[at].iter().map(|&to| (to, 1));
        for (to, cost) in inside.chain(along) {
            if outside[to] || steps[to].is_some_and(|known| known <= here + cost) {
                continue;
            }
            steps[to] = Some(here + cost);
            via[to] = Some(at);
            match cost {
                0 => next.push_front(to),
                _ => next.push_back(to),
            }
        }
    }
    // Every step that can be taken, from a start that leads to all the things steps begin at:
    // on these the guards are worked out, over all ways and not the shortest alone.
    let mut out: Vec<Vec<usize>> = (0..count)
        .map(|at| children[at].iter().chain(&links[at]).copied().filter(|&to| !outside[to]).collect())
        .collect();
    out.push(starts);
    let nearest = nearest(&out);
    let mut found = Reach::default();
    for at in (0..count).filter(|&at| !outside[at]) {
        if let Some(far) = steps[at] {
            found.steps.insert(things[at].key.clone(), far);
            if let Some(before) = via[at] {
                found.via.insert(things[at].key.clone(), things[before].key.clone());
            }
            if let Some(guard) = nearest[at].filter(|&guard| guard < things.len() && !outside[guard]) {
                found.guard.insert(things[at].key.clone(), things[guard].key.clone());
            }
        }
    }
    found
}

/// For each place in a graph of steps, the nearest place every way to it passes: its
/// immediate dominator, counted from the last place in the list, which is where all ways
/// begin. Worked out as Cooper, Harvey and Kennedy do: places are numbered in the order a
/// walk leaves them, and each takes the meeting point of those that lead to it, again and
/// again until nothing changes.
fn nearest(out: &[Vec<usize>]) -> Vec<Option<usize>> {
    let root = out.len() - 1;
    let mut left: Vec<usize> = Vec::new();
    let mut seen = vec![false; out.len()];
    let mut walk: Vec<(usize, usize)> = vec![(root, 0)];
    seen[root] = true;
    while let Some(top) = walk.last_mut() {
        match out[top.0].get(top.1).copied() {
            Some(to) => {
                top.1 += 1;
                if !std::mem::replace(&mut seen[to], true) {
                    walk.push((to, 0));
                }
            }
            None => {
                left.push(top.0);
                walk.pop();
            }
        }
    }
    let mut number = vec![0; out.len()];
    for (order, &at) in left.iter().enumerate() {
        number[at] = order;
    }
    let mut leads: Vec<Vec<usize>> = vec![Vec::new(); out.len()];
    for &at in &left {
        for &to in &out[at] {
            leads[to].push(at);
        }
    }
    let mut nearest: Vec<Option<usize>> = vec![None; out.len()];
    nearest[root] = Some(root);
    let meet = |nearest: &[Option<usize>], mut one: usize, mut other: usize| {
        while one != other {
            while number[one] < number[other] {
                one = nearest[one].unwrap_or(root);
            }
            while number[other] < number[one] {
                other = nearest[other].unwrap_or(root);
            }
        }
        one
    };
    let mut changed = true;
    while changed {
        changed = false;
        for &at in left.iter().rev().skip(1) {
            let known = leads[at].iter().copied().filter(|&from| nearest[from].is_some());
            let met = known.reduce(|one, other| meet(&nearest, one, other));
            if met != nearest[at] {
                nearest[at] = met;
                changed = true;
            }
        }
    }
    nearest
}
