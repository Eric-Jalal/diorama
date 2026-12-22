# Shapes for what things do

2026-12-22. A cluster is more than machines and what runs on them: there are stores, queues,
secrets, settings, identities, rules, schedules. Until now a thing that was none of a rack, a
unit, a hub, a gate, a tower, a globe, a drum, a laptop or a cloud could only be one of five
plain solids, told apart by the word on it. This is the set of shapes for the rest.

![Eighteen shapes, each standing with the others of its family](../shots/31-roles.png)

```
{"op":"kind","name":"bucket","shape":"bucket","size":[1.6,1.7,1.6],"color":[0.3,0.62,0.5]}
{"op":"kind","name":"queue","shape":"belt","size":[2.8,0.9,1.1],"color":[0.85,0.55,0.3]}
{"op":"kind","name":"secret","shape":"lock","size":[1.0,1.35,0.55],"color":[0.8,0.66,0.3]}
```

`examples/shapes/roles.jsonl` shows all of them: `diorama --file examples/shapes/roles.jsonl`.

**Obsolete since 2026-12-22, later the same day: seventeen of the eighteen are now drawn as
tokens, a low tile with a sign on its top ([tokens.md](tokens.md), D79 to D84). What each
shape is for, D63, D68 and D69 still hold. The table below, the frames, D64 to D66 and the
part of D67 that names `pipe` and surfaces that face in or out describe the first drawing and
are kept as they were written.**

## The shapes

| Shape | What it is | What it is for | Its lamp | Its gauge | Its name |
|---|---|---|---|---|---|
| `server` | a case on feet: a plate, three bays, a grille | a machine that stands alone | a light beside the bays | a bar under the light: its load | on its face |
| `bolt` | a bolt of lightning on a round foot | what runs only when it is called: a function | a ring on its foot | | on a board over it |
| `clock` | a round case on a foot, two hands | what happens by the hour: a schedule | where the hands turn | | on a board |
| `dish` | a dish on a mast, turned up and forward | what is handed out at the edge: a delivery network | where the dish gathers | | on a board |
| `shield` | a shield on a foot, a field inside its border | rules about what may pass: a firewall, a policy | a bar across the field | | on a board |
| `chip` | a dark package with pins, a lid in its colour | what is kept in memory: a cache | a corner of the lid | along the lid: how full | on a board |
| `bucket` | a pail with a metal lip and a handle | a store things are dropped into whole: objects | a band round it | | on a board |
| `disk` | a drive on its edge, a platter on its face | a volume that is mounted | a corner of its face | under the platter: how full | on its face, under the platter |
| `silo` | a ribbed wall, a roof to a point | a great store that is asked questions: a warehouse, logs | a band under the eave | a glass up its front: how full | on a board |
| `belt` | a belt on legs, three parcels in line | what waits its turn: a queue, a pipeline | at its head | along its side: how much waits | on a board |
| `mast` | a mast, rings of light that widen downward | what is told to all who listen: a topic, a stream | at its tip | | on a board |
| `shelf` | shelves between posts, ribbed boxes on them | a store of things that were built: a registry | on its head | | on its head |
| `lock` | a padlock | what is kept secret: a secret, a key | its keyhole | | on a board |
| `sheet` | a sheet of writing on a foot, a corner turned | settings that are read: a configuration | at its top left | | on the sheet |
| `badge` | a badge with a clip, a face behind glass | who a thing is: a machine's identity, a certificate | at its top right | | on the badge |
| `pawn` | a pawn | a person, or a group of them | its collar | | on a board |
| `dial` | half a round case on a foot, a needle | what measures and acts on it: an autoscaler, an alarm | its needle | along its foot: its load | on a board |
| `plan` | a drawing board leaning forward, a plan in light | how things are meant to be: a declared application | along its lower edge | | on a board |

![What runs](../shots/32-roles-run.png)
![What keeps](../shots/33-roles-keep.png)
![What passes on](../shots/34-roles-pass.png)
![Who and what may](../shots/35-roles-allow.png)
![What steers](../shots/36-roles-steer.png)

## Decisions

**D63, 2026-12-22. A thing is drawn by what it does, not by who sells it.** A store of
objects is a pail whether it is one vendor's bucket or another's; a queue is a belt; a secret
is a padlock. The word on the thing, its kind, says what its maker calls it. So the picture of
an estate reads the same on any provider, a new provider is a list of kinds and no new
drawing, and the number of shapes stays small enough to know by heart: forty-one, of which
these are eighteen. One shape for each product was the other way; there are hundreds of
products, and nobody would learn them.

