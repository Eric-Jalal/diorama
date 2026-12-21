# Names

How a thing says what it is and what it is called. All of it dates from 2026-12-16 unless a
line says otherwise.

![Racks with their names](../shots/15-names-racks.png)
![Open pods: containers, sidecars and an init container](../shots/16-names-pods.png)

## What is written

On every thing: its kind on a chip in the thing's own colour, and its name. `NODE node-b-vb54`
on the header of a rack (since 2026-12-21, by default, `DEPLOYMENT api` or `STATEFULSET redis`:
the rack is what owns the pods, and `NAMESPACE shop` is written round the shore of its island), `POD redis-3` on the face of a unit, `CONTAINER nginx` on the door
of a container, `SIDECAR istio-proxy` on the module hitched beside it, `CLUSTER demo` on the
floor of the hall, `SERVICE cart` on a board under a hub.

A name is left out when its letters would be too small to read. That is the only rule that
hides one: there is no budget of names and no test for crowding, because a name lies on its own
thing and cannot run into another.

## Decisions

**D18, 2026-12-16. A name is written on the thing, in the world.** Before, names were tags on
the screen, placed largest first and dropped where they crowded: about one thing in five had
one. A name on the thing's own surface takes no room from any other name, is hidden by
whatever stands in front of the thing, and is where a name is on real hardware. It is also the
only kind that works on a headset, where nothing can be pinned to a screen.

**D19, 2026-12-16. Every shape says where its name goes.**
([`plate`](https://github.com/Eric-Jalal/diorama/blob/3d56a58aa7b2d845486074f43ccc1d23c4fc6264/crates/render/src/shapes.rs#L306)) A plate is a rectangle between two points of
the shape, so it stretches and keeps its margins as the shape does. It lies in one of three
ways ([`Lies`](https://github.com/Eric-Jalal/diorama/blob/3d56a58aa7b2d845486074f43ccc1d23c4fc6264/crates/render/src/shapes.rs#L277)):

| Lies | Shapes | Seen from behind |
|---|---|---|
| on the face | rack (its header), unit (its face; open, its rail), crate, clip, card, gate, a plain box | written on the back, the right way round |
| on the floor, along the front | ~~hall,~~ the floor of a plain open thing | turned to read from that side |
| **since 2026-12-21**: round the shore | open round ground: hall, plot, plaza, isle | the name is on whichever side the eye is on ([islands.md](islands.md), D37) |
| **since 2026-12-21**: across the top | round ground that is shut | level with the eye's right, from any side (D39) |
| on a board of its own, under it | hub, sphere, cylinder, octahedron, hexagon | the board always faces the eye |

[`Plate::board`](https://github.com/Eric-Jalal/diorama/blob/3d56a58aa7b2d845486074f43ccc1d23c4fc6264/crates/render/src/shapes.rs#L338) turns a plate into a board to write on
for a thing of a given size seen from a given side.

**D20, 2026-12-16. Letters are a distance field.** ([`script.rs`](https://github.com/Eric-Jalal/diorama/blob/3d56a58aa7b2d845486074f43ccc1d23c4fc6264/crates/render/src/script.rs#L144))
A name is read from one metre and from a hundred. Each letter is drawn once at 56 pixels an em
and stored as the distance to its edge, 7 pixels each way; the shader finds the edge again at
whatever size the letter covers. The field is built at start from the bundled face in about a
hundredth of a second (two passes of a linear-time distance transform), not shipped as a
picture.

**D21, 2026-12-16. A second typeface for the world.** Geist SemiBold: proportional, so a third
more of a name fits a plate than in the monospaced face of the HUD, and heavy enough to hold
at small sizes. Same family and licence as Geist Mono.

**D22, 2026-12-16. How a kind and a name are set on a plate.**
([`lettering`](https://github.com/Eric-Jalal/diorama/blob/96552554219c6a911332fc3fe8cc221016b4c60d/crates/app/src/lettering.rs#L30)) On one line, the kind on its chip and the
name after it; or the kind above the name, when that lets the letters be clearly larger. On a
broad face letters are held to 0.46 of the plate's height, so that `redis-2` does not shout
beside `api-4q5zgcpc5-n8v7m`; a strip, a floor and a board are there for the name and are
filled ([`most`](https://github.com/Eric-Jalal/diorama/blob/96552554219c6a911332fc3fe8cc221016b4c60d/crates/app/src/lettering.rs#L49)). Letters are never smaller than 0.19 of
the plate's height: a name that would need them smaller is cut with an ellipsis
([`fitted`](https://github.com/Eric-Jalal/diorama/blob/3d56a58aa7b2d845486074f43ccc1d23c4fc6264/crates/render/src/script.rs#L56)).

**D23, 2026-12-16. Too far is decided by the plate, not by the name.**
([`names`](https://github.com/Eric-Jalal/diorama/blob/96552554219c6a911332fc3fe8cc221016b4c60d/crates/app/src/stage.rs#L252)) A name is shown when the largest letters its
plate allows would be at least 7 pixels (times the scale of the screen), and is fully there at
10. So units of one size get their names together as one comes nearer, a level of the tree at
a time: the cluster, then racks and services, then pods, then containers.

**D24, 2026-12-16. A label is drawn in the scene, unlit, a hair toward the eye.**
([`label.wgsl`](https://github.com/Eric-Jalal/diorama/blob/3d56a58aa7b2d845486074f43ccc1d23c4fc6264/crates/render/src/shaders/label.wgsl#L30)) It is tested against depth, so
a unit in front hides the name behind it, and written 0.2% nearer the eye than its surface, so
the two do not fight. It takes no light and casts none: a name in a shadow reads as well as
one in the sun.

**D25, 2026-12-16. The tag on the screen stays for what is chosen or pointed at,**
([`tags`](https://github.com/Eric-Jalal/diorama/blob/96552554219c6a911332fc3fe8cc221016b4c60d/crates/app/src/stage.rs#L396)) with its kind, so that one name can always be
read from any distance.

## What was measured

2026-12-16, MacBook Pro M2 Pro, release build, `--bench 200 --size 2880x1800`: 9.5 ms a frame
with 12 simulated nodes, 13.2 ms with 60 zoomed in. Within the noise of the frames before
names.

## Tests

- The field: distances along a line are to the nearest mark; a dot of ink is bright in the
  middle and fades; every letter is there with its measures; text too long ends in an
  ellipsis.
- The plates: a name on a face is written on the side the eye is on; a name on a floor lies
  flat and reads from the eye's side; a card is written upward and what floats has a board
  that faces the eye; every shape has a plate with room to write.
- The lettering: a short name on one line as large as the plate allows; a long name under its
  kind; a name too long is cut and keeps letters one can read; the writing stays on its plate.
- Writing on a board is a quad a letter along its baseline.

## Open

- 2026-12-16: a name on a floor is written at the front only. ~~A hall seen from the side has
  its name sideways.~~ **Resolved for round ground 2026-12-21** ([islands.md](islands.md), D37);
  the floor of a plain open box is still written at the front only.
- 2026-12-16: no kerning, and only Latin letters and a few signs are in the field.
- 2026-12-16: two eyes share one set of boards; a board that faces the eye faces the point
  between them.
- 2026-12-16: every name is laid out again every frame. It does not show in the frame time at
  a few hundred things.
