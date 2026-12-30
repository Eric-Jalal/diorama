//! Elasticsearch, asked for no more than matters. Elasticsearch has every word of a text
//! indexed, cut at word boundaries and written small: a search for a word is answered from
//! the index and not by going through lines. It cannot be asked where a line begins or what
//! follows a word, so it gives every line that holds one, and the rest is sorted out here.
//! What is asked: a count by field and by step of time (an aggregation), the lines that hold
//! what may announce a fault, and what one container printed from a moment on.

use crate::ask::{Template, brief, encoded};
use crate::http::{Answer, Call, Wire};
use crate::{Body, Budget, Counted, Entry, Head, Heads, Lake, MILLI, Nanos, SECOND, Slice, Spent};
use diorama_model::{PHRASES, THROWN};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// How a shipper names things in what it sends to Elasticsearch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fields {
    /// The field of the moment a line was printed.
    pub time: String,
    /// The fields a line may be said under, and those the calls of a fault may be under.
    pub said: Vec<String>,
    pub calls: Vec<String>,
    /// Of the fields a line may be said under, those that always hold what was printed, as
    /// it was printed. What stands under another may be what a program was told to say.
    pub printed: Vec<String>,
    /// Whether the shipper carries a printed line on under the other fields too, unless
    /// something took it apart: Filebeat does, under `message`. A shipper that keeps the
    /// printed line under a field of its own does not: what stands under `message` beside
    /// that is a logger's message.
    pub carried: bool,
    /// A field and the value in it by which a shipper says that it joined several printed
    /// lines into the one that is stored.
    pub joined: Vec<(String, String)>,
    /// The fields a logger says how grave an event is under. Where one stands beside what
    /// is said, a shipper took a logger's event apart, and what is said is the logger's
    /// message and not a printed line.
    pub level: Vec<String>,
    /// For each name a key may use: the field it is read from, and the field it is counted
    /// and picked by, which has to be one that is kept whole and not cut into words.
    pub names: Vec<(String, String, String)>,
    /// The fields that tell one container's lines from another's, beside those of the key.
    pub telling: Vec<(String, String)>,
    /// The field of a line's place in its file, where a shipper wrote one: it puts the lines
    /// of one moment in order.
    pub order: String,
    /// What is added to the name of a field of text to name its twin that is kept whole,
    /// where the index has such twins: a field that is none of the known ones is counted and
    /// picked by its twin.
    pub twin: String,
}

impl Fields {
    /// As Filebeat and Elastic Agent name things, by the Elastic Common Schema.
    pub fn ecs() -> Fields {
        let name = |name: &str, field: &str| (name.to_string(), field.to_string(), field.to_string());
        Fields {
            time: "@timestamp".into(),
            said: vec!["message".into()],
            calls: called("error.stack_trace"),
            names: vec![
                name("namespace", "kubernetes.namespace"),
                name("pod", "kubernetes.pod.name"),
                name("container", "kubernetes.container.name"),
            ],
            telling: vec![("kubernetes.container.name".into(), "kubernetes.container.name".into())],
            order: "log.offset".into(),
            twin: String::new(),
            printed: Vec::new(),
            carried: true,
            // Filebeat flags an event it made of several lines.
            joined: vec![("log.flags".into(), "multiline".into())],
            level: LEVELS.iter().map(|field| field.to_string()).collect(),
        }
    }

    /// As Fluent Bit and Fluentd name things with their Kubernetes filter, in an index whose
    /// fields Elasticsearch mapped by itself: each text has a twin that is kept whole.
    pub fn fluent() -> Fields {
        let name = |name: &str, field: &str| (name.to_string(), field.to_string(), format!("{field}.keyword"));
        Fields {
            time: "@timestamp".into(),
            said: vec!["log".into(), "message".into()],
            calls: called("stack_trace"),
            names: vec![
                name("namespace", "kubernetes.namespace_name"),
                name("pod", "kubernetes.pod_name"),
                name("container", "kubernetes.container_name"),
            ],
            telling: vec![("kubernetes.container_name".into(), "kubernetes.container_name.keyword".into())],
            order: "log.offset".into(),
            twin: ".keyword".into(),
            // `log` is the line as the runtime wrote it down.
            printed: vec!["log".into()],
            carried: false,
            joined: Vec::new(),
            level: LEVELS.iter().map(|field| field.to_string()).collect(),
        }
    }

    pub fn named(name: &str) -> Option<Fields> {
        match name {
            "ecs" => Some(Fields::ecs()),
            "fluent" => Some(Fields::fluent()),
            _ => None,
        }
    }

