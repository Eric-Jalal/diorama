# Domes

How a network is drawn as a shell one sees through, and how the renderer draws what one sees
through. All of it dates from 2026-12-21 unless a line says otherwise.

![An estate: two networks and an office under domes](../shots/25-domes.png)
![Two domes from near, a cluster in each](../shots/26-domes-near.png)
![Under a dome, beside a rack](../shots/27-under-a-dome.png)

## What a kind says

```
{"op":"kind","name":"vpc","shape":"dome","arrange":"pack","size":[20,0.5,20],"color":[0.24,0.4,0.66],"order":1}
```

A dome is round ground like the others ([islands.md](islands.md)): a shore for its name, a
marked circle, packing. It marks off a network, as walled ground does. What is new is the
shell that rises from the marked circle over everything on the ground.

| Ground | Its edge | Used in the example for |
|---|---|---|
| `dome` | the foot of a shell: a ring of metal with a line of light | a VPC, an office under VPN |
| `plot` | a low wall | a subnet, inside a dome |
| `plaza` | dashes | the public internet |

## Decisions

**D50, 2026-12-21. A network is a shell one sees through, with all that is in it under it.**
([`Dome`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/model/src/kind.rs#L49)) A wall round a network marked where it ends; it did not say that the
things inside are one place, and from above it was one ring among several. A shell is seen
from every side, holds its things visibly, and leaves them as readable as before: it is a
film and a lattice, not a surface. Subnets stay walled ground inside it, and the public
internet stays open ground with a dashed edge, so the three read apart.

**D51, 2026-12-21. The shell is half an egg of 360 nearly equal panes.**
([`geodesic`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/render/src/mesh.rs#L428), [`dome`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/render/src/shapes.rs#L324)) A twenty-sided solid with a corner at each
pole has each side cut into 36 triangles, pushed out onto a ball; its upper half is kept.
With an even number of cuts the equator runs along edges, so the half ends in a clean rim
of 30 panes. The panes are anchored inside the box of the dome like every other shape, so
one mesh serves a dome of any width and height: wide and low, it is a flat egg.

**D52, 2026-12-21. How high the shell is.** ([`roofed`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/layout/src/layout.rs#L367), [`ROOF`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/model/src/kind.rs#L156)) At
least 0.45 of the radius it rises from. Higher, if something under it needs it: a thing's
height, with what hovers over it, must be under 0.94 of the shell's height where the thing's
far edge is, and the shell is lower toward its rim. Never higher than it is wide: when it
would have to be, the ground is made wider, six hundredths at a time, until it need not. An
empty dome has its shell too.

**D53, 2026-12-21. What one sees through is drawn after what is solid, in two halves.**
([`glass`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/render/src/renderer.rs#L210), drawn at [`the far side`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/render/src/renderer.rs#L464) and [`the near side`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/render/src/renderer.rs#L476))
Panes are blended and write no depth. Solid things hide them through the depth test. Names
and lines write no depth either, so the order of drawing decides: the far side of every
shell is drawn before names and lines, the near side after them. A name inside a dome is
then over the lattice behind it and under the lattice in front of it. The panes are kept
apart from the solid part of a mesh by their paint ([`panes`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/render/src/shapes.rs#L43)) and are drawn with
the same instances. They are not drawn into the shadow map: a shell casts no shadow.

**D54, 2026-12-21. The lattice is worked out in the shader, from the panes' corners.**
([`pane`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/render/src/mesh.rs#L170), [`glass`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/render/src/shaders/solid.wgsl#L210)) Each corner of a pane is marked as itself, so at
every place on a pane the shader knows how near each corner is. A place belongs to the
corner it is nearest; the lines run where two corners are as near. On a ball of nearly
equal triangles those regions are six-sided, with a five-sided one at the pole and at five
places round it. The lines are about a pixel and a half wide at any distance, fade as a cell
nears a few pixels across ([`fine`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/render/src/shaders/solid.wgsl#L223)), are fainter on the far side of the shell,
and fainter face on than toward the rim ([`strength`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/render/src/shaders/solid.wgsl#L225)), so what is under the
middle of the shell is seen clearly and the rim gives the shell its form. The film itself
is 2.5% opaque face on and up to 20% at a glancing angle. Struts of real geometry were
weighed and left: a strut 0.06 wide over a dome 80 across is half a pixel, and flickers.

**D55, 2026-12-21. Open, a dome is met only on its floor; shut, anywhere on it.**
([`grip`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/layout/src/scene.rs#L40), [`low`](https://github.com/Eric-Jalal/diorama/blob/e41ae4490fc32000ab350897160594ec878bb287/crates/model/src/kind.rs#L127)) A click passes through the
shell of an open dome to what is inside. A dome that is shut, because it is small on the
screen, keeps its shell and its whole height, with its name across its floor; other ground
that is shut is a low disc ([islands.md](islands.md), D39).

## What was measured

2026-12-21, 20:56, MacBook Pro M2 Pro, release build, `--bench 200 --size 2880x1800`, with
domes, signs and the layout by workload. Other programs were running (a load average of 4), so
these are upper bounds:

| Scene | A frame | A second |
|---|---|---|
| the estate from the home view, 124 solids drawn | 9.5 ms | 105 |
| the two domes from near, 207 solids drawn | 9.7 ms | 103 |
| the plain cluster by workload, 152 solids drawn | 7.8 ms | 129 |

On 2026-12-16 the estate from the home view took 7.4 ms with 97 solids, on an idle machine.

## Tests

- In `crates/render/src/mesh.rs`: half a ball of nearly equal triangles ends in a clean rim
  (360 panes, 30 on the rim, none more than 2.2 times another in area); the panes of a shell
  are kept apart from what is solid, only a dome has them, each corner is marked as itself,
  each pane faces outward and rises from the marked circle.
- In `crates/render/tests/offscreen.rs`: a shell is seen and seen through and throws no
  shadow: a block under it is drawn nearly as without it, the floor under it is not darker,
  thousands of pixels of sky behind it are tinted, a part of them strongly (the lattice), and
  beside it nothing changes.
- In `crates/layout/tests/layout.rs`: a shell rises over everything under it and is never
  higher than it is wide; an empty dome has its shell; a dome marks off a network; shut, it
  is met anywhere on it but not on the corners of its box; open, only on its floor.
- In `crates/model/tests/wire.rs`: ground under a shell is a shape that marks off a network.
- The kind line above is read by the engine in
  `the_lines_the_documents_show_are_lines_the_engine_reads`.

## Open

- 2026-12-21: a line or a name that is outside a dome and in front of it is drawn under the
  near side of its lattice, because lines and names write no depth.
- 2026-12-21: where a line of the lattice crosses from one pane to the next its smoothing
  changes, and from near it can look cut.
- 2026-12-21: a cable into a dome goes through the film. There is no gate in the shell where
  a gateway stands.
- 2026-12-21: two shells that overlap on the screen are blended in the order their domes
  are drawn, not by distance.
- ~~2026-12-21: frame times with domes were not measured on a quiet machine.~~ **Measured
  2026-12-21, 20:56**, see below; the machine was not idle.
