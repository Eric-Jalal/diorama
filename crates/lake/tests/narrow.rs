mod common;

use common::*;
use diorama_lake::{
    Body, Budget, Counted, Head, Heads, Lake, MILLI, Memory, Nanos, Narrow, SECOND, Slice, Spent, Window,
};
use diorama_model::{Delta, Entity, FAULT, Fault, World, fault_kinds, faults};

/// Prints lines to a stream of a lake, a few milliseconds apart, from a moment on.
fn print(lake: &mut Memory, dice: &mut Dice, stream: &str, key: &str, lines: &[String], from: Nanos) -> Nanos {
    let mut at = from;
    for line in lines {
        at += (1 + dice.roll(4)) as Nanos * MILLI;
        lake.print(stream, key, at, line);
    }
    at
}

#[test]
fn asked_narrowly_a_lake_gives_the_faults_that_reading_all_of_it_gives() {
    for seed in 1..=12 {
        let mut dice = Dice(seed);
        // Every other lake can be asked only for words, as a full-text index: it gives more.
        let budget = Budget { heads: 100_000, bodies: 10_000, lines: 300 };
        let mut lake = if seed % 2 == 0 { Memory::new().broad().with(budget) } else { Memory::new().with(budget) };
        let mut whole = Vec::new();
        let mut end = START;
        for (stream, key) in [("cart", "pod/cart"), ("ledger", "pod/ledger"), ("gateway", "pod/gateway")] {
            let lines = log(&mut dice, 20_000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], 1500);
            end = end.max(print(&mut lake, &mut dice, stream, key, &lines, START));
            whole.push((key, told(faults(&lines.join("\n")))));
        }
        let held = lake.held();
        let mut narrow = Narrow::new(lake, Window::Between(START, end + SECOND)).lagging(0);
        settle(&mut narrow, end + 2 * SECOND);
        for (key, all) in whole {
            assert!(!all.is_empty());
            assert_eq!(told(narrow.faults(key)), all, "{key}, seed {seed}");
        }
        // And little of the lake came over: the heads, and the lines after the new ones.
        let lake = narrow.lake();
        assert!(lake.handed * 10 < held as u64, "{} of {held} entries were handed over, seed {seed}", lake.handed);
    }
}

#[test]
fn a_fault_seen_again_is_counted_by_its_sign_and_nothing_more_is_read_for_it() {
    let mut dice = Dice(5);
    let mut lake = Memory::new();
    let mut lines = Vec::new();
    for item in 0..3000 {
        // The same fault three thousand times, each time with another number in it.
        lines.push(format!("12:00:{:02} ERROR request {item} failed", item % 60));
        lines.push(format!("java.lang.IllegalStateException: no stock for item {item}"));
        lines.push("\tat com.shop.cart.CartService.reserve(CartService.java:88)".into());
        lines.push("\tat com.shop.cart.CartController.add(CartController.java:41)".into());
        lines.push("INFO carried on".into());
        if item == 1700 {
            // And once, in the middle of it, another.
            lines.extend(OTHER.lines().map(String::from));
            lines.push("INFO carried on".into());
        }
    }
    let end = print(&mut lake, &mut dice, "cart", "pod/cart", &lines, START);
    let mut narrow =
        Narrow::new(lake.with(Budget { heads: 10_000, bodies: 4, lines: 300 }), Window::Between(START, end + SECOND))
            .lagging(0);
    settle(&mut narrow, end + 2 * SECOND);
    let found = told(narrow.faults("pod/cart"));
    assert_eq!(found.len(), 2, "the one that floods and the one that came once: {found:?}");
    assert_eq!((found[0].0.as_str(), found[0].4), ("java.lang.IllegalArgumentException", 1));
    assert_eq!((found[1].0.as_str(), found[1].4), ("java.lang.IllegalStateException", 3000), "every one is counted");
    let (seen, lake) = (narrow.seen(), narrow.lake());
    assert!(lake.bodies <= 4, "the lines after a head were read {} times", lake.bodies);
    assert_eq!((seen.heads, seen.unread, seen.waiting), (3001, 0, 0), "every head came and was dealt with: {seen:?}");
    assert!(seen.signed >= 2980, "nearly all by their sign alone: {seen:?}");
    assert!(lake.handed < 3600, "{} entries came over of {}", lake.handed, lake.held());
}

#[test]
fn what_cannot_be_read_in_one_round_waits_for_the_next_and_the_newest_is_read_first() {
    let mut dice = Dice(9);
    let mut lake = Memory::new();
    // A traceback that ends with a line that holds none of the words says nothing of which
    // fault it is, at either end: each one has to be read.
    let missing = "Traceback (most recent call last):\n  File \"/app/ledger/api.py\", line 33, in entry\n    raise Http404(\"no such entry\")\nHttp404: no such entry";
    let mut lines = Vec::new();
    for _ in 0..40 {
        lines.extend(missing.lines().map(String::from));
        lines.extend((0..80).map(|line| format!("INFO posted entry={line}")));
    }
    lines.extend(RAISED.lines().map(String::from));
    lines.push("INFO carried on".into());
    let end = print(&mut lake, &mut dice, "ledger", "pod/ledger", &lines, START);
    let budget = Budget { heads: 1000, bodies: 5, lines: 300 };
    let mut narrow = Narrow::new(lake.with(budget), Window::Between(START, end + SECOND)).lagging(0);
    let now = end + 2 * SECOND;
    narrow.round(now).unwrap();
    let first = told(narrow.faults("pod/ledger"));
    assert_eq!(
        first.iter().map(|fault| (fault.0.as_str(), fault.4)).collect::<Vec<_>>(),
        [("Http404", 4), ("ValueError", 1)]
    );
    assert!(!narrow.settled() && narrow.seen().waiting > 0, "{:?}", narrow.seen());
    assert_eq!(narrow.lake().bodies, 5, "no more is asked in a round than the budget allows, the newest first");
    settle(&mut narrow, now);
    assert_eq!(told(narrow.faults("pod/ledger")), told(faults(&lines.join("\n"))), "in later rounds the rest is read");
    assert_eq!((narrow.seen().waiting, narrow.lake().bodies), (0, 41), "each once");
}

