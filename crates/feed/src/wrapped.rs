//! A line as the program printed it, out of what it came wrapped in. A container runtime and
//! a shipper of logs wrap each printed line in JSON; a program that logs in JSON prints one
//! line for an event and carries the calls a fault broke in as one text in it. The reader of
//! faults reads lines as a console shows them, so what is wrapped is unwrapped first.

use serde_json::{Map, Value};

/// The keys a structured log line says its message under, in the order they are tried.
const SAID: [&str; 7] = ["message", "msg", "@m", "@mt", "Message", "short_message", "body"];
/// The keys it carries the calls of a fault under, as text or as a list of lines. A name with
/// a dot in it may be one key, or a key within an object.
pub const CALLS: [&str; 10] = [
    "stack_trace",
    "error.stack_trace",
    "exception.stacktrace",
    "err.stack",
    "error.stack",
    "stack",
    "stacktrace",
    "exception",
    "exc_info",
    "@x",
];
/// How deep one wrapping may lie in another: the shipper's around the runtime's around the
/// program's own.
const DEEP: u8 = 3;

/// Gives each line of what was printed, in order. Text that is not a JSON object is given as
/// its lines; a line the runtime or a shipper wrapped is taken out of its `log`; a structured
/// event gives its message, as one line, and then the calls of its fault, as a console would
/// have shown them.
pub fn unwrapped(text: &str, each: &mut dyn FnMut(&str)) {
    unwrap(text, DEEP, each);
}

/// The same as a list, where the lines are few.
pub fn unwrap_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    unwrapped(text, &mut |line| lines.push(line.to_string()));
    lines
}

fn unwrap(text: &str, deeper: u8, each: &mut dyn FnMut(&str)) {
    let inner = text.trim_start();
    if deeper > 0
        && inner.starts_with('{')
        && let Ok(Value::Object(event)) = serde_json::from_str::<Value>(inner)
    {
        // What the runtime or a shipper wrapped is one printed line under `log`.
        if let Some(Value::String(printed)) = event.get("log") {
            return unwrap(printed, deeper - 1, each);
        }
        let said = SAID.iter().find_map(|key| event.get(*key).and_then(Value::as_str));
        let calls = CALLS.iter().find_map(|key| at(&event, key).and_then(lines_of));
        // What is said may itself be the line a program printed, carried on by a shipper
        // that did not look into it: then that line is what is unwrapped. Only such an event
        // is looked into so. A program's own message is what it was told to say, by anybody:
        // looked into, a request that is a line of JSON with calls in it would put a fault
        // on the map. And a shipper's record into which the program's event was taken apart
        // holds the program's message, not its line.
        if shipped(&event)
            && let (Some(carried), None) = (said.filter(|said| said.trim_start().starts_with('{')), &calls)
            && serde_json::from_str::<Value>(carried).is_ok_and(|inner| inner.is_object())
        {
            return unwrap(carried, deeper - 1, each);
        }
        if said.is_some() || calls.is_some() {
            // A message is one line, whatever line ends are written in it. A logger that
            // writes JSON keeps what it is told on its one line, and what an outsider got it
            // to say must not become lines of their own: with a line end and a made-up call
            // in a name or an address, anybody could put a fault on the map. Only what is
            // carried as calls is read as calls.
            if let Some(said) = said {
                each(&said.replace(['\n', '\r'], " "));
            }
            calls.iter().flatten().for_each(|line| plain(line, each));
            return;
        }
    }
    plain(text, each);
}

/// What Vector writes into the event of a line it read from a pod, and nothing else: the
/// line is carried on under `message`, raw.
const CARRIED: [&str; 6] = ["file", "kubernetes", "message", "source_type", "stream", "timestamp"];

/// Whether an event is a shipper's that carries a printed line on under `message`, as
/// Vector does: it says what kind of source it read, and holds nothing but what such a
/// shipper writes of itself. One key more, and the program's own event was taken apart
/// into it: what it says is then the program's message. Nobody a program logs for can add
/// a key to its event or take one away.
fn shipped(event: &Map<String, Value>) -> bool {
    event.get("source_type").is_some_and(Value::is_string) && event.keys().all(|key| CARRIED.contains(&key.as_str()))
}

/// Text as its lines. An empty text is one empty line: a blank line ends some faults.
fn plain(text: &str, each: &mut dyn FnMut(&str)) {
    if text.is_empty() {
        return each("");
    }
    text.lines().for_each(each);
}

/// The value under a name: under the name as it is written, or key by key where it has dots.
fn at<'a>(event: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    if let Some(found) = event.get(name) {
        return Some(found);
    }
    let (first, rest) = name.split_once('.')?;
    at(event.get(first)?.as_object()?, rest)
}

/// Calls as lines: one text with its line ends, or a list with a line in each.
fn lines_of(value: &Value) -> Option<Vec<&str>> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Some(vec![text.as_str()]),
        Value::Array(lines) => {
            let lines: Vec<&str> = lines.iter().filter_map(Value::as_str).collect();
            (!lines.is_empty()).then_some(lines)
        }
        _ => None,
    }
}
