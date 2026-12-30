# Faults: from a thing down to the line that broke

2026-12-29. Q10 of [the research](../research/README.md): can one get from a thing on the map
to the line of code that broke in it?

![A crashing pod opened: its container, its sidecar, and the fault as a small stack beside them; the card reads the stack from the throw down](../shots/71-fault.png)
![The call that threw, chosen: its file, its line, and where in the tree it was built from that line is](../shots/72-call.png)

## The question

The map says a pod is failing. It does not say why. The why is most often one screen away,
in what the container printed before it died: an exception with the calls it broke in. Can
that be brought onto the map, so that the way from "this rack is amber" to "line 88 of this
file" is a matter of going nearer, and not of opening another tool?

## What is known

Tools that watch applications from the inside have drawn this for years. AppDynamics lays an
application out as a flow map of tiers, nodes, queues and databases, with lines for the calls
between them
([flow maps](https://help.splunk.com/en/appdynamics-saas/application-performance-monitoring/26.11.0/business-applications/flow-maps/types-of-flow-maps)).
From a tier one drills into a snapshot of one transaction, and from there into its call
graph, where slow methods and errors are pointed out
([transaction snapshots](https://help.splunk.com/en/appdynamics-saas/application-performance-monitoring/26.3.0/business-transactions/troubleshoot-business-transaction-performance-with-transaction-snapshots/view-transaction-snapshots)).
The way down is: map, tier, transaction, method. It needs an agent inside every process.

Two things are taken from it and one is not. Taken: the way down ends at a method and a
line, and the program's own code is told from the libraries'. Not taken: the agent. What is
read here is only what the program printed, which anyone who may read its logs can read.

Where the code lives is something an image can say of itself: the OCI image format has
annotations for the address of the source it was built from and for the revision
([`org.opencontainers.image.source` and `.revision`](https://raw.githubusercontent.com/opencontainers/image-spec/main/annotations.md)).
With those two and a file and a line, a call has an address.

## Decisions

**D122, 2026-12-29. A fault is read out of what the program printed.**
([`faults`](https://github.com/Eric-Jalal/diorama/blob/a27f371cb55712298e0c9c6f876becf2f394770f/crates/model/src/fault.rs#L122)) Four ways of printing one are understood: Java's, Python's,
Go's and Node's. From each: what was thrown, its message, the calls it broke in, and what
it was caused by where the program said. (Since 2026-12-29 a log is read a line at a time
and no longer as one whole: D133 in [volume](../research/volume.md).) One printed again, thrown as the same thing at
the same place, is counted and not listed twice. A call is only a call if it is set in from
the margin and has a place: a sentence that begins with "at" is not one.

**D123, 2026-12-29. The program's own calls are told from a library's, and one of them is
the call to look at.** ([`own`](https://github.com/Eric-Jalal/diorama/blob/a27f371cb55712298e0c9c6f876becf2f394770f/crates/model/src/fault.rs#L65), [`at`](https://github.com/Eric-Jalal/diorama/blob/a27f371cb55712298e0c9c6f876becf2f394770f/crates/model/src/fault.rs#L224)) By where the
file lies and what the function is called. The call to look at is the nearest to the throw
that is the program's own: where a library threw, that is where the program handed it
something it could not take.

**D124, 2026-12-29. A fault is a thing, and stands beside what broke.**
([`deltas`](https://github.com/Eric-Jalal/diorama/blob/a27f371cb55712298e0c9c6f876becf2f394770f/crates/model/src/fault.rs#L237), [`fault_kinds`](https://github.com/Eric-Jalal/diorama/blob/a27f371cb55712298e0c9c6f876becf2f394770f/crates/model/src/fault.rs#L292)) In the pod, next to
its containers: a small stack of plates, one for each call, the call that began it all at
the foot and the call that threw on top. The throw is red; the call to look at is amber
where it is not the throw; the program's other calls are grey and a library's are pale. No
more than eight calls are shown, the eight nearest the throw. Being a thing, a fault needs
nothing new from the engine: it is found by search, chosen, flown to, and it makes its pod,
its rack and its island show that something inside is wrong.

**D125, 2026-12-29. The card reads down.** ([`FAULTS`](https://github.com/Eric-Jalal/diorama/blob/a27f371cb55712298e0c9c6f876becf2f394770f/crates/app/src/hud.rs#L380), [`STACK`](https://github.com/Eric-Jalal/diorama/blob/a27f371cb55712298e0c9c6f876becf2f394770f/crates/app/src/hud.rs#L361))
The card of anything that holds faults, however deep, lists them: what was thrown, where,
and in which pod. The card of a fault reads its stack from the throw down. The card of a
call says its file and its line, its line of code where the program printed it (Python
does), and, where it is known what tree the image was built from, the address of that line
in it.

**D126, 2026-12-29. Faults are counted as faults.** The title says how many there are, apart
from the things that fail: a pod that crashes with a fault is one failing thing, not three.
Nothing is said of the way in to a fault or of what guards it: it is not a place.

## The result

On the simulated cluster, sixty steps into its troubles: of 367 things four fail and two of
those show a fault. From the home view the rack of the payment gateway is amber with one
red pod at its top. Nearer, the pod opens to its container, its sidecar and a red stack
beside them. Chosen, the stack reads: `IllegalStateException`, thrown at
`OrderService.java:88`, caused by a refused connection to the database; four calls, two the
program's own. Three steps from "something is amber" to a line.

The crashing pods of the simulation carry what their container printed, in all four
languages, and the reader is run on it each time: the simulated cluster is drawn through
the same code a real log would go through ([`TRACES`](https://github.com/Eric-Jalal/diorama/blob/a27f371cb55712298e0c9c6f876becf2f394770f/crates/kube/src/sim.rs#L78)).

## Tests

- In `crates/model/tests/fault.rs`: a Java exception with its calls and its cause, the calls
  under the cause not counted again; a Python traceback turned round, its lines of code
  kept; a Go panic with the runtime told from the program; a Node error with calls that
  have no name, the line taken and not the column; a fault printed again counted; a plain
  log has none; a fault as things, the throw on top, the address only on the program's own
  calls; a fault that is removed takes its calls with it.
- In `crates/kube/tests/sim.rs`: through a long run of trouble a pod shows a fault exactly
  while it crashes, and every fault has its calls with the throw last.
- In `crates/app/src/hud.rs`: a fault two levels down is listed on the card of what holds
  it; its stack is read from the throw down; no way in and no guards are told of it.

## The limits

- ~~Only the simulated cluster shows faults.~~ Obsolete since 2026-12-30: faults are also read
  from a store of logs, where one is named ([narrow](../research/narrow.md)); no real store
  was asked yet. The reader of real clusters does not fetch logs
  yet. Reading a pod's log is a read and needs no more than permission to read it, so the
  way is open, but it is not built and so not tried.
- ~~Four ways of printing a fault. Not .NET's, Rust's, Ruby's or PHP's, and not a stack that
  a logging library has wrapped into one line of JSON.~~ Obsolete since 2026-12-29 in its last
  part: a stack that a logger wrapped into a line of JSON is read (D140, below). Still four
  ways of printing a fault, and not .NET's, Rust's, Ruby's or PHP's.
- The address of a line is given, the code at it is not fetched. Only what the program
  itself printed is shown as code.
- The same fault in every pod of a rack is listed once for each pod. That all of them throw
  it, and so that the code is at fault and not one pod, has to be read off the list.
- The stack is small. One reads it on the card; in the scene it marks the place.

## Added 2026-12-29: lines that come wrapped, the words that announce, and a fault that waits

Three things were found to be missing as soon as the logs were to come from a store of logs
and not from a file one wrote oneself. They are told here because they belong to the reader
of faults; what is asked of a store has a study of its own in the research folder.

**D139, 2026-12-29. A fault waits for the thing it is of.**
([`leans`](https://github.com/Eric-Jalal/diorama/blob/fba5f11d74b2ac6fd0f58eceec9446ae5d5fa1a8/crates/model/src/world.rs#L275),
[`World::waiting`](https://github.com/Eric-Jalal/diorama/blob/fba5f11d74b2ac6fd0f58eceec9446ae5d5fa1a8/crates/model/src/world.rs#L128))
A store of logs keeps what a pod printed long after the pod is gone, and holds the logs of
pods that were never in the world that is shown. Until now a fault whose holder was not
there stood alone at the top of the world, as anything does that has no parent: a stray
stack beside the clusters. A fault is of something. So a fault, or a call of one, whose
holder is not in the world is kept aside and is no part of the world: it is not counted,
not laid out, not found by a search. If the holder comes, it takes its place under it. The
title says how many wait ("3 faults of what is not here"), so that a key that was written
wrong is not silence. Only faults and their calls wait: a cluster that is to stand in a
network that never comes still stands at the top, as before. (Since 2026-12-30 a world that is
described whole to another tells the faults that wait too: D165 below.)

**D140, 2026-12-29. A line that comes wrapped is unwrapped before it is read.**
([`unwrapped`](https://github.com/Eric-Jalal/diorama/blob/fba5f11d74b2ac6fd0f58eceec9446ae5d5fa1a8/crates/feed/src/wrapped.rs#L31))
The reader reads lines as a console shows them. Logs seldom arrive so. Three wrappings were
looked up in the documentation of the things that do the wrapping, each claim read twice:
the runtime's (Docker's `json-file` writes each printed line as `{"log": …, "stream": …,
"time": …}`), a shipper's (Fluent Bit sends that on with what it knows of the pod beside
it), and the program's own (a logger that writes JSON prints one line for an event and
carries the calls as one text in it). What was found, by the name the calls are under:

| Who writes it | The message | The calls of a fault |
| --- | --- | --- |
| logstash-logback-encoder (Java) | `message` | `stack_trace`, one text; a list of lines if asked |
| ECS logging | `message` | `error.stack_trace`, one text; the name as one key or as objects in objects |
| OpenTelemetry | `body` | `exception.stacktrace`, one text |
| pino, bunyan (Node) | `msg` | `err.stack`, one text; `stack` at the top where an error is logged alone |
| zap (Go) | `msg` | `stacktrace` |
| structlog (Python) | (its own key) | `exception`, the traceback as the console prints it |
| Serilog (.NET) | `@m` or `@mt` | `@x` |

So a JSON object is unwrapped in this order: what is under `log`, if that is a text, is one
printed line and is unwrapped again (three deep at most: the shipper's around the
runtime's around the program's); else the message is given and then the calls, line by
line. (Since 2026-12-30 the message is one line whatever is written in it, and a message that
is a program's own line of JSON is opened: D164 below.) Anything else is given as it is. Text that is no JSON costs one look at its first
letter. Not read: calls that a logger writes as a list of objects (Log4j's JSON template by
default, zerolog, structlog's `dict_tracebacks`); they are left as the line they came in.
The reader of files of logs (`--logs`, `--log`) unwraps every line it reads.

**D141, 2026-12-29. The words that announce a fault are written down once, beside the reader.**
([`ANNOUNCED`](https://github.com/Eric-Jalal/diorama/blob/fba5f11d74b2ac6fd0f58eceec9446ae5d5fa1a8/crates/model/src/fault.rs#L125),
[`announces`](https://github.com/Eric-Jalal/diorama/blob/fba5f11d74b2ac6fd0f58eceec9446ae5d5fa1a8/crates/model/src/fault.rs#L134),
[`sign`](https://github.com/Eric-Jalal/diorama/blob/fba5f11d74b2ac6fd0f58eceec9446ae5d5fa1a8/crates/model/src/fault.rs#L145))
To ask a store for only the lines that matter one must be able to say which those are
without reading the others. For the four ways of printing a fault that are read, a fault is
announced by a line at the margin that ~~holds one of four things: `Exception` or `Error`
(the names Java and Node give what they throw, by convention), `Traceback (most recent call
last):` (Python, always), `panic: ` (Go, always).~~ Obsolete since 2026-12-30: holding the
word is too wide, a sentence holds it too. A name announces where it is followed as a
thrown name is printed; see D143 in [the study of narrowing](../research/narrow.md). A line set in from the margin announces
nothing, whatever it holds: it is a call or a line of code. Neither does a line that says
what a fault was caused by. What is missed is said plainly: something thrown in Java or
Node under a name with neither `Exception` nor `Error` in it. The test that ties the words
to the reader: in each sample, the fault is read whole from one of the lines that announce.

With it, a reading may begin anywhere. A store is asked for the lines from a moment on, and
that moment may lie in the middle of a fault. Read from the line that says `Caused by:` the
reader used to make a fault named `by` of the calls under it. Now what a fault was caused
by, or wrapped by where the cause is printed first, announces nothing
([`CONTINUES`](https://github.com/Eric-Jalal/diorama/blob/fba5f11d74b2ac6fd0f58eceec9446ae5d5fa1a8/crates/model/src/fault.rs#L129)); from every line of every sample the
reader gives the whole fault or none, by test.

### Tests added

- In `crates/model/tests/fault.rs`: from any line of each sample the whole fault or none is
  read; the fault is read from a line that announces, and three lines at most of a sample
  hold one of the words; a call, a line of code and a cause announce nothing; lines that
  say the same of different moments have one sign; a reader says when it is between
  faults; a fault waits for its holder, is counted once while it waits, takes its place
  with its calls when the holder comes, and does not come if it was taken back or cleared;
  what a fault was wrapped by is no fault of its own.
- In `crates/feed/tests/wrapped.rs`: text that is not wrapped; the runtime's wrapping, line
  by line into a fault; logstash-logback, ECS both ways, pino, structlog, OpenTelemetry and
  a list of lines; a shipper's wrapping around a structured event; wrapping deeper than
  anything wraps.

## Added 2026-12-30: the reader, corrected

Read again against logs as stores hold them, the reader of faults was wrong in the cases
below. Each is a test now that failed before.

**D163, 2026-12-30. A fault is named by the name that announces it.**
([`thrown`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/model/src/fault.rs#L117), [`called`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/model/src/fault.rs#L92), [`holds`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/model/src/fault.rs#L175), [`sign`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/model/src/fault.rs#L192))
- What was thrown is the word that ends as a thrown name does and is followed as one is
  (D143), wherever it stands in its line. The first word before a colon was taken: a fault
  announced by `TypeError [ERR_X]: …` was named `[ERR_X]`, and one printed after a logger's
  own colons was named by the logger's last word.
- A call followed by the archive it is from in square brackets, as Log4j writes its calls
  (`at a.B.c(B.java:7) ~[app.jar:1.2]`), is a call. No Java fault came of such logs at all.
- A name that ends its line announces also where the end of the line is written with any
  number of backslashes, as it is in a line that was wrapped twice.
- The sign of a line keeps the name of what was thrown, digits and all: two exceptions of
  a package called `v2` are not one.

**D164, 2026-12-30. What is said in a line of JSON is one line.** ([`unwrapped`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/feed/src/wrapped.rs#L32))
D140 gave the message of a structured event line by line. A message holds what a program
was handed to say, a request's path or a user's name among it. With a line break in it, it
gave lines that were read as lines printed at the margin, and with calls under them a fault
was read that nothing threw. So a line break in a message is a space. A message that is
itself a line of JSON is opened only where the event around it is a shipper's that
carried a program's line on without opening it: one that says what kind of source it read
and holds nothing but what such a shipper writes of itself (Vector: `file`, `kubernetes`,
`message`, `source_type`, `stream`, `timestamp`, the raw line under `message`). A
program's own event is not looked into: it may have logged a request whole, and a request
that is a line of JSON with calls in it would put any fault on the map. Neither is a
shipper's record into which the program's event was taken apart: it says what it knows of
the pod, and what it says is the program's message. Nobody a program logs for can add a
key to its event or take one away.
What is lost is said in the study of narrowing: a logger that writes the calls of a fault
into the message itself has them read as part of one line. How the same is held through
Elasticsearch, where a shipper may have taken the event apart, is D156 there.

**D165, 2026-12-30. A fault that waits is told on.** ([`toward`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/model/src/world.rs#L243))
A world that is described whole to another, as a dump is, did not tell the faults that wait
for their holder (D139). The other world may have that holder. They are told with the rest.

### Tests added

- In `crates/model/tests/fault.rs`: a fault is named by the name that announces it wherever
  that stands; a call that names its archive is a call; a bare name is held however often
  its line was wrapped; the name of what was thrown is part of a sign, digits and all; a
  fault that waits is told on to a world that may have its holder; a reader says when it
  began to read a fault.
- In `crates/feed/tests/wrapped.rs`: a message is one line whatever is written in it; a
  line a shipper carried on unopened is opened, and a request that a program logged whole
  is not, through whatever is wrapped around it or taken apart into a shipper's record.
- In `crates/model/tests/when.rs`: a day its month does not have is no day.
