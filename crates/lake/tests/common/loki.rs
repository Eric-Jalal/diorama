//! A Loki made up for the tests: it holds streams of lines in memory and answers the part of
//! Loki's HTTP API that is used here, as Loki's documentation says Loki answers. It reads the
//! queries it is sent: a query it does not understand it refuses, as Loki would.

use diorama_lake::{Answer, Call, Nanos, Wire};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// What one container printed: the labels Loki indexed it under, what was written beside
/// each of its lines and is not indexed, and the lines with their moments.
#[derive(Default)]
pub struct Stream {
    pub labels: BTreeMap<String, String>,
    pub beside: BTreeMap<String, String>,
    pub entries: Vec<(Nanos, String)>,
}

pub struct FakeLoki {
    pub streams: Vec<Stream>,
    /// The tenant that must be named with every call, if one must be.
    pub tenant: Option<String>,
    /// The most entries a query may ask for, and the most series a count may have.
    pub most: usize,
    pub series: usize,
    /// Every call that came, to look at afterwards.
    pub calls: Vec<Call>,
    /// The lines handed over in all, and the bytes of every answer.
    pub handed: u64,
    pub received: u64,
    /// Whether the store will say what its streams are indexed under.
    pub says_labels: bool,
    /// Whether a count through time is not taken at the very end of what was asked for.
    pub end_excluded: bool,
}

impl Default for FakeLoki {
    fn default() -> FakeLoki {
        FakeLoki {
            streams: Vec::new(),
            tenant: None,
            most: 5000,
            series: 500,
            calls: Vec::new(),
            handed: 0,
            received: 0,
            says_labels: true,
            end_excluded: false,
        }
    }
}

/// One step of a query after its selector.
enum Stage {
    Matches(Regex),
    MatchesNot(Regex),
    Holds(String),
    HoldsNot(String),
    Label(String, String),
}

struct Lines {
    /// A label, whether it must be so or must not, whether the value is a pattern, the value.
    matchers: Vec<(String, bool, bool, String)>,
    stages: Vec<Stage>,
}

/// A text in quotes or backticks at the beginning of what is left: the text, and the rest.
fn text(rest: &str) -> Result<(String, &str), String> {
    let rest = rest.trim_start();
    if let Some(inner) = rest.strip_prefix('`') {
        let end = inner.find('`').ok_or("a backtick is not closed")?;
        return Ok((inner[..end].to_string(), &inner[end + 1..]));
    }
    let inner = rest.strip_prefix('"').ok_or_else(|| format!("a text was expected at: {rest}"))?;
    let (mut out, mut letters) = (String::new(), inner.char_indices());
    while let Some((at, letter)) = letters.next() {
        match letter {
            '"' => return Ok((out, &inner[at + 1..])),
            '\\' => match letters.next() {
                Some((_, 'n')) => out.push('\n'),
                Some((_, other)) => out.push(other),
                None => break,
            },
            other => out.push(other),
        }
    }
    Err("a quote is not closed".into())
}

fn pattern(text: &str) -> Result<Regex, String> {
    Regex::new(text).map_err(|error| format!("parse error: {error}"))
}

impl Lines {
    fn read(query: &str) -> Result<Lines, String> {
        let query = query.trim();
        let inner = query.strip_prefix('{').ok_or("parse error: a query begins with a selector")?;
        let mut matchers = Vec::new();
        let mut rest = inner.trim_start();
        while !rest.starts_with('}') {
            let end = rest.find(['=', '!']).ok_or("parse error: a matcher has no operator")?;
            let name = rest[..end].trim().to_string();
            let (so, is_pattern, after) = match &rest[end..] {
                op if op.starts_with("=~") => (true, true, &rest[end + 2..]),
                op if op.starts_with("!~") => (false, true, &rest[end + 2..]),
                op if op.starts_with("!=") => (false, false, &rest[end + 2..]),
                _ => (true, false, &rest[end + 1..]),
            };
            let (value, after) = text(after)?;
            matchers.push((name, so, is_pattern, value));
            rest = after.trim_start().trim_start_matches(',').trim_start();
        }
        // A selector has to pick by something: Loki refuses one that holds no matcher.
        if matchers.is_empty() {
            return Err("parse error: queries require at least one regexp or equality matcher".into());
        }
        let mut stages = Vec::new();
        let mut rest = rest[1..].trim_start();
        while !rest.is_empty() {
            let (stage, after) = if let Some(after) = rest.strip_prefix("|~") {
                let (value, after) = text(after)?;
                (Stage::Matches(pattern(&value)?), after)
            } else if let Some(after) = rest.strip_prefix("!~") {
                let (value, after) = text(after)?;
                (Stage::MatchesNot(pattern(&value)?), after)
            } else if let Some(after) = rest.strip_prefix("|=") {
                let (value, after) = text(after)?;
                (Stage::Holds(value), after)
            } else if let Some(after) = rest.strip_prefix("!=") {
                let (value, after) = text(after)?;
                (Stage::HoldsNot(value), after)
            } else if let Some(after) = rest.strip_prefix('|') {
                let end = after.find('=').ok_or("parse error: a filter of labels has no =")?;
                let (value, left) = text(&after[end + 1..])?;
                (Stage::Label(after[..end].trim().to_string(), value), left)
            } else {
                return Err(format!("parse error at: {rest}"));
            };
            stages.push(stage);
            rest = after.trim_start();
        }
        Ok(Lines { matchers, stages })
    }

