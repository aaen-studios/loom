# Architecture

| Part | Technology | Role |
|---|---|---|
| Server | Calx, on a server or inside the desktop app | Accounts, agents, conversations, memory, routines, loom's own tools, push. Every agent runs on an ACP agent program (Claude, Codex, OpenCode, Gemini CLI and others) |
| App core | Calx, built as a static library with C functions | Connection, login, sync, offline cache. Linked into the app on all three platforms. On Windows and macOS the same library also carries the server |
| Desktop app | GPUI (Rust), on Windows and macOS | Drawn on the GPU (DirectX on Windows, Metal on macOS). Low memory, fast start, no web view for the app itself. Tray, notifications, starting at login and the updater come from small Rust crates |
| iPhone app | Swift and SwiftUI | Native from the start. Widgets, Live Activities, the push extension and Shortcuts sit in the same Xcode project |

```
desktop: GPUI (Rust) ─┐
                      ├─ C calls ─ core (Calx) ─ SQLite cache
iPhone:  Swift ───────┘
                                                               │
                                       WebSocket: TLS, or Noise end to end
                                                               │
                    ┌──────────────────────────────────────────┴──────────────────┐
       an instance on a server                                   an instance in the desktop app
  domain → Caddy or a tunnel → server (Calx)                the same server, in the app's library
                    └──────────────────────────────────────────┬──────────────────┘
                                                               ├ SQLite, files
                                                               ├ ACP agents: Claude, Codex, OpenCode, Gemini CLI, …
                                                               │    with loom's tools through `loom mcp`, and MCP servers
                                                               ├ plugins
                                                               └ APNs (iPhone push)
```

Native features (push, Face ID, haptics, the share sheet, notifications, the camera) are each app's own work: Rust crates and the Windows and macOS APIs on desktop, Apple's frameworks on iPhone. The core asks for them with a message and gets the answer back the same way.

## The core's C boundary

The core is the same Calx code on every platform, and only JSON crosses into Rust or Swift, but for a picture of an agent's browser, which crosses as the instance sent it: its JSON head, a newline and the JPEG ([protocol.md](../protocol/protocol.md#browserframe)):

```c
typedef void (*loom_event_fn)(const uint8_t *json, size_t len, uint8_t *ctx);

uint8_t *loom_core_start(const uint8_t *config_json, size_t len, loom_event_fn on_event, uint8_t *ctx);
void      loom_core_send(uint8_t *core, const uint8_t *json, size_t len);
void      loom_core_stop(uint8_t *core);
bool      loom_push_open(const uint8_t *keyring, size_t klen, const uint8_t *sealed, size_t slen, loom_event_fn on_text, uint8_t *ctx);
```

- `loom_push_open` is the one call that needs no core. The iPhone's notification service extension uses it to open a notification that came [through the push relay](notifications.md#the-push-relay).
- The app calls `calx_init` once, which starts the Calx runtime (`calx build --staticlib` makes it and the header). `loom_core_start` then starts the core's own thread, which runs std.net's event loop. The config holds the data folder and the server's address. It gives back the core: Calx has no global variables, so what the core keeps lives in a box the app holds and passes to the other two calls.
- The app passes JSON to `loom_core_send`, and the core answers through `on_event` on its own thread. The app hands each event to its UI thread: a GPUI entity update on desktop, the main actor on iPhone.
- What happens to the app (sleep, going to the background on iPhone, a new network) comes in as messages too, such as `{"t":"app.background"}`.
- The UI never talks to the server itself. Everything goes through the core, so the cache and the outbox always know what happened.

## What the core does

- Keeps one WebSocket open to the server, reconnects with backoff, and notices sleep and network changes.
- Logs in, and keeps the device token in the system's credential store (Windows Credential Manager, Apple's Keychain).
- Keeps a local SQLite cache of conversations, messages and agents, so the app opens at once and can be read offline. A chat it doesn't have yet, opened the first time on a device, shows three blank bubbles over the composer while its messages are fetched, then opens at its newest.
- Keeps an outbox. A message written offline gets a client id and goes out on reconnect. The server ignores a client id it has already seen, so nothing is sent twice.
- Catches up through the event log (below).

## An instance in the desktop app

