# Workloads

How a cluster is set out by what its pods do. All of it dates from 2026-12-21 unless a line
says otherwise.

![A cluster by workload: an island a namespace, a rack a group of pods](../shots/21-workloads.png)
![Racks from near: what owns the pods, the pods, and the service over them](../shots/22-racks.png)
![A daemon set chosen: the ties to the nodes its pods run on](../shots/23-ties.png)
![The estate, each cluster set out by workload](../shots/24-estate-workloads.png)

## What is shown

| Thing | Is drawn as | Stands |
|---|---|---|
| a cluster | a round floor of tiles | wherever it is put |
| a namespace | an island in its own colour | on the cluster, packed |
| a deployment, stateful set, daemon set, job, or any other owner of pods | a rack on a plinth, with one unit for each pod | on its namespace's island, packed |
| a pod, its containers, sidecars and init containers | as before: a unit, crates, clips, cards | in the rack of what owns it |
| a service | a hub | over the rack of its pods; over the island, if its pods stand in several racks or it has none |
| an ingress | a gate | over the island of its namespace |
| the nodes | cabinets | on an island of their own, set down last |

A rack says how many of its pods are ready (`ready: 18 of 19`) and is as well as they are:
well when all are, on its way when some are starting, unwell when one has failed, failed when
none is ready.

```
diorama --by workload     # the default
diorama --by node         # as before: a node is a rack of the pods that run on it
```

Both hold for a simulated cluster and for a real one.

## Decisions

