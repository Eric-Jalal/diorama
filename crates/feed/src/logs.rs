//! Logs at volume. The lines of many things come in, each with the key of the thing that
//! printed it; for each thing a reader goes through its lines once and a ledger counts the
//! faults it finds. What goes on to the world is small and paced: a new fault whole, a fault
//! seen again as its count alone, and no more often than ten times a second. How much is
//! printed decides how long the reading takes, and nothing else.

use crate::unwrapped;
use diorama_model::{Delta, Ledger, Port, Reader, Source, SourceState};
use std::collections::{BTreeSet, HashMap};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// What is kept of one thing's lines: where its reader is, what was counted, and how many of
/// its faults the world has been told of.
struct Stream {
    reader: Reader,
    ledger: Ledger,
    told: usize,
}

/// Takes the lines of many things and sifts the faults out of them.
#[derive(Default)]
pub struct Sieve {
    things: HashMap<String, Stream>,
    changed: BTreeSet<String>,
    lines: u64,
    bytes: u64,
}

impl Sieve {
    /// How many different faults are kept for one thing.
    pub const MOST: usize = 16;

    /// Takes one line that a thing printed.
    pub fn take(&mut self, key: &str, line: &str) {
        self.lines += 1;
        self.bytes += line.len() as u64 + 1;
        if !self.things.contains_key(key) {
            let stream = Stream { reader: Reader::default(), ledger: Ledger::new(Sieve::MOST), told: 0 };
            self.things.insert(key.to_string(), stream);
        }
        let Some(stream) = self.things.get_mut(key) else {
            return;
        };
        if let Some(fault) = stream.reader.feed(line)
            && stream.ledger.count(fault).is_some()
            && !self.changed.contains(key)
        {
            self.changed.insert(key.to_string());
        }
    }

    /// The streams have ended: what each reader was in the middle of is counted.
    pub fn finish(&mut self) {
        for (key, stream) in &mut self.things {
            if let Some(fault) = stream.reader.finish()
                && stream.ledger.count(fault).is_some()
            {
                self.changed.insert(key.clone());
            }
        }
    }

    /// What there is to tell the world since it was last told: a new fault whole, as a stack
    /// under the thing that printed it; a fault that was seen again as itself alone, with its
    /// new count.
    pub fn changes(&mut self) -> Vec<Delta> {
        let mut out = Vec::new();
        for key in std::mem::take(&mut self.changed) {
            let Some(stream) = self.things.get_mut(&key) else {
                continue;
            };
            for (at, new) in stream.ledger.changed(stream.told) {
                let whole = stream.ledger.faults()[at].deltas(&key, &format!("fault-{at}"), None);
                out.extend(whole.into_iter().take(if new { usize::MAX } else { 1 }));
            }
            stream.told = stream.ledger.faults().len();
        }
        out
    }

    /// How many lines and how many bytes were taken.
    pub fn seen(&self) -> (u64, u64) {
        (self.lines, self.bytes)
    }

    /// How many things printed something, and how many different faults are kept in all.
    pub fn kept(&self) -> (usize, usize) {
        (self.things.len(), self.things.values().map(|stream| stream.ledger.faults().len()).sum())
    }
}

/// A file of log lines, read as it grows. Either every line is one thing's, or each line
/// begins with the key of the thing that printed it and a tab.
pub struct Logs {
    path: PathBuf,
    thing: Option<String>,
}

impl Logs {
    /// How often the world is told, at most, and how long to wait for a file to grow.
    const PACE: Duration = Duration::from_millis(100);
    const WAIT: Duration = Duration::from_millis(200);

    /// A file whose lines each begin with the key of the thing that printed them, and a tab.
    pub fn keyed(path: impl Into<PathBuf>) -> Logs {
        Logs { path: path.into(), thing: None }
    }

    /// A file in which every line is one thing's.
    pub fn of(thing: impl Into<String>, path: impl Into<PathBuf>) -> Logs {
        Logs { path: path.into(), thing: Some(thing.into()) }
    }
}

impl Source for Logs {
    fn name(&self) -> String {
        self.path.file_name().map_or("logs".to_string(), |name| name.to_string_lossy().into_owned())
    }

    fn run(self: Box<Self>, port: Port) {
        let name = self.name();
        let file = match std::fs::File::open(&self.path) {
            Ok(file) => file,
            Err(error) => {
                port.state(&name, SourceState::Failed { reason: format!("{}: {error}", self.path.display()) });
                return;
            }
        };
        if !port.state(&name, SourceState::Live) {
            return;
        }
        let mut input = BufReader::with_capacity(1 << 20, file);
        let (mut sieve, mut line, mut told) = (Sieve::default(), Vec::<u8>::new(), Instant::now());
        loop {
            // A line is taken when it is whole: one that is still being written waits.
            let whole = match input.read_until(b'\n', &mut line) {
                Ok(_) => line.ends_with(b"\n"),
                Err(error) => {
                    port.state(&name, SourceState::Failed { reason: error.to_string() });
                    return;
                }
            };
            if whole {
                let text = String::from_utf8_lossy(&line);
                let text = text.trim_end_matches(['\n', '\r']);
                // A line may come wrapped, by a runtime, a shipper or the program's own logger:
                // the sieve is given what was printed.
                match &self.thing {
                    Some(thing) => unwrapped(text, &mut |line| sieve.take(thing, line)),
                    None => {
                        if let Some((thing, text)) = text.split_once('\t') {
                            unwrapped(text, &mut |line| sieve.take(thing, line));
                        }
                    }
                }
                line.clear();
            }
            // The world is told at a pace, however fast the lines come; and when the file has
            // been read to its end, at once, and then the file is waited on.
            let due = !whole || (sieve.seen().0 % 1024 == 0 && told.elapsed() >= Logs::PACE);
            if due {
                if !port.send(sieve.changes()) {
                    return;
                }
                told = Instant::now();
            }
            if !whole {
                std::thread::sleep(Logs::WAIT);
            }
        }
    }
}
