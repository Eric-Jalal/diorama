mod common;

use common::loki::FakeLoki;
use common::*;
use diorama_lake::{
    Budget, Lake, Loki, MILLI, Nanos, Narrow, SECOND, Slice, Template, Window, loki_pattern, loki_within,
};
use diorama_model::{faults, holds};
use regex::Regex;

const SELECT: &str = r#"{namespace=~".+"}"#;

fn key() -> Template {
    Template::read("k8s/demo/pod/{namespace}/{pod}").unwrap()
}

/// The pods of a made-up cluster, as (namespace, pod, service).
const PODS: [(&str, &str, &str); 3] =
    [("shop", "cart-1", "cart"), ("shop", "ledger-1", "ledger"), ("pay", "gateway-1", "gateway")];

/// Prints lines to a pod's stream, a few milliseconds apart. With `beside`, the pod's name is
/// not a label Loki indexed but something written beside each line, as newer shippers do.
fn print(loki: &mut FakeLoki, dice: &mut Dice, pod: usize, beside: bool, lines: &[String], from: Nanos) -> Nanos {
    let (namespace, name, service) = PODS[pod];
    let mut at = from;
    for line in lines {
        at += (1 + dice.roll(4)) as Nanos * MILLI;
        match beside {
            true => loki.print(&[("namespace", namespace), ("service_name", service)], &[("pod", name)], at, line),
            false => loki.print(&[("namespace", namespace), ("pod", name), ("container", "app")], &[], at, line),
        }
    }
    at
}

fn reader(loki: FakeLoki) -> Loki<FakeLoki> {
    Loki::new(loki, "http://loki.test:3100/", SELECT, key(), Vec::new())
}

#[test]
fn the_pattern_loki_is_given_finds_what_announces_and_nothing_else() {
    let pattern = Regex::new(&loki_pattern()).expect("a pattern Loki's kind of engine reads");
    let mut dice = Dice(8);
    let mut lines = log(&mut dice, 5000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], 20);
    lines.extend(
        [
            "java.lang.StackOverflowError",
            "java.lang.StackOverflowError  ",
            "AssertionError [ERR_ASSERTION]: the values are not equal",
            "Exception in thread \"main\" com.shop.Boom",
            "loaded ErrorBoundary and ExceptionMapper",
            "errors=0 ERROR_COUNT=0 onError registered",
            "request failed\njava.lang.StackOverflowError\n\tat a.B.c(B.java:1)",
            r#"{"msg":"request failed","err":{"stack":"Error\n    at f (/app/a.js:1:2)"}}"#,
            r#"{"log":"java.lang.StackOverflowError\n","stream":"stderr"}"#,
            r#"{"message":"failed","error.type":"java.io.IOException"}"#,
            r#"{"msg":"no Exception was raised","level":30}"#,
            r#"{"log":"{\"msg\":\"request failed\",\"err\":{\"stack\":\"Error\\n    at f (/app/a.js:1:2)\"}}\n","stream":"stdout"}"#,
            r#"{"log":"{\"error.type\":\"java.io.IOException\"}"}"#,
            r#"{"log":"{\"msg\":\"no Exception was raised\"}"}"#,
            "the Errors of others",
            "Errorn",
        ]
        .map(String::from),
    );
    let (mut held, mut plain) = (0, 0);
    for line in &lines {
        assert_eq!(pattern.is_match(line), holds(line), "{line}");
        held += holds(line) as usize;
        plain += !holds(line) as usize;
    }
    assert!(held > 300 && plain > 3000, "{held} lines hold it and {plain} do not");
    // And what Loki keeps back: what announces nothing whatever it holds.
    let within = Regex::new(&loki_within()).unwrap();
    assert_eq!(loki_within(), "^([ \\t]|Caused by: |Wrapped by: )");
    for line in &lines {
        assert_eq!(pattern.is_match(line) && !within.is_match(line), diorama_model::announces(line), "{line}");
    }
}

