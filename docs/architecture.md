# How Diorama is built

Written 2026-12-16.

## The idea

A cluster is described, not drawn. A **source** says what exists and how it changes, in ~~six~~
~~seven~~ eight kinds of small change (since 2026-12-29 the seventh, `flow`, says what passes
along a link: [graphics/traffic.md](graphics/traffic.md); and the eighth, `check`, says one thing
that is known of a link and how: [graphics/proof.md](graphics/proof.md)). The engine keeps the resulting **world**, gives every thing in it a place
in space, decides how much to draw from where the eye is, and draws it. No part of the engine
below the sources knows what a pod is.

```
 sources                       world            layout              stage            renderer
 ───────                       ─────            ──────              ─────            ────────
 kube     (a real cluster) ─┐
 sim      (a made-up one)  ─┼─ deltas ─▶ entities ─▶ a centre and a size ─▶ what is open, ─▶ solids
 file     (written down)   ─┤           relations    for every entity      selected and      lines
 program  (anything else)  ─┘           kinds                              moving            quads
            ▲                                                                 │
            └───────────────── requests: details of this, this was opened ───┘
```

## The crates

| Crate | What it holds | Depends on |
| --- | --- | --- |
| `diorama-model` | entities, relations, kinds, deltas, the world, the source contract | serde |
| `diorama-layout` | positions, opening by distance, the scene, picking | model, glam |
| `diorama-render` | solids, lines and text into any target, on wgpu | glam, wgpu, fontdue |
| `diorama-feed` | a file or a program as a source | model, serde_json |
| `diorama-kube` | the Kubernetes kinds, a simulated cluster, the real client (feature `client`) | model, kube |
| `diorama` | the window, the camera, the card, search | all of the above, winit |

The first four have no idea what Kubernetes is, and build for a headset as they are.

## The world

- An **entity** has a key, a kind, a name, an optional parent, a status, an optional load from
  0 to 1, and free attributes. Parents make the tree: cluster, node, pod, container.
- A **relation** is a directed link of some kind between two keys.
- ~~A **kind** says how its entities are mapped into space: shape (`box`, `cylinder`, `sphere`,
  `octahedron`, `hexagon`), size, colour, the attribute its entities are grouped and coloured by,
  the plane it hovers on, the order among siblings, and how near the eye must be before it opens.~~
  **Obsolete since 2026-12-16**: there are more shapes, and a kind also says how it arranges its
  children; see the next line.
- 2026-12-16: a **kind** says how its entities are mapped into space: its shape (the plain solids
  above, and `rack`, `unit`, `crate`, `clip`, `card`, `hall`, `hub`, `gate`), how it arranges what
  is inside it (`floor`, `stack`, `row`), size, colour, the attribute its entities are grouped
  and coloured by, the plane it hovers on, the order among siblings, and how near the eye must be
  before it opens. See [graphics/shapes.md](graphics/shapes.md).
- 2026-12-16: seven more shapes (`plot`, `plaza`, `tower`, `globe`, `drum`, `laptop`, `cloud`), and a
  kind may say how the links of that kind are drawn (`thread`, `cable`, `pipe`, `tunnel`). A plot or a
  plaza marks off a network. See [graphics/networks.md](graphics/networks.md).
- 2026-12-21: one more shape (`isle`) and one more arrangement (`pack`). Ground is round: a hall, a
  plot, a plaza and an island are discs that keep a shore for their name. See
  [graphics/islands.md](graphics/islands.md).
- 2026-12-21: one more shape (`station`, a rack on a plinth) and one more way to draw a link (`tie`,
  drawn only when one of its ends is chosen). The Kubernetes source sets a cluster out by workload
  unless asked to set it out by node. See [graphics/workloads.md](graphics/workloads.md).
- 2026-12-21: one more shape (`dome`, round ground under a shell one sees through). The renderer draws
  what one sees through after what is solid. See [graphics/domes.md](graphics/domes.md).
- 2026-12-22: eighteen more shapes, for what a thing does: `server`, `bolt`, `clock`, `dish`,
  `shield`, `chip`, `bucket`, `disk`, `silo`, `belt`, `mast`, `shelf`, `lock`, `sheet`, `badge`,
  `pawn`, `dial`, `plan`. See [graphics/roles.md](graphics/roles.md).
- 2026-12-22: seventeen of those shapes are tokens: a low tile in the kind's colour with a sign on
  its top. See [graphics/tokens.md](graphics/tokens.md).
- 2026-12-29: a kind may say how many there are of a thing of it (`copies`: `one`, `members`,
  `many`), from which single points of failure are worked out. See
  [graphics/single-points.md](graphics/single-points.md).
- 2026-12-22: a kind may carry a `label`, what is written on its things where that is not its
  name. A catalogue of kinds for Kubernetes, Argo CD, AWS and Google Cloud is known to every
  world, each kind under the name its provider's records give it. See
  [graphics/resources.md](graphics/resources.md).
  A kind is data. A source may define or redefine one at any time; an unknown kind is a plain box.
- **Status** is one of `unknown`, `done`, `ok`, `progressing`, `warn`, `error`. A closed parent
  shows the worst status inside it.

Rules the world keeps, so that sources can be simple:

1. Order does not matter. A child may come before its parent, a relation before its ends.
2. Saying the same thing twice changes nothing.
3. Removing an entity removes what is inside it.
4. A loop of parents cannot be stored.
5. Keys are paths. A source owns a prefix (`k8s/<context>/…`, `docker/local/…`) and may point
   at another source's keys in a relation.
6. Kinds are shared by name. A source names its kinds its own way (`docker-container`) unless
   it means the same thing as another source's.

