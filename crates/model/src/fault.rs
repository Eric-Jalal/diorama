//! What a program says when it breaks: an exception or a panic, with the calls it broke in,
//! read out of what the program printed. Four ways of printing one are understood: Java's,
//! Python's, Go's and Node's.

use crate::{Arrange, Delta, Entity, Kind, Status};
use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};

/// The kind of a fault as a thing in a world, and of a call in its stack.
pub const FAULT: &str = "fault";
pub const FRAME: &str = "frame";

/// One call in the stack a program broke in.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The function or method, as the program names it.
    pub function: String,
    pub file: String,
    pub line: u32,
    /// The line of code, where the program printed it.
    pub code: Option<String>,
    /// Whether it is the program's own code, and not a library's or the runtime's.
    pub own: bool,
}

/// An exception or a panic.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    /// What was thrown, as the program names it.
    pub kind: String,
    pub message: String,
    /// The calls it broke in: the one that threw first, the one that began it all last.
    pub frames: Vec<Frame>,
    /// What it was caused by at the root, where the program said.
    pub cause: Option<String>,
    /// How many times it was printed.
    pub times: u32,
}

/// Paths and names that are a library's or a runtime's.
const THEIR_FILES: [&str; 8] = [
    "node_modules/",
    "site-packages/",
    "dist-packages/",
    "/usr/lib/",
    "/usr/local/go/",
    "/go/pkg/mod/",
    "node:internal",
    "/runtime/",
];
const THEIR_CODE: [&str; 13] = [
    "java.",
    "javax.",
    "jdk.",
    "sun.",
    "kotlin.",
    "scala.",
    "org.springframework.",
    "org.apache.",
    "org.hibernate.",
    "io.netty.",
    "com.zaxxer.",
    "runtime.",
    "panic",
];

fn own(function: &str, file: &str) -> bool {
    let theirs =
        THEIR_FILES.iter().any(|path| file.contains(path)) || THEIR_CODE.iter().any(|name| function.starts_with(name));
    !theirs && !file.is_empty()
}

fn frame(function: &str, file: &str, line: u32) -> Frame {
    Frame { function: function.to_string(), file: file.to_string(), line, code: None, own: own(function, file) }
}

/// A place as `path:line` or `path:line:column`: the path, and the line if there is one.
fn place(text: &str) -> (&str, u32) {
    let number = |part: &str| part.parse::<u32>().ok();
    let Some((before, last)) = text.rsplit_once(':').and_then(|(before, last)| Some((before, number(last)?))) else {
        return (text, 0);
    };
    // A column may follow the line: then the number before it is the line.
    match before.rsplit_once(':').and_then(|(path, line)| Some((path, number(line)?))) {
        Some(found) => found,
        None => (before, last),
    }
}

/// A line of a Java or a Node stack: `at a.b.C.m(File.java:12)`, `at fn (/x/y.js:10:5)`,
/// `at /x/y.js:10:5`.
fn called(line: &str) -> Option<Frame> {
    // A call is set in from the margin, and one without a name has at least a line number:
    // a sentence that begins with "at" is neither.
    let rest = line.strip_prefix([' ', '\t'])?.trim().strip_prefix("at ")?;
    let rest = rest.strip_prefix("async ").unwrap_or(rest);
    // Some loggers say after a call which archive it is from, in square brackets: that is
    // no part of the call.
    let rest = [") ~[", ") ["].iter().find_map(|from| rest.rfind(from)).map_or(rest, |at| &rest[..=at]);
    let Some(inner) = rest.strip_suffix(')') else {
        let (file, line) = place(rest);
        return (line > 0).then(|| frame("", file, line));
    };
    let open = inner.rfind('(')?;
    let (function, spot) = (inner[..open].trim(), &inner[open + 1..]);
    let (file, line) = place(spot);
    // Java says where a method has no source: that is no file.
    let file = if line == 0 && !file.contains('/') && !file.contains('.') { "" } else { file };
    Some(frame(function, file, line))
}