    /// Whether a stream is picked: by what is indexed alone, as Loki picks.
    fn picks(&self, stream: &Stream) -> bool {
        self.matchers.iter().all(|(name, so, is_pattern, value)| {
            let has = stream.labels.get(name).map_or("", String::as_str);
            let is = match is_pattern {
                // A pattern for a label has to match the whole of it.
                true => Regex::new(&format!("^(?:{value})$")).is_ok_and(|whole| whole.is_match(has)),
                false => has == value,
            };
            is == *so
        })
    }

    /// Whether a line of a stream passes every step after the selector.
    fn passes(&self, stream: &Stream, line: &str) -> bool {
        self.stages.iter().all(|stage| match stage {
            Stage::Matches(pattern) => pattern.is_match(line),
            Stage::MatchesNot(pattern) => !pattern.is_match(line),
            Stage::Holds(text) => line.contains(text),
            Stage::HoldsNot(text) => !line.contains(text),
            Stage::Label(name, value) => stream.labels.get(name).or(stream.beside.get(name)) == Some(value),
        })
    }
}

/// A count through time: what is summed by, the lines that are counted, and over how long.
struct Counting {
    by: Vec<String>,
    lines: Lines,
    over: Nanos,
}

impl Counting {
    fn read(query: &str) -> Result<Counting, String> {
        let rest = query.trim().strip_prefix("sum by (").ok_or("parse error: not a count this Loki knows")?;
        let (by, rest) = rest.split_once(')').ok_or("parse error: by what?")?;
        let inner = rest.trim().strip_prefix("(count_over_time(").and_then(|rest| rest.strip_suffix("))"));
        let inner = inner.ok_or("parse error: count_over_time was expected")?;
        let open = inner.rfind('[').ok_or("parse error: over how long?")?;
        // A length of time is a number and its unit: seconds or milliseconds.
        let length = inner[open + 1..].trim_end_matches(']');
        let (number, unit) = match length.strip_suffix("ms") {
            Some(number) => (number, 1_000_000),
            None => (length.trim_end_matches('s'), 1_000_000_000),
        };
        let over = number.parse::<i64>().map_err(|_| "parse error: a length of time was expected")? * unit;
        let by = by.split(',').map(|name| name.trim().to_string()).collect();
        Ok(Counting { by, lines: Lines::read(&inner[..open])?, over })
    }
}

