import CoreGraphics
import Testing
@testable import Loom

/// A reply read as one answer (LOO-172): its bubbles joined, the person's messages in a
/// row joined, each bubble's corners as the desktop's `corners` has them, and thoughts
/// left out of the steps while Settings → Chat → Thoughts hides them.
@MainActor
@Suite struct JoinedTests {
    func message(_ id: String, _ role: String, _ text: String, fromAgent: String? = nil) -> Message {
        var m = Message(id: id, role: role, at: 0, blocks: [.text("text", text)], live: false, status: "done")
        m.fromAgent = fromAgent
        return m
    }

    @Test func aBubbleIsJoinedToThoseBesideItInItsGroup() {
        #expect(Joined.at(0, of: 1) == Joined())
        #expect(Joined.at(0, of: 3) == Joined(above: false, below: true))
        #expect(Joined.at(1, of: 3) == Joined(above: true, below: true))
        #expect(Joined.at(2, of: 3) == Joined(above: true, below: false))
    }

    @Test func itsCornersAreSmallWhereItJoinsOnTheSendersSide() {
        let (round, small) = (Tokens.Radius.bubble, Tokens.Radius.bubbleJoined)
        // An agent's: its corner by the thread small always, the one under it while one follows.
        let first = Corners(mine: false, joined: Joined(above: false, below: true))
        #expect(first == Corners(topLeading: small, topTrailing: round, bottomTrailing: round, bottomLeading: small))
        let last = Corners(mine: false, joined: Joined(above: true, below: false))
        #expect(last.bottomLeading == round && last.topLeading == small)
        // The person's: round alone, small on the right where it joins.
        #expect(Corners(mine: true, joined: Joined()) == Corners(topLeading: round, topTrailing: round, bottomTrailing: round, bottomLeading: round))
        let middle = Corners(mine: true, joined: Joined(above: true, below: true))
        #expect(middle.topTrailing == small && middle.bottomTrailing == small && middle.topLeading == round && middle.bottomLeading == round)
    }

    @Test func thePersonsMessagesInARowJoin() {
        let ms = [
            message("1", "person", "Deploy the new build"),
            message("2", "person", "and run the migration"),
            message("3", "agent", "Done."),
            message("4", "person", "Thanks"),
            message("5", "person", "From Casper", fromAgent: "a_2"),
            message("6", "person", "And again", fromAgent: "a_2"),
            message("7", "person", "   "),
        ]
        #expect(personJoins(ms) == [
            Joined(above: false, below: true),
            Joined(above: true, below: false),
            Joined(),
            Joined(),
            Joined(above: false, below: true),
            Joined(above: true, below: false),
            Joined(),
        ])
    }

    @Test func thoughtsAreLeftOutWhileHidden() {
        let m = Message(id: "m_1", role: "agent", at: 0, blocks: [.text("thought", "Which run?"), .text("text", "It passed.")], live: false, status: "done")
        #expect(parts(m, tools: [], thoughts: false) == [.words([1])])
        #expect(parts(m, tools: [], thoughts: true) == [.fold(words: "Took 1 step", working: false, parts: [.block(0)]), .words([1])])
    }
}
