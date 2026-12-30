mod fixed;
mod lines;
mod logs;
mod pipe;
mod wrapped;

pub use fixed::Fixed;
pub use lines::Lines;
pub use logs::{Logs, Sieve};
pub use pipe::Pipe;
pub use wrapped::{CALLS, unwrap_lines, unwrapped};

use diorama_model::{Delta, Event};

#[derive(Debug, PartialEq)]
pub enum Line {
    Nothing,
    Delta(Delta),
    Event(Event),
    Unread(String),
}

pub fn read(line: &str) -> Line {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Line::Nothing;
    }
    match serde_json::from_str::<Delta>(line) {
        Ok(delta) => Line::Delta(delta),
        Err(first) => match serde_json::from_str::<Event>(line) {
            Ok(event) => Line::Event(event),
            Err(_) => Line::Unread(first.to_string()),
        },
    }
}
