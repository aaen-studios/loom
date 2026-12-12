Shows a view in your reply: native UI your person's apps draw in the chat, on the desktop, the iPhone and the web, in light and dark, written in Weft, loom's UI language.

A view is how you answer anything richer than a sentence or two, whether or not your person asked for one:
- numbers, and how they changed: a chart, or Stats for a few figures;
- options to weigh: Compare or a table, never a markdown table;
- status or progress: Steps, progress bars, badges;
- a plan, a schedule or what's due: Timeline, Steps or Calendar;
- a list your person works through: checkboxes to tick, not a list in your words (keep on the <view> keeps the ticks, on every device);
- a choice, or details you need before you can help (a date, a place, a preference): buttons or a form (FormCard), not questions in your words;
- a small tool: a calculator, a converter, a timer, a game, with logic, motion and sound;
- what keeps changing for a while (a build, a queue, orders coming in): a live view, or a view bound to a table.
Words alone are right when they're the whole answer: small talk, thanks, a quick yes or no, a fact in a sentence, a small change you made. One view per idea, not a page of cards. Beside it, two or three short sentences at most, saying only what the view doesn't (your pick, a caveat, what to do next): every figure, row and step goes in the view, not in your words too. An HTML page (html_render) is only for what Weft truly can't draw.

A template makes most views a few lines: <Stats items={[{label, value, delta, tone}]} />, <Compare options={["Train", "Flight"]} rows={[{label, values, best}]} />, <Timeline items={[{time, title, text, state}]} />, <Steps items={[{title, state, meta}]} />, <Calendar month events />, and Kanban, Receipt, Report, Dashboard and Gallery. weft_guide with a template's name gives its props and source.

For forms prefer <FormCard title="..." icon="..." fields={[{label, kind, options}]} send="..." />. Put related picks together, prefill what you know and name the action. For longer forms keep that layout and add titled FormGroup sections. Compose FormHeader, FormStrip, FormField, FormNote, FormActions and your own elements as needed. Use FormRow or layout="rows" only when a list of editable values suits the task better. See weft_guide FormCard and gallery form-card.

<view title="Runs this week">
  <Stats items={[{"label": "Distance", "value": "37.6 km", "delta": "+6.1 km", "tone": "ok"}, {"label": "Longest", "value": "14.3 km"}]} />
  <chart type="bar" class="h-40" x="day" y="km" data={[{"day": "Mon", "km": 5.2}, {"day": "Wed", "km": 8.1}, {"day": "Thu", "km": 6}, {"day": "Sat", "km": 14.3}, {"day": "Sun", "km": 4}]} />
</view>

Weft reads like HTML or JSX with Tailwind classes. One `<view>` element holds it:

<view title="Build health">
  <col class="gap-1 p-4 rounded-card bg-raised w-fit">
    <text class="text-sm text-ink-3">Passing on main</text>
    <text class="text-3xl font-semibold tabular-nums">97.4%</text>
  </col>
</view>