#[test]
fn asked_through_loki_a_lake_gives_the_faults_that_reading_all_of_it_gives() {
    for seed in 1..=6 {
        let mut dice = Dice(seed * 13);
        let mut loki = FakeLoki::default();
        // Every other Loki has the pod's name beside the line and not among the labels;
        // every third will not say which labels it indexed.
        let beside = seed % 2 == 0;
        loki.says_labels = seed % 3 != 0;
        let mut whole = Vec::new();
        let mut end = START;
        for pod in 0..PODS.len() {
            let lines = log(&mut dice, 12_000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], 900);
            end = end.max(print(&mut loki, &mut dice, pod, beside, &lines, START));
            whole.push(told(faults(&lines.join("\n"))));
        }
        let held = loki.held();
        let mut narrow = Narrow::new(reader(loki), Window::Between(START, end + SECOND)).lagging(0);
        settle(&mut narrow, end + 2 * SECOND);
        for (pod, all) in whole.iter().enumerate() {
            let key = format!("k8s/demo/pod/{}/{}", PODS[pod].0, PODS[pod].1);
            assert!(!all.is_empty());
            assert_eq!(&told(narrow.faults(&key)), all, "{key}, seed {seed}");
        }
        let spent = narrow.lake().spent();
        let handed = narrow.lake_mut().wire().handed;
        assert!(handed * 20 < held as u64, "{handed} of {held} lines came over, seed {seed}");
        assert!(spent.looked > 0 && spent.received > 0 && spent.asked > 2, "{spent:?}");
    }
}

#[test]
fn followed_through_loki_as_it_is_printed_a_lake_gives_what_reading_all_of_it_gives() {
    let mut dice = Dice(31);
    let logs: Vec<Vec<String>> =
        (0..PODS.len()).map(|_| log(&mut dice, 5000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], 250)).collect();
    let mut printed: Vec<(Nanos, usize, &String)> = Vec::new();
    for (pod, lines) in logs.iter().enumerate() {
        let mut at = START;
        for line in lines {
            at += (1 + dice.roll(23)) as Nanos * MILLI;
            printed.push((at, pod, line));
        }
    }
    printed.sort_by_key(|(at, ..)| *at);
    let end = printed.last().unwrap().0;
    let budget = Budget { bodies: 3, ..Budget::default() };
    let mut narrow = Narrow::new(reader(FakeLoki::default()).with(budget), Window::Last(3600 * SECOND));
    let (mut next, mut now) = (0, START);
    while now < end + 30 * SECOND {
        now += 2 * SECOND;
        while next < printed.len() && printed[next].0 <= now {
            let (at, pod, line) = printed[next];
            let (namespace, name, _) = PODS[pod];
            let labels = [("namespace", namespace), ("pod", name), ("container", "app")];
            narrow.lake_mut().wire().print(&labels, &[], at, line);
            next += 1;
        }
        assert!(narrow.round(now).unwrap().failed.is_none());
    }
    settle(&mut narrow, now);
    for (pod, lines) in logs.iter().enumerate() {
        let key = format!("k8s/demo/pod/{}/{}", PODS[pod].0, PODS[pod].1);
        assert_eq!(told(narrow.faults(&key)), told(faults(&lines.join("\n"))), "{key}");
    }
}