/// What a line that announces an exception says was thrown, and its message. What was thrown
/// is the name that announces: the word that ends as a thrown name does and is followed as
/// one is, wherever it stands in the line; a logger may have written a good deal before it,
/// and a code in brackets may stand between it and its message. A line with no such name is
/// read as a name, a colon and a message.
fn thrown(line: &str) -> (String, String) {
    let line = line.trim();
    if let Some(end) = named(line) {
        let begins = line[..end].char_indices().rev().find(|(_, letter)| letter.is_whitespace());
        let kind = &line[begins.map_or(0, |(at, letter)| at + letter.len_utf8())..end];
        let after = line[end..].trim_start();
        let coded = after.strip_prefix('[').and_then(|code| code.split_once(']'));
        let after = coded.map_or(after, |(_, after)| after.trim_start());
        return (kind.to_string(), after.strip_prefix(':').unwrap_or("").trim().to_string());
    }
    let line = match line.strip_prefix("Exception in thread \"") {
        Some(rest) => rest.split_once("\" ").map_or(rest, |(_, after)| after),
        None => line,
    };
    let (name, message) = line.split_once(": ").unwrap_or((line.trim_end_matches(':'), ""));
    let kind = name.split_whitespace().last().unwrap_or(name);
    (kind.to_string(), message.trim().to_string())
}

/// What Java and Node name what they throw ends in one of these, by convention; and both
/// print the name followed by a colon and the message, by a code in brackets, or by nothing.
/// A store of logs is asked for the lines that hold such a name so followed, or one of the
/// phrases, and for no others. What is thrown under a name that ends otherwise is not found
/// so; neither is a name printed in some other way.
pub const THROWN: [&str; 2] = ["Exception", "Error"];

/// What announces a fault wherever it stands in a line: how Java begins the line of an
/// exception nothing caught, what Python prints over every traceback, what Go prints of a
/// panic.
pub const PHRASES: [&str; 3] = ["Exception in thread", "Traceback (most recent call last):", "panic: "];

/// What a line begins with when it goes on with a fault that was announced before it: what
/// the fault was caused by, or, where the cause is printed first, what it was wrapped by.
pub const CONTINUES: [&str; 2] = ["Caused by: ", "Wrapped by: "];

/// Where in a text the first name ends that ends as what is thrown is named and is followed
/// as such a name is when it is printed: by a colon, by a code in square brackets, or by the
/// end of its line. In a line that came wrapped in JSON the end of a line is written as a
/// backslash and a letter, and the end of a text as a quote; wrapped twice, as two
/// backslashes and a letter, or a backslash and a quote; and so on.
fn named(text: &str) -> Option<usize> {
    let followed = |after: &str| {
        let escaped = after.trim_start_matches('\\');
        let wrapped = (escaped.len() < after.len() && escaped.starts_with(['n', 'r'])) || escaped.starts_with('"');
        after.starts_with(':')
            || after.starts_with(" [")
            || wrapped
            || after.lines().next().is_none_or(|rest| rest.trim().is_empty())
    };
    let ends =
        |name: &&str| text.match_indices(*name).map(|(at, _)| at + name.len()).find(|end| followed(&text[*end..]));
    THROWN.iter().filter_map(ends).min()
}

/// Whether text holds what announces a fault, anywhere in it: one of the phrases, or a name
/// that ends as what is thrown is named and is followed as such a name is when it is
/// printed. The text may be a line, an entry of several, or a line wrapped in JSON: it is
/// what a store that knows nothing of lines can be asked for.
pub fn holds(text: &str) -> bool {
    PHRASES.iter().any(|phrase| text.contains(phrase)) || named(text).is_some()
}

/// Whether a line may announce a fault: it holds what announces one, stands at the margin,
/// and is not the cause of a fault announced before it. A line set in from the margin is a
/// call or a line of code within a fault, whatever it holds.
pub fn announces(line: &str) -> bool {
    let first = line.as_bytes().first().copied().unwrap_or(b' ');
    first != b' ' && first != b'\t' && !CONTINUES.iter().any(|word| line.starts_with(word)) && holds(line)
}

/// A number that is the same for lines that say the same of different moments and different
/// things: the line without its words that hold a digit. Two lines that announce the same
/// fault with another time, another id or another count before or in them have one sign.
/// The name of what was thrown is kept as it stands, digits and all: two exceptions of a
/// package called `v2` are two.
pub fn sign(line: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for word in line.split_whitespace().take(Reader::SIGNED) {
        let name = THROWN.iter().any(|thrown| word.contains(thrown));
        match !name && word.bytes().any(|letter| letter.is_ascii_digit()) {
            true => '#'.hash(&mut hasher),
            false => word.hash(&mut hasher),
        }
    }
    hasher.finish()
}

