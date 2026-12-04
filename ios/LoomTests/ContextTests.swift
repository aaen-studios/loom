import Testing
@testable import Loom

/// The ring in the chat's header and its card (docs/acp.md, "One endless chat"), as
/// desktop/src/model.rs has them.
@MainActor
@Suite struct ContextTests {
    @Test func theRingWarmsAt70AndGoesRedAt90() {
        #expect(ContextFill(used: 82_000, size: 200_000).level == .quiet)
        #expect(ContextFill(used: 139_999, size: 200_000).level == .quiet)
        #expect(ContextFill(used: 140_000, size: 200_000).level == .warn)
        #expect(ContextFill(used: 180_000, size: 200_000).level == .bad)
    }

    @Test func itFillsNoFurtherThanFull() {
        let over = ContextFill(used: 250_000, size: 200_000)
        #expect(over.percent == 100)
        #expect(over.fraction == 1)
        #expect(ContextFill(used: -5, size: 200_000).percent == 0)
        #expect(ContextFill(used: 82_000, size: 200_000).percent == 41)
    }

    @Test func aWindowOfNothingIsntSaid() {
        #expect(ContextFill(["used": 10, "size": 0]) == nil)
        #expect(ContextFill(.null) == nil)
        let fill = ContextFill(["used": 82_000, "size": 200_000, "compacts": true, "agent": ""])
        #expect(fill == ContextFill(used: 82_000, size: 200_000, compacts: true))
    }

    @Test func tokensAreSaidShort() {
        #expect(ContextFill.short(900) == "900")
        #expect(ContextFill.short(16_400) == "16k")
        #expect(ContextFill.short(182_000) == "182k")
        #expect(ContextFill.short(1_000_000) == "1M")
        #expect(ContextFill.short(1_500_000) == "1.5M")
        #expect(ContextFill(used: 82_000, size: 200_000).amount == "82k of 200k")
        #expect(ContextFill(used: 82_000, size: 200_000).tip == "Context 41%, 82k of 200k")
    }

    @Test func whenItWasCompacted() {
        let minute = 60_000
        #expect(ContextFill.ago(30_000) == "just now")
        #expect(ContextFill.ago(5 * minute) == "5 min ago")
        #expect(ContextFill.ago(2 * 60 * minute) == "2 h ago")
        #expect(ContextFill.ago(30 * 60 * minute) == "yesterday")
        #expect(ContextFill.ago(3 * 24 * 60 * minute) == "3 days ago")
        #expect(ContextFill(used: 1, size: 2).line(now: 0) == nil)
        let now = 1_795_187_131_000
        #expect(ContextFill(used: 1, size: 2, compacted: now - 2 * 60 * minute).line(now: now) == "Compacted 2 h ago")
    }

    @Test func whatTheChatCosts() throws {
        let given: JSON = ["used": 82_000, "size": 200_000, "tokens": ["turn": 410_000, "day": 6_200_000]]
        let fill = try #require(ContextFill(given))
        #expect(fill.costs.map { "\($0.0) \($0.1)" } == ["Last turn 410k", "Last 24 hours 6.2M"])
        #expect(ContextFill(used: 1, size: 2).costs.isEmpty)
        #expect(ContextSheet.height(fill) > ContextSheet.height(nil))
    }

    @Test func aGroupChatsCardSaysWhoseItIs() throws {
        let m = caughtUp()
        m.take(data("conversations", [
            ["id": "c_1", "agent": "a_1", "title": "", "context": ["used": 82_000, "size": 200_000, "compacts": true]],
            ["id": "c_9", "agent": "", "title": "Money", "room": ["name": "Money", "members": ["a_1", "a_2"]], "context": ["used": 10_000, "size": 200_000, "agent": "a_2"]],
        ]))
        m.select("a_1")
        let own = try #require(m.context)
        #expect(m.contextTitle(own) == "Context")
        #expect(m.compactNow()?["args"] == ["conversation": "c_1"])
        m.open(room: "c_9")
        let theirs = try #require(m.context)
        #expect(m.contextTitle(theirs) == "Scribe's context")
        #expect(m.freshSession()?["args"] == ["conversation": "c_9", "agent": "a_2"])
    }

    @Test func whatFillsItSplitsIntoToolOutputAndTheRest() throws {
        let given: JSON = ["used": 100_000, "size": 200_000, "fill": ["tools": 60_000, "turns": [
            ["message": "m_2", "text": "Check the logs", "tools": 30_000, "words": 10_000],
            ["message": "m_1", "text": "Hi", "tools": 0, "words": 20_000],
        ]]]
        let fill = try #require(ContextFill(given))
        #expect(fill.split?.tools == 60_000)
        #expect(fill.split?.rest == 40_000)
        #expect(fill.splitFractions?.tools == 0.3)
        #expect(fill.splitFractions?.rest == 0.2)
        #expect(fill.turnRows.map(\.turn.message) == ["m_2", "m_1"])
        #expect(fill.turnRows[0].tools == 0.75)
        #expect(fill.turnRows[0].words == 0.25)
        #expect(fill.turnRows[1].words == 0.5)
        #expect(ContextSheet.height(fill) > ContextSheet.height(ContextFill(used: 100_000, size: 200_000)))
    }

    @Test func beforeATurnWasCountedThereIsNoSplit() throws {
        let fill = try #require(ContextFill(["used": 82_000, "size": 200_000]))
        #expect(fill.split == nil)
        #expect(fill.splitFractions == nil)
        #expect(fill.turnRows.isEmpty)
        // More tools than it holds, as when the program's count came after loom's.
        let over = ContextFill(used: 50_000, size: 200_000, parts: .init(tools: 80_000, turns: []))
        #expect(over.split?.tools == 50_000)
        #expect(over.split?.rest == 0)
    }

    @Test func theRestIsNamedForItsProgram() throws {
        let m = caughtUp()
        m.take(data("conversations", [
            ["id": "c_1", "agent": "a_1", "title": "", "context": ["used": 82_000, "size": 200_000]],
        ]))
        m.select("a_1")
        let fill = try #require(m.context)
        #expect(m.contextRestLabel(fill) == "Claude, words and instructions")
    }

    @Test func aNewTopicAsksWithItsOwnButtons() {
        let m = caughtUp()
        m.take(data("approvals", [
            ["call": "t_1", "run": "r_1", "tool": "other", "title": "Start a fresh session for this?", "yes": "Fresh session", "no": "Keep here"],
            ["call": "t_2", "run": "r_1", "tool": "execute", "title": "Run a command"],
        ]))
        #expect(m.approvals[0].yes == "Fresh session")
        #expect(m.approvals[0].no == "Keep here")
        #expect(m.approvals[1].yes == nil)
        #expect(m.approvals[1].no == nil)
    }

    @Test func aNewTopicDoesWhatTheDefaultsSay() {
        let m = caughtUp()
        #expect(m.newTopic == "fresh")
        m.take(["t": "event", "kind": "defaults.updated", "seq": 3, "defaults": ["new_topic": "ask", "config": [:]], "by": "d_1"])
        #expect(m.newTopic == "ask")
        let put = m.putNewTopic("keep")
        #expect(put["name"] == "defaults.put")
        #expect(put["args"] == ["new_topic": "keep"])
        #expect(m.newTopic == "keep")
        m.take(["t": "result", "id": put["id"], "ok": true, "value": ["defaults": ["new_topic": "keep"]]])
        #expect(m.newTopic == "keep")
        m.take(["t": "event", "kind": "defaults.updated", "seq": 4, "defaults": ["new_topic": "sometimes"], "by": "d_1"])
        #expect(m.newTopic == "fresh")
    }
}