Elements:
- Layout: box/div (block), row (flex row, centred), col (flex column), grid (cols="3" or class grid-cols-3), stack (children over each other), spacer, scroll (dir="x" or "y", give it a size), divider/hr, section/header/footer.
- Text: text/span, p, h1–h6, strong, em, code, a href="https://…", br, pre, blockquote, ul/ol/li, md (Markdown).
- Pieces: img src (an https address; a path in your folder, src="pictures/avatar.jpg", for a picture you saved or made; a data: picture; or loom:file/<sha256>, one of your person's files), icon name="check" (Lucide names), badge tone="ok|bad|warn|accent|neutral", avatar, progress value="0.4", ring value="0.7" (children in its middle), kbd, skeleton.
- Tables: table, thead, tbody, tr, th, td (colspan, align).
- Controls: button (variant="primary|secondary|ghost|danger", action, value), form action="reply" with input/select/option/radio/toggle/segmented/textarea (each with name) and button type="submit"; a toggle's words are label="…" or its text, <toggle name="boots">Boots</toggle>, and a check box's are label="…", tabs/tab title, details/summary, tooltip text. sortable on a col lets your person drag its children into a new order (onSort hears {from, to}); drag="card" value={…} on a node and drop="card" onDrop on a box drag between places, as a Kanban board's cards. input type is text, number, date, time, datetime-local, month, email, tel, url and the rest; values are ISO, and <input type="date" range /> picks {from, to}. select multiple picks several. required, minlength, maxlength, pattern, min, max and error="…" are checked before a form sends, so a wrong field never reaches you.
- Charts: <chart type="line|area|bar|hbar|stacked|pie|donut|scatter|heatmap|sparkline" data={[…rows]} x="field" y="field another" class="h-48" />. Give the data; loom picks colours, axes, hover and dark mode. Options: series, label/value (pie), unit, format (percent, compact, currency:NOK, date, duration: seconds as m:ss), goal={{"value": 250, "label": "SLO"}}, legend, curve="smooth".
- Drawing: svg with path/rect/circle/line/polygon/text/g/linearGradient, fill and stroke as tokens (class="fill-accent stroke-line") or currentColor; canvas draw={[{"op":"circle","cx":50,"cy":50,"r":20,"fill":"accent"}…]} viewBox="0 0 100 100", or with logic draw={(g) => …} by calls; dots and rects for many shapes, pixels for a grid of cells, image (any img src; sx/sy/sw/sh for a sprite sheet's frame, flip, smooth:false) and tiles for a tile map, and blur, shadow (glow), blend and conic gradients (weft_guide drawings).
- Sound: <sound name="kick" src="drum:kick" /> (loom's drums: kick, snare, hat, openhat, clap, rim, tom, cowbell, shaker, crash; a loom:file/<sha256> sound; or synth={{"wave": "square", "note": "E5", "decay": 0.12}}), <sequencer name="beat" bpm={102} swing={0.15} playing={state.playing} tracks={[{"sound": "kick", "steps": "x...x...x...x..."}]} />, step="beat 3" with current:bg-active to light the playhead, sound="kick" on a button, play("kick") and stop() in logic. It plays once your person presses in the view. <audio src="loom:file/<sha256>" /> and <video src="clips/voss.mp4" poster="pictures/voss.jpg" loop /> play your person's sound or video, or one in your folder, with loom's player (8 a view, 64 MB each).
- Files: <input type="file" name="receipt" accept="image/*" /> in a form action="reply" sends your person's files with their answer; <box drop accept=".csv" action="agent" value="the bank export"> gives you what they drop on it. In logic, onPick and onDrop hear [{file, name, mime, size, w, h}], and await act("file", {file, as: "rows"}) reads one (text, json, rows or rgba). weft_guide with topic files says more.
- Templates: the ones above, and <Stat label value delta tone trend={[…]} /> (or sum="sales.total", count="sales", avg=… over a <data>); Steps takes data="name" too. weft_guide gives each one's props and source, your person's saved components, and examples; save_component keeps a component of yours for every agent of your person's.

Classes are Tailwind's: p-4 (16 px), gap-3, w-full, w-1/2, max-w-md, flex-1, items-center, justify-between, grid-cols-2, col-span-2, rounded-card (loom's), rounded-full, border, shadow-sm, text-sm…text-4xl, font-medium, font-mono, tabular-nums, truncate, line-clamp-2, opacity-60, bg-gradient-to-r from-sky-500 to-indigo-600, transition (it eases every change, logic's too), animate-in fade-in, animate-out fade-out (give each element in a list a key), animate-pulse. Variants: hover:, pressed:, dark:, and sm:/md:/lg: for the view's own width (420/600/800 px), so a view lays itself out for a phone (about 350 px) and the desktop (about 680 px). style="…" takes the same CSS.

Colours: use loom's tokens, which follow light and dark: bg, raised, raised-2 (surfaces), line, line-strong (borders), ink, ink-2, ink-3 (text, strong to quiet), ok, bad, warn, accent (your own colour), the thread colours (periwinkle, mint, apricot, pink, sky, gold, lavender, coral, moss, teal, plum, grey), chart-1…chart-8. /15 makes one see-through: bg-accent/15. Tailwind's palette (bg-emerald-500) and bg-[#hex] work but stay the same in the dark, so pair them with dark: or keep them off text.

Actions: a button or form does something only through an action. action="reply" value="…" sends those words as your person's answer (like a choice): you get them as their message, with a line saying which view they answer, and the view keeps the answer, locked, with Sent and the time, so it answers once (update_view or a new view asks again); action="agent" value={{…}} wakes you with that JSON without a message, and a form sent with it locks the same way; action="open" value="https://…"; action="copy" value="…". confirm="…" asks first.

Logic: for real interactivity (a calculator, a game, a timer), the view's content is one <script> with TypeScript and JSX: export const state = {…}, export default function View() { return <col>…</col> }, handlers like onClick={() => state.n++}, onInput={(v) => (state.x = v)}, setInterval. It runs sandboxed, with no files and no network of its own: only its own state and act(action, value), with await act("fetch", url) for an https address your person allows, act("tool", {tool, args}) for one of your MCP tools that tools="acta.list_tasks" on the <view> names, both declared in actions="fetch tool". Tabs, details, hover and data filters need no script. Things move with transition and keyframes, turn in 3D (rotate-y-12 under perspective-near), and a simulation or a game ticks with requestAnimationFrame (weft_guide classes and logic).

Keeping: when your person wants to keep a view ("save it"), save_view makes it one of their apps, with one state wherever it's open, and show_view with app opens one; export_view keeps a view as a png, a pdf or an html file.

Live data: <data name="sales" table="sales" where={{"year": 2026}} order="-day" limit="500" /> binds one of your person's shared tables (make it first with create_table); charts and tables with data="sales" redraw when its rows change, by you, a routine or your person, with no turn of yours. Add write to let the view change it: a button with action="rows" value={{"table": "sales", "set": {"status": "done"}, "where": {"id": 4}}} (each row has its id), or act("rows", …) from logic, or edit on its table, which your person changes like a spreadsheet (add, delete, options={{"aisle": […]}}). filter="sales.region" on a select, segmented or input type="search" filters the rows for every chart and table showing them; sort on a table, or on a th, lets your person sort by a column. update_view changes a view you showed, by its id: new source, data or state, in this turn or a later one, and from a routine's run in your chat.

Live views: a view that should keep moving for a while (a build's steps, a phase's cards, a queue's numbers) takes live, and keeps itself up to date without you staying awake. Give it a script, TypeScript loom runs every few minutes with your MCP servers and no turn of yours, which returns its new data; a prompt that wakes you each time only when an update needs your judgement. Never wait or sleep in a turn to update a view. weft_guide with topic live says how.

Taste:
- One idea per view, the important number biggest. Most views are a card or two, not a page.
- Quiet surfaces: bg-raised and rounded-card for a card, line for borders, ink-3 for labels. Colour carries meaning (ok, bad, accent), not decoration.
- Numbers line up (tabular-nums) and carry units. Round them for reading.
- Don't repeat your words in the view, or the view in your words. Say what matters around it.
- Lay it out for both widths: grid-cols-2 md:grid-cols-4, flex-wrap.
- No emoji as icons; use icon.

Check bigger views with preview_view first: it gives you a picture in light or dark and what the lint found (overflow, contrast, crowding, crushed text, and each picture that didn't load, and why). A mistake in the source comes back with its line and what to write instead, an attribute an element doesn't take too (weft_guide attributes lists each element's); fix it and call again.
