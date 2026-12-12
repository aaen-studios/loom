# Weft's tree

What the instance sends the apps for a view, once it has parsed, checked and resolved it ([docs/weft-spec.md](weft-spec.md#the-tree-the-apps-draw)). Every renderer (the desktop's `desktop/src/weft/`, the iPhone's `ios/Loom/Weft/`, and `design/weft.js`) draws exactly this, and nothing in it needs a class, a component or a script to understand. The instance writes it in `shared/weft/tree.calx`.

## The view

```json
{ "id": "view_2", "v": 1, "title": "Build health", "width": "fill", "rev": 0,
  "actions": ["reply"], "logic": false,
  "keyframes": { "breathe": [ [0, {"scale": [1, 1]}], [0.5, {"scale": [1.04, 1.04]}], [1, {"scale": [1, 1]}] ] },
  "tree": { "t": "box", "id": "n0", … } }
```

`width` is `"fill"`, `"fit"` or a number of pixels. `tree` is the root node, always a `box`.

`keyframes` are the view's own animations, by name, each a list of frames `[at, style]`, `at` from 0 to 1, in order. A frame's style has a node's fields: `opacity`, the colours `bg`, `fg` and `bc`, `w` and `h`, `hue`, `blur`, a transform's parts at the top (`tx`, `ty`, `rotate`, `scale`, `skew`, `rx`, `ry`, `tz`), and `ease`, which eases the stretch after it. For a drawing's paths ([Motion in drawings](#motion-in-drawings)) a frame can also have `d` (a path, as a `path` op's), `draw` (0 to 1), `fill` and `stroke` (colours). The instance makes every `d` in an animation the same commands, all cubics, each subpath cut into as many pieces as the most any frame has, so an app only blends numbers.

`v` is the Weft version the view needs: 2 once a drawing in it has a `dots`, `rects`, `pixels` or `tiles` op or an `image` with `src`, `flip`, `smooth` or `alpha`, or it has `particles`, `media`, a file field, a box with `drop`, a date `input` with `range`, a `select` whose `style` is `radio` or `checks`, a `table` with `edit`, a node with `menu`, a `sheet`, a `map`, a box with `sort` or a node with `drag` ([Dragging](#dragging)), and 1 otherwise. An app draws a view whose `v` is at most the `weft` it said in `hello`, and gets a picture of any newer one in its place ([protocol.md, "Views"](../protocol/protocol.md#views)). Everything else Weft 2 adds is a field an older app leaves out: it draws the view, without the effects.

A view with `scheme` (`"light"` or `"dark"`) is drawn in that theme whatever the app's: its tokens are that theme's, its `dark` and `light` variants hold as that theme says, and `accent`, the agent's colour, is as that theme has it. A view without it follows the app. The app paints no background for it: the view's own boxes do.

A view that binds shared tables has `bind`, each `<data>` bound to one by its name: `{"sales": {"table": "sales", "where": {"year": 2026}, "order": "-day", "limit": 400, "fields": ["day", "total"], "write": true}}`, with what it doesn't say left out, and `data`, the rows the instance read of each by the same name, each its fields and its `id`. An app needs neither to draw it: the tree is built from them.

A `<data>` read from outside loom ([Data from outside](weft-spec.md#data-from-outside)) is bound by its source instead: `{"wx": {"source": "weather", "place": "Voss", "every": 1800}}` (or `lat` and `lon`), or `{"rates": {"url": "https://api.example.com/rates.json", "pick": "items", "every": 300}}`, `every` in seconds when it says. Such a view has `"outside": true`, so an app tells the instance when it's on screen (`view.watch`), as for one with logic. While an address waits on the person's yes, the view has `asks`, each `{"data", "host", "every", "often"}` (`often` the words an app shows, "every 5 min"): an app shows the first on a tab hanging from the view's bottom edge, with Allow and Not now, which send `view.allow`. A script's fetch waiting on the person ([Fetch](weft-spec.md#fetch)) is one too, `{"data": "", "host", "every": 0, "often": "as it's used", "fetch": true}`, drawn the same. `data_errors` says by name why what it shows couldn't be read, for the agent; an app draws nothing of it.

A view with `"keep": true` keeps its fields ([State without a script](weft-spec.md#state-without-a-script)): each `input`, `select` and `toggle` with a `name` outside a form has `keep`, its name, and `value` from the view's `state`. When the person changes one, the app sends `view.keep` with its `name` and new value (text at most every 50 ms), and draws what it's sent back.

A view the person gave files ([Files](#files)) has `picked`, the newest 200 of them, `{file, name, mime, size, w?, h?}` each: the files its script may read with `act("file")`. An app draws nothing of it.

A view that names other agents that may act on it has `agents`, their names (`["Juniper"]`). An app draws nothing of it.

A view with logic has its `actions` as declared, `fetch` and `tool` among them, and the tools its script calls in `tools` (`["acta.list_tasks", "acta.update_task"]`, [Tools](weft-spec.md#tools)). An app draws nothing of either.

A view the person answered has `answered`: `{"node": "n12", "form": true, "at": 1796216520000, "time": "14:02", "values": {"Ship": true}}`, the node pressed or the form sent, when, and for a form its values by name ([Answers](weft-spec.md#answers)). Its `tree` is then locked by the instance, so an app only draws it: the form's fields have the values sent and `disabled`, its submit button is a `box` row with a check icon and "Sent · 14:02", the reply button pressed is marked with an accent border and a check, and every other node that replied or sent has no `press`, `disabled`, and is quieter (`opacity`).

A view with reminders ([Reminders](weft-spec.md#reminders)) has `reminders`, soonest first, each `{"id": "round", "at": 1796216520000, "every": "", "text": "Time for a break"}`: when it comes next in Unix ms, and `every` (`day`, `weekday`, `week`, or `""` for once). An app lists them in the view's menu, each with when it comes on the device's clock, and sends `view.unremind` to stop one. A `view.changed` with `reminders` says all of them, `[]` for none; one without leaves them as they were.

A view open from one of the person's apps ([Apps](weft-spec.md#apps)) has `app`: `{"id": "app_1", "name": "drum machine", "icon": "drum", "icon_ops": [ … ]}`, its id, name, Lucide icon, and the icon's ops as an `icon` node has them, for the apps to draw it. Its `state` is the app's.

A view with sound has `sounds`, each by its name `{src: "drum:kick"}`, `{file}` (a person's file, by SHA-256) or `{synth: {wave, freq, attack, decay, sustain, hold, release, to?, glide?, filter?: {type, freq, q}, volume?}}`, with `volume` where it isn't 1; and `seqs`, each by its name `{bpm, steps, swing, playing, volume, loop, tracks: [{sound, steps: [0..1], volume?, pitch?}]}`, every default filled in ([Sound](weft-spec.md#sound)). A `view.changed` carries both whenever it carries a tree. A sound plays only after a press in the view on that device, while it's on screen and the app is in front; `view.sound` frames play one from logic (protocol.md, "Views").

A view with logic has `"logic": true`, and its `tree` is what its script last drew, resolved as any view's is, with its handlers as `press: {"handler": …}`, a field's `on` and a form's `form: {"handler": …}` ([Pressing](#pressing)). It has `state`, its script's state, and `stopped` once its logic has stopped (words, as `"it took too long"`): it keeps its last tree, and its handlers do nothing. A handler's id (`h0`, `h1`, …) is its place in the drawing, and an app sends the one in the tree it has.

## Nodes

Every node has `t`, what it is, and `id`, unique in the view (`n0`, `n1`, …), kept across changes for what stayed. A node whose element has a `key` is `k` and the key (`kwool_socks`: letters, digits, `-` and `_`, anything else `_`, 48 at most), and the nodes in it are that and their place (`kwool_socks.0`), wherever it moves, so the nodes after it keep theirs; a key used twice is, the second time, an id by its place as any other node's. It may have `s`, its style; `v`, its style under variants; `c`, its children; `tip`, words shown under the pointer; `press`, what a press does; `fx`, what a press does at once in the app: `burst`, a particles node to burst ([Particles](#particles)), `sound`, one of the view's sounds, and `haptic`, the iPhone's tap; `ptr` and `keys`, its pointer and key handlers ([Input](#input)); `label`, what a screen reader says; `disabled`, true for one locked ([Pressing](#pressing)); `ref`, the `id` its element was given, which an export names it by; `step`, the sequencer and step it lights with `current` (`["beat", 3]`, from 0); and `drag`, `{group, value}`, what drags it to a box of its group ([Dragging](#dragging)).

| `t` | Its own fields | Children |
|---|---|---|
| `box` | `heading` (1–6), `role` (`list`, `listitem`, `form`, `group`), `form` (what sending it does, below), `drop` (the files it takes, [Files](#files), or with `group` what is dragged onto it, [Dragging](#dragging)), `sort` (its children dragged into a new order, [Dragging](#dragging)) | Any nodes |
| `text` | `runs`, `heading` (1–6) for a heading | None |
| `img` | `file` (a person's file, by SHA-256), or `url` while the instance hasn't taken it in (an http or https address, a `data:` one, or a path in the agent's folder), `iw`, `ih` (its size in pixels), `alt`, `fit` (`cover`, `contain`, `fill`), `zoom` and `on_zoom` ([Zoom](#zoom)). An app draws only `file`, and an `img` without one as a grey box with a picture icon, its `alt` under it when the box is 64 px or more both ways. In the page the instance's browser draws (`preview_view`, a view's pictures), one that couldn't be had has `missing`, `{src, why}`, which the lint reports | None |
| `icon` | `name` (Lucide's), `size`, `ops` (its drawing, in a 24 × 24 space, as a `draw`'s) | None |
| `draw` | `vb` (`[x, y, w, h]`), `fit` (`contain`, the default, or `fill`), `ops`, `zoom` and `on_zoom` ([Zoom](#zoom)) | None |
| `chart` | as [Charts](#charts) says | None |
| `table` | `cols` (how many), `rows` (each `{cells, head?, adds?}`, each cell `{c, span?, rowspan?, align?, head?, s?, sort?}`), `sticky`, `mins`, `scroll` and `edit` ([Tables](#tables)). Its `id` is `t0`, `t1`, … by its place among the view's tables, the same whatever its rows | In the cells |
| `input` | `kind` (`text`, `number`, `range`, `checkbox`, `date`, `time`, `datetime`, `month`, `color`, `search`, `email`, `tel`, `url`, `area`, `file`), `name`, `value`, `placeholder`, `min`, `max`, `step`, `range` (true for two days), `rows` (for `area`), `accept` and `multiple` (for `file`, [Files](#files)), `runs` (a `checkbox`'s words, beside it, which tick it too), `check`, `on` (a handler, for logic), `filter`, `keep`, `edit` | None |
| `select` | `name`, `value`, `options` (each `{value, label}`), `on`, `style` (`menu`, `segmented`, `radio` or `checks`), `check`, `filter`, `keep`, `edit` | None |
| `toggle` | `name`, `value` (true or false), `on`, `runs` (its words, beside the switch, which flip it too), `check`, `keep` | None |
| `tabs` | `titles` (each tab's words), `picked` (which shows first) | One `box` for each tab |
| `details` | `open` (whether it starts open), `summary` (runs) | Its content |
| `progress` | `value` (0 to 1), `color` | None |
| `ring` | `value`, `size` (its side: its `w-` and `h-` classes' pixels, the smaller, else its `size`, else 64), `color`, `width` | What's in its middle |
| `md` | `text` (Markdown, drawn as the chat draws a reply's) | None |
| `code` | `text`, `lang` | None |
| `web` | `page` (the page's file), `html` before it's kept | None |
| `particles` | `emit`, `burst`, `spill`, `name` ([Particles](#particles)). Weft 2 | None |
| `sheet` | `title`, `name` (what a press's `sheet` opens it by), `open` (true or false, for logic), `close` (a handler) ([Menus and sheets](#menus-and-sheets)). Weft 2 | Its content |
| `map` | `markers`, `route`, `area`, `center`, `zoom`, `fit`, `labels`, `on`, and `places` while it waits on them ([Maps](#maps)). Weft 2 | None |
| `media` | `kind` (`audio` or `video`), `file` (a person's file, by SHA-256), or `url` while the instance hasn't taken in a path in the agent's folder, `name` (the file's own name, which the apps keep it by so its player knows its kind), `loop`; a video's `poster` (a picture, by SHA-256, or `poster_url` before it's taken in), `controls` (its bar, true unless the view says not), `autoplay`, `fit` (`contain`, `cover`, `fill`) and `aspect` (its picture's width over its height, 16:9 unless its classes said another; the bar goes under that). Weft 2 ([weft-spec.md, "Audio and video"](weft-spec.md#audio-and-video)) | None |

`badge`, `avatar`, `divider`, `skeleton`, `kbd`, `spacer`, `row`, `col`, `grid`, `stack`, `scroll`, `button`, `form` and every HTML tag that isn't above are turned into these by the instance: a button is a `box` with `press` and the style its variant gives, a badge a `box` with a `text`, and so on.

### Text

```json
{ "t": "text", "id": "n4", "s": { "size": 14 }, "runs": [
  { "text": "Revenue grew " }, { "text": "8%", "b": true }, { "text": ", led by the " },
  { "text": "EU", "href": "https://example.com/eu" }, { "text": ".\n" }, { "text": "Two incidents.", "fg": "@ink-3" } ] }
```

A run has `text` (a `\n` in it is a line break) and what's different about it: `b` (bold, or a weight as a number), `i`, `u`, `strike`, `code`, `kbd`, `mark`, `sub`, `sup`, `fg`, `bg`, `size`, `font` (`mono`), and `href`, an https address. Everything else about the text is its node's style, and what its node doesn't say it takes from the boxes around it, as CSS inherits.

### Tables

A table's words wrap only between words. `mins` is each column's least width in pixels, from the instance: its widest cell's longest word, estimated from its characters at the cell's size and weight, with the cell's padding and border, and room for the chevron in a head that sorts. A word is never counted wider than 240 pixels, so a longer one may break. A cell across several columns adds nothing to them.

With `scroll: "x"`, an app lays each column at `minmax(min, 1fr)`: the columns share the table's width evenly, none narrower than its `min`. When they add up to more than the table has (the `mins` and the gaps between them), the table is that wide inside itself and scrolls sideways, as a reply's table in the chat does. A table without `scroll` has even columns, `minmax(0, 1fr)`, as from an older instance.

A table the person changes ([Tables the person changes](weft-spec.md#tables-the-person-changes)) has `edit`: `{"table": "groceries", "add": true, "delete": true}`, the shared table its changes write, or `{"handler": "h2", …}` for logic's `onEdit`. Each cell that changes holds one field, an `input` (`text`, `number`, `date`, `time` or `checkbox`) or a `select` (`menu`), with `edit`, `{"row": 4, "field": "qty"}`, the row's `id` (`null` in the row with `adds`, the empty one at its foot, whose fields have its words as their `placeholder`). A cell's field is named by the table, the row and the column, `t0.4.qty` (`t0.new.qty` in the row that adds), so a device that sorted or filtered the table changes the row it sees; a row without an `id` is named by its place in the data. The × that deletes a row is a `box`, `t0.4.x`, with `edit` `{"row": 4, "delete": true}` and its `press`: the `rows` action deleting it, or the handler, with `confirm` when the table asks.

- An app draws each field as its words until it's pressed (a `checkbox` stays a check box, and writes at once), then the field, focused. Tab and Shift+Tab move to the next and the last field across, row by row; Enter, Shift+Enter and the up and down arrows to the same column's field in the row below or above (the arrows not in a list of choices); Escape puts it back as it was.
- When the person leaves it or presses Enter, a field whose value changed (and isn't empty, in the row that adds) sends `view.action` with `action: "rows"`, `node` (the field's id) and `value`, its new value, or, with logic, `view.event` with `node`, the table's `handler` and the value. The instance makes it the row's change, or what `onEdit` hears ([protocol.md, "Views"](../protocol/protocol.md#views)). The app draws the new value until the view comes back changed.

### Pressing

FormCard, its grouped fields and editable rows expand to ordinary nodes. The form collects named fields in tree order, including any inside a folded `details`. A FormNote is an `input` of kind `area`, not a separate action.

`press` is one of:

- `{"action": "reply", "value": "Book Fjellro"}`, and so for `agent`, `open`, `copy`, `routine` and `rows` (its value `{table, set, where}`): the app sends `view.action` with them;
- `{"handler": "h3"}`: the app sends `view.event` with the node's id, the handler and `null`;
- `{"submit": true}`: inside a `box` with `form`, the app sends that form's action or handler with its fields' values by `name`, `{"From": "Oslo", "Bike": true}`;
- `{"sheet": "add"}`: the app opens the view's `sheet` named `add`, sending nothing ([Menus and sheets](#menus-and-sheets));
- with `confirm` (words), the app asks first, in place: the row the node is in (or the node, in a column) becomes the words, then Cancel and a button named as the node is, which sends the press.

A `box` with `form` (`{"action": "reply"}` or `{"handler": "h1"}`) holds fields: each `input`, `select` and `toggle` in it with a `name`. A `form` that replies sends its fields as lines, `Name: value`, in the order they're in. What the person puts in its fields stays in them until it's sent, also while the view isn't on screen ([chat.md, "What isn't sent yet"](chat.md#what-isnt-sent-yet)).

A field's `on` is a handler: the app sends `view.event` with its new value as it changes (text at most every 50 ms).

An `input` with `kind` `range` is the app's slider, its `on` hearing it as it slides, at most every 50 ms and always where it's left. One with `color` has a `#rrggbb` `value` and no `s`, its look the app's own: the iPhone's picker is the system's and the web's the browser's. The desktop's is a swatch that opens a popover above it with a shade area, a hue bar, loom's twelve colours, its `#rrggbb` and an eyedropper; while it's dragged, its `on` hears the colour at most once a frame. One with `checkbox` has `true` or `false`, and a form sends it as either.

An `input` with `kind` `date`, `time`, `datetime` or `month` has an ISO `value` (`2026-12-19`, `14:30`, `2026-12-19T14:30`, `2026-12`), and `min` and `max` the same way; `step` counts days, seconds or months. An app shows it as the person reads dates, and sends what was picked or typed as ISO. With `range`, its `value` is `{"from", "to"}`, two days. A `select` with `style` `radio` is round marks, one under the other; with `checks` it's check boxes, its `value` a list of the options ticked.

A field's `check` is what its form checks before it's sent: `{"required": true, "len": [3, 40], "pattern": "…", "error": "…"}`, any left out, `len` the least and most characters (either `null`). The instance does the checking, and an app sends the form as it is. When a form is wrong, the instance sends the device `view.invalid`, `{"errors": {"n5": "Fill this in"}}` by node ([protocol.md, "Views"](../protocol/protocol.md#views)): the app draws each such field with its `invalid` variant, and the words under it, after an alert icon, in `bad`, 12 px, until the field changes or another `view.invalid` comes.

A field (`input`, `select`, `toggle`) with `disabled: true` is locked, as an answered view has it: the app draws its `value` and takes no input, ignoring what was typed or picked in it before.

A `reply` press or a form that replies goes as the person's answer, `send` with `answer` naming the view, the node pressed (the button, or the form's `box`) and, for a form, its `values` by name; a form sent with `agent` sends `view.action` with `node`, the form's `box`. The instance keeps the answer and locks the view ([protocol.md](../protocol/protocol.md#send)).

### Files

An `input` with `kind` `file` is a file field ([Files](weft-spec.md#files)): `accept` (types and endings, `image/*,.csv`), `multiple`, `name`, `placeholder`, `on` (a handler, for logic) or `keep`, and `value`, the files it holds, each `{file, name, mime, size, w?, h?}`. A `box` with `drop` takes files: `{accept, multiple, on}` with logic, or `{accept, multiple, press: {action, value}}` without, its action `reply` or `agent`. A drop box's `multiple` is true unless it says false; a field's is false unless it says true.

A pick, a drop or a paste goes up as the composer's files do (`POST /files`, or the core's `file.upload`), at most 10, 25 MB each, of a kind `accept` takes. Then the app sends the list, `[{file, name, mime, size, w?, h?}]`, as what takes it says: `view.event` with the handler and the list as its `value`; `view.keep` with the field's name and the list; for a field in a form, nothing until the form is sent, its `values` holding the list by the field's name; for a drop box's `agent`, `view.action` with `node`, the box's `value` and the list as `files`; for its `reply`, `send` with the box's `value` as its words, or the files' names, and `answer` with `node` and the list as `files`. A form that replies names a field's files in its lines, `Receipt: IMG_2041.jpg`.

A press on a file field, or on a drop box with no `press`, picks files: the desktop's open dialog, the browser's, or the iPhone's menu of Photo Library, Take Photo and Choose File. A drop box is lit in the agent's colour while a file is over it. On the desktop and the web, files or a picture pasted after a press in a view go to the drop box or field nearest the press, or else the view's first. An app shows a field's files as their names, each picture small (its `file` is among the view's pictures), and the files picked here at once, from their own files here, until the view has them.

### Menus and sheets

A node may have `menu` ([Menus and sheets](weft-spec.md#menus-and-sheets)): `{"on": "press", "items": [ … ]}`, opened by a press of it (it has no `press` of its own then), or `{"on": "context", …}`, by a right click or a long press. Each item is `{"divider": true}` or `{"label": "Delete", "icon": "trash-2", "ops": [ … ], "keys": "⌘⌫", "checked": true, "disabled": true, "danger": true, "press": {"handler": "h4", "confirm": "Delete it?"}, "items": [ … ]}`, all but `label` left out where they don't hold: `ops` the icon's drawing as an `icon` node has it, `press` as above, its `confirm` asked in the menu itself, and `items` a submenu, whose items have none. An app draws a menu as its own menus are. Where a right click on the view opens the message's menu, a `context` menu's items go first in it, then a line.

A `sheet` is drawn only while it's open, over the chat, never in the view's own flow: its top row the agent's picture, the view's title and a close button, then its `title` and children. It opens from a press with `sheet` naming it, or while `open` is true. The person closes it with its close button, Escape or a press around it: the app sends `view.event` with the sheet's id, `close` and `null` where it has `close`, and keeps one with `open` closed until a drawing has `open` false. A form sent in a sheet opened by its name closes it. The apps close the sheets open when loom asks the person something.

The instance opens no sheet but from a press: a drawing of a script's that doesn't answer a press, or a view's first drawing, has each sheet that wasn't open before closed (`open` false).

### Dragging

A `box` with `sort` lets its children be dragged into a new order ([Dragging](weft-spec.md#dragging)): `{"on": "h2", "keys": ["wool", null]}` with logic (`keys`, each child's key where any has one, which the instance gives `onSort`), or `{"write": {"table": "tasks", "field": "order"}, "rows": [4, 7, 9]}` without, each child's row. A node with `drag`, `{"group": "card", "value": {"id": 4}}`, drags to a `box` whose `drop` has that `group`: `{"group": "card", "on": "h3"}` with logic, or `{"group": "card", "press": {"action": "rows", "value": {…}}}` without, its value's `{drag.…}` left for the instance to fill in.

- **Lifting.** On the desktop and the web, a press on a sortable's child or a node with `drag` that moves 4 px lifts it; one that doesn't is a press as before, and one on a field, a menu or a link in it is that's. With a finger on the web, one held 300 ms without moving lifts it, and one that moves first scrolls. On the iPhone a long press lifts it, with a light haptic tap. The chat doesn't scroll while it's held.
- **The lifted one** is drawn over everything at the pointer, where it was taken by, at 102% with a shadow (`{"y": 10, "blur": 24, "color": "#11111324"}` and `{"y": 2, "blur": 6, "color": "#11111314"}`, the dark theme's `#0000008c` and `#00000066`).
- **In a sortable**, its place is the gap: the children between where it was and where it'd land ease aside by its size and the box's gap, 200 ms, `out`, opening a gap where it'd land, the place among them whose middle the pointer has passed, along the box's direction (both ways in a box that wraps or a grid). Let go, it eases into the gap (150 ms), and the app draws the new order until a tree comes, or 3 s pass. Let go where it started, nothing goes. Its places count every child of the box, those hidden with `display: none` too, and while a new order shows before its tree comes, its children don't lift.
- **Dragged to a drop**, its place keeps it at 35% opacity. A `drop` of its group the pointer is over lights: a 2 px ring in `@accent` inside its edge and its background with `@accent/0.09` over it. Let go over one, the lifted one fades (150 ms) and its place stays faded until a tree comes, or 3 s pass. Let go elsewhere, it eases back (200 ms).
- **What goes.** A sort sends `view.event` with the box's id, `sort.on` and `{"from", "to"}`, or `view.action` with `action: "rows"`, `node` and the same `value`. A drop sends `view.event` with the drop's id, its `on` and `{"drag": "<the dragged node's id>"}`, or `view.action` with its press's `action`, `node` and that `value`. The instance answers a wrong one `bad_request` ([protocol.md, "Views"](../protocol/protocol.md#views)).
- Escape, or a pointer the system takes away, puts it back. Near a `scroll`'s edge (40 px), the drag scrolls that scroll, up to 12 px a frame. With less motion, nothing eases: the others move at once, and the lifted one has its shadow but stays its size.

### Input

A node in a view with logic may have `ptr`, `{"down", "move", "up", "hover", "wheel"}`, and `keys`, `{"down", "up"}`, each a handler, any of them left out. The app sends `view.event` with the node's id, the handler and what it heard:

- A pointer's value is `{x, y, id, kind, buttons, shift, alt, ctrl, meta}`. `x` and `y` are in the node's own pixels from its top left, or in a `draw`'s `vb` space, rounded to hundredths. `id` tells fingers apart on the iPhone (the desktop's mouse is 1), `kind` is `mouse`, `touch` or `pen`, and `buttons` is 1 while it's pressed.
- `down` is a press on the node. Once pressed, the node keeps the pointer: its `move`s, and its `up` when it's let go, come wherever the pointer goes, and the chat doesn't scroll under it.
- `hover` is the pointer moving over it unpressed, and `null` once it leaves.
- `wheel`'s value is `{x, y, dx, dy, shift, alt, ctrl, meta}`, `dy` more than 0 turned towards the person, in pixels. A wheel on the node doesn't scroll the chat.
- A key's value is `{key, code, shift, alt, ctrl, meta, repeat}`, named as the web names them (`ArrowLeft`, `KeyA`). Keys go to a view once the person has pressed inside it, until they press elsewhere or press Escape: to the node pressed last with `keys`, or its nearest one above. The app keeps its own shortcuts (Ctrl or ⌘ with a key) and typing in a field.
- A drawing's or a picture's `on_zoom` ([Zoom](#zoom)) goes at most once a frame too, its newest kept.
- Moves, hovers and wheels go at most once a frame, 16 ms, for each pointer, its newest kept and a wheel's turns added up. A press, a letting go or a key goes at once, after the moves before it.

### Filtering and sorting

A `select` or `input` (`search`) with `filter` (`"sales.region"`, a binding's name and a field) filters that data. When the person picks or types, the app sends `view.filter` with every filter it has set, `{"sales.region": "EU"}`, and every table it has sorted, and draws the `tree` it answers in place of the view's own, for itself alone; its `value` is what the filter is at in that tree. A table's head cell with `sort` (a field) sorts the table by it when it's pressed: the app sends `view.filter` with `sort` `{"t0": "total"}`, then `"-total"` on a second press, most first. After a `view.changed` the app sends `view.filter` again with what it has picked, while it has picked any. A view with logic has neither: its script filters.

A filter can also be a range, `{"visits.day": {"from": "2026-11-03", "to": "2026-11-12"}}`, which keeps the rows whose field is from `from` to `to`, both kept, compared as dates when they're dates and as numbers otherwise, and a chart's `pick` and `brush` send filters too ([Charts](#charts)): a chart's own brush by its `id`, `{"c0": {"from": 3, "to": 9}}`, which narrows that chart alone. A chart that picks by its own data is drawn from it filtered by everything but its own pick, so it keeps every bar.

## Style

`s` has only what the node sets; anything left out is CSS's initial value, or inherited for the text fields. Lengths are logical pixels.

| Field | What it is |
|---|---|
| `display` | `block` (the default for a `box`), `flex`, `grid` or `none` |
| `dir` | `row`, `col`, `row-rev` or `col-rev`; `flex`'s direction (a `box` with `dir` and no `display` is `flex`) |
| `wrap` | true to wrap |
| `gap` | `[row, column]` |
| `align` | `align-items`: `start`, `center`, `end`, `stretch` or `baseline` |
| `justify` | `justify-content`: `start`, `center`, `end`, `between`, `around` or `evenly` |
| `self` | `align-self`, as `align` |
| `content` | `align-content`, as `justify` with `stretch` |
| `grow`, `shrink` | Numbers |
| `basis` | A length |
| `cols`, `rows` | A grid's tracks: each a number (pixels), `"1fr"` (a fraction), `"auto"`, `"min"`, `"max"`, or `{"minmax": [a, b]}` |
| `flow` | `row`, `col`, `row-dense` or `col-dense` |
| `col`, `row` | Where it sits in its grid: `[start, span]`, `start` 0 for auto, `span` -1 for all |
| `pos` | `rel` or `abs` |
| `inset` | `[top, right, bottom, left]`, each a length or null |
| `z` | A number |
| `w`, `h`, `minw`, `minh`, `maxw`, `maxh` | A length |
| `aspect` | Width over height |
| `p`, `m` | `[top, right, bottom, left]`; a margin may be `"auto"` |
| `overflow` | `hidden`, `scroll` (both ways), `scroll-x` or `scroll-y` |
| `bg` | A paint |
| `fg` | A colour: the text's, an icon's, and `current` in a drawing |
| `bw` | Border widths, `[top, right, bottom, left]` |
| `bc`, `bs` | The border's colour, and `solid`, `dashed` or `dotted` |
| `r` | Corner radii, `[top-left, top-right, bottom-right, bottom-left]` |
| `ring` | `{"w", "color", "offset"}`, a line outside the border |
| `shadow` | A list of `{"x", "y", "blur", "spread", "color"}` |
| `opacity` | 0 to 1 |
| `blur`, `bblur` | A blur of the box, or of what's behind it, in pixels |
| `filter` | `{"grayscale", "brightness", "invert"}`, each 0 to 1 (brightness to 2) |
| `tf` | A transform: `{"rotate"` (degrees), `"scale": [x, y]`, `"tx"`, `"ty"`, `"skew": [x, y]`, `"origin": [x, y]` (fractions of the box), in 3D `"rx"`, `"ry"` (degrees), `"tz"` (pixels toward the eye), `"persp"` (the perspective a box gives its children, in pixels, 0 for none) and `"backface": false` (its back hidden)`}`. In order: moved (with `tz`), turned about x, then y, then in the plane, scaled and skewed, all about `origin`; `persp` is seen from in front of the box's middle |
| `hue` | Every colour it and what's in it paint turned round the colour wheel, in degrees, as CSS's `hue-rotate` |
| `tr` | A transition, which eases every change to its style, whatever made it: `{"props": ["colors", "opacity", "transform", "size", "layout"], "ms", "ease", "delay"}`. `size` eases its `w` and `h` when the old and the new are both pixels or both percentages; `layout` eases its place when what's around it moves it, measured in the nearest node around it with `layout`, or the view |
| `anim` | `{"name", "ms", "ease", "delay", "iter"` (a number or `"inf"`), `"dir"` (`normal`, `reverse`, `alternate`, `alternate-reverse`)`}`: one of the view's `keyframes`, or loom's own: `spin`, `spin-slow`, `pulse`, `bounce`, `ping`, `shimmer`, `pop`, `float`, `wiggle`, `shake`, `twinkle`, `draw` (in a drawing, a stroke drawn from none of it to all). Through its delay it shows its first frame |
| `enter` | Played when the node shows, and again when it leaves the tree and comes back: `{"fade": 0 to 1, "y", "x", "scale", "rotate"` (degrees), `"blur"` (pixels), `"ms"` (200), `"ease"` (`out`), `"delay"`, `"stagger"` (ms after each sibling before it that shows with it, from its parent's `stagger-N`)}`, from those to its own |
| `exit` | Played as the node leaves the tree, from its own to these, as `enter` (150 ms, `in`): the app keeps drawing it where it last was, over the rest, until it has played, and what's in it goes with it |
| `size`, `weight` | The text's size, and weight (400 to 700) |
| `font` | `sans` or `mono` |
| `italic` | true |
| `lh` | Line height, a multiple of the size; `lhpx` in pixels |
| `track` | Letter spacing, in ems |
| `talign` | `left`, `center`, `right` or `justify` |
| `case` | `upper`, `lower` or `cap` |
| `deco` | `underline`, `strike` or `none` |
| `num` | `tabular` |
| `clamp` | The most lines, with "…" after the last |
| `ws` | `nowrap`, `pre` or `pre-wrap` |
| `wbreak` | `words` or `all` |
| `select` | false when its text can't be selected |

The text fields (`fg`, `size`, `weight`, `font`, `italic`, `lh`, `lhpx`, `track`, `talign`, `case`, `deco`, `num`, `ws`, `wbreak`, `select`) are inherited by what's inside, as in CSS. Easings are `linear`, `in`, `out`, `in-out`, `spring` (loom's, the curve `[0.34, 1.56, 0.64, 1]`), `{"bezier": [x1, y1, x2, y2]}` (CSS's `cubic-bezier`, `x1` and `x2` from 0 to 1) and `{"spring": [k, c]}`, a spring of stiffness `k` and damping `c` with a mass of 1, let go from 0 towards 1. A spring takes its own time, whatever `ms` says: until it stays within a thousandth of 1, found by stepping its position each millisecond, 2000 ms at most (702 ms for `[170, 26]`). Every app works it out the same way.

With less motion, as the person's system asks, a `tr` eases only colours and opacity, an `enter` and an `exit` only fade, and an `anim` doesn't play. Nothing moves off screen.

A **length** is a number of pixels, `"50%"` of the box it's in, `"fit"` (as big as what's in it), `"auto"` or `"full"` (all of it, as `100%`).

A **colour** is `"@token"`, `"@token/0.15"` (that token, 15% opaque), `"#rrggbb"`, `"#rrggbbaa"`, `"transparent"` or `"current"`. The tokens are loom's own, from `design/tokens.toml`, in the theme the app shows: `bg`, `side`, `raised`, `raised-2`, `hover`, `active`, `line`, `line-strong`, `ink`, `ink-2`, `ink-3`, `button`, `button-ink`, `bubble`, `ok`, `bad`, `warn`, the thread colours (`periwinkle`, `mint`, `apricot`, `pink`, `sky`, `gold`, `lavender`, `grey`, `coral`, `moss`, `teal`, `plum`), `accent` (the agent's colour, a thread colour) and `chart-1` to `chart-8` (`periwinkle`, `mint`, `apricot`, `pink`, `sky`, `gold`, `lavender` and `coral`, in that order).

A **paint** is a colour, or a gradient with any number of stops: `{"linear": angle, "stops": [[at, colour], …]}`, the angle in degrees as CSS's (`90` is to the right), `at` from 0 to 1; `{"radial": [cx, cy], "stops": …}`, its middle as fractions of the box; or `{"conic": [cx, cy, angle], "stops": …}`, its middle as fractions of the box and the angle it starts from, in degrees clockwise from the top.

### Variants

`v` maps a variant to the style it changes: `hover`, `pressed`, `focus`, `disabled`, `selected`, `checked`, `open`, `current` (while the node's `step` is the one its sequencer plays), `invalid` (a field `view.invalid` named, until it changes), `group-hover` (while the nearest box with `group: true` in its style is hovered), `dark`, `light`, `sm` (the view is 420 px wide or more), `md` (600) and `lg` (800). Two together are joined by `+`, `"dark+hover"`. Each applies over `s` while it holds, in the order `sm`, `md`, `lg`, `dark`, `light`, then the states, and a joined one after its parts. A variant's `tf` applies part by part: the parts it gives (`rotate`, `scale`, `tx` and the rest) replace those under it, and the others stay.

## Drawings

A `draw` node is SVG and canvas alike, flattened by the instance into a list of ops in the space of its `vb`, which is scaled to the node's box keeping its shape (`fit: contain`, centred) or not (`fill`).

| `op` | Fields |
|---|---|
| `path` | `d`: the path as absolute commands, each a list: `["M", x, y]`, `["L", x, y]`, `["C", x1, y1, x2, y2, x, y]`, `["Q", x1, y1, x, y]`, `["Z"]` (the instance turns rects, circles, ellipses, lines, polygons, arcs and relative commands into these); `fill` and `stroke` (paints, or left out), `sw` (stroke width), `cap` (`butt`, `round`, `square`), `join` (`miter`, `round`, `bevel`), `dash` (a list), `even` (true for the even-odd rule), `draw` (how much of the stroke is drawn, from the path's start, 0 to 1, when it isn't all), `alpha`, effects |
| `text` | `x`, `y`, `text`, `size`, `weight`, `font`, `fill`, `anchor` (`start`, `middle`, `end`), `base` (`alphabetic`, `middle`, `hanging`), `alpha`, effects |
| `image` | `file` (a person's file, by SHA-256), or `url` while the instance hasn't taken it in, as an `img`'s (with `iw`, `ih` once it has); `x`, `y`, `w`, `h`, the box it covers, cut to it; `src`, `[sx, sy, sw, sh]`, the part of the picture in its pixels stretched over the box instead; `flip` (`x`, `y` or `xy`), mirrored in the box; `smooth`, false to keep its pixels sharp; `alpha`. `src`, `flip`, `smooth` and `alpha` are Weft 2 |
| `tiles` | A tile map: `file` or `url`, as an `image`'s; `tw`, `th`, a tile's size in the picture's pixels, the tiles numbered from its top left, row by row; `cols` × `rows` cells (1 to 256 each) filling the box `x`, `y`, `w`, `h`; `cells`, a tile number a cell, row by row, −1 for none. Each tile's edges meet the next's with no seam. Sharp unless `smooth`; `alpha`. Weft 2 |
| `dots` | Many circles: `xyr`, three numbers a dot (`[x, y, r, x, y, r, …]`); `fill`, a paint for all, or `fills`, a colour a dot; `alpha`, effects. Weft 2 |
| `rects` | Many rectangles: `xywh`, four numbers each; `r`, their corners; `fill` or `fills`; `alpha`, effects. Weft 2 |
| `pixels` | A grid of `cols` × `rows` cells (1 to 256 each) filling the box `x`, `y`, `w`, `h`: `palette`, colours, and `cells`, a character a cell, row by row (`0`–`9`, `a`–`z`, `A`–`Z`, `-`, `_` for the palette's first 64 colours; `.` for none); or `rgba`, the cells as RGBA bytes in base64. Sharp, cell by cell, unless `smooth`. `alpha`, effects. Weft 2 |
| `push` | Starts a group: `m` (a matrix `[a, b, c, d, e, f]`, as SVG's), `clip` (a path's `d`), `alpha`, effects. One that moves has `id`, `anim`, `enter`, `tr`, `tf` and `origin` ([Motion in drawings](#motion-in-drawings)) |
| `pop` | Ends the group the last `push` started |

A gradient's place in a drawing is in the drawing's space: `{"linear": [x1, y1, x2, y2], "stops": …}`, `{"radial": [cx, cy, r], "stops": …}`, `{"conic": [cx, cy, angle], "stops": …}` (the angle it starts from, in degrees clockwise from the top), each with any number of stops.

The **effects** are `blur` (how far, as a Gaussian's σ in the drawing's units), `shadow` (`{"x", "y", "blur", "color"}`, cast under what's drawn, its `blur` a radius as CSS's; a glow is one with no offset) and `blend` (`normal`, `multiply`, `screen`, `overlay`, `darken`, `lighten`, `plus` or `difference`, with what's under it in the drawing only). What has them is blurred, laid over its shadow, then blended. A `push` with effects draws its ops as one layer and applies them to that; a `push` with only `alpha` is the same as each op inside having it. A batch's shapes are drawn a colour at a time, so where two colours overlap either may be on top.

### Zoom

A `draw` or an `img` with `zoom`, `[least, most]` (the least 0.1 to 1, the most 1 to 20), zooms and pans in the app alone ([weft-spec.md, "Zoom"](weft-spec.md#zoom)). The app keeps, for each such node by its id, a scale `s` from least to most and where the part on show starts, `x` and `y` as fractions of the whole: zoomed in, the part on show stays inside the whole; zoomed out, the whole sits in the middle. A pinch or Ctrl or ⌘ with the wheel scales it about the pointer, by `e^(−dy × 0.004)` a wheel turn, keeping the point under it where it is; a double press goes to twice as big about the pointer, or back to 1 when it's zoomed in; a drag, or the wheel without Ctrl or ⌘, pans while `s` is more than 1, unless the node has `ptr` with `down` or `move`, which keeps its drags. A `draw` is drawn with its `vb` narrowed to the part on show, `[x0 + x·w, y0 + y·h, w / s, h / s]`, fitted as its `fit` says, so its pointer values stay in its `vb`; an `img` is drawn `s` times its size, moved by `x` and `y`, and cut to its box. `on_zoom`, a handler, hears the part on show, `{x, y, w, h}`, in the `vb` (fractions, for an `img`), rounded to hundredths, at most once a frame, as a move is ([Input](#input)).

### Motion in drawings

A `push` that moves has, besides `m`, what moves it, as a node's style has them: `anim`, `enter`, `tr` and `tf`, where `tf`'s `tx` and `ty` are numbers in the drawing's units. `origin` is the point it turns and scales about, `[x, y]` in the space of the ops inside it, which is the middle of their box unless the svg or canvas said otherwise. `id` names a group with an animation, an entrance or a transition within its drawing (the element's `id`, or `g0`, `g1`, … in order among those groups), so an app knows it from one tree to the next: when it first showed, when its animation started, and what its transform eases from. An app forgets the clocks of a group that isn't in the drawing any more, so one that comes back starts again. A group with only a `tf` has no clock and needs no `id`.

```json
{"op": "push", "m": [1, 0, 0, 1, 0, 0], "id": "g0", "anim": {"name": "spin", "ms": 4800, "iter": "inf", "ease": "linear"}, "origin": [170, 150]}
```

An app works out each moving group at each frame, as it does a node: its transition, then its animation through its keyframes, then its entrance, each with its clock. Its transform is about `origin`, after its `m`: moved (with `tz`), turned about x, then y, then in the plane, scaled and skewed. A path's `d`, `draw`, `fill` and `stroke` come from the keyframes of the nearest group around it that has them, and its own where none does. A group's `opacity` multiplies its `alpha`.

A drawing with a group that turns in 3D (`rx`, `ry`, `tz` or `persp` in its `tf`) is projected: each group's transform is a 4 × 4 matrix composed with those around it (as CSS's `transform-style: preserve-3d`), and every point of every op is taken through the matrices of the groups it's in into the drawing's plane, so the apps paint it as any other drawing. A shape's stroke and words are scaled as much as the plane around their start is. The drawing's own perspective is its node's `tf.persp`, seen from in front of the middle of its `vb`; a group's `tf.persp` is the perspective of what turns inside it, from in front of its `origin`. A group with `backface: false` that faces away is left out, with everything in it. Nothing is sorted by depth: ops are painted in their order.

While the system asks for less motion, each group is as its `tf` says, with no animation, entrance or transition.

### Particles

A `particles` node is a box the app throws particles from and moves itself, at the display's rate:

```json
{ "t": "particles", "id": "n4", "name": "pop", "spill": 200, "burst": 3,
  "s": { "pos": "abs", "inset": [0, 0, 0, 0] },
  "emit": { "count": 140, "rate": 0, "x": [0.5, 0.5], "y": [0.55, 0.55], "angle": [-160, -20],
            "speed": [380, 900], "gravity": [1100, 1100], "wind": [0, 0], "drag": [0.5, 0.5],
            "wobble": [0, 0], "spin": [-720, 720], "life": [1.4, 2.4], "size": [7, 12],
            "fade": [0.3, 0.3], "shape": ["rect", "circle"], "colors": ["@pink", "@sky"], "shrink": false } }
```

- `emit` has every field, the instance filling in what the view left out. Each pair is `[from, to]`, picked from at random for each particle. `x` and `y` are fractions of the box, `angle` degrees (0 to the right, -90 up), `speed` pixels a second, `gravity` and `wind` pixels a second², `drag` the fraction of speed lost a second, `wobble` the pixels it sways, `spin` degrees a second, `life` seconds, `size` pixels, and `fade` the end of its life, as a fraction, over which it fades. `shape` is `rect`, `circle`, `triangle`, `line` or `star`, and `colors` are colours, each particle taking one at random.
- `count` is how many a burst throws. A burst comes when `burst` changes, not when the app first draws the node. `rate` is how many it throws a second while it's on screen, already falling when it shows.
- A node with `fx: {"burst": "n4"}` bursts that node at once in the app when it's pressed, before its `press`.
- `spill` is how many pixels past its box they fly, at most 240; the chat's edges still cut them. The node takes no pointer.
- At most 2,000 are alive in a view. Each step is at most 50 ms. Particles go once their life is over, or once they're past the bottom or a side beyond `spill` and going away.
- While the system asks for less motion, nothing bursts and a stream shows still. Off screen, nothing moves.
- The apps move them alike, from a seed made of the node's id: the desktop with GPUI's quads and paths, the iPhone with a `TimelineView` and a `Canvas`, and the web with a canvas.

## Charts

The instance works out everything but the pixels:

```json
{ "t": "chart", "id": "n7", "kind": "line", "s": { "h": 208 },
  "x": { "ticks": [ { "at": 0, "label": "24 Nov" }, { "at": 0.5, "label": "27 Nov" }, { "at": 1, "label": "30 Nov" } ] },
  "y": { "ticks": [ { "at": 0, "label": "0" }, { "at": 0.333, "label": "100" }, { "at": 0.667, "label": "200" }, { "at": 1, "label": "300 ms" } ] },
  "grid": "y", "legend": "top",
  "series": [
    { "name": "api", "color": "@chart-1", "mark": "line", "curve": "smooth", "points": [ [0, 0.7], [0.1667, 0.773], … ] },
    { "name": "web", "color": "@chart-2", "mark": "line", "points": [ … ] } ],
  "goal": { "at": 0.833, "label": "SLO 250" },
  "tips": [ { "at": 0, "title": "24 Nov", "values": ["210 ms", "180 ms"] }, … ] }
```

- `kind` is the chart's type, for its look: `line`, `area`, `bar`, `hbar`, `stacked`, `scatter`, `pie`, `donut`, `heatmap` or `sparkline`. An `hbar`'s bars go across: the instance places each with its value along x and its row along y, the first row at the top, so `x` has the values' ticks and `y` the rows' words, its `tips` are at each row's place up the plot, its `goal` is at a value along x, and an app rounds each bar's right end.
- `x` and `y` are the axes, each with `ticks` at fractions of the plot from its start (the left, or the bottom), and `labels: false` when they're not drawn; a `sparkline` has neither.
- Each series has `mark`: `line` and `area` have `points`, `[x, y]` from 0 to 1, `area` filled down to `base` (0 unless it's stacked, when each point is `[x, y, y0]`); `bar` has `bars`, each `[x0, x1, y0, y1]`, its place as fractions; `dot` has `points` with a radius, `[x, y, r]`. A `pie` or `donut` has one series with `mark` `slices`: its `slices`, each `[from, to]` as fractions of the turn, starting at the top and going clockwise, with their `colors` and `labels`; a donut has `hole` on the chart, a fraction of its radius. A `heatmap` has one series with `mark` `cells`: its `cells`, each `[x0, x1, y0, y1, t]`, `t` from 0 to 1 between its two `colors`.
- `legend` is `top`, `bottom`, `right` or `none`, and `legend_items` what it lists: each `{name, color}`, a series or a slice. `goal` is a line across at a fraction, with its words (down, at a fraction across, for an `hbar`).
- `dots: true` on a line or area series draws a marker at each point on desktop and the web (`points={true}` in the source).
- `tips` are what hovering near each x shows (each row, for an `hbar`): its title and each series' value, as words, in the series' order.
- A chart that picks or brushes has `keys`, each tip's x as the data has it (a pie's, each slice's label, and null for Other), which is what its filters and handlers hear.
- `pick` is what pressing a tip does: `{"filter": "sales.region"}` sends `view.filter` with that key at the tip's key, or with null when it's the tip `picked` (an index into `tips`); `{"on": handler}` sends `view.event` to the handler with `{x, series}`, the tip's key and the series' name the press was nearest (or null), which the Worker fills out to `{x, series, value, row}`. An app draws a chart with `picked` with every mark at the other tips at 0.28 of its alpha and the picked x's word in ink and bold, and a line or area chart with a line down at it and its points marked.
- `brush` is what dragging across does, from the first tip inside the band to the last: `{}` sends `view.filter` with the chart's `id` as its key, `{"filter": "visits.day"}` with that key, each at `{"from", "to"}`, the two tips' keys; `{"on": handler}` sends `view.event` with that range. The band is drawn as ink at 7% with an edge of `ink-3` each side, its ends' tip titles in a box at its top. A chart with `range` is zoomed to it and draws a Reset at its top right, which sends the same with null. A chart that brushes has its `id`, `c0`, `c1`, … by its place among the view's charts.

The app draws the plot inside its node, leaving room on the left for the y ticks' words, below for the x's, and for the legend. The instance doesn't know how wide a chart is drawn, so where the x ticks' words would come within 6 px of each other, the app draws only every second, third and so on, the fewest skipped that clear each other, always with the first and the last; each tick keeps its place, its grid line and its tip.

## Maps

The instance finds the map's places and frames it; the app draws the tiles and moves it ([weft-spec.md, "Maps"](weft-spec.md#maps)).

```json
{ "t": "map", "id": "n1", "s": { "w": "full", "h": 288, "r": [12, 12, 12, 12] },
  "markers": [
    { "lat": 67.9326, "lon": 13.0885, "title": "Reine", "icon": "bed", "ops": [ … ], "color": "@accent" },
    { "lat": 68.0364, "lon": 13.3483, "title": "Nusfjord", "icon": "utensils", "ops": [ … ], "color": "@apricot",
      "press": { "action": "reply", "value": "Book lunch in Nusfjord" } } ],
  "route": [ [67.9326, 13.0885], [68.0364, 13.3483], [68.2342, 14.5683] ],
  "labels": true, "center": [68.110911, 13.8284], "zoom": 7.42, "fit": [67.9326, 13.0885, 68.2342, 14.5683] }
```

- Zoom is as Protomaps' styles have it: the world is 512 pixels wide at zoom 0, twice as wide at each zoom after, in Web Mercator. Tiles go to zoom 15, and a map is drawn to 18, past it.
- `fit` is `[south, west, north, east]` of the markers, route and area (none when the view gave a `zoom`), which an app fits to its own size, with 48 pixels of room above them for the labels, 60 at the sides and 24 below; `center` and `zoom` are that fit in 480 pixels across, for an app that doesn't fit. A map centred by the view has `center` and `zoom` and no `fit`.
- Each marker has `lat` and `lon`, its `title`, `icon` and `ops` (an `icon` node's), and `color`; with the view's logic, `value`, the marker as it was given, which a press sends the map's handler, `on`, as `view.event` with the map's `node`; without, `press`, an action with its value. A marker of a place not yet found has `place` and no `lat` or `lon`; the map then has `places`, the names it waits on, and no `center`, and an app draws it as a `raised-2` box until a `view.changed` brings it found.
- `route` and `area` are `[lat, lon]` points: the route a 2 px line in `accent` at 90 %, the area filled with `accent` at 16 % and edged at 70 %.
- `labels` false (more than 12 markers) draws only the squares, and a press on one shows its label until a press elsewhere.
- An app draws each marker as a label over its spot (`bg` with a `line-strong` border, 11.5 px words at weight 500 after the icon in the marker's `color`), with a tail pointing down to a 7 px square of its `color` on the spot, and `Protomaps © OpenStreetMap` in the bottom-left corner over a fade, linked to Protomaps' basemaps and to OpenStreetMap's copyright. Tiles are drawn in Protomaps' `grayscale` flavour, or `dark` when the view is.

## Changes

`view.changed`'s `tree` is the whole tree. For a view with data from outside, it carries `asks` each time, empty once nothing waits, and `data_errors`. A `view.frame` bigger than 8 KB has `ops` instead, the changes to the tree the app had at `base` (its `rev`): each `{"op": "set", "id", "node"}`, the node with that id and all inside it replaced; `{"op": "style", "id", "s", "v"}`, its style and its variants (null for none); `{"op": "runs", "id", "runs"}`, a text's words; or `{"op": "draw", "id", "ops"}`, a drawing's ops, so a canvas drawn again each frame doesn't send the tree around it; applied in order. An app whose view isn't at `base` leaves the frame and draws the next whole one.

## Limits

An app draws nothing of a view whose tree breaks these, and says "This view couldn't be drawn" in its place: 5,000 nodes, 64 deep, 20,000 ops in a drawing, 50,000 shapes in batches and 262,144 cells a view, 12 series and 2,000 points in a chart, 30 pictures, 8 `media`. It keeps 2,000 particles alive in a view at most.
