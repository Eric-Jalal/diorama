//! Loki, asked for no more than matters. Loki indexes the labels of a stream and not its
//! lines: a selector and a stretch of time pick chunks, and a filter on the lines is a search
//! through those chunks that Loki does itself, on its own machines. What is asked here is
//! three things, each a query of that kind: a count through time summed by label, the lines
//! that announce a fault, and what one stream printed from a moment on.

use crate::ask::{Template, brief, encoded};
use crate::http::{Answer, Call, Wire};
use crate::{Budget, Counted, Entry, Head, Heads, Lake, Nanos, SECOND, Slice, Spent};
use diorama_model::{CONTINUES, PHRASES, THROWN};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The labels that tell one container's lines from another's, beside those the key is built
/// from: where a line has them they are held to when its stream is read on.
const TELLING: [&str; 3] = ["container", "stream", "filename"];

pub struct Loki<W: Wire> {
    wire: W,
    /// The address without a stroke at its end.
    base: String,
    headers: Vec<(String, String)>,
    /// Which streams: a selector in braces, with what may follow one.
    select: String,
    key: Template,
    budget: Budget,
    asked: u64,
    looked: u64,
    /// The streams Loki holds, each as the labels it is indexed under, as far as Loki was
    /// asked; and whether Loki would not say.
    streams: BTreeSet<BTreeMap<String, String>>,
    silent: bool,
    /// Whether Loki counts for us. It stops when the count has more series than it allows.
    counts: bool,
}

/// A text as it may stand in a pattern, meaning itself.
fn literal(text: &str) -> String {
    let mut out = String::new();
    for letter in text.chars() {
        if r"\.+*?()|[]{}^$".contains(letter) {
            out.push('\\');
        }
        out.push(letter);
    }
    out
}

