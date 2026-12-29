use crate::{Entity, Flow, Key, Kind, Relation};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Delta {
    Kind(Kind),
    Put(Entity),
    Remove {
        key: Key,
    },
    Link(Relation),
    Unlink(Relation),
    /// What passes along a link now. It makes the link if there is none.
    Flow(Flow),
    Clear {
        prefix: String,
    },
}

impl Delta {
    pub fn remove(key: impl Into<Key>) -> Self {
        Delta::Remove { key: key.into() }
    }

    pub fn clear(prefix: impl Into<String>) -> Self {
        Delta::Clear { prefix: prefix.into() }
    }
}
