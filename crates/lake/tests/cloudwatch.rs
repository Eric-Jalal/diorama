mod common;

use common::cloudwatch::FakeCloudWatch;
use common::*;
use diorama_lake::{
    Budget, CloudWatch, Keys, Lake, MILLI, Narrow, SECOND, Slice, Template, Window, cloudwatch_pattern,
};
use diorama_model::faults;
use serde_json::json;

const GROUP: &str = "/aws/containerinsights/demo/application";

/// The pods of a made-up cluster, as (namespace, pod, container).
const PODS: [(&str, &str, &str); 3] =
    [("shop", "cart-1", "app"), ("shop", "ledger-1", "app"), ("pay", "gateway-1", "app")];

fn key() -> Template {
    Template::read("k8s/demo/pod/{namespace}/{pod}").unwrap()
}

fn name(pod: usize) -> String {
    format!("k8s/demo/pod/{}/{}", PODS[pod].0, PODS[pod].1)
}

/// The log stream of a pod's container, named as the shipper names it after the file.
fn stream(pod: usize) -> String {
    let (namespace, name, container) = PODS[pod];
    format!("node-1-application.var.log.containers.{name}_{namespace}_{container}-4f2a91c07b3e.log")
}

/// A line as the shipper sends it: wrapped, with what it knows of the pod.
fn event(pod: usize, line: &str) -> String {
    let (namespace, name, container) = PODS[pod];
    let kubernetes =
        json!({"pod_name": name, "namespace_name": namespace, "container_name": container, "host": "node-1"});
    json!({"log": format!("{line}\n"), "stream": "stdout", "kubernetes": kubernetes}).to_string()
}

const NOW: i64 = 1_798_549_200_000;

fn reader(store: FakeCloudWatch) -> CloudWatch<FakeCloudWatch> {
    let keys = store.keys.clone();
    CloudWatch::new(store, "eu-north-1", GROUP, key(), keys).unwrap().clocked(|| NOW)
}

#[test]
fn asked_through_cloudwatch_a_lake_gives_the_faults_that_reading_all_of_it_gives() {
    for seed in 1..=4 {
        let mut dice = Dice(seed * 29);
        let mut store = FakeCloudWatch::new("eu-north-1");
        // Pages are small, and every third comes empty with a token: neither ends the asking.
        (store.page, store.empty_every) = (40, if seed % 2 == 0 { 3 } else { 0 });
        let mut whole = Vec::new();
        let mut end = START / MILLI;
        for pod in 0..PODS.len() {
            let lines = log(&mut dice, 6000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], 500);
            // Moments are milliseconds: several lines share one.
            let mut at = START / MILLI;
            for line in &lines {
                at += dice.roll(3) as i64;
                // Every other store holds the lines as they were printed, not wrapped: what
                // they are of is told by the name of the stream alone.
                match seed % 2 {
                    0 => store.put(GROUP, &stream(pod), at, line),
                    _ => store.put(GROUP, &stream(pod), at, &event(pod, line)),
                }
            }
            end = end.max(at);
            whole.push(told(faults(&lines.join("\n"))));
        }
        let held = store.held();
        let budget = Budget { heads: 100, bodies: 6, lines: 300 };
        let window = Window::Between(START, end * MILLI + SECOND);
        let mut narrow = Narrow::new(reader(store).with(budget), window).lagging(0);
        let mut tally = None;
        for _ in 0..300 {
            let round = narrow.round(end * MILLI + 2 * SECOND).unwrap();
            assert!(round.failed.is_none());
            tally = round.tally.or(tally);
            if narrow.settled() {
                break;
            }
        }
        for (pod, all) in whole.iter().enumerate() {
            assert!(!all.is_empty());
            assert_eq!(&told(narrow.faults(&name(pod))), all, "{}, seed {seed}", name(pod));
        }
        // CloudWatch does not count: what came is counted, and is all there is once all came.
        let tally = tally.unwrap();
        let counted: u32 =
            tally.of.iter().filter(|(key, _)| !key.contains("fault-")).flat_map(|(_, counts)| counts).sum();
        assert!(tally.whole && u64::from(counted) == narrow.seen().heads, "{} counted, {:?}", counted, narrow.seen());
        let handed = narrow.lake_mut().wire().handed;
        assert!(handed * 8 < held as u64, "{handed} of {held} events came over, seed {seed}");
    }
}

