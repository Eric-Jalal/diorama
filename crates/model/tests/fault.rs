use diorama_model::{Delta, FAULT, FRAME, Fault, Reader, Status, World, announces, fault_kinds, faults, holds, sign};

const JAVA: &str = r#"12:00:01 INFO  c.s.cart.CartController - add item=991
12:00:02 ERROR c.s.cart.CartController - request failed
java.lang.IllegalStateException: no connection to the store
	at com.shop.cart.CartService.reserve(CartService.java:88)
	at com.shop.cart.CartController.add(CartController.java:41)
	at java.base/jdk.internal.reflect.DirectMethodHandleAccessor.invoke(DirectMethodHandleAccessor.java:103)
	at org.springframework.web.servlet.FrameworkServlet.service(FrameworkServlet.java:885)
Caused by: java.sql.SQLTransientConnectionException: pool timed out after 30000ms
	at com.zaxxer.hikari.pool.HikariPool.getConnection(HikariPool.java:197)
	... 12 more
12:00:03 INFO  c.s.cart.CartController - add item=992
"#;

const PYTHON: &str = r#"INFO ledger posted entry=17
Traceback (most recent call last):
  File "/app/ledger/api.py", line 52, in post_entry
    balance = accounts[entry.account]
  File "/app/ledger/store.py", line 17, in __getitem__
    return self.rows[key]
KeyError: 'acc-991'
INFO ledger posted entry=18
"#;

const GO: &str = "2026/12/29 12:00:01 serving on :8443\n\
panic: runtime error: invalid memory address or nil pointer dereference\n\
[signal SIGSEGV: segmentation violation code=0x1 addr=0x18 pc=0x4a2f1d]\n\
\n\
goroutine 34 [running]:\n\
panic({0x6f1a20, 0x9c2a10})\n\
\t/usr/local/go/src/runtime/panic.go:884 +0x213\n\
main.(*Gateway).route(0x0, {0x7ffd1c2e, 0x9})\n\
\t/src/cmd/gateway/route.go:42 +0x1d\n\
main.main()\n\
\t/src/cmd/gateway/main.go:17 +0x25\n\
exit status 2\n";

const NODE: &str = r#"listening on 8080
TypeError: Cannot read properties of undefined (reading 'id')
    at getUser (/app/src/users.js:14:22)
    at /app/src/server.js:40:5
    at Layer.handle [as handle_request] (/app/node_modules/express/lib/router/layer.js:95:5)
    at async Promise.all (index 0)
"#;

#[test]
fn a_java_exception_is_read_with_its_calls_and_its_cause() {
    let found = faults(JAVA);
    assert_eq!(found.len(), 1);
    let fault = &found[0];
    assert_eq!((fault.kind.as_str(), fault.name()), ("java.lang.IllegalStateException", "IllegalStateException"));
    assert_eq!(fault.message, "no connection to the store");
    assert_eq!(fault.cause.as_deref(), Some("java.sql.SQLTransientConnectionException: pool timed out after 30000ms"));
    let calls: Vec<(&str, &str, u32, bool)> =
        fault.frames.iter().map(|call| (call.function.as_str(), call.file.as_str(), call.line, call.own)).collect();
    assert_eq!(calls.len(), 4, "the calls under what caused it are not counted again");
    assert_eq!(
        calls[0],
        ("com.shop.cart.CartService.reserve", "CartService.java", 88, true),
        "the one that threw is first"
    );
    assert_eq!(calls[1], ("com.shop.cart.CartController.add", "CartController.java", 41, true));
    assert!(!calls[2].3 && !calls[3].3, "the runtime's and the framework's calls are not the program's own");
}

#[test]
fn a_python_traceback_is_turned_round_and_keeps_its_lines_of_code() {
    let found = faults(PYTHON);
    assert_eq!(found.len(), 1);
    let fault = &found[0];
    assert_eq!((fault.kind.as_str(), fault.message.as_str()), ("KeyError", "'acc-991'"));
    assert_eq!(fault.frames.len(), 2);
    let threw = &fault.frames[0];
    assert_eq!((threw.function.as_str(), threw.file.as_str(), threw.line), ("__getitem__", "/app/ledger/store.py", 17));
    assert_eq!(threw.code.as_deref(), Some("return self.rows[key]"), "Python prints the line: it is kept");
    assert_eq!(fault.frames[1].function, "post_entry", "the call that began it is last");
}

