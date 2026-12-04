# What loom counts

## Usage counts

Usage counts are off until you say yes. Loom asks the server's owner once, when they make their first agent, or with a small card if their server was set up before loom asked. Yes and No are equal, and neither is picked for you. You can change it any time on the server's **This server** page, under **Usage counts**.

The choice belongs to the server, not to each device. On a server several people use, only its owner decides, and everyone can see what it sends.

### What's sent

While it's on, your server sends one report a day to `https://loom.rip/t/v1/daily`, for the UTC day before. This is all of it:

```json
{"v":1,"day":"2026-12-03","version":"0.7.1","os":"linux","kind":"server","counts":{"agents":4,"messages":"10-49","views":3,"routines":12}}
```

| Field | What it is |
|---|---|
| `v` | The report's format, 1 |
| `day` | The UTC day it counts |
| `version` | The version of loom the server runs |
| `os` | The server's system: `linux`, `macos` or `windows` |
| `kind` | `desktop` for a server in the desktop app, `server` for one on a server |
| `counts.agents` | How many agents the server has |
| `counts.messages` | How many messages people sent that day, as a range: `0`, `1-9`, `10-49`, `50-199` or `200+` |
| `counts.views` | How many views agents showed that day |
| `counts.routines` | How many times routines ran that day |

It goes with `User-Agent: loom/0.7.1` and nothing else. It has no ID of any kind, no cookie, no names, no words from your chats, no tool calls, no file paths and no addresses. The counts come from what loom already keeps on your server, so turning this on doesn't make loom keep anything more.

**See exactly what's sent** shows the last report byte for byte, when it went and whether loom.rip took it, and the next report as it would go now.

### When it's sent

Shortly after midnight UTC, or when the server next runs if it was off. At most one report goes a day. If one doesn't get through, it isn't sent again: the next day's report goes as usual. If you say yes today, the first report is for today and goes after midnight. While it's off, nothing is sent.

### What loom.rip keeps

loom.rip adds each report to that day's totals and keeps only the totals: how many servers reported, per version, system and kind, and the sums of their counts. It doesn't keep the reports, IP addresses or anything else that could tell one server from another.

### Why

Loom has no other way to know how many people use it, which parts they use, or which versions are still running. These counts answer that without saying anything about you.
