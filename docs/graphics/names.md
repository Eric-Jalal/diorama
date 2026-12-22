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
thing and cannot run into another. (Since 2026-12-21 ground that is too far to carry its name has a
sign instead: see Signs below, D56 to D58. ~~Signs are the one kind of name that is tested for
crowding.~~ **Obsolete since 2026-12-22:** a name that hangs in the air over its thing is tested
too, see Names in the air below, D60 to D62.)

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
| **since 2026-12-22**: on a board of its own beyond its far edge | every token | the board always faces the eye and stands over the token on the screen ([tokens.md](tokens.md), D84) |
| on a board of its own, under it | hub, sphere, cylinder, octahedron, hexagon | the board always faces the eye; **since 2026-12-22** no larger on the screen than a sign, and only where no other name lies (D60, D61) |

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

## Signs (2026-12-21)

![The estate from the home view, every network, subnet, cluster and island named](../shots/28-signs.png)
![A cluster from the home view, its islands named](../shots/29-signs-cluster.png)

**D56, 2026-12-21. Ground too far to carry its name gets a sign.**
([`signs`](https://github.com/Eric-Jalal/diorama/blob/f2353a38302b11f8a1303eb297a73a443e939e40/crates/app/src/stage.rs#L363), [`Wanted`](https://github.com/Eric-Jalal/diorama/blob/f2353a38302b11f8a1303eb297a73a443e939e40/crates/app/src/stage.rs#L21)) The name of ground is written round its shore
and grows with the ground ([islands.md](islands.md), D36). A small island beside a large one
therefore had a name too small to read from where both were in view, and from the home view
most of a world was unnamed. A sign is the kind and the name of such ground on a board that
~~hangs from its shore where that is nearest the eye~~, faces the eye, and has letters 13 pixels
high (times the scale of the screen) from any distance. ~~It hangs outside the ground it
names, so it does not cover it.~~ **Obsolete since 2026-12-22:** it hangs over the middle of
its ground (D70). Ground gets one when it is at least 34 pixels across (fully
at 50, times the scale): smaller than that it is not worth naming from there.

**D57, 2026-12-21. A sign and a name written on the ground give way to each other.**
([`ground`](https://github.com/Eric-Jalal/diorama/blob/f2353a38302b11f8a1303eb297a73a443e939e40/crates/app/src/stage.rs#L301)) The name of ground is now written on it when its letters would be 11
pixels high and is fully there at 14 (it was 7 and 10, as for every other name); the sign
fades out over the same range. So one sees the sign or the name, at about the same size,
and never neither.

**D58, 2026-12-21. Nothing hides a sign, and no sign lies over another.**
([`Frame::signs`](https://github.com/Eric-Jalal/diorama/blob/f2353a38302b11f8a1303eb297a73a443e939e40/crates/render/src/draw.rs#L128), [`sign`](https://github.com/Eric-Jalal/diorama/blob/f2353a38302b11f8a1303eb297a73a443e939e40/crates/render/src/renderer.rs#L222),
[`hung`](https://github.com/Eric-Jalal/diorama/blob/f2353a38302b11f8a1303eb297a73a443e939e40/crates/app/src/stage.rs#L380)) A sign is drawn after everything else in the world, with no test of
depth: it names a thing one sees, and a rack in front of an island's shore must not take
its name away. The largest ground on the screen is served first. ~~A sign whose place is
taken, by another sign or by a name written on its ground ([`written_on`](https://github.com/Eric-Jalal/diorama/blob/f2353a38302b11f8a1303eb297a73a443e939e40/crates/app/src/stage.rs#L326)), stands
over the far shore instead; if that is taken too it is left out.~~ **Obsolete since
2026-12-22:** it is lifted clear of what is there, or left out (D70). A thing that is chosen
or pointed at has its tag (D25) and no sign.

A sign is a board in the world, not a tag pinned to the screen: it would be drawn on a
headset. But it is drawn over things that are nearer, which two eyes will see as wrong.

![The estate from the home view: each sign over the middle of its ground](../shots/37-signs-over.png)
![A cluster from the home view: each island's name over its own racks](../shots/38-signs-over-cluster.png)

**D70, 2026-12-22. A sign hangs over the middle of the ground it names.**
([`at`](https://github.com/Eric-Jalal/diorama/blob/0ee744a27e9b5e0204735d28bc045f7576f723a1/crates/app/src/stage.rs#L339), [`signs`](https://github.com/Eric-Jalal/diorama/blob/0ee744a27e9b5e0204735d28bc045f7576f723a1/crates/app/src/stage.rs#L470)) Hung outside its ground, under the shore nearest
the eye (D56), a sign lay on whatever was in front of that shore. Between islands that lie
close that is the next island, and the sign read as the next island's name: in a legend of
seven islands most names seemed to belong to a neighbour. A sign now hangs over the middle
of its own ground, half a letter above the tallest thing on it, so it stands on what it
names and on nothing else's ground. It covers some of what is behind it; that was chosen
over a name one cannot place. A sign whose place is taken by another sign, or by a name
written on ground, is lifted clear of it if that takes no more than a line and a half, and
is left out otherwise. It no longer jumps to the far shore, where it lay on the island
behind. Nested ground (a network, the subnet in it, the cluster in that) has its signs one
above the other over the same middle, the tallest ground's highest.

### Tests

- In `crates/app/src/stage.rs`: a sign stands for ground until its own name can be read
  (each of two islands has one from far, neither carries its own name; from near an island
  carries its name and has no sign; what is chosen has none; an island a few pixels across
  has none); ~~a sign hangs below the near shore of its island~~ (**since 2026-12-22** it is
  centred over its island, above its middle and within its shores, D70) and is as tall on
  the screen from near and from far.
- In `crates/app/src/app.rs`: from the home view the islands of a cluster are named, every
  sign is large enough to read, and no sign lies over another.

### Open

- 2026-12-21: signs are for ground only. A rack is named on its header, which is too small
  to read from where a whole cluster is in view.
- 2026-12-21: on a headset a sign would be drawn over nearer things.
- 2026-12-21: signs are set afresh every frame; ~~one whose place is taken as the eye moves
  jumps to the far shore.~~ **Since 2026-12-22** one whose place is taken is lifted or left
  out (D70); it still appears and goes at once.
- 2026-12-22: a sign over the middle of its ground covers what stands behind that middle,
  and the signs of nested ground stand in the order of their heights, not of their nesting.

## Names in the air (2026-12-22)

![A cluster from near: the names of its services hang over their hubs, none over another](../shots/30-names-aloft.png)

A hub, a drum, a tower, a globe and every other thing with no flat face of its own carries its
name on a board that hangs over it and faces the eye (D19). Two things were wrong with such
boards. A board is a thing in the world, as wide as its thing is broad (since 2026-12-22 by
the mean of its two sides, not the longer: [roles.md](roles.md), D68), so from near it grew
until it covered what stood behind it: the name of a queue in front hid an island. And
nothing kept two of them apart: seen along a row, the names of the things in the row lay one
over the other, and none could be read.

**D60, 2026-12-22. A name in the air is never larger than one reads at ease.**
([`ALOFT`](https://github.com/Eric-Jalal/diorama/blob/ed6b1a6e41bb28d4a512bab072cbc29792dfbfe2/crates/app/src/stage.rs#L44), [`names`](https://github.com/Eric-Jalal/diorama/blob/ed6b1a6e41bb28d4a512bab072cbc29792dfbfe2/crates/app/src/stage.rs#L322)) Its letters are at most 13
pixels high (times the scale of the screen), the height of a sign's (D56). From further off the
board is its size in the world, shrinks with distance, and is left out under 7 pixels as
every name is (D23). From nearer the board is made smaller where it hangs, about the middle
of its lower edge, so it stays just over its thing and the thing grows under it. A name
written on a thing's own face is not held back: it is part of the thing.

**D61, 2026-12-22. A name in the air is written only where nothing else is written.**
([`aloft`](https://github.com/Eric-Jalal/diorama/blob/ed6b1a6e41bb28d4a512bab072cbc29792dfbfe2/crates/app/src/stage.rs#L398), [`room`](https://github.com/Eric-Jalal/diorama/blob/ed6b1a6e41bb28d4a512bab072cbc29792dfbfe2/crates/app/src/lettering.rs#L107), [`overlap`](https://github.com/Eric-Jalal/diorama/blob/ed6b1a6e41bb28d4a512bab072cbc29792dfbfe2/crates/app/src/stage.rs#L100)) The signs are set first,
as before; each takes its area of the screen. Then the names in the air, each taking the
area of the plate behind its letters with two pixels round it, in this order
([`rank`](https://github.com/Eric-Jalal/diorama/blob/ed6b1a6e41bb28d4a512bab072cbc29792dfbfe2/crates/app/src/stage.rs#L406)): what is chosen or pointed at; what is unwell, the worst first; the rest from
the nearest to the eye to the furthest. So where two would cross, the one that is in trouble
is the one that stays, and after it the one in front.

**D62, 2026-12-22. A name whose place is taken is lifted clear, or left out.**
([`lifted`](https://github.com/Eric-Jalal/diorama/blob/ed6b1a6e41bb28d4a512bab072cbc29792dfbfe2/crates/app/src/stage.rs#L430)) It is raised until its lower edge is over whatever lies where it
would hang, and written there if that is no further from its thing than a line and a half of
its own; otherwise it is not written. The thing still says what it is by its shape, and one
reads its name by moving nearer or pointing at it: what is chosen or pointed at is always
named, whatever lies there. Leaving a name out was chosen over making it smaller (it would
be unreadable) and over moving it far (it would no longer say which thing it names).

### Tests

- In `crates/app/src/stage.rs`: seven things on one island, seen from above, along the
  ground and from a corner: no two names lie over each other, and from above all seven are
  written. One thing seen from far, near and nearer: its name is smaller from far and the
  same size on the screen from near and nearer. Three things hovering one over the other,
  seen from above: two names are written, one lifted clear of the other; the unwell one is
  among them though it is the furthest, and so is one that is pointed at.

### Open

- 2026-12-22: a name that is left out comes back as the eye moves; it appears and goes at
  once, without fading.
- 2026-12-22: only signs and names in the air take room. A name in the air can still hang in
  front of a name written on the face of a thing behind it, and a sign can lie over either.
- 2026-12-22: a name hidden behind a thing in front of it still takes its room.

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
