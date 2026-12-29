//! CloudWatch Logs, asked for no more than matters. It filters the events of a log group by
//! a pattern on its own machines and gives those that match, a page at a time; and it gives
//! what one log stream holds from a moment on. It does not count for the asking: to count is
//! another service of it, asked and paid for apart, so here the heads are counted as they
//! come. Every call is signed with keys that are named, never with whatever keys the machine
//! happens to hold.

use crate::ask::{Template, brief};
use crate::http::{Answer, Call, Wire};
use crate::sigv4::{Keys, sign};
use crate::{Budget, Counted, Entry, Head, Heads, Lake, MILLI, Nanos, SECOND, Slice, Spent};
use diorama_model::{PHRASES, THROWN};
use serde_json::{Value, json};

/// The moment from which CloudWatch gives the newest events first when asked to: for a
/// stretch that begins before 2024 it gives the oldest first whatever is asked.
const NEWEST_FROM: i64 = 1_704_067_200_000;

pub struct CloudWatch<W: Wire> {
    wire: W,
    endpoint: String,
    region: String,
    /// The log group, by its name or by its ARN.
    group: String,
    key: Template,
    keys: Keys,
    /// The moment now, in milliseconds since 1970: a call is signed with it.
    now: Box<dyn Fn() -> i64 + Send>,
    budget: Budget,
    asked: u64,
}

/// What a phrase begins with that may stand in a pattern of CloudWatch's without being
/// written another way: letters, digits and a few signs.
fn plain(phrase: &str) -> &str {
    let end = phrase.find(|letter: char| !(letter.is_ascii_alphanumeric() || ":_#=@/;,-".contains(letter)));
    &phrase[..end.unwrap_or(phrase.len())]
}

/// The pattern CloudWatch filters by: a line that holds a thrown name's ending, or the
/// beginning of a phrase that announces. It is wider than what announces: CloudWatch is not
/// asked what follows a word, as its patterns have no way to group, and what announces
/// nothing is dropped here.
pub fn pattern() -> String {
    let mut any: Vec<&str> = THROWN.to_vec();
    any.extend(
        PHRASES.iter().filter(|phrase| !THROWN.iter().any(|name| phrase.contains(name))).map(|phrase| plain(phrase)),
    );
    format!("%{}%", any.join("|"))
}

/// The pod, the namespace and the container a log stream is of, by the name the shipper
/// gave it: the name of the container's file on the node, which Kubernetes makes of them.
fn of_stream(stream: &str) -> Option<[&str; 3]> {
    let file = stream.rsplit_once("containers.").map_or(stream, |(_, file)| file).strip_suffix(".log")?;
    let mut parts = file.splitn(3, '_');
    let (pod, namespace, rest) = (parts.next()?, parts.next()?, parts.next()?);
    let container = rest.rsplit_once('-').map_or(rest, |(container, _)| container);
    Some([pod, namespace, container])
}

impl<W: Wire> CloudWatch<W> {
    /// How many pages of events are asked for at most in one asking for heads.
    const PAGES: usize = 5;

    /// CloudWatch Logs of a Region. The Region is part of the address and of the signature.
    pub fn new(wire: W, region: &str, group: &str, key: Template, keys: Keys) -> Result<CloudWatch<W>, String> {
        let sound = !region.is_empty()
            && region.bytes().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-');
        if !sound {
            return Err(format!("{region} is not the name of a Region"));
        }
        let endpoint = format!("https://logs.{region}.amazonaws.com/");
        let now = Box::new(|| {
            let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            since.map_or(0, |since| since.as_millis() as i64)
        });
        // CloudWatch allows an account few calls a second, in some Regions five: a round
        // asks for little, and its readings go one after the other.
        let budget = Budget { bodies: 6, ..Budget::default() };
        Ok(CloudWatch {
            wire,
            endpoint,
            region: region.into(),
            group: group.trim().into(),
            key,
            keys,
            now,
            budget,
            asked: 0,
        })
    }

    /// Asked at another address than Amazon's, as a stand-in on this machine has.
    pub fn at(mut self, endpoint: &str) -> CloudWatch<W> {
        self.endpoint = format!("{}/", endpoint.trim_end_matches('/'));
        self
    }

    /// With another clock than the machine's.
    pub fn clocked(mut self, now: impl Fn() -> i64 + Send + 'static) -> CloudWatch<W> {
        self.now = Box::new(now);
        self
    }

    pub fn with(mut self, budget: Budget) -> CloudWatch<W> {
        self.budget = budget;
        self
    }

    /// The wire it asks over.
    pub fn wire(&mut self) -> &mut W {
        &mut self.wire
    }

    /// The log group as CloudWatch is told of it: by name, or by its ARN.
    fn grouped(&self, mut body: Value) -> Value {
        let named = if self.group.starts_with("arn:") { "logGroupIdentifier" } else { "logGroupName" };
        body[named] = json!(self.group);
        body
    }

    /// One call: what is to be done, and with what. It is signed as it goes.
    fn ask(&mut self, action: &str, body: Value) -> Result<Value, String> {
        let headers = [
            ("Content-Type".to_string(), "application/x-amz-json-1.1".to_string()),
            ("X-Amz-Target".to_string(), format!("Logs_20140328.{action}")),
        ];
        let mut call = Call::post(self.endpoint.clone(), body.to_string()).with(&headers);
        sign(&mut call, &self.keys, &self.region, "logs", (self.now)())?;
        self.asked += 1;
        let answer = self.wire.send(vec![call]).pop().unwrap_or_else(|| Err("cloudwatch was not asked".into()));
        read(answer.map_err(|error| format!("cloudwatch: {error}"))?)
    }

