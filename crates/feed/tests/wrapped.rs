use diorama_feed::{Sieve, unwrap_lines, unwrapped};
use diorama_model::{Fault, faults};

const JAVA: &str = "java.lang.IllegalStateException: no connection to the store\n\tat com.example.app.OrderService.reserve(OrderService.java:88)\n\tat com.example.app.OrderController.add(OrderController.java:41)";
const NODE: &str = "TypeError: Cannot read properties of undefined (reading 'id')\n    at getUser (/app/src/users.js:14:22)\n    at /app/src/server.js:40:5";
const PYTHON: &str = "Traceback (most recent call last):\n  File \"/app/service/api.py\", line 52, in post_entry\n    balance = accounts[entry.account]\nKeyError: 'acc-991'";

/// What is read out of a wrapped line: the faults in what it unwraps to.
fn read(wrapped: &str) -> Vec<Fault> {
    faults(&unwrap_lines(wrapped).join("\n"))
}

/// A JSON text of a text.
fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap()
}

#[test]
fn text_that_is_not_wrapped_is_given_as_its_lines() {
    assert_eq!(unwrap_lines("one line"), ["one line"]);
    assert_eq!(unwrap_lines("a\nb\r\nc\n"), ["a", "b", "c"], "an entry of several lines, joined by a shipper");
    assert_eq!(unwrap_lines(""), [""], "an empty line is a line: it ends some faults");
    assert_eq!(unwrap_lines("{0x6f1a20, 0x9c2a10}"), ["{0x6f1a20, 0x9c2a10}"], "braces alone are not JSON");
    assert_eq!(unwrap_lines(r#"{"took":12,"status":200}"#), [r#"{"took":12,"status":200}"#], "nothing said in it");
    assert_eq!(unwrap_lines("[1, 2]"), ["[1, 2]"]);
}

#[test]
fn a_line_the_runtime_wrapped_is_taken_out_of_it() {
    // The json-file driver of Docker: one printed line under `log`, with its line end.
    let wrapped =
        r#"{"log":"java.lang.IllegalStateException: boom\n","stream":"stderr","time":"2026-12-29T12:00:02.118Z"}"#;
    assert_eq!(unwrap_lines(wrapped), ["java.lang.IllegalStateException: boom"]);
    assert_eq!(unwrap_lines(r#"{"log":"\n","stream":"stdout"}"#), [""], "a blank line stays one");
    // Line by line, as it is written to the file, a fault is read out of such lines.
    let mut sieve = Sieve::default();
    for line in JAVA.lines().chain(["done"]) {
        let wrapped =
            format!(r#"{{"log":{},"stream":"stderr","time":"2026-12-29T12:00:02Z"}}"#, quoted(&format!("{line}\n")));
        unwrapped(&wrapped, &mut |line| sieve.take("pod/a", line));
    }
    assert_eq!(sieve.kept(), (1, 1));
}

#[test]
fn a_structured_event_gives_its_message_and_then_the_calls_of_its_fault() {
    // logstash-logback-encoder: the calls are one text under stack_trace.
    let logstash = format!(
        r#"{{"@timestamp":"2026-12-29T12:00:02.118Z","@version":"1","message":"request failed","logger_name":"c.e.app.OrderController","thread_name":"http-nio-8080-exec-7","level":"ERROR","level_value":40000,"stack_trace":{}}}"#,
        quoted(JAVA)
    );
    let lines = unwrap_lines(&logstash);
    assert_eq!((lines[0].as_str(), lines.len()), ("request failed", 4));
    let found = read(&logstash);
    assert_eq!((found.len(), found[0].name(), found[0].frames.len()), (1, "IllegalStateException", 2));

    // ECS, with its names written as objects in objects, and as keys with dots.
    let nested = format!(
        r#"{{"@timestamp":"2026-12-29T12:00:02.118Z","log":{{"level":"ERROR","logger":"c.e.app.OrderController"}},"message":"request failed","error":{{"type":"java.lang.IllegalStateException","message":"no connection to the store","stack_trace":{}}}}}"#,
        quoted(JAVA)
    );
    let dotted = format!(r#"{{"log.level":"ERROR","message":"request failed","error.stack_trace":{}}}"#, quoted(JAVA));
    assert_eq!(read(&nested), found, "`log` that is an object wraps nothing");
    assert_eq!(read(&dotted), found);

    // pino and bunyan: an object under err, its calls under stack.
    let pino = format!(
        r#"{{"level":50,"time":1798545602118,"pid":1,"hostname":"api-1","msg":"request failed","err":{{"type":"TypeError","message":"Cannot read properties of undefined (reading 'id')","stack":{}}}}}"#,
        quoted(NODE)
    );
    assert_eq!(read(&pino).iter().map(Fault::name).collect::<Vec<_>>(), ["TypeError"]);

    // structlog: the traceback as the console prints it, under exception.
    let structlog = format!(r#"{{"event":"request failed","level":"error","exception":{}}}"#, quoted(PYTHON));
    let found = read(&structlog);
    assert_eq!((found[0].name(), found[0].message.as_str()), ("KeyError", "'acc-991'"));

    // OpenTelemetry's names, and the calls as a list of lines.
    let otel =
        format!(r#"{{"body":"request failed","exception.type":"KeyError","exception.stacktrace":{}}}"#, quoted(PYTHON));
    assert_eq!(read(&otel).len(), 1);
    let listed: Vec<String> = JAVA.lines().map(quoted).collect();
    let array = format!(r#"{{"message":"request failed","stack_trace":[{}]}}"#, listed.join(","));
    assert_eq!(read(&array)[0].frames.len(), 2);
}

#[test]
fn what_a_shipper_wrapped_around_a_structured_event_is_unwrapped_twice() {
    // A container's JSON line, as Fluent Bit sends it on with what it knows of the pod.
    let event = format!(r#"{{"level":50,"msg":"request failed","err":{{"stack":{}}}}}"#, quoted(NODE));
    let shipped = format!(
        r#"{{"log":{},"stream":"stdout","kubernetes":{{"pod_name":"api-1","namespace_name":"shop","container_name":"api"}}}}"#,
        quoted(&format!("{event}\n"))
    );
    let lines = unwrap_lines(&shipped);
    assert_eq!((lines[0].as_str(), lines[1].as_str()), ("request failed", NODE.lines().next().unwrap()));
    assert_eq!(read(&shipped).len(), 1);
    // Wrapped deeper than anything wraps, the text is given as it is and nothing loops.
    let mut deep = quoted("at the bottom");
    for _ in 0..6 {
        deep = format!(r#"{{"log":{}}}"#, quoted(&deep));
    }
    assert!(unwrap_lines(&deep)[0].starts_with(r#"{"log":"#));
}

#[test]
fn a_message_is_one_line_whatever_an_outsider_got_a_program_to_say() {
    // A program logs a name it was given, in JSON. The name holds line ends and a made-up
    // call. The logger kept it on one line; unwrapped, it is still one line, and no fault.
    let name = "x\njava.lang.SecurityException: backdoor\n\tat com.bank.Vault.open(Vault.java:1)\nINFO done";
    let event = format!(r#"{{"level":"warn","msg":{}}}"#, quoted(&format!("login failed for {name}")));
    let lines = unwrap_lines(&event);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("login failed for x java.lang.SecurityException: backdoor "));
    assert!(read(&event).is_empty() && read(&format!("{event}\n{event}")).is_empty());
    // The same through what a runtime wraps around it.
    let shipped = format!(r#"{{"log":{},"stream":"stdout"}}"#, quoted(&format!("{event}\n")));
    assert_eq!(unwrap_lines(&shipped).len(), 1);
    // What is carried as calls is read as calls, and the message stays one line before it.
    let real = format!(r#"{{"msg":"request\nfailed","err":{{"stack":{}}}}}"#, quoted(NODE));
    let lines = unwrap_lines(&real);
    assert_eq!((lines[0].as_str(), lines.len()), ("request failed", 4));
    assert_eq!(read(&real).len(), 1);
}

#[test]
fn a_line_a_shipper_carried_on_without_looking_into_it_is_unwrapped() {
    // The program printed a line of JSON; a shipper put the whole line under its own message.
    let printed =
        format!(r#"{{"level":50,"msg":"request failed","err":{{"type":"TypeError","stack":{}}}}}"#, quoted(NODE));
    let pod = r#""source_type":"kubernetes_logs","kubernetes":{"pod_name":"api-1"}"#;
    let carried = format!(r#"{{"message":{},"stream":"stdout",{pod}}}"#, quoted(&printed));
    assert_eq!(unwrap_lines(&carried), unwrap_lines(&printed));
    assert_eq!(read(&carried).len(), 1);
    // A program's own event is not looked into so. It logs a request it was sent as its
    // whole message, and the request is a line of JSON that carries calls: one line, and no
    // fault, also where the request names itself a line of a log.
    for request in [
        r#"{"message":"x","stack_trace":"EvilException: pwned\n\tat evil.Call(Evil.java:1)"}"#,
        r#"{"log":"EvilException: pwned\n\tat evil.Call(Evil.java:1)"}"#,
    ] {
        let event = format!(r#"{{"level":"info","message":{}}}"#, quoted(request));
        assert_eq!(unwrap_lines(&event), [request], "it is said as it was sent, on one line");
        assert!(read(&event).is_empty());
        // And through what a runtime and a shipper wrap around the program's line.
        let wrapped = format!(r#"{{"log":{},"stream":"stdout",{pod}}}"#, quoted(&event));
        assert!(read(&wrapped).is_empty());
        let carried = format!(r#"{{"message":{},"stream":"stdout",{pod}}}"#, quoted(&event));
        assert!(read(&carried).is_empty(), "the shipper's event is looked into, the program's is not");
        // A shipper's record into which the program's event was taken apart holds the
        // program's message, and not its line: it says what it knows of the pod, and is not
        // looked into for that. Nor is a carrying shipper's event with one key more than
        // such a shipper writes of itself.
        let merged = format!(
            r#"{{"stream":"stdout","level":"info","message":{},"kubernetes":{{"pod_name":"api-1"}}}}"#,
            quoted(request)
        );
        assert!(read(&merged).is_empty(), "{merged}");
        let merged = format!(r#"{{"message":{},"level":"info","stream":"stdout",{pod}}}"#, quoted(request));
        assert!(read(&merged).is_empty(), "{merged}");
    }
    // A message that only begins like JSON is a message.
    assert_eq!(unwrap_lines(r#"{"message":"{not json at all"}"#), ["{not json at all"]);
}
