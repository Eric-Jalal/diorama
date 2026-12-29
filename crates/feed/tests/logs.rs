use diorama_feed::{Logs, Sieve};
use diorama_model::{Delta, Entity, Event, FAULT, FRAME, Ledger, Reader, Source, SourceState, World, faults, port};
use std::io::Write;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const TRACE: &str = "Traceback (most recent call last):\n  File \"/app/service/api.py\", line 52, in post_entry\n    balance = accounts[entry.account]\n  File \"/app/service/store.py\", line 17, in __getitem__\n    return self.rows[key]\nKeyError: 'acc-991'\n";
const JAVA: &str = "12:00:02 ERROR request failed\njava.lang.IllegalStateException: no connection to the store\n\tat com.example.app.OrderService.reserve(OrderService.java:88)\n\tat com.example.app.OrderController.add(OrderController.java:41)\nCaused by: java.net.ConnectException: Connection refused: ledger.pay:9000\n\t... 14 more\n";

#[test]
fn a_reader_fed_line_by_line_finds_what_reading_the_whole_finds() {
    let log = format!("GET /healthz 200 1ms\n{TRACE}handled request status=200\n{JAVA}GET /readyz 200\n{TRACE}");
    let whole = faults(&log);
    assert_eq!(
        whole.iter().map(|fault| (fault.name(), fault.times)).collect::<Vec<_>>(),
        [("KeyError", 2), ("IllegalStateException", 1)]
    );
    let (mut reader, mut ledger) = (Reader::default(), Ledger::new(8));
    let mut ended = Vec::new();
    for (number, line) in log.lines().enumerate() {
        if let Some(fault) = reader.feed(line) {
            ended.push(number);
            ledger.count(fault);
        }
    }
    assert_eq!(ledger.faults(), whole.as_slice());
    assert_eq!(ended.len(), 3, "each fault is given by the line that shows it has ended");
    assert!(reader.finish().is_none(), "and nothing is left over");
    // A stream that stops in the middle of an exception gives it when it is told it has ended.
    let mut cut = Reader::default();
    assert!(JAVA.lines().take(3).all(|line| cut.feed(line).is_none()));
    assert!(cut.finish().is_some_and(|fault| fault.frames.len() == 1));
}

#[test]
fn a_ledger_keeps_only_so_many_different_faults_and_counts_the_rest() {
    let mut ledger = Ledger::new(2);
    let named = |name: &str| {
        let mut fault = faults(TRACE).remove(0);
        fault.kind = name.to_string();
        fault
    };
    assert_eq!(ledger.count(named("A")), Some(0));
    assert_eq!(ledger.count(named("B")), Some(1));
    assert_eq!(ledger.count(named("A")), Some(0), "one that was seen before is counted where it is kept");
    assert_eq!(ledger.count(named("C")), None, "a third different one is not kept");
    assert_eq!((ledger.faults().len(), ledger.faults()[0].times, ledger.others()), (2, 2, 1));
    assert_eq!(ledger.changed(0), [(0, true), (1, true)], "both are new to one who was told of none");
    ledger.count(named("B"));
    assert_eq!(ledger.changed(2), [(1, false)], "then only what was counted again, and it is not new");
    assert!(ledger.changed(2).is_empty());
}

#[test]
fn a_sieve_tells_a_new_fault_whole_and_one_seen_again_as_its_count_alone() {
    let mut sieve = Sieve::default();
    let mut world = World::new();
    world.apply_all(["pod/a", "pod/b"].map(|pod| Delta::Put(Entity::new(pod, "pod"))));
    for line in TRACE.lines().chain(["ok"]) {
        sieve.take("pod/a", line);
        sieve.take("pod/b", "GET /healthz 200");
    }
    let first = sieve.changes();
    assert_eq!(first.len(), 3, "the fault and its two calls");
    world.apply_all(first);
    let fault = world.get("pod/a/fault-0").unwrap();
    assert_eq!((fault.kind.as_str(), fault.label(), fault.attrs["times"].as_str()), (FAULT, "KeyError", "1"));
    assert_eq!(world.children("pod/a/fault-0").filter(|call| call.kind == FRAME).count(), 2);
    assert!(sieve.changes().is_empty(), "nothing new, nothing told");

    let shape = world.shape();
    for _ in 0..1000 {
        TRACE.lines().chain(["ok"]).for_each(|line| sieve.take("pod/a", line));
    }
    let again = sieve.changes();
    assert_eq!(again.len(), 1, "a thousand more of the same are one change");
    assert!(matches!(&again[0], Delta::Put(thing) if thing.attrs["times"] == "1001"));
    world.apply_all(again);
    assert_eq!(world.shape(), shape, "and a count does not change the shape of the world");
    assert_eq!(sieve.kept(), (2, 1), "two things printed; one fault is kept");
    for line in JAVA.lines().take(4) {
        sieve.take("pod/b", line);
    }
    assert!(sieve.changes().is_empty(), "a fault that has not ended is not told yet");
    sieve.finish();
    assert_eq!(sieve.changes().len(), 3, "when the stream ends it is");
}

