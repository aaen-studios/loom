# Licences

What the video uses that isn't loom's own, and the terms it's used under.

## Music

**"Cheese Puffs and Caviar – GLBML"** by GeoffreyBurch, from [its Pixabay page](https://pixabay.com/music/acid-jazz-cheese-puffs-and-caviar-glbml-21154/).

- **Licence:** the [Pixabay Content License](https://pixabay.com/service/license-summary/) ([terms](https://pixabay.com/service/terms/)). Free for commercial and non-commercial use, and no credit is required.
- **Content ID:** its page showed no Content ID registration on 2 December 2026.
- **What's used:** 30.6 s of it, from 27.07 s, with a fade at the end.
- **The file** isn't in this repository, because the licence doesn't allow passing a track on by itself. `calx scripts/music.calx` fetches it and checks it's the same one: SHA-256 `6af0d722e05cad5fb9d2533bd07c9b277708540a07c51019ff93428386be7b38`, fetched on 2 December 2026.

## Sound effects

None.

## Fonts

- **Geist** and **Geist Mono**, by Vercel, under the [SIL Open Font License 1.1](https://github.com/vercel/geist-font/blob/main/LICENSE.TXT), loaded from Google Fonts by `@remotion/google-fonts`.

## Icons

- **Lucide**, the window's icons as the desktop app has them, under the [ISC licence](https://lucide.dev/license). Their paths are in `src/ui/Window.tsx`.
- **The brain's icon** in the title bar's chip is Claude's mark, from the [ACP Registry](https://agentclientprotocol.com/registry) (`claude-acp`), which is where the app gets it. It's Anthropic's, shown here as the app shows it, to say which brain the agent runs on. **The file** isn't in this repository: `calx scripts/brain.calx` fetches it.

## Tools

- **Remotion**, under the [Remotion License](https://www.remotion.dev/docs/license/pricing): free for individuals and companies of up to 3 people, which aaen studios is. A bigger company would need a company licence to render it.
- **React**, under the MIT licence.

## What's in the views

- The weather card is loom's own example, `design/weft/gallery/weather.weft`.
- The commit chart's numbers are read from this repository's history by `scripts/commits.calx`.

## loom's own

The knot, the wordmark, the thread shapes and the colours are loom's (`design/`). The video, its source in this folder and its renders on the `media` branch are loom's marketing material: they, the name and the logo aren't covered by the repository's MIT licence ([media/LICENSE.md](../LICENSE.md), [TRADEMARKS.md](../../TRADEMARKS.md)).
