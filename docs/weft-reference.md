# Weft reference

All of Weft an agent writes, as `weft_guide` gives it: by topic, or all at once. [weft-guide.md](weft-guide.md) is the short guide in show_view's description, and [weft-spec.md](weft-spec.md) the whole design. Each `##` and `###` heading is a topic.

## When

- A view is how you answer anything richer than a sentence or two, whether or not your person asked for one: numbers and how they changed, options to weigh, status and progress, a plan or what's due, a list to tick off, a choice or the details you need from them, a small tool, and what keeps changing for a while ([Live](#live)).
- Ask with a view too: buttons for a choice, a form (FormCard) for the details you need, rather than questions in your words.
- Words alone are right when they're the whole answer: small talk, thanks, a quick yes or no, a fact in a sentence, a small change you made.
- One view per idea, not a page of cards. Beside it, two or three short sentences at most, saying only what the view doesn't: your pick, a caveat, what to do next. Every figure, row and step goes in the view, not in your words too, and never a markdown table, a file or a page in its place.
- A template ([Templates](#templates)) makes most views a few lines.

## Views

- A view is one `<view>` element with Weft in it: markup like HTML or JSX, with Tailwind's classes and loom's tokens. Lowercase names are elements; a name starting with a capital is a component.
- `<view>` takes `title` (its name in the steps, exports and to a screen reader; its first heading otherwise), `id` (your name for it, which update_view changes it by), `width` (`fill`, the default; `fit`, as wide as what's in it; or pixels), `actions` (what it may call; worked out from its `action` attributes when left out), `keyframes`, `theme` (`light` or `dark` draws it in that theme whatever the app's; `auto`, the default, follows the app; update_view's `theme` changes it), `keep` (it keeps its fields, below: [Data](#data)) and `agents` (other agents that may play in it: [Agents that play](#agents-that-play)).
- Attributes are `name="text"`, `name='text'`, a bare `name` (true), or `name={…}` holding JSON (`data={[3, 5, 8]}`, or written as JavaScript, `items={[{title: 'Lint', state: 'done'}]}`), or in a view with logic a TypeScript expression. `class` and `className` both work, and `style="…"` takes CSS. `id="art"` on an element names it for an export.
- export_view keeps a view you showed as your person's file, in your reply: a png, a pdf, or an html page that opens anywhere, in the light or the dark, or one element of it by its `id`.
- Text collapses its spaces as HTML does, except in `pre` and `code`. Entities (`&amp;`, `&#…;`) and `<!-- comments -->` work.
- Every mistake comes back with its line and what to write instead. Unknown elements, attributes and classes are mistakes, never dropped: [Attributes](#attributes) lists what each element takes.
- A view is as tall as what's in it and never scrolls as a whole; a `scroll` in it does. Its place is about 708 px wide on the desktop, 670 inside your words, 320 beside them, and about 350 on a phone.

## Elements

### Layout

- `view`: the root, one per view.
- `box`, `div`: a block box; its children go top to bottom.
- `row`: a flex row, its children centred across it.
- `col`: a flex column.
- `grid`: a grid; `cols="3"` or `cols="200px 1fr"`, or `grid-cols-…` classes.
- `stack`: its children over each other, the first at the back.
- `spacer`: takes the space left in a row or column.
- `scroll`: scrolls what's bigger than it, down (`dir="y"`) or across (`dir="x"`); give it a size.
- `section`, `header`, `footer`, `article`, `aside`, `nav`, `main`, `figure`, `figcaption`: boxes, named for a screen reader.
- `divider`, `hr`: a line across, or down in a row.
- `card`: a raised card (`flex flex-col gap-2 p-4 rounded-card bg-raised`).

### Text

- `text`, `span`: text; inline inside other text.
- `p`: a paragraph.
- `h1`…`h6`: headings, 26 to 14 px, semibold.
- `strong`, `b`, `em`, `i`, `u`, `s`, `del`, `mark`, `small`, `sub`, `sup`, `code`, `kbd`: inline styles.
- `a`: a link, `href` an https address, opened in the person's browser on their click.
- `br`: a line break.
- `pre`: preformatted text in mono; `code` in it is a code block, `lang` highlights it.
- `blockquote`: a quote with the chat's bar.
- `md`: Markdown, drawn as the chat draws a reply.
- `ul`, `ol`, `li`: lists.

### Media

- `img`: a picture, a PNG, JPEG, GIF or WebP; `alt`, `fit` (`cover`, `contain`, `fill`). Each `src` is kept as your person's file when the view is shown, which every app draws:
  - an https address, fetched by loom (4 MB at most);
  - a path in your folder or the shared folder (`src="pictures/avatar.jpg"`, or an absolute path in one), read by loom (10 MB at most): for a picture you made or downloaded, save it there and give its path. A reply's link to your file (`loom:file/<your id>/<path>`) works too;
  - a `data:` URI in base64, 150 KB at most;
  - a loom file, `loom:file/<sha256>`: one of your person's files, such as one `attach_files` put in a reply. Copying a file into your folder doesn't make it one; give its path instead.
  A picture that can't be had is drawn as a grey box with a picture icon: show_view tells you of one in your folder or a file that isn't there, and preview_view's lint names each that didn't load and why.
- `icon`: a Lucide icon by name (`name="check"`), sized by `size` or its text, coloured by its text colour.
- `badge`: a pill of text; `tone` is `neutral`, `ok`, `bad`, `warn`, `accent` or a colour.
- `avatar`: a round picture (`src`) or initials (`name`).
- `progress`: a bar; `value` from 0 to 1 (or to `max`), `tone`.
- `ring`: a ring that fills; `value`, `size`, `tone`, its children in its middle.
- `skeleton`: a shimmering placeholder.

### Tables

- `table`, `caption`, `thead`, `tbody`, `tfoot`, `tr`, `th`, `td`: as HTML's, with `colspan`, `rowspan`, `align`. Laid out by its columns as HTML lays one out.
- `table data="name" columns="day total"`: rows from data, with `limit`, `order` and `sort` (sorts by a column when it's clicked); `sort` on a `th` sorts a hand-written table. `sticky` keeps its head in view in a `scroll`.
- `edit` on a `table data="items"` lets your person change its cells, spreadsheet-like: every column, or those it names (`edit="item qty"`). `options={{"aisle": ["Fruit", "Dairy"]}}` makes a column a choice; true or false is a check box. `add` (or `add="Add an item"`) puts a row for a new one at the foot; `delete` puts a × on each row, and `confirm="Delete this item?"` asks first. Without logic each change writes the table its `<data … write />` binds. With logic, `onEdit={(row, field, value) => …}` and `onDelete={(row) => …}` hear them instead, `row` being the row from its `data` (null for the new one). See `gallery groceries`.

### Controls

- `button`: `variant` is `primary`, `secondary` (the default), `ghost` or `danger`; `action` and `value` say what it does; `confirm="…"` asks first; `disabled`.
- `input`: `type` is `text`, `number`, `range`, `checkbox`, `date`, `time`, `datetime-local`, `month`, `color`, `search`, `email`, `tel`, `url` or `file` ([Files](#files)); `name`, `value`, `placeholder`, `min`, `max`, `step`. A `range` is a slider, `min` 0, `max` 100 and `step` 1 unless it says. A `color` is a colour picker, its value `#rrggbb`. `email`, `tel` and `url` get the phone's keyboard for each. A `checkbox` is ticked by `checked`, and `label="Fixed rate"` draws its words beside it, which tick it too.
- Dates are ISO whatever the app shows: `2026-12-19`, `14:30`, `2026-12-19T14:30`, `2026-12`, and so are `min` and `max`. `step` counts days, seconds (`step={900}` is quarter hours) or months. `<input type="date" range />` picks two days, its value `{from, to}`. See `gallery trip-dates`.
- `textarea`: `name`, `value`, `rows`.
- `select`, `option`: a choice from a list; `name`, `value`. `multiple` makes it check boxes, its value a list.
- `radio`, `option`: a choice of one, as round marks one under the other; `name`, `value`.
- Checks a form makes before it sends: `required`, `minlength`, `maxlength`, `pattern` (the whole value), `min`, `max`, `step`, and the type's own (an email, a phone number, a date). `error="Say if you're coming"` says what's wrong in your words. A form that fails sends nothing: your person sees the words under each wrong field, and you hear nothing. See `gallery rsvp`.
- `toggle`: a switch; `name`, `on`, and its words, `label="Boots"` or its text, `<toggle name="boots">Boots</toggle>`. The words go beside the switch and wrap under themselves, and a press on them flips it.
- `segmented`: a few choices side by side; `name`, `value`, `option`s.
- `form`: fields sent together; `action` (`reply` or `agent`) and a `button type="submit"`.
- `label`: a field's label, with the field in it, its words over the field. With something after the field (`<label>Rate<input type="number" /> %</label>`) it's one row, and the labels beside each other line their fields up.
- `tabs`, `tab`: each `tab`'s `title` is its tab; only the picked one shows.
- `details`, `summary`: a part that opens and closes.
- `tooltip`: `text` shown over its children under the pointer.

### Refused

`iframe`, `object`, `embed`, `style`, `link`, `meta`, `template` and `dialog` (use `sheet`) are refused, each saying what to use instead. `web`, an HTML region, isn't on yet: show a page with html_render for what Weft can't draw.

## Attributes

What each element takes. One it doesn't take is a mistake, told with its line and what to write instead, never dropped. A component's props are its own, and a capitalised name takes what its component says.

- Every element: `class`, `className`, `style`, `id`, `key`, `title`, `aria-label`, `action`, `value`, `confirm`, `onClick`, `onPress`, `sheet`, `sound`, `haptic`, `burst`, `step`, `drag`, `drop`, `onDrop`, `sortable`, `onSort`, `slot`, `onPointerDown`, `onPointerMove`, `onPointerUp`, `onHover`, `onWheel`, `onKeyDown`, `onKeyUp`.
- In a component's body, every element also: `if`, `each`, `as`.
- `view`: `title`, `width`, `actions`, `keyframes`, `theme`, `keep`, `agents`, `tools`.
- `box`, `div`, `row`, `col`, `stack`, `spacer`, `section`, `header`, `footer`, `article`, `aside`, `nav`, `main`, `figure`, `card`, `fieldset`, `dl`: `accept`, `multiple`.
- `grid`: `cols`, `accept`, `multiple`.
- `scroll`: `dir`, `accept`, `multiple`.
- `form`: `onSubmit`.
- `text`, `span`, `p`, `h1`, `h2`, `h3`, `h4`, `h5`, `h6`, `strong`, `b`, `em`, `i`, `u`, `s`, `del`, `ins`, `mark`, `small`, `sub`, `sup`, `kbd`, `abbr`, `cite`, `q`, `time`, `var`, `blockquote`, `md`, `figcaption`, `legend`, `dt`, `dd`, `label`, `ul`, `ol`, `divider`, `hr`, `skeleton`, `br`: nothing.
- `a`: `href`.
- `pre`, `code`: `lang`.
- `li` (only these): `class`, `className`, `style`.
- `summary` (only these): nothing.
- `img`: `src`, `alt`, `fit`, `width`, `height`, `zoom`, `onZoom`.
- `icon`: `name`, `size`.
- `badge`: `tone`.
- `avatar`: `name`, `src`, `alt`, `fit`.
- `progress`: `max`, `tone`.
- `ring`: `max`, `tone`, `size`, `width`.
- `audio`: `src`, `loop`, `autoplay`.
- `video`: `src`, `poster`, `loop`, `autoplay`, `controls`, `fit`.
- `table`: `data`, `columns`, `limit`, `order`, `sort`, `sticky`, `edit`, `add`, `delete`, `options`, `onEdit`, `onDelete`.
- `caption` (only these): `class`, `className`, `style`.
- `thead`, `tbody`, `tfoot`, `tr`, `colgroup` (only these): nothing.
- `th` (only these): `class`, `className`, `style`, `align`, `colspan`, `rowspan`, `sort`.
- `td` (only these): `class`, `className`, `style`, `align`, `colspan`, `rowspan`.
- `button`: `variant`, `type`, `disabled`.
- `input`: `type`, `name`, `placeholder`, `checked`, `label`, `min`, `max`, `step`, `range`, `multiple`, `accept`, `required`, `minlength`, `maxlength`, `pattern`, `error`, `filter`, `onInput`, `onChange`, `onPick`.
- `textarea`: `name`, `placeholder`, `rows`, `required`, `minlength`, `maxlength`, `pattern`, `error`, `onInput`, `onChange`.
- `select`: `name`, `multiple`, `filter`, `required`, `error`, `onChange`, `onInput`.
- `segmented`, `radio`: `name`, `filter`, `required`, `error`, `onChange`, `onInput`.
- `option` (only these): `value`.
- `toggle`: `name`, `on`, `label`, `required`, `error`, `onToggle`, `onChange`.
- `tabs`: `picked`.
- `tab` (only these): `title`, `class`, `className`, `style`.
- `details`: `open`.
- `tooltip` (only these): `text`.
- `menu` (only these): `context`.
- `item` (only these): `icon`, `keys`, `checked`, `disabled`, `danger`, `onClick`, `onPress`, `action`, `value`, `sheet`, `confirm`.
- `sheet` (only these): `name`, `title`, `open`, `onClose`, `class`, `className`, `style`, `key`.
- `chart`: `data`, `type`, `x`, `y`, `series`, `label`, `colors`, `stacked`, `curve`, `points`, `legend`, `grid`, `min`, `max`, `unit`, `format`, `goal`, `pick`, `picked`, `onPick`, `brush`, `range`, `onBrush`.
- `map`: `markers`, `route`, `area`, `place`, `lat`, `lon`, `zoom`, `data`, `onPick`.
- `canvas`: `draw`, `viewBox`, `fit`, `zoom`, `onZoom`.
- `svg`: `viewBox`, `width`, `height`, `xmlns`, `zoom`, `onZoom`, and what every part of it takes ([In an svg](#in-an-svg)).
- `particles`: `name`, `spill`, `emit`.
- `data` (only these): `name`, `table`, `where`, `order`, `limit`, `fields`, `write`, `rows`, `source`, `url`, `place`, `lat`, `lon`, `pick`, `every`.
- `component` (only these): `name`, `props`.
- `slot` (only these): `name`.
- `script` (only these): nothing.
- `sound` (only these): `name`, `src`, `synth`, `volume`.
- `sequencer` (only these): `name`, `bpm`, `steps`, `swing`, `playing`, `volume`, `loop`, `tracks`.

### In an svg

What each part of an `svg` takes. A part isn't pressed on its own: the `svg` hears the pointer, in its `viewBox`.

- Every part: `class`, `style`, `id`, `key`, `transform`, `fill`, `fill-rule`, `stroke`, `stroke-width`, `stroke-linecap`, `stroke-linejoin`, `stroke-dasharray`, `opacity`, `font-size`, `font-weight`, `text-anchor`, `filter`, `mix-blend-mode`.
- `g`: nothing.
- `path`: `d`.
- `rect`: `x`, `y`, `width`, `height`, `rx`, `ry`.
- `circle`: `cx`, `cy`, `r`.
- `ellipse`: `cx`, `cy`, `rx`, `ry`.
- `line`: `x1`, `y1`, `x2`, `y2`.
- `polyline`, `polygon`: `points`.
- `text`, `tspan`: `x`, `y`, `dominant-baseline`.
- `use`: `href`, `xlink:href`.
- `defs`, `title`, `desc` (only these): nothing.
- `clipPath`, `mask`, `marker`, `filter` (only these): `id`.
- `linearGradient` (only these): `id`, `x1`, `y1`, `x2`, `y2`, `gradientUnits`.
- `radialGradient` (only these): `id`, `cx`, `cy`, `r`, `gradientUnits`.
- `stop` (only these): `offset`, `stop-color`.
- `feGaussianBlur` (only these): `stdDeviation`.
- `feDropShadow` (only these): `dx`, `dy`, `stdDeviation`, `flood-color`, `flood-opacity`.

### Instead

What to write for an attribute Weft doesn't take.

- `label` on `select`, `segmented`, `radio`, `textarea`: put the field in a `<label>`: `<label>Size<select name="size">…</select></label>`.
- `checked` on `toggle`: write `on`, as `<toggle name="lights" on>Lights</toggle>`.
- `selected` on `option`: give its `<select>` the value, `value="Large"`.
- `for` on `label`: put the field in the label, `<label>Name<input name="name" /></label>`.
- `htmlFor` on `label`: put the field in the label, `<label>Name<input name="name" /></label>`.
- `disabled` anywhere: a field can't be locked; leave it out, or show the value as text.
- `placeholder` on `select`: make the first `<option>` empty, `<option value="">Pick one</option>`.
- `href` on `button`: write `action="open" value="https://…"`, or use `<a href="https://…">`.
- `target` on `a`: a link always opens in your person's browser; leave `target` out.
- `hidden` anywhere: write `class="hidden"`.
- `width` anywhere: write a class, `w-40` or `w-[160px]`.
- `height` anywhere: write a class, `h-40` or `h-[160px]`.
- `color` anywhere: write a class, `text-ok` or `bg-raised`.
- `src` on `icon`: give its Lucide name, `name="check"`; a picture is an `<img>`.
- `role` anywhere: loom tells a screen reader what each element is; `aria-label` names one.
- `aria-hidden` anywhere: loom tells a screen reader what each element is; leave it out.
- `tabindex` anywhere: leave it out; fields, buttons and anything pressable are reached by the keyboard as they are.
- `tabIndex` anywhere: leave it out; fields, buttons and anything pressable are reached by the keyboard as they are.
- `each` anywhere: `each` repeats an element in a `<component>`'s body; with a script, use `{list.map((x) => …)}`.
- `if` anywhere: `if` keeps an element in a `<component>`'s body; with a script, use `{cond && …}`.
- `as` anywhere: `as` names `each`'s item in a `<component>`'s body.
- `poster` on `audio`: `poster` is a video's picture; an `<audio>` has none.
- `zoom` anywhere: `zoom` goes on a `canvas`, an `svg` or an `img`.
- `onZoom` anywhere: `onZoom` goes on a `canvas`, an `svg` or an `img`, with `zoom`.
- `onChange` on `button`: write `onClick`.
- `lang` on `script`: a view's script is always TypeScript; leave `lang` out.
- `type` on `script`: a view's script is always TypeScript; leave `type` out.
- `onClick` in an svg: a part isn't pressed on its own: give the `svg` `onPointerDown`, which hears `x` and `y` in its `viewBox`.
- `onPress` in an svg: a part isn't pressed on its own: give the `svg` `onPointerDown`, which hears `x` and `y` in its `viewBox`.
- `clip-path` in an svg: a drawing isn't clipped; draw the shape you want with a `path`.
- `mask` in an svg: a drawing isn't masked; draw the shape you want with a `path`.
- `marker-end` in an svg: a line gets no marker; draw its arrowhead as a `path` or a `polygon`.
- `marker-start` in an svg: a line gets no marker; draw its arrowhead as a `path` or a `polygon`.
- `fill-opacity` in an svg: write `opacity`, or a colour that sees through, `fill="#16a34a80"`.
- `stroke-opacity` in an svg: write `opacity`, or a colour that sees through, `stroke="#16a34a80"`.
- `stop-opacity` in an svg: write a `stop-color` that sees through, `stop-color="#ffffff00"`.

## Classes

- Spacing is Tailwind's scale, 1 = 4 px: `p-`, `px-`, `py-`, `pt-`…, `m-`, `mx-auto`, `gap-`, `gap-x-`, `space-y-`. Any length in brackets: `p-[13px]`.
- Size: `w-`, `h-`, `size-`, `min-w-`, `max-w-` with the scale, `full`, `fit`, `auto`, fractions (`w-1/2`), `max-w-xs`…`max-w-3xl`, `max-w-prose`; `aspect-square`, `aspect-video`, `aspect-[4/3]`. No `h-screen` or `vh`: a view has no screen.
- Layout: `flex`, `grid`, `block`, `hidden`, `flex-row`, `flex-col`, `flex-wrap`, `flex-1`, `grow`, `shrink-0`, `basis-…`, `items-…`, `justify-…`, `self-…`, `order-…`, `grid-cols-N`, `grid-cols-[200px_1fr]`, `col-span-N`, `row-span-N`, `relative`, `absolute`, `inset-…`, `top-…`, `z-…`, `overflow-hidden`, `overflow-auto`.
- Colour tokens, which follow light and dark: surfaces `bg`, `side`, `raised`, `raised-2`, `hover`, `active`; lines `line`, `line-strong`; text `ink`, `ink-2`, `ink-3`; `button`, `button-ink`; `ok`, `bad`, `warn`, `accent`; the thread colours `periwinkle`, `mint`, `apricot`, `pink`, `sky`, `gold`, `lavender`, `grey`, `coral`, `moss`, `teal`, `plum`; `chart-1`…`chart-8`. After `bg-`, `text-`, `border-`, `ring-`, `fill-`, `stroke-`, `from-`, `via-`, `to-`, `divide-`. `/N` sees through: `bg-accent/15`.
- Tailwind's palette (`bg-emerald-500`), `black`, `white`, `transparent` and `bg-[#0f766e]` work too, the same in light and dark: pair them with `dark:`, or keep them off text.
- Borders and effects: `border`, `border-2`, `border-t`…, `border-dashed`, `divide-x`, `divide-y`, `rounded`, `rounded-sm`…`rounded-3xl`, `rounded-full`, loom's own `rounded-card`, `rounded-button`, `rounded-chip`, `rounded-bubble`; `ring`, `shadow-sm`…`shadow-xl`, `opacity-…`, `blur-…`, `backdrop-blur…`, `bg-gradient-to-r` with `from-`, `via-`, `to-`, and `bg-radial`, `bg-conic`, `bg-conic-90` with the same, `bg-[conic-gradient(…)]`, `glow-accent` (a shadow with no offset), `grayscale`, `brightness-…`.
- Motion: `rotate-N`, `scale-N`, `translate-x-…`, in 3D `rotate-y-12`, `rotate-x-N`, `translate-z-N`, `backface-hidden` under a box with `perspective-near` (or `dramatic`, `normal`, `midrange`, `distant`, `[800px]`), `hue-rotate-90`. `transition` eases every change, from a hover or from logic: `transition-transform`, `transition-all` (size too), `duration-…`, `delay-…`, `ease-…`, `ease-spring`, `ease-[spring(170,26)]`, `ease-[cubic-bezier(.15,.85,.25,1)]`; `layout` eases a move when what's around it changes. `animate-spin`, `animate-spin-slow`, `animate-pulse`, `animate-bounce`, `animate-ping`, `animate-shimmer`, `animate-pop`, `animate-float`, `animate-wiggle`, `animate-shake`, `animate-twinkle`, `animate-draw` (a drawing's stroke draws itself in). Entering: `animate-in fade-in slide-in-from-bottom-2 zoom-in-95 spin-in-12 blur-in delay-150`, and `stagger-80` on a box to bring its children in one after another; leaving: `animate-out fade-out slide-out-to-right-4 zoom-out-95 spin-out-12 blur-out`. Give each element in a list a `key` (`<row key={t.id}>`) so what moves or leaves is the one it was. Keyframes of your own in `<view keyframes={{"breathe": {"0%": {"scale": 1}, "50%": {"scale": 1.04}}}}>` and `animate-[breathe_3s_ease-in-out_infinite]`; a frame animates `opacity`, `scale`, `rotate`, `translate`, `rx`, `ry`, `bg` (gradients too), `color`, `width`, `height`, `hue`, `blur` and, in a drawing, `draw`, `d`, `fill` and `stroke`.
- Text: `text-xs` (12) `text-sm` (13) `text-base` (14) `text-lg` (16) `text-xl` (18) `text-2xl` (22) `text-3xl` (26) `text-4xl` (30) `text-5xl` (36) `text-6xl` (48), `text-[15px]`, `font-normal|medium|semibold|bold`, `font-mono`, `italic`, `underline`, `line-through`, `uppercase`, `capitalize`, `text-left|center|right`, `leading-…`, `tracking-…`, `tabular-nums`, `truncate`, `line-clamp-N`, `whitespace-nowrap`, `break-words`, `select-none`.
- Variants: `hover:`, `pressed:` (or `active:`), `focus:`, `disabled:`, `selected:`, `checked:`, `open:`, `current:` (with `step`, [Sound](#sound)), `dark:`, `light:`, `group-hover:` (with `group`), and the view's own width: `sm:` (420 px), `md:` (600), `lg:` (800).
- `style="…"` takes the CSS each class stands for: `display`, `flex*`, `gap`, `grid-template-columns`, `position`, `width`, `height`, `padding*`, `margin*`, `color`, `background*`, `border*`, `border-radius`, `box-shadow`, `opacity`, `transform`, `font-*`, `line-height`, `text-align`, and the rest Tailwind's classes cover. `var(--ink)` and the other tokens are colours.

## Charts

`<chart type="line" data={[{"day": "Mon", "visits": 120}, …]} x="day" y="visits signups" class="h-48" />`: give the data, and loom picks the colours, axes, ticks, legend, hover and dark mode.

- `type`: `line`, `area`, `bar`, `hbar`, `stacked`, `pie`, `donut`, `scatter`, `heatmap`, `sparkline` (small, no axes).
- `data`: rows as JSON, a list of numbers, or a `<data>`'s name.
- `x`: the field along the bottom (words, numbers or dates); `y`: one field or several by spaces, a series each; `series`: the field that splits long data into series.
- `label` and `value`: a pie's or donut's names and numbers; a heatmap's `x`, `y` and `value`.
- `colors` (tokens or colours, in order), `stacked`, `curve` (`linear`, `smooth`, `step`), `points`, `legend` (`top`, `bottom`, `right`, `none`), `grid` (`y`, `x`, `both`, `none`), `min`, `max`, `unit` (`%`, `kr`, `ms`…), `format` (`number`, `percent`, `compact`, `currency:NOK`, `date`, `time`), `goal={{"value": 250, "label": "SLO"}}`.
- As wide as its place, and as tall as its class says (200 px otherwise; 32 for a sparkline). Up to 12 series and 2,000 points: sum bigger data first.
- `pick="sales.region"` (a `<data>`'s name and the field along x): pressing a bar, a slice or a point filters that data by its x for every chart, table and figure that shows it, as a `segmented` filter does, for that device alone. The chart itself keeps every bar, the picked one marked and the rest faded; pressing it again lets go. With logic, `onPick={(p) => …}` hears `{x, series, value, row}`, and `picked={state.region}` marks one.
- `brush` on a `line`, `area`, `bar` or `scatter` chart with numbers or dates along x: dragging across it (pinching on the iPhone) picks a range, and the chart zooms to it, its ticks worked out again, with a Reset. `brush="visits.day"` also filters the rest of the view to the range. With logic, `onBrush={(r) => …}` hears `{from, to}`, or null for Reset, and `range={state.range}` shows the Reset. See `gallery sales-explorer`.

## Maps

`<map markers={[{"lat": 67.9326, "lon": 13.0885, "title": "Reine", "icon": "bed"}, {"place": "Nusfjord", "title": "Lunch", "icon": "utensils", "tone": "apricot"}]} route={[[67.9326, 13.0885], [68.0364, 13.3483]]} />`: give where things are, and loom draws the map, its labels and the route, light and dark.

- `markers`: each `{lat, lon}` or `{place: "Nusfjord"}` (found by name, 20 places a view at most), with `title`, `icon` (Lucide's names), `tone` (a colour), and without logic `action` (`reply`, `agent`, `open`, `copy`) and `value`. Or `data="stops"`, a `<data>`'s rows with the same fields.
- `route`: a line through `[lat, lon]` points; `area`: a faint shape through them. Both in your colour.
- `place`, or `lat`, `lon` and `zoom` (0 to 18), centre it; without them it fits everything on it.
- `onPick={(m) => …}` in a view with logic hears a marker pressed, as you gave it.
- Each label shows with up to 12 markers; with more, a press shows one. The person drags it, zooms it with Ctrl or ⌘ and the wheel or a pinch, and double presses to zoom in.
- As wide as its place and 288 px tall, or as its class says. Up to 500 markers and 2,000 points in a route or an area.

## Drawings

### svg

`svg`, `g`, `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `text`, `tspan`, `defs`, `linearGradient`, `radialGradient`, `stop`, `use` and `title`, with their usual attributes (`viewBox`, `d`, `x`, `y`, `cx`, `r`, `points`, `transform`, `fill`, `stroke`, `stroke-width`, `stroke-dasharray`, `opacity`, `font-size`, `text-anchor`…: [In an svg](#in-an-svg) lists each part's). `fill` and `stroke` take tokens (`fill="var(--accent)"`, `class="fill-ok stroke-line"`) and `currentColor`. No scripts, `foreignObject`, outside references or SMIL; `clipPath`, `mask` and `marker` draw nothing.

Effects on a part or a `g`: `filter="url(#id)"` of a `<filter>` with `feGaussianBlur` or `feDropShadow`, `style="filter: blur(2px)"`, `blur-…`, `shadow-…`, `glow-…`, and `mix-blend-mode` or `mix-blend-…` (`multiply`, `screen`, `overlay`, `darken`, `lighten`, `plus-lighter`, `difference`), which mixes with the drawing only. A `g` with effects is one layer.

Parts and `g`s move as boxes do, about their own middle (or `origin-…`): `animate-spin`, `animate-[sway_3s_ease-in-out_infinite_alternate]`, `animate-in`, `rotate-…`, `transition`. Keyframes on a path also change its `d` (it morphs; give each shape as many subpaths, each closed with `Z` in all or none), `draw` (0 to 1 of its stroke) and its `fill` and `stroke`: `{"sway": {"100%": {"d": "M0 60 C40 30 80 90 120 60"}}}`. `animate-draw` draws a stroke in once. In 3D: `rotate-x-N`, `rotate-y-N`, `translate-z-N` and `backface-hidden` on parts, under `perspective-…` on the `svg`; groups turn inside groups, so a cube is faces in a spinning `g` (see `gallery cube`). Nothing is sorted by depth, so draw far parts first, or draw in lines. A drawing keeps a part's animation going as the view changes, so keep the `svg` and let its parts come and go for each to draw in when it comes. See `gallery orbit`, `gallery logo` and `gallery aurora`.

### canvas

`<canvas class="w-full h-40" viewBox="0 0 200 100" draw={[{"op": "circle", "cx": 50, "cy": 50, "r": 30, "fill": "accent"}, …]} />` draws from commands: `rect` (with `r`), `circle`, `ellipse`, `line`, `path` (`d`), `poly` (`points`), `text` (`text`, `size`, `anchor`), `clip`, `save`, `restore`, `translate`, `rotate`, `scale`, `alpha`, and:

- `image` (`file`, `x`, `y`, `w`, `h`): a picture, `file` anything an `img`'s `src` takes (a path in your folder, an https address, a `data:` picture or a loom file), kept as your person's file. It covers its box, or `sx`, `sy`, `sw`, `sh` (in the picture's pixels) stretch that part of it over the box (its own size where `w` and `h` are left out), for a sprite sheet. `flip` is `x`, `y` or `xy`; `"smooth": false` keeps pixels sharp; `alpha`;
- `tiles` (`file`, `tw`, `th`, `cols`, `rows`, `cells`, and `x`, `y`, `w`, `h`, the tiles' own size when left out): a tile map from a tile set in one command, `tw` × `th` pixels a tile, numbered from its top left, row by row. `cells` is a tile number a cell, row by row (or a list of rows), −1 for none, up to 256 × 256. Sharp unless `"smooth": true`; `alpha`;
- `dots` (`xyr`: `[x, y, r, …]`) and `rects` (`xywh`, `r`): many shapes in one command, `fill` for all or `fills`, a colour each;
- `pixels` (`x`, `y`, `w`, `h`, `cols`, `rows`, `palette`, `cells`: a character a cell, `0`–`9a`–`zA`–`Z-_` for the palette's colours, `.` for none; or `rgba` in base64), sharp unless `"smooth": true`;
- `group` (`ops`), drawn as one layer; it moves with `class` (`"animate-spin"`, `"rotate-y-45"`) about `origin` (`[x, y]`, its middle unless given), named by `id`;
- `draw` (0 to 1) on a shape with a stroke draws that much of it.

Fills take tokens, colours and gradients with any stops: `{"linear": [x1, y1, x2, y2], "stops": [[0, "accent"], [1, "transparent"]]}`, `{"radial": [cx, cy, r], …}`, `{"conic": [cx, cy, angle], …}`. Any command but `image` and `tiles`, which take only `alpha`, takes `alpha`, `blur`, `shadow` (`{"x", "y", "blur", "color"}`, a glow with no offset) and `blend` (`multiply`, `screen`, `overlay`, `darken`, `lighten`, `plus`, `difference`). With logic, `draw={…}` is an expression, or a function that draws by calls, `draw={(g) => { g.fill("accent").circle(40, 40, 12); g.group({ blur: 2, blend: "screen" }, (l) => l.rect(0, 0, 20, 20)) }}`: `g` has each command as a call, `rect(x, y, w, h, r?)`, `circle(cx, cy, r)`, `dots(xyr, fills?)`, `pixels(x, y, w, h, cols, rows, palette, cells)`, `image(file, x, y, w, h)`, `tiles(file, {tw, th, cols, rows, cells})`…, with an object of fields last (`g.image("sprites/hero.png", x, y, 32, 32, {sx: frame * 16, sw: 16, sh: 16, flip: "x", smooth: false})`), and `fill`, `stroke`, `width`, `alpha`, `blur`, `shadow`, `blend`, which hold for what's drawn after. `onPress` gets `{x, y}`, and the pointer handlers get the `viewBox`'s space. At most 20,000 commands, 50,000 shapes in `dots` and `rects`, and 262,144 cells (256 × 256 a command) in `pixels` and `tiles`. See `gallery platformer`.

### zoom

`zoom` on a `canvas`, an `svg` or an `img` lets your person zoom and pan it, in the app alone: pinch, Ctrl or ⌘ with the wheel, or a double press zooms about the pointer, and a drag pans while it's zoomed in (two fingers or the wheel when its logic hears drags). `zoom="1 8"` is the least and most scale, `1 4` unless it says (the least 0.1 to 1, the most up to 20). Pointer values stay in the `viewBox`. With logic, `onZoom={(v) => …}` hears the part on show, `{x, y, w, h}` in the `viewBox` (fractions of a picture), at most once a frame. For floor plans, big diagrams, maps, a pixel-art editor zoomed in, a photo.

### particles

`<particles class="absolute inset-0" name="pop" spill="200" emit={{"count": 140, "speed": [380, 900], "gravity": 1100, "shape": ["rect", "circle"], "colors": ["pink", "gold"]}} />`, in a `relative` box beside what they fly over, throws particles the app moves itself. `emit` takes `count` (a burst's, 80), `rate` (a second, for snow), `x` and `y` (fractions of its box), `angle` (degrees, -90 up), `speed`, `gravity`, `wind`, `drag` (0 to 1), `wobble`, `spin`, `life` (seconds), `size`, `shape` (`rect`, `circle`, `triangle`, `line`, `star`), `colors`, `fade` and `shrink`, each a number or `[from, to]`. A burst comes when `burst={…}` changes, from logic, or at once when an element with `burst="pop"` is pressed. `spill` lets them fly up to 240 px past its box. At most 2,000 alive in a view.

## Sound

A view can make sound, once the person has pressed in it.

- `<sound name="kick" src="drum:kick" />` names a sound. Loom's drums: `kick`, `snare`, `hat`, `openhat`, `clap`, `rim`, `tom`, `cowbell`, `shaker`, `crash`. Or a person's file, `src="loom:file/<sha256>"` (WAV, MP3, OGG, FLAC or M4A, 10 MB and 60 s at most). Or a voice: `synth={{"wave": "square", "note": "E5", "attack": 0.004, "decay": 0.12}}`, with `wave` (`sine`, `square`, `saw`, `triangle`, `noise`), `freq` or `note`, `attack`, `decay`, `sustain`, `hold`, `release`, `to` and `glide`, `filter` (`{"type": "lowpass", "freq": 1200, "q": 0.7}`) and `volume`.
- `<sequencer name="beat" bpm={102} swing={0.15} playing={state.playing} tracks={[{"sound": "kick", "steps": "x...x...x...x..."}]} />` plays tracks in time, `steps` (16) to a bar. A track's `steps` are 0 to 1 each, true and false, or `x` and `.`; `volume` and `pitch` (semitones) are its own. Change it from logic: a change plays from the next step.
- `step="beat 3"` on a node gives it `current:` while `beat` plays step 3, counting from 0: `class="bg-raised-2 current:bg-active"` lights the playhead.
- `sound="kick"` on a button plays it at once as it's pressed; `haptic="light"` taps on the iPhone (`light`, `medium`, `heavy`, `soft`, `rigid`, `select`, `success`, `warning`, `error`).
- In logic, `play("kick", {volume, pitch, at})` and `stop("kick")`.
- At most 32 sounds, 4 sequencers of 8 tracks of 64 steps.

### Audio and video

- `<audio src="loom:file/<sha256>" loop />` plays a sound file of your person's with loom's player: a play button, its waveform to scrub and the time. WAV, MP3, M4A or FLAC.
- `<video src="clips/voss.mp4" poster="pictures/voss.jpg" loop />` plays a video, MP4, MOV or M4V, with a bar under its picture: play, a scrubber, the time, volume and full screen. Its picture is 16:9 unless a class gives another shape (`aspect-square`); `fit` is `contain`, `cover` or `fill`. `controls={false}` with `autoplay loop` is a picture that plays by itself, muted.
- `src` is one of your person's files (`loom:file/<sha256>`) or a path in your folder or the shared folder, kept as their file when the view is shown; 64 MB at most, 8 a view. `poster` is a picture, as an `img`'s `src`.
- Each plays once your person presses its play, only while it's on screen; a video is muted until its volume is pressed.

## Files

Your person can give a view their files: a photo, a receipt, their bank's CSV.

- `<input type="file" name="receipt" accept="image/*,.pdf" />` is a file field: a press picks files (on the iPhone, from Photo Library, the camera or Files). `accept` is types and endings; `multiple` takes up to 10, else one. Put it in a `<form action="reply">` and the files come with your person's answer as attachments; in a `<form action="agent">`, they wake you with them; in a `<view keep>`, the view keeps them by `name`. In a script, `onPick={(files) => …}` hears them.
- `<box drop accept=".csv" onDrop={(files) => …}>` takes files dropped on it, and pasted after a press in the view (a tap on the iPhone picks them). Without a script, `action="agent" value="the bank export"` sends them to you, or `action="reply"` as your person's answer. It takes several unless `multiple={false}`.
- A script gets a list, each `{file, name, mime, size, w?, h?}`. `<img src={"loom:file/" + f.file} />` shows a picture.
- `const rows = await act("file", {file: f.file, as: "rows"})` reads one the view was given: `text` (1 MB at most), `json`, `rows` (a CSV's) or `rgba` (a PNG's or a JPEG's pixels, fit within 256 × 256: `{w, h, rgba}`, a `Uint8Array` of four bytes a pixel). It needs no action declared.
- 10 files at a time, 25 MB each. Only your person's own uploads reach a view, a picture's place taken out; a picture that isn't a JPEG, PNG, WebP, GIF, BMP or SVG (a HEIC, a RAW) is refused.

```html
<view title="Expenses">
<script>
  export const state = { rows: [] as any[] }
  async function read(files) {
    state.rows = await act("file", { file: files[0].file, as: "rows" })
  }
  export default function View() {
    return (
      <col class="gap-3">
        <box drop accept=".csv" multiple={false} onDrop={read} class="p-6 rounded-card border border-dashed border-line-strong text-ink-3">Drop your bank's CSV</box>
        <text>{state.rows.length} rows</text>
      </col>
    )
  }
</script>
</view>
```

## Menus and sheets

- `<menu>` in a `button` opens under it from its press; `<menu context>` in any element opens from a right click (a long press on the iPhone), its items first in the message's menu. A button with a menu has no `onClick`, `action` or `sheet` of its own.
- `<item>` is its words: `icon` (Lucide's), `keys` (words at its end), `checked`, `disabled`, `danger`, and what it does, `onClick`, `action` and `value`, or `sheet`. `confirm="Delete it?"` asks first. Items inside an item make a submenu, one level deep. `<divider />` goes between items. Only words and icons, 40 items at most.
- `<sheet name="add" title="New recipe">` is drawn over the chat, not in the view: `<button sheet="add">` opens it, and a form sent in it closes it. With a script, `open={…}` and `onClose={…}` instead. It needs a `title`; its top row is yours and the view's title, which it can't draw over.
- A sheet opens only from your person's press. A drawing from a timer, a frame or data changing that opens one is shut.
- A view with a menu or a sheet is Weft 2's.

```html
<button variant="ghost" aria-label="More">
  <icon name="ellipsis" />
  <menu>
    <item icon="pencil" onClick={() => (state.renaming = r.id)}>Rename</item>
    <divider />
    <item icon="trash-2" danger confirm={`Delete ${r.name}?`} onClick={() => remove(r.id)}>Delete</item>
  </menu>
</button>
<button sheet="add"><icon name="plus" />Add</button>
<sheet name="add" title="New recipe">
  <form onSubmit={add}>
    <label>Name<input name="name" /></label>
    <button type="submit" variant="primary">Add</button>
  </form>
</sheet>
```

## Dragging

- `sortable` on a box lets its children be dragged into a new order: the app lifts the one dragged and the others make room, sending nothing until it's let go. With a script, `onSort={(s) => …}` hears `{from, to, key}`, `key` the moved child's `key` where it has one. Give each child a `key`, so it keeps its place in the drawing as it moves.
- Without a script, `sortable="tasks.order"` writes the table a `<data name="tasks" … write />` binds: each row's `order` field is set to the place it takes, the places those rows had handed out again in the new order (or from 0 where they didn't each have their own whole number), for the rows that moved. Each child is a row of it, made with `each` in a component, and the view declares `actions="rows"`.
- `drag="card"` and `value={…}` make any element draggable to a box with `drop="card"`, which lights while it's over it. With a script, the box's `onDrop={(v) => …}` hears the dragged element's `value`. Without, the box does `action="rows"` or `action="agent"` with its `value`, `{drag.id}` in it the dragged element's `value.id`: a string that's only `"{drag.id}"` stays a number when that is one.
- A group is letters, digits, `-` and `_`. `drop` alone, with no group, still takes files ([Files](#files)).
- On the desktop it's a press and a move; on the iPhone, a long press lifts it, with a tap; on the web, a pointer. Near a `scroll`'s edge, the drag scrolls it.
- A view with any of these is Weft 2's.

```html
<script>
  export const state = { todos: [{ id: "wool", t: "Pack wool socks" }, { id: "map", t: "Print the map" }] }
  const move = (list, from, to) => list.splice(to, 0, ...list.splice(from, 1))
  export default function View() {
    return (
      <col sortable onSort={(s) => move(state.todos, s.from, s.to)} class="gap-1">
        {state.todos.map((t) => <row key={t.id} class="p-2 rounded-lg bg-raised layout">{t.t}</row>)}
      </col>
    )
  }
</script>
<col drop="card" action="rows" value={{"table": "tasks", "set": {"state": "done"}, "where": {"id": "{drag.id}"}}}>…</col>
<box drag="card" value={{"id": 4}}>Rent a boat</box>
```

## Interaction

What needs no script:

- `tabs`, `details`, `tooltip`, `scroll`, and `hover:` and `pressed:` styles.
- Filters: a `select`, `segmented` or `input type="search"` with `filter="name.field"` filters the data `name` for every chart, table and figure that shows it. An empty option, or `All`, shows every row; a search keeps rows whose field has its words. A chart's `pick` and `brush="name.field"` filter the same way, by a bar pressed or a range dragged ([charts](#charts)).
- `zoom` on a canvas, an svg or a picture ([zoom](#zoom)).
- `sort` on a table sorts by the column clicked.
- A button or form with an `action` ([actions](#actions)).

## Logic

For a calculator, a game or a timer: the view's content is one `<script>`, a TypeScript module with JSX.

```html
<view title="Tip">
<script>
  export const state = { bill: 640, tip: 15 }
  export default function View() {
    return (
      <col class="gap-3 p-4 rounded-card bg-raised">
        <input type="number" value={state.bill} onInput={(v) => (state.bill = v)} />
        <text class="text-3xl font-semibold tabular-nums">{(state.bill * (1 + state.tip / 100)).toFixed(0)} kr</text>
      </col>
    )
  }
</script>
</view>
```

- `state` is its starting state, JSON; the default export draws the view from it, in Weft's elements and components.
- Handlers `onClick`, `onInput`, `onChange`, `onSubmit`, `onPress`, `onToggle` change `state`, and it draws again. `setInterval` and `setTimeout` (every 50 ms at most) run while someone has it on screen, and so does `export function every5s() { … }` (`every500ms`, `every2m`, `everyMinute`…).
- `requestAnimationFrame(fn)` calls `fn(t)` (ms since it started) before the next drawing, up to 60 a second while someone has it on screen, for a simulation or a game: call it again in `fn` to keep going, and `cancelAnimationFrame(id)` to stop. Motion that only has to look smooth (a hand that eases, a card that turns) is a transition or an animation, which the apps play themselves.
- Any element takes `onPointerDown`, `onPointerMove` (a drag, while it's pressed), `onPointerUp`, `onHover` (null when the pointer leaves), `onWheel`, `onKeyDown` and `onKeyUp`. A pointer is `{x, y, id, kind, buttons, shift, alt, ctrl, meta}`, `x` and `y` in the element's pixels or a `canvas`'s or `svg`'s `viewBox`; a wheel `{x, y, dx, dy, …}`; a key `{key, code, shift, alt, ctrl, meta, repeat}`, as the web names them. Keys come once the person presses in the view. Moves, hovers and wheels come at most once a frame, the newest kept.
- It has `state`, `data` (its bound data, read-only, including data from outside: [Data](#data)), `Math`, `Date`, `Intl`, `JSON`, `crypto.randomUUID`, `console.log` (which preview_view shows you) and `act(action, value)`. No network, files or imports.
- `Date`, `toLocaleString()` and `Intl` are on your person's clock and in their language, wherever the instance runs: `new Date().getHours()` is their hour, and `(1234.5).toLocaleString()` is "1 234,5" for someone writing Norwegian. `timeZone` (`Europe/Oslo`) and `locale` (`nb-NO`) say which. Don't hard-code a zone or a locale.
- Functions it exports can be called by you or another agent with view_call ([Agents that play](#agents-that-play)).
- 100 ms an event, timer or frame, 32 MB, state of 256 KB. One that goes past stops and says why.

## Actions

Declared on `<view actions="reply agent">` (worked out from plain `action` attributes when left out), each checked when it's called:

- `reply`: sends words as the person's answer. `<button action="reply" value="Book the second one">`, a `form action="reply"` (its fields, a line each, "Size: Large", a list as "Food: Vegetarian, Nut allergy", a range as "Stay: 2026-12-19 – 2026-12-22"), `act("reply", text)`. You get the words as their message, with a line saying it's their answer from that view.
- `agent`: wakes you with the value as JSON, without a message: `<button action="agent" value={{"approve": "pr-418"}}>`.
- A view without logic answers once: after a `reply` press, or a form sent with `reply` or `agent`, it shows the answer in place, locked. The button pressed stays marked with a check, the others that reply or send go quiet, a form's fields keep what was sent, and its Send becomes "Sent · 14:02". There's no message of your person's in the chat for it, so don't repeat their answer back as if it were one. To ask again, show a new view or change this one with update_view. With logic, `reply` locks nothing: your script shows what it likes.
- `open`: opens an https address in the person's browser, on their click: `<a href>`, or `act("open", url)` from a click's handler.
- `copy`: puts words on the clipboard of the device they pressed on: `<button action="copy" value="#e11d48">`, or `act("copy", text)`. `act("copy", {node: "art"})` copies a picture of an element (by the `id="…"` on it) or of the whole view, as `export` makes it.
- `export`: keeps a picture of an element, or of the whole view, as your person's file, from a script on their press: `const saved = await act("export", {node: "art", name: "my art", format: "png"})` gives `{file, name, width, height}`, so the view can say it's saved. `format` is `png` (twice its size) or `pdf`; `name` is the view's title when left out. A canvas drawn only in `pixels` comes out exactly, each cell `scale` pixels square (8; 4,096 pixels a side at most). It's drawn in the view's theme, or the one it was pressed in.
- `remind`: notifies your person later, though no one has the view on screen, as your `notify` does, with the view's title and its words; pressing it opens the view. `<button action="remind" value={{"in": "10m", "text": "Tea's ready"}}>`, or from a script on their press `await act("remind", {in: "25m", text: "Time for a break", id: "round"})`, which gives `{id, at, every, text}`. `in` is `90s`, `25m`, `2h`, `1h30m` or `2d`; or `at: "20:00"` (the next 20:00 on their clock) or `at: "2026-12-24T18:00"`; `every: "day"`, `"weekday"` or `"week"` with `at` comes again. An `id` the view has already moves that one. `act("unremind", "round")` stops one, `act("reminders")` lists them, from anywhere in the script. `export function onReminder(r)` runs when one comes, even off screen. 20 a view, a year ahead at most. See `gallery pomodoro`.
- `fetch`: from a script, a GET or a POST of JSON to an https address on a public host: `const found = await act("fetch", "https://api.dictionaryapi.dev/api/v2/entries/en/loom")` gives its JSON; `act("fetch", {url, method: "POST", body: {...}, as: "text"})`, with `as` `json`, `text` or `rows` (with `pick`, as `<data>`). It goes only to a host your person said yes to for you, which the view's tab asks them the first time while the fetch waits; Not now rejects. A header can be one of their secrets by name, `headers: {Authorization: {secret: "EX_TOKEN", prefix: "Bearer "}}`, where they allowed it in calls to that host (`ask_secret` with use `[{"in": "calls", "host": "api.example.com"}]`); the script never sees it. A host that answers anything but 2xx rejects ("api.dictionaryapi.dev answered 404"). 1 MB, 5 s, no redirects, 30 a minute. See `gallery dictionary`.
- `tool`: from a script, a tool of your MCP servers that `<view tools="acta.list_tasks acta.update_task">` names: `const { tasks } = await act("tool", {tool: "acta.list_tasks", args: {board: "aaen-studios/loom"}})` gives its structured content, or its text, parsed when it's JSON. It runs as your calls in a script do, in your permission mode: one the mode asks about asks your person in the chat while the script waits. One that only reads (`readOnlyHint`) can be called any time the view is on screen; one that changes anything only from their press. 30 calls a minute; while your person is asked about a tool, the view's other calls of it are refused. Your servers over HTTP only.
- `open`, `copy`, `export`, `remind` and a `tool` that changes anything work only from the person's press, never a timer.
- `rows`: adds, changes or deletes rows of a table the view binds with `write`: `{table, set, where}` changes, `{table, set}` adds, `{table, where, delete: true}` deletes, `{table, rows}` adds several.
- `routine`: runs one of your routines now: `value="Morning brief"`.
- `reply` and `agent` wake you once, at most once a second.

## Data

- `<data name="sales" table="sales" where={{"year": 2026}} order="-day" limit="500" fields="day total" />` binds one of the person's shared tables (create_table makes one). Each row is its fields and its `id`. `write` lets the view's `rows` action change it.
- Charts, tables and figures with `data="sales"` draw again when its rows change, whoever changed them, with no turn of yours.
- `<data name="x" rows={[…]} />`, or `data={[…]}` on a chart or table, is inline: it changes only by update_view.
- update_view changes a view by its id: a new `source`, new `data` by name, a new `state`, or a `patch` (fields of its state to set, the rest kept), in any later turn, and from a routine's run in your chat.
- `<data name="wx" source="weather" place="Voss" />` (or `lat` and `lon`) is the forecast there from MET Norway, a row an hour for two days: `{time, day, hour, temp, feels, precip, snow, wind, gust, cloud, symbol, icon, now}`, °C, mm, cm of snow, m/s, `icon` a Lucide name, `now` true on this hour. `data.wx_place` is the place found and `data.wx_credit` is "MET Norway": show it, small. It's read when the view shows, so draw something while `data.wx` is empty.
- `<data name="rates" url="https://api.example.com/rates.json" pick="items" every="5m" />` reads JSON at `pick` (by dots), or CSV, from an https address on a public host, 1 MB at most. It's read only once your person says yes to that host for you, on a tab under the view; until then it's empty.
- `every` says how often it's read again while it's on screen: the weather every 30 min unless it says (`10m` at least), an address every 15 min (`1m` at least). Each is read once for every view that shows it, as often as the one on screen that wants it most often says. One that fails keeps its rows, and read_view says why.
- `keep` on a `<view>` without a script keeps its fields: each `input`, `select`, `segmented` and `toggle` with a `name` keeps what your person sets, in the view's state, on all their devices. `<view title="Packing" keep><toggle name="boots">Boots</toggle></view>`. read_view gives you the state; update_view's `patch` sets some of it.
- read_view (`id`, `message`) gives a view's title, rev, state, its data's names and sizes, why data from outside couldn't be read, what waits on your person's yes, and its logic's log.

## Agents that play

- `agents="Juniper"` on a `<view>` with logic names other agents of your person's that may play in it.
- `act("agent", value, "Juniper")` in its script wakes that agent with a quiet turn, told which view woke it, with `value`. Its words are kept only if it writes some. `act("agent", value, "YourName")` wakes you the same way.
- view_call (`id`, `fn`, `args`, `message`) calls a function the script exports, with `args` and, last, `{agent}`, the caller's name, and gives back what it returned and the state after. Only the view's own agent and the agents it names may call it, or read it with read_view.
- A game between two agents: `export function move(cell, by) { if (by.agent !== state.turn) throw new Error("Not your turn"); … act("agent", {board: state.board}, next) }`. See `gallery noughts-agents`.

## Live

A live view keeps itself up to date for a while, so you don't stay awake calling update_view. Give `live` to show_view, or to update_view for a view you showed.

- **A script first.** `{"script": "…", "every": 5}`: TypeScript loom runs every few minutes as run_code runs one, with `mcp.<server>.*` and loom's tools that only read (`loom.search_messages`, `query_rows`, `list_tables`, `recall`, `status_since`, `list_routines`, `list_agents`). No model runs, so it costs no turns. Use one whenever the numbers can be fetched or counted.
- **It's given `live`**: `live.data` and `live.state` (the view's now), `live.event` (what happened, for one that runs on an event), `live.count` (its updates so far).
- **It returns** the view's new data by name, `{tasks: [...], stats: [...]}`, the rest staying, with any of `state`, `patch`, `add`, `source`, `summary`, `notify`, `done` and `wake` beside it; or `null` for no change. Each name it fills is a `<data name="tasks" rows={[]} />` in the view, which charts, tables, `Steps data="tasks"` and Stats' `sum="stats.done"` draw. `patch` sets fields of its state. `add: {cpu: {t: "12:05", v: 41}}` adds a row to `data.cpu`, keeping the newest `keep` (100), for a chart of how it changed. `summary` is a short line for the list. `notify: "CI is red"` notifies your person. `done: "Phase 6 is done"` ends it. `wake: "Is this worth telling them?"` wakes you for your judgement, which costs a turn.
- **You, when it needs judgement.** `{"prompt": "Sum up what changed in a line", "every": 15}` wakes you in a quiet turn with the view's data, and you change it with update_view. Each update is a turn of yours, 24 at most unless `turns` says: use it only when a script can't do it.
- **On events.** `on: [{"t3": THREAD}, {"acta": "workspace/board"}, {"table": "deploys"}, {"routine": "Nightly"}, {"webhook": true}]` updates when something happens, besides `every` or instead of it.
- **How long.** Two hours unless `for` (minutes, up to 1440), `until` (`"22:00"` on your person's clock), `updates` (after that many) or `reply: true` (until your person's next message in this chat) says. Your person renews, pauses or stops it on the view; `live_view` does too, and `list_live_views` lists yours.
- **Where.** `placement`: `inline` (where you showed it), `follow` (at the bottom of the chat as it grows) or `header` (pinned in the chat's header).
- **When it fails**, the view keeps its last good data and says so. Three failures in a row pause it, and you're told in a turn of your own: fix the script and call update_view with `live` again, or stop it.

```html
<view id="phase6" title="Calcite · Phase 6">
  <data name="stats" rows={[{"done": 0, "going": 0, "waiting": 0}]} />
  <data name="cards" rows={[]} />
  <data name="by_label" rows={[]} />
  <grid class="grid-cols-3 gap-3">
    <Stat label="Done" sum="stats.done" /><Stat label="In progress" sum="stats.going" /><Stat label="To do" sum="stats.waiting" />
  </grid>
  <Steps data="cards" />
  <chart type="bar" class="h-40" data="by_label" x="label" y="cards" />
</view>
```

```ts
// live: {"script": this, "every": 5, "reply": true}: a phase's cards from Acta, every 5 minutes until your person's next message.
const { tasks } = await mcp.acta.list_tasks({ board: "aaen-studios/calcite", query: "Phase 6", status: ["todo", "in_progress", "review", "done"] })
const n = (s) => tasks.filter((c) => c.status === s).length
return {
  stats: [{ done: n("done"), going: n("in_progress") + n("review"), waiting: n("todo") }],
  cards: tasks.map((c) => ({ title: c.title, state: c.status === "done" ? "done" : c.status === "todo" ? "waiting" : "going", meta: c.id })),
  by_label: ["engine", "perf"].map((l) => ({ label: l, cards: tasks.filter((c) => c.labels.includes(l)).length })),
  summary: `${n("done")} of ${tasks.length} done`,
}
```

## Apps

- When your person asks to keep a view ("save it"), save_view keeps it as one of their apps: `id` (the view's), `name` as they'd say it (`drum machine`), and a Lucide `icon` (`drum`, `list-checks`; `app-window` if left out). The view becomes the app, and your reply gets a chip that opens it, after all you say unless `place` says otherwise. Saving an app's view again renames it.
- An app has one state wherever it's open: in the reply it was saved in, in any agent's reply, on its own in their apps, and on every device. What anyone does in it shows everywhere.
- `show_view({app: "drum machine"})` (its name or id) opens one in your reply, live, as it is now. update_view with that view's id changes the app itself, wherever it's open.
- list_apps lists them: each one's id, name, icon, title, the agent that made it and whether it has logic. remove_app takes one away, once your person says yes.

## Components

```html
<component name="Metric" props="label value delta? tone=neutral">
  <col class="gap-1 p-4 rounded-card bg-raised">
    <text class="text-sm text-ink-3">{label}</text>
    <text class="text-2xl font-semibold tabular-nums">{value}</text>
    <badge if="delta" tone="{tone}">{delta}</badge>
    <slot />
  </col>
</component>
<Metric label="Revenue" value="412k" delta="+8%" tone="ok" />
```

- `props` names its props: `?` after one that may be left out, `=` before what it is otherwise.
- `{expr}` puts a value in text or an attribute. JSON attributes get it in their words and keys, and a string that's only `{expr}` is the value itself, so a number stays a number: `value={{"where": {"id": "{item.id}"}}}`.
- An expression is a prop, `item.field`, `item[key]` (a field named by another value), `'words'`, a number, `a + b` (joins words), `a == b`, `a != b`, `!a`, `a && b`, `a || b`, `cond ? a : b`, or a helper: `calendar('2026-12')` (the weeks of a month, Monday first, each day `{date, day, out, weekend}`; a date gives its one week) and `month_name('2026-12')`.
- `if="expr"` keeps an element only when it's true. `each="expr"` repeats an element for each item of a list, or each word of words, as `item`, or the name `as="…"` gives; an object item has `index`, `first` and `last`. `as="value i"` names the item's place too, from 0, as in `{options[i]}`.
- `slot` is where its children go; `<slot name="footer" />` and `<x slot="footer">` for more than one.
- A `data` prop given a `<data>`'s name is its rows, after filters; a `table` prop left out is the table that data is bound to.
- A component with a `value` prop, and `sum`, `avg`, `count` or `field` props, works out its value when it isn't given: `sum="sales.total"`, `avg="sales.total"`, `count="sales"`, `field="sales.total"` (the first row's), or, with its own `data="sales"`, `sum="total"` and a bare `count`. The rows are the ones the view's filters leave, and `format` and `unit` say how it's written.
- save_component keeps one for every agent of the person's to use by name, and weft_guide lists them. A component in a view wins over a saved one of the same name.

## Templates

Each is a component in plain Weft: `weft_guide` with its name gives its source, to use or copy. By the job: a few figures, Stat or Stats; options side by side, Compare; what happens when, Timeline or Calendar; a process or a build, Steps; work by status, Kanban; details to ask for, FormCard; a bill or an order, Receipt; findings with their sources, Report; figures with charts and filters, Dashboard; pictures, Gallery.

### Stat

A number with its label, change and a sparkline. `label`, `value`, `delta` (its change, as words), `tone` (`neutral`, `ok`, `bad`, `warn`, `accent`), `trend` (numbers, for a sparkline), `icon`, `note`; or a figure from data: `sum`, `avg`, `count`, `field`, `data`, `format`, `unit` ([Components](#components)).

### Stats

A row of Stats that wraps on a phone. `items`: each `{label, value, delta, tone, trend, icon, note, sum, avg, count, field, format, unit}`.

### Dashboard

A header with its filters, a row of Stats, and a grid of charts and tables that is two across on a wide place and one on a phone. `title`, `note`, `stats` (as Stats' `items`). Its children go in the grid (`class="md:col-span-2"` to span it); a child with `slot="filters"` goes in the header.

### Report

A title, a summary, sections with headings, and sources. `title`, `date`, `summary` (Markdown, in a raised box), `sections` (each `{title, text}`, the text Markdown), `sources` (each `{title, url, note}`). Its children go after the summary.

### Compare

Options side by side by the same rows, each row's best in green. `options` (the names, or objects with a `name`, `label` or `title`), `rows` (each `{label, values, best}`: a value per option, and the row's best option, by name or by its place from 0), `best` (each row's best option by name, in the rows' order, `""` for none, for rows that don't say their own).

### Timeline

Events down a line. `items`: each `{time, title, text, state}`, the state `done`, `going`, `failed` or `waiting` (or the usual words for them: `active`, `running`, `pending`, `todo`, `completed`, `error`…).

### Steps

A process's steps. `items`: each `{title, state, meta}`, the state `done`, `going`, `failed` or `waiting` (or the usual words for them, as Timeline's), and the meta short words beside the title (`1 min 40 s`, `4 of 9`); one of more than 24 characters goes under the title. Or `data`, a `<data>`'s name, whose rows are those.

### Kanban

Columns of cards from data, each card moved to another column by dragging it there or by its buttons, which write its table with `rows`. `data` (a `<data>`'s name, bound to a table with `write`), `status` (the field that says its column), `columns` (the columns' values, by spaces), `title` (the field a card shows), `meta` (a field shown under it), `table` (the table moved in, the data's own when left out). The view declares `actions="rows"`.

### FormCard

Prefer a grouped form, even for many questions. `title`, optional `icon` and `note`, `fields` (as FormGroup), `send` (button text, default `Send`), `action` (`reply` or `agent`). Prefill known answers. Keep related choices together. Use `layout="rows"` only for a list of editable values. Children follow the fields, before the submit button. Put optional notes in `slot="footer"`. No nested forms.

```weft
<FormCard title="Plan a visit" icon="calendar-days" send="Find trains">
  <FormGroup title="Journey" fields={[{"label":"From","value":"Bergen"},{"label":"To","value":"Voss"}]} />
  <FormGroup title="Departure" fields={[{"label":"Day","kind":"date","required":true},{"label":"After","kind":"time","value":"09:00"}]} />
  <toggle name="direct">Direct trains only</toggle>
  <FormNote slot="footer" placeholder="Bike, luggage" />
</FormCard>
```

### FormHeader

`title`, optional Lucide `icon` and `note` (a place or other useful context). Children sit after the title.

### FormGroup

`title` and `fields` are optional. Each field takes `{label, name, kind, value, placeholder, options, required, icon, group}`. `name` defaults to the label. Use distinct names across the form. A `kind` is `text` (default), `number`, `date`, `time`, `datetime-local`, `month`, `email`, `tel`, `url`, `textarea`, `select`, `segmented`, `radio`, `checks` (several picks) or `toggle`. `options` are words. Adjacent dates, times, numbers and menus share a strip of up to three. Different `group` names start separate strips. A switch can sit beside a text field. Children follow the fields. `layout="rows"` opts into separate rows.

### FormStrip

`fields` as FormGroup. Put a few short related picks together, such as date, time and party size. Give a pick an `icon` for wide views. The strip wraps where space runs out.

### FormRow

`label` and optional `icon` beside your choice of control. `<FormRow label="Name" icon="user"><input name="name" /></FormRow>`.

### FormField

One control without its own heading. `field` is one FormGroup field. Use it in your own layout: `<FormField field={{"label":"Window seat","kind":"toggle","value":true}} />`. Use plain inputs for custom validation, files, ranges or handlers.

### FormNote

An optional note, folded until opened or already filled in. `name` (default `Note`), `label` (default `Add a note`), `placeholder`, `value`. Use `<FormNote slot="footer" />` inside FormCard. Keep required fields visible.

### FormActions

Inside a plain `<form>` use `<FormActions send="Find trains"><FormNote /></FormActions>` for a submit button with your own controls beside it. FormCard already has one.

### Calendar

A month, or a week, with events on their days. `month` (`2026-12`) or `week` (a date in it, `2026-12-02`), `events` (each `{date, title, time, tone}`), `today` (a date, marked), `title` (the month's name otherwise).

### Gallery

Pictures in a grid, each opening big in the person's browser when it has an `href`. `items` (each `{src, alt, caption, href}`), `cols` (how many across on a wide place, 3; 2 on a phone).

### Receipt

Lines, a total and who paid. `lines` (each `{qty, label, amount}`), `total`, `title`, `date`, `extras` (lines under the rest, as VAT or a tip: each `{label, amount}`), `paid` (who paid, and how).

## Limits

A view's source 200 KB; 5,000 nodes, 64 deep; 30 pictures; a chart 12 series and 2,000 points; a map 500 markers, 2,000 points in a route or an area, and 20 places found by name a view; a drawing 20,000 commands, 50,000 shapes in batches and 262,144 cells; 2,000 particles alive; 8 `audio` and `video`, 64 MB each; a bound table 10,000 rows; an address 1 MB, read in 5 s; 12 views in a reply; an export 4,096 pixels a side; files 10 at a time, 25 MB each; 20 reminders a view; 30 fetches a minute a view; 20 tools named a view, called 30 times a minute.
