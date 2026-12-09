# Accounts and devices

## Accounts and invites

An instance has accounts, and the owner decides who's in. (Only an instance on a server has other people. A desktop instance is just its owner, as above.)

The data is kept per person from the first day, so a second person never needs a migration. The screens for inviting and managing people come later, when other people start using loom. Until then, accounts are made from the command line.

- **Setup.** On first start the server prints a one-time setup link. Whoever opens it creates the owner account. Or an agent sets it up for its person: the setup code (or `loom link` on the server) gives a one-time link code, the agent's `add_server` hands it to the app, and the person's yes there makes them the owner, with their username and no password, and signs the app in. They set a password when they want one, to sign in somewhere with it; phones join by QR code without one ([Several servers in one app](architecture.md#several-servers-in-one-app)).
- **Roles.** Owner, admin and member. Owners and admins invite and manage people.
- **Invites.** An invite is a link (`https://<instance>/join/<code>`) that opens the app. It's good for one use or several, it expires, and it says which role it gives. The person picks a username and password, and they're in. Open sign-up stays off unless the owner turns it on.
- **Login.** Username and password, hashed with argon2id. Each login makes a device token (32 random bytes, kept on the server as a SHA-256 hash), so the password is used only to log in. Two-factor with TOTP comes later, and Calx already has the HMAC it needs.
- **Devices.** Each person sees their devices, and can rename them, revoke any of them, or sign out everywhere.
- **Forgotten passwords.** An owner or admin makes a reset link. The owner's own reset comes from the server's command line.
- **Deleting.** People delete their own account in the app, which removes their data (the App Store requires this). The owner can remove people.
- **Taking your data.** Each person can export their own conversations, agents and files, apart from moving the whole instance.
- **The people log.** Owners and admins see what happened to people, on the People page: who joined and with whose invite, invites made and taken back, role changes, removals, accounts deleted, reset links made and used, and accounts and passwords set from the server's command line. Each entry says who did it, by name, so it outlives the people in it.

What's private and what's shared:

| Private to each person | Shared across the instance |
|---|---|
| Conversations, memory, routines, their own agents, their own secrets (their Acta key, say) | Agents the owner or an admin shares, MCP servers the owner sets up for everyone, skills shared to the instance |

What the owner controls for each member:

- **Agents and keys.** Which ACP agents they can use, and whether those can use API keys the owner shares, on each program's page under Brains. Each change goes in the people log. Shared keys come with a token budget per day or month, counted from the usage the agents report, and loom stops a session that goes over. Members can always bring their own keys and logins.
- **MCP servers** the owner sets up for everyone, and which members get them.

A member's agents always run in that member's sandbox (below).

Secrets (passwords, MCP keys, tokens; [Secrets](agents-that-do-things.md#secrets)) are encrypted in the database with a key only the server holds. The key is `secret.key` in the data folder, made on the first start and readable only by the instance's user, never in the database. Each secret is sealed with XChaCha20-Poly1305 and a random nonce, bound to its person and name, and so are its username and note. So are the other things only the instance should read: an ACP program's settings, its API keys among them, bound to the program, and a routine's webhook secret, bound to the routine. Settings kept before sealing came are sealed on the next start. The key keeps the database's copies sealed, not the instance's own user out: an agent that isn't isolated, as the owner's are until they're marked Isolated, runs as that user, so it can read `secret.key` and the database, and with them every person's secrets. Mark Isolated an agent that reads what others wrote, such as mail or web pages ([Sandboxes](#sandboxes-where-members-agents-run)).

### Sandboxes: where members' agents run

Every ACP agent runs commands and reads and writes files. On a server, all of the instance's data belongs to the `loom` user: the database, everyone's files, the key that opens the secrets. A member's agent running as `loom` could read all of it, so it would in effect be the owner.

- **The owner's agents** run as `loom` on a server, or as the owner in the desktop app. They can do anything, unless the owner marks one Isolated.
- **A member's agents** always run in that member's sandbox: a container of their own (rootless Podman, or Docker). It has:
  - their own folder, and nothing else of the instance's;
  - limits on CPU, memory and disk;
  - the internet, but not the server's own local services, such as the instance itself or anything else listening on 127.0.0.1, nor any of the server's own addresses, the networks it's on (a home's, an office's, a cloud's, a tailnet's) or a cloud's metadata service.

  The member's ACP agents and their logins live in the sandbox, and they can install what they like there. Loom's own tools reach in through `loom mcp`, with only that member's rights. Their agents' browsers run on the server, outside the sandbox, and are kept from the same: each goes through a proxy of loom's that reaches the internet but none of the server's own addresses or networks, by the address a name leads to too.
- **Any agent can be isolated**, the owner's too. It's a setting of the agent's: an isolated agent of the owner's runs in a sandbox of the owner's, as a member's does, on the owner's own program settings, and its folder is in the sandbox's.
- **And held to a network.** An agent in a sandbox reaches everything, a list of hosts (`github.com`, or `*.npmjs.org` for every name under one), or nothing. Its sandbox is then one of its own with no network at all, and the only way out is loom's: loom's tools, and a proxy that lets out only the hosts on the list, and never the server itself or a network of its own. Its browser goes through the same proxy. A new list holds from its next connection.
- **An instance with members needs Podman or Docker** on its server. The install script sets it up. So does isolating an agent, and a network of its own. Where they can't be kept, as on a PC with no sandboxes, or on Windows, where a sandbox can't see the instance's folders at the same paths, loom refuses to isolate an agent rather than pretend.

How it's built ([protocol.md, "Sandboxes"](../protocol/protocol.md#sandboxes)): `loom serve --sandboxes podman` gives everyone but the owner a rootless Podman container, made from loom's own image, which has Node, git and `loom`: a release's own version's, so its `loom mcp` and `loom egress` are the instance's. A sandbox keeps running across a restart, so after an update one made from an older loom's image is removed once nothing runs in it, at the start as a rule, and the next agent makes it again from the new one, with the person's folder as it was. An image that isn't there yet is fetched first, while the sandboxes go on as they are, and where this version's can't be had, the newest release's does. In rootless Podman the image's user is the service's own (`--userns keep-id`), so it can read the folders it sees, which are the service's alone, and Podman's temporary files stay in the data folder, since its pause process outlives a restart of the service and its private /tmp. The person's folder and the instance's downloaded agent programs are mounted at the same paths as outside, so paths mean the same in both. Pasta gives it the internet and one port of the server's loopback, the gate, which passes only `loom mcp`'s two routes on to the instance. Pasta carries its connections out through the server's own sockets, so it would reach whatever the server reaches, its tailnet too; a fence keeps it to the internet (LOO-504, `server/fence.calx`): rules in its own network namespace make the private ranges, link-local, Tailscale's 100.64/10 and fd7a:115c:a1e0::/48 among them, and each of the server's own addresses unreachable, while its nameservers keep port 53. Podman makes the sandbox with `create`, gives it its namespaces with `init`, and loom puts the rules in from outside with `podman unshare nsenter` and the system's `ip` before it `start`s, so nothing in it ever runs unfenced, and nothing in it can take them out, since it has no `CAP_NET_ADMIN` over that namespace. The person's own secrets are their agent programs' settings, since the program's own settings are the owner's keys. The owner can share those too, with everyone or only some people, with a budget of tokens a day or a month for each person (`acp.share`), and keep a program itself to some people (`acp.members`). The budget is counted from the usage each turn's program reports, which ACP gives only once a turn ends, so the turn that crosses it finishes and the next waits. A person past it waits for the next day or month, or adds their own key. Every file the instance writes into the person's folder, or reads from a link their agent sends, goes through the sandbox, so a link the agent makes there can't lead the instance to its own files. An agent's folder, instructions and skills go in together as a tar stream through one exec, which tar in the sandbox takes apart. Stopping an agent program, as the instance does when it stops, ends it in the sandbox too, with what it started there, which carry a mark of that start's in their environment. `loom install` sets this up for the `loom` user: Podman, pasta and newuidmap, a range of subordinate ids, and lingering, so the service has a user session to run containers in. Without `--sandboxes`, only the owner's agents run, as in the Docker image.

- **`--sandboxes docker`** does the same with Docker, for a server that has it. Docker has no pasta, so its sandboxes sit on a network of loom's own, `loom`, and the gate listens at that network's gateway. They run as the instance's own user rather than root, with no capabilities. Docker has no step between making a container's namespace and starting it, so the fence goes in as soon as a sandbox runs, while it runs only `sleep`, from a short container of its own on the sandbox's network with only `CAP_NET_ADMIN`, and lets the gate's port at the gateway through.
- **Disk.** Each sandbox's own layer gets `--storage-opt size=10g` where the storage allows it, which takes overlay on XFS with project quotas and so isn't the case on most servers. The person's folder is a mount that no storage option covers, and so are their secluded agents' folders. So loom measures each in its sandbox before a run there, and a run doesn't start while together they hold more than 10 GB.
- **A network of its own** is kept by the container, not by the agent: an agent with a list, or with nothing, gets a sandbox of its own, `loom-<user>-<agent>`, made with `--network none`, which has only its own loopback. There `loom egress` listens on 127.0.0.1:3128 and carries each connection over its standard input and output, which `exec` joins to the instance. The instance's end passes a request for loom's tools on to the gate, and takes the rest as an HTTP proxy's: CONNECT to a host on the list, or a plain `http://` page there, checked again once its address is known. HTTP_PROXY and HTTPS_PROXY in the sandbox name it, so the programs that honour them reach the list, and the rest reach nothing. Both runtimes keep `--network none` the same way, so it holds with Podman and Docker alike.
- **A secluded agent** that's isolated gets a sandbox of its own too, `loom-<user>-<agent>`, which mounts only its own folder, `sandboxes/<user>.private/<agent>`, and `acp/` read-only, with its home in that folder ([Secluded agents](agents.md#secluded-agents)). Its network is made as any agent's is: the person's sandbox's, or none but its egress when it has a list.
- **A model's proxy on the server** (LOO-715). An agent program's settings may send it to a proxy on the server itself, such as CLIProxyAPI ([Usage pools](agents-that-do-things.md#usage-pools)), at its loopback or one of its own addresses, a tailnet's among them, which the fence keeps every sandbox from. So in a Podman sandbox that isn't closed to the network, pasta forwards that port from the sandbox's loopback to the server's, as it does the gate's, and each setting that ends in `_BASE_URL` and names the server (localhost, its name, a loopback address, or one of its own) names `127.0.0.1` at the same port in the sandbox. The proxy has to answer on the server's 127.0.0.1, then. Only the owner's settings are forwarded, those of the owner's own agents and of a program they share: a member's own could name any of the server's services. A sandbox records the ports it forwards in its label `loom.forwards`, and one that lacks a port an agent starting in it needs is made again, forwarding those it did and the new one. A turn whose program couldn't reach the proxy says so ([When a turn fails](agents-that-do-things.md#when-a-turn-fails)). Docker's sandboxes, and those closed to the network, forward none.

## Connecting devices

A device joins an instance in one of three ways:

- **A code from a device that's signed in**, the way in for every device after the first. **Add a device**, in the settings of any device signed in (desktop or phone), shows a QR code and a short code. A phone scans the QR code; a Mac or a PC pastes the code, or opens the `loom://add?…` link it's in. The code says where the instance is, so the new device's first screen asks for nothing else. The new device shows four digits, and the device that showed the code asks `Add "Elliot's MacBook"?` with the same four: the person taps Add, and the new device gets its own device token for the same account. A code that leaked does nothing without that yes. This works with any instance, and it's the only way into one that runs in a desktop app.
  - **The new device names who can say yes**: "Say yes in loom on Trygve's iPhone if it shows the same four digits", or "Open loom on Trygve's iPhone and say yes…" while none of them is connected. Those are the account's apps, the one that made the code first; a computer still picking its first brain asks too. A bar runs out over the five minutes, beside Cancel and "Sign in with a password". After that, it says no one said yes on Trygve's iPhone, and to make a new code there or sign in with a password.
  - **No check that waits for no one.** With no app signed in to say yes (the one that made the code was signed out since), the code is refused at once, and the password form opens at the code's address, saying so and that the server's owner can make a link code. A Windows PC is named as Windows names it, unless that's the name Windows made up (`DESKTOP-7QK3F2`), when it's "Trygve's PC".
- **Log in.** Type the instance's address (`loom.example.com` is `https://loom.example.com`), then a username and password. For an instance on a server, for the first device, or when every device is lost. A server no one has set up yet says so and asks for its setup code; an address with nothing there, or with something that isn't loom, says "Can't reach loom.example.com" or "There's no loom server at loom.example.com", with what to check.
- **An invite link**, for someone who doesn't have an account yet, on an instance on a server.

The code works once, for ten minutes, and the yes has five more. The QR code holds the instance's id and public key, the address to reach it at, and the code; the code to paste holds the code and the address. The core makes both, and the apps draw the QR code. The phone scans it with Apple's own camera code reader (VisionKit). The exact steps are in [protocol.md, "Adding a device"](../protocol/protocol.md#adding-a-device).

**The devices signed in** are listed in the same place, each with its name, its kind, and whether it's connected or when it last was, and **Remove** signs one out for good. An account a link code made ([Several servers in one app](architecture.md#several-servers-in-one-app)) has no password, and **Set a password** is there until it has one, for signing in where no device can show a code.

**A server only on a tailnet**, at a `….ts.net` name or a 100.x address, that a device isn't on: the app says "This server is only reachable on Tailscale, and this device isn't on it" rather than that the connection failed.

**Each instance has a key pair**, made when it's created, and that key is its identity. The apps check it on every connection, on top of TLS. That's what lets an instance move to a new address without the apps trusting a stranger.

**Reaching an instance in a desktop app:**

- **On the same Wi-Fi**, directly. If the PC's address changes, the phone finds it again with mDNS.
- **Away from home**, through Tailscale, which people set up themselves. Loom passes no traffic through a server of its own (the only relay it has is the [opt-in one for push](notifications.md#the-push-relay)). A home PC sits behind the router, so a phone on mobile data can't reach it on its own. Tailscale puts the PC and the phone on one private network. Loom sees the PC's Tailscale address (a `100.x` address, or a `….ts.net` name) and puts it in the QR code beside the Wi-Fi one, so the phone tries Wi-Fi first and Tailscale next. Any other VPN works the same way.
- **Encrypted end to end** either way, with a Noise handshake against the key from the QR code. Tailscale encrypts too, but loom doesn't count on it, and on Wi-Fi nothing else does.
- **Only once phones are on.** The instance in the app listens on 127.0.0.1 alone until the person turns phones on. Then a bridge listens on the network too, on a port it keeps, and takes nothing but the encrypted socket, which carries the phone's HTTP requests as well as its session ([protocol.md: Over Noise](../protocol/protocol.md#over-noise)).

## Machines and devices

An agent can work on two kinds of machine: the one its instance runs on, and the devices you talk to it from. Both sit behind permissions, and your devices are off until you turn them on.

### The instance's own machine

- **The owner's agents** run commands and use files there: as the `loom` user on a server, or as you in the desktop app. Members, and isolated agents, can only do so inside a [sandbox](#sandboxes-where-members-agents-run).
- **What an agent may do without asking** is set by its permission mode (`ask`, `auto`, or a list). The risky actions always ask.
- **No root by default.** On a server, `loom` isn't an administrator. The owner can give it more, such as `sudo` for chosen commands or the Docker group, and the settings say plainly what each one gives away. `loom serve` refuses to run as root, or as an elevated Administrator on Windows, since every agent would get those rights too, and says how to run it otherwise. `--allow-root` serves anyway. `loom status` says which user it runs as.

### Your devices

Your PC and phone can be tools too, even when the instance runs somewhere else. You chat from your PC while the instance is on the VPS, and ask "what's taking up space on my C: drive?" or "take a screenshot of what I'm looking at".

- **Agents know where you're writing from.** Each message says which device it came from: its name, its kind (Windows PC, Mac, iPhone), its time zone, and whether you're using it right now. Agents get this as a mid-conversation system message when it changes. You can turn it off.
- **Device tools are opt-in.** Each device offers its tools to the instance over the same WebSocket. Every tool is off until you turn it on for that device. It can be off, ask each time, or allowed. Running commands starts at "ask each time", and the switch to "allowed" says what that means. An agent that needs a tool that's off shows a card in the chat that turns it on, from that device ([Access on a card](agents-that-do-things.md#access-on-a-card)).
- **A hacked instance can't fake your yes.** Each device has its own key. When you approve a device tool, the device you approve it on signs the approval, and the device doing the work checks that signature before it acts. So you can approve a command on your PC from your phone, but the instance can't approve it for you. For now a device trusts only its own key, so a tool that asks is approved on the device itself. Approving on the phone for the PC comes with linking devices, which exchanges their keys directly, never through the instance.
- **Each device does only what it was asked.** It runs exactly the request it showed you, shows what it did, and every device action goes in the activity log.
- **Your devices are yours alone.** A member's agents can reach only that member's own devices.
- **Reachable while the app runs.** A desktop app in the tray is always reachable. The iPhone app is reachable only while it's open, since iOS stops apps in the background. The agent can send a push asking you to open it.

| Device | What it can offer |
|---|---|
| Windows PC, Mac, Linux PC | Running commands, files in the folders you pick, screenshots, the clipboard, opening a file or a link, notifications, and the mouse and keys ([below](#the-mouse-and-keys)) |
| iPhone | Location, a photo or file you pick, the camera, the clipboard, opening a link. Later: the calendar, reminders, contacts, Health, running a Shortcut |

Commands and files run in the core (std.process and std.fs). Screenshots (`xcap`) and the clipboard (GPUI's own, and `wl-copy` and `wl-paste` for an agent's write and read on Linux with Wayland, where GPUI reaches the clipboard only while a window of loom's has the pointer or the keys) on desktop come from the GPUI app: the core checks the call as for any tool, then asks the app. Location, the camera and photos on iPhone come from Apple's frameworks in the Swift app. The core asks the app for them and passes the answers back.

In a desktop instance, the instance's machine and your PC are the same machine, so device tools are for your other devices: the phone, and other computers.

### The mouse and keys

An agent can use your PC as you do, from pictures of its screen, the mouse and the keys, for an app with no other way in (LOO-858, [protocol.md](../protocol/protocol.md#using-the-pcs-mouse-and-keys)). It's beside its own [computer](computers.md), not in its place: that one is the agent's, and this one is yours.

- **Use the mouse and keys**, on This PC, is Off, Ask or Allow, as the other tools are, and off until you turn it on. Allow says under it, in red, "Agents can use this PC without asking". It's there only where the app can drive them: Windows, a Mac, X11, and Hyprland on Wayland. Other Wayland desktops don't give an app the windows or a way in yet.
- **One yes for the task, not each click.** The agent asks for one app, "Use the mouse and keys in Excel on Desk PC", or for all of the PC, saying why. The card is held to allow, as other risky asks are, and says "Until Juniper's done, or you press Stop". It's signed on the PC, as every yes for a device is, so a hacked server can't give them out, and on the phone the card says to allow it on the PC.
- **Only that app's windows.** With one app, a click on another app's window, the taskbar or the desktop, or a key while another app has the focus, isn't sent, and the agent is told to ask again for all of the PC. A dialog the app opens, such as Save As, is the app's.
- **The ring.** While an agent has them, a ring in its colour is round the app's window it's using, or round the whole screen when it has all of the PC, with a label inside its top edge: the agent's name and Stop. On Windows it's left out of every picture of the screen, the agent's too.
- **Your own click or key pauses it** on Windows and a Mac, which tell yours from loom's: the ring and label go grey, "Juniper waits", with Resume and Stop, and the agent's actions wait for Resume. X11 and Wayland can't tell them apart, so there only Stop takes over.
- **Every device shows it.** The chat's header has "Using Desk PC" with Stop on the desktop, and a bar with the same on the iPhone.
- **How long.** Until the agent's turn ends, it gives them back, you press Stop, you turn the tool off, or 10 minutes pass with nothing done. One agent at a time.
- **On a Mac**, loom needs Accessibility and Screen Recording, in System Settings → Privacy & Security, which macOS asks for the first time.
- **What the agent sees** is the main screen, made smaller to fit 1280 × 800. Other screens aren't its.

### Your hosts

Servers you own, such as a VPS or a box at home, are devices too, so an agent reaches them through loom instead of finding your `~/.ssh/config` and running ssh as root by itself.

- **Kept with the computer that reaches them.** The keys are on your PC, so a host belongs to that PC's app: an SSH alias from `~/.ssh/config`, a Tailscale machine's name, or `user@name`. The app offers the ones it finds in the ssh config and on the tailnet (`tailscale status --json`), and you add one with a click or by typing it.
- **Like This PC.** Each host is off, ask each time (the start) or allowed, set on that PC. Agents see it in `list_devices` as a host beside the PC that reaches it, and run commands there with `use_device`, which asks you first in the chat as This PC does. The PC signs your yes and checks it before it runs the command, so the instance can't say yes for you.
- **Run on your PC.** The core runs `ssh` there (std.process), with `BatchMode` so it never waits for a password or a new host key nobody could answer, and the command after `--`. A host's name and target are only letters, digits and `.-_@:`, never starting with `-`, so neither is taken for one of ssh's options. The app only draws the Hosts page beside This PC in the server's settings.
- **Commands, and installing loom.** A host runs commands, which is what an agent needs to set a server up. Files and the rest go through commands. Beside them, it takes one plan the person signs to install loom there and sign the app in, which always asks, even on a host whose commands are allowed ([Several servers in one app](architecture.md#several-servers-in-one-app)).

## Security

- **What a model reads is data, not orders.** Web pages, mail and tool results can carry instructions meant to trick an agent. Nothing in them can approve a risky action or change a permission. Only a person can, in the app.
- **Secrets stay out of prompts.** Loom never puts a secret in a prompt or a transcript, only its name, and what a command or a call that used one prints comes back with every value hidden ([Secrets](agents-that-do-things.md#secrets)), as does every answer loom's tools give an agent, as a last guard. The keys an ACP agent needs (its API key, its MCP servers' keys) go to that agent's process alone, and only for its own person. The agent's own shell could still read its own environment, which is one more reason a member's agents run in a sandbox that holds only that member's keys.
- **An activity log** of everything agents do: each tool call, what it changed, and the approval that allowed it. People see their own, and the owner sees the whole instance's.
- **Logins** are rate-limited by address and by account, and a revoked device token stops working at once.
- **Plugins** run sandboxed (panels) or as their own processes (tools), with only the permissions they were given.
- **Sandboxes and computers reach the internet, not the server's networks.** Members' agents and their computers reach none of the server's own addresses, its loopback but the gate, a cloud's metadata, or the networks the server is on, its home's, office's, cloud's or tailnet's ([Sandboxes](#sandboxes-where-members-agents-run)). It's kept by the container's network namespace, which nothing in the container can change, and tested from inside one, with Podman and Docker, in CI.
- **Reporting a reply.** Any reply can be reported, as the App Store asks. The report goes to the instance's owner.
