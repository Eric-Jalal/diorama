mod common;

use common::cloudwatch::FakeCloudWatch;
use common::*;
use diorama_lake::{
    Budget, CloudWatch, Keys, Lake, MILLI, Narrow, SECOND, Slice, Template, Window, cloudwatch_pattern,
};
use diorama_model::faults;
use serde_json::json;
use std::time::Duration;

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
    // The container's id, as the runtime gives it: sixty-four letters of a number.
    let id = "4f2a91c07b3e".repeat(6);
    format!("node-1-application.var.log.containers.{name}_{namespace}_{container}-{}.log", &id[..64])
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
    CloudWatch::new(store, "eu-north-1", GROUP, key(), keys).unwrap().clocked(|| NOW).paced(Duration::ZERO)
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
        // How many events the store holds that its pattern finds: what the count has to be.
        let pattern = regex::Regex::new(cloudwatch_pattern().trim_matches('%')).unwrap();
        let mut matching = 0u32;
        for pod in 0..PODS.len() {
            let lines = log(&mut dice, 6000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], 500);
            // Moments are milliseconds: several lines share one.
            let mut at = START / MILLI;
            for line in &lines {
                at += dice.roll(3) as i64;
                // Every other store holds the lines as they were printed, not wrapped: what
                // they are of is told by the name of the stream alone.
                let stored = if seed % 2 == 0 { line.clone() } else { event(pod, line) };
                matching += pattern.is_match(&stored) as u32;
                store.put(GROUP, &stream(pod), at, &stored);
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
        // CloudWatch does not count: what came is counted, and once all came it is every
        // event of the group that the pattern finds.
        let tally = tally.unwrap();
        let counted: u32 =
            tally.of.iter().filter(|(key, _)| !key.contains("fault-")).flat_map(|(_, counts)| counts).sum();
        assert_eq!((counted, tally.whole), (matching, true), "seed {seed}: {:?}", narrow.seen());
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
    assert_eq!(asked.len(), 3, "the lines, and that there are no more: a page may come short and not be the last");
    assert_eq!(asked[2].1["nextToken"], "f/8");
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
    // A group named by its ARN is asked for by it, without the colon and the star it is shown
    // with: CloudWatch takes no star there.
    let keys = reader.wire().keys.clone();
    let arn = format!("arn:aws:logs:eu-north-1:123456789012:log-group:{GROUP}");
    let store = std::mem::replace(reader.wire(), FakeCloudWatch::new("eu-north-1"));
    let shown = format!("{arn}:*");
    let mut by_arn =
        CloudWatch::new(store, "eu-north-1", &shown, key(), keys).unwrap().clocked(|| NOW).paced(Duration::ZERO);
    assert_eq!(by_arn.heads(slice, 100, false).unwrap().heads.len(), 2);
    let asked = by_arn.wire().asked();
    assert_eq!(asked.last().unwrap().1["logGroupIdentifier"], json!(arn));
    assert!(asked.last().unwrap().1["logGroupName"].is_null());
    assert!(CloudWatch::new(FakeCloudWatch::new("x"), "eu north", GROUP, key(), by_arn.wire().keys.clone()).is_err());
}

