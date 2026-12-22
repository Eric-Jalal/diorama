# Shapes

What things look like and how they stand. All of it dates from 2026-12-16 unless a line says
otherwise.

![A hall of racks](../shots/12-hall.png)
![Racks from near: units, containers, sidecars](../shots/13-racks.png)

## What a kind says

A kind names a shape and an arrangement
([`Shape`](https://github.com/Eric-Jalal/diorama/blob/dfc25e971fd1b46cb3e700714aa4012a9ccf6a16/crates/model/src/kind.rs#L6), [`Arrange`](https://github.com/Eric-Jalal/diorama/blob/dfc25e971fd1b46cb3e700714aa4012a9ccf6a16/crates/model/src/kind.rs#L85)):

```
{"op":"kind","name":"node","shape":"rack","arrange":"stack","size":[1.9,3.2,1.3]}
{"op":"kind","name":"pod","shape":"unit","arrange":"row","size":[1.3,0.5,1.15],"group_by":"namespace"}
{"op":"kind","name":"container","shape":"crate","size":[0.82,0.36,0.96]}
```

| Shape | Closed | Open |
|---|---|---|
| `box`, `cylinder`, `sphere`, `octahedron`, `hexagon` | the plain solid; a box has cut edges, a lamp and a gauge | a floor under its children |
| `rack` | a cabinet: slatted door, a lamp, a gauge, a plate for its name | a plinth, four posts, a top frame; the plate, lamp and gauge stay |
| `unit` | a drawer of a rack: a plate on its face, a lamp, a gauge, a handle | a drawer with its front off |
| `crate` | a shipping container: ribbed walls, a door with lock bars | (holds nothing) |
| `clip` | a small module with a bar that hitches it to its neighbour | |
| `card` | a thin card | |
| `hall` | ~~a slab with a tiled top and a line of light~~ | ~~a tiled floor with a line of light set in from its edge~~ |
| | **Obsolete since 2026-12-21**: a low disc with a tiled top (see [islands.md](islands.md), D39) | **Obsolete since 2026-12-21**: a round floor of tiles, marked by a line of light 9% of its radius in from its rim (D35, D36) |
| `hub` | six sides, a ring of light, glass on top | |
| `gate` | two posts and a lintel, lit inside | |

**Since 2026-12-22** there are eighteen more, for what a thing does (a store, a queue, a
secret, a person): see [roles.md](roles.md).

| Arrangement | What it does |
|---|---|
| `floor` | side by side in shelves ([`shelve`](https://github.com/Eric-Jalal/diorama/blob/1a6c4da661d29c19485d4570b29b92d50791c536/crates/layout/src/layout.rs#L245)) |
| `stack` | one above the other, eight to a column, all made the size of the largest ([`stack`](https://github.com/Eric-Jalal/diorama/blob/1a6c4da661d29c19485d4570b29b92d50791c536/crates/layout/src/layout.rs#L279)) |
| `row` | left to right, each its own size, faces flush ([`row`](https://github.com/Eric-Jalal/diorama/blob/1a6c4da661d29c19485d4570b29b92d50791c536/crates/layout/src/layout.rs#L298)) |

**Since 2026-12-21 this is the layout by node, shown with `--by node`. By default a cluster is
set out by workload: see [workloads.md](workloads.md).** The Kubernetes vocabulary uses them
like this ([`kinds`](https://github.com/Eric-Jalal/diorama/blob/745b3eafaf02316299706539f4d7fd258a524248/crates/kube/src/kinds.rs#L20)):
a cluster is a hall; a node is a rack that stacks its pods; a pod is a unit that sets its
containers in a row; a container is a crate, a sidecar a clip, an init container a card; a
service is a hub over its pods and an ingress a gate over the services.

## Decisions

**D08, 2026-12-16. A point of a shape has a part that stretches and a part that does not.**
A thing's size comes from what it holds, so a shape must be drawn at any size. Each vertex is
an anchor inside the unit cube, stretched to the thing's size, plus an offset in units, which
is not ([`P`](https://github.com/Eric-Jalal/diorama/blob/e9f935d575843661a380a29c1f0364f07d61cad4/crates/render/src/mesh.rs#L60), placed in
[`reach`](https://github.com/Eric-Jalal/diorama/blob/e9f935d575843661a380a29c1f0364f07d61cad4/crates/render/src/shaders/place.wgsl#L19)). A post is anchored to a corner and
offset inward by its thickness: it is as thick in a rack of three columns as in a rack of one.
One mesh a shape, any size, no rebuilding.

**D09, 2026-12-16. The unit of a kind's details is the smallest side it declares.** A feed that
makes its hosts ten times larger gets details ten times larger, without saying so.

**D10, 2026-12-16. Patterns are worked out in the shader and fade before they shimmer.** Ribs,
slats and tiles repeat at a fixed pitch in units, however large the thing; a mesh cannot hold
a number of ribs that depends on the size. Each fades out as its pitch nears the size of a
pixel ([`shown`](https://github.com/Eric-Jalal/diorama/blob/e9f935d575843661a380a29c1f0364f07d61cad4/crates/render/src/shaders/solid.wgsl#L47)).

**D11, 2026-12-16. Surfaces carry a paint, not a colour.** The body colour, the status colour
and the load come once for each thing; the paint of a surface says what to make of them
([`paint`](https://github.com/Eric-Jalal/diorama/blob/e9f935d575843661a380a29c1f0364f07d61cad4/crates/render/src/mesh.rs#L13), read in
[`solid.wgsl`](https://github.com/Eric-Jalal/diorama/blob/e9f935d575843661a380a29c1f0364f07d61cad4/crates/render/src/shaders/solid.wgsl#L68)): the body plain, ribbed, tiled,
darker or as a plate; metal; slats; glass; a lamp; a gauge; a light in the body's own colour.

**D12, 2026-12-16. A node is a rack and its pods are stacked in it.** (Since 2026-12-21 only
with `--by node`; by default the rack is what owns the pods, [workloads.md](workloads.md) D43.) Units stacked in a rack
are what a rack is, and standing in an aisle is what diving into a cluster should be on a
headset. The cost is that a row hides the row behind it from some angles, which a tray of
blocks never did. Three things answer it: racks stand in rows that all face the front, with an
aisle of 0.8 of their height; the default view stands lower (32° up, 29° round); and an open
rack is a frame one sees through from every side.

**D13, 2026-12-16. Racks in one hall are made equally tall.** A rack with three pods beside a
rack with eight shows its free room as empty space, as a real one would.

**D14, 2026-12-16. A lamp and a stain are separate.**
([`lamp`](https://github.com/Eric-Jalal/diorama/blob/745b3eafaf02316299706539f4d7fd258a524248/crates/app/src/stage.rs#L203)) A thing that is well shows a calm green lamp
and keeps its own colour. A thing in trouble has its body taken over by the colour of the
trouble, and beats if it failed. A shut thing shows the worst inside it, less strongly.

**D15, 2026-12-16. A quiet link ends at the top of the rack; a chosen one runs to the unit.**
([`feed`](https://github.com/Eric-Jalal/diorama/blob/745b3eafaf02316299706539f4d7fd258a524248/crates/app/src/stage.rs#L296)) Every route drawn to every pod's face would
cover the faces. Unchosen routes end where the cable would enter the rack and are drawn once
for each rack; the routes of what is chosen or pointed at run on as lit cables to the faces
of the units ([`socket`](https://github.com/Eric-Jalal/diorama/blob/745b3eafaf02316299706539f4d7fd258a524248/crates/app/src/stage.rs#L279)).

**D16, 2026-12-16. What is chosen stands in corner brackets,** drawn as lines
([`brackets`](https://github.com/Eric-Jalal/diorama/blob/745b3eafaf02316299706539f4d7fd258a524248/crates/app/src/stage.rs#L256)). The box edges that carried the outline
before do not exist on a rack or a hub.

**D17, 2026-12-16. An open thing is still its whole box; a ray meets only its floor.**
(Since 2026-12-21 the floor of round ground is met as a disc, and shut ground on its lid:
[islands.md](islands.md), D39 and D40.)
([`grip`](https://github.com/Eric-Jalal/diorama/blob/1a6c4da661d29c19485d4570b29b92d50791c536/crates/layout/src/scene.rs#L24)) The frame of an open rack spans the rack, so
the thing drawn is the whole box, while a click passes through the frame to the unit behind
it.

## What was measured

2026-12-16, MacBook Pro M2 Pro, release build, `--bench 200 --size 2880x1800`:

| Scene | A frame | A second |
|---|---|---|
| 12 simulated nodes, 117 solids drawn | 9.6 ms | 104 |
| 60 simulated nodes, zoomed in, 457 solids drawn | 12.8 ms | 78 |

## Tests

- [`every_shape_faces_outward_at_any_size_and_keeps_to_its_box`](https://github.com/Eric-Jalal/diorama/blob/e9f935d575843661a380a29c1f0364f07d61cad4/crates/render/src/mesh.rs#L324):
  every triangle of every shape, closed and open, at three sizes.
- [`a_detail_keeps_its_size_when_the_thing_is_stretched`](https://github.com/Eric-Jalal/diorama/blob/e9f935d575843661a380a29c1f0364f07d61cad4/crates/render/src/mesh.rs#L357).
- In `crates/layout/tests/layout.rs`: the units of a rack are alike and inside its frame; a
  row keeps each thing its size with faces flush; racks are equally tall and rows leave an
  aisle; ~~a hall keeps room in front for its name~~ (**obsolete since 2026-12-21**: a hall is
  round and keeps a shore all round, see [islands.md](islands.md)); a link meets a unit on its
  face and a rack on its top.
- The three kind lines above are read by the engine in
  `the_lines_the_documents_show_are_lines_the_engine_reads`.

## Open

- ~~2026-12-16: names are still tags floating on the screen, placed for the old boxes. Labels on
  the things themselves replace them next.~~ **Resolved 2026-12-16**: see [names.md](names.md).
- 2026-12-16: a shut rack is a dark cabinet with one lamp; it does not show how many of its
  pods are well. (2026-12-21: a rack of replicas opens from further away, so it is shut less
  often, [workloads.md](workloads.md) D49; shut, it is still a cabinet with one lamp.)
- 2026-12-16: things all face the front. There is no turning a shape yet.
- 2026-12-16: the plain floor of an open box is still sized by its smallest child.
