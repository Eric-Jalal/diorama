# Do the colours hold for every kind of colour vision?

2026-12-29. Q4 of [the research](README.md).

## The question

Three things are said by colour: a lamp says whether a thing is well, a line says how hard
it is pressed, and one colour says that something is wrong with how the world is built. About
one man in twelve lacks, wholly or in part, one kind of cone. Can such an eye tell these
colours apart, and where it cannot, is there something else that tells?

An answer is a number for every pair of colours that can stand for different things on the
same kind of mark, for every kind of eye, and a second cue for every pair that is too near.

## What is known

Machado, Oliveira and Fernandes give matrices that turn a colour, as light, into what an eye
with a given loss of the long (protan), middle (deutan) or short (tritan) cones takes it for
([their page](https://www.inf.ufrgs.br/~oliveira/pubs_files/CVD_Simulation/CVD_Simulation.html));
the ones for a complete loss are used here, the hardest case. The coefficients are the
commonly published ones and were not checked against the authors' table in this study; each
row adds up to one, as it must for white to stay white, and a test holds that. Distances are
taken in Oklab, in which equal distances look about equally large. They are given a hundred
times over: about 2 is just seen side by side; 10 and more is plain at a glance.

## The method

([`vision.rs`](https://github.com/Eric-Jalal/diorama/blob/802b66215a1477f64dd4c6bbd029887cef9ed7d6/crates/app/src/vision.rs#L1), [`apart`](https://github.com/Eric-Jalal/diorama/blob/802b66215a1477f64dd4c6bbd029887cef9ed7d6/crates/app/src/vision.rs#L64)) Each paint is taken as light, seen through each
of four eyes, and measured against each other paint of its set. Two sets: the four colours of
a lamp; and the six colours a line or a ring may have (the four of pressure, the colour of
structure, the colour of what is chosen). The module is compiled for the tests only.

## The result

| Set | One | Other | Full | Protan | Deutan | Tritan |
|---|---|---|---|---|---|---|
| lamps | well | moving | 25.4 | 23.9 | 23.4 | 6.7 |
| lamps | well | unwell | 22.3 | 7.7 | 12.0 | 28.4 |
| lamps | well | failing | 36.7 | 25.8 | 10.3 | 41.3 |
| lamps | moving | unwell | 34.1 | 29.8 | 34.8 | 28.9 |
| lamps | moving | failing | 36.1 | 29.8 | 28.5 | 39.7 |
| lamps | unwell | failing | 22.1 | 23.4 | 14.9 | 18.9 |
| lines | calm | yellow | 30.3 | 27.5 | 31.6 | 27.0 |
| lines | calm | orange | 27.4 | 22.9 | 25.3 | 31.0 |
| lines | calm | red | 32.0 | 26.6 | 22.4 | 38.0 |
| lines | calm | built | 19.4 | 19.2 | 16.9 | 17.1 |
| lines | calm | chosen | 36.7 | 34.7 | 37.0 | 25.8 |
| lines | yellow | orange | 16.7 | 17.6 | 12.7 | 16.6 |
| lines | yellow | red | 30.9 | 33.1 | 21.9 | 27.1 |
| lines | yellow | built | 22.0 | 17.4 | 18.7 | 24.6 |
| lines | yellow | chosen | 12.2 | 9.8 | 6.2 | 11.6 |
| lines | orange | red | 14.4 | 15.6 | 9.2 | 10.6 |
| lines | orange | built | 30.5 | 26.7 | 19.8 | 36.9 |
| lines | orange | chosen | 28.3 | 27.4 | 18.7 | 27.7 |
| lines | red | built | 41.7 | 38.6 | 23.7 | 46.3 |
| lines | red | chosen | 42.7 | 42.9 | 27.9 | 38.1 |
| lines | built | chosen | 22.1 | 19.4 | 22.7 | 16.3 |

With full colour vision every pair is at least 12 apart.

**The colour of structure failed, and was changed.** It was a magenta (`FF3DCB`). To an eye
without the middle cones it was 3.2 from the blue of a calm line: the same colour. Every
bright colour on a grid of 4096 was then scored by its least distance from the other five
line colours over all four eyes. The best is a turquoise (`44EEDD`), 16.3 at its least; white,
the obvious other choice, is 6.6 from yellow to an eye without the short cones. So:

**D98, 2026-12-29. The colour of structure is the bright colour furthest from every line
colour for every eye.** ([`BUILT`](https://github.com/Eric-Jalal/diorama/blob/802b66215a1477f64dd4c6bbd029887cef9ed7d6/crates/app/src/stage.rs#L118)) Single points of failure and links that
stray are drawn in turquoise. It also sorts the three questions more simply than before:
what is pressed is warm, what is built wrong is cold, what is well or not is a lamp.
([single-points.md](../graphics/single-points.md), D93, said magenta and is marked.)

**Seven pairs are too near for some eye, and each has a second cue.** A test pins these
seven; a change of colour that makes an eighth fails it until its cue is written here.

| Pair | Nearest for | What else tells them apart |
|---|---|---|
| a lamp that is well, one that is moving | tritan, 6.7 | the moving one pulses |
| a lamp that is well, one that is unwell | protan, 7.7 | the unwell thing's body is stained with its lamp's colour; **weak**, see limits |
| a lamp that is well, one that is failing | deutan, 10.3 | the failing one pulses fast and stains its thing |
| a line at three quarters (yellow), a line of what is chosen | protan 9.8, deutan 6.2 | a chosen line is wider and runs to a thing with brackets and a tag |
| a line at nine tenths (orange), one at all it can take (red) | deutan 9.2, tritan 10.6 | red is a quarter brighter, its pulses slower and more crowded, its ring wider |

**D99, 2026-12-29. A colour that carries meaning is held to a distance by a test, and a
pair that falls short must have a second cue.**
([`tests`](https://github.com/Eric-Jalal/diorama/blob/802b66215a1477f64dd4c6bbd029887cef9ed7d6/crates/app/src/vision.rs#L70)) The colours of lamps, lines and marks are named once
([`WELL`](https://github.com/Eric-Jalal/diorama/blob/802b66215a1477f64dd4c6bbd029887cef9ed7d6/crates/app/src/stage.rs#L7), [`HEAT`](https://github.com/Eric-Jalal/diorama/blob/802b66215a1477f64dd4c6bbd029887cef9ed7d6/crates/app/src/stage.rs#L121)) and the tests read those names, so a colour cannot
be changed without being measured.

## The limits

- A complete loss of one kind of cone is the hard case and the rarer one; most people with a
  deficiency have a part of it, and see more than this says.
- The paints are measured, not the picture: light on a line is made brighter the hotter it
  is, the scene is toned, a display has its own colours. Brightness helps the pairs above;
  it was not measured.
- A lamp that is unwell differs from one that is well, to an eye without the long cones,
  by a stain alone. It does not pulse. Whether that is enough was not tried.
- Nobody with a deficiency has looked at it.