#[test]
fn an_entry_that_holds_the_whole_fault_is_read_as_it_is() {
    let mut lake = Memory::new();
    let stack = serde_json::to_string(NODE).unwrap();
    for second in 0..5 {
        // A logger that writes JSON: one entry, the calls as one text in it.
        let event = format!(
            r#"{{"level":50,"time":{},"msg":"request failed","err":{{"type":"TypeError","stack":{stack}}}}}"#,
            second
        );
        lake.print("api", "pod/api", START + second * SECOND, &event);
        lake.print("api", "pod/api", START + second * SECOND + MILLI, r#"{"level":30,"msg":"carried on"}"#);
    }
    // And a shipper that joined the lines of a fault into one entry.
    lake.print("cart", "pod/cart", START + SECOND, OTHER);
    let mut narrow = Narrow::new(lake, Window::Between(START, START + 10 * SECOND)).lagging(0);
    settle(&mut narrow, START + 60 * SECOND);
    assert_eq!(
        told(narrow.faults("pod/api")),
        told(faults(&format!("{NODE}\ndone\n")).into_iter().map(|fault| Fault { times: 5, ..fault }).collect())
    );
    assert_eq!(narrow.faults("pod/cart").len(), 1);
    assert_eq!(narrow.lake().bodies, 0, "nothing had to be read on from");
}

#[test]
fn entries_of_one_moment_are_neither_lost_nor_counted_twice() {
    // A store that keeps time to the millisecond: a whole fault, and the next, in one moment.
    let mut lake = Memory::new();
    let mut at = START;
    for round in 0..50 {
        at += SECOND;
        for line in JAVA.lines().chain(["INFO carried on"]).chain(OTHER.lines()).chain(["INFO carried on"]) {
            lake.print("cart", "pod/cart", at, line);
        }
        if round % 10 == 0 {
            for line in NODE.lines().chain(["done"]) {
                lake.print("cart", "pod/cart", at, line);
            }
        }
    }
    let mut narrow =
        Narrow::new(lake.with(Budget { heads: 1000, bodies: 3, lines: 300 }), Window::Between(START, at + SECOND))
            .lagging(0);
    settle(&mut narrow, at + 60 * SECOND);
    let found = told(narrow.faults("pod/cart"));
    assert_eq!(
        found.iter().map(|fault| (fault.0.as_str(), fault.4)).collect::<Vec<_>>(),
        [("TypeError", 5), ("java.lang.IllegalArgumentException", 50), ("java.lang.IllegalStateException", 50)]
    );
}

#[test]
fn a_window_that_follows_now_reads_on_and_lets_go_of_what_is_behind_it() {
    let mut lake = Memory::new();
    let minute = 60 * SECOND;
    for (line, text) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        lake.print("cart", "pod/cart", START + minute + line as Nanos * MILLI, text);
    }
    let mut narrow = Narrow::new(lake, Window::Last(5 * minute)).lagging(10 * SECOND).named("fault-lake-");
    let mut world = World::new();
    world.apply_all(fault_kinds().map(Delta::Kind));
    world.apply(Delta::Put(Entity::new("pod/cart", "pod")));
    // Two minutes in: the fault of a minute ago is there, with when it was seen.
    let first = narrow.round(START + 2 * minute).unwrap();
    world.apply_all(first.deltas);
    let fault = world.get("pod/cart/fault-lake-0").expect("the fault is told");
    assert_eq!((fault.kind.as_str(), fault.attrs["times"].as_str()), (FAULT, "1"));
    assert_eq!(fault.attrs["first seen"], "2026-12-29 12:01:00 UTC");
    assert_eq!(fault.attrs["last seen"], fault.attrs["first seen"]);
    let tally = first.tally.expect("and the count through time");
    assert_eq!((tally.step, tally.steps, tally.follows, tally.whole), (5000, 60, true, true));
    assert_eq!(tally.to() - tally.from, 300_000, "the five minutes, in steps of five seconds");
    let of_pod = &tally.of.iter().find(|(key, _)| key == "pod/cart").unwrap().1;
    assert_eq!(of_pod.iter().sum::<u32>(), 2, "the store counted the line that announces and the cause");
    let of_fault = &tally.found.iter().find(|(key, _)| key == "pod/cart/fault-lake-0").unwrap().1;
    assert_eq!(of_fault.iter().sum::<u32>(), 1, "the fault was seen once");
    // The same fault again, later: it is read on from where the last round ended.
    for (line, text) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        narrow.lake_mut().print("cart", "pod/cart", START + 4 * minute + line as Nanos * MILLI, text);
    }
    let asked = narrow.lake().bodies;
    world.apply_all(narrow.round(START + 5 * minute).unwrap().deltas);
    let fault = world.get("pod/cart/fault-lake-0").unwrap();
    assert_eq!((fault.attrs["times"].as_str(), fault.attrs["last seen"].as_str()), ("2", "2026-12-29 12:04:00 UTC"));
    assert_eq!(narrow.lake().bodies, asked, "known by its sign, it is counted and not read again");
    assert!(narrow.round(START + 5 * minute + SECOND).unwrap().deltas.is_empty(), "nothing new, nothing told");
    // Seven minutes in, the first seeing lies behind the window: one seeing is left.
    world.apply_all(narrow.round(START + 7 * minute).unwrap().deltas);
    let fault = world.get("pod/cart/fault-lake-0").unwrap();
    assert_eq!(fault.attrs["times"], "1");
    assert_eq!(fault.attrs["first seen"], "2026-12-29 12:04:00 UTC");
    // Ten minutes in, the second does too: the fault is gone from the world.
    let last = narrow.round(START + 10 * minute).unwrap();
    assert!(last.deltas.iter().any(|delta| matches!(delta, Delta::Remove { key } if key == "pod/cart/fault-lake-0")));
    world.apply_all(last.deltas);
    assert!(world.get("pod/cart/fault-lake-0").is_none() && narrow.faults("pod/cart").is_empty());
    let last = last.tally.unwrap();
    assert!(last.of.is_empty() && last.found.is_empty(), "and nothing is counted in the window any more");
    assert_eq!(narrow.seen().faults, 0);
}

#[test]
fn another_window_takes_back_what_was_read_of_the_one_before() {
    let mut lake = Memory::new();
    let hour = 3600 * SECOND;
    for (line, text) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        lake.print("cart", "pod/cart", START + line as Nanos * MILLI, text);
    }
    for (line, text) in NODE.lines().chain(["done"]).enumerate() {
        lake.print("cart", "pod/cart", START + 3 * hour + line as Nanos * MILLI, text);
    }
    let now = START + 4 * hour;
    let mut narrow = Narrow::new(lake, Window::Last(hour + 600 * SECOND)).lagging(0);
    settle(&mut narrow, now);
    assert_eq!(told(narrow.faults("pod/cart"))[0].0, "TypeError", "the last hour holds the later fault");
    narrow.show(Window::Between(START - hour, START + hour));
    let deltas = settle(&mut narrow, now);
    assert!(matches!(&deltas[0], Delta::Remove { key } if key == "pod/cart/fault-0"), "the later fault is taken back");
    let found = told(narrow.faults("pod/cart"));
    assert_eq!((found.len(), found[0].0.as_str()), (1, "java.lang.IllegalStateException"));
    assert_eq!(Window::Between(START - hour, START + hour).step(), 120 * SECOND);
    assert_eq!((Window::Last(900 * SECOND).step(), Window::Last(24 * hour).step()), (10 * SECOND, 1200 * SECOND));
}

#[test]
fn a_store_that_does_not_answer_changes_nothing_and_is_asked_again() {
    let mut dice = Dice(3);
    let mut lake = Memory::new();
    let lines = log(&mut dice, 600, &[JAVA, PYTHON], 60);
    let end = print(&mut lake, &mut dice, "cart", "pod/cart", &lines, START);
    let all = told(faults(&lines.join("\n")));
    let mut narrow = Narrow::new(lake, Window::Between(START, end + SECOND)).lagging(0);
    narrow.lake_mut().fail(Some("503 from the store"));
    assert_eq!(narrow.round(end + 2 * SECOND).unwrap_err(), "503 from the store");
    assert_eq!(narrow.round(end + 2 * SECOND).unwrap_err(), "503 from the store");
    assert!(narrow.faults("pod/cart").is_empty() && narrow.seen().heads == 0);
    // It answers what is new, and then stops in the middle of the round: what was brought
    // over waits, and the round says what the store said.
    narrow.lake_mut().fail_reading("timed out reading on");
    let round = narrow.round(end + 2 * SECOND).unwrap();
    assert_eq!(round.failed.as_deref(), Some("timed out reading on"));
    assert!(round.deltas.is_empty() && round.tally.is_some() && !narrow.settled());
    assert!(narrow.seen().heads > 0 && narrow.faults("pod/cart").is_empty());
    narrow.lake_mut().fail(None);
    let round = narrow.round(end + 2 * SECOND).unwrap();
    assert!(round.failed.is_none() && !round.deltas.is_empty());
    settle(&mut narrow, end + 2 * SECOND);
    assert_eq!(told(narrow.faults("pod/cart")), all, "nothing was lost and nothing counted twice");
}

