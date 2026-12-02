# Weft for real apps (0.6.2)

What Weft gains in 0.6.2 so agents can make real mini-apps in the chat: motion at the display's rate, sound, pointer and key input, faster drawing with effects, live data from outside, state that two agents share, a theme of its own, saving a view as an app, and export. It's the plan the area pull requests build to, under LOO-517 ([PLAN.md, "Weft for real apps"](../PLAN.md#weft-for-real-apps-062)). As each area lands, its part moves into [weft-spec.md](weft-spec.md), [weft-ir.md](weft-ir.md), [weft-reference.md](weft-reference.md) and [protocol.md](../protocol/protocol.md), and leaves this file; once all have, this file goes.

The launch video's scenes are the acceptance tests: the video may show nothing loom can't do ([The scenes](#the-scenes)).

Contents:

1. [How it fits](#how-it-fits)
2. [Motion](#motion)
3. [Drawing](#drawing)
4. [Input](#input)
5. [Sound](#sound)
6. [Live data from outside](#live-data-from-outside)
7. [Shared state and agents that play](#shared-state-and-agents-that-play)
8. [A view's theme](#a-views-theme)
9. [Saved apps](#saved-apps)
10. [Export](#export)
11. [Limits](#limits)
12. [The scenes](#the-scenes)
13. [The pull requests](#the-pull-requests)

## How it fits

- **The apps still hold no logic.** A view's script runs on the instance. What has to be smooth or exact runs in the apps as data they play, the way they already play keyframes: transitions, springs, keyframes, particles, a sequencer's clock and its sounds. The apps never run a view's code.
- **Logic can tick at the display's rate** (`requestAnimationFrame`), for what's a simulation rather than an animation: a game's physics, Life. Its drawings go out as deltas that aren't kept ([Frames](#frames)).
- **Weft 2.** A view that uses a new kind of node (`particles`, `media`) or a new op (`pixels`, `dots`, `rects`) is `v: 2`; an app says `weft: 2` in `hello` once it draws them, and an older app gets the view's picture, as now. Everything else here is a new field an older app ignores: it draws the view still, without the motion or the sound.
- **Desktop, iPhone and web alike.** Every area lands in `desktop/src/weft/`, `ios/Loom/Weft/` and `design/weft.js` together, with a gallery example in `design/weft/gallery/` that recreates its scene from the video.

## Motion

### Frames

- **`requestAnimationFrame(fn)`** in a view's script calls `fn(t)` before the next drawing, `t` in ms since the view's Worker started, and `cancelAnimationFrame(id)` stops it. Frames run only while someone has the view on screen, at most 60 a second, and the next waits until the instance has taken the last drawing, so a slow view runs slower rather than queueing. Each frame has the 100 ms an event has.
- **What frames and timers draw goes out as `view.frame`**, a delta, not an event: `{message, view, rev, tree | ops, state?}` as `view.changed` has them, sent to the sessions watching the view, at most 60 a second to a session on the same machine (the desktop's own instance) and 30 to others, the newest always. The core hands it to the app without keeping it. The message keeps the view as it is at most once a second, and `view.changed` (an event) goes out at most once a second with the newest, so a device that was away catches up and a ticking view stores one event a second, not one a tick (LOO-538).
- **A drawing only part of which changed** goes as `ops` once it's bigger than 8 KB, as now, plus a new op, `{"op": "draw", "id", "ops"}`, a drawing's ops only, so a canvas redrawn each frame doesn't send its tree.
- What the person does (a press, a field) still goes out as `view.changed` at once.

### Transitions on every change

- **`tr` eases every change of a node's style**, from logic, `update_view` or data, not only hover: `transition`, `transition-colors|opacity|transform|all`, `duration-…`, `ease-…`, `delay-…`. `transition-all` also eases size.
- **`layout`** (a class): when the node's place or size changes between two drawings, it moves there over its `tr` (300 ms, loom's spring, without one), as FLIP does on the web. IR: `tr.props` has `"layout"`.
- **Springs and curves.** `ease-spring` is loom's spring; `ease-[spring(170,26)]` is a spring of that stiffness and damping (mass 1), which runs until it settles (2 s at most) whatever `duration` says; `ease-[cubic-bezier(.2,.8,.2,1)]` is that curve. IR easings: `linear`, `in`, `out`, `in-out`, `spring`, `{"spring": [k, c]}`, `{"bezier": [x1, y1, x2, y2]}`.

### Entering and leaving

- **`enter`** gains `rotate`, `blur` and `delay`: `animate-in fade-in zoom-in-95 slide-in-from-bottom-2 spin-in-12 blur-in delay-150`.
- **`stagger-N`** on a box delays each child's entrance N ms after the one before it (the instance adds it to each child's `enter.delay`), so a view assembles piece by piece.
- **`exit`**: `animate-out fade-out zoom-out-95 slide-out-to-top-2 spin-out-12`. When a node leaves the tree, the app keeps drawing it where it last was, over the rest, easing to its exit, then drops it. IR: `exit`, as `enter`.

### Keyframes

- Keyframes animate, besides `opacity`, `scale`, `rotate`, `translate`, the colours and the size: `rx` and `ry` (3D turns, degrees), `blur`, `hue` (turns every colour the node paints by degrees), the paints `bg`, `fill` and `stroke` as gradients too (stop by stop, when the two have as many stops), and in drawings `d` (a path's shape: [morphing](#morphing)) and `draw` (how much of a stroke is drawn, 0 to 1).
- New built-in animations: `animate-draw` (a stroke draws itself in once, 800 ms), `animate-pop` (springs in from small), `animate-float` (rises and sinks, slowly), `animate-wiggle`, `animate-shake`, `animate-twinkle` (a star's flicker) and `animate-spin-slow`. `animate-[name_3s_ease-in-out_infinite]` and `style="animation: …"` play a view's own, with `animation-delay` and `animation-direction`.

### Motion inside drawings

- **An svg part or a canvas group can move.** An svg element with an animation, an entrance, a 3D turn or a transition is drawn as a group, and its `push` op carries `anim`, `enter`, `tr` and `tf`, with `origin`, the point it turns and scales about, in the drawing's space: its own box's middle unless `origin-…` says otherwise (as CSS's `transform-box: fill-box`). Keyframes that change a path (`d`, `draw`, `fill`, `stroke`, `hue`, `alpha`) change every path in the group.
- **Canvas** gains `{"op": "group", "ops": [...], "anim", "enter", "origin", "tf", "blur", "blend", "alpha", "shadow"}`, which the instance flattens into `push`, its ops and `pop`.
- **Stroke draw-in.** `draw` (0 to 1) on a path op draws that much of its length, from its start; `animate-draw` takes it from 0 to 1. The apps measure a path's length as they flatten it.
- **Morphing.** Keyframes may give an svg path's `d`. The instance turns each into the same commands (all cubics, each subpath split into as many pieces as the longest needs), so the apps only blend numbers; two paths with different numbers of subpaths are refused, with the line.

### 3D

- `rotate-x-N`, `rotate-y-N` (and negative, and `[12deg]`), `translate-z-N`, `perspective-dramatic|near|normal|midrange|distant|[800px]` (100, 300, 500, 800 and 1200 px), `backface-hidden`. A `perspective-…` on a box applies to its children that turn in 3D, as CSS's does. IR: `tf` gains `rx`, `ry` (degrees), `tz` (pixels) and `persp` (pixels, 0 for none), and `backface: false`.
- **Boxes** turn in 3D on all three apps: the web by CSS, the iPhone with `rotation3DEffect`, the desktop through a transform its renderer applies to everything a box paints (below).
- **Inside a drawing** groups nest in 3D (as `transform-style: preserve-3d`): each `push` composes a 4 × 4 matrix and the apps project every point with the drawing's perspective, culling a path that faces away when `backface-hidden`. That's how a cube turns.
- **The desktop.** GPUI turns, scales and skews only what a view paints itself today. The vendored GPUI gains a transform on every primitive (quads, shadows, paths, text and images), a 3 × 3 projective matrix, pushed for what a box paints and its children, as the loom patch already does for images ([desktop/vendor/README.md](../desktop/vendor/README.md)). Presses land where the box was before it turned.

### Reduced motion and off screen

Everything above holds still when the system asks for less motion: entrances and exits show their end at once, keyframes hold at their first frame, frames from logic still run (the view's state moves) but particles don't. Nothing moves, ticks or plays off screen: the apps stop drawing a view that isn't seen, and the instance runs no frames or timers for it.

## Drawing

### More, faster

- A drawing has up to **20,000 ops**, and the batch ops make many shapes one op each: `{"op": "dots", "xyr": [x, y, r, …], "fill" | "fills": [colours]}` and `{"op": "rects", "xywh": [x, y, w, h, …], "r", "fill" | "fills"}`, 50,000 shapes a view in all.
- **In logic, a canvas can draw by calls**: `<canvas viewBox="0 0 320 200" draw={(g) => { g.fill("accent"); g.circle(40, 40, 12) }} />`, where `g` has `rect`, `circle`, `ellipse`, `line`, `path`, `poly`, `text`, `image`, `pixels`, `dots`, `rects`, `fill`, `stroke`, `width`, `alpha`, `blur`, `shadow`, `blend`, `save`, `restore`, `translate`, `rotate`, `scale` and `group(opts, fn)`. The Worker turns the calls into the same commands.

### Effects

- On any op and group: `blur` (in the drawing's units), `shadow` (`{x, y, blur, color}`; a glow is a shadow with no offset), `blend` (`normal`, `multiply`, `screen`, `overlay`, `darken`, `lighten`, `plus`, `difference`) and `alpha`. On a group they apply to the group as one layer.
- **Gradients everywhere**: linear and radial with any number of stops, and conic (`{"conic": [cx, cy, angle], "stops": …}`), in drawings and as a box's paint, on all three apps. Classes: `bg-[conic-gradient(…)]`, `bg-radial` with `from-`/`via-`/`to-`.
- Boxes: `glow-…` (`glow-accent`, `glow-[0_0_24px_var(--pink)]`) is a shadow with no offset; `blur-…` and `backdrop-blur-…` as before.
- **The desktop** draws a drawing that uses blur, blend, a shadow, more than two stops, a radial or conic gradient, pixels or 3D on the CPU (tiny-skia) into a picture it paints, at the screen's scale, and the rest with GPUI's paths as now.

### Pixels

- `{"op": "pixels", "x", "y", "w", "h", "cols", "rows", "palette": [colours], "cells": "0012…"}`: a grid of `cols` × `rows` cells over the box `x, y, w, h`, each cell a character of `cells` (`0`–`9`, `a`–`z`, `A`–`Z`, `-`, `_`: up to 64 colours of `palette`; `.` is clear), or `"rgba"`: the cells as RGBA bytes in base64. Drawn sharp, cell by cell, unless `"smooth": true`. 256 × 256 cells at most an op, 262,144 a view.
- In a canvas command it's the same; in logic, `g.pixels(x, y, w, h, cols, rows, palette, cells)`.

### Particles

- **`<particles>`** is a box that emits particles the app moves itself, at the display's rate: confetti, snow, sparks, bubbles.

```html
<particles class="absolute inset-0" name="pop" spill="200" burst={state.bursts}
  emit={{"count": 140, "x": 0.5, "y": 0.62, "angle": [-160, -20], "speed": [380, 900],
         "gravity": 1100, "drag": 0.5, "spin": [-720, 720], "life": [1.4, 2.4], "size": [6, 11],
         "shape": ["rect", "circle"], "colors": ["pink", "sky", "gold", "mint", "lavender"], "fade": 0.3}} />
```

- `emit`: `count` (how many a burst throws), `rate` (how many a second it throws while it's on screen, for snow), `x`, `y` (where, as fractions of its box, a number or `[from, to]`), `angle` (degrees, 0 to the right, -90 up), `speed` (pixels a second), `gravity`, `wind` (pixels a second², down and across), `drag` (0 to 1, of speed lost a second), `wobble` (pixels it sways), `spin` (degrees a second), `life` (seconds), `size` (pixels), `shape` (`rect`, `circle`, `triangle`, `line`, `star`), `colors` (tokens or colours), `fade` (the end of its life, as a fraction, over which it fades), `shrink` (true to shrink as it fades). Each `[from, to]` is picked at random for each particle.
- **A burst** comes when `burst` changes (from logic), or when the person presses a node with `burst="pop"`, at once in the app, without the instance.
- **`spill`** lets it draw up to that many pixels past its box, at most 240, so confetti flies out of its card; the chat's own edges still cut it.
- IR: `{"t": "particles", "emit", "burst", "spill", "name"}` (v2), and a press's local effects as `fx: {"burst": "n12"}` on the pressed node (below).

## Input

### Pointers, wheels and keys

- **Handlers on any element** in a view with logic: `onPointerDown`, `onPointerMove` (while it's pressed: a drag), `onPointerUp`, `onHover` (the pointer moving over it, not pressed; null when it leaves), `onWheel`, `onKeyDown` and `onKeyUp`.
- A pointer's value is `{x, y, id, kind, buttons, shift, alt, ctrl, meta}`: `x` and `y` in the element's own pixels from its top left, or in a `canvas`'s or an `svg`'s `viewBox` space; `id` tells fingers apart (multi-touch on the iPhone), `kind` is `mouse`, `touch` or `pen`. A wheel's is `{x, y, dx, dy, …}`; a key's `{key, code, shift, alt, ctrl, meta, repeat}`, as the web names them.
- **A drag keeps its pointer**: once a press lands on an element with `onPointerMove`, its moves go to it until it lets go, and the chat doesn't scroll under a finger that started there.
- **Keys** go to a view once the person has pressed inside it, until they press elsewhere or press Escape: to the element pressed last with a key handler, or its nearest one above. The app keeps its own shortcuts (Ctrl or ⌘ with a key) and typing in a field.
- Moves, hovers and wheels are sent at most once a frame, 60 a second, the newest kept and the rest dropped; the other events count against 30 a second as now.
- IR: `ptr` on a node, `{"down", "move", "up", "hover", "wheel"}`, each a handler; `keys`, `{"down", "up"}`.

### Controls

- `input type="range"` is the app's slider on all three, with `onInput` as it slides.
- `input type="color"` is a colour picker: the iPhone's own (`ColorPicker`), the browser's on the web, and on the desktop a popover of loom's colours and Tailwind's with a field for any `#rrggbb` (renders first). Its value is `#rrggbb`.
- `input type="checkbox"` draws on the desktop (LOO-572).

## Sound

### Sounds and the sequencer

```html
<sound name="kick" src="drum:kick" />
<sound name="blip" synth={{"wave": "square", "freq": 660, "attack": 0.004, "decay": 0.12, "sustain": 0, "release": 0.05}} />
<sound name="pad" src="loom:file/9c1e…" volume="0.6" />
<sequencer name="beat" bpm={102} swing={state.swing} steps={16} playing={state.playing} volume={0.9}
  tracks={[{"sound": "kick", "steps": [1,0,1,0, 0,0,0,0, 1,0,1,0, 0,0,0,0]}, …]} />
```

- **`<sound>`** names a sound: `src` is one of loom's drums (`drum:kick`, `snare`, `hat`, `openhat`, `clap`, `rim`, `tom`, `cowbell`, `shaker`, `crash`), or a person's file (`loom:file/…`, a WAV, MP3, OGG, FLAC or M4A, 10 MB and 60 s at most); or `synth`, a voice the app makes: `wave` (`sine`, `square`, `saw`, `triangle`, `noise`), `freq` (Hz) or `note` (`"A4"`), `attack`, `decay`, `sustain`, `release` (seconds, sustain a level), `glide` (to `to` Hz over the note), `filter` (`{"type": "lowpass|highpass|bandpass", "freq", "q"}`), `volume`. Loom's drums are WAVs made once by `scripts/weft_drums.calx` and carried by every app, so they sound the same everywhere.
- **`<sequencer>`** plays sounds in time, in the app, against its audio clock, to the sample: `bpm`, `steps` (per bar, 16 unless it says), `swing` (0 to 0.5: every second step late by that much of a step), `playing`, `volume`, `loop` (true), and `tracks`, each `{sound, steps, volume?, pitch?}` (each step 0 to 1, how hard). A change to it (a step toggled, the tempo) takes effect from the next step; `playing` starting it starts the bar.
- **The playhead.** A node with `step="beat 3"` has the variant `current:` while the sequencer `beat` plays step 3, so a column lights as it plays: `class="bg-raised-2 current:bg-active current:scale-110"`. The app works it out from its audio clock, so the light and the sound land together.
- **In logic**, `play("blip", {volume, pitch, at})` plays a sound once on the devices that have the view on screen (`at`: ms from now), and `stop("blip")`. A press can play one at once, in the app: `<button sound="kick">` (IR `fx.sound`).
- IR: the view's `sounds` (`{name: {src | file | synth, volume}}`) and `seqs` (`{name: {bpm, steps, swing, playing, volume, loop, tracks}}`), a node's `step` (`["beat", 3]`) and `fx` (`{"sound", "burst", "haptic"}`). `play` and `stop` reach the apps as `view.sound` deltas (`{message, view, sound, op: "play" | "stop", volume?, pitch?, at?}`).

### When it plays

- **Only after the person's press** in that view, on that device: until then, a sequencer keeps its clock and lights its playhead silently, and `play` does nothing.
- **It stops** when the view is off screen, the app is hidden or in the background (the iPhone's), the person mutes it, or the person turns sound in views off.
- **The person's say.** Settings › Sounds has **Views can play sound** (on). A view that's playing shows a small speaker the person can press to mute it, drawn by the app outside the view's box (renders first). The app's own volume applies.
- **The iPhone** plays through an `ambient` audio session, so the silent switch silences it and it mixes with other audio. `haptic="light|medium|heavy|soft|rigid|select|success|warning|error"` on a pressable node taps on the iPhone as it's pressed (`fx.haptic`); the others ignore it.

### Audio and video

`<audio src="loom:file/…" controls loop>` and `<video src="loom:file/…" controls loop muted poster="loom:file/…">` play a person's file in the view, with the app's own controls (renders first). IR: `{"t": "media", "kind": "audio" | "video", "file", "name", "poster", "controls", "loop", "muted"}` (v2). A video plays muted until pressed, and only on screen.

## Live data from outside

A view still has no network. The instance fetches for it, on its declared terms.

- **Weather.** `<data name="wx" source="weather" place="Voss" />` (or `lat` and `lon`) is the forecast where it says, hour by hour for two days, from MET Norway's Locationforecast, the place found by its name with Open-Meteo's geocoding: each row `{time, day, hour, temp, feels, precip, snow, wind, gust, cloud, symbol, icon, now}` (`icon` a Lucide name, `now` true on the hour that's now), and `data.wx_place` names the place found and `data.wx_credit` who to credit ("MET Norway"), which the guide asks a view to show, small. Read again every 30 minutes while someone has the view on screen, or as `every` says (10 minutes at least), each place's forecast fetched once for every view that shows it, with loom's own User-Agent. It needs no yes: it says nothing about the person but a place.
- **An address.** `<data name="rates" url="https://api.example.com/rates.json" pick="items" every="5m" />` reads JSON (or CSV) from an https address on a public host, 1 MB at most, through the instance's fetch with no cookies or secrets, `pick` the path to its list of rows. The first time a view of an agent's asks for a host, the view draws without it and the app shows, under it, the host and how often, with **Allow** and **Not now** (renders first); the yes is kept for that agent and host. Read again every `every` (a minute at least) while someone has the view on screen.
- **From an agent.** `update_view` with `data` stays the way an agent or a routine feeds a view.
- A source that fails keeps the rows it had, and the view's `data_errors` says why for the agent (`read_view`).
- IR: `bind` gains `source`, `place`, `lat`, `lon`, `url`, `pick`, `every`; `data` as before.

## Shared state and agents that play

### State without a script

- **`keep`** on a `<view>` without logic keeps its fields: each `input`, `select`, `toggle` and checkbox with a `name` keeps what the person sets as the view's `state`, on the instance, and every device of theirs shows it. `<view title="Packing" keep>`, then `<label><input type="checkbox" name="Wool socks" /> Wool socks</label>`. The app sends `view.keep` (`message`, `view`, `name`, `value`); the instance answers with `view.changed`, the field's `value` from `state`.

### Agents read and change a view

- **`read_view`** (an agent tool: `id`) gives a view's title, `state`, its data's names and sizes, `data_errors`, its log, `stopped` and `rev`, so an agent can see what the person did.
- **`update_view`** gains `patch`: fields to set in `state`, the rest kept (`{"patch": {"swing": 0.2}}`), and `theme`.

### Agents that play

- **`agents="Juniper"`** on a `<view>` names other agents of the person's that may act on it, besides its own.
- **The view wakes an agent** with `act("agent", value, "Juniper")`: Juniper is woken with a quiet turn, as a watch wakes an agent, in the view's chat when it's in it, otherwise in its own newest, its prompt the view's id, its title, its state and `value`; its reply is kept only if it writes words.
- **An agent moves** with `view_call` (`id`, `fn`, `args`): the instance calls the script's exported function `fn` with `args` and, last, `{agent: "Juniper"}`, and answers with what it returned and the state after. A view that doesn't name the agent, or a function that isn't exported, is refused.
- So noughts and crosses between Moss and Juniper is one view in Moss's reply: Moss's script keeps the board and whose turn it is, wakes whoever's turn it is with `act("agent", …)`, and each plays with `view_call(…, "play", [cell])`; the view draws "Juniper is thinking" with a spinner while it waits.

## A view's theme

`<view theme="light">` (or `dark`) draws the view in that theme whatever the app's, its tokens and `dark:` and `light:` taking that theme's; `auto`, the default, follows the app. `update_view({id, theme})` changes it, which is how "make it light" works. IR: the view's `scheme` (`light` or `dark`, none to follow).

## Saved apps

- **`save_view`** (an agent tool: `id`, `name`, `icon`?) keeps a view as one of the person's apps: its source, its state and its bindings, by `name` ("drum machine"), with a Lucide `icon`. The view it was saved from becomes that app, open in its reply.
- **An app has one state**, wherever it's open: in the reply it was saved in, in another agent's reply, on the person's other devices, and in its own window. A change in one shows in all.
- **The chip.** The agent's reply that saved it shows the app as a chip, its icon and name, which opens it (renders first). `{"kind": "app", "app": {"id", "name", "icon", "agent"}}` is the block.
- **Opening it from anywhere**: the desktop's Ctrl+K lists the person's apps, and an app opens in a panel beside the chat; the iPhone opens one in a sheet, from its search and the chip (renders first).
- **Other agents** open one with `show_view({app: "drum machine"})`, which shows it live in their reply, with its state; `list_apps` gives each app's name, icon, title and who made it. `remove_app` takes one away, and the person can too, in Settings › Agents › Skills, beside saved components.
- IR: a view open from an app has `app: {"id", "name", "icon"}`; its `state` is the app's.
- Protocol: `app.list`, `app.open` (a Worker keyed by the app, not a message), `app.remove`, and `app.changed` (an event) for its state, as `view.changed` is for a view's.

## Export

- **`act("export", {node?, name?, format?})`** from a press, in a view that declares `export`, draws the node (a canvas, say) or the whole view as a PNG (`format` `png`, the default, or `pdf`), keeps it as the person's file named `name`, and resolves with `{file, name, width, height}`, so the view can show it, and the person finds it in their files. A drawing of pixels alone is made exactly, a pixel a cell times `scale` (8); anything else is drawn by Weft's web renderer in the instance's browser, as a view's pictures are.
- **`act("copy", {node?})`** from a press puts that picture on the clipboard of the device that pressed it (`view.copy` to that session with the file), as `copy` puts words.
- **The person** has **Copy as picture** and **Save as picture…** in each view's menu, and **Save as app…** (renders first), and an agent has `export_view` (LOO-535): PNG, PDF or HTML, in light or dark.

## Limits

| | |
|---|---|
| Frames from logic | 60 a second to the same machine, 30 to others, 100 ms each |
| A drawing | 20,000 ops; 50,000 shapes in batches a view |
| Pixels | 256 × 256 cells an op, 262,144 a view |
| Particles | 2,000 alive a view, `spill` 240 px |
| Sounds | 32 a view, 32 voices at once; a sample 10 MB and 60 s; 8 tracks of 64 steps a sequencer, 4 sequencers |
| Pointer moves | 60 a second, a frame each |
| Weather | every 10 minutes at least |
| An address | every minute at least, 1 MB, 5 s |
| Apps | 200 a person |
| An export | 4,096 px a side |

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
7. **Saved apps**, LOO-610 (`save_view`, the chip, opening from anywhere, `show_view({app})`).
8. **Export**, LOO-611 (`act("export")`, `act("copy")` of a picture, the view's menu, `export_view`).
