# What can be reached from outside

2026-12-29. Q5 of [the research](../research/README.md): can one see what can be reached from
outside, and by which way?

![The estate: a ring of dots round each thing one step from outside](../shots/61-ways-in.png)
![The orders database chosen: the way in to it, three steps, drawn and listed](../shots/62-way-in-chosen.png)

## The question

The attack surface of a system is where it can be entered, and what lies behind each entry.
A map that shows what is connected to what already holds the answer; the question is
whether it can be made to say it: which things can be touched from outside, how many things
stand between the outside and what is worth taking, and which way leads there.

An answer is, for every thing, a number of steps from outside and one way in; a mark for
what is one step away; and the way shown for whatever one asks about.

## What is known

An attack graph is the set of ways an attacker can get from where he starts to a target,
each way a chain of steps that some fact about the system allows
([Sheyner and Wing 2004](https://www.cs.columbia.edu/~wing/publications/SheynerWing04.pdf)).
The tools that build them take facts (what runs where, what can talk to what, which flaw is
where) and rules, and derive the chains; MulVAL does so with logic rules and is reported to
handle thousands of hosts ([a survey](https://arxiv.org/pdf/2302.14479)). What they draw is a
graph of facts and derivations, apart from the system's own map. Here the facts of one kind,
what can talk to what, are already the map; the study is how far that one kind goes.

## The method

([`reach`](https://github.com/Eric-Jalal/diorama/blob/bdb8ff1e743c42ed65daf0578afca1a8b4fcc36f/crates/model/src/reach.rs#L44), [`Reach::way`](https://github.com/Eric-Jalal/diorama/blob/bdb8ff1e743c42ed65daf0578afca1a8b4fcc36f/crates/model/src/reach.rs#L31)) From all that is outside, steps are
taken until nothing new is reached, shortest first. Each thing reached keeps the count and
the thing the last step came from, so the way can be read back.

| Rule | So that |
|---|---|
| Outside is ground nobody is kept out of (a plaza), or ground that says `trust` is `none`, with all that stands on it. | the internet is outside; so is a guest network that says so |
| A step is a link, taken in its direction, whatever its kind. | what may call, send to, read or run on a thing can be used to reach it |
| Reaching a place reaches nothing on it yet: each thing on it is a step further. | a link to "the cluster" is not a link to the database in it |
| Reaching a thing that is not a place reaches what is inside it at once. | a rack is its pods |
| A world with no outside at all starts at its gates: things shaped as a gate that nothing links to are one step in. | a cluster shown alone still has ways in |

It was tried on the estate that is shown with no arguments (an internet, two networks, an
office, two simulated clusters) and on the simulated cluster alone.

## The result

- The estate has **two ways in**. One is meant: the balancer that customers call. The other
  is the database of the dev network, which a link nobody declared reaches from the
  internet. The second was already drawn as a link that strays; it is now also counted as a
  way in, and it is the first one `x` goes to, because it keeps something worth taking.
- The orders database is **three steps** from outside: customers, the balancer, the cluster.
  Chosen, the three steps are drawn inward and listed.
- The cluster alone has **three ways in**, its three ingresses, and every pod is at least
  three steps from them.

## Decisions

**D100, 2026-12-29. Steps count the things to get through, and say nothing of how hard each
is.** A way that is there is not a way that is open: a step may need a flaw, a stolen key, or
nothing at all. What the count gives is depth: how many things stand between the outside and
a store. One step is an alarm; three is what a public service with a database behind it has.

**D101, 2026-12-29. What is worth taking is told by a thing's shape.**
([`keeps`](https://github.com/Eric-Jalal/diorama/blob/bdb8ff1e743c42ed65daf0578afca1a8b4fcc36f/crates/model/src/kind.rs#L216)) A drum, every round token and a padlock keep something:
data or a secret. No new word was added to kinds for it; the picture already says it, and
what the picture says the engine may use.

**D102, 2026-12-29. A way in is marked with a ring of dots that do not move.**
([`outside`](https://github.com/Eric-Jalal/diorama/blob/bdb8ff1e743c42ed65daf0578afca1a8b4fcc36f/crates/app/src/stage.rs#L986), [`ways_in`](https://github.com/Eric-Jalal/diorama/blob/bdb8ff1e743c42ed65daf0578afca1a8b4fcc36f/crates/app/src/stage.rs#L290)) It lies outside the ring of a
single point, in the same colour, since both are findings about how a world is built: dashes
that move say it fails alone, dots that stand say it can be touched from outside, and a
thing may have both and the solid ring of pressure inside them. A thing that is shut with
ways in inside it has a fainter one. The title counts the ways in, and `x` walks them,
what keeps something worth taking first.

**D103, 2026-12-29. Choosing a thing shows the way in to it.**
([`FROM OUTSIDE`](https://github.com/Eric-Jalal/diorama/blob/bdb8ff1e743c42ed65daf0578afca1a8b4fcc36f/crates/app/src/hud.rs#L294)) Each step is drawn in the colour of structure, its dashes
running from outside inward, and the panel lists the steps under "FROM OUTSIDE". It is the
shortest way; there may be others.

**D104, 2026-12-29. The panel starts below the title where the title would run under it.**
The title counts more now than when the panel was placed beside it, and on a narrow window
the last count was hidden.

**D109, 2026-12-29. A thing that holds reached things is as near to outside as the nearest of
them.** ([`reached`](https://github.com/Eric-Jalal/diorama/blob/bd335080cd23975ce7ee7d45cbd582e1de0d3344/crates/app/src/stage.rs#L286))
No link leads to a rack, a namespace or a whole cluster, so by the rules above none of them
is reached, and their cards said nothing of outside. Asked about, such a thing now answers
with the nearest of all that is under it: its card lists the way down to that one, and
choosing it draws that way. It is still not counted as reached, and is not a way in unless
a link leads to it. On the simulated cluster: the cluster is one step from outside, through
an ingress; a rack is as near as its nearest pod.

## Tests

- In `crates/model/tests/reach.rs`: a thing is as many steps from outside as things one must
  get through, and to reach a thing is to reach what is inside it; a link nobody meant puts
  a store one step from outside and the short way is the way; reaching a place is one step
  short of what stands on it; ground that trusts nobody is outside; a world with no outside
  starts at its gates, and a gate something leads to is not one of them.
- In `crates/app/src/stage.rs`: each way in has a ring of dots that do not move; the store
  comes first; choosing a thing three steps in draws three steps, running inward, from
  outside to the thing.
- In `crates/app/src/app.rs`: the simulated cluster's ways in are its three ingresses, `x`
  goes to the first, and a pod is reached through an ingress; since 2026-12-29 also: its rack is as
  near as its nearest pod, and the cluster as near as its ingresses.

## The limits

- One kind of fact is used: what links to what. Not which port is open, which flaw a thing
  has, or what an identity is allowed to do. A role that may read every secret is, here, a
  thing one step from whatever acts as it, and no more.
- A link is taken in its direction only. An answer that travels back along a call, or a
  thing that can be told to call out, is not followed.
- Only the shortest way is kept. Which thing stands on every way to a store, where one guard
  would cut them all, is not worked out yet.
- Nothing says which steps are harder than others, so three easy steps and three hard ones
  look alike.
- It is worked out again at every revision of the world.
- Found 2026-12-29 on the simulated cluster: nothing leads to the ingress controller, since
  an ingress is linked straight to the service it routes to. What the traffic really passes
  through on the way is only known where a source says so.
