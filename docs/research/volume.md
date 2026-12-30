# Does a frame cost more when more is logged?

2026-12-29. Q12 of [the research](README.md).

## The question

Faults are read out of logs ([faults](../graphics/faults.md)). Logs are the largest thing a
running system produces: gigabytes an hour from one service, from many services at once.
As it was, the reader took a whole log as one string and went through it from the top each
time it was asked; nothing was counted across readings; and every count that changed was a
revision of the world, and every revision laid the whole map out again and worked out the
single points and the ways in again. Three costs that grow with how much is printed. The
last of them is paid by the frame.

Can the cost of a frame be made not to depend on how much is logged, and the cost of
reading be made to depend on nothing but what is read?

## What each step costs now

| Step | Costs | Grows with |
|---|---|---|
| A line that is not read | nothing | nothing: the cheapest line is one a store's own filter kept back |
| A line that is read and is in no fault | a look at its first byte, a copy of at most 512 bytes | the line, once |
| A line in a fault | being taken apart into a call | the line, once |
| A fault that has ended | one lookup by its mark | not with how many faults were counted before |
| Telling the world | one change for a fault that changed, at most ten times a second | how many different faults changed, not how many lines |
| Taking a change into the world | a lookup in ordered maps | the logarithm of how many things there are |
| A changed count on the map | being written where it stands | nothing else |
| A frame | what is drawn | nothing that is logged |

A line that is read has to be looked at once: that cannot be less. Everything after the
line is read is either constant or logarithmic, and the frame is untouched.

## Decisions