    /// The field a name of the key is read from, and the one it is counted by. A name that
    /// is none of the known ones is taken to be a field itself: it is read under its name,
    /// and counted by its twin that is kept whole where the index has twins, whether the
    /// name was given with the twin's ending or without.
    fn of(&self, name: &str) -> (String, String) {
        if let Some((_, read, counted)) = self.names.iter().find(|(known, ..)| known == name) {
            return (read.clone(), counted.clone());
        }
        // A twin is no field of what was stored: a name given with its ending is read
        // without it, whatever the index is taken to be.
        let read = name.strip_suffix(".keyword").unwrap_or(name);
        let counted = match self.twin.as_str() {
            "" => name.to_string(),
            twin => format!("{read}{twin}"),
        };
        (read.to_string(), counted)
    }
}

/// The names a logger gives the field that says how grave an event is.
const LEVELS: [&str; 7] = ["log.level", "level", "severity", "levelname", "loglevel", "lvl", "@l"];

/// The fields the calls of a fault may be stored under: the one a shipper of a kind writes
/// first, and after it every name a logger carries them under in its line of JSON, which is
/// where they stand once a shipper took that line apart.
fn called(first: &str) -> Vec<String> {
    let rest = diorama_feed::CALLS.iter().filter(|name| **name != first);
    std::iter::once(first).chain(rest.copied()).map(String::from).collect()
}

/// Names among those that are too plain to ask a store by: an index may hold a field so
/// called that says something else, and every line of it would come. They are read where
/// they stand beside a line that came for another reason.
const PLAIN: [&str; 2] = ["stack", "exception"];

/// The value under a field of what was stored: under its name as written, or key by key
/// where the name has dots.
fn at<'a>(source: &'a Value, field: &str) -> Option<&'a Value> {
    if let Some(found) = source.get(field) {
        return Some(found);
    }
    let (first, rest) = field.split_once('.')?;
    at(source.get(first)?, rest)
}

pub struct Elastic<W: Wire> {
    wire: W,
    base: String,
    headers: Vec<(String, String)>,
    /// Which indices: a pattern, or several with commas between.
    target: String,
    key: Template,
    fields: Fields,
    /// Fields that must have a value, as a namespace that alone is read.
    only: Vec<(String, String)>,
    budget: Budget,
    asked: u64,
}

impl<W: Wire> Elastic<W> {
    /// How many pages of counts are asked for at most in one counting, and how many pairs of
    /// a thing and a step a page holds.
    const PAGES: usize = 10;
    const PAGE: usize = 1000;

    pub fn new(
        wire: W,
        address: &str,
        target: &str,
        key: Template,
        fields: Fields,
        headers: Vec<(String, String)>,
    ) -> Self {
        let base = address.trim_end_matches('/').to_string();
        let mut headers = headers;
        headers.push(("Content-Type".into(), "application/json".into()));
        // A key that names a twin says that the index has twins: one that Elasticsearch
        // mapped by itself, where every text is cut into words and has a twin kept whole.
        // Then everything that is counted or picked by is so by its twin, the container
        // and the namespace too: picked by the text, a name the index cuts in two would
        // find nothing, and one that is part of another would find both.
        let mut fields = fields;
        if fields.twin.is_empty() && key.names().iter().any(|name| name.ends_with(".keyword")) {
            fields.twin = ".keyword".into();
            fields.names.iter_mut().for_each(|(_, read, counted)| *counted = format!("{read}.keyword"));
            fields.telling.iter_mut().for_each(|(read, picked)| *picked = format!("{read}.keyword"));
        }
        Elastic {
            wire,
            base,
            headers,
            target: target.trim().to_string(),
            key,
            fields,
            only: Vec::new(),
            budget: Budget::default(),
            asked: 0,
        }
    }

    pub fn with(mut self, budget: Budget) -> Self {
        self.budget = budget;
        self
    }

    /// Reads only what has this value in a field of the key, as one namespace.
    pub fn only(mut self, name: &str, value: &str) -> Self {
        self.only.push((self.fields.of(name).1, value.to_string()));
        self
    }

    /// The wire it asks over.
    pub fn wire(&mut self) -> &mut W {
        &mut self.wire
    }