#[test]
fn followed_through_cloudwatch_as_it_is_printed_a_lake_gives_what_reading_all_of_it_gives() {
    let mut dice = Dice(67);
    let logs: Vec<Vec<String>> =
        (0..PODS.len()).map(|_| log(&mut dice, 3000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], 250)).collect();
    let mut printed: Vec<(i64, usize, &String)> = Vec::new();
    for (pod, lines) in logs.iter().enumerate() {
        let mut at = START / MILLI;
        for line in lines {
            at += 1 + dice.roll(23) as i64;
            printed.push((at, pod, line));
        }
    }
    printed.sort_by_key(|(at, ..)| *at);
    let end = printed.last().unwrap().0 * MILLI;
    let mut narrow = Narrow::new(reader(FakeCloudWatch::new("eu-north-1")), Window::Last(3600 * SECOND));
    assert_eq!(
        (narrow.lake().every(), narrow.lake().budget().bodies),
        (5 * SECOND, 6),
        "it is asked seldom, and for little"
    );
    let (mut next, mut now) = (0, START);
    while now < end + 30 * SECOND {
        now += 5 * SECOND;
        while next < printed.len() && printed[next].0 * MILLI <= now {
            let (at, pod, line) = printed[next];
            narrow.lake_mut().wire().put(GROUP, &stream(pod), at, &event(pod, line));
            next += 1;
        }
        assert!(narrow.round(now).unwrap().failed.is_none());
    }
    settle(&mut narrow, now);
    for (pod, lines) in logs.iter().enumerate() {
        assert_eq!(told(narrow.faults(&name(pod))), told(faults(&lines.join("\n"))), "{}", name(pod));
    }
}

#[test]
fn what_cloudwatch_is_asked_is_signed_and_is_a_filter_and_one_stream_from_a_moment() {
    let mut store = FakeCloudWatch::new("eu-north-1");
    for (place, line) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        store.put(GROUP, &stream(0), START / MILLI + 1000 + place as i64, &event(0, line));
    }
    let mut reader = reader(store);
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let heads = reader.heads(slice, 100, true).unwrap();
    // The pattern is wider than what announces: the cause comes too, and is dropped later.
    assert_eq!(cloudwatch_pattern(), "%Exception|Error|Traceback|panic:%");
    assert_eq!(heads.heads.len(), 2);
    assert_eq!(
        (heads.heads[0].key.as_str(), heads.heads[0].stream.as_str(), heads.more),
        ("k8s/demo/pod/shop/cart-1", stream(0).as_str(), false)
    );
    assert_eq!(heads.heads[0].at, START + SECOND + MILLI, "its moment, to the millisecond");
    let call = reader.wire().calls[0].clone();
    assert_eq!((call.method, call.url.as_str()), ("POST", "https://logs.eu-north-1.amazonaws.com/"));
    let header =
        |name: &str| call.headers.iter().find(|(held, _)| held == name).map(|(_, value)| value.as_str()).unwrap_or("");
    assert_eq!(header("Content-Type"), "application/x-amz-json-1.1");
    assert_eq!(header("X-Amz-Target"), "Logs_20140328.FilterLogEvents");
    assert_eq!(header("X-Amz-Date"), "20261229T130000Z", "signed at the moment of the clock it was given");
    assert!(header("Authorization").starts_with(
        "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20261229/eu-north-1/logs/aws4_request, SignedHeaders=content-type;host;x-amz-date;x-amz-target, Signature="
    ));
    let asked = reader.wire().asked();
    assert_eq!(
        asked[0].1,
        json!({
            "logGroupName": GROUP,
            "startTime": START / MILLI,
            "endTime": (START + 60 * SECOND) / MILLI - 1,
            "filterPattern": "%Exception|Error|Traceback|panic:%",
            "limit": 100,
            "startFromHead": false
        })
    );
    assert!(reader.count(slice, 10 * SECOND).unwrap().is_none(), "it is not asked to count");
    let bodies = reader.bodies(&heads.heads[..1], 64, START + 62 * SECOND);
    assert_eq!(bodies[0].as_ref().unwrap().len(), 8);
    let asked = reader.wire().asked();
    assert_eq!(asked[1].0, "Logs_20140328.GetLogEvents");
    assert_eq!(
        asked[1].1,
        json!({
            "logGroupName": GROUP,
            "logStreamName": stream(0),
            "startTime": START / MILLI + 1001,
            "endTime": (START + 62 * SECOND) / MILLI,
            "limit": 64,
            "startFromHead": true
        })
    );
    // A stretch that begins before 2024 is given the oldest first whatever is asked; a group
    // named by its ARN is asked for by it.
    let old = Slice { from: 1_600_000_000 * SECOND, to: START + 60 * SECOND };
    reader.heads(old, 100, true).unwrap();
    assert_eq!(reader.wire().asked()[2].1["startFromHead"], true);
    let keys = reader.wire().keys.clone();
    let arn = format!("arn:aws:logs:eu-north-1:123456789012:log-group:{GROUP}:*");
    let store = std::mem::replace(reader.wire(), FakeCloudWatch::new("eu-north-1"));
    let mut by_arn = CloudWatch::new(store, "eu-north-1", &arn, key(), keys).unwrap().clocked(|| NOW);
    assert_eq!(by_arn.heads(slice, 100, false).unwrap().heads.len(), 2);
    assert_eq!(by_arn.wire().asked()[3].1["logGroupIdentifier"], json!(arn));
    assert!(CloudWatch::new(FakeCloudWatch::new("x"), "eu north", GROUP, key(), by_arn.wire().keys.clone()).is_err());
}

