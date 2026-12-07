# stats

Calx: `loom-stats`, loom.rip's download counts and the receiver of the daily usage reports instances send once their owner opts in ([#600](https://github.com/aaen-studios/loom/issues/600)). It keeps one file of counts a day and nothing else: no addresses, no IDs, no user agents, no reports as they came. [What loom counts](../site/docs/counts.md) lists every number it keeps.

```
loom-stats serve [--data DIR] [--port 8793] [--host 127.0.0.1] [--releases URL]
loom-stats version
```

- **`serve`** listens on `--host` (127.0.0.1: put Caddy in front of it). `--releases` is where downloads are sent on to, `https://github.com/aaen-studios/loom/releases/latest/download` unless it's given.
- `DIR` is `loom-stats-data` in the current folder unless `--data` says otherwise. It holds `days/YYYY-MM-DD.json`, each UTC day's counts, written within a second of a change and when it stops. It reads the last 90 days back when it starts.
- It prints one line when it starts, and a line for a file it can't write. It logs no requests.
- A build for Linux x64 comes with each release, as `loom-stats-linux`, listed in its signed `manifest.json`.

## The API

| Request | Answer |
|---|---|
| `GET /download/FILE` | Counts the download, then `302` to `RELEASES/FILE`, with `Cache-Control: no-store`. `FILE` is one of `loom-setup.exe`, `loom-mac.dmg`, `loom-linux-x86_64.AppImage`, `loom-linux-x86_64.tar.gz`, `loom-linux-aarch64.AppImage`, `loom-linux-aarch64.tar.gz`, `loom-linux`, `loom-linux-arm64`, `loom-macos`, `loom-windows.exe` and `install.sh`; anything else is `404`. `HEAD` is sent on too |
| `POST /t/v1/daily` | An opted-in instance's report for a day, at most 1 KB: `204`, also for a repeat, which isn't counted again. `400` with `{"error": {"code": "bad_report", "message"}}` for one that isn't as below, `413` for one over 1 KB. A page may send it (`OPTIONS` answers CORS) |
| `GET /t/v1/summary` | The last 90 days, oldest first: `{"v": 1, "from", "to", "days": [...]}`, each day as it's stored (below). Cached for 5 minutes |

A report is exactly this, every field there and no other, or it's `400`:

```json
{"v": 1, "day": "2026-12-04", "version": "0.7.1", "os": "linux", "kind": "desktop",
 "counts": {"agents": 3, "messages": "10-49", "views": 2, "routines": 0}}
```

- `v` is 1, and `day` a date, `YYYY-MM-DD`, from yesterday to tomorrow in UTC.
- `version` is three numbers, with a pre-release's letters, digits and dots after a `-`, at most 32 characters.
- `os` is `linux`, `macos`, `windows` or `ios`; `kind` is `desktop`, `server`, `ios` or `web`.
- `agents`, `views` and `routines` are whole numbers from 0 to 1,000,000; `messages` is `0`, `1-9`, `10-49`, `50-199` or `200+`.

A day, in its file and in the summary:

```json
{"day": "2026-12-04",
 "downloads": {"loom-setup.exe": {"windows": 41, "macos": 2}, "install.sh": {"other": 9}},
 "bots": {"loom-setup.exe": 130},
 "reports": {"total": 12,
             "by": [{"version": "0.7.1", "os": "linux", "kind": "server", "reports": 5}],
             "agents": {"sum": 40, "buckets": {"1": 3, "2-4": 6, "5-9": 3}},
             "messages": {"10-49": 7, "50-199": 5},
             "views": {"sum": 31, "buckets": {"0": 4, "2-4": 8}},
             "routines": {"sum": 9, "buckets": {"0": 6, "1": 3, "2-4": 3}}}}
```

`downloads` are people, by the system their browser said it runs on (`windows`, `macos`, `linux`, `ios`, `android` or `other`). `bots` are requests that weren't. A bucket is one of `0`, `1`, `2-4`, `5-9`, `10-19`, `20-49` and `50+`.

## How it counts

[`count.calx`](count.calx) does it all, with the clock passed in, so its tests set the time.

