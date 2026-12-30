# Graphics

How Diorama draws, written down as it is built. Every fact carries the date it became true.
When one stops being true it stays, struck through and marked obsolete, with a pointer to what
replaced it. Decisions are numbered once and keep their number. Links to code are pinned to
the commit they were written against.

| Subject | File |
|---|---|
| Light: shadows, high dynamic range, occlusion, glare, the finish | [light.md](light.md) |
| Shapes: what things look like, how they are built and how they stand | [shapes.md](shapes.md) |
| Names: what is written on a thing, where, and when it is too far to read | [names.md](names.md) |
| Networks: separate worlds side by side, what connects them, and the link that strays | [networks.md](networks.md) |
| Islands: round ground, its shore and its name, and packing | [islands.md](islands.md) |
| Workloads: a cluster set out by what its pods do | [workloads.md](workloads.md) |
| Domes: a network as a shell one sees through, and how what one sees through is drawn | [domes.md](domes.md) |
| Shapes for what things do: a store, a queue, a secret, a person, and fourteen more | [roles.md](roles.md) |
| Tokens: how the shapes for what things do are drawn now, and what was looked at first | [tokens.md](tokens.md) |
| Traffic and pressure: what passes along a link, how hard it presses, and where the pressure gathers | [traffic.md](traffic.md) |
| Single points of failure: what fails alone, how it is found, and what would be lost with it | [single-points.md](single-points.md) |
| What can be reached from outside: steps, ways in, and the way to a chosen thing | [reach.md](reach.md) |
| The card of a chosen thing: parts that fold, lists that unfold | [card.md](card.md) |
| Views: the city (dense, by what belongs to what) and the country (wide, only networks enclose) | [views.md](views.md) |
| Faults: an exception read out of a log, as a stack beside what broke, down to the line | [faults.md](faults.md) |
| Proof: a link is checked on five rungs by reading only; a broken link is drawn broken | [proof.md](proof.md) |
| What each provider's things are for: the catalogue of Kubernetes, Argo CD, AWS and Google Cloud | [resources.md](resources.md) |

## Change log

- 2026-12-16: [light.md](light.md) written with the layered renderer (decisions D01 to D07).
- 2026-12-16: [shapes.md](shapes.md) written with the shapes and the two new arrangements (decisions D08
  to D17).
- 2026-12-16: [names.md](names.md) written with the names on things (decisions D18 to D25).
- 2026-12-16: [networks.md](networks.md) written with the networks and their connections (decisions D26
  to D34).
- 2026-12-21: [islands.md](islands.md) written with round ground and packing (decisions D35 to D42).
  Marked obsolete in place: the rectangular hall and its apron in [shapes.md](shapes.md), the name
  along the front of a floor in [names.md](names.md), the rectangular plot, its wall and its mat in
  [networks.md](networks.md).
- 2026-12-21: [workloads.md](workloads.md) written with the layout by workload (decisions D43 to D49).
  Marked in place: the layout by node in [shapes.md](shapes.md) and the examples of names in
  [names.md](names.md) now hold with `--by node`.
- 2026-12-21: [domes.md](domes.md) written with the dome and the pass for what one sees through
  (decisions D50 to D55). Marked in place: the walled plot as the shape of a VPC in
  [networks.md](networks.md), and the order of the passes in [light.md](light.md).
- 2026-12-21: signs added to [names.md](names.md) (decisions D56 to D58): a name one can read for
  ground too far to carry its own.
- 2026-12-21: D59 added to [networks.md](networks.md): the pieces of a cable.
- 2026-12-22: names in the air added to [names.md](names.md) (decisions D60 to D62): a name that
  hangs over its thing keeps to a size one reads at ease and is written only where no other
  lies. Marked in place: that signs were the only names tested for crowding.
- 2026-12-22: [roles.md](roles.md) written with eighteen shapes for what things do (decisions D63
  to D69). Marked in place: the width of a board over a thing in [names.md](names.md), and the
  list of shapes in [shapes.md](shapes.md).
- 2026-12-22: D70 added to [names.md](names.md): a sign hangs over the middle of the ground it
  names. Marked in place: that it hung outside, under the near shore, and stood over the far
  shore when its place was taken (D56, D58).
- 2026-12-22: [resources.md](resources.md) written with the catalogue (decisions D71 to D76).
  Marked in place in [roles.md](roles.md): that no source used the shapes.
- 2026-12-22: two example estates added to [resources.md](resources.md) (decisions D77 and D78):
  an AWS account and a Google Cloud project that say only what there is.
- 2026-12-22: [tokens.md](tokens.md) written (decisions D79 to D84): seventeen shapes are redrawn
  as tokens. Marked in place: the first drawing in [roles.md](roles.md), and the table of
  purposes in [resources.md](resources.md), whose frames show the first drawing.
