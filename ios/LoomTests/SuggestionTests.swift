import Testing
@testable import Loom

/// The next message a chat's program suggests (docs/chat.md, "A suggested next message"), as
/// desktop/src/model.rs has it.
@MainActor
@Suite struct SuggestionTests {
    @Test func theOpenChatOffersItsSuggestionUntilSetAside() {
        let m = caughtUp()
        m.take(data("conversations", [
            ["id": "c_1", "agent": "a_1", "title": "", "suggestion": " Run the tests too "],
            ["id": "c_2", "agent": "a_2", "title": "", "suggestion": ""],
        ]))
        m.select("a_1")
        #expect(m.suggestion == "Run the tests too")
        m.setSuggestionAside()
        #expect(m.suggestion == nil)
        m.take(data("conversations", [["id": "c_1", "agent": "a_1", "title": "", "suggestion": "Run the tests too"]]))
        #expect(m.suggestion == nil, "it stays aside while it's the same")
        m.take(data("conversations", [["id": "c_1", "agent": "a_1", "title": "", "suggestion": "Ship it"]]))
        #expect(m.suggestion == "Ship it", "until another comes")
        m.select("a_2")
        #expect(m.suggestion == nil)
    }

    @Test func suggestingIsOffUntilTurnedOn() {
        let m = caughtUp()
        #expect(!m.suggestDefault)
        let f = m.setSuggestDefault(true)
        #expect(f["name"] == "defaults.put")
        #expect(f["args"] == ["suggest": true])
        #expect(m.suggestDefault)
        m.take(["t": "event", "kind": "defaults.updated", "defaults": ["suggest": false, "config": [:]]])
        #expect(!m.suggestDefault)
    }
}