/// Reads the faults out of what a program printed, in the order they were first printed. One
/// that is printed again, thrown as the same thing at the same place, is counted and not
/// listed twice.
pub fn faults(log: &str) -> Vec<Fault> {
    let (mut reader, mut ledger) = (Reader::default(), Ledger::new(usize::MAX));
    for line in log.lines() {
        if let Some(fault) = reader.feed(line) {
            ledger.count(fault);
        }
    }
    if let Some(fault) = reader.finish() {
        ledger.count(fault);
    }
    ledger.kept
}

/// Where a reader is in what it reads.
#[derive(Default)]
enum Reading {
    /// Between faults.
    #[default]
    Plain,
    /// In a Python traceback: its calls so far, the first one first.
    Python(Vec<Frame>),
    /// After a Go panic was announced, waiting for the goroutine that was running.
    Panicked(String, u8),
    /// In the calls of a Go panic: a function waits for the line that says where it is.
    Go(String, Vec<Frame>, Option<String>),
    /// In a Java or a Node exception.
    Thrown { kind: String, message: String, frames: Vec<Frame>, cause: Option<String> },
}

/// Reads faults out of a stream of lines, one line at a time. It keeps the line before and the
/// fault it is in the middle of, and nothing else: however long the stream, it needs no more.
#[derive(Default)]
pub struct Reader {
    reading: Reading,
    /// The line before this one, where a fault may have been announced.
    before: String,
    /// How many times it began to read a fault.
    begun: u32,
}

impl Reader {
    /// How much of a line is kept for the next one to look back at, and how many calls of one
    /// fault: a stream that prints without end must not be kept without end.
    const KEPT: usize = 512;
    const CALLS: usize = 256;
    /// How many words of a line make its sign.
    const SIGNED: usize = 24;

    /// Whether it is between faults, with none half read.
    pub fn idle(&self) -> bool {
        matches!(self.reading, Reading::Plain)
    }

    /// How many times it began to read a fault, whether or not a fault came of it. A number
    /// that is another after a line says that the line began one: what was being read before
    /// it, if no fault was given, came to nothing.
    pub fn begun(&self) -> u32 {
        self.begun
    }

    /// Takes the next line. Gives a fault when this line shows that one has ended.
    pub fn feed(&mut self, line: &str) -> Option<Fault> {
        match std::mem::take(&mut self.reading) {
            Reading::Plain => self.plain(line),
            Reading::Python(mut frames) => {
                if line.starts_with(' ') {
                    let text = line.trim();
                    match text.strip_prefix("File \"").and_then(|rest| rest.split_once("\", line ")) {
                        Some((file, rest)) if frames.len() < Reader::CALLS => {
                            let (number, function) = rest.split_once(", in ").unwrap_or((rest, ""));
                            frames.push(frame(function, file, number.trim().parse().unwrap_or(0)));
                        }
                        Some(_) => {}
                        None => {
                            if let Some(last) = frames.last_mut().filter(|last| last.code.is_none()) {
                                last.code = Some(text.to_string());
                            }
                        }
                    }
                    self.reading = Reading::Python(frames);
                    return None;
                }
                // The first line at the margin says what was thrown, if there were calls.
                if frames.is_empty() {
                    return self.plain(line);
                }
                let (kind, message) = thrown(line);
                frames.reverse();
                Some(Fault { kind, message, frames, cause: None, times: 1 })
            }
            Reading::Panicked(message, waited) => {
                if line.starts_with("goroutine ") {
                    self.reading = Reading::Go(message, Vec::new(), None);
                    None
                } else if waited >= 6 {
                    self.plain(line)
                } else {
                    self.reading = Reading::Panicked(message, waited + 1);
                    None
                }
            }
            Reading::Go(message, mut frames, function) => match function {
                Some(function) if line.starts_with('\t') => {
                    if frames.len() < Reader::CALLS {
                        let name = function.rfind('(').map_or(function.as_str(), |open| &function[..open]);
                        let (file, number) = place(line.split_whitespace().next().unwrap_or(""));
                        frames.push(frame(name, file, number));
                    }
                    self.reading = Reading::Go(message, frames, None);
                    None
                }
                // A line that was taken for a function and is not followed by its place was no
                // call: the panic ended before it. It and this line are read as plain lines.
                Some(function) => {
                    let ended = Reader::panic(message, frames);
                    let first = self.feed(&function);
                    let second = self.feed(line);
                    ended.or(first).or(second)
                }
                None if line.trim().is_empty() => Reader::panic(message, frames),
                None => {
                    self.reading = Reading::Go(message, frames, Some(line.trim().to_string()));
                    None
                }
            },
            Reading::Thrown { kind, message, mut frames, mut cause } => {
                let text = line.trim();
                if let Some(root) = text.strip_prefix("Caused by: ") {
                    cause = Some(root.to_string());
                } else if let Some(next) = called(line) {
                    // The calls under what caused it are the same ones seen from further in.
                    if cause.is_none() && frames.len() < Reader::CALLS {
                        frames.push(next);
                    }
                } else if !(text.starts_with("... ") && text.ends_with(" more")) {
                    // Anything else ends it, and may itself announce the next.
                    self.plain(line);
                    return Some(Fault { kind, message, frames, cause, times: 1 });
                }
                self.reading = Reading::Thrown { kind, message, frames, cause };
                None
            }
        }
    }