#[test]
fn what_cloudwatch_refuses_is_said_as_it_says_it() {
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let mut store = FakeCloudWatch::new("eu-north-1");
    store.put(GROUP, &stream(0), START / MILLI + 1000, &event(0, "java.lang.IllegalStateException: boom"));
    // Signed with another secret than the account's, a call is refused.
    let wrong = Keys { id: "AKIDEXAMPLE".into(), secret: "not the secret".into(), token: None };
    let mut forged =
        CloudWatch::new(store, "eu-north-1", GROUP, key(), wrong).unwrap().clocked(|| NOW).paced(Duration::ZERO);
    let refused = forged.heads(slice, 100, true).unwrap_err();
    assert!(
        refused.starts_with("cloudwatch answered 403: InvalidSignatureException: The request signature"),
        "{refused}"
    );
    // Signed for another Region than it is asked in, too.
    let store = std::mem::replace(forged.wire(), FakeCloudWatch::new("eu-north-1"));
    let keys = store.keys.clone();
    let mut elsewhere =
        CloudWatch::new(store, "eu-west-1", GROUP, key(), keys.clone()).unwrap().clocked(|| NOW).paced(Duration::ZERO);
    assert!(elsewhere.heads(slice, 100, true).unwrap_err().contains("InvalidSignatureException"));
    // A group that is not there, and too many calls.
    let store = std::mem::replace(elsewhere.wire(), FakeCloudWatch::new("eu-north-1"));
    let mut missing = CloudWatch::new(store, "eu-north-1", "/aws/no/such", key(), keys.clone())
        .unwrap()
        .clocked(|| NOW)
        .paced(Duration::ZERO);
    assert_eq!(
        missing.heads(slice, 100, true).unwrap_err(),
        "cloudwatch answered 400: ResourceNotFoundException: The specified log group does not exist."
    );
    let mut store = std::mem::replace(missing.wire(), FakeCloudWatch::new("eu-north-1"));
    store.throttle_every = 1;
    let mut hurried =
        CloudWatch::new(store, "eu-north-1", GROUP, key(), keys).unwrap().clocked(|| NOW).paced(Duration::ZERO);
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

#[test]
fn a_pod_cannot_say_of_its_own_lines_that_they_are_another_pods() {
    // The stream is named after the pod's file by the shipper. What stands in an event may
    // be what the pod printed: a line of JSON that names another pod.
    let mut store = FakeCloudWatch::new("eu-north-1");
    let forged = json!({
        "log": "java.lang.IllegalStateException: not mine",
        "kubernetes": {"pod_name": "ledger-1", "namespace_name": "shop", "container_name": "app"}
    });
    store.put(GROUP, &stream(0), START / MILLI + 1000, &forged.to_string());
    // A stream whose name tells nothing is of what its events say.
    store.put(GROUP, "by-hand", START / MILLI + 2000, &event(2, "java.lang.IllegalStateException: boom"));
    store.put(GROUP, "by-hand-too", START / MILLI + 3000, "java.lang.IllegalStateException: of nothing");
    let mut reader = reader(store);
    let heads = reader.heads(Slice { from: START, to: START + 60 * SECOND }, 100, true).unwrap();
    let keys: Vec<&str> = heads.heads.iter().map(|head| head.key.as_str()).collect();
    assert_eq!(keys, [name(0).as_str(), name(2).as_str()], "the stream's name first, the event where it names none");
    assert_eq!(heads.between, Some((START + SECOND, START + 3 * SECOND)), "what came, of a thing or not");
}

#[test]
fn a_large_group_with_few_faults_is_read_back_a_length_of_time_after_another() {
    // An hour of three pods: thirty thousand lines that say nothing, and six faults far
    // apart. One call looks through three hundred events and no further, so most pages come
    // empty, and CloudWatch does not say how far a page that came empty has looked.
    let mut store = FakeCloudWatch::new("eu-north-1");
    let mut printed: Vec<Vec<(i64, String)>> = vec![Vec::new(); PODS.len()];
    for line in 0..30_000i64 {
        let pod = (line % 3) as usize;
        printed[pod].push((START / MILLI + line * 120, format!("INFO handled request {line}")));
    }
    // The last three seconds of the hour are crowded: the lengths of time that the first
    // asking tries are all too long for them, and it has to say so.
    for line in 0..3_000i64 {
        printed[0].push((START / MILLI + 3_597_000 + line, format!("DEBUG flushed row {line}")));
    }
    for (fault, trace) in [JAVA, NODE, PYTHON, RAISED, OTHER, JAVA].iter().enumerate() {
        let (pod, from) = (fault % 3, START / MILLI + 200_000 + fault as i64 * 590_000);
        for (place, line) in trace.lines().chain(["INFO carried on"]).enumerate() {
            printed[pod].push((from + 7 + place as i64, line.to_string()));
        }
    }
    let pattern = regex::Regex::new(cloudwatch_pattern().trim_matches('%')).unwrap();
    let mut matching = 0;
    for (pod, lines) in printed.iter_mut().enumerate() {
        lines.sort_by_key(|(at, _)| *at);
        for (at, line) in lines.iter() {
            store.put(GROUP, &stream(pod), *at, line);
            matching += pattern.is_match(line) as u32;
        }
    }
    store.looks = 300;
    let window = Window::Between(START, START + 3600 * SECOND);
    let mut narrow = Narrow::new(reader(store), window).lagging(0);
    let (mut tally, mut refused, mut rounds) = (None, Vec::new(), 0);
    while rounds < 400 && (rounds == 0 || !narrow.settled()) {
        rounds += 1;
        match narrow.round(START + 3700 * SECOND) {
            Ok(round) => {
                refused.extend(round.failed);
                tally = round.tally.or(tally);
            }
            Err(error) => refused.push(error),
        }
    }
    assert!(narrow.settled(), "it comes to the end of the hour: {rounds} rounds, {refused:?}");
    for (pod, lines) in printed.iter().enumerate() {
        let lines: Vec<&str> = lines.iter().map(|(_, line)| line.as_str()).collect();
        assert_eq!(told(narrow.faults(&name(pod))), told(faults(&lines.join("\n"))), "{}", name(pod));
    }
    // Each length of time was looked through whole or tried again shorter: nothing was
    // given up, and what was counted is every line of the group that the pattern finds.
    let tally = tally.unwrap();
    let counted: u32 = tally.of.iter().filter(|(key, _)| !key.contains("fault-")).flat_map(|(_, counts)| counts).sum();
    assert_eq!((counted, tally.whole), (matching, true), "{}", tally.note);
    assert!(!tally.note.contains("not read"), "{}", tally.note);
    // The first asking found every length it tried too long to look through in a few pages,
    // said so, and the next went on with a shorter one; after that nothing failed.
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].contains("a shorter length is tried next"), "{refused:?}");
    // And no token was used for another stretch than the one it came of: this CloudWatch
    // refuses that.
    let calls = narrow.lake_mut().wire().calls.len();
    assert!(calls < 500, "{calls} calls for an hour that a hundred and ten pages look through");
}

