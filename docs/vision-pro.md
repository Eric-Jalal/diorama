# Diorama on Apple Vision Pro

Written 2026-12-16. Nothing in this file has been run on a headset or in the visionOS
simulator. It says what is already true of the engine, what was checked on a Mac, and what
remains to be built.

## What is already in place

| | How it was checked |
| --- | --- |
| The engine builds for the headset. `diorama-model`, `-layout`, `-render` (with wgpu), `-feed`, and the Kubernetes kinds and simulation compile for `aarch64-apple-visionos` and `aarch64-apple-visionos-sim`. | `cargo check --target …` for each, exit 0, Rust 1.99, Xcode 27.1 |
| The renderer draws two eyes in one frame. Each eye has its own uniform slot and its own target. | `two_eyes_are_drawn_in_one_frame_and_each_sees_its_own_view`: both views are drawn in one submission, and the left eye sees the block further right |
| ~~The renderer does not own a window. It draws into any colour and depth target it is handed.~~ **Obsolete since 2026-12-16**, see the next row. | the off-screen tests and `--shot` |
| 2026-12-16: the renderer does not own a window. It draws onto any colour picture it is handed and keeps the depth and the other layers of each eye itself ([graphics/light.md](graphics/light.md)). The depth is not handed back yet, and the compositor will want it. | the off-screen tests and `--shot` |
| Picking is a ray against the scene. A gaze or a hand is a ray. | `a_ray_finds_the_nearest_thing` |
| Text and panels are the engine's own quads, so they can be placed in space. | they already are, for name tags |
| Credentials never need to leave the Mac. A world is lines of JSON; what reads a cluster and what shows it can be two programs. | `--dump`, `--file`, `--feed` |

## Two ways to get there

### A. The Mac renders, the headset shows

macOS can render an immersive scene and show it on a Vision Pro: a Mac app declares a
`RemoteImmersiveSpace` and draws with Metal through Compositor Services. Both are in the SDK on
this Mac (`RemoteImmersiveSpace` in SwiftUI, for macOS only; Compositor Services available on
macOS since 26).

Everything stays where it works today: the kubeconfig, the login helpers, the engine. The
headset is a display with head and hand tracking.

To build:

1. A small Swift shell: an app with a `RemoteImmersiveSpace` whose `CompositorLayer` hands each
   frame's drawable to the engine through a C interface (textures, and a view and a projection
   per eye).
2. In `diorama-render`: wrap the drawable's Metal textures as wgpu textures and draw slot 0 and
   slot 1 into them. The compositor also wants depth for every pixel, so depth must be kept
   rather than discarded, in the convention it expects.
3. Input: a pinch arrives with a ray; that ray goes to `Scene::pick`. Diving in becomes moving
   or scaling the world around the person instead of moving a camera.
4. The card and the search: either pinned in the world as they are, or drawn to a texture and
   shown as a panel.

### B. The engine runs on the headset

The same crates linked into a visionOS app, with the world arriving over the local network from
`diorama` on the Mac. This needs the socket that A does not (the lines exist; the transport does
not), and the same Swift shell, on the headset.

A is the shorter road and keeps credentials on one machine. B frees the headset from the Mac.
A first, then B if it is wanted.

## What is not known

- Whether wgpu can draw into Compositor Services drawables without changes to wgpu. This is the
  first thing to find out, and decides how step 2 is done.
- Frame timing and pose prediction at the headset's rate, and the cost of 4× multisampling
  there. Foveated rendering uses rasterisation rate maps the renderer does not know about yet.
- 2026-12-16: the cost of the lit pipeline for two eyes at the headset's size. On this Mac one
  eye at 2880 × 1800 takes about 10 ms a frame ([graphics/light.md](graphics/light.md)).
- Scale. A cluster should start the size of a table (a diorama) and grow until you stand in it.
  The layout's units are arbitrary today.
- Comfort: text size at arm's length, how fast the world may move around a person.

## What a first step would be

A window on the Mac that draws the two-eye frame side by side from tracked poses fed by hand,
then the Swift shell with a cleared colour in each eye, then the engine's frame in it. Each of
those can be seen and judged before the next.
