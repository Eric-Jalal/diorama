# The card: parts that fold, lists that unfold

2026-12-29. Part of Q6 of [the research](../research/README.md): can what is shown unfold
and fold?

![A machine chosen: its card is longer than the frame and scrolls](../shots/63-card-folds.png)
![The same machine with two parts folded: the card fits, and the heads still say how much is under them](../shots/64-card-folded.png)

## The question

The card of a chosen thing says everything known of it: where it is, what it says of itself,
what is inside it, what it is linked to, how it is reached from outside, what is lost if it
fails. Each finding the engine learned to make added a part, and the card of a busy thing
no longer fits the frame. At the same time a long list was cut at twelve rows and the rest
could not be seen at all. So the card showed too much of what was not asked for and too
little of what was.

An answer lets one who reads take away what is not wanted and bring out what is, without
losing track of what was taken away.

## What is known

- Overview first, zoom and filter, then details on demand
  ([Shneiderman 1996](https://www.cs.umd.edu/users/ben/papers/Shneiderman1997next.pdf)). The card
  is the detail; what was missing is the demand: it gave all its parts at once.
- Progressive disclosure: show what matters most first and put the rest one step away, and
  make that step plain to see
  ([Nielsen 2006](https://www.nngroup.com/articles/progressive-disclosure/)).
- A view that keeps the whole in sight while showing one place in full gives each part a
  degree of interest: how much it matters by itself, less how far it is from what is looked
  at ([Furnas 1986](https://www.ifs.tuwien.ac.at/~mlanzenberger/teaching/ps/ws06/stuff/p16-furnas.pdf),
  CHI '86, pages 16 to 23). A folded part that keeps its head and its count is the
  smallest form of that: out of the way, and still in sight.

## Decisions

**D105, 2026-12-29. Every part of the card folds under its head, and the head stays.**
([`rows`](https://github.com/Eric-Jalal/diorama/blob/84a0f72f987e146c71e18628aa6b9eda2d21e352/crates/app/src/hud.rs#L304)) A press on the head folds the part away; another brings it
back. The head keeps its mark (`-` open, `+` folded) and its count, so "LINKS · 11" folded
still says there are eleven. Nothing is hidden without a trace of it.

**D106, 2026-12-29. A list longer than twelve ends in a row that unfolds the rest.** The row
says how many more there are; pressed, the whole list is shown and the row says "fewer";
pressed again, the list is twelve again. ~~The rest of a long list is told as a number
only.~~ Obsolete since 2026-12-29: it can be opened.

**D107, 2026-12-29. What is folded is kept by the name of the part, not by the thing.**
([`fold`](https://github.com/Eric-Jalal/diorama/blob/84a0f72f987e146c71e18628aa6b9eda2d21e352/crates/app/src/hud.rs#L121)) One who folds the attributes of one thing does not want
them of the next thing either: walking the single points to compare what each would cost,
the card keeps the form it was given. It is kept until the program ends.

**D108, 2026-12-29. A still frame can be drawn with parts folded.**
([`--fold`](https://github.com/Eric-Jalal/diorama/blob/84a0f72f987e146c71e18628aa6b9eda2d21e352/crates/app/src/shot.rs#L78)) `--fold PART`, by the name on the head in any case, and
more than once. The frames in the documents are drawn, not taken from a window, and what
cannot be drawn cannot be looked at here.

## The result

On the simulated cluster, with one machine chosen and the frame 1500 pixels tall: open, the
card has five parts, runs past the foot of the frame and scrolls. With ATTRIBUTES and LINKS
folded it ends a little past half the height, and the two parts asked about, the way in from
outside and what is lost if the machine fails, are both in sight at once.

## Tests

In `crates/app/src/hud.rs`:

- A list of twenty shows twelve and "… 8 more"; a press shows twenty and "… fewer"; another
  shows twelve again; a press elsewhere folds nothing.
- A folded part keeps its head and its count and loses its rows, and the other parts are as
  they were; what was folded for one thing is folded for the next, and choosing another
  thing does not unfold it; a part folds by its name in any case.

## The limits

- Only the card folds by hand. The map opens by distance and by diving into a thing; one
  cannot yet hold a thing open from afar or shut from near.
- Folding is by pointer. There is no key for it, and in a headset the card has to become a
  board in the world before any of this can be judged there (Q7).
- A list unfolds whole. A list of thousands would be thousands of rows; there is no search
  within a list.
- What is folded is not kept between runs.
- ~~The scene shows through the card enough to disturb reading where it is busy behind it;
  this is seen in both frames above.~~ Obsolete since 2026-12-29: panels are solid (D110 in
  [legibility](../research/legibility.md)). The frames above are as they were drawn then.
