# Can a lake of logs be read without reading it?

2026-12-30. Q13 of [the research](README.md).

## The question

Faults are read out of logs ([faults](../graphics/faults.md)), and reading them costs no more
than the lines that are read ([volume](volume.md)). But the logs of a running system do not
lie in a file beside the map. They lie in a store: Loki, Elasticsearch, CloudWatch Logs.
Many services write to it at once, it holds weeks, and it is far away. Read at the speed that
was measured for a file, a day of one busy service is still minutes of reading and all of it
has to come over a network first.

Nearly none of it matters. Of a hundred thousand lines a few announce a fault. Can the
store be asked for those alone, and can what is drawn from them be the same as if all of it
had been read?

An answer counts if three things hold: what comes over the wire does not grow with how much
the store holds; the faults found are the faults that reading everything finds; and where
that cannot be had, the map says what it did not read.

## What is known

How the three stores can be asked was read in their own documentation on 2026-12-29, each
claim by one reader and then by a second who looked the page up again. Nothing in this
study was run against a real store: what is measured below is measured against a store held
in memory that answers as the documents say a store does. What the documents say that the
method rests on:

| Store | What it has indexed | What it does with a word | What it counts | The page |
|---|---|---|---|---|
| Loki | the labels of a stream, not its lines | looks through the chunks of the streams the labels picked: "a distributed grep"; a plain word is matched faster than a pattern | a query over lines may be counted through time on the server and summed by label (`count_over_time`, `sum by`); 500 series at most by default | [API](https://grafana.com/docs/loki/latest/reference/loki-http-api/), [log queries](https://grafana.com/docs/loki/latest/query/log_queries/), [labels](https://grafana.com/docs/loki/latest/get-started/labels/) |
| Elasticsearch | every word of a text, cut at word boundaries | answers from the index; a word within a word (`*exception*`) is found by going through the list of words, and a cluster may refuse that (`search.allow_expensive_queries`) | aggregations count on the server by field and by step of time | [search](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/search-search.html), [query DSL](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/query-dsl.html), [composite](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/search-aggregations-bucket-composite-aggregation.html) |
| CloudWatch Logs | nothing of the lines that `FilterLogEvents` uses | filters the events of a group by a pattern and gives the ones that match, 10,000 or 1 MB at a time, the newest first if asked | counting is another service (Logs Insights), asked and answered apart | [FilterLogEvents](https://docs.aws.amazon.com/AmazonCloudWatchLogs/latest/APIReference/API_FilterLogEvents.html), [patterns](https://docs.aws.amazon.com/AmazonCloudWatch/latest/logs/FilterAndPatternSyntax.html), [quotas](https://docs.aws.amazon.com/AmazonCloudWatch/latest/logs/cloudwatch_limits_cwl.html) |

Two things follow. All three can keep the lines that do not match on their side: that is the
whole saving, and none of it has to be invented. And none of them knows what a stack trace
is: a line that matches is one line, and the calls under it are other lines that match
nothing. So the lines that matter cannot simply be asked for. What can be asked for is the
line that announces a fault, and then, by time and by stream, what was printed after it.

Every tool that shows logs has this second step for a person: Grafana's "show context",
Kibana's "surrounding documents". Here a program takes it, and has to decide for itself
when it is worth taking.

## The method

Three questions are put to a store, and a store is anything that answers them
([`Lake`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/lib.rs#L90)):

1. **Count.** How many entries of a stretch of time hold what announces a fault, by the
   thing that printed them and by step of time. The store counts where the lines lie; a few
   numbers come over.
2. **Heads.** Which entries those are: the newest of the stretch, and no more than a set
   number.
3. **Bodies.** For a head, what its stream printed from that moment on: every line, not
   only those that match, and no more than a set number.

The reader of bodies is the reader of whole logs ([`Reader`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/model/src/fault.rs#L210)),
fed real lines in the order they were printed. A fault that is drawn was read exactly as it
would have been out of a file. What the method adds is only the deciding of which bodies to
read, and the counting of what was not read.

To test it there is a lake in memory ([`Memory`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/memory.rs#L16)) that
answers the three questions out of lines it was given, and counts what it hands over. It
answers in one of two ways: narrowly, as a store that can be asked for a pattern and for
where a line begins, or for words only, as a full-text index. The same lines are read whole
by the reader of files, and the two results are compared.

## Decisions

**D142, 2026-12-30. A store is asked three things, and nothing else of it is assumed.**
([`Lake`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/lib.rs#L90)) Count, heads, bodies, as above; with how much may
be asked in a round, and what asking has cost. A store that cannot count says so, and its
heads are counted in its place. Everything else, the rounds, the signs, the window, is
written once against these three and tested against the lake in memory.

**D143, 2026-12-30. What announces a fault is a thrown name printed as a thrown name is.**
([`holds`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/model/src/fault.rs#L142), [`THROWN`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/model/src/fault.rs#L126),
[`PHRASES`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/model/src/fault.rs#L131)) D141 asked for any line that holds
`Exception` or `Error`. Measured on made-up logs in which one line in sixty-four says such a
word in a sentence, eleven of twelve lines that came over announced nothing. A name that
was thrown is not printed anyhow: Java prints the name of the class, then a colon and the
message, or nothing; JavaScript prints the name, then a colon and the message, or a code in
square brackets, or nothing. So a name announces where it ends in `Exception` or `Error`
and is followed by a colon, by ` [`, or by the end of the line; to these are added three
phrases that announce by themselves: `Exception in thread`, `Traceback (most recent call
last):`, `panic: `. Asked of a whole entry, the end of a line may also be written as a
backslash and a letter or as a quote, as it is inside JSON. What is missed is more than
before and is said: a name that ends otherwise, and a name followed by something else.

**D144, 2026-12-30. A head is known by its sign, and one that was heard before is counted and
not read.** ([`sort`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L680), [`Sign`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L123))
The sign of a line is the line without its words that hold a digit
([`sign`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/model/src/fault.rs#L164)): the same fault announced at another time,
for another item, by another thread, has the same sign. For each thing it is remembered
what a sign turned out to be: the announcing line of a fault that is kept, or a line that
announced nothing. A head with a known sign costs nothing more: the fault is counted once
more at that moment, or the head is dropped. Only a head with a sign not heard before is
read on from, and of several such with the same sign one is, and what it gives decides the
others. A sign that announced nothing is looked at again every sixty-fourth time it comes.
So a fault thrown a million times is read once and counted a million times, and the count
is of the lines that announced it. Two places that throw the same name with the same
message count as one fault; a line that says what a fault's announcing line says, with no
calls under it, counts as that fault seen again.

**D145, 2026-12-30. A traceback is known by the line it ends with.**
([`pair`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L618)) Every Python traceback begins with the same
line, so its beginning has no sign that tells one fault from another. Its last line does:
`KeyError: 'acc-991'`. Once a traceback has been read, the sign of its last line is
remembered as the end of that fault. After that, where the first line at the margin after a
beginning, in the same stream and within a second, is such an end, the fault is counted and
neither line is read on from. The rule cannot take one traceback for another: an end always
follows its own beginning directly, so if a traceback ends with a line that did not come as
a head, the next end in the stream has its own beginning before it, and that stands between.
Such a traceback is read every time, one of a thing at a pass.

**D146, 2026-12-30. What follows a head is asked for in three sizes.**
([`PEEK`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L108), [`SHORT`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L111))
Eight lines say whether anything follows a head at all: a line that announced nothing is
settled by them, and so is a short fault. If they end in the middle of a fault, sixty-four
are asked for, which hold most faults whole; if those do too, as many as the budget allows
(three hundred). A head that says by itself that a fault begins, a traceback or a panic, is
asked for sixty-four at once. A store that keeps time to the millisecond may give other
lines of the same moment before the head: where the head is not among the lines with one
after it, more are asked for and nothing is concluded.

**D147, 2026-12-30. Every entry that was read settles the heads in it.**
([`read`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L240), [`take`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L743))
A body holds more than the fault it was asked for: other faults, their causes, lines that
hold a word and announce nothing. Each of these would come, or has come, as a head of its
own. While a body is read it is kept account of which line announced each fault and which
lines at the margin announced nothing, and every such entry is remembered as dealt with, by
its moment and what it says. A head that was counted by its sign before its body was read
is not counted again when the body is. So no fault is counted twice, also where a whole
fault and the next share one millisecond.

**D148, 2026-12-30. A round has a budget, and what it cannot do waits.**
([`round`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L434), [`Budget`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/lib.rs#L63))
A round brings over a thousand heads at most and reads on from twenty-four, the newest
first. Heads that wait for one of their sign to be read are counted as soon as it is. What
is still unknown waits for the next round, up to 4,096 heads; of more, the oldest are given
up and counted as not read. Where a stretch held more heads than a round may bring over,
what is left is read back in later rounds from the moment of the last head that came, the
newest part first, in any round that has room; of more than eight such parts the oldest is
given up, and the count is then said to be the least there was.

**D149, 2026-12-30. What is shown is a stretch of time.**
([`Window`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L20), [`slide`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L846))
Either so much time back from now, moving on with it, or from one moment to another,
standing still. A store has not yet got what was printed just now, so what is asked for
ends ten seconds before now, on a whole second. The first asking reads the stretch back
from its end; after it the store is followed forward from where the last round stopped. A
body is read two seconds beyond the end of what was asked, so that a fault that began just
before it is read whole; a fault that begins beyond it belongs to the next round and is
left for it. Each fault says when it was first and last seen. Where the stretch moves, what
lies behind it is let go: a fault's count is its count within the stretch, and a fault not
seen within it is taken out of the world.

**D150, 2026-12-30. A count through time is something a source can say.**
([`Tally`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/model/src/when.rs#L11), [`tally`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L910))
For each thing, a count in every step of the stretch: of a pod, the lines the store counted;
of a fault, the times it was seen. A step is the shortest round length of time that makes
no more than ninety steps of the stretch: ten seconds for a quarter of an hour, twenty
minutes for a day. It travels as a new event, `tally`, which any source may send; and a
source may be asked for another stretch with a new question, `window`
([`Request::Window`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/model/src/source.rs#L16)). Moments on the wire are
milliseconds since 1970: a number every language reads exactly. They are written and read
with a calendar of thirty lines ([`moment`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/model/src/when.rs#L93)) and no library.

**D151, 2026-12-30. A store that does not answer changes nothing.**
A round in which the store does not answer what is new fails whole and is asked again by
the next: nothing is counted twice and nothing is lost, by test. A store that stops
answering in the middle of a round has what was read of it told, with what it said; the
heads that were not read on from wait. And since a world may lose what it was told, when
the pod a fault is of goes and comes again, every fault is told whole again every sixteen
rounds; a world that has it ignores it.

## What each step costs

| Step | What comes over | What the store does | Grows with |
|---|---|---|---|
| Count | a number for each thing and step that has any | counts matching lines of the stretch | things that have faults, not lines |
| Heads | the lines that announce, a thousand a round at most | finds matching lines of the stretch | lines that announce |
| A head with a known sign | nothing more | nothing more | nothing |
| A head with a new sign | eight lines; sixty-four more if a fault begins; three hundred if it is long | reads one stream for a moment | different faults, not how often they are thrown |
| Telling the world | a fault that changed, whole | | faults that changed |
| A frame | | | nothing that is logged ([volume](volume.md)) |

What the store itself has to do is its own affair and differs: Loki looks through every
chunk of the streams that were picked for the stretch, in parallel; an index of words looks
words up. Narrowing the stretch and the streams is what makes that small, and is what a
window and a selector are for.

## The result

Measured once, on this laptop, against the lake in memory
([`how_much_of_a_lake_comes_over`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/tests/narrow.rs#L493), run with
`--ignored --nocapture`). The lake: 200 streams of 10,000 lines each, one stream in ten
throwing a fault about once in 4,000 lines, one stream flooding with a fault every dozen
lines, six different faults in four languages, and one line in sixty-four holding a word
that announces and being no fault. The budgets are those a round has by default.

| | Asked narrowly | Asked for words only |
|---|---|---|
| Held by the store | 2,000,000 entries, 61,106,991 bytes | the same |
| Came over | 2,992 entries, 113,182 bytes | 34,482 entries, 1,897,963 bytes |
| That is | 1 entry in 668, 1 byte in 540 | 1 entry in 58, 1 byte in 32 |
| Askings, in rounds | 57, in 3 | 89, in 33 |
| Heads | 906: 548 counted by their sign, 97 that announced nothing | 32,345: 548 by their sign, 31,536 that announced nothing |
| Read on from | 55 times, 2,086 lines | the same |
| Faults | 55 in 19 things | the same |
| The same as reading all of it | yes | yes |

The saving of the first column over the second is what D143 and a store that can be asked
where a line begins are worth: an index of words gives every line with the word in it, and
the difference is sorted out here, one look at a line each. In both, what was read on from
is the same 55 bodies: the number of different faults, in a lake where faults were thrown
some 900 times.

That the faults are the same is not only measured once but held by tests, on other lakes
made from other numbers: standing still and followed as they are printed with two seconds
between rounds, from stores asked narrowly and for words only, with budgets so small that
rounds leave work for the rounds after them, with two streams of one thing, and with every
line of a fault in one millisecond.

## Tests

In [`crates/lake/tests/narrow.rs`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/tests/narrow.rs):

- Asked narrowly, a lake gives the faults that reading all of it gives: twelve lakes of
  three streams of 20,000 lines, half of them asked for words only; and less than a tenth
  of the entries is handed over.
- Followed as it is printed, the same: six lakes, two containers of one pod and another pod,
  a round every two seconds, two to four bodies a round.
- A fault thrown three thousand times with another number in it each time, and another
  fault once in the middle: both found, all three thousand counted, four bodies at most.
- A traceback seen again is known by the line it ends with: 1,500 tracebacks of three
  kinds, one of which ends with a line that holds none of the words, counted as reading all
  of it counts them, with fewer than eighty bodies.
- Heads that wait for one of their kind are counted when it is read: sixty pods, three
  faults each, five bodies a round, no head given up.
- What cannot be read in one round waits for the next, the newest first. Of more heads than
  may be brought over at once the rest is read back in later rounds, for a store that
  counts and for one that cannot.
- A fault longer than is first asked for is asked for again and read whole: 150 calls, three
  askings, 1 + 8 + 64 + 152 entries.
- An entry that holds the whole fault, as a line of JSON or as lines a shipper joined, is
  read as it is and nothing is read on from.
- Entries of one moment are neither lost nor counted twice.
- A window that follows now reads on, says when a fault was first and last seen, and lets
  go of what is behind it; another window takes back what was read of the one before.
- A store that does not answer changes nothing and is asked again; one that stops in the
  middle of a round has what was read of it told.

In `crates/model/tests/fault.rs`: a name announces where it is followed as a thrown name is
printed, in a line, in an entry of several, and wrapped in JSON; the same word in a sentence
announces nothing. In `crates/model/tests/when.rs`: moments written and read, every day of
four centuries there and back.

## The limits

- ~~**No real store was asked.** The lake in memory answers as the documents say a store
  does. Whether Loki, Elasticsearch and CloudWatch answer so is a matter for the readers of
  each, which are not in this change.~~ Obsolete since 2026-12-30 in its last part: the
  readers of the three are written and tested against stores made up for them (below). No
  real store has been asked still.
- **What the store has to do is not measured.** A count and a search over a stretch cost
  the store what they cost; that is small where the stretch and the streams are narrow, and
  not otherwise. The lake in memory looks through everything each time and says so.
- **The count of a fault is the count of the lines that announced it** (D144). It is right
  where each throw prints its announcing line once. It joins two places that throw the same
  name with the same message; it counts a bare line that says the same.
- **A traceback longer than three hundred lines is not read**, and one that ends with a
  line that holds none of the words is read every time and never counted by pairing.
- **Sixteen different faults are kept for a thing**, as in the reading of files; further
  ones are counted as others.
- **Ten seconds are allowed for a line to reach the store.** A line that arrives later than
  that, while the store is followed, is not seen: nothing is asked for twice.
- **What announces is narrower than what the reader reads** (D143). A Java or Node fault
  whose announcing line names it otherwise is in the store's count of nothing and is found
  only if a body that was read for another reason holds it.

## Added 2026-12-30: the three stores

The method was written against three questions and a store in memory. Here are the readers
of the stores themselves: Loki, Elasticsearch and CloudWatch Logs, each asking those three
questions in its store's own terms, and the command line for them.

```
diorama --kube prod --loki https://loki.example.com --tenant team-a --auth LOKI_PROOF
diorama --kube prod --elastic https://es.example.com:9200 --auth ES_PROOF --since 2h
diorama --kube prod --cloudwatch eu-north-1 --profile reader
diorama --kube prod --loki http://localhost:3100 --from 2026-12-29T10:00:00Z --to 2026-12-29T11:00:00Z
```

**D152, 2026-12-30. A reader makes calls and reads answers as plain values; one wire carries
them.** ([`Wire`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/http.rs#L45), [`Http`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/http.rs#L110)) A store's reader is written without a
network in it: it builds a call (a method, an address, headers, a body) and reads an answer
(a number and a text). So every reader is tested by looking at the calls it makes and by
giving it answers, and the same reader runs over the real wire. The wire speaks HTTP with
TLS by the certificates the machine trusts, waits half a minute for an answer, takes at
most 32 MiB of one, sends several calls at a time (four; one for CloudWatch), and does not
follow an answer that sends it elsewhere: a store is asked where it was said to be.

**D153, 2026-12-30. Who asks is always named, and no secret travels in the clear.**
([`refused`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/http.rs#L88), [`proof`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/http.rs#L65), [`lakes`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/app/src/main.rs#L187))
As a cluster is named by its context and never taken to be whichever is current, the keys
that sign for CloudWatch are named: `--profile NAME` for a profile of the shared credentials
file, or `--profile env` for the variables every Amazon tool reads. There is no silent
choice: a laptop holds more identities than one. What proves who asks Loki or Elasticsearch
is given as the name of a variable (`--auth LOKI_PROOF`) and never on the command line,
where every program on the machine can read it. And a call that carries such a thing over
plain http to another machine is not sent at all; to this machine itself, as through a
forwarded port, it is.

**D154, 2026-12-30. A line is of the thing a key names.** ([`Template`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/ask.rs#L8))
A store knows a line by labels or fields; the world knows a pod by a key. `--as` gives the
key with the store's names in braces: `k8s/prod/pod/{namespace}/{pod}`. With one cluster
shown, that is what is taken unless something else is said; with more, it has to be said. A
line that has no value for a name is of nothing that is shown. A fault whose pod is not in
the world waits for it (D139).

**D155, 2026-12-30. Loki is asked for a pattern, and keeps back what announces nothing.**
([`pattern`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/loki.rs#L53), [`within`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/loki.rs#L61), [`counting`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/loki.rs#L231), [`indexed`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/loki.rs#L171))
Loki can be asked exactly what D143 says: the lines that match
`(Exception|Error)(:| \[|\\[nr]|"|\s*\n|\s*$)|Exception in thread|Traceback \(most recent call last\):|panic: `
and do not begin set in from the margin or as a cause (`^([ \t]|Caused by: |Wrapped by: )`).
That the pattern finds exactly what `holds` finds is a test, on five thousand made-up lines.
- The count is `sum by (namespace, pod) (count_over_time(… [10s]))`, the labels being those
  of the key. Loki's documents do not say which end of the counted length of time is left
  out. So each step is asked for at the nanosecond before its end: then it is counted from
  its beginning up to and not including its end whichever end Loki leaves out. A step that
  is cut by the stretch is asked for by itself; the whole ones in one asking. That a count
  asked for in pieces is the count asked for at once is a test.
- What a stream printed is asked for by the labels the stream is indexed under, which pick
  chunks. A line comes back with more labels than those: what was written beside it, which
  picks nothing. Which is which, Loki says stream by stream when asked for its series: it
  is asked once, and again when a line comes that fits none. What is beside the line and
  tells one pod from another is filtered by. If Loki will not say, the selector that was
  given picks and everything that tells is filtered by: slower for Loki, and as right.
- If more things have faults than Loki counts apart in one query (500 series by default),
  it is not asked to count again and the heads are counted in its place.
- Loki says in each answer how many bytes it looked through. That is kept, as what the
  asking cost the store.

**D156, 2026-12-30. Elasticsearch is asked for words, and what announces nothing is dropped
here.** ([`announcing`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/elastic.rs#L156), [`Fields`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/elastic.rs#L17), [`order`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/elastic.rs#L186), [`read`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/elastic.rs#L237))
An index of words cannot be asked where a line begins or what follows a word, and it
writes every word small. So it is asked for lines in which a word holds `exception` or
`error` (a thrown name is one word to it, dots and all), or the phrase of a traceback or a
panic, or which have a field that carries the calls of a fault. It gives more than Loki
would: the line of the logger that says `ERROR`, the cause. One look at each sorts them out.
- The count is a composite aggregation by the fields of the key and by step of time, a
  thousand pairs to a page, ten pages at most; beyond that it is said to be the least there
  is.
- One container is read on from a moment by the fields that are kept whole, in the order of
  the moment (to the nanosecond where the store keeps it so), then of the line's place in
  its file where the shipper wrote one, then of storing. Without the second, a store that
  keeps time to the millisecond could give the calls of a fault in any order.
- How things are named depends on who shipped them: `--fields ecs` (Filebeat, Elastic
  Agent: `kubernetes.pod.name`, `message`) or `--fields fluent` (Fluent Bit, Fluentd:
  `kubernetes.pod_name`, `log`, each text with a twin kept whole under `.keyword`).
- An answer in part is no answer: a search that ran out of time or lost a shard would be
  taken for all there is, so it fails and is asked again.

**D157, 2026-12-30. CloudWatch is asked for a filter, signed, seldom, and is not asked to
count.** ([`pattern`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/cloudwatch.rs#L44), [`heads`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/cloudwatch.rs#L180), [`of_stream`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/cloudwatch.rs#L54), [`sign`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/src/sigv4.rs#L88))
`FilterLogEvents` with the pattern `%Exception|Error|Traceback|panic:%`: its patterns have
no way to group, so it is asked for the words and gives more, as an index of words does. A
page may be empty and not the last; five pages are asked for at most in one asking, the
newest first where CloudWatch will (for a stretch that begins in 2024 or later). One log
stream is read on from a moment with `GetLogEvents`.
- It is not asked to count. Counting there is Logs Insights: another service, asked and
  answered apart and metered by what it scans. So the heads are counted as they come, and
  the count is said to be the least there is until all have come.
- A line is of the pod its event names (`kubernetes.pod_name`, as the shipper of Container
  Insights writes it) or, where the event is a bare line, of the pod the name of its stream
  names: the stream is called after the container's file on the node.
- Every call is signed by Signature Version 4, written here in eighty lines over the
  hashing the program already has for TLS. It gives the key of the published example of
  deriving one, and the signature of the published test `get-vanilla`.
- An account is allowed five to twenty-five such calls a second, depending on the Region,
  and that cannot be raised. So a round reads on from six heads, one after another, and
  rounds are five seconds apart.

**D158, 2026-12-30. Each reader is tested against a store made up for it that reads what it is
sent.** ([Loki](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/tests/common/loki.rs#L19), [Elasticsearch](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/tests/common/elastic.rs#L16),
[CloudWatch](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/tests/common/cloudwatch.rs#L12)) Not canned answers: the made-up Loki parses the
query, picks streams by their indexed labels alone, and runs the pattern it was given; the
made-up Elasticsearch cuts texts into words as an index does and evaluates the search; the
made-up CloudWatch works every signature out again from the secret and refuses another, and
pages as it is documented to, empty pages among them. So a reader that asked for the wrong
thing would get the wrong lines, and the test that compares with reading everything would
fail. One of them also runs behind a real socket, with the real wire in front of it. And
there is a made-up Loki to run by hand ([`made-up-loki`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/examples/made-up-loki.rs#L44)),
which holds lines for the pods it is told of and goes on printing:

```
diorama --plain --dump 1 | cargo run -p diorama-lake --example made-up-loki -- 3100
diorama --plain --loki http://127.0.0.1:3100
```

Run so, the program as it is built put ten faults on pods of the simulated cluster, each
with its count and when it was first and last seen.

### What the documents say, store by store

Read on 2026-12-29, each claim by a reader and then by a second one who fetched the page
again. What the code rests on, with the page it is from; and what the pages did not say.

**Loki** ([HTTP API](https://grafana.com/docs/loki/latest/reference/loki-http-api/),
[log queries](https://grafana.com/docs/loki/latest/query/log_queries/),
[labels](https://grafana.com/docs/loki/latest/get-started/labels/),
[structured metadata](https://grafana.com/docs/loki/latest/get-started/labels/structured-metadata/),
[configuration](https://grafana.com/docs/loki/latest/configure/),
[multi-tenancy](https://grafana.com/docs/loki/latest/operations/multi-tenancy/))
- `GET /loki/api/v1/query_range` takes `query`, `limit` (100 unless said), `start`, `end`,
  `step` and `direction` (backward unless said). Moments are nanoseconds since 1970. A line
  at `start` is given, a line at `end` is not.
- Lines come as `data.result[].values`, each a pair of the moment as a text of nanoseconds
  and the line, under the labels of their stream. Counts come as pairs of seconds as a
  number and the count as a text; one moment's under `value`, several under `values`.
- `|=`, `!=`, `|~`, `!~` filter lines, and a line has to pass all that are chained. A
  pattern is Go's RE2, matches anywhere in the line, and minds capitals. In backticks
  nothing needs escaping.
- Labels are indexed; lines are not. A filter on lines is "a distributed grep" over the
  streams the selector picked, and a plain word is matched faster than a pattern.
- What is written beside a line comes back among its labels and can be filtered by, after
  the selector.
- `GET /loki/api/v1/series` gives the label sets of the streams a selector picks.
- An answer carries `data.stats.summary.totalBytesProcessed`.
- By default a query gives 5,000 lines at most and a count 500 series at most; a tenant
  has to be named in `X-Scope-OrgID`, and a call without one is refused with 401 and `no
  org id`. Loki has no way of its own to tell who asks: a proxy before it does.
- Not said: which end of a counted length of time is left out; whether `limit` is of all
  streams together; whether what Loki says when it refuses is a text or JSON.

**Elasticsearch** (the pages of 8.19, which say they are no longer updated:
[search](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/search-search.html),
[bool](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/query-dsl-bool-query.html),
[sort](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/sort-search-results.html),
[wildcard](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/query-dsl-wildcard-query.html),
[query DSL](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/query-dsl.html),
[composite](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/search-aggregations-bucket-composite-aggregation.html),
[text](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/text.html),
[Filebeat's fields](https://www.elastic.co/guide/en/beats/filebeat/8.19/exported-fields-kubernetes-processor.html),
[Fluent Bit's output](https://docs.fluentbit.io/manual/pipeline/outputs/elasticsearch))
- In a `bool` with a `filter`, none of what `should` hold has to unless
  `minimum_should_match` says so.
- A number given as a bound of a date is milliseconds since 1970.
- A sort may name a field that some index has not (`unmapped_type`), and may ask for the
  moment in nanoseconds (`numeric_type: date_nanos`); `_doc` is the order of storing.
- `wildcard` matches a word of the text, not the text; `case_insensitive` exists since
  7.10; a pattern that begins with a star is slow; and where
  `search.allow_expensive_queries` is off it is refused.
- A text cannot be counted by or sorted by; its twin that is kept whole can.
- A composite aggregation takes sources of terms and of a date histogram with a fixed
  interval in seconds, a size, and `after`; it gives `after_key` while there is more. Its
  page calls it expensive.
- The privilege `read` on an index is enough to search it. A key is sent as
  `Authorization: ApiKey …`.
- What goes wrong comes as `error.type` and `error.reason`; an answer may say `timed_out`
  or count failed shards.
- Filebeat writes `kubernetes.namespace`, `kubernetes.pod.name`,
  `kubernetes.container.name` (kept whole) and `log.offset`, the place of a line in its file.
- Not verified: how exactly a text is cut into words and that they are written small (the
  page gives the rule's name and one example); the names Fluent Bit gives the pod's fields
  (read in a summary only); OpenSearch, whose pages did not come through at all.

**CloudWatch Logs** ([FilterLogEvents](https://docs.aws.amazon.com/AmazonCloudWatchLogs/latest/APIReference/API_FilterLogEvents.html),
[GetLogEvents](https://docs.aws.amazon.com/AmazonCloudWatchLogs/latest/APIReference/API_GetLogEvents.html),
[patterns](https://docs.aws.amazon.com/AmazonCloudWatch/latest/logs/FilterAndPatternSyntax.html),
[quotas](https://docs.aws.amazon.com/AmazonCloudWatch/latest/logs/cloudwatch_limits_cwl.html),
[signing](https://docs.aws.amazon.com/IAM/latest/UserGuide/reference_sigv-create-signed-request.html),
[Container Insights](https://docs.aws.amazon.com/AmazonCloudWatch/latest/monitoring/Container-Insights-setup-logs-FluentBit.html))
- Both calls are a `POST` of JSON to `/` with `X-Amz-Target: Logs_20140328.` and the name
  of the call, and `Content-Type: application/x-amz-json-1.1`.
- `FilterLogEvents`: moments are milliseconds and both ends of the stretch are part of it;
  10,000 events or 1 MB to a page; a page may be empty or in part and still not be the
  last, which only a page with no `nextToken` is; the oldest come first unless
  `startFromHead` is false, which is allowed for a stretch that begins in 2024 or later.
- `GetLogEvents`: the beginning of the stretch is part of it, the end is not; the newest
  come first unless `startFromHead` is true.
- A pattern minds capitals. One in percent signs is a regular expression of a small kind:
  no parentheses.
- An account may make 25 calls of `FilterLogEvents` a second in one Region, 10 in most, 5
  in some; of `GetLogEvents` 25, 10 in some, 30 in one. Neither can be raised.
- To count is Logs Insights (`StartQuery`), whose moments are seconds, whose answer is
  fetched apart, and which the free allowance names as "data scanned by Logs Insights
  queries".
- The shipper of Container Insights writes to `/aws/containerinsights/` the cluster's name
  `/application`.
- Not said on the pages read: what the body of a refusal looks like; the shape of an event
  the shipper writes; whether a word of a pattern has to be a whole word; how soon an event
  can be found after it was sent; and no worked example of a signature. The two that the
  signing is tested with are the published key derivation and test suite, worked out again
  here by a second program.

### Tests added

- [`loki.rs`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/tests/loki.rs): the pattern is what `holds`; asked through Loki a lake gives
  what reading all of it gives, standing still (six lakes, the pod's name a label or
  written beside the line, Loki saying its series or not) and followed; what is asked, word
  for word; a count in pieces is the count at once, in steps of one second to a minute;
  what Loki refuses is said, and what it cannot count is counted here.
- [`elastic.rs`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/tests/elastic.rs): the same, fed by either shipper, to the millisecond or the
  nanosecond; an event that carries its calls is found by that; what is asked, as the JSON
  it is; a count in pieces and in pages; what is refused or answered in part.
- [`cloudwatch.rs`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/tests/cloudwatch.rs): the same through small and empty pages, wrapped
  events and bare lines; what is asked and how it is signed; a wrong secret, a wrong
  Region, a missing group, too many calls.
- [`sigv4.rs`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/tests/sigv4.rs): the published key and signature; keys from variables and from
  a profile, never printed; no secret in the clear; a key made of labels.
- [`http.rs`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/tests/http.rs): over a real socket, calls together and each answer in its
  place; a wait that ends and a wire that is good after it; no following elsewhere; a lake
  through Loki over the real wire, every byte accounted for.
- [`follow.rs`](https://github.com/Eric-Jalal/diorama/blob/94b9b15c9094667639494d7df554705010c66c63/crates/lake/tests/follow.rs): a lake as a source tells faults and counts, shows another
  stretch at once when asked, and says when its store fails.

### The limits, added

- **No real Loki, Elasticsearch or CloudWatch was asked.** None is on this machine, and to
  fetch one is a download nobody approved yet. Everything above is true of stores made up
  from the documents. Where the documents are silent, as on which end of a count Loki
  leaves out, the code is written so as not to depend on it; where they were read wrongly,
  the made-up store is wrong the same way and only a real one will tell.
- **OpenSearch is not known to work.** It shares the search API as far as is used here,
  but its pages could not be read.
- **No proxy.** The wire goes straight to the store.
- **TLS without a key exchange that holds against a quantum computer:** the ciphers are
  those built in for clusters, and that one needs another library.
- **Elasticsearch may refuse.** Where `search.allow_expensive_queries` is off, a word
  within a word cannot be searched for; it is said, and nothing else is tried.
- **CloudWatch counts are counts of what came**, and its pattern is the widest of the three.
- **The moment is `@timestamp`** in Elasticsearch, and nothing else.
- **A refused connection is not read out of a store.** The fifth rung of a link's proof
  ([proof](../graphics/proof.md)) still comes from the simulated cluster alone.
