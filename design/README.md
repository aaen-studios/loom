# design

loom looks simple and near-monochrome, like a plain chat app. The only colour comes from the agents: each one is a thread that moves with what the agent is doing.

- [`tokens.toml`](tokens.toml) holds every design token in one file: type, spacing, corners, layout, how big the controls are, colours for dark and light, the eight thread colours, and how each thread state moves. Change values there and nowhere else.
- [`generated/`](generated/) is made from it by `calx scripts/tokens.calx`: `tokens.rs` for the GPUI app, `Tokens.swift` for the iPhone app, and `tokens.css` for the site, the docs and plugin panels. The two apps also get the eight thread shapes an agent can take in the sidebar, from [`shared/shape.calx`](../shared/shape.calx), and the site gets them as `shapes.json`. `calx scripts/tokens.calx --check` fails if they're out of date.
- [`logo/`](logo/) holds the mark (the knot), the wordmark and the app icons. They aren't under the MIT license ([TRADEMARKS.md](../TRADEMARKS.md)).
- [`twemoji/`](twemoji/README.md) holds Twemoji's pictures, which the apps draw built-in emoji with, under their CC-BY 4.0 licence.
- [`sounds/`](sounds/README.md) holds loom's sounds, one WAV for each cue, and the Calx that makes them.
- [`readme/`](readme/) holds the README's picture of the app, in light and dark: screenshots of loom.rip's live copy of the app (`site/src/components/AppDemo.astro`) on the band it sits on there, showing Juniper's chart. Like `logo/`, they aren't under the MIT license ([NOTICE](../NOTICE)).
- [`explorations/`](explorations/) holds the settled screens and the thread engine:
  - `round-4.html`: chat in dark and light, the thread board, the header menus, building an agent, settings, and the first start.
  - `threads-playground.html`: every thread state, the pluck, the one-time snap when an agent finishes, the handoff between agents, and a streaming reply.
  - `logo.html`: the logo options. B, the knot, was chosen. Like `logo/`, it isn't under the MIT license.
  - `rejected/`: earlier rounds, kept so they aren't tried again.

Open the HTML files in a browser. They need nothing else.
