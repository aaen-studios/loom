import Foundation
import Testing
@testable import Loom

/// Messages found from the agents list's search (LOO-643), as the desktop's Ctrl+K finds
/// them: `messages.search` as the person types, its snippet's marks, each hit's agent, and
/// only the newest search's answer.
@MainActor
@Suite struct SearchTests {
    @Test func aSnippetsMarksAreWhereTheWordsAre() {
        let (s, marks) = MessageHit.unmark("which of this month\u{2}s\u{3} \u{2}invoices\u{3} are unpaid")
        #expect(s == "which of this months invoices are unpaid")
        #expect(marks == [19..<20, 21..<29])
        #expect(MessageHit.unmark("plain") == ("plain", []))
    }

    @Test func itSearchesOnceThereAreTwoLettersAndOnlyAgain() {
        let m = Model()
        #expect(m.searchMessages("i") == nil)
        let f = m.searchMessages(" invo ")
        #expect(f?["name"] == "messages.search" && f?["args"]["query"] == "invo" && f?["args"]["limit"] == 30)
        #expect(m.searchMessages("invo") == nil, "the same search isn't sent twice")
        #expect(m.searchMessages("") == nil && m.hits.isEmpty && m.hitsFor.isEmpty)
    }

    @Test func theSamplesMessagesAreFoundAndOpenTheirChat() async throws {
        let session = try await sampleSession()
        session.send(session.model.searchMessages("unpaid"))
        #expect(await eventually { !session.model.hits.isEmpty })
        let hit = try #require(session.model.hits.first { $0.person })
        #expect(hit.agent == "a_1" && hit.snippet.lowercased().contains("unpaid") && !hit.marks.isEmpty)
        // An older search's answer, come late, is passed over.
        let before = session.model.hits
        session.model.searchID = "app.search_newer"
        #expect(session.model.searchResult(["t": "result", "id": "app.search_1", "ok": true, "value": ["results": []]]))
        #expect(session.model.hits == before)
        session.model.openHit(hit)
        #expect(session.model.openAgent == "a_1" && session.model.jumpTo == hit.message)
    }
}
