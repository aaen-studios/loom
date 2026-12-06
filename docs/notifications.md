# Notifications and push

- **Desktop.** The app lives in the tray and keeps the WebSocket open, so the core shows system notifications itself, from the live frame, as soon as the reply is kept. No push service needed. Clicking one brings the window up on what it's about: its server, its agent, and the task, branch or routine thread it came from, or else the chat.
- **Only what wasn't seen.** A reply, a routine's post or a question waiting is a notification unless the person is looking at its chat: the window focused with that chat open, or the phone's app in front on it. With the window unfocused, minimised or in the tray, or another chat open, it is one. An agent looking back over its paused chat, and a routine's quiet run, never are, since the person doesn't see them. An agent's own `notify`, a routine's failure and loom's own news always are. Each app tells the instance whether someone is using it and which chat is in front (the `device` frame's `active` and `front`). A reply that comes into a chat someone is looking at is read at once, for every device, before its run ends, so no other device notifies or buzzes for it, and a routine's post there isn't pushed. Once it's read on any device, a notification already shown is taken back: out of Action Center on Windows, the Notification Centre on a Mac, and the iPhone's list, a push's too once the phone hears of it. An app marks what's open read only while it's looked at. Calx decides ([`shared/notices.calx`](../shared/notices.calx)), and the core tells the app what to show (`core.notify`) and take back (`core.unnotify`).
- **iPhone.** APNs, with an ES256-signed token, over HTTP/2. Approvals come with Allow and Deny buttons.
- **Elliot's instance sends push to Apple itself**, with the key of the Apple developer account that signed the app.
- **Other people's instances can't do that.** Apple only accepts a push signed with that key. Elliot signs the TestFlight and App Store builds, and his key can't be handed out, since it would let anyone push to every loom user. So other instances have three choices:
  - **No push**, which is the default. The phone shows notifications while the app is open, and desktop apps get them as usual.
  - **The push relay**, if the owner turns it on (below).
  - **Their own build** of the iPhone app, with their own Apple account and key. The docs explain how.

## Sounds

loom has a small set of sounds of its own, a soft plucked string in D major pentatonic, made in Calx with no samples ([design/sounds/](../design/sounds/README.md)). The apps carry them.

- **The cues.** Reply arrived (on), Waiting on you, for a question or an agent waiting in its browser (on), Another agent answered, a reply in a group chat, with the Reply sound (on), Routine posted (off), Routine failed, for a failure or a routine turning off (on), Message sent (off), and Dictation on and off (on), as loom's dictation really starts and stops ([Voice](voice.md#voice)).
- **The prefs are the device's**, on App & notifications under Sounds: Sounds (loom, System or Off), Volume, Views can play sound (on: a Weft view's sounds, docs/weft-spec.md, "Sound"), a row for each cue with a play button and a switch, Silent while the chat is in front (on), and Quiet hours, 22:00 to 07:30, off until switched on. The desktop keeps them in `prefs.json` (an older file's Play a sound off is Off), the iPhone in its settings, and each app hands them to its core (`app.sounds`), which tells the instance for push. System keeps the system's notification sound and plays nothing of loom's; Off is silent.
- **Muting an agent** is on the agent's menu, Mute sounds and Unmute sounds, kept on the instance with the agent (`agent.mute`), so every device and push respect it. A muted agent has a quiet bell-off mark on its sidebar row, and its notifications still show.
- **Calx decides** ([`shared/sounds.calx`](../shared/sounds.calx)): which cue an event gets, and whether it sounds, from the prefs, the agent's mute, the chat in front, quiet hours and the device's clock. The core asks it for each live event and the person's own sends and dictation, and puts the answer on `core.notify` or, with no notification, as `core.sound`; the instance asks it for each phone's push. The apps only play what they're told.
- **Focus and Do Not Disturb.** On Windows, loom plays the sound itself at the volume, keeping its toast silent, and plays nothing while Focus Assist or Do Not Disturb is on (`SHQueryUserNotificationState`). On a Mac, and on the iPhone, a notification names loom's sound file, so Focus silences it as it does any app's; a sound with no notification (the app is in front) plays at the volume, with `NSSound` on the Mac. On Linux, loom plays the sound itself at the volume through cpal, to PipeWire or PulseAudio, with the notification silent (its `suppress-sound` hint), and plays nothing while Omarchy's Do Not Disturb is on (`omarchy-shell notifications isDnd`), or, without Omarchy's shell, while GNOME's notification banners are off. Spoken answers play the same way and aren't silenced. Push names the cue's file in `aps.sound`.
- **loom.rip's demo** plays them where they happen, once the visitor has clicked in the page.

## The push relay (opt-in)

A small Calx service at `push.<domain>` that only sends notifications. It passes no other traffic: reaching a desktop instance from outside goes through Tailscale. It's off for every instance until its owner turns it on in settings. The settings screen says exactly what the relay gets.

- **It can't read notifications.** Each one is encrypted for the phone it goes to. A small Swift notification service extension on the iPhone decrypts it before it shows, so neither the relay nor Apple sees the text.
- **It can't be used to spam phones.** The app seals its Apple device token with the relay's public key before giving it to the instance. The instance never sees the real token, and can push only to phones that joined it. Each instance signs its requests with its own key, and the relay limits how many each can send.
- **It keeps almost nothing.** No accounts, no stored tokens, no logs of content. It opens the sealed token, sends the push to Apple, and forgets it. The only thing it keeps is a counter per instance key for the rate limit. It still sees the instance's IP address while a request comes in, so it gets a short privacy policy.
- **The key is kept apart.** The relay uses an Apple push key of its own, separate from the one Elliot's instance uses, on its own small server. If it were ever stolen, Elliot revokes that key in Apple's developer portal and makes a new one, and nothing else is touched.
- **It's cheap.** Pushes are tiny and Apple charges nothing for them, so one small server carries a lot.

It needs no Calx beyond what APNs and the QR code already need (ES256, HTTP/2, X25519 and AEAD).

How it works ([protocol.md, "Through the push relay"](../protocol/protocol.md#through-the-push-relay)):

- **The relay** is `loom-push` ([push/](../push/README.md)). Loom's own runs at `push.loom.rip` as push/README.md, "Running it", says, with its systemd unit and Caddy block in `push/deploy/`. It has an X25519 key that phones seal their tokens for, and an APNs key of its own, which `loom-push key` sets. It answers `GET /v1/key` and `POST /v1/push`, nothing else.
- **The owner turns it on** with `instance.relay` and the relay's address. The instance asks the relay for its key once, keeps it, and gives it to every app in `welcome`.
- **The core seals the token.** When the app hands it an APNs token, the core seals it for the relay's key. It sends that to the instance with the phone's own X25519 key, its box, which the credential store keeps.
- **The instance seals the notification** for the phone's box, and signs each request to the relay with its Ed25519 key. The relay checks the signature and the time, counts the request against that key's limit, opens the token, and sends the notification on to APNs.
- **The phone opens it.** The notification service extension calls `loom_push_open` with what came, and shows the notification the instance made. Without the extension, the phone shows "Something new".
