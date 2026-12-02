# loom's launch video

A 30 second animated video about loom for X: agents answer with real interface.

It starts in loom's desktop window, in Biscuit's chat: a message is typed and sent, and Biscuit starts weaving its answer. Then the window falls away and it's one flight along a thread. The answer is a drum machine that plays the music, the person restyles it and saves it as a component, and the camera follows the thread past fourteen more answers from five agents, each stop shorter than the last. When the music stops the camera pulls back, and the thread it flew along is loom's knot. There's no voice-over and no captions, and it reads with the sound off.

It's made in [Remotion](https://www.remotion.dev) from loom's own design tokens (`design/tokens.toml`), thread shapes and logo, so it never keeps a copy of loom's look. The window is drawn to match the desktop app, measured off a dark window of it at the two sizes the video shows: 881 by 496 for the wide cut and 677 by 1204 for the tall one, which is narrow enough to have the rail for a sidebar. [LICENCES.md](LICENCES.md) lists what else it uses.

## Making it

```sh
cd media/launch-video
npm ci
calx scripts/music.calx        # fetches the track into public/music/
calx scripts/brain.calx        # fetches the brain chip's icon into public/brains/
calx scripts/commits.calx      # loom's real commit counts, for the chart
npm run studio                 # watch and scrub it in the browser
npm run render                 # out/loom.mp4, 1920×1080
npm run render:vertical        # out/loom-vertical.mp4, 1080×1920
```

`calx scripts/commits.calx` counts again each time, so the chart's number is the day's own.

The finished videos aren't on this branch. They're on the `media` branch, in `launch-video/`: [loom.mp4](https://github.com/aaen-studios/loom/blob/media/launch-video/loom.mp4) and [loom-vertical.mp4](https://github.com/aaen-studios/loom/blob/media/launch-video/loom-vertical.mp4), rendered on 2 December 2026.

## Cutting it to the music

Everything is placed in beats, not seconds. `src/beat.ts` has the track's tempo and where the video starts in it, measured by `calx scripts/beats.calx public/music/cheese-puffs-and-caviar.mp3`.

`CUE` and `STATIONS` in `src/scenes/Launch.tsx` say what happens on which beat. The camera's stops are made from them.

The drum machine plays the track's own drums. `calx scripts/hits.calx public/music/cheese-puffs-and-caviar.mp3` prints every hit in each bar, and the pattern, the swing, the snare that starts the machine and the beat it stops on are read off that. A pad lights on the frame its drum is hit in and rings out as the drum does, and the camera and the end card move on the kick and the snare. The picture runs one frame ahead of the sound (`LEAD` in `src/beat.ts`), so a flash is never after its hit.

## Where things are

| Path | What |
|---|---|
| `src/beat.ts` | The music's clock |
| `src/tokens.ts` | Reads `design/tokens.toml` |
| `src/scenes/Launch.tsx` | The video: the window it starts in, the thread, the stations along it, the camera |
| `src/ui/` | The app's window and its chat's rows, an agent's thread, the weave that reveals a view, the knot's line, the wordmark |
| `src/views/` | What the agents make: the drum machine, the northern lights, noughts and crosses, loom's commits, and the small ones |
| `scripts/` | Calx: the music, its beat and drum hits, the brain's icon, and the commit counts |
| `data/` | What the scripts write |
