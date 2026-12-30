mod common;

use common::elastic::{FakeElastic, words};
use common::*;
use diorama_lake::{Budget, Elastic, Fields, Lake, MILLI, Nanos, Narrow, SECOND, Slice, Template, Window};
use diorama_model::faults;
use serde_json::json;

/// The pods of a made-up cluster, as (namespace, pod, container).
const PODS: [(&str, &str, &str); 3] =
    [("shop", "cart-1", "app"), ("shop", "ledger-1", "app"), ("pay", "gateway-1", "app")];

fn key() -> Template {
    Template::read("k8s/demo/pod/{namespace}/{pod}").unwrap()
}

fn name(pod: usize) -> String {
    format!("k8s/demo/pod/{}/{}", PODS[pod].0, PODS[pod].1)
}

fn reader(store: FakeElastic, fields: Fields) -> Elastic<FakeElastic> {
    Elastic::new(store, "http://es.test:9200/", "logs-*, logstash-*", key(), fields, Vec::new())
}

#[test]
fn a_text_is_indexed_as_words_and_a_thrown_name_is_one_word() {
    assert_eq!(
        words("java.lang.IllegalStateException: no connection to the store"),
        ["java.lang.illegalstateexception", "no", "connection", "to", "the", "store"]
    );
    assert_eq!(words("Traceback (most recent call last):"), ["traceback", "most", "recent", "call", "last"]);
    assert_eq!(words("12:00:02 ERROR c.s.Cart - failed"), ["12", "00", "02", "error", "c.s.cart", "failed"]);
    assert_eq!(words("panic: runtime error"), ["panic", "runtime", "error"]);
}

#[test]
fn asked_through_elasticsearch_a_lake_gives_the_faults_that_reading_all_of_it_gives() {
    for seed in 1..=6 {
        let mut dice = Dice(seed * 19);
        let mut store = FakeElastic::default();
        // Every other store was fed by Fluent Bit and not by Filebeat; every third keeps
        // time to the millisecond only, so that a whole fault may lie in one moment.
        let fluent = seed % 2 == 0;
        store.nanos = seed % 3 != 0;
        let mut whole = Vec::new();
        let mut end = START;
        for (pod, names) in PODS.iter().enumerate() {
            let lines = log(&mut dice, 8000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], 700);
            let mut at = START + pod as Nanos * 7;
            for (offset, line) in lines.iter().enumerate() {
                at += dice.roll(3) as Nanos * MILLI + 250_000;
                match fluent {
                    true => store.fluent(*names, at, line),
                    false => store.ecs(*names, at, line, offset as u64 * 80),
                }
            }
            end = end.max(at);
            whole.push(told(faults(&lines.join("\n"))));
        }
        let held = store.held();
        let fields = if fluent { Fields::fluent() } else { Fields::ecs() };
        let mut narrow = Narrow::new(reader(store, fields), Window::Between(START, end + SECOND)).lagging(0);
        settle(&mut narrow, end + 2 * SECOND);
        for (pod, all) in whole.iter().enumerate() {
            assert!(!all.is_empty());
            assert_eq!(&told(narrow.faults(&name(pod))), all, "{}, seed {seed}", name(pod));
        }
        let handed = narrow.lake_mut().wire().handed;
        assert!(handed * 10 < held as u64, "{handed} of {held} lines came over, seed {seed}");
    }
}

