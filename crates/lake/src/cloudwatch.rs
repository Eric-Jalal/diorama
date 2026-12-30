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
use std::cell::OnceCell;
use std::time::{Duration, Instant};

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
    /// How long lies at least between the beginnings of two calls, and when the last began.
    gap: Duration,
    last: Option<Instant>,
}

/// What a phrase begins with that may stand in a pattern of CloudWatch's as it is: letters,
/// digits and the few signs its documents list for a pattern in percent signs. A space is
/// not among them.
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
    /// How many pages of events are asked for at most in one asking for heads that has
    /// something to show for it, and how many where nothing has come yet or all have to be
    /// gone through: a page may be empty and not the last.
    const PAGES: usize = 5;
    const THROUGH: usize = 50;
    /// How many pages are asked for at most of what one stream printed after a head.
    const ON: usize = 4;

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
        // An ARN is shown with a colon and a star at its end; asked by, it has neither.
        let group = group.trim();
        let group = if group.starts_with("arn:") { group.trim_end_matches(":*") } else { group };
        Ok(CloudWatch {
            wire,
            endpoint,
            region: region.into(),
            group: group.into(),
            key,
            keys,
            now,
            budget,
            asked: 0,
            gap: Duration::from_millis(200),
            last: None,
        })
    }

    /// With another length of time between two calls than a fifth of a second, which keeps
    /// to five calls a second: the fewest CloudWatch allows an account in any Region. An
    /// asking that has many pages to go through would otherwise send them as fast as they
    /// are answered.
    pub fn paced(mut self, gap: Duration) -> CloudWatch<W> {
        self.gap = gap;
        self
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
        if let Some(since) = self.last.map(|last| last.elapsed()).filter(|since| *since < self.gap) {
            std::thread::sleep(self.gap - since);
        }
        self.last = Some(Instant::now());
        sign(&mut call, &self.keys, &self.region, "logs", (self.now)())?;
        self.asked += 1;
        let answer = self.wire.send(vec![call]).pop().unwrap_or_else(|| Err("cloudwatch was not asked".into()));
        read(answer.map_err(|error| format!("cloudwatch: {error}"))?)
    }

    /// The key of the thing an event is of: by the name of the stream it is in, which the
    /// shipper gave it; and only where that names nothing, by what is written in the event.
    /// What is in the event may be what the pod itself printed: a pod must not be able to
    /// say of its own lines that they are another pod's.
    fn of(&self, message: &str, stream: &str) -> Option<String> {
        let named = of_stream(stream);
        let event: OnceCell<Value> = OnceCell::new();
        let written = |name: &str| {
            let read = || match message.trim_start().starts_with('{') {
                true => serde_json::from_str(message).unwrap_or(Value::Null),
                false => Value::Null,
            };
            event.get_or_init(read)["kubernetes"][name].as_str().map(String::from)
        };
        let told = |place: usize, name: &str| named.map(|parts| parts[place].to_string()).or_else(|| written(name));
        self.key.fill(&|name| match name {
            "pod" => told(0, "pod_name"),
            "namespace" => told(1, "namespace_name"),
            "container" => told(2, "container_name"),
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
        // It gives the newest first only of a stretch that begins in 2024 or later. Of an
        // older one the newest are found by going through all of it from its beginning.
        let backward = newest && from >= NEWEST_FROM;
        let through = newest && !backward;
        // What CloudWatch gave, of a thing or not, in the order it came.
        let mut given: Vec<(i64, String, String)> = Vec::new();
        let mut token: Option<String> = None;
        let mut ended = false;
        for page in 0..Self::THROUGH {
            let limit = if through { 10_000 } else { most.saturating_sub(given.len()).clamp(1, 10_000) };
            let mut body = self.grouped(json!({
                "startTime": from,
                "endTime": to,
                "filterPattern": pattern(),
                "limit": limit,
                "startFromHead": !backward
            }));
            if let Some(token) = token.take() {
                body["nextToken"] = json!(token);
            }
            let said = self.ask("FilterLogEvents", body)?;
            for event in said["events"].as_array().into_iter().flatten() {
                let (at, message, stream) =
                    (event["timestamp"].as_i64(), event["message"].as_str(), event["logStreamName"].as_str());
                if let (Some(at), Some(message), Some(stream)) = (at, message, stream) {
                    given.push((at, stream.to_string(), message.to_string()));
                }
            }
            // A page may be empty and not the last: only a page with no token after it is.
            token = said["nextToken"].as_str().map(String::from);
            ended = token.is_none();
            // An asking ends when all came, when as many came as were asked for, or after a
            // few pages that brought something. With nothing in hand it goes on: an asking
            // that ended so would say there was more and not be able to say from where.
            let enough = given.len() >= most || (page + 1 >= Self::PAGES && !given.is_empty());
            if ended || (!through && enough) {
                break;
            }
        }
        if !ended && through {
            return Err("cloudwatch gives a stretch that begins before 2024 the oldest first, and this one holds \
                        more than was gone through: a shorter stretch can be read"
                .into());
        }
        if !ended && given.is_empty() {
            let pages = Self::THROUGH;
            return Err(format!(
                "cloudwatch looked through {pages} pages of the stretch and had not done: a shorter stretch, or a log group of less, can be read"
            ));
        }
        // Those of one moment in the order they were printed: what came the newest first is
        // turned round, and then put in the order of the moments, which keeps it.
        if backward {
            given.reverse();
        }
        given.sort_by_key(|(at, ..)| *at);
        let mut more = !ended;
        if through && given.len() > most {
            given.drain(..given.len() - most);
            more = true;
        }
        let moment = |at: i64| at.saturating_mul(MILLI);
        let between = given.first().zip(given.last()).map(|(oldest, newest)| (moment(oldest.0), moment(newest.0)));
        let mut heads: Vec<Head> = Vec::new();
        for (at, stream, text) in given {
            if let Some(key) = self.of(&text, &stream) {
                heads.push(Head { stream, key, at: moment(at), text });
            }
        }
        Ok(Heads { heads, more, between })
    }

    fn bodies(&mut self, of: &[Head], most: usize, until: Nanos) -> Vec<Result<Vec<Entry>, String>> {
        let mut answers = Vec::new();
        for head in of {
            let from = head.at.div_euclid(MILLI);
            let most = most.clamp(1, 10_000);
            let mut entries: Vec<Entry> = Vec::new();
            let mut token: Option<String> = None;
            let mut failed = None;
            // A page may come short of what was asked for and not be the last: the end is a
            // page whose token to ask on by is the one that was sent, or none.
            for _ in 0..Self::ON {
                let mut body = self.grouped(json!({
                    "logStreamName": head.stream,
                    "startTime": from,
                    "endTime": (until + MILLI - 1).div_euclid(MILLI).max(from + 1),
                    "limit": most - entries.len(),
                    "startFromHead": true
                }));
                if let Some(token) = &token {
                    body["nextToken"] = json!(token);
                }
                let said = match self.ask("GetLogEvents", body) {
                    Ok(said) => said,
                    Err(error) => {
                        failed = Some(error);
                        break;
                    }
                };
                for event in said["events"].as_array().into_iter().flatten() {
                    if let (Some(at), Some(text)) = (event["timestamp"].as_i64(), event["message"].as_str()) {
                        entries.push(Entry { at: at.saturating_mul(MILLI), text: text.to_string() });
                    }
                }
                let next = said["nextForwardToken"].as_str().map(String::from);
                if entries.len() >= most || next.is_none() || next == token {
                    break;
                }
                token = next;
            }
            answers.push(failed.map_or(Ok(entries), Err));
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
