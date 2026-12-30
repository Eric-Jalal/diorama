//! CloudWatch Logs, asked for no more than matters. It filters the events of a log group by
//! a pattern on its own machines and gives those that match, a page at a time; and it gives
//! what one log stream holds from a moment on. It does not count for the asking: to count is
//! another service of it, asked and paid for apart, so here the heads are counted as they
//! come. Every call is signed with keys that are named, never with whatever keys the machine
//! happens to hold.

use crate::ask::{Template, brief};
use crate::http::{Answer, Call, Wire};
use crate::sigv4::{Keys, sign};
use crate::{Body, Budget, Counted, Entry, Head, Heads, Lake, MILLI, Nanos, SECOND, Slice, Spent};
use diorama_model::{PHRASES, THROWN};
use serde_json::{Value, json};
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::sync::Mutex;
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
    /// How long lies at least between the beginnings of two calls to one account in one
    /// Region, whichever reader makes them.
    gap: Duration,
    /// How long a stretch is looked through at a time when the newest are asked for, in
    /// milliseconds. It begins as all of what is asked for, is halved where that could not
    /// be looked through in a few pages, and doubled where it took few.
    width: i64,
}

/// When the last call to an account in a Region began, for every reader in this program:
/// what CloudWatch allows is allowed the account, not the reader.
static BEGAN: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());

/// One event as it came: its moment in milliseconds, its stream, and what it says.
type Event = (i64, String, String);