**D133, 2026-12-29. Logs are read once, a line at a time.** ([`Reader`](https://github.com/Eric-Jalal/diorama/blob/0bc4fbf11c0fb474d87a6f382d51b01054a6cadb/crates/model/src/fault.rs#L156))
The reader is in one of five states (between faults, in a Python traceback, after a Go
panic, in its calls, in a Java or Node exception) and keeps only the line before and the
fault it is in the middle of: at most 512 bytes of the one and 256 calls of the other,
however long the stream. A fault is given by the line that shows it has ended. Reading a
whole log is the same reader fed every line; there is one implementation.

**D134, 2026-12-29. Faults are counted, not kept.** ([`Ledger`](https://github.com/Eric-Jalal/diorama/blob/0bc4fbf11c0fb474d87a6f382d51b01054a6cadb/crates/model/src/fault.rs#L300),
[`mark`](https://github.com/Eric-Jalal/diorama/blob/0bc4fbf11c0fb474d87a6f382d51b01054a6cadb/crates/model/src/fault.rs#L365)) A fault has a mark: what was thrown, and the call that threw it.
One that comes again with the same mark is a count. What is kept grows with how many
different faults there are; for one thing no more than sixteen are kept, and the rest are
counted together.

**D135, 2026-12-29. The world is told at a pace.** ([`Sieve`](https://github.com/Eric-Jalal/diorama/blob/0bc4fbf11c0fb474d87a6f382d51b01054a6cadb/crates/feed/src/logs.rs#L23)) A new
fault is told whole, as a stack under the thing that printed it. One that was seen again is
told as itself alone, with its new count. At most ten times a second from one source: a
million lines between two tellings are still one change for each fault that changed.

**D136, 2026-12-29. A number is not a change of shape.** ([`shape`](https://github.com/Eric-Jalal/diorama/blob/0bc4fbf11c0fb474d87a6f382d51b01054a6cadb/crates/model/src/world.rs#L39),
[`update`](https://github.com/Eric-Jalal/diorama/blob/0bc4fbf11c0fb474d87a6f382d51b01054a6cadb/crates/app/src/stage.rs#L253), [`refresh`](https://github.com/Eric-Jalal/diorama/blob/0bc4fbf11c0fb474d87a6f382d51b01054a6cadb/crates/layout/src/layout.rs#L190))
A world counts two things apart. Its shape: what there is and how it stands, which is a
thing, its place, its kind, its name, its status, a link, and the attributes things are
set out and reckoned by. And everything else: a load, a count, any other attribute. The
map is laid out, the single points and the ways in are worked out, and the title counts,
only for a new shape. A number is written where it stands, on the things it changed for
and no others. This holds for every source, not for logs alone: a load that drifts no
longer lays the world out again.

**D137, 2026-12-29. A file of logs is a source.** ([`Logs`](https://github.com/Eric-Jalal/diorama/blob/0bc4fbf11c0fb474d87a6f382d51b01054a6cadb/crates/feed/src/logs.rs#L95)) `--logs FILE`:
each line begins with the key of the thing that printed it, and a tab. `--log KEY=FILE`:
every line is that thing's. The file is read as it grows; a line that is still being
written waits until it is whole. Each file is read on a thread of its own, and any number
of them may be given beside any other source: they meet in the world by the keys they name.

**D138, 2026-12-29. The speed is measured, by the code that is shipped.**
([`the measure`](https://github.com/Eric-Jalal/diorama/blob/0bc4fbf11c0fb474d87a6f382d51b01054a6cadb/crates/feed/tests/logs.rs#L137)) A test that is not run by default sifts four
million lines and prints how fast. The frame benchmark (`--bench`) prints how often the
world was laid out.

## The result

One run of each, on a laptop with Apple silicon, the build the tests use.

| What | Measured |
|---|---|
| Sifting in memory, the lines of 500 things, a fault every 2,000 lines | 17.2 million lines a second, 1,378 MB a second, on one thread |
| The same with a fault every 200 lines | 13.2 million lines a second, 1,039 MB a second |
| From a file to the world: a file of 1,875 MB, 16.1 million lines of 100 pods | 7.95 million lines, 918 MB, in the second second of the run; 15.9 million lines in the world after three |
| A frame of the simulated cluster, 2400 by 1500, 600 frames, no logs | 9.96 ms and 9.62 ms (two runs) |
| The same while that file is read | 8.86 ms |
| Times the world was laid out during the run | 7 without logs, 7 with |
| Revisions of the world during the run | 1,126 without logs, 4,107 with |

The frame did not get slower: the three times lie within what two runs of the same thing
differ by. The world took three thousand more revisions and was not laid out once more for
them.

What was not measured: the frame as it was before this change. By how it was built, each
changed count was a revision and each revision a new layout, at most once in 80 ms.

## Tests

- In `crates/feed/tests/logs.rs`: a reader fed line by line finds what reading the whole
  finds, gives each fault at the line that ends it, and gives a fault that was cut off when
  told the stream has ended; a ledger keeps so many different faults and counts the rest; a
  sieve tells a new fault whole and a thousand more of it as one change that leaves the
  shape of the world as it was; a file is read as it grows, a half-written line waits, and
  a line with no key is nobody's.
- In `crates/model/tests/world.rs`: a load and a count are revisions and not changes of
  shape, and the thing is named once among the touched; a status, a name, the attribute a
  kind is grouped by, the number of copies and the place are changes of shape; what is
  known of a link and what passes along it are not.
- In `crates/app/src/stage.rs`: a thousand changed numbers, with time passing, lay nothing
  out again and move nothing, and what is drawn of the number is the number; a changed
  status lays the world out again.

## The limits

- ~~Nothing is pushed down to a store. The cheapest line is one that is never read, and the
  only way in is a file: there is no reader of a log store that would ask it for the lines
  that matter. That is the step that makes a lake small, and it is not built.~~ Obsolete
  since 2026-12-30: what a store is asked, and how little of it comes over, is in
  [narrow.md](narrow.md) (D142 to D151). The readers of the stores themselves follow it.
- ~~Nothing is kept by time. A count is a count since reading began: no window, no "in the
  last five minutes", no going back. A tree over time would answer such questions in the
  logarithm of the span; there is none.~~ Obsolete since 2026-12-30 for what is read from a
  store: it is read by a stretch of time, a count is the count within it, and a count
  through time is told (D149, D150 in [narrow.md](narrow.md)). Still so for a file of logs,
  whose lines are not taken to say when.
- Only faults are read out of these lines. The refused connections that break a link
  ([proof](../graphics/proof.md)) are read from the simulated cluster's logs, not from a file.
- ~~A stack that a logging library wrapped into one line of JSON is not understood.~~
  Obsolete since 2026-12-29: it is read (D140 in [faults](../graphics/faults.md)).
- One file is read by one thread. Two files are read by two.
- A ledger never forgets, and a thing that is gone keeps its reader.
- One run each, one machine, a small world of 151 solids. How a frame grows with the size
  of the world is another question and is not measured here.