/// The pattern that finds what announces a fault, as Loki reads patterns: a name that ends
/// as what is thrown is named, followed as such a name is printed, or one of the phrases.
/// The end of a line may be the end of the entry, a line end within it, or, in a line that
/// came wrapped in JSON once or more, backslashes and a letter, or a quote with or without
/// backslashes before it.
pub fn pattern() -> String {
    let names: Vec<String> = THROWN.iter().map(|name| literal(name)).collect();
    let phrases: Vec<String> = PHRASES.iter().map(|phrase| literal(phrase)).collect();
    format!(r#"({})(:| \[|\\+[nr]|\\*"|\s*\n|\s*$)|{}"#, names.join("|"), phrases.join("|"))
}

/// The pattern of an entry that announces nothing whatever it holds: it begins set in from
/// the margin, or as what a fault was caused or wrapped by.
pub fn within() -> String {
    let goes_on: Vec<String> = CONTINUES.iter().map(|begins| literal(begins)).collect();
    format!("^([ \\t]|{})", goes_on.join("|"))
}

/// A text as a value in a selector or a filter of labels.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

impl<W: Wire> Loki<W> {
    /// A Loki at an address, asked for the streams a selector picks, each line being of the
    /// thing a key names. Headers go with every call: who asks, and for which tenant.
    pub fn new(wire: W, address: &str, select: &str, key: Template, headers: Vec<(String, String)>) -> Loki<W> {
        let base = address.trim_end_matches('/').to_string();
        let select = select.trim().to_string();
        Loki {
            wire,
            base,
            headers,
            select,
            key,
            budget: Budget::default(),
            asked: 0,
            looked: 0,
            streams: BTreeSet::new(),
            silent: false,
            counts: true,
        }
    }

    pub fn with(mut self, budget: Budget) -> Loki<W> {
        self.budget = budget;
        self
    }

    /// The wire it asks over.
    pub fn wire(&mut self) -> &mut W {
        &mut self.wire
    }

    /// The query for the lines that announce a fault. An entry that begins set in from the
    /// margin is a call or a line of code, and one that begins as a cause does goes on with
    /// a fault announced before it: both are kept back by Loki.
    pub fn lines(&self) -> String {
        format!("{} |~ `{}` !~ `{}`", self.select, pattern(), within())
    }

    fn call(&self, path: &str, with: &[(&str, String)]) -> Call {
        let query: Vec<String> =
            with.iter().map(|(name, value)| format!("{}={}", encoded(name), encoded(value))).collect();
        Call::get(format!("{}{path}?{}", self.base, query.join("&"))).with(&self.headers)
    }

    /// Sends calls and reads each answer as what Loki holds under `data`.
    fn ask(&mut self, calls: Vec<Call>) -> Vec<Result<Value, String>> {
        self.asked += calls.len() as u64;
        let answers = self.wire.send(calls);
        answers.into_iter().map(|answer| self.data(answer)).collect()
    }

    fn data(&mut self, answer: Result<Answer, String>) -> Result<Value, String> {
        let answer = answer.map_err(|error| format!("loki: {error}"))?;
        if answer.status != 200 {
            return Err(format!("loki answered {}: {}", answer.status, brief(&answer.body)));
        }
        let mut said: Value =
            serde_json::from_str(&answer.body).map_err(|error| format!("loki's answer is not JSON: {error}"))?;
        if said["status"] != "success" {
            return Err(format!("loki: {}", brief(&answer.body)));
        }
        // Loki says how much it looked through to answer: that is what the asking cost it.
        self.looked += said["data"]["stats"]["summary"]["totalBytesProcessed"].as_u64().unwrap_or(0);
        Ok(said["data"].take())
    }

    /// The key of the thing the lines with these labels are of.
    fn of(&self, labels: &Value) -> Option<String> {
        self.key.fill(&|name| labels[name].as_str().map(String::from))
    }

    /// The selector alone, without what may follow it.
    fn selector(&self) -> &str {
        let mut quoted = false;
        let mut before = ' ';
        for (at, letter) in self.select.char_indices() {
            match letter {
                '"' if before != '\\' => quoted = !quoted,
                '}' if !quoted => return &self.select[..=at],
                _ => {}
            }
            before = letter;
        }
        &self.select
    }

    /// The labels a stream is indexed under, given the labels a line of it came with. A line
    /// comes with more than those: what was written beside it, which picks no chunks. Which
    /// is which Loki says stream by stream; it is asked once, and again when a line comes
    /// that fits no stream it told of.
    fn indexed(
        &mut self,
        labels: &BTreeMap<String, String>,
        slice: Slice,
        asked: &mut bool,
    ) -> Option<BTreeMap<String, String>> {
        let fits =
            |stream: &&BTreeMap<String, String>| stream.iter().all(|(name, value)| labels.get(name) == Some(value));
        let most = |streams: &BTreeSet<BTreeMap<String, String>>| {
            streams.iter().filter(fits).max_by_key(|stream| stream.len()).cloned()
        };
        if let Some(found) = most(&self.streams) {
            return Some(found);
        }
        if self.silent || *asked {
            return None;
        }
        *asked = true;
        let with = [
            ("match[]", self.selector().to_string()),
            ("start", slice.from.to_string()),
            ("end", slice.to.to_string()),
        ];
        let call = self.call("/loki/api/v1/series", &with);
        match self.ask(vec![call]).pop() {
            Some(Ok(data)) => {
                let told = data.as_array().into_iter().flatten();
                self.streams.extend(told.filter_map(|stream| serde_json::from_value(stream.clone()).ok()));
            }
            _ => self.silent = true,
        }
        most(&self.streams)
    }

    /// The query for everything one stream printed: the labels it is indexed under pick it,
    /// and what else tells its lines from another's is filtered by.
    fn stream(&self, labels: &BTreeMap<String, String>, indexed: Option<&BTreeMap<String, String>>) -> String {
        let names = self.key.names();
        let telling = |name: &str| names.contains(&name) || TELLING.contains(&name);
        let pair = |(name, value): (&String, &String)| format!("{name}={}", quoted(value));
        let filters = |beside: &dyn Fn(&str) -> bool| -> String {
            let told = labels.iter().filter(|(name, _)| beside(name) && telling(name));
            told.map(|label| format!(" | {}", pair(label))).collect()
        };
        match indexed.filter(|indexed| !indexed.is_empty()) {
            Some(indexed) => {
                let picked: Vec<String> = indexed.iter().map(pair).collect();
                format!("{{{}}}{}", picked.join(", "), filters(&|name| !indexed.contains_key(name)))
            }
            // Loki would not say what the stream is indexed under: the selector that was
            // given picks, and every label that tells is filtered by. It costs Loki more and
            // is as right.
            None => format!("{}{}", self.selector(), filters(&|_| true)),
        }
    }

    /// The count of one step, or of part of one, as the query that counts it: Loki counts
    /// the lines of a length of time that ends at the moment it is asked for. Asked for the
    /// nanosecond before the end, it counts from the beginning up to and not including the
    /// end, whichever end of its own stretch Loki leaves out.
    fn counting(&self, seconds: i64) -> String {
        let by: Vec<&str> = self.key.names();
        format!("sum by ({}) (count_over_time({} [{seconds}s]))", by.join(", "), self.lines())
    }
}

/// The entries of an answer of lines, with the labels of each, the oldest first.
fn entries(data: &Value) -> Result<Vec<(Nanos, String, &Value)>, String> {
    let streams = data["result"].as_array().ok_or("loki's answer holds no result")?;
    let mut out = Vec::new();
    for stream in streams {
        for value in stream["values"].as_array().into_iter().flatten() {
            let at = value[0].as_str().and_then(|at| at.parse::<Nanos>().ok());
            if let (Some(at), Some(line)) = (at, value[1].as_str()) {
                out.push((at, line.to_string(), &stream["stream"]));
            }
        }
    }
    out.sort_by_key(|(at, ..)| *at);
    Ok(out)
}

impl<W: Wire> Lake for Loki<W> {
    fn name(&self) -> String {
        "loki".into()
    }

    fn count(&mut self, slice: Slice, step: Nanos) -> Result<Option<Counted>, String> {
        if !self.counts {
            return Ok(None);
        }
        // The stretch in steps: a first and a last that may be cut, and whole ones between.
        // Each cut one is asked for by itself; the whole ones in one asking, step by step.
        let (first, last) = (slice.from.div_euclid(step), (slice.to - 1).div_euclid(step));
        let within = |at: i64| (slice.from.max(at * step), slice.to.min((at + 1) * step));
        let mut calls: Vec<Call> = Vec::new();
        let mut cut: Vec<i64> = Vec::new();
        let (mut from, mut to) = (first, last);
        for at in [first, last] {
            let (begin, end) = within(at);
            if end - begin < step && !cut.contains(&at) {
                let query = self.counting(((end - begin) / SECOND).max(1));
                calls.push(self.call("/loki/api/v1/query", &[("query", query), ("time", (end - 1).to_string())]));
                cut.push(at);
                (from, to) = (from + (at == first) as i64, to - (at == last) as i64);
            }
        }
        if to >= from {
            let query = self.counting(step / SECOND);
            let ends = [("start", ((from + 1) * step - 1).to_string()), ("end", ((to + 1) * step - 1).to_string())];
            let more = [("query", query), ("step", (step / SECOND).to_string())];
            calls.push(self.call("/loki/api/v1/query_range", &[&more[..], &ends[..]].concat()));
        }
        let mut of: Vec<(String, Nanos, u64)> = Vec::new();
        let answers = self.ask(calls);
        for (place, answer) in answers.into_iter().enumerate() {
            let data = match answer {
                Ok(data) => data,
                // More things have faults than Loki will count apart in one query. It is
                // not asked to count any more: the heads are counted in its place.
                Err(error) if error.contains("series") => {
                    self.counts = false;
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
            for series in data["result"].as_array().into_iter().flatten() {
                let Some(key) = self.of(&series["metric"]) else {
                    continue;
                };
                let number = |value: &Value| {
                    value.as_str().and_then(|text| text.parse::<f64>().ok()).map(|count| count.round() as u64)
                };
                match cut.get(place) {
                    // One number, of the step that was asked for in part.
                    Some(at) => {
                        if let Some(count) = number(&series["value"][1]).filter(|count| *count > 0) {
                            of.push((key, at * step, count));
                        }
                    }
                    // A number for each step, each named by the moment it ends.
                    None => {
                        for value in series["values"].as_array().into_iter().flatten() {
                            let ends =
                                value[0].as_f64().map(|seconds| (seconds * SECOND as f64 / step as f64).round() as i64);
                            if let (Some(ends), Some(count)) = (ends, number(&value[1]).filter(|count| *count > 0)) {
                                of.push((key.clone(), (ends - 1) * step, count));
                            }
                        }
                    }
                }
            }
        }
        Ok(Some(Counted { of, whole: true }))
    }

    fn heads(&mut self, slice: Slice, most: usize, newest: bool) -> Result<Heads, String> {
        let direction = if newest { "backward" } else { "forward" };
        let with = [
            ("query", self.lines()),
            ("start", slice.from.to_string()),
            ("end", slice.to.to_string()),
            ("limit", most.to_string()),
            ("direction", direction.to_string()),
        ];
        let call = self.call("/loki/api/v1/query_range", &with);
        let data = self.ask(vec![call]).pop().unwrap_or_else(|| Err("loki was not asked".into()))?;
        let given = entries(&data)?;
        // Whether there is more, and from where, is told by what Loki gave, not by what of
        // it is of a thing.
        let more = given.len() >= most;
        let between = given.first().zip(given.last()).map(|(oldest, newest)| (oldest.0, newest.0));
        let mut heads = Vec::new();
        for (at, text, labels) in given {
            // A line whose labels do not make a key is of nothing that is shown.
            let Some(key) = self.of(labels) else {
                continue;
            };
            heads.push(Head { stream: labels.to_string(), key, at, text });
        }
        Ok(Heads { heads, more, between })
    }

    fn bodies(&mut self, of: &[Head], most: usize, until: Nanos) -> Vec<Result<Vec<Entry>, String>> {
        let Some(first) = of.first() else {
            return Vec::new();
        };
        let around = Slice { from: first.at - 3600 * SECOND, to: until };
        let mut asked = false;
        let mut calls = Vec::new();
        for head in of {
            let labels: BTreeMap<String, String> = serde_json::from_str(&head.stream).unwrap_or_default();
            let indexed = self.indexed(&labels, around, &mut asked);
            let with = [
                ("query", self.stream(&labels, indexed.as_ref())),
                ("start", head.at.to_string()),
                ("end", until.max(head.at + 1).to_string()),
                ("limit", most.to_string()),
                ("direction", "forward".to_string()),
            ];
            calls.push(self.call("/loki/api/v1/query_range", &with));
        }
        let answers = self.ask(calls);
        let lines = |data: Value| Ok(entries(&data)?.into_iter().map(|(at, text, _)| Entry { at, text }).collect());
        answers.into_iter().map(|answer| answer.and_then(lines)).collect()
    }

    fn budget(&self) -> Budget {
        self.budget
    }

    fn spent(&self) -> Spent {
        Spent { asked: self.asked, received: self.wire.received(), looked: self.looked }
    }
}
