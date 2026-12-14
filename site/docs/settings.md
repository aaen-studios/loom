# Settings

Click the sliders beside the server to open **Main settings**. Next time, Settings opens on the page you left. The common pages stay on the left. In a narrow window, use **Settings** to go back to the page list. On wide windows, the button next to Close moves Settings beside the chat.

Search for a setting or choose **All settings** to see the other pages:

- **You**: About you, Appearance, Chat, Notifications and sounds, and Voice.
- **Agents**: Defaults, Brains, Skills, Spools, Chat apps, Secrets and Plugins.
- **Work**: Routines and Tasks.

Some things are on the page they belong with:

- **About you** has the notes agents propose, each with **Keep** and **Drop**, and **Import**.
- **Appearance** has your emoji and how emoji show ([Emoji](#emoji)).
- **Defaults** has the rules every agent follows, and What if ([Permissions](permissions.md)).
- **Skills** has the skills and fixes agents propose at the top of its list, marked Proposed, and beside its title the tabs **Skills** and **Apps**, which has your [apps](chat.md#apps).
- **Spools**, under **Installed**, has your MCP servers, and **Add by hand…** adds one Spools doesn't have ([MCP servers and secrets](agents.md#mcp-servers-and-secrets)).

While something agents propose waits for you, Skills and About you show how many beside their names.

Click outside the popup, or press Esc, to close it. Drag its bottom-right corner to make it bigger or smaller, and it opens at that size next time.

Brains, Skills, Spools' Installed, Chat apps and Routines list theirs down the left, with the one you pick beside them. What you change in one stays, with a dot on its row, until you **Save** or **Cancel**, even if you pick another or close Settings. A new name in an MCP server's or a skill's form renames it.

The search at the top finds a page by its name or by what's on it: "dark" finds Appearance, and "steer", "group chats" or "bugs" finds Defaults. The names of pages that moved find where they went: "rules" finds Defaults, "emoji" Appearance, "import" About you, "proposals" Skills and About you, and "mcp" Spools.

Choose **Add your phone** in Devices to [pair a device](phones.md). The yarn ball at the top left also has **Add a device**, People, Move and Add a server.

For the server's owner or an admin, its **This server** page has **Storage**: how much of the server's disk is free, and **Free up space**, which first lists what it would remove, old loom images on the server and old app updates on this computer, each with its size, then **Cancel** and **Remove**. Loom also removes these itself after an update, and once a day.

This server also has **Usage counts**: whether your server sends loom.rip a few anonymous counts a day, which only its owner can change, and **See exactly what's sent**, the last report byte for byte and the next one ([What loom counts](counts.md)).

## This device's settings

Main settings, Appearance (except your emoji), Chat, Notifications and sounds, and Voice's Shortcuts and Hold to talk belong to this device. They're kept in `prefs.json` in the app's data folder.

Everything else in Settings is kept on the instance, so every device you sign in on has it.

## Appearance

- **Theme**: choose System, Light or Dark. The icon and name are one button. The window and its icon change together on Windows and macOS. Linux launchers use the installed icon.
- **Interface size**: 80% to 150%, the same as in Main settings.
- **Chat text**: 12 to 24 px, the same as in Main settings.
- **Fonts**: the words in loom's own font, Geist, or the system's, and code in Geist Mono or the system's monospace font.

### Emoji

**Your emoji** are pictures you add to use as emoji, up to 200. **Add** takes a PNG or a JPEG of up to 256 KB. It's made 128 × 128 on the instance and named after its file. Click a name to change it: 2 to 32 letters a to z, digits and `_`. Point at one and click × to delete it, and **Undo** brings it back. Moving GIFs, WebP and animated PNGs can't be added yet.

The rest belong to this device:

- **Play animated emoji**: Always, or On hover. Neither plays while the system's reduce motion is on.
- **Skin tone**: the tone emoji that have one come in, from six hands.
- **Turn :) into 🙂**: an emoticon followed by a space becomes its emoji. Off by default.
- **Show the emoji button in the composer**. On by default.

## Chat

Under **Messages**:

- **Chat width**: Normal, Comfortable or Full width, how wide the chat's column grows. Normal is the default.
- **Agent replies**: **Plain**, as text in the column, or **Bubbles**, where an agent's answer sits in a grey bubble. Plain is the default on desktop.
- **Vibrant bubbles**: your messages sit in the agent's own colour, light in the light theme and deep in the dark, rather than a touch of it. Off by default.
- **Tool calls**: how much of an agent's work a reply shows. **Hidden** shows none, not even one that failed: the agent tells you itself when a failure matters. **Folded** puts each run of calls on one line, which opens to show each. **Every call** shows each on its own line. Hidden is the default.
- **Thoughts**: whether a reply shows an agent's thinking. **Hidden** shows none, **Folded** puts each under Thought, to open, and **Open** shows each open. Hidden is the default.
- **Show context**: the ring in the chat's header that fills with the agent session's context, its card, and the lines across the chat where a session was compacted or started fresh. Off by default ([How full the chat is](chat.md#how-full-the-chat-is)).

However much of its work a reply shows, a finished turn reads as one answer: the agent's last words, with what it said and did on the way folded under one line, such as "3 steps", that opens with a click. While it works, one quiet line says what it's doing. A turn you stopped, or one that failed, keeps everything it had in view.

Under **Composer**:

- **Send with Ctrl+Enter**: Enter makes a new line, and Ctrl+Enter sends. Off by default, so Enter sends and Shift+Enter makes a new line.

**Shortcuts** lists the keys for this computer. Ctrl+/ (⌘/ on a Mac) opens the searchable list.

Also under **Messages**:

- **Search in the sidebar**: a search box over the agents that finds words in every chat. Off by default; Ctrl+Shift+F (⌘⇧F on a Mac) opens it either way.

## Main settings

- **Interface size** scales the whole window's contents from 80% to 150%, in steps of 5%.
- **Chat text** changes both sides of the conversation from 12 to 24 px, before interface scaling. The default is 16 px.
- **Theme** follows the system or stays light or dark.

Under **This computer**:

- **Start at login**: loom starts when you log in, in the tray.
- **Keep running when closed**: closing the window keeps loom in the tray, so routines and replies go on. On by default. Turn it off and closing the window quits loom. On Linux the tray needs a bar that shows tray icons, as Omarchy's, KDE's and waybar do, and without one closing the window quits loom.
- **Stay awake while agents work**: the computer doesn't sleep while one is working.

Under **Updates**:

- **Check for updates** looks for a new version now. Loom also checks every few hours.
- **Automatic updates** installs new versions while loom is in the tray and no agent is working. If a version failed to start, the update icon offers it with the reason, but loom waits for a newer version before trying again automatically.

**What's new** opens the release notes. **About loom** has the credits for [Twemoji](https://github.com/jdecked/twemoji), © Twitter, Jason Sofonia and Justine De Caires, under [CC-BY 4.0](https://creativecommons.org/licenses/by/4.0/).

## Notifications and sounds

Under **Notifications**:

- **Notifications**: loom tells you when an agent says something you haven't seen: while loom isn't in front of you, or another chat is open. Once you read it, on any device, the notification goes.
- **Show what was said**: a notification shows the message. Turn it off and it says only who it's from.
Under **Sounds**:

- **Sounds**: loom, System (the system's notification sound) or Off.
- **Volume**.
- **Views can play sound**: a view an agent made plays its sounds once you press in it ([Cards in replies](chat.md#cards-in-replies)). On.
- A row for each sound, with a play button to hear it and a switch:
  - **Reply arrived**: an agent's reply is done. On.
  - **Waiting on you**: an agent asks first, or needs you in its browser. On.
  - **Another agent answered**: a reply in a group chat, with the same sound as Reply arrived. On.
  - **Routine posted**: a routine posted in its chat. Off.
  - **Routine failed**: a routine failed, or turned itself off. On.
  - **Message sent**. Off.
  - **Dictation on and off**: as dictation from the composer's mic starts and stops ([Voice](#voice)). On.
- **Silent while the chat is in front**: no sound for the chat you're looking at. On.
- **Quiet hours**: from and to, 22:00 to 07:30 to start with, and their switch. In quiet hours only your own Message sent and dictation sound. Off.

On Windows, loom's sounds stay silent while Focus Assist or Do Not Disturb is on. On a Mac and an iPhone, Focus silences them as it does any app's. To quiet one agent everywhere, its ⋯ menu has **Mute sounds**; a muted agent has a bell with a line through it in the sidebar, and its notifications still come.

## Voice

The composer's mic is loom's own dictation: click it and your words come into the message box as you say them, and click it again to stop. Replies can be read aloud too. Both use a service you have a key for, and **Dictation** and **Speech**, beside the page's title, each list theirs as tiles. The one in use is outlined, with a check and **In use**. A service's tile says the model it uses, its newest to start with, and on the one in use that's a menu of its models, each with a line on how it differs. **Use** picks another, and **Add key** asks for its key, masked, with an eye to show it; **Change key** replaces it. A key is kept with your secrets on the instance, sealed, so it works on every device of yours. With no service set up, the mic opens this page.

Under **Dictation**:

- **ElevenLabs** (Scribe v3 Live, or Scribe v2 Realtime), **Deepgram** (Nova-3, Flux English or Flux multilingual) and **OpenAI** (gpt-live-transcribe or gpt-realtime-whisper) write the words as you say them; OpenAI's gpt-transcribe writes them once you stop, as **Groq** does (Whisper large v3 turbo, or Whisper large v3).
- On your computer, with no key: **Parakeet Ultra** and **Parakeet v3** (25 languages), **Whisper large v3 turbo** (99 languages) and **Parakeet v2** (English), each downloaded once.
- **Language**: Detect, or one of twenty.
- **Shortcut**: Ctrl+Shift+Space starts and stops dictation, or Off. Off to start with, as the key is live mode's; picking it here sets Live's Shortcut to Off.
- **Hold to talk**: the mic records while you hold it, and stops when you let go. Off.

Under **Speech**:

- **ElevenLabs** (v4 Turbo, v4, v3 or Multilingual v2, with your own voices and the library's), **Fish Audio** (Drama 3, S2.1 Pro or S2 Pro, the voice library), **OpenAI** (gpt-realtime-2.1-mini, 10 voices) and **Deepgram** (Flux with 36 English voices, or Aura-2 with 41).
- On your computer, with no key: **Kokoro v1.1** (Chinese, and 3 English voices), **Supertonic 3** (31 languages, 10 voices), **Pocket TTS** (English, 2 voices) and **Kokoro v1.0** (English and Chinese).
- **Voice**: one of the service's voices, and its play button to hear it.
- **Speed**: 0.8× to 1.2×. 1× to start with.
- **Read replies aloud**: Never, Only in live, or Always, which reads a reply aloud as it comes in the chat in front of you. Never to start with.

Under **Live**, for live mode, which the black button at the end of the message box starts in an agent's chat while the box is empty, when it shows a wave in place of its arrow: you talk with the agent, and the talk is left in the chat as messages when you press **End**.

- **Shortcut**: Ctrl+Shift+Space starts and ends live mode, or Off. Ctrl+Shift+Space to start with; picking it here sets Dictation's Shortcut to Off.
- **Talk over a reply to stop it**: speaking while the agent speaks stops its reply and starts your turn. On.
- **Send when I stop talking**: after 0.5 s, 0.8 s or 1.2 s of quiet, what you said goes to the agent. 0.8 s to start with.
- **Show what's said**: the words show as they're said. On.

An agent can set these up for you: its card in the reply has the same tile and rows, and asks for a key there when the service needs one it doesn't have. Agents never see a key.

## Chat apps

Chat apps lets you ask your agents from Discord, through a bot of your own, and they answer there as themselves. Until it's connected, the page has four steps:

1. **Make a bot**: **Open Discord** opens Discord's developer portal. Make an application, give it a bot, and turn on its Message Content Intent.
2. **Its token**: paste the bot's token and press **Connect**. It's kept with your secrets on the instance, sealed.
3. **Add it to a server**: **Invite** adds the bot to a server of yours.
4. **Link your account**: send the bot the words shown, such as `link 482177`, in a direct message. That Discord account is then yours. The code lasts 10 minutes.

**Copy prompt** copies a prompt for one of your agents to walk you through it.

Once it's connected, the page lists the channels your agents answer in, and **Direct messages** once you've added them. **Add** lists your servers' channels that aren't there yet. Pick one to set:

- **Agents**: the agents that answer there, each reached by its name, such as `@Minecraft`. **@loom goes to** is the one `@loom` reaches, or **Whoever fits**.
- **Who can ask**: you, once your account is linked, and the people you add by their Discord name or id. A name no one in the server has is dropped, and the page says so. **Everyone else** either **Reads along**, where their messages are read as the thread's context, or is **Ignored**.
- **Others' asks**: **Tokens a day**, how much other people's asks may use there in a day, from No limit to None, with what they've used today.

The **Discord** row at the top of the list has the steps again, with **Unlink** and **Disconnect**.

In an agent's chat, what you ask from Discord is your message, with "in #mc-admins" under it, and the reply sent back says "Sent to #mc-admins". Someone else's ask is one line: who asked, what, and how it stands (Working, Waiting on you, Answered, Failed or Over today's limit). Click it to open the thread it went in, where their messages sit on the left with their initial, their name and "on Discord".

On Discord, start your ask with "start a job" and it becomes a task: the agent reads what was said there before it, posts "Started a job" in the thread, and its steps and answer follow there. A started job, a question that waits for you in loom, and a job's answer have **Open in loom**, which opens that chat in the desktop app. An agent can also post in a channel it answers in, such as a routine's report.

## Routines

A routine sends an agent a prompt on a schedule, when something posts to its webhook, or when something happens on an Acta board or a T3 thread. The page shows the week over your routines: days across, hours down, each routine a small block in its agent's colour at its times, and one that runs every few hours as thin ticks. Today stands out, and the arrows go to other weeks. Click a block, or a routine, to open it.

Your [live views](chat.md#live-views) are listed over the routines, under **Live views**, each with whose it is and until when, or why it paused or when it ended. Open one for **Show in chat**, **Renew**, **Pause** or **Resume** and **Stop**, how often it updates, when it ends, how many updates it has made and when the next is, and the script or prompt it runs. On the iPhone, swipe one for **Renew** and **Stop**.

On a routine's page, **Repeat** sets when it runs:

- **Every few hours**: "Every 2 hours, from 08:00 to 20:00", on the days you pick. A routine an agent set every 30 minutes shows minutes here.
- **On days**: the days, M T W T F S S, and its times, one or more. **+ Time** adds one; × takes one off. "Weekdays" or "Every day" shows beside the days when that's what's picked.
- **Webhook**: only when something posts to its webhook. Its address and secret show under **Options** once it's saved. A routine on a schedule can have one too, with **Webhook too**.
- **On an event**: when something happens on your Acta or T3, which shows once you have an Acta board or a T3 server connected ([MCP servers and secrets](agents.md#mcp-servers-and-secrets)). **On** picks Acta or T3 when you have both, and **Server** which one when you have several. For Acta, pick the **Board**, then the **Event**: **Moves to** a **Status** (Todo, In progress, Review, Done or Canceled), **New card**, or **Comment**. For T3, type the **Thread**'s id; the routine runs when its run finishes. The list says it in words: "When a LOO card moves to Done". What happened comes after the routine's prompt.

Times are in your time zone, summer time included. Under them, **Next** says when it runs the next three times.

Under the prompt, **Gate** is a command that runs first, with the seconds it may take: when it prints something, the agent wakes with that after the prompt, and when it prints nothing, the run ends quiet without waking the agent. **Model** and **Effort** pick what its runs use, from what its agent's program offers, the agent's own marked default. Under its name, what it costs, from the last 7 days: "1.4M tokens a run · 5.4M a day · mostly quiet", in orange when it spends a lot for nothing, as its row in the list says too.

Its **History** has a strip of its last 30 runs, each coloured by how it ended: green posted, grey quiet, red failed, orange skipped. Under it is every run: when, how it ended, the first line of what it posted or why it failed or was skipped, and how long it took. Click a run, or its mark, to see what the agent posted and answered, or why it failed and what to do about it.
