//! What the tests of the lake share: made-up logs with faults among their lines, and the
//! comparing of what was found with what reading everything finds.
#![allow(dead_code)]

pub mod cloudwatch;
pub mod elastic;
pub mod loki;
pub mod served;

use diorama_lake::{Lake, Nanos, Narrow, SECOND};
use diorama_model::{Delta, Fault};

pub const JAVA: &str = "12:00:02 ERROR c.s.cart.CartController - request failed
java.lang.IllegalStateException: no connection to the store
\tat com.shop.cart.CartService.reserve(CartService.java:88)
\tat com.shop.cart.CartController.add(CartController.java:41)
\tat org.springframework.web.servlet.FrameworkServlet.service(FrameworkServlet.java:885)
Caused by: java.sql.SQLTransientConnectionException: pool timed out after 30000ms
\tat com.zaxxer.hikari.pool.HikariPool.getConnection(HikariPool.java:197)
\t... 12 more";

pub const OTHER: &str = "java.lang.IllegalArgumentException: no such item 5521
\tat com.shop.cart.Items.find(Items.java:23)
\tat com.shop.cart.CartController.add(CartController.java:39)";

pub const PYTHON: &str = "Traceback (most recent call last):
  File \"/app/ledger/api.py\", line 52, in post_entry
    balance = accounts[entry.account]
  File \"/app/ledger/store.py\", line 17, in __getitem__
    return self.rows[key]
KeyError: 'acc-991'";

pub const RAISED: &str = "Traceback (most recent call last):
  File \"/app/ledger/api.py\", line 71, in close
    raise ValueError(\"the books do not balance\")
ValueError: the books do not balance";

pub const GO: &str = "panic: runtime error: invalid memory address or nil pointer dereference
[signal SIGSEGV: segmentation violation code=0x1 addr=0x18 pc=0x4a2f1d]

goroutine 34 [running]:
panic({0x6f1a20, 0x9c2a10})
\t/usr/local/go/src/runtime/panic.go:884 +0x213
main.(*Gateway).route(0x0, {0x7ffd1c2e, 0x9})
\t/src/cmd/gateway/route.go:42 +0x1d
main.main()
\t/src/cmd/gateway/main.go:17 +0x25
exit status 2";

pub const NODE: &str = "TypeError: Cannot read properties of undefined (reading 'id')
    at getUser (/app/src/users.js:14:22)
    at /app/src/server.js:40:5
    at Layer.handle [as handle_request] (/app/node_modules/express/lib/router/layer.js:95:5)";

/// Lines that are no fault.
pub const PLAIN: [&str; 6] = [
    "INFO handled request path=/v1/items status=200 took=12ms",
    "GET /healthz 200 1ms",
    "DEBUG cache hit key=item-4411",
    "INFO posted entry=17",
    "handled request path=/v1/cart status=201 took=31ms",
    "",
];

/// Lines that hold a word that announces a fault, and announce nothing.
pub const WORDED: [&str; 3] = [
    "WARN retrying: Error talking to the cache, attempt #",
    "INFO no Exception was raised by nightly check #",
    "    Error: indented, and so no line that announces (#)",
];

/// A number after another, the same every time: what is random here is so only in looks.
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, below: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % below
    }
}

pub const START: Nanos = 1_798_545_600 * SECOND;

/// A log of ordinary lines with faults among them, as lines. One line in sixty-four holds a
/// word that announces and is no fault.
pub fn log(dice: &mut Dice, lines: usize, traces: &[&str], every: usize) -> Vec<String> {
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

/// What is known of a fault, to compare by: all but the order they were found in.
pub fn told(mut found: Vec<Fault>) -> Vec<(String, String, usize, Option<String>, u32)> {
    found.sort_by(|one, other| (&one.kind, &one.message).cmp(&(&other.kind, &other.message)));
    found.into_iter().map(|fault| (fault.kind, fault.message, fault.frames.len(), fault.cause, fault.times)).collect()
}

/// Rounds until nothing waits to be read on from.
pub fn settle<L: Lake>(narrow: &mut Narrow<L>, now: Nanos) -> Vec<Delta> {
    let mut deltas = Vec::new();
    for _ in 0..200 {
        deltas.extend(narrow.round(now).unwrap().deltas);
        if narrow.settled() {
            return deltas;
        }
    }
    panic!("it never settles");
}
