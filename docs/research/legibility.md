# Can what is written on a panel be read?

2026-12-29. Q8 of [the research](README.md).

![The card as it was: the scene shows through it](../shots/64-card-folded.png)
![The card now: solid, and its faintest ink lighter](../shots/65-card-solid.png)

## The question

The frames drawn for [the card that folds](../graphics/card.md) showed racks, names and lit
lines through the card, strong enough to disturb the reading of it. The card was laid over
the scene at 94 parts in a hundred, which sounds like nearly solid. Is it, to the eye? And
apart from what shows through: does every ink a panel is written in stand out enough from
its ground?

## The measure

The contrast ratio of [WCAG 2.2](https://www.w3.org/TR/WCAG22/#dfn-contrast-ratio): the
lighter of text and ground against the darker, each as the light it gives off weighed for
the eye, with a little added to both. It runs from one to one (the same) to twenty-one to
one (white on black). The same standard [asks](https://www.w3.org/TR/WCAG22/#contrast-minimum)
four and a half to one for text and three to one for large text.

([`contrast`](https://github.com/Eric-Jalal/diorama/blob/a8273b03019508e8654e45ac9ae159a943f82676/crates/app/src/vision.rs#L71)) It is worked out from the paints as the engine
holds them, as light. A panel that lets the scene through is taken at its worst: white
behind it.

## The result

| Ink | Colour | On the ground | White showing through, as it was | Under the pointer, as it was | Under the pointer, now |
|---|---|---|---|---|---|
| a name | `FFFFFF` | 17.4 | 8.8 | 8.1 | 11.7 |
| what is said | `ECEEF2` | 15.0 | 7.6 | 7.0 | 10.1 |
| longer text | `B9C0CC` | 9.5 | 4.8 | 4.4 | 6.4 |
| the name of a value | `9BA3B0` | 6.9 | 3.5 | 3.2 | 4.6 |
| heads and kinds, as it was | `626A78` | 3.2 | 1.6 | 1.5 | 2.1 |
| heads and kinds, now | `7F8897` | 4.9 | 2.5 | 2.3 | 3.3 |
| the program's mark | `DDFD02` | 15.1 | 7.6 | 7.0 | 10.1 |
| live | `38D39F` | 9.1 | 4.6 | 4.2 | 6.1 |
| coming | `4DA3FF` | 6.6 | 3.3 | 3.1 | 4.4 |
| failed, failing | `FF4433` | 5.1 | 2.6 | 2.4 | 3.4 |
| unwell | `FFB020` | 9.5 | 4.8 | 4.4 | 6.4 |
| findings | `5CEBDF` | 12.0 | 6.0 | 5.6 | 8.0 |
| pressed | `FF8A1F` | 7.4 | 3.7 | 3.4 | 5.0 |

- **What shows through.** Paints are mixed as light, and six parts in a hundred of white
  light is far more than six in a hundred to the eye: on the scale a screen counts in, it
  lifts black to 27 in a hundred. Where it was bright behind, every ratio was halved: the
  names of values fell to 3.5, red to 2.6, heads and kinds to 1.6.
- **The faintest ink.** Heads and the kind written beside each row stood at 3.2 to one even
  on a ground with nothing behind it: under what is asked of text.
- **Under the pointer.** A row pointed at gained seven parts in a hundred of light, and what
  was written on it lost as much as under white showing through: its kind fell to 1.5.

## Decisions

**D110, 2026-12-29. Panels are solid.** ([`GROUND`](https://github.com/Eric-Jalal/diorama/blob/a8273b03019508e8654e45ac9ae159a943f82676/crates/app/src/hud.rs#L11)) The title, the
card and the search no longer let the scene through. Text is read over a ground that does
not change, and what moves in the scene does not move behind the words. A panel that is
nearly solid gives nothing: at 99 in a hundred the scene could no longer be made out, and
red would still fall under four and a half.

**D111, 2026-12-29. Every ink on a panel holds four and a half to one, and a test holds it
there.** ([`FAINT`](https://github.com/Eric-Jalal/diorama/blob/a8273b03019508e8654e45ac9ae159a943f82676/crates/app/src/hud.rs#L20), [the test](https://github.com/Eric-Jalal/diorama/blob/a8273b03019508e8654e45ac9ae159a943f82676/crates/app/src/hud.rs#L602))
The faintest ink is lightened from `626A78` to `7F8897`: 4.9 to one. The inks are named, so
the test measures the ones that are painted with, and an ink added later is measured too
once it is put in the list.

**D112, 2026-12-29. A row under the pointer gains three parts in a hundred of light.** It is
still seen as a band, and every ink on it holds three to one. Four and a half cannot be had
there for the faintest ink without the band becoming too faint to see, and the row pointed
at is the one being read with the most care.

## Tests

- In `crates/app/src/vision.rs`: the ratio is twenty-one for white on black either way round,
  one for a paint on itself, and 4.48 for the grey `777777` on white.
- In `crates/app/src/hud.rs`: each of the twelve inks holds four and a half on the ground
  and three under the pointer; the faint ink is the faintest; and what was measured before
  is kept: the old faint ink between 3.1 and 3.3, between 1.5 and 1.7 with white showing
  through, and red under three there.

## The limits

- The hints along the foot of the window are written straight on the scene, with no ground
  of their own, and run under the card when one is open. Not measured, and not changed.
- Names and signs in the scene are not measured here: their ground is whatever they stand
  before.
- The ratio is a rough measure for light text on a dark ground: it treats light on dark and
  dark on light alike, which eyes do not. It is used here because it is the one a standard
  sets numbers by.
- Size is not in the measure. Heads are written smaller than the rest, and how small text
  may be in a headset is a question of the angle it fills, which a screen does not answer.
- Nobody was asked to read anything.
