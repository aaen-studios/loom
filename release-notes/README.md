# Release notes

Each release's notes, as What's new shows them in the apps and loom.rip's changelog shows them (docs/updates.md, "What's new"). `X.Y.Z.md` holds release X.Y.Z's. A release without a file here has its tag's message instead.

`calx scripts/notes.calx` puts every release's notes into `server/release_notes.calx`, and the release runs it before it builds. A release whose file is here uses it for its page on GitHub and its manifest too. A file can be added or changed after its release, and the next build carries it.

How a release's notes are written:

```markdown
loom 0.6.0

Your agents now have their own computers, and can show you views in the chat.

## Views

- **Charts, tables, forms and more.** Agents show them as views in the chat.
- **Views with their own logic.** A view can run a calculator, a game or a countdown.

## Agent computers

- **Every agent has a computer.** A container of its own, running Debian, Ubuntu or Fedora.
  - Watch it and take control from the desktop or the iPhone.
  - Reset or remove it from the chat's header.

## Fixes

- **Wide tables in views.** A table keeps its words whole and scrolls sideways.
```

- The first line, `loom X.Y.Z`, is left out where the notes are shown.
- One line under it says what the release is about. It shows under the version.
- A `##` heading for each area, the biggest first: a feature's name, `iPhone`, `Desktop`, `Also`, `Fixes`.
- Each item starts with a short headline in bold, three to six words ending in a full stop, then one or two short sentences.
- An item with more to say gets items of its own under it, indented two spaces.

## Credits

The notes credit the people outside loom whose pull request, commit, issue or idea went into the release, by a line under the item it became:

```markdown
- **A crash on some links.** A reply with a link ending in æ no longer stops the server.
  Reported by @TrygveDev in #482.
- **Folders in the sidebar.** Drag a thread onto another to make one.
  Contributed by @kari-n in #540 and #541. Suggested by Ola Hansen.

## Thanks

Contributed by @pedro-r in #575.
```

- Each sentence is `Contributed by`, `Reported by` or `Suggested by`, then who: `@login` for a GitHub account, or a name for someone without one, with their issues and pull requests (`in #540 and #541`). Several people are joined with commas and `and`.
- Credits for work that isn't an item of its own go under `## Thanks`, last.
- Elliot (`@ellipog`) is never credited, and nor are bots or AI tools.

Where the notes are shown, an item's credits are a short tag at the end of its words, "@TrygveDev · #482", naming three people and three numbers at the most, and Thanks at the end lists each person once, sorted by name, with everything of theirs: "@kari-n contributed #540 and #541." On GitHub the people are @mentions, so the release lists them as its contributors.

`calx scripts/credits.calx` prints the lines for the release being written: everyone who opened a pull request merged since the newest tag or is a co-author on its commits, who opened an issue one of them closes, and who opened an issue closed as fixed by one or as a duplicate of one. `calx scripts/credits.calx 0.6.1` does it for a release that's out. CI runs `calx scripts/credits.calx --check` on a pull request that changes a file here, and the release runs it before it publishes, and both fail while someone it finds isn't credited. `<!-- no credit: @login -->` in the notes leaves someone out of the check, for a credit that's somewhere it can't see, or that shouldn't be there.
