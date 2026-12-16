use crate::{Line, read};
use diorama_model::{Event, Port, Source, SourceState};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TOGETHER: Duration = Duration::from_millis(25);
const GATHER: usize = 5000;

pub struct Pipe {
    command: String,
}

impl Pipe {
    pub fn new(command: impl Into<String>) -> Pipe {
        Pipe { command: command.into() }
    }
}

impl Source for Pipe {
    fn name(&self) -> String {
        let first = self.command.split_whitespace().find(|word| !word.contains('=')).unwrap_or(&self.command);
        let last = self.command.split_whitespace().last().unwrap_or(first);
        let word = if ["sh", "bash", "python3", "python", "node", "ruby"].contains(&first) { last } else { first };
        word.rsplit('/').next().unwrap_or(word).to_string()
    }

    fn run(self: Box<Self>, port: Port) {
        let name = self.name();
        let Port { events, requests } = port;
        let say = |state: SourceState| events.send(Event::State { source: name.clone(), state }).is_ok();
        let started =
            Command::new("sh").arg("-c").arg(&self.command).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
        let mut child = match started {
            Ok(child) => child,
            Err(error) => {
                say(SourceState::Failed { reason: error.to_string() });
                return;
            }
        };
        let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return;
        };
        let child = Arc::new(Mutex::new(child));
        let ending = child.clone();
        std::thread::spawn(move || {
            for request in requests {
                let asked = serde_json::to_string(&request).is_ok_and(|line| writeln!(input, "{line}").is_ok());
                if !asked || input.flush().is_err() {
                    return;
                }
            }
            if let Ok(mut child) = ending.lock() {
                let _ = child.kill();
            }
        });
        if !say(SourceState::Live) {
            return;
        }
        let (lines, heard) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if lines.send(read(&line)).is_err() {
                    return;
                }
            }
        });
        let mut unread = 0;
        while let Ok(first) = heard.recv() {
            let mut deltas = Vec::new();
            let mut alive = true;
            let mut next = Some(first);
            while let Some(line) = next {
                match line {
                    Line::Delta(delta) => deltas.push(delta),
                    Line::Event(Event::State { state, .. }) => alive &= say(state),
                    Line::Event(event) => alive &= events.send(event).is_ok(),
                    Line::Nothing => {}
                    Line::Unread(_) => unread += 1,
                }
                next = if deltas.len() < GATHER { heard.recv_timeout(TOGETHER).ok() } else { None };
            }
            if !deltas.is_empty() {
                alive &= events.send(Event::Deltas { deltas }).is_ok();
            }
            if !alive {
                break;
            }
        }
        let code = child.lock().ok().and_then(|mut child| child.wait().ok()).and_then(|status| status.code());
        let how = code.map_or("was stopped".to_string(), |code| format!("ended with {code}"));
        let lost = if unread > 0 { format!(", {unread} lines not understood") } else { String::new() };
        say(SourceState::Failed { reason: format!("the program {how}{lost}") });
    }
}