## The lines a source speaks

One JSON object a line. These are the same lines `--dump` prints and `--file` and `--feed` read.

```
{"op":"kind","name":"bastion","shape":"hexagon","size":[2.4,2,2.4],"color":[0.55,0.6,0.7],"plane":0}
{"op":"put","key":"dc/rack1/h7","kind":"host","name":"h7","parent":"dc/rack1","status":"warn","load":0.8,"attrs":{"os":"linux"}}
{"op":"remove","key":"dc/rack1/h7"}
{"op":"link","from":"edge/bastion","to":"dc/rack1/h7","kind":"tunnels"}
{"op":"unlink","from":"edge/bastion","to":"dc/rack1/h7","kind":"tunnels"}
{"op":"clear","prefix":"dc/"}
{"op":"flow","from":"edge/bastion","to":"dc/rack1/h7","kind":"tunnels","rate":12,"pressure":0.4}
{"op":"check","from":"edge/bastion","to":"dc/rack1/h7","kind":"tunnels","rung":"served","ok":false,"by":"endpoints of dc/h7","says":"no endpoint is ready (0 of 1)"}
```

Since 2026-12-29 there is an eighth kind of change, `check`: one thing known of a link, on one
rung of the ladder it is verified on (`declared`, `resolves`, `served`, `allowed`, `seen`),
with where it is known from and what was read there. See [graphics/proof.md](graphics/proof.md).

Only `op` and `key` (and `kind` for a `put`) are required. A program may also send events and
receive questions:

```
out  {"event":"detail","key":"dc/rack1/h7","detail":{"sections":[
       {"section":"fields","title":"Disks","rows":[["sda","ok"],["sdb","failing"]]},
       {"section":"text","title":"Log","body":"..."}]}}
in   {"ask":"detail","key":"dc/rack1/h7"}
in   {"ask":"open","key":"dc/rack1/h7"}
```

Since 2026-12-30 a source that knows when things happened may say how much there was of
something through a stretch of time, and may be asked for another stretch. Moments are
milliseconds since 1970. A source that knows nothing of time ignores the question. See
[research/narrow.md](research/narrow.md).

```
out  {"event":"tally","source":"logs","tally":{"what":"lines that may announce a fault","from":1798545600000,"step":15000,"steps":3,"of":[["dc/rack1/h7",[0,4,1]]],"found":[["dc/rack1/h7/fault-0",[0,1,0]]],"stretch":[1798545605000,1798545640000],"follows":true,"whole":true,"note":""}}
in   {"ask":"window","from":1798545600000,"to":null}
```

`examples/docker/feed.py` is a complete source in about a hundred lines.

## The layout

- Children stand on their parent's floor, packed in shelves, in a stable order.
- 2026-12-16: on the ground itself, things of one order are packed together and the orders stand
  side by side from left to right, their fronts in line.
- 2026-12-16: shelves are one of three arrangements. A kind may instead stack its children in
  columns, all made the same size (the units of a rack), or set them in a row with their faces
  flush (the containers of a pod). On a floor, what is taller than it is deep gets an aisle in
  front of it, so a row of racks does not hide the next.
- A kind with a plane above 0 hovers over its parent, and takes the free place nearest to the
  middle of what it is linked to: a service hangs over its own pods.
- **Opening changes what is drawn and never where.** A closed thing takes exactly the room its
  contents need, so opening it moves nothing around it. Positions depend on the world only, never
  on the camera. This is what lets zooming open things without the map sliding.
- A thing opens when it looks big enough from the eye, closes a little later than it opened, and
  stays open while it or something inside it is selected.
- An edge whose end is hidden inside a closed thing ends at that thing, and edges that end up
  between the same two things merge.
- Picking is a ray against boxes, the same for a mouse and for a hand.

## The renderer

- 2026-12-16: a solid is a shape from a set built in code, drawn at any size with its details
  kept: see [graphics/shapes.md](graphics/shapes.md).
- A frame is solids (instanced shapes with a colour, a load gauge and a status glow), lines
  (curves a fixed number of pixels wide, with dashes that travel), and quads (text and panels,
  on the screen or pinned to a point in the world).
- ~~It draws into whatever target it is given and keeps a uniform slot per eye, so a window, an
  image and the two eyes of a headset are the same to it.~~ **Obsolete since 2026-12-16**: see
  the next two lines.
- 2026-12-16: it draws onto whatever picture it is handed, and keeps for each eye its own
  layers (the lit scene, its depth, its shade and its glare), so a window, an image and the two
  eyes of a headset are still the same to it.
- 2026-12-16: a frame is lit: shadows from a key light, high dynamic range, ambient occlusion,
  glare from what glows, and a finish that keeps hue. See [graphics/light.md](graphics/light.md).
- Text is the engine's own: one font atlas, one pipeline. There is no interface toolkit.
- 2026-12-16: names are written on the things themselves, in the world, in a second typeface kept
  as a distance field. See [graphics/names.md](graphics/names.md).

## The Kubernetes source

Read-only: `get`, `list`, `watch`, `pods/log`. See the kinds in `crates/kube/src/kinds.rs` and
the mapping in `crates/kube/src/objects.rs`. Routes are what selectors and ingress rules declare.
Load is CPU used over what was asked for, from the metrics API when the cluster has one.

## What is not there yet

- Deployments, jobs, volumes, claims and config as entities.
- Traffic that really flowed (a mesh or eBPF source would add it as relations).
- ~~Other arrangements than shelves;~~ (**done 2026-12-16**: stacks and rows) bundled routes; exit
  animations.
- Rebuilding only the changed branch of the layout.
- A socket between a machine with credentials and a viewer elsewhere.
