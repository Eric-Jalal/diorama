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

- Only the simulated cluster shows faults. The reader of real clusters does not fetch logs
  yet. Reading a pod's log is a read and needs no more than permission to read it, so the
  way is open, but it is not built and so not tried.
- Four ways of printing a fault. Not .NET's, Rust's, Ruby's or PHP's, and not a stack that
  a logging library has wrapped into one line of JSON.
- The address of a line is given, the code at it is not fetched. Only what the program
  itself printed is shown as code.
- The same fault in every pod of a rack is listed once for each pod. That all of them throw
  it, and so that the code is at fault and not one pod, has to be read off the list.
- The stack is small. One reads it on the card; in the scene it marks the place.
