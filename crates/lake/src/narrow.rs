//! The narrowing: how faults are read out of a lake of logs without the lake being read.
//!
//! A round asks the store three things. How many entries hold one of the words that announce
//! a fault, by thing and by step of time: the store counts them where they lie and a few
//! numbers come over. Which entries those are: the heads, the newest first and no more than
//! a set number. And, for a head that says something not heard before, what its stream
//! printed from that moment on: the body, a few hundred lines at most, read by the same
//! reader that reads a whole log. A head that says what an earlier one said is counted by
//! its sign and nothing more is read for it. So what comes over the wire grows with how many
//! different faults there are, and what is drawn of it with less than that.

use crate::{Entry, Head, Lake, MILLI, Nanos, SECOND, Slice};
use diorama_feed::unwrap_lines;
use diorama_model::{Delta, Fault, PHRASES, Reader, THROWN, Tally, announces, clock, sign, utc};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};

/// The stretch of time that is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// So much time back from now, moving on with it.
    Last(Nanos),
    /// From a moment to another, standing still.
    Between(Nanos, Nanos),
}

impl Window {
    /// The stretch as it stands at a moment. A store has not yet got what was printed just
    /// now: what is asked for ends a while before now, on a whole second.
    pub fn bounds(self, now: Nanos, lag: Nanos) -> Slice {
        let ready = (now - lag).div_euclid(SECOND) * SECOND;
        match self {
            Window::Last(span) => Slice { from: ready - span.div_euclid(SECOND) * SECOND, to: ready },
            // A stretch that stands still begins and ends on whole seconds too, and takes in
            // the seconds it touches: stores count by the second.
            Window::Between(from, to) => {
                let (from, to) = (from.div_euclid(SECOND) * SECOND, (to + SECOND - 1).div_euclid(SECOND) * SECOND);
                Slice { from, to: to.min(ready).max(from) }
            }
        }
    }

    pub fn span(self) -> Nanos {
        match self {
            Window::Last(span) => span,
            Window::Between(from, to) => to - from,
        }
    }

    pub fn follows(self) -> bool {
        matches!(self, Window::Last(_))
    }

    /// How long a step of the count is: the shortest round length of time that makes no
    /// more than ninety steps of the stretch.
    pub fn step(self) -> Nanos {
        const ROUND: [i64; 18] =
            [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1200, 1800, 3600, 7200, 21_600, 43_200, 86_400];
        let least = self.span() / 90;
        ROUND.iter().map(|seconds| seconds * SECOND).find(|step| *step >= least).unwrap_or(86_400 * SECOND)
    }
}

/// What a round has to tell: changes to the world, the count through time if it changed, and
/// what the store said if it stopped answering in the middle of the round. What was read
/// before it stopped is told; what was not waits and is asked for again.
#[derive(Debug, Default)]
pub struct Round {
    pub deltas: Vec<Delta>,
    pub tally: Option<Tally>,
    pub failed: Option<String>,
}

/// What has been asked and read so far, and how things stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// Entries the store counted as holding one of the words, in the stretch that is shown.
    pub counted: u64,
    /// Heads brought over.
    pub heads: u64,
    /// Of them, those counted by their sign with nothing more read, and those that
    /// announced nothing.
    pub signed: u64,
    pub nothing: u64,
    /// How many times the lines after a head were read, and how many entries that brought.
    pub bodies: u64,
    pub lines: u64,
    /// Heads that were never read on from, because more came than could be.
    pub unread: u64,
    /// Heads that wait to be read on from in a later round.
    pub waiting: usize,
    /// Faults read of what could not be kept: a thing had as many different ones as are kept.
    pub others: u64,
    /// The things that have faults now, and the faults.
    pub things: usize,
    pub faults: usize,
}

/// What Python prints over every traceback: a head that says nothing of which fault it is.
const TRACEBACK: &str = "Traceback (most recent call last):";

/// How many different faults are kept for one thing, and how many signs.
const MOST: usize = 16;
const SIGNS: usize = 256;
/// How many heads of one stream are remembered as dealt with, and how many heads wait at
/// most for a later round.
const HANDLED: usize = 4096;
const BACKLOG: usize = 4096;
/// How far beyond the end of the stretch that was asked for a body is read.
const BEYOND: Nanos = 2 * SECOND;
/// How many lines after a head are asked for first, and how many if those end in the middle
/// of a fault. If those do too, as many are asked for as the budget allows.
const PEEK: usize = 8;
/// How long after it began a traceback has ended: its lines are written at once.
const PAIRED: Nanos = SECOND;
const SHORT: usize = 64;
/// A sign that announced nothing is looked at again every so many times it comes.
const AGAIN: u32 = 64;
/// Every so many rounds each fault is told whole again, for a world that lost it.
const RETOLD: u64 = 16;
/// How many parts of the stretch may wait to be read back.
const GAPS: usize = 8;
/// A stream nothing came of for so many rounds is forgotten.
const IDLE: u64 = 512;

