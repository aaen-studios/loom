import Foundation
import Testing
@testable import Loom

/// An ask's lines show names, not raw ids (LOO-514), as desktop/src/model.rs has them:
/// a name the core put in an id's place keeps the id, what it's the id of and an agent's
/// colour, for the mark before it and the long press that shows the id.
@MainActor
@Suite struct AskNamesTests {
    @Test func aNamedIdKeepsItsIdKindAndColour() throws {
        let m = caughtUp()
        m.take(data("approvals", [
            ["call": "tc_3", "run": "r_1", "tool": "other", "title": "Changes a routine", "detail": ["id": "rt_2", "agent": "a_1", "note": "x"],
             "shown": ["what": "", "more": 0, "code": "", "raw": "", "title": "Changes a routine", "lines": [
                ["label": "Routine", "value": "Morning brief", "id": "rt_2", "kind": "routine"],
                ["label": "Agent", "value": "Juniper", "id": "a_1", "kind": "agent", "color": "sky"],
                ["label": "Note", "value": "x"],
             ]]],
        ]))
        let lines = try #require(m.approvals.first?.shown.lines)
        #expect(lines.map(\.value) == ["Morning brief", "Juniper", "x"])
        #expect(lines.map(\.id) == ["rt_2", "a_1", ""])
        #expect(lines.map(\.kind) == ["routine", "agent", ""])
        #expect(lines.map(\.color) == ["", "sky", ""])
        #expect(lines[0].label == "Routine")
    }
}
