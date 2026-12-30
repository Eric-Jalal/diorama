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
claim checked twice against its page. Nothing in this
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
backslash and a letter or as a quote, as it is inside JSON (since 2026-12-30 with any number
of backslashes, as in a line that was wrapped twice: D163 in [faults](../graphics/faults.md)). What is missed is more than
before and is said: a name that ends otherwise, and a name followed by something else.

**D144, 2026-12-30. A head is known by its sign, and one that was heard before is counted and
not read.** ([`sort`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L680), [`Sign`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L123))
The sign of a line is the line without its words that hold a digit (since 2026-12-30 the name
of what was thrown is kept, digits and all: D163 in [faults](../graphics/faults.md))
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
settled by them, and so is a short fault. ~~If they end in the middle of a fault, sixty-four
are asked for, which hold most faults whole; if those do too, as many as the budget allows
(three hundred).~~ Obsolete since 2026-12-30: more is asked for only where they end in the
middle of the head's own fault, or under a line that announces among lines set in (D161
below); the sizes are the same. A head that says by itself that a fault begins, a traceback or a panic, is
asked for sixty-four at once. A store that keeps time to the millisecond may give other
lines of the same moment before the head: where the head is not among the lines with one
after it, more are asked for and nothing is concluded.

**D147, 2026-12-30. Every entry that was read settles the heads in it.**
([`read`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L240), [`take`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L743))
A body holds more than the fault it was asked for: other faults, their causes, lines that
hold a word and announce nothing. Each of these would come, or has come, as a head of its
own. While a body is read it is kept account of which line announced each fault and which
lines at the margin announced nothing, and every such entry is remembered as dealt with, ~~by
its moment and what it says~~ (obsolete since 2026-12-30: by its moment, what it says, and which
of those that say the same it is, D159 below; and for how long it is remembered, D160). A
head that was counted by its sign before its body was read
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
given up, ~~and the count is then said to be the least there was~~. Obsolete since
2026-12-30: that was so only of a store that cannot count; what was given up is said for
every store now, and only while it lies in the stretch (D162 below).

