# Single points of failure

2026-12-29. A thing there is only one of, on which other things rest, is where a system
breaks whole. This is what finds such things in a world and marks them, and shows what would
be lost with each.

![Single points of the estate: a ring of dashes round each](../shots/55-single-points.png)
![The orders database chosen: what would be lost with it is ringed and listed](../shots/56-single-point-chosen.png)

Since 2026-12-29, later the same day, the marks are turquoise:

![Single points in turquoise](../shots/59-single-points.png)
![The orders database chosen, in turquoise](../shots/60-single-point-chosen.png)

Nothing is declared for it. It is worked out from what a world already says: the links, what
is inside what, and how many there are of each kind of thing.

## What counts

A link says that the thing it starts at rests on the thing it ends at: it calls it, sends to
it, reads it, runs on it. From that:

| Rule | So that |
|---|---|
| What links to a thing stops when that thing fails, and so does all that links to what stopped. | a database takes with it the service that calls it, and the balancer in front of the service |
| A group stops only when all its members have. | one pod of three failing loses nothing |
| What links to several members of one group loses the group only with all of those. | a service that routes to three pods survives two of them |
| What is inside a thing that failed has failed. | a machine takes what runs on it |
| A thing goes quiet when all that sent to it has stopped or gone quiet. | what stands behind a single balancer is lost with it though it still runs |
| Where traffic comes from, a thing nothing sends to, makes nothing quiet. | people who lose one service go on calling the others |
| A link that only ties (`"line":"tie"`) makes a thing rest on another and carries nothing. | a pod rests on its node, but the node is not "fed" by the pod |

A thing is a single point of failure when there is one of it, something rests on it, and
something would be lost with it. What would be lost is listed without what lies inside
something else that is lost, and without members whose group would go on.

How many there are of a thing is its kind's to say:

```
{"op":"kind","name":"deployment","shape":"station","arrange":"stack","copies":"members"}
{"op":"kind","name":"object store","shape":"bucket","copies":"many"}
{"op":"put","key":"db","kind":"database","name":"orders","attrs":{"copies":"2"}}
```

`one` (what a kind is unless it says otherwise): when it fails, nothing stands in.
`members`: a group, as many as it has members that are well. `many`: kept in several places
by whoever runs it. A thing may say otherwise of itself in an attribute `copies`: a number,
or `many`.

## Decisions

