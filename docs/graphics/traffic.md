# Traffic and pressure

2026-12-29. Until now a link said that two things are connected. This is what makes a link
say how much passes along it and how hard that presses on the thing at its far end, so that
one sees where the pressure is.

![The estate: the orders database takes all it can, and the pressure reaches back to the cluster](../shots/53-traffic.png)
![From the home view: the title counts the pressed lines](../shots/54-traffic-home.png)

```
{"op":"flow","from":"net/prod/public/lb","to":"k8s/prod","kind":"https","rate":420,"pressure":0.81}
{"op":"flow","from":"k8s/prod","to":"net/prod/private/orders","kind":"sql","rate":380,"pressure":0.96}
{"op":"flow","from":"net/office/ops","to":"net/prod/public/bastion","kind":"ssh","rate":0}
```

## What is shown

| What the source says | What one sees |
|---|---|
| `rate`: how much passes in a second | how wide the line is, and how close its pulses follow each other; both against the busiest line in view |
| `pressure`: how near the far end is to all it can take | the colour of the line on one fixed scale; and from half up, pulses that slow and crowd toward the far end |
| nothing passes (`rate` 0) | a thin dim line that does not move |
| no flow said for a link | the link as it was drawn before, in the colour of its kind |

The scale: calm blue up to 0.5, yellow at 0.75, orange at 0.9, red at 1 and over. A line
counts as pressed from 0.75. Round the thing each pressed line ends at lies a ring in the
colour of the hardest pressure that reaches it. The title says how many lines are pressed,
and `p` goes to where the pressure is, hardest first.

## Decisions

