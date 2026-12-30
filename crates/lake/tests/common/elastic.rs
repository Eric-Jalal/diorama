//! An Elasticsearch made up for the tests: it holds stored lines in memory and answers the
//! part of the search API that is used here, as its documentation says it answers. A text is
//! indexed as words, cut at word boundaries and written small; a field that is kept whole is
//! matched whole. A query it does not know it refuses.

use diorama_lake::{Answer, Call, Nanos, Wire};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub struct Doc {
    pub index: String,
    pub at: Nanos,
    pub source: Value,
}

pub struct FakeElastic {
    pub docs: Vec<Doc>,
    /// The fields that are kept whole. A field named with `.keyword` at its end is the whole
    /// twin of the text before it.
    pub whole: BTreeSet<String>,
    pub calls: Vec<Call>,
    pub handed: u64,
    pub received: u64,
    /// Whether a word within a word may be searched for.
    pub expensive: bool,
    /// What must stand as Authorization, if anything must.
    pub proof: Option<String>,
    /// The most lines one search may ask for.
    pub window: usize,
    /// Whether the moment of a line is kept to the nanosecond, or to the millisecond.
    pub nanos: bool,
    /// What every search does from now on instead of answering well.
    pub ailing: Option<&'static str>,
}

impl Default for FakeElastic {
    fn default() -> FakeElastic {
        let whole = ["kubernetes.namespace", "kubernetes.pod.name", "kubernetes.container.name", "stream"];
        FakeElastic {
            docs: Vec::new(),
            whole: whole.iter().map(|field| field.to_string()).collect(),
            calls: Vec::new(),
            handed: 0,
            received: 0,
            expensive: true,
            proof: None,
            window: 10_000,
            nanos: true,
            ailing: None,
        }
    }
}

/// The value under a field: under its name as written, or key by key where it has dots.
fn at<'a>(source: &'a Value, field: &str) -> Option<&'a Value> {
    if let Some(found) = source.get(field) {
        return Some(found).filter(|value| !value.is_null());
    }
    let (first, rest) = field.split_once('.')?;
    at(source.get(first)?, rest)
}

