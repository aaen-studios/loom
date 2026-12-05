# Running loom

Loom is one program, `loom`, which keeps everything in one folder: the database, files, and `secret.key`, the key that seals secrets. You can run it on a server, in Docker, or inside the desktop app with no server at all.

## On a Linux server

As root:

```sh
curl -fsSL https://loom.rip/download/install.sh | sh -s -- --domain loom.example.com
```

The script downloads the newest `loom` for the machine (x64 or Arm) and checks it against the release's signed manifest. Then `loom install`:

- makes a `loom` user, which has no rights beyond its own folder, `/var/lib/loom`;
- runs `loom serve` as that user from a systemd service, `loom.service`;
- sets up rootless Podman, for the sandboxes the agents of everyone but the owner run in ([People](people.md)), unless you give `--no-sandboxes`;
- puts Caddy in front for TLS when you give `--domain`, or, without one, serves it on your tailnet if Tailscale is installed ([Tailscale](tailscale.md));
- prints the address and the one-time **setup code**. With `--json` it prints them as JSON instead: `address`, `setup_code`, `version` and the rest.

In the desktop app, choose **I have a server**, then **Sign in with a password**, and give its address. Pick a username and password, then choose **New server? Add its setup code** and put the code in. That account is the owner.

Run the script again to update loom, or use `sudo loom update`, which checks the release's signature before it swaps the program. The service runs its own copy of loom, in `/var/lib/loom/bin`, which updates itself when you update the server from the app, and the `loom` command in `/usr/local/bin` takes the same release as the service starts again. `sudo loom update` brings both to the newest release, and restarts the service when its program changed. A `loom` command older than the service won't change its data: it says to run `sudo loom update` first. On a server installed before the command followed the service, the first `loom` command you run with `sudo` sets that up.

To check a server answers, open `/api/version` at its address: it gives loom's version, and `set_up`, whether it has its owner yet, with no sign-in.

### Agent programs from the command line

```sh
sudo -u loom loom acp install claude-acp --env ANTHROPIC_API_KEY=… --data /var/lib/loom
sudo -u loom loom acp settings claude-acp ANTHROPIC_MODEL=opus --data /var/lib/loom
```

`acp install` installs an agent program from the ACP Registry, as **Brains** does. When the program needs `npx` or `uvx` and they aren't there, it says what to install. `acp list` says each program's version and the newest the registry has, and `acp update NAME` updates one, keeping its settings. `acp settings` sets a program's settings, kept sealed; `NAME=` removes one.

### Bringing OpenBot over

OpenBot on a server runs as a user of its own, in a folder the `loom` user can't read. As root:

```sh
loom import openbot --from-user openbot --data /var/lib/loom
```

It takes a snapshot of OpenBot's database, safe while OpenBot runs, copies its agents' instructions, skills and the files its chats have into `/var/lib/loom/imports/`, and imports them into the owner's account: at once, or once the owner has set loom up. `--carry-provider` also gives the endpoint and token OpenBot's Claude uses to loom's Claude agent program. To do it while installing, give `loom install --import openbot` (or `openbot:USER`).

## In Docker

```sh
docker run -d --name loom -p 127.0.0.1:8790:8790 -v loom-data:/data ghcr.io/aaen-studios/loom
docker logs loom    # the setup code, on the first start
```

The image runs loom as its own unprivileged user, with Node for the agent programs that start with `npx`. Put a proxy with TLS in front of port 8790, such as Caddy:

```
loom.example.com {
    reverse_proxy 127.0.0.1:8790
}
```

Commands go to the same program: `docker exec loom loom user list --data /data`.

In Docker, only the owner's agents run: the sandboxes everyone else's agents run in need Podman or Docker on the machine itself, beside loom rather than around it ([People](people.md)). For an instance with other people, install loom on the server.

### Updating it from the app

Run loom with compose and loom's updater beside it. The updater is a second container of the same image, with the Docker socket, which loom's own container never gets since its agents run in it, and it only ever swaps the loom container. Put this in `compose.yaml` and run `docker compose up -d` in that folder:

```yaml
services:
  loom:
    image: ghcr.io/aaen-studios/loom
    ports:
      - 127.0.0.1:8790:8790
    volumes:
      - loom-data:/data
    restart: unless-stopped
  loom-updater:
    image: ghcr.io/aaen-studios/loom
    command: updater --service loom
    user: root
    volumes:
      - /var/run/docker.sock:/var/run/docker.sock
      - loom-data:/data
      - ./:${PWD}:ro
    restart: unless-stopped
volumes:
  loom-data:
```

- The updater runs compose itself, with your compose file, so it needs the folder that holds it at the same path: that's the `./:${PWD}:ro` line, for a `docker compose up` run in that folder.
- With Podman, turn its socket on (`systemctl --user enable --now podman.socket`) and give the updater `- ${XDG_RUNTIME_DIR}/podman/podman.sock:/var/run/docker.sock` instead.
- Leave loom's image unpinned, or pin it as `ghcr.io/aaen-studios/loom:${LOOM_VERSION:-latest}`, which the updater sets for each release. A fixed version or digest stays as it is, and the update says so.
- An image of your own built `FROM` loom's is built again for each release with `--build-arg LOOM_VERSION=0.7.2`: give its Dockerfile `ARG LOOM_VERSION=latest` and `FROM ghcr.io/aaen-studios/loom:$LOOM_VERSION`.
- If loom answers on another address than `http://loom:8790`, as behind a Tailscale sidecar, add `--check http://tailscale:8790` to the updater's command.

Then the app's Update backs up the data folder into `updater/backups/` in the volume (the newest three stay), pulls the release's image, waits until nothing runs, swaps the loom container and checks it answers, or goes back to the one before and says why. **Updates itself**, on This server, does the same by itself ([Updates](https://github.com/aaen-studios/loom/blob/main/docs/updates.md#in-a-container)).

## On your PC, with no server

In the desktop app, choose **Let's begin**. The instance runs inside the app, as you, and finds the agent programs already on the computer. Then the app makes your first agent with you: its brain, a name and a colour. The instance listens only on this computer until you let your phone reach it ([Phones](phones.md)).

## Backups and moving

- `loom export FILE` writes the whole instance, secrets and all, to a `.tar.zst` file while it runs. Keep it as safe as the instance. `loom import FILE` makes a new instance from one.
- `loom serve --backups DIR` writes one every day and keeps the newest seven.
- To move an instance to another machine, run `loom receive` there. It prints a move code. Then, in the app, open **Move** in the server popup (click the server's name at the bottom of the sidebar), and give the new place's address and the move code. Everything goes, encrypted, and your apps follow by themselves.
