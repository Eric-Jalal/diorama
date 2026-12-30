//! A lake held in memory: what a store of logs does, as far as it is asked here, with
//! nothing between. It is what the narrowing is tested and measured against, and it counts
//! what it hands over.

use crate::{Body, Budget, Counted, Entry, Head, Heads, Lake, Nanos, Slice, Spent};
use diorama_model::{PHRASES, THROWN, holds};
use std::collections::BTreeMap;

struct Stream {
    name: String,
    key: String,
    entries: Vec<Entry>,
}

#[derive(Default)]
pub struct Memory {
    streams: Vec<Stream>,
    budget: Budget,
    spent: Spent,
    failing: Option<String>,
    /// How often each question was asked, and how many entries were handed over in answer.
    pub counts: u64,
    pub heads: u64,
    pub bodies: u64,
    pub handed: u64,
    counting: bool,
    broad: bool,
    /// Whether only the reading after a head fails, and not every question.
    reading: bool,
}

/// Whether an entry holds one of the words at all: what a store gives that can be asked for
/// words and not for what follows them.
fn worded(text: &str) -> bool {
    THROWN.iter().chain(&PHRASES).any(|word| text.contains(word))
}

impl Memory {
    pub fn new() -> Memory {
        Memory { counting: true, ..Memory::default() }
    }

    pub fn with(mut self, budget: Budget) -> Memory {
        self.budget = budget;
        self
    }

    /// A store that can be asked for words and not for what follows them: it gives every
    /// entry that holds a word, as a full-text index does.
    pub fn broad(mut self) -> Memory {
        self.broad = true;
        self
    }

    /// Whether an entry is one the store gives as a head. A store that can be asked for a
    /// pattern is asked for what announces, and for entries that do not begin set in from
    /// the margin: a call or a line of code announces nothing, whatever it holds.
    fn gives(&self, text: &str) -> bool {
        if self.broad { worded(text) } else { holds(text) && !text.starts_with([' ', '\t']) }
    }

    /// A store that cannot count: its heads are counted instead.
    pub fn uncounted(mut self) -> Memory {
        self.counting = false;
        self
    }

    /// One entry more, printed to a stream by a thing. Entries of a stream are kept in the
    /// order of their moments, and of printing where the moments are the same.
    pub fn print(&mut self, stream: &str, key: &str, at: Nanos, text: &str) {
        let found = self.streams.iter().position(|held| held.name == stream);
        let held = match found {
            Some(found) => &mut self.streams[found],
            None => {
                self.streams.push(Stream { name: stream.into(), key: key.into(), entries: Vec::new() });
                self.streams.last_mut().expect("just pushed")
            }
        };
        let place = held.entries.partition_point(|entry| entry.at <= at);
        held.entries.insert(place, Entry { at, text: text.into() });
    }

    /// How many entries are held in all.
    pub fn held(&self) -> usize {
        self.streams.iter().map(|stream| stream.entries.len()).sum()
    }

    /// What one stream printed, whole.
    pub fn printed(&self, stream: &str) -> Vec<&Entry> {
        self.streams.iter().filter(|held| held.name == stream).flat_map(|held| &held.entries).collect()
    }

    /// From now on every question fails with this reason; with none, it is answered again.
    pub fn fail(&mut self, reason: Option<&str>) {
        self.failing = reason.map(String::from);
        self.reading = false;
    }

    /// From now on only what is asked after a head fails, with this reason.
    pub fn fail_reading(&mut self, reason: &str) {
        self.failing = Some(reason.into());
        self.reading = true;
    }

    fn answer(&mut self, bytes: usize, reading: bool) -> Result<(), String> {
        self.spent.asked += 1;
        match &self.failing {
            Some(reason) if reading || !self.reading => Err(reason.clone()),
            _ => {
                self.spent.received += bytes as u64;
                Ok(())
            }
        }
    }
}

impl Lake for Memory {
    fn name(&self) -> String {
        "memory".into()
    }

    fn count(&mut self, slice: Slice, step: Nanos) -> Result<Option<Counted>, String> {
        if !self.counting {
            return Ok(None);
        }
        self.counts += 1;
        let mut of: BTreeMap<(String, Nanos), u64> = BTreeMap::new();
        let mut looked = 0;
        for stream in &self.streams {
            for entry in stream.entries.iter().filter(|entry| entry.at >= slice.from && entry.at < slice.to) {
                looked += entry.text.len() as u64;
                if self.gives(&entry.text) {
                    *of.entry((stream.key.clone(), entry.at.div_euclid(step) * step)).or_default() += 1;
                }
            }
        }
        self.spent.looked += looked;
        self.answer(of.len() * 24, false)?;
        Ok(Some(Counted { of: of.into_iter().map(|((key, at), count)| (key, at, count)).collect(), whole: true }))
    }

    fn heads(&mut self, slice: Slice, most: usize, newest: bool) -> Result<Heads, String> {
        self.heads += 1;
        let mut found: Vec<Head> = Vec::new();
        for stream in &self.streams {
            for entry in stream.entries.iter().filter(|entry| entry.at >= slice.from && entry.at < slice.to) {
                self.spent.looked += entry.text.len() as u64;
                if self.gives(&entry.text) {
                    let (stream, key) = (stream.name.clone(), stream.key.clone());
                    found.push(Head { stream, key, at: entry.at, text: entry.text.clone() });
                }
            }
        }
        found.sort_by_key(|head| head.at);
        let more = found.len() > most;
        if newest {
            found.drain(..found.len().saturating_sub(most));
        } else {
            found.truncate(most);
        }
        self.answer(found.iter().map(|head| head.text.len()).sum(), false)?;
        self.handed += found.len() as u64;
        let between = found.first().zip(found.last()).map(|(oldest, newest)| (oldest.at, newest.at));
        Ok(Heads { heads: found, more, between })
    }

    fn bodies(&mut self, of: &[Head], most: usize, until: Nanos) -> Vec<Result<Body, String>> {
        let mut answers = Vec::new();
        for head in of {
            self.bodies += 1;
            let entries: Vec<Entry> = self
                .streams
                .iter()
                .filter(|stream| stream.name == head.stream)
                .flat_map(|stream| stream.entries.iter().filter(|entry| entry.at >= head.at && entry.at < until))
                .take(most)
                .cloned()
                .collect();
            let bytes: usize = entries.iter().map(|entry| entry.text.len()).sum();
            self.spent.looked += bytes as u64;
            answers.push(self.answer(bytes, true).map(|()| {
                self.handed += entries.len() as u64;
                Body::from(entries)
            }));
        }
        answers
    }

    fn budget(&self) -> Budget {
        self.budget
    }

    fn spent(&self) -> Spent {
        self.spent
    }
}
