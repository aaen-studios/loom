import Foundation
import Testing
@testable import Loom

/// Reactions (docs/chat.md, "Reactions"), as desktop/src/model.rs reads them: `reactions` on
/// a message, each emoji shown once, the person's own known, and `message.react`.
@MainActor
@Suite struct ReactionTests {
    let reacted: JSON = [
        ["emoji": "👍", "by": "u_1", "at": 1],
        ["emoji": "✅", "by": "a_1", "at": 2],
        ["emoji": "👍", "by": "a_2", "at": 3],
        ["emoji": "", "by": "u_1", "at": 4],
    ]

    @Test func aMessageKeepsItsReactionsAndKnowsThePersons() {
        let r = Reaction.all(reacted)
        #expect(r.count == 3)
        #expect(r[0].mine && !r[1].mine && !r[2].mine)
        #expect(Reaction.all(.null).isEmpty)
    }

    @Test func eachEmojiShowsOnceInTheOrderItCame() {
        let shown = Reaction.shown(Reaction.all(reacted))
        #expect(shown.map(\.emoji) == ["👍", "✅"])
        #expect(shown[0].mine && shown[0].agents == ["a_2"])
        #expect(!shown[1].mine && shown[1].agents == ["a_1"])
    }

    @Test func aReactionIsACommandThatTogglesThePersons() {
        let m = caughtUp()
        let f = m.react("msg_1", "👍", on: false)
        #expect(f["name"] == "message.react")
        #expect(f["args"] == ["message": "msg_1", "emoji": "👍", "on": false])
        let message = Message(id: "msg_1", role: "agent", at: 0, blocks: [], reactions: Reaction.all(reacted))
        // The person's 👍 is on, so it comes off; an agent's ✅ alone puts theirs on.
        #expect(m.toggleReaction(message, "👍")["args"]["on"] == false)
        #expect(m.toggleReaction(message, "✅")["args"]["on"] == true)
    }

    @Test func anUpdatedMessageBringsItsReactions() {
        let m = caughtUp()
        m.select("a_1")
        came(m, [message("msg_1", in: "c_1")])
        guard case .object(var updated) = message("msg_1", in: "c_1") else { return }
        updated["reactions"] = reacted
        m.take(["t": "event", "kind": "message.updated", "seq": 2, "conversation": "c_1", "message": .object(updated)])
        #expect(m.shown.first { $0.id == "msg_1" }?.reactions.count == 3)
    }
}