    /// A line between faults: it begins one, or it is kept for the next line to look back at.
    /// Nearly every line of a log comes here and is done with after a few comparisons.
    fn plain(&mut self, line: &str) -> Option<Fault> {
        let first = line.as_bytes().first().copied().unwrap_or(b'\n');
        if first == b' ' || first == b'\t' {
            // Set in from the margin: a call under a line that announced what was thrown. A
            // line that says what a fault was caused by announced nothing: the reading began
            // in the middle of that fault, and what is left of it is no fault of its own.
            let announced =
                !self.before.trim().is_empty() && !CONTINUES.iter().any(|word| self.before.starts_with(word));
            if let Some(call) = called(line).filter(|_| announced) {
                let (kind, message) = thrown(&self.before);
                self.before.clear();
                self.begun = self.begun.wrapping_add(1);
                self.reading = Reading::Thrown { kind, message, frames: vec![call], cause: None };
            }
            return None;
        }
        if first == b'T' && line.trim() == "Traceback (most recent call last):" {
            self.begun = self.begun.wrapping_add(1);
            self.reading = Reading::Python(Vec::new());
        } else if first == b'p' && line.starts_with("panic: ") {
            self.begun = self.begun.wrapping_add(1);
            self.reading = Reading::Panicked(line["panic: ".len()..].trim().to_string(), 0);
        } else {
            let mut cut = line.len().min(Reader::KEPT);
            while !line.is_char_boundary(cut) {
                cut -= 1;
            }
            self.before.clear();
            self.before.push_str(&line[..cut]);
        }
        None
    }

    fn panic(message: String, frames: Vec<Frame>) -> Option<Fault> {
        (!frames.is_empty()).then(|| Fault { kind: "panic".into(), message, frames, cause: None, times: 1 })
    }

    /// The stream has ended: the fault it was in the middle of, if enough of it was read.
    pub fn finish(&mut self) -> Option<Fault> {
        self.before.clear();
        match std::mem::take(&mut self.reading) {
            Reading::Go(message, frames, _) => Reader::panic(message, frames),
            Reading::Thrown { kind, message, frames, cause } => Some(Fault { kind, message, frames, cause, times: 1 }),
            Reading::Plain | Reading::Python(_) | Reading::Panicked(..) => None,
        }
    }
}

/// Counts faults as they come. One that was seen before, thrown as the same thing at the same
/// place, is counted and not kept twice: what is kept grows with how many different faults
/// there are, not with how often they are printed. Of different faults no more than a set
/// number are kept; the rest are counted together.
pub struct Ledger {
    kept: Vec<Fault>,
    known: HashMap<u64, usize>,
    changed: BTreeSet<usize>,
    most: usize,
    others: u64,
}

impl Ledger {
    /// A ledger that keeps at most this many different faults.
    pub fn new(most: usize) -> Ledger {
        Ledger { kept: Vec::new(), known: HashMap::new(), changed: BTreeSet::new(), most, others: 0 }
    }

    /// Counts a fault. Says where it is kept, if it is.
    pub fn count(&mut self, fault: Fault) -> Option<usize> {
        let mark = fault.mark();
        let at = match self.known.get(&mark) {
            Some(&at) => {
                self.kept[at].times += fault.times;
                at
            }
            None if self.kept.len() < self.most => {
                self.known.insert(mark, self.kept.len());
                self.kept.push(fault);
                self.kept.len() - 1
            }
            None => {
                self.others += u64::from(fault.times);
                return None;
            }
        };
        self.changed.insert(at);
        Some(at)
    }