People who don't want a server run their instance in the desktop app. On first start the app offers **This computer**, which runs one here, or **Connect to a server** (with Code, Sign in and New server tabs). Then it makes the first agent with the person: a brain (picking one installed or installing one inline from the ACP Registry, with Back and the place pill in the title bar to switch between local and server at any time), signing it in where it isn't ([Signing a brain in](agents-that-do-things.md#signing-a-brain-in)), a name (or one from the die) and a colour.

- **The same server code, in the same library.** The server is compiled into the app's static library beside the core, since a process can hold only one Calx runtime. With `{"mode":"local"}` in its config, `loom_core_start` also starts the server on its own thread, without holding up the app's window, listening on 127.0.0.1 on the port it had last time (kept in its data, as `port`, so the person's scripts find it in the same place), or a free one if that's taken, with a token made for that launch. The core then connects to it as it would to any instance. One protocol and one code path, so whatever works on a server works here.
- **Data** goes in the app's data folder (`%APPDATA%\Loom`, `~/Library/Application Support/Loom`), and the agents' folders go there or wherever you choose.
- **Just you, no password.** Your account on the computer is the lock. A desktop instance is for its owner and their own devices. To share it with other people, move it to a server.
- **Agents work on your computer.** They're the ACP agents installed there, with your own logins, and their commands run in PowerShell on Windows and zsh on macOS.
- **The `loom` program comes along.** The app installs the same `loom` program a server runs, beside itself. ACP agents need it for `loom mcp`, and it gives the desktop instance the same command line as a server.
- **It keeps running.** The installed app starts when you log in (its first start turns that on; a dev or test build never does) and lives in the tray, so routines run while the window is closed. On a Mac that's the menu bar, and starting at login is a LaunchAgent, which only a loom in Applications turns on. There's one loom to a person: starting it again while it runs, in the tray or after an update, brings that loom's window forward instead of starting another. Quitting from the tray stops the instance. Routines missed while it was off run when it starts again, or are skipped, as each routine says.
- **Your phone** connects to it by scanning a QR code in the desktop app ([below](accounts.md#connecting-devices)). An iPhone can't run an instance itself, since iOS stops apps in the background.
- **Moving.** A desktop instance moves to a server, or back, whenever you like ([Moving an instance](moving.md#moving-an-instance)).

## Several servers in one app

One app signs in to as many instances as you like: the one on this computer, a server at home, one at work.

- **A core for each.** Each server has a core of its own in the same Calx runtime, with its own data folder (the first in the app's, each other one under `servers/`), cache, cursor and token. A core locks its folder while it runs, so a second loom started on the same folder doesn't write the same cache: it reads from the instance alone and says so. The app keeps which are signed in, in `server-list`, and only the first runs the instance on this computer or updates the app.
- **Each is its ball of yarn.** Each server is a soft ball of yarn, as each agent has its thread: its colour and its strands chosen from the server's name, resting while it's connected, its strands turning while it connects, and grey while it can't be reached. The one on screen is the last row of the sidebar's foot, under settings and +, with its name (its address, or a name the person gave it on this device) and how it is beside it, so it reads as the server you're on, and it opens the server popup, where the others are listed. The sidebar collapses to a rail (Ctrl+B, or its edge dragged past halfway to the rail), which the app keeps: each agent as its thread, in its shape, from under the title bar, a dot on one with a reply waiting and its name beside it under the pointer, and at its foot, from the bottom up, the yarn, the gear, a short line and +. A click on the rail's edge opens the sidebar again, as wide as it was. A window too narrow for the sidebar and the chat makes it a rail on its own until there's room again, unless the person collapsed it. Another comes on screen when clicked, and has a dot when one of its agents said something there.
- **The others keep going.** A server away keeps its connection, so its replies notify and its unread marks gather. This PC's tools (screenshots, the clipboard, commands) answer only the server on screen.
- **Adding and removing** are in the server popup: **Add a server** signs in beside the one on screen, with a setup code for a new server, and the server comes on screen once it's in. **Sign out and remove** takes one away, with its folder. The first server's core stays, since it updates the app, but with other servers in the app, signing out of it (or **Stop and remove** for the instance on this computer) takes it out of the sidebar and puts another on screen. The instance's agents and chats stay on disk, and **Add a server** offers **Run here** to bring it back.
- **It opens where you were.** The app keeps which server was on screen (`last-server`) and starts on it.
- **Agents help.** An agent's `add_server` asks its person, and the device that said yes opens Add a server with the address in. With a link code the server gave (`loom install --json`, `loom link`, `loom link NAME` for an account there already, or an owner's or admin's `link.create` for someone), that yes is all: the app signs in with the code, which on a new server makes the person its owner, so they type nothing and the agent never sees a password or a token. The code pasted as `loom-link-…@loom.example.com` in the app's code field does the same, with the person's name on the computer as their username. An agent never makes an Add a device code to sign an app in: that waits for a yes on one of the person's apps. A code works once, for 15 minutes ([protocol.md: Link codes](../protocol/protocol.md#link-codes)). The import that follows, `loom import` on the server, makes itself a token that only imports, for 15 minutes.
- **Installing on a host, on one yes.** `install_server` with one of the person's [hosts](accounts.md#your-hosts) does the whole thing. The plan comes first, as a card in the agent's reply ("Install loom on vps, through Tailscale, import from OpenBot, link it to Desk PC"), then one question, which the PC that reaches the host signs, with every command it'll run there shown. That PC makes those commands itself from the plan it signed (`shared/hosts.calx`), so a hacked instance can't slip one in, and runs them over ssh one after another (`core/install.calx`): the install script with `loom install --json --https-port auto` (or `--domain` for Caddy), then `loom import openbot --from-user` when there's something to import, with OpenBot's provider for Claude carried over unseen (`--carry-provider`). The link code `loom install` gives stays on that PC: its core hands it to its own app, which signs in there and makes the person the owner, and the import comes into their account then. Last, it asks the new server's `/api/version` until it says it's set up. Each step ticks its line on the card as it goes. A step that fails says plainly what failed and what to do next, and nothing after it runs, but for a failed import, which leaves loom working and can be run again. The agent hears what was done, never a code or a password ([protocol.md: Installing loom on a host](../protocol/protocol.md#installing-loom-on-a-host)). Without a host, `install_server` gives the command to run by hand.
- **On the iPhone** it's the same, a core for each loom in its own folder, kept in the same `server-list` and `last-server` (`ios/Loom/App/Looms.swift`). With two or more, the loom on screen is its yarn beside Settings at the bottom of the agents list and its name under the title; the yarn's menu lists each loom with who's signed in (`welcome`'s `username`) and where, a dot on one where something new waits, Add a loom… (the sign-in in a sheet) and Rename, which is kept on the phone. Settings' Sign out signs out of the loom on screen alone. While the app runs every loom stays connected, and a notification names its loom first ("work · Ops"); so does a push, from the `label` the phone registers with each loom, and a tap opens the loom it came from, by the `instance` every push names ([protocol.md, "Push"](../protocol/protocol.md#push)).
- **In the server popup.** Add a server and Move sit at the bottom of the server popup, under its settings, since they're things to do rather than settings, and each has **Copy prompt**: a prompt to give one of the person's agents, which does the technical part with these tools. Technical jobs in the app offer one the same way.

## Sync: an event log with a cursor

Every change the server makes for a person is an event with a sequence number, counted per person and stored in `events`. The app remembers the last number it has. When it connects it sends that number, gets everything after it, and then gets live events as they happen.

- One design covers live updates, reconnecting, the offline cache and several devices at once.
- Streamed text (`delta`) goes out live, with no number. The finished message is stored as one event. A device that connects in the middle of a reply gets the reply so far, then the rest live.
- Whether an agent is working comes from the runs still going. Catching up ends with the list of them, so a device whose cache missed a run's start or end shows it as it is. An event the cache can't write starts the connection again, rather than letting the next one move the cursor past it.
- Old events are pruned after a while. A device too far behind gets a fresh snapshot instead. It carries the newest messages of the newest conversations that fit well within a phone's 1 MiB frame, and says which conversations it left messages of out, which the app fetches when it opens one.

## Server

- **One Calx process** on std.http.server (std.net's event loop underneath, WebSockets included), listening on 127.0.0.1. On the VPS, the domain comes in through the Cloudflare tunnel and Caddy, which handle TLS. Self-hosters put Caddy or their own proxy in front.
- **HTTP routes** for what isn't a live session: `/api/setup`, `/api/login`, `/api/link` and `/api/link/new`, `/api/join/<code>`, `/hooks/<id>` for webhooks, and `/ws` for the WebSocket.
- **Slow work** (password hashing, files, reading each agent program) runs on worker threads, through std.thread and its queues, so the event loop never waits.
- **Its own Unix user** on a server, `loom`, with its own folder. "Shell on the VPS" means what that user can do. (In the desktop app it runs as you.)
- **Config** in one TOML file: the address to listen on, the data folder, the instance's ACP agents, push settings. Secrets come from a separate file only `loom` can read.

## A panic

A panic is a bug in loom's own code, such as an index past the end of a list or a cut through a letter (#621). Calx doesn't unwind, so a panic can only be caught around code that can't have changed anything outside it: std.panic's `isolate`. Elsewhere it still ends the instance (`server/panics.calx`).

- **Caught, for one piece of one run.** Work that only reads what it's given runs inside `isolate`. A panic there fails that piece alone, is logged as `loom: caught a panic while …` with its message, context and trace, and the rest of the instance goes on:
  - Wording a step (`server/steps.calx`): the step keeps the title its program gave it, with the `tool` icon.
  - Building a view, preparing a view's logic and reading its bindings (`server/views.calx`): the view isn't made, and the agent is told loom hit a bug building it. A live view stops, as one whose drawing doesn't build does.
  - Looking a link up, reading a view's data from outside, and making a thumbnail (`server/links.calx`, `server/outside.calx`, `server/files.calx`), each on its worker thread: that job comes back failed, and the thread takes the next.
- **Not caught, everywhere else, until Calx can end only the thread that panicked** (CLX-532). The event loop changes the instance as it handles an agent program's line, an app's frame or an HTTP request, and the threads of agent programs, browsers, computers, gates and the Noise bridge keep state of their own, so a panic in any of them still ends the program. Every run going is cut short, and its chat says so when the instance starts again ([When a turn fails](agents-that-do-things.md#when-a-turn-fails)).
- **What an uncaught panic says.** The runtime writes the message, the context and the trace. The context names what the loop was handling: the run and its chat by number ("while: run 1505", "while: chat 14"), and whether it was an agent program's line, an app's frame or an HTTP request. Then `loom serve`'s hook (std.panic's `on_panic`) adds the loom version, that the runs going are cut short, and where to report it.
- **In the desktop app** the instance runs in the app's library, which has no hook: a panic nothing catches stops the library, the app's core with it, as Calx's static libraries do.
- **Tests.** `--test-panic WORDS`, with `--test-fast-hashes`, makes a step titled with WORDS panic while it's worded. `tests/protocol/panics.calx` checks that the step keeps its title, its run finishes, and a run going in another chat finishes too.

## Storage

One SQLite database on the server, with these tables: `users`, `invites`, `link_codes`, `devices` (with each device's public key), `device_grants`, `sandboxes`, `plugins`, `plugin_revisions`, `acp_agents`, `acp_settings`, `agents`, `agent_revisions`, `skills`, `mcp_servers`, `mcp_auth` (each MCP sign-in, sealed), `conversations`, `rooms` (each group chat's name, members, colour, default agent and corrections), `acp_sessions` (by conversation, or by seat in a group chat), `messages` (content blocks as JSON, with FTS5), `files`, `runs`, `tool_calls`, `approvals`, `activity`, `reports`, `events`, `memories` (with FTS5, and the site each is tied to), `recordings` (the steps of a task the person recorded), `proposals` (what agents propose, until the person keeps or drops it), `routines`, `routine_runs` (each routine's newest runs), `push_tokens`, `secrets` (each value sealed, its kind, sites and the places it may be used, and its username and note sealed together), `usage`, `plan_limits` (the limits of the person's plan with each program), `imported` (what came from another app, by its ids), `emoji` (each person's own emoji), `schema_version`. Files themselves sit in the data folder, named by their SHA-256.

What only grows is pruned. Events go after 30 days, keeping each person's newest 10,000 ([Sync](#sync-an-event-log-with-a-cursor)). Finished `runs`, the client ids of sent messages (`sent`) and the tokens turns used (`usage`) go with the events' age, but never before 35 days, since a month's budget counts usage, and a run still going never; the instance looks once an hour, 10,000 rows of each at most. The app's cache keeps a tool call as long as the events are kept, 30 days, and one of a run still going for as long as it goes.

The instance has the database open, and so do `loom` commands run beside it, its search and checkpoint threads, and its backups. Each connection waits up to 5 s for another's lock (std.sqlite's busy timeout). A transaction that writes takes the write lock as it begins (`BEGIN IMMEDIATE`), since one that read first and took the lock at its first write would fail at once with "database is locked" when another connection had written meanwhile, and every error path rolls its transaction back, so none is left holding the lock. The app's cache works the same way.

## Protocol

JSON frames over one WebSocket, after logging in over HTTP:

```
→ {"t":"hello","token":"…","after":1041}
← {"t":"event","seq":1042,"kind":"message.created",…}                     catch-up
→ {"t":"send","cid":"m_4f2","conversation":"c_9","text":"Did the build pass?"}
← {"t":"ack","cid":"m_4f2","message":"msg_310","run":"run_77"}
← {"t":"delta","run":"run_77","text":"Checking"}                           live only, no seq
← {"t":"event","seq":1043,"kind":"approval.needed","run":"run_77","call":"tc_3","tool":"shell",…}
→ {"t":"approve","call":"tc_3","allow":true}
← {"t":"event","seq":1044,"kind":"tool.finished",…}
← {"t":"event","seq":1046,"kind":"run.finished","run":"run_77"}
```

Device tools travel the same WebSocket the other way: `{"t":"device.call",…}` from the instance, carrying the signed approval when there is one, and `{"t":"device.result",…}` back.

The protocol's types are one Calx module in `shared/`, which the server and the core both import, so the two can't drift apart. The whole protocol is in `protocol/protocol.md`.

## Testing

- **Unit tests** in every Calx module, as `@test` functions run with `calx test`.
- **A fake ACP agent** that plays scripted turns (replies, tool calls, permission requests, crashes), so sessions, approvals and reconnects are tested without a real model or spending money.
- **Protocol tests** drive a real instance through the WebSocket, and are the main suite.
- **End-to-end tests** run the real app against an instance with the fake ACP agent.
- **Benchmarks** (`tests/bench/`) time the server and the core with the fake agent: a long reply, short turns, catching up, and what comes before an agent's first word (a program starting, a new session, Code Mode's scripts and `loom mcp` itself). The desktop app built with `--features perf` times its own frames, so a change that should make loom faster is measured before and after.
- **CI** builds and tests the server, the library and the app on Linux, Windows and macOS. A pull request runs only the fast jobs its files can affect, on Linux (every Calx check, the protocol tests its change can break, the security ones among them, the site, and an install and a computer on Debian when it changes their code), and Windows for the desktop app or Windows' own Calx, never macOS; a push to main runs the same Linux checks with every protocol test. Everything, on every platform, runs in the full run (`full.yml`): each night at 03:00 in Oslo, which opens or updates an issue labelled `ci-nightly` when it fails, and before every release, which won't publish a tag until it's green on that commit ([docs/releasing.md](releasing.md)). `calx scripts/ready.calx` runs a pull request's checks before a push, after deleting the desktop builds of other worktrees whose pull request is merged or closed (`scripts/builds.calx`). Every job builds with the Calx pinned in `.calx-version`, the protocol tests run several at once, and the desktop builds keep the vendored GPUI between runs.

## Repo layout

```
loom/
  docs/       how loom works, with README.md as the index
  design/     design tokens, Twemoji's pictures, and anything the new design needs
  protocol/   protocol.md, the wire protocol
  shared/     Calx: protocol types and the command list, used by the server and the core
  server/     Calx: the instance, and the `loom` program
  core/       Calx: connection, login, sync, cache, built with the server as a static library
  desktop/    Rust: the GPUI app for Windows and macOS
  ios/        Swift: the iPhone app, its widgets, push extension and the Xcode project
  push/       Calx: the push relay
  shop/       Calx: the component shop's server, on loom.rip
  stats/      Calx: loom.rip's download counts and opt-in usage counts
  site/       the website, loom.rip, and the user guides
  tests/      the fake ACP agent, protocol and end-to-end tests
  scripts/    Calx: build, release, install
```

**How the Calx code fits together.** The repository's root is the source root of every Calx module, so a file's module is its path: `server/main.calx` is `module server.main`, and imports `shared.protocol` from `shared/protocol.calx`. That needs no packages, so loom has no `calx.toml` until something outside the repository is a dependency (Calx has packages now, CLX-370). Scripts in `scripts/` stand alone. `calx scripts/check.calx` checks the formatting of every `.calx` file, checks each one builds, runs every file's tests and checks the design tokens are up to date. Every program it starts has one temporary folder for the run as its `TEMP`, `TMP` and `TMPDIR`, which goes whole when the run ends, so a test that crashes, runs out of time or doesn't clean up leaves nothing in the system's (LOO-586); a run that was itself stopped has its folder removed by the next. The test kit's instances end with their test, however it ends. CI runs it on Linux, Windows and macOS on every push and pull request.
