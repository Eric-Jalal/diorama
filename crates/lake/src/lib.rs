//! Stores of logs, asked for no more than matters. A lake of logs is too much to read: what
//! is read of it here is counted where it lies, and of the lines only those that may
//! announce a fault are brought over, and then, once for each fault that is new, the lines
//! that follow one. How much there is in the lake decides what the store has to do, and not
//! what comes over the wire.

mod ask;
mod cloudwatch;
mod elastic;
mod follow;
mod http;
mod loki;
mod memory;
mod narrow;
mod sigv4;

pub use ask::Template;
pub use cloudwatch::{CloudWatch, pattern as cloudwatch_pattern};
pub use elastic::{Elastic, Fields};
pub use follow::Follow;
pub use http::{Answer, Call, Http, Wire, proof, refused};
pub use loki::{Loki, pattern as loki_pattern, within as loki_within};
pub use memory::Memory;
pub use narrow::{Narrow, Round, Seen, Window};
pub use sigv4::{Keys, sign, signing_key};

/// A moment, in nanoseconds since the beginning of 1970.
pub type Nanos = i64;
pub const MILLI: Nanos = 1_000_000;
pub const SECOND: Nanos = 1_000_000_000;

/// A stretch of time: from a moment on, up to another and not including it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slice {
    pub from: Nanos,
    pub to: Nanos,
}

/// One entry as a store holds it: when it was printed, and what, wrapped as it came.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub at: Nanos,
    pub text: String,
}

/// An entry that holds one of the words that announce a fault, with where it is from.
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    /// The stream it was printed to, as the store tells streams apart: what one container
    /// printed, in order. The store is asked by it for the lines that follow.
    pub stream: String,
    /// The key of the thing in the world that printed it.
    pub key: String,
    pub at: Nanos,
    pub text: String,
}

/// What a stream printed from a head on: its entries in the order printed, and whether the
/// store stopped short of what was asked for with more left to give. Fewer entries than
/// were asked for mean that the stream printed no more, unless the answer says it was cut.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Body {
    pub entries: Vec<Entry>,
    pub cut: bool,
}

impl From<Vec<Entry>> for Body {
    fn from(entries: Vec<Entry>) -> Body {
        Body { entries, cut: false }
    }
}

impl std::ops::Deref for Body {
    type Target = Vec<Entry>;

    fn deref(&self) -> &Vec<Entry> {
        &self.entries
    }
}

/// The heads of a stretch of time: as many as were asked for at most, and whether there
/// were more.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heads {
    pub heads: Vec<Head>,
    pub more: bool,
    /// The moments of the oldest and the newest entry the store gave, whether or not they
    /// were of a thing: where there is more, it lies beyond one of these. A store may give a
    /// whole page of lines that are of nothing that is shown; the asking has to go on past it.
    pub between: Option<(Nanos, Nanos)>,
}

/// What a store counted: for a thing and a step of time, how many entries hold one of the
/// words; and whether that is all of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counted {
    /// The key of the thing, the beginning of the step, and the count.
    pub of: Vec<(String, Nanos, u64)>,
    pub whole: bool,
}

/// How much a store may be asked for in one round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    /// Heads brought over at most.
    pub heads: usize,
    /// How many times the lines after a head are read.
    pub bodies: usize,
    /// How many lines are read after one head.
    pub lines: usize,
}

impl Default for Budget {
    fn default() -> Budget {
        Budget { heads: 1000, bodies: 24, lines: 300 }
    }
}

/// What asking has cost: how often the store was asked, how many bytes it answered with, and
/// how many bytes it says it looked through to answer, where it says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spent {
    pub asked: u64,
    pub received: u64,
    pub looked: u64,
}

/// A store of logs, as far as it is asked here. Three questions, each of which the store
/// answers from what it has indexed or by looking through its own chunks: none brings the
/// lake over.
pub trait Lake {
    /// What the store is called in a title.
    fn name(&self) -> String;

    /// How many entries of a stretch of time hold one of the words, by thing and by step,
    /// the steps counted from 1970. A store that cannot count says so with `None`, and its
    /// heads are counted instead.
    fn count(&mut self, slice: Slice, step: Nanos) -> Result<Option<Counted>, String>;

    /// The entries of a stretch of time that hold one of the words: the newest of them, or
    /// the oldest, and no more than so many; and whether there were more. They are given the
    /// oldest first whichever were asked for, and those of one stream and one moment in the
    /// order they were printed: two that say the same are told apart by that order alone.
    fn heads(&mut self, slice: Slice, most: usize, newest: bool) -> Result<Heads, String>;

    /// For each head, what its stream printed from the moment of the head on and before
    /// another moment: every entry, in the order printed, beginning with the first of the
    /// head's moment, and no more than so many. A store that could not come to the end of
    /// what was asked for says that the answer is cut.
    fn bodies(&mut self, of: &[Head], most: usize, until: Nanos) -> Vec<Result<Body, String>>;

    fn budget(&self) -> Budget;

    fn spent(&self) -> Spent;

    /// How long to leave between rounds: a store that allows few calls is asked less often.
    fn every(&self) -> Nanos {
        2 * SECOND
    }
}

impl<L: Lake + ?Sized> Lake for Box<L> {
    fn name(&self) -> String {
        (**self).name()
    }

    fn count(&mut self, slice: Slice, step: Nanos) -> Result<Option<Counted>, String> {
        (**self).count(slice, step)
    }

    fn heads(&mut self, slice: Slice, most: usize, newest: bool) -> Result<Heads, String> {
        (**self).heads(slice, most, newest)
    }

    fn bodies(&mut self, of: &[Head], most: usize, until: Nanos) -> Vec<Result<Body, String>> {
        (**self).bodies(of, most, until)
    }

    fn budget(&self) -> Budget {
        (**self).budget()
    }

    fn spent(&self) -> Spent {
        (**self).spent()
    }

    fn every(&self) -> Nanos {
        (**self).every()
    }
}