/// What a head with a sign is known to be.
#[derive(Clone, Copy)]
enum Sign {
    /// The line that announces the fault with this mark.
    Fault(u64),
    /// The last line of a Python traceback, which says what was thrown: the fault with this
    /// mark ends so. A traceback begins the same whatever it is; its end tells them apart.
    Closes(u64),
    /// A line that announced nothing, and how many times it came.
    Nothing(u32),
}

/// One fault of a thing, with when it was seen.
struct Kept {
    fault: Fault,
    mark: u64,
    /// How many times it was seen in each step of time.
    seen: BTreeMap<i64, u32>,
    first: Nanos,
    last: Nanos,
    live: bool,
    /// The count and the last moment the world was told.
    told: Option<(u32, Nanos)>,
}

impl Kept {
    fn times(&self) -> u32 {
        self.seen.values().sum()
    }
}

#[derive(Default)]
struct Thing {
    kept: Vec<Kept>,
    marks: HashMap<u64, usize>,
    signs: HashMap<u64, Sign>,
    /// The signs in the order they were learnt, the oldest first.
    learnt: VecDeque<u64>,
}

impl Thing {
    fn learn(&mut self, sign: u64, what: Sign) {
        if self.signs.insert(sign, what).is_none() {
            self.learnt.push_back(sign);
            if self.learnt.len() > SIGNS
                && let Some(oldest) = self.learnt.pop_front()
            {
                self.signs.remove(&oldest);
            }
        }
    }
}

/// The heads of one stream that are dealt with: counted, read as part of a body, or found
/// to announce nothing. A head is known by its moment and what it says.
#[derive(Default)]
struct Handled {
    set: HashSet<(Nanos, u64)>,
    order: VecDeque<(Nanos, u64)>,
    used: u64,
}

impl Handled {
    /// Marks a head as dealt with. Says whether it was not so before.
    fn add(&mut self, id: (Nanos, u64)) -> bool {
        if !self.set.insert(id) {
            return false;
        }
        self.order.push_back(id);
        if self.order.len() > HANDLED
            && let Some(oldest) = self.order.pop_front()
        {
            self.set.remove(&oldest);
        }
        true
    }
}

