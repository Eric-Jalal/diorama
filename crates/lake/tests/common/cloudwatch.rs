//! A CloudWatch Logs made up for the tests: it holds the events of log groups in memory and
//! answers the two calls that are used here, as its documentation says it answers. It knows
//! the secret a call has to be signed with, works the signature out itself, and refuses a
//! call that is signed otherwise.

use diorama_lake::{Answer, Call, Keys, Wire, sign};
use diorama_model::moment;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub struct FakeCloudWatch {
    /// The events of each log group, by log stream: a moment in milliseconds, and a message.
    pub groups: BTreeMap<String, BTreeMap<String, Vec<(i64, String)>>>,
    pub keys: Keys,
    pub region: String,
    pub calls: Vec<Call>,
    /// The most events one page holds.
    pub page: usize,
    /// Every so many pages one comes empty, with a token to ask on by; and every so many
    /// calls one is refused as too many. Nought is never.
    pub empty_every: usize,
    pub throttle_every: usize,
    /// So many pages of events come empty before any other, each with a token to ask on by:
    /// a group so large that it takes that long to look through.
    pub empty_first: usize,
    /// How many events of a group, of whatever they say, one call looks through at most. A
    /// call that found nothing among them gives an empty page and a token. Nought is all.
    pub looks: usize,
    pub handed: u64,
    pub received: u64,
    pages: usize,
}

