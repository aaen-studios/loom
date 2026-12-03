# Weft for real apps (0.7.0)

What Weft gains in 0.7.0 so agents can make real mini-apps in the chat: motion at the display's rate, sound, pointer and key input, faster drawing with effects, live data from outside, state that two agents share, a theme of its own, saving a view as an app, and export. It's the plan the area pull requests build to, under LOO-517 ([PLAN.md, "Weft for real apps"](../PLAN.md#weft-for-real-apps-070)). As each area lands, its part moves into [weft-spec.md](weft-spec.md), [weft-ir.md](weft-ir.md), [weft-reference.md](weft-reference.md) and [protocol.md](../protocol/protocol.md), and leaves this file; once all have, this file goes.

The launch video's scenes are the acceptance tests: the video may show nothing loom can't do ([The scenes](#the-scenes)).

Contents:

1. [How it fits](#how-it-fits)
2. [Motion](#motion)
3. [Drawing](#drawing)
4. [Input](#input)
5. [Sound](weft-spec.md#sound), in the spec now, but for [audio and video](#audio-and-video)
6. [Saved apps](#saved-apps)
7. [Limits](#limits)
8. [The scenes](#the-scenes)
9. [The pull requests](#the-pull-requests)

## How it fits

- **The apps still hold no logic.** A view's script runs on the instance. What has to be smooth or exact runs in the apps as data they play, the way they already play keyframes: transitions, springs, keyframes, particles, a sequencer's clock and its sounds. The apps never run a view's code.
- **Logic can tick at the display's rate** (`requestAnimationFrame`), for what's a simulation rather than an animation: a game's physics, Life. Its drawings go out as deltas that aren't kept ([weft-spec.md, "Logic"](weft-spec.md#logic)).
- **Weft 2** ([weft-ir.md, "The view"](weft-ir.md#the-view)). A view with a new kind of node (`particles`, `media`) is `v: 2` too, as one with `dots`, `rects` or `pixels` is, or a date range, a radio or check list, or a table that changes. Everything else here is a new field an older app ignores: it draws the view still, without the motion or the sound.
- **Desktop, iPhone and web alike.** Every area lands in `desktop/src/weft/`, `ios/Loom/Weft/` and `design/weft.js` together, with a gallery example in `design/weft/gallery/` that recreates its scene from the video.

## Motion

Frames from logic (`requestAnimationFrame`, `view.frame`) are in [weft-spec.md, "Logic"](weft-spec.md#logic) and [protocol.md, "Views"](../protocol/protocol.md#views); transitions, `layout`, springs, entrances, exits, `stagger`, `key` and keyframes on boxes in [weft-spec.md, "Transforms and motion"](weft-spec.md#transforms-and-motion).

### Motion inside drawings

- **An svg part or a canvas group can move.** An svg element with an animation, an entrance, a 3D turn or a transition is drawn as a group, and its `push` op carries `anim`, `enter`, `tr` and `tf`, with `origin`, the point it turns and scales about, in the drawing's space: its own box's middle unless `origin-…` says otherwise (as CSS's `transform-box: fill-box`). Keyframes that change a path (`d`, `draw`, `fill`, `stroke`, `hue`, `alpha`) change every path in the group.
- **Canvas** gains `{"op": "group", "ops": [...], "anim", "enter", "origin", "tf", "blur", "blend", "alpha", "shadow"}`, which the instance flattens into `push`, its ops and `pop`.
- **Stroke draw-in.** `draw` (0 to 1) on a path op draws that much of its length, from its start; `animate-draw` takes it from 0 to 1. The apps measure a path's length as they flatten it.
- **Morphing.** Keyframes may give an svg path's `d`. The instance turns each into the same commands (all cubics, each subpath split into as many pieces as the longest needs), so the apps only blend numbers; two paths with different numbers of subpaths are refused, with the line.

### 3D

- `rotate-x-N`, `rotate-y-N` (and negative, and `[12deg]`), `translate-z-N`, `perspective-dramatic|near|normal|midrange|distant|[800px]` (100, 300, 500, 800 and 1200 px), `backface-hidden`. A `perspective-…` on a box applies to its children that turn in 3D, as CSS's does. IR: `tf` gains `rx`, `ry` (degrees), `tz` (pixels) and `persp` (pixels, 0 for none), and `backface: false`.
- **Boxes** turn in 3D on all three apps: the web by CSS, the iPhone with `rotation3DEffect`, the desktop through a transform its renderer applies to everything a box paints.
- **Inside a drawing** groups nest in 3D (as `transform-style: preserve-3d`): each `push` composes a 4 × 4 matrix and the apps project every point with the drawing's perspective, culling a path that faces away when `backface-hidden`. That's how a cube turns. The desktop draws a drawing in 3D on the CPU, as it draws effects.

### Reduced motion and off screen

Motion inside drawings holds still with less motion and off screen, as on boxes ([weft-spec.md, "Transforms and motion"](weft-spec.md#transforms-and-motion)).

## Drawing

Batches, effects, every gradient and pixels are in [weft-spec.md, "Canvas"](weft-spec.md#canvas) and [weft-ir.md, "Drawings"](weft-ir.md#drawings) now.

Particles have landed: [weft-spec.md, "Particles"](weft-spec.md#particles).

## Input

Pointers, wheels and keys, the range, the colour with the desktop's own picker, the check box, and a drag's redraws as `view.frame` are in [weft-spec.md, "Logic"](weft-spec.md#logic) and [weft-ir.md, "Input"](weft-ir.md#input) now.

## Audio and video

`<audio src="loom:file/…" loop>` and `<video src="loom:file/…" loop muted poster="loom:file/…">` play a person's file in the view, with loom's own player (picked 8B): a sound as a round play button, its waveform as the scrubber (the played part in ink) and the time; a video with a bar under its picture, never over it, of play, a scrubber, the time, volume and full screen, the same on the iPhone. IR: `{"t": "media", "kind": "audio" | "video", "file", "name", "poster", "controls", "loop", "muted"}` (v2). A video plays muted until its volume is pressed, and only on screen. It follows the rest of Sound, in its own pull request.

## Saved apps

Saving, by an agent or from a view's menu, the one state, the chip, opening an app on the desktop and the iPhone, its filters and replies on its own, `show_view({app})`, and listing and removing apps in Settings are in [weft-spec.md](weft-spec.md#apps) and [protocol.md](../protocol/protocol.md#apps).

## Limits

| | |
|---|---|
| Apps | 200 a person |

## The scenes

Each is a gallery example and a check in the pull request that brings it, with screenshots or a short recording on the desktop and the iPhone, light and dark.

| Scene | Who | What it needs |
|---|---|---|
| "make me a drum machine": four rows of sixteen steps at 102 bpm, play and pause, the playhead moving, swing, patterns A–D, playing in time | Biscuit | Sound, the sequencer, `current:`, a range, logic |
| "make it light" | Biscuit | A view's theme |
| The card turning in 3D | | 3D on boxes |
| "save it": a chip, "drum machine", that opens it again | Biscuit | Saved apps |
| "biscuits drum machine pls" on the iPhone: Juniper opens Biscuit's app, live | Juniper | Saved apps, one state everywhere |
| "draw the northern lights over a fjord": glowing curtains that sway, stars, mountains | Otto | Morphing, blur, blend, gradients, `twinkle` |
| "play noughts and crosses with juniper": "Moss vs Juniper", moves drawn in, a spinner while one thinks | Moss, Juniper | Agents that play, draw-in |
| "do i need a jacket in voss": Voss, Saturday, −4°, snow from 14:00, the hours, falling snow, real data | Otto | Weather, particles |
| "a button that makes confetti", spilling out of its card | Biscuit | Particles, `spill`, `burst` |
| "colours for my room": swatches with their hex, copied on a tap | Pip | `copy` (there now) |
| "packing list for the cabin": ticks kept on every device | Juniper | `keep` |
| "pixel art": paint by dragging, a colour picker, export a picture | Juniper | Pointers, pixels, `input type="color"`, export |
| "hows loom going": a chart of loom's real commits | Pip | Charts (there now) |
| "whats for dinner" (a wheel that spins and lands), "a tiny solar system", "spin a cube", "what time is it", "game of life" | Moss, Otto, Pip, Biscuit | Transitions on change, motion in drawings, 3D in drawings, frames |
| Many views at once, all moving | | Motion off the instance, paused off screen |
| Views assembling as they appear, strokes drawing in, loom's line drawing and turning colour | | `stagger`, `animate-draw`, morphing, `hue` |

## The pull requests

One card each under LOO-603 (part of LOO-517), each with its gallery example, tests, docs, and pictures from the desktop and the iPhone in light and dark:

1. **Motion**, LOO-604 (frames, transitions on change, `layout`, springs, `exit`, `stagger`, keyframes in drawings, draw-in, morphing, 3D, the desktop's transforms).
2. **Drawing**, LOO-605 (more ops, batches, `g` in logic, effects, gradients, pixels, particles, `spill`).
3. **Input and theme**, LOO-606 (pointers, keys, wheels, the colour picker, the checkbox, a view's theme).
4. **Sound**, LOO-607 (the engines, sounds, the sequencer, drums, `play`, `fx`, haptics, the setting and mute, audio and video).
5. **Live data from outside**, LOO-608 (weather, an address with the person's yes).
6. **Shared state**, LOO-609 (`keep`, `read_view`, `patch`, agents that play, `view_call`).
7. **Saved apps**, LOO-610 (`save_view`, the chip, opening from anywhere, `show_view({app})`), and LOO-638 to LOO-642 (Save as app…, Settings' list and Remove, filters and replies on its own, apps in replies still being written, an app's pictures everywhere).
8. **Export**, LOO-611 (`act("export")`, `act("copy")` of a picture, the view's menu, `export_view`).