    /// What picks the lines that may announce a fault: a word that holds a thrown name's
    /// ending, in any of the fields a line is said under; a phrase; or a field that carries
    /// the calls of a fault, which only a fault has.
    pub fn announcing(&self) -> Value {
        let mut any: Vec<Value> = Vec::new();
        for field in &self.fields.said {
            for name in THROWN {
                let within = format!("*{}*", name.to_lowercase());
                any.push(json!({"wildcard": {field: {"value": within, "case_insensitive": true}}}));
            }
            // A phrase that holds such a name is found by the name already.
            for phrase in PHRASES.iter().filter(|phrase| !THROWN.iter().any(|name| phrase.contains(name))) {
                any.push(json!({"match_phrase": {field: phrase.trim()}}));
            }
        }
        for field in self.fields.calls.iter().filter(|field| !PLAIN.contains(&field.as_str())) {
            any.push(json!({"exists": {"field": field}}));
        }
        json!({"bool": {"should": any, "minimum_should_match": 1}})
    }

    /// The moments of a stretch as Elasticsearch is given them: milliseconds since 1970.
    fn stretch(&self, from: Nanos, to: Nanos) -> Value {
        let (from, to) = (from.div_euclid(MILLI), (to + MILLI - 1).div_euclid(MILLI));
        json!({"range": {&self.fields.time: {"gte": from, "lt": to, "format": "epoch_millis"}}})
    }

    /// What every line that is asked for has to have: the value that was said to be the only
    /// one read, and a value in each field the key is made of. A store holds lines that are
    /// of no pod, of a host or of another service: they are not what is asked for, and a
    /// page must not be spent on them.
    fn picked(&self) -> Vec<Value> {
        let only = self.only.iter().map(|(field, value)| json!({"term": {field: value}}));
        let keyed = self.key.names().into_iter().map(|name| json!({"exists": {"field": self.fields.of(name).0}}));
        only.chain(keyed).collect()
    }

    /// The order lines are put in: by their moment, to the nanosecond where it is kept so,
    /// then by their place in the file, then as they were stored.
    fn order(&self, newest: bool) -> Value {
        let way = if newest { "desc" } else { "asc" };
        json!([
            {&self.fields.time: {"order": way, "numeric_type": "date_nanos"}},
            {&self.fields.order: {"order": way, "unmapped_type": "long"}},
            {"_doc": {"order": way}}
        ])
    }

    fn search(&self, body: Value) -> Call {
        let target: String =
            self.target.split(',').map(|part| encoded(part.trim()).replace("%2A", "*")).collect::<Vec<_>>().join(",");
        // An answer in part is not wanted: where a shard cannot answer, Elasticsearch is to
        // say so and not give what the others have.
        let how = "ignore_unavailable=true&allow_no_indices=true&allow_partial_search_results=false";
        let url = format!("{}/{target}/_search?{how}", self.base);
        Call::post(url, body.to_string()).with(&self.headers)
    }

    /// Sends searches and reads each answer. An answer that is not whole is no answer: a
    /// search that ran out of time or lost a shard would be taken for all there is.
    fn ask(&mut self, calls: Vec<Call>) -> Vec<Result<Value, String>> {
        self.asked += calls.len() as u64;
        self.wire.send(calls).into_iter().map(read).collect()
    }

    /// The fields of a stored line that are brought over.
    fn wanted(&self, with_key: bool) -> Vec<String> {
        let mut fields: Vec<String> = self.fields.said.iter().chain(&self.fields.calls).cloned().collect();
        fields.extend(self.fields.level.iter().cloned());
        fields.extend(self.fields.joined.iter().map(|(field, _)| field.clone()));
        if with_key {
            fields.extend(self.key.names().iter().map(|name| self.fields.of(name).0));
            fields.extend(self.fields.telling.iter().map(|(read, _)| read.clone()));
        }
        fields
    }

    /// One stored line as an entry: its moment, and what it says.
    ///
    /// The moment is given to the millisecond, also of a store that keeps it finer: a stretch
    /// is asked for by milliseconds, and a moment known finer than it can be asked for could
    /// not be asked for again. The order of the lines within one is the store's.
    ///
    /// What was printed is handed on as it is: a line, or the lines a shipper joined. Where
    /// the calls of a fault are stored beside what is said, the two are handed on as an
    /// event that carries its calls, as a logger that writes JSON would have printed it. And
    /// where a shipper took a logger's event apart, what is said is what the program was
    /// told to say: it is handed on as the message of an event, which is one line whatever
    /// is written in it, and is not looked into.
    fn entry(&self, hit: &Value) -> Option<Entry> {
        let at = hit["sort"][0].as_i64()?.div_euclid(MILLI) * MILLI;
        let source = &hit["_source"];
        let text_of = |field: &String| at_field(source, field).and_then(Value::as_str);
        let said = self.fields.said.iter().find_map(|field| Some((field, text_of(field)?)));
        let calls = self.fields.calls.iter().find_map(|field| at_field(source, field));
        let text = match (said, calls) {
            (Some((field, said)), _) if self.fields.printed.contains(field) => said.to_string(),
            (said, Some(calls)) => {
                json!({"message": said.map_or("", |(_, said)| said), "stack_trace": calls}).to_string()
            }
            (Some((_, said)), None) if self.told(source, said) => json!({"message": said}).to_string(),
            (Some((_, said)), None) => said.to_string(),
            (None, None) => return None,
        };
        Some(Entry { at, text })
    }