#[test]
fn a_millisecond_that_all_the_pages_of_an_asking_do_not_look_through_is_given_up_and_said() {
    // A dump of lines within one millisecond, a second after a fault; a call looks through
    // ten events. Two hundred lines are twenty pages: more than a length of time is given
    // before a shorter one is tried, but a millisecond cannot be made shorter, and is given
    // all the pages of an asking. A thousand lines are more than those.
    for (dumped, given_up) in [(200, false), (1000, true)] {
        let mut store = FakeCloudWatch::new("eu-north-1");
        for (place, line) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
            store.put(GROUP, &stream(0), START / MILLI + 1000 + place as i64, line);
        }
        for line in 0..dumped {
            store.put(GROUP, &stream(1), START / MILLI + 2000, &format!("DEBUG row {line}"));
        }
        store.looks = 10;
        let mut narrow = Narrow::new(reader(store), Window::Between(START, START + 60 * SECOND)).lagging(0);
        let (mut tally, mut rounds) = (None, 0);
        while rounds < 60 && (rounds == 0 || !narrow.settled()) {
            rounds += 1;
            if let Ok(round) = narrow.round(START + 120 * SECOND) {
                tally = round.tally.or(tally);
            }
        }
        assert!(narrow.settled(), "the reading goes on past the millisecond");
        assert_eq!(told(narrow.faults(&name(0))).len(), 1, "to the fault before it");
        let note = tally.unwrap().note;
        assert_eq!(note.ends_with(", some not read"), given_up, "{dumped} lines in the millisecond: {note}");
    }
}

