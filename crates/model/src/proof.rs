//! What is known of a link, and how it is known. A link on the map is a claim: this talks to
//! that. A claim can be checked, on rungs of a ladder that each need the one below: it is
//! declared somewhere, the name it is declared with leads somewhere, something there is
//! ready to answer, nothing forbids it, and it is seen to happen. Every rung is checked by
//! reading only.

use crate::{Key, Relation};
use serde::{Deserialize, Serialize};

/// A rung of the ladder a link is checked on, the lowest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rung {
    /// Somewhere it is written that this talks to that: in configuration, in a manifest.
    Declared,
    /// The name it is written with leads to something that exists, on a port it has.
    Resolves,
    /// Something there is ready to answer.
    Served,
    /// Nothing that is known forbids it.
    Allowed,
    /// It is seen to happen: what passes is measured, or what failed is printed.
    Seen,
}

impl Rung {
    pub const ALL: [Rung; 5] = [Rung::Declared, Rung::Resolves, Rung::Served, Rung::Allowed, Rung::Seen];

    pub fn word(self) -> &'static str {
        match self {
            Rung::Declared => "declared",
            Rung::Resolves => "resolves",
            Rung::Served => "served",
            Rung::Allowed => "allowed",
            Rung::Seen => "seen",
        }
    }
}

/// One thing known of a link: on which rung, whether it holds, where it is known from and
/// what was read there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub from: Key,
    pub to: Key,
    pub kind: String,
    pub rung: Rung,
    pub ok: bool,
    /// Where it is known from: a ConfigMap and a key, the endpoints of a service, a log.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
    /// What was read there.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub says: String,
}

impl Check {
    pub fn new(relation: &Relation, rung: Rung, ok: bool) -> Check {
        let (from, to, kind) = (relation.from.clone(), relation.to.clone(), relation.kind.clone());
        Check { from, to, kind, rung, ok, by: String::new(), says: String::new() }
    }

    pub fn by(mut self, by: impl Into<String>) -> Check {
        self.by = by.into();
        self
    }

    pub fn says(mut self, says: impl Into<String>) -> Check {
        self.says = says.into();
        self
    }

    pub fn relation(&self) -> Relation {
        Relation::new(self.from.clone(), self.to.clone(), self.kind.clone())
    }
}

/// How a link stands, from all that is known of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Nothing was checked.
    Unknown,
    /// Every check holds, up to this rung.
    Holds(Rung),
    /// A check fails; this is the lowest rung one fails on.
    Broken(Rung),
}

impl Standing {
    /// How a link stands that these checks were made of.
    pub fn of(checks: &[Check]) -> Standing {
        let failed = checks.iter().filter(|check| !check.ok).map(|check| check.rung).min();
        let held = checks.iter().filter(|check| check.ok).map(|check| check.rung).max();
        match (failed, held) {
            (Some(rung), _) => Standing::Broken(rung),
            (None, Some(rung)) => Standing::Holds(rung),
            (None, None) => Standing::Unknown,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Standing::Unknown => "not checked",
            Standing::Holds(rung) => rung.word(),
            Standing::Broken(_) => "broken",
        }
    }
}
