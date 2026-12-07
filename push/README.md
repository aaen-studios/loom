# push

Calx: `loom-push`, the push relay every instance sends through by default, since no instance has an APNs key of its own. It sends only notifications, sealed for the phone they go to, and keeps nothing but a rate-limit counter per instance key, in memory. See [docs/notifications.md: The push relay](../docs/notifications.md#the-push-relay), and [the protocol's Push section](../protocol/protocol.md#through-the-push-relay) for what goes over the wire.

```
loom-push key AuthKey_ABC123.p8 --key-id ABC123 --team TEAM123456 --topic no.aaenz.loom [--data DIR]
loom-push serve [--data DIR] [--port 8791] [--host 127.0.0.1] [--per-hour 600]
loom-push version
```

- **`key`** sets the relay's own APNs key, the `.p8` file from Apple's developer site, with its id, the team and the app's bundle id. It's kept in `DIR/apns.json`, readable only by the relay. Restart the relay to use it.
- Builds for Linux (x64 and arm64) come with each release, as `loom-push-linux` and `loom-push-linux-arm64`, listed in its signed `manifest.json`.
- **`serve`** listens on `--host` (127.0.0.1 by default: put Caddy or another proxy in front of it for HTTPS at `push.<domain>`). On the first start it makes `DIR/seal.key`, the X25519 key phones seal their APNs tokens with. Keep that file: phones registered with the old key stop getting push when it changes. Each instance key sends at most `--per-hour` notifications an hour.
- `DIR` is `loom-push-data` in the current folder unless `--data` says otherwise.

It answers two requests:

| Request | Answer |
|---|---|
| `GET /v1/key` | `{"key": "<its X25519 public key, base64>"}` |
| `POST /v1/push` | `{}` once APNs took it. Errors as `{"error": {"code", "message"}}`: 401 `stale` or `bad_signature`, 429 `too_many`, 400 `bad_token`, 410 `gone` (APNs says the phone doesn't take push with that token any more), 503 `no_apns_key`, 502 `apns` |

`tests/protocol/relay.calx` runs it against a fake APNs, with an instance and a phone's core.

## Running it

Loom's own relay runs at `push.loom.rip`, on a VPS with Caddy in front ([docs/notifications.md: The push relay](../docs/notifications.md#the-push-relay)). [`deploy/`](deploy/) has its systemd unit and Caddy block. To set it up on a Debian or Ubuntu server with Caddy:

1. **DNS.** An A record, and AAAA where the server has IPv6, for `push.loom.rip` to the server.
2. **Its own APNs key.** On developer.apple.com: Keys, a new key with Apple Push Notifications service, *Sandbox & Production*, *Team Scoped*. Keep it apart from any instance's, so either can be revoked alone. Note its key id and the team id.
3. **The program and its user.**
   ```sh
   sudo useradd --system --home /var/lib/loom-push --shell /usr/sbin/nologin loom-push
   sudo install -d -o root -g root /opt/loom-push
   sudo curl -fL -o /opt/loom-push/loom-push https://github.com/aaen-studios/loom/releases/latest/download/loom-push-linux
   sudo chmod 755 /opt/loom-push/loom-push
   ```
   Check its SHA-256 (`sha256sum /opt/loom-push/loom-push`) against `loom-push-linux` in the same release's `manifest.json`, which is signed. Use `loom-push-linux-arm64` on an ARM server.
4. **The key.**
   ```sh
   sudo install -d -o loom-push -g loom-push -m 700 /var/lib/loom-push
   sudo -u loom-push /opt/loom-push/loom-push key AuthKey_<ID>.p8 --key-id <ID> --team <TEAM> --topic no.aaenz.loom --data /var/lib/loom-push
   ```
   Then delete the `.p8` file from wherever it was copied to.
5. **The service.** `sudo cp deploy/loom-push.service /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now loom-push`. It makes `/var/lib/loom-push/seal.key` on its first start.
6. **Caddy.** Add [`deploy/Caddyfile`](deploy/Caddyfile)'s block to `/etc/caddy/Caddyfile` and `sudo systemctl reload caddy`. Caddy gets the certificate.
7. **Check.** `curl https://push.loom.rip/v1/key` answers `{"key": "…"}`. An instance with no APNs key of its own uses it with nothing to set up. If the relay's `seal.key` ever changes, `LOOM_KEY` in `shared/pushrelay.calx` changes in the next release.
8. **Back up `seal.key`.** Phones seal their tokens with its public key, so a phone registered with it stops getting push if it changes. Keep a copy of `/var/lib/loom-push/seal.key` somewhere safe.

To update it, put the newer release's `loom-push-linux` in `/opt/loom-push` and `sudo systemctl restart loom-push`.
