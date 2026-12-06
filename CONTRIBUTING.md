# Contributing to loom

Pull requests are welcome from anyone, including ones written with AI agents. There's no CLA or DCO to sign: code you send is under the [MIT license](LICENSE), as the rest is. What you send is yours to stand behind, so build it, run it and test it before you open the pull request.

Bugs and ideas go in [Issues](https://github.com/aaen-studios/loom/issues/new/choose), and questions in [Discussions](https://github.com/aaen-studios/loom/discussions). A security problem goes to a private report instead, as [SECURITY.md](SECURITY.md) says. Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).

## Building and testing

You need:

- [`calx`](https://calxlang.com) on your PATH, at the version in [`.calx-version`](.calx-version). `calx scripts/calx_pin.calx` says whether yours is that one, and how to install it if it isn't.
- For the desktop app, a recent stable Rust (`rustup update stable`). On a Mac, Xcode's command line tools too.
- For the iPhone app, a Mac with Xcode. [ios/README.md](ios/README.md) has the rest.
- For loom.rip, [Bun](https://bun.sh).

From the repository's root:

```sh
calx scripts/ready.calx                  # what a pull request's CI runs, for what you changed
calx scripts/check.calx                  # every Calx check and test, as the nightly run runs them
calx build server/main.calx -o loom      # the server: loom serve, loom install, …
cd desktop && cargo run --release        # the desktop app; it builds the core itself
cd site && bun install && bun run check  # loom.rip's checks
```

For the desktop app, CI also runs `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` in `desktop/`. The [desktop](desktop/README.md), [server](server/README.md), [tests](tests/README.md) and [scripts](scripts/README.md) READMEs have more.

### Several worktrees

Each git worktree builds the desktop app in its own `desktop/target`. A debug build builds every crate but loom's own without debug info or incremental compilation (`[profile.dev.package."*"]` in `desktop/Cargo.toml`), as CI does, so clippy, the tests and a debug build take about 6 GB in a worktree on Linux, where they took 14. To step into GPUI in a debugger, build with `--config 'profile.dev.package."*".debug=true'`.

`calx scripts/builds.calx` lists every worktree's build: how big it is, when it was last built, and what became of its branch's pull request. `calx scripts/builds.calx clean` deletes the builds of the worktrees whose pull request is merged or closed, and `calx scripts/ready.calx` runs it before its checks, so a worktree's build goes once its work is done. `clean --idle 3` deletes the builds no one has built in three days too, and `--dry-run` says which it would delete. It asks `gh` about the pull requests, and keeps the build of the worktree it runs in, the main checkout's and a locked worktree's.

## Layout

| Folder | What's in it |
|---|---|
| [`server/`](server/) | The server, and the `loom` program |
| [`core/`](core/) | The apps' core, as a static library |
| [`shared/`](shared/) | Code the server and the core share: the protocol's types, the command list, the tools |
| [`protocol/`](protocol/) | The wire protocol |
| [`desktop/`](desktop/) | The GPUI app for Windows, macOS and Linux, its installer in `desktop/setup/`, and `loom-web`, the web view of its panels on Linux, in `desktop/web/` |
| [`ios/`](ios/) | The iPhone app |
| [`push/`](push/) | The opt-in push relay |
| [`shop/`](shop/) | The component shop's server, on loom.rip |
| [`stats/`](stats/) | loom.rip's download counts, and the receiver of opt-in usage counts |
| [`design/`](design/) | Design tokens, generated into Rust, Swift and CSS, and the logo |
| [`docs/`](docs/) | How loom works, Weft, and the guides agents read on views and pages |
| [`site/`](site/) | loom.rip, and the user guides in `site/docs/` |
| [`release-notes/`](release-notes/) | Each release's notes |
| [`tests/`](tests/) | Fake agent programs and hosts, protocol tests, end-to-end tests and benchmarks |
| [`scripts/`](scripts/) | Checks, tokens, icons and releases |
| [`media/`](media/) | The launch video's source |

[docs/](docs/README.md) says how loom works, and [protocol/protocol.md](protocol/protocol.md) is the wire protocol.

## How work is tracked

Work is tracked in [GitHub issues](https://github.com/aaen-studios/loom/issues). Open one for what you want to change, or pick one that's there, and link it in your pull request's description with `Fixes #123`.

## Pull requests

1. Branch from `main`, and keep one change to a pull request.
2. Run `calx scripts/ready.calx` before you push, and get it green: it runs what the pull request's CI runs for what you changed, and the desktop app's checks if you changed it.
3. Open the pull request against `main`. Its title says what it does, as an imperative sentence. Its description says why, and how you tested it.
4. CI runs the fast jobs your change can affect, on Linux, and Windows for the desktop app or Windows' own code, and the `ci` check must pass. The Mac and iPhone apps and the rest run each night (`full.yml`) and before each release.
5. Pull requests are squash-merged.

The next release's notes credit you for each change your pull request, commit, issue or idea went into, with links to your GitHub profile and to it, and thank you at the end ([release-notes/README.md](release-notes/README.md#credits)).

## Rules

- **Read the docs first.** Read [docs/](docs/README.md) and [protocol/protocol.md](protocol/protocol.md) before changing anything they cover, and change them in the same pull request when the code changes.
- **Calx, not Python.** The server, the core, the scripts and the tools are written in Calx. Don't add Python, Node or shell scripts for something Calx can do.
- **No workarounds for Calx.** When Calx is missing something loom needs, it gets fixed in Calx, and the loom change waits for it. Say what's missing in your issue or pull request.
- **One Calx version.** Calx is pinned in `.calx-version`, and CI, the release and the Docker image use exactly that one. A change that needs a newer Calx pins it in the same pull request with `calx scripts/calx_pin.calx bump`.
- **The apps hold no logic.** The desktop app (`desktop/`) and the iPhone app (`ios/`) draw screens and reach the system. Everything else lives in the Calx core and server, so the two apps can't disagree.
- **Designs before code.** A change to what a person sees, in the desktop app, the iPhone app or on loom.rip, starts with pictures of the screen as it would look, in an issue or a draft pull request. It gets built once one is agreed on.
- **loom.rip shows the app as it is.** A change to how the desktop app looks or what it says changes the site's copy in the same pull request: the live app on the home page (`site/src/components/AppDemo.astro`, `site/src/scripts/demo.ts`) and the threads (`site/src/scripts/thread.ts`).
- **Plain words.** Text in the apps, on the site and in the docs says what a thing is and what it does, and stops. A title doesn't get a line under it that says it again.
- **The name and the logo aren't MIT.** loom's name, logo, app icons and marketing material are Aaen Studios', all rights reserved ([TRADEMARKS.md](TRADEMARKS.md)). That covers `design/logo/`, loom.rip's pictures and the text of its home and download pages, and `media/`. If your pull request changes any of them, you give Aaen Studios the right to use, change, relicense and register what you contributed to them, for good and without payment, and you don't use it as a mark of your own.