    /// The key of the thing an event is of: by what the shipper wrote into the event, or by
    /// the name of the stream it is in.
    fn of(&self, message: &str, stream: &str) -> Option<String> {
        let event: Value = if message.trim_start().starts_with('{') {
            serde_json::from_str(message).unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        let written = |name: &str| event["kubernetes"][name].as_str().map(String::from);
        let named = of_stream(stream);
        self.key.fill(&|name| match name {
            "pod" => written("pod_name").or_else(|| named.map(|[pod, ..]| pod.to_string())),
            "namespace" => written("namespace_name").or_else(|| named.map(|[_, namespace, _]| namespace.to_string())),
            "container" => written("container_name").or_else(|| named.map(|[.., container]| container.to_string())),
            "stream" => Some(stream.to_string()),
            other => written(other),
        })
    }
}

fn read(answer: Answer) -> Result<Value, String> {
    let said: Value = serde_json::from_str(&answer.body).unwrap_or(Value::Null);
    if answer.status == 200 && !said.is_null() {
        return Ok(said);
    }
    // What went wrong is named in the answer, sometimes with where the name is from before it.
    let kind = said["__type"].as_str().map(|kind| kind.rsplit_once('#').map_or(kind, |(_, kind)| kind));
    let why = said["message"].as_str().or(said["Message"].as_str());
    Err(match (kind, why) {
        (Some(kind), Some(why)) => format!("cloudwatch answered {}: {kind}: {}", answer.status, brief(why)),
        (Some(kind), None) => format!("cloudwatch answered {}: {kind}", answer.status),
        _ => format!("cloudwatch answered {}: {}", answer.status, brief(&answer.body)),
    })
}

impl<W: Wire> Lake for CloudWatch<W> {
    fn name(&self) -> String {
        "cloudwatch".into()
    }

    fn count(&mut self, _slice: Slice, _step: Nanos) -> Result<Option<Counted>, String> {
        Ok(None)
    }

    fn heads(&mut self, slice: Slice, most: usize, newest: bool) -> Result<Heads, String> {
        // Its moments are milliseconds, and both ends of a stretch are part of it.
        let (from, to) = (slice.from.div_euclid(MILLI), (slice.to - 1).div_euclid(MILLI));
        let newest = newest && from >= NEWEST_FROM;
        let mut heads: Vec<Head> = Vec::new();
        let mut token: Option<String> = None;
        let mut more = false;
        // What CloudWatch gave, of a thing or not: how many events, and between which moments.
        let (mut given, mut between): (usize, Option<(Nanos, Nanos)>) = (0, None);
        for page in 0..Self::PAGES {
            let limit = most.saturating_sub(given).clamp(1, 10_000);
            let mut body = self.grouped(json!({
                "startTime": from,
                "endTime": to,
                "filterPattern": pattern(),
                "limit": limit,
                "startFromHead": !newest
            }));
            if let Some(token) = token.take() {
                body["nextToken"] = json!(token);
            }
            let said = self.ask("FilterLogEvents", body)?;
            for event in said["events"].as_array().into_iter().flatten() {
                let (at, message, stream) =
                    (event["timestamp"].as_i64(), event["message"].as_str(), event["logStreamName"].as_str());
                let (Some(at), Some(message), Some(stream)) = (at, message, stream) else {
                    continue;
                };
                given += 1;
                let moment = at * MILLI;
                between =
                    Some(between.map_or((moment, moment), |(oldest, newest)| (oldest.min(moment), newest.max(moment))));
                if let Some(key) = self.of(message, stream) {
                    heads.push(Head { stream: stream.to_string(), key, at: at * MILLI, text: message.to_string() });
                }
            }
            // A page may be empty and not the last: only a page with no token after it is.
            token = said["nextToken"].as_str().map(String::from);
            if token.is_none() {
                break;
            }
            more = given >= most || page + 1 == Self::PAGES;
            if more {
                break;
            }
        }
        heads.sort_by_key(|head| head.at);
        Ok(Heads { heads, more, between })
    }

    fn bodies(&mut self, of: &[Head], most: usize, until: Nanos) -> Vec<Result<Vec<Entry>, String>> {
        let mut answers = Vec::new();
        for head in of {
            let from = head.at.div_euclid(MILLI);
            let body = self.grouped(json!({
                "logStreamName": head.stream,
                "startTime": from,
                "endTime": (until + MILLI - 1).div_euclid(MILLI).max(from + 1),
                "limit": most.clamp(1, 10_000),
                "startFromHead": true
            }));
            answers.push(self.ask("GetLogEvents", body).map(|said| {
                let events = said["events"].as_array().into_iter().flatten();
                let entry = |event: &Value| {
                    Some(Entry {
                        at: event["timestamp"].as_i64()? * MILLI,
                        text: event["message"].as_str()?.to_string(),
                    })
                };
                events.filter_map(entry).collect()
            }));
        }
        answers
    }

    fn budget(&self) -> Budget {
        self.budget
    }

    fn spent(&self) -> Spent {
        Spent { asked: self.asked, received: self.wire.received(), looked: 0 }
    }

    fn every(&self) -> Nanos {
        5 * SECOND
    }
}
