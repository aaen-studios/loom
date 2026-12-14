# The apps

## iPhone: getting it onto your phone

- **For yourself, no App Store needed.** With Apple's developer account (about $99, ~1,050 kr a year) you can install from Xcode (it lasts a year), or use TestFlight internal testing (up to 100 people, no review, builds last 90 days). TestFlight is easiest.
- **On the App Store later.** Self-hosted is a well-known category (Home Assistant, Jellyfin, Nextcloud). Apple wants a demo server and account for review, a privacy policy, account deletion in the app, and a way to report AI responses.
- **The Xcode project** is generated from `ios/project.yml` with XcodeGen, so merges stay readable.
- **CI ships it** ([ios/RELEASING.md](../ios/RELEASING.md)). Each push to main that changes the app builds and signs it, and uploads nothing. Only a tag uploads, and every tag does: its build goes to TestFlight's internal testers and its public group, Public Testflight, whose link loom.rip gives, and to App Review, one review at a time: a newer tag takes the place of one waiting for review or in review, and once one is approved, CI sends the newest tag after it. The Release build is signed by hand with loom's own distribution certificate, a CI secret, and profiles CI makes through the App Store Connect API, with no Mac and no fastlane.

## Desktop on GPUI: what to know

GPUI is Zed's UI framework. It makes nothing loom needs impossible, but it's young, and some things are loom's own work:

- **Which GPUI.** The `gpui` crate on crates.io stopped at 0.2.2. Zed's main branch is published as `gpui-pre`, and **GPUI Kit** (`gpui-kit`) pins a `gpui-pre` and re-exports it with `gpui-base` and `gpui-component`. Loom depends on `gpui-kit` alone, pinned exactly, and takes each new version on purpose. It needs a recent stable Rust (1.100 when the spike ran).
- **The widgets mostly exist.** `gpui-component` has Markdown with code blocks (`TextView::markdown`, selectable), a virtual chat list that follows the tail (`MessageScroller`), and a composer (`Textarea`, growing, Enter to send and Shift+Enter for a new line). Loom styles them and builds what's missing.
- **What a web app shell gave for free is now small crates:** the tray (`tray-icon`), notifications (WinRT toasts on Windows, and `UNUserNotificationCenter` through `objc2` on macOS, which needs the app's bundle and plays the notification's sound with it, so Focus and the person's settings silence both), starting at login (`auto-launch`), screenshots, the clipboard, the updater. `tray-icon` pulls in GTK on Linux, which loom doesn't target.
- **Screen readers.** GPUI now has AccessKit on Windows, and `gpui-component`'s widgets set roles and labels. Loom's own controls are plain elements, which a screen reader doesn't see until each has an id, a `role` and an `aria_label`. A view drawn with `cached` leaves its nodes out of every frame that reuses it, so while a screen reader listens the chat is drawn at each frame. Check each screen with Narrator and VoiceOver as it's built.
- **Text sized by its words.** Asked how big a text is with no width to wrap at, as a flex item's own width is found, GPUI answered from the text's last layout, whatever width it was wrapped at, and `gpui-base` keeps that layout from frame to frame, so a reply's bubble kept a narrow width from an earlier pass. Loom's GPUI measures such text again (`desktop/vendor/README.md`).
- **Licences.** GPUI, `gpui-component` and GPUI Kit are Apache-2.0, which fits loom's MIT. Zed's editor and terminal crates are GPL, so they can't be used. A terminal panel would use `alacritty_terminal` (Apache-2.0).

### What the Windows spike showed (LOO-4)

The throwaway test before the Windows app was built: a stand-in core (since replaced by `core/lib.calx`) built with `calx build --staticlib` by `desktop/build.rs`, linked into a GPUI Kit window, streaming a Markdown reply through `on_event` from the core's own thread, below 3000 older Markdown messages.

- **It works.** The core's 71 deltas arrive over 1.1 s, and GPUI draws each one as it comes, with code blocks, lists and inline code.
- **Release build:** the window is up in about 0.55 s, the process holds about 85 MB, and the exe is 26 MB.
- **The composer** takes typing and Enter, sends to the core, and the list follows the new message. It has the keys as a chat opens, its draft's caret at the end, and again whenever nothing else in the window has them: as the window comes back, or a popup, a menu or the page beside the chat closes. Dropping files gives their paths (`ExternalPaths`). Its + opens the menu above it, with its search, groups and the lists beside it ([The composer's + menu](chat.md#the-composers--menu)). Its mic is loom's dictation ([Voice](voice.md#voice)): `src/voice.rs` lists the inputs and records the one picked on Settings › Voice, or the default, with cpal (WASAPI on Windows, Core Audio on a Mac) and hands its PCM to the core, and the words the core says come into the composer at the caret. With the composer empty, the main button after it starts live mode ([Live mode](voice.md#live-mode)), which `src/live_ui.rs` draws in the chat's place while the same mic records. The tray icon and a notification come from the crates above, on GPUI's own message loop.
- **Not yet checked by hand:** typing with a real IME (Japanese, say), and Narrator. What was checked without them, in the app off screen: the UI Automation tree names the sidebar's agents, + New and collapse, the server and the gear; the header's agent, brain and permission; each message, as a list item saying who said what, with its Pin and Branch; and the composer's field, +, voice typing and Send. The composer takes what an IME commits (`WM_IME_CHAR`) once and whole, and an Enter the IME keeps mid-word (`VK_PROCESSKEY`) doesn't send. Showing a word inline while it's composed needs a real IME on the focused window, since GPUI reads the composition from its own input context.
- **For the real core:** `loom_core_stop` must join the core's threads before it returns, so no `on_event` call comes after the app frees its side.

GPUI is ready for this on Windows, so the Tauri fallback isn't needed.

### What the Mac showed (LOO-262)

- **The same app.** The core's static library links on Apple silicon as on Windows, and the app is the same code: what's the Mac's own is `desktop/src/mac.rs` (AppKit through `objc2`: showing and hiding the window, where it goes, keeping the Mac awake) and `desktop/src/swap.rs` (the update). The window keeps macOS's traffic lights, in the middle of the title bar's height, with the knot and the wordmark after them. With the sidebar put away, the title bar crosses the window over the rail, as a Mac's does, with the control that opens the sidebar after the lights, and the rail begins under it; full screen, where the lights go, the rail is as on Windows (`app.rs`, `LIGHTS`). The app has a menu bar with loom's, Edit's and Window's usual items and keys, and closing the window keeps loom in the menu bar, as the tray does on Windows.
- **The agents' PATH.** An app opened from the Finder or at login gets launchd's short PATH, without Homebrew's or the person's own folders, so an agent program wouldn't be found. The app reads the PATH the person's login shell sets, once as it starts, and keeps it for everything it runs.
- **Starting at login** is a LaunchAgent (`~/Library/LaunchAgents/no.aaenz.loom.desktop.plist`), with `--background` so loom starts in the menu bar.
- **Notifications** need the app's bundle and its identifier, so a build run with `cargo run` doesn't show them. macOS asks the person once whether loom may notify.
- **Release build:** the disk image is about 17 MB.
