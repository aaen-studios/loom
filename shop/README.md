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
loom-shop reports
loom-shop ban HANDLE --reason WHY | unban HANDLE
loom-shop verify HANDLE | unverify HANDLE
loom-shop list NAME | unlist NAME
loom-shop version
```

- **`serve`** listens on `--host` (127.0.0.1: put Caddy in front of it). `--api` is the address instances reach it at, which its packages' pictures are served from; `--site` is loom.rip's.
- **`key`** makes `DIR/shop.key`, the Ed25519 seed the shop countersigns with, and prints its public key. Loom installs only what a key in `shared/weft/package.calx`'s `SHOP_KEYS` countersigned (and `LOOM_SHOP_KEYS` adds), so keep the file: versions it signed can't be installed with another.
- **`author`** makes an author or changes one; `--admin` is Elliot's account, which sees the admin area. **`add-key`** lets an Ed25519 public key (base64) publish as an author, as linking an instance does.
- **`queue`**, **`approve`**, **`reject`**, **`take-down`**, **`reports`**, **`ban`**, **`verify`** and **`unlist`** are the admin area's decisions from the command line, each kept in the audit log as `cli`.
- `DIR` is `loom-shop-data` in the current folder unless `--data` says otherwise. It holds `shop.db` (SQLite), `archives/AUTHOR/NAME/VERSION.tar.zst` and `shop.key`, and the secrets that turn signing in on, which aren't in git:
  - `github.json`, `{"client_id", "client_secret"}`: a GitHub OAuth app whose callback is `SITE/shop/auth/github/done`. It asks for no scopes: GitHub's sign-in only says who the account is (its id, login, name and picture).
  - `mail.json`, `{"url", "key", "from"}`: a mail service that takes `{from, to, subject, text}` as JSON at `url` with `Authorization: Bearer KEY`, as [Resend's](https://resend.com/docs/api-reference/emails/send-email) `https://api.resend.com/emails` does. `from` is the address sign-in links come from, such as `loom <shop@loom.rip>`.

  Without a file, that way to sign in is off, and the sign-in page doesn't offer it.
- Builds for Linux (x64 and arm64) come with each release, as `loom-shop-linux` and `loom-shop-linux-arm64`, listed in its signed `manifest.json`.

## The API

Errors are `{"error": {"code", "message"}}`.

