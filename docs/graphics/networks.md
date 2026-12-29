# Networks

How separate worlds are shown side by side: the public internet, networks one must be let
into, and what connects them. All of it dates from 2026-12-16 unless a line says otherwise.

![An estate: the internet, two networks and an office](../shots/17-estate.png)
![A network from near: subnets, a bastion, gateways, a database](../shots/18-networks.png)

## What a source says

A network is a kind whose shape is a piece of ground. A connection is a relation whose kind
says how it is drawn. Nothing else is new in what a source speaks:

```
{"op":"kind","name":"vpc","shape":"plot","size":[20,0.5,20],"color":[0.24,0.4,0.66],"order":1}
{"op":"kind","name":"internet","shape":"plaza","size":[16,0.5,16],"color":[0.62,0.36,0.28],"order":0}
{"op":"kind","name":"interconnect","line":"pipe","color":[0.35,0.65,1.0]}
{"op":"kind","name":"vpn","line":"tunnel","color":[0.35,0.9,0.6]}
```

| Shape | Is | Used in the example for |
|---|---|---|
| `plot` | ground inside a low wall, ~~with a mat in front of the wall for its name~~ | a VPC, a subnet, an office |
| | **Obsolete since 2026-12-21**: the ground is round, and its name is written round the shore outside the wall ([islands.md](islands.md), D35 to D37) | **since 2026-12-21**: a subnet. A VPC and an office are a `dome` ([domes.md](domes.md), D50) |
| `plaza` | open ground with a dashed edge (round since 2026-12-21) | the public internet |
| `tower` | a keep with battlements | a bastion |
| `gate` | two posts and a lintel | a NAT, a VPN gateway, a peering point, an ingress |
| `hub` | six sides and a ring of light | a load balancer, a service |
| `drum` | three discs | a database |
| `globe` | a globe on a stand, its lines lit | a name in the DNS |
| `cloud` | a cloud | something somebody else runs |
| `laptop` | a laptop, open | a person |

| Line | Is | Used for |
|---|---|---|
| `thread` | thin and quiet; lit when one of its ends is chosen | a route inside a cluster |
| `cable` | a line in the kind's colour, always drawn | https, ssh, sql |
| `pipe` | as wide as it is in the world, round, with pulses flowing in it | an interconnect |
| `tunnel` | a pipe in dashes | a VPN |