#[test]
fn a_store_that_cannot_count_has_its_heads_counted() {
    let mut lake = Memory::new().uncounted();
    for (line, text) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        lake.print("cart", "pod/cart", START + SECOND + line as Nanos * MILLI, text);
    }
    let mut narrow = Narrow::new(lake, Window::Between(START, START + 60 * SECOND)).lagging(0);
    let round = narrow.round(START + 120 * SECOND).unwrap();
    let tally = round.tally.unwrap();
    assert_eq!(tally.all().iter().sum::<u64>(), 2, "the two heads of the pod");
    assert_eq!(tally.found.iter().flat_map(|(_, seen)| seen).sum::<u32>(), 1, "and the fault that was found, once");
    assert_eq!(tally.stretch, (START / MILLI, (START + 60 * SECOND) / MILLI));
    assert!(tally.whole && tally.note == "2 in the store, 1 fault", "{}", tally.note);
    assert_eq!(narrow.lake().counts, 0);
}

#[test]
fn followed_as_it_is_printed_a_lake_gives_what_reading_all_of_it_gives() {
    for seed in 1..=6 {
        let mut dice = Dice(seed * 77);
        // Two containers of one pod print at once, and another pod beside them.
        let streams = [("cart/app", "pod/cart"), ("cart/proxy", "pod/cart"), ("ledger", "pod/ledger")];
        let logs: Vec<Vec<String>> =
            streams.iter().map(|_| log(&mut dice, 6000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], 300)).collect();
        // Each line gets its moment: about a hundred lines a second in each stream.
        let mut printed: Vec<(Nanos, usize, &String)> = Vec::new();
        for (stream, lines) in logs.iter().enumerate() {
            let mut at = START;
            for line in lines {
                at += (1 + dice.roll(19)) as Nanos * MILLI;
                printed.push((at, stream, line));
            }
        }
        printed.sort_by_key(|(at, ..)| *at);
        let end = printed.last().unwrap().0;
        // A tight budget, so that rounds leave work for the rounds after them.
        let budget = Budget { heads: 1000, bodies: 2 + seed as usize % 3, lines: 300 };
        let mut narrow = Narrow::new(Memory::new().with(budget), Window::Last(3600 * SECOND));
        let (mut next, mut now) = (0, START);
        while now < end + 30 * SECOND {
            // The store has what was printed up to now; a round is asked every two seconds.
            now += 2 * SECOND;
            while next < printed.len() && printed[next].0 <= now {
                let (at, stream, line) = printed[next];
                narrow.lake_mut().print(streams[stream].0, streams[stream].1, at, line);
                next += 1;
            }
            narrow.round(now).unwrap();
        }
        settle(&mut narrow, now);
        let whole = |streams: &[usize]| {
            let mut all: Vec<Fault> = Vec::new();
            for found in streams.iter().flat_map(|stream| faults(&logs[*stream].join("\n"))) {
                match all.iter_mut().find(|known| known.mark() == found.mark()) {
                    Some(known) => known.times += found.times,
                    None => all.push(found),
                }
            }
            told(all)
        };
        assert_eq!(told(narrow.faults("pod/cart")), whole(&[0, 1]), "seed {seed}");
        assert_eq!(told(narrow.faults("pod/ledger")), whole(&[2]), "seed {seed}");
        assert_eq!(narrow.seen().unread, 0);
    }
}

#[test]
fn a_fault_longer_than_is_first_asked_for_is_asked_for_again_and_read_whole() {
    let mut lake = Memory::new();
    let mut lines = vec!["java.lang.StackOverflowError".to_string()];
    lines.extend((0..150).map(|depth| format!("\tat com.shop.tree.Node.walk(Node.java:{})", 10 + depth % 3)));
    lines.push("INFO carried on".into());
    for (line, text) in lines.iter().enumerate() {
        lake.print("tree", "pod/tree", START + SECOND + line as Nanos * MILLI, text);
    }
    let mut narrow = Narrow::new(lake, Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    let found = narrow.faults("pod/tree");
    assert_eq!(told(found.clone()), told(faults(&lines.join("\n"))));
    assert_eq!((found[0].name(), found[0].frames.len()), ("StackOverflowError", 150));
    assert_eq!(narrow.lake().bodies, 3, "a few lines, a few dozen, and then all that may be asked for");
    assert_eq!(narrow.lake().handed, 1 + 8 + 64 + 152, "the head, and each reading up to its size or the end");
}

#[test]
fn of_more_heads_than_may_be_brought_over_at_once_the_rest_is_read_back_in_later_rounds() {
    for uncounted in [false, true] {
        let budget = Budget { heads: 100, bodies: 8, lines: 300 };
        let lake = if uncounted { Memory::new().uncounted() } else { Memory::new() };
        let mut lake = lake.with(budget);
        for (at, text) in flood() {
            lake.print("cart", "pod/cart", at, &text);
        }
        let mut narrow = Narrow::new(lake, Window::Between(START, START + 60 * SECOND)).lagging(0);
        let round = narrow.round(START + 120 * SECOND).unwrap();
        let (seen, found) = (narrow.seen(), narrow.faults("pod/cart"));
        // The oldest of the newest hundred is asked for again with what is left: the page
        // may have ended in the middle of its moment.
        assert_eq!((seen.heads, found[0].times), (99, 99), "the newest came, and are what is counted");
        assert!(!narrow.settled());
        let tally = round.tally.unwrap();
        assert!(tally.note.contains("reading back from 12:00:07"), "{}", tally.note);
        // A store that counts has counted all four hundred already; one that cannot has
        // counted what came, and says that there is at least that.
        let counted: u32 = tally.of.iter().find(|(key, _)| key == "pod/cart").unwrap().1.iter().sum();
        assert_eq!((counted, tally.whole), if uncounted { (99, false) } else { (400, true) });
        let mut last = None;
        while !narrow.settled() {
            last = narrow.round(START + 120 * SECOND).unwrap().tally.or(last);
        }
        let seen = narrow.seen();
        assert_eq!((seen.heads, narrow.faults("pod/cart")[0].times), (400, 400), "in later rounds the rest: {seen:?}");
        let tally = last.unwrap();
        let counted: u32 = tally.of.iter().find(|(key, _)| key == "pod/cart").unwrap().1.iter().sum();
        assert_eq!((counted, tally.whole), (400, true), "and then all is counted, whoever counts");
        assert!(!tally.note.contains("reading back"), "{}", tally.note);
    }
}

/// One fault four hundred times in eight seconds, as the entries of a stream.
fn flood() -> Vec<(Nanos, String)> {
    let mut entries = Vec::new();
    for item in 0..400 {
        let at = START + SECOND + item * 20 * MILLI;
        entries.push((at, format!("java.lang.IllegalStateException: no stock for item {item}")));
        entries.push((at + MILLI, "\tat com.shop.cart.CartService.reserve(CartService.java:88)".to_string()));
        entries.push((at + 2 * MILLI, "INFO carried on".to_string()));
    }
    entries
}

/// Not a test of right and wrong: it measures. Run with `--ignored --nocapture`.
#[test]
#[ignore = "measures how much of a lake comes over, for the document"]
fn how_much_of_a_lake_comes_over() {
    for broad in [false, true] {
        let mut dice = Dice(2026);
        let budget = Budget { heads: 1000, bodies: 24, lines: 300 };
        let mut lake = if broad { Memory::new().broad().with(budget) } else { Memory::new().with(budget) };
        let (mut held_bytes, mut end) = (0u64, START);
        let mut whole = Vec::new();
        for pod in 0..200 {
            // Two hundred pods; one in ten throws now and then, one floods.
            let every = match pod {
                7 => 12,
                pod if pod % 10 == 3 => 4000,
                _ => usize::MAX,
            };
            let lines = log(&mut dice, 10_000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], every);
            held_bytes += lines.iter().map(|line| line.len() as u64 + 1).sum::<u64>();
            end = end.max(print(&mut lake, &mut dice, &format!("s{pod}"), &format!("pod/{pod}"), &lines, START));
            whole.push(told(faults(&lines.join("\n"))));
        }
        let held = lake.held();
        let mut narrow = Narrow::new(lake, Window::Between(START, end + SECOND)).lagging(0);
        let began = std::time::Instant::now();
        let mut rounds = 0;
        loop {
            narrow.round(end + 2 * SECOND).unwrap();
            rounds += 1;
            if narrow.settled() {
                break;
            }
        }
        let took = began.elapsed();
        let same = (0..200).all(|pod| told(narrow.faults(&format!("pod/{pod}"))) == whole[pod]);
        let thrown: u32 = whole.iter().flatten().map(|fault| fault.4).sum();
        let (seen, lake) = (narrow.seen(), narrow.lake());
        let spent = lake.spent();
        println!("a store asked {}:", if broad { "for words only" } else { "narrowly" });
        println!("  held: {held} entries, {held_bytes} bytes, in 200 streams");
        println!(
            "  came over: {} entries, {} bytes, in {} askings and {rounds} rounds",
            lake.handed, spent.received, spent.asked
        );
        println!(
            "  that is 1 entry in {:.0} and 1 byte in {:.0}",
            held as f64 / lake.handed as f64,
            held_bytes as f64 / spent.received as f64
        );
        println!("  the store looked through {} bytes to answer", spent.looked);
        println!("  {seen:?}");
        println!("  the same faults as reading all of it: {same}; took {took:?}, the store's own looking included");
        println!("  faults were thrown {thrown} times, as reading all of it counts them");
    }
}