#[test]
fn calls_to_one_account_are_spaced_whichever_reader_makes_them_and_a_group_is_named_soundly() {
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let paced = |group: &str| {
        let mut store = FakeCloudWatch::new("eu-north-1");
        store.put(group, &stream(0), START / MILLI + 1000, "java.lang.IllegalStateException: boom");
        // Each signs with a key of its own: an account is not known by its keys.
        let keys = Keys { id: format!("AKIDPACED{}", group.len()), ..store.keys.clone() };
        store.keys = keys.clone();
        CloudWatch::new(store, "eu-north-1", group, key(), keys)
            .unwrap()
            .clocked(|| NOW)
            .paced(Duration::from_millis(25))
    };
    // Two stores of one account and Region: what CloudWatch allows, it allows the account.
    let (mut one, mut other) = (paced("/a"), paced("/bb"));
    let began = std::time::Instant::now();
    for _ in 0..2 {
        assert_eq!(one.heads(slice, 100, true).unwrap().heads.len(), 1);
        assert_eq!(other.heads(slice, 100, true).unwrap().heads.len(), 1);
    }
    assert!(began.elapsed() >= Duration::from_millis(75), "three waits between four calls, of two readers");
    // A name that no log group can have is refused before anything is asked.
    let keys = one.wire().keys.clone();
    let named =
        |group: &str| CloudWatch::new(FakeCloudWatch::new("eu-north-1"), "eu-north-1", group, key(), keys.clone());
    let refused = named("/aws/containerinsights/admin@demo.eu-north-1.eksctl.io/application").err().unwrap();
    assert!(refused.contains("is not what a log group can be called") && refused.contains("--select"), "{refused}");
    assert!(named("").is_err() && named("a group").is_err());
    assert!(named("arn:aws:logs:eu-north-1:123456789012:log-group:/aws/eks/demo:*").is_ok());
    assert!(named("/aws/containerinsights/demo-1_blue/application").is_ok());
}

#[test]
fn a_stream_says_whose_it_is_only_where_its_name_is_the_shippers() {
    let mut store = FakeCloudWatch::new("eu-north-1");
    let id = "0123456789abcdef".repeat(4);
    let line = "java.lang.IllegalStateException: boom";
    // A pod's name may hold dots, and the word the shipper's path holds too.
    let dotted = format!("node-1-application.var.log.containers.web.containers.blue-0_shop_app-{id}.log");
    store.put(GROUP, &dotted, START / MILLI + 1000, line);
    // A stream named after another path of the node, or with something else for an id,
    // tells nothing: what the shipper wrote into the event is asked.
    let other = "node-1-application.var.log.pods.shop_cart-1_7f1c.app.0.log";
    store.put(GROUP, other, START / MILLI + 2000, &event(1, line));
    let short = "node-1-application.var.log.containers.cart-1_shop_app-4f2a91c07b3e.log";
    store.put(GROUP, short, START / MILLI + 3000, &event(2, line));
    store.put(GROUP, short, START / MILLI + 4000, line);
    let mut reader = reader(store);
    let heads = reader.heads(Slice { from: START, to: START + 60 * SECOND }, 100, true).unwrap();
    let keys: Vec<&str> = heads.heads.iter().map(|head| head.key.as_str()).collect();
    assert_eq!(keys, ["k8s/demo/pod/shop/web.containers.blue-0", name(1).as_str(), name(2).as_str()]);
}

#[test]
fn a_stretch_from_before_2024_is_gone_through_from_its_beginning_and_its_newest_kept() {
    // CloudWatch gives the newest first only of a stretch that begins in 2024 or later.
    let old = 1_600_000_000 * SECOND;
    let mut store = FakeCloudWatch::new("eu-north-1");
    let mut lines: Vec<String> = Vec::new();
    for round in 0..40 {
        for line in [JAVA, PYTHON, OTHER][round % 3].lines().chain(["INFO carried on"]) {
            store.put(GROUP, &stream(0), old / MILLI + 1000 + lines.len() as i64 * 7, line);
            lines.push(line.to_string());
        }
    }
    store.page = 25;
    let slice = Slice { from: old, to: old + 3600 * SECOND };
    let mut reader = reader(store);
    let oldest = reader.heads(slice, 1000, false).unwrap();
    assert!(!oldest.more && oldest.heads.len() > 60, "{}", oldest.heads.len());
    let newest = reader.heads(slice, 30, true).unwrap();
    assert!(newest.more, "there are more than the thirty that were asked for");
    assert_eq!(newest.heads, oldest.heads[oldest.heads.len() - 30..], "the newest thirty, in the order printed");
    assert!(newest.between.unwrap().0 <= newest.heads[0].at, "what is left lies at or before the oldest of them");
    let asked = reader.wire().asked();
    assert!(asked.iter().all(|(_, body)| body["startFromHead"] == true), "never asked for the newest first");
    // The engine reads such a stretch whole, and finds what reading all of it finds, also
    // where a page holds four events.
    reader.wire().page = 4;
    let mut narrow = Narrow::new(reader, Window::Between(slice.from, slice.to)).lagging(0);
    settle(&mut narrow, slice.to + 60 * SECOND);
    assert_eq!(told(narrow.faults(&name(0))), told(faults(&lines.join("\n"))));
    let asked = narrow.lake_mut().wire().asked();
    assert!(asked.iter().all(|(_, body)| body["startFromHead"] == true));
}

