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
8. [Saved apps](#saved-apps)
9. [Limits](#limits)
10. [The scenes](#the-scenes)
11. [The pull requests](#the-pull-requests)

## How it fits

- **The apps still hold no logic.** A view's script runs on the instance. What has to be smooth or exact runs in the apps as data they play, the way they already play keyframes: transitions, springs, keyframes, particles, a sequencer's clock and its sounds. The apps never run a view's code.
- **Logic can tick at the display's rate** (`requestAnimationFrame`), for what's a simulation rather than an animation: a game's physics, Life. Its drawings go out as deltas that aren't kept ([weft-spec.md, "Logic"](weft-spec.md#logic)).
- **Weft 2** ([weft-ir.md, "The view"](weft-ir.md#the-view)). A view with a new kind of node (`particles`, `media`) is `v: 2` too, as one with `dots`, `rects` or `pixels` is. Everything else here is a new field an older app ignores: it draws the view still, without the motion or the sound.
- **Desktop, iPhone and web alike.** Every area lands in `desktop/src/weft/`, `ios/Loom/Weft/` and `design/weft.js` together, with a gallery example in `design/weft/gallery/` that recreates its scene from the video.

## Motion

Frames from logic (`requestAnimationFrame`, `view.frame`) are in [weft-spec.md, "Logic"](weft-spec.md#logic) and [protocol.md, "Views"](../protocol/protocol.md#views).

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
- **Boxes** turn in 3D on all three apps: the web by CSS, the iPhone with `rotation3DEffect`, the desktop through a transform its renderer applies to everything a box paints.
- **Inside a drawing** groups nest in 3D (as `transform-style: preserve-3d`): each `push` composes a 4 × 4 matrix and the apps project every point with the drawing's perspective, culling a path that faces away when `backface-hidden`. That's how a cube turns. The desktop draws a drawing in 3D on the CPU, as it draws effects.

### Reduced motion and off screen

Everything above holds still when the system asks for less motion: entrances and exits show their end at once, keyframes hold at their first frame, frames from logic still run (the view's state moves) but particles don't. Nothing moves, ticks or plays off screen: the apps stop drawing a view that isn't seen, and the instance runs no frames or timers for it.

## Drawing

Batches, effects, every gradient and pixels are in [weft-spec.md, "Canvas"](weft-spec.md#canvas) and [weft-ir.md, "Drawings"](weft-ir.md#drawings) now.

Particles have landed: [weft-spec.md, "Particles"](weft-spec.md#particles).

## Input

Pointers, wheels and keys, the range, the colour and the check box have landed: [weft-spec.md, "Logic"](weft-spec.md#logic) and [weft-ir.md, "Input"](weft-ir.md#input). What's left:

- **The desktop's colour picker**: a popover above the input, with a shade area, a hue bar, loom's twelve colours and a `#rrggbb` field with an eyedropper (option B2 of its renders, LOO-634). Until then it takes the `#rrggbb` typed, beside a swatch of it.
- **Drag redraws through frames** (LOO-621): a view with logic sends what a drag's moves draw as `view.frame` deltas, not kept, as it sends what frames and timers draw, rather than as a `view.changed` each.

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
- **`update_view`** gains `patch`: fields to set in `state`, the rest kept (`{"patch": {"swing": 0.2}}`). Its `theme` has landed.

### Agents that play

- **`agents="Juniper"`** on a `<view>` names other agents of the person's that may act on it, besides its own.
- **The view wakes an agent** with `act("agent", value, "Juniper")`: Juniper is woken with a quiet turn, as a watch wakes an agent, in the view's chat when it's in it, otherwise in its own newest, its prompt the view's id, its title, its state and `value`; its reply is kept only if it writes words.
- **An agent moves** with `view_call` (`id`, `fn`, `args`): the instance calls the script's exported function `fn` with `args` and, last, `{agent: "Juniper"}`, and answers with what it returned and the state after. A view that doesn't name the agent, or a function that isn't exported, is refused.
- So noughts and crosses between Moss and Juniper is one view in Moss's reply: Moss's script keeps the board and whose turn it is, wakes whoever's turn it is with `act("agent", …)`, and each plays with `view_call(…, "play", [cell])`; the view draws "Juniper is thinking" with a spinner while it waits.

## Saved apps

Saving, the one state, the chip, opening an app on the desktop and the iPhone, and `show_view({app})` are in [weft-spec.md](weft-spec.md#apps) and [protocol.md](../protocol/protocol.md#apps). What's left:

- **The person removes an app** in Settings › Agents › Skills, beside saved components (renders first), as an agent does with `remove_app`.

## Limits

| | |
|---|---|
| Sounds | 32 a view, 32 voices at once; a sample 10 MB and 60 s; 8 tracks of 64 steps a sequencer, 4 sequencers |
| Weather | every 10 minutes at least |
| An address | every minute at least, 1 MB, 5 s |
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
7. **Saved apps**, LOO-610 (`save_view`, the chip, opening from anywhere, `show_view({app})`).
8. **Export**, LOO-611 (`act("export")`, `act("copy")` of a picture, the view's menu, `export_view`).