#[test]
fn a_traceback_seen_again_is_known_by_the_line_it_ends_with() {
    let mut dice = Dice(11);
    let mut lines = Vec::new();
    // A worker that fails over and over, in two ways, and is stopped by hand now and then:
    // that traceback ends with a line that holds none of the words.
    let stopped = "Traceback (most recent call last):\n  File \"/app/worker.py\", line 9, in run\n    time.sleep(5)\nKeyboardInterrupt";
    for turn in 0..1500 {
        let trace = match turn % 50 {
            7 => stopped,
            turn if turn % 3 == 0 => RAISED,
            _ => PYTHON,
        };
        lines.extend(trace.lines().map(String::from));
        for _ in 0..dice.roll(4) {
            lines.push(PLAIN[dice.roll(PLAIN.len())].to_string());
        }
    }
    lines.push("INFO carried on".into());
    let all = told(faults(&lines.join("\n")));
    assert_eq!(
        all.iter().map(|fault| (fault.0.as_str(), fault.4)).collect::<Vec<_>>(),
        [("KeyError", 960), ("KeyboardInterrupt", 30), ("ValueError", 510)]
    );
    for broad in [false, true] {
        let mut lake = Memory::new().with(Budget { heads: 100_000, bodies: 6, lines: 300 });
        if broad {
            lake = lake.broad();
        }
        let end = print(&mut lake, &mut Dice(11), "worker", "pod/worker", &lines, START);
        let mut narrow = Narrow::new(lake, Window::Between(START, end + SECOND)).lagging(0);
        settle(&mut narrow, end + 2 * SECOND);
        assert_eq!(told(narrow.faults("pod/worker")), all, "broad: {broad}");
        let (seen, lake) = (narrow.seen(), narrow.lake());
        // The two that end with a word are read once and then counted by how they end; the
        // one that does not has to be read every time, and is, and is never taken for another.
        assert!(seen.signed >= 1400, "{seen:?}");
        assert!(lake.bodies < 80, "the lines after a head were read {} times", lake.bodies);
    }
}

#[test]
fn heads_that_wait_for_one_of_their_kind_to_be_read_are_counted_when_it_is() {
    // Sixty pods, three faults in each, each fault many times: far more kinds than one round
    // may read on from. No head may be given up for that.
    let mut dice = Dice(41);
    let mut lake = Memory::new().with(Budget { heads: 100_000, bodies: 5, lines: 300 });
    let mut whole = Vec::new();
    let mut end = START;
    for pod in 0..60 {
        let lines = log(&mut dice, 1500, &[JAVA, OTHER, NODE], 20);
        end = end.max(print(&mut lake, &mut dice, &format!("s{pod}"), &format!("pod/{pod}"), &lines, START));
        whole.push(told(faults(&lines.join("\n"))));
    }
    let mut narrow = Narrow::new(lake, Window::Between(START, end + SECOND)).lagging(0);
    let first = narrow.round(end + 2 * SECOND).unwrap();
    assert!(first.failed.is_none() && !narrow.settled());
    assert_eq!(narrow.lake().bodies, 5, "one round reads on from five heads");
    let seen = narrow.seen();
    assert!(seen.signed > 50 && seen.unread == 0, "what those five taught is counted at once: {seen:?}");
    settle(&mut narrow, end + 2 * SECOND);
    for (pod, all) in whole.iter().enumerate() {
        assert_eq!(&told(narrow.faults(&format!("pod/{pod}"))), all, "pod {pod}");
    }
    assert_eq!(narrow.seen().unread, 0);
}

/// A lake that answers as the one in memory does, but for what a test has it answer otherwise.
struct Odd {
    lake: Memory,
    /// The next asking for heads gives nothing, and says that there is more.
    nowhere: bool,
    /// The next count is said not to be all there is.
    partly: bool,
    /// What a stream printed is given without the line it was asked from.
    headless: bool,
}

impl Odd {
    fn of(lake: Memory) -> Odd {
        Odd { lake, nowhere: false, partly: false, headless: false }
    }
}

impl Lake for Odd {
    fn name(&self) -> String {
        self.lake.name()
    }

    fn count(&mut self, slice: Slice, step: Nanos) -> Result<Option<Counted>, String> {
        let partly = std::mem::take(&mut self.partly);
        Ok(self.lake.count(slice, step)?.map(|counted| Counted { whole: counted.whole && !partly, ..counted }))
    }

    fn heads(&mut self, slice: Slice, most: usize, newest: bool) -> Result<Heads, String> {
        let heads = self.lake.heads(slice, most, newest)?;
        Ok(if std::mem::take(&mut self.nowhere) {
            Heads { heads: Vec::new(), more: true, between: None }
        } else {
            heads
        })
    }

    fn bodies(&mut self, of: &[Head], most: usize, until: Nanos) -> Vec<Result<Body, String>> {
        let mut bodies = self.lake.bodies(of, most, until);
        if self.headless {
            for (head, body) in of.iter().zip(&mut bodies) {
                if let Ok(body) = body {
                    body.entries.retain(|entry| entry.text != head.text);
                }
            }
        }
        bodies
    }

    fn budget(&self) -> Budget {
        self.lake.budget()
    }

    fn spent(&self) -> Spent {
        self.lake.spent()
    }
}

