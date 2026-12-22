# Tokens

2026-12-22. The eighteen shapes for what things do ([roles.md](roles.md)) were first drawn as
the things themselves: a pail for a store of objects, a padlock for a secret, a pawn for a
person. Seventeen of them are now tokens. The names of the shapes and what each is for are
unchanged; how each is drawn is what this replaces.

![Seventeen tokens and a machine, each with the others of its family](../shots/47-tokens.png)
![What keeps, from near: a folder, a platter, rising bars, a chip, four boxes](../shots/48-tokens-keep.png)

## What a token is

A low tile in the thing's own colour, with a sign of a few strokes drawn pale on its top.
It is round if the thing holds data and square if it does not. A band of lamp runs all round
its side; where a fill means something, a gauge lies along the front of its top. Its name
stands just beyond its far edge.

| Shape | Round | Its sign | For | Gauge |
|---|---|---|---|---|
| `bolt` | | a bolt of lightning | a function | |
| `clock` | | a clock face | a schedule | |
| `dish` | | a middle and four places round it | what is handed out at the edge | |
| `shield` | | a shield | rules of passage, a permission | |
| `chip` | yes | a chip with its pins | a cache | how full |
| `bucket` | yes | a folder | a store of objects | |
| `disk` | yes | a platter and its arm | a volume | how full |
| `silo` | yes | bars that rise | a warehouse, logs | how full |
| `belt` | | three in a line and an arrow | a queue, a pipeline | how much waits |
| `mast` | | one place and three it tells | a topic, a stream | |
| `shelf` | yes | four boxes | a registry | |
| `lock` | | a padlock | a secret, a key | |
| `sheet` | | three sliders | settings | |
| `badge` | | a card with a face on it | an identity, a certificate | |
| `pawn` | | a head and shoulders | a person, a group | |
| `dial` | | a gauge and its needle | a scaler, a watch | its load |
| `plan` | | a branch | how things are meant to be | |

`server`, the eighteenth, is not a token: a machine that stands alone is a plain case with a
plate for its name, a lamp, a gauge and a grille.

![An AWS account drawn with tokens](../shots/50-tokens-aws.png)
![Its private subnet from near: what runs is tall, the rest lies flat](../shots/51-tokens-aws-private.png)
![The legend of AWS](../shots/52-tokens-legend-aws.png)

## Decisions