#[test]
fn followed_through_elasticsearch_as_it_is_printed_a_lake_gives_what_reading_all_of_it_gives() {
    let mut dice = Dice(61);
    let logs: Vec<Vec<String>> =
        (0..PODS.len()).map(|_| log(&mut dice, 4000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], 250)).collect();
    let mut printed: Vec<(Nanos, usize, usize, &String)> = Vec::new();
    for (pod, lines) in logs.iter().enumerate() {
        let mut at = START;
        for (offset, line) in lines.iter().enumerate() {
            at += (1 + dice.roll(23)) as Nanos * MILLI;
            printed.push((at, pod, offset, line));
        }
    }
    printed.sort_by_key(|(at, ..)| *at);
    let end = printed.last().unwrap().0;
    let budget = Budget { bodies: 3, ..Budget::default() };
    let mut narrow =
        Narrow::new(reader(FakeElastic::default(), Fields::ecs()).with(budget), Window::Last(3600 * SECOND));
    let (mut next, mut now) = (0, START);
    while now < end + 30 * SECOND {
        now += 2 * SECOND;
        while next < printed.len() && printed[next].0 <= now {
            let (at, pod, offset, line) = printed[next];
            narrow.lake_mut().wire().ecs(PODS[pod], at, line, offset as u64 * 80);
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
fn an_event_that_carries_its_calls_is_found_by_that_and_read_as_it_is() {
    let mut store = FakeElastic::default();
    for second in 0..4 {
        // A logger that writes by the Elastic Common Schema: the message says nothing of a
        // fault, the calls are one text under error.stack_trace.
        let error = json!({"type": "java.lang.IllegalStateException", "message": "no connection to the store", "stack_trace": OTHER});
        store.event(
            PODS[0],
            START + second * SECOND,
            json!({"message": "request failed", "log.level": "ERROR", "error": error}),
        );
        store.event(PODS[0], START + second * SECOND + MILLI, json!({"message": "carried on", "log.level": "INFO"}));
    }
    let mut narrow = Narrow::new(reader(store, Fields::ecs()), Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    let found = narrow.faults(&name(0));
    assert_eq!(
        (found.len(), found[0].name(), found[0].times, found[0].frames.len()),
        (1, "IllegalArgumentException", 4, 2)
    );
    let store = narrow.lake_mut().wire();
    assert_eq!(
        (store.handed, store.calls.len()),
        (4, 2),
        "the four events, in one search; and a count; nothing read on from"
    );
}

#[test]
fn what_elasticsearch_is_asked_is_a_search_by_words_a_count_by_fields_and_one_container_from_a_moment() {
    let mut store = FakeElastic { proof: Some("ApiKey abc".into()), ..FakeElastic::default() };
    for (offset, line) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        store.ecs(PODS[0], START + SECOND + offset as Nanos * MILLI, line, offset as u64 * 80);
        store.ecs(PODS[2], START + SECOND + offset as Nanos * MILLI, "GET /healthz 200 1ms", offset as u64 * 80);
    }
    let proof = vec![("Authorization".to_string(), "ApiKey abc".to_string())];
    let mut reader = Elastic::new(store, "http://es.test:9200/", "logs-*, filebeat-*", key(), Fields::ecs(), proof)
        .only("namespace", "shop");
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let heads = reader.heads(slice, 100, true).unwrap();
    // An index of words gives every line with the word in it, written small or large: the
    // line of the logger that says ERROR, the one that announces, and the cause. Loki would
    // have kept the first and the last back. What announces nothing is dropped here.
    assert_eq!(heads.heads.len(), 3);
    assert_eq!((heads.heads[1].key.as_str(), heads.more), ("k8s/demo/pod/shop/cart-1", false));
    assert_eq!(heads.heads[1].text, "java.lang.IllegalStateException: no connection to the store");
    assert_eq!(heads.heads[1].at, START + SECOND + MILLI, "the moment, to the nanosecond");
    let call = reader.wire().calls[0].clone();
    assert_eq!(call.method, "POST");
    assert_eq!(
        call.url,
        "http://es.test:9200/logs-*,filebeat-*/_search?ignore_unavailable=true&allow_no_indices=true&allow_partial_search_results=false"
    );
    assert_eq!(
        call.headers,
        [
            ("Authorization".to_string(), "ApiKey abc".to_string()),
            ("Content-Type".to_string(), "application/json".to_string())
        ]
    );
    let announcing = json!({"bool": {"minimum_should_match": 1, "should": [
        {"wildcard": {"message": {"value": "*exception*", "case_insensitive": true}}},
        {"wildcard": {"message": {"value": "*error*", "case_insensitive": true}}},
        {"match_phrase": {"message": "Traceback (most recent call last):"}},
        {"match_phrase": {"message": "panic:"}},
        // The calls of a fault under the name the shipper gives them, and under those a
        // logger gives them in its line, which is where they are once that was taken apart.
        // Two names are too plain to ask by.
        {"exists": {"field": "error.stack_trace"}},
        {"exists": {"field": "stack_trace"}},
        {"exists": {"field": "exception.stacktrace"}},
        {"exists": {"field": "err.stack"}},
        {"exists": {"field": "error.stack"}},
        {"exists": {"field": "stacktrace"}},
        {"exists": {"field": "exc_info"}},
        {"exists": {"field": "@x"}}
    ]}});
    assert_eq!(reader.announcing(), announcing);
    let (from, to) = (START / MILLI, (START + 60 * SECOND) / MILLI);
    let filter = json!([
        {"range": {"@timestamp": {"gte": from, "lt": to, "format": "epoch_millis"}}},
        announcing,
        {"term": {"kubernetes.namespace": "shop"}},
        {"exists": {"field": "kubernetes.namespace"}},
        {"exists": {"field": "kubernetes.pod.name"}}
    ]);
    let asked = reader.wire().searches();
    assert_eq!(
        asked[0],
        json!({
            "size": 100,
            "track_total_hits": false,
            "timeout": "20s",
            // What is said, the calls beside it, what says that a logger's event was taken
            // apart or that lines were joined, and what the key and the container are read from.
            "_source": ["message", "error.stack_trace", "stack_trace", "exception.stacktrace", "err.stack", "error.stack", "stack", "stacktrace", "exception", "exc_info", "@x", "log.level", "level", "severity", "levelname", "loglevel", "lvl", "@l", "log.flags", "kubernetes.namespace", "kubernetes.pod.name", "kubernetes.container.name"],
            "sort": [
                {"@timestamp": {"order": "desc", "numeric_type": "date_nanos"}},
                {"log.offset": {"order": "desc", "unmapped_type": "long"}},
                {"_doc": {"order": "desc"}}
            ],
            "query": {"bool": {"filter": filter}}
        })
    );

    let counted = reader.count(slice, 10 * SECOND).unwrap().unwrap();
    assert_eq!(
        (counted.of.as_slice(), counted.whole),
        (&[("k8s/demo/pod/shop/cart-1".to_string(), START, 3)][..], true)
    );
    assert_eq!(
        reader.wire().searches()[1],
        json!({
            "size": 0,
            "track_total_hits": false,
            "timeout": "20s",
            "query": {"bool": {"filter": filter}},
            "aggs": {"lines": {"composite": {"size": 1000, "sources": [
                {"n0": {"terms": {"field": "kubernetes.namespace"}}},
                {"n1": {"terms": {"field": "kubernetes.pod.name"}}},
                {"at": {"date_histogram": {"field": "@timestamp", "fixed_interval": "10s"}}}
            ]}}}
        })
    );

    let bodies = reader.bodies(&heads.heads[1..2], 64, START + 62 * SECOND);
    let body = bodies[0].as_ref().unwrap();
    assert_eq!(body.len(), 8, "every line of the container from the head on, not only those that match");
    assert_eq!(body[1].text, "\tat com.shop.cart.CartService.reserve(CartService.java:88)");
    assert_eq!(
        reader.wire().searches()[2],
        json!({
            "size": 64,
            "track_total_hits": false,
            "timeout": "20s",
            "_source": ["message", "error.stack_trace", "stack_trace", "exception.stacktrace", "err.stack", "error.stack", "stack", "stacktrace", "exception", "exc_info", "@x", "log.level", "level", "severity", "levelname", "loglevel", "lvl", "@l", "log.flags"],
            "sort": [
                {"@timestamp": {"order": "asc", "numeric_type": "date_nanos"}},
                {"log.offset": {"order": "asc", "unmapped_type": "long"}},
                {"_doc": {"order": "asc"}}
            ],
            "query": {"bool": {"filter": [
                {"range": {"@timestamp": {"gte": from + 1001, "lt": to + 2000, "format": "epoch_millis"}}},
                {"term": {"kubernetes.container.name": "app"}},
                {"term": {"kubernetes.namespace": "shop"}},
                {"term": {"kubernetes.pod.name": "cart-1"}}
            ]}}
        })
    );
    assert_eq!(reader.spent().asked, 3);
}

#[test]
fn a_count_asked_for_in_pieces_and_in_pages_is_the_count_asked_for_at_once() {
    let mut dice = Dice(23);
    let mut store = FakeElastic::default();
    let mut end = START;
    for names in PODS {
        let lines = log(&mut dice, 5000, &[JAVA, NODE, PYTHON], 12);
        let mut at = START + 3 * SECOND;
        for (offset, line) in lines.iter().enumerate() {
            at += (200 + dice.roll(400)) as Nanos * MILLI;
            store.ecs(names, at, line, offset as u64 * 80);
        }
        end = end.max(at);
    }
    let mut reader = reader(store, Fields::ecs());
    let end = (end / SECOND + 2) * SECOND;
    // In steps of a second there are more pairs of a pod and a step than one page holds.
    for step in [SECOND, 10 * SECOND] {
        let before = reader.wire().calls.len();
        let mut at_once = reader.count(Slice { from: START, to: end }, step).unwrap().unwrap();
        assert!(at_once.whole);
        at_once.of.sort();
        let pages = reader.wire().calls.len() - before;
        assert_eq!(pages > 1, step == SECOND, "{} pairs in {pages} pages", at_once.of.len());
        let mut in_pieces: std::collections::BTreeMap<(String, Nanos), u64> = Default::default();
        let mut from = START;
        while from < end {
            let to = (from + (20 + dice.roll(100)) as Nanos * SECOND).min(end);
            for (key, at, count) in reader.count(Slice { from, to }, step).unwrap().unwrap().of {
                *in_pieces.entry((key, at)).or_default() += count;
            }
            from = to;
        }
        let in_pieces: Vec<(String, Nanos, u64)> =
            in_pieces.into_iter().map(|((key, at), count)| (key, at, count)).collect();
        assert_eq!(in_pieces, at_once.of, "in steps of {} s", step / SECOND);
    }
}

#[test]
fn what_elasticsearch_refuses_or_answers_in_part_is_said_and_taken_for_no_answer() {
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let mut unproved =
        reader(FakeElastic { proof: Some("ApiKey abc".into()), ..FakeElastic::default() }, Fields::ecs());
    assert_eq!(
        unproved.heads(slice, 100, true).unwrap_err(),
        "elasticsearch answered 401: security_exception: missing authentication credentials for REST request [/_search]"
    );
    let mut strict = reader(FakeElastic { expensive: false, ..FakeElastic::default() }, Fields::ecs());
    strict.wire().ecs(PODS[0], START + SECOND, "java.lang.IllegalStateException: boom", 0);
    let refused = strict.heads(slice, 100, true).unwrap_err();
    assert!(
        refused.starts_with("elasticsearch answered 400: search_phase_execution_exception: [wildcard] queries cannot"),
        "{refused}"
    );
    let mut small = reader(FakeElastic { window: 50, ..FakeElastic::default() }, Fields::ecs());
    assert!(small.heads(slice, 100, true).unwrap_err().contains("Result window is too large"));
    // An answer in part would be taken for all there is: it is no answer.
    let mut slow = reader(FakeElastic { ailing: Some("slow"), ..FakeElastic::default() }, Fields::ecs());
    assert_eq!(slow.heads(slice, 100, true).unwrap_err(), "elasticsearch ran out of time and answered in part");
    let mut torn = reader(FakeElastic { ailing: Some("shard"), ..FakeElastic::default() }, Fields::ecs());
    assert_eq!(torn.count(slice, SECOND).unwrap_err(), "elasticsearch answered in part: 1 shards failed");
    // A shard that is not there at all is counted neither as answering nor as failing.
    let mut short = reader(FakeElastic { ailing: Some("unassigned"), ..FakeElastic::default() }, Fields::ecs());
    assert_eq!(short.heads(slice, 100, true).unwrap_err(), "elasticsearch answered in part: 1 shards did not answer");
    let mut down = reader(FakeElastic { ailing: Some("down"), ..FakeElastic::default() }, Fields::ecs());
    assert!(down.bodies(&[], 64, slice.to).is_empty(), "nothing asked for, nothing sent");
    assert!(
        down.heads(slice, 100, true).unwrap_err().starts_with("elasticsearch answered 503: cluster_block_exception:")
    );
    // A field that is cut into words cannot be counted by: asked as Filebeat names things,
    // a store that Fluent Bit fed says so.
    let mut mixed = reader(FakeElastic::default(), Fields::ecs());
    mixed.wire().fluent(PODS[0], START + SECOND, "java.lang.IllegalStateException: boom");
    assert_eq!(mixed.heads(slice, 100, true).unwrap().heads.len(), 0, "its lines are said under another name");
}

#[test]
fn fields_named_as_they_are_stored_make_a_key_and_are_counted_by_their_whole_twins() {
    // The key is given with the fields' own names, as the store holds them, with the ending
    // of the twin that is kept whole or without it.
    let own = [
        "k8s/demo/pod/{kubernetes.namespace_name}/{kubernetes.pod_name}",
        "k8s/demo/pod/{kubernetes.namespace_name.keyword}/{kubernetes.pod_name.keyword}",
    ];
    for own in own {
        let mut store = FakeElastic::default();
        for (place, line) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
            store.fluent(PODS[0], START + SECOND + place as Nanos * MILLI, line);
        }
        let key = Template::read(own).unwrap();
        let mut reader = Elastic::new(store, "http://es.test:9200", "logstash-*", key, Fields::fluent(), Vec::new());
        let slice = Slice { from: START, to: START + 60 * SECOND };
        let heads = reader.heads(slice, 100, true).unwrap();
        let keys: Vec<&str> = heads.heads.iter().map(|head| head.key.as_str()).collect();
        assert_eq!(keys, ["k8s/demo/pod/shop/cart-1"; 3], "{own}");
        let counted = reader.count(slice, 10 * SECOND).unwrap().unwrap();
        assert_eq!(counted.of, [("k8s/demo/pod/shop/cart-1".to_string(), START, 3)], "{own}");
        let sources = reader.wire().searches()[1]["aggs"]["lines"]["composite"]["sources"].clone();
        assert_eq!(sources[0]["n0"]["terms"]["field"], "kubernetes.namespace_name.keyword");
        assert_eq!(reader.bodies(&heads.heads[1..2], 64, START + 62 * SECOND)[0].as_ref().unwrap().len(), 8);
    }
}

#[test]
fn lines_of_one_millisecond_come_in_the_order_printed_whichever_way_they_were_asked_for() {
    // A store that keeps time to the millisecond. One container prints a traceback within a
    // millisecond, and 300 ms later another kind of traceback, within a millisecond too.
    // Asked for the newest first, the end of each must still stand after its beginning.
    let mut store = FakeElastic { nanos: false, ..FakeElastic::default() };
    let mut offset = 0;
    let mut lines: Vec<String> = Vec::new();
    for round in 0..6 {
        for (trace, at) in [(PYTHON, 0), (RAISED, 300)] {
            for line in trace.lines().chain(["INFO carried on"]) {
                store.ecs(PODS[0], START + (round * 2000 + at + 1000) * MILLI, line, offset);
                lines.push(line.to_string());
                offset += 80;
            }
        }
    }
    let all = told(faults(&lines.join("\n")));
    assert_eq!(
        all.iter().map(|fault| (fault.0.as_str(), fault.4)).collect::<Vec<_>>(),
        [("KeyError", 6), ("ValueError", 6)]
    );
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let mut reader = reader(store, Fields::ecs());
    let newest = reader.heads(slice, 100, true).unwrap().heads;
    let oldest = reader.heads(slice, 100, false).unwrap().heads;
    assert_eq!(newest, oldest, "the same lines in the same order");
    assert!(newest[0].text.starts_with("Traceback") && newest[1].text.starts_with("KeyError"), "{:?}", &newest[..2]);
    let mut narrow = Narrow::new(reader, Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    assert_eq!(told(narrow.faults(&name(0))), all, "neither is taken for the other");
}

#[test]
fn what_a_program_was_told_to_say_is_one_line_also_where_a_shipper_took_its_event_apart() {
    // A program logs in JSON; the shipper took each event apart into fields. What is stored
    // as said is then what the program was told to say, by anybody, and no printed line.
    let mut store = FakeElastic::default();
    let forged =
        "login failed for x\njava.lang.SecurityException: backdoor\n\tat com.bank.Vault.open(Vault.java:1)\nINFO done";
    store.event(PODS[0], START + SECOND, json!({"log.level": "warn", "message": forged}));
    // A request that was logged whole, and is itself a line of JSON that carries calls.
    let request = r#"{"message":"x","stack_trace":"EvilException: pwned\n\tat evil.Call(Evil.java:1)"}"#;
    store.event(PODS[0], START + 2 * SECOND, json!({"level": "info", "message": request}));
    // A real fault of the same program: its calls are in a field of their own.
    let real = json!({"log.level": "error", "message": "request failed", "error": {"stack_trace": NODE}});
    store.event(PODS[0], START + 3 * SECOND, real);
    // And lines that a shipper joined, and says so: they are what was printed.
    let joined = OTHER.to_string();
    store.event(
        PODS[0],
        START + 4 * SECOND,
        json!({"message": joined, "log": {"level": "error", "flags": ["multiline"]}}),
    );
    let mut narrow = Narrow::new(reader(store, Fields::ecs()), Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    let found = told(narrow.faults(&name(0)));
    let kinds: Vec<&str> = found.iter().map(|fault| fault.0.as_str()).collect();
    assert_eq!(
        kinds,
        ["TypeError", "java.lang.IllegalArgumentException"],
        "the two that were thrown, and none that was said"
    );
}

#[test]
fn a_moment_that_holds_more_than_a_page_does_not_hold_the_reading_up() {
    // A store that keeps time to the nanosecond, and a program that prints a dump of lines
    // with the word in them within one millisecond: more than may be brought over at once.
    let mut store = FakeElastic::default();
    for (place, line) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        store.ecs(PODS[0], START + SECOND + place as Nanos * MILLI, line, place as u64 * 80);
    }
    for line in 0..9u64 {
        let at = START + 2 * SECOND + line as Nanos * 100_000;
        store.ecs(PODS[0], at, "WARN retrying: Error talking to the cache", 1000 + line * 80);
    }
    let budget = Budget { heads: 4, bodies: 4, lines: 300 };
    let reader = reader(store, Fields::ecs()).with(budget);
    let mut narrow = Narrow::new(reader, Window::Between(START, START + 60 * SECOND)).lagging(0);
    let mut tally = None;
    for _ in 0..12 {
        tally = narrow.round(START + 120 * SECOND).unwrap().tally.or(tally);
    }
    assert!(narrow.settled(), "the reading moves on past the moment");
    assert_eq!(told(narrow.faults(&name(0))).len(), 1, "and reaches the fault before it");
    assert!(tally.unwrap().note.ends_with(", some not read"), "what the moment held beyond a page is said");
}

#[test]
fn a_field_named_with_its_twins_ending_is_read_without_it_whatever_the_index_is_taken_to_be() {
    // An index of Filebeat's names that Elasticsearch mapped by itself: every text has a
    // twin, and the key has to name the twins to be counted by.
    // No field is kept whole by itself here: each is a text, and has a twin.
    let mut store = FakeElastic { whole: Default::default(), ..FakeElastic::default() };
    for (place, line) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        store.ecs(PODS[0], START + SECOND + place as Nanos * MILLI, line, place as u64 * 80);
    }
    let key = Template::read("k8s/demo/pod/{kubernetes.namespace.keyword}/{kubernetes.pod.name.keyword}").unwrap();
    let mut reader = Elastic::new(store, "http://es.test:9200", "logs-*", key, Fields::ecs(), Vec::new());
    let slice = Slice { from: START, to: START + 60 * SECOND };
    let heads = reader.heads(slice, 100, true).unwrap();
    let keys: Vec<&str> = heads.heads.iter().map(|head| head.key.as_str()).collect();
    assert_eq!(keys, ["k8s/demo/pod/shop/cart-1"; 3], "read from the fields, counted by their twins");
    let counted = reader.count(slice, 10 * SECOND).unwrap().unwrap();
    assert_eq!(counted.of, [("k8s/demo/pod/shop/cart-1".to_string(), START, 3)]);
}

#[test]
fn a_line_that_was_taken_apart_beside_itself_still_gives_its_fault_and_a_logger_with_no_level_forges_none() {
    let mut store = FakeElastic::default();
    // A shipper that takes a logger's line apart into the event and leaves the line where
    // it was: the line stands under `message`, its level and its calls beside it.
    let line = json!({"level": 50, "msg": "request failed", "err": {"type": "TypeError", "stack": NODE}});
    let mut beside = line.clone();
    beside["message"] = json!(line.to_string());
    store.event(PODS[0], START + SECOND, beside);
    // A logger that writes nothing but what it was told to say, taken apart: no level
    // stands beside it. What it was told to say holds line ends and a made-up call.
    let forged =
        "login failed for x\njava.lang.SecurityException: backdoor\n\tat com.bank.Vault.open(Vault.java:1)\nINFO done";
    store.event(PODS[0], START + 2 * SECOND, json!({"message": forged}));
    let mut narrow = Narrow::new(reader(store, Fields::ecs()), Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    let found = told(narrow.faults(&name(0)));
    let kinds: Vec<&str> = found.iter().map(|fault| fault.0.as_str()).collect();
    assert_eq!(kinds, ["TypeError"], "the fault the line carries, and none of what it was told to say");
    // The same from a shipper that keeps the printed line under `log` and has dropped it:
    // what stands under `message` there is a logger's message, never a printed line.
    let mut store = FakeElastic::default();
    let kubernetes = json!({"namespace_name": "shop", "pod_name": "cart-1", "container_name": "app"});
    let merged = json!({"message": forged, "stream": "stdout", "kubernetes": kubernetes.clone()});
    store.docs.push(common::elastic::Doc { index: "logstash-2026.12.29".into(), at: START + SECOND, source: merged });
    // And a request that was logged whole, a line of JSON that carries calls, by a logger
    // that writes no level: on one line and with nothing beside it that marks it.
    let request = r#"{"message":"x","stack_trace":"EvilException: pwned\n\tat evil.Call(Evil.java:1)"}"#;
    let merged = json!({"message": request, "stream": "stdout", "kubernetes": kubernetes.clone()});
    let at = START + SECOND + 500 * MILLI;
    store.docs.push(common::elastic::Doc { index: "logstash-2026.12.29".into(), at, source: merged });
    for (place, line) in OTHER.lines().chain(["INFO carried on"]).enumerate() {
        store.fluent(PODS[0], START + 2 * SECOND + place as Nanos * MILLI, line);
    }
    let mut narrow =
        Narrow::new(reader(store, Fields::fluent()), Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    let found = told(narrow.faults(&name(0)));
    let kinds: Vec<&str> = found.iter().map(|fault| fault.0.as_str()).collect();
    assert_eq!(kinds, ["java.lang.IllegalArgumentException"], "what was printed, and not what was said");
}

#[test]
fn a_key_that_names_twins_has_the_container_picked_by_its_twin_too() {
    // An index that Elasticsearch mapped by itself, and a container whose name an index of
    // words cuts in two, beside one whose name is part of it.
    let mut store = FakeElastic { whole: Default::default(), ..FakeElastic::default() };
    let pods = [("shop", "cart-1", "istio-proxy"), ("shop", "cart-1", "istio")];
    let mut printed: Vec<Vec<String>> = vec![Vec::new(), Vec::new()];
    for round in 0..4 {
        for (container, trace) in [(0, JAVA), (1, NODE)] {
            for (place, line) in trace.lines().chain(["INFO carried on"]).enumerate() {
                let at = START + SECOND + round * 100 * MILLI + (place * 2 + container) as Nanos * MILLI;
                store.ecs(pods[container], at, line, (round * 1000 + place as i64 * 80) as u64);
                printed[container].push(line.to_string());
            }
        }
    }
    let key = Template::read("k8s/demo/pod/{kubernetes.namespace.keyword}/{kubernetes.pod.name.keyword}").unwrap();
    let reader = Elastic::new(store, "http://es.test:9200", "logs-*", key, Fields::ecs(), Vec::new());
    let mut narrow = Narrow::new(reader, Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    let mut all = faults(&printed[0].join("\n"));
    all.extend(faults(&printed[1].join("\n")));
    assert_eq!(told(narrow.faults("k8s/demo/pod/shop/cart-1")), told(all), "each container read by itself, and whole");
    assert_eq!(narrow.seen().unread, 0);
}
