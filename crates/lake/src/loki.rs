//! Loki, asked for no more than matters. Loki indexes the labels of a stream and not its
//! lines: a selector and a stretch of time pick chunks, and a filter on the lines is a search
//! through those chunks that Loki does itself, on its own machines. What is asked here is
//! three things, each a query of that kind: a count through time summed by label, the lines
//! that announce a fault, and what one stream printed from a moment on.

use crate::ask::{Template, brief, encoded};
use crate::http::{Answer, Call, Wire};
use crate::{Body, Budget, Counted, Entry, Head, Heads, Lake, MILLI, Nanos, SECOND, Slice, Spent};
use diorama_model::{CONTINUES, PHRASES, THROWN};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The labels that tell one container's lines from another's, beside those the key is built
/// from: where a line has them they are held to when its stream is read on. A container is
/// named so by the shippers that are in use: `container` by Promtail and Alloy,
/// `container_name` and `k8s_container_name` where the names of Kubernetes or of
/// OpenTelemetry are kept. Any other label that differs within a pod is taken to differ from
/// line to line, as a level does.
const TELLING: [&str; 5] = ["container", "container_name", "k8s_container_name", "stream", "filename"];
/// Of how many containers the labels are kept at most, and of how many streams what they are
/// indexed under. Past that all are let go of, and asked for again as they are needed.
const CAME: usize = 20_000;
const STREAMS: usize = 20_000;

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
    /// For each container whose lines came, the labels a line of it came with: what it is
    /// asked for again by.
    came: HashMap<String, BTreeMap<String, String>>,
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
            came: HashMap::new(),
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

    /// What tells the container a line is of from every other: the labels the key is made
    /// of, and those that tell containers apart. A line comes with more than these, some of
    /// it its own alone, as its level or the trace it belongs to: two lines of one container
    /// are of one container whatever else is written beside them.
    fn container(&self, labels: &BTreeMap<String, String>) -> String {
        let names = self.key.names();
        let tells = |(name, _): &(&String, &String)| names.contains(&name.as_str()) || TELLING.contains(&name.as_str());
        let told: BTreeMap<&String, &String> = labels.iter().filter(tells).collect();
        serde_json::to_string(&told).unwrap_or_default()
    }

    /// What was given to pick streams by, as its two parts: the selector, and what follows it.
    pub fn selects(&self) -> (&str, &str) {
        (self.selector(), self.steps())
    }

    /// What follows the selector in what was given to pick streams by: steps that every line
    /// goes through, which may make the very labels a key is built from.
    fn steps(&self) -> &str {
        self.select[self.selector().len()..].trim()
    }

    /// The selector alone, without what may follow it.
    fn selector(&self) -> &str {
        // A value stands in double quotes, where a backslash takes the letter after it with
        // it, or in backticks, where nothing does. A brace inside a value closes nothing.
        let mut quote: Option<char> = None;
        let mut letters = self.select.char_indices();
        while let Some((at, letter)) = letters.next() {
            match (quote, letter) {
                (Some('"'), '\\') => {
                    letters.next();
                }
                (Some(open), close) if open == close => quote = None,
                (Some(_), _) => {}
                (None, '"' | '`') => quote = Some(letter),
                (None, '}') => return &self.select[..=at],
                (None, _) => {}
            }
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
                // A label whose name begins with two underscores is Loki's own: it may cut
                // one container's lines into several streams, and is not picked by.
                let told = data.as_array().into_iter().flatten();
                let streams =
                    told.filter_map(|stream| serde_json::from_value::<BTreeMap<String, String>>(stream.clone()).ok());
                // Streams come and go with the pods that print them. What was told of them
                // is not kept without end: past a number all is let go of, and what Loki
                // says now is what is known.
                if self.streams.len() > STREAMS {
                    self.streams.clear();
                }
                self.streams.extend(streams.map(|mut stream| {
                    stream.retain(|name, _| !name.starts_with("__"));
                    stream
                }));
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
        let steps = match self.steps() {
            "" => String::new(),
            steps => format!(" {steps}"),
        };
        match indexed.filter(|indexed| !indexed.is_empty()) {
            Some(indexed) => {
                // Where everything the key is made of is indexed, the labels that tell a
                // container pick all of it and nothing else, and no other label is picked
                // by: one container's lines may lie in several streams, told apart by a
                // label that differs from line to line, as a level that was made a label,
                // and picked by that one only some of its lines would come.
                let whole = !names.is_empty() && names.iter().all(|name| indexed.contains_key(*name));
                let picked = indexed.iter().filter(|(name, _)| !whole || telling(name)).map(pair);
                // What was given to pick streams by is held to as well: one Loki may hold
                // two clusters with a pod of one name in each, told apart by nothing but
                // what the selector says.
                let given = self.selector().trim();
                let given = given.strip_prefix('{').and_then(|inner| inner.strip_suffix('}')).unwrap_or("").trim();
                let all: Vec<String> =
                    std::iter::once(given.to_string()).filter(|given| !given.is_empty()).chain(picked).collect();
                format!("{{{}}}{steps}{}", all.join(", "), filters(&|name| !indexed.contains_key(name)))
            }
            // Loki would not say what the stream is indexed under: the selector that was
            // given picks, and every label that tells is filtered by. It costs Loki more and
            // is as right.
            None => format!("{}{steps}{}", self.selector(), filters(&|_| true)),
        }
    }

    /// The count of one step, or of part of one, as the query that counts it: Loki counts
    /// the lines of a length of time that ends at the moment it is asked for. Every piece is
    /// asked for at its own end with its own length. Loki's documents do not say which end
    /// of that length it leaves out; whichever it is, it is the same for every piece, and
    /// the pieces lie end to end, so every line is counted in exactly one of them.
    fn counting(&self, over: Nanos) -> String {
        let by: Vec<&str> = self.key.names();
        // In seconds where it is whole seconds, else to the millisecond: a stretch may be
        // asked for from any moment.
        let length = match over % SECOND {
            0 => format!("{}s", over / SECOND),
            _ => format!("{}ms", (over / MILLI).max(1)),
        };
        format!("sum by ({}) (count_over_time({} [{length}]))", by.join(", "), self.lines())
    }
}

