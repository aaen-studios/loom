import Foundation

/// `-stream` at launch: a moment after the chat `-open` names opens (2 seconds, or the
/// seconds after `-stream`), its agent writes a long reply, three words at a time at
/// about the pace a model writes, and once it's stored two short messages come after it,
/// a second and a half apart, as a routine's would. For ChatScrollUITests, which measure
/// how the chat follows them, and that nothing moves under a person reading further up.
/// With `-stream go` it waits for the test to say when, by the Darwin notification
/// `StreamSignal.name`, as a slow simulator can take longer to launch than a delay allows.
extension SampleCore {
    func stream(_ args: [String], conversations: [JSON]) {
        guard let i = args.firstIndex(of: "-stream") else { return }
        let given = i + 1 < args.count ? args[i + 1] : ""
        let agent = args.firstIndex(of: "-open").flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil } ?? "a_1"
        // The agent's own chat with the person, not a thread another agent asked in.
        let chats = conversations.filter { $0["agent"].text == agent && $0["asked_by"].isNull && $0["made_by"].isNull }
        guard let conversation = (chats.first { $0["main"].bool == true } ?? chats.first)?["id"].text else { return }
        if given == "go" {
            StreamSignal.wait { [self] in play(conversation, agent: agent, after: 0.3) }
        } else {
            play(conversation, agent: agent, after: Double(given) ?? 2)
        }
    }

    /// The reply, then the messages after it, from `delay` seconds on.
    private func play(_ conversation: String, agent: String, after delay: Double) {
        let run = "run_stream", message = "msg_stream"
        later(delay) { [self] in
            event("run.started", ["run": JSON(run), "conversation": JSON(conversation), "agent": JSON(agent), "revision": 1, "message": JSON(message)])
        }
        var pieces: [String] = []
        var piece = ""
        var words = 0
        for c in Sample.longReply {
            piece.append(c)
            guard c == " " || c == "\n" else { continue }
            words += 1
            if words == 3 {
                pieces.append(piece)
                piece = ""
                words = 0
            }
        }
        if !piece.isEmpty { pieces.append(piece) }
        var pos = 0
        var t = delay + 0.4
        for p in pieces {
            let at = pos
            later(t) { [self] in
                tell(["t": "delta", "run": JSON(run), "message": JSON(message), "block": 0, "kind": "text", "pos": JSON(at), "text": JSON(p)])
            }
            pos += p.utf8.count
            t += 0.04
        }
        later(t + 0.3) { [self] in
            event("message.created", ["conversation": JSON(conversation), "message": ["id": JSON(message), "conversation": JSON(conversation), "role": "agent", "agent": JSON(agent), "run": JSON(run), "at": JSON(Sample.now()), "blocks": [["kind": "text", "text": JSON(Sample.longReply)]]]])
            event("run.finished", ["run": JSON(run), "status": "done", "usage": ["input": 4100, "output": 900]])
        }
        for (n, words) in Sample.afterStream.enumerated() {
            later(t + 1.8 + Double(n) * 1.5) { [self] in
                event("message.created", ["conversation": JSON(conversation), "message": ["id": JSON("msg_after_\(n)"), "conversation": JSON(conversation), "role": "agent", "agent": JSON(agent), "at": JSON(Sample.now()), "blocks": [["kind": "text", "text": JSON(words)]]]])
            }
        }
    }
}

/// The word from a UI test that `-stream go` waits for: a Darwin notification, which
/// reaches the app from the test's runner on the same simulator. Once, at the first.
enum StreamSignal {
    static let name = "no.aaenz.loom.stream"
    private static let lock = NSLock()
    nonisolated(unsafe) private static var go: (@Sendable () -> Void)?

    static func wait(_ go: @escaping @Sendable () -> Void) {
        lock.withLock { self.go = go }
        CFNotificationCenterAddObserver(CFNotificationCenterGetDarwinNotifyCenter(), nil, { _, _, _, _, _ in
            StreamSignal.fire()
        }, name as CFString, nil, .deliverImmediately)
    }

    private static func fire() {
        let go = lock.withLock {
            defer { self.go = nil }
            return self.go
        }
        go?()
    }
}

extension Sample {
    /// The long reply `-stream` writes: paragraphs, a heading, lists, a code block and a
    /// table, as a model's long answer has them.
    static let longReply = """
    Here's the full plan for the balcony, from what I can see in the photos and what you told me about the light.

    ## What's growing well

    The basil and the mint are doing fine. Both get the morning sun, and the soil in their pots stays damp for about two days after you water them, which is right for them. The mint is starting to crowd the basil, so it's worth moving it to its own pot before the roots tangle.

    The tomatoes are the real question. The plant is tall and healthy, but the fruit is still green on the lower trusses, and the nights are getting cold. Here's what I'd do, in order:

    1. Pick the three biggest tomatoes now and let them ripen indoors, on a windowsill, out of direct sun.
    2. Cut off any new flowers. They won't have time to become fruit, and they take energy from the ones that will.
    3. Water a little less from now on. A slightly dry plant puts more into ripening what it has.
    4. If the forecast says below eight degrees at night, move the pot against the wall, where the brick keeps some of the day's heat.

    ## Watering

    You asked how often to water. It depends more on the weather than on the calendar, so the simplest rule is the finger test: push a finger into the soil up to the second knuckle, and water only when it's dry at the tip.

    - Basil: about every two days in warm weather, every three or four when it's cool.
    - Mint: it likes it wetter, so every day or two, and never let it dry out completely.
    - Tomatoes: deep watering twice a week, at the base, not on the leaves.
    - Lavender: almost never. Once a week at most, and less in autumn.

    ## A reminder you can keep

    If you want, I can set a routine that checks the forecast every evening and tells you when to bring the tomatoes in. It would look something like this:

    ```
    every day at 19:00
      if tonight's low < 8 °C:
        say "Move the tomatoes against the wall tonight."
    ```

    ## How the pots compare

    | Plant    | Sun        | Water        | Next step               |
    |----------|------------|--------------|-------------------------|
    | Basil    | Morning    | Every 2 days | Pinch off the flowers   |
    | Mint     | Morning    | Daily        | Move to its own pot     |
    | Tomatoes | All day    | Twice a week | Pick the three biggest  |
    | Lavender | Afternoon  | Weekly       | Leave it alone          |

    The lavender is the easiest of all of them. It wants sun, poor soil and to be left alone, and it's getting all three.

    One more thing about the photo you sent this morning: the yellow leaves at the bottom of the tomato plant are normal at this point in the season. The plant is shedding its oldest leaves to put more into the fruit. Take them off so they don't rot on the soil, but don't worry about them.

    That's everything for now. Send me another photo in a week and I'll tell you how the tomatoes are coming along, and whether the basil is ready for a bigger pot.
    """

    /// The two short messages that come after `-stream`'s reply.
    static let afterStream = [
        "The forecast says six degrees tonight, so the tomatoes should go against the wall.",
        "Watering reminder: the mint looked dry in this morning's photo.",
    ]
}