impl FakeCloudWatch {
    pub fn new(region: &str) -> FakeCloudWatch {
        let keys =
            Keys { id: "AKIDEXAMPLE".into(), secret: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".into(), token: None };
        FakeCloudWatch {
            groups: BTreeMap::new(),
            keys,
            region: region.into(),
            calls: Vec::new(),
            page: 10_000,
            empty_every: 0,
            throttle_every: 0,
            empty_first: 0,
            looks: 0,
            handed: 0,
            received: 0,
            pages: 0,
        }
    }

    /// One event more in a stream of a group. Events of a stream are kept in the order of
    /// their moments, and of coming where the moments are the same.
    pub fn put(&mut self, group: &str, stream: &str, at: i64, message: &str) {
        let events = self.groups.entry(group.into()).or_default().entry(stream.into()).or_default();
        let place = events.partition_point(|(put, _)| *put <= at);
        events.insert(place, (at, message.to_string()));
    }

    pub fn held(&self) -> usize {
        self.groups.values().flat_map(BTreeMap::values).map(Vec::len).sum()
    }

    /// What was asked, in order: what was to be done, and with what.
    pub fn asked(&self) -> Vec<(String, Value)> {
        let target =
            |call: &Call| call.headers.iter().find(|(name, _)| name == "X-Amz-Target").map(|(_, value)| value.clone());
        self.calls.iter().filter_map(|call| Some((target(call)?, serde_json::from_str(&call.body).ok()?))).collect()
    }

    /// Whether a call is signed as this account signs: the signature is worked out again
    /// from the call as it came and the secret, and has to be the one that came.
    fn signed(&self, call: &Call) -> bool {
        let header = |name: &str| {
            call.headers.iter().find(|(held, _)| held.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
        };
        let (Some(proof), Some(date)) = (header("authorization"), header("x-amz-date")) else {
            return false;
        };
        let at = format!(
            "{}-{}-{}T{}:{}:{}Z",
            &date[..4],
            &date[4..6],
            &date[6..8],
            &date[9..11],
            &date[11..13],
            &date[13..15]
        );
        let Some(at) = moment(&at) else {
            return false;
        };
        let mut again = call.clone();
        again.headers.retain(|(name, _)| {
            !["authorization", "x-amz-date", "x-amz-security-token"].contains(&name.to_lowercase().as_str())
        });
        sign(&mut again, &self.keys, &self.region, "logs", at).is_ok()
            && again.headers.iter().any(|(name, value)| name == "Authorization" && value == proof)
    }

    fn group(&self, body: &Value) -> Option<&BTreeMap<String, Vec<(i64, String)>>> {
        // A name holds letters, digits and . - _ / # and nothing else.
        let sound = |name: &&str| name.chars().all(|letter| letter.is_ascii_alphanumeric() || "._-/#".contains(letter));
        let named = body["logGroupName"].as_str().filter(sound).map(String::from).or_else(|| {
            // An ARN ends with the group's name. Shown, it has a colon and a star after it;
            // asked by, it may have no star: there is none among the signs it may hold.
            let arn = body["logGroupIdentifier"].as_str().filter(|arn| !arn.contains('*'))?;
            Some(arn.rsplit_once(":log-group:").map_or(arn, |(_, name)| name).to_string())
        });
        self.groups.get(&named?)
    }

    fn answer(&mut self, call: &Call) -> Answer {
        let refuse = |status: u16, kind: &str, why: &str| Answer {
            status,
            body: json!({"__type": kind, "message": why}).to_string(),
        };
        if !self.signed(call) {
            return refuse(
                403,
                "InvalidSignatureException",
                "The request signature we calculated does not match the signature you provided.",
            );
        }
        if self.throttle_every > 0 && (self.calls.len() + 1).is_multiple_of(self.throttle_every) {
            return refuse(400, "ThrottlingException", "Rate exceeded");
        }
        let target =
            call.headers.iter().find(|(name, _)| name == "X-Amz-Target").map_or("", |(_, value)| value.as_str());
        let typed =
            call.headers.iter().any(|(name, value)| name == "Content-Type" && value == "application/x-amz-json-1.1");
        let Ok(body) = serde_json::from_str::<Value>(&call.body) else {
            return refuse(400, "SerializationException", "the body is not JSON");
        };
        self.pages += (target == "Logs_20140328.FilterLogEvents") as usize;
        let pages = self.pages;
        let Some(group) = self.group(&body).filter(|_| typed) else {
            return refuse(400, "ResourceNotFoundException", "The specified log group does not exist.");
        };
        let (from, to) = (body["startTime"].as_i64().unwrap_or(0), body["endTime"].as_i64().unwrap_or(i64::MAX));
        let limit = body["limit"].as_u64().unwrap_or(10_000) as usize;
        let (answer, handed) = match target {
            "Logs_20140328.FilterLogEvents" => {
                // A pattern in percent signs is a regular expression of a small kind. This
                // CloudWatch takes of it what is used here and is listed in the documents:
                // letters, digits, the signs : _ # = @ / ; , - and the stroke between
                // choices. Anything else, as a space or a parenthesis, it refuses.
                let pattern = body["filterPattern"].as_str().unwrap_or("");
                let inner = pattern.strip_prefix('%').and_then(|rest| rest.strip_suffix('%'));
                let small = |inner: &&str| {
                    inner.chars().all(|letter| letter.is_ascii_alphanumeric() || "|:_#=@/;,-".contains(letter))
                };
                let Some(pattern) = inner.filter(small).and_then(|inner| Regex::new(inner).ok()) else {
                    return refuse(400, "InvalidParameterException", "Invalid filter pattern");
                };
                // The newest first is given only of a stretch that begins in 2024 or later.
                if body["startFromHead"] == false && from < 1_704_067_200_000 {
                    return refuse(
                        400,
                        "InvalidParameterException",
                        "startFromHead false needs a startTime in 2024 or later",
                    );
                }
                // Both ends of the stretch are part of it. A call looks through the events
                // of the stretch in the order asked for, whatever they say, from where its
                // token says, and hands over those among them that match.
                let head = body["startFromHead"] != false;
                let mut all: Vec<(i64, &String, &String)> = Vec::new();
                for (stream, events) in group {
                    let within = events.iter().filter(|(at, _)| *at >= from && *at <= to);
                    all.extend(within.map(|(at, message)| (*at, stream, message)));
                }
                all.sort_by_key(|(at, ..)| *at);
                if !head {
                    all.reverse();
                }
                // A token is good for the stretch and the direction it came of, and for no
                // other.
                let stretch = format!("{from}/{to}/{}/", if head { "head" } else { "tail" });
                let position: usize = match body["nextToken"].as_str() {
                    None => 0,
                    Some(token) => match token.strip_prefix(&stretch).and_then(|at| at.parse().ok()) {
                        Some(position) => position,
                        None => return refuse(400, "InvalidParameterException", "The specified nextToken is invalid."),
                    },
                };
                // A page that is empty and not the last: it has a token to ask on by.
                let later = self.empty_every > 0 && pages.is_multiple_of(self.empty_every) && position < all.len();
                if pages <= self.empty_first || later {
                    return Answer {
                        status: 200,
                        body:
                            json!({"events": [], "nextToken": format!("{stretch}{position}"), "searchedLogStreams": []})
                                .to_string(),
                    };
                }
                let (mut page, mut at): (Vec<Value>, usize) = (Vec::new(), position);
                let looks = if self.looks == 0 { usize::MAX } else { self.looks };
                while at < all.len() && at - position < looks && page.len() < limit.min(self.page) {
                    let (moment, stream, message) = all[at];
                    if pattern.is_match(message) {
                        page.push(json!({"logStreamName": stream, "timestamp": moment, "message": message, "ingestionTime": moment + 900, "eventId": format!("{moment}{}", message.len())}));
                    }
                    at += 1;
                }
                let handed = page.len();
                let mut said = json!({"events": page, "searchedLogStreams": []});
                if at < all.len() {
                    said["nextToken"] = json!(format!("{stretch}{at}"));
                }
                (Answer { status: 200, body: said.to_string() }, handed)
            }
            "Logs_20140328.GetLogEvents" => {
                let Some(events) = group.get(body["logStreamName"].as_str().unwrap_or("")) else {
                    return refuse(400, "ResourceNotFoundException", "The specified log stream does not exist.");
                };
                // The beginning of the stretch is part of it, the end is not. A page may be
                // shorter than was asked for; the token says from where to ask on, and at
                // the end of what there is the same token comes back.
                let skip: usize =
                    body["nextToken"].as_str().and_then(|token| token.strip_prefix("f/")?.parse().ok()).unwrap_or(0);
                let within =
                    events.iter().filter(|(at, _)| *at >= from && *at < to).skip(skip).take(limit.min(self.page));
                let page: Vec<Value> = within
                    .map(|(at, message)| json!({"timestamp": at, "message": message, "ingestionTime": at + 900}))
                    .collect();
                let handed = page.len();
                let on = format!("f/{}", skip + handed);
                let said = json!({"events": page, "nextForwardToken": on, "nextBackwardToken": format!("b/{skip}")});
                (Answer { status: 200, body: said.to_string() }, handed)
            }
            _ => return refuse(400, "UnknownOperationException", "not something this CloudWatch does"),
        };
        self.handed += handed as u64;
        answer
    }
}

impl Wire for FakeCloudWatch {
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
