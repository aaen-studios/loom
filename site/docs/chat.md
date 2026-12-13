# In the chat

Each agent has one chat that never ends. Choose an agent in the sidebar to talk to it, and on the desktop start typing: the message box has the keys as a chat opens, and when you come back to the window. Click its name above the chat for Edit agent, Brain, Memories, Routines, Open browser and Pinned messages. Right-click the agent in the sidebar to pin it, move it or mute it. Choose **More** there to hide or delete it, make it secluded or ask on the side. Its activity, its memory, the program the chat runs on and **Start fresh** are on its edit page ([Making an agent](agents.md#making-an-agent)). Start fresh and Delete agent can't be undone, so each asks for a second click.

## The sidebar

On desktop, pick an agent on the rail at the left. Click the rail's right edge, or press Ctrl+B (⌘B on a Mac), to open the full sidebar. Drag its edge to make it wider or narrower; drag it on past its narrowest, or press Ctrl+B again, to collapse it. In a narrow window it floats over the chat until you choose a conversation, click outside or press Esc. The magnifier at its top opens the quick switcher, as Ctrl+K (⌘K) does, and settings, **+** and your server are at its foot. The name over the chat opens the agent's menu. To change the model, effort or permissions, use the controls above the message box.

The sidebar lists, from the top:

- **Pinned agents**, as tiles. **Pin to top** is in the agent's menu.
- **Waiting on you**, while an agent waits on a question or a permission, with what it asks under its name. It goes back to its place once you've answered. A pinned agent keeps its tile instead.
- **Your agents and group chats** ([Group chats](#group-chats)) in one list, in your order. Under an agent's name is what it's on while it works, or else the newest message in its chat. Drag one to put it somewhere else: a line shows where it will go. Tiles drag among the tiles.
- **Folders** you make, in the list: **New folder** in the **+ New** menu, or **Move to folder** in an agent's menu. Click a folder's name to open or shut it, and right-click it to rename or delete it. Drag an agent or a group chat onto a folder's name to put it in, or out of the folder to take it out. Deleting a folder keeps what was in it.
- **New**, the + at the foot of the sidebar or the rail: a new group chat, agent or folder. Right-clicking the empty space or a folder's name opens the same.
- **Hidden**, at the bottom and shut until you open it: agents you hid with **Hide** in their menu. **Show** brings one back.

Your order, folders and hidden agents are kept on the server, so every device shows the same. On the iPhone, long-press an agent or a group chat and drag it to move it, or let go for Move to folder and Hide; long-press a folder's name to rename or delete it.

When one agent messages another, they talk in a thread of their own, never in your chat with either. While the agent it went to is open, the thread is a row under it, "From Biscuit", which opens it in the chat's place, and the arrow at its top takes you back to your chat. On the iPhone, the chat's **•••** menu lists these threads. The thread is only read: where you'd write, **Continue in your own chat** opens your chat with the agent, ready to write.

A conversation an agent makes for itself, to keep a long job apart, is a thread under it too, named by its title, and never takes your chat's place. You can write in it, and the agent's row brings your chat back.

## Back to the newest

When you scroll up in a chat, a round button with a down arrow shows at the bottom of the chat, over the message box. Click it to go down to the newest message. If messages came while you were up there, its corner says how many.

A chat you open with replies you haven't seen has a line over the first of them, "3 new". It stays until you leave the chat.

On the desktop, a chat opens on its newest 200 messages. Scroll near the top and it loads the 200 before, with "Loading older messages…" over the chat while they come, up to the newest 2,000. Search and Ctrl+F find anything older.

## How full the chat is

The chat never ends, but the agent program's session under it does. None of this shows until you turn on **Show context** in Settings → Chat. Then the ring in the chat's header, right after the model, fills with the session's context, orange from 70% and red from 90%. Under the pointer it shows a card: **Context** with its tokens of the window ("82k of 200k"), a bar, what the chat costs, your last turn's tokens and the last 24 hours' of every turn in it (**Last turn** 410k, **Last 24 hours** 6.2M), and when the program last compacted the session ("Compacted 2 h ago"). **Compact now** has the program compact the session, where it can when asked, as Claude's can, and **Start a fresh session** sends your next message to a fresh one. Under them is your plan, where the program reports it, as Claude does and Codex doesn't: its icon and name, such as "Claude Max", and how much of the session and of the week is used, each a small ring with when it resets ("42% · 15:30", "78% · Mon"), orange from 75% and red from 90%. The program's page under **Brains** in Settings shows them too, as bars, with Show context on or off. A click on the ring keeps the card open until you click outside it, press Esc or click the ring again. In a group chat the ring and the card are for the agent that answered last, "Ledger's context".

Once the session is 80% full, your next message goes to a fresh session, which is given the newest of the chat and can search the rest, so nothing is lost. A long chat, 100,000 tokens or more, moves to a fresh session sooner, when it costs least: on your first message an hour or more after the last, once the program's prompt cache has gone. The agent wrote a summary of the chat for it while you were away, which the fresh session is given with the newest of the chat, so it carries on where you left off. Your message doesn't wait for the summary, and nothing shows in the chat. With Show context on, a quiet line across the chat says where that happened, "A fresh session starts here", or where the program compacted its context, "Context compacted · 182k → 16k". In a group chat the line names the agent whose session it was: "Ledger's fresh session starts here", "Ledger's context compacted · 120k → 76k".

On the iPhone the ring is in the chat's header too, and a tap opens its card as a sheet, with the same Compact now and Start a fresh session. The iPhone doesn't show the lines across the chat yet.

## Branching

To try another way from some point without losing the chat, point at a message and choose **Branch from here** from **⋯**, or right-click it and choose it. A branch is a chat of its own with the same agent, named after the message's first words, which goes on from that message: the agent is given the chat up to it, and nothing after. Your chat goes on as it was. Each branch is a line under the message it goes on from; click it to open the branch in the chat's place, under a strip with the way back.

## Group chats

A group chat is a chat with several of your agents in it, where loom picks which one answers each message. To make one, choose **+ New** at the end of the sidebar's list, then **New group chat**, name it, pick two or more agents, and a colour if you want one. On the iPhone, **+ New** is at the end of the agent list too.

You just write. The agent your message is for answers it, or the one that answered last while you stay on the same subject. A message for all of them, such as "Report status", "anything broken?" or "what did you do today?", goes to every agent in the group chat, and they answer at the same time, each with its own reply. A line over each answer says who answered and why, "→ Ledger · money question", in that agent's shape and colour. To pick yourself, mention agents: "@Hermes any new mail?" goes to Hermes, and the line says "you asked". @everyone goes to all of them.

If the wrong agent answered, click the line and pick another. Your message goes to that one, and loom keeps it as an example: the next message like it goes to the agent you picked. An agent can also hand a message to another member when it's that one's to answer, "→ Hermes · handed off by Ledger".

Each answer is the agent's own, with its memory, tools and permissions. It sees what was said in the group chat since it last answered, by whom. Your chat with each agent stays as it was: nothing from a group chat goes into it, and a message pinned in a group chat is pinned there only.

Click the group chat's name over the chat to change its name, members, colour, and who answers when loom can't tell, the agent you pick or the one that answered last. Its **Corrections** are the examples you made, newest first; the × by one forgets it. **Following** has what the group chat follows ([Following Acta and T3](#following-acta-and-t3)). **Usage** says how many tokens its agents' answers there used today and this month, and on its own line, how many loom's picking used. Right-click a group chat in the sidebar to delete it. On the iPhone, the people icon at the chat's top opens these, and swiping a correction left forgets it.

The picking is done by a small, fast model: Claude Haiku 5.5, unless you pick another in [Agent defaults](agents.md#agent-defaults). It's ready when you open the app or a group chat, so a message is picked for in about a second. What it reads to pick an agent is the agent's **Role** ([Making an agent](agents.md#making-an-agent)), its skills and its MCP servers.

## Replying to a message

Point at a message, yours or an agent's, and choose **Reply** below the message, or right-click it and choose **Reply**. With the message box empty, ↑ replies to the newest message. On the iPhone, swipe left on a message, or long-press it and choose **Reply**.

Select words in a message for a small bar with **Copy**, **Quote** and, in an agent's reply, **Ask about this**. These are in the right-click menu too. Quote and Ask about this quote only the words you selected. On the desktop the keyboard selects too: click in a message's words, then Shift with the arrows, Home or End moves the selection's end, on into the next message, Ctrl+A (⌘A) selects the whole message, and Ctrl+C (⌘C) copies. On the iPhone, long-press a message and choose **Select text**; the selection has Quote and Ask about this.

What you reply to shows over the message box, "Replying to Juniper" with its first line, until you send or take it away with its × or Esc. Once sent, your message shows it on one line over the bubble: who said it and the start of what, fading out where it's cut (on the iPhone, ending in "…"). On the desktop its words can be selected and copied as a message's can. Click it to go back to the original, even far back in the chat. The agent gets what you quoted with your message, so it knows what you're answering.

## Finding in a chat

Press Ctrl+F (⌘F on a Mac) to find words in the open chat. A small box opens at the top right of the chat, and every match is marked in yellow, the one you're on brighter, with where it is ("3 of 7"). It finds in the whole chat, however far back, and starts on the newest match. Enter goes back to the one before, Shift+Enter on to the next, and so do the arrows in the box. Esc or × closes it and the marks go.

To search every chat at once, press Ctrl+Shift+F (⌘⇧F) for the search in the sidebar. Choose a result to jump to that message in its chat, group or thread.

## Pinned messages

Point at a message and choose the pin below it, or right-click it and choose **Pin**, to keep it at hand. Agents can pin messages too. Each chat has its own pins.

The pin over the chat, with how many there are, opens them under it, newest first; so does Ctrl+Shift+P (⌘⇧P on a Mac). Each pin shows as in the chat, under who said it and when. Long ones are cut at about four lines, and **Show more** opens them. Point at a pin for **Jump**, which goes to the message in the chat, **Copy** and **Unpin**, which has **Undo** for a few seconds. ↑ and ↓ move between pins and Enter jumps. Click outside or press Esc to close it.

On the iPhone, the pin over the chat opens them in a sheet. Long-press a pin for **Jump to message**, **Copy** and **Unpin**, and long-press a message in the chat to pin it.

## Cards in replies

An agent can put cards in its reply, drawn in the chat's own look:

- **Choices**: two to six answers to the agent's question, as tiles. Click one, or on the desktop press Ctrl (⌘ on a Mac) and its number, and it goes as your next message. The tiles answer only while that reply is the newest in the chat.
- **Form**: several questions at once, each a box to type in, a choice, a switch or a number. Fill them in and choose **Send**, and your answers go as one message. **Send** says which question still needs an answer.
- **Checklist**: up to 30 items, each done or not.
- **Table**: up to 8 columns and 50 rows.
- **Progress**: a bar with a label.
- **Facts**: up to 12 labels, each with its value.

Choices and forms come at the end of the reply, once the agent has finished it, so you read the whole reply before you answer. An agent can put a form where it is in the reply instead, which says "Opens once the reply is done" until the reply is finished. A card can change while the agent works: a checklist ticks itself off, and a bar fills. The finished reply keeps each card as it was last.

When one of the agent's MCP servers needs you to sign in, loom puts its own card in the reply, "Sign in to acta", with **Sign in** ([MCP servers and secrets](agents.md#mcp-servers-and-secrets)). The agent is told to wait for you rather than try to sign in itself. **Sign in** works from the iPhone app too.

Loom puts its own card in the reply, too, when an agent wants to add an MCP server for you ([MCP servers and secrets](agents.md#mcp-servers-and-secrets)), or needs a password for a site it's browsing ([Secrets](browser.md#secrets)).

Anything bigger, such as a report or a chart, comes as a page in the chat instead, which opens beside it.

## Views in replies

An agent can show a view in its reply, such as a dashboard, a form or a small app it wrote. Right-click a view for **Copy as picture**, **Save as picture…** and **Save as app…** ([Apps](#apps)), above the message's own items. On the iPhone, long-press it. The picture is light or dark, as the app is.

- **The weather.** A view can show the forecast for a place, from MET Norway, read again while the view is on screen.
- **Data from a website.** A view can show data from an address on the web, or look something up on a site as you use it. Before it reads one, a tab under the view shows the site and how often it would read it, with **Allow** and **Not now**. **Allow** lets that agent's views read that site from then on. **Not now** leaves that view without it. Loom reads the site for the view, with no cookies, passwords or keys of yours.
- **Your services.** A view can use the tools it names from its agent's MCP servers, such as moving a card on an Acta board. It reads while it's on screen, and changes something only when you press in it. Your rules and the agent's permission mode decide as they do for the agent, and a question comes in the view's chat under its title.
- **Ticks that stay.** A view such as a packing list keeps what you tick and type in it, and your other devices show it too.
- **Agents that play.** Two of your agents can play in one view, such as noughts and crosses, each taking its turn.
- **Forms.** A form says what's wrong under each field before anything is sent. A date opens a month under it to pick from, and a table can be changed in place: Tab goes across, Enter and the arrows down and up, and Esc puts a cell back.
- **Files.** A file field opens the system's open dialog, and a box that takes a drop is lit in the agent's colour while you drag a file over it. After a click in a view, Ctrl+V (⌘V on a Mac) puts a copied file or picture in it. On the iPhone, tap the field for Photo Library, Take Photo or Choose File.
- **Dragging.** Lists in a view can be put in order by dragging, and cards dragged from one column to another. On the iPhone, long-press first.
- **Charts, maps and pictures.** Click a bar to show only what it stands for, or drag across a chart to show a range, and **Reset** shows it all again. Maps, and drawings and pictures that zoom, zoom with Ctrl (⌘ on a Mac) and the wheel, a pinch or a double click, and move with a drag.
- **Menus and sheets.** A view can have menus of its own, from its buttons or a right click, and sheets that open over the chat, with the agent's thread, the view's title and **Close**. Only your press opens a sheet. Esc, **Close** or a click around it closes it.
- **Reminders.** A view such as a timer can remind you later. The notification comes from its agent, with the view's title, and opens the view. The view's menu lists them under **Reminders**, each with when it comes, and × stops one; on the iPhone, tap it.

A view can play sound, such as a drum machine, once you press in it, and only while it's on screen. While one plays, a speaker with moving bars shows in the chat's header: click it to mute every view playing in the chat, and again to hear them, or choose **Mute** in a view's menu for that one. **Views can play sound** in [Settings](settings.md#notifications-and-sounds) turns them all off.

A view can have sounds and videos with players of their own: a video with a bar under it (play, where it's at, the time, volume and full screen), and a sound as a row with a round play button and its waveform. They play once you press them. A video that starts by itself plays muted.

## Live views

Ask an agent to keep a view up to date ("keep an eye on the build until 22:00") and it shows a live view. A script or the agent updates it every few minutes for as long as you asked, two hours unless you say. Under the view, **Live** shows when it last updated and until when, with **Renew**, **Pause** and **Stop**. Right-click the view for the same, with **Update now**; on the iPhone, tap ⋯ at the line's end or long-press the view.

- While it updates, the line says "updating…".
- An update that fails keeps what the view showed last, and the line says when it couldn't update and how old what it shows is. Point at it to see why. Three failures in a row pause it, and its agent is told, to fix it.
- **Renew** gives it as long again, from now. **Stop** ends it, and the view stays as it last was; you can still renew it for a week.

The agent picks where it shows: in its reply, after the newest message in the chat, moving down as you talk, or in a strip at the top of the chat with its summary, which opens to the view. One that follows the chat or sits at the top leaves a line in its reply that takes you to it. All your live views are listed in Settings › Routines.

## Apps

When an agent makes you something you want to keep, such as a drum machine or a packing list, ask it to save it ("save it"), or choose **Save as app…** in the view's menu and give it a name. It becomes one of your apps, with its name and an icon, and the reply gets a small chip with them. The app keeps where you left it: the pattern you tapped in, the ticks on your list.

An app is the same wherever it's open. Click its chip to open it beside the chat, or press Ctrl+K (⌘K on a Mac) and type its name: your apps are under **Apps**. The chat stays as it was beside it, and the app stays open while you go to another chat. Its head has the agent that made it, then a small window, which puts it at the chat's corner, full screen, and close. What you do in it shows in the chat it came from, and on your other devices, at once.

On the iPhone, tap the chip, or pull down the agents list to search and type its name: your apps come first. It opens in a sheet as tall as the app, over the chat or the list. Its menu makes it full height.

Any of your agents can open one in its reply too ("open Biscuit's drum machine"), and an agent can rename one or remove it; it asks you first before it removes one, and the chats it was open in keep it as it was. You keep up to 200 apps.

Your apps are listed in Settings › Skills, under **Apps**, each drawn small, with **Open** and **Remove** when you point at it. **Remove** asks on the card first. On the iPhone, they're in Settings › Apps: tap one to open it, or swipe it to remove it.

## Pictures

Two or more pictures in one message, yours or an agent's, are one fan: the first in front, and up to four more tilted behind it, which spread out when you point at them. Its corner says how many there are, all of them ("7"). Click it to open the viewer at the first, and step through them with the arrows. A single picture shows as it is.

In the viewer, the wheel zooms toward the pointer and dragging moves the picture around. Double-click to go between fitting the window and the picture's own size; + and − zoom, and 0 fits it again. On a trackpad, pinch to zoom, and once zoomed in, swipe with two fingers to move it. On the iPhone, pinch to zoom, drag to move it, and double-tap to zoom in or out; zoomed in, a swipe moves the picture rather than going to the next one.

## Deleting a message

Point at a message, yours or an agent's, and choose **Delete** from the **⋯** below it, or right-click it and choose **Delete**. On the iPhone, long-press it and choose **Delete**. It goes at once, for every device, and leaves a quiet line where it was: "You deleted a message", or "Juniper's message was deleted", so replies to it still make sense. A reply that quoted it says the original was deleted. With your next message, the agent is told the message is gone, and doesn't see it again.

## Long messages and tables

Desktop chats show messages in full, even when you reopen a chat. On the iPhone, older messages you've read fold after about ten lines. Tap the words or **Show more** to read the rest.

A message with a table or a block of code takes the chat's width, yours as well as an agent's, and a table's words wrap only between them. A table too wide for the chat scrolls sideways.

Under a table in an agent's reply, a quiet line says how many rows it has, with **Copy**, which copies it as CSV for a spreadsheet. Its arrow has **Copy as CSV**, **Copy as Markdown** and **Copy as text**.

## Drafts beside the chat

In an email draft, click the arrow beside the recipient to check who it's from and which thread it replies to. If you have a choice of accounts, **From** stays visible. Click **⋯** to read the original message, or **Edit** to change the draft.

Drafts stay in the conversation unless you choose **Split** in a wide window. **Focus** gives the draft the whole window. **Split** or Esc brings the chat back. Close the panel to keep drafts inline. Loom remembers the choice for this chat on this device, even after a restart. A different draft never opens in its place. Sending, rejecting and undoing work the same in either place.

## Files in the message box

What you attach shows in the message box as it will in the chat: over your words, a picture as itself, two or more as their fan, any other file as its name and size, each with an ×; in your words, each file where you put it, as its tiny picture and its name, or only the tiny picture when it's next to another file. Backspace takes a file out whole, and Ctrl+Z (⌘Z) brings it back. A long name is cut in the middle, keeping its start and its type; point at it to see all of it.

## Files from agents

An agent puts the files it makes in its reply: pictures, PDFs, documents, spreadsheets, sound, video and zips, and screenshots it took in its browser or on your computer. A file it made in that reply and names by its path goes in by itself. Each is kept as your file, and counts toward your space.

A picture a reply names that was in the agent's folder or the shared one already shows in the reply as a picture too, without being copied into your files until you open it in the viewer.

## Links and sources

A link in any message, yours or an agent's, has its site's icon before it, and a bare address shows as its page's title. Hover over it on the desktop to see the whole address.

When an agent ends a reply with a list of its sources, the list comes off the reply and onto a tab under it, with the sites' icons and how many there are. Click the tab for the list, a line each with the page's title and its site, and click a line to open the page. On the iPhone, the list opens as a sheet.

Paste a link on its own into the message box and it shows as it will in the chat: its site's icon and its page's title in your words, never as an attachment. On a computer, point at it to see its preview, with the page's picture, and click it to open it. A YouTube link shows the video's title; a page with no title of its own shows its address. Ctrl+Z right after makes it plain text again, and Ctrl+Shift+V (⌘⇧V on a Mac) pastes it as plain text to begin with. A plain link, or one you type, stays as you wrote it. The agent gets the address either way.

Loom looks the pages up itself, for their titles and icons, and a pasted link's picture. It looks up only https pages on the internet, never one on your own network, and at most twelve a message.

## Mentions

Type `@` in the message box to pick another of your agents, or a file in this agent's folder or the shared one. Keep typing to narrow the list, use the arrows and Enter or Tab to take one, or click it. Esc shuts the list.

In the chat and in the message box, an agent you mention shows as its thread and its name in its colour, which opens its chat, and a file as its icon and its name, which opens it. The agent knows who and what you mean, so you can ask it to message another agent for you, hand over a file, or read one. A file you send shows the same way, with a tiny copy of itself when it's a picture.

In their thread, a message one agent sends another sits on your side, tinted with the sender's colour, with its thread and name over it.

## The + menu

The paperclip in the message box, or `/` in an empty one, opens a menu with a search at the top:

- **Attach files** (Ctrl+U, or Cmd+U on a Mac), **Paste image** when you've copied one, and **Recent files**, the files sent or received lately in any of your chats, which go again without uploading.
- **Skills**: pick one and it sits in your message, as a mention does. The agent reads it before it answers.
- **Routines**: pick one to run it now, after **Run**.
- **Spools…**, which opens Spools in Settings to connect a server for the agent; **Start a T3 thread**, with a T3 server connected; and **Boards**, with Acta connected, which opens a board beside the chat.

Type to find a file, skill or routine in any of them. The arrows move, → opens a list and ← goes back, Enter takes a row, and Esc shuts the menu. Each list ends with a link to its settings page.

On an iPhone, **+** opens a sheet with the same lists, and your newest photos in a row at the top.

## Emoji

Type a colon and the start of a name, such as `:so`, and a row of matching emoji opens over the message box, your own first. The arrows move through it, Tab or Enter takes one, a click takes one, and Esc shuts it. Typing the whole name with its closing colon, `:sob:`, turns it into 😭 straight away. Nothing is turned inside `code`.

The smiley beside the microphone opens the picker: search at the top, a tab for each group (Recently used, Your emoji, then Unicode's), and the emoji under the pointer big at the bottom, with its names and the skin-tone hand. It opens above the message box where it fits there, and otherwise on the side with more room, as below a new chat's message box, which moves up to make room for it when it fits on neither side. A click puts an emoji in and the picker stays open for the next; Esc, a click outside it, the smiley again or sending shuts it. Right-click the smiley for **Hide emoji button**. Names and **Emoji** in the paperclip menu still work without it.

A message of only one to three emoji shows them big. Under the pointer an emoji shows its name. Right-click one of your own for **Copy name**.

On the iPhone, the row of matches runs sideways over the message box, and the smiley opens the picker where the keyboard goes, under the message box, with the same groups and search. It stays up while you tap emoji and send. The keyboard button in the smiley's place brings the keyboard back, and a swipe down or a tap in the chat puts the picker away. When the smiley is hidden, the **+** sheet has **Emoji**. An emoji from the keyboard shows as loom draws it.

Your own emoji are pictures you add in **Settings → Appearance**, under **Your emoji** (on the iPhone, **Settings → Emoji**). On the iPhone, **Add** takes one from Photos and asks its name, and a tile's menu has Rename and Delete. They're kept on the instance, so all your devices have them. You send one as `:its_name:`, and agents read it that way. When an agent writes an emoji's name, it shows as the emoji. Built-in emoji go as the emoji itself. loom draws them with [Twemoji](https://github.com/jdecked/twemoji), the set Discord uses, so they look the same on Windows, a Mac and an iPhone.

## How an agent uses its tools

Agents use their tools by writing small scripts, in Code Mode. Instead of being given every tool up front, an agent looks up the tools it needs and writes a script that calls them, so its context stays small. Only what the script gives back reaches the agent: it can read a whole document and pass on three lines.

What you see:

- **The same approvals.** Each tool call in a script is put to the agent's permission mode and your rules ([Permissions](permissions.md)), as if the agent had called it itself. A call that needs your yes asks you while the script waits, on a card that says what that one call does and where, and a no stops that call. You're never asked about a script as a whole, so a script whose calls only look things up, such as finding a tool or listing your connected accounts, runs without asking, in every mode.
- **In Asks first,** each call in a script that changes something asks, loom's own tools too.
- **The tool calls** show as your Chat settings say ([Settings](settings.md#chat)).

The scripts run with no network, no files and no programs, and their only way out is loom. They never see a key: the MCP servers get their settings and secrets, and the script gets only what they answer. A script stops after 60 seconds of its own time, or 100 tool calls.

The first script waits a moment, while the instance downloads Deno, which runs them.

The tools that reach your app and devices are given to the agent directly as well: adding a server, the command that installs one, your devices, cards in replies, and searching your chats. An agent setting loom up for you doesn't have to look them up first.

Code Mode is on for every agent. To give an agent each tool plainly instead, turn off **Code Mode** under **Edit agent** > **Permissions**. The change starts with the agent's next message, in a fresh session, so its tools never change in the middle of one.

## A message while it answers

A message to an agent that's busy waits its turn, in a queue above the composer, where you can edit, move up or drop it. The lightning bolt steers: it stops the running turn and sends the message now, and the agent carries on with it in mind.

To have every message steer at once, set **A message while it answers** on the agent's edit page, or on the Defaults page for every agent.

## Routines in the chat

A routine runs out of sight, in a short session of its own, so a run doesn't send the whole chat again: its prompt and the agent's answer stay out of the chat. The agent posts in the chat only when there's something to tell you, with "From the routine" and the routine's name over the post, and with **Notify me** on, the post comes as a notification too. A run that fails leaves nothing in the chat; with Notify me on, a notification says why.

A routine runs while the agent is answering you. What it posts waits for that reply to end, and goes in after it. If the routine's own last run hasn't finished, that time is skipped.

When a routine turns itself off, after five failures in a row, or because its agent paused it, a card in the chat it posts in says so, with why, and **Turn on** turns it back on from its next time.

Each routine's **History**, on its page under **Routines**, says how every run ended (posted, quiet, failed, or skipped and why) and what the agent posted or answered ([Settings](settings.md#routines)).

## Following Acta and T3

An agent can follow an Acta board, a card on one, or a T3 thread for you, and tell you in the chat when something happens there. Each change is a quiet line on the left: Acta's mark, the card's pill with its dot in the colour of the status the line is about (where it moved to, for a move), and what happened and who, "moved to Done · Sam"; or for a thread, its strand and title and "Thread finished", the strand lying straight in green once it finished, sagging in red if it failed. Lines one after another sit close together. When the change wakes the agent, its reply comes after the line. On the iPhone the lines show the same way.

What an agent or a group chat follows is under **Following** in its settings: each as its pill, with a red dot and why when loom couldn't look, and an × to stop following it. It shows only when there's something followed.

## When a reply fails

A reply that couldn't finish ends with a card that says why in one line, such as "Claude Code's sign-in ran out, so this reply stopped." **Details** shows what the program said. **Try again** sends your message again; **Sign in**, **Switch brain** and **New session** show where they help. The sidebar says "Couldn't finish" until you open the chat or a later reply goes through.

## A backup program

An agent runs on an agent program, its brain. When that program runs out of usage or hits a rate limit, or doesn't start, a backup program can take the turn over. The reply says so first, in one line, such as "Claude Code ran out of usage, so Codex answers this chat now."

Pick an agent's **Backup program** on its edit page, under **Brain**: the default, None, or another of the instance's programs. The default backup is on the Defaults page.

The chat stays on the backup from then on, since usage limits last hours and only you know when yours is back. Move it back yourself, as below.

## Moving a chat to another program

**Runs on**, under **Brain** > **This chat** on the agent's edit page, lists the programs on the instance, with the one the chat runs on picked. Pick another, and the next reply says the chat moved, in one line.

The new program starts with loom's own summary of the chat: what you asked, oldest first, then the newest of the chat word for word. It's made from the chat itself, not by a model, so it costs nothing and works even when the old program can't answer. The agent can search the chat for anything older.

On another program, the agent runs on your defaults for that program's model and effort, not its own picks, which are for its own program.