/// The entries of an answer of lines, with the labels of each, the oldest first, and those
/// of one moment in the order they were printed. Loki gives the lines of a stream in the
/// order asked for: asked for the newest first, each stream's are turned round.
fn entries(data: &Value, newest: bool) -> Result<Vec<(Nanos, String, &Value)>, String> {
    let streams = data["result"].as_array().ok_or("loki's answer holds no result")?;
    let mut out = Vec::new();
    for stream in streams {
        let values = stream["values"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let mut of_stream = Vec::new();
        for value in values {
            let at = value[0].as_str().and_then(|at| at.parse::<Nanos>().ok());
            if let (Some(at), Some(line)) = (at, value[1].as_str()) {
                of_stream.push((at, line.to_string(), &stream["stream"]));
            }
        }
        if newest {
            of_stream.reverse();
        }
        out.extend(of_stream);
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
                let query = self.counting(end - begin);
                calls.push(self.call("/loki/api/v1/query", &[("query", query), ("time", end.to_string())]));
                cut.push(at);
                (from, to) = (from + (at == first) as i64, to - (at == last) as i64);
            }
        }
        if to >= from {
            let query = self.counting(step);
            // Whole steps are asked for at their ends, which are multiples of the step: Loki
            // moves the beginning of such an asking down and its end up onto multiples of
            // the step by itself, so they are put there to begin with. The end is asked for
            // a nanosecond late: the last step is then counted whether Loki takes the end of
            // what is asked as part of it or not, and a step more that may come is dropped.
            let ends = [("start", ((from + 1) * step).to_string()), ("end", ((to + 1) * step + 1).to_string())];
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
                    // A number for each step, each named by the moment it ends. A number for
                    // a step that was not asked for is not taken: it was asked for apart, or
                    // lies outside the stretch.
                    None => {
                        for value in series["values"].as_array().into_iter().flatten() {
                            let ends =
                                value[0].as_f64().map(|seconds| (seconds * SECOND as f64 / step as f64).round() as i64);
                            let asked = ends.filter(|ends| (from..=to).contains(&(ends - 1)));
                            if let (Some(ends), Some(count)) = (asked, number(&value[1]).filter(|count| *count > 0)) {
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
        let given = entries(&data, newest)?;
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
            let with: BTreeMap<String, String> = serde_json::from_value(labels.clone()).unwrap_or_default();
            let stream = self.container(&with);
            if self.came.len() >= CAME && !self.came.contains_key(&stream) {
                self.came.clear();
            }
            self.came.insert(stream.clone(), with);
            heads.push(Head { stream, key, at, text });
        }
        Ok(Heads { heads, more, between })
    }

    fn bodies(&mut self, of: &[Head], most: usize, until: Nanos) -> Vec<Result<Body, String>> {
        let Some(first) = of.first() else {
            return Vec::new();
        };
        let around = Slice { from: first.at - 3600 * SECOND, to: until };
        let mut asked = false;
        let mut calls = Vec::new();
        for head in of {
            // The labels a line of this container came with; if they were let go of, those
            // that tell it, which are part of them.
            let told = || serde_json::from_str(&head.stream).unwrap_or_default();
            let labels: BTreeMap<String, String> = self.came.get(&head.stream).cloned().unwrap_or_else(told);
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
        let lines = |data: Value| {
            let printed = entries(&data, false)?.into_iter().map(|(at, text, _)| Entry { at, text });
            Ok(Body::from(printed.collect::<Vec<Entry>>()))
        };
        answers.into_iter().map(|answer| answer.and_then(lines)).collect()
    }

    fn budget(&self) -> Budget {
        self.budget
    }

    fn spent(&self) -> Spent {
        Spent { asked: self.asked, received: self.wire.received(), looked: self.looked }
    }
}