**D91, 2026-12-29. A single point of failure is worked out, not declared.**
([`single_points`](https://github.com/Eric-Jalal/diorama/blob/b370980d3dc2966e8320432b7f62782226195977/crates/model/src/risk.rs#L25), [`cut`](https://github.com/Eric-Jalal/diorama/blob/b370980d3dc2966e8320432b7f62782226195977/crates/model/src/risk.rs#L165), [`bereft`](https://github.com/Eric-Jalal/diorama/blob/b370980d3dc2966e8320432b7f62782226195977/crates/model/src/risk.rs#L152)) Graph theory's cut vertex,
a node whose removal splits a graph, is the usual first answer
([articulation points](https://www.ultipa.com/docs/graph-algorithms/articulation-points)); it
treats links as running both ways and every node as one of a kind. Failure does not run both
ways: it runs against the links, from what is called to what calls. And most of what a cluster
is made of is there several times over. So each thing there is one of is failed in turn, and
the failure is followed by the rules above until nothing more changes. It is done for every
such thing at each revision of the world; a world of a few thousand things takes a few
thousand short walks.

**D92, 2026-12-29. A kind says how many there are of it.**
([`Copies`](https://github.com/Eric-Jalal/diorama/blob/b370980d3dc2966e8320432b7f62782226195977/crates/model/src/kind.rs#L276), [`Is::copies`](https://github.com/Eric-Jalal/diorama/blob/b370980d3dc2966e8320432b7f62782226195977/crates/catalog/src/lib.rs#L447), [`KEPT`](https://github.com/Eric-Jalal/diorama/blob/b370980d3dc2966e8320432b7f62782226195977/crates/catalog/src/lib.rs#L459)) Without it every bucket and
every queue would be a single point, and the few that matter would be lost among them. The
catalogue says it by what a kind is for: one of what runs alone, lets through or holds what
is written to it (a machine, a gateway, a database, a cache, a volume); as many as its
members of a group; many of the rest, which a provider keeps in several places. Nineteen
kinds differ from their purpose and are listed: an internet gateway is kept by its provider
though a gateway is mostly one, a warehouse cluster is one though a warehouse is mostly kept.
The Kubernetes source says that a rack is its pods and that a service and an ingress are
kept. These are judgements about kinds. What is known about one thing, that a database has a
standby, is for its source to say in `copies`.

**D93, 2026-12-29. Three colours for three questions.** ([`BUILT`](https://github.com/Eric-Jalal/diorama/blob/b370980d3dc2966e8320432b7f62782226195977/crates/app/src/stage.rs#L110)) Is it well: the
lamps, green to red. Is it pressed: the heat of the lines, blue to red
([traffic.md](traffic.md)). Is it built so that it can break whole: one colour of its own,
~~a magenta~~ (**since 2026-12-29, later the same day, a turquoise**: the magenta could not be
told from a calm line by an eye without the middle cones, see
[../research/colour-vision.md](../research/colour-vision.md), D98; the two frames above show
the magenta), for every finding about how a world is put together. The link that strays across
a boundary is such a finding and takes that colour too; its orange-red was a neighbour of the
red of a pressed line, and the two said different things.

**D94, 2026-12-29. The mark is a ring of dashes round the foot.** ([`alone`](https://github.com/Eric-Jalal/diorama/blob/b370980d3dc2966e8320432b7f62782226195977/crates/app/src/stage.rs#L896)) It
lies outside the ring that marks pressure, so a thing can carry both, and it is wider the
more would be lost with the thing. Dashes that move tell it from the solid ring of pressure
and from the line round ground. A thing that is shut with single points inside it has one
fainter ring for all of them, so that from far off one sees where they are.

**D95, 2026-12-29. Choosing a single point shows how far its failure reaches.**
([`IF IT FAILS`](https://github.com/Eric-Jalal/diorama/blob/b370980d3dc2966e8320432b7f62782226195977/crates/app/src/hud.rs#L275)) Each thing that would be lost gets a thin ring
in the same colour, and the panel lists them under "IF IT FAILS". The title counts the single
points, and `s` walks them, the one with the most to lose first.

## Tests

- In `crates/model/tests/risk.rs`: what rests on a single thing stops with it and what only
  it feeds goes quiet; a group is as many as its members that are well, and with one left is
  a single point; a machine that carries every member of a group is one and a machine that
  carries some is not; what links to several members loses the group only with all of them;
  a kind or a thing may say there is more than one; a place linked as a whole is lost as a
  whole, and is listed once.
- In `crates/catalog/tests/catalog.rs`: a NAT gateway, a database instance and a volume are
  one; a bucket, a queue, an internet gateway and a role are many; a group and only a group
  is its members.
- In `crates/kube/tests/sim.rs`: in the simulated cluster only a rack with one pod or a
  machine that carries a whole rack fails alone; set out by node, a pod is not taken for the
  only one.
- In `crates/app/src/stage.rs`: each single point has a ring of moving dashes, wider where
  more would be lost; choosing one rings what would be lost; single points shut inside a
  thing show as one fainter ring round it; with links hidden the marks are too.
- In `crates/app/src/app.rs`: `s` walks the single points, the one with the most to lose
  first.

## Open

- 2026-12-29: every link is taken to be needed. A thing that calls two others stops when
  either fails, though it may do without one of them; so what would be lost is the most that
  could be, not what surely would.
- 2026-12-29: nothing knows of zones. Three members on three machines in one zone are taken
  to be safe.
- 2026-12-29: the list does not say which things would stop and which would only go quiet.
- 2026-12-29: how many there are of a kind is a judgement in the catalogue. Until a source
  says `copies` for a thing, a database with a standby is marked as one.
- 2026-12-29: set out by node, a cluster does not say which pods stand in for each other,
  and no pod is marked.
- 2026-12-29: it is worked out again at every revision, also when only a load changed.
