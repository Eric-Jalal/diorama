use crate::{Delta, Key, Tally};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{Receiver, Sender, channel};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "lowercase")]
pub enum Request {
    Detail {
        key: Key,
    },
    Open {
        key: Key,
    },
    /// Show another stretch of time: from a moment to another, in milliseconds since 1970,
    /// or with no end on to now, moving with it. Sources that know nothing of time ignore it.
    Window {
        from: i64,
        to: Option<i64>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "section", rename_all = "lowercase")]
pub enum Section {
    Fields { title: String, rows: Vec<(String, String)> },
    Text { title: String, body: String },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Detail {
    pub sections: Vec<Section>,
}

impl Detail {
    pub fn fields(mut self, title: &str, rows: Vec<(String, String)>) -> Self {
        if !rows.is_empty() {
            self.sections.push(Section::Fields { title: title.into(), rows });
        }
        self
    }

    pub fn text(mut self, title: &str, body: impl Into<String>) -> Self {
        let body = body.into();
        if !body.trim().is_empty() {
            self.sections.push(Section::Text { title: title.into(), body });
        }
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum SourceState {
    Connecting,
    Live,
    Failed { reason: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum Event {
    Deltas {
        deltas: Vec<Delta>,
    },
    Detail {
        key: Key,
        detail: Detail,
    },
    State {
        source: String,
        state: SourceState,
    },
    /// How much there was of something through a stretch of time, as the source counts it.
    Tally {
        source: String,
        tally: Tally,
    },
}

pub struct Port {
    pub events: Sender<Event>,
    pub requests: Receiver<Request>,
}

impl Port {
    pub fn send(&self, deltas: Vec<Delta>) -> bool {
        deltas.is_empty() || self.events.send(Event::Deltas { deltas }).is_ok()
    }

    pub fn state(&self, source: &str, state: SourceState) -> bool {
        self.events.send(Event::State { source: source.into(), state }).is_ok()
    }

    pub fn detail(&self, key: &str, detail: Detail) -> bool {
        self.events.send(Event::Detail { key: key.into(), detail }).is_ok()
    }

    pub fn tally(&self, source: &str, tally: Tally) -> bool {
        self.events.send(Event::Tally { source: source.into(), tally }).is_ok()
    }
}

pub fn port(events: Sender<Event>) -> (Port, Sender<Request>) {
    let (ask, requests) = channel();
    (Port { events, requests }, ask)
}

pub trait Source: Send + 'static {
    fn name(&self) -> String;
    fn run(self: Box<Self>, port: Port);
}