**D43, 2026-12-21. A cluster is set out by what its pods do, not by where they run.**
([`By`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/kube/src/kinds.rs#L29), [`kinds`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/kube/src/kinds.rs#L48)) Set out by node, every rack held a mix of pods of
every purpose, and the racks were alike: one saw machines, and had to read names to find
what ran. Set out by workload, the replicas of one thing stand in one rack, the things of
one namespace on one island, and the size of a rack is the number of its replicas. Where a
pod runs is still there: on its card, and as a tie (D47). The layout by node is kept behind
`--by node`.

**D44, 2026-12-21. A rack of replicas stands on a plinth of its own.**
([`Station`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/model/src/kind.rs#L46), [`Seat`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/render/src/shapes.rs#L123), [`plinth`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/render/src/shapes.rs#L185)) The shape is the rack that
was there, seated 0.3 units in from the sides of its box and lifted 0.1, on a slab that
reaches beyond it with a line of light round its top. The plinth sets one group apart from
the next and takes the colour of trouble when the group is stained by it. Its corners are
quarter circles of a fixed radius, however long the rack
([`rounded`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/render/src/mesh.rs#L404)), so it is packed by its widest side and
not by its corners ([`round`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/model/src/kind.rs#L120)).

**D45, 2026-12-21. What owns a pod is read from the pod.**
([`owner`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/kube/src/objects.rs#L177), [`set`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/kube/src/objects.rs#L195), [`house`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/kube/src/client.rs#L130)) A pod names its owner. The
replica set of a deployment is read as the deployment, by the hash in its name and the label
Kubernetes gives its pods. Pods a node owns (static pods) stand together in one rack, and so
do pods nobody owns. Any other owner is a rack under its own name. Diorama asks the cluster
for no further kind of object: it still reads nodes, pods, services and ingresses only. The
cost is that a deployment scaled to nothing is not seen, and that a rack shows the pods
there are, not the number asked for. A rack is made with its first pod and goes with its
last; an island is made with the first thing on it and goes with the last
([`leave`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/kube/src/client.rs#L153)).

**D46, 2026-12-21. A service hovers over the rack of its pods.**
([`over`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/kube/src/client.rs#L208)) If every pod it routes to stands in one rack, it is a thing of that
rack and hovers over it. If they stand in several racks, or it reaches none, it hovers over
the island. It moves when that changes.

**D47, 2026-12-21. A tie is a link that is not drawn until one of its ends is chosen.**
([`Tie`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/model/src/kind.rs#L184), drawn in [`lines`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/app/src/stage.rs#L445)) Every pod is tied
to the node it runs on ([`tie`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/kube/src/client.rs#L194)). Drawn always, that is one line a pod to the
nodes' island. Choose a rack and its ties light up, to the nodes its pods run on; choose a
node and they show what runs on it. A tie never counts as a link that strays.

**D48, 2026-12-21. Packed circles are drawn together.**
([`tightened`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/layout/src/layout.rs#L603)) Packing in the order of keys leaves bays between large circles.
After packing, each circle is pulled a little toward the middle of them all, less each time,
and pushed off whatever it then overlaps, 120 times; then they are pushed apart until none
overlaps. If they should not come apart, the packing is kept as it was.

**D49, 2026-12-21. A rack opens from further away, and what hovers hovers closer.** A shut
rack is a cabinet with one lamp; open, it shows every pod and its state. Racks of pods open
when they are 1.2% of their distance across (it was 3% for a node). The least room between a
thing and what hovers over it is 0.5, not 1.2 ([`clearance`](https://github.com/Eric-Jalal/diorama/blob/68435857aeebef2b93b4f26048b45d508c23fb79/crates/layout/src/layout.rs#L545)): a hub belongs to
the rack under it, and reads so when it is close.

## Tests

- In `crates/kube/tests/sim.rs`: the vocabulary of both layouts; a simulated cluster starts
  whole and stays whole through 600 steps of trouble, set out either way (every pod in a rack
  on an island, every service over a rack, every running pod tied to its node, every rack's
  count of ready pods right).
- In `crates/kube/tests/objects.rs`: by workload, a pod stands in the rack of what owns it
  (a replica set read as its deployment, static pods and bare pods together, an unknown owner
  under its own name), racks and islands come and go with what is on them, a pod's tie follows
  it to another node; a service hovers over one rack or over the island and is still there
  when the rack under it is gone; nodes stand apart and an ingress over its namespace.
- In `crates/layout/tests/layout.rs`: a rack on a plinth is packed by its widest side and
  holds its units inside the plinth, with its hub close over its middle.
- In `crates/render/src/mesh.rs`: the corners of a rounded ring stay as round when the box is
  stretched. Every shape, the station among them, faces outward at any size.
- In the app: a tie to a node is drawn only when one of its ends is chosen; back climbs out
  of a pod through its rack, its island and its cluster.

## Against a running cluster

2026-12-21, a throwaway k3s v1.34.1 in a container, reached through its own kubeconfig, with
`examples/kubernetes/lab.yaml` applied: three namespaces as islands (`shop`, `kube-system`,
and `default` holding only the `kubernetes` service); six deployments each a rack with the
right count (`web` 3 of 3, `api` 2 of 2, `broken` 0 of 1 and failed); the two pods nobody owns
together in one rack; `kube-dns`, `metrics-server` and `api` each over the rack of its pods;
`web` over the island, because its selector also matches a pod outside its deployment;
`nobody`, which selects nothing, over the island; eleven ties to the one node. Choosing a
deployment showed its count of ready pods on the card and lit its ties.

Not verified: a cluster with more than one node, jobs, daemon sets and stateful sets on a real
cluster (they are in the simulated one), and the layout by node on a real cluster since this
change.

## Open

- 2026-12-21: a rack shows the pods there are. A deployment that wants five and has three
  shows three units, and one scaled to nothing shows nothing.
- 2026-12-21: a job's pods stand under the job; the jobs of one cron job are separate racks.
- 2026-12-21: a namespace with nothing in it is not shown.
- 2026-12-21: where racks stand on an island says nothing: two that talk to each other are no
  nearer than two that do not.
- 2026-12-21: the board of a service is as large as the name of the rack under it, and hides
  part of what stands behind it from a low eye.
- 2026-12-21, later: islands are named from afar by signs ([names.md](names.md), D56); racks
  are not.