#[test]
fn what_loki_is_asked_is_a_count_the_lines_that_announce_and_one_stream_from_a_moment() {
    let mut loki = FakeLoki::default();
    let stack: Vec<String> = JAVA.lines().chain(["INFO carried on"]).map(String::from).collect();
    print(&mut loki, &mut Dice(1), 0, false, &stack, START + SECOND);
    print(&mut loki, &mut Dice(1), 2, true, &stack, START + 2 * SECOND);
    let headers = vec![("X-Scope-OrgID".to_string(), "team-a".to_string())];
    loki.tenant = Some("team-a".into());
    let mut reader = Loki::new(loki, "http://loki.test:3100/", SELECT, key(), headers);
    let slice = Slice { from: START, to: START + 60 * SECOND };

    let heads = reader.heads(slice, 100, true).unwrap();
    assert_eq!(heads.heads.len(), 2, "the two lines that announce; the causes and the calls stay with Loki");
    assert!(
        !heads.more && heads.heads[0].at < heads.heads[1].at,
        "the oldest first, whichever way they were asked for"
    );
    assert_eq!(heads.heads[0].key, "k8s/demo/pod/shop/cart-1");
    assert_eq!(
        heads.heads[1].key, "k8s/demo/pod/pay/gateway-1",
        "a name written beside the line makes a key as a label does"
    );
    let lines = format!("{SELECT} |~ `{}` !~ `{}`", loki_pattern(), loki_within());
    assert_eq!(reader.wire().queries(), std::slice::from_ref(&lines));
    let call = &reader.wire().calls[0];
    assert!(call.url.starts_with("http://loki.test:3100/loki/api/v1/query_range?query=%7Bnamespace"), "{}", call.url);
    assert!(
        call.url.ends_with(&format!("&start={START}&end={}&limit=100&direction=backward", START + 60 * SECOND)),
        "{}",
        call.url
    );
    assert_eq!(
        (call.method, call.headers.as_slice()),
        ("GET", &[("X-Scope-OrgID".to_string(), "team-a".to_string())][..])
    );

    let counted = reader.count(slice, 10 * SECOND).unwrap().unwrap();
    assert_eq!(
        counted.of,
        [("k8s/demo/pod/pay/gateway-1".to_string(), START, 1), ("k8s/demo/pod/shop/cart-1".to_string(), START, 1)]
    );
    assert_eq!(reader.wire().queries()[1], format!("sum by (namespace, pod) (count_over_time({lines} [10s]))"));

    let bodies = reader.bodies(&heads.heads, 64, START + 62 * SECOND);
    let first = bodies[0].as_ref().unwrap();
    assert_eq!(first.len(), 8, "every line of the stream from the head on, not only those that match");
    assert_eq!(
        (first[0].at, first[0].text.as_str()),
        (heads.heads[0].at, "java.lang.IllegalStateException: no connection to the store")
    );
    assert_eq!(bodies[1].as_ref().unwrap().len(), 8);
    let queries = reader.wire().queries();
    // Loki is asked once what its streams are indexed under. That picks the stream; what
    // is written beside the line and tells one pod from another is filtered by.
    assert_eq!(queries.len(), 4, "{queries:?}");
    assert_eq!(queries[2], r#"{namespace=~".+", container="app", namespace="shop", pod="cart-1"}"#);
    assert_eq!(queries[3], r#"{namespace=~".+", namespace="pay", service_name="gateway"} | pod="gateway-1""#);
    let urls: Vec<String> = reader.wire().calls.iter().map(|call| call.url.clone()).collect();
    let series: Vec<&String> = urls.iter().filter(|url| url.contains("/series?")).collect();
    assert_eq!(series.len(), 1);
    assert!(series[0].contains("match%5B%5D=%7Bnamespace%3D~%22.%2B%22%7D&start="), "{}", series[0]);
    assert_eq!(reader.spent().asked, 5);
}

#[test]
fn a_count_asked_for_in_pieces_is_the_count_asked_for_at_once() {
    let mut dice = Dice(17);
    let mut loki = FakeLoki::default();
    let mut end = START;
    for pod in 0..PODS.len() {
        let lines = log(&mut dice, 3000, &[JAVA, NODE, PYTHON], 40);
        end = end.max(print(&mut loki, &mut dice, pod, false, &lines, START + 3 * SECOND));
    }
    // What every line that Loki is asked to count is of, and when it was printed.
    let (announces, kept_back) = (Regex::new(&loki_pattern()).unwrap(), Regex::new(&loki_within()).unwrap());
    let mut lies: Vec<(String, Nanos)> = Vec::new();
    for stream in &loki.streams {
        let key = format!("k8s/demo/pod/{}/{}", stream.labels["namespace"], stream.labels["pod"]);
        let counted = stream.entries.iter().filter(|(_, line)| announces.is_match(line) && !kept_back.is_match(line));
        lies.extend(counted.map(|(at, _)| (key.clone(), *at)));
    }
    let mut reader = reader(loki);
    let end = (end / SECOND + 2) * SECOND;
    for step in [SECOND, 5 * SECOND, 10 * SECOND, 60 * SECOND] {
        // Loki may take the end of what is asked as part of it or not: the count is the same.
        reader.wire().end_excluded = step == 5 * SECOND || step == 60 * SECOND;
        let mut at_once = reader.count(Slice { from: START, to: end }, step).unwrap().unwrap().of;
        at_once.sort();
        assert!(at_once.iter().map(|(_, _, count)| count).sum::<u64>() > 100);
        // No line is exactly on a step's edge here, so each step holds what was printed in it.
        let mut printed: std::collections::BTreeMap<(String, Nanos), u64> = Default::default();
        for (key, at) in &lies {
            assert_ne!(at % SECOND, 0);
            *printed.entry((key.clone(), at.div_euclid(step) * step)).or_default() += 1;
        }
        let printed: Vec<(String, Nanos, u64)> =
            printed.into_iter().map(|((key, at), count)| (key, at, count)).collect();
        assert_eq!(
            at_once,
            printed,
            "each step holds the lines that were printed in it, in steps of {} s",
            step / SECOND
        );
        // As a store is followed: a few seconds at a time, cut anywhere.
        let mut in_pieces: std::collections::BTreeMap<(String, Nanos), u64> = Default::default();
        let mut from = START;
        while from < end {
            let to = (from + (1 + dice.roll(7)) as Nanos * SECOND).min(end);
            for (key, at, count) in reader.count(Slice { from, to }, step).unwrap().unwrap().of {
                assert_eq!(at % step, 0, "a count is of a step that begins on a multiple of its length");
                *in_pieces.entry((key, at)).or_default() += count;
            }
            from = to;
        }
        let in_pieces: Vec<(String, Nanos, u64)> =
            in_pieces.into_iter().map(|((key, at), count)| (key, at, count)).collect();
        assert_eq!(in_pieces, at_once, "in steps of {} s", step / SECOND);
        // And cut at any millisecond, as a stretch that was asked for from any moment is: a
        // piece shorter than a second is counted for its own length, and no more.
        let mut to_the_milli: std::collections::BTreeMap<(String, Nanos), u64> = Default::default();
        let mut from = START;
        while from < end {
            let to = (from + (1 + dice.roll(2900)) as Nanos * MILLI).min(end);
            for (key, at, count) in reader.count(Slice { from, to }, step).unwrap().unwrap().of {
                *to_the_milli.entry((key, at)).or_default() += count;
            }
            from = to;
        }
        let to_the_milli: Vec<(String, Nanos, u64)> =
            to_the_milli.into_iter().map(|((key, at), count)| (key, at, count)).collect();
        assert_eq!(to_the_milli, at_once, "cut at any millisecond, in steps of {} s", step / SECOND);
    }
}

#[test]
fn what_loki_refuses_is_said_and_what_it_cannot_count_is_counted_here() {
    let mut loki = FakeLoki { tenant: Some("team-a".into()), ..FakeLoki::default() };
    let stack: Vec<String> = JAVA.lines().chain(["INFO carried on"]).map(String::from).collect();
    for pod in 0..PODS.len() {
        print(&mut loki, &mut Dice(1), pod, false, &stack, START + SECOND);
    }
    // Asked without the tenant's name, Loki refuses, and why is said as Loki says it.
    let mut unnamed = reader(loki);
    let slice = Slice { from: START, to: START + 60 * SECOND };
    assert_eq!(unnamed.heads(slice, 100, true).unwrap_err(), "loki answered 401: no org id");
    // A Loki that will count no more than two series apart: it is not asked to count again.
    let mut loki = FakeLoki { series: 2, ..FakeLoki::default() };
    for pod in 0..PODS.len() {
        print(&mut loki, &mut Dice(1), pod, false, &stack, START + SECOND);
    }
    let mut narrow = Narrow::new(reader(loki), Window::Between(START, START + 60 * SECOND)).lagging(0);
    let round = narrow.round(START + 120 * SECOND).unwrap();
    let tally = round.tally.unwrap();
    assert_eq!(narrow.seen().faults, 3, "the faults are read all the same");
    let of_pods: u32 = tally.of.iter().filter(|(key, _)| !key.contains("fault-")).flat_map(|(_, counts)| counts).sum();
    assert_eq!(of_pods, 3, "and the heads that came are counted in Loki's place");
    let counts = narrow.lake_mut().wire().queries().iter().filter(|query| query.starts_with("sum by")).count();
    narrow.round(START + 121 * SECOND).unwrap();
    let after = narrow.lake_mut().wire().queries().iter().filter(|query| query.starts_with("sum by")).count();
    assert_eq!(counts, after, "it is not asked for a count again");
    // More is asked for than Loki gives at once: Loki says so, and so is it said here.
    let mut small = reader(FakeLoki { most: 50, ..FakeLoki::default() });
    assert!(
        small
            .heads(slice, 100, true)
            .unwrap_err()
            .starts_with("loki answered 400: max entries limit per query exceeded")
    );
}

#[test]
fn a_page_of_lines_that_are_of_nothing_shown_does_not_end_the_reading_back() {
    let mut loki = FakeLoki::default();
    // An old fault of a pod, and after it a great many lines that announce and have no pod
    // to their name: a node's own log in the same store. They fill whole pages.
    for (place, line) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        loki.print(
            &[("namespace", "shop"), ("pod", "cart-1"), ("container", "app")],
            &[],
            START + SECOND + place as Nanos * MILLI,
            line,
        );
    }
    for line in 0..400 {
        let at = START + 60 * SECOND + line * 100 * MILLI;
        loki.print(&[("namespace", "kube-system"), ("unit", "kubelet")], &[], at, "kubelet: Error: failed to sync pod");
    }
    let budget = Budget { heads: 50, ..Budget::default() };
    let mut narrow = Narrow::new(reader(loki).with(budget), Window::Between(START, START + 300 * SECOND)).lagging(0);
    let first = narrow.round(START + 600 * SECOND).unwrap();
    assert!(
        narrow.faults("k8s/demo/pod/shop/cart-1").is_empty() && !narrow.settled(),
        "the newest fifty are of no pod"
    );
    assert!(first.tally.unwrap().note.contains("reading back from"));
    settle(&mut narrow, START + 600 * SECOND);
    assert_eq!(narrow.faults("k8s/demo/pod/shop/cart-1").len(), 1, "the reading went on past them to the fault");
}

#[test]
fn lines_of_one_container_are_of_one_container_whatever_is_written_beside_them() {
    // Loki writes beside each line what it made of it: a level it guessed, the trace the
    // line belongs to. The line that announces a fault and the calls under it then come with
    // different labels, and two lines of one container look like lines of two streams.
    let mut loki = FakeLoki::default();
    let mut lines: Vec<String> = Vec::new();
    for trace in [JAVA, PYTHON, OTHER, PYTHON, RAISED, JAVA, PYTHON] {
        lines.extend(trace.lines().map(String::from));
        lines.extend(["INFO carried on", "GET /healthz 200 1ms"].map(String::from));
    }
    let labels = [("namespace", "shop"), ("pod", "cart-1"), ("container", "app")];
    for (place, line) in lines.iter().enumerate() {
        let level = if holds(line) {
            "error"
        } else if line.starts_with("INFO") {
            "info"
        } else {
            "unknown"
        };
        let trace = format!("trace-{}", place / 3);
        let beside = [("detected_level", level), ("trace_id", trace.as_str())];
        loki.print(&labels, &beside, START + SECOND + place as Nanos * MILLI, line);
    }
    let all = told(faults(&lines.join("\n")));
    assert_eq!(all.iter().map(|fault| fault.4).collect::<Vec<_>>(), [3, 1, 1, 2], "{all:?}");
    let mut narrow = Narrow::new(reader(loki), Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    assert_eq!(told(narrow.faults("k8s/demo/pod/shop/cart-1")), all, "each fault once, whatever its lines came with");
    // What is asked for again is the container, by the labels Loki indexed it under, and
    // not the line's own level or trace.
    let queries = narrow.lake_mut().wire().queries();
    let read_on: Vec<&String> = queries.iter().filter(|query| !query.contains("|~")).collect();
    assert!(!read_on.is_empty());
    assert!(
        read_on.iter().all(|query| *query == r#"{namespace=~".+", container="app", namespace="shop", pod="cart-1"}"#),
        "{read_on:?}"
    );
}

#[test]
fn what_loki_itself_adds_to_a_stream_is_not_picked_by_and_what_was_asked_with_the_selector_is_kept() {
    // A busy stream is cut by Loki into several, told apart by a label of its own.
    let mut loki = FakeLoki::default();
    for (place, line) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        let shard = (place % 2).to_string();
        let labels =
            [("namespace", "shop"), ("pod", "cart-1"), ("container", "app"), ("__stream_shard__", shard.as_str())];
        loki.print(&labels, &[], START + SECOND + place as Nanos * MILLI, line);
    }
    // And the streams are picked with a step after the selector, which every line goes through.
    let select = r#"{namespace=~".+"} != "healthz""#;
    let mut reader = Loki::new(loki, "http://loki.test:3100", select, key(), Vec::new());
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let heads = reader.heads(slice, 100, true).unwrap();
    assert_eq!(heads.heads.len(), 1);
    let body = reader.bodies(&heads.heads, 64, START + 62 * SECOND).remove(0).unwrap();
    assert_eq!(body.len(), 8, "the lines of both parts of the stream, in the order printed");
    assert!(body.windows(2).all(|pair| pair[0].at < pair[1].at));
    let asked = reader.wire().queries();
    assert_eq!(
        asked.last().unwrap(),
        r#"{namespace=~".+", container="app", namespace="shop", pod="cart-1"} != "healthz""#
    );
}

#[test]
fn a_container_whose_lines_lie_in_several_streams_is_read_whole() {
    // A shipper that makes a label of the level it reads out of each line. The line that
    // says what was thrown has the word Error in it and lies in one stream; the calls under
    // it say no level and lie in another. Picked by the level of the head, the calls would
    // not come, and the head would be taken to announce nothing.
    let mut loki = FakeLoki::default();
    let mut lines: Vec<String> = Vec::new();
    for round in 0..9 {
        lines.extend([NODE, PYTHON, JAVA][round % 3].lines().map(String::from));
        lines.extend(["INFO carried on", "GET /healthz 200 1ms"].map(String::from));
    }
    for (place, line) in lines.iter().enumerate() {
        let level = match line.to_lowercase() {
            said if said.contains("error") => "error",
            said if said.contains("info") => "info",
            _ => "unknown",
        };
        let labels = [("namespace", "shop"), ("pod", "cart-1"), ("container", "app"), ("level", level)];
        loki.print(&labels, &[], START + SECOND + place as Nanos * MILLI, line);
    }
    let all = told(faults(&lines.join("\n")));
    assert_eq!(all.iter().map(|fault| fault.4).collect::<Vec<_>>(), [3, 3, 3], "{all:?}");
    let mut narrow = Narrow::new(reader(loki), Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    assert_eq!(told(narrow.faults("k8s/demo/pod/shop/cart-1")), all);
    // What is read on from is the container, whatever level its lines were given.
    let queries = narrow.lake_mut().wire().queries();
    let read_on: Vec<&String> = queries.iter().filter(|query| !query.contains("|~")).collect();
    assert!(
        read_on.iter().all(|query| *query == r#"{namespace=~".+", container="app", namespace="shop", pod="cart-1"}"#),
        "{read_on:?}"
    );
}

#[test]
fn a_selector_whose_values_hold_braces_and_quotes_is_told_from_what_follows_it() {
    // A pattern in backticks with a repetition in braces, and after the selector a filter.
    let mut loki = FakeLoki::default();
    for (place, line) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        let labels = [("namespace", "shop"), ("pod", "cart-7f9c4d2b1a-x8k2p"), ("container", "app")];
        loki.print(&labels, &[], START + SECOND + place as Nanos * MILLI, line);
    }
    let selects = [
        r#"{pod=~`cart-[a-f0-9]{8,10}-\w{5}`} != "healthz""#,
        r#"{pod=~"cart-[a-f0-9]{8,10}-\\w{5}", namespace="shop"} != "healthz""#,
        r#"{namespace="shop", pod=~"cart-.+\\"} != "healthz""#,
    ];
    for select in &selects[..2] {
        let mut reader = Loki::new(std::mem::take(&mut loki), "http://loki.test:3100", select, key(), Vec::new());
        let slice = Slice { from: START, to: START + 60 * SECOND };
        let heads = reader.heads(slice, 100, true).unwrap();
        assert_eq!(heads.heads.len(), 1, "{select}");
        let body = reader.bodies(&heads.heads, 64, START + 62 * SECOND).remove(0).unwrap();
        assert_eq!(body.len(), 8, "{select}");
        let asked = reader.wire().queries();
        let (given, after) = select.split_at(select.rfind('}').unwrap());
        let picked = r#"container="app", namespace="shop", pod="cart-7f9c4d2b1a-x8k2p""#;
        assert_eq!(
            asked.last().unwrap(),
            &format!("{given}, {picked}{after}"),
            "the selector whole, what picks the container, and what followed the selector: {select}"
        );
        loki = std::mem::take(reader.wire());
    }
    // A value that ends in a backslash that is itself written with one: the quote after it
    // closes the value.
    let reader = Loki::new(loki, "http://loki.test:3100", selects[2], key(), Vec::new());
    assert_eq!(reader.selects(), (r#"{namespace="shop", pod=~"cart-.+\\"}"#, r#"!= "healthz""#));
}

#[test]
fn lines_of_one_moment_in_one_stream_come_in_the_order_printed_whichever_way_they_were_asked_for() {
    // A shipper that stamps a batch with one moment: a traceback's two ends share it.
    let mut loki = FakeLoki::default();
    let labels = [("namespace", "shop"), ("pod", "cart-1"), ("container", "app")];
    for round in 0..3 {
        for line in PYTHON.lines().chain(["INFO carried on"]) {
            loki.print(&labels, &[], START + (round + 1) * SECOND, line);
        }
    }
    let mut reader = reader(loki);
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let newest = reader.heads(slice, 100, true).unwrap().heads;
    let oldest = reader.heads(slice, 100, false).unwrap().heads;
    assert_eq!(newest, oldest);
    let said: Vec<&str> = newest.iter().map(|head| head.text.as_str()).collect();
    assert_eq!(said, ["Traceback (most recent call last):", "KeyError: 'acc-991'"].repeat(3));
}

#[test]
fn two_containers_of_a_pod_are_told_apart_by_the_name_their_shipper_gave_the_label() {
    // A shipper that keeps the names of OpenTelemetry: the container is `k8s_container_name`.
    let mut loki = FakeLoki::default();
    let mut printed: Vec<Vec<String>> = vec![Vec::new(), Vec::new()];
    for round in 0..6 {
        for (container, trace) in [(0, JAVA), (1, NODE)] {
            for (place, line) in trace.lines().chain(["INFO carried on"]).enumerate() {
                let name = ["app", "sidecar"][container];
                let labels = [("k8s_namespace_name", "shop"), ("k8s_pod_name", "cart-1"), ("k8s_container_name", name)];
                // The lines of the two lie between each other in time.
                loki.print(
                    &labels,
                    &[],
                    START + SECOND + round * 100 * MILLI + (place * 2 + container) as Nanos * MILLI,
                    line,
                );
                printed[container].push(line.to_string());
            }
        }
    }
    let key = Template::read("k8s/demo/pod/{k8s_namespace_name}/{k8s_pod_name}").unwrap();
    let reader = Loki::new(loki, "http://loki.test:3100", r#"{k8s_namespace_name=~".+"}"#, key, Vec::new());
    let mut narrow = Narrow::new(reader, Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    let mut all = faults(&printed[0].join("\n"));
    all.extend(faults(&printed[1].join("\n")));
    assert_eq!(told(narrow.faults("k8s/demo/pod/shop/cart-1")), told(all), "each container read by itself");
}

#[test]
fn a_container_is_read_on_from_within_what_the_selector_picks() {
    // One Loki holds two clusters, told apart by a label that is no part of the key; each
    // has a pod of the same name in the same namespace.
    let mut loki = FakeLoki::default();
    let mut printed: Vec<Vec<String>> = vec![Vec::new(), Vec::new()];
    for round in 0..5 {
        for (cluster, trace) in [(0, JAVA), (1, NODE)] {
            for (place, line) in trace.lines().chain(["INFO carried on"]).enumerate() {
                let name = ["prod", "staging"][cluster];
                let labels = [("cluster", name), ("namespace", "data"), ("pod", "kafka-0"), ("container", "kafka")];
                let at = START + SECOND + round * 100 * MILLI + (place * 2 + cluster) as Nanos * MILLI;
                loki.print(&labels, &[], at, line);
                printed[cluster].push(line.to_string());
            }
        }
    }
    let key = Template::read("k8s/prod/pod/{namespace}/{pod}").unwrap();
    let reader = Loki::new(loki, "http://loki.test:3100", r#"{cluster="prod"}"#, key, Vec::new());
    let mut narrow = Narrow::new(reader, Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    let found = told(narrow.faults("k8s/prod/pod/data/kafka-0"));
    assert_eq!(
        found,
        told(faults(&printed[0].join("\n"))),
        "the faults of this cluster's pod, and none of the other's"
    );
    let queries = narrow.lake_mut().wire().queries();
    assert!(queries.iter().all(|query| query.contains(r#"cluster="prod""#)), "{queries:?}");
    // A key that is made of no label at all: the stream of the head is asked for by all it
    // is indexed under, never by nothing.
    let mut loki = FakeLoki::default();
    for (place, line) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        loki.print(&[("job", "billing"), ("host", "web-1")], &[], START + SECOND + place as Nanos * MILLI, line);
    }
    let key = Template::read("vm/web-1").unwrap();
    let reader = Loki::new(loki, "http://loki.test:3100", r#"{job="billing"}"#, key, Vec::new());
    let mut narrow = Narrow::new(reader, Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    assert_eq!(told(narrow.faults("vm/web-1")).len(), 1);
    let queries = narrow.lake_mut().wire().queries();
    assert!(queries.iter().any(|query| query == r#"{job="billing", host="web-1", job="billing"}"#), "{queries:?}");
}