#[test]
fn a_line_printed_twice_in_one_moment_is_two_lines() {
    // A store that keeps time to the millisecond, and a program that throws the same thing
    // twice within one: the same lines stand twice in one moment of one stream.
    for uncounted in [false, true] {
        let mut lake = if uncounted { Memory::new().uncounted() } else { Memory::new() };
        let mut lines = Vec::new();
        for round in 0..20 {
            for _ in 0..2 {
                for line in OTHER.lines().chain(["INFO carried on"]) {
                    lake.print("cart", "pod/cart", START + (round + 1) * SECOND, line);
                    lines.push(line.to_string());
                }
            }
        }
        let mut narrow = Narrow::new(lake, Window::Between(START, START + 60 * SECOND)).lagging(0);
        let mut tally = None;
        for _ in 0..50 {
            tally = narrow.round(START + 120 * SECOND).unwrap().tally.or(tally);
        }
        let all = told(faults(&lines.join("\n")));
        assert_eq!(all[0].4, 40);
        assert_eq!(told(narrow.faults("pod/cart")), all, "forty, as reading all of it gives");
        let tally = tally.unwrap();
        let counted: u32 = tally.of.iter().find(|(key, _)| key == "pod/cart").unwrap().1.iter().sum();
        assert_eq!((counted, tally.whole), (40, true), "and forty lines that announce, whoever counts");
    }
}

#[test]
fn what_was_given_up_is_said_and_is_no_longer_said_when_it_has_left_the_stretch() {
    for uncounted in [false, true] {
        let mut lake = if uncounted { Memory::new().uncounted() } else { Memory::new() };
        for (line, text) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
            lake.print("cart", "pod/cart", START + SECOND + line as Nanos * MILLI, text);
        }
        // A store that says there is more, and gives nothing to go on from.
        let mut narrow = Narrow::new(Odd::of(lake), Window::Last(60 * SECOND)).lagging(0);
        narrow.lake_mut().nowhere = true;
        let tally = narrow.round(START + 10 * SECOND).unwrap().tally.unwrap();
        assert!(tally.note.ends_with(", some not read"), "{}", tally.note);
        assert_eq!(tally.whole, !uncounted, "a store that counted has counted all the same");
        // While the moment it was given up at is in the stretch, it stays said.
        let tally = narrow.round(START + 30 * SECOND).unwrap().tally.unwrap();
        assert!(tally.note.ends_with(", some not read"), "{}", tally.note);
        // The stretch moves on past it: all that is in it now was read.
        let tally = narrow.round(START + 100 * SECOND).unwrap().tally.unwrap();
        assert!(!tally.note.contains("not read") && tally.whole, "{}", tally.note);
    }
    // The same of a count that was not all there is.
    let mut lake = Memory::new();
    lake.print("cart", "pod/cart", START + SECOND, "java.lang.IllegalStateException: boom");
    let mut narrow = Narrow::new(Odd::of(lake), Window::Last(60 * SECOND)).lagging(0);
    narrow.lake_mut().partly = true;
    let tally = narrow.round(START + 10 * SECOND).unwrap().tally.unwrap();
    assert!(!tally.whole && tally.note.starts_with("at least 1 "), "{}", tally.note);
    let tally = narrow.round(START + 100 * SECOND).unwrap().tally.unwrap();
    assert!(tally.whole && tally.note.starts_with("0 in the store"), "{}", tally.note);
}

#[test]
fn a_head_that_is_not_among_what_its_stream_gave_is_said_not_to_be_read() {
    let mut lake = Memory::new();
    for (line, text) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        lake.print("cart", "pod/cart", START + SECOND + line as Nanos * MILLI, text);
    }
    let mut narrow = Narrow::new(Odd::of(lake), Window::Between(START, START + 60 * SECOND)).lagging(0);
    narrow.lake_mut().headless = true;
    let mut tally = None;
    for _ in 0..5 {
        tally = narrow.round(START + 120 * SECOND).unwrap().tally.or(tally);
    }
    let seen = narrow.seen();
    assert_eq!((seen.unread, seen.faults), (1, 0), "{seen:?}");
    let note = tally.unwrap().note;
    assert!(note.ends_with(", some not read"), "{note}");
}

#[test]
fn a_beginning_that_nothing_came_of_does_not_name_the_fault_after_it() {
    // A line that begins a traceback and is followed by none; then a fault, and under it at
    // once another. Read from the first line, the fault is not the traceback's, and the line
    // that ended it is not the end of a traceback: it announces a fault of its own.
    let once = [
        "Traceback (most recent call last):",
        "INFO nothing came of it",
        "java.lang.IllegalStateException: no connection to the store",
        "\tat com.shop.cart.CartService.reserve(CartService.java:88)",
        "\tat com.shop.cart.CartController.add(CartController.java:41)",
        "java.lang.IllegalArgumentException: no such item 5521",
        "\tat com.shop.cart.Items.find(Items.java:23)",
        "INFO carried on",
    ];
    let mut lake = Memory::new();
    let mut lines: Vec<String> = Vec::new();
    for text in once {
        lake.print("cart", "pod/cart", START + SECOND + lines.len() as Nanos * MILLI, text);
        lines.push(text.to_string());
    }
    let mut narrow = Narrow::new(lake, Window::Last(3600 * SECOND)).lagging(0);
    settle(&mut narrow, START + 10 * SECOND);
    assert_eq!(told(narrow.faults("pod/cart")), told(faults(&lines.join("\n"))), "each once");
    // The second fault again, later: it is still known for a fault.
    for round in 1..=3 {
        for text in &once[5..] {
            let at = START + round * 20 * SECOND + lines.len() as Nanos * MILLI;
            narrow.lake_mut().print("cart", "pod/cart", at, text);
            lines.push(text.to_string());
        }
        settle(&mut narrow, START + (round * 20 + 10) * SECOND);
    }
    let all = told(faults(&lines.join("\n")));
    assert_eq!(all.iter().map(|fault| fault.4).collect::<Vec<_>>(), [4, 1]);
    assert_eq!(told(narrow.faults("pod/cart")), all);
}

#[test]
fn a_fault_cut_off_where_a_reading_ends_is_left_for_its_own_head() {
    // A fault of eleven lines, and under it at once another with a cause. As many lines as
    // may be read after a head end in the middle of the second.
    let first = [
        "java.lang.IllegalStateException: no connection to the store",
        "\tat com.shop.cart.CartService.reserve(CartService.java:88)",
        "\tat com.shop.cart.CartController.add(CartController.java:41)",
        "\tat com.shop.web.Filters.auth(Filters.java:19)",
        "\tat com.shop.web.Filters.trace(Filters.java:33)",
        "\tat com.shop.web.Server.handle(Server.java:71)",
        "\tat com.shop.web.Server.accept(Server.java:52)",
        "\tat com.shop.web.Server.run(Server.java:40)",
        "Caused by: java.sql.SQLTransientConnectionException: pool timed out after 30000ms",
        "\tat com.zaxxer.hikari.pool.HikariPool.getConnection(HikariPool.java:197)",
        "\t... 12 more",
    ];
    let second = [
        "java.lang.IllegalArgumentException: no such item 5521",
        "\tat com.shop.cart.Items.find(Items.java:23)",
        "\tat com.shop.cart.CartController.add(CartController.java:39)",
        "\tat com.shop.web.Server.handle(Server.java:71)",
        "Caused by: java.io.IOException: no space left on the device",
        "\tat java.io.FileOutputStream.write(FileOutputStream.java:1)",
        "INFO carried on",
    ];
    let lines: Vec<String> = first.iter().chain(&second).map(|line| line.to_string()).collect();
    let all = told(faults(&lines.join("\n")));
    assert_eq!(all[0].2, 3, "the second has three calls, and a cause: {all:?}");
    assert!(all[0].3.is_some());
    // Followed as it is printed, with room for two heads a round: the first fault's head and
    // its cause come, and the second fault's head is left for a later round.
    let lake = Memory::new().with(Budget { heads: 2, bodies: 4, lines: 13 });
    let mut narrow = Narrow::new(lake, Window::Last(3600 * SECOND)).lagging(0);
    narrow.round(START).unwrap();
    for (place, line) in lines.iter().enumerate() {
        narrow.lake_mut().print("cart", "pod/cart", START + SECOND + place as Nanos * MILLI, line);
    }
    let round = narrow.round(START + 10 * SECOND).unwrap();
    assert!(round.failed.is_none() && !narrow.settled());
    assert_eq!(narrow.faults("pod/cart").len(), 1, "the first fault, and not half of the second");
    settle(&mut narrow, START + 10 * SECOND);
    assert_eq!(told(narrow.faults("pod/cart")), all, "the second is read from its own head, whole");
}

