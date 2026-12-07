import Foundation

// Reactions (docs/chat.md, "Reactions"): an emoji the person puts on a message, or an agent
// on one of the person's, kept on the message as `reactions` and sent to every device with
// `message.updated`.

/// An emoji on a message: the person's, or an agent's by its id.
struct Reaction: Equatable, Sendable {
    var emoji: String
    var by: String

    /// The person's own, which a tap takes off.
    var mine: Bool { !by.hasPrefix("a_") }

    /// A message's reactions, as it's kept, in the order they came.
    static func all(_ v: JSON) -> [Reaction] {
        v.array.map { Reaction(emoji: $0["emoji"].text, by: $0["by"].text) }.filter { !$0.emoji.isEmpty }
    }

    /// Each emoji once, in the order it first came, and whether the person's own is on it:
    /// what the chat shows, with no count or name, as the desktop does.
    static func shown(_ all: [Reaction]) -> [Shown] {
        var out: [Shown] = []
        for r in all {
            if let i = out.firstIndex(where: { $0.emoji == r.emoji }) {
                out[i].mine = out[i].mine || r.mine
                if !r.mine && !out[i].agents.contains(r.by) { out[i].agents.append(r.by) }
            } else {
                out.append(Shown(emoji: r.emoji, mine: r.mine, agents: r.mine ? [] : [r.by]))
            }
        }
        return out
    }

    /// An emoji as the chat shows it: whether the person's own is on it, and the agents
    /// whose are, for VoiceOver.
    struct Shown: Equatable, Sendable {
        var emoji: String
        var mine: Bool
        var agents: [String]
    }

    /// The emoji a message's long press offers at once, before the whole picker, as the
    /// desktop's bar has them.
    static let bar = ["👍", "❤️", "😂"]
}

extension Model {
    /// Puts the person's `emoji` on `message`, or takes it off.
    func react(_ message: String, _ emoji: String, on: Bool) -> JSON {
        ["t": "cmd", "id": JSON(id("app.react")), "name": "message.react", "args": ["message": JSON(message), "emoji": JSON(emoji), "on": JSON(on)]]
    }

    /// The person's `emoji` on `m` if theirs isn't, or theirs taken off if it is.
    func toggleReaction(_ m: Message, _ emoji: String) -> JSON {
        react(m.id, emoji, on: !m.reactions.contains { $0.emoji == emoji && $0.mine })
    }
}