    /// Whether what is stored as said is what a program was told to say, and not a line it
    /// printed. It is where the shipper keeps printed lines under a field of their own and
    /// this is another. Else it is a printed line, or the lines the shipper says it joined;
    /// unless it holds a line end without the shipper saying so, which no line that was read
    /// as one does, or a level stands beside it: then something took a logger's event apart.
    fn told(&self, source: &Value, said: &str) -> bool {
        if !self.fields.carried {
            return true;
        }
        let joined = self.fields.joined.iter().any(|(field, value)| match at_field(source, field) {
            Some(Value::String(flag)) => flag == value,
            Some(Value::Array(flags)) => flags.iter().any(|flag| flag == value),
            _ => false,
        });
        !joined
            && (said.contains(['\n', '\r']) || self.fields.level.iter().any(|field| at_field(source, field).is_some()))
    }
}

fn at_field<'a>(source: &'a Value, field: &str) -> Option<&'a Value> {
    at(source, field).filter(|value| !value.is_null())
}

fn read(answer: Result<Answer, String>) -> Result<Value, String> {
    let answer = answer.map_err(|error| format!("elasticsearch: {error}"))?;
    let said: Value = serde_json::from_str(&answer.body).unwrap_or(Value::Null);
    if answer.status != 200 {
        let why = match (said["error"]["type"].as_str(), said["error"]["reason"].as_str()) {
            (Some(kind), Some(reason)) => format!("{kind}: {}", brief(reason)),
            _ => brief(&answer.body),
        };
        return Err(format!("elasticsearch answered {}: {why}", answer.status));
    }
    if said.is_null() {
        return Err("elasticsearch's answer is not JSON".into());
    }
    if said["timed_out"] == true {
        return Err("elasticsearch ran out of time and answered in part".into());
    }
    // A shard that failed is counted as failed; one that is not there is counted nowhere:
    // then fewer answered than there are.
    let shards = |name: &str| said["_shards"][name].as_u64().unwrap_or(0);
    let (failed, missing) = (shards("failed"), shards("total").saturating_sub(shards("successful") + shards("failed")));
    match (failed, missing) {
        (0, 0) => Ok(said),
        (0, missing) => Err(format!("elasticsearch answered in part: {missing} shards did not answer")),
        (failed, _) => Err(format!("elasticsearch answered in part: {failed} shards failed")),
    }
}

impl<W: Wire> Lake for Elastic<W> {
    fn name(&self) -> String {
        "elasticsearch".into()
    }

    fn count(&mut self, slice: Slice, step: Nanos) -> Result<Option<Counted>, String> {
        let names: Vec<String> = self.key.names().into_iter().map(String::from).collect();
        let mut sources: Vec<Value> = Vec::new();
        for (place, name) in names.iter().enumerate() {
            sources.push(json!({format!("n{place}"): {"terms": {"field": self.fields.of(name).1}}}));
        }
        let every = format!("{}s", step / SECOND);
        sources.push(json!({"at": {"date_histogram": {"field": &self.fields.time, "fixed_interval": every}}}));
        let mut filter = vec![self.stretch(slice.from, slice.to), self.announcing()];
        filter.extend(self.picked());
        let mut of = Vec::new();
        let mut after: Option<Value> = None;
        for _ in 0..Self::PAGES {
            let mut composite = json!({"size": Self::PAGE, "sources": sources});
            if let Some(after) = after.take() {
                composite["after"] = after;
            }
            let body = json!({
                "size": 0,
                "track_total_hits": false,
                "timeout": "20s",
                "query": {"bool": {"filter": filter}},
                "aggs": {"lines": {"composite": composite}}
            });
            let call = self.search(body);
            let said = self.ask(vec![call]).pop().unwrap_or_else(|| Err("elasticsearch was not asked".into()))?;
            let lines = &said["aggregations"]["lines"];
            for bucket in lines["buckets"].as_array().into_iter().flatten() {
                let named = |name: &str| {
                    let place = names.iter().position(|known| *known == name)?;
                    let value = &bucket["key"][format!("n{place}")];
                    value.as_str().map(String::from).or_else(|| value.as_i64().map(|number| number.to_string()))
                };
                let (key, at, count) =
                    (self.key.fill(&named), bucket["key"]["at"].as_i64(), bucket["doc_count"].as_u64());
                if let (Some(key), Some(at), Some(count)) = (key, at, count) {
                    of.push((key, at.saturating_mul(MILLI), count));
                }
            }
            // Elasticsearch gives a key to ask on from with every page that holds anything,
            // the last too: a page that is not full is the last.
            let full = lines["buckets"].as_array().is_some_and(|buckets| buckets.len() >= Self::PAGE);
            after = lines.get("after_key").filter(|key| full && !key.is_null()).cloned();
            if after.is_none() {
                return Ok(Some(Counted { of, whole: true }));
            }
        }
        // More things and steps have lines than were paged through: there are at least these.
        Ok(Some(Counted { of, whole: false }))
    }