**D149, 2026-12-30. What is shown is a stretch of time.**
([`Window`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L20), [`slide`](https://github.com/Eric-Jalal/diorama/blob/8db14b0869cdb3b32d66cd28a14c1985b4e27d30/crates/lake/src/narrow.rs#L846))
Either so much time back from now, moving on with it, or from one moment to another,
standing still. (Since 2026-12-30: asked for by a program with moments no clock holds, the
nearest between 1970 and 2200 are taken; before, the arithmetic of the stretch ran over.) A store has not yet got what was printed just now, so what is asked for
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
Since 2026-12-30 a day its month does not have is no day, where it was moved on into the next
month; and a moment beyond the year 2200 is refused on the command line, since a store's
clock does not hold it.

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
~~some 900 times~~ 603 times. (Obsolete since 2026-12-30: the first figure was an estimate; the
measurement now counts them and prints the number.)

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
- Added 2026-12-30: ~~**the count through time is told and not yet drawn.** A source says it
  (D150); nothing on the screen shows it.~~ Obsolete since 2026-12-30: it is drawn as a strip of
  time (D166 below).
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
them.** ([`Wire`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/http.rs#L45), [`Http`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/http.rs#L53)) A store's reader is written without a
network in it: it builds a call (a method, an address, headers, a body) and reads an answer
(a number and a text). So every reader is tested by looking at the calls it makes and by
giving it answers, and the same reader runs over the real wire. The wire speaks HTTP with
TLS by the certificates the machine trusts, waits half a minute for an answer, takes at
most 32 MiB of one, sends several calls at a time (four; one for CloudWatch), and does not
follow an answer that sends it elsewhere: a store is asked where it was said to be.

**D153, 2026-12-30. Who asks is always named, and no secret travels in the clear.**
([`refused`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/http.rs#L90), [`proof`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/http.rs#L65), [`lakes`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/app/src/main.rs#L200), [`of_profile`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/sigv4.rs#L36))
As a cluster is named by its context and never taken to be whichever is current, the keys
that sign for CloudWatch are named: `--profile NAME` for a profile of the shared credentials
file, or `--profile env` for the variables every Amazon tool reads. There is no silent
choice: a laptop holds more identities than one. What proves who asks Loki or Elasticsearch
is given as the name of a variable (`--auth LOKI_PROOF`) and never on the command line,
where every program on the machine can read it. And a call that carries such a thing over
plain http to another machine is not sent at all; to this machine itself, as through a
forwarded port, it is.
- This machine is `localhost` and the loopback numbers, and nothing else. A longer name
  that ends in `.localhost` is looked up like any other name and may be answered by another
  machine.
- A name and a password written into the address itself are refused: they would be said
  again in every error, and stand in the list of what runs on the machine.
- In the credentials file a profile begins at a line that begins with a bracket, whatever
  follows the name on it. Read otherwise, the keys under a name with a note after it were
  the keys of the profile before: asked for one profile, the keys of another signed.

**D154, 2026-12-30. A line is of the thing a key names.** ([`Template`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/ask.rs#L8))
A store knows a line by labels or fields; the world knows a pod by a key. `--as` gives the
key with the store's names in braces: `k8s/prod/pod/{namespace}/{pod}`. With one cluster
shown, that is what is taken unless something else is said; with more, it has to be said. A
line that has no value for a name is of nothing that is shown. A fault whose pod is not in
the world waits for it (D139). A second store of a kind is named apart (`loki 2`), and so
are its faults: two stores that hold the logs of one pod do not write over each other.

**D155, 2026-12-30. Loki is asked for a pattern, and keeps back what announces nothing.**
([`pattern`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/loki.rs#L65), [`within`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/loki.rs#L73), [`count`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/loki.rs#L344), [`container`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/loki.rs#L169), [`indexed`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/loki.rs#L212))
Loki can be asked exactly what D143 says: the lines that match
`(Exception|Error)(:| \[|\\+[nr]|\\*"|\s*\n|\s*$)|Exception in thread|Traceback \(most recent call last\):|panic: `
and do not begin set in from the margin or as a cause (`^([ \t]|Caused by: |Wrapped by: )`).
That the pattern finds exactly what `holds` finds is a test, on five thousand made-up lines.
- The count is `sum by (namespace, pod) (count_over_time(… [10s]))`, the labels being those
  of the key. Loki counts the lines of a length of time that ends at the moment it is asked
  for, and before it counts through time it moves the beginning of what was asked down and
  its end up onto multiples of the step. So whole steps are asked for at their ends, which
  are multiples of the step to begin with, and a number that comes for a step that was not
  asked for is dropped. The end is asked for a nanosecond late: the last step is then
  counted whether Loki takes the end of an asking as part of it or not. A step that is cut
  by the stretch is asked for by itself, at its own end and with its own length, to the
  millisecond: asked for as a whole second, a shorter piece reached back into the piece
  before it.
- Which end of a counted length Loki leaves out, its documents do not say. Whichever it is,
  it is the same for every piece, and the pieces lie end to end: every line is counted in
  exactly one of them. A line printed exactly on the edge between two steps may be counted
  in the one beside its own.
- A container is known by the labels the key is made of and those that tell containers
  apart (`container`, or `container_name` or `k8s_container_name` as other shippers call
  it, `stream`, `filename`). A line comes back with more than these: what
  was written beside it, some of it the line's own alone, as the level Loki guessed for it
  or the trace it belongs to. Two lines of one container are of one container whatever
  else stands beside them.
- What a container printed is asked for by labels its stream is indexed under, which pick
  chunks. Which of a line's labels those are, Loki says stream by stream when asked for
  its series: it is asked once, and again when a line comes that fits none. Where
  everything the key is made of is indexed, the labels that tell a container pick it and
  no other label does: one container's lines may lie in several streams, told apart by a
  label that differs from line to line, as a level that a shipper made a label, and picked
  by the level of the line that announces, the calls under it would not come. What the
  selector that was given says is held to as well: one Loki may hold two clusters with a
  pod of one name in each, told apart by nothing else. A label whose name begins with two
  underscores is Loki's own, as the one that cuts a busy stream into several, and is not
  picked by either. Where the key is made of something written beside the line, or of no
  label at all, the labels of the head's own stream pick, and what tells one container
  from another is filtered by. If Loki will not say, the selector that was given picks and
  everything that tells is filtered by: slower for Loki, and as right.
- What was given after the selector to pick streams by, a parser or a filter, is kept when
  a container is read on from: it may make the very labels the key is built from. Where
  the selector ends is read as LogQL writes it: a value stands in double quotes or in
  backticks, and a brace inside one closes nothing.
- What Loki told of its streams is kept for twenty thousand of them; past that all is let
  go of and asked for again.
- Asked for the newest first, Loki gives each stream's lines the newest first; they are
  turned round, so that the lines of one moment are handed on in the order printed.
- If more things have faults than Loki counts apart in one query (500 series by default),
  it is not asked to count again and the heads are counted in its place.
- Loki says in each answer how many bytes it looked through. That is kept, as what the
  asking cost the store.

**D156, 2026-12-30. Elasticsearch is asked for words, and what announces nothing is dropped
here.** ([`announcing`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/elastic.rs#L227), [`Fields`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/elastic.rs#L17), [`picked`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/elastic.rs#L255), [`order`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/elastic.rs#L263), [`read`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/elastic.rs#L354))
An index of words cannot be asked where a line begins or what follows a word, and it
writes every word small. So it is asked for lines in which a word holds `exception` or
`error` (a thrown name is one word to it, dots and all), or the phrase of a traceback or a
panic, or which have a field that carries the calls of a fault. It gives more than Loki
would: the line of the logger that says `ERROR`, the cause. One look at each sorts them out.
- Only lines that are of a thing are asked for: every field the key is made of has to be
  there. A store holds the lines of hosts and of other services too; given their place on
  a page and dropped here, a page of them looked like the end of the stretch.
- The count is a composite aggregation by the fields of the key and by step of time, a
  thousand pairs to a page, ten pages at most; a page that is not full is the last; beyond
  ten pages the count is said to be the least there is.
- One container is read on from a moment by the fields that are kept whole, in the order of
  the moment (to the nanosecond where the store keeps it so), then of the line's place in
  its file where the shipper wrote one, then of storing. Without the second, a store that
  keeps time to the millisecond could give the calls of a fault in any order. Asked for
  the newest first, the lines of one moment come in reverse and are turned round.
- How things are named depends on who shipped them: `--fields ecs` (Filebeat, Elastic
  Agent: `kubernetes.pod.name`, `message`) or `--fields fluent` (Fluent Bit, Fluentd:
  `kubernetes.pod_name`, `log`, each text with a twin kept whole under `.keyword`). A name
  in the key that is none of the known ones is taken to be a field itself: it is read under
  its name without a twin's ending, whatever the index is taken to be, and counted and
  picked by its twin where the index has twins. A key that names a twin says that the
  index has twins: the container and the namespace are then picked by theirs too, where
  picked by the text a name that an index of words cuts in two would find nothing.
- A moment is handed on to the millisecond, also of a store that keeps it finer. A stretch
  is asked for by milliseconds, and a moment known finer than it can be asked for could
  not be asked for again: a millisecond with more lines than a page was asked for in every
  round without end. The order within a millisecond is the store's.
- What a stored line says is what was printed, or what a program was told to say; which,
  the shipper's way of storing tells. What stands under `log` is what was printed, as the
  runtime wrote it down (Fluent Bit, Fluentd); what stands under `message` beside a `log`
  that is gone is then a logger's message. Filebeat carries a printed line on under
  `message`: a line, or the lines it says it joined (`log.flags` holds `multiline`). What
  holds a line end without that flag was not read as one line, and what has a level beside
  it (`log.level`, `level` and the like) is a logger's event that something took apart:
  both are what a program was told to say, by anybody. That is handed on as a message,
  which is one line whatever is written in it and is not looked into (D164).
- The calls of a fault are looked for beside what is said: under the name the shipper
  writes them (`error.stack_trace`) and under every name a logger gives them in its line
  (D140), which is where they stand once that line was taken apart. Two of those names
  (`stack`, `exception`) are too plain to ask a store by, and are read where they stand
  beside a line that came for another reason.
- An answer in part is no answer. Elasticsearch is told not to give one
  (`allow_partial_search_results=false`); and an answer that ran out of time, lost a shard,
  or came of fewer shards than there are, fails and is asked again.

**D157, 2026-12-30. CloudWatch is asked for a filter, signed, seldom, and is not asked to
count.** ([`pattern`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/cloudwatch.rs#L73), [`back`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/cloudwatch.rs#L273), [`bodies`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/cloudwatch.rs#L439), [`of`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/cloudwatch.rs#L369), [`of_stream`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/cloudwatch.rs#L86), [`sign`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/sigv4.rs#L90))
`FilterLogEvents` with the pattern `%Exception|Error|Traceback|panic:%`: its patterns have
no way to group, so it is asked for the words and gives more, as an index of words does. Of
signs such a pattern may hold a few that its documents list, the colon among them and no
space. One log stream is read on from a moment with `GetLogEvents`.
- A page of events may be empty and not the last, and CloudWatch does not say how far a
  page that came empty has looked; a token to go on by is good for the stretch it came of.
  So the newest of a stretch are asked for a length of time after another, from its end
  back, each looked through whole: then it is known how far back the looking has come,
  whatever was found, and the next asking begins there. A length that five pages do not
  look through is halved; one that took few is doubled; the length that fits is kept. One
  asking spends fifty pages. A millisecond cannot be made shorter and is given all of
  them, in an asking of its own if it was reached with pages already spent; one that
  fifty pages do not look through is given up, and that is said. The first asking of a
  large group may find every length it tries too long: it says so once, as a failure, and
  the next goes on with a shorter one.
- The newest come first where CloudWatch gives them so: of a stretch that begins in 2024 or
  later. A length that begins before is gone through from its beginning, and its newest
  kept.
- What a stream printed comes page by page. A page may be short and not the last; the end
  is the token to go on by coming back as it was sent. So a reading that ends short costs
  one call more, which says that it ended. Twenty pages are asked for, and more the more
  lines are wanted. Fewer lines than were asked for mean that the stream printed no more;
  where the pages ran out before the end, that is not so, and the answer says that it was
  cut short. What was read is then weighed as a reading that may have ended only for its
  size (D161), and nothing is asked for twice.
- It is not asked to count. Counting there is Logs Insights: another service, asked and
  answered apart and metered by what it scans. So the heads are counted as they come, and
  the count is said to be the least there is until all have come.
- A line is of the pod its stream is named after: the shipper of Container Insights calls
  a stream after the path of the container's file on the node, and Kubernetes makes that
  file's name of the pod, the namespace, the container and its id
  (`…var.log.containers.<pod>_<namespace>_<container>-<id>.log`). The name tells only where
  it is exactly of that form, the id's sixty-four letters included: a name that is guessed
  at would give a pod that does not exist the faults of one that does. Where it tells
  nothing, the event is asked (`kubernetes.pod_name`). What stands in an event may be what
  the pod itself printed: asked first, a pod could say of its lines that they are another
  pod's.
- A log group is named by its name or by its ARN, which is asked by without the `:*` it is
  shown with. With no group named it is the one Container Insights writes for the cluster;
  a cluster known by its ARN, as Amazon's own tool names its context, gives its name alone.
  A name that no log group can have is refused before anything is asked: a context may be
  called anything.
- Every call is signed by Signature Version 4, written here in eighty lines over the
  hashing the program already has for TLS. It gives the key of the published example of
  deriving one, and the signature of the published test `get-vanilla`.
- An account is allowed five to twenty-five calls of `FilterLogEvents` a second, depending
  on the Region, and that cannot be raised. So calls to one Region begin a fifth of a
  second apart at least, whichever reader makes them and with whichever keys, since an
  account is not known by its keys; a round reads on from six heads, one after another;
  and rounds are five seconds apart.

**D158, 2026-12-30. Each reader is tested against a store made up for it that reads what it is
sent.** ([Loki](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/tests/common/loki.rs#L19), [Elasticsearch](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/tests/common/elastic.rs#L16),
[CloudWatch](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/tests/common/cloudwatch.rs#L12)) Not canned answers. The made-up Loki parses the
query, picks streams by their indexed labels alone, runs the pattern it was given, refuses
a selector that picks by nothing, and moves a count through time onto multiples of its
step as Loki does, taking the end as part of it or not as it is told. The made-up Elasticsearch cuts texts into words as an index
does, evaluates the search, and gives a key to go on from with every page of a count. The
made-up CloudWatch works every signature out again from the secret and refuses another; it
refuses a pattern with a sign that is not listed, a name no group can have, a star in a
group's ARN, the newest first of a stretch from before 2024, and a token of another
stretch than the one it came of; a call of it looks through a set number of events and no
further, so that pages come empty as they do of a large group; and at the end of a stream
it gives the token that was sent. So a reader that asked
for the wrong thing would get the wrong lines, and the test that compares with reading
everything would fail. One of them also runs behind a real socket, with the real wire in
front of it. And there is a made-up Loki to run by hand ([`made-up-loki`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/examples/made-up-loki.rs#L44)),
which holds lines for the pods it is told of and goes on printing:

```
diorama --plain --dump 1 | cargo run -p diorama-lake --example made-up-loki -- 3100
diorama --plain --loki http://127.0.0.1:3100
```

Run so on 2026-12-30, the program as it is built put thirty faults on sixteen pods of the
simulated cluster within twenty-five seconds, each with its count, its cause and when it was
first and last seen.

### What the documents say, store by store

Read on 2026-12-29, each claim checked twice against its page; a few more on 2026-12-30, marked
so. What the code rests on, with the page it is from; and what the pages did not say.

**Loki** ([HTTP API](https://grafana.com/docs/loki/latest/reference/loki-http-api/),
[log queries](https://grafana.com/docs/loki/latest/query/log_queries/),
[labels](https://grafana.com/docs/loki/latest/get-started/labels/),
[structured metadata](https://grafana.com/docs/loki/latest/get-started/labels/structured-metadata/),
[configuration](https://grafana.com/docs/loki/latest/configure/),
[multi-tenancy](https://grafana.com/docs/loki/latest/operations/multi-tenancy/),
[stream sharding](https://grafana.com/docs/loki/latest/operations/automatic-stream-sharding/))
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
  the selector. Loki writes a level it guessed beside each line unless told not to
  (`discover_log_levels`).
- `GET /loki/api/v1/series` gives the label sets of the streams a selector picks.
- An answer carries `data.stats.summary.totalBytesProcessed`.
- By default a query gives 5,000 lines at most and a count 500 series at most; a tenant
  has to be named in `X-Scope-OrgID`, and a call without one is refused with 401 and `no
  org id`. Loki has no way of its own to tell who asks: a proxy before it does.
- Read 2026-12-30: a count through time is taken at `start`, then a step later, and so on
  "until `end` is reached". Whether at `end` itself, the page does not say.
- Read 2026-12-30, in Loki's source and not on a page of its documents
  ([`splitters.go`](https://github.com/grafana/loki/blob/main/pkg/querier/queryrange/splitters.go),
  `alignStartEnd`): before a count through time is cut into parts, its start is moved down
  and its end up onto multiples of the step.
- Read 2026-12-30: a busy stream is cut into several by a label Loki adds,
  `__stream_shard__`. Whether an answer shows that label is not said.
- Read 2026-12-30: a length of time is written "with the same syntax as Prometheus", which
  has milliseconds; the page itself lists no units.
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
  interval in seconds, a size, and `after`; it gives `after_key` to go on from. Its page
  calls it expensive.
- The privilege `read` on an index is enough to search it. A key is sent as
  `Authorization: ApiKey …`.
- What goes wrong comes as `error.type` and `error.reason`; an answer may say `timed_out`
  or count failed shards. `allow_partial_search_results` is on unless said; off, a shard
  that fails or runs out of time makes the search fail. A total of shards greater than
  those that answered and those that failed together means shards that are not there.
- Filebeat writes `kubernetes.namespace`, `kubernetes.pod.name`,
  `kubernetes.container.name` (kept whole) and `log.offset`, the place of a line in its file.
- Read 2026-12-30: Vector's event of a line it read from a pod holds `file`, `kubernetes`,
  `message` ("the raw line from the Pod log file"), `source_type`, `stream` and `timestamp`
  ([kubernetes_logs](https://vector.dev/docs/reference/configuration/sources/kubernetes_logs/)).
- Read 2026-12-30, in Filebeat's source and not on a page of its documents
  ([`message_buffer.go`](https://github.com/elastic/beats/blob/main/libbeat/reader/multiline/message_buffer.go)):
  an event it made of more than one line is flagged, `log.flags` holding `multiline`. The
  page of its fields says of `log.flags` only that it holds the flags of the event.
- Not verified: how exactly a text is cut into words and that they are written small (the
  page gives the rule's name and one example); the names Fluent Bit gives the pod's fields
  (read in a summary only); whether a key to go on from comes with the last page of a
  count too (read in a summary only; the reader does not rest on it); OpenSearch, whose
  pages did not come through at all.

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
  `startFromHead` is false, which is allowed for a stretch that begins in 2024 or later
  and refused for an older one. Events are in the order of their moments, then of when
  they were taken in.
- `GetLogEvents`: the beginning of the stretch is part of it, the end is not; the newest
  come first unless `startFromHead` is true, which it has to be when a token to go on
  forward is sent. A token comes with every page; at the end of the stream it is the one
  that was sent; an empty page is not the end.
- A group is named by `logGroupName` or by `logGroupIdentifier`, one of the two. The
  identifier may hold letters, digits and `# + = / : , . @ -`: no star, though an ARN is
  shown with `:*` at its end.
- A pattern minds capitals. One in percent signs is a regular expression of a small kind:
  no parentheses; of signs that stand for themselves `: _ # = @ / ; , -`.
- Read 2026-12-30: "A returned page might only be partially full, or even empty", and a page
  holds "up to 1 MB of log events or up to 10,000 log events". Whether a token may be used
  for another stretch than the one it came of is not said; none is.
- Read 2026-12-30, in the configuration the shipper of Container Insights is published with
  ([`fluent-bit.yaml`](https://github.com/aws-samples/amazon-cloudwatch-container-insights/blob/latest/k8s-deployment-manifest-templates/deployment-mode/daemonset/container-insights-monitoring/fluent-bit/fluent-bit.yaml)):
  it reads `/var/log/containers/*.log` under the tag `application.*`, names a stream by the
  node's name, a dash and that tag, and puts what it finds in a line of JSON under a key
  of its own (`log_processed`), beside the line and not in its place.
- An account may make 25 calls of `FilterLogEvents` a second in one Region, 10 in most, 5
  in some; of `GetLogEvents` 25, 10 in some, 30 in one. Neither can be raised.
- To count is Logs Insights (`StartQuery`), whose moments are seconds, whose answer is
  fetched apart, and which the free allowance names as "data scanned by Logs Insights
  queries".
- The shipper of Container Insights writes to `/aws/containerinsights/` the cluster's name
  `/application`.
- Not said on the pages read: what the body of a refusal looks like; the shape of an event
  the shipper writes; whether a word of a pattern has to be a whole word; how soon an event
  can be found after it was sent; in which order the events of one millisecond come when
  the newest are asked for first; and no worked example of a signature. The two that the
  signing is tested with are the published key derivation and test suite, worked out again
  here by a second program.

### Tests added

- [`loki.rs`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/tests/loki.rs): the pattern is what `holds`; asked through Loki a lake gives
  what reading all of it gives, standing still (six lakes, the pod's name a label or
  written beside the line, Loki saying its series or not) and followed; what is asked, word
  for word; each step's count is the number of lines printed in it, and a count in pieces
  is the count at once, cut at whole seconds and at any millisecond, in steps of one second
  to a minute, Loki taking the end as part or not; lines of one container are of one
  container whatever is written beside them, and are read whole where they lie in several
  streams; a container is read on from within what the selector picks, in a store that
  holds two clusters; two containers of a pod are told apart by the name their shipper
  gave the label; a selector whose values hold braces and quotes is told from what
  follows it; the
  lines of one moment in one stream come in the order printed whichever way they were
  asked for; what
  Loki itself adds to a stream is not picked by, and what was asked with the selector is
  kept; a page of lines that are of nothing shown does not end the reading; what Loki
  refuses is said, and what it cannot count is counted here.
- [`elastic.rs`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/tests/elastic.rs): the same, fed by either shipper, to the millisecond or the
  nanosecond; an event that carries its calls is found by that; what is asked, as the JSON
  it is; a count in pieces and in pages; fields named as they are stored make a key, with a
  twin's ending or without; lines of one millisecond come in the order printed whichever
  way they were asked for; a millisecond that holds more than a page does not hold the
  reading up; what a program was told to say is one line also where a shipper took its
  event apart, with a level beside it or without, and lines a shipper joined are what was
  printed; a line that was taken apart beside itself still gives its fault; a key that
  names twins has the container picked by its twin too; what is refused, answered in
  part, or answered by fewer shards than there are.
- [`cloudwatch.rs`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/tests/cloudwatch.rs): the same through small and empty pages, wrapped
  events and bare lines, the count held against what the store holds; what is asked and
  how it is signed; a pod cannot say of its lines that they are another pod's, and a
  stream says whose it is only where its name is the shipper's; a large group with few
  faults is read back a length of time after another (an hour of thirty thousand lines and
  six faults, a call looking through three hundred events, the last three seconds
  crowded so that the first asking has to say that every length was too long); a
  millisecond that the pages of an asking do not look through is given up and said, and
  one under the edge of a length is given an asking of its own; a stretch from before 2024
  is gone through from its beginning; a stream is read page by page, and through pages of
  one event the answer says that it was cut short and nothing is asked for twice; calls
  to one Region are spaced whichever reader makes them, and a group is named soundly; a wrong secret, a wrong
  Region, a missing group, too many calls.
- [`sigv4.rs`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/tests/sigv4.rs): the published key and signature; keys from variables and from
  a profile, never printed, and never those of the profile before; no secret in the clear,
  to no name that is not this machine's own, and none in an address; a key made of labels.
- [`http.rs`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/tests/http.rs): over a real socket, calls together and each answer in its
  place; a wait that ends and a wire that is good after it; no following elsewhere; a lake
  through Loki over the real wire, every byte accounted for.
- [`follow.rs`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/tests/follow.rs): a lake as a source tells faults and counts, shows another
  stretch at once when asked, and says when its store fails; a second lake of a kind names
  its faults apart.

### The limits, added

- **No real Loki, Elasticsearch or CloudWatch was asked.** None is on this machine, and none
  was installed for this study. Everything above is true of stores made up from the
  documents. Where the documents are silent, as on which end of a count Loki leaves out,
  the code is written so as not to depend on it; where they were read wrongly, the made-up
  store is wrong the same way and only a real one will tell.
- **OpenSearch is not known to work.** It shares the search API as far as is used here,
  but its pages could not be read.
- **No proxy.** The wire goes straight to the store.
- **TLS without a key exchange that holds against a quantum computer:** the ciphers are
  those built in for clusters, and that one needs another library.
- **Elasticsearch may refuse.** Where `search.allow_expensive_queries` is off, a word
  within a word cannot be searched for; it is said, and nothing else is tried.
- **Where a pod's name is not indexed in Loki**, a container is read on from by the labels
  of the stream its head lies in. If a label there differs from line to line, only the
  lines of that stream come.
- **Containers of a pod are told apart in Loki by a label of one of three names** (D155).
  Told apart by a label of another name, their lines are read as one container's.
- **Lines of one container in Loki that share one moment exactly** and come back under
  different labels, as with a level written beside each, have no order that is known: a
  fault whose lines were stamped with one moment may be misread. A shipper that stamps
  each line as it reads it does not make such lines.
- **A line stamped exactly on the edge of a step** is counted by Loki in the step beside
  its own, and one stamped at the very first moment of the stretch may not be counted,
  if Loki leaves the beginning of a counted length out. The faults are not touched by it.
- **CloudWatch counts are counts of what came**, and its pattern is the widest of the three.
- **Calls to CloudWatch in one Region share one pace**, also where they are of two accounts,
  each of which would be allowed its own.
- **A millisecond that fifty pages do not look through is given up** in CloudWatch, and
  that is said. And the first asking of a large group may fail once, while the length of
  time that a few pages look through is being found.
- **A stream in CloudWatch that is named otherwise than the shipper of Container Insights
  names it tells nothing**, also where a person could read a pod's name out of it.
- **Where a stream's name in CloudWatch tells nothing, the event is believed**, and a pod
  that prints an event's shape itself is believed with it.
- **The order within one moment, asked for the newest first, is taken to be the order asked
  for the oldest first turned round.** Elasticsearch sorts so by what it is asked to sort
  by; CloudWatch's documents do not say. Read on from, a stream is always asked for the
  oldest first.
- **A line of JSON says what it says in one line.** A logger that writes the calls of a
  fault into the message itself, and not into a field of their own, has them read as part
  of one line, and no fault is found. And where a shipper took a logger's line apart into
  fields, the calls are found only under the names that are known (D140).
- **In Elasticsearch a level beside a line means that the line was taken apart** (D156).
  Where something writes a level beside a line of JSON that it did not take apart, and no
  calls beside it, that line is not looked into, and the calls in it are not found.
- **A logger that writes nothing but what it was told to say** leaves, once a shipper took
  its event apart, a single line with nothing beside it that marks it. Through
  Elasticsearch under Filebeat's names such a line is taken for a printed one: if it is a
  line of JSON it is looked into, and what an outsider got the program to say could give
  a fault there. The same of Vector's event with such a logger's event taken apart into it.
- **A shipper that carries the printed line on in an event of another shape than Vector's**
  is not known for one (D164): a program's line of JSON is not looked into there, and the
  calls it carries are not read.
- **Where an index holds neither the moment to the nanosecond nor a line's place in its
  file**, as one fed by Fluent Bit unless it is told otherwise, and has more than one
  shard, the lines of one millisecond come in no order that is known.
- **The moment is `@timestamp`** in Elasticsearch, and nothing else.
- **A refused connection is not read out of a store.** The fifth rung of a link's proof
  ([proof](../graphics/proof.md)) still comes from the simulated cluster alone.

## Added 2026-12-30: the method, corrected

With the readers of real stores in front of it, the engine was gone through again, case by
case, against what reading everything gives. It differed in the cases below. Each is a test
now that failed before; the decisions above that they change are marked where they stand.

**D159, 2026-12-30. An entry is known by its moment, what it says, and which of those that say
the same it is.** ([`Id`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/narrow.rs#L189), [`ids`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/narrow.rs#L234), [`bring`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/narrow.rs#L704))
D147 knew an entry by its moment and what it says. A store that keeps time to the
millisecond holds a line twice in one moment when a program threw the same thing twice
within one: the second was taken for the first, and the fault was counted once. So an entry
is also known by which of the entries of its stream and moment that say the same it is, in
the order printed. For that a store gives the heads of one moment in the order printed, and
what a stream printed from a moment on beginning with that moment's first entry: both are
part of what a store is asked now (D142). So is saying between which moments the lines it
gave lay, whether or not they were of a thing that is shown: a page of lines of nothing
shown is not the end of a stretch, and the reading goes on past it. Asked for the newest
first, a page that does not hold all may end in the middle of its oldest moment, the first
lines of that moment missing: the second traceback of a moment would be taken for the
first. So the heads of the oldest moment of such a page are left for the asking of what
is left, which begins with that moment whole. What is left is asked for with a whole page,
whatever else the round brought: a page that comes back all of one moment then says that
the moment holds more than a page, and such a moment is given up whole, and that is said.
And an answer of lines may say that it was cut short: a store that could not come to the
end of what was asked for does not let fewer lines stand for a stream that printed no more.

**D160, 2026-12-30. What was dealt with is forgotten only where it can no longer come.**
([`forget`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/narrow.rs#L970), [`Held`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/narrow.rs#L249))
What was dealt with of a stream was remembered up to 4,096 entries and then forgotten, the
oldest first, whatever was still to come. A head that had waited long was then read on
through faults that had been counted by their sign meanwhile, and they were counted again.
Three things are kept now, whatever their number: what was dealt with in this round and the
one before; what lies in a part of the stretch that is still to be read back, which is
asked for from a moment that was read; and what lies at or after a head of the same stream
that still waits. Beyond 65,536 entries of one stream the oldest are let go all the same,
and that is said as something given up (D162). And a head carries the end of the stretch
it was asked for with: what its stream printed at or after that end has, or will have,
heads of its own, and is not taken when the head is read on from, however much later.
What a reading met before any asking brought it is remembered as met, not as come: when
it comes, a store that cannot count has it counted, where it was skipped before it was.

**D161, 2026-12-30. A reading is for its head's own fault.** ([`unfinished`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/narrow.rs#L361), [`read`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/narrow.rs#L290), [`take`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/narrow.rs#L878), [`begun`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/model/src/fault.rs#L263))
- D146 asked for more lines whenever a reading ended in the middle of a fault, whichever.
  It does so now for the head's own fault, and for one whose announcing line is none that
  comes as a head. Any other has a head of its own and is read from there: a hundred known
  faults printed under a new one cost eight lines, not three hundred and seventy.
- Half a fault at the end of a reading that may have ended only for its size is taken if
  it is the head's own or has no head. Taken otherwise, it was kept with the calls that
  happened to be read and without its cause, and its head was done with.
- A reading that ends among lines set in under a line that announces is carried on: what
  was thrown may say more over further lines before its calls begin. Eight such lines were
  taken to show that the line announced nothing.
- Where as many lines as may be read end at the head, or in the middle of what it began
  with too little read to make a fault of, as a traceback whose end or a panic whose
  goroutine lies further on, nothing is concluded of the head, and it is said that it was
  not read. It was marked as dealt with, and a panic's line learnt to announce nothing.
- What was begun and came to nothing, as the first line of a traceback with no call under
  it, announced nothing. Before, it stayed the announcer of whatever fault was read next:
  that fault was counted at the wrong line, and the line that ended it was learnt as the
  end of a traceback, after which the fault it announces was never read again. The reader
  of whole logs says when it begins to read a fault, so the two cannot be mistaken.

**D162, 2026-12-30. What was given up is said, whoever counts, and only while it lies in the
stretch.** ([`lose`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/narrow.rs#L697), [`tally`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/narrow.rs#L1137), [`slide`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/src/narrow.rs#L1061))
Given up are: heads beyond those that can wait (D148); a moment that holds more than can be
asked for; a part of the stretch left to be read back when eight already wait; a part of
which the store says there is more and not where; a head that is not among what its
stream gave from its moment on, or whose fault is still open where as many lines as may
be read end; and what had to be forgotten (D160). Before, only a
store that cannot count showed any of it, by counting "at least"; a store that counts had
counted everything, and nothing said that faults among those lines were never read. Now the
note beside the count ends in "some not read" for every store; the count of a store that
cannot count is the least there is, as before. Where the stretch moves, both are said only
while the moment that was given up lies in it; the same of a count that the store itself
said was in part. The note says how many lines there are in the store, how many faults,
how many lines wait to be read on from, and from where the stretch is being read back: all
of the stretch that is shown, and nothing of how the reading is done. And a sign that
announced nothing is looked at again at its sixty-fourth coming, as D144 says: a head that
had to wait for that look was counted once more in every pass, and the look was skipped.

### Tests added

In [`narrow.rs`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/tests/narrow.rs):

- A line printed twice in one moment is two lines: forty of one fault in twenty moments,
  from a store that counts and from one that cannot.
- What was dealt with is not forgotten while it may be read again: six thousand of one
  fault counted by their sign while an older head waits six rounds behind newer kinds, and
  none is counted twice.
- A fault cut off where a reading ends is left for its own head, and read whole from there.
- A beginning that nothing came of does not name the fault after it.
- A head whose calls come after more set-in lines than are first read is read further.
- A reading is carried on for the head's own fault and not for the one after it.
- A line that announced nothing is looked at again though it had to wait for it.
- What was given up is said, and is no longer said when it has left the stretch; a head
  that is not among what its stream gave, or is the last of as many lines as may be read,
  is said not to be read.
- A head read back late is not read on into what newer askings counted: seven thousand
  eight hundred of one fault through nine rounds, more than are remembered, each once.
- A page that ends in the middle of a moment does not take one traceback for another, in
  the first asking and in the asking of what is left; a moment that fits a page is not
  given up because a round had little room.
- A line that a reading met before it came is counted when it comes, and one that waited
  and was met is counted once.
- A fault still open where as many lines as may be read end is said not to be read.
- No stretch begins before 1970.

Each of these tests failed before its fix, or with its rule taken out again.

In `crates/model/tests/fault.rs`: a reader says when it began to read a fault, whether or
not one came of it. In [`follow.rs`](https://github.com/Eric-Jalal/diorama/blob/2c012ca0e14162bd97a4e01fa7d21556815f47cd/crates/lake/tests/follow.rs): a source asked for moments
no clock holds takes the nearest it can and goes on.

The measurement above was run again after these changes, on 2026-12-30, and gave the same
figures: 2,992 entries in 57 askings and 3 rounds, 55 bodies, the same faults as reading all
of it; and it now counts how often faults were thrown: 603 times.

### The limits, added

- **Sixty-five thousand entries of one stream are remembered at most** (D160). Beyond that
  a count may be one too many, and it is said that the reading is not whole.
- **A fault whose message goes on at the margin.** Where what was thrown says more over
  further lines that are not set in, as a statement that failed printed under its name,
  the reader of whole logs takes the last of those lines for the one that announces. The
  line that comes as a head is the first, and it then announced nothing: such a fault is
  counted when a reading happens to hold it, and not every time it is thrown.

## Added 2026-12-30: the strip of time

![The simulated cluster with a store of logs beside it: a strip of bars at the foot of the screen, one for every ten seconds of the last quarter of an hour](../shots/75-time-strip.png)
![A pod chosen: its own lines in the strip over all lines, its two faults on its card](../shots/76-time-strip-pod.png)
![A fault chosen in a stretch that stands still: when it was first and last seen, and the times it was seen in the strip](../shots/77-time-strip-fault.png)

The frames are of the simulated cluster with the made-up Loki of D158 beside it.

**D166, 2026-12-30. The count through time is drawn as a strip at the foot of the screen.**
([`strips`](https://github.com/Eric-Jalal/diorama/blob/0658ae98c5bfc3755ad16e7edd97c56e640da7ac/crates/app/src/hud.rs#L245), [`counts`](https://github.com/Eric-Jalal/diorama/blob/0658ae98c5bfc3755ad16e7edd97c56e640da7ac/crates/app/src/hud.rs#L83))
A source that knows when things happened says so with a tally (D150); until now nothing
drew it. It is drawn over the note at the foot of the screen, on a panel as solid as the
card: a bar for every step of the stretch, as high as there was much in it, in the colour
of what is unwell; under them when the stretch begins and ends, in UTC, and whether it ends
now; over them what is counted, how many there are, and how far the reading of them has
come. Where a thing is chosen, what of each bar is its own is drawn over it in the
program's own colour: a pod has its own lines, what holds pods has theirs together, and a
fault has the times it was seen. Under the pointer a bar says when it was and how much.
Two stores make two strips.

**D167, 2026-12-30. Keys move through time.** ([`moved`](https://github.com/Eric-Jalal/diorama/blob/0658ae98c5bfc3755ad16e7edd97c56e640da7ac/crates/app/src/hud.rs#L106),
[`stretch`](https://github.com/Eric-Jalal/diorama/blob/0658ae98c5bfc3755ad16e7edd97c56e640da7ac/crates/app/src/app.rs#L293))
`[` asks the sources for the stretch half its length earlier, `]` for the one half its
length later, `\` for the one that ends now. A step later that would pass now is the
stretch that ends now, and moves on with it. The keys are written in the strip, where the
time is, and not among the other keys, which no longer fit the screen. The stretch is moved
by its own length and not by the steps that cover it: moved there and back, it is where it
was, by test. A source that knows nothing of time ignores the question; a store of logs
takes back what it read of the stretch before and reads the new one from its end (D149).
So the faults of an hour ago can be looked at on the map of now. What is shown beside them
is still the cluster as it is now: only what was read out of logs has a time.

**D168, 2026-12-30. A tally keeps apart what was counted and what was found in it.**
([`Tally`](https://github.com/Eric-Jalal/diorama/blob/0658ae98c5bfc3755ad16e7edd97c56e640da7ac/crates/model/src/when.rs#L11), [`tally`](https://github.com/Eric-Jalal/diorama/blob/0658ae98c5bfc3755ad16e7edd97c56e640da7ac/crates/lake/src/narrow.rs#L1137))
Lines that announce and faults are counts of different kinds: fifty lines may be five
faults. They were told in one list and had to be told apart by their keys. Now a tally has
what was counted (`of`) and what was found in it (`found`), and the strip adds only the
first. It also says the stretch itself beside the steps that cover it: an hour that ends
ten seconds ago touches sixty-one minutes, and what is moved is the hour. Its note is the
one of D162, which speaks only of the stretch that is shown and so can stand in the strip
as it is. And since a source may be any program, a tally that says it has more steps
than a screen has points is taken to 4,096 of them, and its moments are added without
overflow ([`STEPS`](https://github.com/Eric-Jalal/diorama/blob/0658ae98c5bfc3755ad16e7edd97c56e640da7ac/crates/model/src/when.rs#L44)).

### Found on the way

- The simulated cluster answered a question for the details of anything under a pod with a
  made-up log, as if it were a container: also of a fault that stands in the pod. The card
  of a fault read out of a store showed a log nobody printed. It makes one up for a
  container only now ([`detail`](https://github.com/Eric-Jalal/diorama/blob/0658ae98c5bfc3755ad16e7edd97c56e640da7ac/crates/kube/src/sim.rs#L591)).

### Tests added

- In `crates/app/src/hud.rs`: the strip shows all that was counted and over it what is the
  chosen thing's, for a pod, for what holds pods, for a fault, and for a thing that has
  none; the stretch moves by half its length, there and back, and ends now at the latest.
- In `crates/app/src/app.rs`: with a source that tells a count through time, the keys ask
  every source for the stretch earlier, later, and the one that ends now; before any source
  has told of time they ask for nothing; the strip is a panel, and the pointer on it is not
  on the stage.
- In `crates/model/tests/when.rs`: a tally that says absurd things of itself is not believed.
- In `crates/kube/tests/sim.rs`: a fault in a pod has no made-up log.

### The limits, added

- **Only what was read out of logs has a time.** The cluster beside it is the cluster now:
  a pod that was there an hour ago and is gone is not shown, and its faults wait (D139).
- **The strip has no scale.** A bar is as high as its count is of the highest; the numbers
  are under the pointer, not on an axis.
- **Times are in UTC.** The machine's own zone is not read.
- **Two strips at most** are drawn, the first two sources that told of time; the keys move
  all sources but work out the stretch from the first.
- **Not looked at in a window by a person yet:** the frames above were drawn to files.
