//! What fails alone. A single point of failure is a thing there is one of, on which other
//! things rest: were it to fail, they would stop, or nothing would reach them any more.
//!
//! A link says that the thing it starts at rests on the thing it ends at: it calls it, sends to
//! it, reads it, runs on it. So when a thing fails, all that link to it fail with it, and all
//! that link to those. Two things soften this. A group fails only when all its members have;
//! and something that links to several members of one group loses the group only when it has
//! lost all of those. Apart from failing, a thing goes quiet when everything that sent to it
//! has failed or gone quiet: it still stands, and nothing reaches it. Where traffic comes from
//! (a thing nothing sends to) makes nothing quiet: it goes on sending to whatever is left.

use crate::{Copies, Entity, Key, Line, Status, World};
use std::collections::HashMap;

/// A thing there is only one of, and what would be lost with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Single {
    pub key: Key,
    /// What would stop, or go quiet, if it failed: none of these lies inside another of them,
    /// and none is a member whose group would go on without it.
    pub cut: Vec<Key>,
}

/// Every single point of failure of a world, the one with the most to lose first.
pub fn single_points(world: &World) -> Vec<Single> {
    let graph = Graph::of(world);
    let mut found: Vec<Single> = (0..graph.keys.len())
        .filter(|&at| graph.alone(at))
        .filter_map(|at| {
            let cut = graph.cut(at);
            (!cut.is_empty()).then(|| Single { key: graph.keys[at].clone(), cut })
        })
        .collect();
    found.sort_by(|one, other| other.cut.len().cmp(&one.cut.len()).then_with(|| one.key.cmp(&other.key)));
    found
}

struct Graph<'a> {
    keys: Vec<&'a Key>,
    parent: Vec<Option<usize>>,
    children: Vec<Vec<usize>>,
    copies: Vec<Copies>,
    /// A piece of ground: a place, not a thing that fails by itself.
    place: Vec<bool>,
    /// One of the members of a group, that stand in for each other.
    member: Vec<bool>,
    /// Inside a member: a part of it, that does not fail apart from it.
    part: Vec<bool>,
    well: Vec<bool>,
    /// What each thing rests on: where its links end.
    rests: Vec<Vec<usize>>,
    /// What sends to each thing: where the links that carry something to it start.
    fed: Vec<Vec<usize>>,
}

impl<'a> Graph<'a> {
    fn of(world: &'a World) -> Graph<'a> {
        let things: Vec<&Entity> = world.entities().collect();
        let index: HashMap<&str, usize> =
            things.iter().enumerate().map(|(at, thing)| (thing.key.as_str(), at)).collect();
        let count = things.len();
        let parent: Vec<Option<usize>> =
            things.iter().map(|thing| thing.parent.as_deref().and_then(|key| index.get(key).copied())).collect();
        let mut children = vec![Vec::new(); count];
        for (at, above) in parent.iter().enumerate() {
            if let Some(above) = above {
                children[*above].push(at);
            }
        }
        let said = |thing: &Entity| match thing.attrs.get("copies").map(String::as_str) {
            Some("many") => Some(Copies::Many),
            Some(number) => {
                number.parse::<f32>().ok().map(|copies| if copies > 1.0 { Copies::Many } else { Copies::One })
            }
            None => None,
        };
        let copies: Vec<Copies> =
            things.iter().map(|thing| said(thing).unwrap_or(world.kind(&thing.kind).copies)).collect();
        let grouped = |at: usize| world.kind(&things[at].kind).copies == Copies::Members;
        let member: Vec<bool> =
            (0..count).map(|at| parent[at].is_some_and(grouped) && world.kind(&things[at].kind).plane == 0).collect();
        let mut part = vec![false; count];
        for at in 0..count {
            let mut above = parent[at];
            while let Some(up) = above {
                if member[up] {
                    part[at] = true;
                    break;
                }
                above = parent[up];
            }
        }
        let (mut rests, mut fed) = (vec![Vec::new(); count], vec![Vec::new(); count]);
        for link in world.relations() {
            let (Some(&from), Some(&to)) = (index.get(link.from.as_str()), index.get(link.to.as_str())) else {
                continue;
            };
            if from == to {
                continue;
            }
            rests[from].push(to);
            if world.kind(&link.kind).line != Line::Tie {
                fed[to].push(from);
            }
        }
        Graph {
            keys: things.iter().map(|thing| &thing.key).collect(),
            parent,
            children,
            copies,
            place: things.iter().map(|thing| world.kind(&thing.kind).shape.ground()).collect(),
            member,
            part,
            well: things.iter().map(|thing| thing.status != Status::Error).collect(),
            rests,
            fed,
        }
    }

    /// The members of a group that are well.
    fn members(&self, group: usize) -> impl Iterator<Item = usize> + '_ {
        self.children[group].iter().copied().filter(|&child| self.member[child] && self.well[child])
    }