    /// The faults that are kept, in the order they were first seen.
    pub fn faults(&self) -> &[Fault] {
        &self.kept
    }

    /// How many faults came that were different from all that are kept, and were not kept.
    pub fn others(&self) -> u64 {
        self.others
    }

    /// The faults that are new or were counted again since this was last asked: where each is
    /// kept, and whether it is new.
    pub fn changed(&mut self, since: usize) -> Vec<(usize, bool)> {
        std::mem::take(&mut self.changed).into_iter().map(|at| (at, at >= since)).collect()
    }
}

impl Fault {
    /// How many calls of a fault are shown as things: the one that threw and those nearest it.
    pub const SHOWN: usize = 8;

    /// The call to look at: the nearest to the throw that is the program's own code, or the
    /// one that threw if none is.
    pub fn at(&self) -> Option<&Frame> {
        self.frames.iter().find(|frame| frame.own).or(self.frames.first())
    }

    /// A number that is the same for faults thrown as the same thing at the same place, and
    /// with next to no exceptions different for others.
    pub fn mark(&self) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.kind.hash(&mut hasher);
        if let Some(threw) = self.frames.first() {
            (&threw.function, &threw.file, threw.line).hash(&mut hasher);
        }
        hasher.finish()
    }

    /// What was thrown, without the package it is in.
    pub fn name(&self) -> &str {
        self.kind.rsplit('.').next().unwrap_or(&self.kind)
    }

    /// The fault as things in a world, under the thing that broke: the fault, and in it its
    /// calls as a stack, the one that threw on top. Where the code is kept is given as the
    /// address of the tree it was built from; each call of the program's own then says where
    /// its line is.
    pub fn deltas(&self, under: &str, name: &str, source: Option<&str>) -> Vec<Delta> {
        let key = format!("{under}/{name}");
        let mut fault = Entity::new(key.clone(), FAULT)
            .named(self.name())
            .inside(under)
            .status(Status::Error)
            .attr("thrown", &self.kind)
            .attr("message", &self.message)
            .attr("times", self.times.to_string());
        if let Some(look) = self.at() {
            fault = fault.attr("at", format!("{}:{} in {}", look.file, look.line, look.function));
        }
        if let Some(cause) = &self.cause {
            fault = fault.attr("caused by", cause);
        }
        let shown = self.frames.len().min(Fault::SHOWN);
        if self.frames.len() > shown {
            fault = fault.attr("deeper", format!("{} more calls", self.frames.len() - shown));
        }
        let look = self.at();
        let mut deltas = vec![Delta::Put(fault)];
        for (depth, call) in self.frames.iter().take(shown).enumerate() {
            // The stack is built from its foot: the call that threw has the last key.
            let status = match (depth == 0, look == Some(call), call.own) {
                (true, ..) => Status::Error,
                (false, true, _) => Status::Warn,
                (false, false, true) => Status::Unknown,
                (false, false, false) => Status::Done,
            };
            let label =
                if call.function.is_empty() { format!("{}:{}", call.file, call.line) } else { call.function.clone() };
            let mut frame = Entity::new(format!("{key}/f{:02}", shown - 1 - depth), FRAME)
                .named(label)
                .inside(key.clone())
                .status(status)
                .attr("file", &call.file)
                .attr("line", call.line.to_string())
                .attr("code of", if call.own { "the program" } else { "a library" });
            if let Some(code) = &call.code {
                frame = frame.attr("code", code);
            }
            if let (Some(source), true) = (source, call.own) {
                frame = frame.attr(
                    "source",
                    format!("{}/{}#L{}", source.trim_end_matches('/'), call.file.trim_start_matches('/'), call.line),
                );
            }
            deltas.push(Delta::Put(frame));
        }
        deltas
    }
}

/// The kinds a fault and its calls are drawn as: a fault is a small stack that stands beside
/// what broke, a call is a plate in it.
pub fn fault_kinds() -> [Kind; 2] {
    [
        Kind::new(FAULT).arrange(Arrange::Stack).size(0.3, 0.26, 0.62).color(0xE5484D).order(3),
        Kind::new(FRAME).size(0.2, 0.024, 0.5).color(0xB8C0CC),
    ]
}