/// Prints a line to the one stream of a lake that is being followed, a millisecond after the
/// one before, and keeps it for the reading of all of it.
fn say(narrow: &mut Narrow<Memory>, at: &mut Nanos, lines: &mut Vec<String>, text: &str) {
    *at += MILLI;
    narrow.lake_mut().print("cart", "pod/cart", *at, text);
    lines.push(text.to_string());
}

/// What is compared of faults where one is counted many times and each time says another
/// number: what was thrown, how many calls it has, and how many times it was seen.
fn kinds(found: Vec<Fault>) -> Vec<(String, usize, u32)> {
    told(found).into_iter().map(|fault| (fault.0, fault.2, fault.4)).collect()
}

#[test]
fn what_was_dealt_with_is_not_forgotten_while_it_may_be_read_again() {
    // One body a round. A fault whose head has to wait, round after round, behind newer ones
    // of other kinds; and after it in its stream thousands of one fault, counted by their
    // sign meanwhile. When its turn comes, the lines after it hold faults that were counted.
    let lake = Memory::new().with(Budget { heads: 5000, bodies: 1, lines: 300 });
    let mut narrow = Narrow::new(lake, Window::Last(3600 * SECOND)).lagging(0);
    let (mut lines, mut at): (Vec<String>, Nanos) = (Vec::new(), START);
    // The fault that is thrown in thousands is three lines long: the eight lines that are
    // read after the head that waited hold one of them whole.
    let stock = |narrow: &mut Narrow<Memory>, at: &mut Nanos, lines: &mut Vec<String>| {
        for _ in 0..1500 {
            let item = lines.len();
            say(narrow, at, lines, &format!("java.lang.IllegalStateException: no stock for item {item}"));
            say(narrow, at, lines, "\tat com.shop.cart.CartService.reserve(CartService.java:88)");
            say(narrow, at, lines, "INFO carried on");
        }
    };
    for text in NODE.lines().chain(["done"]) {
        say(&mut narrow, &mut at, &mut lines, text);
    }
    stock(&mut narrow, &mut at, &mut lines);
    for text in GO.lines().chain(["done"]) {
        say(&mut narrow, &mut at, &mut lines, text);
    }
    // The newest is read on from first: the panic, then one of the many.
    at += SECOND;
    narrow.round(at).unwrap();
    narrow.round(at).unwrap();
    assert_eq!(narrow.seen().waiting, 1, "the oldest still waits");
    // Three rounds, each with fifteen hundred more of the many and one of a new kind.
    for kind in ["Timeout", "Refused", "Closed"] {
        stock(&mut narrow, &mut at, &mut lines);
        say(&mut narrow, &mut at, &mut lines, &format!("com.shop.net.{kind}Exception: upstream"));
        let call = format!("\tat com.shop.net.Client.{}(Client.java:12)", kind.to_lowercase());
        say(&mut narrow, &mut at, &mut lines, &call);
        say(&mut narrow, &mut at, &mut lines, "INFO carried on");
        at += SECOND;
        narrow.round(at).unwrap();
        assert_eq!(narrow.seen().waiting, 1, "the oldest still waits, behind the {kind}");
    }
    settle(&mut narrow, at);
    let all = kinds(faults(&lines.join("\n")));
    assert_eq!(all.iter().find(|fault| fault.0 == "java.lang.IllegalStateException").unwrap().2, 6000);
    assert_eq!(kinds(narrow.faults("pod/cart")), all, "none of the many is counted twice");
}

