use diorama_lake::{Budget, Lake, MILLI, Memory, Nanos, Narrow, SECOND, Window};
use diorama_model::{Delta, Entity, FAULT, Fault, World, fault_kinds, faults};

const JAVA: &str = "12:00:02 ERROR c.s.cart.CartController - request failed
java.lang.IllegalStateException: no connection to the store
\tat com.shop.cart.CartService.reserve(CartService.java:88)
\tat com.shop.cart.CartController.add(CartController.java:41)
\tat org.springframework.web.servlet.FrameworkServlet.service(FrameworkServlet.java:885)
Caused by: java.sql.SQLTransientConnectionException: pool timed out after 30000ms
\tat com.zaxxer.hikari.pool.HikariPool.getConnection(HikariPool.java:197)
\t... 12 more";

const OTHER: &str = "java.lang.IllegalArgumentException: no such item 5521
\tat com.shop.cart.Items.find(Items.java:23)
\tat com.shop.cart.CartController.add(CartController.java:39)";

const PYTHON: &str = "Traceback (most recent call last):
  File \"/app/ledger/api.py\", line 52, in post_entry
    balance = accounts[entry.account]
  File \"/app/ledger/store.py\", line 17, in __getitem__
    return self.rows[key]
KeyError: 'acc-991'";

const RAISED: &str = "Traceback (most recent call last):
  File \"/app/ledger/api.py\", line 71, in close
    raise ValueError(\"the books do not balance\")
ValueError: the books do not balance";

const GO: &str = "panic: runtime error: invalid memory address or nil pointer dereference
[signal SIGSEGV: segmentation violation code=0x1 addr=0x18 pc=0x4a2f1d]

goroutine 34 [running]:
panic({0x6f1a20, 0x9c2a10})
\t/usr/local/go/src/runtime/panic.go:884 +0x213
main.(*Gateway).route(0x0, {0x7ffd1c2e, 0x9})
\t/src/cmd/gateway/route.go:42 +0x1d
main.main()
\t/src/cmd/gateway/main.go:17 +0x25
exit status 2";

const NODE: &str = "TypeError: Cannot read properties of undefined (reading 'id')
    at getUser (/app/src/users.js:14:22)
    at /app/src/server.js:40:5
    at Layer.handle [as handle_request] (/app/node_modules/express/lib/router/layer.js:95:5)";

/// Lines that are no fault.
const PLAIN: [&str; 6] = [
    "INFO handled request path=/v1/items status=200 took=12ms",
    "GET /healthz 200 1ms",
    "DEBUG cache hit key=item-4411",
    "INFO posted entry=17",
    "handled request path=/v1/cart status=201 took=31ms",
    "",
];

/// Lines that hold a word that announces a fault, and announce nothing.
const WORDED: [&str; 3] = [
    "WARN retrying: Error talking to the cache, attempt #",
    "INFO no Exception was raised by nightly check #",
    "    Error: indented, and so no line that announces (#)",
];

/// A number after another, the same every time: what is random here is so only in looks.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % below
    }
}

const START: Nanos = 1_798_545_600 * SECOND;

/// A log of ordinary lines with faults among them, as lines. One line in sixty-four holds a
/// word that announces and is no fault.
fn log(dice: &mut Dice, lines: usize, traces: &[&str], every: usize) -> Vec<String> {
    let mut out = Vec::new();
    while out.len() < lines {
        if dice.roll(every) == 0 {
            out.extend(traces[dice.roll(traces.len())].lines().map(String::from));
            // A line at the margin after it: no log ends on a fault for long.
            out.push("INFO carried on".into());
        } else if dice.roll(64) == 0 {
            out.push(WORDED[dice.roll(WORDED.len())].replace('#', &dice.roll(1000).to_string()));
        } else {
            out.push(PLAIN[dice.roll(PLAIN.len())].to_string());
        }
    }
    out
}

/// Prints lines to a stream of a lake, a few milliseconds apart, from a moment on.
fn print(lake: &mut Memory, dice: &mut Dice, stream: &str, key: &str, lines: &[String], from: Nanos) -> Nanos {
    let mut at = from;
    for line in lines {
        at += (1 + dice.roll(4)) as Nanos * MILLI;
        lake.print(stream, key, at, line);
    }
    at
}

/// What is known of a fault, to compare by: all but the order they were found in.
fn told(mut found: Vec<Fault>) -> Vec<(String, String, usize, Option<String>, u32)> {
    found.sort_by(|one, other| (&one.kind, &one.message).cmp(&(&other.kind, &other.message)));
    found.into_iter().map(|fault| (fault.kind, fault.message, fault.frames.len(), fault.cause, fault.times)).collect()
}

/// Rounds until nothing waits to be read on from.
fn settle<L: Lake>(narrow: &mut Narrow<L>, now: Nanos) -> Vec<Delta> {
    let mut deltas = Vec::new();
    for _ in 0..200 {
        deltas.extend(narrow.round(now).unwrap().deltas);
        if narrow.settled() {
            return deltas;
        }
    }
    panic!("it never settles");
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
    let of_fault = &tally.of.iter().find(|(key, _)| key == "pod/cart/fault-lake-0").unwrap().1;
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
    assert!(last.tally.unwrap().of.is_empty(), "and nothing is counted in the window any more");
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
    assert_eq!(tally.all().iter().sum::<u64>(), 3, "two heads of the pod, and the fault once");
    assert!(tally.whole && tally.note.starts_with("2 in the store"), "{}", tally.note);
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
        assert_eq!((seen.heads, found[0].times), (100, 100), "the newest hundred came, and are what is counted");
        assert!(!narrow.settled());
        let tally = round.tally.unwrap();
        assert!(tally.note.contains("reading back from 12:00:07"), "{}", tally.note);
        // A store that counts has counted all four hundred already; one that cannot has
        // counted what came, and says that there is at least that.
        let counted: u32 = tally.of.iter().find(|(key, _)| key == "pod/cart").unwrap().1.iter().sum();
        assert_eq!((counted, tally.whole), if uncounted { (100, false) } else { (400, true) });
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