/// The query of an address, with what is written with percent signs written out.
fn asked(url: &str) -> (String, BTreeMap<String, String>) {
    let after = url.split_once("://").map_or(url, |(_, rest)| rest);
    let path = after.find('/').map_or("/", |at| &after[at..]);
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let plain = |text: &str| {
        let (mut out, mut bytes) = (Vec::new(), text.bytes());
        while let Some(byte) = bytes.next() {
            match byte {
                b'%' => {
                    let pair = [bytes.next().unwrap_or(b'0'), bytes.next().unwrap_or(b'0')];
                    out.push(u8::from_str_radix(std::str::from_utf8(&pair).unwrap_or("00"), 16).unwrap_or(b'?'));
                }
                b'+' => out.push(b' '),
                other => out.push(other),
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    };
    let with =
        query.split('&').filter_map(|pair| pair.split_once('=')).map(|(name, value)| (plain(name), plain(value)));
    (path.to_string(), with.collect())
}

fn refuse(status: u16, why: impl Into<String>) -> Answer {
    Answer { status, body: why.into() }
}

impl FakeLoki {
    /// Prints lines to a stream with these labels, making the stream if it is not there.
    pub fn print(&mut self, labels: &[(&str, &str)], beside: &[(&str, &str)], at: Nanos, line: &str) {
        let map = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
        };
        let (labels, beside) = (map(labels), map(beside));
        let found = self.streams.iter().position(|stream| stream.labels == labels && stream.beside == beside);
        let stream = match found {
            Some(found) => &mut self.streams[found],
            None => {
                self.streams.push(Stream { labels, beside, entries: Vec::new() });
                self.streams.last_mut().expect("just pushed")
            }
        };
        let place = stream.entries.partition_point(|(printed, _)| *printed <= at);
        stream.entries.insert(place, (at, line.to_string()));
    }

    /// How many lines are held in all.
    pub fn held(&self) -> usize {
        self.streams.iter().map(|stream| stream.entries.len()).sum()
    }

    /// The queries that were asked, in order: what Loki was asked for, without the address.
    pub fn queries(&self) -> Vec<String> {
        self.calls.iter().filter_map(|call| asked(&call.url).1.remove("query")).collect()
    }

    fn answer(&mut self, call: &Call) -> Answer {
        if let Some(tenant) = &self.tenant {
            let named =
                call.headers.iter().any(|(name, value)| name.eq_ignore_ascii_case("X-Scope-OrgID") && value == tenant);
            if !named {
                return refuse(401, "no org id");
            }
        }
        let (path, with) = asked(&call.url);
        let moment = |name: &str| with.get(name).and_then(|value| value.parse::<Nanos>().ok());
        let query = with.get("query").map(String::as_str).unwrap_or("");
        let done = |result_type: &str, result: Value, looked: u64| {
            let stats =
                json!({"summary": {"totalBytesProcessed": looked, "totalLinesProcessed": 0, "execTime": 0.001}});
            let body =
                json!({"status": "success", "data": {"resultType": result_type, "result": result, "stats": stats}});
            Answer { status: 200, body: body.to_string() }
        };
        match path.as_str() {
            "/loki/api/v1/series" if self.says_labels => {
                let lines = match Lines::read(with.get("match[]").map_or("", String::as_str)) {
                    Ok(lines) => lines,
                    Err(error) => return refuse(400, error),
                };
                let told: BTreeSet<&BTreeMap<String, String>> =
                    self.streams.iter().filter(|stream| lines.picks(stream)).map(|stream| &stream.labels).collect();
                Answer { status: 200, body: json!({"status": "success", "data": told}).to_string() }
            }
            "/loki/api/v1/series" => refuse(404, "not found"),
            "/loki/api/v1/query_range" if query.trim_start().starts_with('{') => {
                let (Some(start), Some(end)) = (moment("start"), moment("end")) else {
                    return refuse(400, "start and end are needed");
                };
                let limit = with.get("limit").and_then(|limit| limit.parse::<usize>().ok()).unwrap_or(100);
                if limit > self.most {
                    return refuse(
                        400,
                        format!(
                            "max entries limit per query exceeded, limit > max_entries_limit_per_query ({limit} > {})",
                            self.most
                        ),
                    );
                }
                let lines = match Lines::read(query) {
                    Ok(lines) => lines,
                    Err(error) => return refuse(400, error),
                };
                // Every line of the stretch in the streams that were picked is looked at.
                let mut looked = 0;
                let mut found: Vec<(Nanos, usize, &str)> = Vec::new();
                for (place, stream) in self.streams.iter().enumerate().filter(|(_, stream)| lines.picks(stream)) {
                    for (at, line) in stream.entries.iter().filter(|(at, _)| *at >= start && *at < end) {
                        looked += line.len() as u64;
                        if lines.passes(stream, line) {
                            found.push((*at, place, line));
                        }
                    }
                }
                found.sort_by_key(|(at, ..)| *at);
                match with.get("direction").map(String::as_str) {
                    Some("forward") => found.truncate(limit),
                    _ => {
                        found.drain(..found.len().saturating_sub(limit));
                        found.reverse();
                    }
                }
                self.handed += found.len() as u64;
                let mut result: BTreeMap<usize, Vec<Value>> = BTreeMap::new();
                for (at, place, line) in found {
                    result.entry(place).or_default().push(json!([at.to_string(), line]));
                }
                let streams: Vec<Value> = result
                    .into_iter()
                    .map(|(place, values)| {
                        let stream = &self.streams[place];
                        let labels: BTreeMap<&String, &String> = stream.labels.iter().chain(&stream.beside).collect();
                        json!({"stream": labels, "values": values})
                    })
                    .collect();
                done("streams", json!(streams), looked)
            }
            "/loki/api/v1/query" | "/loki/api/v1/query_range" => {
                let counting = match Counting::read(query) {
                    Ok(counting) => counting,
                    Err(error) => return refuse(400, error),
                };
                // The moments the count is taken at: one, or one for each step.
                let moments: Vec<Nanos> = match (path.as_str(), moment("time"), moment("start"), moment("end")) {
                    ("/loki/api/v1/query", Some(time), ..) => vec![time],
                    ("/loki/api/v1/query_range", _, Some(start), Some(end)) => {
                        let step = with.get("step").and_then(|step| step.parse::<f64>().ok()).unwrap_or(0.0);
                        let step = (step * 1e9) as Nanos;
                        if step <= 0 {
                            return refuse(400, "a step is needed");
                        }
                        // Loki cuts a long count into parts by time, and to do so moves its
                        // beginning down and its end up onto multiples of the step: it is
                        // counted at those moments whatever moments were asked for.
                        let (start, end) = (start.div_euclid(step) * step, (end + step - 1).div_euclid(step) * step);
                        let last = if self.end_excluded { end - 1 } else { end };
                        (0..).map(|count| start + count * step).take_while(|at| *at <= last).collect()
                    }
                    _ => return refuse(400, "when?"),
                };
                let mut looked = 0;
                let mut series: BTreeMap<Vec<(String, String)>, BTreeMap<Nanos, u64>> = BTreeMap::new();
                for stream in self.streams.iter().filter(|stream| counting.lines.picks(stream)) {
                    let named = |name: &String| stream.labels.get(name).or(stream.beside.get(name)).cloned();
                    let by: Vec<(String, String)> =
                        counting.by.iter().filter_map(|name| Some((name.clone(), named(name)?))).collect();
                    for moment in &moments {
                        // A count at a moment is of the length of time that ends with it.
                        let within = |(at, _): &&(Nanos, String)| *at > moment - counting.over && *at <= *moment;
                        let counted = stream.entries.iter().filter(within);
                        let count = counted
                            .inspect(|(_, line)| looked += line.len() as u64)
                            .filter(|(_, line)| counting.lines.passes(stream, line))
                            .count();
                        if count > 0 {
                            *series.entry(by.clone()).or_default().entry(*moment).or_default() += count as u64;
                        }
                    }
                }
                if series.len() > self.series {
                    return refuse(400, format!("maximum of series ({}) reached for a single query", self.series));
                }
                let seconds = |at: Nanos| at as f64 / 1e9;
                let metric = |by: &Vec<(String, String)>| -> BTreeMap<String, String> { by.iter().cloned().collect() };
                let result: Vec<Value> = match path.as_str() {
                    "/loki/api/v1/query" => series
                        .iter()
                        .flat_map(|(by, counts)| counts.iter().map(move |(at, count)| json!({"metric": metric(by), "value": [seconds(*at), count.to_string()]})))
                        .collect(),
                    _ => series
                        .iter()
                        .map(|(by, counts)| {
                            let values: Vec<Value> = counts.iter().map(|(at, count)| json!([seconds(*at), count.to_string()])).collect();
                            json!({"metric": metric(by), "values": values})
                        })
                        .collect(),
                };
                done(if path == "/loki/api/v1/query" { "vector" } else { "matrix" }, json!(result), looked)
            }
            _ => refuse(404, "404 page not found"),
        }
    }
}

impl Wire for FakeLoki {
    fn send(&mut self, calls: Vec<Call>) -> Vec<Result<Answer, String>> {
        let mut answers = Vec::new();
        for call in calls {
            let answer = self.answer(&call);
            self.received += answer.body.len() as u64;
            self.calls.push(call);
            answers.push(Ok(answer));
        }
        answers
    }

    fn received(&self) -> u64 {
        self.received
    }
}