The whole example is [`examples/estate/estate.jsonl`](https://github.com/Eric-Jalal/diorama/blob/c5a3201ea7e82b787a661074727218075cea89af/examples/estate/estate.jsonl). It
is what diorama shows when it is given nothing, with a simulated cluster stood in a subnet of
each network. To show your own:

```
diorama --file my-estate.jsonl --kube my-context --inside net/dev/apps
```

## Decisions

**D26, 2026-12-16. A network is ground, and what is in it stands on it.** (Since 2026-12-21
the ground of a VPC is under a shell: [domes.md](domes.md), D50. A subnet is still walled.) The tree already
says what is inside what; a network needed only a shape. A plot's wall is low (~~3.6 units~~
**obsolete since 2026-12-21**: 2.4 units over a ground half a unit thick, and round), so it
marks a boundary without hiding what stands behind it, and a
line of light runs along its top in the network's colour
([`land`](https://github.com/Eric-Jalal/diorama/blob/8b796469fba216743030a97cef32458b9d73d154/crates/render/src/shapes.rs#L288)). Open ground has only a dashed edge: there
is nothing to be let through.

~~**D27, 2026-12-16. The name of a network lies on a mat in front of its wall.** Inside the
wall, the front wall hid it from a low eye. The front wall stands six units back, and the
ground runs on in front of it.~~ **Obsolete since 2026-12-21**: the name is written round the
shore outside the wall, on the side the eye is on ([islands.md](islands.md), D36 and D37).

**D28, 2026-12-16. Worlds of different orders stand side by side, fronts in line.**
([`spread`](https://github.com/Eric-Jalal/diorama/blob/b82cf98088815aa68d304029fa7d0cf5846ea8e3/crates/layout/src/layout.rs#L121)) Roots of one order are packed together as
before. The orders stand from left to right: in the example, the internet, then the two
networks, then the office. So the way in reads from left to right, as it is drawn on a
whiteboard, and no world stands in front of the faces of another's racks.

**D29, 2026-12-16. How a link is drawn belongs to its kind.**
([`Line`](https://github.com/Eric-Jalal/diorama/blob/be2eee59029a7d49a7e3e0e3f01945e0150469c6/crates/model/src/kind.rs#L116), [`Wire`](https://github.com/Eric-Jalal/diorama/blob/b82cf98088815aa68d304029fa7d0cf5846ea8e3/crates/layout/src/layout.rs#L43))
A relation's kind is looked up in the same table as an entity's. A source that defines no such
kind gets threads, as before.

**D30, 2026-12-16. A plain link that leaves its network is drawn as a warning.**
([`strays`](https://github.com/Eric-Jalal/diorama/blob/c5a3201ea7e82b787a661074727218075cea89af/crates/app/src/stage.rs#L343)) Every thing knows the nearest plot or plaza
around it ([`zone`](https://github.com/Eric-Jalal/diorama/blob/b82cf98088815aa68d304029fa7d0cf5846ea8e3/crates/layout/src/layout.rs#L35)). A link whose kind says how it is
drawn is a connection somebody decided on: the interconnect, the VPN, the cable to the load
balancer. A thread whose two ends stand on different ground is one nobody declared. It is
drawn in ~~orange-red~~ dashes (**since 2026-12-29** in the colour of what is wrong with how a world
is built, ~~a magenta~~, since later that day a turquoise: [single-points.md](single-points.md), D93, and
[../research/colour-vision.md](../research/colour-vision.md), D98) whether or not routes are shown, and the title counts them. In the
example there is one, on purpose: anyone on the internet reaches the database of the dev
network.

This is a rule about the picture, not a finding about the network: it says that the source
described a crossing without saying what kind of connection it is.

**D31, 2026-12-16. A pipe is as wide as it is in the world.**
([`piped`](https://github.com/Eric-Jalal/diorama/blob/8b796469fba216743030a97cef32458b9d73d154/crates/render/src/shaders/line.wgsl#L63)) Threads and cables keep a width in
pixels, so they stay readable from afar. A pipe is a thing: it gets thinner with distance,
is lit as a round thing, and what flows in it shows as pulses. A tunnel is the same in dashes
that barely move.

**D32, 2026-12-16. A cluster is stood inside a thing of another source by its key.**
([`Sim::inside`](https://github.com/Eric-Jalal/diorama/blob/04df677c7588243893782e6359665b13fa6734d1/crates/kube/src/sim.rs#L155), `--inside KEY`) The Kubernetes API does
not say which subnet a cluster is in. The estate is described once, in a file, and a cluster
names the thing it stands in. Until that thing is described the cluster stands on the ground.

**D33, 2026-12-16. Things on a plot stand four times further apart.** (Since 2026-12-21 the
gap on round ground is four times the ground's own unit: [islands.md](islands.md), D42.)
([`apart`](https://github.com/Eric-Jalal/diorama/blob/be2eee59029a7d49a7e3e0e3f01945e0150469c6/crates/model/src/kind.rs#L57)) A gateway's name hangs on a board over it;
packed as tightly as pods, the boards ran together.

**D34, 2026-12-16. The estate is the first thing shown.** It is the answer to "what does my
design look like", and a cluster alone no longer is. `--plain` shows the one simulated
cluster as before. The estate is a file ([`ESTATE`](https://github.com/Eric-Jalal/diorama/blob/c5a3201ea7e82b787a661074727218075cea89af/crates/app/src/main.rs#L22)), said
once by a source that reads text ([`Fixed`](https://github.com/Eric-Jalal/diorama/blob/04df677c7588243893782e6359665b13fa6734d1/crates/feed/src/fixed.rs#L5)).

**D59, 2026-12-21. A cable is drawn in as many pieces as keep its turns round.**
([`cable`](https://github.com/Eric-Jalal/diorama/blob/bedd613a8531fe3270ce91053e22746dc799d5bf/crates/app/src/stage.rs#L596)) A cable was
fourteen straight pieces whatever its length. A long one leaves its end upward and turns to
its course within a small part of its length, so its corners showed. The number of pieces now
grows from 12, by half each time, to at most 72, until no two pieces meet at more than 16
degrees. A short, gently hung cable takes fewer pieces than before.

## What was measured

2026-12-16, MacBook Pro M2 Pro, release build, `--bench 200 --size 2880x1800`:

| Scene | A frame | A second |
|---|---|---|
| the estate from the home view, 97 solids drawn | 7.4 ms | 136 |
| a rack of the larger cluster, dived into, 209 solids drawn | 10.0 ms | 100 |

## Tests

- A thing stands in the nearest network around it; a link carries how its kind is drawn;
  networks of different orders stand side by side with their fronts in line.
- A kind says how its links are drawn and whether it marks off a network.
- A fixed world is said once, and the estate is such a world.
- A cluster can stand inside a thing of another source.
- In the app: the estate has exactly one stray link, the cluster stands in its subnet, the
  interconnect is drawn as a pipe and the VPN as a tunnel; removing the link leaves none.
- Every new shape passes the tests of the shapes (faces outward, keeps to its box) and has a
  plate with room to write.

## Open

- 2026-12-16: where a thing stands inside a network says nothing: a gateway is not placed at
  the wall it leads through, and a pipe goes over walls, not through a gate in them.
- 2026-12-16: two networks of one kind are packed, not ordered; which is left of which is by
  their keys.
- 2026-12-16: a real cluster does not say which network it is in. `--inside` is given by
  hand, and applies to every cluster named on the line.
- 2026-12-16: no source reads a cloud provider's networks yet. The estate is written by hand.
