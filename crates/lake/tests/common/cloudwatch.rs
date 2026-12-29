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
        let named = body["logGroupName"].as_str().map(String::from).or_else(|| {
            // An ARN ends with the group's name, and a colon and a star after it.
            let arn = body["logGroupIdentifier"].as_str()?;
            Some(arn.rsplit_once(":log-group:").map_or(arn, |(_, name)| name).trim_end_matches(":*").to_string())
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
                let pattern = body["filterPattern"].as_str().unwrap_or("");
                let Some(pattern) = pattern
                    .strip_prefix('%')
                    .and_then(|rest| rest.strip_suffix('%'))
                    .and_then(|inner| Regex::new(inner).ok())
                else {
                    return refuse(400, "InvalidParameterException", "Invalid filter pattern");
                };
                // Both ends of the stretch are part of it.
                let mut found: Vec<(i64, &String, &String)> = Vec::new();
                for (stream, events) in group {
                    let within =
                        events.iter().filter(|(at, message)| *at >= from && *at <= to && pattern.is_match(message));
                    found.extend(within.map(|(at, message)| (*at, stream, message)));
                }
                found.sort_by_key(|(at, ..)| *at);
                if body["startFromHead"] == false {
                    found.reverse();
                }
                let skip: usize = body["nextToken"].as_str().and_then(|token| token.parse().ok()).unwrap_or(0);
                // A page that is empty and not the last: it has a token to ask on by.
                if self.empty_every > 0 && pages.is_multiple_of(self.empty_every) && skip < found.len() {
                    return Answer {
                        status: 200,
                        body: json!({"events": [], "nextToken": skip.to_string(), "searchedLogStreams": []})
                            .to_string(),
                    };
                }
                let page: Vec<Value> = found
                    .iter()
                    .skip(skip)
                    .take(limit.min(self.page))
                    .map(|(at, stream, message)| json!({"logStreamName": stream, "timestamp": at, "message": message, "ingestionTime": at + 900, "eventId": format!("{at}{}", message.len())}))
                    .collect();
                let handed = page.len();
                let mut said = json!({"events": page, "searchedLogStreams": []});
                if skip + handed < found.len() {
                    said["nextToken"] = json!((skip + handed).to_string());
                }
                (Answer { status: 200, body: said.to_string() }, handed)
            }
            "Logs_20140328.GetLogEvents" => {
                let Some(events) = group.get(body["logStreamName"].as_str().unwrap_or("")) else {
                    return refuse(400, "ResourceNotFoundException", "The specified log stream does not exist.");
                };
                // The beginning of the stretch is part of it, the end is not.
                let within = events.iter().filter(|(at, _)| *at >= from && *at < to).take(limit.min(self.page));
                let page: Vec<Value> = within
                    .map(|(at, message)| json!({"timestamp": at, "message": message, "ingestionTime": at + 900}))
                    .collect();
                let handed = page.len();
                let said = json!({"events": page, "nextForwardToken": "f/0", "nextBackwardToken": "b/0"});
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