    /// Whether there is one of a thing, so that its failure is nobody else's to make good.
    fn alone(&self, at: usize) -> bool {
        // A thing nothing rests on is nobody's point of failure: where traffic comes from is
        // not a part of what serves it.
        let rested_on = (0..self.keys.len()).any(|other| self.rests[other].contains(&at));
        if self.place[at] || self.member[at] || self.part[at] || !rested_on {
            return false;
        }
        match self.copies[at] {
            Copies::One => true,
            Copies::Members => self.members(at).count() == 1,
            Copies::Many => false,
        }
    }

    /// Marks a thing and all that is inside it.
    fn mark(&self, set: &mut [bool], at: usize) {
        let mut pending = vec![at];
        while let Some(at) = pending.pop() {
            if !std::mem::replace(&mut set[at], true) {
                pending.extend(&self.children[at]);
            }
        }
    }

    /// Whether a thing has lost something it rests on. What it rests on in one group, it has
    /// lost only when all of those members are down.
    fn bereft(&self, at: usize, down: &[bool]) -> bool {
        let rests = &self.rests[at];
        rests.iter().any(|&on| match self.member[on] {
            false => down[on],
            true => rests
                .iter()
                .filter(|&&other| self.member[other] && self.parent[other] == self.parent[on])
                .all(|&other| down[other]),
        })
    }

    /// What is lost with a thing: all that stops because it rests on it, and all that goes
    /// quiet because nothing that still works sends to it.
    fn cut(&self, failed: usize) -> Vec<Key> {
        let count = self.keys.len();
        let mut down = vec![false; count];
        self.mark(&mut down, failed);
        let mut inside = vec![false; count];
        self.mark(&mut inside, failed);
        loop {
            let stops = |at: usize, down: &[bool]| {
                let grouped = self.copies[at] == Copies::Members && self.members(at).next().is_some();
                (grouped && self.members(at).all(|member| down[member])) || self.bereft(at, down)
            };
            let next: Vec<usize> = (0..count).filter(|&at| !down[at] && stops(at, &down)).collect();
            if next.is_empty() {
                break;
            }
            next.into_iter().for_each(|at| self.mark(&mut down, at));
        }
        // What nothing sends to is where traffic comes from. It may stop for want of what
        // failed, but it goes on sending to the rest: it makes nothing quiet.
        let silent = |from: usize, lost: &[bool]| lost[from] && (!self.fed[from].is_empty() || inside[from]);
        let mut lost = down.clone();
        loop {
            let starved = |at: usize, lost: &[bool]| {
                !self.fed[at].is_empty() && self.fed[at].iter().all(|&from| silent(from, lost))
            };
            let next: Vec<usize> = (0..count).filter(|&at| !lost[at] && starved(at, &lost)).collect();
            if next.is_empty() {
                break;
            }
            next.into_iter().for_each(|at| self.mark(&mut lost, at));
        }
        let outer = |at: usize| self.parent[at].is_none_or(|above| !lost[above] || inside[above]);
        (0..count)
            .filter(|&at| lost[at] && !inside[at] && !self.member[at] && !self.part[at] && outer(at))
            .map(|at| self.keys[at].clone())
            .collect()
    }
}