**D85, 2026-12-29. A link may carry a rate and a pressure, said apart from the link.**
([`Flow`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/model/src/entity.rs#L123), [`Delta::Flow`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/model/src/delta.rs#L15), [`flow`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/model/src/world.rs#L60)) A
seventh change, `flow`, names a link by its two ends and its kind and gives a rate and,
if the source has one, a pressure. It makes the link if there is none, so a source that only
measures can speak without one that lists. What connects things comes from one place and
changes seldom; what passes comes from another and changes every few seconds; they are
kept apart so that neither has to repeat the other.

- The rate is in whatever the source counts: requests, messages, bytes. It is only compared
  with the other rates of the same world.
- The pressure is how near the far end is to all it can take: 0 nothing, 1 all of it, more
  than 1 when more arrives than is taken. This is saturation in the sense of the USE method,
  extra work that cannot be served and so queues ([The USE Method](https://www.brendangregg.com/usemethod.html)),
  and it is the far end's, because that is where a queue forms.
- A pressure that is left out is the load of the far end ([`flows`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/model/src/world.rs#L127)): a link into a
  thing that is nine tenths loaded is nine tenths pressed. A source that knows rates and
  loads and nothing else still shows where it is tight.

**D86, 2026-12-29. A change of rate is not a revision.** ([`pulse`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/model/src/world.rs#L26)) The world counts
changes to what passes apart from changes to what there is. The layout is made again on a
revision; a rate moves nothing, and a few hundred of them a second must not lay the world
out a few hundred times.

**D87, 2026-12-29. How much is width and the closeness of pulses; how hard is colour.**
([`traffic`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/app/src/stage.rs#L809), [`heat`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/app/src/stage.rs#L111)) The two are shown by different means so that each
can be read without the other: a thick calm line is busy and well, a thin red one is a
trickle that still does not get through. What was looked at:

- Netflix's Vizceral animates the volume of each connection between nodes
  ([Netflix/vizceral](https://github.com/Netflix/vizceral)), and Kiali's graph does the same
  for a service mesh: denser markers are a higher request rate, faster ones are faster
  responses, and the colour of an edge is the health of the requests on it
  ([Kiali: topology](https://v1-41.kiali.io/docs/features/topology)).
- Network weathermaps colour each link by its use as a part of what it can carry, on one
  fixed scale, and some thicken the arrow as well
  ([Network Weathermap panel](https://grafana.com/grafana/plugins/tamirsuliman-weathermap-panel/)).

So the width and the spacing of pulses are the rate, as a share of the busiest line in view
(by its square root, so that a line with a hundredth of the traffic is still seen); and the
colour is the pressure on a scale that is the same in every world, because a colour that
means "nine tenths" here and "half" there cannot be learned. A hotter colour is also a
brighter light, so what is pressed is what glows. The colour of the link's kind gives way
while something is known to pass: it is still in the panel of the thing one chooses.

**D88, 2026-12-29. Under pressure the pulses slow and crowd toward the far end.**
([`crowd`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/app/src/stage.rs#L146)) From half pressed up, the distances a line counts its pulses by are bent
so that a pulse covers less of the line the nearer it is to the end, and so moves slower
there; the number of pulses on the line stays the same. It is the picture of a queue: free
at the start, tight at the place that cannot take more. It also says which end is the
tight one, which colour alone does not. No shader was changed for it: a line is drawn in
pieces that each say where along the line they lie, and it is those numbers that are bent.

**D89, 2026-12-29. A ring marks where the pressure gathers.**
([`points`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/app/src/stage.rs#L874), [`ring`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/app/src/stage.rs#L888)) The thing at the far end of a pressed line has a ring
round its foot in the colour of the hardest pressure that reaches it, wider the harder.
From where the lines are a pixel thin, the rings are what is left to see, and they are where
to look. The title counts the pressed lines and `p` chooses those things in turn
([`pressure`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/app/src/app.rs#L265)).

**D90, 2026-12-29. Lines that are drawn as one add their rates and take the hardest pressure.**
([`gather`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/app/src/stage.rs#L220), [`Passing`](https://github.com/Eric-Jalal/diorama/blob/f9613739c492e0bcefa2c49c48a7e9cad63a8a0d/crates/app/src/stage.rs#L99)) When the things at the ends of several links are
shut inside what holds them, the links are one line between the holders. Its rate is the
sum, because that much passes; its pressure is the greatest, because a line that hides one
choked link behind nine free ones would say all is well. An end that is a unit of a rack is
drawn at the rack, as quiet links are, so that the faces of the racks stay clear.

## A cluster to watch it on

![The simulated cluster at rest: every line calm](../shots/57-traffic-calm.png)
![Forty steps on, at the height of a surge for the shop: the database gets more than it can take](../shots/58-traffic-surge.png)

```
diorama --plain              # watch it: a surge for the shop comes every 72 seconds
diorama --plain --warm 40    # or start at the height of one
```

**D96, 2026-12-29. The simulated cluster has traffic, worked out and not made up.**
([`flows`](https://github.com/Eric-Jalal/diorama/blob/1f939d312a374dd64deb508884c67274ff8467b0/crates/kube/src/sim.rs#L352), [`CALLED`](https://github.com/Eric-Jalal/diorama/blob/1f939d312a374dd64deb508884c67274ff8467b0/crates/kube/src/sim.rs#L79), [`swell`](https://github.com/Eric-Jalal/diorama/blob/1f939d312a374dd64deb508884c67274ff8467b0/crates/kube/src/sim.rs#L331), [`SURGES`](https://github.com/Eric-Jalal/diorama/blob/1f939d312a374dd64deb508884c67274ff8467b0/crates/kube/src/sim.rs#L104))
A picture of pressure needs pressure that comes from somewhere. So the simulator has a small
model of it. What comes in for each host goes to the services behind it. A workload passes
on what it can take, which is so much for each pod that is ready, shared among the services
it calls: the web calls the API, the API the cart, the search, the database and the log;
the payment gateway calls the ledger, the ledger the same database. A service hands what
its workload takes to its ready pods. What comes in swells slowly, and every eighty steps
for the shop and every hundred and ten for pay it rises to a multiple and falls again.

**D97, 2026-12-29. In the simulator, pressure reaches back.** ([`BACK`](https://github.com/Eric-Jalal/diorama/blob/1f939d312a374dd64deb508884c67274ff8467b0/crates/kube/src/sim.rs#L125)) The
pressure on a link is what arrives at its far end against what that can take; or, if it
is more, seven tenths of the pressure the far end is itself under from what it calls. So a
database that is choked reddens the line into it, makes the line into its caller orange, and
the line into that caller's caller yellow: one sees where it starts and how far it reaches.
This is the simulator's doing. The engine still shows only what a source says (see Open).

What the model already shows that nobody wrote into it: a surge for the shop presses the
payments ledger, which is calm itself, because the two call one database.

## Tests

- In `crates/model/tests/world.rs`: what passes is kept with its link and is no revision; a
  pressure that is left out is the far end's load; neither a rate nor a pressure is below
  nothing; a flow makes its link; unlinking drops what passed; one world is led toward
  another with what passes too, and only what moved is said.
- In `crates/model/tests/wire.rs`: a flow is a line of JSON; the pressure may be left out, the
  rate may not.
- In `crates/app/src/stage.rs`: the hotter the redder and the brighter, calm up to half; a
  line with four times the rate is twice as wide and its pulses closer; a pressed line moves
  slower and its pulses crowd toward its far end, as many as before; a ring of the pressure's
  colour lies round the foot of the thing at the far end and nowhere else; two links between
  shut islands are one line with the sum of the rates and the harder pressure; with links
  hidden nothing passes on the screen.
- In `crates/app/src/app.rs`: `p` walks to where the pressure is, hardest first.
- In `crates/kube/tests/sim.rs`: at rest nothing in the simulated cluster is pressed; forty
  steps on what comes in for the shop has more than doubled and the database gets more than
  it can take; the pressure is hardest there and weaker a step back; the ledger, which calls
  the same database, feels it, and what shares nothing with the shop stays calm; a service
  hands its pods equal shares; and the surge passes.

## Open

- 2026-12-29: nothing measures yet. The rates and pressures of the estate are written in
  its file and do not change; no source reads a mesh, a metrics store or a cloud. **Since
  2026-12-29, later the same day**, the simulated cluster has traffic that changes (D96); it
  is still a model and not a measurement.
- 2026-12-29: pressure does not travel by itself. A source must say that the line into a
  caller is pressed because the thing it calls is; the engine does not work that out.
- 2026-12-29: a link that strays across a boundary keeps its warning and does not show what
  passes along it. ~~Its red is near the red of a pressed line.~~ **Resolved 2026-12-29**: it
  has the colour of what is wrong with how a world is built
  ([single-points.md](single-points.md), D93).
- 2026-12-29: one colour for a line says nothing of errors or of how long an answer takes;
  a source has to fold those into the pressure it gives.
- 2026-12-29: the panel of a chosen thing does not yet list what passes in and out of it.
