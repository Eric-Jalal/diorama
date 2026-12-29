# Proof: a link is a claim, and it is checked by reading

2026-12-29. Q11 of [the research](../research/README.md): is a link on the map true?

![The payment gateway chosen: one broken link in the title, and on the card what is known of the link, rung by rung](../shots/73-broken-link.png)
![The same cluster with nothing chosen: the broken link between the two services of the payment namespace is red](../shots/74-broken-near.png)

## The question

A line on the map says: this talks to that. Until now the engine drew whatever lines it was
given. But a line can be wrong in several ways. It can be meant and never made: the
configuration names a service that is not there. It can be made and dead: the service is
there and nothing behind it is ready. It can be alive and failing: everything is in place
and the caller's log says the connection is refused. A map that draws all of these alike
says less than it knows.

Can a link be checked, and can it be checked without touching anything: no probe sent, no
command run in a container, nothing but reading?

## What can be read

Everything below is a read. On a cluster it needs permission to get and list, and for the
last row to read logs; nothing is created, changed or run.

| What is read | Where | What it shows | Here |
|---|---|---|---|
| The values of a workload's configuration | a ConfigMap, or the environment in a pod's own description | which addresses the workload is told to talk to | read: [`declared`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/kube/src/verify.rs#L58) |
| The same, as it was meant | the manifests in a checkout of the repository they are kept in | what was meant, to hold against what is: a difference is drift | the reading is the same; the checkout is not read yet |
| Services | the cluster | whether a name leads to a service, and whether it has the port | read: [`service`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/kube/src/verify.rs#L82), [`checked`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/kube/src/verify.rs#L98) |
| Endpoints behind a service | the cluster's endpoint slices, each endpoint with a `ready` condition ([Kubernetes: EndpointSlices](https://kubernetes.io/docs/concepts/services-networking/endpoint-slices/)) | whether anything is ready to answer | read: [`checked`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/kube/src/verify.rs#L98) |
| Network policies | the cluster | whether the connection is allowed | not read yet |
| What the caller printed | the log of its pods | that a connection to a place was refused, timed out, or found no such host | read: [`refused`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/kube/src/verify.rs#L134) |
| What passes | the measurements of a service mesh or of the network layer, where there are any | that requests are answered, how many, how many fail | not read yet; the simulation says so of itself |

The repository is worth a word. What a cluster holds is what is; what the repository holds
is what somebody decided. Both say which addresses a workload talks to, in the same form,
and the same reading serves both. Read from the repository, a declared link that the
cluster does not have is a thing not yet rolled out; read from the cluster, one the
repository does not have is a change somebody made by hand.

## Decisions

**D127, 2026-12-29. A link is checked on a ladder of five rungs.** ([`Rung`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/model/src/proof.rs#L13))
Declared: somewhere it is written. Resolves: the name it is written with leads to something
that exists, on a port it has. Served: something there is ready. Allowed: nothing that is
known forbids it. Seen: it is seen to happen. Each needs the one below, and each is checked
by reading only.

**D128, 2026-12-29. A check is a kind of change.** ([`Check`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/model/src/proof.rs#L43),
[`check`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/model/src/world.rs#L67), [`Standing`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/model/src/proof.rs#L80)) The eighth: a link,
a rung, whether it holds, where that is known from, and what was read there. A later check
of a rung takes the place of the one before. A rung that fails takes away what was known
above it. A link stands as high as the highest rung that holds, and is broken at the lowest
that fails. Any source can send checks; the engine does not care who climbed.

**D129, 2026-12-29. What configuration points at is read out of its values.** An address
with a scheme (the user and the path left off, the scheme giving its usual port where none
is written), a host with a port, a list of those, and a bare host where the key says it is
one. A name is taken for a service of the cluster as the cluster's own names are formed;
two words are one only where the second is a namespace, so that a name out in the world is
not mistaken for a service that is missing.

**D130, 2026-12-29. A fault and a link point at each other.** The line of a log that says a
connection was refused names a place. The place means a service; the service is the far
end of a link of the workload that printed it. That line is the last rung of that link,
failed, and the same line is what the fault on the pod says it was caused by. From the
fault one sees which link; from the link, which fault.

**D131, 2026-12-29. A broken link is drawn as broken, and the card says what is known.**
([`severed`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/app/src/stage.rs#L862), [`CONNECTIONS`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/app/src/hud.rs#L436)) Red, in dashes that
do not move, with a cross at the end it does not arrive at. The title counts broken links.
The card of a thing lists each of its checked links, and those of what it holds (a rack is
called through the service over it): how the link stands, each rung with what was read, and
for a rung that fails, where that was read.

**D132, 2026-12-29. The simulated cluster is checked by the same reading.**
([`checks`](https://github.com/Eric-Jalal/diorama/blob/aeb627d37ebcb17baa8b5856bec7672e42dfe2c7/crates/kube/src/sim.rs#L430)) Each of its calls: the caller's configuration is written
out as it would be, read back, resolved, and held against the endpoints that are ready; a
caller that is crashing has printed its fault, and the print is read for what was refused.

## The result

On the simulated cluster at rest, every call holds to the last rung. Sixty steps into its
troubles there is one broken link. The payment gateway has a pod that keeps crashing; its
fault says it was caused by a refused connection to the ledger; the link from the gateway
to the ledger is declared, resolves, is served by six of six endpoints, and is not seen:
the card gives the line of the log and the pod it is from. Everything the cluster shows of
that link says it should work. Only the caller says it does not. That is the case a map of
what exists cannot show and this one now does.

## Tests

- In `crates/model/tests/proof.rs`: a link stands as high as the highest rung that holds
  and is broken at the lowest that fails; a check that is known already changes nothing; a
  failing rung voids what stood on it; what is known goes with the link; a check is
  written as it is read, and is carried from one world to another.
- In `crates/kube/tests/verify.rs`: configuration is read for the places it points at and
  for nothing else; a name means a service or none; a declared connection is checked rung
  by rung and stops where one fails (no service, wrong port, nothing ready); a log says
  which connections were refused, each place once. The first version of the last took the
  name of what was thrown for a host; the test caught it.
- In `crates/kube/tests/sim.rs`: every call of the simulated cluster holds to the last rung
  at rest, breaks under trouble by a log or by nothing being ready, and holds again when
  the trouble passes.
- In `crates/app/src/stage.rs`: a broken link is drawn in still dashes with a cross at its
  far end, a holding one as it always was. In `crates/app/src/hud.rs`: the card lists the
  rungs of a thing's links and of the links of what it holds.

## The limits

- The reader of real clusters does not make these checks yet. The functions that do the
  reading are built and tested on made-up objects; fetching ConfigMaps, services, endpoint
  slices and logs from a cluster is not wired in, and so not tried.
- The repository is not read. The design is above; no checkout is opened.
- The fourth rung is never climbed: network policies are not read.
- Secrets are not read, and will not be: an address that is kept in a Secret is not seen.
- Served is not working. An endpoint that is ready may answer with errors; only the last
  rung would say so, and on a real cluster that needs measurements this does not read yet.
- In the simulation the last rung holds because the simulation says so.
- The cross is small where the two ends stand close, as in the frame above.
