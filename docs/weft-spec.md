# Weft

Weft is loom's own UI language. An agent writes a view in it, and the apps draw that view natively in the chat: GPUI on the desktop, SwiftUI on the iPhone, and the DOM on loom.rip and in exports. No web view. It replaces inline HTML pages for nearly everything an agent shows in a reply; an HTML page stays as a rare escape hatch ([The escape hatch](#the-escape-hatch)).

This is the whole language and how it travels. [docs/weft.md, "Weft"](weft.md#weft) has the decisions and the phases; [docs/weft-guide.md](weft-guide.md) is what agents are taught. What 0.7.0 adds (motion, sound, input, effects, outside data, shared state, saved apps, export) is planned in [docs/weft-apps.md](weft-apps.md) and moves here as it lands.

Contents:

1. [What a view is](#what-a-view-is)
2. [Syntax](#syntax)
3. [Elements](#elements)
4. [Classes and styles](#classes-and-styles)
5. [Layout](#layout)
6. [Text](#text)
7. [Drawing: SVG and canvas](#drawing-svg-and-canvas)
8. [Charts](#charts)
9. [Interaction without logic](#interaction-without-logic)
10. [Logic](#logic)
11. [Actions](#actions)
12. [Live data](#live-data)
13. [Data from outside](#data-from-outside)
14. [State without a script](#state-without-a-script)
15. [Agents that play](#agents-that-play)
16. [Components and templates](#components-and-templates)
17. [The escape hatch](#the-escape-hatch)
18. [Export](#export)
19. [Security](#security)
20. [The protocol](#the-protocol)
21. [The tree the apps draw](#the-tree-the-apps-draw)
22. [Teaching agents](#teaching-agents)
23. [The component shop](#the-component-shop)
24. [Limits](#limits)
25. [Examples](#examples)

## What a view is

- **A view is one piece of UI in a reply**: a card of numbers, a chart, a table, a form, a dashboard, a game. The agent writes it as markup that reads like HTML or JSX with Tailwind classes, which agents already know. It isn't HTML: it's parsed into a tree, checked, and drawn by each app with its own widgets.
- **The instance owns it.** The agent gives the source to `show_view`. The instance parses it, checks it, expands its components, works out its charts and resolves its classes into plain styles, and keeps the result in the reply as a `view` block. The apps get that resolved tree and only draw it. A view the instance refused never reaches an app, and the agent is told why, with the line and what to write instead.
- **Only agents make and change views.** The person uses them (presses buttons, picks tabs, fills fields) but can't edit them. An agent changes a view it made by its id, in a later turn too.
- **It looks like loom.** Colours, fonts, radii and spacing default to loom's tokens, in light and dark. A view sits across the column, inside the reply or beside a paragraph ([Where things go in a reply](agents-that-do-things.md#where-things-go-in-a-reply)). Any colour is allowed, but tokens follow the theme and plain colours don't.
- **In desktop replies and on loom.rip**, a plain chart, table or report sits between the words without a frame. An unframed, full-width live view, form or set of controls gets one rounded background in the agent's colour. Hover tips alone don't count as controls. A view with its own surface, theme, fixed or fitted width keeps it. The reply background doesn't travel with a saved app or export.
- **It can be live.** A view can carry TypeScript that runs sandboxed on the instance, bind to the person's shared tables so it changes without waking the agent, and call a few actions the person can see.

Prior art it learns from: React Native and Lynx (markup and flexbox drawn natively, logic off the drawing thread), Tailwind (the class vocabulary), SwiftUI (stacks and modifiers). It avoids the fixed component lists of Slack's Block Kit and Adaptive Cards: Weft has boxes, text, drawing and layout, so anything can be built, and templates on top for the common things.

## Syntax

A view is one `<view>` element:

```html
<view title="Build health">
  <col class="gap-2 p-4 rounded-card bg-raised">
    <text class="text-sm text-ink-3">Passing on main</text>
    <text class="text-3xl font-semibold tabular-nums">97.4%</text>
  </col>
</view>
```

- **Elements** are written as in HTML or JSX: `<name attr="value">children</name>`, or `<name attr="value" />`. Lowercase names are Weft's own elements ([Elements](#elements)); a name that starts with a capital is a component ([Components](#components-and-templates)). HTML's empty elements (`img`, `br`, `hr`, `input`) may be left open, as `<br>`.
- **Attributes** are `name="text"`, `name='text'`, a bare `name` (true), or `name={…}`, which holds JSON: a number, true or false, a list or an object, as `data={[3, 5, 8]}`. A list or an object written as JavaScript, with bare keys, single quotes and trailing commas, is read as that JSON, since agents often write one so (LOO-668). A template's list or object given in quotes, as `items="[{title: 'Lint'}]"`, is read the same way (LOO-674); other words in quotes stay words. In a view with logic, `{…}` holds a TypeScript expression instead ([Logic](#logic)). Both `class` and `className` are taken, and `style="…"` takes CSS ([Styles in CSS](#styles-in-css)).
- **Text** is what it says, with runs of spaces and line breaks collapsed into one space, as in HTML, except in `pre` and `code` blocks. `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&nbsp;` and `&#…;` are entities. `<!-- … -->` is a comment.
- **`<view>`'s attributes:** `title` (what the view is called in the steps, in exports and to a screen reader; the first heading in it otherwise), `id` (the agent's own name for it, which it changes it by; the instance makes one otherwise), `width` (`fill`, the default, as wide as its place; `fit`, as wide as what's in it, up to its place; or a number of pixels, at most its place), `actions` (the [actions](#actions) it may call), `theme` (`light` or `dark` draws it in that theme whatever the app's, its tokens and `dark:` and `light:` taking that theme's; `auto`, the default, follows the app; `update_view` with `theme` changes it, as "make it light" asks), `version` (the Weft version it's written for, `1`, the default).
- **Mistakes are told plainly**, with the line and column, and the fix where there's one: `line 4: "text-grey" isn't a class. Did you mean "text-ink-3"?`, `line 9: <tr> goes in a <table>`, `line 2: "onclick" needs logic; for a button that answers, use action="reply"`. Unknown attributes, classes and elements are mistakes, never quietly dropped, so the agent learns what the language is. What each element takes is listed once, in [weft-reference.md](weft-reference.md#attributes), which the source checker reads.

## Elements

Each element maps to one native widget or to a box with a style. HTML's names work, so plain HTML mostly renders as it is.

### Layout

| Element | What it is |
|---|---|
| `view` | The root. One per view |
| `box`, `div` | A box. Block by default: its children go top to bottom, each as wide as it. `flex`, `grid` and the rest change that |
| `row` | A box laid out in a row (`flex flex-row items-center`) |
| `col` | A box laid out in a column (`flex flex-col`) |
| `grid` | A box laid out as a grid (`grid`); `cols="3"` or `cols="200px 1fr"` is its columns |
| `stack` | Its children over each other, the first at the back, each as big as the stack unless it says otherwise |
| `spacer` | Takes the space left in a row or column (`flex-1`) |
| `scroll` | A box that scrolls when what's in it is bigger: down (`dir="y"`, the default) or across (`dir="x"`). It needs a height (or a width) to scroll in |
| `section`, `header`, `footer`, `article`, `aside`, `nav`, `main`, `figure`, `figcaption` | Boxes, as `div`, kept for what they mean to a screen reader |
| `divider`, `hr` | A line across (or down, in a row) in `line` |

### Text

| Element | What it is |
|---|---|
| `text`, `span` | Text. Inline inside other text |
| `p` | A paragraph |
| `h1`…`h6` | Headings: 26, 22, 18, 16, 14 and 14 px, semibold |
| `strong`, `b`, `em`, `i`, `u`, `s`, `del`, `mark`, `small`, `sub`, `sup`, `code`, `kbd` | Inline styles, as in HTML |
| `a` | A link: `href`, an `https` address. It opens in the person's browser when clicked, with its address shown under the pointer first ([Security](#security)) |
| `br` | A line break |
| `pre` | Preformatted text, in mono, its spaces kept |
| `code` | Inline code, or a code block in `pre`, with `lang` for highlighting as the chat highlights |
| `blockquote` | A quote, with the chat's bar beside it |
| `md` | Markdown, drawn as the chat draws a reply's: `<md>**Done.** 3 of 4 passed.</md>` |
| `ul`, `ol`, `li` | Lists |

### Media and small pieces

| Element | What it is |
|---|---|
| `img` | A picture: `src` is an `https` address, which the instance fetches when the view is shown, or when a view with logic first draws it; a path in the agent's folder or the shared folder (`pictures/avatar.jpg`, an absolute path in one, or a reply's link to the agent's own file, `loom:file/<agent>/<path>`), which it reads then (a PNG, JPEG, GIF or WebP, 10 MB at most, made at most 1600 pixels a side; never a path on another computer, such as `\\host\share\a.png`); a `data:` URI (a PNG, JPEG, GIF or WebP in base64, 150 KB at most); or a loom file (`loom:file/<sha256>`), one of the person's files. Each is kept as the person's file, so every app draws it by its file. One that can't be had is drawn as a grey box with a picture icon, its `alt` under it when the box is 64 px or more both ways; `show_view` and `update_view` tell the agent of one they read themselves that can't be, and `preview_view`'s lint says which didn't load and why. `alt`, `fit` (`cover`, `contain`, `fill`), and a size from its classes or its own |
| `icon` | One of loom's icons by name, Lucide's names (`icon name="check"`), drawn as the apps draw theirs: Lucide's on the desktop and loom.rip, the system's symbol for the same on the iPhone. Sized by `size` or its text size, coloured by its text colour |
| `badge` | A small pill of text: `tone` is `neutral`, `ok`, `bad`, `warn`, `accent` or a colour |
| `avatar` | A round picture (`src`), or initials (`name`) on a thread colour picked from the name, as loom's badges are |
| `progress` | A bar: `value` from 0 to 1 (or 0 to `max`), `tone` |
| `ring` | A ring that fills: `value` from 0 to 1, `size` (or `w-` and `h-` classes, which win), `tone`, with its children in its middle, which the lint checks fit inside its stroke |
| `audio` | A person's sound file, with loom's player: a play button, its waveform and the time ([Audio and video](#audio-and-video)) |
| `video` | A person's video, its picture with loom's bar under it ([Audio and video](#audio-and-video)) |
| `kbd` | A key, as the app draws its shortcuts |
| `skeleton` | A shimmering placeholder, for what's still coming |

### Tables

`table`, `caption`, `thead`, `tbody`, `tfoot`, `tr`, `th`, `td`, with `colspan`, `rowspan` and `align`. A table is laid out by its columns as HTML lays one out: each column as wide as its widest cell, up to the space there is, then wrapping between words. No column is narrower than its longest word, and a table whose columns don't fit across scrolls sideways, as a reply's table does. `table data="name" columns="…"` fills it from data instead ([Live data](#live-data)), and can be changed in place ([Tables the person changes](#tables-the-person-changes)). `sticky` keeps its head in view in a `scroll`.

### Controls

| Element | What it is |
|---|---|
| `button` | A button: `variant` is `primary` (filled), `secondary` (the default, outlined), `ghost` or `danger`; `action` and `value` say what it does ([Actions](#actions)); `onClick` in a view with logic; `disabled` |
| `input` | A field: `type` is `text`, `number`, `range`, `checkbox`, `date`, `time`, `datetime-local`, `month`, `color`, `search`, `email`, `tel`, `url` or `file` ([Files](#files)); `name`, `value`, `placeholder`, `min`, `max`, `step`, and the checks in [Forms](#forms). A `range` is the app's own slider, from `min` (0) to `max` (100) at `step` (1). A `color` is a colour, `#rrggbb`: the system's picker on the iPhone and the browser's on the web. On the desktop it's a swatch that opens a popover above it: a shade area and a hue bar for any colour, loom's twelve colours, its `#rrggbb` to type, and an eyedropper that picks a colour from anywhere on the screen (macOS's own sampler on a Mac; on Windows, a loupe over a still picture of the screens). A press outside the popover closes it, and its `onInput` hears the colour at most once a frame while it's dragged. A `checkbox` is a check box in the agent's colour, with its words beside it from `label="…"`, or from the words after it in a `<label>`, which tick it too. `email`, `tel` and `url` are words, with the iPhone's keyboard for each |
| `input` for a date | `date`, `time`, `datetime-local` and `month` hold ISO's `2026-12-19`, `14:30`, `2026-12-19T14:30` and `2026-12`, whatever an app shows. `min` and `max` are the same, and `step` counts days for a date, seconds for a time (`step={900}`, quarter hours) and months for a month; the picker offers only what they allow. `range` on a `date` picks two days, its value `{from, to}`. The desktop and the iPhone show the date in the person's words ("Sat 19 Dec"). On the desktop a press opens a month under the field, Monday first, today marked, with the hours and minutes for a time, and a press outside closes it; typing works too. On the iPhone a press opens the system's calendar in a popover, its wheel for a time; the web has the browser's own, two for a range |
| `textarea` | Text over several lines: `name`, `value`, `rows` |
| `select`, `option` | A choice from a list: `name`, `value`; each option's `value` and its words. `multiple` makes it a list of check boxes, its value a list of the options ticked |
| `radio` | A choice of one, each `option` a round mark with its words, one under the other: `name`, `value` |
| `toggle` | A switch: `name`, `on`, and its words, `label="…"` or its text (`<toggle name="boots">Boots</toggle>`), beside it, wrapping under themselves with the switch on their first line; a press on them flips it too |
| `segmented` | A choice of a few, side by side, as the app's settings have: `name`, `value`, `option`s |
| `form` | Fields sent together: `action` (`reply` or `agent`) and a `button type="submit"`, as [Actions](#actions) says |
| `label` | A field's label, its words over the field. With something after the field (`Rate <input/> %`) it's one row: its words, at the width the longest words of the labels beside it take so their fields line up; a slider, a field of words or a select taking the room, or a number, a date or a time at its own width; then what's after it |
| `tabs`, `tab` | Tabs: each `tab`'s `title` is its tab, and only the picked one's children show. Works without logic |
| `details`, `summary` | A part that opens and closes. Works without logic |
| `tooltip` | `text` shown under the pointer over its children (on a long press on the iPhone) |
| `menu`, `item`, `divider` | A button's menu, or with `context` a right click's: each `item` its words, `icon`, `keys`, `checked`, `disabled`, `danger`, what it does, and items of its own for a submenu ([Menus and sheets](#menus-and-sheets)) |
| `sheet` | Part of the view over the chat: `title`, `name` for `sheet="name"` to open it, or `open` and `onClose` with logic ([Menus and sheets](#menus-and-sheets)) |

### Drawing, charts, data and the rest

| Element | What it is |
|---|---|
| `svg` and its children | Vector drawing ([SVG](#svg)) |
| `canvas` | Free drawing from a list of commands, or from logic ([Canvas](#canvas)) |
| `particles` | Particles the app throws and moves itself: confetti, snow, sparks ([Particles](#particles)) |
| `chart` | A chart from data ([Charts](#charts)) |
| `map` | A map with markers, a route and an area ([Maps](#maps)) |
| `data` | Binds a name to the person's data ([Live data](#live-data)) |
| `component`, `slot` | Defines a component in the view, and where its children go ([Components](#components-and-templates)) |
| `script` | The view's logic ([Logic](#logic)) |
| `web` | An HTML region, the escape hatch ([The escape hatch](#the-escape-hatch)) |

`sound` and `sequencer` make sound ([Sound](#sound)), and `audio` and `video` play a person's file ([Audio and video](#audio-and-video)). Anything else of HTML's (`iframe`, `object`, `embed`, `style`, `link`, `meta`, `template`, `dialog`) is refused, saying what to use instead: `<style>` → classes or `style="…"`, `<iframe>` → `web`, `<dialog>` → `<sheet>`.

## Classes and styles

Classes are Tailwind's, with loom's tokens for colours and sizes. The instance resolves them into plain styles, so the apps never parse a class.

### Spacing and size

The scale is Tailwind's: `1` is 4 px, so `p-4` is 16 px. `0`, `px` (1 px), `0.5`, `1`, `1.5`, `2`, `2.5`, `3`, `3.5`, `4`, `5`, `6`, `7`, `8`, `9`, `10`, `11`, `12`, `14`, `16`, `20`, `24`, `28`, `32`, `36`, `40`, `44`, `48`, `52`, `56`, `60`, `64`, `72`, `80`, `96`, and any length in brackets, `p-[13px]`.

| Classes | |
|---|---|
| `p-`, `px-`, `py-`, `pt-`, `pr-`, `pb-`, `pl-`, `ps-`, `pe-` | Padding |
| `m-`, `mx-`, `my-`, `mt-`, `mr-`, `mb-`, `ml-`, and `-m…` | Margin, and `mx-auto` |
| `gap-`, `gap-x-`, `gap-y-`, `space-x-`, `space-y-` | Space between children |
| `w-`, `h-`, `size-`, `min-w-`, `max-w-`, `min-h-`, `max-h-` | Size: the scale, `full`, `fit`, `auto`, fractions (`w-1/2`, `w-2/3`), `max-w-xs`…`max-w-3xl` (320 to 768 px), `max-w-prose` (600 px) |
| `aspect-square`, `aspect-video`, `aspect-[4/3]` | Shape |

`h-screen`, `w-screen` and `vh` units are refused: a view is as tall as what's in it, and has no screen.

### Layout

`block`, `flex`, `grid`, `hidden`, `flex-row`, `flex-col`, `flex-row-reverse`, `flex-col-reverse`, `flex-wrap`, `flex-nowrap`, `flex-1`, `flex-auto`, `flex-none`, `grow`, `grow-0`, `shrink`, `shrink-0`, `basis-…`, `items-start|center|end|stretch|baseline`, `justify-start|center|end|between|around|evenly`, `self-…`, `content-…`, `place-items-…`, `order-…`, `grid-cols-N`, `grid-cols-[200px_1fr]`, `grid-rows-N`, `col-span-N`, `col-span-full`, `row-span-N`, `col-start-N`, `grid-flow-row|col|dense`, `auto-cols-…`, `relative`, `absolute`, `inset-…`, `top-|right-|bottom-|left-…`, `z-0`…`z-50`, `overflow-hidden`, `overflow-auto`, `overflow-x-auto`, `overflow-y-auto`.

### Colour

Colours are tokens first, so a view follows light and dark by itself:

| Token | What it is |
|---|---|
| `bg`, `side`, `raised`, `raised-2`, `hover`, `active` | Surfaces, from the page to a raised card |
| `line`, `line-strong` | Lines and borders |
| `ink`, `ink-2`, `ink-3` | Text, from strongest to quietest |
| `button`, `button-ink` | A filled button and its text |
| `ok`, `bad`, `warn` | Went well, went wrong, can change something |
| `accent` | The agent's own colour |
| `periwinkle`, `mint`, `apricot`, `pink`, `sky`, `gold`, `lavender`, `grey`, `coral`, `moss`, `teal`, `plum` | The thread colours, each in its light and dark shade |
| `chart-1`…`chart-8` | The charts' series colours, in order |

They go after `bg-`, `text-`, `border-`, `ring-`, `fill-`, `stroke-`, `from-`, `via-`, `to-`, `divide-`, `outline-`, `accent-`, `caret-`, `decoration-`: `bg-raised`, `text-ink-3`, `border-line`. `/N` makes one see-through: `bg-accent/15`. Tailwind's palette (`slate`, `gray`, `zinc`, `neutral`, `stone`, `red`, `orange`, `amber`, `yellow`, `lime`, `green`, `emerald`, `teal`, `cyan`, `sky`, `blue`, `indigo`, `violet`, `purple`, `fuchsia`, `pink`, `rose`, each `50` to `950`, with `black`, `white` and `transparent`) works too, and so does any colour in brackets, `bg-[#0f766e]`. Those stay the same in light and dark, so the lint warns when one is text on a token surface ([The lint](#the-lint)), unless a `dark:` class gives the dark one.

Where the tokens `teal` and `pink` meet Tailwind's, a shade picks the palette's (`bg-teal-500`) and none the token's (`bg-teal`).

### Borders, corners, shadows and effects

`border`, `border-0|2|4|8`, `border-t|r|b|l|x|y…`, `border-dashed`, `border-dotted`, `divide-x`, `divide-y`, `rounded`, `rounded-none|sm|md|lg|xl|2xl|3xl|full`, `rounded-t-…` and each corner, `rounded-card`, `rounded-button`, `rounded-chip`, `rounded-bubble` (loom's own radii), `ring`, `ring-1|2|4`, `ring-offset-…`, `outline-…`, `shadow-sm|shadow|shadow-md|shadow-lg|shadow-xl|shadow-none`, `opacity-0`…`opacity-100`, `blur-sm|blur|blur-md|blur-lg`, `backdrop-blur…`, `bg-gradient-to-t|tr|r|br|b|bl|l|tl` with `from-`, `via-`, `to-` and their stops (`from-10%`), `bg-radial` and `bg-radial-[at_25%_25%]`, `bg-conic`, `bg-conic-90` and `bg-conic-[from_90deg_at_50%_50%]` with the same, `bg-[linear-gradient(…)]`, `bg-[radial-gradient(…)]` and `bg-[conic-gradient(…)]`, `glow-…` (a shadow with no offset: `glow-accent`, `glow-pink/60`, `glow-[0_0_24px_var(--pink)]`), `mix-blend-…` (on an svg's parts), `grayscale`, `invert`, `brightness-…`.

### Transforms and motion

`rotate-N`, `-rotate-N`, `scale-N`, `scale-x-N`, `translate-x-…`, `translate-y-…`, `skew-x-N`, `origin-…`, `hue-rotate-N` (every colour the element and what's in it paint turned round the colour wheel, in degrees). In 3D: `rotate-x-N`, `rotate-y-N` (and negative, and `rotate-y-[12deg]`), `translate-z-N`, `perspective-dramatic|near|normal|midrange|distant|[800px]` (100, 300, 500, 800 and 1200 px; on a box, for its children that turn, as CSS's `perspective`), `backface-hidden`.

**Transitions.** `transition`, `transition-colors|opacity|transform|all`, `duration-N`, `ease-linear|in|out|in-out` and `delay-N` ease every change to an element's style: a hover or a press, and a change from logic, `update_view` or its data. `transition-all` eases its width and height too, when both the old and the new are pixels, or both percentages. `ease-spring` is loom's spring, as its threads snap; `ease-[spring(170,26)]` is a spring of that stiffness and damping (mass 1), which takes as long as it needs to settle, 2 s at most, whatever `duration` says; `ease-[cubic-bezier(.2,.8,.2,1)]` is that curve. `style="transition: transform 3s cubic-bezier(.15,.85,.25,1)"` says the same. A turn of many turns goes all the way round: a wheel at `rotate-[1980deg]` from `rotate-0` spins five and a half times.

**`layout`.** When what's around an element moves it, it eases to its new place over its `transition` (300 ms and loom's spring without one), as when one of the rows above it leaves. Its place is measured in the nearest box around it with `layout`, or the view.

**Entering and leaving.** `animate-in` with `fade-in`, `zoom-in-95`, `slide-in-from-bottom-2` (and `-top-`, `-left-`, `-right-`), `spin-in-12`, `blur-in` and `delay-150` plays once when the element shows, and again when it leaves and comes back. `stagger-80` on a box delays each child's entrance 80 ms after the one before it that comes with it, so a view assembles piece by piece, and a child added later comes in at once. `animate-out` with `fade-out`, `zoom-out-95`, `slide-out-to-right-4`, `spin-out-12` and `blur-out` plays as it leaves: the apps keep drawing it where it was, over the rest, until its exit has played. In a list, give each element a `key` (`<row key={task.id}>`), so it's the same element wherever it moves, and what changes, moves or leaves is the one it was:

```html
<col class="stagger-70">
  {state.left.map((t) => (
    <row key={t} onClick={() => pack(t)} class="layout animate-in fade-in slide-in-from-bottom-2 animate-out fade-out slide-out-to-right-4">{t}</row>
  ))}
</col>
```

**Animations.** `animate-spin`, `animate-spin-slow`, `animate-pulse`, `animate-bounce`, `animate-ping`, `animate-shimmer`, `animate-pop` (springs in from small, once), `animate-float` (rises and sinks, slowly), `animate-wiggle`, `animate-shake` (once), `animate-twinkle` (a star's flicker) and `animate-draw` (a drawing's strokes draw themselves in, once: [Motion in a drawing](#motion-in-a-drawing)). Keyframes of a view's own go in a `keyframes` attribute on `<view>`:

```html
<view keyframes={{"breathe": {"0%": {"scale": 1}, "50%": {"scale": 1.04}, "100%": {"scale": 1}}}}>
  <box class="animate-[breathe_3s_ease-in-out_infinite] size-16 rounded-full bg-accent" />
</view>
```

`animate-[name_3s_ease-in-out_infinite]` names its keyframes and then, in any order, how long, its easing, how many times, a second time for its delay, and `reverse`, `alternate` or `alternate-reverse`; `style="animation: breathe 3s ease-in-out infinite"`, `animation-delay` and `animation-direction` say the same. Through its delay it shows its first frame. A frame (`"0%"`, `"50%, 100%"`, `"from"`, `"to"`) animates `opacity`, `scale`, `rotate`, `translate` (or `x` and `y`), `skew`, `rx`, `ry` and `tz` (3D), `bg`, `color` and `border-color`, `width` and `height`, `hue` (degrees), `blur`, and in a drawing `draw`, `d`, `fill` and `stroke` ([Motion in a drawing](#motion-in-a-drawing)); its `ease` eases the stretch after it. A gradient eases to the next frame's stop by stop when the two have as many stops, and changes halfway otherwise. What isn't one of these is a problem, with its line.

Motion holds still when the person's system asks for less: changes still ease their colours and opacity, entrances and exits only fade, and animations don't play. Nothing moves off screen, and motion runs at the display's rate.

A state's transform changes only the parts it gives, as in Tailwind: with `rotate-12 hover:scale-110` the box keeps its turn on hover and grows, and `pressed:` goes over `hover:`.

On the desktop, a box's transform turns, scales and skews everything the box paints, its children with it, their gradients, clips and rounded corners too, and a press lands where the box shows. A box that clips inside a turned one clips as it shows, turned, with smooth edges. Text a transform turns or scales is drawn in greyscale. A transition eases a hover, a group's hover and a press there, and a `group-hover:` transform follows the group's hover. The desktop doesn't blur a box, so `blur-in`, `blur-out` and a frame's `blur` don't show there.

### Variants

A class can be put behind a variant, as in Tailwind: `hover:bg-hover`, `pressed:scale-95` (`active:` is the same), `focus:ring-2`, `disabled:opacity-50`, `selected:bg-accent/15` (a picked tab, segment or row), `checked:` (a checked box or a toggle that's on), `open:` (an open `details`), `current:` (the step its sequencer plays, [Sound](#sound)), `invalid:border-bad` (a field a form's check found wrong, until it's changed; [Forms](#forms)), `dark:bg-zinc-900`, `light:…`, `group-hover:…` (with `group` on the box), and widths: `sm:` (the view's place is 420 px or wider), `md:` (600), `lg:` (800). Widths are the view's own place, not the window's, so a dashboard lays itself out for a phone and for the desktop's wide column alike.

### Text classes

`text-xs` (12), `text-sm` (13), `text-base` (14, the chat's), `text-lg` (16), `text-xl` (18), `text-2xl` (22), `text-3xl` (26), `text-4xl` (30), `text-5xl` (36), `text-6xl` (48), `text-[15px]`; `font-normal|medium|semibold|bold`, `font-sans` (Geist, or the system's font where the person picked it), `font-mono` (Geist Mono); `italic`, `underline`, `line-through`, `no-underline`, `uppercase`, `lowercase`, `capitalize`, `text-left|center|right|justify`, `leading-none|tight|snug|normal|relaxed|loose|N`, `tracking-tighter…widest`, `tabular-nums`, `truncate`, `line-clamp-N`, `whitespace-nowrap|pre|pre-wrap`, `break-words`, `break-all`, `select-none`, `select-all`. Text in a view can always be selected and copied, unless `select-none`.

### Styles in CSS

`style="…"` takes the CSS each class stands for, so pasted HTML keeps its look: `display` (`block`, `flex`, `grid`, `none`), `flex-direction`, `flex-wrap`, `flex`, `flex-grow`, `flex-shrink`, `flex-basis`, `align-items`, `align-self`, `justify-content`, `gap`, `row-gap`, `column-gap`, `grid-template-columns`, `grid-template-rows`, `grid-column`, `grid-row`, `position`, `top`, `right`, `bottom`, `left`, `inset`, `z-index`, `width`, `height`, `min-*`, `max-*`, `aspect-ratio`, `padding*`, `margin*`, `overflow*`, `color`, `background`, `background-color`, `background-image` (gradients), `border*`, `border-radius*`, `box-shadow`, `opacity`, `filter` (blur, grayscale, brightness), `backdrop-filter`, `transform` (`translate`, `translateX`, `translateY`, `translateZ`, `rotate`, `rotateX`, `rotateY`, `scale`), `perspective`, `backface-visibility`, `transition`, `font-size`, `font-weight`, `font-family` (`monospace` is mono, anything else the sans), `font-style`, `font-variant-numeric`, `line-height`, `letter-spacing`, `text-align`, `text-decoration`, `text-transform`, `white-space`, `word-break`, `-webkit-line-clamp`, `fill`, `stroke`, `stroke-width`, `cursor` (ignored). Lengths are `px`, `%`, `em`, `rem` (14 px), and `fr` in a grid. `var(--ink)` and the other tokens are colours. Anything else in a style is a mistake, as an unknown class is.

## Layout

- **Flexbox and grid are CSS's**, laid out by [Taffy](https://github.com/DioxusLabs/taffy) on the desktop (as GPUI lays out everything), by the same rules in a SwiftUI `Layout` of loom's own on the iPhone, and by the browser on the web. What differs between them is only how each system measures text.
- **A view is as tall as what's in it.** It never scrolls as a whole; a `scroll` inside it does. Its width is its place's ([Where things go in a reply](agents-that-do-things.md#where-things-go-in-a-reply)): 708 px across the desktop's column at its usual width, 670 inside an agent's words and 320 beside them; the iPhone's column, about 350; or what it's exported at.
- **Block boxes** stack top to bottom, as HTML's; inline text flows. A `div` with only text in it is a paragraph.
- **Text in a row shrinks and wraps.** As in CSS, a text's least width is its widest word: in a row too narrow for it, a long text shrinks to what the row leaves it and wraps, inside its card, and a short label beside it keeps its word whole. A box of text in a row does the same. Only a single word wider than the row runs past it, as in a browser, and the lint says so; `min-w-0` on the text lets it break there.
- **Absolute positioning** places a child against its nearest `relative` box, and `stack` puts children over each other, each filling it unless sized, which is what badges on avatars, overlays and labels on pictures need.
- **Nothing escapes its view.** What's drawn past a view's edges is cut, and the lint says so ([The lint](#the-lint)).

## Text

- Inline elements inside a block become one paragraph of styled runs, so a `p` with a `strong` and a link in it wraps as one, as in HTML. The instance flattens them, so the apps draw a paragraph and never lay out inline boxes.
- Fonts are loom's (Geist and Geist Mono), or the system's where the person picked them. A view can't bring its own: a font is a file the apps would have to load from the view, and 14 px Geist reads as loom.
- Emoji are drawn as the chat draws them (Twemoji).
- Numbers that change line up with `tabular-nums`, as a dashboard needs.

### Selecting and copying

A view's words can be selected and copied as a message's can, so a bundle ID, a command or an SKU it shows needs no copy button.

- **On the desktop and the web** a drag selects them, on into the words around them, and Ctrl+C (⌘C) copies them. On the desktop a right click on a selection gives the message menu's actions on it, Copy among them.
- **On the iPhone** a long press on a text or a code block lifts it with Copy, then the view's own items. SwiftUI's text can't select part of itself, so Copy takes the whole text. In a node with a context menu of its own, a long press opens that menu instead.
- **A control's words stay the control's.** The words of a button, a box with an action, a field, a check box, a menu that opens on a press, a box that takes files, a table's head cell that sorts, and anything that drags or sits in a sortable, don't start a selection, so a press or a drag there does what it did.
- **A copy is plain text only**: the words as they show, with no HTML, rich text or styling, no hidden words or labels, no icon names, and no blank lines or spaces at its ends. That holds for a selection copied with the keys or a menu, a long press's Copy, `action="copy"` and a script's `act("copy", text)`.

## Drawing: SVG and canvas

### SVG

An `svg` is drawn natively as vectors, crisp at any size and themed: `svg`, `g`, `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `text`, `tspan`, `defs`, `linearGradient`, `radialGradient`, `stop`, `use` (of something in the same `svg`) and `title`, with their usual attributes: `viewBox`, `d`, `x`, `y`, `cx`, `cy`, `r`, `rx`, `ry`, `width`, `height`, `points`, `transform`, `fill`, `fill-rule`, `stroke`, `stroke-width`, `stroke-linecap`, `stroke-linejoin`, `stroke-dasharray`, `opacity`, `font-size`, `font-weight`, `text-anchor` and `dominant-baseline` ([weft-reference.md](weft-reference.md#in-an-svg) lists each part's). `clipPath`, `mask` and `marker` draw nothing, and an attribute a part doesn't take is a mistake, as any element's is. `fill` and `stroke` take tokens (`fill="var(--accent)"`, `class="fill-ok stroke-line"`) and `currentColor`, so a drawing follows the theme. What says no fill is filled with `currentColor`, not SVG's black. `animate` (SMIL) isn't drawn; classes animate an `svg`'s parts instead. Scripts, `foreignObject`, outside references and `image` with an address are refused.

A part or a `g` can have effects: `filter="url(#glow)"` of a `<filter>` holding an `feGaussianBlur` (`stdDeviation`) or an `feDropShadow` (`dx`, `dy`, `stdDeviation`, `flood-color`, `flood-opacity`), `style="filter: blur(2px)"`, the classes `blur-…`, `shadow-…` and `glow-…`, and a blend, `mix-blend-mode` as an attribute, in `style` or as `mix-blend-…` (`multiply`, `screen`, `overlay`, `darken`, `lighten`, `plus-lighter`, `difference`). A blend mixes with what's under it in the drawing, not the page. A `g` with effects is drawn as one layer, then blurred, laid over its shadow and blended.

### Canvas

A `canvas` draws from commands, for what's easier as code than as markup: many shapes, generated art, a game's board. Without logic, `draw={[…]}` is the commands as JSON; with logic, `draw={…}` is an expression giving them, worked out each time state changes.

```html
<canvas class="w-full h-40" viewBox="0 0 200 100" draw={[
  {"op": "rect", "x": 0, "y": 0, "w": 200, "h": 100, "fill": "raised"},
  {"op": "circle", "cx": 50, "cy": 50, "r": 30, "fill": "accent"},
  {"op": "path", "d": "M100 80 L140 20 L180 80 Z", "stroke": "ink", "width": 2},
  {"op": "text", "x": 100, "y": 95, "text": "Hello", "size": 12, "fill": "ink-2", "anchor": "middle"}
]} />
```

The ops: `rect` (with `r`), `circle`, `ellipse`, `line`, `path` (SVG's `d`), `poly` (`points`), `text`, `clip`, `save`, `restore`, `translate`, `rotate`, `scale`, `alpha`, and:

- `image` (`file`, `x`, `y`, `w`, `h`): a picture in the box. `file` takes whatever an `img`'s `src` takes, a path in the agent's folder, an https address, a `data:` picture or a loom file, and it's kept as the person's file when the view is shown, as an `img`'s is, a view with logic's at each drawing too; it counts towards a view's 30 pictures. The picture covers the box, cut to it, unless `sx`, `sy`, `sw` and `sh` (in the picture's pixels, as loom keeps it: at most 1,600 a side) name a part of it to stretch over the box instead, as a sprite sheet's frame, drawn at its own size where `w` and `h` are left out. `flip` mirrors it in the box (`x`, `y` or `xy`), `"smooth": false` keeps its pixels sharp as it's scaled, and `alpha` works.
- `tiles` (`file`, `tw`, `th`, `cols`, `rows`, `cells`, and `x`, `y`, `w`, `h`): a tile map in one command. `file` is a tile set, as an `image`'s is, cut into tiles `tw` × `th` of its pixels and numbered from its top left, row by row. `cells` is a tile number for each of the `cols` × `rows` cells, row by row, or a list of rows, −1 for none; 256 × 256 cells a command, which count towards a view's 262,144. The cells fill the box, the tiles at their own size where `w` and `h` are left out, side by side with no seam, sharp unless `"smooth": true`, and `alpha` works.

- `dots` (`xyr`: `[x, y, r, …]`) and `rects` (`xywh`: `[x, y, w, h, …]`, `r`): many shapes in one command, with `fill` for all or `fills`, a colour each. A view draws up to 50,000 shapes this way.
- `pixels` (`x`, `y`, `w`, `h`, `cols`, `rows`, and `palette` with `cells`, a character a cell from `0`–`9`, `a`–`z`, `A`–`Z`, `-`, `_`, `.` for none; or `rgba`, the cells as RGBA bytes in base64): a grid of cells over the box, sharp unless `"smooth": true`. 256 × 256 cells a command, 262,144 a view.
- `group` (`ops`, the commands inside): drawn as one layer with its own effects. It moves with `class` (`animate-spin`, `rotate-y-45`, …) or `anim`, `enter`, `tr` and `tf` as the tree has them ([weft-ir.md, "Style"](weft-ir.md#style)), about `origin` (`[x, y]`, the middle of what's in it unless given), and `id` names it ([Motion in a drawing](#motion-in-a-drawing)).

A shape with a stroke takes `draw`, how much of it is drawn from its start, 0 to 1.

Fills take tokens, colours and gradients with any number of stops: `{"linear": [x1, y1, x2, y2], "stops": [[0, "accent"], [1, "transparent"]]}`, `{"radial": [cx, cy, r], …}` and `{"conic": [cx, cy, angle], …}`, the angle it starts from in degrees clockwise from the top. Any command but `image` and `tiles`, which have only `alpha`, can have `alpha`, `blur` (in the `viewBox`'s units), `shadow` (`{"x", "y", "blur", "color"}`; a glow is one with no offset) and `blend` (`normal`, `multiply`, `screen`, `overlay`, `darken`, `lighten`, `plus`, `difference`). `viewBox` is the space the commands are in, scaled to the canvas's size, keeping its shape unless `fit="fill"`. A canvas in a view with logic can say where it was pressed: its `onPress` gets `{x, y}` in the `viewBox`'s space, and its pointer handlers, a drag's moves too ([Logic](#logic)). At most 20,000 commands.

With logic, `draw` can also be a function that draws by calls, which the Worker turns into the same commands:

```tsx
<canvas viewBox="0 0 320 200" draw={(g) => {
  g.fill("accent").circle(40, 40, 12)
  g.group({ blur: 2, blend: "screen" }, (l) => l.fill("mint").rect(80, 20, 60, 120))
}} />
```

`g` has `rect(x, y, w, h, r?)`, `circle(cx, cy, r)`, `ellipse(cx, cy, rx, ry)`, `line(x1, y1, x2, y2)`, `path(d)`, `poly(points, closed?)`, `text(x, y, words)`, `image(file, x, y, w, h)`, `tiles(file, {tw, th, cols, rows, cells})`, `dots(xyr, fills?)`, `rects(xywh, fills?)`, `pixels(x, y, w, h, cols, rows, palette, cells)` (or a `Uint8Array` of RGBA for `cells`), each taking an object of fields last; `fill`, `stroke(colour, width?)`, `width`, `alpha`, `blur`, `shadow` and `blend`, which hold for what's drawn after; `save`, `restore`, `translate`, `rotate` (degrees), `scale`, `clip(d)`, and `group(opts, (g) => …)`. Each call returns `g`.

A drawing in a box with rounded corners (`rounded-…`) is cut to them on every app, as `overflow-hidden` would cut it on the web.

The desktop draws a drawing with effects, more than two stops, a radial or conic gradient, pixels, tiles, or a picture that is sharp, see-through or a part of one into a picture on the CPU at the screen's scale, its words too, each in its place and with the effects of the groups it's in; it draws the rest with GPUI's paths, unless a picture or words in it reach into a rounded corner, which only the CPU cuts them to. A picture it no longer draws is let go of at once.

### Zoom

`zoom` on a `canvas`, an `svg` or an `img` lets the person zoom into it and pan about, in the app alone, at the display's rate, with nothing sent to the instance:

```html
<svg viewBox="0 0 1200 800" class="w-full h-96" zoom="1 8">…</svg>
<img src="pictures/plan.png" class="w-full h-80" zoom />
```

- **How.** A pinch, Ctrl or ⌘ with the wheel or a trackpad's pinch, zooms about the pointer; a double press zooms in twice as far about it, and back out to the whole when it's zoomed in. While it's zoomed in, a drag pans, and so does the wheel. A drawing whose logic hears the pointer's drags (`onPointerDown`, `onPointerMove`) keeps its drags, and pans by the wheel and pinch alone.
- **How far.** `zoom="least most"`, the scales it can be drawn at, `1 4` unless it says: the least from 0.1 to 1 (below 1 zooms out past the whole, which then sits in the middle), the most from 1 to 20. `zoom={8}` is `1 8`.
- **A drawing stays sharp**: it's drawn again with its `viewBox` narrowed to the part on show, so its pointer events' `x` and `y` stay in the `viewBox` and a drawing that's clicked on works zoomed in. A picture is drawn bigger and cut to its box.
- **`onZoom`**, with logic, hears the part on show, `{x, y, w, h}`, in the `viewBox` (for a picture, fractions of it), at most once a frame, for logic that draws more detail in close.
- Each app keeps its own zoom, for that device, by the node's place, and it lasts while the view stays open. An older app draws it without zoom.
- `zoom` on anything else is a problem the instance names.

### Motion in a drawing

An svg's parts and a canvas's groups move as boxes do, played by the apps at the display's rate. A part with an animation, an entrance, a transition or a transform is drawn as a group of its own, turned and scaled about the middle of its own box unless `origin-…` says otherwise (as CSS's `transform-box: fill-box`).

```html
<view keyframes={{"sway": {"100%": {"d": "M0 60 C40 30 80 90 120 60"}},
                  "glow": {"0%": {"stroke": "mint"}, "50%": {"stroke": "sky"}, "100%": {"stroke": "mint"}}}}>
  <svg viewBox="0 0 120 120" fill="none" stroke="var(--accent)" stroke-width="4" stroke-linecap="round">
    <g class="animate-[spin_6s_linear_infinite]"><circle cx="60" cy="20" r="6" /></g>
    <path class="animate-[sway_3s_ease-in-out_infinite_alternate]" d="M0 60 C40 90 80 30 120 60" />
    <g class="animate-[glow_4s_linear_infinite]"><path class="animate-draw" d="M10 100 H110" /></g>
  </svg>
</view>
```

- **Keyframes on a path** change its shape (`d`), how much of its stroke is drawn (`draw`), and its `fill` and `stroke`; on a `g`, every path in it, and its `opacity` the group's. A path in groups that both say one takes the nearest's.
- **Draw-in.** `draw` from 0 to 1 draws that much of a stroke, along its length from its start; `animate-draw` draws a stroke in once, in 800 ms. Its fill is all there from the start.
- **Morphing.** A path whose keyframes give `d` blends from shape to shape. Any paths morph into each other when they have as many subpaths: the instance makes them the same commands. A path's own `d` is where a keyframe without one starts or ends, so `{"100%": {"d": …}}` is enough. Paths with different numbers of subpaths, or with a subpath one closes (`Z`) and another doesn't, can't morph, and the view's line says so.
- **3D.** `rotate-x-N`, `rotate-y-N` and `translate-z-N` turn a part in 3D, and `perspective-…` on the `svg` is how near the eye is, in the drawing's units, as CSS's. Groups turn inside groups that turn, as CSS's `transform-style: preserve-3d`, so a cube is six faces in a group that spins; `perspective-…` on a `g` is the perspective of what turns inside it. `backface-hidden` hides a part while it faces away. Nothing is sorted by depth: parts are drawn in their order, so a solid shape draws its far faces first, or is drawn in lines.
- **When it starts.** A part's animation starts when it first shows and plays on as its view changes around it, known by its drawing and its `id` (an `svg` part's or a canvas group's, or its place among the drawing's parts that animate, enter or ease). Drawings are known by their place in the view, so keep a drawing in place and let its parts come and go (`<svg>{m === "X" && <path class="animate-draw" … />}</svg>`) for each to draw in when it comes, and again if it goes and comes back. Give a part an `id` when parts that animate before it come and go.

```html
<view keyframes={{"turn": {"from": {"ry": 0}, "to": {"ry": 360}}}}>
  <svg viewBox="-100 -100 200 200" class="size-48 perspective-[240px]" fill="none" stroke="var(--accent)" stroke-width="3">
    <g class="animate-[turn_6s_linear_infinite]">
      <rect x="-50" y="-50" width="100" height="100" class="translate-z-[50px]" />
      <rect x="-50" y="-50" width="100" height="100" class="-translate-z-[50px]" />
    </g>
  </svg>
</view>
```

### Particles

`<particles>` is a box the app throws particles from and moves itself, at the display's rate: confetti, snow, sparks, bubbles. It holds nothing; put what they fly over beside it, in a `relative` box.

```html
<box class="relative h-[250px] rounded-2xl border border-line bg-raised">
  <button variant="primary" burst="pop">celebrate</button>
  <particles class="absolute inset-0" name="pop" spill="200"
    emit={{"count": 140, "y": 0.55, "angle": [-160, -20], "speed": [380, 900], "gravity": 1100,
           "drag": 0.5, "spin": [-720, 720], "life": [1.4, 2.4], "size": [7, 12],
           "shape": ["rect", "circle"], "colors": ["pink", "sky", "gold", "mint"], "fade": 0.3}} />
</box>
```

- `emit` says how it throws them: `count` (how many a burst throws, 80), `rate` (how many a second it throws while it's on screen, for snow, 0), `x` and `y` (where, as fractions of its box, 0.5), `angle` (degrees, 0 to the right, -90 up), `speed` (pixels a second), `gravity` and `wind` (pixels a second², down and across), `drag` (0 to 1, of speed lost a second), `wobble` (pixels it sways), `spin` (degrees a second), `life` (seconds), `size` (pixels), `shape` (`rect`, `circle`, `triangle`, `line`, `star`), `colors` (tokens or colours, the agent's by default), `fade` (the end of its life, as a fraction, over which it fades) and `shrink` (true to shrink as it fades). Each may be a number or `[from, to]`, picked at random for each particle.
- **A burst** comes when `burst` changes (`burst={state.bursts}`, from logic), or when the person presses an element with `burst="pop"`, which bursts the `particles` named `pop` at once in the app, without the instance.
- **`spill`** lets them fly up to that many pixels past its box, at most 240, so confetti flies out of its card. The chat's own edges still cut them.
- At most 2,000 are alive in a view. They hold still when the person's system asks for less motion, and nothing moves off screen.
- A view with `particles` is Weft 2: an older app draws its picture.

## Charts

A `chart` draws data natively: the agent gives the numbers, and loom picks the colours, the axes and their ticks, the legend, hover and light and dark.

```html
<chart type="line" data={[
  {"day": "Mon", "visits": 120, "signups": 8},
  {"day": "Tue", "visits": 180, "signups": 12},
  {"day": "Wed", "visits": 150, "signups": 9}
]} x="day" y="visits signups" class="h-48" />
```

| Attribute | |
|---|---|
| `type` | `line`, `area`, `bar` (columns), `hbar` (bars across), `stacked` (stacked columns), `pie`, `donut`, `scatter`, `heatmap`, `sparkline` (a small line with no axes, for a stat card) |
| `data` | The rows, as JSON in the attribute, or a name bound with `<data>` ([Live data](#live-data)) |
| `x` | The field along the bottom: words, numbers or dates (`2026-12-01`, or Unix milliseconds) |
| `y` | One field or several, by spaces: a series each |
| `series` | For long data, the field that splits rows into series (`series="region"`) |
| `value`, `label` | For a pie or donut: the number and its name. For a heatmap: `x`, `y` and `value` |
| `colors` | The series' colours, in order, as tokens or colours; `chart-1`… otherwise |
| `stacked`, `curve` (`linear`, `smooth`, `step`), `points`, `legend` (`top`, `bottom`, `none`), `grid` (`y`, `x`, `both`, `none`), `min`, `max`, `unit` (`%`, `kr`, `ms`…, or `{prefix, suffix, decimals}`), `format` (`number`, `percent`, `compact`, `currency:NOK`, `date`, `time` (a time of day), `duration` (seconds as `m:ss`, or `h:mm:ss` from an hour up, with ticks a whole number of seconds, minutes or hours apart)), `goal` (a line across at a value, with its label), `labels` (each bar's or slice's value on it) | How it's drawn |
| `pick` | `pick="sales.region"`, a `<data>`'s name and a field: pressing a bar, a slice or a point filters that data by the x it's at ([Picking and brushing](#picking-and-brushing)) |
| `brush` | Dragging across the chart picks a range of its x and zooms to it; `brush="visits.day"` filters that data to the range too |
| `onPick`, `onBrush`, `picked`, `range` | With logic: what a pick and a brush call, the tip shown picked (its x), and a range, which shows Reset |

- **The instance works the chart out**: it checks the fields exist, sorts dates, picks nice ticks and their words, sets the domain, and gives each point and bar its place from 0 to 1. The apps draw lines, bars and words where it says, at their size, so every app draws the same chart, and a chart is cheap to redraw.
- **Hover** (a touch on the iPhone) shows the nearest point's values in a small tip, as one quiet box with each series' colour, and a line down at its x. Bars across have a line along the row, and the tip goes under the row where it fits, else over it, else beside the bars' end, so it never covers the bar it's for.
- **A chart is as wide as its place** and as tall as its class says (`h-48`), 200 px otherwise. A `sparkline` is 32 px tall by default.
- **Up to 12 series and 2,000 points**; past that the instance refuses it and says to sum the data first.

### Picking and brushing

```html
<chart type="bar" data="sales" x="region" y="total" series="channel" stacked pick="sales.region" />
<chart type="area" data="sales" x="day" y="total" series="region" stacked brush="sales.day" />
```

- **Pick.** `pick="name.field"` names the view's `<data>` and the field to filter, the chart's own `x` as a rule. Pressing a bar, a slice or a point filters `name` to the rows whose field is the x pressed, for every chart, table and figure that shows it, as `<segmented filter="name.field">` would; pressing the picked one again lets go. The chart itself keeps every bar: it's drawn from its data filtered by everything but its own pick, the picked x's bars, slice or points at full strength and its word in ink, the rest faded. It's a filter like any other ([Interaction without logic](#interaction-without-logic)): that device's own, kept by the app, drawn by the instance. A pie's Other can't be picked. A view with logic says what a pick does in `onPick`, which hears `{x, series, value, row}`: the x pressed as the data has it, the series it was in (or null), its value and the row it came from, and `picked={…}` is the x to show picked.
- **Brush.** `brush` goes on a `line`, `area`, `bar`, `stacked` or `scatter` chart whose x is numbers or dates. Dragging across it (pinching on the iPhone) draws a band with the range's ends in words, and letting go picks the range: the instance draws the chart again with just the points in it, its ticks and their words worked out for the range, and a Reset at its top right lets it go. A bare `brush` narrows that chart alone; `brush="name.field"` filters the data `name` to the range for the whole view, as a pick does. With logic, `onBrush` hears `{from, to}`, the ends as the data has them, or null for Reset, and `range={…}` shows Reset while it's set.
- A `heatmap` or a `sparkline` can't be picked or brushed. An older app draws the chart without them.

## Maps

A `map` shows places: markers with labels, a route between them and an area. The agent gives where they are, and loom draws the map, in its grey look, dark in the dark.

```html
<map markers={[
  {"lat": 67.9326, "lon": 13.0885, "title": "Reine", "icon": "bed"},
  {"place": "Nusfjord", "title": "Lunch", "icon": "utensils", "tone": "apricot"},
  {"lat": 68.2342, "lon": 14.5683, "title": "Svolvær", "icon": "ship"}
]} route={[[67.9326, 13.0885], [68.0364, 13.3483], [68.2342, 14.5683]]} />
```

| Attribute | |
|---|---|
| `markers` | Each `{lat, lon}` or `{place}`, with `title` (or `name`), `icon` (Lucide's names), `tone` (a colour, `accent` otherwise), and without logic `action` (`reply`, `agent`, `open` or `copy`) and `value` (the title otherwise). 500 at most |
| `data` | The markers from a `<data>`'s rows instead ([Live data](#live-data)): each row with `lat` and `lon`, or `place`, and the same fields |
| `route` | A line through points, each `[lat, lon]`, in the agent's colour |
| `area` | A shape through points, each `[lat, lon]`, filled faintly in the agent's colour |
| `place`, `lat`, `lon`, `zoom` | Where it's centred, and how near (0, the world, to 18). Without them it fits its markers, route and area |
| `onPick` | With logic, the handler a press on a marker goes to, with the marker as it was given |

- **A place by name** (`"place": "Nusfjord"`) is found by the instance with Open-Meteo's geocoding, and kept, so each is asked for once. The map is drawn as a grey box until its places are found. A marker whose place isn't anywhere is left out. A view's maps find 20 places by name at most; give the others `lat` and `lon`.
- **Labels** stand over their spots, each with its icon in its tone, pointing at a small square on the spot. A map with more than 12 markers shows only the squares, and a press on one shows its label.
- **The person moves it**: a drag pans; Ctrl or ⌘ with the wheel, or a pinch, zooms; a double press zooms in. The wheel alone scrolls the chat past it.
- **The tiles** are Protomaps' vector tiles of OpenStreetMap, which the desktop and the web draw themselves: the desktop's come through the instance, which keeps them ([protocol.md, "Map tiles"](../protocol/protocol.md#map-tiles)), and a web page fetches them from `tiles.loom.rip`. The iPhone draws the system's map, muted, with the same labels, route and squares. Every map says `Protomaps © OpenStreetMap` in its bottom-left corner, linked, and the iPhone's has the system map's own credit.
- **A map is as wide as its place** and 288 px tall, or as its classes say (`h-64`). A map makes a view Weft 2.

## Interaction without logic

Most interaction needs no script:

- `tabs` and `segmented` with `for` show the part picked; `details` opens and closes; `tooltip` shows on hover; `scroll` scrolls; `hover:` and `pressed:` restyle. Each app keeps which tab is picked as its own, for that device. None of these goes to the instance.
- **Filters on data**: a `select`, `segmented` or `input type="search"` with `filter="name.field"` filters the data `name` by its value, for every chart and table that shows `name`: `<segmented filter="sales.region"><option>All</option><option>EU</option><option>US</option></segmented>`. An empty option, or `All`, shows every row; a search keeps the rows whose field has its words. `sort` on a table's `th`, or on a `table data="…"` for all its columns, sorts by that column when it's clicked, and again for most first. The instance draws the view so for that app alone (`view.filter`), from the data the view keeps: at once on a desktop instance, one round trip on a server. It's that device's own view of it, kept by the app, never by the view, and the person's other devices don't see it.
- **Charts filter too**: `pick="name.field"` by the bar, slice or point pressed, and `brush="name.field"` by the range dragged across ([Picking and brushing](#picking-and-brushing)). `zoom` on a drawing or a picture zooms and pans it in the app alone ([Zoom](#zoom)).
- **Buttons and forms with an `action`** go to the instance once ([Actions](#actions)).

## Logic

A view can carry TypeScript, for what needs real logic: a calculator, a game, a filter that computes, a timer. It runs sandboxed on the instance, never in the apps, and only ever changes its own view.

```html
<view title="Tip">
<script>
  export const state = { bill: 640, tip: 15, people: 2 }

  export default function View() {
    const each = (state.bill * (1 + state.tip / 100)) / state.people
    return (
      <col class="gap-3 p-4 rounded-card bg-raised">
        <input type="number" value={state.bill} onInput={(v) => (state.bill = v)} />
        <segmented value={state.tip} onChange={(v) => (state.tip = v)}>
          <option value={10}>10%</option><option value={15}>15%</option><option value={20}>20%</option>
        </segmented>
        <text class="text-3xl font-semibold tabular-nums">{each.toFixed(0)} kr each</text>
      </col>
    )
  }
</script>
</view>
```

- **The model.** A view with logic is a `<view>` whose content is one `<script>`. The script is a TypeScript module with JSX. Its `state` export is the view's starting state, an object of JSON; its default export is a function that gives the view's content as Weft, written in JSX with Weft's elements, classes and components. Event handlers (`onClick`, `onInput`, `onChange`, `onSubmit`, `onPress`, `onToggle`, and the pointer's and keys' below) change `state`, and the view draws again. `export function every5s()` (or `every500ms`, `every2m`, `every1h`, `everySecond`, `everyMinute`, `everyHour`) and `setInterval` give timers. `export const computed` and plain functions compute. `data` is the view's bound data ([Live data](#live-data)), read-only, and `props` its component's props.
- **Where it runs.** On the instance, in Deno, which loom already fetches for Code Mode ([docs/acp.md, "Code Mode"](acp.md#code-mode)): one Deno for the instance's views, each view a Worker of its own with no permissions, started when someone has the view on screen and stopped a minute after no one does. Its state is kept with the view, so it picks up where it was, and on every device the person has it open: state is the view's, not a device's.
- **What the person does** goes to the instance as one event (`view.event`: the handler and its value); the Worker runs the handler, draws again, and the instance checks the new tree as it checks any view and sends what changed. On a desktop instance that's a millisecond or two; on a server, one round trip. What has to be instant (hover, tabs, filters, a `details`) needs no script ([Interaction without logic](#interaction-without-logic)). A field's typing shows in the field at once, and its `onInput` is sent at most every 50 ms.
- **Frames.** `requestAnimationFrame(fn)` calls `fn(t)` before the next drawing, `t` in ms since the view's Worker started, and `cancelAnimationFrame(id)` stops it, for what's a simulation rather than an animation: a game's physics, the game of life. Frames run only while someone has the view on screen, at most 60 a second, and the next waits until the instance has taken the last drawing, so a slow view runs slower rather than queueing. Each frame has the 100 ms an event has. What frames and timers draw goes to the sessions watching the view as `view.frame`, a delta the apps draw and nobody keeps: at most 60 a second to a session on the instance's own computer (the desktop's own instance) and 30 to others, the newest always. The view's message keeps it as it is, and `view.changed` goes out with the newest, at most once a second, so a ticking view keeps one event a second, not one a tick, and a device that was away catches up; an app from before `view.frame` has `view.changed` ten a second instead. What the person does still goes out as `view.changed` at once, but for a pointer move, hover or wheel whose drawing changes only what the view's nodes show (their style, their words, their drawings): that goes as `view.frame` too, to the session it came from at once and to the others watching as a frame's would, so a drag paints at the display's rate without a kept event for each move. One that adds, takes away or otherwise changes a node, a move from a session that doesn't take frames, and one in an app open on its own still go as `view.changed`. Motion that has to be smooth is the apps' to play, as transitions and keyframes ([Transforms and motion](#transforms-and-motion)), not a frame's.
- **Its whole reach.** The script has its state, its data, its props, `Math`, `Date`, `Intl`, `JSON`, `crypto.getRandomValues` and `crypto.randomUUID`, `structuredClone`, timers (`setTimeout`, `setInterval`, at most every 50 ms, which run only while someone has the view on screen) and frames (`requestAnimationFrame`, `cancelAnimationFrame`), `console.log` (kept as the view's log, which `preview_view` shows the agent), and `act(action, value)`, which calls one of the view's declared actions ([Actions](#actions)) and resolves with what came of it. It has no network (`fetch`, `WebSocket`, `EventSource` and `XMLHttpRequest` aren't there, and the Worker has no permission to reach anything), no files, no environment, no programs, no imports but Weft's own types, no `eval` of strings from outside the script, and no way to the app, the instance or another view. The Worker is Deno's with `permissions: "none"`, and the prelude takes away what a Worker has that a view doesn't need.
- **The person's clock and language.** A script runs in the time zone and language of the device that has the view on screen, or, when none has, of the person's newest device: `new Date()`, `Date`'s local getters, setters and constructor, `Date.parse` of a time without a zone, `toLocale…String()`, and `Intl`'s formatters given no zone or locale. So a clock on a server in UTC shows Oslo's time, a habit tracker's day turns over at the person's midnight, and `(1234.5).toLocaleString()` is "1 234,5" for someone writing Norwegian. `timeZone` (`Europe/Oslo`) and `locale` (`nb-NO`) say which, for what the script works out itself. When another device comes to have it on screen, or the one that has it moves, the view draws again on that one's. Deno reads `TZ` once for every view, so the prelude gives each Worker a `Date` that works out its local fields in its own zone, and sets `Intl`'s defaults to its zone and locale; each device says its zone and language in `hello` (`tz`, `locale`).
- **Pointers, wheels and keys.** Any element takes `onPointerDown`, `onPointerMove` (while it's pressed: a drag), `onPointerUp`, `onHover` (the pointer over it unpressed; null when it leaves), `onWheel`, `onKeyDown` and `onKeyUp`. A pointer's value is `{x, y, id, kind, buttons, shift, alt, ctrl, meta}`: `x` and `y` in the element's own pixels from its top left, or in a `canvas`'s or an `svg`'s `viewBox`; `id` tells fingers apart on the iPhone; `kind` is `mouse`, `touch` or `pen`. A wheel's is `{x, y, dx, dy, …}`, and a key's `{key, code, shift, alt, ctrl, meta, repeat}`, as the web names them. A press keeps its pointer: its moves and its letting go come to it wherever they are, and the chat doesn't scroll under it. Keys go to a view once the person presses inside it, until they press elsewhere or press Escape, to the element pressed last with a key handler or its nearest one above. The app keeps its own shortcuts and typing in a field. Moves, hovers and wheels go at most once a frame for each pointer, its newest kept, a wheel's turns added up.
- **Limits.** 100 ms of time for each event, timer or frame, 32 MB of memory, state of 256 KB, a tree of 5,000 nodes, 30 events a second, and 60 moves, hovers and wheels a second, the newest of each pointer held while the one before runs or the rate is full. A view that goes past one stops, shows its last tree with a quiet "This view stopped: it took too long", and the agent is told why at the start of its next turn in that chat, as `read_view` says it.
- **Its types.** Weft's elements and their props have TypeScript types (`weft.d.ts`, from the same tables the instance checks against), which Deno checks before the first run, so a mistyped prop is a mistake the agent sees with its line, not a broken view. Not yet: for now a script runs without a check, and a mistake shows when it runs, with its line, as one that throws does.

## Actions

What a view can make happen outside itself is a short list, each declared on the `<view>` (`actions="reply agent open"`) and checked again by the instance when it's called. A view that calls one it didn't declare is refused.

| Action | What it does | How |
|---|---|---|
| `reply` | Sends words as the person's answer, as a choice card's tile does: the view keeps it, locked ([Answers](#answers)), and the agent gets the words | `<button action="reply" value="Book the second one">`, a `form action="reply"` (its fields, one a line, "Size: Large"), or `act("reply", text)` |
| `agent` | Tells the agent something without a message from the person: the chat shows one quiet line ("Pressed Approve"), and the agent is woken with the value as JSON. A form sent with it is the view's answer too. From a script, with a name, it wakes that agent to play ([Agents that play](#agents-that-play)) | `<button action="agent" value={{"approve": "pr-418"}}>Approve</button>`, `act("agent", value)`, `act("agent", value, "Juniper")` |
| `open` | Opens an `https` address in the person's browser, on their click only | `<a href>`, or `act("open", url)` from a click's handler |
| `copy` | Puts words on the clipboard of the device pressed on, or a picture of an element or the whole view ([Export](#export)) | `<button action="copy" value="…">`, `act("copy", text)`, or `act("copy", {node: "art"})` |
| `export` | Keeps a picture or a PDF of an element or the whole view as the person's file ([Export](#export)) | `act("export", {node: "art", name: "my art"})` from a click's handler |
| `rows` | Adds, changes or deletes rows of a shared table the view binds with `write` ([Live data](#live-data)), as the view's agent; the change shows in the view at once | `act("rows", {table, set, where})`, as a kanban moves a card, or `<button action="rows" value={{"table": "tasks", "set": {"state": "done"}, "where": {"id": 4}}}>`. `{table, set}` adds a row, `{table, where, delete: true}` deletes, `{table, rows}` adds several |
| `routine` | Runs one of the agent's routines now | `<button action="routine" value="Morning brief">` |
| `remind` | Notifies the person later, though no one has the view on screen; pressing the notification opens the view ([Reminders](#reminders)). `unremind` and `reminders` come with it | `<button action="remind" value={{"in": "10m", "text": "Tea's ready"}}>`, `act("remind", {every: "day", at: "20:00", text: "Log today's run", id: "habit"})` |
| `fetch` | Fetches from an https address on a host the person said yes to, from a script only ([Fetch](#fetch)) | `act("fetch", url)`, `act("fetch", {url, method: "POST", body, headers, as})` |
| `tool` | Calls a tool of its agent's MCP servers that the view names in `tools`, from a script only ([Tools](#tools)) | `<view actions="tool" tools="acta.list_tasks acta.update_task">`, `act("tool", {tool: "acta.list_tasks", args: {board}})` |

- An action from a press is the person's: `open`, `copy`, `export`, `reply` and `remind` work only from their click or key, never from a timer, and so does a `tool` that changes anything.
- `reply` and `agent` count as the person's turn: they wake the agent once, and a view can't send more than one a second.
- A button's `confirm="Delete all three?"` asks first, in place: loom draws the row the button is in as the question, Cancel and the button's own words, which the view can't draw over.

### Forms

```html
<form action="reply">
  <label>Email<input type="email" name="Email" required /></label>
  <label>Coming<radio name="Coming" required error="Say if you're coming"><option>Yes</option><option>No</option></radio></label>
  <label>Food<select name="Food" multiple><option>Vegetarian</option><option>Nut allergy</option></select></label>
  <button type="submit" variant="primary">Send</button>
</form>
```

- **Checks.** A field says what it must be: `required`, `minlength` and `maxlength` (in characters), `pattern` (a regular expression the whole value matches), and `min`, `max` and `step` for a number or a date. Its type is a check too: an `email` is an email address, a `tel` a phone number, a `url` an `http` or `https` address, a date one ISO writes, a pick one of its options. `error="…"` says what's wrong in the field's own words, in place of loom's ("Fill this in", "At least 3 characters").
- **The instance checks a form before it goes**, sent with `reply` or `agent`, or to a script's `onSubmit`. If a field is wrong, nothing is sent: the device that sent it shows each wrong field's words under it, after an alert mark in the bad colour, and draws the field with its `invalid:` variant, a red border by default. The words go once the field changes. The agent hears nothing of it, and the person's other devices don't show it.
- **A reply's lines** say a list as its picks, "Food: Vegetarian, Nut allergy", and a range as its two days, "Stay: 2026-12-19 – 2026-12-22".

### Answers

A view without logic answers once ([docs/agents-that-do-things.md](agents-that-do-things.md#an-answer-stays-on-its-card)). A press of a `reply` button, or a form sent with `reply` or `agent`, is the person's answer, and the chat shows it in the view rather than as a message of theirs:

- **The view locks.** The button pressed stays marked, with a check; the other buttons that reply or send go quiet and press no more; a form's fields keep what was sent and take no input, and its submit button becomes "✓ Sent · 14:02", on the clock of the device that answered. A reply button's row gets that line too. The instance does it, in the tree it sends (weft-ir.md, `answered`), so every app draws it the same.
- **The agent gets it as text**: the words, or a form's fields one a line by name ("Size: Large"), with a line saying it's the person's answer from that view, which shows it locked. A form sent with `agent` wakes it with the values as JSON, as before.
- **To ask again**, show a new view, or change this one with `update_view`, which makes it afresh, unanswered. Buttons with `agent`, `open`, `copy`, `rows` or `routine` don't answer, and stay as they are. A view with logic answers through its script: its `reply` goes as the person's answer with nothing locked, and the script draws what it likes.

## Live data

A view can show the person's data and change when it does, without waking the agent.

```html
<data name="sales" table="sales" where={{"year": 2026}} order="-day" limit="400" />
<chart type="area" data="sales" x="day" y="total" />
```

- `<data>` binds a name to rows of one of the person's [shared tables](agents-that-do-things.md#shared-tables), read as the view's agent would read them: `table`, `where` (fields equal to values), `order` (a field, `-` for newest first), `limit` (1,000 unless it says, up to 10,000), `fields`. Each row is its fields and its `id`, the row's number, which `rows` uses. `write` lets the view's `rows` action change that table. A table the agent can't read, or that isn't there yet, is a mistake in the view, as a class that isn't one is; one with no rows yet draws its charts and tables empty.
- **Updates come by themselves.** When the table's rows change (an agent writes them, a routine run does, the person does, the view's own `rows` action does), the instance reads the binding again and sends the view's new data, and its charts, tables and logic draw again. No agent turn. A burst of writes draws it at most once a second.
- **The agent can update a view by its id** with `update_view`: new data (`data: {name: rows}`, by name, the rest staying), a new `state`, or a whole new source, in any turn, in the chat it's in. A routine run of the same agent can too, in its own chat or the agent's chat with the person, which is how a morning dashboard fills itself in.
- **Inline data** (`data={[…]}` on a chart or table, or `<data name="x" rows={[…]}>`) is kept in the view, and changes only by `update_view`.
- What a view shows from a table is in its block when it's kept, so it reads offline and in an export as it last was.

### Tables the person changes

```html
<data name="items" table="groceries" write />
<table data="items" columns="item qty aisle got" edit options={{"aisle": ["Fruit", "Dairy", "Bakery"]}} add="Add an item" delete confirm="Delete this item?" />
```

- `edit` lets the person change the columns it names (`edit="item qty"`), or every column. A cell shows its words until it's pressed, then the field its column takes: a list of choices for a column `options` gives them, a check box for true or false, which is written at once, a number, a date or a time for a column of them, and words for the rest.
- **Keys go as a spreadsheet's.** Tab and Shift+Tab move across, Enter and the arrows down and up, Shift+Enter up, and Escape puts the cell back as it was. A change is written when the person leaves the cell or presses Enter.
- `add` puts an empty row at the foot, its first cell saying `add`'s words ("Add a row" when it says none), and a change there adds a row. `delete` puts a quiet × at the end of each row, which deletes it; `confirm` asks first, as a button's does.
- **Without logic**, a change is the view's `rows` action on the table its `<data>` binds, which needs `write`. **With logic**, `onEdit={(row, field, value) => …}` hears each change instead, and `onDelete={(row) => …}` each ×: `row` is the row itself, from the table's `data`, or null for the row that adds one. The script changes its state, and the table draws again.
- A view whose table changes is Weft 2.

## Apps

A view the person wants to keep becomes one of their apps: the drum machine Biscuit made, the packing list Juniper keeps.

- **`save_view`** (`id`, `name`, `icon`?, `place`?) keeps one of the agent's views in this chat as the person's app, by `name` ("drum machine", 60 bytes at most, one a name), with a Lucide `icon` (`app-window` when left out): its source, its state, its data and its bindings, who made it and when. The view it was saved from becomes the app, open in its reply. Saving a view that's an app already renames it. A person keeps 200 apps at most.
- **The person saves one too**, from the view's menu: Save as app…, after Copy as picture and Save as picture…, on a view that isn't an app already. On the desktop the menu becomes a small form where it was, the name (the view's title, selected) and Save; on the iPhone it's the system's alert with the name in a text field. Saving keeps it at once, with no agent's turn: the icon is the first word of the name that's a Lucide icon ("drum machine" is a drum), or `app-window`, and the chip goes right after the view.
- **The chip.** The reply that saved it gets an `app` block, placed as a card is, at the end unless `place` says: the app's icon in the agent's colour and its name, which opens it.
- **One state, wherever it's open**: in the reply it was saved in, in any agent's reply that opens it, a reply still being written too, on its own, and on every device. One Worker runs an app with logic, kept by the app and not by a message, so a press anywhere changes it everywhere; an app without logic changes everywhere with its tables' rows and kept fields. Each reply it's open in keeps it as it is now, the newest 50 of them, and a chat opened later shows it so. Its pictures by address are fetched once for the app and shown in every place it's open.
- **Other agents** open it with `show_view({app: "drum machine"})` (its name or id), which puts it in their reply with its state, live; `list_apps` gives each app's id, name, icon, the view's title, the agent that made it, when and whether it has logic. `update_view` with the id of a view open from an app changes the app, wherever it's open. `remove_app` (`app`) takes one away once the person says yes, and the views it was open in stay as they were, no longer the app.
- **The person opens it from anywhere.** On the desktop, Ctrl+K finds the person's apps under Apps, and an app opens in the panel beside the chat, as the browser does, with the chat as it was; from there it goes to a small window at the chat's corner or big over the window. The desktop remembers the app left beside each conversation on this device. Closing the panel clears that choice. If the saved app is gone, no other app takes its place. On the iPhone, the agents list's search finds apps first, by their name or their view's title, then agents by name, and an app opens in a sheet sized to it, over the chat or the list, with its icon and name over it, the agent that made it and Full height in its menu, and Close; a tap on its chip opens the same sheet.
- **On its own, it works as in a reply.** Its filters and sorts are that device's, kept by the app, apart from each reply it's open in. A reply button sends its words as the person's message in the chat the app was saved in, which opens: beside the app on the desktop, under the sheet on the iPhone.
- **Listed in Settings.** On the desktop, Settings › Skills has tabs, Skills and Apps with how many, as Spools has; Apps is a grid of cards, each the app drawn small over its icon, its name and who made it, with Open and Remove when the pointer's on it, and Remove asks in the card first. On the iPhone, Settings › Apps lists them, each with its icon, its name and who made it; a tap opens its sheet, and a swipe's Remove asks first with the system's confirmation. A removed app's views stay as they were where it was open.
- IR: a view open from an app has `app` ([weft-ir.md](weft-ir.md#the-view)). Protocol: the `app` block, `app.save`, `app.list`, `app.open`, `app.close`, `app.remove`, `app.changed` and `app.removed` ([protocol.md, "Apps"](../protocol/protocol.md#apps)).

## Data from outside

A view still has no network. The instance reads for it, on the terms its `<data>` declares, and only while someone has it on screen.

```html
<data name="wx" source="weather" place="Voss" />
<data name="rates" url="https://api.example.com/rates.json" pick="items" every="5m" />
```

- **The weather.** `source="weather"` with `place` (a place's name), or `lat` and `lon`, is the forecast there, a row an hour for two days, from MET Norway's Locationforecast, the place found once by its name with Open-Meteo's geocoding. Each row is `{time, day, hour, temp, feels, precip, snow, wind, gust, cloud, symbol, icon, now}`: the time on the place's clock, its weekday and hour, °C, the wind chill, mm, cm of snow, m/s, the cloud in percent, MET's symbol, a Lucide icon for it, and whether it's this hour. `data.NAME_place` is the place found and `data.NAME_credit` who to credit ("MET Norway"), which a view shows, small. It needs no yes: it says nothing of the person but a place.
- **An address.** `url` is JSON or CSV at an https address on a public host, 1 MB at most, read within 5 seconds, with no cookies or secrets. A redirect isn't followed, since the person's yes is for that host alone. `pick` is the path to the list of rows in JSON, by dots (`data.items`); CSV is a row a line under its names, its numbers as numbers. An address is read only once the person has said yes to its host for the view's agent. Until then the view draws without it, and the apps show a tab hanging from its bottom edge with the host, how often, **Allow** and **Not now**. A yes is kept for that agent and host; Not now, for that view.
- **How often.** `every` (`90s`, `5m`, `2h`) says how often it's read again: the weather every 30 minutes unless it says, 10 at least, and an address every 15 minutes unless it says, a minute at least. Each place or address is read once for every view that shows it, again only while one of them is on screen, as often as the one on screen that wants it most often says, with loom's own User-Agent, which names loom and loom.rip and never the person.
- **A read that fails** keeps the rows it had, and the view's `data_errors` says why, by name, for the agent (`read_view`).
- **From an agent.** `update_view` with `data` stays the way an agent or a routine feeds a view what loom doesn't read itself.

## Fetch

A view's script can look things up as the person goes, as a dictionary or a currency converter does, without waking its agent (the gallery's `dictionary`).

```tsx
// <view actions="fetch">
const found = await act("fetch", `https://api.dictionaryapi.dev/api/v2/entries/en/${word}`)
const sent = await act("fetch", { url: "https://api.example.com/notes", method: "POST", body: { text }, headers: { Authorization: { secret: "EXAMPLE_TOKEN", prefix: "Bearer " } } })
```

- **What it asks.** A GET, or a POST with `body` sent as JSON, to an https address on a public host, as an address in `<data url>` is read: 1 MB at most, within 5 seconds, with loom's own User-Agent and no cookies, and no redirect followed. `as` says what it resolves with: `json` (the default), `text`, or `rows`, the list at `pick` of JSON or CSV's rows, as `<data>` gives them. A host that answers anything but 2xx rejects, saying so ("api.dictionaryapi.dev answered 404").
- **The person's yes.** It goes only to a host the person said yes to for the view's agent, the same yes `<data url>` has. A fetch to one without it waits on them, and the view's tab asks, the host and "as it's used", **Allow** and **Not now**: a yes sends it, and every other fetch of that agent's views waiting on that host; Not now rejects it, for that view, and its later fetches there are refused at once.
- **A secret in its headers.** A header is text, or one of the person's secrets by name, `{secret, prefix}`, as `fetch_with_secrets` takes it. One goes only to a host the person allowed it in calls to for the view's agent (`ask_secret`'s `{"in": "calls", "host"}`); the instance puts it in, and hides it in what comes back, so the script never sees it.
- **30 a minute** for a view, and as many waiting on the person at once. A fetch still waiting when the view's Worker stops goes with it, and so does its ask on the tab.

## Tools

A view's script can call tools of its agent's MCP servers, as a board you move cards on or an inbox you triage does, without waking its agent for each press.

```tsx
// <view actions="tool" tools="acta.list_tasks acta.update_task">
const { tasks } = await act("tool", { tool: "acta.list_tasks", args: { board: "aaen-studios/loom" } })
await act("tool", { tool: "acta.update_task", args: { board: "aaen-studios/loom", task: id, status: "done" } })
```

- **Only what it names.** `tools` on the `<view>` names each tool as its server and the tool, 20 at most; a script calls no other. Each is one of the agent's own MCP servers, reached over HTTP; a secluded agent's views reach none.
- **As the agent runs it.** The instance calls it as the person, under the same rules as the agent's calls in a script (docs/acp.md, "Code Mode"): the person's rules first, then the agent's permission mode, a tool marked `readOnlyHint` as a read and the rest as other. One the mode asks about asks the person on an approval card in the view's chat, under the view's title, while the script waits, and a no rejects. While they're asked about a tool, the view's other calls of it are refused; a view that isn't in a chat, as an app opened on its own, can't ask, so the call is refused; and a question still open when the view's Worker stops goes with it. One that sends as the person goes only where one of their rules allows it, since a view has no reply to put a draft in.
- **Reads and changes.** A tool that only reads can be called any time the view is on screen. One that changes anything only from the person's press. 30 calls a minute for a view. Each call is in the activity log, from the view.
- **What it gives** is the tool's structured content, or else its text, parsed when it's JSON, as in a script; a tool that fails rejects with what it said. What the server was given from the person's secrets is hidden in both.

## State without a script

`keep` on a `<view>` without a script keeps its fields: each `input`, `select`, `segmented` and `toggle` with a `name` keeps what the person sets in the view's `state`, on the instance, and every device of theirs shows it.

```html
<view title="Cabin packing" keep>
  <toggle name="boots">Boots</toggle>
  <toggle name="torch">Head torch</toggle>
</view>
```

- The apps send each change (`view.keep`). The instance keeps it and sends the view, one rev on, to every device, with the field's value in its tree.
- A field in a `form` is sent with the form, not kept. A view with a script keeps its own state, so `keep` on one is a mistake.
- `read_view` gives the agent its state, and `update_view`'s `patch` sets some of it, keeping the rest.

## Agents that play

A view can name other agents of the person's that may act on it, besides its own, and wake them to play.

- **`agents="Juniper"`** on a `<view>` names them.
- **The view wakes an agent** with `act("agent", value, "Juniper")` from its script: that agent is woken with a quiet turn, as a watch wakes one, in the view's chat when it's that agent's, otherwise in its own newest. Its prompt says which view woke it (its id, title, message and state) and gives `value`. Its reply is kept only if it writes words. The view's own agent is woken the same way, by its name, and each agent at most once a second.
- **An agent plays** with `view_call` (`id`, `fn`, `args`, `message`): the instance calls the function `fn` the script exports with `args` and, last, `{agent}`, the agent's name, and answers with what it returned and the state after. One that throws answers with why. An agent the view doesn't name, or a function it doesn't export, is refused.
- **An agent reads it** with `read_view` (`id`, `message`): its title, `rev` and `state`, its data's names and sizes, `data_errors`, what waits on the person's yes, the agents it names, and its logic's log and why it stopped.

So noughts and crosses between Moss and Juniper is one view in Moss's reply (the gallery's `noughts-agents`): its script keeps the board and whose turn it is, each move wakes the other with `act("agent", …)`, and each plays with `view_call`.

## Reminders

A view can remind its person later, as a pomodoro, a tea timer or a habit tracker does, though no one has it on screen (the gallery's `pomodoro`).

- **Setting one.** `act("remind", {in, text, id})` from a press, or `<button action="remind" value={…}>`. `in` is how long from now (`90s`, `25m`, `2h`, `1h30m`, `2d`, or seconds as a number); or `at`, a time: `"20:00"` is the next 20:00 on the person's clock, `"2026-12-24T18:00"` a day and time on it, and `"2026-12-24T18:00+01:00"` one with its own zone. `every` (`day`, `weekday` or `week`) with `at` comes again at that time, a weekly one on the weekday it first comes. `text` is what it says, 200 bytes at most. `id` names it, 40 bytes at most, `r1`, `r2`… when it's left out; setting one with an id the view has already moves that one. It resolves with the reminder as the view sees it, `{id, at, every, text}`, `at` in Unix ms.
- **Stopping and listing.** `act("unremind", id)` stops one, and resolves with whether there was one; `act("reminders")` gives them all, soonest first. Neither needs a press.
- **When it comes**, the person is notified as an agent's `notify` is: the agent's name and the view's title, then its words, in the activity log too. Pressing the notification opens the view in its reply, or the app it's of on its own. A view notifies once a minute at most, and one due sooner waits its turn. One that comes once is gone then; one with `every` is set for its next time.
- **`onReminder`.** A script that exports `onReminder(r)` has it called with the reminder when it comes, in a Worker started for it when no one has the view on screen, so a pomodoro moves on to its break off screen. It can't set another from there, since only a press can.
- **In the apps.** The view's menu has Reminders: each one with its words and when it comes ("Now" once its time has come and its notification waits its turn), which the person stops with × on the desktop or a tap on the iPhone, whatever the view declares.
- **Limits.** 20 a view, 200 a person, a year ahead at most. A view that's gone, or an app that's removed, takes its reminders with it; a view saved as an app gives them to the app.
- IR: a view with reminders has `reminders` ([weft-ir.md](weft-ir.md#the-view)). Protocol: `view.changed`'s `reminders`, `view.unremind`, and the `notify` event's `message`, `view` and `app` ([protocol.md, "Views"](../protocol/protocol.md#views)).

## Sound

A view can make sound: loom's drums, a person's sound files and voices the app makes, played once or in time by a sequencer.

```html
<sound name="kick" src="drum:kick" />
<sound name="blip" synth={{"wave": "square", "note": "E5", "attack": 0.004, "decay": 0.12}} />
<sound name="pad" src="loom:file/9c1e…" volume="0.6" />
<sequencer name="beat" bpm={102} swing={state.swing} playing={state.playing}
  tracks={[{"sound": "kick", "steps": "x.x.....x.x....."}, {"sound": "snare", "steps": [0,0,0,0, 1,0,0,0, 0,0,0,0, 1,0,0,0]}]} />
<box step="beat 3" class="bg-raised-2 current:bg-active current:scale-110" />
<button sound="blip" haptic="light">Blip</button>
```

- **`<sound>`** names a sound. `src` is one of loom's drums (`drum:kick`, `snare`, `hat`, `openhat`, `clap`, `rim`, `tom`, `cowbell`, `shaker`, `crash`) or a person's file (`loom:file/…`: a WAV, MP3, OGG, FLAC or M4A, 10 MB and 60 s at most). `synth` is a voice the app makes: `wave` (`sine`, `square`, `saw`, `triangle`, `noise`), `freq` (Hz) or `note` (`"A4"`), `attack`, `decay`, `sustain`, `hold`, `release` (seconds; sustain a level), `to` and `glide` (a slide to `to` Hz over `glide` seconds), `filter` (`{"type": "lowpass" | "highpass" | "bandpass", "freq", "q"}`) and `volume`. `volume` on the sound scales it.
- **Loom's drums** are WAVs made once by `scripts/weft_drums.calx` into `design/sounds/weft/`, and every app carries them, so they sound the same everywhere.
- **`<sequencer>`** plays sounds in time, in the app, against its audio clock, to the sample: `bpm` (20 to 300), `steps` to a bar of four beats (16 unless it says, 64 at most), `swing` (0 to 0.5: every second step late by that much of a step), `playing`, `volume`, `loop` (true), and `tracks`, each `{sound, steps, volume?, pitch?}`. A track's `steps` are numbers from 0 to 1 (how hard), true and false, or a string of `x` and `.`. `pitch` is in semitones. A change (a step toggled, the tempo) plays from the next step; `playing` turning true starts the bar.
- **The playhead.** A node with `step="beat 3"` has the variant `current:` while the sequencer `beat` plays step 3 (counting from 0). The app works it out from its audio clock less the output's latency, so the light and the sound land together.
- **A press** plays a sound at once in the app: `sound="kick"` on a pressable node. `haptic="light"` taps on the iPhone as it's pressed (`light`, `medium`, `heavy`, `soft`, `rigid`, `select`, `success`, `warning`, `error`); the other apps ignore it.
- **In logic**, `play("blip", {volume, pitch, at})` plays a sound once on the devices that have the view on screen (`at` in ms from now, 60 s at most), and `stop("blip")` stops it (`stop()` stops them all). At most 60 a second; the rest are dropped.
- **At most** 32 sounds, 4 sequencers of 8 tracks, and 32 voices sounding at once in a view.

### When it plays

- **Only after the person's press** in that view, on that device. Until then a sequencer keeps its clock and lights its playhead silently, and `play` does nothing.
- **It stops** while the view is off screen, the app is hidden or in the background, the person mutes it, or Views can play sound is off.
- **The chat's header** has a chip while a view in the chat plays: a speaker and level bars in the agent's colour that move with the sound. Pressing it mutes every view playing in the chat, and again lets them sound.
- **Settings › Notifications and sounds › Sounds** (the iPhone's Settings › Sounds) has **Views can play sound**, on, under Volume. The app's volume applies.
- **The iPhone** plays through an ambient audio session, so the ring switch silences it and it mixes with other audio.

### Audio and video

`<audio>` and `<video>` play a person's file in the view with loom's own player, the same on the desktop, the iPhone and loom.rip.

```html
<audio src="loom:file/03231ab3…" loop />
<video src="clips/voss.mp4" poster="pictures/voss.jpg" loop />
<video src="loom:file/5306de9f…" autoplay loop controls={false} fit="cover" class="aspect-square" />
```

- **The file** is `src`: one of the person's files (`loom:file/<sha256>`), or a path in the agent's folder or the shared folder (`clips/voss.mp4`, an absolute path in one, or a reply's link to the agent's own file, `loom:file/<agent>/<path>`), read once the view is shown and kept as the person's file. A sound is a WAV, MP3, M4A or FLAC, or a video's sound; a video is an MP4, MOV or M4V (H.264 or HEVC). 64 MB at most. `show_view` and `update_view` say which can't be played and why, and one that can't is drawn as its player with nothing to play.
- **A sound** is a row: a round play button, its waveform as the scrubber (the played part in ink, the rest faint) and the time. `loop` plays it round again.
- **A video** is its picture with a bar under it, never over it: play and pause, the scrubber, the time, volume and full screen. Pressing the picture plays or pauses it too. `poster` is a picture shown until it first plays, as an `img`'s `src` is; `fit` is `contain` (the default), `cover` or `fill`; its picture is 16:9 unless its classes give it another shape (`aspect-square`, `aspect-[4/3]`) or a height. `controls={false}` leaves the bar off, for a picture that plays by itself with `autoplay` and `loop`. A phone's video kept on its side is shown upright.
- **When it plays** follows sound's rules: once the person presses its play, and only while its view is on screen and the app is in front; off screen it pauses where it is. `autoplay` lets a video play by itself on screen, muted. A video is muted until its volume is pressed, and a muted view, the chat header's chip and Views can play sound silence it as they do a view's sounds, while it plays on. loom.rip plays no sound: there a video plays muted, and a sound's file isn't fetched and its play starts nothing. Full screen is over the window on the desktop (Escape leaves), the system's own player on the iPhone, and the browser's on loom.rip.
- **At most** 8 a view.

## Files

A view can take the person's files: a photo, a receipt, their bank's CSV. They pick them in a file field, drop them on a box or paste them, and the view gets each as one of the person's files.

```html
<input type="file" name="receipt" accept="image/*,.pdf" />
<input type="file" accept="image/*" multiple onPick={(files) => (state.photos = files)} />
<box drop accept=".csv" onDrop={read} class="p-6 border border-dashed rounded-card">Drop your bank's CSV</box>
<box drop accept=".csv" action="agent" value="the bank export" class="p-6 border border-dashed rounded-card">Drop your bank's CSV</box>
```

- **A file field**, `<input type="file">`, is drawn as the other fields are, with a paperclip and what it takes ("Choose a photo"), or the files in it, pictures small, and × to clear them. A press opens the desktop's open dialog, the browser's, or on the iPhone a menu of Photo Library, Take Photo and Choose File, as Safari's file field has. `accept` is what it takes, types and endings (`image/*,.csv`); `multiple` lets it take more than one; `placeholder` is its words.
- **Where its files go.** In a view with logic, `onPick` hears them. Without one, the field is in a `<form>`, whose files go with what it sends, or in a `<view keep>`, which keeps them by its `name` for every device ([State without a script](#state-without-a-script)).
- **A box with `drop`** takes files dropped on it on the desktop and the web, lit in the agent's colour while one is over it; on the iPhone, a tap on it opens the file field's menu. It takes more than one unless `multiple={false}`, and `accept` as a field does. With logic, `onDrop` hears them; without, `action="reply"` or `action="agent"` sends them with its `value`.
- **Paste.** On the desktop and the web, files or a picture pasted after a press in a view go to the box that takes files nearest the press, or else the view's first. The iPhone has no paste into a view.
- **What a script gets** is a list of files, each `{file, name, mime, size, w?, h?}`: its SHA-256, its name, its type, its size in bytes, and a picture's size in pixels. `<img src={"loom:file/" + f.file} />` draws one.
- **Reading one.** `act("file", {file, as})` reads a file the view was given, one of the newest 200: as `text` (1 MB at most), `json`, `rows` (a CSV's or a JSON list's rows, as [Data from outside](#data-from-outside) reads them) or `rgba` (a PNG's or a JPEG's pixels, fit within 256 × 256, as `{w, h, rgba}`, its pixels four bytes each in a `Uint8Array`). Left out, `as` is `rgba` for a picture, `json` or `rows` for those, and `text` for the rest. It needs no declared action. Any other file is refused.
- **Without a script.** A form with `action="reply"` puts its files in the person's answer: their words name them (`Receipt: IMG_2041.jpg`), the files come with it as a message's attachments do, and the agent gets them as `file` blocks. A form with `action="agent"`, and a drop box's action, gives the agent the files as `file` blocks with the answer or the box's `value`. A kept field keeps the list.
- **The checks.** The apps upload each file as the composer does (`POST /files`) and send the list. The instance takes only the person's own uploads (`forbidden` for any other), 10 at a time, 25 MB each, of a kind the field or box takes. A picture's place is taken out of a JPEG, a PNG or a WebP, and the view and the agent get that copy. A GIF, a BMP and an SVG, which have none, go as they are. Any other picture, by its bytes whatever it's called (a HEIC, HEIF, AVIF, TIFF, RAW or JPEG XL), whose place can't be taken out, is refused (the iPhone sends its photos as JPEG).
- **Weft 2.** A view with a file field or a drop box is Weft 2's, and an older app draws its picture.

## Menus and sheets

A view can have menus, as the app's own are, and sheets over the chat for what doesn't fit in it: a form to add something, a longer edit.

```html
<button variant="ghost" aria-label="More">
  <icon name="ellipsis" />
  <menu>
    <item icon="pencil" keys="⌘R" onClick={rename}>Rename</item>
    <item icon="pin" checked={r.pinned} onClick={pin}>Pinned</item>
    <item icon="folder">Move to
      <item onClick={() => move("dinner")}>Dinner</item>
      <item onClick={() => move("baking")}>Baking</item>
    </item>
    <divider />
    <item icon="trash-2" danger confirm="Delete it?" onClick={remove}>Delete</item>
  </menu>
</button>
<row><menu context><item action="copy" value={r.name}>Copy name</item></menu>…</row>

<button sheet="add">Add</button>
<sheet name="add" title="New recipe">
  <form onSubmit={add}>…</form>
</sheet>
<sheet title="Rename" open={state.renaming !== null} onClose={() => (state.renaming = null)}>…</sheet>
```

- **A menu** in a `button` opens under it from its press. `<menu context>` in any element opens from a right click on it (a long press on the iPhone); on the desktop and the iPhone, where the view's message has a menu of its own, its items come first in that menu, then a line.
- **An item** is its words, with `icon` (a Lucide name, as `<icon>` has), `keys` (shortcut words shown at its end; they don't press it), `checked` (a check at its end), `disabled` and `danger` (in red). What it does is `onClick` with logic, or `action` and `value` without ([Actions](#actions)), or `sheet` to open a sheet. `confirm` asks first, in the menu itself. An item with items in it is a submenu, one level deep. `<divider />` is a line between items. A menu has 40 items at most, and only words and icons: nothing else of a view goes in one.
- **A sheet** is drawn over the chat, as the app's settings are on the desktop, as the system's sheet on the iPhone, sized to what's in it, and as a dialog on the web. It's its `title`, then its children, a column with gap 3 unless its classes say otherwise. A `button` or an item with `sheet="name"` opens the `<sheet name="name">`. With logic, `open` opens it, and `onClose` hears the person close it. A form sent in a sheet opened by its name closes it.
- **Only the person opens one.** A sheet opens from their press: a drawing that opens a sheet must answer a press of theirs, and one from a timer, a frame or data changing shuts it. A view's first drawing opens none.
- **Its top is loom's.** A sheet's top row is the agent's picture and the view's title, which the view can't draw over, and its ×. Escape, × and a press around it close it. When loom asks the person something (a tool's approval, a device's ask, its own popup), the sheets open close.
- **Weft 2.** A view with a menu or a sheet is Weft 2's, and an older app draws its picture.

## Dragging

The person can drag a view's things into a new order, and from one place to another: a to-do list by priority, a Kanban board's cards, a playlist, a trip's days.

```tsx
<col sortable onSort={({ from, to }) => move(state.todos, from, to)}>
  {state.todos.map((t) => <row key={t.id} class="layout">…</row>)}
</col>

<col drop="card" onDrop={(v) => (cardOf(v.id).status = "done")}>…</col>
<box drag="card" value={{ id: c.id }}>…</box>
```

Without a script, bound to a table with `write`:

```html
<component name="Todos" props="data">
  <col sortable="tasks.order"><row each="data">{item.task}</row></col>
</component>
<col drop="card" action="rows" value={{"table": "tasks", "set": {"state": "done"}, "where": {"id": "{drag.id}"}}}>…</col>
```

- **`sortable`** lets a box's children be dragged into a new order. The app lifts the one dragged and the others ease aside to make room as it moves, with nothing sent until it's let go. Then `onSort` hears `{from, to, key}`, the places it moved from and to, from 0, and the moved child's `key` where it has one; or, with `sortable="tasks.order"`, the table `tasks` binds has `order` set to the place each row takes, the places those rows had handed out again in the new order, so rows the view leaves out keep theirs (from 0 where they didn't each have their own whole number), for the rows whose place changed. Each child of a sortable that writes its table is one of its rows, made with `each` in a component, and keeps its id as it moves.
- **`drag`** (a group's name) and `value` make an element draggable to a box with **`drop`** of the same group, which lights while it's over it. Letting go there sends `onDrop` the dragged element's `value`, or, without a script, does the box's `action` (`rows` or `agent`) with its `value`, `{drag.id}` in it put in by the instance from the dragged element's (a string that's only `"{drag.id}"` is the value itself, a number staying a number). A group is letters, digits, `-` and `_`. `drop` with no group takes files ([Files](#files)).
- **How it looks.** The lifted element is drawn at the pointer, a little larger, with a shadow; in a sortable, the others ease aside to open its gap, and dragged elsewhere, it stays where it was, faded. A drop it's over lights in the agent's colour, as a box that takes files does under one ([weft-ir.md, "Dragging"](weft-ir.md#dragging)).
- **Each app does the drag itself**, at the display's rate: the desktop with a press and a move, as its sidebar's rows; the iPhone with a long press, with a tap of haptics; the web with pointers. A drag doesn't scroll the chat, but it scrolls a `scroll` when it nears that scroll's edge. Escape puts it back. An element's own press still works when it isn't moved.
- **The instance decides.** A drop names what was dropped by its node's id, and the instance checks it's in the drop's group and puts in its value; a sort names its places, and the instance writes the rows. A view's other devices see it once it's written, or once its script draws.
- **Weft 2.** A view with `sortable`, `drag` or a `drop` of a group is Weft 2's, and an older app draws its picture.

## Components and templates

### Components

A component is a piece of Weft with a name and props, used like an element:

```html
<component name="Metric" props="label value delta? tone=neutral">
  <col class="gap-1 p-4 rounded-card bg-raised min-w-36">
    <text class="text-sm text-ink-3">{label}</text>
    <text class="text-2xl font-semibold tabular-nums">{value}</text>
    <badge if="delta" tone="{tone}">{delta}</badge>
    <slot />
  </col>
</component>

<row class="gap-3">
  <Metric label="Revenue" value="412k" delta="+8%" tone="ok" />
  <Metric label="Churn" value="2.1%" delta="+0.3" tone="bad" />
</row>
```

- `props` names its props, `?` after one that may be left out, `=` before what it is otherwise. `{expr}` puts a value in text or in an attribute, `if="expr"` keeps an element only when it's true (`if="name"` when that prop was given, `if="!name"` when it wasn't), `each="expr"` repeats an element for each item of a list, or each word of words (`each="'Mon Tue Wed'"`), as `item` or the name `as="…"` gives it (an object item has `index`, `first` and `last` too, and `as="value i"` names any item's place, from 0), and `slot` is where the component's children go (`slot name="footer"` and `<x slot="footer">` for more than one).
- An expression is a prop or a path (`label`, `item.state`), a field named by another value (`item[status]`), `'words'`, a number, `a + b` (joins words), `a == b`, `a != b`, `!a`, `a && b`, `a || b`, `cond ? a : b`, or one of two helpers: `calendar(month)`, the weeks of a month (`"2026-12"`), Monday first, each a list of seven days `{date, day, out, weekend}` with the days around it filled in, or the one week a date (`"2026-12-02"`) is in; and `month_name(month)`, `December 2026`. In a JSON attribute, `{expr}` works in its strings and keys, and a string that's only `{expr}` is the value itself, so a number stays one: `value={{"where": {"id": "{item.id}"}}}`.
- A `data` prop given a `<data>`'s name is that data's rows, after the view's filters, as a chart's `data` is; a `table` prop left out is then the table that data is bound to. A component with a `value` prop left out, and `sum`, `avg`, `count` or `field`, works its value out from the view's data: `sum="sales.total"`, `avg="sales.total"`, `count="sales"`, `field="sales.total"` (its first row's), or with its own `data="sales"`, `sum="total"` and a bare `count`, written as `format` and `unit` say (`format="currency:NOK"`). That's how `Stat` adds up a dashboard's rows, and it follows the filters and the rows as they change.
- That's the whole of it without logic: a component without a script is expanded by the instance and drawn as plain elements. A component with logic has its own `<script>`, as a view does, with its own state for each place it's used (not yet).
- **Saved components** are the person's: `save_component` keeps one, made by an agent, for every agent of theirs to use by name, without defining it again. Its name starts with a capital and isn't a template's or an element's, in any case (`Table` is refused), and it must build: as `example`, a use of it the agent gives, or with each prop it needs given its own name as words. The example is kept with it, and is its example when it's published to the shop. Saving a name again replaces it and keeps the one before, which `undo` puts back (and `undo` again swaps them back). `weft_guide` gives them, with their sources, and Settings › Agents › Skills will list them, where the person can see and remove them. Every view of the person's is built with them, wherever it's built. A component in a view wins over a saved one of the same name.

### Templates

Loom ships templates, each a component written in Weft (`shared/weft/templates.calx`), for what agents show most. Each prop is words unless it says:

| Template | What it is | Props |
|---|---|---|
| `Stat` | A number with its label, change and a sparkline | `label`, `value`, `delta`, `tone` (`neutral`, `ok`, `bad`, `warn`, `accent`), `trend` (numbers), `icon`, `note`; or `sum`, `avg`, `count`, `field`, `data`, `format` and `unit` for a figure from data |
| `Stats` | A row of `Stat`s that wraps | `items`: each with `Stat`'s props |
| `Dashboard` | A header with filters, a grid of stats, charts and tables that lays itself out for the width | `title`, `note`, `stats` (as `Stats`' `items`); its children go in a grid two across from `md:` and one on a phone, and a child with `slot="filters"` goes in its header |
| `Report` | A title, a summary, sections with headings, and sources | `title`, `date`, `summary` (Markdown), `sections` (each `{title, text}`, the text Markdown), `sources` (each `{title, url, note}`); its children go after the summary |
| `Compare` | Options side by side by the same rows, the best of each row marked | `options` (the names), `rows` (each `{label, values, best}`), `best` (each row's best option by name, for rows that don't say their own), marked `text-ok font-medium` as example 4 marks them by hand |
| `Timeline` | Events down a line, each with its time, title, words and state | `items`: each `{time, title, text, state}`, the state `done`, `going`, `failed` or `waiting` |
| `Steps` | Steps of a process, each done, going or waiting | `items`: each `{title, state, meta}`, a meta of more than 24 characters going under its title; or `data`, a `<data>`'s name |
| `Kanban` | Columns of cards from a table, moved by `rows` | `data` (a `<data>` bound to a table with `write`), `status` (the field naming a card's column), `columns` (the columns' values, by spaces), `title` (the field a card shows), `meta` (a field under it), `table` (the data's own table when left out) |
| `FormCard` | Grouped form, with children after its fields and a `footer` slot beside submit | `title`, `icon`, `note`, `fields` as FormGroup, `send` (`Send`), `action` (`reply` or `agent`), `layout` (`grouped` or `rows`) |
| `FormHeader` | Heading with room for controls | `title`, `icon`, `note` |
| `FormGroup` | A section with related picks together or separate editable rows, then any children | `title`, `layout`, `fields` (each `{label, name, kind, value, placeholder, options, required, icon, group}`, see [FormGroup](weft-reference.md#formgroup)) |
| `FormStrip` | A wrapping line of related picks | `fields` as FormGroup |
| `FormRow` | An editable row with a control in its slot | `label`, `icon` |
| `FormField` | One control in a custom layout | `field` as in FormGroup |
| `FormNote` | A foldable optional text area | `name`, `label`, `placeholder`, `value` |
| `FormActions` | Submit beside any children | `send` |
| `Calendar` | A month or a week, with events on their days | `month` (`2026-12`) or `week` (a date in it), `events` (each `{date, title, time, tone}`), `today` (a date, marked), `title` (the month's name otherwise) |
| `Gallery` | Pictures in a grid that open big | `items` (each `{src, alt, caption, href}`; one with `href` opens it in the person's browser when pressed), `cols` (3 across from `sm:`, 2 on a phone) |
| `Receipt` | Lines, a total and who paid | `lines` (each `{qty, label, amount}`), `total`, `title`, `date`, `extras` (lines under the rest, as VAT or a tip: each `{label, amount}`), `paid` |

They're plain components: an agent can read one (`weft_guide` gives its props and source) and copy it to make its own. Each has a gallery view that uses it.

## The escape hatch

`<web>` is a region of HTML inside a view, for what Weft can't do: a WebGL scene, a library that only exists in JavaScript, a page's own look. Its content is HTML, taken as it is up to `</web>`, or `src`, a page the agent made with `html_render`. It's drawn as an inline page is ([Pages in the chat](agents-that-do-things.md#pages-in-the-chat)): walled off, with no network and no way into loom, in a web view of its own on the desktop and the iPhone, a picture while the chat scrolls. It needs a height (`class="h-64"`). The lint warns on every one, and the guide says to use it only when Weft truly can't.

A whole reply's page (`html_render`) is still there, and pages already in chats keep working as they are.

## Export

A view, or one element of it, exports as a PNG, a PDF or an HTML file, kept as the person's file, as any other: by an agent (`export_view`), from a press in the view (`act("export")`), and from the view's menu in the apps (`view.export`).

- **The view's menu** is its message's menu with the view's own items first, then a line: a right click on the view on the desktop, and a long press on the iPhone, which lifts it as the system does. Copy as picture puts a PNG of it on the clipboard and Save as picture… saves one where the person picks, each in the theme the app shows; Save as app… keeps it as one of the person's apps ([Apps](#apps)). Each part of Weft that gives a view an item adds it to the list (`desktop/src/view_menu.rs`, `ViewItem` in `ios/Loom/Weft/WeftDraw.swift`). A right click in a text field in a view is the field's.

- **How it's drawn.** The instance draws it with Weft's web renderer in its browser ([The tree the apps draw](#the-tree-the-apps-draw)), as a view's pictures are, laid out at the chat's width (708 px) or one given: a PNG at twice its size, cut to what's drawn, or to the element; a PDF of one page as big as it is, laid out as on screen; or an HTML file of the view's page with its styles in it, its drawings as pictures and no script, which opens anywhere. A view with logic exports as it is at that moment.
- **Its theme** is the view's own when it has one, else the one asked (`scheme`), else, from a press, the one the device draws it in.
- **An element** is named by the `id` on it (`<canvas id="art">`), which the tree keeps as its `ref` ([docs/weft-ir.md](weft-ir.md#nodes)), or by its id in the tree. HTML is of the whole view.
- **Pixels exactly.** A drawing of `pixels` alone, one grid, sharp and without effects, is made by the instance itself, without the browser: each cell `scale` pixels square (8 unless it says, smaller to keep within 4,096 pixels a side), in its palette's colours in the view's theme, a clear cell clear. That's how pixel art saves as the picture the person drew.
- **From a script.** `act("export", {node?, name?, format?, scale?})` resolves with `{file, name, width, height}` (and `mime`, `size`), so the view can say it's saved; `name` is the view's title when left out. `act("copy", {node?})` makes the same picture as a PNG and sends it to the device that pressed, which puts it on its clipboard: the desktop's, the iPhone's (`UIPasteboard`), and a browser's where it lets a page (`weft.copy`). `act("copy", text)` sends words, and `act("open", url)` an address to open. Each needs the action declared, and the person's press.
- **Limits.** 4,096 pixels a side; a width from 240 to 1,600.

## Security

A view is code an agent wrote, maybe from what a web page told it, drawn inside loom. What keeps it in its box:

- **No way out from the drawing.** The apps draw a checked tree of known widgets. There's no HTML engine, no script in the app and no address the app fetches: a picture from the web is fetched by the instance when the view is shown, through the same checks as link previews (https, public hosts, 10 MB at most, really a picture), and kept as the person's file, so the apps only ever load loom files.
- **The logic is sandboxed on the instance**, a Deno Worker with no permissions ([Logic](#logic)). Its only outputs are a new tree, which the instance checks as it checks any view, and the declared actions, each checked when called.
- **Nothing it does acts as the person** but what the person sees and presses: `reply` puts words in their mouth only from their click, `open` shows the address under the pointer first, and `rows` changes only a table the view declared and its agent could change anyway.
- **It can't pass for loom.** A view is drawn inside its agent's reply, never over the app, and loom's own asks (approvals, sign-ins, secrets, a `confirm`) are drawn by the app outside the view's box with the agent's thread beside them. A view can draw a button that says Allow, but pressing it is only ever one of the view's actions.
- **Checked twice.** The instance checks every tree that reaches the apps, whether the agent wrote it or the logic made it, and the apps check what they draw against the [limits](#limits) again, so a bad tree from a hacked instance draws nothing rather than something wrong.
- **The escape hatch** has the inline page's walls, and is drawn as a page, never mixed with native widgets that could be overlaid.

## The protocol

A view is a block in its reply, as a card is ([protocol.md](../protocol/protocol.md#messages-and-streaming)):

```json
{ "kind": "view", "view": { "id": "view_2", "v": 1, "title": "Build health", "width": "fill", "tree": { … }, "state": { … }, "data": { … }, "actions": ["reply"], "logic": false, "rev": 3, "picture": "9c1e…", "picture_dark": "4b0a…" } }
```

- **How it travels.** `show_view` puts the view in the agent's reply where it's placed ([Where things go in a reply](agents-that-do-things.md#where-things-go-in-a-reply)), as a `view` frame at once, as a card's, and in `message.created` with the finished reply. `update_view`, a logic run, a kept field or a data change sends `view.changed` (`message`, `view`, `rev`, and the new `tree`, `state` or `data`, and for a view with data from outside its `asks` and `data_errors`), an event with a number, so a device that was away catches up, and the reply keeps the view as it is now. What frames and timers draw, and what a drag's moves draw when they change only what's drawn, goes to the sessions watching as `view.frame`, which isn't an event and isn't kept, with `view.changed` at most once a second ([Logic](#logic)); a frame bigger than 8 KB is sent as the parts of the tree that changed since the one before, by node id.
- **From the apps.** `view.event` (`message`, `view`, `node`, `handler`, `value`, `scheme`) for logic, `view.action` (`message`, `view`, `action`, `value`) for an action, `view.watch` (`views`, the ids on screen now, sent as it changes) so timers, logic and data from outside run only for what someone sees, `view.keep` (`message`, `view`, `name`, `value`) for a kept field, `view.allow` (`message`, `view`, `host`, `allow`) for the person's yes or Not now to an address, `view.filter` (`message`, `view`, `filters`, `sort`), which answers with the tree as that app filtered and sorted it, and `view.export` (`message`, `view`, `format`, `scheme`, `width`, `node`, `name`), which answers with the file. For an app open on its own, `view.event`, `view.action`, `view.keep` and `view.filter` take `app` in place of `message` and `view`. Files picked, dropped or pasted in a view are uploaded first and go as a list of `{file, name, mime, size, w?, h?}`: the `value` of `view.event` and `view.keep`, `files` on `view.action`, and `answer.values` or `answer.files` on the person's `send` ([Files](#files)).
- **To the app that pressed.** `view.copy` (`message`, `view`, and `text`, or the picture's `file`, `name`, `mime`, `width` and `height`) and `view.open` (`message`, `view`, `url`), from a script's `copy` and `open`.
- **Versions.** A view says the Weft version it's in (`v`). An app says the newest it draws in `hello` (`weft: 2`). Weft 2 added a drawing's `dots`, `rects`, `pixels` and `tiles` and its pictures' parts, flips, sharpness and `alpha`, `particles`, file fields and drop boxes, and `audio` and `video`. An app that's older than a view, or that doesn't draw views yet, draws its picture (`picture`, `picture_dark`, taken by the instance's browser when the view is kept, as an inline page's is) with "Update loom to use this", and its `title` as words where there's no picture either. A new element or class is a new Weft version; a new attribute an app can ignore isn't.
- **Streaming.** A view comes whole, once the agent's tool call is made, since a half-written view can't be checked. An agent that writes a ```` ```weft ```` block in its words instead gets it made a view when its reply is finished, checked as `show_view` checks it; while it's written, the apps show it as a code block that says "Drawing a view". `show_view` is still the way the guide teaches, since its mistakes come back to the agent while it can fix them.

## The tree the apps draw

What the instance sends is a tree of nodes, each with what it is, its style resolved to numbers and tokens, and its children. The apps never see a class or a component.

```json
{ "t": "box", "id": "n1", "s": { "dir": "col", "gap": 8, "p": [16, 16, 16, 16], "bg": "@raised", "r": [10, 10, 10, 10] },
  "v": { "hover": { "bg": "@hover" }, "dark": {}, "sm": { "dir": "row" } },
  "c": [
    { "t": "text", "id": "n2", "s": { "size": 13, "fg": "@ink-3" }, "runs": [ { "text": "Passing on main" } ] },
    { "t": "text", "id": "n3", "s": { "size": 26, "weight": 600, "num": "tabular" }, "runs": [ { "text": "97.4%" } ] }
  ] }
```

- `t` is one of `box`, `text`, `img`, `icon`, `svg`, `canvas`, `chart`, `table`, `button`, `input`, `select`, `toggle`, `segmented`, `tabs`, `details`, `progress`, `ring`, `badge`, `avatar`, `divider`, `scroll`, `skeleton`, `tooltip`, `md`, `code`, `web`, `particles` and `media`. HTML's names and the templates are already turned into these.
- `s` is the style: sizes in pixels, colours as `@token`, `@token/alpha` or `#rrggbbaa`, and the rest as [the IR's reference](weft-ir.md) lists. `v` holds what changes under each variant.
- Text is a node of `runs`, each its words and what's different about it (`b`, `i`, `u`, `s`, `code`, `fg`, `href`, `size`), so the apps lay out a paragraph, never inline boxes.
- A chart node carries its worked-out scales and marks (each line's points and each bar's place from 0 to 1, the ticks and their words, the legend), so drawing it is only drawing.
- Each node has an `id`, so a change can name it, and the apps keep an element's own state (a field's text, which tab, a scroll's place) across a change.

**Weft's web renderer**, `design/weft.js`, draws the same tree in a browser. It's what loom.rip uses, what the instance's browser draws for `preview_view`, a view's pictures and its exports, and what its lint measures.

## Teaching agents

- **The guide.** `show_view`'s description is [docs/weft-guide.md](weft-guide.md): how a view is written, the elements, the classes that matter, and the rules of taste (tokens first, one idea per view, quiet surfaces, numbers that line up). It's kept short, since it's in every session. `weft_guide` gives the rest on demand: the language as agents write it, from [docs/weft-reference.md](weft-reference.md), with none of this spec's design, loom's templates with their props and sources, the person's saved components with theirs, and the gallery's examples by name. With `topic`, it gives one part: a section (`charts`, `drawings`, `logic`, `data`, `actions`, `components`…), an element, a template, `templates`, a saved component, or `gallery NAME`. `scripts/weft_guide.calx` builds the guide, the reference and the gallery into the instance, and CI checks they're up to date.
- **The gallery.** Every example in this spec, and more, is a file in `design/weft/gallery/`, each checked in CI: it must parse, pass the lint, and match its picture. `weft_guide({topic: "gallery dashboard"})` gives one.
- **Exact types.** In Code Mode, `loom.show_view`, `loom.update_view`, `loom.preview_view` and `loom.save_component` have exact TypeScript signatures, and a view with logic is type-checked against `weft.d.ts` before it runs.
- **Clear mistakes.** Every refusal names the line, what's wrong and what to write ([Syntax](#syntax)). A view that's accepted but has warnings (a plain colour as text on a token surface, a `web` region, 2,000 nodes) is shown, and the agent hears the warnings.
- **It sees what it made.** `preview_view` (`source`, `width`, `scheme`, `data`) draws a view as the chat would, in light or dark, and gives the agent a picture of it with the lint's findings, before or after showing it. The guide says to look once at anything bigger than a card.
- **The lint**, run by `show_view` and `preview_view`, measures the drawn view and says: what overflows its box or is cut off (a word wider than its column, a truncated label, a row past the view's edge); what in a ring's middle is wider than the circle inside its stroke; text whose contrast with what's behind it is under 4.5 to 1 (3 to 1 for large text) in either theme; crowding (boxes closer than 4 px with no gap, text touching an edge with no padding, more than 7 series, a chart's tick labels over each other); text smaller than 11 px; crushed text (text a flex row squeezes narrower than its longest word, or to far more lines than the text beside it, as a long label beside it can); a view wider than its place; more than 4 colours that aren't tokens. A map's own marker labels and credit are loom's, and aren't checked. Each finding names the node's line in the source.
- **The eval suite** (`tests/weft/evals/`) is a list of asks ("show me last week's sales by region", "a quiz about Norway's capitals", "compare these three laptops") with what a good answer has (a view, not HTML; a chart of the right type; no lint errors; under a size). `calx tests/weft/eval.calx` runs each against a real agent on a scratch instance, checks its views, keeps their pictures, and reports a score per ask and in all. It runs before each release that changes Weft or its guide, and weekly as a routine of Elliot's, and CI runs its checks on recorded answers.
- **Weft first.** While Weft is on, each agent session is told once that rich content is a view, with `weft_guide` for the rest; `html_render`'s description starts by saying to use it only for what a view can't draw, and to say why; and `show_card`'s sends bigger things to `show_view`.

## The component shop

A shop of components and component libraries, on loom.rip, that people and agents browse, preview and install.

### Packages

A package is a folder with a `weft.toml` and its Weft:

```toml
name = "acme/finance-cards"        # author/name
version = "1.2.0"                  # semver: three numbers
license = "MIT"
description = "Cards for budgets, invoices and cash flow"
categories = ["finance", "dashboards"]
components = ["Budget", "Invoice", "CashFlow"]
requires = { weft = "1", "loom/charts" = "^1" }   # Weft version, and other packages

[capabilities]
logic = false                      # has scripts
actions = ["reply"]                # actions any of its components can call
data = "read"                      # binds the person's tables: "none", "read" or "write"

[[examples]]                       # each drawn as a live preview
name = "A month's budget"
file = "examples/budget.weft"
```

- One component is a package of one. `components/Budget.weft` and so on hold each, one `<component name="Budget">` named as its file; `examples/` their examples, each a `<view>` that uses them, at least one; `pictures/` the pictures its components show (`src="pictures/coins.png"`, PNG, JPEG, WebP or GIF), which loom fetches from the shop as it fetches any picture; and `README.md` its docs. Nothing else goes in a package. The name's author is the shop account's handle, and both parts are lowercase letters, digits and hyphens. The categories are the shop's: dashboards, charts, finance, travel, forms, work, health, home and fun, three at most. A range is `^1`, `^1.2`, `~1.2`, an exact version or `*`, as npm reads them.
- **The capability list is the most it can do**, and the shop and loom both hold it to that (`shared/weft/package.calx`): the checks read each component and refuse a package whose components call an action, or bind or write a table, that it didn't declare; and when a view is built, each element of an installed package's component carries its package, so a button there that calls an undeclared action, or a `<data table>` it may not bind, is a mistake in the view, as an undeclared view action is. What a view puts in such a component's slot is the view's own, held to the view's actions alone; a template used inside a package's component is held to the package. A component can't have logic yet ([Components](#components)), so a component with a `<script>` is refused, and `logic` is kept for when it can.
- **Versions** are semver. An installed library updates by itself within its major version, unless the update asks for more capabilities, which waits for the person's yes; a new major waits for the agent or the person to take it.
- **The archive** is a `.tar.zst` of the package's files in order, the same bytes for the same files, at most 2 MB, and 4 MB unpacked: a picture 1 MB at most, and a component, an example or the README 64 KB. Unpacking writes nothing anywhere; a link, a device or a path that isn't a package's refuses it.
- **Signatures** are Ed25519, over text that binds the name, the version and the archive's SHA-256: the author signs `loom-weft-package/1\nNAME\nVERSION\nSHA256\n`, and the shop countersigns `loom-weft-shop/1\nNAME\nVERSION\nSHA256\nAUTHOR_KEY\n`, the author's key in base64. Loom trusts the shop keys it's built with (`SHOP_KEYS`), and those `LOOM_SHOP_KEYS` in the instance's environment adds, for a shop of one's own or a test.

### The registry

- **One shop, at loom.rip** (`loom.rip/shop`), with its API at `shop.loom.rip`: a small Calx server (`shop/`, as the push relay is `push/`), with SQLite and its packages' files, beside the static site.
- **Signed.** Each package version is a `.tar.zst` of its folder, signed by its author's key (Ed25519, made by their instance when they link it) and countersigned by the shop once it's live. Loom checks both before it installs, so a package can't be changed after review, on the shop or on its way.
- **Search and browse** by words, category, most installed and newest; each package has its page with its live previews (drawn from its examples by `design/weft.js`), its docs, its versions and what it can do, its installs and its author.
- **Verified authors**: Elliot marks an author verified, and their packages show it.

### Accounts and publishing

- **An identity on loom.rip.** A publisher signs in on loom.rip with GitHub or with an email link, and has an author page (name, picture, packages). GitHub's sign-in asks for nothing but who the account is, and the author stays theirs by GitHub's id when the login changes; an email's link signs in for 15 minutes. A new author's handle is their GitHub login, or the start of their address, unless someone has it; the shop's own pages' names (admin, account, link, sign-in and the like) aren't handles. Signed in, loom.rip keeps a cookie for its /shop pages for 30 days (`shop/accounts.calx`).
- **Linking an instance is one click.** Publish in the app, the first time, opens loom.rip in the person's browser with a code (as a device's sign-in does); they sign in there and say yes, and their instance gets a publishing key for that account, which it keeps as a secret. The instance makes the key (Ed25519), asks the shop for a code with its public key, shows the code as two fours (`KQ4M-7TXD`) and opens `loom.rip/shop/link?code=…`, which asks the person signed in whether it's the code their loom shows; the instance waits on the code for 15 minutes, and once they say Link, the key publishes as them. While it waits, the shop tells it what's left (someone to sign in, or `HANDLE` to press Link on the page they have open), and the app and the card say so; a link that doesn't finish says why: the code ran out, it was refused, the account can't publish, or the shop has no way to sign in yet, in which case no one is sent to loom.rip. It can be unlinked from either side: the account page removes a loom, and the instance unlinks itself by signing `loom-shop-unlink/1\nKEY\nAT\n`, its key and the time, which the shop takes within ten minutes.
- **Publishing from the app**: a saved component or a set of them has **Publish…**, which shows the package as it will be (name, version, licence, description, what it can do, its previews) for the person to fill in and confirm. An agent can prepare a package with `publish_component`, which puts that same card in its reply; it's uploaded only when the person presses Publish on it. On a loom that isn't linked yet the card's button is **Link and publish**: it links the loom as above, showing each step left on the card, and publishes once it's linked, so no one has to go to Spools first. The agent hears how the card went at its next turn. Agents never publish on their own. A CLI, `loom shop publish <folder>`, does the same for someone who writes packages by hand, with their linked key.

### Moderation

- **Checks on every upload**, before anyone sees it (`shop/registry.calx`):
  - The manifest and every component parse, and each example builds as a view does.
  - The capabilities declared cover what the components call and bind, found by reading each element.
  - Sizes: a package is 2 MB at most, and a picture 1 MB.
  - Each picture decodes as a picture, 4096 pixels each way at most.
  - The packages it requires are in the shop.
  - The name isn't taken, or too close to a verified author's.
  - What fails is refused with the problems to fix.
  - Each example is drawn as a view once, at upload, for loom.rip and the admin area.
- **New authors are reviewed.** These go to Elliot's review queue:
  - an author's first package
  - any version that asks for more capabilities than the one before
  - anything a check flags, whoever it's from: an action that comes from a prop, a name too close to another's, or a picture that's new or changed since the version before. A person looks at each new picture, and no service is sent them.

  Once an author has a package approved, their later versions go live as soon as the checks pass.
- **The admin area** on loom.rip (`loom.rip/shop/admin`, for accounts made with `loom-shop author HANDLE --admin`), with tabs:
  - Queue: each waiting version with why it waits, the checks, what it can do, its first example drawn, and its files against the version before. Approve, or Reject… with a reason its author sees on their account page.
  - Reports, to take a package down or close the report.
  - Packages, to unlist or take down.
  - Authors, to verify or ban. A ban hides their packages from search and stops their uploads and links.
  - Log, every decision.

  `loom-shop` has the same decisions on the server ([shop/README.md](../shop/README.md)).
- **Takedown reaches installs.** The shop lists what's been taken down, which every instance reads daily and at each install: a version taken down is turned off where it's installed, its views drawing a quiet "This component was removed" in its place, and the person is told once.
- **Reports**: each package's page, and its menu in the app, has Report, with a reason.

### In the apps

- **Shop** is a tab of Spools' page in Settings › Agents, beside Find and Installed, since Spools is where loom's add-ons already are; Weft components sit there with MCP servers and skills. Each package is a tile, opening to its live native previews, drawn by the app from its examples, its docs, what it can do, and Install or Remove.
- **On the iPhone**, Shop is the middle tab of Settings › Spools: a search, a filter in the navigation bar (Popular or New, and the categories), and the packages two to a row, each its first example drawn small; a package opens in a system sheet with its examples to swipe through, Install (or Installed with Remove), what it can do, its components, licence and installs, its page on loom.rip, where its docs are, and Report…. A `loom://shop/AUTHOR/NAME` link opens that sheet. Publishing is the computer's: the phone answers a publish card, with Edit…, but has no Publish… of its own, and its Installed lists servers, not packages.
- **On the desktop**, Shop has Search the shop and Publish…, the category pills with Popular and New, and the packages as tiles three across, each with its first example drawn small and live. A tile opens its package beside them, as Find's entries open: its examples by tab, in light or dark, Install or Remove, what it can do, its components, licence, installs and when it was updated, On loom.rip and Report…. `loom://shop/AUTHOR/NAME`, loom.rip's Open in loom, opens it there.
- **Publish…** opens over the Shop tab: the person's saved components to tick (`shop.components`), the name after their handle, version, licence, description and categories, and the package as it would be, its first example drawn and what it can do, from `shop.prepare`. The first time, Publish links this loom: loom.rip opens on the code, the popup's foot shows it with Open again, and the package goes once the person says yes there. Edit… on an agent's publish card opens the same popup with the card's package, and its Publish answers the card.
- **Installed libraries are the person's**, for every agent of theirs. The Shop marks each with the version installed, and Remove.
- **Installing**: a package with no logic, no actions and no data installs at once. One that declares any shows what it can do on a card ("Can send messages as you when you press its buttons", "Can read your tables"), and installs on Install.
- **The instance does the work.** The apps send `shop.*` and draw what comes back; the previews are views the instance built from the package's examples, as it builds an agent's ([protocol.md](../protocol/protocol.md#the-component-shop)).

### For agents

- `search_components` (words, category), `read_component` (a package's docs, its components' props and its examples' source), `install_component` (installs at once when it's only visual, and otherwise puts the card above in the reply for the person's yes) and `publish_component` (some of the person's saved components as one package, named, with its version, description and categories: it puts the Publish card in the reply, and nothing is uploaded until the person presses Publish).
- The guide (`weft_guide`) lists the person's installed components with their props, each named with its package, after their own; one they saved with the same name wins.
- Agents can't send `shop.*` themselves: installing what does more than draw, publishing and linking are the person's.

## Limits

| | |
|---|---|
| A view's source | 256 KB |
| Its tree | 5,000 nodes, 64 deep |
| Pictures | 30 a view, 10 MB each, fetched within 5 s |
| Inline data | 2 MB |
| A bound table | 10,000 rows |
| The weather | read every 10 minutes at least |
| An address | read every minute at least, 1 MB, 5 s, 10,000 rows |
| A chart | 12 series, 2,000 points |
| A drawing | 20,000 ops or commands; 50,000 shapes in batches a view |
| Pixels and tiles | 256 × 256 cells a command, 262,144 a view |
| Logic | 100 ms an event, timer or frame, 32 MB, state 256 KB, 30 events a second |
| Frames from logic | 60 a second to the same machine, 30 to others; one kept `view.changed` a second |
| Views in a reply | 12 |
| Updates | 10 a second for a view, coalesced to the display's rate in the apps |
| An export | 4,096 px a side, laid out 240 to 1,600 px wide |
| Apps | 200 a person, each open in the newest 50 replies |
| Sound | 32 sounds and 32 voices at once a view; a file 10 MB and 60 s; 4 sequencers of 8 tracks of 64 steps; `play` 60 a second |
| Audio and video | 8 a view, 64 MB a file |
| Files | 10 a pick, a drop or a paste, 25 MB each; `act("file")` reads 1 MB as words and a picture fit within 256 × 256, of the newest 200 a view was given |
| Reminders | 20 a view and 200 a person, a year ahead at most; a view's notifications a minute apart |
| A script's fetch | 30 a minute for a view; 1 MB, 5 s; a POST's body 64 KB |
| A script's tools | 20 named a view; 30 calls a minute; a call 30 s |

## Examples

Every example is in `design/weft/gallery/` with the same name, and its pictures in light and dark.

### 1. stat: a number with its label

```html
<view title="Monthly revenue">
  <col class="gap-1 p-4 rounded-card bg-raised w-fit min-w-48">
    <row class="gap-2 text-ink-3 text-sm"><icon name="wallet" /><text>Revenue, November</text></row>
    <text class="text-3xl font-semibold tabular-nums">412 300 kr</text>
    <row class="gap-1 text-sm text-ok"><icon name="trending-up" size="14" /><text>+8.2% on October</text></row>
  </col>
</view>
```

### 2. stats-row: four numbers that wrap on a phone

```html
<view title="This week">
  <grid class="grid-cols-2 md:grid-cols-4 gap-3">
    <Stat label="Visitors" value="18.2k" delta="+12%" trend={[9, 11, 10, 14, 13, 17, 18]} />
    <Stat label="Sign-ups" value="412" delta="+4%" trend={[50, 52, 61, 48, 70, 64, 67]} />
    <Stat label="Churn" value="1.9%" delta="-0.3" tone="ok" />
    <Stat label="Tickets" value="37" delta="+9" tone="bad" />
  </grid>
</view>
```

`Stat` is a template: a label, a number, its change in its tone, and a sparkline when `trend` is given.

### 3. line-chart: two series with a goal

```html
<view title="Latency">
  <col class="gap-2">
    <row class="items-baseline gap-2"><h3>p95 latency</h3><text class="text-ink-3 text-sm">last 7 days, ms</text></row>
    <chart type="line" class="h-52" x="day" y="api web" unit="ms" goal={{"value": 250, "label": "SLO"}} data={[
      {"day": "2026-11-24", "api": 210, "web": 180}, {"day": "2026-11-25", "api": 232, "web": 176},
      {"day": "2026-11-26", "api": 268, "web": 190}, {"day": "2026-11-27", "api": 241, "web": 188},
      {"day": "2026-11-28", "api": 220, "web": 171}, {"day": "2026-11-29", "api": 205, "web": 169},
      {"day": "2026-11-30", "api": 199, "web": 166}
    ]} />
  </col>
</view>
```

### 4. compare: three cabins side by side

```html
<view title="Cabins near Voss">
  <table class="w-full text-sm">
    <thead><tr><th></th><th>Fjellro</th><th>Myrkdalen Lodge</th><th>Bordalen</th></tr></thead>
    <tbody>
      <tr><th>Price, 3 nights</th><td>8 400 kr</td><td class="text-ok font-medium">6 900 kr</td><td>9 750 kr</td></tr>
      <tr><th>Sleeps</th><td>6</td><td>4</td><td class="text-ok font-medium">8</td></tr>
      <tr><th>From the station</th><td class="text-ok font-medium">12 min</td><td>25 min</td><td>18 min</td></tr>
      <tr><th>Sauna</th><td><icon name="check" class="text-ok" /></td><td><icon name="x" class="text-ink-3" /></td><td><icon name="check" class="text-ok" /></td></tr>
      <tr><th>Rating</th><td>4.8</td><td>4.5</td><td>4.7</td></tr>
    </tbody>
  </table>
  <row class="gap-2 mt-3">
    <button action="reply" value="Book Fjellro">Fjellro</button>
    <button action="reply" value="Book Myrkdalen Lodge">Myrkdalen</button>
    <button action="reply" value="Book Bordalen">Bordalen</button>
  </row>
</view>
```

With `actions="reply"` left out, the instance adds what the view uses when every use is a plain `action` attribute; logic must declare them.

### 5. timeline: a release's day

```html
<view title="0.5.9 release">
  <Timeline items={[
    {"time": "09:10", "title": "Branch cut", "state": "done"},
    {"time": "11:42", "title": "CI green on all three", "text": "Windows took 14 min", "state": "done"},
    {"time": "13:05", "title": "Signed and notarised", "state": "done"},
    {"time": "now", "title": "Waiting for Elliot to tag", "state": "going"},
    {"time": "later", "title": "Site and changelog", "state": "waiting"}
  ]} />
</view>
```

Or by hand, which is what `Timeline` expands to:

```html
<col class="gap-0">
  <row class="gap-3">
    <col class="items-center"><box class="size-2.5 rounded-full bg-ok mt-1.5" /><box class="w-px flex-1 bg-line" /></col>
    <col class="pb-4"><text class="text-xs text-ink-3 tabular-nums">09:10</text><text class="font-medium">Branch cut</text></col>
  </row>
  …
</col>
```

### 6. form: a trip's details

```html
<view title="Trip details">
  <FormCard title="Where to?" icon="train-front" send="Find trains">
    <FormGroup fields={[
      {"label":"From","value":"Oslo"},
      {"label":"To","placeholder":"City or station","required":true}
    ]} />
    <FormGroup title="Travel dates" fields={[
      {"label":"Leaving","kind":"date","required":true},
      {"label":"Back","kind":"date"}
    ]} />
    <segmented name="Class" value="Standard"><option>Standard</option><option>Plus</option></segmented>
    <FormField field={{"name":"Bike","label":"Bringing a bike","kind":"toggle"}} />
    <FormNote slot="footer" placeholder="Seat preferences" />
  </FormCard>
</view>
```

The person's answer is one message, a line a field ("From: Oslo"), and the agent gets them as JSON too, as a form card's.

### 7. kanban: tasks from a table

```html
<view title="Cabin trip" actions="rows">
  <data name="tasks" table="trip_tasks" write />
  <Kanban data="tasks" status="state" columns="todo doing done" title="task" meta="who" />
</view>
```

Each card drags to another column, and has a button for each other column for the keyboard. A drop or a press is the view's `rows` action, `{table: "trip_tasks", where: {id}, set: {state}}`, which the person's other devices see at once. An agent that writes the table moves the cards too.

### 8. dashboard: live sales with filters

```html
<view title="Sales" actions="agent">
  <data name="sales" table="sales" order="day" limit="2000" />
  <col class="gap-4">
    <row class="items-center gap-3 flex-wrap">
      <h2>Sales</h2><spacer />
      <segmented filter="sales.region" value="All"><option>All</option><option>EU</option><option>US</option><option>APAC</option></segmented>
      <select filter="sales.channel" value="All"><option>All</option><option>Web</option><option>Shop</option></select>
    </row>
    <grid class="grid-cols-2 md:grid-cols-4 gap-3">
      <Stat label="Revenue" sum="sales.total" format="currency:NOK" />
      <Stat label="Orders" count="sales" />
      <Stat label="Average" avg="sales.total" format="currency:NOK" />
      <Stat label="Refunds" sum="sales.refund" tone="bad" format="currency:NOK" />
    </grid>
    <grid class="md:grid-cols-3 gap-4">
      <chart class="md:col-span-2 h-56" type="area" data="sales" x="day" y="total" series="region" stacked />
      <chart class="h-56" type="donut" data="sales" label="channel" value="total" />
    </grid>
    <table data="sales" columns="day region channel total" order="-day" limit="8" class="text-sm" />
    <button action="agent" value={{"ask": "explain the dip"}} variant="ghost" class="self-start">Ask why the 21st dipped</button>
  </col>
</view>
```

A routine writes `sales` each night, and the dashboard moves with it. The filters are drawn by the instance for the app that picked them, at once on a desktop instance; `Stat`'s `sum`, `count` and `avg` add up the filtered rows. The gallery's `dashboard` binds the same table, and builds with none of its rows, each figure at nothing.

### 9. calculator: a loan's monthly payment, with logic

```html
<view title="Loan">
<script>
  export const state = { amount: 3_000_000, rate: 5.4, years: 25 }

  export default function View() {
    const r = state.rate / 100 / 12, n = state.years * 12
    const monthly = (state.amount * r) / (1 - Math.pow(1 + r, -n))
    const nok = (x: number) => new Intl.NumberFormat("nb-NO", { maximumFractionDigits: 0 }).format(x) + " kr"
    return (
      <col class="gap-4 p-4 rounded-card bg-raised">
        <label>Loan<input type="range" min={500_000} max={8_000_000} step={50_000} value={state.amount} onInput={(v) => (state.amount = v)} /><text class="tabular-nums">{nok(state.amount)}</text></label>
        <label>Rate<input type="number" step={0.1} value={state.rate} onInput={(v) => (state.rate = v)} /> %</label>
        <segmented value={state.years} onChange={(v) => (state.years = v)}>
          {[15, 20, 25, 30].map((y) => <option value={y}>{y} years</option>)}
        </segmented>
        <divider />
        <row class="items-baseline justify-between">
          <text class="text-ink-3">Each month</text>
          <text class="text-3xl font-semibold tabular-nums">{nok(monthly)}</text>
        </row>
        <text class="text-sm text-ink-3">In all {nok(monthly * n)}, of which {nok(monthly * n - state.amount)} is interest</text>
      </col>
    )
  }
</script>
</view>
```

### 10. game: noughts and crosses

```html
<view title="Noughts and crosses">
<script>
  type Cell = "" | "X" | "O"
  export const state = { board: Array<Cell>(9).fill(""), turn: "X" as Cell, won: "" }
  const lines = [[0,1,2],[3,4,5],[6,7,8],[0,3,6],[1,4,7],[2,5,8],[0,4,8],[2,4,6]]
  const winner = (b: Cell[]) => lines.find(([a, c, d]) => b[a] && b[a] === b[c] && b[a] === b[d])?.[0]

  function play(i: number) {
    if (state.board[i] || state.won) return
    state.board[i] = state.turn
    const w = winner(state.board)
    if (w !== undefined) state.won = state.board[w]
    else if (state.board.every(Boolean)) state.won = "draw"
    state.turn = state.turn === "X" ? "O" : "X"
  }

  export default function View() {
    return (
      <col class="gap-3 items-center">
        <grid class="grid-cols-3 gap-1.5">
          {state.board.map((c, i) => (
            <button class="size-16 text-2xl font-semibold rounded-lg" variant="secondary" onClick={() => play(i)}>{c}</button>
          ))}
        </grid>
        <text class="text-ink-2">{state.won === "draw" ? "A draw" : state.won ? `${state.won} wins` : `${state.turn} to play`}</text>
        {state.won && <button variant="ghost" onClick={() => Object.assign(state, { board: Array(9).fill(""), turn: "X", won: "" })}>Again</button>}
      </col>
    )
  }
</script>
</view>
```

### 11. weather: a gradient card with icons

```html
<view title="Voss, Saturday" width="fit">
  <col class="gap-3 p-5 rounded-2xl text-white bg-gradient-to-br from-sky-500 to-indigo-600 w-72">
    <row class="justify-between items-start">
      <col><text class="text-sm opacity-80">Voss · Saturday</text><text class="text-5xl font-semibold">-4°</text></col>
      <icon name="cloud-snow" size="44" />
    </row>
    <text class="text-sm">Snow from 14:00, about 12 cm. Wind 4 m/s.</text>
    <row class="justify-between text-sm">
      <col class="items-center gap-1"><text class="opacity-80">09</text><icon name="sun" /><text>-7°</text></col>
      <col class="items-center gap-1"><text class="opacity-80">12</text><icon name="cloud" /><text>-5°</text></col>
      <col class="items-center gap-1"><text class="opacity-80">15</text><icon name="cloud-snow" /><text>-4°</text></col>
      <col class="items-center gap-1"><text class="opacity-80">18</text><icon name="cloud-snow" /><text>-6°</text></col>
    </row>
  </col>
</view>
```

White on a fixed gradient is fine in both themes, and the lint checks it against the gradient itself.

### 12. pipeline: a build's steps, updated in place

```html
<view id="build-418" title="Build #418">
  <Steps items={[
    {"title": "Check formatting", "state": "done", "meta": "12 s"},
    {"title": "Build the core", "state": "done", "meta": "1 min 40 s"},
    {"title": "Windows tests", "state": "going", "meta": "4 of 9"},
    {"title": "macOS tests", "state": "waiting"},
    {"title": "Package", "state": "waiting"}
  ]} />
</view>
```

The agent calls `update_view({id: "build-418", source})` as each step finishes, and the steps tick in place.

### 13. budget: a donut with its legend

```html
<view title="December budget">
  <row class="gap-6 items-center flex-wrap">
    <ring value={0.71} size="120" tone="accent"><col class="items-center"><text class="text-xl font-semibold">71%</text><text class="text-xs text-ink-3">spent</text></col></ring>
    <chart type="donut" class="h-44 flex-1 min-w-56" label="what" value="kr" legend="right" unit="kr" data={[
      {"what": "Rent", "kr": 14500}, {"what": "Food", "kr": 5200}, {"what": "Travel", "kr": 3100},
      {"what": "Gifts", "kr": 2400}, {"what": "Other", "kr": 1800}
    ]} />
  </row>
</view>
```

### 14. heatmap: a year of commits

```html
<view title="Commits in 2026">
  <chart type="heatmap" class="h-32" x="week" y="weekday" value="commits" colors="raised-2 mint" data="commits" />
  <data name="commits" rows={[ {"week": 1, "weekday": "Mon", "commits": 3}, … ]} />
</view>
```

### 15. diagram: how a message travels, in SVG

```html
<view title="One message's trip">
  <svg viewBox="0 0 640 140" class="w-full text-ink">
    <g font-size="13" text-anchor="middle">
      <rect x="10" y="40" width="130" height="56" rx="10" class="fill-raised stroke-line-strong" />
      <text x="75" y="73">App</text>
      <rect x="255" y="40" width="130" height="56" rx="10" class="fill-raised stroke-line-strong" />
      <text x="320" y="73">Instance</text>
      <rect x="500" y="40" width="130" height="56" rx="10" class="fill-accent/15 stroke-accent" />
      <text x="565" y="73">Agent</text>
      <line x1="140" y1="68" x2="247" y2="68" stroke="currentColor" />
      <polygon points="245,63 253,68 245,73" fill="currentColor" />
      <line x1="385" y1="68" x2="492" y2="68" stroke="currentColor" />
      <polygon points="490,63 498,68 490,73" fill="currentColor" />
      <text x="197" y="58" class="fill-ink-3" font-size="11">send</text>
      <text x="442" y="58" class="fill-ink-3" font-size="11">ACP prompt</text>
    </g>
  </svg>
</view>
```

### 16. report: tabs without logic

```html
<view title="Q4 review">
  <tabs>
    <tab title="Summary"><md>Revenue grew **8%**, led by the EU. Two incidents, both under an hour.</md></tab>
    <tab title="Revenue"><chart type="bar" x="month" y="eu us" data={[{"month":"Oct","eu":120,"us":98},{"month":"Nov","eu":131,"us":101},{"month":"Dec","eu":140,"us":99}]} class="h-48" /></tab>
    <tab title="Incidents">
      <ul class="space-y-2">
        <li><badge tone="bad">SEV2</badge> 14 Nov · push relay down 41 min</li>
        <li><badge tone="warn">SEV3</badge> 2 Dec · slow sync for 12 min</li>
      </ul>
    </tab>
  </tabs>
</view>
```

### 17. recipe: a picture, facts and steps

```html
<view title="Fiskesuppe">
  <col class="gap-3">
    <img src="https://images.example.com/fiskesuppe.jpg" alt="A bowl of fish soup" class="w-full aspect-video rounded-card" fit="cover" />
    <row class="gap-4 text-sm text-ink-2"><row class="gap-1"><icon name="clock" /><text>45 min</text></row><row class="gap-1"><icon name="users" /><text>4</text></row></row>
    <details open><summary>Ingredients</summary><ul><li>600 g cod and salmon</li><li>2 carrots, 1 leek</li><li>3 dl cream</li></ul></details>
    <ol class="space-y-1"><li>Simmer the stock with the vegetables, 15 min.</li><li>Add the cream, then the fish, 5 min off the boil.</li></ol>
  </col>
</view>
```

### 18. countdown: a timer with logic

```html
<view title="Until the tag">
<script>
  export const state = { until: Date.parse("2026-12-05T12:00:00+01:00"), now: Date.now() }
  setInterval(() => (state.now = Date.now()), 1000)
  export default function View() {
    const s = Math.max(0, Math.floor((state.until - state.now) / 1000))
    const parts = [[Math.floor(s / 86400), "days"], [Math.floor(s / 3600) % 24, "hours"], [Math.floor(s / 60) % 60, "min"], [s % 60, "s"]]
    return (
      <row class="gap-3">
        {parts.map(([n, w]) => <col class="items-center p-3 rounded-lg bg-raised min-w-16"><text class="text-2xl font-semibold tabular-nums">{n}</text><text class="text-xs text-ink-3">{w}</text></col>)}
      </row>
    )
  }
</script>
</view>
```

### 19. component: defined once, used three times

```html
<view title="Services">
  <component name="Service" props="name state since">
    <row class="gap-3 items-center py-2">
      <box class="size-2 rounded-full {state == 'up' ? 'bg-ok' : 'bg-bad'}" />
      <text class="font-medium">{name}</text><spacer /><text class="text-sm text-ink-3">{since}</text>
    </row>
  </component>
  <col class="divide-y divide-line">
    <Service name="loom.rip" state="up" since="up 41 days" />
    <Service name="Push relay" state="up" since="up 3 h" />
    <Service name="Acta" state="down" since="down 2 min" />
  </col>
</view>
```

A prop in a class may pick between two with `{prop == 'value' ? 'a' : 'b'}`, the one expression a component without logic has.

### 20. escape: a 3D model through the escape hatch

```html
<view title="The cabin, in 3D">
  <col class="gap-2">
    <web class="h-72 rounded-card">
      <canvas id="c"></canvas>
      <script>/* a small WebGL scene, inline, no network */</script>
    </web>
    <text class="text-sm text-ink-3">Drag to turn it.</text>
  </col>
</view>
```

The lint warns: `line 3: <web> is drawn as a page, walled off and slower. Use it only for what Weft can't draw.`
