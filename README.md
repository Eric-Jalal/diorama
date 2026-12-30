# Diorama

A 3D engine that maps a live cluster into space: machines, workloads, containers and the
connections between them become a world you can orbit, dive into and read.

Kubernetes is the first provider. The engine itself knows nothing about Kubernetes: sources
describe a world as a stream of small changes, and the engine places, draws and updates it.

![An estate: the internet, two networks under domes and an office, a cluster in each network](docs/shots/37-signs-over.png)

A cluster is set out by what its pods do. A namespace is an island; a deployment, a stateful
set or a daemon set is a rack on it, with one unit for each of its pods and its service
hovering over it; a container is a shipping container in the pod with its sidecar hitched
beside it. Every thing says what it is and what it is called, on itself. A network is ground
under a shell one sees through, with all that is in it under it; what connects networks is
drawn as what it is, and a link nobody declared stands out.

What is neither a machine nor a network is a token: a low tile in the colour of its family with
a simple sign on top, round if it holds data. A store of objects has a folder on it, a queue
three in a line, a secret a padlock, a function a bolt of lightning. The word over it says
what its maker calls it. What runs stays tall, so height alone says that a thing runs.

A catalogue says which of these each kind of thing is, for Kubernetes, Argo CD, AWS and Google
Cloud, under the name the provider's own records give it. `--legend aws` shows them all.

![Tokens for what things do](docs/shots/47-tokens.png)
![Two networks from near](docs/shots/26-domes-near.png)
![A cluster by workload](docs/shots/21-workloads.png)
![Racks from near](docs/shots/22-racks.png)

A link may say how much passes along it and how hard that presses on its far end. How much is
how wide the line is and how close its pulses follow; how hard is its colour, calm to red, and
a ring marks the thing the pressure gathers at.

![Traffic and pressure in the estate](docs/shots/53-traffic.png)

A thing there is only one of, on which others rest, is found from the links and marked with a
ring of dashes. Choosing it shows what would be lost with it.

![A single point chosen: what would be lost is ringed and listed](docs/shots/60-single-point-chosen.png)

What can be reached from outside is worked out in steps. A thing one step away is a way in and
has a ring of dots; choosing any thing shows the way in to it.

![The way in to a database, three steps, drawn and listed](docs/shots/62-way-in-chosen.png)

One world can be laid out in more than one way. The city is dense and puts every thing inside
what it belongs to. The country is wide: only a network encloses, a cluster is one sphere, a
namespace is open ground, and a connection between networks is a wall with a gate.

![The country: a cluster as one sphere, its workloads standing apart](docs/shots/68-country-cluster.png)

What a program printed when it broke is read out of its log and stands beside the container as
a small stack: one plate for each call, the call that threw on top. Its card reads down to the
file and the line.

![A crashing pod opened, with its fault as a stack and the stack read on the card](docs/shots/71-fault.png)

A link is a claim, and it is checked by reading only: it is declared in configuration, the
name leads to a service with that port, an endpoint behind it is ready, and the caller's log
does not say it was refused. A link that fails a check is drawn broken, and the card says on
which rung and by what evidence.