- **One a day each.** A download counts once a day for each file, from one place with one browser: its keyed hash of the file, the address Cloudflare says the request came from (`CF-Connecting-IP`) and the user agent is remembered until midnight, and a repeat isn't counted. A report counts once for its day, from one place with one user agent, for each kind and system, so one instance sending again can't add to the numbers, and a phone and a desktop at the same address both count.
- **Only in memory.** The hash is HMAC-SHA256, cut to 16 bytes, with a random 32-byte key made when it starts and again at each UTC midnight, when every hash goes too. Neither the key nor a hash is written anywhere, and neither is the address or the user agent. Past a million hashes a day, nothing more counts that day.
- **Bots.** A request is a person's only when its user agent starts with `Mozilla/`, as every browser's does, and has none of the words crawlers, link previews, monitors, headless browsers and HTTP libraries put there: `bot`, `crawl`, `spider`, `slurp`, `preview`, `headless`, `lighthouse`, `pagespeed`, `compatible;` (`Mozilla/5.0 (compatible; Googlebot/2.1)`), `facebookexternalhit`, `facebookcatalog`, `meta-externalagent`, `embedly`, `validator`, `monitor`, `uptime`, `pingdom`, `python`, `java/`, `okhttp`, `go-http-client`, `node-fetch`, `undici`, `axios`, `phantomjs`, `selenium`, `puppeteer`, `playwright`, `powershell`, `chatgpt`, `claude`, `perplexity` and `archive.org`. curl and Wget are people for `install.sh` only, since that's how a server installs loom; CI that installs with curl counts too, as nothing tells it apart. A `HEAD` request is a bot's. A browser fetching ahead (`Sec-Purpose: prefetch`) is sent on and not counted at all.
- **Update checks aren't downloads.** The apps and `loom update` fetch `manifest.json` and the new version from GitHub, never through loom.rip, so none of it is counted here.

`stats/count.calx`'s tests cover the dedupe, bots, the contract and midnight, with the clock set. `tests/protocol/stats.calx` runs `loom-stats`: downloads and reports over HTTP, the summary, the folder read back after a restart, and that no address and no user agent is anywhere in its folder or in what it printed.

## Running it on loom.rip

loom.rip is served by Caddy on the VPS, behind a Cloudflare tunnel. `loom-stats` runs beside the static site, as its own service, as the shop does ([shop/README.md](../shop/README.md#running-it-on-loomrip)):

1. **The program.** `loom-stats-linux` from the release, as `/usr/local/bin/loom-stats`, and a user for it: `useradd --system --home-dir /var/lib/loom-stats --create-home loom-stats`.
2. **The service**, `/etc/systemd/system/loom-stats.service`:

   ```ini
   [Unit]
   Description=loom.rip's download and usage counts
   After=network-online.target

   [Service]
   User=loom-stats
   ExecStart=/usr/local/bin/loom-stats serve --data /var/lib/loom-stats --port 8793
   Restart=on-failure
   NoNewPrivileges=true
   ProtectSystem=strict
   ProtectHome=true
   PrivateTmp=true
   ReadWritePaths=/var/lib/loom-stats

   [Install]
   WantedBy=multi-user.target
   ```

   Then `systemctl enable --now loom-stats`. `curl -s http://127.0.0.1:8793/t/v1/summary` answers once it's up.
3. **Caddy** (2.8 or newer). In loom.rip's site, `/download/FILE`, `/install.sh` and `/t/*` go to `loom-stats`, and `/download/` itself stays the site's download page. When `loom-stats` doesn't answer, downloads and `install.sh` go straight to the release as before, and reports get `503`, so nothing breaks while it's down:

   ```
   loom.rip {
       @download {
           path_regexp ^/download/[^/]+$
           not path /download/index.html
       }
       handle @download {
           reverse_proxy 127.0.0.1:8793
       }
       handle /install.sh {
           rewrite * /download/install.sh
           reverse_proxy 127.0.0.1:8793
       }
       handle /t/* {
           reverse_proxy 127.0.0.1:8793
       }
       handle_errors 502 503 504 {
           @release path_regexp release ^/download/([^/]+)$
           redir @release https://github.com/aaen-studios/loom/releases/latest/download/{re.release.1} 302
           @install path /install.sh
           redir @install https://github.com/aaen-studios/loom/releases/latest/download/install.sh 302
           @reports path /t/*
           respond @reports 503
       }
       # … the shop's routes and the static site, as they are
   }
   ```

   `/install.sh` keeps the install command people already have working, counted as `install.sh`; it replaces the redirect to the release that was there.
4. **No addresses in Caddy's logs.** Caddy writes no access log for a site without a `log` directive, so loom.rip's has none (or `log_skip` in these three handles). A request that fails is logged at `ERROR` with its headers, `CF-Connecting-IP` among them, unless an error route answers it; the `handle_errors` above answers every failure on these routes, which Caddy then logs only at `DEBUG`, so keep Caddy's global `debug` off. `journalctl -u caddy` and `journalctl -u loom-stats` should show no address after a few downloads.
5. **Updates.** The deploy timer that rebuilds loom.rip on a release fetches `loom-stats-linux` from it too, checks it against the release's manifest, puts it in place and runs `systemctl restart loom-stats`. The day's hashes go with a restart, so a person who downloads again that day counts again; restart it only when there's a new version.

Back up `/var/lib/loom-stats` with the site: `days/` is every count there is.