**D64, 2026-12-22. The eighteen, and the thing each is.**
([`roles.rs`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/roles.rs#L1), [`Shape`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/model/src/kind.rs#L50)) Each is a thing one knows from the
world or from a diagram, chosen so that its outline alone tells it from the others at the
size of a thumbnail: nothing else is a bolt, a pail, a padlock or a pawn. Where two things
are near in meaning they are kept apart in outline: a `drum` (a database, three discs) and a
`silo` (a warehouse, a roof to a point); a `clock` (a whole circle, two hands) and a `dial`
(half a circle, one needle); a `sheet` (lines of writing) and a `badge` (a face).

**D65, 2026-12-22. Every one has a lamp, and a gauge only where a fill means something.**
([`tests`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/roles.rs#L480)) The lamp shows the thing's status as on every other shape, and is a
part of the thing: the keyhole of the lock, the needle of the dial, the collar of the pawn.
A gauge is there where a number from nothing to full is the question one asks of the thing:
how full a disk, a silo or a cache is, how much waits on a belt, how loaded a server or what
a dial measures is. The others have none; a bar that never fills is noise.

**D66, 2026-12-22. What stands on edge reads the same from behind.**
([`clock`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/roles.rs#L70), [`disk`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/roles.rs#L204), [`sheet`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/roles.rs#L326), [`badge`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/roles.rs#L349), [`dial`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/roles.rs#L401)) The eye
goes all the way round. A clock, a disk, a sheet, a badge and a dial have their face on both
sides, the back mirrored so that it reads the right way from there; the name of a disk, a
sheet or a badge is written on whichever side the eye is on, as on every face (D19).

**D67, 2026-12-22. They are built from surfaces round any axis.**
([`skin`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/mesh.rs#L389), [`ribbon`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/mesh.rs#L394), [`face`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/mesh.rs#L431), [`pipe`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/mesh.rs#L443), [`circle`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/mesh.rs#L528), [`Way`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/mesh.rs#L116))
The builder could only turn a ring about the upright axis. A clock's case, a dish's bowl, a
padlock's shackle and a pail's handle turn about others. So: `circle` is a ring about any
point in any plane; `skin` the surface between two such rings, facing away from their middle,
toward it, or one way all round, with normals that follow the surface so that a cone or a
bowl is lit as one; `ribbon` the same for a part of the way round; `face` the flat end of a
ring that bulges all round; `pipe` a round bar along a bent path. As before, every point is a
part of the box plus a number of units, so a shape fills whatever box its kind gives it. A
shape in a box far from the proportions it was drawn for is stretched: a clock in a wide box
is an oval. The example file gives sizes that suit.

**D68, 2026-12-22. A board over a thing is as wide as the thing is broad.**
([`board`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/render/src/shapes.rs#L633)) ~~The board of a name in the air was 1.3 times the longer side of the
thing's foot.~~ It is 1.3 times the mean of the two sides (their product's square root). For
a thing with a square foot nothing changes. A belt, three times as long as it is deep, had a
board three times a neighbour's, and its name shouted over the rest.

**D69, 2026-12-22. A frame can be taken before a thing without choosing it.**
([`--at`](https://github.com/Eric-Jalal/diorama/blob/bd8e94f79dc6c5d2ca7ec3e8dff9af01490c95e2/crates/app/src/shot.rs#L64)) `--shot` with `--at TEXT` opens the first thing that
matches, frames it and chooses nothing, so the frame shows the world and not the panel of
details. The frames of the families above were taken so.

## Tests

- In `crates/render/src/mesh.rs`: every shape, closed and open, faces outward at three sizes
  and keeps to its box (as before, now forty-one shapes); a surface round any axis faces the
  way it is told, out, in or one way, and is wound as its normal says; a pipe keeps its
  thickness round a bend and is closed at its ends.
- In `crates/render/src/roles.rs`: every one of the eighteen has a lamp and shows its own
  colour; the six that fill have a gauge and the others none, and a store fills upward, a
  queue along its length; a clock, a disk, a sheet, a badge and a dial have as much lamp,
  plate, glass, light and gauge facing back as front.
- In `crates/render/src/shapes.rs`: a server, a disk, a shelf, a sheet and a badge carry
  their name on their face, on the side the eye is on; the rest on a board; a long thing's
  board is no wider than a square one's of the same area.
- In `crates/model/tests/wire.rs`: each of the eighteen is read from its lower-case name, is
  a thing and not a place, and those on a round foot are set out by their widest side.

## Open

- 2026-12-22: ~~no source uses these yet.~~ **Since 2026-12-22** the catalogue names them
  for the kinds of four providers ([resources.md](resources.md)). The Kubernetes source
  still shows only what it showed, and nothing reads a cloud provider. A file or a program
  can name them today.
- 2026-12-22: a kind must give a size that suits its shape; nothing tells the writer of a
  file when a clock has become an oval.
- 2026-12-22: the rings of a mast and the discs on a disk's face have no under side and no
  rim: seen edge on from below they are thin.
- 2026-12-22: a thing of a kind nobody declared is still a plain box.
