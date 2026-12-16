use crate::{Line, read};
use diorama_model::{Port, Source, SourceState, World};
use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, SystemTime};

pub struct Lines {
    path: PathBuf,
    period: Duration,
}

impl Lines {
    pub fn new(path: impl Into<PathBuf>) -> Lines {
        Lines { path: path.into(), period: Duration::from_millis(800) }
    }

    pub fn every(mut self, period: Duration) -> Lines {
        self.period = period;
        self
    }

    fn world(&self) -> Result<World, String> {
        written(&std::fs::read_to_string(&self.path).map_err(|error| error.to_string())?)
    }
}

/// The world that lines of text describe, or the first line that is not a change.
pub(crate) fn written(text: &str) -> Result<World, String> {
    let mut world = World::new();
    for (number, line) in text.lines().enumerate() {
        match read(line) {
            Line::Delta(delta) => {
                world.apply(delta);
            }
            Line::Nothing => {}
            Line::Event(_) => return Err(format!("line {} is an event; a file holds only changes", number + 1)),
            Line::Unread(why) => return Err(format!("line {}: {why}", number + 1)),
        }
    }
    Ok(world)
}

impl Source for Lines {
    fn name(&self) -> String {
        self.path
            .file_name()
            .map_or_else(|| self.path.display().to_string(), |name| name.to_string_lossy().into_owned())
    }

    fn run(self: Box<Self>, port: Port) {
        let name = self.name();
        let mut shown = World::new();
        let mut seen: Option<Option<SystemTime>> = None;
        loop {
            let stamp = std::fs::metadata(&self.path).and_then(|file| file.modified()).ok();
            if seen != Some(stamp) {
                seen = Some(stamp);
                let alive = match self.world() {
                    Ok(wanted) => {
                        let sent = port.send(shown.toward(&wanted));
                        shown = wanted;
                        sent && port.state(&name, SourceState::Live)
                    }
                    Err(reason) => port.state(&name, SourceState::Failed { reason }),
                };
                if !alive {
                    return;
                }
            }
            if port.requests.recv_timeout(self.period) == Err(RecvTimeoutError::Disconnected) {
                return;
            }
        }
    }
}
