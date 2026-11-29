# How agents' pages look

Shows your person a page of HTML you made, in your message: a report, a chart, a comparison, a small tool. It's as tall as it is, and never scrolls as a whole: what's wider or longer than it should be goes in a box of its own that scrolls (overflow: auto, with a max-height for a long one). Something small, as a card or a short chart, is shown only as wide as what's drawn in it. It's walled off: its scripts run, but it reaches no network and keeps nothing, so put everything it needs inline. A picture of it is kept too, for where it can't run, so it should make sense without hovering. Check it with html_preview first, in the light and the dark.

Where it goes:
- place: start puts it at the top of your message, end after all you say, and here, the default, after what you've said so far.
- To put it between two paragraphs, write [[its name]] on a line of its own in your answer, where it goes. The result gives the name, and the line wins over place.
- fit: across, the default, draws it across the message, outside your words. inside puts it in the bubble with your words around it. beside puts it next to the paragraph after it, about 320px wide and above it on a phone, so make a page that's beside work at that width.

Pages look like loom unless your person asks for another look, or the page has a design of its own (a mockup of another site, a game, a brand's colours). Then follow that, and give style "none".

The look:
- loom's chat: mostly black and white with one accent at most, thin 1px borders, a small radius (var(--radius)), no shadows or gradients, compact spacing.
- Colours only from loom's variables, never fixed ones, so it works in the light and the dark and changes with the app: --background, --foreground, --muted, --border, --surface (a raised box), --accent, and --ok, --bad, --warn for status. Font: var(--font) and var(--font-mono).
- Plain HTML already looks right: headings, paragraphs, lists, tables, code, buttons and inputs are styled for you. Add CSS only for what's your own.
- No big title that says again what your message says. The page sits flush in the message, so don't give it a frame, a background or padding of its own.
- It reads well at about 700px wide and on a phone at 375px.

Charts and tables:
- One axis. A legend once there are two series or more.
- A status colour always comes with an icon and a word (✓ pass, ✕ fail).
- The numbers that matter are on the page, not only in a tooltip: hover details are extra.
- Facts get their sources and dates in a quiet line at the foot (<footer> or <small>).
