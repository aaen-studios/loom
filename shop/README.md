# shop

Calx: `loom-shop`, the Weft component shop's server. It keeps the packages people publish, checks each upload, sends what needs a person to Elliot's review queue, countersigns what goes live, and answers the apps and loom.rip. See [docs/weft-spec.md: The component shop](../docs/weft-spec.md#the-component-shop) for what it is, and [shared/weft/package.calx](../shared/weft/package.calx) for the package format it shares with loom.

```
loom-shop serve [--data DIR] [--port 8792] [--host 127.0.0.1] [--api https://shop.loom.rip] [--site https://loom.rip]
loom-shop key [--data DIR]
loom-shop author HANDLE [--name NAME] [--github LOGIN] [--email ADDRESS] [--admin] [--verified]
loom-shop add-key HANDLE KEY [--label LABEL]
loom-shop queue
loom-shop approve NAME VERSION
loom-shop reject NAME VERSION --reason WHY
loom-shop take-down NAME VERSION|* --reason WHY
loom-shop version
```

- **`serve`** listens on `--host` (127.0.0.1: put Caddy in front of it). `--api` is the address instances reach it at, which its packages' pictures are served from; `--site` is loom.rip's.
- **`key`** makes `DIR/shop.key`, the Ed25519 seed the shop countersigns with, and prints its public key. Loom installs only what a key in `shared/weft/package.calx`'s `SHOP_KEYS` countersigned (and `LOOM_SHOP_KEYS` adds), so keep the file: versions it signed can't be installed with another.
- **`author`** makes an author or changes one; `--admin` is Elliot's account, which sees the admin area. **`add-key`** lets an Ed25519 public key (base64) publish as an author, as linking an instance does.
- **`queue`**, **`approve`**, **`reject`** and **`take-down`** are the review queue's decisions from the command line, each kept in the audit log as `cli`.
- `DIR` is `loom-shop-data` in the current folder unless `--data` says otherwise. It holds `shop.db` (SQLite), `archives/AUTHOR/NAME/VERSION.tar.zst` and `shop.key`.
- Builds for Linux (x64 and arm64) come with each release, as `loom-shop-linux` and `loom-shop-linux-arm64`, listed in its signed `manifest.json`.

## The API

Errors are `{"error": {"code", "message"}}`.

| Request | Answer |
|---|---|
| `GET /api/key` | `{"key"}`: the shop's public key, base64 |
| `GET /api/packages?q=&category=&sort=new&offset=` | `{"packages": [...], "next"?}`: listed packages that match, 24 at a time, most installed first (`sort=new`: newest). Each is `{name, author, verified, version, description, categories, capabilities, can_do, installs, updated, components, preview: {name, source}, sources}`, where `sources` is its components and those of the packages it requires, as a view's build takes them, so an app's instance draws the preview itself |
| `GET /api/packages/AUTHOR/NAME` | The package: the same, and `readme`, `license`, `examples` (each `{name, source}`), `versions` (each live one, `{version, created, capabilities}`) and `author_info`. 410 once it's taken down |
| `GET /api/packages/AUTHOR/NAME/VERSION` | What an instance installs: `{name, version, sha256, size, author_key, author_sig, shop_sig, archive, manifest}`. 410 for a version that isn't live |
| `GET /api/packages/AUTHOR/NAME/VERSION/archive` | The `.tar.zst`. `?install=1` counts an install, once a day for an address |
| `GET /api/packages/AUTHOR/NAME/VERSION/files/pictures/FILE` | One of its pictures |
| `GET /api/removed` | `{list, at, signature}`: what's been taken down, `list` the JSON text of each `{name, version}` (`*` for a whole package), signed by the shop over `loom-weft-removed/1\nAT\nLIST\n` |
| `GET /api/authors/HANDLE` | `{handle, name, picture, verified, packages}` |
| `POST /api/publish` | The archive, with `X-Loom-Key` (the author's public key) and `X-Loom-Signature` (its signature of the version). `{state, why, problems}`: `live`, `review` (and why), or 422 `refused` with the problems to fix. 20 an hour for a key |
| `POST /api/report` | `{name, version?, reason}`. 10 an hour from an address |

`tests/protocol/shop.calx` runs it: an author's first package waiting, approved, found, installed with both signatures checked, a later version live at once, a takedown and a report.

## Running it on loom.rip

loom.rip is served by Caddy on the VPS, behind a Cloudflare tunnel. The shop runs beside the static site, as its own service:

1. **The program.** `loom-shop-linux` from the release, as `/usr/local/bin/loom-shop`, and a user for it: `useradd --system --home-dir /var/lib/loom-shop --create-home loom-shop`.
2. **Its key.** Copy the seed loom is built to trust to `/var/lib/loom-shop/shop.key` (owned by `loom-shop`, mode 600). `loom-shop key --data /var/lib/loom-shop` then prints the public key, which must be the one in `SHOP_KEYS`.
3. **Elliot as admin.** `sudo -u loom-shop loom-shop author ellipog --github ellipog --admin --verified --data /var/lib/loom-shop`.
4. **The service**, `/etc/systemd/system/loom-shop.service`:

   ```ini
   [Unit]
   Description=loom's component shop
   After=network-online.target

   [Service]
   User=loom-shop
   ExecStart=/usr/local/bin/loom-shop serve --data /var/lib/loom-shop --port 8792 --api https://shop.loom.rip --site https://loom.rip
   Restart=on-failure

   [Install]
   WantedBy=multi-user.target
   ```

   Then `systemctl enable --now loom-shop`.
5. **Caddy.** A site for the API, and the shop's pages on loom.rip before the static site:

   ```
   shop.loom.rip {
       reverse_proxy 127.0.0.1:8792
   }

   loom.rip {
       handle /shop* {
           reverse_proxy 127.0.0.1:8792
       }
       # … the static site, as it is
   }
   ```

6. **The tunnel.** `shop.loom.rip` added to the Cloudflare tunnel's ingress, to Caddy as loom.rip is, and its DNS record made by `cloudflared tunnel route dns`.
7. **Updates.** The deploy timer that rebuilds loom.rip on a release fetches `loom-shop-linux` from it too, puts it in place and runs `systemctl restart loom-shop`.

Back up `/var/lib/loom-shop` with the site: `shop.db` and `archives/` are everything published, and `shop.key` is the one key.
