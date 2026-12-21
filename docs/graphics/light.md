# Light

How a frame gets from solids to a picture. All of it dates from 2026-12-16 unless a line says
otherwise.

![The simulated cluster under the layered renderer](../shots/10-light.png)

## The passes

A frame is loaded once and then drawn once for each eye.

| Pass | When | Draws into | What it does |
|---|---|---|---|
| Shadow | once a frame, in [`Renderer::load`](https://github.com/Eric-Jalal/diorama/blob/60e7760f842ce5b48913146ae703545b854716ae/crates/render/src/renderer.rs#L317) | a 4096 × 4096 depth map | every solid that does not float, seen from the key light |
| Scene | each eye, in [`Renderer::draw`](https://github.com/Eric-Jalal/diorama/blob/60e7760f842ce5b48913146ae703545b854716ae/crates/render/src/renderer.rs#L383) | 16-bit float colour, 4 samples a pixel, and depth | the ground and sky, the solids, the lines |
| | | | **since 2026-12-21**: the ground and sky, the solids, the far side of every shell, the names, the lines, the near side of every shell ([domes.md](domes.md), D53), and last the signs, with no test of depth ([names.md](names.md), D58) |
| Shade | each eye | 8-bit, half size | ambient occlusion from the scene's depth, then softened in two passes that respect depth |
| Glare | each eye | up to 6 smaller float layers | what is brighter than paper white, shrunk and spread back up |
| Finish | each eye | the picture it was handed | scene × shade + glare, a vignette, the tone curve, a grain of dither; then the HUD on top |

The renderer keeps these layers itself, a set for each eye
([`hold`](https://github.com/Eric-Jalal/diorama/blob/60e7760f842ce5b48913146ae703545b854716ae/crates/render/src/renderer.rs#L357)), and remakes a set when its picture
changes size. The caller hands over a picture and its size and nothing else.

## Decisions

**D01, 2026-12-16. One key light, with a shadow map fitted to what the eye looks at.** The
app says each frame where the light should fall: around the camera's focus, out to as far as
it can see ([`Camera::focus`, `Camera::span`](https://github.com/Eric-Jalal/diorama/blob/2124003d16ed0b79ba97f30484d2a3d5c97b8c26/crates/app/src/camera.rs#L46-L53)). The
renderer fits the shadow map to that region
([`Sun::over`](https://github.com/Eric-Jalal/diorama/blob/60e7760f842ce5b48913146ae703545b854716ae/crates/render/src/draw.rs#L214)). The region grows in steps of √2 and
moves by whole texels, so shadows do not crawl while the camera pans or zooms. One map and no
cascades: zoomed out, a pod's shadow is a soft blob, which is all it should be at that size.

**D02, 2026-12-16. The scene is drawn in high dynamic range and finished with a tone curve
that keeps hue.** Colours carry meaning here (a namespace, a status), so the curve leaves
everything below paper white as it is and only presses what is brighter toward white
([`toned`](https://github.com/Eric-Jalal/diorama/blob/60e7760f842ce5b48913146ae703545b854716ae/crates/render/src/shaders/finish.wgsl#L8)). A filmic curve would have turned
red toward orange.

**D03, 2026-12-16. Lamps are brighter than white, and that is what glares.** A status glow, a
chosen link and a selection outline are written above 1.0; the glare pass picks up only that.
Lit paint never glares, however bright the colour.

**D04, 2026-12-16. Ambient occlusion is worked out from depth after the scene is drawn,** at
half size with twelve probes a pixel, and multiplied in at the finish. The probe radius grows
with distance, so it reads as contact shade at any zoom. The normal is taken from the depth
itself. The cheaper alternative, shade baked into each shape, cannot see one thing standing
next to another.

**D05, 2026-12-16. The ground is a real surface.** It is lit and shadowed by the same
function as every solid ([`shaded`](https://github.com/Eric-Jalal/diorama/blob/60e7760f842ce5b48913146ae703545b854716ae/crates/render/src/shaders/light.wgsl#L35)) and writes
its depth, so occlusion darkens where things stand on it.

**D06, 2026-12-16. What floats casts no shadow.** A service hovering over the pods it routes
to would drop a dark disc on them that says nothing. A solid carries a mark for it.

**D07, 2026-12-16. The HUD is drawn after the finish,** straight onto the picture, so its
colours are exactly the colours asked for and its text stays sharp.

## The look

The colours and strengths are one struct, [`Look`](https://github.com/Eric-Jalal/diorama/blob/60e7760f842ce5b48913146ae703545b854716ae/crates/render/src/draw.rs#L91), with
defaults: a key light from the upper left of the default view (so the front and the top of a
thing are lit and its right side is in shade), a slightly cool sky, a warm bounce from below,
a graphite ground. `Renderer::look` can be changed at any time.

## What was measured

2026-12-16, MacBook Pro M2 Pro, release build, `--bench 200 --size 2880x1800`
([`--bench`](https://github.com/Eric-Jalal/diorama/blob/2124003d16ed0b79ba97f30484d2a3d5c97b8c26/crates/app/src/shot.rs#L79)):

| Scene | A frame | A second |
|---|---|---|
| 12 simulated nodes, 129 solids drawn | 9.8 ms | 102 |
| 60 simulated nodes, zoomed in, 469 solids drawn | 11.1 ms | 90 |

The time includes the app's own step and waiting for the GPU to finish. Most of it does not
depend on how much is drawn.

## Tests

- [`a_block_throws_a_shadow_and_one_that_floats_does_not`](https://github.com/Eric-Jalal/diorama/blob/60e7760f842ce5b48913146ae703545b854716ae/crates/render/tests/offscreen.rs#L134):
  the floor behind a block, where the key light says its shadow falls, is darker than the
  floor in the open; with the block marked as floating it is not.
- `the_sun_looks_at_the_lit_region_and_moves_by_whole_texels`: the shadow map covers the
  region asked for and moves in whole texels.
- The two older off-screen tests (a frame read back, two eyes in one frame) run through all
  the passes.

A shader that does not compile says what is wrong and on which line
([`complaints`](https://github.com/Eric-Jalal/diorama/blob/60e7760f842ce5b48913146ae703545b854716ae/crates/render/src/kit.rs#L172)); before, the message was withheld.

## Open

- 2026-12-16: the cost is about 9.5 ms a frame before anything is drawn, at 2880 × 1800. Where
  it goes has not been measured pass by pass.
- 2026-12-16: the shade layer is laid over the scene without regard to depth edges; a thin
  dark fringe can show where a near thing crosses a far one.
- 2026-12-16: bright edges are averaged before the tone curve, so the edge of a lamp against a
  dark wall is rougher than the edge of paint.
- 2026-12-16: for a headset the compositor wants the depth of every pixel. The scene's depth
  is kept by the renderer now and is not handed back to the caller.