#[test]
fn what_a_stream_printed_is_read_page_by_page_and_events_of_one_millisecond_stay_in_order() {
    // A traceback printed within one millisecond, and another kind 300 ms later, again and
    // again: asked for the newest first, each must still end after it begins.
    let mut store = FakeCloudWatch::new("eu-north-1");
    let mut lines: Vec<String> = Vec::new();
    for round in 0..6 {
        for (trace, at) in [(PYTHON, 0), (RAISED, 300)] {
            for line in trace.lines().chain(["INFO carried on"]) {
                store.put(GROUP, &stream(0), START / MILLI + round * 2000 + at + 1000, line);
                lines.push(line.to_string());
            }
        }
    }
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let mut reader = reader(store);
    let newest = reader.heads(slice, 100, true).unwrap().heads;
    let oldest = reader.heads(slice, 100, false).unwrap().heads;
    assert_eq!(newest.len(), 30);
    assert_eq!(newest, oldest, "the same lines in the same order");
    // A page of a stream comes short of what was asked for, and is not the last.
    reader.wire().page = 3;
    assert!(newest[0].text.starts_with("Traceback") && newest[1].text.starts_with("KeyError"), "{:?}", &newest[..2]);
    let before = reader.wire().calls.len();
    let body = reader.bodies(&newest[..1], 8, START + 62 * SECOND).remove(0).unwrap();
    assert_eq!(body.len(), 8, "eight lines, though a page holds three");
    assert_eq!(reader.wire().calls.len() - before, 3, "in three pages");
    let asked = reader.wire().asked();
    assert_eq!(asked[asked.len() - 1].1["nextToken"], "f/6");
    assert_eq!(asked[asked.len() - 1].1["limit"], 2, "no more is asked for than is still wanted");
    // At the end of what a stream holds the same token comes back: that ends the reading.
    let last = newest.last().unwrap().clone();
    let before = reader.wire().calls.len();
    let rest = reader.bodies(&[last], 64, START + 62 * SECOND).remove(0).unwrap();
    assert_eq!(rest.len(), 5, "all that was printed in the last line's millisecond: its own trace, and a line after");
    assert_eq!(reader.wire().calls.len() - before, 3, "two pages, and one that says there is no more");
    let mut narrow = Narrow::new(reader, Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    assert_eq!(told(narrow.faults(&name(0))), told(faults(&lines.join("\n"))), "neither is taken for the other");
}

#[test]
fn a_fault_longer_than_a_few_short_pages_is_read_whole_or_not_taken_for_read() {
    // Fourteen calls under one head, and pages of three events.
    let mut store = FakeCloudWatch::new("eu-north-1");
    let mut lines: Vec<String> = vec!["java.lang.IllegalStateException: no connection to the store".into()];
    lines.extend((1..=14).map(|call| format!("\tat com.shop.cart.Deep.call{call}(Deep.java:{call})")));
    lines.push("Caused by: java.net.SocketTimeoutException: Read timed out".into());
    lines.push("\tat java.net.Socket.read(Socket.java:1)".into());
    lines.push("INFO carried on".into());
    lines.extend((0..12).map(|request| format!("INFO handled request {request}")));
    for (place, line) in lines.iter().enumerate() {
        store.put(GROUP, &stream(0), START / MILLI + 1000 + place as i64, line);
    }
    store.page = 3;
    let all = told(faults(&lines.join("\n")));
    assert_eq!((all[0].2, all[0].3.is_some()), (14, true), "fourteen calls and a cause: {all:?}");
    let mut narrow = Narrow::new(reader(store), Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    assert_eq!(told(narrow.faults(&name(0))), all, "through ten pages of three");
    // Pages of one event: the pages a reading is given do not come to the end of what was
    // asked for. What came is given as cut short, not as all the stream printed, and is
    // weighed so: it holds the head's fault whole, and that is enough.
    let mut store = std::mem::replace(narrow.lake_mut().wire(), FakeCloudWatch::new("eu-north-1"));
    store.page = 1;
    let mut reader = reader(store);
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let heads = reader.heads(slice, 100, true).unwrap().heads;
    let body = reader.bodies(&heads[..1], 64, START + 62 * SECOND).remove(0).unwrap();
    assert_eq!((body.len(), body.cut), (21, true), "twenty-one pages of one line, and the stream holds thirty");
    let mut narrow = Narrow::new(reader, Window::Between(START, START + 60 * SECOND)).lagging(0);
    let mut failed = Vec::new();
    for _ in 0..10 {
        failed.extend(narrow.round(START + 120 * SECOND).unwrap().failed);
    }
    assert!(narrow.settled() && failed.is_empty(), "nothing is asked for again and again: {failed:?}");
    assert_eq!(told(narrow.faults(&name(0))), all, "one event a page, and the fault is read whole");
    // A fault longer than the pages of the largest reading reach is shown as far as it was
    // read, as a fault longer than may be read is.
    let mut store = FakeCloudWatch::new("eu-north-1");
    store.put(GROUP, &stream(1), START / MILLI + 1000, "java.lang.IllegalStateException: no connection to the store");
    for call in 1..=150 {
        store.put(
            GROUP,
            &stream(1),
            START / MILLI + 1000 + call,
            &format!("\tat com.shop.cart.Deep.call{call}(Deep.java:{call})"),
        );
    }
    store.put(GROUP, &stream(1), START / MILLI + 1200, "INFO carried on");
    store.page = 1;
    let mut narrow = Narrow::new(reader_of(store), Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    let found = narrow.faults(&name(1));
    assert_eq!((found.len(), found[0].frames.len()), (1, 99), "a hundred lines of it came, in a hundred pages");
}

fn reader_of(store: FakeCloudWatch) -> CloudWatch<FakeCloudWatch> {
    reader(store)
}

#[test]
fn a_millisecond_under_the_edge_of_a_length_is_given_an_asking_of_its_own() {
    // A call looks through ten events. One millisecond in the middle of a minute holds two
    // hundred and sixty lines that say nothing and then a fault: twenty-seven pages. Reached
    // at the end of an asking that spent its pages on longer lengths, it is not given up:
    // that is said once, and the next asking begins with it.
    let mut store = FakeCloudWatch::new("eu-north-1");
    let at = START / MILLI + 29_999;
    for line in 0..260 {
        store.put(GROUP, &stream(0), at, &format!("DEBUG row {line}"));
    }
    let mut lines: Vec<String> = Vec::new();
    for line in OTHER.lines().chain(["INFO carried on"]) {
        store.put(GROUP, &stream(0), at, line);
        lines.push(line.to_string());
    }
    store.looks = 10;
    let mut narrow = Narrow::new(reader(store), Window::Between(START, START + 60 * SECOND)).lagging(0);
    let (mut tally, mut refused, mut rounds) = (None, Vec::new(), 0);
    while rounds < 60 && (rounds == 0 || !narrow.settled()) {
        rounds += 1;
        match narrow.round(START + 120 * SECOND) {
            Ok(round) => {
                refused.extend(round.failed);
                tally = round.tally.or(tally);
            }
            Err(error) => refused.push(error),
        }
    }
    assert!(narrow.settled(), "{rounds} rounds: {refused:?}");
    assert_eq!(told(narrow.faults(&name(0))), told(faults(&lines.join("\n"))), "the fault in it is read");
    let note = tally.unwrap().note;
    assert!(!note.contains("not read"), "nothing was given up: {note}");
    assert!(refused.iter().any(|why| why.contains("it is asked for by itself next")), "{refused:?}");
}
