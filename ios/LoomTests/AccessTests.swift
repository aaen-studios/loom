import Foundation
import Testing
@testable import Loom

/// Loom's access card (docs/agents-that-do-things.md, "Access on a card"): its fields, Allow,
/// Ask each time and Not now only on the device the tool is on and Not now alone on any
/// other, what an answer sends, a refusal on the card, and the line it keeps once answered.
@MainActor
@Suite struct AccessTests {
    /// A reply with an access card for device `device`'s tool, as the instance stores it,
    /// with how it stands.
    func reply(device: String = "d_1", name: String = "Desk PC", state: String = "asking", note: String = "") -> JSON {
        let actions: JSON = state == "asking" ? ["allow", "ask", "not_now"] : []
        return ["id": "msg_9", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1_795_187_000_000,
                "blocks": [["kind": "card", "card": ["id": "access_tc_9", "type": "access", "title": JSON("Let Builder open things on \(name)"), "kind": "device", "call": "tc_9", "agent": "a_1",
                                                     "device": JSON(device), "device_name": JSON(name), "host": "", "tool": "open",
                                                     "note": JSON(note), "actions": actions, "state": JSON(state)]]]]
    }

    func card(_ m: Model) throws -> Card {
        let msg = try #require(m.shown.first { $0.id == "msg_9" })
        return try #require(msg.blocks.compactMap(\.card).first)
    }

    @Test func onTheDeviceItIsForItHasEachButton() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply(device: "d_4", name: "iPhone", note: "With Allow, it runs any command without asking.")])
        let c = try card(m)
        #expect(c.type == "access")
        #expect(c.title == "Let Builder open things on iPhone")
        #expect(c.access?.tool == "open")
        #expect(c.access?.note == "With Allow, it runs any command without asking.")
        #expect(c.access?.here == true)
        #expect(c.accessActions == [.allow, .ask, .notNow])
        #expect(c.accessActions.map(\.label) == ["Allow", "Ask each time", "Not now"])
    }

    @Test func anyDeviceAnswersAFoldersCard() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [["id": "msg_9", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1_795_187_000_000,
                  "blocks": [["kind": "card", "card": ["id": "access_tc_4", "type": "access", "title": "Let Builder attach files from Invoices", "kind": "folder", "call": "tc_4", "agent": "a_1",
                                                       "folder": "~/Documents/Invoices", "file": "2026-11.pdf", "device": "", "device_name": "", "host": "", "tool": "",
                                                       "note": "", "actions": ["allow", "once", "not_now"], "state": "asking"]]]]])
        let c = try card(m)
        #expect(c.access?.here == true)
        #expect(c.access?.folder == "~/Documents/Invoices")
        #expect(c.accessActions.map(\.label) == ["Allow", "Just this file", "Not now"])
        let f = m.answerAccess(c, .once)
        #expect(f["args"]["answer"].text == "once")
    }

    @Test func onAnotherDeviceItHasNotNowAlone() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply()])
        let c = try card(m)
        #expect(c.access?.here == false)
        #expect(c.access?.deviceName == "Desk PC")
        #expect(c.accessActions == [.notNow])
    }

    @Test func anAnswerSendsTheCardsCallAndARefusalShowsOnIt() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply()])
        let f = m.answerAccess(try card(m), .allow)
        #expect(f["name"] == "access.answer")
        #expect(f["args"] == ["call": "tc_9", "answer": "allow", "device": "d_1", "tool": "open", "host": ""])
        #expect(try card(m).sending)
        m.take(["t": "result", "id": f["id"], "ok": false, "error": ["code": "forbidden", "message": "Only Desk PC can turn this on: answer it there."]])
        #expect(try !card(m).sending)
        #expect(try card(m).error == "Only Desk PC can turn this on: answer it there.")
        // Not now again: the refusal goes, and an answer that went leaves nothing on the card.
        let no = m.answerAccess(try card(m), .notNow)
        #expect(no["args"]["answer"] == "not_now")
        #expect(try card(m).error == "")
        m.take(["t": "result", "id": no["id"], "ok": true, "value": [:]])
        #expect(try !card(m).sending)
        #expect(try card(m).error == "")
    }

    @Test func anAnsweredCardKeepsOneLine() throws {
        let m = caughtUp()
        m.select("a_1")
        var lines: [String] = []
        for state in ["allowed", "ask", "declined", "closed"] {
            came(m, [reply(state: state)])
            let c = try card(m)
            #expect(c.accessActions.isEmpty)
            lines.append(c.accessDone.how)
        }
        #expect(lines == ["Allowed", "Asks each time", "Not now", "Closed"])
    }
}
