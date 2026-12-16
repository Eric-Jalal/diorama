# Diorama

A 3D engine that maps a live cluster into space: machines, workloads, containers and the
connections between them become a world you can orbit, dive into and read.

Kubernetes is the first provider. The engine itself knows nothing about Kubernetes: sources
describe a world as a stream of small changes, and the engine places, draws and updates it.

![The simulated cluster](docs/shots/02-home.png)

## Run

```
cargo run -p diorama                                  # a simulated cluster, no network
cargo run -p diorama -- --kube CONTEXT                # a real cluster, read-only
cargo run -p diorama -- --kube CONTEXT --file examples/bastion/access.jsonl
cargo run -p diorama -- --feed "python3 examples/docker/feed.py"
cargo run -p diorama -- --help
```

Towards a cluster Diorama only reads: `get`, `list`, `watch` and logs. The context must be
named; it never uses whichever one happens to be current.

## Use

| | |
| --- | --- |
| drag | orbit |
| right-drag, shift-drag, two-finger scroll, arrows | pan |
| wheel, pinch, cmd + scroll, `+` `-` | zoom toward the cursor |
| click | select, and fetch its details |
| double-click, Enter | dive in |
| Esc | back out one level |
| `/` | search |
| `n` | next thing that is failing or unwell |
| `e` | routes: all, selected, none |
| `f`, `h` | frame the selection, home |

## Read

- [docs/architecture.md](docs/architecture.md): how it is built, and the lines of JSON a source speaks.
- [docs/vision-pro.md](docs/vision-pro.md): what is in place for Apple Vision Pro and what is not.

## Check

```
scripts/check.sh
```

Format, lint, every test, and a build of the engine for the headset targets. There is no
pipeline; this is the gate.

The fonts are Geist Mono (the HUD) and Geist SemiBold (names on things), under the SIL Open Font
License (`crates/render/assets/OFL.txt`).