#[test]
fn a_head_whose_calls_come_after_more_set_in_lines_than_are_first_read_is_read_further() {
    // What was thrown says more over further lines, set in, before its calls begin.
    let mut lines: Vec<String> = vec!["org.postgresql.util.PSQLException: the statement failed".into()];
    lines.extend((1..=9).map(|line| format!("  Detail: line {line} of what the database said")));
    lines.push("\tat org.postgresql.core.QueryExecutor.execute(QueryExecutor.java:310)".into());
    lines.push("\tat com.shop.ledger.Entries.post(Entries.java:57)".into());
    lines.push("INFO carried on".into());
    let all = told(faults(&lines.join("\n")));
    assert_eq!((all.len(), all[0].2), (1, 2), "a fault with two calls: {all:?}");
    let mut lake = Memory::new();
    for (place, line) in lines.iter().enumerate() {
        lake.print("ledger", "pod/ledger", START + SECOND + place as Nanos * MILLI, line);
    }
    let mut narrow = Narrow::new(lake, Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    assert_eq!(told(narrow.faults("pod/ledger")), all);
    assert_eq!(narrow.lake().bodies, 2, "eight lines said too little; the next reading was enough");
}

#[test]
fn a_line_that_announced_nothing_is_looked_at_again_though_it_had_to_wait_for_it() {
    // A line that announces, and nothing under it: sixty-three times. The sixty-fourth time
    // calls stand under it. One body a round, and a newer head of another kind goes first.
    let lake = Memory::new().with(Budget { heads: 1000, bodies: 1, lines: 300 });
    let mut narrow = Narrow::new(lake, Window::Last(3600 * SECOND)).lagging(0);
    let (mut lines, mut at): (Vec<String>, Nanos) = (Vec::new(), START);
    let slow = "java.util.concurrent.TimeoutException: the cache was slow";
    say(&mut narrow, &mut at, &mut lines, slow);
    say(&mut narrow, &mut at, &mut lines, "INFO went on without it");
    at += SECOND;
    settle(&mut narrow, at);
    assert_eq!((narrow.lake().bodies, narrow.seen().nothing), (1, 0), "looked at once: it announced nothing");
    for _ in 0..62 {
        say(&mut narrow, &mut at, &mut lines, slow);
        say(&mut narrow, &mut at, &mut lines, "INFO went on without it");
    }
    at += SECOND;
    settle(&mut narrow, at);
    assert_eq!((narrow.lake().bodies, narrow.seen().nothing), (1, 62), "sixty-two times more, and not read");
    // The sixty-fourth, this time a fault; and after it another kind of fault, newer.
    say(&mut narrow, &mut at, &mut lines, slow);
    say(&mut narrow, &mut at, &mut lines, "\tat com.shop.cache.Client.get(Client.java:77)");
    say(&mut narrow, &mut at, &mut lines, "INFO carried on");
    for text in OTHER.lines().chain(["INFO carried on"]) {
        say(&mut narrow, &mut at, &mut lines, text);
    }
    at += SECOND;
    let round = narrow.round(at).unwrap();
    assert!(round.failed.is_none());
    assert_eq!((narrow.lake().bodies, narrow.seen().waiting), (2, 1), "the newer was read; the other waits");
    settle(&mut narrow, at);
    let all = told(faults(&lines.join("\n")));
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(told(narrow.faults("pod/cart")), all, "it was looked at when its turn came");
}

#[test]
fn a_head_read_back_late_is_not_read_on_into_what_newer_askings_counted() {
    // A round brings more heads than it may: the oldest thousand come, the rest is left to
    // be read back. Seven rounds follow that are each too full for that, and in them
    // thousands of one fault are counted by their sign, more than are remembered. Then the
    // rest is read back. The last head in it is of a new kind, and the lines after it are
    // faults of the rounds between, long counted and long forgotten.
    let lake = Memory::new().with(Budget { heads: 1000, bodies: 4, lines: 300 });
    let mut narrow = Narrow::new(lake, Window::Last(3600 * SECOND)).lagging(0);
    let (mut lines, mut at): (Vec<String>, Nanos) = (Vec::new(), START);
    let stock = |narrow: &mut Narrow<Memory>, at: &mut Nanos, lines: &mut Vec<String>, many: usize| {
        for _ in 0..many {
            let item = lines.len();
            say(narrow, at, lines, &format!("java.lang.IllegalStateException: no stock for item {item}"));
            say(narrow, at, lines, "\tat com.shop.cart.CartService.reserve(CartService.java:88)");
            say(narrow, at, lines, "INFO carried on");
        }
    };
    narrow.round(at).unwrap();
    stock(&mut narrow, &mut at, &mut lines, 1500);
    say(&mut narrow, &mut at, &mut lines, "com.shop.net.ClosedException: upstream");
    say(&mut narrow, &mut at, &mut lines, "\tat com.shop.net.Client.closed(Client.java:12)");
    at = (at / SECOND + 2) * SECOND;
    narrow.round(at).unwrap();
    assert!(!narrow.settled(), "five hundred and one heads are left to be read back");
    for _ in 0..7 {
        stock(&mut narrow, &mut at, &mut lines, 900);
        at = (at / SECOND + 2) * SECOND;
        narrow.round(at).unwrap();
        assert!(!narrow.settled(), "a round that brought nine hundred has no room to read back");
    }
    let before = kinds(narrow.faults("pod/cart"));
    assert_eq!(before.len(), 1, "the new kind is still among what is left: {before:?}");
    at += 2 * SECOND;
    settle(&mut narrow, at);
    let all = kinds(faults(&lines.join("\n")));
    assert_eq!(all.iter().map(|fault| fault.2).collect::<Vec<_>>(), [1, 7800]);
    assert_eq!(kinds(narrow.faults("pod/cart")), all, "each once: what came later was counted when it came");
}

#[test]
fn a_page_that_ends_in_the_middle_of_a_moment_does_not_take_one_traceback_for_another() {
    // A store that keeps time to the millisecond. Two tracebacks of different kinds are
    // printed within one moment, and a second later the second kind again. Four heads come
    // at a time: the newest four begin with the second traceback of the moment, its first
    // lines missing from the page.
    let mut lake = Memory::new().with(Budget { heads: 4, bodies: 4, lines: 300 });
    let mut lines: Vec<String> = Vec::new();
    for line in PYTHON.lines().chain(RAISED.lines()) {
        lake.print("ledger", "pod/ledger", START + SECOND, line);
        lines.push(line.to_string());
    }
    for (place, line) in RAISED.lines().chain(["INFO carried on"]).enumerate() {
        lake.print("ledger", "pod/ledger", START + 2 * SECOND + place as Nanos * MILLI, line);
        lines.push(line.to_string());
    }
    let all = told(faults(&lines.join("\n")));
    assert_eq!(
        all.iter().map(|fault| (fault.0.as_str(), fault.4)).collect::<Vec<_>>(),
        [("KeyError", 1), ("ValueError", 2)]
    );
    let mut narrow = Narrow::new(lake, Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    assert_eq!(told(narrow.faults("pod/ledger")), all);
}

#[test]
fn a_line_that_a_reading_met_before_it_came_is_counted_when_it_comes() {
    // A store that cannot count, and two heads to a round. The second head's fault has a
    // cause, which is a line the store gives too: the reading of the fault meets it before
    // any asking has brought it.
    let lake = Memory::new().uncounted().with(Budget { heads: 2, bodies: 4, lines: 300 });
    let mut narrow = Narrow::new(lake, Window::Last(3600 * SECOND)).lagging(0);
    let (mut lines, mut at): (Vec<String>, Nanos) = (Vec::new(), START);
    narrow.round(at).unwrap();
    let printed = OTHER.lines().chain(["INFO carried on"]).chain(JAVA.lines().skip(1)).chain(["INFO carried on"]);
    for text in printed.chain(NODE.lines()).chain(["done"]) {
        say(&mut narrow, &mut at, &mut lines, text);
    }
    at = (at / SECOND + 2) * SECOND;
    let mut tally = None;
    for _ in 0..8 {
        tally = narrow.round(at).unwrap().tally.or(tally);
    }
    assert!(narrow.settled());
    assert_eq!(told(narrow.faults("pod/cart")), told(faults(&lines.join("\n"))));
    let tally = tally.unwrap();
    let counted: u32 = tally.of.iter().find(|(key, _)| key == "pod/cart").unwrap().1.iter().sum();
    assert_eq!((counted, tally.whole), (4, true), "four lines that announce or say a cause: {}", tally.note);
    assert_eq!(narrow.seen().heads, 4);
}

#[test]
fn a_head_that_is_the_last_of_as_many_lines_as_may_be_read_is_said_not_to_be_read() {
    // Eight lines may be read after a head, and its moment holds seven before it.
    let mut lake = Memory::new().with(Budget { heads: 100, bodies: 4, lines: 8 });
    for _ in 0..7 {
        lake.print("cart", "pod/cart", START + SECOND, "INFO handled a request");
    }
    for line in OTHER.lines().chain(["INFO carried on"]) {
        lake.print("cart", "pod/cart", START + SECOND, line);
    }
    let mut narrow = Narrow::new(lake, Window::Between(START, START + 60 * SECOND)).lagging(0);
    let mut tally = None;
    for _ in 0..4 {
        tally = narrow.round(START + 120 * SECOND).unwrap().tally.or(tally);
    }
    let seen = narrow.seen();
    assert_eq!((seen.unread, seen.faults), (1, 0), "{seen:?}");
    assert!(tally.unwrap().note.ends_with(", some not read"));
}

#[test]
fn a_reading_is_carried_on_for_the_heads_own_fault_and_not_for_the_one_after_it() {
    // A fault that is known by its sign, a hundred times and with nothing between, under a
    // fault that is new. Eight lines from the new one end in the middle of a known one: that
    // one has a head of its own, and is not what the reading is for.
    let mut narrow = Narrow::new(Memory::new(), Window::Last(3600 * SECOND)).lagging(0);
    let (mut lines, mut at): (Vec<String>, Nanos) = (Vec::new(), START);
    let stock = |narrow: &mut Narrow<Memory>, at: &mut Nanos, lines: &mut Vec<String>| {
        let item = lines.len();
        say(narrow, at, lines, &format!("java.lang.IllegalStateException: no stock for item {item}"));
        say(narrow, at, lines, "\tat com.shop.cart.CartService.reserve(CartService.java:88)");
        say(narrow, at, lines, "\tat com.shop.cart.CartController.add(CartController.java:41)");
        say(narrow, at, lines, "\tat com.shop.web.Server.handle(Server.java:71)");
    };
    stock(&mut narrow, &mut at, &mut lines);
    say(&mut narrow, &mut at, &mut lines, "INFO carried on");
    at += SECOND;
    settle(&mut narrow, at);
    let (bodies, handed) = (narrow.lake().bodies, narrow.lake().handed);
    for text in OTHER.lines() {
        say(&mut narrow, &mut at, &mut lines, text);
    }
    for _ in 0..100 {
        stock(&mut narrow, &mut at, &mut lines);
    }
    say(&mut narrow, &mut at, &mut lines, "INFO carried on");
    at += SECOND;
    settle(&mut narrow, at);
    assert_eq!(kinds(narrow.faults("pod/cart")), kinds(faults(&lines.join("\n"))), "one, and a hundred and one");
    let lake = narrow.lake();
    assert_eq!(lake.bodies - bodies, 1, "the new fault was read on from, once");
    assert_eq!(lake.handed - handed, 101 + 8, "a hundred and one heads, and eight lines after the new one");
}

#[test]
fn a_moment_that_fits_a_page_is_not_given_up_because_a_round_had_little_room() {
    // Four heads to a page. One moment holds four heads, two tracebacks; a second later
    // there is one more. The newest four are that one and three of the moment: those three
    // are set aside, and what is left is asked for at once. Asked for with the room the
    // round has left, the moment would not fit, and would be taken to hold more than a page.
    let mut lake = Memory::new().with(Budget { heads: 4, bodies: 4, lines: 300 });
    let mut lines: Vec<String> = Vec::new();
    for line in PYTHON.lines().chain(RAISED.lines()) {
        lake.print("ledger", "pod/ledger", START + SECOND, line);
        lines.push(line.to_string());
    }
    for (place, line) in OTHER.lines().chain(["INFO carried on"]).enumerate() {
        lake.print("ledger", "pod/ledger", START + 2 * SECOND + place as Nanos * MILLI, line);
        lines.push(line.to_string());
    }
    let mut narrow = Narrow::new(lake, Window::Between(START, START + 60 * SECOND)).lagging(0);
    let mut tally = None;
    for _ in 0..6 {
        tally = narrow.round(START + 120 * SECOND).unwrap().tally.or(tally);
    }
    assert!(narrow.settled());
    assert_eq!(told(narrow.faults("pod/ledger")), told(faults(&lines.join("\n"))), "three faults, each once");
    let note = tally.unwrap().note;
    assert!(!note.contains("not read"), "{note}");
}

#[test]
fn a_page_of_what_is_left_that_ends_in_the_middle_of_a_moment_is_asked_for_again_too() {
    // Four heads to a page. In one moment two tracebacks of different kinds; after it two
    // faults of another kind, then the second kind of traceback once more, then a fault.
    // The first page ends before the two; the page of what is left holds them and the
    // second traceback of the moment, the moment's first lines missing from it.
    let mut lake = Memory::new().with(Budget { heads: 4, bodies: 4, lines: 300 });
    let mut lines: Vec<String> = Vec::new();
    let mut at = START + SECOND;
    for line in PYTHON.lines().chain(RAISED.lines()) {
        lake.print("ledger", "pod/ledger", at, line);
        lines.push(line.to_string());
    }
    for trace in [OTHER, OTHER, RAISED, OTHER] {
        at += SECOND;
        for (place, line) in trace.lines().chain(["INFO carried on"]).enumerate() {
            lake.print("ledger", "pod/ledger", at + place as Nanos * MILLI, line);
            lines.push(line.to_string());
        }
    }
    let all = told(faults(&lines.join("\n")));
    let counts: Vec<(&str, u32)> = all.iter().map(|fault| (fault.0.as_str(), fault.4)).collect();
    assert_eq!(counts, [("KeyError", 1), ("ValueError", 2), ("java.lang.IllegalArgumentException", 3)]);
    let mut narrow = Narrow::new(lake, Window::Between(START, START + 60 * SECOND)).lagging(0);
    settle(&mut narrow, START + 120 * SECOND);
    assert_eq!(told(narrow.faults("pod/ledger")), all);
}

#[test]
fn a_fault_still_open_where_as_many_lines_as_may_be_read_end_is_said_not_to_be_read() {
    // Eight lines may be read after a head. Four lines stand before a panic in its moment:
    // the eight end after the line that names the goroutine, before any call. Nothing can
    // be made of that, and nothing is concluded from it.
    let lake = Memory::new().with(Budget { heads: 100, bodies: 4, lines: 8 });
    let mut narrow = Narrow::new(lake, Window::Last(3600 * SECOND)).lagging(0);
    for _ in 0..4 {
        narrow.lake_mut().print("gateway", "pod/gateway", START + SECOND, "INFO handled a request");
    }
    for line in GO.lines().chain(["done"]) {
        narrow.lake_mut().print("gateway", "pod/gateway", START + SECOND, line);
    }
    let mut tally = None;
    for _ in 0..4 {
        tally = narrow.round(START + 10 * SECOND).unwrap().tally.or(tally);
    }
    let seen = narrow.seen();
    assert_eq!((seen.unread, seen.faults), (1, 0), "{seen:?}");
    assert!(tally.unwrap().note.ends_with(", some not read"));
    // The same panic later, with nothing before it in its moment: its line was not learnt
    // to announce nothing, so it is read on from, and is a fault.
    for line in GO.lines().chain(["done"]) {
        narrow.lake_mut().print("gateway", "pod/gateway", START + 20 * SECOND, line);
    }
    settle(&mut narrow, START + 30 * SECOND);
    let found = narrow.faults("pod/gateway");
    assert_eq!(found.iter().map(|fault| (fault.kind.as_str(), fault.times)).collect::<Vec<_>>(), [("panic", 1)]);
}

#[test]
fn a_head_that_waited_and_was_met_by_a_reading_is_counted_once_when_it_comes_again() {
    // A store that cannot count, two heads to a round. A traceback and after it a fault:
    // the traceback's two ends come first, and its last line waits while its first is read
    // on from, which meets it. Then what is left is asked for from that line on.
    let lake = Memory::new().uncounted().with(Budget { heads: 2, bodies: 4, lines: 300 });
    let mut narrow = Narrow::new(lake, Window::Last(3600 * SECOND)).lagging(0);
    let (mut lines, mut at): (Vec<String>, Nanos) = (Vec::new(), START);
    narrow.round(at).unwrap();
    for text in PYTHON.lines().chain(["INFO carried on"]).chain(OTHER.lines()).chain(["INFO carried on"]) {
        say(&mut narrow, &mut at, &mut lines, text);
    }
    at = (at / SECOND + 2) * SECOND;
    let mut tally = None;
    for _ in 0..6 {
        tally = narrow.round(at).unwrap().tally.or(tally);
    }
    assert!(narrow.settled());
    assert_eq!(told(narrow.faults("pod/cart")), told(faults(&lines.join("\n"))));
    let tally = tally.unwrap();
    let counted: u32 = tally.of.iter().find(|(key, _)| key == "pod/cart").unwrap().1.iter().sum();
    assert_eq!((counted, tally.whole, narrow.seen().heads), (3, true, 3), "three lines came, each counted once");
}

#[test]
fn no_stretch_begins_before_1970() {
    // As long a stretch as lies between 1970 and now, moving on: its beginning is 1970, and
    // not the ten seconds before it that a store is given to receive a line in.
    let now = START + 5 * SECOND;
    assert_eq!(Window::Last(now).bounds(now, 10 * SECOND).from, 0);
    assert_eq!(Window::Between(-3 * SECOND, START).bounds(now, 0).from, 0);
}