**D79, 2026-12-22. What neither runs nor is a place is a token.**
([`tile`](https://github.com/Eric-Jalal/diorama/blob/ff3329c2932b0b2525af3a6b475eca4405dcc9f6/crates/render/src/roles.rs#L23), [`disc`](https://github.com/Eric-Jalal/diorama/blob/ff3329c2932b0b2525af3a6b475eca4405dcc9f6/crates/render/src/roles.rs#L36)) The first drawing gave each purpose an object of its own.
Seventeen objects are seventeen things to learn; they stood as tall as the racks and as loud,
so nothing said which things mattered; and a pail with a handle says no more about a store
of objects than a folder drawn on a tile does. What was looked at before redrawing:

- The icon sets people already read clouds by. AWS's architecture icons are one square for
  every service, a colour for its category that is meant to carry that meaning, and a simple
  glyph ([AWS Architecture Icons](https://aws.amazon.com/architecture/icons)). The Kubernetes
  community icons are one outline in one colour with a glyph and an optional label
  ([kubernetes/community icons](https://github.com/kubernetes/community/tree/master/icons)).
  Neither draws the thing; both draw one container and vary what is on it.
- Work on diagrams built from simple shaded solids. Irani and Ware compared such diagrams
  with outline diagrams of the same structures and report parts found faster and with about
  half the errors, and better recall; what does the work is a small set of plain solids, with
  colour and surface as second attributes, not detail
  ([Diagramming Information Structures Using 3D Perceptual Primitives](https://hci.cs.umanitoba.ca/publications/details/diagramming-information-structures-using-3d-perceptual-primitives)).
- The common advice on glyphs: hue is the strong cue for a few categories, shape a weaker
  one, and the two should code different things
  ([Ware, Information Visualization: Perception for Design](https://educate.elsevier.com/book/details/9780123814647)).

So: one plain solid, the family by colour, the purpose by a sign on it, the maker's word in
letters. The figures in those sources are the authors' own and were not checked here.

**D80, 2026-12-22. Round holds data, square does not.** A store of objects, a volume, a
warehouse, a cache and a registry are discs; the rest are tiles. It is the one thing the
outline says, and it is what a drum already says of a database and a cylinder of a store in
any flowchart. A test holds that no round token has corners and every square one has.

**D81, 2026-12-22. The sign is a pictogram of few strokes, pale on the token's colour.**
([`Pen`](https://github.com/Eric-Jalal/diorama/blob/ff3329c2932b0b2525af3a6b475eca4405dcc9f6/crates/render/src/roles.rs#L59), [`bucket`](https://github.com/Eric-Jalal/diorama/blob/ff3329c2932b0b2525af3a6b475eca4405dcc9f6/crates/render/src/roles.rs#L192), [`SIGN`](https://github.com/Eric-Jalal/diorama/blob/ff3329c2932b0b2525af3a6b475eca4405dcc9f6/crates/render/src/shaders/solid.wgsl#L182)) It
is drawn with a pen that knows six marks: a filled area, an upright block, a stroke from one
place to another, a dot, a ring and an arch. A sign is two to ten of these, given as parts of
the token's top, so it is as large as the token. It is painted with a new paint, a pale shade
of the thing's own colour that is a little lit, so that it reads in shadow and does not glow.
The signs are the ones such things already have in diagrams: a folder, a padlock, a clock,
a head and shoulders, sliders for settings, a branch for a declared state.

**D82, 2026-12-22. Height says that a thing runs.** ([`server`](https://github.com/Eric-Jalal/diorama/blob/ff3329c2932b0b2525af3a6b475eca4405dcc9f6/crates/render/src/roles.rs#L130)) Racks, their units
and a machine that stands alone are tall. A token is 0.34 high where a rack is 1.3 and more. So from any
distance the tall things are what runs, a token hides nothing that stands behind it, and a
subnet with two racks and ten tokens reads as two racks.

**D83, 2026-12-22. A token's lamp is a band all round its side, and its gauge lies on its top.**
([`CORNER`](https://github.com/Eric-Jalal/diorama/blob/ff3329c2932b0b2525af3a6b475eca4405dcc9f6/crates/render/src/roles.rs#L17), [`fill`](https://github.com/Eric-Jalal/diorama/blob/ff3329c2932b0b2525af3a6b475eca4405dcc9f6/crates/render/src/roles.rs#L53)) The band sits over a dark foot, so the status is seen
from every side and from above. Five tokens fill: a cache, a volume, a warehouse, a queue
or pipeline, and a scaler or watch; their gauge runs along the front of the top, under the
sign.

**D84, 2026-12-22. The name of a token stands beyond its far edge.**
([`Beyond`](https://github.com/Eric-Jalal/diorama/blob/ff3329c2932b0b2525af3a6b475eca4405dcc9f6/crates/render/src/shapes.rs#L633)) A name on a board over the middle of a flat
thing lies on its sign from most angles. A token's board has its foot on the edge of the
token that is furthest from the eye, at the height of its top, and stands up from there. On
the screen that is always above the token: a caption over an icon, from whichever side one
looks. The rules for names in the air hold for it ([names.md](names.md), D60 to D62).

## Tests

- In `crates/render/src/roles.rs`: every token has its own colour, a sign that lies flat on
  its top and well inside its edge, and a lamp toward each of four sides, below the middle
  of its height; a machine has a lamp and no sign. What holds data is a disc and the rest
  have corners, and nothing stands on a token but its sign and its gauge. Five tokens have a
  gauge, along the front, filling from left to right; the others none.
- In `crates/render/src/shapes.rs`: a machine is named on its face; every token on a board
  whose foot is on its far edge, from three sides.
- In `crates/render/src/mesh.rs`: every shape still faces outward at three sizes and keeps to
  its box; a surface between two rings faces the way it is told.

## Open

- 2026-12-22: a sign has one way up. Seen from behind the token it is upside down; a folder
  or a ring does not mind, a padlock does.
- 2026-12-22: the sign of ground that is too far to name hangs over the middle of that
  ground ([names.md](names.md), D70), and on an island of tokens that is over the tokens.
- 2026-12-22: a database is still a drum, a name still a globe, a person's machine a laptop
  and something run by others a cloud: things drawn as themselves. Whether they become
  tokens too was not decided.
- 2026-12-22: from above at a low angle the top of a token is a thin sliver and its sign
  cannot be read; its colour and its name still can.
