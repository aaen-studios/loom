# Release notes

Each release's notes, as What's new shows them in the apps and loom.rip's changelog shows them (PLAN.md, "What's new"). `X.Y.Z.md` holds release X.Y.Z's. A release without a file here has its tag's message instead.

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
