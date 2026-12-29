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

- **No real store was asked.** The lake in memory answers as the documents say a store
  does. Whether Loki, Elasticsearch and CloudWatch answer so is a matter for the readers of
  each, which are not in this change.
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
