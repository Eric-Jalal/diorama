use diorama_model::{Detail, Event, Key, Request, Source, SourceState, Tally, World, port};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub struct Feeds {
    inbox: Receiver<Event>,
    asks: Vec<Sender<Request>>,
    pub states: Vec<(String, SourceState)>,
    /// What each source that counts through time last said, by the source's name.
    pub tallies: Vec<(String, Tally)>,
}

impl Feeds {
    pub fn start(sources: Vec<Box<dyn Source>>) -> Feeds {
        let (events, inbox) = channel();
        let mut feeds = Feeds { inbox, asks: Vec::new(), states: Vec::new(), tallies: Vec::new() };
        for source in sources {
            let (port, ask) = port(events.clone());
            let name = source.name();
            feeds.states.push((name.clone(), SourceState::Connecting));
            feeds.asks.push(ask);
            let started = std::thread::Builder::new().name(name.clone()).spawn(move || source.run(port));
            if let Err(error) = started {
                feeds.note(&name, SourceState::Failed { reason: error.to_string() });
            }
        }
        feeds
    }

    pub fn drain(&mut self, world: &mut World) -> Vec<(Key, Detail)> {
        let mut details = Vec::new();
        while let Ok(event) = self.inbox.try_recv() {
            self.take(event, world, &mut details);
        }
        details
    }

    pub fn wait(&mut self, world: &mut World, patience: Duration) -> bool {
        let until = Instant::now() + patience;
        while world.is_empty() {
            match self.inbox.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(event) => self.take(event, world, &mut Vec::new()),
                Err(_) => return false,
            }
        }
        true
    }

    pub fn quiet(&mut self, world: &mut World, calm: Duration, patience: Duration) {
        let until = Instant::now() + patience;
        let mut changed = Instant::now();
        while Instant::now() < until && changed.elapsed() < calm {
            let before = world.revision();
            self.drain(world);
            if world.revision() != before {
                changed = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn ask(&self, request: Request) {
        for ask in &self.asks {
            let _ = ask.send(request.clone());
        }
    }

    fn take(&mut self, event: Event, world: &mut World, details: &mut Vec<(Key, Detail)>) {
        match event {
            Event::Deltas { deltas } => {
                world.apply_all(deltas);
            }
            Event::Detail { key, detail } => details.push((key, detail)),
            Event::State { source, state } => self.note(&source, state),
            Event::Tally { source, tally } => match self.tallies.iter_mut().find(|(name, _)| *name == source) {
                Some(entry) => entry.1 = tally,
                None => self.tallies.push((source, tally)),
            },
        }
    }

    fn note(&mut self, source: &str, state: SourceState) {
        match self.states.iter_mut().find(|(name, _)| name == source) {
            Some(entry) => entry.1 = state,
            None => self.states.push((source.to_string(), state)),
        }
    }
}
