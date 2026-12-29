use diorama_model::{Delta, FAULT, FRAME, Fault, Status, World, fault_kinds, faults};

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
