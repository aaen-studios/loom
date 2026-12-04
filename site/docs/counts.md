# What loom counts

loom.rip counts two things, and keeps only each day's totals: downloads, and the daily reports of instances whose owner has turned usage counts on. It keeps nothing that could tell anyone who you are. The numbers are public, at [loom.rip/stats](https://loom.rip/stats/).

## Downloads

Every download link on loom.rip and in the README, `install.sh` among them, goes through `loom.rip/download/FILE`, which counts it and sends you on to the file on GitHub.

What's kept, for each day in UTC:

- for each file, how many people downloaded it, by the system their browser said it runs on: Windows, macOS, Linux, iOS, Android or other;
- for each file, how many requests came from bots, crawlers, link previews and programs, which aren't counted as downloads.

To count you once a day, not once per click, loom.rip keeps a keyed hash of the file, your address and your browser's user agent, in memory only. The key is random and made anew at midnight UTC, when every hash is dropped. Neither is ever written down, and neither is your address or your user agent: not in a file and not in a log.

Update checks aren't counted. The apps and `loom update` fetch updates from GitHub directly, not through loom.rip.

## Usage counts

Usage counts are off unless you turn them on. Once they're on, your instance sends one report a day, and nothing else:

```json
{"v": 1, "day": "2026-12-04", "version": "0.7.1", "os": "linux", "kind": "desktop",
 "counts": {"agents": 3, "messages": "10-49", "views": 2, "routines": 0}}
```

| Field | What it is |
|---|---|
| `day` | The day the counts are for |
| `version` | Your loom's version |
| `os` | Linux, macOS, Windows or iOS |
| `kind` | The desktop app, a server, the iPhone app or the web app |
| `agents` | How many agents you have |
| `messages` | How many messages you sent that day, as a range: 0, 1–9, 10–49, 50–199 or 200 and more |
| `views` | How many views your agents showed that day |
| `routines` | How many routines ran that day |

There's no install ID, device ID, name, hostname, path, message text or tool argument in it. loom.rip refuses a report with any other field.

What's kept, for each day: how many reports came in, for each version, system and kind; and for agents, views and routines, their total and how many reports fell in each range (0, 1, 2–4, 5–9, 10–19, 20–49, 50 and more), and how many reports fell in each range of messages. The report itself isn't kept. A second report from the same instance on the same day isn't counted, which loom.rip tells by the same kind of hash in memory as for downloads.

## Where it's kept

The totals are one small file a day on loom.rip's server, which the [stats page](https://loom.rip/stats/) shows for the last 90 days. loom.rip is behind Cloudflare, which carries every request to it on the way in, as it does for the whole site. The code is [`stats/`](../../stats/README.md) in loom's repository.
