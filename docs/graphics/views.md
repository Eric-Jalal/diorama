# Views: the city and the country

2026-12-29. Q9 of [the research](../research/README.md): does one layout answer every
question?

![The city: a cluster as a floor, its namespaces as islands, its workloads as racks on them](../shots/67-city-cluster.png)
![The country: the same cluster as one sphere, its workloads standing apart on open ground](../shots/68-country-cluster.png)

## The question

The layout there was puts every thing inside what it belongs to: a pod in its rack, the
rack on the island of its namespace, the island on the floor of its cluster, the cluster in
its subnet. It is dense, and it answers what runs where. It answers badly what can talk to
what, because belonging is drawn as ground with an edge, and an edge reads as a fence.
A namespace is drawn as an island, and a namespace fences nothing in: in a cluster every
pod can reach every other pod unless a policy says otherwise
([Kubernetes: network policies](https://kubernetes.io/docs/concepts/services-networking/network-policies/)).
The picture says more than is true.

Can the same world be laid out so that an edge is drawn only where there is one?

## What is known

Laying a network out in regions that stand for one attribute of its nodes, and not by the
pull of its links, makes the regions mean something: where a node lies says what it is
([Shneiderman and Aris 2006](https://www.cs.umd.edu/users/ben/papers/Shneiderman2006Network.pdf),
semantic substrates). Which attribute is chosen decides which question the picture
answers; no one choice answers all of them. The layout there was chose belonging. This one
chooses the network.

## Decisions

**D116, 2026-12-29. A view is a way of laying one world out, and nothing else.**
([`View`](https://github.com/Eric-Jalal/diorama/blob/99b838b2581f73aedc642c94465b8e5c269af05f/crates/layout/src/view.rs#L8), [`Layout::build_as`](https://github.com/Eric-Jalal/diorama/blob/99b838b2581f73aedc642c94465b8e5c269af05f/crates/layout/src/layout.rs#L136)) The world, its keys, its
links and every finding (single points, ways in, guards, pressure) are the same in each
view. `v` goes to the next view, `--view` names one, the title says which it is. Every
thing moves from where it stood to where it stands, and the camera goes home in the new
layout ([`look`](https://github.com/Eric-Jalal/diorama/blob/99b838b2581f73aedc642c94465b8e5c269af05f/crates/app/src/app.rs#L122)).

**D117, 2026-12-29. The layout there was is the city.** Dense, and built by what belongs to
what. Nothing in it is changed: a test holds it to what it was.

**D118, 2026-12-29. In the country only a network encloses.**
([`shape`](https://github.com/Eric-Jalal/diorama/blob/99b838b2581f73aedc642c94465b8e5c269af05f/crates/layout/src/view.rs#L47), [`open`](https://github.com/Eric-Jalal/diorama/blob/99b838b2581f73aedc642c94465b8e5c269af05f/crates/layout/src/view.rs#L57)) Ground that marks off a network stays
as it is: the internet, a network, a subnet. The floor of a cluster becomes a sphere: it
is a network of its own. An island, which groups by purpose (a namespace, the machines),
becomes open ground: it still holds its things together, but it is not drawn, it is never
shut, and a pointer passes through it. A sign over its middle names it.

**D119, 2026-12-29. In the country things stand apart.**
([`pack`](https://github.com/Eric-Jalal/diorama/blob/99b838b2581f73aedc642c94465b8e5c269af05f/crates/layout/src/layout.rs#L429)) Each thing keeps a circle 1.7 times its own
around it. Ground keeps none: the first try gave the room at every level, and four levels
of 1.7 left spheres that were nearly all emptiness. Open ground keeps a third of it, so
that its groups can still be told from each other.

**D120, 2026-12-29. In the country a connection between networks is a wall with a gate.**
([`walls`](https://github.com/Eric-Jalal/diorama/blob/99b838b2581f73aedc642c94465b8e5c269af05f/crates/app/src/stage.rs#L1170), [`wall`](https://github.com/Eric-Jalal/diorama/blob/99b838b2581f73aedc642c94465b8e5c269af05f/crates/app/src/stage.rs#L1219)) Where a tunnel or a pipe crosses
into a network, a stretch of that network's rim is walled in the colour of the connection:
rails, posts, and a taller gate that the line passes through. A tunnel walls the network
it leads into; a pipe joins two networks as equals and walls both. Lines that cross at one
place share one wall. In the city a tunnel is a tunnel and nothing more.

**D121, 2026-12-29. The two are called city and country.** One is built up and dense, the
other is wide with borders in it. The names are held in one place
([`name`](https://github.com/Eric-Jalal/diorama/blob/99b838b2581f73aedc642c94465b8e5c269af05f/crates/layout/src/view.rs#L26)).

![The estate in the country: two networks as spheres, a cluster as a sphere inside each, the internet and the office apart](../shots/69-country-estate.png)
![A network's rim walled twice: green where the tunnels from the office pass, blue where the pipe from the other network does](../shots/70-country-wall.png)

## The result

- On the simulated cluster the city draws eight pieces of ground with an edge: the floor
  and seven islands. The country draws one, the sphere. That is the number of fences
  there really are.
- The country is wider: more than 1.15 times across on the simulated cluster, and each
  thing's nearest neighbour is more than 1.4 times as far off. Each is still nearest to
  one of its own group.
- On the estate the dev network has two walls: one where the two tunnels from the office
  enter, one where the pipe from the other network does.

## Tests

- In `crates/layout/tests/layout.rs`: the city is the layout there was, item for item;
  in the country the islands are open ground, the floor is a sphere, what network a thing
  stands in is unchanged, things stand apart and stay with their group, and they stand on
  the floor under the open ground; open ground is open from any distance, and a ray onto
  it meets the floor beneath.
- In `crates/app/src/app.rs`: `v` lays the same world out as a country (same things, wider,
  moved, islands shown and not drawn, the camera home) and back to exactly where it was.
- In `crates/app/src/stage.rs`: a tunnel walls the network it leads into, on its rim, on the
  side it comes from, with a gate taller than the wall; a pipe walls both; a cable walls
  nothing; the city has no walls.
- In `crates/app/src/main.rs`: `--view` names a view and refuses a name it does not know.

## The limits

- Policies are not read. A namespace that a policy does fence in is open ground all the
  same; the country says what holds by default.
- Open ground is never shut, so nothing inside a network folds away with distance: every
  rack of every namespace is drawn from afar. On thousands of workloads that will cost.
- A wall is a lattice of lines, not a solid, and two walls overlap where two connections
  cross a rim close together.
- The sphere is half a sphere and things still stand on its floor. In a headset they
  could hang in the whole of it.
- Two views. Nobody was asked which reads better, or whether the names fit.