#[test]
fn a_go_panic_is_read_and_the_runtime_is_told_from_the_program() {
    let found = faults(GO);
    assert_eq!(found.len(), 1);
    let fault = &found[0];
    assert_eq!(fault.kind, "panic");
    assert!(fault.message.starts_with("runtime error: invalid memory address"));
    let calls: Vec<(&str, u32, bool)> =
        fault.frames.iter().map(|call| (call.function.as_str(), call.line, call.own)).collect();
    assert_eq!(calls, [("panic", 884, false), ("main.(*Gateway).route", 42, true), ("main.main", 17, true)]);
    let look = fault.at().unwrap();
    assert_eq!(
        (look.file.as_str(), look.line),
        ("/src/cmd/gateway/route.go", 42),
        "the place to look is the program's own"
    );
}

#[test]
fn a_node_error_is_read_with_calls_that_have_no_name() {
    let found = faults(NODE);
    assert_eq!(found.len(), 1);
    let fault = &found[0];
    assert_eq!(
        (fault.kind.as_str(), fault.message.as_str()),
        ("TypeError", "Cannot read properties of undefined (reading 'id')")
    );
    assert_eq!((fault.frames[0].function.as_str(), fault.frames[0].line), ("getUser", 14), "the line, not the column");
    assert_eq!(
        (fault.frames[1].function.as_str(), fault.frames[1].file.as_str(), fault.frames[1].line),
        ("", "/app/src/server.js", 40)
    );
    assert!(!fault.frames[2].own, "what is under node_modules is a library's");
    assert_eq!(fault.frames.len(), 4);
}

#[test]
fn a_fault_printed_again_is_counted_and_a_plain_log_has_none() {
    let twice = format!("{PYTHON}{PYTHON}{NODE}");
    let found = faults(&twice);
    assert_eq!(
        found.iter().map(|fault| (fault.name(), fault.times)).collect::<Vec<_>>(),
        [("KeyError", 2), ("TypeError", 1)]
    );
    assert!(faults("GET /healthz 200 1ms\nat the gate\n\nhandled request path=/v1/items status=200\n").is_empty());
    assert!(faults("").is_empty());
}

#[test]
fn a_fault_is_a_stack_in_the_world_with_the_call_that_threw_on_top() {
    let fault: Fault = faults(JAVA).remove(0);
    let mut world = World::new();
    world.apply_all(fault_kinds().map(Delta::Kind));
    world.apply(Delta::Put(diorama_model::Entity::new("pod", "thing")));
    world.apply_all(fault.deltas(
        "pod",
        "fault",
        Some("https://git.example.com/shop/cart/blob/3f2a91c/src/main/java/"),
    ));
    let thing = world.get("pod/fault").unwrap();
    assert_eq!((thing.kind.as_str(), thing.label(), thing.status), (FAULT, "IllegalStateException", Status::Error));
    assert_eq!(
        thing.attrs.get("at").map(String::as_str),
        Some("CartService.java:88 in com.shop.cart.CartService.reserve")
    );
    assert!(thing.attrs.get("caused by").is_some_and(|cause| cause.contains("SQLTransientConnectionException")));
    let calls: Vec<_> = world.children("pod/fault").collect();
    assert_eq!(calls.len(), 4);
    assert!(calls.iter().all(|call| call.kind == FRAME));
    let top = world.get("pod/fault/f03").unwrap();
    assert_eq!(
        (top.label(), top.status),
        ("com.shop.cart.CartService.reserve", Status::Error),
        "the last key is the throw"
    );
    assert!(top.attrs.get("source").is_some_and(|source| source.ends_with("/src/main/java/CartService.java#L88")));
    let foot = world.get("pod/fault/f00").unwrap();
    assert_eq!((foot.status, foot.attrs.get("code of").map(String::as_str)), (Status::Done, Some("a library")));
    assert!(!foot.attrs.contains_key("source"), "a library's call has no place in the program's tree");
    // Where a library threw, the nearest call of the program's own is the one to look at.
    let panic = faults(GO).remove(0);
    world.apply_all(panic.deltas("pod", "panic", None));
    let (threw, look) = (world.get("pod/panic/f02").unwrap(), world.get("pod/panic/f01").unwrap());
    assert_eq!((threw.status, look.status, look.label()), (Status::Error, Status::Warn, "main.(*Gateway).route"));
    world.apply(Delta::Remove { key: "pod/fault".into() });
    assert!(world.get("pod/fault/f03").is_none(), "a fault that is gone takes its calls with it");
}