- 2026-12-29: [traffic.md](traffic.md) written (decisions D85 to D90): a link may carry a rate and
  a pressure, drawn as width, pulses and colour, with a ring where the pressure gathers.
- 2026-12-29: [single-points.md](single-points.md) written (decisions D91 to D95): single points of
  failure are worked out from the links and marked. Marked in place: the colour of a stray
  link in [networks.md](networks.md).
- 2026-12-29: D96 and D97 added to [traffic.md](traffic.md): the simulated cluster has traffic
  that swells and surges, and in it pressure reaches back from where it starts.
- 2026-12-29: D98 and D99 are in [../research/colour-vision.md](../research/colour-vision.md): the
  colour of structure is turquoise, and colours that carry meaning are held to a distance by a
  test. Marked in place: the magenta in [single-points.md](single-points.md) and
  [networks.md](networks.md).
- 2026-12-29: [reach.md](reach.md) written (decisions D100 to D104): what can be reached from
  outside is worked out in steps, ways in are marked, and the way to a chosen thing is shown.
- 2026-12-29: [card.md](card.md) written (decisions D105 to D108): every part of the card folds
  under its head, and a long list unfolds to its whole length and back.
- 2026-12-29: D109 added to [reach.md](reach.md): a thing that holds reached things is as near
  to outside as the nearest of them.
- 2026-12-29: D110 to D112 are in [../research/legibility.md](../research/legibility.md): panels
  are solid, every ink on them holds four and a half to one, and a row under the pointer
  gains less light. Marked in place: the limit in [card.md](card.md).
- 2026-12-29: D113 to D115 added to [reach.md](reach.md): what stands on every way in to a thing
  guards it; the guards of a chosen thing are ringed and listed. Marked in place: the limit
  that said this was not worked out.
- 2026-12-29: [views.md](views.md) written (decisions D116 to D121): one world, two layouts. The
  layout there was is the city; the country is wide, only a network encloses in it, and a
  connection between networks is a wall with a gate.
- 2026-12-29: [faults.md](faults.md) written (decisions D122 to D126): what a program printed when
  it broke is read (Java, Python, Go, Node) and stands as a stack beside the container, the
  call that threw on top; the card reads down to the file and the line.
- 2026-12-29: [proof.md](proof.md) written (decisions D127 to D132): a link is a claim checked on
  five rungs (declared, resolves, served, allowed, seen) by reading only; a check is the
  eighth kind of change; a broken link is red with a cross, and the card lists the rungs.
- 2026-12-29: D133 to D138 are in [../research/volume.md](../research/volume.md): logs are read once,
  a line at a time, faults are counted and told at a pace, and a number that changes is not
  a change of the world's shape, so nothing is laid out again for it. Marked in place: the
  whole-log reading in [faults.md](faults.md).
- 2026-12-29: D139 to D141 added to [faults.md](faults.md): a fault waits for the thing it is of
  and is no part of the world until it comes; a log line that comes wrapped in JSON, by the
  runtime, a shipper or the program's own logger, is unwrapped before it is read; the words
  that announce a fault are written down beside the reader, and a reading may begin in the
  middle of a fault. Marked in place: the limit that a stack wrapped into JSON is not read.
- 2026-12-30: D142 to D151 are in [../research/narrow.md](../research/narrow.md): a store of logs is
  asked three things (a count, the lines that announce, what follows one), a line that was
  heard before is counted by its sign and not read, what is shown is a stretch of time, and
  a count through time is something a source can say. Marked in place: what D141 took to
  announce a fault, in [faults.md](faults.md).
- 2026-12-30: D152 to D158 are in [../research/narrow.md](../research/narrow.md): the readers of Loki,
  Elasticsearch and CloudWatch Logs, one wire for all, who asks always named and no secret
  in the clear, and each reader tested against a store made up for it that reads what it is
  sent.
- 2026-12-30: D159 to D162 are in [../research/narrow.md](../research/narrow.md): an entry is known by
  its moment, what it says and which of those that say the same it is; what was dealt with
  is forgotten only where it can no longer come; a reading is for its head's own fault;
  what was given up is said, whoever counts. D163 to D165 added to [faults.md](faults.md): a
  fault is named by the name that announces it, what is said in a line of JSON is one
  line, a fault that waits is told on. Marked in place: D139, D140, D143, D144, D146, D147,
  D148, D150, and a figure of the result of the narrowing.
- 2026-12-30: D166 to D168 are in [../research/narrow.md](../research/narrow.md): the count through time
  is drawn as a strip at the foot of the screen with the chosen thing's part over it, `[`,
  `]` and `\` move through time, and a tally keeps apart what was counted and what was found.