| Request | Answer |
|---|---|
| `GET /api/key` | `{"key"}`: the shop's public key, base64 |
| `GET /api/packages?q=&category=&sort=new&offset=` | `{"packages": [...], "categories", "next"?}`: listed packages that match, 24 at a time, most installed first (`sort=new`: newest), and the shop's categories. Each is `{name, author, verified, version, description, categories, capabilities, can_do, installs, updated, components, preview: {name, source, view}, sources}`. `view` is its first example drawn when it was uploaded, as loom.rip shows it. `sources` is its components and those of the packages it requires, as a view's build takes them, so an app's instance draws the preview itself |
| `GET /api/packages/AUTHOR/NAME` | The package: the same, and `readme`, `license`, `examples` (each `{name, source, view}`), `versions` (each live one, `{version, created, capabilities}`) and `author_info`. 410 once it's taken down |
| `GET /api/packages/AUTHOR/NAME/VERSION` | What an instance installs: `{name, version, sha256, size, author_key, author_sig, shop_sig, archive, manifest}`. 410 for a version that isn't live |
| `GET /api/packages/AUTHOR/NAME/VERSION/archive` | The `.tar.zst`. `?install=1` counts an install, once a day for an address |
| `GET /api/packages/AUTHOR/NAME/VERSION/files/pictures/FILE` | One of its pictures |
| `GET /api/removed` | `{list, at, signature}`: what's been taken down, `list` the JSON text of each `{name, version}` (`*` for a whole package), signed by the shop over `loom-weft-removed/1\nAT\nLIST\n` |
| `GET /api/authors/HANDLE` | `{handle, name, picture, verified, packages}` |
| `POST /api/publish` | The archive, with `X-Loom-Key` (the author's public key) and `X-Loom-Signature` (its signature of the version). `{state, why, problems}`: `live`, `review` (and why), or 422 `refused` with the problems to fix, and `code` for a refusal of who sent it: `not_linked` (no account publishes with the key, as when the loom was removed on the account page) or `banned`. 20 an hour for a key |
| `POST /api/report` | `{name, version?, reason}`. 10 an hour from an address |
| `POST /api/link` | `{key, label}` from a loom: its publishing key and its name. `{state: "waiting", code, shown, url, expires, step: "sign_in", sign_in}`, the code to show as `shown`, the page to open, and whether anyone can sign in to say yes (`sign_in` is false with no `github.json` and no `mail.json`), or `{state: "linked", author}` when the key is linked already. 20 an hour from an address |
| `GET /api/link/CODE?key=KEY` | For the loom that asked: `{state}`, `waiting`, `linked` (with `author`), `refused` or `expired` (after 15 minutes). Waiting, `step` is what's left: `sign_in` (no one signed in has opened its page yet), `confirm` (`handle` has it open and hasn't pressed Link) or `banned` (`handle` can't publish); and `sign_in`, as above |
| `POST /api/unlink` | From a loom, with `X-Loom-Key`, `X-Loom-At` (now, in ms) and `X-Loom-Signature` over `loom-shop-unlink/1\nKEY\nAT\n`: `{unlinked}` |

On loom.rip, the same API is at `/shop/api`, and these are for its pages. They go by the session's cookie, and those that change something take JSON from loom.rip's own pages only (`Origin`):

| Request | Answer |
|---|---|
| `GET /shop/auth/github?next=PATH` | Off to GitHub to sign in, and back to `PATH` (a `/shop` page; the account page if none) |
| `GET /shop/auth/github/done` | GitHub's way back: signs in and goes on, or to `/shop/sign-in?error=github` |
| `POST /shop/api/sign-in/email` | `{email, next?}`: emails a link that signs in for 15 minutes, `{sent}`. 5 an hour from an address, 3 to one address |
| `GET /shop/auth/email?token=T` | The email's link: signs in and goes on, or to `/shop/sign-in?error=expired` |
| `GET /shop/api/me` | Signed out: `{signed_in: false, github, email}`, which ways to sign in are on. Signed in: `{signed_in, handle, name, picture, github, email, verified, admin, banned, looms, packages}`, `looms` the keys that publish as them (`{key, label, created}`) and `packages` theirs, each with every version's `{version, state, reason, why, created}` |
| `GET /shop/api/me/link/CODE` | The link page's code: `{code, shown, label, state, author}`. 401 signed out, 410 once it's run out |
| `POST /shop/api/me/link/CODE` | `{answer: "link" \| "refuse"}`: `{state}` |
| `POST /shop/api/me/looms/remove` | `{key}`: that loom no longer publishes as them |
| `POST /shop/api/me/sign-out` | Signs out |

The admin area, `loom.rip/shop/admin`, is for authors marked `--admin`; anyone else gets 403 with `not_admin`. Each decision is kept in the audit log under the admin's handle.

| Request | Answer |
|---|---|
| `GET /shop/api/admin/counts` | `{queue, reports}`: how many wait |
| `GET /shop/api/admin/queue` | `{versions}`, oldest first, each `{name, version, author, why, created}` |
| `GET /shop/api/admin/versions/AUTHOR/NAME/VERSION` | One version as the queue opens it: `{name, version, state, why, findings, capabilities, can_do, size, pictures, components, examples, before?, before_can_do?, author, files}`. `examples` are `{name, view}`, each drawn when it was uploaded. `before` is the version that went live before it. `author` is `{handle, name, picture, verified, banned, since, packages}`. `files` has each file as `{file, state, lines, text}`: `state` is `added`, `changed`, `same` or `removed`, `lines` a line diff against `before` in hunks (`{k, t}`, `k` one of ` `, `+`, `-` or `@` for lines left out), and `text` the whole file. A picture is `{file, state}` only |
| `GET /shop/api/admin/files/AUTHOR/NAME/VERSION/pictures/FILE` | A picture of any version, waiting ones too |
| `GET /shop/api/admin/reports` | `{reports}`, open ones first, each `{id, name, version, reason, by, created, closed, outcome}` |
| `GET /shop/api/admin/packages` | `{packages}`, each `{name, author, latest, installs, listed, removed, updated}` |
| `GET /shop/api/admin/authors` | `{authors}`, each `{handle, name, picture, github, email, verified, banned, admin, packages, created}` |
| `GET /shop/api/admin/log` | `{log}`, the newest 500 decisions, each `{at, who, what, target, why}` |
| `POST /shop/api/admin/approve` | `{name, version}`: countersigned and live. 409 for one that isn't waiting |
| `POST /shop/api/admin/reject` | `{name, version, reason}`: the reason is shown to its author on their account page |
| `POST /shop/api/admin/take-down` | `{name, version?, reason}`: one version, or with no version or `*`, the whole package. Instances turn it off at their next check |
| `POST /shop/api/admin/list` | `{name, listed}`: unlisted, a package isn't found by search, but stays installable by name |
| `POST /shop/api/admin/ban` | `{handle, banned, reason?}`: a banned author's packages aren't listed, and they can't publish or link a loom. An admin can't ban themselves |
| `POST /shop/api/admin/verify` | `{handle, verified}` |
| `POST /shop/api/admin/close-report` | `{id, outcome}` |

`tests/protocol/shop.calx` runs it: an author's first package waiting, approved, found, installed with both signatures checked, a later version live at once, a takedown and a report; then, against a GitHub and a mail service it serves itself, a loom asking for a link code and hearing each step left, an email's link sent, GitHub's sign-in sent off with its state, refused without it, turned down on GitHub's page or with a bad code, and coming back signed in to a loom's code page, where Link links it, and a loom unlinking itself; the admin API as an author made an admin: the queue, a waiting version opened, a rejection, an approval, a takedown, a ban, a report closed and the log; and last, the same shop without `github.json` and `mail.json`, which says no one can sign in.

## Running it on loom.rip

loom.rip is served by Caddy on the VPS, behind a Cloudflare tunnel. The shop runs beside the static site, as its own service:

1. **The program.** `loom-shop-linux` from the release, as `/usr/local/bin/loom-shop`, and a user for it: `useradd --system --home-dir /var/lib/loom-shop --create-home loom-shop`.
2. **Its key.** Copy the seed loom is built to trust to `/var/lib/loom-shop/shop.key` (owned by `loom-shop`, mode 600). `loom-shop key --data /var/lib/loom-shop` then prints the public key, which must be the one in `SHOP_KEYS`.
3. **Elliot as admin.** `sudo -u loom-shop loom-shop author ellipog --github ellipog --admin --verified --data /var/lib/loom-shop`. Signing in with GitHub as `ellipog` then claims it.
4. **Signing in.** A GitHub OAuth app, owned by the aaen-studios organization (github.com/organizations/aaen-studios/settings/applications › New OAuth app): name `loom shop`, homepage `https://loom.rip/shop`, callback `https://loom.rip/shop/auth/github/done`, device flow off. It asks for no scopes. Its client ID and a new client secret go in `/var/lib/loom-shop/github.json` as `{"client_id": "…", "client_secret": "…"}`, never in git; and a mail service's key in `mail.json`, with `loom.rip` verified as a sender there. Both owned by `loom-shop`, mode 600, and read when the shop starts, so `systemctl restart loom-shop` after writing one. `https://loom.rip/shop/api/me` then says `"github": true` (and `"email": true`).
5. **The service**, `/etc/systemd/system/loom-shop.service`:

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
6. **Caddy.** A site for the API. On loom.rip, `/shop/api` and `/shop/auth` go to the shop, and every other `/shop` address is the site's shop page (`site/src/pages/shop/index.astro`), which draws the page that address is:

   ```
   shop.loom.rip {
       reverse_proxy 127.0.0.1:8792
   }

   loom.rip {
       handle /shop/api/* {
           reverse_proxy 127.0.0.1:8792
       }
       handle /shop/auth/* {
           reverse_proxy 127.0.0.1:8792
       }
       handle /shop/* {
           try_files {path} /shop/index.html
           file_server
       }
       # … the static site, as it is
   }
   ```

7. **The tunnel.** `shop.loom.rip` added to the Cloudflare tunnel's public hostnames, to Caddy as loom.rip is, which makes its DNS record.
8. **Updates.** The deploy timer that rebuilds loom.rip on a release fetches `loom-shop-linux` from it too, puts it in place and runs `systemctl restart loom-shop`.

Back up `/var/lib/loom-shop` with the site: `shop.db` and `archives/` are everything published, and `shop.key` is the one key.