    fn heads(&mut self, slice: Slice, most: usize, newest: bool) -> Result<Heads, String> {
        let mut filter = vec![self.stretch(slice.from, slice.to), self.announcing()];
        filter.extend(self.picked());
        let body = json!({
            "size": most,
            "track_total_hits": false,
            "timeout": "20s",
            "_source": self.wanted(true),
            "sort": self.order(newest),
            "query": {"bool": {"filter": filter}}
        });
        let call = self.search(body);
        let said = self.ask(vec![call]).pop().unwrap_or_else(|| Err("elasticsearch was not asked".into()))?;
        let hits = said["hits"]["hits"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        // Asked for the newest first, the lines come the newest first, those of one moment
        // too: they are gone through backwards, so that the lines of a moment stand in the
        // order they were printed.
        let in_order: Vec<&Value> = if newest { hits.iter().rev().collect() } else { hits.iter().collect() };
        let mut heads = Vec::new();
        for hit in in_order {
            let source = &hit["_source"];
            let text_of = |field: &str| at_field(source, field).and_then(Value::as_str).map(String::from);
            let key = self.key.fill(&|name| text_of(&self.fields.of(name).0));
            let (Some(entry), Some(key)) = (self.entry(hit), key) else {
                continue;
            };
            // What tells this container's lines from another's, by the fields that pick.
            let mut stream: BTreeMap<String, String> = BTreeMap::new();
            for name in self.key.names() {
                let (read, picked) = self.fields.of(name);
                stream.extend(text_of(&read).map(|value| (picked, value)));
            }
            for (read, picked) in &self.fields.telling {
                stream.extend(text_of(read).map(|value| (picked.clone(), value)));
            }
            let stream = serde_json::to_string(&stream).unwrap_or_default();
            heads.push(Head { stream, key, at: entry.at, text: entry.text });
        }
        heads.sort_by_key(|head| head.at);
        let moments = || hits.iter().filter_map(|hit| Some(hit["sort"][0].as_i64()?.div_euclid(MILLI) * MILLI));
        let between = moments().min().zip(moments().max());
        Ok(Heads { heads, more: hits.len() >= most, between })
    }

    fn bodies(&mut self, of: &[Head], most: usize, until: Nanos) -> Vec<Result<Body, String>> {
        let mut calls = Vec::new();
        for head in of {
            let stream: BTreeMap<String, String> = serde_json::from_str(&head.stream).unwrap_or_default();
            let mut filter = vec![self.stretch(head.at.div_euclid(MILLI) * MILLI, until.max(head.at + MILLI))];
            filter.extend(stream.iter().map(|(field, value)| json!({"term": {field: value}})));
            let body = json!({
                "size": most,
                "track_total_hits": false,
                "timeout": "20s",
                "_source": self.wanted(false),
                "sort": self.order(false),
                "query": {"bool": {"filter": filter}}
            });
            calls.push(self.search(body));
        }
        if calls.is_empty() {
            return Vec::new();
        }
        let answers = self.ask(calls);
        let lines = |said: Value| -> Body {
            let hits = said["hits"]["hits"].as_array().into_iter().flatten();
            Body::from(hits.filter_map(|hit| self.entry(hit)).collect::<Vec<Entry>>())
        };
        answers.into_iter().map(|answer| answer.map(lines)).collect()
    }

    fn budget(&self) -> Budget {
        self.budget
    }

    fn spent(&self) -> Spent {
        Spent { asked: self.asked, received: self.wire.received(), looked: 0 }
    }
}
