//! What a program says when it breaks: an exception or a panic, with the calls it broke in,
//! read out of what the program printed. Four ways of printing one are understood: Java's,
//! Python's, Go's and Node's.

use crate::{Arrange, Delta, Entity, Kind, Status};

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

/// What a line that announces an exception says was thrown, and its message.
fn thrown(line: &str) -> (String, String) {
    let line = line.trim();
    let line = match line.strip_prefix("Exception in thread \"") {
        Some(rest) => rest.split_once("\" ").map_or(rest, |(_, after)| after),
        None => line,
    };
    let (name, message) = line.split_once(": ").unwrap_or((line.trim_end_matches(':'), ""));
    let kind = name.split_whitespace().last().unwrap_or(name);
    (kind.to_string(), message.trim().to_string())
}

/// Reads the faults out of what a program printed, in the order they were first printed. One
/// that is printed again, thrown as the same thing at the same place, is counted and not
/// listed twice.
pub fn faults(log: &str) -> Vec<Fault> {
    let lines: Vec<&str> = log.lines().collect();
    let mut found: Vec<Fault> = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let read = python(&lines, at).or_else(|| go(&lines, at)).or_else(|| java(&lines, at));
        match read {
            Some((fault, next)) => {
                let same =
                    |known: &&mut Fault| known.kind == fault.kind && known.frames.first() == fault.frames.first();
                match found.iter_mut().find(same) {
                    Some(known) => known.times += 1,
                    None => found.push(fault),
                }
                at = next;
            }
            None => at += 1,
        }
    }
    found
}

/// A Python traceback: the calls from the first to the one that threw, each with its line of
/// code under it, and then what was thrown.
fn python(lines: &[&str], start: usize) -> Option<(Fault, usize)> {
    if lines[start].trim() != "Traceback (most recent call last):" {
        return None;
    }
    let mut frames: Vec<Frame> = Vec::new();
    let mut at = start + 1;
    while at < lines.len() && lines[at].starts_with(' ') {
        let line = lines[at].trim();
        match line.strip_prefix("File \"").and_then(|rest| rest.split_once("\", line ")) {
            Some((file, rest)) => {
                let (number, function) = rest.split_once(", in ").unwrap_or((rest, ""));
                frames.push(frame(function, file, number.trim().parse().unwrap_or(0)));
            }
            None => {
                if let Some(last) = frames.last_mut().filter(|last| last.code.is_none()) {
                    last.code = Some(line.to_string());
                }
            }
        }
        at += 1;
    }
    let (kind, message) = thrown(lines.get(at).filter(|_| !frames.is_empty())?);
    frames.reverse();
    Some((Fault { kind, message, frames, cause: None, times: 1 }, at + 1))
}

/// A Go panic: what it says, then the calls of the goroutine that was running, each a line
/// with the function and a line with the place.
fn go(lines: &[&str], start: usize) -> Option<(Fault, usize)> {
    let message = lines[start].trim().strip_prefix("panic: ")?;
    let running = (start + 1..lines.len().min(start + 8)).find(|&at| lines[at].starts_with("goroutine "))?;
    let mut frames = Vec::new();
    let mut at = running + 1;
    while at + 1 < lines.len() && !lines[at].trim().is_empty() && lines[at + 1].starts_with('\t') {
        let function = lines[at].trim();
        let function = function.rfind('(').map_or(function, |open| &function[..open]);
        let spot = lines[at + 1].split_whitespace().next().unwrap_or("");
        let (file, line) = place(spot);
        frames.push(frame(function, file, line));
        at += 2;
    }
    (!frames.is_empty())
        .then(|| (Fault { kind: "panic".into(), message: message.to_string(), frames, cause: None, times: 1 }, at))
}

/// A Java or a Node exception: a line that says what was thrown, then the calls from the one
/// that threw, each beginning with `at`. Java goes on with what caused it.
fn java(lines: &[&str], start: usize) -> Option<(Fault, usize)> {
    let first = lines.get(start + 1).and_then(|line| called(line))?;
    if called(lines[start]).is_some() || lines[start].trim().is_empty() {
        return None;
    }
    let (kind, message) = thrown(lines[start]);
    let (mut frames, mut cause, mut caused) = (vec![first], None, false);
    let mut at = start + 2;
    while let Some(whole) = lines.get(at) {
        let line = whole.trim();
        if let Some(root) = line.strip_prefix("Caused by: ") {
            (cause, caused) = (Some(root.to_string()), true);
        } else if let Some(next) = called(whole) {
            // The calls under what caused it are the same ones seen from further in.
            if !caused {
                frames.push(next);
            }
        } else if !(line.starts_with("... ") && line.ends_with(" more")) {
            break;
        }
        at += 1;
    }
    Some((Fault { kind, message, frames, cause, times: 1 }, at))
}

impl Fault {
    /// How many calls of a fault are shown as things: the one that threw and those nearest it.
    pub const SHOWN: usize = 8;

    /// The call to look at: the nearest to the throw that is the program's own code, or the
    /// one that threw if none is.
    pub fn at(&self) -> Option<&Frame> {
        self.frames.iter().find(|frame| frame.own).or(self.frames.first())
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
