# loom's logo

The mark is **the knot**: one thread with a loop that crosses itself, the same knot an agent's thread ties when it's waiting for you. The loop also reads as a cursive l.

These files aren't under the repository's MIT license. They're Aaen Studios', all rights reserved ([LICENSE.md](LICENSE.md)), and [TRADEMARKS.md](../../TRADEMARKS.md) says how they can be used.

| File | What it is |
|---|---|
| [`knot.svg`](knot.svg) | The mark, in `currentColor`, on a 32 × 32 grid. Use this everywhere you can. |
| `png/light-<size>.png` | The mark in ink (`#111113`) on transparent, for light backgrounds. 16 to 1024 px. |
| `png/dark-<size>.png` | The mark in `#ededee` on transparent, for dark backgrounds. 16 to 1024 px. |
| `png/app-<size>.png` | The dark app icon: the mark in white on a dark rounded square. 16 to 1024 px. |
| `png/app-light-<size>.png` | The light app icon: the mark in ink on a white rounded square with a hairline edge. 16 to 1024 px. It's the default everywhere. |
| `png/app-auto-<size>.png` | The App icon setting's Automatic: the light app icon above the diagonal and the dark one below it. 64, 128 and 256 px. |
| [`app-light.ico`](app-light.ico) | The Windows icon: the light app icon at 16, 24, 32, 48, 64, 128 and 256 px. It's loom.exe's first icon, the one Explorer shows. |
| [`app.ico`](app.ico) | The dark app icon at the same sizes, loom.exe's second. |
| [`wordmark.svg`](wordmark.svg) | The wordmark, "loom" in Geist SemiBold with its tracking, as outlined paths in `currentColor`, for places without Geist. `calx scripts/wordmark.calx` makes it. |
| [`banner-light.svg`](banner-light.svg), [`banner-dark.svg`](banner-dark.svg) | The mark and the wordmark side by side, as loom.rip's heading sets them, in ink for light backgrounds and in `#ededee` for dark ones. The README's top. |
| [`loom.icon`](loom.icon) | The Mac icon for macOS 26 and later, as Icon Composer keeps it: white with the mark in ink, and in dark mode near black with the mark in light. macOS makes its tinted look from it. `scripts/mac.calx` compiles it with actool into the app's `Assets.car`. |
| [`app-light.icns`](app-light.icns) | The light Mac icon: the light app icon inset on Apple's grid (824 of 1024 px, with room for the shadow macOS adds), 16 to 1024 px. Older macOS shows it. |
| [`app.icns`](app.icns) | The dark Mac icon, the same way. |
| [`ios/AppIcon.appiconset`](ios/AppIcon.appiconset) | The iPhone icon at 1024 px, for Xcode: the light app icon as an opaque square (iOS rounds it), the mark alone in light for dark mode, and in gray for tinted. |
| [`ios/AppIcon-Light.appiconset`](ios/AppIcon-Light.appiconset), [`ios/AppIcon-Dark.appiconset`](ios/AppIcon-Dark.appiconset) | The iPhone's alternate icons: the light and the dark app icon as opaque squares. |

**Which icon shows.** The light one, unless the theme is dark. The desktop app's Settings › Appearance › App icon is Automatic, Light or Dark. Automatic follows loom's theme, which follows the system's unless it's changed in Settings: on Windows the window, the taskbar and loom's shortcuts take the matching icon, and on a Mac the Dock does while loom runs. With the theme left to the system on macOS 26 and later, the Dock shows the app's own icon, which follows the system's light, dark and tinted looks. On the iPhone, Settings › App icon's Automatic is the app's own icon, which iOS shows in the look of the person's home screen, and Light and Dark are the alternate icons.

The light and dark PNGs are `knot.svg` drawn at each size in its colour (`rsvg-convert`). `png/app-1024.png` is the dark app icon as drawn, and `calx scripts/icons.calx` makes every other app icon from it, `png/light-1024.png` and `png/dark-1024.png`: the dark one's smaller sizes and `app.ico`, the light one's PNGs and `app-light.ico`, Automatic's, `loom.icon`, both `.icns` and the iPhone's sets.

## Drawing it

- **Short tails, one stroke weight**: the tails reach 5.8 and 26.2 on the 32 grid, and the stroke is 3.12, with round caps and joins. Large uses (76 px and up) can go down to 2.64.
- **The crossing:** the falling stroke passes over the rising one. The gap is cut along the falling stroke, 6.72 wide with round ends, from the loop down to the bottom line and along it to 23.6. `knot.svg` cuts it with a mask, so it works on any background; where there are no masks (Weft), the gap is the same path drawn in the background's colour between the two strokes.
- **One colour.** The mark is never in an agent's colour in the app's chrome. Colour belongs to agents' threads.
- **Beside the wordmark** the mark is drawn at 1/1.2 the size it would have alone, so its loop's top sits on the l's top and its line on the baseline. On its own, in an app icon, a tile or a favicon, it fills its box.
- **The wordmark** is "loom" in Geist SemiBold, tracking −0.035 em, set beside the mark at about 1.5 times the mark's height.