#[test]
fn a_file_of_logs_is_read_as_it_grows_and_a_half_written_line_waits() {
    let path = std::env::temp_dir().join(format!("diorama-logs-{}.log", std::process::id()));
    let mut file = std::fs::File::create(&path).unwrap();
    let keyed = |thing: &str, text: &str| text.lines().map(|line| format!("{thing}\t{line}\n")).collect::<String>();
    file.write_all(keyed("pod/a", TRACE).as_bytes()).unwrap();
    file.write_all(b"pod/a\tok\nno key on this line\npod/b\tjava.lang.IllegalStateException: half a li").unwrap();
    file.flush().unwrap();
    let (events, heard) = channel();
    let (port, _ask) = port(events);
    let source: Box<dyn Source> = Box::new(Logs::keyed(&path));
    assert_eq!(source.name(), path.file_name().unwrap().to_string_lossy());
    std::thread::spawn(move || source.run(port));
    let mut world = World::new();
    world.apply_all(["pod/a", "pod/b"].map(|pod| Delta::Put(Entity::new(pod, "pod"))));
    let hear = |world: &mut World, wait: f32, until: &dyn Fn(&World) -> bool| {
        let end = Instant::now() + Duration::from_secs_f32(wait);
        while !until(world) && Instant::now() < end {
            match heard.recv_timeout(Duration::from_millis(200)) {
                Ok(Event::Deltas { deltas }) => {
                    world.apply_all(deltas);
                }
                Ok(Event::State { state, .. }) => assert_eq!(state, SourceState::Live),
                _ => {}
            }
        }
        until(world)
    };
    assert!(hear(&mut world, 10.0, &|world| world.get("pod/a/fault-0").is_some()), "what is whole in the file is read");
    assert!(world.get("pod/b/fault-0").is_none());
    file.write_all(b"ne\n\tat com.example.app.OrderService.reserve(OrderService.java:88)\npod/b\tdone\n").unwrap();
    file.flush().unwrap();
    assert!(!hear(&mut world, 1.2, &|world| world.get("pod/b/fault-0").is_some()), "a call with no key is nobody's");
    let rest = keyed(
        "pod/b",
        "java.lang.IllegalStateException: whole\n\tat com.example.app.OrderService.reserve(OrderService.java:88)\ndone\n",
    );
    file.write_all(rest.as_bytes()).unwrap();
    file.flush().unwrap();
    assert!(
        hear(&mut world, 10.0, &|world| world.get("pod/b/fault-0").is_some()),
        "what is written later is read later"
    );
    assert_eq!(world.get("pod/b/fault-0").unwrap().attrs["message"], "whole");
    let _ = std::fs::remove_file(&path);
}

/// Not a test of right and wrong: it measures. Run with `--ignored --nocapture`.
#[test]
#[ignore = "measures how fast lines are sifted, for the document"]
fn how_fast_lines_are_sifted() {
    let ordinary = [
        "2026-12-29T12:00:01.482Z INFO  handled request path=/v1/items status=200 took=12ms trace=4f2a91c07b",
        "2026-12-29T12:00:01.490Z INFO  GET /healthz 200 1ms",
        "2026-12-29T12:00:01.511Z DEBUG cache refreshed entries=1284 evicted=17 took=3ms",
        "2026-12-29T12:00:01.530Z INFO  published event topic=orders partition=3 offset=88213771",
    ];
    for (things, every) in [(1usize, 2_000usize), (500, 2_000), (500, 200)] {
        let keys: Vec<String> = (0..things).map(|thing| format!("k8s/prod/pod/shop/api-{thing:04}")).collect();
        let traces = [TRACE, JAVA];
        let mut sieve = Sieve::default();
        let (lines, start) = (4_000_000usize, Instant::now());
        let (mut at, mut told) = (0usize, 0usize);
        while at < lines {
            let key = &keys[at % things];
            if at % (every * things) < things {
                for line in traces[(at / things) % 2].lines() {
                    sieve.take(key, line);
                }
            }
            sieve.take(key, ordinary[at % ordinary.len()]);
            at += 1;
            if at % 400_000 == 0 {
                told += sieve.changes().len();
            }
        }
        let took = start.elapsed().as_secs_f64();
        let (seen, bytes) = sieve.seen();
        let (printed, kept) = sieve.kept();
        println!(
            "MEASURE {things} things, a fault every {every} lines: {seen} lines, {:.0} MB in {took:.2} s = {:.1} million lines a second, {:.0} MB a second; {printed} things printed, {kept} faults kept, {told} changes told",
            bytes as f64 / 1e6,
            seen as f64 / took / 1e6,
            bytes as f64 / took / 1e6
        );
    }
}