/// What a name of a log group may hold, and what its ARN may: as CloudWatch's documents say.
fn named(group: &str) -> bool {
    let of_a_name = |letter: char| letter.is_ascii_alphanumeric() || "._-/#".contains(letter);
    let of_an_arn = |letter: char| letter.is_ascii_alphanumeric() || "_#+=/:,.@-".contains(letter);
    match group.starts_with("arn:") {
        true => group.len() <= 2048 && group.chars().all(of_an_arn),
        false => !group.is_empty() && group.len() <= 512 && group.chars().all(of_a_name),
    }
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
/// gave it: the path of the container's file on the node with its strokes as dots, and that
/// file Kubernetes names `<pod>_<namespace>_<container>-<the container's id>.log` under
/// `/var/log/containers/`. A name that is not exactly of that form tells nothing: it is not
/// guessed at, since what it tells is believed before what is written in an event.
fn of_stream(stream: &str) -> Option<[&str; 3]> {
    let (_, file) = stream.split_once("var.log.containers.")?;
    let (named, id) = file.strip_suffix(".log")?.rsplit_once('-')?;
    if id.len() != 64 || !id.bytes().all(|letter| letter.is_ascii_hexdigit()) {
        return None;
    }
    // None of the three holds an underscore; a pod's name may hold dots.
    let mut parts = named.rsplitn(3, '_');
    let (container, namespace, pod) = (parts.next()?, parts.next()?, parts.next()?);
    let whole = |part: &str| !part.is_empty() && !part.contains('_');
    (whole(pod) && whole(namespace) && whole(container)).then_some([pod, namespace, container])
}

impl<W: Wire> CloudWatch<W> {
    /// How many pages a stretch is given to be looked through whole before a shorter one is
    /// tried, and how many pages one asking for heads spends at most: a page may be empty
    /// and not the last.
    const TRY: usize = 5;
    const THROUGH: usize = 50;
    /// How many pages are asked for at least of what one stream printed after a head, before
    /// the answer is given as cut short.
    const ON: usize = 20;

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
        if !named(group) {
            return Err(format!(
                "{group} is not what a log group can be called: letters, digits and . - _ / # make a name. Which log group is said with --select"
            ));
        }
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
            width: i64::MAX,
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
        if !self.gap.is_zero() {
            // The moment this call may begin is taken while no other reader looks, and
            // waited for after: two stores of one account do not make twice the calls.
            let wait = {
                let mut began = BEGAN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                // An account is not known by its keys, and two keys may be of one: the space
                // is kept for the Region, which is never less than an account's share.
                let (account, now) = (self.region.clone(), Instant::now());
                let next = began.get(&account).map_or(now, |last| (*last + self.gap).max(now));
                began.insert(account, next);
                next - now
            };
            std::thread::sleep(wait);
        }
        sign(&mut call, &self.keys, &self.region, "logs", (self.now)())?;
        self.asked += 1;
        let answer = self.wire.send(vec![call]).pop().unwrap_or_else(|| Err("cloudwatch was not asked".into()));
        read(answer.map_err(|error| format!("cloudwatch: {error}"))?)
    }

    /// One page of the events of a stretch that match the pattern, and the token to ask on
    /// by if this was not the last. Both ends of the stretch are part of it.
    fn page(
        &mut self,
        (lo, hi): (i64, i64),
        newest: bool,
        limit: usize,
        token: Option<&str>,
    ) -> Result<(Vec<Event>, Option<String>), String> {
        let mut body = self.grouped(json!({
            "startTime": lo,
            "endTime": hi,
            "filterPattern": pattern(),
            "limit": limit.clamp(1, 10_000),
            "startFromHead": !newest
        }));
        if let Some(token) = token {
            body["nextToken"] = json!(token);
        }
        let said = self.ask("FilterLogEvents", body)?;
        let mut events = Vec::new();
        for event in said["events"].as_array().into_iter().flatten() {
            let (at, message, stream) =
                (event["timestamp"].as_i64(), event["message"].as_str(), event["logStreamName"].as_str());
            if let (Some(at), Some(message), Some(stream)) = (at, message, stream) {
                events.push((at, stream.to_string(), message.to_string()));
            }
        }
        Ok((events, said["nextToken"].as_str().map(String::from)))
    }

    /// The oldest matching events of a stretch, as a store is followed: page after page
    /// until all came, as many came as were asked for, or the pages of one asking are spent.
    /// Gives them the oldest first, whether there is more, and nothing else that is used.
    fn forth(&mut self, from: i64, to: i64, most: usize) -> Result<(Vec<Event>, bool, i64), String> {
        let mut given: Vec<Event> = Vec::new();
        let mut token: Option<String> = None;
        for _ in 0..Self::THROUGH {
            let (events, next) = self.page((from, to), false, most - given.len(), token.as_deref())?;
            given.extend(events);
            token = next;
            if token.is_none() || given.len() >= most {
                break;
            }
        }
        given.sort_by_key(|(at, ..)| *at);
        // What is left lies after the newest that came; with nothing in hand, it is all of
        // the stretch. Either is read back later, the newest first.
        Ok((given, token.is_some(), from))
    }

    /// The newest matching events of a stretch. CloudWatch says nothing of how far it has
    /// looked when a page comes empty, and a token is good for the stretch it came of alone:
    /// so the stretch is looked through a length of time after another, from its end back,
    /// each one whole. Then it is known how far back the looking has come, whatever was
    /// found. A length that a few pages do not look through is halved; one that took few is
    /// doubled; and the length that was found fitting is kept for the next asking.
    ///
    /// Gives the events the oldest first, whether there is more, and the moment at or
    /// before which it lies: one before the oldest moment that was looked through whole, or
    /// the oldest moment that came where a page ended in the middle of a length.
    fn back(&mut self, from: i64, to: i64, most: usize) -> Result<(Vec<Event>, bool, i64), String> {
        let mut parts: Vec<Vec<Event>> = Vec::new();
        let (mut hi, mut left, mut held) = (to, Self::THROUGH, 0usize);
        let done = |parts: Vec<Vec<Event>>| parts.into_iter().rev().flatten().collect::<Vec<Event>>();
        loop {
            let lo = from.max(hi.saturating_sub(self.width.saturating_sub(1)));
            // CloudWatch gives the newest first only of a stretch that begins in 2024 or
            // later: an older one is gone through from its beginning, and its newest kept.
            let backward = lo >= NEWEST_FROM;
            let want = most - held;
            let (mut part, mut token, mut ended, mut used): (Vec<Event>, Option<String>, bool, usize) =
                (Vec::new(), None, false, 0);
            // One millisecond cannot be made shorter: it is given all the pages there are.
            while (used < Self::TRY || lo == hi) && left > 0 {
                let limit = if backward { want.saturating_sub(part.len()).max(1) } else { 10_000 };
                let (events, next) = self.page((lo, hi), backward, limit, token.as_deref())?;
                (used, left) = (used + 1, left - 1);
                part.extend(events);
                token = next;
                ended = token.is_none();
                if ended || (backward && part.len() >= want) {
                    break;
                }
            }
            // In the order printed: what came the newest first is turned round, and then
            // put in the order of the moments, which keeps the order within one.
            if backward {
                part.reverse();
            }
            part.sort_by_key(|(at, ..)| *at);
            if ended {
                // This length was looked through whole. Of more than are wanted the newest
                // are kept, and the rest lies at and before the oldest of those.
                if part.len() > want {
                    let kept = part.split_off(part.len() - want);
                    let low = kept[0].0;
                    parts.push(kept);
                    return Ok((done(parts), true, low));
                }
                held += part.len();
                parts.push(part);
                if lo == from {
                    return Ok((done(parts), false, from));
                }
                if used * 2 <= Self::TRY {
                    self.width = self.width.saturating_mul(2);
                }
                if held >= most || left == 0 {
                    return Ok((done(parts), true, lo - 1));
                }
                hi = lo - 1;
                continue;
            }
            if backward && part.len() >= want {
                // As many as were wanted, and the length not through: the page ended in it,
                // maybe in the middle of a moment.
                let low = part[0].0;
                parts.push(part);
                return Ok((done(parts), true, low));
            }
            if lo < hi {
                // More than a few pages look through. What came of it is let go of, and a
                // length half as long is tried, now or with the next asking.
                self.width = ((hi - lo + 1) / 2).max(1);
                if left > 0 {
                    continue;
                }
                if parts.is_empty() {
                    let pages = Self::THROUGH;
                    return Err(format!(
                        "cloudwatch: {pages} pages did not look through {} ms of the log group; a shorter length is tried next",
                        hi - lo + 1
                    ));
                }
                return Ok((done(parts), true, hi));
            }
            // One millisecond that the pages did not look through. If those were not all the
            // pages of an asking, and nothing else came of this one, it is said, and the next
            // asking begins with that millisecond and has them all for it.
            if used < Self::THROUGH && parts.is_empty() {
                return Err(format!(
                    "cloudwatch: {used} pages did not look through one millisecond of the log group; it is asked for by itself next"
                ));
            }
            // What came of it the newest first is its newest part; the rest cannot be had.
            if backward && used >= Self::THROUGH {
                parts.push(part);
            }
            return Ok((done(parts), true, hi));
        }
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
        let moment = |at: i64| at.saturating_mul(MILLI);
        let (given, more, low) = match newest {
            true => self.back(from, to, most.max(1))?,
            false => self.forth(from, to, most.max(1))?,
        };
        // Where there is more, it lies at or before `low` when the newest were asked for,
        // and at or after the newest that came when the oldest were.
        let latest = given.last().map_or(from, |(at, ..)| *at);
        let between = match (more, newest) {
            (true, true) => Some((moment(low), moment(latest.max(low)))),
            (true, false) => Some((moment(given.first().map_or(from, |(at, ..)| *at)), moment(latest))),
            (false, _) => given.first().map(|(oldest, ..)| (moment(*oldest), moment(latest))),
        };
        let mut heads: Vec<Head> = Vec::new();
        for (at, stream, text) in given {
            if let Some(key) = self.of(&text, &stream) {
                heads.push(Head { stream, key, at: moment(at), text });
            }
        }
        Ok(Heads { heads, more, between })
    }

    fn bodies(&mut self, of: &[Head], most: usize, until: Nanos) -> Vec<Result<Body, String>> {
        let mut answers = Vec::new();
        for head in of {
            let from = head.at.div_euclid(MILLI);
            let most = most.clamp(1, 10_000);
            let mut entries: Vec<Entry> = Vec::new();
            let mut token: Option<String> = None;
            let mut failed = None;
            let mut ended = false;
            // A page may come short of what was asked for and not be the last: the end is a
            // page whose token to ask on by is the one that was sent, or none. The more is
            // asked for, the more pages it is given.
            for _ in 0..Self::ON.max(most / 3) {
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
                ended = entries.len() >= most || next.is_none() || next == token;
                if ended {
                    break;
                }
                token = next;
            }
            // Fewer lines than were asked for mean that the stream printed no more. Where
            // the pages ran out before its end was reached, that is not so: the answer is
            // given as cut short, and what was read is weighed as a reading that may have
            // ended only for its size.
            answers.push(failed.map_or(Ok(Body { entries, cut: !ended }), Err));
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
