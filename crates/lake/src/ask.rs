//! How a line in a store is of a thing in the world: by a key built from what the store
//! knows of the line.

/// The key of the thing a line is of: text with names in braces, each of which a line's
/// labels or fields fill. `k8s/prod/pod/{namespace}/{pod}` makes of a line with the labels
/// `namespace="shop"` and `pod="api-1"` the key `k8s/prod/pod/shop/api-1`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    Name(String),
}

impl Template {
    pub fn read(text: &str) -> Result<Template, String> {
        let mut parts = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            let close = rest[open..].find('}').ok_or_else(|| format!("{text}: a brace is not closed"))? + open;
            let name = rest[open + 1..close].trim();
            if name.is_empty() || name.contains('{') {
                return Err(format!("{text}: braces hold the name of a label or a field"));
            }
            if open > 0 {
                parts.push(Part::Text(rest[..open].to_string()));
            }
            parts.push(Part::Name(name.to_string()));
            rest = &rest[close + 1..];
        }
        if rest.contains('}') {
            return Err(format!("{text}: a brace is not opened"));
        }
        if !rest.is_empty() {
            parts.push(Part::Text(rest.to_string()));
        }
        if parts.is_empty() {
            return Err("a key cannot be empty".into());
        }
        Ok(Template { parts })
    }

    /// The names in it, in the order they stand, each once.
    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for part in &self.parts {
            if let Part::Name(name) = part
                && !names.contains(&name.as_str())
            {
                names.push(name);
            }
        }
        names
    }

    /// The key, if every name in it is given a value that is not empty.
    pub fn fill(&self, of: &dyn Fn(&str) -> Option<String>) -> Option<String> {
        let mut key = String::new();
        for part in &self.parts {
            match part {
                Part::Text(text) => key.push_str(text),
                Part::Name(name) => key.push_str(&of(name).filter(|value| !value.is_empty())?),
            }
        }
        Some(key)
    }
}

/// Text as it may stand in the query of an address: every byte but letters, digits and
/// `-._~` written as a percent sign and two letters.
pub fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The beginning of what a store said when it refused, for a reason that fits in a title.
pub fn brief(text: &str) -> String {
    let line = text.lines().find(|line| !line.trim().is_empty()).unwrap_or("").trim();
    let mut short: String = line.chars().take(160).collect();
    if line.chars().count() > 160 {
        short.push('…');
    }
    short
}