/// A text as the words it is indexed as: cut where a word ends, written small. A dot, an
/// underscore or an apostrophe between letters does not end a word.
pub fn words(text: &str) -> Vec<String> {
    let letters: Vec<char> = text.chars().collect();
    let (mut out, mut word) = (Vec::new(), String::new());
    for (place, letter) in letters.iter().enumerate() {
        let joins = ['.', '_', '\''].contains(letter)
            && place > 0
            && letters[place - 1].is_alphanumeric()
            && letters.get(place + 1).is_some_and(|next| next.is_alphanumeric());
        if letter.is_alphanumeric() || joins {
            word.extend(letter.to_lowercase());
        } else if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// Whether a text is what a pattern with stars in it describes.
fn like(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == text;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !text.starts_with(first) || !text[first.len()..].ends_with(last) {
        return false;
    }
    let mut rest = &text[first.len()..text.len() - last.len()];
    for part in &parts[1..parts.len() - 1] {
        match rest.find(part) {
            Some(found) => rest = &rest[found + part.len()..],
            None => return false,
        }
    }
    true
}

fn refuse(status: u16, kind: &str, reason: &str) -> Answer {
    let error = json!({"root_cause": [{"type": kind, "reason": reason}], "type": kind, "reason": reason});
    Answer { status, body: json!({"error": error, "status": status}).to_string() }
}

impl FakeElastic {
    /// Stores a line as Filebeat sends one: by the Elastic Common Schema, with its place in
    /// the file.
    pub fn ecs(&mut self, pod: (&str, &str, &str), at: Nanos, line: &str, offset: u64) {
        let (namespace, name, container) = pod;
        let kubernetes = json!({"namespace": namespace, "pod": {"name": name}, "container": {"name": container}});
        let source = json!({"message": line, "kubernetes": kubernetes, "log": {"offset": offset}, "stream": "stdout"});
        self.docs.push(Doc { index: "logs-kubernetes.container_logs-default".into(), at, source });
    }

    /// Stores a line as Fluent Bit sends one, into an index whose fields were mapped as they
    /// came: every text has a twin that is kept whole.
    pub fn fluent(&mut self, pod: (&str, &str, &str), at: Nanos, line: &str) {
        let (namespace, name, container) = pod;
        let kubernetes = json!({"namespace_name": namespace, "pod_name": name, "container_name": container});
        let source = json!({"log": line, "stream": "stderr", "kubernetes": kubernetes});
        self.docs.push(Doc { index: "logstash-2026.12.29".into(), at, source });
    }

    /// Stores what a program wrote as one event, with its fields beside what a shipper adds.
    pub fn event(&mut self, pod: (&str, &str, &str), at: Nanos, mut event: Value) {
        let (namespace, name, container) = pod;
        event["kubernetes"] = json!({"namespace": namespace, "pod": {"name": name}, "container": {"name": container}});
        self.docs.push(Doc { index: "logs-app-default".into(), at, source: event });
    }

    pub fn held(&self) -> usize {
        self.docs.len()
    }

    /// The bodies of the searches that were asked, in order.
    pub fn searches(&self) -> Vec<Value> {
        self.calls.iter().filter_map(|call| serde_json::from_str(&call.body).ok()).collect()
    }

    /// The text of a field of a stored line, and whether the field is one kept whole.
    fn field<'a>(&self, doc: &'a Doc, field: &str) -> (Option<&'a Value>, bool) {
        match field.strip_suffix(".keyword") {
            Some(base) if !self.whole.contains(field) => (at(&doc.source, base), true),
            _ => (at(&doc.source, field), self.whole.contains(field)),
        }
    }

    fn matches(&self, doc: &Doc, query: &Value) -> Result<bool, String> {
        let (kind, inner) = query.as_object().and_then(|query| query.iter().next()).ok_or("an empty query")?;
        let one = || inner.as_object().and_then(|inner| inner.iter().next()).ok_or(format!("[{kind}] names no field"));
        match kind.as_str() {
            "bool" => {
                let list = |name: &str| inner[name].as_array().cloned().unwrap_or_default();
                for must in list("filter").iter().chain(&list("must")) {
                    if !self.matches(doc, must)? {
                        return Ok(false);
                    }
                }
                for not in list("must_not") {
                    if self.matches(doc, &not)? {
                        return Ok(false);
                    }
                }
                // With nothing that must hold, one of what should has to; else none need.
                let should = list("should");
                let alone = list("filter").is_empty() && list("must").is_empty();
                let least = inner["minimum_should_match"].as_u64().unwrap_or(alone as u64) as usize;
                let mut held = 0;
                for any in &should {
                    held += self.matches(doc, any)? as usize;
                }
                Ok(should.is_empty() || held >= least)
            }
            "range" => {
                let (_, bounds) = one()?;
                let moment = doc.at.div_euclid(1_000_000);
                let bound = |name: &str| bounds[name].as_i64();
                Ok(bound("gte").is_none_or(|from| moment >= from)
                    && bound("gt").is_none_or(|from| moment > from)
                    && bound("lt").is_none_or(|to| moment < to)
                    && bound("lte").is_none_or(|to| moment <= to))
            }
            "term" => {
                let (field, wanted) = one()?;
                let wanted = wanted.as_str().unwrap_or_default();
                Ok(match self.field(doc, field) {
                    (Some(Value::String(has)), true) => has == wanted,
                    // A text is indexed as its words: the whole of it is none of them.
                    (Some(Value::String(has)), false) => words(has).iter().any(|word| word == wanted),
                    _ => false,
                })
            }
            "wildcard" => {
                if !self.expensive {
                    return Err(
                        "[wildcard] queries cannot be executed when 'search.allow_expensive_queries' is set to false."
                            .into(),
                    );
                }
                let (field, how) = one()?;
                let small = how["case_insensitive"] == true;
                let pattern = how["value"].as_str().unwrap_or_default();
                let pattern = if small { pattern.to_lowercase() } else { pattern.to_string() };
                Ok(match self.field(doc, field) {
                    (Some(Value::String(has)), true) => {
                        like(&pattern, &if small { has.to_lowercase() } else { has.clone() })
                    }
                    (Some(Value::String(has)), false) => words(has).iter().any(|word| like(&pattern, word)),
                    _ => false,
                })
            }
            "match_phrase" => {
                let (field, phrase) = one()?;
                let phrase = words(phrase.as_str().unwrap_or_default());
                let (Some(Value::String(has)), _) = self.field(doc, field) else {
                    return Ok(false);
                };
                Ok(!phrase.is_empty() && words(has).windows(phrase.len()).any(|run| run == phrase.as_slice()))
            }
            "exists" => Ok(self.field(doc, inner["field"].as_str().unwrap_or_default()).0.is_some()),
            other => Err(format!("unknown query [{other}]")),
        }
    }

    /// The moment of a stored line as it is sorted and counted by.
    fn moment(&self, doc: &Doc, nanos: bool) -> i64 {
        let kept = if self.nanos { doc.at } else { doc.at.div_euclid(1_000_000) * 1_000_000 };
        if nanos { kept } else { kept.div_euclid(1_000_000) }
    }

    fn search(&mut self, path: &str, body: &Value) -> Answer {
        if let Some(ailing) = self.ailing {
            return match ailing {
                "slow" => Answer { status: 200, body: json!({"took": 20000, "timed_out": true, "_shards": {"total": 3, "successful": 3, "failed": 0}, "hits": {"hits": []}}).to_string() },
                "shard" => Answer {
                    status: 200,
                    body: json!({"took": 5, "timed_out": false, "_shards": {"total": 3, "successful": 2, "failed": 1}, "hits": {"hits": []}}).to_string(),
                },
                // A shard that is not there is neither successful nor failed.
                "unassigned" => Answer {
                    status: 200,
                    body: json!({"took": 5, "timed_out": false, "_shards": {"total": 5, "successful": 4, "skipped": 0, "failed": 0}, "hits": {"hits": []}}).to_string(),
                },
                _ => refuse(503, "cluster_block_exception", "blocked by: [SERVICE_UNAVAILABLE/1/state not recovered / initialized];"),
            };
        }
        let target = path.trim_start_matches('/').split('/').next().unwrap_or("");
        let target: Vec<String> = target.split(',').map(|part| part.replace("%2A", "*")).collect();
        let aimed = |doc: &Doc| target.iter().any(|pattern| like(pattern, &doc.index));
        let size = body["size"].as_u64().unwrap_or(10) as usize;
        if size > self.window {
            let reason = format!(
                "Result window is too large, from + size must be less than or equal to: [{}] but was [{size}].",
                self.window
            );
            return refuse(400, "illegal_argument_exception", &reason);
        }
        let mut found: Vec<usize> = Vec::new();
        for (place, doc) in self.docs.iter().enumerate().filter(|(_, doc)| aimed(doc)) {
            match self.matches(doc, &body["query"]) {
                Ok(true) => found.push(place),
                Ok(false) => {}
                Err(reason) => return refuse(400, "search_phase_execution_exception", &reason),
            }
        }
        let mut said =
            json!({"took": 3, "timed_out": false, "_shards": {"total": 1, "successful": 1, "skipped": 0, "failed": 0}});
        // The count by fields and by step of time, a page of it at a time.
        if let Some(composite) = body["aggs"]["lines"]["composite"].as_object() {
            // A key as it is ordered by: numbers by their size, texts as they are spelt.
            let ordered = |value: &Value| value.as_i64().map_or(value.to_string(), |number| format!("{number:020}"));
            let mut counted: BTreeMap<Vec<String>, (Map<String, Value>, u64)> = BTreeMap::new();
            'docs: for place in &found {
                let doc = &self.docs[*place];
                let (mut key, mut order) = (Map::new(), Vec::new());
                for source in composite["sources"].as_array().into_iter().flatten() {
                    let (name, how) = source.as_object().and_then(|source| source.iter().next()).expect("a source");
                    let value = match how["terms"]["field"].as_str() {
                        Some(field) => match self.field(doc, field) {
                            (Some(value), true) => value.clone(),
                            (Some(_), false) => {
                                let reason = format!(
                                    "Text fields are not optimised for operations that require per-document field data like aggregations and sorting, so these operations are disabled by default. Please use a keyword field instead. [{field}]"
                                );
                                return refuse(400, "illegal_argument_exception", &reason);
                            }
                            (None, _) => continue 'docs,
                        },
                        None => {
                            let every = how["date_histogram"]["fixed_interval"].as_str().unwrap_or("1s");
                            let every = every.trim_end_matches('s').parse::<i64>().unwrap_or(1) * 1000;
                            json!(self.moment(doc, false).div_euclid(every) * every)
                        }
                    };
                    order.push(ordered(&value));
                    key.insert(name.clone(), value);
                }
                counted.entry(order).or_insert((key, 0)).1 += 1;
            }
            let after: Option<Vec<String>> = composite.get("after").and_then(Value::as_object).map(|after| {
                let listed = composite["sources"].as_array().into_iter().flatten();
                listed
                    .filter_map(|source| source.as_object()?.keys().next().cloned())
                    .map(|name| ordered(&after[&name]))
                    .collect()
            });
            let rest: Vec<&(Map<String, Value>, u64)> = counted
                .iter()
                .filter(|(order, _)| after.as_ref().is_none_or(|after| *order > after))
                .map(|(_, held)| held)
                .collect();
            let page = composite["size"].as_u64().unwrap_or(10) as usize;
            let buckets: Vec<Value> =
                rest.iter().take(page).map(|(key, count)| json!({"key": key, "doc_count": count})).collect();
            let mut lines = json!({"buckets": buckets});
            // A key to ask on from comes with every page that holds anything, the last too.
            if let Some((last, _)) = rest.iter().take(page).next_back() {
                lines["after_key"] = Value::Object(last.clone());
            }
            said["aggregations"] = json!({"lines": lines});
        }
        // The lines themselves, in the order asked for.
        let nanos = body["sort"][0]
            .as_object()
            .and_then(|sort| sort.values().next())
            .is_some_and(|how| how["numeric_type"] == "date_nanos");
        let newest =
            body["sort"][0].as_object().and_then(|sort| sort.values().next()).is_some_and(|how| how["order"] == "desc");
        let place_in_file = |doc: &Doc| at(&doc.source, "log.offset").and_then(Value::as_u64);
        found.sort_by_key(|place| (self.moment(&self.docs[*place], true), place_in_file(&self.docs[*place]), *place));
        if newest {
            found.reverse();
        }
        found.truncate(size);
        self.handed += found.len() as u64;
        let wanted: Vec<&str> = body["_source"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let hits: Vec<Value> = found
            .iter()
            .map(|place| {
                let doc = &self.docs[*place];
                // Only the fields that were asked for come back, each where it was.
                let mut source = Map::new();
                for field in &wanted {
                    if let Some(value) = at(&doc.source, field) {
                        let mut into = &mut source;
                        let mut parts = field.split('.').peekable();
                        while let Some(part) = parts.next() {
                            if parts.peek().is_none() {
                                into.insert(part.to_string(), value.clone());
                                break;
                            }
                            let next = into.entry(part.to_string()).or_insert_with(|| json!({}));
                            into = next.as_object_mut().expect("an object");
                        }
                    }
                }
                json!({"_index": doc.index, "_id": place.to_string(), "_score": null, "_source": source, "sort": [self.moment(doc, nanos), place_in_file(doc), place]})
            })
            .collect();
        said["hits"] = json!({"max_score": null, "hits": hits});
        Answer { status: 200, body: said.to_string() }
    }
}

impl Wire for FakeElastic {
    fn send(&mut self, calls: Vec<Call>) -> Vec<Result<Answer, String>> {
        let mut answers = Vec::new();
        for call in calls {
            let proved = self.proof.as_ref().is_none_or(|proof| {
                call.headers.iter().any(|(name, value)| name.eq_ignore_ascii_case("authorization") && value == proof)
            });
            let path =
                call.url.split_once("://").and_then(|(_, rest)| rest.find('/').map(|at| &rest[at..])).unwrap_or("/");
            let path = path.split('?').next().unwrap_or("/").to_string();
            let answer = match (proved, serde_json::from_str::<Value>(&call.body)) {
                (false, _) => {
                    refuse(401, "security_exception", "missing authentication credentials for REST request [/_search]")
                }
                (true, Ok(body)) if path.ends_with("/_search") && call.method == "POST" => self.search(&path, &body),
                _ => refuse(400, "illegal_argument_exception", "not a search this Elasticsearch knows"),
            };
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
