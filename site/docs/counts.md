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

Usage counts are off until you say yes. loom asks the server's owner once, when they make their first agent, or with a small card if their server was set up before loom asked; the iPhone app asks with a card at the top of the agent list. Yes and No are equal, and neither is picked for you. You can change it any time on the server's **This server** page, under **Usage counts**.

The choice belongs to the server, not to each device. On a server several people use, only its owner decides, and everyone can see what it sends.

### What's sent

While it's on, your server sends one report a day to `https://loom.rip/t/v1/daily`, for the UTC day before, and nothing else:

```json
{"v":1,"day":"2026-12-03","version":"0.7.1","os":"linux","kind":"server","counts":{"agents":4,"messages":"10-49","views":3,"routines":12}}
```

| Field | What it is |
|---|---|
| `v` | The report's format, 1 |
| `day` | The UTC day the counts are for |
| `version` | Your loom's version |
| `os` | The server's system: Linux, macOS or Windows (loom.rip also takes iOS) |
| `kind` | `desktop` for a server in the desktop app, `server` for one on a server (loom.rip also takes the iPhone app and the web app) |
| `agents` | How many agents the server has |
| `messages` | How many messages people sent from their devices that day, as a range: 0, 1–9, 10–49, 50–199 or 200 and more |
| `views` | How many views agents showed that day |
| `routines` | How many times routines ran that day |

It goes with `User-Agent: loom/0.7.1` and nothing else. There's no install ID, device ID, cookie, name, hostname, path, message text or tool argument in it, and loom.rip refuses a report with any other field. The counts come from what loom already keeps on your server, so turning this on doesn't make loom keep anything more.

**See exactly what's sent** shows the last report byte for byte, when it went and whether loom.rip took it, and the next report as it would go now.

### When it's sent

Within the hour after midnight UTC, or when the server next runs if it was off. At most one report goes a day. If one doesn't get through, it isn't sent again: the next day's report goes as usual. If you say yes today, the first report is for today and goes after midnight. While it's off, nothing is sent.

### What loom.rip keeps

For each day: how many reports came in, for each version, system and kind; and for agents, views and routines, their total and how many reports fell in each range (0, 1, 2–4, 5–9, 10–19, 20–49, 50 and more), and how many reports fell in each range of messages. The report itself isn't kept. A second report from the same instance on the same day isn't counted, which loom.rip tells by the same kind of hash in memory as for downloads.

## Where it's kept

The totals are one small file a day on loom.rip's server, which the [stats page](https://loom.rip/stats/) shows for the last 90 days. loom.rip is behind Cloudflare, which carries every request to it on the way in, as it does for the whole site. The code is [`stats/`](../../stats/README.md) in loom's repository.