fn hash(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

fn id(at: Nanos, text: &str) -> (Nanos, u64) {
    (at, hash(text))
}

/// Whether an entry holds one of the words at all: only such a one can come as a head, from
/// any store, and so only such a one is worth remembering as dealt with.
fn worded(text: &str) -> bool {
    THROWN.iter().chain(&PHRASES).any(|word| text.contains(word))
}

/// A fault read out of a body, with the entry and the line that announced it.
struct Found {
    fault: Fault,
    entry: usize,
    line: String,
    /// The line a traceback ended with, where the fault is one.
    closing: Option<String>,
}

/// What reading a body gave.
#[derive(Default)]
struct Read {
    found: Vec<Found>,
    /// Lines at the margin that held one of the words and announced nothing, each with its
    /// entry.
    nothing: Vec<(usize, String)>,
    /// For each entry, whether it needs no look of its own any more: it was part of a
    /// fault that was read, or announced nothing.
    settled: Vec<bool>,
    /// Whether what was read ended in the middle of a fault.
    cut: bool,
}

/// Reads what a stream printed, entry by entry, as the reader of whole logs reads it, and
/// keeps account of which line announced each fault.
fn read(entries: &[Entry]) -> Read {
    let mut reader = Reader::default();
    let mut out = Read { settled: vec![false; entries.len()], ..Read::default() };
    // The last line at the margin, while it may still turn out to announce a fault.
    let mut before: Option<(usize, String)> = None;
    // The entry and the line that announced the fault being read.
    let mut open: Option<(usize, String)> = None;
    for (at, entry) in entries.iter().enumerate() {
        for line in unwrap_lines(&entry.text) {
            let set_in = line.starts_with([' ', '\t']);
            let mut closed = false;
            if let Some(fault) = reader.feed(&line) {
                let (entry, announced) = open.take().unwrap_or((at, line.clone()));
                // Every entry of the fault is settled, from the one that announced it to the
                // one before this. A traceback ends with this line, which is part of it; any
                // other fault ended before it.
                closed = announced.trim() == TRACEBACK;
                out.settled[entry..at + closed as usize].iter_mut().for_each(|settled| *settled = true);
                out.found.push(Found { fault, entry, line: announced, closing: closed.then(|| line.clone()) });
            }
            let busy = !reader.idle();
            if busy && open.is_none() {
                // A fault began: announced by this line, or, where this is its first call,
                // by the line at the margin before it.
                open = Some(match (set_in, before.take()) {
                    (true, Some(prior)) => prior,
                    _ => (at, line.clone()),
                });
            }
            if !set_in {
                // A line at the margin: the one before it announced nothing after all.
                if let Some((entry, prior)) = before.take().filter(|(_, prior)| announces(prior)) {
                    out.settled[entry] = true;
                    out.nothing.push((entry, prior));
                }
                before = (!busy && !closed && !line.trim().is_empty()).then(|| (at, line.clone()));
            }
        }
    }
    out.cut = !reader.idle();
    if let Some(fault) = reader.finish() {
        let (entry, announced) = open.take().unwrap_or((entries.len().saturating_sub(1), String::new()));
        out.settled[entry..].iter_mut().for_each(|settled| *settled = true);
        out.found.push(Found { fault, entry, line: announced, closing: None });
    }
    out
}

/// Whether what came after a head says too little: it ends in the middle of a fault, or the
/// head is not in it with a line after it, as when a store that keeps time to the
/// millisecond gave a moment's other lines first.
fn unfinished(head: &Head, entries: &[Entry]) -> bool {
    read(entries).cut || !followed(head, entries)
}

/// Whether the head is among the entries with at least one after it: only then do they say
/// what follows it.
fn followed(head: &Head, entries: &[Entry]) -> bool {
    let me = id(head.at, &head.text);
    entries.iter().position(|entry| id(entry.at, &entry.text) == me).is_some_and(|at| at + 1 < entries.len())
}

/// What is to be done with a head.
enum Sorted {
    /// Nothing more: it was counted, or it announces nothing.
    Done,
    /// The lines after it are to be read. Heads of one thing with one sign are read on from
    /// once: the others wait for what the first one gives.
    Fetch(Option<(String, u64)>),
}

/// Reads the faults of a lake, round by round, into changes for a world.
pub struct Narrow<L: Lake> {
    lake: L,
    window: Window,
    lag: Nanos,
    step: Nanos,
    /// What a fault is named under its thing, before its number.
    prefix: String,
    /// Up to which moment the lake has been asked.
    read: Option<Nanos>,
    things: BTreeMap<String, Thing>,
    streams: HashMap<String, Handled>,
    backlog: VecDeque<Head>,
    /// What the store counted, by thing and by step.
    counted: BTreeMap<String, BTreeMap<i64, u64>>,
    whole: bool,
    /// The parts of the stretch whose heads are still to be brought over, the oldest first.
    gaps: Vec<Slice>,
    /// Whether the store cannot count, so that its heads are counted; and whether heads were
    /// given up for good.
    uncounted: bool,
    lost: bool,
    dirty: BTreeSet<String>,
    gone: Vec<String>,
    rounds: u64,
    seen: Seen,
    told: Option<Tally>,
}

impl<L: Lake> Narrow<L> {
    /// How long after it was printed a line is taken to have reached a store.
    pub const LAG: Nanos = 10 * SECOND;

    pub fn new(lake: L, window: Window) -> Narrow<L> {
        Narrow {
            lake,
            window,
            lag: Narrow::<L>::LAG,
            step: window.step(),
            prefix: "fault-".into(),
            read: None,
            things: BTreeMap::new(),
            streams: HashMap::new(),
            backlog: VecDeque::new(),
            counted: BTreeMap::new(),
            whole: true,
            gaps: Vec::new(),
            uncounted: false,
            lost: false,
            dirty: BTreeSet::new(),
            gone: Vec::new(),
            rounds: 0,
            seen: Seen::default(),
            told: None,
        }
    }

    /// How far behind now the store is asked.
    pub fn lagging(mut self, lag: Nanos) -> Narrow<L> {
        self.lag = lag.max(0);
        self
    }

    /// What a fault is named under its thing, before its number: sources that read the same
    /// thing's logs from different places name theirs differently.
    pub fn named(mut self, prefix: &str) -> Narrow<L> {
        self.prefix = prefix.into();
        self
    }

    pub fn lake(&self) -> &L {
        &self.lake
    }

    pub fn lake_mut(&mut self) -> &mut L {
        &mut self.lake
    }

    pub fn window(&self) -> Window {
        self.window
    }

    pub fn seen(&self) -> Seen {
        let live = |thing: &&Thing| thing.kept.iter().any(|kept| kept.live);
        let faults = self.things.values().flat_map(|thing| &thing.kept).filter(|kept| kept.live).count();
        Seen { waiting: self.backlog.len(), things: self.things.values().filter(live).count(), faults, ..self.seen }
    }

    /// Whether nothing waits to be brought over or read on from.
    pub fn settled(&self) -> bool {
        self.backlog.is_empty() && self.gaps.is_empty()
    }

    /// The faults of a thing as they stand, each with how many times it was seen in the
    /// stretch that is shown, in the order they were first seen.
    pub fn faults(&self, key: &str) -> Vec<Fault> {
        let kept = self.things.get(key).into_iter().flat_map(|thing| &thing.kept).filter(|kept| kept.live);
        kept.map(|kept| Fault { times: kept.times(), ..kept.fault.clone() }).collect()
    }

    /// Shows another stretch of time. Everything read of the one before is taken back, and
    /// the next round reads the new one from its end.
    pub fn show(&mut self, window: Window) {
        for (key, thing) in &self.things {
            let live = thing.kept.iter().enumerate().filter(|(_, kept)| kept.live);
            self.gone.extend(live.map(|(slot, _)| format!("{key}/{}{slot}", self.prefix)));
        }
        self.window = window;
        self.step = window.step();
        self.read = None;
        self.things.clear();
        self.streams.clear();
        self.backlog.clear();
        self.counted.clear();
        self.dirty.clear();
        self.gaps.clear();
        (self.whole, self.lost) = (true, false);
        self.seen = Seen::default();
    }

    /// One round: asks the store for what is new, reads what the budget allows, and gives
    /// what there is to tell. A round in which the store did not answer what is new changes
    /// nothing, fails, and is asked again whole by the next.
    pub fn round(&mut self, now: Nanos) -> Result<Round, String> {
        let bounds = self.window.bounds(now, self.lag);
        let budget = self.lake.budget();
        let slice = Slice { from: self.read.map_or(bounds.from, |read| read.max(bounds.from)), to: bounds.to };
        let mut pending: Vec<Head> = Vec::new();
        let mut failed = None;
        let mut brought = 0;
        if slice.to > slice.from {
            // The first asking reads back from the end of the stretch: what is newest matters
            // most. After that the store is followed forward.
            let newest = self.read.is_none();
            let heads = self.lake.heads(slice, budget.heads, newest)?;
            let counted = self.lake.count(slice, self.step)?;
            self.read = Some(slice.to);
            match counted {
                Some(counted) => {
                    self.whole &= counted.whole;
                    for (key, at, count) in counted.of {
                        *self.counted.entry(key).or_default().entry(at.div_euclid(self.step)).or_default() += count;
                    }
                }
                // A store that cannot count: its heads are counted as they come.
                None => self.uncounted = true,
            }
            // More lay in it than may be brought over at once: what is left is read back in
            // later rounds, from the moment of the last head that came, that moment included.
            if let Some(edge) =
                heads.heads.iter().map(|head| head.at).reduce(if newest { Nanos::min } else { Nanos::max })
                && heads.more
            {
                let gap =
                    if newest { Slice { from: slice.from, to: edge + 1 } } else { Slice { from: edge, to: slice.to } };
                self.gaps.push(gap);
                self.gaps.sort_by_key(|gap| gap.to);
                if self.gaps.len() > GAPS {
                    self.gaps.remove(0);
                    self.lost = true;
                }
            }
            brought = heads.heads.len();
            self.bring(heads.heads, &mut pending);
        }
        // What was left behind is read back, the newest of it first, in a round that has room.
        self.gaps.iter_mut().for_each(|gap| gap.from = gap.from.max(bounds.from));
        self.gaps.retain(|gap| gap.to > gap.from);
        if let Some(gap) = self.gaps.last().copied()
            && brought * 2 < budget.heads
        {
            match self.lake.heads(gap, budget.heads - brought, true) {
                Ok(heads) => {
                    let oldest = heads.heads.iter().map(|head| head.at).min();
                    // What is still left lies before the oldest that came; where that is no
                    // further back than before, a moment holds more than can be asked for,
                    // and the rest of that moment is given up.
                    self.gaps.pop();
                    if let Some(oldest) = oldest.filter(|_| heads.more) {
                        let stuck = oldest + 1 >= gap.to;
                        self.lost |= stuck;
                        let to = if stuck { oldest } else { oldest + 1 };
                        if to > gap.from {
                            self.gaps.push(Slice { from: gap.from, to });
                        }
                    }
                    self.bring(heads.heads, &mut pending);
                }
                Err(error) => failed = Some(error),
            }
        }
        self.rounds += 1;
        pending.extend(self.backlog.drain(..));
        pending.sort_by_key(|head| std::cmp::Reverse(head.at));
        let mut left = budget.bodies;
        // A body is read a little beyond the end of what was asked, so that a fault that
        // began just before it is read whole; what begins beyond it is left for its round.
        let until = bounds.to + BEYOND;
        loop {
            // Each pass sorts what is pending: what is known is counted, and of what is not,
            // one head for each sign is read on from. What that gives sorts the rest.
            let (mut fetch, mut wait) = (Vec::new(), Vec::new());
            let mut asked: HashSet<(String, u64)> = HashSet::new();
            let held = self.pair(&mut pending);
            for head in pending.drain(..) {
                if held.contains(&(head.at, hash(&head.text))) {
                    wait.push(head);
                    continue;
                }
                match self.sort(&head) {
                    Sorted::Done => {}
                    Sorted::Fetch(group) => {
                        let first = group.is_none_or(|group| asked.insert(group));
                        if first && fetch.len() < left { fetch.push(head) } else { wait.push(head) }
                    }
                }
            }
            pending = wait;
            if fetch.is_empty() {
                break;
            }
            left -= fetch.len();
            // A few lines after a head say whether anything follows it at all; most faults
            // are whole within a few dozen; the longest need all that the budget allows. So
            // each is asked for the least first, and for more only where what came ended in
            // the middle of a fault. A head that says by itself that a fault begins is asked
            // for a few dozen at once.
            let sizes = [PEEK.min(budget.lines), SHORT.min(budget.lines), budget.lines];
            let begins = |head: &Head| {
                let lines = unwrap_lines(&head.text);
                lines.iter().any(|line| line.trim() == TRACEBACK || line.starts_with("panic: "))
            };
            let mut asking: Vec<(Head, usize)> = fetch
                .into_iter()
                .map(|head| {
                    let size = begins(&head) as usize;
                    (head, size)
                })
                .collect();
            for (size, lines) in sizes.into_iter().enumerate() {
                let (now, later): (Vec<_>, Vec<_>) = asking.into_iter().partition(|(_, at)| *at == size);
                asking = later;
                let heads: Vec<Head> = now.into_iter().map(|(head, _)| head).collect();
                if heads.is_empty() {
                    continue;
                }
                let bodies = self.lake.bodies(&heads, lines, until);
                for (head, body) in heads.into_iter().zip(bodies) {
                    match body {
                        Ok(entries)
                            if lines < budget.lines && entries.len() >= lines && unfinished(&head, &entries) =>
                        {
                            self.seen.bodies += 1;
                            self.seen.lines += entries.len() as u64;
                            asking.push((head, size + 1));
                        }
                        Ok(entries) => self.take(&head, &entries, bounds.to),
                        Err(error) => {
                            failed = Some(error);
                            pending.push(head);
                        }
                    }
                }
            }
            // With no asking left, one more pass still sorts what waited: what the last
            // readings taught is counted now, and only what is still unknown waits on.
            if failed.is_some() {
                break;
            }
        }
        // What could not be read on from in this round waits for the next, the newest first;
        // of more than can wait, the oldest are given up.
        pending.sort_by_key(|head| std::cmp::Reverse(head.at));
        self.seen.unread += pending.len().saturating_sub(BACKLOG) as u64;
        pending.truncate(BACKLOG);
        self.backlog = pending.into();
        self.slide(bounds);
        Ok(Round { deltas: self.changes(), tally: self.tally(bounds), failed })
    }

    /// Takes heads that came from the store in among those that wait. One that is there
    /// already, because a stretch was asked for again from a moment that had been read, is
    /// not taken twice. For a store that cannot count, each head taken is counted.
    fn bring(&mut self, heads: Vec<Head>, pending: &mut Vec<Head>) {
        let me = |head: &Head| (head.stream.clone(), head.at, hash(&head.text));
        let mut known: HashSet<(String, Nanos, u64)> = pending.iter().chain(&self.backlog).map(me).collect();
        for head in heads {
            let dealt =
                self.streams.get(&head.stream).is_some_and(|handled| handled.set.contains(&id(head.at, &head.text)));
            if dealt || !known.insert(me(&head)) {
                continue;
            }
            self.seen.heads += 1;
            if self.uncounted {
                let step = head.at.div_euclid(self.step);
                *self.counted.entry(head.key.clone()).or_default().entry(step).or_default() += 1;
            }
            pending.push(head);
        }
    }

    /// Tracebacks all begin with the same line, so the beginning of one does not say which
    /// fault it is; the line it ends with does. Where the first line at the margin after a
    /// beginning, in the same stream and within a moment, is known as the end of a fault,
    /// that fault is counted and neither line is looked at again. Where it is not yet known,
    /// it is held back until the traceback has been read: it is given here, by its moment
    /// and what it says.
    fn pair(&mut self, pending: &mut Vec<Head>) -> HashSet<(Nanos, u64)> {
        let mut held = HashSet::new();
        let mut order: Vec<usize> = (0..pending.len()).collect();
        order.sort_by(|one, other| {
            (&pending[*one].stream, pending[*one].at).cmp(&(&pending[*other].stream, pending[*other].at))
        });
        // What each head says at the margin, if anything; one that is dealt with says nothing.
        let says: Vec<Option<String>> = pending
            .iter()
            .map(|head| {
                let dealt = self
                    .streams
                    .get(&head.stream)
                    .is_some_and(|handled| handled.set.contains(&id(head.at, &head.text)));
                let lines = unwrap_lines(&head.text);
                (!dealt && lines.len() == 1).then(|| lines.into_iter().find(|line| announces(line))).flatten()
            })
            .collect();
        let mut paired = vec![false; pending.len()];
        for (place, &begin) in order.iter().enumerate() {
            if says[begin].as_deref().map(str::trim) != Some(TRACEBACK) {
                continue;
            }
            // The next line at the margin of the same stream that came as a head.
            let mut after =
                order[place + 1..].iter().copied().take_while(|next| pending[*next].stream == pending[begin].stream);
            let Some(end) = after.find(|next| says[*next].is_some()) else {
                continue;
            };
            let (first, last) = (&pending[begin], &pending[end]);
            let line = says[end].as_deref().unwrap_or_default();
            if last.at - first.at > PAIRED || line.trim() == TRACEBACK {
                continue;
            }
            let known = self.things.get(&first.key).and_then(|thing| match thing.signs.get(&sign(line)) {
                Some(Sign::Closes(mark)) if thing.marks.contains_key(mark) => Some(*mark),
                _ => None,
            });
            match known {
                Some(mark) => {
                    let handled = self.streams.entry(first.stream.clone()).or_default();
                    handled.add(id(first.at, &first.text));
                    handled.add(id(last.at, &last.text));
                    let (key, at) = (first.key.clone(), first.at);
                    self.seen.signed += 1;
                    self.again(&key, mark, at);
                    (paired[begin], paired[end]) = (true, true);
                }
                None => {
                    held.insert(id(last.at, &last.text));
                }
            }
        }
        let mut at = 0;
        pending.retain(|_| {
            at += 1;
            !paired[at - 1]
        });
        held
    }

    /// Decides what is to be done with a head, and does it where nothing has to be asked.
    fn sort(&mut self, head: &Head) -> Sorted {
        let (rounds, me) = (self.rounds, id(head.at, &head.text));
        let handled = self.streams.entry(head.stream.clone()).or_default();
        handled.used = rounds;
        if handled.set.contains(&me) {
            return Sorted::Done;
        }
        let lines = unwrap_lines(&head.text);
        // An entry of more than a line may hold the whole fault: a shipper joined its lines,
        // or a logger wrote it as one event. Then there is nothing to read on.
        if lines.len() > 1 {
            let whole: Vec<Entry> = vec![Entry { at: head.at, text: head.text.clone() }];
            let found = read(&whole).found;
            if !found.is_empty() {
                handled.add(me);
                for found in found {
                    self.record(&head.key, found.fault, head.at);
                }
                return Sorted::Done;
            }
        }
        let Some(line) = lines.iter().find(|line| announces(line)) else {
            // The store gave it for a word it holds; it is a call, a line of code or a cause.
            handled.add(me);
            self.seen.nothing += 1;
            return Sorted::Done;
        };
        // A traceback has to be read to know which fault it is. One of a thing is read at a
        // time: what it ends with may tell the others without their being read.
        if line.trim() == TRACEBACK {
            return Sorted::Fetch(Some((head.key.clone(), 0)));
        }
        let mark = sign(line);
        let thing = self.things.entry(head.key.clone()).or_default();
        match thing.signs.get_mut(&mark) {
            Some(Sign::Fault(fault)) if thing.marks.contains_key(fault) => {
                let fault = *fault;
                handled.add(me);
                self.seen.signed += 1;
                self.again(&head.key, fault, head.at);
                Sorted::Done
            }
            // The end of a traceback whose beginning was dealt with, or never came.
            Some(Sign::Closes(_)) => {
                handled.add(me);
                self.seen.nothing += 1;
                Sorted::Done
            }
            Some(Sign::Nothing(times)) => {
                *times += 1;
                if *times % AGAIN == 0 {
                    return Sorted::Fetch(Some((head.key.clone(), mark)));
                }
                handled.add(me);
                self.seen.nothing += 1;
                Sorted::Done
            }
            _ => Sorted::Fetch(Some((head.key.clone(), mark))),
        }
    }

    /// Takes in what a stream printed from a head on. What was announced at or after the end
    /// of the stretch that was asked for is not taken: its head comes with a later round.
    fn take(&mut self, head: &Head, entries: &[Entry], end: Nanos) {
        self.seen.bodies += 1;
        self.seen.lines += entries.len() as u64;
        let me = id(head.at, &head.text);
        let read = read(entries);
        let mut own = false;
        for found in read.found {
            let entry = &entries[found.entry];
            if entry.at >= end {
                continue;
            }
            let announcer = id(entry.at, &entry.text);
            own |= announcer == me;
            let mark = found.fault.mark();
            // A head that was counted by its sign before its body was read is not counted
            // again; any other fault in what was read is.
            let fresh = self.streams.entry(head.stream.clone()).or_default().add(announcer);
            if fresh {
                self.record(&head.key, found.fault, entry.at);
            }
            let thing = self.things.entry(head.key.clone()).or_default();
            if announces(&found.line) && found.line.trim() != TRACEBACK {
                thing.learn(sign(&found.line), Sign::Fault(mark));
            }
            if let Some(closing) = found.closing.filter(|closing| announces(closing)) {
                thing.learn(sign(&closing), Sign::Closes(mark));
            }
        }
        let handled = self.streams.entry(head.stream.clone()).or_default();
        handled.add(me);
        for (entry, settled) in entries.iter().zip(&read.settled) {
            if *settled && entry.at < end && worded(&entry.text) {
                handled.add(id(entry.at, &entry.text));
            }
        }
        let thing = self.things.entry(head.key.clone()).or_default();
        for (entry, line) in read.nothing {
            if entries[entry].at < end && !thing.signs.contains_key(&sign(&line)) {
                thing.learn(sign(&line), Sign::Nothing(1));
            }
        }
        // The head itself announced nothing, if what follows it was read and no fault began
        // at it.
        let said = unwrap_lines(&head.text).into_iter().find(|line| announces(line));
        let judged = !own && followed(head, entries);
        if let Some(line) = said.filter(|line| judged && line.trim() != TRACEBACK) {
            let mark = sign(&line);
            if !matches!(thing.signs.get(&mark), Some(Sign::Nothing(_))) {
                thing.signs.remove(&mark);
                thing.learnt.retain(|learnt| *learnt != mark);
                thing.learn(mark, Sign::Nothing(1));
            }
        }
    }

    /// Counts a fault that was read, at the moment it was announced.
    fn record(&mut self, key: &str, fault: Fault, at: Nanos) {
        let thing = self.things.entry(key.to_string()).or_default();
        let mark = fault.mark();
        let slot = match thing.marks.get(&mark) {
            Some(slot) => *slot,
            None => {
                // A new fault takes a new place, or the place of one that is no longer seen.
                let free = thing.kept.iter().position(|kept| !kept.live);
                let Some(slot) = (thing.kept.len() < MOST).then_some(thing.kept.len()).or(free) else {
                    self.seen.others += 1;
                    return;
                };
                let kept = Kept { fault, mark, seen: BTreeMap::new(), first: at, last: at, live: false, told: None };
                if slot == thing.kept.len() {
                    thing.kept.push(kept);
                } else {
                    let old = std::mem::replace(&mut thing.kept[slot], kept);
                    thing.marks.remove(&old.mark);
                }
                thing.marks.insert(mark, slot);
                slot
            }
        };
        self.count(key, slot, at);
    }

    /// Counts a fault that is known by its mark, seen again.
    fn again(&mut self, key: &str, mark: u64, at: Nanos) {
        if let Some(slot) = self.things.get(key).and_then(|thing| thing.marks.get(&mark).copied()) {
            self.count(key, slot, at);
        }
    }

    fn count(&mut self, key: &str, slot: usize, at: Nanos) {
        let step = self.step;
        let Some(kept) = self.things.get_mut(key).and_then(|thing| thing.kept.get_mut(slot)) else {
            return;
        };
        if !kept.live {
            (kept.first, kept.last, kept.live, kept.told) = (at, at, true, None);
        }
        *kept.seen.entry(at.div_euclid(step)).or_default() += 1;
        (kept.first, kept.last) = (kept.first.min(at), kept.last.max(at));
        self.dirty.insert(key.to_string());
    }

    /// Lets go of what lies before the stretch that is shown, where the stretch moves.
    fn slide(&mut self, bounds: Slice) {
        if !self.window.follows() {
            return;
        }
        let floor = bounds.from.div_euclid(self.step);
        for (key, thing) in &mut self.things {
            for (slot, kept) in thing.kept.iter_mut().enumerate().filter(|(_, kept)| kept.live) {
                let before = kept.seen.len();
                kept.seen = kept.seen.split_off(&floor);
                if kept.seen.is_empty() {
                    kept.live = false;
                    self.gone.push(format!("{key}/{}{slot}", self.prefix));
                } else if kept.seen.len() != before {
                    // Its first seeing lies before the stretch: what is said is the first
                    // within it, as near as a step tells.
                    let first = kept.seen.keys().next().map_or(kept.first, |step| step * self.step);
                    kept.first = kept.first.max(first);
                    self.dirty.insert(key.clone());
                }
            }
        }
        for steps in self.counted.values_mut() {
            *steps = steps.split_off(&floor);
        }
        self.counted.retain(|_, steps| !steps.is_empty());
        let counted = &self.counted;
        self.things.retain(|key, thing| counted.contains_key(key) || thing.kept.iter().any(|kept| kept.live));
        if self.rounds.is_multiple_of(64) {
            let rounds = self.rounds;
            self.streams.retain(|_, handled| handled.used + IDLE > rounds);
        }
    }

    /// What there is to tell the world: a fault that is new or was seen again whole, with its
    /// count and when it was first and last seen; a fault that is no longer seen, gone.
    fn changes(&mut self) -> Vec<Delta> {
        let mut out: Vec<Delta> = std::mem::take(&mut self.gone).into_iter().map(Delta::remove).collect();
        // A world may have lost what it was told: the thing a fault is of went and came
        // again. So every fault is told again now and then; a world that has it ignores it.
        let all = self.rounds.is_multiple_of(RETOLD);
        let dirty = std::mem::take(&mut self.dirty);
        for (key, thing) in &mut self.things {
            if !all && !dirty.contains(key) {
                continue;
            }
            for (slot, kept) in thing.kept.iter_mut().enumerate().filter(|(_, kept)| kept.live) {
                let now = (kept.times(), kept.last);
                if !all && kept.told == Some(now) {
                    continue;
                }
                kept.told = Some(now);
                let fault = Fault { times: now.0, ..kept.fault.clone() };
                let mut deltas = fault.deltas(key, &format!("{}{slot}", self.prefix), None);
                if let Some(Delta::Put(thing)) = deltas.first_mut() {
                    thing.attrs.insert("first seen".into(), format!("{} UTC", utc(kept.first / MILLI)));
                    thing.attrs.insert("last seen".into(), format!("{} UTC", utc(kept.last / MILLI)));
                }
                out.extend(deltas);
            }
        }
        out
    }

    /// The count through time as it stands, if it is not what was last told.
    fn tally(&mut self, bounds: Slice) -> Option<Tally> {
        let first = bounds.from.div_euclid(self.step);
        let steps = ((bounds.to - 1).div_euclid(self.step) - first + 1).max(0) as usize;
        let dense = |seen: &mut dyn Iterator<Item = (i64, u64)>| {
            let mut counts = vec![0u32; steps];
            for (step, count) in seen {
                if let Some(place) = usize::try_from(step - first).ok().filter(|place| *place < steps) {
                    counts[place] = u32::try_from(count).unwrap_or(u32::MAX);
                }
            }
            counts
        };
        let mut of: Vec<(String, Vec<u32>)> = Vec::new();
        let mut counted = 0;
        for (key, seen) in &self.counted {
            counted += seen.values().sum::<u64>();
            of.push((key.clone(), dense(&mut seen.iter().map(|(step, count)| (*step, *count)))));
        }
        for (key, thing) in &self.things {
            for (slot, kept) in thing.kept.iter().enumerate().filter(|(_, kept)| kept.live) {
                let seen = &mut kept.seen.iter().map(|(step, count)| (*step, u64::from(*count)));
                of.push((format!("{key}/{}{slot}", self.prefix), dense(seen)));
            }
        }
        self.seen.counted = counted;
        let seen = self.seen();
        // A store that counts has counted all there is. Heads that were counted in its place
        // are all there is once none are left behind and none were given up.
        let whole = self.whole && !(self.uncounted && (self.lost || !self.gaps.is_empty()));
        let least = if whole { "" } else { "at least " };
        let mut note = format!("{least}{counted} in the store, {} brought over", seen.heads);
        if seen.bodies > 0 {
            note.push_str(&format!(", {} read on from", seen.bodies));
        }
        if seen.unread > 0 {
            note.push_str(&format!(", {} not read", seen.unread));
        }
        if seen.waiting > 0 {
            note.push_str(&format!(", {} waiting", seen.waiting));
        }
        if let Some(gap) = self.gaps.last() {
            note.push_str(&format!(", reading back from {}", clock(gap.to / MILLI)));
        }
        let tally = Tally {
            what: "lines that may announce a fault".into(),
            from: first * self.step / MILLI,
            step: self.step / MILLI,
            steps: steps as u32,
            of,
            follows: self.window.follows(),
            whole,
            note,
        };
        if self.told.as_ref() == Some(&tally) {
            return None;
        }
        self.told = Some(tally.clone());
        Some(tally)
    }
}
