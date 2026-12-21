# Islands

How ground is drawn, and how things are set out on it. All of it dates from 2026-12-21 unless
a line says otherwise.

![An estate on round ground](../shots/19-round-ground.png)
![Names round the shores](../shots/20-shore-names.png)

## What a kind says

Ground is a shape, and packing is an arrangement
([`Shape`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/model/src/kind.rs#L6), [`Arrange`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/model/src/kind.rs#L166)):

```
{"op":"kind","name":"namespace","shape":"isle","arrange":"pack","size":[6,0.4,6]}
{"op":"kind","name":"vpc","shape":"plot","arrange":"pack","size":[20,0.5,20],"order":1}
```

| Ground | Its edge is marked by | Marks off a network |
|---|---|---|
| `hall` | a line of light, on a floor of tiles | no |
| `isle` | a line of light, on matt ground | no |
| `plot` | a low wall with a line of light along its top | yes |
| `plaza` | dashes | yes |

| Arrangement | What it does |
|---|---|
| `pack` | round a middle, each child in the free place nearest it ([`pack`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/layout/src/layout.rs#L366)) |

## Decisions

**D35, 2026-12-21. Ground is round.** ([`ground`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/model/src/kind.rs#L110)) A rectangle with rows of things
on it reads as one room, whatever the things are. Discs that keep apart read as separate
places, each with a name of its own, and a disc inside a disc reads as one place inside
another. A hall, a plot and a plaza, rectangles since 2026-12-16, are discs; an island
(`isle`) is added for a group that is no network.

**D36, 2026-12-21. A shore: the outer 9% of the radius is kept free.**
([`SHORE`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/model/src/kind.rs#L126), sized in [`arrange`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/layout/src/layout.rs#L338)) What stands on round ground stays
inside a circle, and that circle is what the line, the dashes or the wall marks
([`ground`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/render/src/shapes.rs#L235)). Outside it is the shore, for the name. The shore is a part of the
radius and not a number of units, so the name of a large thing is large: a name is readable
from the distance at which its thing fills the view. A band of fixed depth was tried first:
on a network 66 across, the letters were 0.8 tall and could not be read from where the
network could be seen.

**D37, 2026-12-21. The name of open ground is written round its shore, on the side the eye
is on.** ([`Lies::Rim`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/render/src/shapes.rs#L506), [`seat`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/render/src/shapes.rs#L553)) Round ground has no front. The name
is set as on any plate, on a board that touches the shore where it is nearest the eye, and
each letter is then seated on the circle: its distance along the writing becomes a distance
along the circle, its height a distance inward. The name follows the eye round the island,
and may take 1.7 radians of the circle. The kind is written without its chip, which is one
straight quad and would not follow the circle ([`bare`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/app/src/lettering.rs#L70)).

**D38, 2026-12-21. Packing: the free place nearest the middle that touches two already set
down.** ([`beside`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/layout/src/layout.rs#L565)) The first child stands in the middle, the second beside it.
A box stands on the circle through its corners, a round thing on its widest side
([`footing`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/layout/src/layout.rs#L77)). Children are taken in the order of their keys, not by size: a child
that grows moves the ones after it, and none before it. Packing looks at every pair for
every child, so above 120 children they are set on the rings of a honeycomb, each in a cell
the size of the largest ([`rings`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/layout/src/layout.rs#L602)). The circle round them all is found by
stepping its middle toward whatever is furthest, 160 times ([`enclosing`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/layout/src/layout.rs#L620)); it is
within a hundredth of the smallest.

**D39, 2026-12-21. Shut, ground is a low disc with its name across its top.**
([`lid`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/render/src/shapes.rs#L252), [`drawn`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/app/src/stage.rs#L217), [`Lies::Top`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/render/src/shapes.rs#L516)) Until now a shut thing was
drawn as the block of everything in it; for ground that is a tall drum with nothing to say.
The lid is 1.6 units thick however tall what stands on it is, marked near its rim as it is
marked when open, and its name lies across its middle, level with the eye's right. A ray
and a link meet the lid, not the air over it ([`grip`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/layout/src/scene.rs#L37)).

**D40, 2026-12-21. A ray meets a disc, and a link meets open ground on its mark.**
([`cross`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/layout/src/scene.rs#L168), [`anchor`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/layout/src/scene.rs#L51), [`socket`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/app/src/stage.rs#L345)) A click on the corner of a
disc's box now goes through to what is behind it. A link to open ground ended in the middle
of its floor, where the first packed child stands; it ends on the marked circle, on the side
the link comes from.

**D41, 2026-12-21. What hovers over a thing clears what hovers over the things inside it.**
([`over`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/layout/src/layout.rs#L345)) A thing knows how tall it is with everything that hovers over it. The
lowest plane over a parent starts above the tallest of its children, measured so. A thing
made taller after it was measured takes what hovers over it up with it
([`raise`](https://github.com/Eric-Jalal/diorama/blob/73393947a90ab0f9ba52d1530f356b1539eddd4a/crates/layout/src/layout.rs#L355)).

**D42, 2026-12-21. The gap on round ground is the ground's own measure.** Elsewhere the gap
between children is three tenths of the smallest child, times what the shape asks for. On
an island of islands that kept them a whole island apart. On round ground it is the ground's
unit times what the shape asks for: 1 for a hall, ~~2.5~~ 1.5 for an island (changed later on
2026-12-21, with the racks of [workloads.md](workloads.md)), 4 for a network.

## Tests

- In `crates/layout/tests/layout.rs`: a hall is round and keeps a shore all round; things on
  an island are packed inside its mark and apart, the same whatever order they arrive in; a
  crowd of four hundred is set on rings; round ground shut is a low disc and open is met on
  its mark; what hovers over an island clears what hovers over the things on it.
- In `crates/render/src/shapes.rs`: the name of round ground lies round its shore on the side
  the eye is on, every letter the same distance in and standing toward the middle; shut
  ground carries its name across its top.
- In `crates/model/tests/wire.rs`: round ground is a shape and packing an arrangement.
- The two kind lines above are read by the engine in
  `the_lines_the_documents_show_are_lines_the_engine_reads`.

## What was not measured

~~2026-12-21: frame times were taken (12.0 ms a frame for the estate at 2880 by 1800) while
another program held eight processor cores, so they cannot be set beside the 7.4 ms of
2026-12-16. To be measured again on a quiet machine.~~ **Measured again 2026-12-21, 20:56**,
with less else running: 9.5 ms for the estate, with everything added since. The table is in
[domes.md](domes.md).

## Open

- ~~2026-12-21: a small island beside a large one has a name too small to read from where
  both are in view. Nothing names it from there.~~ **Resolved 2026-12-21**: it has a sign
  ([names.md](names.md), D56).
- 2026-12-21: two children packed in a circle leave much of it empty; a network with one
  large and one small subnet is mostly bare ground. (Packed circles are drawn together since
  later the same day, [workloads.md](workloads.md) D48; two circles in a circle still leave
  it mostly bare.)
- 2026-12-21: packing is worked out afresh at every change. A child that grows can send the
  ones after it to other places.
- 2026-12-21: a wall and a line are as thick on a network 66 across as on one 10 across.