![A broken link: declared, resolved and served, and refused according to the caller's own log](docs/shots/73-broken-link.png)

Of all the ways in to a thing, what they all pass guards it: one control there cuts them all.

![A database chosen: its two guards listed, one of them ringed](docs/shots/66-guards.png)

What was read out of a store of logs has a time. A strip at the foot of the screen shows how
many lines announced a fault through the stretch that is shown, and over it what of them is
the chosen thing's; `[`, `]` and `\` move the stretch.

![A pod chosen: its own lines in the strip of time over all lines, its two faults on its card](docs/shots/76-time-strip-pod.png)

## Run

```
cargo run -p diorama                                  # a simulated estate, no network
cargo run -p diorama -- --plain                       # one simulated cluster
cargo run -p diorama -- --kube CONTEXT                # a real cluster, read-only
cargo run -p diorama -- --plain --by node             # set out by node: a node is a rack of its pods
cargo run -p diorama -- --file my-estate.jsonl --kube CONTEXT --inside net/dev/apps
cargo run -p diorama -- --feed "python3 examples/docker/feed.py"
cargo run -p diorama -- --kube CONTEXT --logs all.log            # log lines, each "key<TAB>line": faults are counted and shown
cargo run -p diorama -- --kube CONTEXT --loki https://loki.example.com --tenant team-a --auth LOKI_PROOF
cargo run -p diorama -- --kube CONTEXT --elastic https://es.example.com:9200 --auth ES_PROOF --since 2h
cargo run -p diorama -- --kube CONTEXT --cloudwatch eu-north-1 --profile reader
cargo run -p diorama -- --file examples/shapes/roles.jsonl   # every shape for what a thing does
cargo run -p diorama -- --legend aws                         # every kind of thing AWS has, as it is drawn
cargo run -p diorama -- --file examples/aws/estate.jsonl     # a made-up AWS account; examples/gcp for Google Cloud
cargo run -p diorama -- --help
```

Towards a cluster Diorama only reads: `get`, `list`, `watch` and logs. The context must be
named; it never uses whichever one happens to be current.

A store of logs (Loki, Elasticsearch, CloudWatch Logs) is not read either: it is asked how
many lines announce a fault, for those lines, and once for each new fault for what was
printed after its line. Of two million made-up lines one in 668 came over, and the faults
found were those that reading all of them finds. What is shown is a stretch of time:
`--since 15m`, moving on with now, or `--from` and `--to`. Who asks is named: the variable
that holds the proof, the profile whose keys sign. See [docs/research/narrow.md](docs/research/narrow.md).
The strip at the foot of the screen shows how many such lines there were through the
stretch, and what of them is the chosen thing's.

To try it without a store, a made-up Loki that holds lines for the pods of the simulated
cluster, and the map asking it:

```
cargo run -p diorama -- --plain --dump 1 | cargo run -p diorama-lake --example made-up-loki -- 3100
cargo run -p diorama -- --plain --loki http://127.0.0.1:3100
```

## Use

| | |
| --- | --- |
| drag | orbit |
| right-drag, shift-drag, two-finger scroll, arrows | pan |
| wheel, pinch, cmd + scroll, `+` `-` | zoom toward the cursor |
| click | select, and fetch its details |
| click a head in the card | fold that part of the card, or unfold it; the last row of a long list unfolds the rest |
| double-click, Enter | dive in |
| Esc | back out one level |
| `/` | search |
| `n` | next thing that is failing or unwell |
| `p` | next place where pressure gathers, hardest first |
| `s` | next single point of failure, the one with the most to lose first |
| `x` | next way in: a thing one step from outside, what keeps something worth taking first |
| `v` | the next view: city (dense, by what belongs to what), country (wide, only networks enclose) |
| `[` `]` `\\` | where a store of logs is read: the stretch of time half its length earlier, later, and the one that ends now |
| `e` | routes: all, selected, none |
| `f`, `h` | frame the selection, home |

## Read

- [docs/architecture.md](docs/architecture.md): how it is built, and the lines of JSON a source speaks.
- [docs/vision-pro.md](docs/vision-pro.md): what is in place for Apple Vision Pro and what is not.
- [docs/research/](docs/research/README.md): the questions this is built to answer, what others
  found, how each answer is tested, and what was measured.
- [docs/graphics/](docs/graphics/README.md): how it draws: the light, the shapes, the names, the
  networks, the islands, the workloads, the domes, the shapes for what things do and the tokens, each with
  what was decided and when.

## Check

```
scripts/check.sh
```

Format, lint, every test, and a build of the engine for the headset targets. There is no
pipeline; this is the gate.

The fonts are Geist Mono (the HUD) and Geist SemiBold (names on things), under the SIL Open Font
License (`crates/render/assets/OFL.txt`).
