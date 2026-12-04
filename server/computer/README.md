# Agent computers' images and logos

Each system an agent's computer can have (`server/systems.calx`) is built from its Containerfile here: `Containerfile` for Debian, `ubuntu.Containerfile` and `fedora.Containerfile`. The instance builds one from it where loom's image can't be fetched (`server/computer.calx`).

Each release from 0.7.0 builds them for x86-64 and arm64 and pushes them to `ghcr.io/aaen-studios/loom-computer`, as `<version>` for Debian and `<version>-ubuntu` and `<version>-fedora` (the `computer` and `computer-image` jobs in `.github/workflows/release.yml`).

`tests/setup/computer.calx` makes a computer from each, on Podman and on Docker, with the options loom makes every computer with, and drives it: Firefox on a heavy page, a video, a PDF and a login form, failing on any crash, Chromium installed with sudo on Debian, LibreOffice, the terminal and the file manager. CI runs it on each pull request that changes the images, the computer's options or the fence, and every night with each image built fresh, so a distro's Firefox update that breaks it fails there first.

## Firefox's sandbox needs SYS_CHROOT (LOO-577)

Firefox's own sandbox, and Chromium's, puts each child process (each tab's, the media decoders', the network's) in a user namespace of its own and chroots it into an empty folder there. Podman's and Docker's seccomp profiles let `chroot` through only to a container that has `CAP_SYS_CHROOT`, so with `--cap-drop ALL` and without it, every child died (`Sandbox: chroot: EPERM`, then `exited on signal 11`) and every tab showed "Gah. Your tab just crashed.". So `computer.CAPS` adds `SYS_CHROOT` back. Don't take it out: the `computer, Firefox and apps` job in CI fails without it, on every system.

- It gives the container's root nothing outside the container: a chroot is to its own files. Docker gives it to every container by default.
- Where Firefox can make a user namespace but still can't chroot in it, the start (`computer.START`) tells Firefox it can't make one (`MOZ_ASSUME_USER_NS=0`), in the desktop's environment and `/etc/profile.d/loom-browser.sh`, and Firefox keeps the rest of its sandbox, its seccomp filter. On Docker, whose seccomp profile won't let it make one, Firefox sees that itself.
- A computer's options are kept from when it was made, so each is labelled with them (`loom.computer.options`, `computer.options_tag`), and one made with others is made again from its image when it next wakes, its home kept.
- The crash watch (`Worker.watch_crashes`) counts Firefox's and Chromium's crash reports and the lines Firefox writes as a process of its dies, tells the agent in its next call, the server's log and the person's activity, and where Firefox's sandbox was refused something or Firefox crashed again, turns its user namespaces off for good in that computer (`/etc/loom/browser-sandbox-fallback`) and starts Firefox again.

## Logos

Each system's logo goes to the apps as its `icon_svg`, one colour, drawn in `currentColor`. Only `role`, `title` and the colour changed from the source.

| File | Source | Licence |
|---|---|---|
| `debian.svg`, `ubuntu.svg`, `fedora.svg` | [Simple Icons](https://simpleicons.org) 16.38.1 | CC0 1.0 |

The names and marks are their owners' trademarks.
