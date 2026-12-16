use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Key = String;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Unknown,
    Done,
    Ok,
    Progressing,
    Warn,
    Error,
}

impl Status {
    pub fn severity(self) -> u8 {
        match self {
            Status::Unknown | Status::Done | Status::Ok => 0,
            Status::Progressing => 1,
            Status::Warn => 2,
            Status::Error => 3,
        }
    }

    pub fn worst(self, other: Status) -> Status {
        if other.severity() > self.severity() { other } else { self }
    }

    pub fn word(self) -> &'static str {
        match self {
            Status::Unknown => "unknown",
            Status::Done => "done",
            Status::Ok => "ok",
            Status::Progressing => "progressing",
            Status::Warn => "warn",
            Status::Error => "error",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub key: Key,
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Key>,
    #[serde(default)]
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load: Option<f32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attrs: BTreeMap<String, String>,
}

impl Entity {
    pub fn new(key: impl Into<Key>, kind: impl Into<String>) -> Self {
        let key = key.into();
        let name = key.rsplit('/').next().unwrap_or(&key).to_string();
        Entity { key, kind: kind.into(), name, ..Default::default() }
    }

    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    pub fn inside(mut self, parent: impl Into<Key>) -> Self {
        self.parent = Some(parent.into());
        self
    }

    pub fn status(mut self, status: Status) -> Self {
        self.status = status;
        self
    }

    pub fn load(mut self, load: f32) -> Self {
        self.load = Some(load.clamp(0.0, 1.0));
        self
    }

    pub fn attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let value = value.into();
        if !value.is_empty() {
            self.attrs.insert(name.into(), value);
        }
        self
    }

    pub fn label(&self) -> &str {
        if self.name.is_empty() { &self.key } else { &self.name }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Relation {
    pub from: Key,
    pub to: Key,
    pub kind: String,
}

impl Relation {
    pub fn new(from: impl Into<Key>, to: impl Into<Key>, kind: impl Into<String>) -> Self {
        Relation { from: from.into(), to: to.into(), kind: kind.into() }
    }

    pub fn touches(&self, key: &str) -> bool {
        self.from == key || self.to == key
    }

    pub fn other(&self, key: &str) -> &str {
        if self.from == key { &self.to } else { &self.from }
    }
}