#[test]
fn what_cloudwatch_refuses_is_said_as_it_says_it() {
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let mut store = FakeCloudWatch::new("eu-north-1");
    store.put(GROUP, &stream(0), START / MILLI + 1000, &event(0, "java.lang.IllegalStateException: boom"));
    // Signed with another secret than the account's, a call is refused.
    let wrong = Keys { id: "AKIDEXAMPLE".into(), secret: "not the secret".into(), token: None };
    let mut forged = CloudWatch::new(store, "eu-north-1", GROUP, key(), wrong).unwrap().clocked(|| NOW);
    let refused = forged.heads(slice, 100, true).unwrap_err();
    assert!(
        refused.starts_with("cloudwatch answered 403: InvalidSignatureException: The request signature"),
        "{refused}"
    );
    // Signed for another Region than it is asked in, too.
    let store = std::mem::replace(forged.wire(), FakeCloudWatch::new("eu-north-1"));
    let keys = store.keys.clone();
    let mut elsewhere = CloudWatch::new(store, "eu-west-1", GROUP, key(), keys.clone()).unwrap().clocked(|| NOW);
    assert!(elsewhere.heads(slice, 100, true).unwrap_err().contains("InvalidSignatureException"));
    // A group that is not there, and too many calls.
    let store = std::mem::replace(elsewhere.wire(), FakeCloudWatch::new("eu-north-1"));
    let mut missing =
        CloudWatch::new(store, "eu-north-1", "/aws/no/such", key(), keys.clone()).unwrap().clocked(|| NOW);
    assert_eq!(
        missing.heads(slice, 100, true).unwrap_err(),
        "cloudwatch answered 400: ResourceNotFoundException: The specified log group does not exist."
    );
    let mut store = std::mem::replace(missing.wire(), FakeCloudWatch::new("eu-north-1"));
    store.throttle_every = 1;
    let mut hurried = CloudWatch::new(store, "eu-north-1", GROUP, key(), keys).unwrap().clocked(|| NOW);
    assert_eq!(
        hurried.heads(slice, 100, true).unwrap_err(),
        "cloudwatch answered 400: ThrottlingException: Rate exceeded"
    );
    let mut narrow = Narrow::new(hurried, Window::Between(START, START + 60 * SECOND)).lagging(0);
    assert!(narrow.round(START + 120 * SECOND).is_err(), "a round that is refused fails whole");
    narrow.lake_mut().wire().throttle_every = 0;
    settle(&mut narrow, START + 120 * SECOND);
    assert_eq!(narrow.seen().heads, 1, "and is asked again");
}