/// The lines of a log from one of them on, as one text.
fn from(log: &str, line: usize) -> String {
    log.lines().skip(line).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_reading_that_begins_in_the_middle_of_a_fault_makes_nothing_of_what_is_left_of_it() {
    for log in [JAVA, PYTHON, GO, NODE] {
        let whole = faults(log);
        for line in 0..log.lines().count() {
            let found = faults(&from(log, line));
            assert!(
                found.is_empty() || found == whole,
                "from line {line} of\n{log}\nthe whole fault or none is read, not {found:?}"
            );
        }
    }
    // What a fault was caused by is not a fault of its own, even with calls under it.
    let cause = from(JAVA, 7);
    assert!(cause.starts_with("Caused by: ") && faults(&cause).is_empty());
}

#[test]
fn the_line_that_announces_a_fault_holds_one_of_the_words_and_the_fault_is_read_from_it() {
    for log in [JAVA, PYTHON, GO, NODE] {
        let whole = faults(log);
        let heads: Vec<usize> = log.lines().enumerate().filter(|(_, line)| announces(line)).map(|(at, _)| at).collect();
        assert!(!heads.is_empty(), "no line announces in\n{log}");
        let first = heads.iter().find(|&&at| faults(&from(log, at)) == whole);
        assert!(first.is_some(), "the fault is read from none of the lines that announce, in\n{log}");
        // Asked for those words alone, a store gives lines that are few beside the log.
        let held = log.lines().filter(|line| holds(line)).count();
        assert!(held <= 3, "{held} lines of\n{log}");
    }
    assert!(announces("java.lang.IllegalStateException: no connection to the store"));
    assert!(announces("Traceback (most recent call last):") && announces("panic: runtime error: index out of range"));
    assert!(announces("TypeError: Cannot read properties of undefined (reading 'id')"));
    assert!(!announces("\tat com.shop.cart.ErrorHandler.handle(ErrorHandler.java:12)"), "a call announces nothing");
    assert!(!announces("    raise ValueError(\"no such account\")"), "nor does a line of code");
    assert!(!announces("Caused by: java.sql.SQLTransientConnectionException: pool timed out"));
    assert!(!announces("12:00:01 ERROR request failed") && !announces("GET /healthz 200") && !announces(""));
}

#[test]
fn a_name_announces_where_it_is_followed_as_a_thrown_name_is_printed() {
    // Java prints the name of the class, then a colon and the message, or nothing more.
    assert!(announces("java.lang.IllegalStateException: no connection to the store"));
    assert!(announces("java.lang.StackOverflowError") && announces("java.lang.StackOverflowError  "));
    assert!(announces("12:00:02 ERROR c.s.Cart - failed: java.io.IOException: closed"));
    assert!(announces("Exception in thread \"main\" com.shop.Boom"), "nothing caught it, whatever its name");
    // Node prints the name and the message, or the name and a code in brackets.
    assert!(announces("Error: boom") && announces("Error"));
    assert!(announces("AssertionError [ERR_ASSERTION]: the values are not equal"));
    // The same word in a sentence, in a name of something else, or as a level, announces nothing.
    for plain in [
        "WARN retrying: Error talking to the cache, attempt 2",
        "INFO no Exception was raised by the nightly check",
        "loaded ErrorBoundary and ExceptionMapper",
        "errors=0 ERROR_COUNT=0 onError registered",
    ] {
        assert!(!announces(plain) && !holds(plain), "{plain}");
    }
    // A store is asked of whole entries: a line among several, and a line wrapped in JSON.
    assert!(holds("request failed\njava.lang.StackOverflowError\n\tat a.B.c(B.java:1)"));
    assert!(holds(r#"{"msg":"request failed","err":{"stack":"Error\n    at f (/app/a.js:1:2)"}}"#));
    assert!(holds(r#"{"log":"java.lang.StackOverflowError\n","stream":"stderr"}"#));
    assert!(holds(r#"{"message":"failed","error.type":"java.io.IOException"}"#), "a name that ends a text");
    assert!(!holds(r#"{"msg":"no Exception was raised","level":30}"#));
}

#[test]
fn lines_that_say_the_same_of_different_moments_have_one_sign() {
    let one = "2026-12-29T12:00:02.118Z java.lang.IllegalStateException: no stock for item 5521 in store 7";
    let other = "2026-12-29T12:07:45.901Z java.lang.IllegalStateException: no stock for item 18 in store 12";
    assert_eq!(sign(one), sign(other));
    assert_ne!(sign(one), sign("2026-12-29T12:00:02.118Z java.lang.IllegalArgumentException: no stock for item 5521"));
    assert_ne!(sign("TypeError: a is not a function"), sign("TypeError: b is not a function"));
}

#[test]
fn a_reader_says_when_it_is_between_faults() {
    let mut reader = Reader::default();
    assert!(reader.idle());
    let mut lines = NODE.lines();
    reader.feed(lines.next().unwrap());
    reader.feed(lines.next().unwrap());
    assert!(reader.idle(), "a line that may announce is not yet a fault");
    reader.feed(lines.next().unwrap());
    assert!(!reader.idle(), "its first call is");
    assert!(reader.finish().is_some() && reader.idle());
}

#[test]
fn a_reader_says_when_it_began_to_read_a_fault_whether_or_not_one_came_of_it() {
    let mut reader = Reader::default();
    assert_eq!(reader.begun(), 0);
    // The beginning of a traceback, and no call under it: it came to nothing.
    assert!(reader.feed("Traceback (most recent call last):").is_none());
    assert_eq!((reader.begun(), reader.idle()), (1, false));
    assert!(reader.feed("INFO nothing came of it").is_none());
    assert_eq!((reader.begun(), reader.idle()), (1, true), "it is between faults again, and none was given");
    // A fault begins with its first call, not with the line that announces it.
    assert!(reader.feed("java.lang.IllegalStateException: no connection to the store").is_none());
    assert_eq!(reader.begun(), 1);
    assert!(reader.feed("\tat com.shop.cart.CartService.reserve(CartService.java:88)").is_none());
    assert_eq!(reader.begun(), 2);
    // The line that ends one may begin the next.
    assert!(reader.feed("panic: out of cheese").is_some());
    assert_eq!((reader.begun(), reader.idle()), (3, false));
}

#[test]
fn a_fault_waits_for_the_thing_it_is_of_and_is_no_part_of_the_world_until_it_comes() {
    let fault: Fault = faults(JAVA).remove(0);
    let mut world = World::new();
    world.apply_all(fault_kinds().map(Delta::Kind));
    // The logs of a pod that is gone are still read: its fault has nowhere to stand.
    assert!(!world.apply_all(fault.deltas("pod", "fault", None)), "the world did not change");
    assert_eq!((world.len(), world.waiting()), (0, 1));
    assert!(world.get("pod/fault").is_none() && world.roots().next().is_none());
    // Counted again while it waits, it is still one fault, with the newer count.
    let mut again = fault.clone();
    again.times = 7;
    world.apply_all(again.deltas("pod", "fault", None));
    assert_eq!(world.waiting(), 1);
    // The thing comes: the fault and its calls take their place under it.
    world.apply(Delta::Put(diorama_model::Entity::new("pod", "thing")));
    assert_eq!((world.len(), world.waiting()), (6, 0));
    assert_eq!(world.get("pod/fault").unwrap().attrs["times"], "7");
    assert_eq!(world.children("pod/fault").count(), 4);
    // A fault that waits and is taken back does not come with the thing.
    let mut other = World::new();
    other.apply_all(fault.deltas("pod", "fault", None));
    other.apply(Delta::remove("pod/fault"));
    assert_eq!(other.waiting(), 0);
    other.apply(Delta::Put(diorama_model::Entity::new("pod", "thing")));
    assert_eq!(other.len(), 1, "neither the fault nor its calls");
    // Nor does one that was cleared away with everything of its source.
    let mut cleared = World::new();
    cleared.apply_all(fault.deltas("k8s/a/pod", "fault", None));
    cleared.apply(Delta::clear("k8s/a/"));
    assert_eq!(cleared.waiting(), 0);
}

#[test]
fn what_a_fault_was_wrapped_by_is_no_fault_of_its_own() {
    // Printed with the cause first, a Java exception names what wrapped it after the calls.
    let log = "java.sql.SQLTransientConnectionException: pool timed out\n\
               \tat com.zaxxer.hikari.pool.HikariPool.getConnection(HikariPool.java:197)\n\
               Wrapped by: java.lang.IllegalStateException: no connection to the store\n\
               \tat com.shop.cart.CartService.reserve(CartService.java:88)\n\
               done\n";
    let found = faults(log);
    assert_eq!(found.iter().map(Fault::name).collect::<Vec<_>>(), ["SQLTransientConnectionException"]);
    assert!(!announces("Wrapped by: java.lang.IllegalStateException: no connection to the store"));
}

#[test]
fn a_fault_is_named_by_the_name_that_announces_it_wherever_that_stands() {
    let read = |announced: &str| {
        let found =
            faults(&format!("{announced}\n\tat com.shop.cart.CartService.reserve(CartService.java:88)\ndone\n"));
        (found[0].kind.clone(), found[0].message.clone())
    };
    let named = |kind: &str, message: &str| (kind.to_string(), message.to_string());
    assert_eq!(read("java.lang.IllegalStateException: no stock"), named("java.lang.IllegalStateException", "no stock"));
    assert_eq!(read("java.lang.StackOverflowError"), named("java.lang.StackOverflowError", ""));
    // A logger wrote before it, colons and all: the name is still the name.
    assert_eq!(
        read("12:00:02 ERROR c.s.Cart - request failed, id: 6d9c: java.io.IOException: closed"),
        named("java.io.IOException", "closed")
    );
    // Node puts a code in brackets between the name and the message.
    assert_eq!(
        read("TypeError [ERR_INVALID_ARG_TYPE]: The \"path\" argument must be of type string"),
        named("TypeError", "The \"path\" argument must be of type string")
    );
    assert_eq!(
        read("Exception in thread \"main\" java.lang.NullPointerException"),
        named("java.lang.NullPointerException", "")
    );
    // A line with no such name is read as a name, a colon and a message, as before.
    assert_eq!(read("Exception in thread \"main\" com.shop.Boom: it broke"), named("com.shop.Boom", "it broke"));
    assert_eq!(read("com.shop.OrderRejected: no stock"), named("com.shop.OrderRejected", "no stock"));
}

#[test]
fn a_call_that_names_its_archive_is_a_call() {
    // Log4j, and Logback when asked, say after each call which archive it is from.
    let printed = "java.lang.IllegalStateException: no connection to the store\n\
        \tat com.shop.cart.CartService.reserve(CartService.java:88) ~[classes/:na]\n\
        \tat org.springframework.web.method.support.InvocableHandlerMethod.doInvoke(InvocableHandlerMethod.java:255) ~[spring-web-6.1.2.jar:6.1.2]\n\
        \tat java.base/java.lang.Thread.run(Thread.java:1583) [?:?]\n\
        done\n";
    let found = faults(printed);
    assert_eq!(found.len(), 1);
    let calls: Vec<(&str, &str, u32)> =
        found[0].frames.iter().map(|call| (call.function.as_str(), call.file.as_str(), call.line)).collect();
    assert_eq!(calls[0], ("com.shop.cart.CartService.reserve", "CartService.java", 88));
    assert_eq!(calls[1].2, 255);
    assert_eq!(calls[2], ("java.base/java.lang.Thread.run", "Thread.java", 1583));
    // What Node writes in brackets within a call is another thing and stays.
    let node = faults(
        "Error: boom\n    at Layer.handle [as handle_request] (/app/node_modules/express/lib/router/layer.js:95:5)\nx\n",
    );
    assert_eq!(node[0].frames[0].function, "Layer.handle [as handle_request]");
}

#[test]
fn a_bare_name_is_held_however_often_its_line_was_wrapped() {
    // A program that logs JSON writes the line ends of its calls as a backslash and a
    // letter; a runtime that wraps that line writes them as two backslashes and a letter.
    let once = r#"{"msg":"request failed","err":{"stack":"Error\n    at f (/app/a.js:1:2)"}}"#;
    let twice = r#"{"log":"{\"msg\":\"request failed\",\"err\":{\"stack\":\"Error\\n    at f (/app/a.js:1:2)\"}}\n","stream":"stdout"}"#;
    let thrice =
        r#"{"log":"{\"log\":\"{\\\"stack\\\":\\\"java.lang.NullPointerException\\\\n\\\\tat a.B.c(B.java:1)\\\"}\"}"}"#;
    assert!(holds(once) && holds(twice) && holds(thrice));
    // And a name that ends its text, in quotes that are themselves written with a backslash.
    assert!(holds(r#"{"log":"{\"error.type\":\"java.io.IOException\"}"}"#));
    assert!(!holds(r#"{"log":"{\"msg\":\"no Exception was raised\"}"}"#));
    assert!(!holds("the Errors of others") && !holds("Errorn"), "a letter alone is no line end");
}

#[test]
fn the_name_of_what_was_thrown_is_part_of_a_sign_digits_and_all() {
    // Two exceptions of a package with a digit in its name, with nothing else to tell them by.
    assert_ne!(sign("com.acme.api.v2.OrderNotFoundException"), sign("com.acme.api.v2.PaymentDeclinedException"));
    assert_ne!(
        sign("org.neo4j.driver.exceptions.ServiceUnavailableException: Connection to the database terminated"),
        sign("org.neo4j.driver.exceptions.SessionExpiredException: Connection to the database terminated")
    );
    // What is beside the name and holds a digit is still left out.
    assert_eq!(
        sign("12:00:02 com.acme.api.v2.OrderNotFoundException: order 5521"),
        sign("12:07:45 com.acme.api.v2.OrderNotFoundException: order 18")
    );
}

#[test]
fn a_fault_that_waits_is_told_on_to_a_world_that_may_have_its_holder() {
    // A source that describes a world as a whole, as a file does, builds it for itself and
    // tells what changed. A fault in it of a thing that another source describes waits
    // there; the world that hears of it has the thing.
    let fault: Fault = faults(JAVA).remove(0);
    let mut written = World::new();
    written.apply_all(fault.deltas("pod", "fault", None));
    assert_eq!((written.len(), written.waiting()), (0, 1));
    let told = World::new().toward(&written);
    assert_eq!(told.len(), 5, "the fault and its four calls are told, though they wait");
    let mut shown = World::new();
    shown.apply(Delta::Put(diorama_model::Entity::new("pod", "thing")));
    shown.apply_all(told);
    assert_eq!(
        (shown.get("pod/fault").map(|fault| fault.kind.as_str()), shown.children("pod/fault").count()),
        (Some(FAULT), 4)
    );
    // Told again unchanged, nothing is told; taken out of what is written, it is taken back.
    assert!(written.toward(&written).is_empty());
    let before = written.toward(&World::new());
    assert!(before.iter().any(|delta| matches!(delta, Delta::Remove { key } if key == "pod/fault")), "{before:?}");
    shown.apply_all(before);
    assert!(shown.get("pod/fault").is_none() && shown.get("pod").is_some());
}
